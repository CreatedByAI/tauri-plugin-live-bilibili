use tauri::{
  plugin::{Builder, TauriPlugin},
  Manager, Runtime,
};

pub use models::*;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

mod commands;
mod error;
mod models;

pub use error::{Error, Result};

#[cfg(desktop)]
use desktop::LiveBilibili;
#[cfg(mobile)]
use mobile::LiveBilibili;

/// Extensions to [`tauri::App`], [`tauri::AppHandle`] and [`tauri::Window`] to access the live-bilibili APIs.
pub trait LiveBilibiliExt<R: Runtime> {
  fn live_bilibili(&self) -> &LiveBilibili<R>;
}

impl<R: Runtime, T: Manager<R>> crate::LiveBilibiliExt<R> for T {
  fn live_bilibili(&self) -> &LiveBilibili<R> {
    self.state::<LiveBilibili<R>>().inner()
  }
}

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
  Builder::new("live-bilibili")
    .invoke_handler(tauri::generate_handler![
      commands::ping,
      commands::connect,
      commands::disconnect,
      commands::status
    ])
    .setup(|app, api| {
      #[cfg(mobile)]
      let live_bilibili = mobile::init(app, api)?;
      #[cfg(desktop)]
      let live_bilibili = desktop::init(app, api)?;
      app.manage(live_bilibili);
      Ok(())
    })
    .build()
}
