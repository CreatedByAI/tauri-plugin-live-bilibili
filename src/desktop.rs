use serde::de::DeserializeOwned;
use std::sync::Arc;
use tauri::{plugin::PluginApi, AppHandle, Runtime};
use tokio::sync::Mutex;

use crate::models::*;

mod bilibili;
mod proto;

pub use proto::Proto;
use bilibili::BilibiliClient;

pub fn init<R: Runtime, C: DeserializeOwned>(
  app: &AppHandle<R>,
  _api: PluginApi<R, C>,
) -> crate::Result<LiveBilibili<R>> {
  let client = Arc::new(Mutex::new(BilibiliClient::new(app.clone())));
  Ok(LiveBilibili {
    app: app.clone(),
    client,
  })
}

/// Access to the live-bilibili APIs.
pub struct LiveBilibili<R: Runtime> {
  pub(crate) app: AppHandle<R>,
  pub(crate) client: Arc<Mutex<BilibiliClient<R>>>,
}

impl<R: Runtime> LiveBilibili<R> {
  pub fn ping(&self, payload: PingRequest) -> crate::Result<PingResponse> {
    Ok(PingResponse {
      value: payload.value,
    })
  }

  pub async fn connect(&self, auth: Option<crate::models::ConnectAuth>) -> crate::Result<ConnectResponse> {
    let mut client = self.client.lock().await;
    client.connect(auth).await
  }

  pub async fn disconnect(&self) -> crate::Result<()> {
    let mut client = self.client.lock().await;
    client.disconnect().await
  }

  pub async fn status(&self) -> crate::Result<StatusResponse> {
    let client = self.client.lock().await;
    Ok(client.status())
  }
}

/// Simple facade to access from commands via State if needed
impl<R: Runtime> Clone for LiveBilibili<R> {
  fn clone(&self) -> Self {
    Self {
      app: self.app.clone(),
      client: self.client.clone(),
    }
  }
}

