<script lang="ts">
  import { untrack } from "svelte";
  import { readText } from "@tauri-apps/plugin-clipboard-manager";
  import { api, errText, type Item } from "../lib/api";
  import { app } from "../lib/store.svelte";

  let {
    containerId = null,
    initialText = "",
    autofocus = false,
    oncaptured,
  }: {
    containerId?: number | null;
    initialText?: string;
    autofocus?: boolean;
    oncaptured?: (item: Item, duplicate: boolean) => void;
  } = $props();

  let text = $state(untrack(() => initialText));
  let note = $state("");
  let idea = $state(false);
  let busy = $state(false);
  let showNote = $state(false);
  let input: HTMLTextAreaElement | undefined = $state();

  $effect(() => {
    if (autofocus) input?.focus();
  });

  const hasUrl = $derived(/https?:\/\/\S+/.test(text));

  export function setText(t: string) {
    text = t;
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
