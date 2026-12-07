<script lang="ts">
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { api, errText, type Highlight, type Item } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import OrganizeSelect from "../components/OrganizeSelect.svelte";
  import SourceIcon from "../components/SourceIcon.svelte";
  import { onLeave } from "../lib/draft";

  let { id, from = [] }: { id: number | null; from?: number[] } = $props();

  let outId = $state<number | null>(null);
  let title = $state("");
  let body = $state("");
  let status = $state<"draft" | "done">("draft");
  let containerId = $state<number | null>(null);
  let sources = $state<Item[]>([]);
  let hl = $state<Record<number, Highlight[]>>({});
  let pickQuery = $state("");
  let pickResults = $state<Item[]>([]);
  let dirty = $state(false);
  let bodyEl: HTMLTextAreaElement | undefined = $state();

  async function loadSources(ids: number[]) {
    const items = await Promise.all(ids.map((i) => api.getItem(i).catch(() => null)));
    sources = items.filter((x): x is Item => !!x);
    for (const s of sources) api.listHighlights(s.id).then((h) => (hl[s.id] = h));
  }

  $effect(() => {
    if (id != null) {
      api.listOutputs().then((all) => {
        const o = all.find((x) => x.id === id);
        if (!o) return;
        outId = o.id;
        title = o.title;
        body = o.body;
        status = o.status;
        containerId = o.container_id;
        loadSources(o.item_ids);
      });
    } else {
      outId = null;
      title = "";
      body = "";
      loadSources(from);
      // Ikut container dari item pertama (mis. dibuka dari halaman project).
      api.getItem(from[0] ?? -1).then((i) => (containerId = i.container_id)).catch(() => {});
    }
  });

  $effect(() => {
    const q = pickQuery.trim();
    if (!q) {
      pickResults = [];
      return;
    }
    const t = setTimeout(() => api.listItems({ scope: "all", query: q, limit: 8 }).then((r) => (pickResults = r)), 150);
    return () => clearTimeout(t);
  });

  // Simpan otomatis saat app ke background supaya tulisan tidak hilang.
  $effect(() => onLeave(() => dirty && (title.trim() || body.trim()) && save(true)));

  async function save(quiet = false) {
    try {
      const o = await api.saveOutput({
        id: outId,
        title,
        body,
        status,
        container_id: containerId,
        item_ids: sources.map((s) => s.id),
      });
      if (outId == null) history.replaceState(null, "", `#/express/${o.id}`);
      outId = o.id;
      title = o.title;
      dirty = false;
      if (!quiet) app.notify("Tersimpan ✓");
      app.refresh();
    } catch (e) {
      app.notify(errText(e));
    }
  }

  function insert(text: string) {
    const el = bodyEl;
    const pos = el ? el.selectionEnd : body.length;
    const prefix = body && !body.slice(0, pos).endsWith("\n") ? "\n" : "";
    body = body.slice(0, pos) + prefix + text + "\n" + body.slice(pos);
    dirty = true;
    el?.focus();
  }

  function addSource(i: Item) {
    if (!sources.some((s) => s.id === i.id)) {
      sources = [...sources, i];
      api.listHighlights(i.id).then((h) => (hl[i.id] = h));
      dirty = true;
    }
    pickQuery = "";
  }

  function removeSource(i: Item) {
    sources = sources.filter((s) => s.id !== i.id);
    dirty = true;
  }

  async function copy() {
    const refs = sources.filter((s) => s.url).map((s) => `- [${s.title || s.url}](${s.url})`);
    await writeText(`# ${title}\n\n${body}${refs.length ? `\n\n---\nSumber:\n${refs.join("\n")}` : ""}`);
    app.notify("Disalin sebagai Markdown");
  }

  let confirmDelete = $state(false);
  async function remove() {
    if (outId == null) return go("express");
    if (!confirmDelete) {
      confirmDelete = true;
      setTimeout(() => (confirmDelete = false), 3000);
      return;
    }
    await api.deleteOutput(outId);
    await app.refresh();
    go("express");
  }
</script>

<div class="page wide">
  <div class="row wrap">
    <button class="ghost" onclick={() => go("express")}>← Express</button>
    <span class="grow"></span>
    <select bind:value={status} onchange={() => (dirty = true)} style="width:auto">
      <option value="draft">Draft</option>
      <option value="done">Selesai</option>
    </select>
    <button onclick={copy}>Salin MD</button>
    <button class="primary" onclick={() => save()}>{dirty ? "Simpan*" : "Simpan"}</button>
  </div>

  <div class="layout">
    <section class="card editor">
      <input class="title" placeholder="Judul tulisan / output" bind:value={title} oninput={() => (dirty = true)} />
      <textarea
        bind:this={bodyEl}
        bind:value={body}
        oninput={() => (dirty = true)}
        onblur={() => dirty && outId != null && save(true)}
        placeholder="Mulai menulis. Klik highlight di samping untuk menyisipkannya."
      ></textarea>
      <div class="row wrap foot">
        <span class="faint">Masuk ke:</span>
        <OrganizeSelect compact value={containerId} allowInbox onchange={(v) => ((containerId = v), (dirty = true))} />
        <span class="grow"></span>
        <button class="danger ghost" onclick={remove}>{confirmDelete ? "Yakin hapus?" : "Hapus"}</button>
      </div>
    </section>

    <aside class="stack side">
      <h2>Bahan ({sources.length})</h2>
      <input type="search" placeholder="Tambah bahan: cari item…" bind:value={pickQuery} />
      {#if pickResults.length}
        <div class="picks card">
          {#each pickResults as r (r.id)}
            <button class="ghost pick" onclick={() => addSource(r)}>
              <SourceIcon source={r.source} size={14} />
              <span class="grow">{r.title || r.url}</span>
            </button>
          {/each}
        </div>
      {/if}
      {#each sources as s (s.id)}
        <div class="card src">
          <div class="row">
            <SourceIcon source={s.source} size={15} />
            <button class="ghost grow name" onclick={() => insert(s.url ? `[${s.title || s.url}](${s.url})` : s.title)}>{s.title || s.url}</button>
            <button class="ghost icon" title="Lepas" onclick={() => removeSource(s)}>✕</button>
          </div>
          {#if s.summary}
            <button class="ghost snip sum" onclick={() => insert(s.summary)}>{s.summary}</button>
          {/if}
          {#each hl[s.id] ?? [] as h (h.id)}
            <button class="ghost snip" class:core={h.level === 2} onclick={() => insert(`> ${h.text}`)}>{h.text}</button>
          {/each}
          {#if !s.summary && !(hl[s.id]?.length) && s.note}
            <button class="ghost snip" onclick={() => insert(s.note)}>{s.note}</button>
          {/if}
        </div>
      {/each}
    </aside>
  </div>
</div>

<style>
  .wide {
    max-width: 1180px;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 1rem;
    align-items: start;
  }
  .editor {
    padding: 1rem;
    display: grid;
    gap: 0.6rem;
  }
  .title {
    font-size: 1.3rem;
    font-weight: 650;
    border: none;
    padding: 0.2rem 0;
    box-shadow: none !important;
    background: transparent;
  }
  textarea {
    min-height: 52vh;
    border: none;
    box-shadow: none !important;
    padding: 0;
    resize: vertical;
    line-height: 1.65;
    background: transparent;
  }
  .foot {
    border-top: 1px solid var(--line);
    padding-top: 0.5rem;
  }
  .side {
    gap: 0.6rem;
    min-width: 0;
    grid-template-columns: minmax(0, 1fr);
  }
  .picks {
    padding: 0.3rem;
    display: grid;
  }
  .pick {
    display: flex;
    gap: 0.4rem;
    text-align: left;
    align-items: center;
  }
  .src {
    padding: 0.55rem;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.3rem;
  }
  .name {
    min-width: 0;
    text-align: left;
    font-weight: 600;
    padding: 0.2rem 0.3rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .snip {
    text-align: left;
    font-size: 0.85rem;
    border-left: 3px solid var(--accent);
    border-radius: 4px;
    background: var(--surface-2);
    white-space: pre-line;
  }
  .snip.core {
    background: var(--accent-soft);
    font-weight: 600;
  }
  .snip.sum {
    border-left-color: var(--brand);
  }
  @media (max-width: 860px) {
    .layout {
      grid-template-columns: 1fr;
    }
    textarea {
      min-height: 40vh;
    }
  }
</style>
