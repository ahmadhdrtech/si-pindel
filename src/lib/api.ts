import { invoke, convertFileSrc, addPluginListener } from "@tauri-apps/api/core";

export type ParaKind = "project" | "area" | "resource";
export type Source = "web" | "youtube" | "instagram" | "tiktok" | "telegram" | "whatsapp" | "manual";

export interface Item {
  id: number;
  kind: "link" | "note" | "idea";
  url: string | null;
  title: string;
  description: string;
  site: string;
  author: string;
  source: Source;
  thumb: string | null;
  note: string;
  summary: string;
  container_id: number | null;
  archived: boolean;
  pinned: boolean;
  meta_status: "none" | "pending" | "ok" | "failed";
  attachment: string | null;
  attachment_kind: "image" | "audio" | null;
  links: number[];
  tags: string[];
  highlight_count: number;
  created_at: number;
  updated_at: number;
}

export interface Container {
  id: number;
  kind: ParaKind;
  name: string;
  description: string;
  due_date: string | null;
  archived: boolean;
  area_id: number | null;
  item_count: number;
  created_at: number;
  updated_at: number;
}

export interface Highlight {
  id: number;
  item_id: number;
  text: string;
  level: number;
  created_at: number;
}

export interface Output {
  id: number;
  title: string;
  body: string;
  status: "draft" | "done";
  container_id: number | null;
  item_ids: number[];
  created_at: number;
  updated_at: number;
}

export interface Rule {
  id: number;
  field: "domain" | "keyword" | "source";
  pattern: string;
  container_id: number | null;
  tag: string | null;
}

export interface Suggestion {
  container_id: number;
  name: string;
  kind: ParaKind;
  score: number;
  reasons: string[];
}

export interface Stats {
  inbox: number;
  stale: number;
  total: number;
  projects: number;
  areas: number;
  resources: number;
  archived: number;
  outputs: number;
}

export interface AppInfo {
  data_dir: string;
  thumbs_dir: string;
  attachments_dir: string;
  platform: "desktop" | "android" | "ios";
  version: string;
  /** Nomor build CI; null = build lokal. */
  build: number | null;
  channel: string;
}

export interface UpdateInfo {
  available: boolean;
  current: string;
  tag: string;
  name: string;
  url: string;
  download_url: string | null;
  notes: string;
  published_at: string;
  latest_tag: string;
  latest_published_at: string;
}

export interface ItemFilter {
  scope?: "inbox" | "all" | "container" | "archived" | "pinned" | "stale";
  container_id?: number;
  source?: string;
  tag?: string;
  query?: string;
  limit?: number;
  offset?: number;
}

export interface ItemPatch {
  title?: string;
  note?: string;
  summary?: string;
  kind?: Item["kind"];
  container_id?: number | null;
  archived?: boolean;
  pinned?: boolean;
  tags?: string[];
}

export const api = {
  capture: (input: { text: string; note?: string; kind?: string; container_id?: number | null; tags?: string[] }) =>
    invoke<{ item: Item; duplicate: boolean }>("capture", { input }),
  refetchMeta: (id: number) => invoke<Item>("refetch_meta", { id }),
  listItems: (filter: ItemFilter = {}) => invoke<Item[]>("list_items", { filter }),
  getItem: (id: number, open = false) => invoke<Item>("get_item", { id, open }),
  suggest: (itemId: number) => invoke<Suggestion[]>("suggest_containers", { itemId }),
  related: (itemId: number) => invoke<Item[]>("related_items", { itemId }),
  linkItem: (itemId: number, containerId: number) => invoke<Item>("link_item", { itemId, containerId }),
  unlinkItem: (itemId: number, containerId: number) => invoke<Item>("unlink_item", { itemId, containerId }),
  retryPendingMeta: () => invoke<number>("retry_pending_meta"),
  attachFile: (itemId: number, kind: "image" | "audio", data: ArrayBuffer, ext = "") =>
    invoke<Item>("attach_file", new Uint8Array(data), {
      headers: { "x-item-id": String(itemId), "x-kind": kind, "x-ext": ext },
    }),
  removeAttachment: (itemId: number) => invoke<Item>("remove_attachment", { itemId }),
  cacheInfo: () =>
    invoke<{ thumbs_bytes: number; thumbs: number; attachments_bytes: number; attachments: number; removed: number }>(
      "cache_info",
    ),
  exportMarkdown: () => invoke<string>("export_markdown"),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  installUpdateDesktop: (url: string) => invoke<string>("install_update_desktop", { url }),
  updateItem: (id: number, patch: ItemPatch) => invoke<Item>("update_item", { id, patch }),
  deleteItem: (id: number) => invoke<void>("delete_item", { id }),
  listTags: () => invoke<[string, number][]>("list_tags"),

  listContainers: (includeArchived = true) => invoke<Container[]>("list_containers", { includeArchived }),
  createContainer: (kind: ParaKind, name: string, description = "", dueDate: string | null = null) =>
    invoke<Container>("create_container", { kind, name, description, dueDate }),
  updateContainer: (
    id: number,
    patch: Partial<{ kind: ParaKind; name: string; description: string; due_date: string; archived: boolean; area_id: number | null }>,
  ) => invoke<Container>("update_container", { id, patch }),
  deleteContainer: (id: number) => invoke<void>("delete_container", { id }),

  listHighlights: (itemId: number) => invoke<Highlight[]>("list_highlights", { itemId }),
  addHighlight: (itemId: number, text: string) => invoke<Highlight[]>("add_highlight", { itemId, text }),
  setHighlightLevel: (id: number, level: number) => invoke<Highlight[]>("set_highlight_level", { id, level }),
  deleteHighlight: (id: number) => invoke<Highlight[]>("delete_highlight", { id }),

  listOutputs: () => invoke<Output[]>("list_outputs"),
  saveOutput: (output: {
    id?: number | null;
    title: string;
    body: string;
    status?: string;
    container_id?: number | null;
    item_ids: number[];
  }) => invoke<Output>("save_output", { output }),
  deleteOutput: (id: number) => invoke<void>("delete_output", { id }),

  listRules: () => invoke<Rule[]>("list_rules"),
  createRule: (field: string, pattern: string, containerId: number | null, tag: string | null) =>
    invoke<Rule>("create_rule", { field, pattern, containerId, tag }),
  deleteRule: (id: number) => invoke<void>("delete_rule", { id }),

  getSettings: () => invoke<Record<string, unknown>>("get_settings"),
  setSetting: (key: string, value: unknown) => invoke<void>("set_setting", { key, value }),
  stats: () => invoke<Stats>("stats"),
  appInfo: () => invoke<AppInfo>("app_info"),
  exportJson: () => invoke<{ path: string; json: string }>("export_json"),
  showQuickCapture: () => invoke<void>("show_quick_capture"),
  hotkeyLabel: () => invoke<string | null>("hotkey_label"),
};

/** Plugin Android (share sheet + bubble). Di desktop semua aman dan kosong. */
export interface PendingShare {
  type: "share" | "bubble";
  text?: string;
  subject?: string;
}

export const capturePlugin = {
  pendingShares: () => invoke<{ shares: PendingShare[] }>("plugin:capture|get_pending_shares"),
  overlayStatus: () =>
    invoke<{ supported: boolean; granted: boolean; running: boolean; powerSave?: boolean }>("plugin:capture|overlay_status"),
  requestOverlayPermission: () => invoke("plugin:capture|request_overlay_permission"),
  startBubble: () => invoke("plugin:capture|start_bubble"),
  stopBubble: () => invoke("plugin:capture|stop_bubble"),
  onShare: (cb: () => void) => addPluginListener("capture", "share", cb),
  safeArea: () => invoke<SafeArea>("plugin:capture|safe_area"),
  installUpdate: (url: string) => invoke<{ status: string }>("plugin:capture|install_update", { url }),
  onUpdateProgress: (cb: (p: { done: number; total: number }) => void) =>
    addPluginListener<{ done: number; total: number }>("capture", "update-progress", cb),
  onInsets: (cb: (s: SafeArea) => void) => addPluginListener<SafeArea>("capture", "insets", cb),
};

export type SafeArea = { top: number; bottom: number };

/** Android: jarak yang tertutup status bar / navigation bar (dari plugin native). */
export function applySafeArea(s: SafeArea) {
  const root = document.documentElement.style;
  root.setProperty("--native-safe-t", `${s.top || 0}px`);
  root.setProperty("--native-safe-b", `${s.bottom || 0}px`);
}

let thumbsDir = "";
let attachmentsDir = "";
export function setDirs(info: AppInfo) {
  thumbsDir = info.thumbs_dir.replace(/[\\/]+$/, "");
  attachmentsDir = info.attachments_dir.replace(/[\\/]+$/, "");
}
export function attachmentUrl(item: Item): string | null {
  if (!item.attachment || !attachmentsDir) return null;
  const sep = attachmentsDir.includes("\\") ? "\\" : "/";
  return convertFileSrc(`${attachmentsDir}${sep}${item.attachment}`);
}
export function thumbUrl(item: Item): string | null {
  if (!item.thumb || !thumbsDir) return null;
  const sep = thumbsDir.includes("\\") ? "\\" : "/";
  // `?v=` supaya thumbnail baru langsung tampil setelah refetch.
  return convertFileSrc(`${thumbsDir}${sep}${item.thumb}`) + `?v=${item.updated_at}`;
}

export const SOURCE_LABEL: Record<string, string> = {
  web: "Web",
  youtube: "YouTube",
  instagram: "Instagram",
  tiktok: "TikTok",
  telegram: "Telegram",
  whatsapp: "WhatsApp",
  manual: "Catatan",
};

export const PARA_LABEL: Record<ParaKind, string> = {
  project: "Projects",
  area: "Areas",
  resource: "Resources",
};

export const PARA_HINT: Record<ParaKind, string> = {
  project: "Punya tujuan dan tenggat. Selesai → arsipkan.",
  area: "Tanggung jawab jangka panjang tanpa tenggat (kesehatan, keuangan, kerja).",
  resource: "Topik yang menarik dan mungkin berguna nanti.",
};

export function timeAgo(ms: number): string {
  const s = Math.max(1, Math.round((Date.now() - ms) / 1000));
  if (s < 60) return "baru saja";
  const m = Math.round(s / 60);
  if (m < 60) return `${m} mnt lalu`;
  const h = Math.round(m / 60);
  if (h < 24) return `${h} jam lalu`;
  const d = Math.round(h / 24);
  if (d < 7) return `${d} hari lalu`;
  return new Date(ms).toLocaleDateString("id-ID", { day: "numeric", month: "short", year: "numeric" });
}

export function errText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

export const DAY = 86_400_000;
export const isStale = (item: Item) => item.container_id == null && !item.archived && Date.now() - item.created_at > 14 * DAY;

export const REVIEW_DAYS = ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
