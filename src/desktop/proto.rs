use flate2::read::ZlibDecoder;
use std::io::Read;

/// Bilibili live danmaku protocol constants
const HEADER_LEN: usize = 16;

/// Protocol structure for Bilibili live danmaku
#[derive(Debug, Clone)]
pub struct Proto {
    pub packet_len: u32,
    pub header_len: u16,
    pub ver: u16,
    pub op: u32,
    pub seq: u32,
    pub body: Vec<u8>,
}

impl Proto {
    pub fn new() -> Self {
        Self {
            packet_len: HEADER_LEN as u32,
            header_len: HEADER_LEN as u16,
            ver: 0,  // 认证时使用版本0
            op: 0,
            seq: 0,
            body: Vec::new(),
        }
    }

    /// Pack protocol data to bytes
    pub fn pack(&self) -> Vec<u8> {
        let mut packet = Vec::new();
        
        let total_len = HEADER_LEN + self.body.len();
        
        // Pack header (16 bytes) - 按照Python实现的格式
        packet.extend_from_slice(&(total_len as u32).to_be_bytes());  // packet_len (4 bytes)
        packet.extend_from_slice(&(HEADER_LEN as u16).to_be_bytes()); // header_len (2 bytes)
        packet.extend_from_slice(&self.ver.to_be_bytes());             // ver (2 bytes)
        packet.extend_from_slice(&self.op.to_be_bytes());              // op (4 bytes)
        packet.extend_from_slice(&self.seq.to_be_bytes());             // seq (4 bytes)
        
        // Pack body
        packet.extend_from_slice(&self.body);
        
        packet
    }

    /// Unpack bytes to protocol data
    pub fn unpack(&mut self, data: &[u8]) -> Result<(), String> {
        if data.len() < HEADER_LEN {
            return Err("数据长度不足".to_string());
        }

        // Read header - 按照新的字段长度
        self.packet_len = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        self.header_len = u16::from_be_bytes([data[4], data[5]]);
        self.ver = u16::from_be_bytes([data[6], data[7]]);
        self.op = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);
        self.seq = u32::from_be_bytes([data[12], data[13], data[14], data[15]]);

        // Read body
        if data.len() > HEADER_LEN {
            self.body = data[HEADER_LEN..].to_vec();
        } else {
            self.body = Vec::new();
        }

        // Handle compression
        if self.ver == 2 {
            // zlib compression
            self.body = self.decompress_zlib()?;
        } else if self.ver == 3 {
            // brotli compression
            self.body = self.decompress_brotli()?;
        }

        Ok(())
    }

    /// Get body as string
    pub fn get_body_string(&self) -> Result<String, String> {
        String::from_utf8(self.body.clone()).map_err(|e| format!("UTF-8转换失败: {}", e))
    }

    /// Decompress zlib data
    fn decompress_zlib(&self) -> Result<Vec<u8>, String> {
        let mut decoder = ZlibDecoder::new(&self.body[..]);
        let mut decompressed = Vec::new();
        decoder.read_to_end(&mut decompressed)
            .map_err(|e| format!("zlib解压失败: {}", e))?;
        Ok(decompressed)
    }

    /// Decompress brotli data
    fn decompress_brotli(&self) -> Result<Vec<u8>, String> {
        let mut decompressed = Vec::new();
        brotli::Decompressor::new(&self.body[..], 4096)
            .read_to_end(&mut decompressed)
            .map_err(|e| format!("brotli解压失败: {}", e))?;
        Ok(decompressed)
    }
}