use serde_json::Value;
use tauri::{command, AppHandle, Runtime};

use crate::{CaptureExt, Result};

#[command]
pub(crate) async fn get_pending_shares<R: Runtime>(app: AppHandle<R>) -> Result<Value> {
    app.capture().call("getPendingShares")
}

#[command]
pub(crate) async fn overlay_status<R: Runtime>(app: AppHandle<R>) -> Result<Value> {
    app.capture().call("overlayStatus")
}

#[command]
pub(crate) async fn request_overlay_permission<R: Runtime>(app: AppHandle<R>) -> Result<Value> {
    app.capture().call("requestOverlayPermission")
}

#[command]
pub(crate) async fn start_bubble<R: Runtime>(app: AppHandle<R>) -> Result<Value> {
    app.capture().call("startBubble")
}

#[command]
pub(crate) async fn stop_bubble<R: Runtime>(app: AppHandle<R>) -> Result<Value> {
    app.capture().call("stopBubble")
}

#[command]
pub(crate) async fn safe_area<R: Runtime>(app: AppHandle<R>) -> Result<Value> {
    app.capture().call("safeArea")
}

#[command]
pub(crate) async fn install_update<R: Runtime>(app: AppHandle<R>, url: String) -> Result<Value> {
    app.capture().call_with("installUpdate", serde_json::json!({ "url": url }))
}
