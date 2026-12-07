//! Penyimpanan lokal: SQLite + FTS5.
//!
//! Model data mengikuti PARA:
//! - `containers` = Projects / Areas / Resources (Archive = container dengan `archived = 1`)
//! - `items` tanpa `container_id` = Inbox (hasil Capture yang belum di-Organize)
//! - `highlights` + `items.summary` = Distill (progressive summarization)
//! - `outputs` = Express (tulisan/ide jadi yang merangkai item)

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::Result;

pub const DAY: i64 = 86_400_000;

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

const SCHEMA_VERSION: i64 = 2;

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -2000;",
    )?;
    migrate(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 1 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS containers (
                id          INTEGER PRIMARY KEY,
                kind        TEXT NOT NULL CHECK (kind IN ('project','area','resource')),
                name        TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                due_date    TEXT,
                archived    INTEGER NOT NULL DEFAULT 0,
                created_at  INTEGER NOT NULL,
                updated_at  INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS items (
                id           INTEGER PRIMARY KEY,
                kind         TEXT NOT NULL DEFAULT 'link' CHECK (kind IN ('link','note','idea')),
                url          TEXT,
                title        TEXT NOT NULL DEFAULT '',
                description  TEXT NOT NULL DEFAULT '',
                site         TEXT NOT NULL DEFAULT '',
                author       TEXT NOT NULL DEFAULT '',
                source       TEXT NOT NULL DEFAULT 'web',
                thumb        TEXT,
                note         TEXT NOT NULL DEFAULT '',
                summary      TEXT NOT NULL DEFAULT '',
                container_id INTEGER REFERENCES containers(id) ON DELETE SET NULL,
                archived     INTEGER NOT NULL DEFAULT 0,
                pinned       INTEGER NOT NULL DEFAULT 0,
                meta_status  TEXT NOT NULL DEFAULT 'none',
                created_at   INTEGER NOT NULL,
                updated_at   INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_items_container ON items(container_id, created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_items_created ON items(created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_items_url ON items(url);

            CREATE TABLE IF NOT EXISTS highlights (
                id         INTEGER PRIMARY KEY,
                item_id    INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                text       TEXT NOT NULL,
                level      INTEGER NOT NULL DEFAULT 1,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_highlights_item ON highlights(item_id);

            CREATE TABLE IF NOT EXISTS tags (
                id   INTEGER PRIMARY KEY,
                name TEXT NOT NULL UNIQUE COLLATE NOCASE
            );
            CREATE TABLE IF NOT EXISTS item_tags (
                item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                tag_id  INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                PRIMARY KEY (item_id, tag_id)
            );

            CREATE TABLE IF NOT EXISTS outputs (
                id           INTEGER PRIMARY KEY,
                title        TEXT NOT NULL,
                body         TEXT NOT NULL DEFAULT '',
                status       TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','done')),
                container_id INTEGER REFERENCES containers(id) ON DELETE SET NULL,
                created_at   INTEGER NOT NULL,
                updated_at   INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS output_items (
                output_id INTEGER NOT NULL REFERENCES outputs(id) ON DELETE CASCADE,
                item_id   INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                PRIMARY KEY (output_id, item_id)
            );

            -- Aturan otomatis (tanpa AI): kalau domain/kata kunci cocok,
            -- item baru langsung masuk ke container dan/atau diberi tag.
            CREATE TABLE IF NOT EXISTS rules (
                id           INTEGER PRIMARY KEY,
                field        TEXT NOT NULL CHECK (field IN ('domain','keyword','source')),
                pattern      TEXT NOT NULL,
                container_id INTEGER REFERENCES containers(id) ON DELETE CASCADE,
                tag          TEXT,
                created_at   INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS items_fts USING fts5(
                title, description, note, summary, highlights, tags, url,
                tokenize = 'unicode61 remove_diacritics 2'
            );
            "#,
        )?;
        conn.execute_batch("PRAGMA user_version = 1;")?;
    }
    if version < 2 {
        conn.execute_batch(
            r#"
            -- Project boleh nempel ke satu Area.
            ALTER TABLE containers ADD COLUMN area_id INTEGER REFERENCES containers(id) ON DELETE SET NULL;
            -- Lampiran opsional (screenshot/foto atau voice note), file di folder attachments/.
            ALTER TABLE items ADD COLUMN attachment TEXT;
            ALTER TABLE items ADD COLUMN attachment_kind TEXT;
            -- Kapan thumbnail terakhir dilihat di halaman detail (buat bersih-bersih cache).
            ALTER TABLE items ADD COLUMN thumb_seen_at INTEGER;
            -- Item bisa ditautkan ke container lain tanpa dipindah (mis. Resource dipakai Project).
            CREATE TABLE IF NOT EXISTS item_links (
                item_id      INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                container_id INTEGER NOT NULL REFERENCES containers(id) ON DELETE CASCADE,
                created_at   INTEGER NOT NULL,
                PRIMARY KEY (item_id, container_id)
            );
            CREATE INDEX IF NOT EXISTS idx_item_links_container ON item_links(container_id);
            "#,
        )?;
        conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Container {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub description: String,
    pub due_date: Option<String>,
    pub archived: bool,
    pub area_id: Option<i64>,
    pub item_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: i64,
    pub kind: String,
    pub url: Option<String>,
    pub title: String,
    pub description: String,
    pub site: String,
    pub author: String,
    pub source: String,
    pub thumb: Option<String>,
    pub note: String,
    pub summary: String,
    pub container_id: Option<i64>,
    pub archived: bool,
    pub pinned: bool,
    pub meta_status: String,
    pub attachment: Option<String>,
    pub attachment_kind: Option<String>,
    /// Container lain tempat item ini ditautkan (tanpa dipindah).
    pub links: Vec<i64>,
    pub tags: Vec<String>,
    pub highlight_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Highlight {
    pub id: i64,
    pub item_id: i64,
    pub text: String,
    pub level: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Output {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub status: String,
    pub container_id: Option<i64>,
    pub item_ids: Vec<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: i64,
    pub field: String,
    pub pattern: String,
    pub container_id: Option<i64>,
    pub tag: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemFilter {
    /// "inbox" | "all" | "container" | "archived" | "pinned"
    pub scope: Option<String>,
    pub container_id: Option<i64>,
    pub source: Option<String>,
    pub tag: Option<String>,
    pub query: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemPatch {
    pub title: Option<String>,
    pub note: Option<String>,
    pub summary: Option<String>,
    pub kind: Option<String>,
    /// Some(None) = kembalikan ke Inbox. Dikirim dari JS sebagai `null`.
    #[serde(default, deserialize_with = "double_option")]
    pub container_id: Option<Option<i64>>,
    pub archived: Option<bool>,
    pub pinned: Option<bool>,
    pub tags: Option<Vec<String>>,
}

pub fn double_option<'de, D, T>(de: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Deserialize::deserialize(de).map(Some)
}

#[derive(Debug, Clone, Default)]
pub struct NewItem {
    pub kind: String,
    pub url: Option<String>,
    pub title: String,
    pub note: String,
    pub source: String,
    pub site: String,
    pub meta_status: String,
}

#[derive(Debug, Clone, Default)]
pub struct MetaUpdate {
    pub title: Option<String>,
    pub description: Option<String>,
    pub site: Option<String>,
    pub author: Option<String>,
    pub thumb: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stats {
    pub inbox: i64,
    /// Item Inbox yang lebih dari 14 hari belum disortir.
    pub stale: i64,
    pub total: i64,
    pub projects: i64,
    pub areas: i64,
    pub resources: i64,
    pub archived: i64,
    pub outputs: i64,
}

// ---------------------------------------------------------------------------
// Containers (PARA)
// ---------------------------------------------------------------------------

fn row_container(r: &Row) -> rusqlite::Result<Container> {
    Ok(Container {
        id: r.get("id")?,
        kind: r.get("kind")?,
        name: r.get("name")?,
        description: r.get("description")?,
        due_date: r.get("due_date")?,
        archived: r.get::<_, i64>("archived")? != 0,
        area_id: r.get("area_id")?,
        item_count: r.get("item_count")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

const CONTAINER_SELECT: &str = "SELECT c.*, (SELECT COUNT(*) FROM items i WHERE i.container_id = c.id) + (SELECT COUNT(*) FROM item_links l WHERE l.container_id = c.id) AS item_count FROM containers c";

pub fn list_containers(conn: &Connection, include_archived: bool) -> Result<Vec<Container>> {
    let sql = format!(
        "{CONTAINER_SELECT} WHERE (?1 OR c.archived = 0)
         ORDER BY c.archived, CASE c.kind WHEN 'project' THEN 0 WHEN 'area' THEN 1 ELSE 2 END,
                  c.due_date IS NULL, c.due_date, c.name COLLATE NOCASE"
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st
        .query_map(params![include_archived], row_container)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn get_container(conn: &Connection, id: i64) -> Result<Container> {
    Ok(conn.query_row(
        &format!("{CONTAINER_SELECT} WHERE c.id = ?1"),
        [id],
        row_container,
    )?)
}

pub fn create_container(
    conn: &Connection,
    kind: &str,
    name: &str,
    description: &str,
    due_date: Option<&str>,
) -> Result<Container> {
    let t = now();
    conn.execute(
        "INSERT INTO containers(kind, name, description, due_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![kind, name.trim(), description, due_date, t],
    )?;
    get_container(conn, conn.last_insert_rowid())
}

#[allow(clippy::too_many_arguments)]
pub fn update_container(
    conn: &Connection,
    id: i64,
    kind: Option<&str>,
    name: Option<&str>,
    description: Option<&str>,
    due_date: Option<Option<&str>>,
    archived: Option<bool>,
    area_id: Option<Option<i64>>,
) -> Result<Container> {
    let t = now();
    if let Some(a) = area_id {
        if a == Some(id) {
            return Err(crate::error::Error::Msg("tidak bisa menempel ke dirinya sendiri".into()));
        }
        conn.execute("UPDATE containers SET area_id=?1, updated_at=?2 WHERE id=?3", params![a, t, id])?;
    }
    if let Some(k) = kind {
        conn.execute("UPDATE containers SET kind=?1, updated_at=?2 WHERE id=?3", params![k, t, id])?;
    }
    if let Some(n) = name {
        conn.execute("UPDATE containers SET name=?1, updated_at=?2 WHERE id=?3", params![n.trim(), t, id])?;
    }
    if let Some(d) = description {
        conn.execute("UPDATE containers SET description=?1, updated_at=?2 WHERE id=?3", params![d, t, id])?;
    }
    if let Some(d) = due_date {
        conn.execute("UPDATE containers SET due_date=?1, updated_at=?2 WHERE id=?3", params![d, t, id])?;
    }
    if let Some(a) = archived {
        conn.execute("UPDATE containers SET archived=?1, updated_at=?2 WHERE id=?3", params![a, t, id])?;
    }
    get_container(conn, id)
}

pub fn delete_container(conn: &Connection, id: i64) -> Result<()> {
    // Item di dalamnya kembali ke Inbox (ON DELETE SET NULL), bukan ikut terhapus.
    conn.execute("DELETE FROM containers WHERE id=?1", [id])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Items
// ---------------------------------------------------------------------------

fn row_item(r: &Row) -> rusqlite::Result<Item> {
    let tags: Option<String> = r.get("tag_list")?;
    let links: Option<String> = r.get("link_list")?;
    Ok(Item {
        id: r.get("id")?,
        kind: r.get("kind")?,
        url: r.get("url")?,
        title: r.get("title")?,
        description: r.get("description")?,
        site: r.get("site")?,
        author: r.get("author")?,
        source: r.get("source")?,
        thumb: r.get("thumb")?,
        note: r.get("note")?,
        summary: r.get("summary")?,
        container_id: r.get("container_id")?,
        archived: r.get::<_, i64>("archived")? != 0,
        pinned: r.get::<_, i64>("pinned")? != 0,
        meta_status: r.get("meta_status")?,
        attachment: r.get("attachment")?,
        attachment_kind: r.get("attachment_kind")?,
        links: links
            .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default(),
        tags: tags
            .map(|s| s.split('\u{1f}').filter(|t| !t.is_empty()).map(String::from).collect())
            .unwrap_or_default(),
        highlight_count: r.get("highlight_count")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

const ITEM_SELECT: &str = "SELECT i.*,
    (SELECT group_concat(t.name, char(31)) FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_id = i.id) AS tag_list,
    (SELECT COUNT(*) FROM highlights h WHERE h.item_id = i.id) AS highlight_count,
    (SELECT group_concat(l.container_id) FROM item_links l WHERE l.item_id = i.id) AS link_list
  FROM items i";

pub fn get_item(conn: &Connection, id: i64) -> Result<Item> {
    Ok(conn.query_row(&format!("{ITEM_SELECT} WHERE i.id = ?1"), [id], row_item)?)
}

pub fn find_by_url(conn: &Connection, url: &str) -> Result<Option<Item>> {
    let id: Option<i64> = conn
        .query_row("SELECT id FROM items WHERE url = ?1 LIMIT 1", [url], |r| r.get(0))
        .optional()?;
    match id {
        Some(id) => Ok(Some(get_item(conn, id)?)),
        None => Ok(None),
    }
}

/// Ubah teks bebas dari user jadi query FTS5 yang aman (prefix match per kata).
pub fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

pub fn list_items(conn: &Connection, f: &ItemFilter) -> Result<Vec<Item>> {
    let mut wh: Vec<String> = Vec::new();
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    use rusqlite::types::Value;

    let scope = f.scope.as_deref().unwrap_or("inbox");
    match scope {
        "inbox" => wh.push("i.container_id IS NULL AND i.archived = 0".into()),
        "container" => {
            let cid = f.container_id.unwrap_or(-1);
            wh.push("(i.container_id = ? OR i.id IN (SELECT item_id FROM item_links WHERE container_id = ?))".into());
            args.push(Value::Integer(cid));
            args.push(Value::Integer(cid));
        }
        "archived" => wh.push(
            "(i.archived = 1 OR i.container_id IN (SELECT id FROM containers WHERE archived = 1))".into(),
        ),
        "pinned" => wh.push("i.pinned = 1".into()),
        // Inbox yang sudah lebih dari 14 hari belum disortir.
        "stale" => {
            wh.push("i.container_id IS NULL AND i.archived = 0 AND i.created_at < ?".into());
            args.push(Value::Integer(now() - 14 * DAY));
        }
        _ => {}
    }
    if let Some(s) = f.source.as_deref().filter(|s| !s.is_empty()) {
        wh.push("i.source = ?".into());
        args.push(Value::Text(s.to_string()));
    }
    if let Some(t) = f.tag.as_deref().filter(|s| !s.is_empty()) {
        wh.push("i.id IN (SELECT it.item_id FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE t.name = ? COLLATE NOCASE)".into());
        args.push(Value::Text(t.to_string()));
    }
    let mut order = "i.pinned DESC, i.created_at DESC".to_string();
    let mut from = ITEM_SELECT.to_string();
    if let Some(q) = f.query.as_deref().and_then(fts_query) {
        from = format!("{ITEM_SELECT} JOIN items_fts ON items_fts.rowid = i.id");
        wh.push("items_fts MATCH ?".into());
        args.push(Value::Text(q));
        order = "bm25(items_fts, 10.0, 3.0, 5.0, 6.0, 6.0, 4.0, 1.0)".into();
    }
    let where_sql = if wh.is_empty() { String::new() } else { format!(" WHERE {}", wh.join(" AND ")) };
    args.push(Value::Integer(f.limit.unwrap_or(200).clamp(1, 1000)));
    args.push(Value::Integer(f.offset.unwrap_or(0).max(0)));
    let sql = format!("{from}{where_sql} ORDER BY {order} LIMIT ? OFFSET ?");
    let mut st = conn.prepare(&sql)?;
    let rows = st
        .query_map(rusqlite::params_from_iter(args), row_item)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn insert_item(conn: &Connection, n: &NewItem) -> Result<Item> {
    let t = now();
    conn.execute(
        "INSERT INTO items(kind, url, title, note, source, site, meta_status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![n.kind, n.url, n.title, n.note, n.source, n.site, n.meta_status, t],
    )?;
    let id = conn.last_insert_rowid();
    apply_rules(conn, id)?;
    reindex(conn, id)?;
    get_item(conn, id)
}

pub fn apply_meta(conn: &Connection, id: i64, m: &MetaUpdate) -> Result<Item> {
    // Judul dari metadata hanya mengisi kalau user belum menulis judul sendiri.
    conn.execute(
        "UPDATE items SET
            title = CASE WHEN title = '' OR title = url THEN COALESCE(?1, title) ELSE title END,
            description = COALESCE(?2, description),
            site = COALESCE(NULLIF(?3, ''), site),
            author = COALESCE(?4, author),
            thumb = COALESCE(?5, thumb),
            meta_status = ?6,
            updated_at = ?7
         WHERE id = ?8",
        params![m.title, m.description, m.site, m.author, m.thumb, m.status, now(), id],
    )?;
    // Aturan keyword dijalankan lagi karena judul/deskripsi baru tersedia.
    apply_rules(conn, id)?;
    reindex(conn, id)?;
    get_item(conn, id)
}

pub fn update_item(conn: &Connection, id: i64, p: &ItemPatch) -> Result<Item> {
    let t = now();
    if let Some(v) = &p.title {
        conn.execute("UPDATE items SET title=?1, updated_at=?2 WHERE id=?3", params![v, t, id])?;
    }
    if let Some(v) = &p.note {
        conn.execute("UPDATE items SET note=?1, updated_at=?2 WHERE id=?3", params![v, t, id])?;
    }
    if let Some(v) = &p.summary {
        conn.execute("UPDATE items SET summary=?1, updated_at=?2 WHERE id=?3", params![v, t, id])?;
    }
    if let Some(v) = &p.kind {
        conn.execute("UPDATE items SET kind=?1, updated_at=?2 WHERE id=?3", params![v, t, id])?;
    }
    if let Some(v) = &p.container_id {
        conn.execute("UPDATE items SET container_id=?1, archived=0, updated_at=?2 WHERE id=?3", params![v, t, id])?;
    }
    if let Some(v) = p.archived {
        conn.execute("UPDATE items SET archived=?1, updated_at=?2 WHERE id=?3", params![v, t, id])?;
    }
    if let Some(v) = p.pinned {
        conn.execute("UPDATE items SET pinned=?1, updated_at=?2 WHERE id=?3", params![v, t, id])?;
    }
    if let Some(tags) = &p.tags {
        set_tags(conn, id, tags)?;
    }
    reindex(conn, id)?;
    get_item(conn, id)
}

pub fn delete_item(conn: &Connection, id: i64) -> Result<Option<String>> {
    let thumb: Option<String> = conn
        .query_row("SELECT thumb FROM items WHERE id=?1", [id], |r| r.get(0))
        .optional()?
        .flatten();
    conn.execute("DELETE FROM items WHERE id=?1", [id])?;
    conn.execute("DELETE FROM items_fts WHERE rowid=?1", [id])?;
    Ok(thumb)
}

pub fn set_tags(conn: &Connection, id: i64, tags: &[String]) -> Result<()> {
    conn.execute("DELETE FROM item_tags WHERE item_id=?1", [id])?;
    for tag in tags {
        add_tag(conn, id, tag)?;
    }
    Ok(())
}

fn add_tag(conn: &Connection, id: i64, tag: &str) -> Result<()> {
    let tag = tag.trim().trim_start_matches('#');
    if tag.is_empty() {
        return Ok(());
    }
    conn.execute("INSERT OR IGNORE INTO tags(name) VALUES (?1)", [tag])?;
    conn.execute(
        "INSERT OR IGNORE INTO item_tags(item_id, tag_id) SELECT ?1, id FROM tags WHERE name = ?2 COLLATE NOCASE",
        params![id, tag],
    )?;
    Ok(())
}

pub fn list_tags(conn: &Connection) -> Result<Vec<(String, i64)>> {
    let mut st = conn.prepare(
        "SELECT t.name, COUNT(it.item_id) AS n FROM tags t LEFT JOIN item_tags it ON it.tag_id = t.id
         GROUP BY t.id HAVING n > 0 ORDER BY n DESC, t.name COLLATE NOCASE",
    )?;
    let rows = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Sinkronkan baris FTS untuk satu item.
pub fn reindex(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM items_fts WHERE rowid=?1", [id])?;
    conn.execute(
        "INSERT INTO items_fts(rowid, title, description, note, summary, highlights, tags, url)
         SELECT i.id, i.title, i.description, i.note, i.summary,
                COALESCE((SELECT group_concat(text, ' ') FROM highlights WHERE item_id = i.id), ''),
                COALESCE((SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_id = i.id), ''),
                COALESCE(i.url, '')
         FROM items i WHERE i.id = ?1",
        [id],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Rules (organize otomatis tanpa AI)
// ---------------------------------------------------------------------------

pub fn list_rules(conn: &Connection) -> Result<Vec<Rule>> {
    let mut st = conn.prepare("SELECT id, field, pattern, container_id, tag FROM rules ORDER BY id")?;
    let rows = st
        .query_map([], |r| {
            Ok(Rule {
                id: r.get(0)?,
                field: r.get(1)?,
                pattern: r.get(2)?,
                container_id: r.get(3)?,
                tag: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn create_rule(
    conn: &Connection,
    field: &str,
    pattern: &str,
    container_id: Option<i64>,
    tag: Option<&str>,
) -> Result<Rule> {
    conn.execute(
        "INSERT INTO rules(field, pattern, container_id, tag, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![field, pattern.trim().to_lowercase(), container_id, tag.map(str::trim).filter(|t| !t.is_empty()), now()],
    )?;
    let id = conn.last_insert_rowid();
    Ok(list_rules(conn)?.into_iter().find(|r| r.id == id).expect("rule just inserted"))
}

pub fn delete_rule(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM rules WHERE id=?1", [id])?;
    Ok(())
}

pub fn rule_matches(rule: &Rule, item: &Item) -> bool {
    let p = rule.pattern.as_str();
    if p.is_empty() {
        return false;
    }
    match rule.field.as_str() {
        "domain" => item
            .url
            .as_deref()
            .and_then(|u| url::Url::parse(u).ok())
            .and_then(|u| u.host_str().map(|h| h.to_lowercase()))
            .map(|h| h == p || h.ends_with(&format!(".{p}")))
            .unwrap_or(false),
        "source" => item.source == p,
        "keyword" => {
            let hay = format!("{} {} {}", item.title, item.description, item.note).to_lowercase();
            hay.contains(p)
        }
        _ => false,
    }
}

fn apply_rules(conn: &Connection, id: i64) -> Result<()> {
    let rules = list_rules(conn)?;
    if rules.is_empty() {
        return Ok(());
    }
    let item = get_item(conn, id)?;
    for rule in rules.iter().filter(|r| rule_matches(r, &item)) {
        if let (Some(cid), None) = (rule.container_id, item.container_id) {
            conn.execute("UPDATE items SET container_id=?1 WHERE id=?2 AND container_id IS NULL", params![cid, id])?;
        }
        if let Some(tag) = rule.tag.as_deref() {
            add_tag(conn, id, tag)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Highlights (Distill)
// ---------------------------------------------------------------------------

pub fn list_highlights(conn: &Connection, item_id: i64) -> Result<Vec<Highlight>> {
    let mut st = conn.prepare(
        "SELECT id, item_id, text, level, created_at FROM highlights WHERE item_id=?1 ORDER BY created_at",
    )?;
    let rows = st
        .query_map([item_id], |r| {
            Ok(Highlight {
                id: r.get(0)?,
                item_id: r.get(1)?,
                text: r.get(2)?,
                level: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn add_highlight(conn: &Connection, item_id: i64, text: &str) -> Result<Vec<Highlight>> {
    conn.execute(
        "INSERT INTO highlights(item_id, text, level, created_at) VALUES (?1, ?2, 1, ?3)",
        params![item_id, text.trim(), now()],
    )?;
    reindex(conn, item_id)?;
    list_highlights(conn, item_id)
}

pub fn set_highlight_level(conn: &Connection, id: i64, level: i64) -> Result<Vec<Highlight>> {
    let item_id: i64 = conn.query_row("SELECT item_id FROM highlights WHERE id=?1", [id], |r| r.get(0))?;
    conn.execute("UPDATE highlights SET level=?1 WHERE id=?2", params![level.clamp(1, 2), id])?;
    list_highlights(conn, item_id)
}

pub fn delete_highlight(conn: &Connection, id: i64) -> Result<Vec<Highlight>> {
    let item_id: i64 = conn.query_row("SELECT item_id FROM highlights WHERE id=?1", [id], |r| r.get(0))?;
    conn.execute("DELETE FROM highlights WHERE id=?1", [id])?;
    reindex(conn, item_id)?;
    list_highlights(conn, item_id)
}

// ---------------------------------------------------------------------------
// Outputs (Express)
// ---------------------------------------------------------------------------

fn output_item_ids(conn: &Connection, id: i64) -> Result<Vec<i64>> {
    let mut st = conn.prepare("SELECT item_id FROM output_items WHERE output_id=?1")?;
    let rows = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn get_output(conn: &Connection, id: i64) -> Result<Output> {
    let mut o = conn.query_row(
        "SELECT id, title, body, status, container_id, created_at, updated_at FROM outputs WHERE id=?1",
        [id],
        |r| {
            Ok(Output {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                status: r.get(3)?,
                container_id: r.get(4)?,
                item_ids: vec![],
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        },
    )?;
    o.item_ids = output_item_ids(conn, id)?;
    Ok(o)
}

pub fn list_outputs(conn: &Connection) -> Result<Vec<Output>> {
    let ids: Vec<i64> = {
        let mut st = conn.prepare("SELECT id FROM outputs ORDER BY updated_at DESC")?;
        let v = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        v
    };
    ids.into_iter().map(|id| get_output(conn, id)).collect()
}

pub fn save_output(
    conn: &Connection,
    id: Option<i64>,
    title: &str,
    body: &str,
    status: &str,
    container_id: Option<i64>,
    item_ids: &[i64],
) -> Result<Output> {
    let t = now();
    let id = match id {
        Some(id) => {
            conn.execute(
                "UPDATE outputs SET title=?1, body=?2, status=?3, container_id=?4, updated_at=?5 WHERE id=?6",
                params![title, body, status, container_id, t, id],
            )?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO outputs(title, body, status, container_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![title, body, status, container_id, t],
            )?;
            conn.last_insert_rowid()
        }
    };
    conn.execute("DELETE FROM output_items WHERE output_id=?1", [id])?;
    for iid in item_ids {
        conn.execute("INSERT OR IGNORE INTO output_items(output_id, item_id) VALUES (?1, ?2)", params![id, iid])?;
    }
    get_output(conn, id)
}

pub fn delete_output(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM outputs WHERE id=?1", [id])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Settings & stats
// ---------------------------------------------------------------------------

pub fn get_settings(conn: &Connection) -> Result<serde_json::Map<String, serde_json::Value>> {
    let mut st = conn.prepare("SELECT key, value FROM settings")?;
    let mut map = serde_json::Map::new();
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (k, v) = row?;
        map.insert(k, serde_json::from_str(&v).unwrap_or(serde_json::Value::String(v)));
    }
    Ok(map)
}

pub fn get_setting_bool(conn: &Connection, key: &str, default: bool) -> bool {
    conn.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|v| serde_json::from_str::<bool>(&v).ok())
        .unwrap_or(default)
}

pub fn set_setting(conn: &Connection, key: &str, value: &serde_json::Value) -> Result<()> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value.to_string()],
    )?;
    Ok(())
}

pub fn stats(conn: &Connection) -> Result<Stats> {
    let q = |sql: &str| -> Result<i64> { Ok(conn.query_row(sql, [], |r| r.get(0))?) };
    Ok(Stats {
        inbox: q("SELECT COUNT(*) FROM items WHERE container_id IS NULL AND archived = 0")?,
        stale: conn.query_row(
            "SELECT COUNT(*) FROM items WHERE container_id IS NULL AND archived = 0 AND created_at < ?1",
            [now() - 14 * DAY],
            |r| r.get(0),
        )?,
        total: q("SELECT COUNT(*) FROM items")?,
        projects: q("SELECT COUNT(*) FROM containers WHERE kind='project' AND archived=0")?,
        areas: q("SELECT COUNT(*) FROM containers WHERE kind='area' AND archived=0")?,
        resources: q("SELECT COUNT(*) FROM containers WHERE kind='resource' AND archived=0")?,
        archived: q("SELECT COUNT(*) FROM containers WHERE archived=1")?,
        outputs: q("SELECT COUNT(*) FROM outputs")?,
    })
}

/// Ekspor seluruh data sebagai JSON (backup / pindah perangkat).
pub fn export_all(conn: &Connection) -> Result<serde_json::Value> {
    let items = list_items(conn, &ItemFilter { scope: Some("all".into()), limit: Some(1000), ..Default::default() })?;
    let mut all_items = items;
    let mut offset = 1000;
    loop {
        let more = list_items(
            conn,
            &ItemFilter { scope: Some("all".into()), limit: Some(1000), offset: Some(offset), ..Default::default() },
        )?;
        if more.is_empty() {
            break;
        }
        offset += more.len() as i64;
        all_items.extend(more);
    }
    let mut highlights = Vec::new();
    for it in &all_items {
        highlights.extend(list_highlights(conn, it.id)?);
    }
    Ok(serde_json::json!({
        "app": "si-pindel",
        "version": SCHEMA_VERSION,
        "exported_at": now(),
        "containers": list_containers(conn, true)?,
        "items": all_items,
        "highlights": highlights,
        "outputs": list_outputs(conn)?,
        "rules": list_rules(conn)?,
    }))
}

// ---------------------------------------------------------------------------
// Tautan item ke container lain (tanpa dipindah)
// ---------------------------------------------------------------------------

pub fn link_item(conn: &Connection, item_id: i64, container_id: i64) -> Result<Item> {
    let home: Option<i64> = conn.query_row("SELECT container_id FROM items WHERE id=?1", [item_id], |r| r.get(0))?;
    if home != Some(container_id) {
        conn.execute(
            "INSERT OR IGNORE INTO item_links(item_id, container_id, created_at) VALUES (?1, ?2, ?3)",
            params![item_id, container_id, now()],
        )?;
    }
    get_item(conn, item_id)
}

pub fn unlink_item(conn: &Connection, item_id: i64, container_id: i64) -> Result<Item> {
    conn.execute("DELETE FROM item_links WHERE item_id=?1 AND container_id=?2", params![item_id, container_id])?;
    get_item(conn, item_id)
}

// ---------------------------------------------------------------------------
// Saran folder PARA berbasis skor (tanpa AI)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    pub container_id: i64,
    pub name: String,
    pub kind: String,
    pub score: i64,
    pub reasons: Vec<String>,
}

const STOPWORDS: &[&str] = &[
    "yang", "dan", "di", "ke", "dari", "ini", "itu", "untuk", "dengan", "pada", "ada", "juga", "atau", "tidak",
    "aja", "buat", "bisa", "lagi", "sama", "kalau", "nya", "gw", "lu", "the", "and", "for", "with", "you", "your",
    "this", "that", "are", "was", "how", "what", "why", "from", "www", "com", "http", "https", "video", "watch",
];

/// Pecah teks jadi kata kunci huruf kecil (>= 3 huruf, tanpa kata umum).
pub fn keywords(text: &str) -> std::collections::HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3 && !w.chars().all(|c| c.is_ascii_digit()) && !STOPWORDS.contains(w))
        .map(String::from)
        .collect()
}

fn host(url: &Option<String>) -> Option<String> {
    url.as_deref()
        .and_then(|u| url::Url::parse(u).ok())
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").trim_start_matches("m.").to_lowercase()))
}

/// Skor tiap Project/Area/Resource aktif untuk satu item:
/// - aturan pengguna yang mengarah ke container itu (bobot terbesar)
/// - kata yang sama dengan nama/deskripsi container atau tag item di dalamnya
/// - riwayat: domain/kreator yang sama pernah ditaruh di situ
/// - aktivitas: container yang baru dipakai/disentuh, project dengan tenggat dekat
pub fn suggest_containers(conn: &Connection, item_id: i64, limit: usize) -> Result<Vec<Suggestion>> {
    let item = get_item(conn, item_id)?;
    let containers = list_containers(conn, false)?;
    if containers.is_empty() {
        return Ok(vec![]);
    }
    let words = keywords(&format!("{} {} {} {}", item.title, item.description, item.note, item.tags.join(" ")));
    let item_host = host(&item.url);
    let rules = list_rules(conn)?;
    let t = now();

    let mut out = Vec::new();
    for c in containers.iter().filter(|c| Some(c.id) != item.container_id) {
        let mut score = 0i64;
        let mut reasons = Vec::new();

        if rules.iter().any(|r| r.container_id == Some(c.id) && rule_matches(r, &item)) {
            score += 100;
            reasons.push("cocok dengan aturan".to_string());
        }

        let cwords = keywords(&format!("{} {}", c.name, c.description));
        let mut hits: Vec<&String> = words.iter().filter(|w| cwords.contains(*w)).collect();
        hits.sort();
        if !hits.is_empty() {
            score += 20 * hits.len().min(3) as i64;
            reasons.push(format!("kata “{}”", hits.iter().take(2).map(|s| s.as_str()).collect::<Vec<_>>().join("”, “")));
        }

        // Tag & riwayat dari item yang sudah ada di container ini.
        let mut st = conn.prepare(
            "SELECT i.url, i.author,
                    (SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_id = i.id)
             FROM items i WHERE i.container_id = ?1 AND i.id != ?2
             UNION ALL
             SELECT i.url, i.author,
                    (SELECT group_concat(t.name, ' ') FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_id = i.id)
             FROM item_links l JOIN items i ON i.id = l.item_id WHERE l.container_id = ?1 AND i.id != ?2
             LIMIT 300",
        )?;
        let rows = st
            .query_map(params![c.id, item.id], |r| {
                Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let same_host = item_host.as_ref().map(|h| rows.iter().filter(|(u, _, _)| host(u).as_ref() == Some(h)).count()).unwrap_or(0);
        // Domain umum (youtube.com dll.) kurang bermakna, jadi bobotnya kecil.
        if same_host > 0 {
            score += (same_host as i64 * 4).min(20);
            reasons.push(format!("{same_host} item dari {} di sini", item_host.as_deref().unwrap_or("")));
        }
        if !item.author.is_empty() {
            let same_author = rows.iter().filter(|(_, a, _)| a.eq_ignore_ascii_case(&item.author)).count();
            if same_author > 0 {
                score += (same_author as i64 * 10).min(30);
                reasons.push(format!("kreator sama ({})", item.author));
            }
        }
        if !item.tags.is_empty() {
            let ctags: std::collections::HashSet<String> = rows
                .iter()
                .filter_map(|(_, _, t)| t.clone())
                .flat_map(|t| t.split(' ').map(|x| x.to_lowercase()).collect::<Vec<_>>())
                .collect();
            let shared = item.tags.iter().filter(|t| ctags.contains(&t.to_lowercase())).count();
            if shared > 0 {
                score += (shared as i64 * 10).min(30);
                reasons.push("tag sama".to_string());
            }
        }

        if score == 0 {
            continue;
        }
        // Aktivitas hanya jadi penentu urutan, bukan alasan utama.
        let last_used: i64 = conn.query_row(
            "SELECT MAX(COALESCE((SELECT MAX(updated_at) FROM items WHERE container_id = ?1), 0), ?2)",
            params![c.id, c.updated_at],
            |r| r.get(0),
        )?;
        if t - last_used < 7 * DAY {
            score += 5;
        }
        if c.kind == "project" {
            score += 3;
        }
        out.push(Suggestion { container_id: c.id, name: c.name.clone(), kind: c.kind.clone(), score, reasons });
    }
    // Urutan: skor, lalu Project > Area > Resource (pertanyaan "buat proyek mana?").
    let rank = |k: &str| match k { "project" => 0, "area" => 1, _ => 2 };
    out.sort_by(|a, b| b.score.cmp(&a.score).then(rank(&a.kind).cmp(&rank(&b.kind))));
    out.truncate(limit);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Catatan terkait: tag, kreator, atau domain yang sama
// ---------------------------------------------------------------------------

pub fn related_items(conn: &Connection, item_id: i64, limit: usize) -> Result<Vec<Item>> {
    let item = get_item(conn, item_id)?;
    let h = host(&item.url).unwrap_or_default();
    let mut st = conn.prepare(
        "SELECT i.id,
            (SELECT COUNT(*) FROM item_tags a JOIN item_tags b ON a.tag_id = b.tag_id WHERE a.item_id = i.id AND b.item_id = ?1) * 3
            + CASE WHEN ?2 != '' AND i.author = ?2 COLLATE NOCASE THEN 4 ELSE 0 END
            + CASE WHEN ?3 != '' AND (i.url LIKE '%://' || ?3 || '/%' OR i.url LIKE '%://www.' || ?3 || '/%') THEN 1 ELSE 0 END
            AS score
         FROM items i WHERE i.id != ?1 ORDER BY score DESC, i.updated_at DESC LIMIT ?4",
    )?;
    let ids: Vec<(i64, i64)> = st
        .query_map(params![item_id, item.author, h, (limit * 3) as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // Domain besar (youtube.com) saja tidak cukup: butuh skor > 1 kecuali domain kecil.
    let generic = matches!(h.as_str(), "youtube.com" | "youtu.be" | "instagram.com" | "tiktok.com" | "t.me" | "twitter.com" | "x.com" | "facebook.com");
    ids.into_iter()
        .filter(|(_, sc)| if generic { *sc > 1 } else { *sc > 0 })
        .take(limit)
        .map(|(id, _)| get_item(conn, id))
        .collect()
}

// ---------------------------------------------------------------------------
// Lampiran & cache thumbnail
// ---------------------------------------------------------------------------

/// Simpan nama file lampiran. Mengembalikan nama file lama (kalau ada) untuk dihapus.
pub fn set_attachment(conn: &Connection, item_id: i64, file: Option<&str>, kind: Option<&str>) -> Result<Option<String>> {
    let old: Option<String> = conn.query_row("SELECT attachment FROM items WHERE id=?1", [item_id], |r| r.get(0))?;
    conn.execute(
        "UPDATE items SET attachment=?1, attachment_kind=?2, updated_at=?3 WHERE id=?4",
        params![file, kind, now(), item_id],
    )?;
    Ok(old.filter(|o| Some(o.as_str()) != file))
}

pub fn set_thumb(conn: &Connection, item_id: i64, thumb: Option<&str>) -> Result<()> {
    conn.execute("UPDATE items SET thumb=?1, updated_at=?2 WHERE id=?3", params![thumb, now(), item_id])?;
    Ok(())
}

pub fn touch_thumb(conn: &Connection, item_id: i64) -> Result<()> {
    conn.execute("UPDATE items SET thumb_seen_at=?1 WHERE id=?2 AND thumb IS NOT NULL", params![now(), item_id])?;
    Ok(())
}

/// Thumbnail urut dari yang paling lama tidak dilihat (lalu yang paling lama dibuat).
pub fn thumbs_oldest_first(conn: &Connection) -> Result<Vec<(i64, String)>> {
    let mut st = conn.prepare(
        "SELECT id, thumb FROM items WHERE thumb IS NOT NULL
         ORDER BY COALESCE(thumb_seen_at, created_at) ASC",
    )?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Item link yang metadatanya belum berhasil diambil (misalnya saat offline).
pub fn items_needing_meta(conn: &Connection, limit: i64) -> Result<Vec<i64>> {
    let mut st = conn.prepare(
        "SELECT id FROM items WHERE url IS NOT NULL AND meta_status IN ('pending','failed')
         AND created_at > ?1 ORDER BY created_at DESC LIMIT ?2",
    )?;
    let rows = st
        .query_map(params![now() - 30 * DAY, limit], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(conn: &Connection, url: &str, title: &str) -> Item {
        insert_item(
            conn,
            &NewItem {
                kind: "link".into(),
                url: Some(url.into()),
                title: title.into(),
                source: "web".into(),
                meta_status: "none".into(),
                ..Default::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn inbox_then_organize() {
        let c = open_in_memory().unwrap();
        let it = link(&c, "https://example.com/a", "Belajar PARA");
        assert_eq!(list_items(&c, &ItemFilter::default()).unwrap().len(), 1);
        let p = create_container(&c, "project", "Riset second brain", "", None).unwrap();
        update_item(&c, it.id, &ItemPatch { container_id: Some(Some(p.id)), ..Default::default() }).unwrap();
        assert_eq!(list_items(&c, &ItemFilter::default()).unwrap().len(), 0);
        let inside = list_items(&c, &ItemFilter { scope: Some("container".into()), container_id: Some(p.id), ..Default::default() }).unwrap();
        assert_eq!(inside.len(), 1);
        assert_eq!(get_container(&c, p.id).unwrap().item_count, 1);
        // Hapus container -> item kembali ke Inbox
        delete_container(&c, p.id).unwrap();
        assert_eq!(list_items(&c, &ItemFilter::default()).unwrap().len(), 1);
    }

    #[test]
    fn search_covers_note_highlight_and_tags() {
        let c = open_in_memory().unwrap();
        let it = link(&c, "https://example.com/b", "Cara bikin kopi");
        update_item(&c, it.id, &ItemPatch { note: Some("pakai biji arabika".into()), tags: Some(vec!["#resep".into()]), ..Default::default() }).unwrap();
        add_highlight(&c, it.id, "suhu air 92 derajat").unwrap();
        let s = |q: &str| list_items(&c, &ItemFilter { scope: Some("all".into()), query: Some(q.into()), ..Default::default() }).unwrap().len();
        assert_eq!(s("arabika"), 1);
        assert_eq!(s("derajat"), 1);
        assert_eq!(s("resep"), 1);
        assert_eq!(s("kop"), 1, "prefix match");
        assert_eq!(s("teh"), 0);
        assert_eq!(get_item(&c, it.id).unwrap().tags, vec!["resep".to_string()]);
    }

    #[test]
    fn rules_auto_organize() {
        let c = open_in_memory().unwrap();
        let r = create_container(&c, "resource", "Video belajar", "", None).unwrap();
        create_rule(&c, "domain", "youtube.com", Some(r.id), Some("video")).unwrap();
        create_rule(&c, "keyword", "rust", None, Some("rust")).unwrap();
        let yt = link(&c, "https://www.youtube.com/watch?v=x", "");
        let yt = get_item(&c, yt.id).unwrap();
        assert_eq!(yt.container_id, Some(r.id));
        assert_eq!(yt.tags, vec!["video".to_string()]);
        let other = link(&c, "https://blog.example.com", "");
        let other = apply_meta(&c, other.id, &MetaUpdate { title: Some("Belajar Rust".into()), status: "ok".into(), ..Default::default() }).unwrap();
        assert_eq!(other.container_id, None);
        assert_eq!(other.tags, vec!["rust".to_string()]);
        assert_eq!(other.title, "Belajar Rust");
    }

    #[test]
    fn schema_v2_project_in_area() {
        let c = open_in_memory().unwrap();
        let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        let a = create_container(&c, "area", "Bengkel", "", None).unwrap();
        let p = create_container(&c, "project", "Servis", "", None).unwrap();
        let p = update_container(&c, p.id, None, None, None, None, None, Some(Some(a.id))).unwrap();
        assert_eq!(p.area_id, Some(a.id));
        assert!(update_container(&c, a.id, None, None, None, None, None, Some(Some(a.id))).is_err());
    }

    #[test]
    fn link_without_moving() {
        let c = open_in_memory().unwrap();
        let r = create_container(&c, "resource", "Kompresor", "", None).unwrap();
        let p = create_container(&c, "project", "Servis bulanan", "", None).unwrap();
        let it = link(&c, "https://a.com/x", "Tips oli");
        update_item(&c, it.id, &ItemPatch { container_id: Some(Some(r.id)), ..Default::default() }).unwrap();
        let it = link_item(&c, it.id, p.id).unwrap();
        assert_eq!(it.container_id, Some(r.id));
        assert_eq!(it.links, vec![p.id]);
        let in_p = list_items(&c, &ItemFilter { scope: Some("container".into()), container_id: Some(p.id), ..Default::default() }).unwrap();
        assert_eq!(in_p.len(), 1);
        assert_eq!(get_container(&c, p.id).unwrap().item_count, 1);
        // Menautkan ke rumahnya sendiri diabaikan.
        assert_eq!(link_item(&c, it.id, r.id).unwrap().links, vec![p.id]);
        assert!(unlink_item(&c, it.id, p.id).unwrap().links.is_empty());
    }

    #[test]
    fn suggestions_rank_rules_words_and_history() {
        let c = open_in_memory().unwrap();
        let kompresor = create_container(&c, "project", "Servis kompresor bengkel", "", None).unwrap();
        let resep = create_container(&c, "resource", "Resep masakan", "", None).unwrap();
        let video = create_container(&c, "resource", "Video belajar", "", None).unwrap();
        create_rule(&c, "domain", "cookpad.com", Some(resep.id), None).unwrap();

        // Kata di judul cocok dengan nama project.
        let a = link(&c, "https://blog.id/a", "Cara rawat kompresor angin");
        let s = suggest_containers(&c, a.id, 3).unwrap();
        assert_eq!(s[0].container_id, kompresor.id);
        assert!(s[0].reasons[0].contains("kompresor"));

        // Aturan domain menang.
        let b = link(&c, "https://cookpad.com/resep/1", "Kompresor? bukan, ini soto");
        // aturan sudah langsung memindahkan item, jadi kembalikan ke Inbox dulu
        update_item(&c, b.id, &ItemPatch { container_id: Some(None), ..Default::default() }).unwrap();
        let s = suggest_containers(&c, b.id, 3).unwrap();
        assert_eq!(s[0].container_id, resep.id);

        // Riwayat kreator.
        let v1 = link(&c, "https://youtube.com/watch?v=1", "Satu");
        apply_meta(&c, v1.id, &MetaUpdate { author: Some("Pak Guru".into()), status: "ok".into(), ..Default::default() }).unwrap();
        update_item(&c, v1.id, &ItemPatch { container_id: Some(Some(video.id)), ..Default::default() }).unwrap();
        let v2 = link(&c, "https://youtube.com/watch?v=2", "Dua");
        apply_meta(&c, v2.id, &MetaUpdate { author: Some("pak guru".into()), status: "ok".into(), ..Default::default() }).unwrap();
        let s = suggest_containers(&c, v2.id, 3).unwrap();
        assert_eq!(s[0].container_id, video.id);
        assert!(s[0].reasons.iter().any(|r| r.contains("kreator")));

        // Tidak ada kecocokan sama sekali -> kosong (tidak menebak asal).
        let z = link(&c, "https://xyz.org", "Zebra");
        assert!(suggest_containers(&c, z.id, 3).unwrap().is_empty());
    }

    #[test]
    fn related_and_stale() {
        let c = open_in_memory().unwrap();
        let a = link(&c, "https://a.com/1", "A");
        let b = link(&c, "https://b.com/2", "B");
        let _x = link(&c, "https://c.com/3", "C");
        update_item(&c, a.id, &ItemPatch { tags: Some(vec!["bengkel".into()]), ..Default::default() }).unwrap();
        update_item(&c, b.id, &ItemPatch { tags: Some(vec!["bengkel".into()]), ..Default::default() }).unwrap();
        let rel = related_items(&c, a.id, 5).unwrap();
        assert_eq!(rel.iter().map(|i| i.id).collect::<Vec<_>>(), vec![b.id]);

        c.execute("UPDATE items SET created_at = ?1 WHERE id = ?2", params![now() - 20 * DAY, a.id]).unwrap();
        assert_eq!(stats(&c).unwrap().stale, 1);
        let stale = list_items(&c, &ItemFilter { scope: Some("stale".into()), ..Default::default() }).unwrap();
        assert_eq!(stale.len(), 1);
    }

    #[test]
    fn outputs_link_items() {
        let c = open_in_memory().unwrap();
        let a = link(&c, "https://a.com", "A");
        let o = save_output(&c, None, "Draft", "isi", "draft", None, &[a.id]).unwrap();
        assert_eq!(o.item_ids, vec![a.id]);
        let o = save_output(&c, Some(o.id), "Draft 2", "isi", "done", None, &[]).unwrap();
        assert!(o.item_ids.is_empty());
        assert_eq!(list_outputs(&c).unwrap().len(), 1);
        assert!(export_all(&c).unwrap()["items"].as_array().unwrap().len() == 1);
    }
}
