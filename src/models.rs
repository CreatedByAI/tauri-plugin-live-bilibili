use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingRequest {
  pub value: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResponse {
  pub value: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
  #[serde(default)]
  pub auth: Option<ConnectAuth>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectResponse {
  pub connected: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusResponse {
  pub connected: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectAuth {
  /// 业务侧用于获取 token 的参数（如有独立鉴权服务）
  pub id_code: Option<String>,
  pub app_id: Option<String>,
  pub access_key: Option<String>,
  pub access_secret: Option<String>,
  /// B站开放平台 API 地址，默认 https://live-open.biliapi.com
  pub host: Option<String>,
}

// Event names
pub const EVENT_MESSAGE: &str = "live-bilibili://message";
pub const EVENT_HEARTBEAT: &str = "live-bilibili://heartbeat";
pub const EVENT_ERROR: &str = "live-bilibili://error";

// API data structures based on reference implementation
#[derive(Debug, Clone)]
pub struct BilibiliConfig {
    pub id_code: String,
    pub app_id: u64,
    pub access_key: String,
    pub access_secret: String,
    pub host: String,
}

impl From<ConnectAuth> for BilibiliConfig {
    fn from(auth: ConnectAuth) -> Self {
        Self {
            id_code: auth.id_code.unwrap_or_default(),
            app_id: auth.app_id.unwrap_or_default().parse().unwrap_or(0),
            access_key: auth.access_key.unwrap_or_default(),
            access_secret: auth.access_secret.unwrap_or_default(),
            host: auth.host.unwrap_or_else(|| "https://live-open.biliapi.com".to_string()),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppStartRequest {
    pub code: String,
    pub app_id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppStartResponse {
    pub code: i32,
    pub message: String,
    pub data: AppStartData,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppStartData {
    pub game_info: GameInfo,
    pub websocket_info: WebSocketInfo,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GameInfo {
    pub game_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WebSocketInfo {
    pub wss_link: Vec<String>,
    pub auth_body: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HeartbeatRequest {
    pub game_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppEndRequest {
    pub game_id: String,
    pub app_id: u64,
}
