//! Plugin capture Si Pindel.
//!
//! Android:
//! - `ShareActivity` menerima teks/link dari share sheet aplikasi lain
//!   (YouTube, Instagram, TikTok, Telegram, WhatsApp, browser), menyimpannya
//!   sementara, lalu membuka Si Pindel. JS mengambilnya lewat `get_pending_shares`
//!   dan juga menerima event `share`.
//! - `BubbleService` menampilkan gelembung mengambang di atas aplikasi lain
//!   (SYSTEM_ALERT_WINDOW). Tidak membaca layar, tidak pakai AccessibilityService,
//!   dan otomatis sembunyi saat mode hemat baterai aktif.
//!
//! Desktop: semua perintah aman dipanggil dan mengembalikan nilai kosong.

use serde_json::Value;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

mod commands;
mod error;

pub use error::{Error, Result};

#[cfg(desktop)]
use desktop::Capture;
#[cfg(mobile)]
use mobile::Capture;

pub trait CaptureExt<R: Runtime> {
    fn capture(&self) -> &Capture<R>;
}

impl<R: Runtime, T: Manager<R>> CaptureExt<R> for T {
    fn capture(&self) -> &Capture<R> {
        self.state::<Capture<R>>().inner()
    }
}

pub(crate) fn empty() -> Value {
    Value::Object(Default::default())
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("capture")
        .invoke_handler(tauri::generate_handler![
            commands::get_pending_shares,
            commands::overlay_status,
            commands::request_overlay_permission,
            commands::start_bubble,
            commands::stop_bubble,
            commands::safe_area,
            commands::install_update,
        ])
        .setup(|app, api| {
            #[cfg(mobile)]
            let capture = mobile::init(app, api)?;
            #[cfg(desktop)]
            let capture = desktop::init(app, api)?;
            app.manage(capture);
            Ok(())
        })
        .build()
}
