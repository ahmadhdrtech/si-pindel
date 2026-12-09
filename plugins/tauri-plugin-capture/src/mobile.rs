use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::{
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> crate::Result<Capture<R>> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin("com.sipindel.capture", "CapturePlugin")?;
    #[cfg(target_os = "ios")]
    let handle: PluginHandle<R> = {
        let _ = api;
        return Err(crate::Error::Unsupported);
    };
    Ok(Capture(handle))
}

pub struct Capture<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Capture<R> {
    pub fn call(&self, method: &str) -> crate::Result<Value> {
        self.call_with(method, crate::empty())
    }

    pub fn call_with(&self, method: &str, args: Value) -> crate::Result<Value> {
        self.0.run_mobile_plugin::<Value>(method, args).map_err(Into::into)
    }
}
