use tauri::{AppHandle, command, Runtime};

use crate::models::*;
use crate::Result;
use crate::LiveBilibiliExt;

#[command]
pub(crate) async fn ping<R: Runtime>(
    app: AppHandle<R>,
    payload: PingRequest,
) -> Result<PingResponse> {
    app.live_bilibili().ping(payload)
}

#[command]
pub(crate) async fn connect<R: Runtime>(
    app: AppHandle<R>,
    payload: ConnectRequest,
) -> Result<ConnectResponse> {
    app.live_bilibili().connect(payload.auth).await
}

#[command]
pub(crate) async fn disconnect<R: Runtime>(
    app: AppHandle<R>,
) -> Result<()> {
    app.live_bilibili().disconnect().await
}

#[command]
pub(crate) async fn status<R: Runtime>(
    app: AppHandle<R>,
) -> Result<StatusResponse> {
    app.live_bilibili().status().await
}
