import { api, type AppInfo, type Container, type Stats, type UpdateInfo } from "./api";

export type Route =
  | { name: "inbox" }
  | { name: "para"; kind: "project" | "area" | "resource" | "archive" }
  | { name: "container"; id: number }
  | { name: "item"; id: number }
  | { name: "search"; q: string; tag: string }
  | { name: "express" }
  | { name: "output"; id: number | null; from: number[] }
  | { name: "settings" }
  | { name: "review" }
  | { name: "quick" };

export function parseHash(hash: string): Route {
  const [path, qs] = hash.replace(/^#\/?/, "").split("?");
  const p = path.split("/").filter(Boolean);
  const params = new URLSearchParams(qs ?? "");
  switch (p[0]) {
    case "para":
      return { name: "para", kind: (p[1] as any) ?? "project" };
    case "c":
      return { name: "container", id: Number(p[1]) };
    case "item":
      return { name: "item", id: Number(p[1]) };
    case "search":
      return { name: "search", q: params.get("q") ?? "", tag: params.get("tag") ?? "" };
    case "express":
      return p[1]
        ? {
            name: "output",
            id: p[1] === "new" ? null : Number(p[1]),
            from: (params.get("items") ?? "").split(",").filter(Boolean).map(Number),
          }
        : { name: "express" };
    case "settings":
      return { name: "settings" };
    case "review":
      return { name: "review" };
    case "quick":
      return { name: "quick" };
    default:
      return { name: "inbox" };
  }
}

export function go(path: string) {
  location.hash = path.startsWith("#") ? path : `#/${path.replace(/^\//, "")}`;
}

class AppStore {
  route = $state<Route>(parseHash(location.hash));
  containers = $state<Container[]>([]);
  stats = $state<Stats | null>(null);
  info = $state<AppInfo | null>(null);
  settings = $state<Record<string, unknown>>({});
  toast = $state<string | null>(null);
  /** Rilis baru yang tersedia (hasil cek pembaruan). */
  update = $state<UpdateInfo | null>(null);
  /** Naik setiap kali data berubah supaya view memuat ulang. */
  version = $state(0);
  private toastTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    window.addEventListener("hashchange", () => (this.route = parseHash(location.hash)));
  }

  get activeContainers() {
    return this.containers.filter((c) => !c.archived);
  }

  container(id: number | null | undefined) {
    return id == null ? undefined : this.containers.find((c) => c.id === id);
  }

  async refresh() {
    const [containers, stats, settings] = await Promise.all([api.listContainers(true), api.stats(), api.getSettings()]);
    this.containers = containers;
    this.stats = stats;
    this.settings = settings;
    this.version++;
  }

  setting<T>(key: string, fallback: T): T {
    const v = this.settings[key];
    return v === undefined || v === null ? fallback : (v as T);
  }

  async saveSetting(key: string, value: unknown) {
    await api.setSetting(key, value);
    this.settings = { ...this.settings, [key]: value };
  }

  /** Hari ini jadwal review Inbox dan belum direview hari ini? */
  get reviewDue(): boolean {
    const day = this.setting<number>("review_day", 0);
    if (day < 0 || !this.stats?.inbox) return false;
    const today = new Date();
    if (today.getDay() !== day) return false;
    const last = this.setting<number>("last_review_at", 0);
    return new Date(last).toDateString() !== today.toDateString();
  }

  /**
   * Cek pembaruan di GitHub Releases. Otomatis paling sering tiap 6 jam,
   * bisa dimatikan di Pengaturan. `force` = tombol "Cek sekarang".
   */
  async checkUpdate(force = false): Promise<UpdateInfo | null> {
    if (!this.info?.build) return null;
    if (!force) {
      if (!this.setting<boolean>("check_updates", true)) return null;
      const last = Number(localStorage.getItem("sipindel:update-checked") || 0);
      if (Date.now() - last < 6 * 3600_000) {
        const cached = localStorage.getItem("sipindel:update");
        this.update = cached ? (JSON.parse(cached) as UpdateInfo) : null;
        return this.update;
      }
    }
    const u = await api.checkUpdate();
    localStorage.setItem("sipindel:update-checked", String(Date.now()));
    localStorage.setItem("sipindel:update", JSON.stringify(u.available ? u : null));
    this.update = u.available ? u : null;
    return u;
  }

  /** Banner disembunyikan untuk rilis ini (muncul lagi kalau ada rilis lebih baru). */
  get updateBanner(): UpdateInfo | null {
    const u = this.update;
    if (!u) return null;
    return localStorage.getItem("sipindel:update-dismissed") === u.tag ? null : u;
  }

  dismissUpdate() {
    if (this.update) localStorage.setItem("sipindel:update-dismissed", this.update.tag);
    this.update = this.update ? { ...this.update } : null;
  }

  notify(msg: string) {
    this.toast = msg;
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => (this.toast = null), 2600);
  }
}

export const app = new AppStore();
