<script lang="ts">
  import { app } from "../lib/store.svelte";

  /** Rekam voice note pakai MediaRecorder bawaan webview. Tanpa transkrip. */
  let { onrecorded }: { onrecorded: (data: ArrayBuffer, ext: string) => void | Promise<void> } = $props();

  let rec: MediaRecorder | null = $state(null);
  let seconds = $state(0);
  let timer: ReturnType<typeof setInterval> | undefined;

  function pickMime(): { mime: string; ext: string } {
    const options = [
      { mime: "audio/webm;codecs=opus", ext: "webm" },
      { mime: "audio/ogg;codecs=opus", ext: "ogg" },
      { mime: "audio/mp4", ext: "m4a" },
      { mime: "audio/webm", ext: "webm" },
    ];
    for (const o of options) if (typeof MediaRecorder !== "undefined" && MediaRecorder.isTypeSupported?.(o.mime)) return o;
    return { mime: "", ext: "webm" };
  }

  async function start() {
    if (typeof MediaRecorder === "undefined" || !navigator.mediaDevices?.getUserMedia) {
      app.notify("Perekaman suara belum didukung di perangkat ini");
      return;
    }
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const { mime, ext } = pickMime();
      const r = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
      const chunks: Blob[] = [];
      r.ondataavailable = (e) => e.data.size && chunks.push(e.data);
      r.onstop = async () => {
        stream.getTracks().forEach((t) => t.stop());
        clearInterval(timer);
        rec = null;
        const blob = new Blob(chunks, { type: r.mimeType || mime });
        if (blob.size > 0) await onrecorded(await blob.arrayBuffer(), ext);
      };
      r.start();
      rec = r;
      seconds = 0;
      timer = setInterval(() => {
        seconds++;
        if (seconds >= 300) stop(); // maks 5 menit
      }, 1000);
    } catch {
      app.notify("Izin mikrofon ditolak");
    }
  }

  function stop() {
    rec?.state === "recording" && rec.stop();
  }

  $effect(() => () => stop());
</script>

{#if rec}
  <button type="button" class="rec" onclick={stop}>⏹ {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, "0")}</button>
{:else}
  <button type="button" class="ghost" onclick={start} title="Rekam voice note">🎙 Suara</button>
{/if}

<style>
  .rec {
    background: var(--danger);
    color: #fff;
    border-color: var(--danger);
    font-variant-numeric: tabular-nums;
  }
</style>
