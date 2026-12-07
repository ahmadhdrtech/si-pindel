<script lang="ts">
  import { api, attachmentUrl, errText, type Item } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import VoiceRecorder from "./VoiceRecorder.svelte";

  let { item, onchange }: { item: Item; onchange: (item: Item) => void } = $props();

  const url = $derived(attachmentUrl(item));
  const allowImage = $derived(app.setting("enable_image", false) || item.attachment_kind === "image");
  const allowVoice = $derived(app.setting("enable_voice", false) || item.attachment_kind === "audio");
  let busy = $state(false);
  let fileInput: HTMLInputElement | undefined = $state();

  async function upload(kind: "image" | "audio", data: ArrayBuffer, ext = "") {
    busy = true;
    try {
      onchange(await api.attachFile(item.id, kind, data, ext));
      app.notify(kind === "image" ? "Gambar dilampirkan" : "Voice note disimpan");
      app.refresh();
    } catch (e) {
      app.notify(errText(e));
    } finally {
      busy = false;
    }
  }

  async function pick(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (f) await upload("image", await f.arrayBuffer());
    (e.currentTarget as HTMLInputElement).value = "";
  }

  async function remove() {
    onchange(await api.removeAttachment(item.id));
    app.refresh();
  }
</script>

{#if allowImage || allowVoice || item.attachment}
  <section class="card block">
    <h2>Lampiran</h2>
    {#if url && item.attachment_kind === "image"}
      <img src={url} alt="Lampiran" class="att" />
    {:else if url && item.attachment_kind === "audio"}
      <!-- svelte-ignore a11y_media_has_caption -->
      <audio controls src={url} preload="none"></audio>
    {/if}
    <div class="row wrap">
      {#if allowImage}
        <input bind:this={fileInput} type="file" accept="image/*" class="sr" onchange={pick} />
        <button disabled={busy} onclick={() => fileInput?.click()}>📷 {item.attachment_kind === "image" ? "Ganti gambar" : "Screenshot / foto"}</button>
      {/if}
      {#if allowVoice}
        <VoiceRecorder onrecorded={(d, ext) => upload("audio", d, ext)} />
      {/if}
      {#if item.attachment}
        <span class="grow"></span>
        <button class="ghost danger" onclick={remove}>Hapus lampiran</button>
      {/if}
    </div>
    <p class="faint">Satu lampiran per item. Gambar diperkecil maks 1600px; jadi thumbnail kalau item belum punya.</p>
  </section>
{/if}

<style>
  .block {
    padding: 1rem;
    display: grid;
    gap: 0.7rem;
  }
  .att {
    max-width: 100%;
    max-height: 420px;
    object-fit: contain;
    border-radius: 10px;
    background: var(--surface-2);
    justify-self: start;
  }
  audio {
    width: 100%;
  }
</style>
