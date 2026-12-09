import { listen } from "@tauri-apps/api/event";
import { api, capturePlugin, errText, type AppInfo, type Container, type Stats, type UpdateInfo } from "./api";

export type Route =
  | { name: "home"; q: string; tag: string }
  | { name: "para"; kind: "project" | "area" | "resource" | "archive" }
  | { name: "container"; id: number }
  | { name: "item"; id: number }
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
      // "", "home", serta alamat lama "inbox" dan "search" semuanya ke Home.
      return { name: "home", q: params.get("q") ?? "", tag: params.get("tag") ?? "" };
  }
}

/** Tingkat halaman: 0 = Home, 1 = menu utama, 2+ = halaman di dalamnya. */
export function level(r: Route): number {
  switch (r.name) {
    case "home":
      return 0;
    case "para":
    case "express":
    case "settings":
    case "review":
    case "quick":
      return 1;
    case "container":
    case "output":
      return 2;
    case "item":
      return 3;
  }
}

/** Ganti halaman tanpa menambah riwayat (dipakai tombol kembali Android). */
export function replaceRoute(path: string) {
  location.replace(path.startsWith("#") ? path : `#/${path.replace(/^\//, "")}`);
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
  /** Hasil cek terakhir (ada atau tidak ada versi baru) + waktunya. */
  lastCheck = $state<{ info: UpdateInfo; at: number } | null>(
    (() => {
      try {
        return JSON.parse(localStorage.getItem("sipindel:update-last") || "null");
      } catch {
        return null;
      }
    })(),
  );
  /** Naik setiap kali data berubah supaya view memuat ulang. */
  version = $state(0);
  private toastTimer: ReturnType<typeof setTimeout> | undefined;

  /** Halaman daftar terakhir (Home / folder / Review) asal membuka sebuah item. */
  listHash = "#/";
  /** Naik saat Ctrl+K: Home memfokuskan kotak cari. */
  searchFocus = $state(0);
  /** Home sedang menampilkan hasil cari (tombol kembali membersihkannya dulu). */
  homeSearching = false;
  /** Naik untuk meminta Home membersihkan pencarian. */
  clearSearch = $state(0);

  constructor() {
    window.addEventListener("hashchange", () => {
      this.route = parseHash(location.hash);
      if (this.route.name !== "item") this.listHash = location.hash || "#/";
    });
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
    this.lastCheck = { info: u, at: Date.now() };
    localStorage.setItem("sipindel:update-last", JSON.stringify(this.lastCheck));
    localStorage.setItem("sipindel:update", JSON.stringify(u.available ? u : null));
    this.update = u.available ? u : null;
    return u;
  }

  /** Progres update yang sedang berjalan (byte). */
  updating = $state<{ done: number; total: number } | null>(null);

  /**
   * Update dari dalam app. Android: unduh APK lalu buka layar "Pasang" (data tetap,
   * karena paket & kuncinya sama). Desktop: unduh installer lalu jalankan.
   */
  async installUpdate() {
    const u = this.update;
    if (!u || this.updating) return;
    const url = u.download_url;
    if (!url) {
      this.notify("File untuk perangkat ini tidak ada di rilis, buka halaman rilisnya");
      return;
    }
    this.updating = { done: 0, total: -1 };
    const onP = (p: { done: number; total: number }) => (this.updating = { done: p.done, total: p.total });
    let stop: (() => void) | undefined;
    try {
      if (this.info?.platform === "android") {
        const l = await capturePlugin.onUpdateProgress(onP);
        stop = () => l.unregister();
        const r = await capturePlugin.installUpdate(url);
        if (r.status === "needs_permission") {
          this.notify("Izinkan “Instal aplikasi tak dikenal” untuk Si Pindel, lalu tekan Update lagi");
        } else {
          this.notify("Tekan “Update” di layar Android. Data kamu tetap aman.");
        }
      } else {
        stop = await listen<{ done: number; total: number }>("update-progress", (e) => onP(e.payload));
        await api.installUpdateDesktop(url);
        this.notify("Installer dibuka. Ikuti langkahnya; data kamu tetap aman.");
      }
    } catch (e) {
      this.notify(errText(e));
    } finally {
      stop?.();
      this.updating = null;
    }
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
