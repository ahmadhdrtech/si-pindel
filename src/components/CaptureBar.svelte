<script lang="ts">
  import { untrack } from "svelte";
  import { readText } from "@tauri-apps/plugin-clipboard-manager";
  import { api, errText, type Item } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import VoiceRecorder from "./VoiceRecorder.svelte";
  import { clearDraft, loadDraft, saveDraft } from "../lib/draft";

  let {
    containerId = null,
    initialText = "",
    autofocus = false,
    draftKey,
    oncaptured,
  }: {
    containerId?: number | null;
    initialText?: string;
    autofocus?: boolean;
    /** Kunci draft; default per tempat (Inbox / project). */
    draftKey?: string;
    oncaptured?: (item: Item, duplicate: boolean) => void;
  } = $props();

  let text = $state(untrack(() => initialText));
  let note = $state("");
  let idea = $state(false);
  let busy = $state(false);
  let showNote = $state(false);
  let input: HTMLTextAreaElement | undefined = $state();

  // Draft: pulihkan tulisan yang belum disimpan, simpan otomatis tiap ketikan.
  const dKey = untrack(() => draftKey ?? `capture:${containerId ?? "inbox"}`);
  type Draft = { text: string; note: string; idea: boolean };
  untrack(() => {
    const d = loadDraft<Draft>(dKey);
    if (d && !text) {
      text = d.text ?? "";
      note = d.note ?? "";
      idea = !!d.idea;
      showNote = !!note;
      if (text || note) app.notify("Draft dipulihkan");
    }
  });
  $effect(() => {
    const d: Draft = { text, note, idea };
    saveDraft(dKey, d, !text.trim() && !note.trim());
  });

  $effect(() => {
    if (autofocus) input?.focus();
  });

  const hasUrl = $derived(/https?:\/\/\S+/.test(text));

  export function setText(t: string) {
    // Jangan timpa draft yang sedang ditulis: tambahkan di bawahnya.
    text = text.trim() && !text.includes(t) ? `${text.trim()}\n${t}` : t;
    input?.focus();
  }

  export async function pasteFromClipboard() {
    try {
      const t = (await readText())?.trim();
      if (t) text = text ? `${text} ${t}` : t;
    } catch {
      app.notify("Clipboard kosong atau tidak bisa dibaca");
    }
    input?.focus();
  }

  async function save(e?: Event) {
    e?.preventDefault();
    if (!text.trim() && !note.trim()) return;
    busy = true;
    try {
      const res = await api.capture({
        text: text.trim() || note.trim(),
        note: text.trim() ? note.trim() : "",
        kind: idea ? "idea" : undefined,
        container_id: containerId,
      });
      text = "";
      note = "";
      showNote = false;
      idea = false;
      clearDraft(dKey);
      app.notify(res.duplicate ? "Link sudah ada, catatan ditambahkan" : "Tersimpan ✓");
      await app.refresh();
      oncaptured?.(res.item, res.duplicate);
    } catch (err) {
      app.notify(errText(err));
    } finally {
      busy = false;
      input?.focus();
    }
  }

  let fileInput: HTMLInputElement | undefined = $state();
  const stamp = () => new Date().toLocaleString("id-ID", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

  /** Simpan item baru beserta lampirannya (screenshot/foto atau voice note). */
  async function captureWith(kind: "image" | "audio", data: ArrayBuffer, ext = "") {
    busy = true;
    try {
      const base = text.trim() || note.trim() || (kind === "image" ? `Screenshot ${stamp()}` : `Voice note ${stamp()}`);
      const res = await api.capture({
        text: base,
        note: text.trim() ? note.trim() : "",
        kind: kind === "audio" ? "idea" : undefined,
        container_id: containerId,
      });
      const item = await api.attachFile(res.item.id, kind, data, ext);
      text = "";
      note = "";
      showNote = false;
      app.notify(kind === "image" ? "Screenshot tersimpan ✓" : "Voice note tersimpan ✓");
      await app.refresh();
      oncaptured?.(item, res.duplicate);
    } catch (err) {
      app.notify(errText(err));
    } finally {
      busy = false;
    }
  }

  async function pickImage(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const f = el.files?.[0];
    el.value = "";
    if (f) await captureWith("image", await f.arrayBuffer());
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey || (!e.shiftKey && !text.includes("\n") && hasUrl))) {
      save(e);
    }
  }
</script>

<form class="capture card" onsubmit={save}>
  <!-- svelte-ignore a11y_autofocus -->
  <textarea
    bind:this={input}
    bind:value={text}
    {autofocus}
    rows="2"
    placeholder={idea ? "Tulis idemu…" : "Tempel link (YouTube, IG, TikTok, web…) atau tulis catatan"}
    onkeydown={keydown}
  ></textarea>
  {#if showNote && (hasUrl || text.length > 0)}
    <textarea bind:value={note} rows="2" placeholder="Kenapa ini penting? (opsional)"></textarea>
  {/if}
  <div class="row wrap">
    <button type="button" class="ghost" onclick={pasteFromClipboard} title="Tempel dari clipboard">📋 Tempel</button>
    {#if hasUrl}
      <button type="button" class="ghost" onclick={() => (showNote = !showNote)}>✎ Catatan</button>
    {:else}
      <button type="button" class="ghost" class:on={idea} onclick={() => (idea = !idea)} aria-pressed={idea}>💡 Ide</button>
    {/if}
    {#if app.setting("enable_image", false)}
      <input bind:this={fileInput} type="file" accept="image/*" class="sr" onchange={pickImage} />
      <button type="button" class="ghost" disabled={busy} onclick={() => fileInput?.click()} title="Simpan screenshot/foto">📷</button>
    {/if}
    {#if app.setting("enable_voice", false)}
      <VoiceRecorder onrecorded={(d, ext) => captureWith("audio", d, ext)} />
    {/if}
    <span class="grow"></span>
    <span class="faint hint">Ctrl+Enter</span>
    <button class="primary" type="submit" disabled={busy || (!text.trim() && !note.trim())}>
      {busy ? "Menyimpan…" : "Simpan"}
    </button>
  </div>
</form>

<style>
  .capture {
    padding: 0.75rem;
    display: grid;
    gap: 0.5rem;
  }
  textarea {
    border: none;
    box-shadow: none !important;
    padding: 0.35rem 0.2rem;
    min-height: 0;
    resize: none;
    background: transparent;
  }
  textarea + textarea {
    border-top: 1px dashed var(--line);
    border-radius: 0;
  }
  .on {
    background: var(--accent-soft);
  }
  @media (max-width: 640px) {
    .hint {
      display: none;
    }
  }
</style>
