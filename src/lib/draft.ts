/**
 * Draft lokal (localStorage) supaya tulisan yang belum disimpan tidak hilang
 * saat pindah aplikasi, HP mematikan app di background, atau halaman dimuat ulang.
 */
const PREFIX = "sipindel:draft:";

export function loadDraft<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(PREFIX + key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

export function saveDraft(key: string, value: unknown, isEmpty = false) {
  try {
    if (isEmpty) localStorage.removeItem(PREFIX + key);
    else localStorage.setItem(PREFIX + key, JSON.stringify(value));
  } catch {}
}

export function clearDraft(key: string) {
  try {
    localStorage.removeItem(PREFIX + key);
  } catch {}
}

/** Panggil `fn` saat app ke background / ditutup (blur tidak selalu terpanggil di Android). */
export function onLeave(fn: () => void): () => void {
  const vis = () => document.visibilityState === "hidden" && fn();
  document.addEventListener("visibilitychange", vis);
  window.addEventListener("pagehide", fn);
  return () => {
    document.removeEventListener("visibilitychange", vis);
    window.removeEventListener("pagehide", fn);
  };
}
