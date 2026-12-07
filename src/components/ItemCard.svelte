<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, thumbUrl, timeAgo, isStale, SOURCE_LABEL, errText, type Item } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import OrganizeSelect from "./OrganizeSelect.svelte";
  import SourceIcon from "./SourceIcon.svelte";
  import SuggestChips from "./SuggestChips.svelte";

  let {
    item,
    showOrganize = true,
    onchanged,
    selectable = false,
    selected = false,
    onselect,
    context = null,
  }: {
    item: Item;
    showOrganize?: boolean;
    onchanged?: (item: Item | null) => void;
    selectable?: boolean;
    selected?: boolean;
    onselect?: (item: Item) => void;
    /** Container yang sedang dibuka; dipakai untuk menandai item yang hanya ditautkan. */
    context?: number | null;
  } = $props();

  const linkedHere = $derived(context != null && item.container_id !== context && item.links.includes(context));
  const stale = $derived(isStale(item));

  const thumb = $derived(thumbUrl(item));
  const container = $derived(app.container(item.container_id));
  const title = $derived(item.title || item.url || "(tanpa judul)");

  async function move(id: number | null) {
    try {
      const updated = await api.updateItem(item.id, { container_id: id });
      const c = app.container(id);
      app.notify(c ? `Dipindah ke ${c.name}` : "Dikembalikan ke Inbox");
      await app.refresh();
      onchanged?.(updated);
    } catch (e) {
      app.notify(errText(e));
    }
  }

  function open() {
    if (selectable) onselect?.(item);
    else go(`item/${item.id}`);
  }
</script>

<article class="item card" class:selected>
  <button class="body" onclick={open}>
    {#if thumb}
      <img src={thumb} alt="" loading="lazy" />
    {:else}
      <div class="ph" class:idea={item.kind === "idea"}>
        {#if item.kind === "idea"}💡{:else}<SourceIcon source={item.source} size={30} />{/if}
      </div>
    {/if}
    <div class="text">
      <div class="meta faint">
        <SourceIcon source={item.source} size={15} />
        <span>{item.site || SOURCE_LABEL[item.source] || item.source}</span>
        <span>·</span>
        <span>{timeAgo(item.created_at)}</span>
        {#if item.meta_status === "pending"}<span class="chip">memuat…</span>{/if}
        {#if item.pinned}<span title="Disematkan">📌</span>{/if}
        {#if item.attachment_kind === "audio"}<span title="Voice note">🎙</span>{/if}
        {#if stale}<span class="chip accent" title="Lebih dari 14 hari di Inbox">⏰ lama</span>{/if}
      </div>
      <h3 class="title">{title}</h3>
      {#if item.note && item.note.trim() !== item.title.trim()}
        <p class="note">{item.note}</p>
      {:else if item.description}
        <p class="desc">{item.description}</p>
      {/if}
      {#if item.tags.length || item.highlight_count || item.summary}
        <div class="row wrap tags">
          {#if item.highlight_count}<span class="chip accent">✦ {item.highlight_count} highlight</span>{/if}
          {#if item.summary}<span class="chip brand">ringkasan</span>{/if}
          {#each item.tags as t}<span class="chip">#{t}</span>{/each}
        </div>
      {/if}
    </div>
  </button>
  {#if showOrganize && !selectable}
    <footer class="row">
      {#if linkedHere}
        <span class="chip where" title="Rumahnya di {container?.name ?? 'Inbox'}">🔗 ditautkan · {container?.name ?? "Inbox"}</span>
      {:else if container}<span class="chip brand where">{container.name}</span>{/if}
      {#if item.container_id == null}
        <div class="grow sg"><SuggestChips {item} onmoved={(u) => onchanged?.(u)} /></div>
      {:else}
        <span class="grow"></span>
      {/if}
      {#if item.url}
        <button class="ghost icon" title="Buka link" onclick={() => item.url && openUrl(item.url)}>↗</button>
      {/if}
      <OrganizeSelect compact value={item.container_id} onchange={move} />
    </footer>
  {/if}
</article>

<style>
  .item {
    overflow: hidden;
  }
  .item.selected {
    outline: 2px solid var(--brand);
  }
  .body {
    all: unset;
    cursor: pointer;
    display: grid;
    grid-template-columns: 96px 1fr;
    gap: 0.85rem;
    padding: 0.75rem;
    width: 100%;
    box-sizing: border-box;
  }
  .body:focus-visible {
    outline: 2px solid var(--brand);
  }
  img,
  .ph {
    width: 96px;
    height: 72px;
    border-radius: 10px;
    object-fit: cover;
    background: var(--surface-2);
  }
  .ph {
    display: grid;
    place-items: center;
    font-size: 1.6rem;
  }
  .ph.idea {
    background: var(--accent-soft);
  }
  .text {
    min-width: 0;
    display: grid;
    gap: 0.2rem;
    align-content: start;
  }
  .meta {
    display: flex;
    gap: 0.35rem;
    align-items: center;
    font-size: 0.78rem;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
  }
  .title {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    word-break: break-word;
  }
  .note,
  .desc {
    font-size: 0.88rem;
    color: var(--ink-2);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    white-space: pre-line;
  }
  .note {
    color: var(--ink);
  }
  .tags {
    gap: 0.3rem;
    margin-top: 0.15rem;
  }
  footer {
    border-top: 1px solid var(--line);
    padding: 0.4rem 0.6rem;
  }
  .sg {
    overflow: hidden;
  }
  footer {
    flex-wrap: wrap;
  }
  .where {
    max-width: 45%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @media (max-width: 480px) {
    .body {
      grid-template-columns: 72px 1fr;
    }
    img,
    .ph {
      width: 72px;
      height: 60px;
    }
  }
</style>
