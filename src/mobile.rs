use serde::de::DeserializeOwned;
use tauri::{
  plugin::{PluginApi, PluginHandle},
  AppHandle, Runtime,
};

use crate::models::*;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_live_bilibili);

// initializes the Kotlin or Swift plugin classes
pub fn init<R: Runtime, C: DeserializeOwned>(
  _app: &AppHandle<R>,
  api: PluginApi<R, C>,
) -> crate::Result<LiveBilibili<R>> {
  #[cfg(target_os = "android")]
  let handle = api.register_android_plugin("", "ExamplePlugin")?;
  #[cfg(target_os = "ios")]
  let handle = api.register_ios_plugin(init_plugin_live_bilibili)?;
  Ok(LiveBilibili(handle))
}

/// Access to the live-bilibili APIs.
pub struct LiveBilibili<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> LiveBilibili<R> {
  pub fn ping(&self, payload: PingRequest) -> crate::Result<PingResponse> {
    self
      .0
      .run_mobile_plugin("ping", payload)
      .map_err(Into::into)
  }

  pub async fn connect(&self, _auth: Option<ConnectAuth>) -> crate::Result<ConnectResponse> {
    // Mobile implementation not supported yet
    Err(crate::error::Error::Custom("移动端暂不支持直播连接功能".to_string()))
  }

  pub async fn disconnect(&self) -> crate::Result<()> {
    // Mobile implementation not supported yet
    Err(crate::error::Error::Custom("移动端暂不支持直播连接功能".to_string()))
  }

  pub async fn status(&self) -> crate::Result<StatusResponse> {
    Ok(StatusResponse { connected: false })
  }
}
