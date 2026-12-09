const COMMANDS: &[&str] = &[
    "get_pending_shares",
    "overlay_status",
    "request_overlay_permission",
    "start_bubble",
    "stop_bubble",
    "safe_area",
    "install_update",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).android_path("android").build();
}
