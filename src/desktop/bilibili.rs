use crate::{error::Result, models::*};
use futures_util::{SinkExt, StreamExt};
use hmac::{Hmac, Mac};
use log;
use reqwest::Client;
use serde_json::Value;
use sha2::Sha256;
use std::{collections::HashMap, sync::Arc, time::{SystemTime, UNIX_EPOCH}};
use tauri::Emitter;
use tokio::{
    sync::{broadcast, Mutex},
    time::Duration,
};
use tokio_tungstenite::{connect_async, tungstenite::Message};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, serde::Serialize)]
pub struct HeartbeatInfo {
    pub room_id: u64,
    pub timestamp: u64,
}

#[derive(Debug)]
struct BilibiliConnectionData {
    game_id: String,
    heartbeat_cancel_tx: broadcast::Sender<()>,
    ws_sink: Arc<Mutex<futures_util::stream::SplitSink<
        tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
        Message,
    >>>,
}

pub struct BilibiliClient<R: tauri::Runtime> {
    config: Option<BilibiliConfig>,
    client: Client,
    connection_data: Option<BilibiliConnectionData>,
    app_handle: tauri::AppHandle<R>,
}

impl<R: tauri::Runtime> BilibiliClient<R> {
    pub fn new(app_handle: tauri::AppHandle<R>) -> Self {
        Self {
            config: None,
            client: Client::new(),
            connection_data: None,
            app_handle,
        }
    }

    pub async fn connect(&mut self, auth: Option<ConnectAuth>) -> Result<ConnectResponse> {
        if self.connection_data.is_some() {
            return Err(crate::error::Error::AlreadyConnected);
        }

        log::info!("=== 开始连接哔哩哔哩直播 ===");
        
        // 验证并设置配置
        let config = if let Some(auth_data) = auth {
            let config = BilibiliConfig::from(auth_data);
            if config.id_code.is_empty() || config.access_key.is_empty() || config.access_secret.is_empty() {
                return Err(crate::error::Error::ApiError("认证信息不完整".to_string()));
            }
            config
        } else {
            return Err(crate::error::Error::ApiError("认证信息不能为空".to_string()));
        };

        self.config = Some(config.clone());
        
        // 获取WebSocket连接信息和认证体
        let (ws_url, auth_body, game_id) = self.get_websocket_info(&config).await?;
        
        // 连接WebSocket并完成认证
        let ws_stream = self.connect_and_auth(ws_url, auth_body).await?;
        
        // 启动消息处理任务
        self.start_tasks(ws_stream, game_id).await?;

        self.emit_event(EVENT_MESSAGE, &serde_json::json!({
            "type": "connected",
            "message": "连接成功"
        }))?;

        Ok(ConnectResponse {
            connected: true,
        })
    }

    async fn connect_and_auth(&self, ws_url: String, auth_body: String) -> Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>> {
        log::info!("正在连接WebSocket: {}", ws_url);
        let (mut ws_stream, _) = connect_async(&ws_url).await?;
        log::info!("WebSocket连接成功");

        // 发送认证包
        log::info!("正在发送认证信息...");
        let mut auth_proto = crate::desktop::Proto::new();
        auth_proto.body = auth_body.into_bytes();
        auth_proto.op = 7; // 认证操作码
        auth_proto.ver = 0; // 认证时使用版本0  
        auth_proto.seq = 0; // 序列号设为0
        let auth_packet = auth_proto.pack();

        ws_stream.send(Message::Binary(auth_packet.into())).await?;
        log::info!("认证包已发送，等待响应...");

        // 等待认证响应
        if let Some(msg) = ws_stream.next().await {
            match msg? {
                Message::Binary(data) => {
                    let mut response_proto = crate::desktop::Proto::new();
                    response_proto.unpack(&data)?;
                    
                    if let Ok(auth_result) = serde_json::from_slice::<serde_json::Value>(&response_proto.body) {
                        let code = auth_result.get("code").and_then(|v| v.as_i64()).unwrap_or(-1);
                        if code == 0 {
                            log::info!("认证成功！");
                            return Ok(ws_stream);
                        } else {
                            log::error!("认证失败: {:?}", auth_result);
                            return Err(crate::error::Error::ApiError(format!("认证失败: {:?}", auth_result)));
                        }
                    } else {
                        return Err(crate::error::Error::ApiError("认证响应格式错误".to_string()));
                    }
                }
                _ => {
                    log::warn!("收到非预期的认证响应消息类型");
                    return Err(crate::error::Error::ApiError("认证响应类型错误".to_string()));
                }
            }
        } else {
            return Err(crate::error::Error::ApiError("认证超时".to_string()));
        }
    }

    async fn get_websocket_info(&self, config: &BilibiliConfig) -> Result<(String, String, String)> {
        let url = format!("{}/v2/app/start", config.host);
        let request = AppStartRequest {
            code: config.id_code.clone(),
            app_id: config.app_id,
        };

        let body = serde_json::to_string(&request)?;
        let headers = Self::sign_static(config, &body)?;

        let response = self
            .client
            .post(&url)
            .headers(headers)
            .body(body)
            .send()
            .await?;

        let response_text = response.text().await?;
        let response_data: AppStartResponse = serde_json::from_str(&response_text)?;

        if response_data.code != 0 {
            return Err(crate::error::Error::ApiError(format!(
                "获取WebSocket信息失败: {}",
                response_data.message
            )));
        }

        let ws_url = response_data.data.websocket_info.wss_link[0].clone();
        let auth_body = response_data.data.websocket_info.auth_body;
        let game_id = response_data.data.game_info.game_id;

        Ok((ws_url, auth_body, game_id))
    }

    async fn start_tasks(
        &mut self,
        ws_stream: tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
        game_id: String,
    ) -> Result<()> {
        let (ws_sink, mut ws_stream) = ws_stream.split();
        
        // Create cancellation channel
        let (cancel_tx, _cancel_rx) = broadcast::channel(1);

        // Wrap ws_sink in Arc<Mutex>
        let ws_sink = Arc::new(Mutex::new(ws_sink));
        
        // Store connection data
        self.connection_data = Some(BilibiliConnectionData {
            game_id: game_id.clone(),
            heartbeat_cancel_tx: cancel_tx.clone(),
            ws_sink: ws_sink.clone(),
        });

        // Start message receiving task FIRST to handle auth response
        let mut cancel_rx_msg = cancel_tx.subscribe();
        let app_handle_msg = self.app_handle.clone();
        let ws_sink_for_heartbeat = ws_sink.clone();
        let cancel_tx_for_heartbeat = cancel_tx.clone();
        tokio::spawn(async move {
            let mut auth_success = false;
            loop {
                tokio::select! {
                    msg = ws_stream.next() => {
                        match msg {
                            Some(Ok(Message::Binary(data))) => {
                                if let Err(e) = Self::handle_message(&data, &app_handle_msg).await {
                                    log::error!("处理消息失败: {}", e);
                                    let _ = app_handle_msg.emit(EVENT_ERROR, &serde_json::json!({
                                        "type": "message_processing_failed",
                                        "message": e.to_string()
                                    }));
                                }
                                
                                // Check if this is an auth reply
                                if let Ok(proto) = {
                                    let mut p = crate::desktop::Proto::new();
                                    p.unpack(&data).map_err(|_| ()).and_then(|_| Ok(p))
                                } {
                                    if proto.op == 8 && !auth_success {
                                        // Auth reply received, now start heartbeat tasks
                                        auth_success = true;
                                        
                                        // Start WebSocket heartbeat task
                                        let ws_sink_hb = ws_sink_for_heartbeat.clone();
                                        let mut cancel_rx_ws_hb = cancel_tx_for_heartbeat.subscribe();
                                        let app_handle_ws_hb = app_handle_msg.clone();
                                        tokio::spawn(async move {
                                            // Wait a bit before starting heartbeat
                                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                                            let mut interval = tokio::time::interval(Duration::from_secs(30));
                                            loop {
                                                tokio::select! {
                                                    _ = interval.tick() => {
                                                        let mut proto = crate::desktop::Proto::new();
                                                        proto.op = 2;
                                                        let packet = proto.pack();

                                                        let mut sink = ws_sink_hb.lock().await;
                                                        if let Err(e) = sink.send(Message::Binary(packet.into())).await {
                                                            log::error!("发送WebSocket心跳失败: {}", e);
                                                            let _ = app_handle_ws_hb.emit(EVENT_ERROR, &serde_json::json!({
                                                                "type": "websocket_heartbeat_failed",
                                                                "message": e.to_string()
                                                            }));
                                                            break;
                                                        }
                                                        
                                                        // Emit heartbeat event
                                                        let heartbeat_info = HeartbeatInfo {
                                                            room_id: 0,
                                                            timestamp: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
                                                        };
                                                        let _ = app_handle_ws_hb.emit(EVENT_HEARTBEAT, &heartbeat_info);
                                                    }
                                                    _ = cancel_rx_ws_hb.recv() => {
                                                        log::info!("WebSocket心跳任务已停止");
                                                        break;
                                                    }
                                                }
                                            }
                                        });
                                    }
                                }
                            }
                            Some(Ok(Message::Close(_))) => {
                                log::info!("WebSocket连接关闭");
                                let _ = app_handle_msg.emit(EVENT_MESSAGE, &serde_json::json!({
                                    "type": "websocket_closed",
                                    "message": "WebSocket连接已关闭"
                                }));
                                break;
                            }
                            Some(Err(e)) => {
                                log::error!("WebSocket错误: {}", e);
                                let _ = app_handle_msg.emit(EVENT_ERROR, &serde_json::json!({
                                    "type": "websocket_error",
                                    "message": e.to_string()
                                }));
                                break;
                            }
                            None => {
                                log::info!("WebSocket连接结束");
                                let _ = app_handle_msg.emit(EVENT_MESSAGE, &serde_json::json!({
                                    "type": "websocket_ended",
                                    "message": "WebSocket连接已结束"
                                }));
                                break;
                            }
                            _ => {}
                        }
                    }
                    _ = cancel_rx_msg.recv() => {
                        log::info!("消息接收任务已停止");
                        break;
                    }
                }
            }
        });

        // Start application heartbeat task
        let client = self.client.clone();
        let config_clone = self.config.as_ref().unwrap().clone();
        let game_id_clone = game_id.clone();
        let mut cancel_rx_app = cancel_tx.subscribe();
        let app_handle_app = self.app_handle.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(20));
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        let heartbeat_req = HeartbeatRequest {
                            game_id: game_id_clone.clone(),
                        };

                        match Self::send_app_heartbeat(&client, &config_clone, &heartbeat_req).await {
                            Ok(_) => {
                                // App heartbeat success - no logging needed
                            }
                            Err(e) => {
                                log::error!("发送应用心跳失败: {}", e);
                                let _ = app_handle_app.emit(EVENT_ERROR, &serde_json::json!({
                                    "type": "app_heartbeat_failed",
                                    "message": e.to_string()
                                }));
                                break;
                            }
                        }
                    }
                    _ = cancel_rx_app.recv() => {
                        log::info!("应用心跳任务已停止");
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    async fn handle_message<T: tauri::Runtime>(
        data: &[u8],
        app_handle: &tauri::AppHandle<T>,
    ) -> Result<()> {
        let mut proto = crate::desktop::Proto::new();
        proto.unpack(data).map_err(|e| crate::error::Error::Custom(e))?;

        match proto.op {
            3 => {
                // Heartbeat reply - no action needed
            }
            8 => {
                // Authentication reply
                let body_str = proto
                    .get_body_string()
                    .map_err(|e| crate::error::Error::Custom(e))?;
                log::info!("认证回复: {}", body_str);
                let auth_resp: Value = serde_json::from_str(&body_str)?;
                if auth_resp["code"].as_i64() == Some(0) {
                    log::info!("认证成功");
                    let _ = app_handle.emit(EVENT_MESSAGE, &serde_json::json!({
                        "type": "authenticated",
                        "message": "认证成功"
                    }));
                } else {
                    log::error!("认证失败: {}", body_str);
                    let _ = app_handle.emit(EVENT_ERROR, &serde_json::json!({
                        "type": "authentication_failed",
                        "message": body_str
                    }));
                }
            }
            5 => {
                // Business message
                let body_str = proto
                    .get_body_string()
                    .map_err(|e| crate::error::Error::Custom(e))?;
                log::info!("收到业务消息: {}", body_str);

                // Parse as JSON and emit
                match serde_json::from_str::<Value>(&body_str) {
                    Ok(_json_value) => {
                        // 直接发送原始JSON字符串，前端会处理
                        let _ = app_handle.emit(EVENT_MESSAGE, body_str.clone());

                        // Log message type for debugging
                        if let Some(cmd) = _json_value.get("cmd").and_then(|v| v.as_str()) {
                            log::info!("收到消息类型: {}", cmd);
                        }
                    }
                    Err(e) => {
                        log::error!("JSON解析失败: {}, 原始数据: {}", e, body_str);
                        let _ = app_handle.emit(EVENT_ERROR, &serde_json::json!({
                            "type": "json_parse_failed",
                            "message": e.to_string(),
                            "raw_data": body_str
                        }));
                    }
                }
            }
            _ => {
                // Unknown operation code - ignored
            }
        }

        Ok(())
    }

    async fn send_app_heartbeat(
        client: &Client,
        config: &BilibiliConfig,
        request: &HeartbeatRequest,
    ) -> Result<()> {
        let url = format!("{}/v2/app/heartbeat", config.host);
        let body = serde_json::to_string(request)?;
        let headers = Self::sign_static(config, &body)?;

        let response = client.post(&url).headers(headers).body(body).send().await?;

        let response_text = response.text().await?;
        let response_data: Value = serde_json::from_str(&response_text)?;

        if response_data["code"].as_i64() != Some(0) {
            return Err(crate::error::Error::ApiError(format!(
                "应用心跳失败: {}",
                response_text
            )));
        }

        Ok(())
    }

    fn sign_static(
        config: &BilibiliConfig,
        params: &str,
    ) -> Result<reqwest::header::HeaderMap> {
        let mut headers = reqwest::header::HeaderMap::new();

        // Calculate MD5
        let digest = md5::compute(params);
        let md5_hex = format!("{:x}", digest);

        // Generate timestamp and nonce
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let nonce = rand::random::<u64>();

        // Build header map
        let mut header_map = HashMap::new();
        header_map.insert("x-bili-timestamp", timestamp.to_string());
        header_map.insert("x-bili-signature-method", "HMAC-SHA256".to_string());
        header_map.insert("x-bili-signature-nonce", nonce.to_string());
        header_map.insert("x-bili-accesskeyid", config.access_key.clone());
        header_map.insert("x-bili-signature-version", "1.0".to_string());
        header_map.insert("x-bili-content-md5", md5_hex.clone());

        // Sort and build signature string
        let mut sorted_keys: Vec<_> = header_map.keys().collect();
        sorted_keys.sort();

        let mut header_str = String::new();
        for key in sorted_keys {
            header_str.push_str(&format!("{}:{}\n", key, header_map[key]));
        }
        header_str = header_str.trim_end_matches('\n').to_string();

        // Generate HMAC-SHA256 signature
        let mut mac = HmacSha256::new_from_slice(config.access_secret.as_bytes())?;
        mac.update(header_str.as_bytes());
        let signature = hex::encode(mac.finalize().into_bytes());

        // Set HTTP headers
        headers.insert("x-bili-timestamp", timestamp.to_string().parse()?);
        headers.insert("x-bili-signature-method", "HMAC-SHA256".parse()?);
        headers.insert("x-bili-signature-nonce", nonce.to_string().parse()?);
        headers.insert("x-bili-accesskeyid", config.access_key.parse()?);
        headers.insert("x-bili-signature-version", "1.0".parse()?);
        headers.insert("x-bili-content-md5", md5_hex.parse()?);
        headers.insert("Authorization", signature.parse()?);
        headers.insert("Content-Type", "application/json".parse()?);
        headers.insert("Accept", "application/json".parse()?);

        Ok(headers)
    }

    pub async fn disconnect(&mut self) -> Result<()> {
        if self.connection_data.is_none() {
            return Err(crate::error::Error::NotConnected);
        }

        log::info!("=== 开始断开连接流程 ===");

        let connection_data = self.connection_data.take().unwrap();
        let config = self.config.as_ref().unwrap();

        // Stop heartbeat tasks
        log::info!("正在停止心跳任务...");
        let _ = connection_data.heartbeat_cancel_tx.send(());

        // Close WebSocket connection
        log::info!("正在关闭WebSocket连接...");
        let mut sink = connection_data.ws_sink.lock().await;
        if let Err(e) = sink.close().await {
            log::warn!("关闭WebSocket连接失败: {}", e);
        } else {
            log::info!("WebSocket连接已关闭");
        }

        // Close application connection
        log::info!("正在关闭应用连接...");
        let url = format!("{}/v2/app/end", config.host);
        let request = AppEndRequest {
            game_id: connection_data.game_id,
            app_id: config.app_id,
        };

        let body = serde_json::to_string(&request)?;
        let headers = Self::sign_static(config, &body)?;

        let response = self
            .client
            .post(&url)
            .headers(headers)
            .body(body)
            .send()
            .await?;

        let response_text = response.text().await?;
        log::info!("关闭应用成功: {}", response_text);

        self.emit_event(EVENT_MESSAGE, &serde_json::json!({
            "type": "disconnected",
            "message": "连接已断开"
        }))?;

        log::info!("=== 断开连接流程完成 ===");

        Ok(())
    }

    pub fn is_connected(&self) -> bool {
        self.connection_data.is_some()
    }

    pub fn status(&self) -> StatusResponse {
        StatusResponse {
            connected: self.is_connected(),
        }
    }

    fn emit_event<T: serde::Serialize>(&self, event: &str, payload: &T) -> Result<()> {
        self.app_handle.emit(event, payload).map_err(|e| {
            crate::error::Error::Custom(format!("Failed to emit event {}: {}", event, e))
        })?;
        Ok(())
    }
}