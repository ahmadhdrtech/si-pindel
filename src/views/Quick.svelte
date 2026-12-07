<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { listen } from "@tauri-apps/api/event";
  import { readText } from "@tauri-apps/plugin-clipboard-manager";
  import { app } from "../lib/store.svelte";
  import CaptureBar from "../components/CaptureBar.svelte";

  /** Dipakai di jendela tangkap cepat (desktop) dan sebagai lembar bawah (Android). */
  let {
    initialText = "",
    useClipboard = true,
    onclose,
  }: { initialText?: string; useClipboard?: boolean; onclose?: () => void } = $props();

  let bar: ReturnType<typeof CaptureBar> | undefined = $state();
  let key = $state(0);
  let saved = $state<string | null>(null);

  async function prefill() {
    saved = null;
    if (initialText) {
      bar?.setText(initialText);
      return;
    }
    if (!useClipboard) return;
    try {
      const t = (await readText())?.trim() ?? "";
      // Hanya isi otomatis kalau clipboard berisi link: teks lain bisa saja rahasia.
      if (/^https?:\/\/\S+$/.test(t) || /https?:\/\/\S+/.test(t) && t.length < 400) bar?.setText(t);
    } catch {}
  }

  function close() {
    if (onclose) onclose();
    else getCurrentWindow().hide();
  }

  $effect(() => {
    prefill();
    if (onclose) return;
    const un = listen("quick-open", () => {
      key++;
      setTimeout(prefill, 30);
    });
    const esc = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("keydown", esc);
    return () => {
      un.then((f) => f());
      window.removeEventListener("keydown", esc);
    };
  });
</script>

<div class="quick">
  <div class="row">
    <img src="/icon.png" alt="" width="22" height="22" />
    <h2 class="grow">Tangkap cepat</h2>
    <button class="ghost icon" onclick={close} title="Tutup (Esc)">✕</button>
  </div>
  {#key key}
    <CaptureBar
      draftKey="quick"
      bind:this={bar}
      autofocus
      oncaptured={(item) => {
        saved = item.title || item.url || "Tersimpan";
        app.notify("Masuk Inbox ✓");
        setTimeout(close, 650);
      }}
    />
  {/key}
  <p class="faint">{saved ? `✓ ${saved}` : "Masuk ke Inbox. Atur belakangan saat sempat."}</p>
</div>

<style>
  .quick {
    padding: 0.9rem;
    display: grid;
    gap: 0.6rem;
  }
</style>
