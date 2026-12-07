<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { api, thumbUrl, timeAgo, SOURCE_LABEL, errText, type Highlight, type Item } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import OrganizeSelect from "../components/OrganizeSelect.svelte";
  import SourceIcon from "../components/SourceIcon.svelte";
  import SuggestChips from "../components/SuggestChips.svelte";
  import Attachment from "../components/Attachment.svelte";
  import ItemCard from "../components/ItemCard.svelte";
  import { onLeave } from "../lib/draft";

  let { id }: { id: number } = $props();

  let item = $state<Item | null>(null);
  let highlights = $state<Highlight[]>([]);
  let newHighlight = $state("");
  let tagText = $state("");
  let title = $state("");
  let note = $state("");
  let summary = $state("");
  let notFound = $state(false);
  let related = $state<Item[]>([]);

  function load(it: Item) {
    item = it;
    title = it.title;
    note = it.note;
    summary = it.summary;
    tagText = it.tags.map((t) => `#${t}`).join(" ");
  }

  $effect(() => {
    const target = id;
    notFound = false;
    api
      .getItem(target, true)
      .then(load)
      .catch(() => (notFound = true));
    api.listHighlights(target).then((h) => (highlights = h));
    api.related(target).then((r) => (related = r)).catch(() => (related = []));
  });

  // Metadata selesai dimuat di belakang layar -> segarkan bagian yang belum diedit.
  $effect(() => {
    app.version;
    if (!item) return;
    api.getItem(id).then((fresh) => {
      if (!item) return;
      const untouched = title === item.title;
      item = fresh;
      if (untouched) title = fresh.title;
    });
  });

  async function patch(p: Parameters<typeof api.updateItem>[1], msg?: string) {
    if (!item) return;
    try {
      load(await api.updateItem(item.id, p));
      if (msg) app.notify(msg);
      app.refresh();
    } catch (e) {
      app.notify(errText(e));
    }
  }

  const saveText = () => {
    if (!item) return;
    const p: Record<string, string> = {};
    if (title !== item.title) p.title = title;
    if (note !== item.note) p.note = note;
    if (summary !== item.summary) p.summary = summary;
    if (Object.keys(p).length) patch(p);
  };

  // Android: pindah aplikasi tidak selalu memicu blur, jadi simpan saat app ke background.
  $effect(() =>
    onLeave(() => {
      saveText();
      saveTags();
    }),
  );

  function saveTags() {
    const tags = tagText
      .split(/[\s,]+/)
      .map((t) => t.replace(/^#/, "").trim())
      .filter(Boolean);
    if (item && tags.join(" ") !== item.tags.join(" ")) patch({ tags });
  }

  async function addHighlight(e: Event) {
    e.preventDefault();
    if (!item || !newHighlight.trim()) return;
    highlights = await api.addHighlight(item.id, newHighlight);
    newHighlight = "";
    app.refresh();
  }

  async function toggleLevel(h: Highlight) {
    highlights = await api.setHighlightLevel(h.id, h.level === 2 ? 1 : 2);
  }

  async function removeHighlight(h: Highlight) {
    highlights = await api.deleteHighlight(h.id);
    app.refresh();
  }

  let confirmDelete = $state(false);
  async function remove() {
    if (!item) return;
    if (!confirmDelete) {
      confirmDelete = true;
      setTimeout(() => (confirmDelete = false), 3000);
      return;
    }
    await api.deleteItem(item.id);
    app.notify("Item dihapus");
    await app.refresh();
    history.length > 1 ? history.back() : go("inbox");
  }

  async function copyMarkdown() {
    if (!item) return;
    const lines = [`## ${item.title || item.url}`];
    if (item.url) lines.push(item.url);
    if (summary) lines.push("", summary);
    if (highlights.length) lines.push("", ...highlights.map((h) => (h.level === 2 ? `- **${h.text}**` : `- ${h.text}`)));
    if (note) lines.push("", note);
    await writeText(lines.join("\n"));
    app.notify("Disalin sebagai Markdown");
  }

  async function addLink(cid: number | null) {
    if (!item || cid == null) return;
    load(await api.linkItem(item.id, cid));
    app.notify(`Ditautkan ke ${app.container(cid)?.name}`);
    app.refresh();
  }

  async function removeLink(cid: number) {
    if (!item) return;
    load(await api.unlinkItem(item.id, cid));
    app.refresh();
  }

  const thumb = $derived(item ? thumbUrl(item) : null);
  const container = $derived(item ? app.container(item.container_id) : undefined);
</script>

<div class="page">
  {#if notFound}
    <div class="empty">Item tidak ditemukan.</div>
  {:else if item}
    <div class="row">
      <button class="ghost back" onclick={() => (history.length > 1 ? history.back() : go("inbox"))}>← Kembali</button>
      <span class="grow"></span>
      <button class="ghost icon" title={item.pinned ? "Lepas sematan" : "Sematkan"} onclick={() => patch({ pinned: !item!.pinned })}>
        {item.pinned ? "📌" : "📍"}
      </button>
      <button class="ghost" onclick={copyMarkdown}>Salin MD</button>
    </div>

    <section class="card head">
      {#if thumb}<img src={thumb} alt="" />{/if}
      <div class="stack" style="gap:.4rem">
        <div class="row faint">
          <SourceIcon source={item.source} size={16} />
          <span>{item.site || SOURCE_LABEL[item.source]}</span>
          {#if item.author}<span>· {item.author}</span>{/if}
          <span>· {timeAgo(item.created_at)}</span>
        </div>
        <input class="title" bind:value={title} onblur={saveText} placeholder="Judul" />
        {#if item.description}<p class="muted">{item.description}</p>{/if}
        {#if item.url}
          <div class="row wrap">
            <button onclick={() => item?.url && openUrl(item.url)}>Buka link ↗</button>
            <button class="ghost" onclick={() => api.refetchMeta(item!.id).then(load)} disabled={item.meta_status === "pending"}>
              {item.meta_status === "pending" ? "Memuat info…" : "↻ Muat ulang info"}
            </button>
            {#if item.meta_status === "failed"}<span class="faint">Info link gagal dimuat (normal untuk IG/WA privat).</span>{/if}
          </div>
        {/if}
      </div>
    </section>

    <section class="card block">
      <h2>Organize</h2>
      <div class="row wrap">
        <OrganizeSelect value={item.container_id} onchange={(cid) => patch({ container_id: cid }, cid ? "Dipindahkan" : "Kembali ke Inbox")} />
      </div>
      <SuggestChips {item} onmoved={load} />
      <div class="row wrap links">
        <span class="faint">Tautkan juga ke:</span>
        {#each item.links as l (l)}
          {@const lc = app.container(l)}
          {#if lc}
            <span class="chip brand">🔗 <a href="#/c/{lc.id}">{lc.name}</a> <button class="x" title="Lepas tautan" onclick={() => removeLink(l)}>✕</button></span>
          {/if}
        {/each}
        {#key item.links.length}
          <OrganizeSelect compact value={null} allowInbox={false} onchange={addLink} />
        {/key}
      </div>
      <label class="field">Tag
        <input bind:value={tagText} onblur={saveTags} placeholder="#ide #resep #kerja" />
      </label>
      {#if container}<p class="faint">Ada di {container.name}.</p>{/if}
    </section>

    <section class="card block">
      <h2>Catatan</h2>
      <textarea bind:value={note} onblur={saveText} rows="4" placeholder="Pikiran, konteks, kenapa ini kamu simpan…"></textarea>
    </section>

    <section class="card block">
      <div class="row">
        <h2 class="grow">Distill</h2>
        <span class="faint">Lapis 1: highlight · Lapis 2: inti (★) · Lapis 3: ringkasan</span>
      </div>
      {#if highlights.length}
        <ul class="hl">
          {#each highlights as h (h.id)}
            <li class:core={h.level === 2}>
              <button class="ghost icon" title="Tandai sebagai inti" onclick={() => toggleLevel(h)}>{h.level === 2 ? "★" : "☆"}</button>
              <span class="grow">{h.text}</span>
              <button class="ghost icon" title="Hapus" onclick={() => removeHighlight(h)}>✕</button>
            </li>
          {/each}
        </ul>
      {/if}
      <form class="row" onsubmit={addHighlight}>
        <input class="grow" bind:value={newHighlight} placeholder="Tempel kutipan / poin penting dari sumbernya" />
        <button disabled={!newHighlight.trim()}>＋</button>
      </form>
      <label class="field">Ringkasan versi kamu (lapis 3)
        <textarea bind:value={summary} onblur={saveText} rows="3" placeholder="Kalau harus jelaskan ke teman dalam 2–3 kalimat…"></textarea>
      </label>
    </section>

    <Attachment {item} onchange={load} />

    {#if related.length}
      <section class="stack">
        <h2>Catatan terkait</h2>
        <p class="faint">Tag, kreator, atau domain yang sama.</p>
        {#each related as r (r.id)}
          <ItemCard item={r} showOrganize={false} />
        {/each}
      </section>
    {/if}

    <section class="row wrap">
      <button class="primary" onclick={() => go(`express/new?items=${item!.id}`)}>✍️ Pakai di Express</button>
      <button onclick={() => patch({ archived: !item!.archived }, item!.archived ? "Dikeluarkan dari arsip" : "Diarsipkan")}>
        {item.archived ? "Keluarkan dari arsip" : "Arsipkan"}
      </button>
      <span class="grow"></span>
      <button class="danger" onclick={remove}>{confirmDelete ? "Yakin hapus?" : "Hapus"}</button>
    </section>
  {/if}
</div>

<style>
  .links {
    gap: 0.35rem;
  }
  .links a {
    text-decoration: none;
  }
  .x {
    all: unset;
    cursor: pointer;
    padding: 0 0.15rem;
    opacity: 0.7;
  }
  .back {
    padding-left: 0;
    color: var(--ink-2);
  }
  .head {
    padding: 1rem;
    display: grid;
    grid-template-columns: 160px 1fr;
    gap: 1rem;
  }
  .head:not(:has(img)) {
    grid-template-columns: 1fr;
  }
  .head img {
    width: 160px;
    border-radius: 10px;
    object-fit: cover;
    max-height: 200px;
  }
  .title {
    font-size: 1.25rem;
    font-weight: 650;
    border-color: transparent;
    padding-left: 0;
    background: transparent;
  }
  .title:focus {
    padding-left: 0.5rem;
  }
  .block {
    padding: 1rem;
    display: grid;
    gap: 0.7rem;
  }
  .hl {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.35rem;
  }
  .hl li {
    display: flex;
    gap: 0.4rem;
    align-items: flex-start;
    padding: 0.3rem 0.4rem;
    border-left: 3px solid var(--accent);
    background: var(--surface-2);
    border-radius: 6px;
  }
  .hl li span {
    padding-top: 0.35rem;
    white-space: pre-line;
  }
  .hl li.core {
    background: var(--accent-soft);
    font-weight: 600;
  }
  @media (max-width: 560px) {
    .head {
      grid-template-columns: 1fr;
    }
    .head img {
      width: 100%;
    }
  }
</style>
