//! Si Pindel (Simpenan Piandel): second brain lokal dengan metode CODE + PARA.

mod db;
mod error;
mod meta;
mod update;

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
    fn attachments_dir(&self) -> PathBuf {
        self.data_dir.join("attachments")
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
        let saved_thumb = update.thumb.is_some();
        if let Ok(item) = state.with_db(|c| db::apply_meta(c, id, &update)) {
            let _ = app.emit("item-updated", item);
        }
        if saved_thumb {
            enforce_thumb_cache(&state);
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
fn get_item(state: S, id: i64, open: Option<bool>) -> Result<Item> {
    state.with_db(|c| {
        if open.unwrap_or(false) {
            db::touch_thumb(c, id)?;
        }
        db::get_item(c, id)
    })
}

#[tauri::command]
fn suggest_containers(state: S, item_id: i64) -> Result<Vec<db::Suggestion>> {
    state.with_db(|c| db::suggest_containers(c, item_id, 3))
}

#[tauri::command]
fn related_items(state: S, item_id: i64) -> Result<Vec<Item>> {
    state.with_db(|c| db::related_items(c, item_id, 6))
}

#[tauri::command]
fn link_item(state: S, item_id: i64, container_id: i64) -> Result<Item> {
    state.with_db(|c| db::link_item(c, item_id, container_id))
}

#[tauri::command]
fn unlink_item(state: S, item_id: i64, container_id: i64) -> Result<Item> {
    state.with_db(|c| db::unlink_item(c, item_id, container_id))
}

/// Coba lagi ambil info link yang tertunda/gagal (mis. disimpan saat offline).
#[tauri::command]
fn retry_pending_meta(app: AppHandle, state: S) -> Result<usize> {
    if !state.with_db(|c| Ok(db::get_setting_bool(c, "fetch_meta", true)))? {
        return Ok(0);
    }
    let ids = state.with_db(|c| db::items_needing_meta(c, 20))?;
    for id in &ids {
        spawn_meta_fetch(app.clone(), *id);
    }
    Ok(ids.len())
}

// ---------------------------------------------------------------------------
// Lampiran: screenshot/foto dan voice note
// ---------------------------------------------------------------------------

/// Body mentah = isi file. Header: `x-item-id`, `x-kind` (image|audio), `x-ext`.
#[tauri::command]
async fn attach_file(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<Item> {
    let state = app.state::<AppState>();
    let header = |k: &str| request.headers().get(k).and_then(|v| v.to_str().ok()).map(str::to_string);
    let item_id: i64 = header("x-item-id").and_then(|v| v.parse().ok()).ok_or_else(|| Error::Msg("item tidak dikenal".into()))?;
    let kind = header("x-kind").unwrap_or_default();
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(Error::Msg("file kosong".into()));
    };
    if bytes.is_empty() || bytes.len() > 25_000_000 {
        return Err(Error::Msg("ukuran file tidak didukung (maks 25 MB)".into()));
    }
    let dir = state.attachments_dir();
    std::fs::create_dir_all(&dir)?;
    let stamp = db::now();
    let (file, kind) = match kind.as_str() {
        "image" => {
            let name = format!("{item_id}-{stamp}.jpg");
            let (bytes, out, thumb_out) = (bytes.clone(), dir.join(&name), state.thumbs_dir().join(format!("{item_id}.jpg")));
            let has_thumb = state.with_db(|c| Ok(db::get_item(c, item_id)?.thumb.is_some()))?;
            tauri::async_runtime::spawn_blocking(move || -> Result<()> {
                meta::encode_image_max(&bytes, &out, 1600, 80)?;
                if !has_thumb {
                    meta::encode_thumbnail(&bytes, &thumb_out)?;
                }
                Ok(())
            })
            .await
            .map_err(|e| Error::Msg(e.to_string()))??;
            if !has_thumb {
                state.with_db(|c| db::set_thumb(c, item_id, Some(&format!("{item_id}.jpg"))))?;
            }
            (name, "image")
        }
        "audio" => {
            let ext = header("x-ext").filter(|e| matches!(e.as_str(), "webm" | "ogg" | "m4a" | "mp4" | "aac" | "wav")).unwrap_or_else(|| "webm".into());
            let name = format!("{item_id}-{stamp}.{ext}");
            std::fs::write(dir.join(&name), bytes)?;
            (name, "audio")
        }
        _ => return Err(Error::Msg("jenis lampiran harus image atau audio".into())),
    };
    let old = state.with_db(|c| db::set_attachment(c, item_id, Some(&file), Some(kind)))?;
    if let Some(old) = old {
        let _ = std::fs::remove_file(dir.join(old));
    }
    let item = state.with_db(|c| db::get_item(c, item_id))?;
    let _ = app.emit("item-updated", item.clone());
    Ok(item)
}

#[tauri::command]
fn remove_attachment(state: S, item_id: i64) -> Result<Item> {
    let old = state.with_db(|c| db::set_attachment(c, item_id, None, None))?;
    if let Some(old) = old {
        let _ = std::fs::remove_file(state.attachments_dir().join(old));
    }
    state.with_db(|c| db::get_item(c, item_id))
}

/// Batasi total ukuran folder thumbnail (default 200 MB). Kalau lewat batas,
/// hapus thumbnail yang paling lama tidak dibuka sampai di bawah 90% batas.
/// Link dan catatannya tetap aman.
fn enforce_thumb_cache(state: &AppState) -> usize {
    let limit_mb = state
        .with_db(|c| Ok(db::get_settings(c)?.get("thumb_cache_mb").and_then(|v| v.as_i64()).unwrap_or(200)))
        .unwrap_or(200)
        .clamp(10, 10_000);
    let limit = (limit_mb as u64) * 1024 * 1024;
    let dir = state.thumbs_dir();
    let size_of = |name: &str| std::fs::metadata(dir.join(name)).map(|m| m.len()).unwrap_or(0);
    let Ok(entries) = std::fs::read_dir(&dir) else { return 0 };
    let mut total: u64 = entries.filter_map(|e| e.ok()?.metadata().ok()).map(|m| m.len()).sum();
    if total <= limit {
        return 0;
    }
    let target = limit / 10 * 9;
    let Ok(oldest) = state.with_db(db::thumbs_oldest_first) else { return 0 };
    let mut removed = 0;
    for (id, name) in oldest {
        if total <= target {
            break;
        }
        let sz = size_of(&name);
        if std::fs::remove_file(dir.join(&name)).is_ok() {
            total = total.saturating_sub(sz);
            removed += 1;
            let _ = state.with_db(|c| db::set_thumb(c, id, None));
        }
    }
    removed
}

#[tauri::command]
fn cache_info(state: S) -> Result<serde_json::Value> {
    let sum = |d: PathBuf| -> (u64, usize) {
        std::fs::read_dir(d)
            .map(|it| it.filter_map(|e| e.ok()?.metadata().ok()).fold((0, 0), |(s, n), m| (s + m.len(), n + 1)))
            .unwrap_or((0, 0))
    };
    let (tb, tn) = sum(state.thumbs_dir());
    let (ab, an) = sum(state.attachments_dir());
    let removed = enforce_thumb_cache(&state);
    Ok(serde_json::json!({ "thumbs_bytes": tb, "thumbs": tn, "attachments_bytes": ab, "attachments": an, "removed": removed }))
}

#[tauri::command]
fn update_item(state: S, id: i64, patch: ItemPatch) -> Result<Item> {
    state.with_db(|c| db::update_item(c, id, &patch))
}

#[tauri::command]
fn delete_item(state: S, id: i64) -> Result<()> {
    let attachment = state.with_db(|c| Ok(db::get_item(c, id)?.attachment))?;
    if let Some(a) = attachment {
        let _ = std::fs::remove_file(state.attachments_dir().join(a));
    }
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
    /// `null` = lepas dari Area.
    #[serde(default, deserialize_with = "db::double_option")]
    area_id: Option<Option<i64>>,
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
            patch.area_id,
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
    attachments_dir: String,
    platform: &'static str,
    version: &'static str,
    build: Option<u64>,
    channel: &'static str,
}

#[tauri::command]
fn app_info(state: S) -> AppInfo {
    AppInfo {
        data_dir: state.data_dir.to_string_lossy().into(),
        thumbs_dir: state.thumbs_dir().to_string_lossy().into(),
        attachments_dir: state.attachments_dir().to_string_lossy().into(),
        platform: if cfg!(target_os = "android") {
            "android"
        } else if cfg!(target_os = "ios") {
            "ios"
        } else {
            "desktop"
        },
        version: env!("CARGO_PKG_VERSION"),
        build: update::current_build(),
        channel: update::current_channel(),
    }
}

/// Desktop: unduh installer rilis baru lalu jalankan. Installer memasang di atas
/// versi lama (data di folder app tidak tersentuh). Windows: app ditutup supaya
/// installer bisa mengganti file.
#[cfg(desktop)]
#[tauri::command]
async fn install_update_desktop(app: AppHandle, url: String) -> Result<String> {
    let lower = url.to_lowercase();
    if !(lower.ends_with(".exe") || lower.ends_with(".msi") || lower.ends_with(".dmg") || lower.ends_with(".deb")) {
        return Err(Error::Msg("Untuk sistem ini, unduh manual dari halaman rilis".into()));
    }
    let a = app.clone();
    let path = update::download_installer(&url, move |done, total| {
        let _ = a.emit("update-progress", serde_json::json!({ "done": done, "total": total.map(|t| t as i64).unwrap_or(-1) }));
    })
    .await?;
    tauri_plugin_opener::open_path(path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| Error::Msg(format!("Gagal membuka installer: {e}")))?;
    if cfg!(target_os = "windows") {
        let a = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio_sleep(1500).await;
            a.exit(0);
        });
    }
    Ok(path.to_string_lossy().into())
}

#[cfg(desktop)]
async fn tokio_sleep(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_millis(ms))).await;
}

#[cfg(mobile)]
#[tauri::command]
async fn install_update_desktop() -> Result<String> {
    Err(Error::Msg("hanya untuk desktop".into()))
}

/// Cek rilis yang lebih baru di GitHub Releases.
#[tauri::command]
async fn check_update(state: S<'_>) -> Result<update::UpdateInfo> {
    update::check(&state.http).await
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

fn slug(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let t: String = cleaned.chars().take(60).collect();
    if t.is_empty() { "tanpa-judul".into() } else { t }
}

fn item_markdown(it: &Item, highlights: &[db::Highlight], containers: &[Container]) -> String {
    let mut md = String::new();
    let title = if it.title.is_empty() { it.url.clone().unwrap_or_default() } else { it.title.clone() };
    md.push_str("---\n");
    md.push_str(&format!("id: {}\nsumber: {}\n", it.id, it.source));
    if let Some(u) = &it.url { md.push_str(&format!("url: {u}\n")); }
    if !it.author.is_empty() { md.push_str(&format!("kreator: {}\n", it.author)); }
    if !it.tags.is_empty() { md.push_str(&format!("tag: [{}]\n", it.tags.join(", "))); }
    let links: Vec<String> = it.links.iter().filter_map(|l| containers.iter().find(|c| c.id == *l).map(|c| c.name.clone())).collect();
    if !links.is_empty() { md.push_str(&format!("ditautkan: [{}]\n", links.join(", "))); }
    md.push_str(&format!("dibuat: {}\n---\n\n# {}\n\n", it.created_at, title));
    if !it.description.is_empty() { md.push_str(&format!("> {}\n\n", it.description)); }
    if !it.summary.is_empty() { md.push_str(&format!("## Ringkasan\n\n{}\n\n", it.summary)); }
    if !highlights.is_empty() {
        md.push_str("## Highlight\n\n");
        for h in highlights {
            if h.level >= 2 { md.push_str(&format!("- **{}**\n", h.text)); } else { md.push_str(&format!("- {}\n", h.text)); }
        }
        md.push('\n');
    }
    if !it.note.is_empty() { md.push_str(&format!("## Catatan\n\n{}\n", it.note)); }
    md
}

/// Ekspor semua ke folder Markdown berstruktur PARA (cocok buat Obsidian dkk).
#[tauri::command]
fn export_markdown(app: AppHandle, state: S) -> Result<String> {
    let base = app
        .path()
        .download_dir()
        .ok()
        .filter(|d| cfg!(not(mobile)) && d.exists())
        .unwrap_or_else(|| state.data_dir.join("exports"));
    let root = base.join(format!("si-pindel-markdown-{}", db::now()));
    let (containers, items, outputs) = state.with_db(|c| {
        Ok((
            db::list_containers(c, true)?,
            db::list_items(c, &ItemFilter { scope: Some("all".into()), limit: Some(100_000), ..Default::default() })?,
            db::list_outputs(c)?,
        ))
    })?;
    let folder_of = |cid: Option<i64>| -> PathBuf {
        match cid.and_then(|id| containers.iter().find(|c| c.id == id)) {
            None => root.join("0 Inbox"),
            Some(c) if c.archived => root.join("4 Archives").join(slug(&c.name)),
            Some(c) => root
                .join(match c.kind.as_str() { "project" => "1 Projects", "area" => "2 Areas", _ => "3 Resources" })
                .join(slug(&c.name)),
        }
    };
    let mut used = std::collections::HashSet::new();
    for it in &items {
        let dir = folder_of(it.container_id);
        std::fs::create_dir_all(&dir)?;
        let mut name = slug(if it.title.is_empty() { it.url.as_deref().unwrap_or("catatan") } else { &it.title });
        if !used.insert(dir.join(&name)) {
            name = format!("{name} ({})", it.id);
        }
        let hl = state.with_db(|c| db::list_highlights(c, it.id))?;
        std::fs::write(dir.join(format!("{name}.md")), item_markdown(it, &hl, &containers))?;
    }
    if !outputs.is_empty() {
        let dir = root.join("5 Express");
        std::fs::create_dir_all(&dir)?;
        for o in &outputs {
            std::fs::write(dir.join(format!("{} ({}).md", slug(&o.title), o.id)), format!("# {}\n\n{}\n", o.title, o.body))?;
        }
    }
    std::fs::create_dir_all(&root)?;
    Ok(root.to_string_lossy().into())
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
            std::fs::create_dir_all(data_dir.join("attachments"))?;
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
            check_update,
            install_update_desktop,
            list_items,
            get_item,
            suggest_containers,
            related_items,
            link_item,
            unlink_item,
            retry_pending_meta,
            attach_file,
            remove_attachment,
            cache_info,
            export_markdown,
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
