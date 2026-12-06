//! Si Pindel (Simpenan Piandel): second brain lokal dengan metode CODE + PARA.

mod db;
mod error;
mod meta;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

use db::{Container, Highlight, Item, ItemFilter, ItemPatch, Output, Rule, Stats};
use error::{Error, Result};

pub struct AppState {
    db: Mutex<Connection>,
    data_dir: PathBuf,
    http: reqwest::Client,
}

impl AppState {
    fn thumbs_dir(&self) -> PathBuf {
        self.data_dir.join("thumbs")
    }
    fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self.db.lock().map_err(|_| Error::Msg("database terkunci".into()))?;
        f(&conn)
    }
}

type S<'a> = State<'a, AppState>;

// ---------------------------------------------------------------------------
// Capture
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct CaptureInput {
    /// Teks bebas: link, teks share dari aplikasi lain, atau ide.
    text: String,
    /// Catatan tambahan dari user.
    note: Option<String>,
    /// "link" | "note" | "idea". Kalau kosong ditebak dari isi teks.
    kind: Option<String>,
    container_id: Option<i64>,
    tags: Option<Vec<String>>,
}

#[derive(Serialize)]
pub struct CaptureResult {
    item: Item,
    duplicate: bool,
}

#[tauri::command]
async fn capture(app: AppHandle, state: S<'_>, input: CaptureInput) -> Result<CaptureResult> {
    let parsed = meta::parse_shared_text(&input.text);
    let extra_note = input.note.unwrap_or_default();
    let note = [parsed.rest.trim(), extra_note.trim()]
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n\n");

    let (item, duplicate, fetch) = state.with_db(|conn| {
        if let Some(url) = parsed.url.as_deref().map(meta::normalize_url) {
            if let Some(existing) = db::find_by_url(conn, &url)? {
                // Link yang sama: tambahkan catatan baru, jangan buat item ganda.
                let item = if note.is_empty() {
                    existing
                } else {
                    let merged = if existing.note.is_empty() { note.clone() } else { format!("{}\n\n{}", existing.note, note) };
                    db::update_item(conn, existing.id, &ItemPatch { note: Some(merged), ..Default::default() })?
                };
                return Ok((item, true, false));
            }
            let fetch = db::get_setting_bool(conn, "fetch_meta", true);
            let item = db::insert_item(
                conn,
                &db::NewItem {
                    kind: "link".into(),
                    url: Some(url.clone()),
                    title: String::new(),
                    note,
                    source: meta::detect_source(&url).into(),
                    site: meta::host_of(&url),
                    meta_status: if fetch { "pending".into() } else { "none".into() },
                },
            )?;
            Ok((item, false, fetch))
        } else {
            if note.trim().is_empty() {
                return Err(Error::Msg("isi dulu link atau catatannya".into()));
            }
            let first_line = note.lines().next().unwrap_or("").chars().take(80).collect::<String>();
            let item = db::insert_item(
                conn,
                &db::NewItem {
                    kind: input.kind.clone().filter(|k| k == "idea" || k == "note").unwrap_or_else(|| "note".into()),
                    url: None,
                    title: first_line,
                    note,
                    source: "manual".into(),
                    site: String::new(),
                    meta_status: "none".into(),
                },
            )?;
            Ok((item, false, false))
        }
    })?;

    // Penempatan langsung (mis. capture dari halaman project) + tag manual.
    let item = if input.container_id.is_some() || input.tags.as_ref().map(|t| !t.is_empty()).unwrap_or(false) {
        state.with_db(|conn| {
            let mut tags = item.tags.clone();
            tags.extend(input.tags.clone().unwrap_or_default());
            db::update_item(
                conn,
                item.id,
                &ItemPatch {
                    container_id: input.container_id.map(Some),
                    tags: Some(tags),
                    ..Default::default()
                },
            )
        })?
    } else {
        item
    };

    if fetch {
        spawn_meta_fetch(app, item.id);
    }
    Ok(CaptureResult { item, duplicate })
}

/// Ambil metadata di belakang layar; UI langsung dapat item, lalu event `item-updated`.
fn spawn_meta_fetch(app: AppHandle, id: i64) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok((url, want_thumb)) = state.with_db(|c| {
            let it = db::get_item(c, id)?;
            Ok((it.url.unwrap_or_default(), db::get_setting_bool(c, "fetch_thumbnail", true)))
        }) else {
            return;
        };
        let result = meta::fetch_meta(&state.http, &url).await;
        let update = match result {
            Ok(m) => {
                let mut thumb = None;
                if want_thumb {
                    if let Some(img) = m.image.as_deref() {
                        let dir = state.thumbs_dir();
                        let _ = std::fs::create_dir_all(&dir);
                        let name = format!("{id}.jpg");
                        if meta::save_thumbnail(&state.http, img, &dir.join(&name)).await.is_ok() {
                            thumb = Some(name);
                        }
                    }
                }
                db::MetaUpdate {
                    title: m.title,
                    description: m.description,
                    site: m.site,
                    author: m.author,
                    thumb,
                    status: "ok".into(),
                }
            }
            Err(e) => {
                eprintln!("[si-pindel] metadata gagal untuk {url}: {e:?}");
                db::MetaUpdate { status: "failed".into(), ..Default::default() }
            }
        };
        if let Ok(item) = state.with_db(|c| db::apply_meta(c, id, &update)) {
            let _ = app.emit("item-updated", item);
        }
    });
}

#[tauri::command]
async fn refetch_meta(app: AppHandle, state: S<'_>, id: i64) -> Result<Item> {
    let item = state.with_db(|c| {
        c.execute("UPDATE items SET meta_status='pending' WHERE id=?1", [id])?;
        db::get_item(c, id)
    })?;
    if item.url.is_some() {
        spawn_meta_fetch(app, id);
    }
    Ok(item)
}

// ---------------------------------------------------------------------------
// Items
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_items(state: S, filter: Option<ItemFilter>) -> Result<Vec<Item>> {
    state.with_db(|c| db::list_items(c, &filter.unwrap_or_default()))
}

#[tauri::command]
fn get_item(state: S, id: i64) -> Result<Item> {
    state.with_db(|c| db::get_item(c, id))
}

#[tauri::command]
fn update_item(state: S, id: i64, patch: ItemPatch) -> Result<Item> {
    state.with_db(|c| db::update_item(c, id, &patch))
}

#[tauri::command]
fn delete_item(state: S, id: i64) -> Result<()> {
    let thumb = state.with_db(|c| db::delete_item(c, id))?;
    if let Some(t) = thumb {
        let _ = std::fs::remove_file(state.thumbs_dir().join(t));
    }
    Ok(())
}

#[tauri::command]
fn list_tags(state: S) -> Result<Vec<(String, i64)>> {
    state.with_db(db::list_tags)
}

// ---------------------------------------------------------------------------
// Containers (PARA)
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_containers(state: S, include_archived: Option<bool>) -> Result<Vec<Container>> {
    state.with_db(|c| db::list_containers(c, include_archived.unwrap_or(true)))
}

#[tauri::command]
fn create_container(state: S, kind: String, name: String, description: Option<String>, due_date: Option<String>) -> Result<Container> {
    if !matches!(kind.as_str(), "project" | "area" | "resource") {
        return Err(Error::Msg("jenis harus project, area, atau resource".into()));
    }
    if name.trim().is_empty() {
        return Err(Error::Msg("nama tidak boleh kosong".into()));
    }
    state.with_db(|c| db::create_container(c, &kind, &name, description.as_deref().unwrap_or(""), due_date.as_deref().filter(|d| !d.is_empty())))
}

#[derive(Deserialize)]
pub struct ContainerPatch {
    kind: Option<String>,
    name: Option<String>,
    description: Option<String>,
    due_date: Option<String>,
    archived: Option<bool>,
}

#[tauri::command]
fn update_container(state: S, id: i64, patch: ContainerPatch) -> Result<Container> {
    state.with_db(|c| {
        db::update_container(
            c,
            id,
            patch.kind.as_deref(),
            patch.name.as_deref(),
            patch.description.as_deref(),
            patch.due_date.as_deref().map(|d| if d.is_empty() { None } else { Some(d) }),
            patch.archived,
        )
    })
}

#[tauri::command]
fn delete_container(state: S, id: i64) -> Result<()> {
    state.with_db(|c| db::delete_container(c, id))
}

// ---------------------------------------------------------------------------
// Distill
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_highlights(state: S, item_id: i64) -> Result<Vec<Highlight>> {
    state.with_db(|c| db::list_highlights(c, item_id))
}

#[tauri::command]
fn add_highlight(state: S, item_id: i64, text: String) -> Result<Vec<Highlight>> {
    if text.trim().is_empty() {
        return Err(Error::Msg("highlight kosong".into()));
    }
    state.with_db(|c| db::add_highlight(c, item_id, &text))
}

#[tauri::command]
fn set_highlight_level(state: S, id: i64, level: i64) -> Result<Vec<Highlight>> {
    state.with_db(|c| db::set_highlight_level(c, id, level))
}

#[tauri::command]
fn delete_highlight(state: S, id: i64) -> Result<Vec<Highlight>> {
    state.with_db(|c| db::delete_highlight(c, id))
}

// ---------------------------------------------------------------------------
// Express
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_outputs(state: S) -> Result<Vec<Output>> {
    state.with_db(db::list_outputs)
}

#[derive(Deserialize)]
pub struct OutputInput {
    id: Option<i64>,
    title: String,
    body: String,
    status: Option<String>,
    container_id: Option<i64>,
    item_ids: Vec<i64>,
}

#[tauri::command]
fn save_output(state: S, output: OutputInput) -> Result<Output> {
    let title = if output.title.trim().is_empty() { "Tanpa judul".to_string() } else { output.title };
    let status = output.status.unwrap_or_else(|| "draft".into());
    state.with_db(|c| db::save_output(c, output.id, &title, &output.body, &status, output.container_id, &output.item_ids))
}

#[tauri::command]
fn delete_output(state: S, id: i64) -> Result<()> {
    state.with_db(|c| db::delete_output(c, id))
}

// ---------------------------------------------------------------------------
// Rules, settings, stats, export
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_rules(state: S) -> Result<Vec<Rule>> {
    state.with_db(db::list_rules)
}

#[tauri::command]
fn create_rule(state: S, field: String, pattern: String, container_id: Option<i64>, tag: Option<String>) -> Result<Rule> {
    if !matches!(field.as_str(), "domain" | "keyword" | "source") || pattern.trim().is_empty() {
        return Err(Error::Msg("aturan tidak valid".into()));
    }
    if container_id.is_none() && tag.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(Error::Msg("pilih tujuan atau isi tag".into()));
    }
    state.with_db(|c| db::create_rule(c, &field, &pattern, container_id, tag.as_deref()))
}

#[tauri::command]
fn delete_rule(state: S, id: i64) -> Result<()> {
    state.with_db(|c| db::delete_rule(c, id))
}

#[tauri::command]
fn get_settings(state: S) -> Result<serde_json::Map<String, serde_json::Value>> {
    state.with_db(db::get_settings)
}

#[tauri::command]
fn set_setting(state: S, key: String, value: serde_json::Value) -> Result<()> {
    state.with_db(|c| db::set_setting(c, &key, &value))
}

#[tauri::command]
fn stats(state: S) -> Result<Stats> {
    state.with_db(db::stats)
}

#[derive(Serialize)]
struct AppInfo {
    data_dir: String,
    thumbs_dir: String,
    platform: &'static str,
    version: &'static str,
}

#[tauri::command]
fn app_info(state: S) -> AppInfo {
    AppInfo {
        data_dir: state.data_dir.to_string_lossy().into(),
        thumbs_dir: state.thumbs_dir().to_string_lossy().into(),
        platform: if cfg!(target_os = "android") {
            "android"
        } else if cfg!(target_os = "ios") {
            "ios"
        } else {
            "desktop"
        },
        version: env!("CARGO_PKG_VERSION"),
    }
}

/// Tulis backup JSON. Desktop: folder Downloads. Android: folder data aplikasi
/// (isi JSON juga dikembalikan supaya bisa disalin/dibagikan dari UI).
#[derive(Serialize)]
struct ExportResult {
    path: String,
    json: String,
}

#[tauri::command]
fn export_json(app: AppHandle, state: S) -> Result<ExportResult> {
    let data = state.with_db(db::export_all)?;
    let json = serde_json::to_string_pretty(&data)?;
    let dir = app
        .path()
        .download_dir()
        .ok()
        .filter(|d| cfg!(not(mobile)) && d.exists())
        .unwrap_or_else(|| state.data_dir.join("exports"));
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("si-pindel-backup-{}.json", db::now()));
    std::fs::write(&path, &json)?;
    Ok(ExportResult { path: path.to_string_lossy().into(), json })
}

// ---------------------------------------------------------------------------
// Desktop: global hotkey, jendela tangkap cepat, tray
// ---------------------------------------------------------------------------

#[cfg(desktop)]
mod desktop {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
        AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder,
    };
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

    pub const HOTKEY_LABEL: &str = "Ctrl+Shift+Space";

    pub fn show_quick(app: &AppHandle) {
        let win = match app.get_webview_window("quick") {
            Some(w) => w,
            None => match WebviewWindowBuilder::new(app, "quick", WebviewUrl::App("index.html#/quick".into()))
                .title("Tangkap cepat · Si Pindel")
                .inner_size(480.0, 340.0)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .center()
                .visible(false)
                .build()
            {
                Ok(w) => w,
                Err(_) => return,
            },
        };
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.emit("quick-open", ());
    }

    pub fn show_main(app: &AppHandle) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }

    pub fn setup(app: &tauri::App) -> tauri::Result<()> {
        let handle = app.handle().clone();

        // Ctrl+Shift+Space (Cmd+Shift+Space di macOS) membuka jendela tangkap cepat.
        #[cfg(target_os = "macos")]
        let mods = Modifiers::SUPER | Modifiers::SHIFT;
        #[cfg(not(target_os = "macos"))]
        let mods = Modifiers::CONTROL | Modifiers::SHIFT;
        let hotkey = Shortcut::new(Some(mods), Code::Space);
        handle.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
                    if sc == &hotkey && ev.state() == ShortcutState::Pressed {
                        show_quick(app);
                    }
                })
                .build(),
        )?;
        if let Err(e) = handle.global_shortcut().register(hotkey) {
            eprintln!("hotkey tidak bisa didaftarkan: {e}");
        }

        // Tray: aplikasi tetap hidup saat jendela ditutup supaya hotkey tetap jalan.
        let open = MenuItem::with_id(app, "open", "Buka Si Pindel", true, None::<&str>)?;
        let quick = MenuItem::with_id(app, "quick", format!("Tangkap cepat ({HOTKEY_LABEL})"), true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quick, &quit])?;
        let mut tray = TrayIconBuilder::with_id("main")
            .tooltip("Si Pindel")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, ev| match ev.id().as_ref() {
                "open" => show_main(app),
                "quick" => show_quick(app),
                "quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, ev| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                    show_main(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        tray.build(app)?;
        Ok(())
    }
}

#[tauri::command]
fn show_quick_capture(_app: AppHandle) {
    #[cfg(desktop)]
    desktop::show_quick(&_app);
}

#[tauri::command]
fn hotkey_label() -> Option<&'static str> {
    #[cfg(desktop)]
    {
        Some(if cfg!(target_os = "macos") { "Cmd+Shift+Space" } else { desktop::HOTKEY_LABEL })
    }
    #[cfg(not(desktop))]
    {
        None
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_capture::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(data_dir.join("thumbs"))?;
            let conn = db::open(&data_dir.join("si-pindel.db")).map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            app.manage(AppState {
                db: Mutex::new(conn),
                data_dir,
                http: meta::client().map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?,
            });
            #[cfg(desktop)]
            desktop::setup(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Desktop: tutup jendela = sembunyikan ke tray (hotkey tetap aktif).
            #[cfg(desktop)]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
            #[cfg(not(desktop))]
            let _ = (window, event);
        })
        .invoke_handler(tauri::generate_handler![
            capture,
            refetch_meta,
            list_items,
            get_item,
            update_item,
            delete_item,
            list_tags,
            list_containers,
            create_container,
            update_container,
            delete_container,
            list_highlights,
            add_highlight,
            set_highlight_level,
            delete_highlight,
            list_outputs,
            save_output,
            delete_output,
            list_rules,
            create_rule,
            delete_rule,
            get_settings,
            set_setting,
            stats,
            app_info,
            export_json,
            show_quick_capture,
            hotkey_label,
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan Si Pindel");
}
