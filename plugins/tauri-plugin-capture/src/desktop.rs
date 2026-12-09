use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use tauri::{plugin::PluginApi, AppHandle, Runtime};

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Capture<R>> {
    Ok(Capture(app.clone()))
}

pub struct Capture<R: Runtime>(#[allow(dead_code)] AppHandle<R>);

impl<R: Runtime> Capture<R> {
    pub fn call_with(&self, method: &str, _args: Value) -> crate::Result<Value> {
        self.call(method)
    }

    pub fn call(&self, method: &str) -> crate::Result<Value> {
        Ok(match method {
            "getPendingShares" => json!({ "shares": [] }),
            "overlayStatus" => json!({ "supported": false, "granted": false, "running": false }),
            "safeArea" => json!({ "top": 0, "bottom": 0 }),
            "installUpdate" => json!({ "status": "unsupported" }),
            _ => crate::empty(),
        })
    }
}
