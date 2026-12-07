<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, thumbUrl, timeAgo, isStale, SOURCE_LABEL, errText, type Item } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import OrganizeSelect from "../components/OrganizeSelect.svelte";
  import SourceIcon from "../components/SourceIcon.svelte";
  import SuggestChips from "../components/SuggestChips.svelte";

  /** Review Inbox: satu item per layar, satu pertanyaan "Buat proyek mana ini berguna?" */
  let queue = $state<Item[]>([]);
  let total = $state(0);
  let done = $state(0);
  let loaded = $state(false);
  let note = $state("");

  $effect(() => {
    api.listItems({ scope: "inbox", limit: 500 }).then((r) => {
      // Yang paling lama duluan, biar tidak ada yang tertinggal.
      queue = [...r].sort((a, b) => a.created_at - b.created_at);
      total = queue.length;
      loaded = true;
    });
    app.saveSetting("last_review_at", Date.now());
  });

  const current = $derived(queue[0]);
  $effect(() => {
    note = current?.note ?? "";
  });

  async function next() {
    if (current && note !== current.note) await api.updateItem(current.id, { note }).catch(() => {});
    queue = queue.slice(1);
    done++;
    await app.refresh();
  }

  async function moveTo(id: number | null) {
    if (!current || id == null) return;
    try {
      await api.updateItem(current.id, { container_id: id, note });
      app.notify(`→ ${app.container(id)?.name}`);
      await next();
    } catch (e) {
      app.notify(errText(e));
    }
  }

  async function archive() {
    if (!current) return;
    await api.updateItem(current.id, { archived: true, note });
    app.notify("Diarsipkan");
    await next();
  }

  async function remove() {
    if (!current) return;
    await api.deleteItem(current.id);
    app.notify("Dihapus");
    await next();
  }

  function skip() {
    if (!current) return;
    queue = [...queue.slice(1), current];
  }

  const thumb = $derived(current ? thumbUrl(current) : null);
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>Review Inbox</h1>
      <p class="muted">Satu per satu. Tujuannya Inbox kosong, bukan sempurna.</p>
    </div>
    {#if total}<span class="chip">{done} / {total} beres</span>{/if}
  </div>
  {#if total}
    <div class="bar"><div style:width="{(done / total) * 100}%"></div></div>
  {/if}

  {#if !loaded}
    <div class="empty">Memuat…</div>
  {:else if !current}
    <div class="empty">
      <span class="big">🎉</span>
      <h2>Inbox kosong!</h2>
      <p>{done ? `${done} item sudah diatur.` : "Tidak ada yang perlu direview."} Sampai review berikutnya.</p>
      <button class="primary" onclick={() => go("inbox")}>Kembali ke Inbox</button>
    </div>
  {:else}
    <article class="card item">
      {#if thumb}<img src={thumb} alt="" />{/if}
      <div class="stack" style="gap:.35rem">
        <div class="row faint">
          <SourceIcon source={current.source} size={16} />
          <span>{current.site || SOURCE_LABEL[current.source]}</span>
          <span>· {timeAgo(current.created_at)}</span>
          {#if isStale(current)}<span class="chip accent">⏰ lebih dari 14 hari</span>{/if}
        </div>
        <h2>{current.title || current.url}</h2>
        {#if current.description}<p class="muted">{current.description}</p>{/if}
        {#if current.url}
          <button class="ghost link" onclick={() => current?.url && openUrl(current.url)}>Buka link ↗</button>
        {/if}
        <textarea bind:value={note} rows="2" placeholder="Catatan singkat (opsional)"></textarea>
      </div>
    </article>

    <section class="card ask">
      <h2>Buat proyek mana ini berguna?</h2>
      <SuggestChips item={current} big onmoved={() => next()} />
      <div class="row wrap">
        <span class="faint">Pilih sendiri:</span>
        <OrganizeSelect value={null} allowInbox={false} onchange={moveTo} />
      </div>
      <p class="faint">Tidak ada proyek? Taruh di Area kalau tanggung jawab jangka panjang, atau Resources kalau sekadar menarik.</p>
    </section>

    <div class="row wrap">
      <button onclick={skip}>Lewati</button>
      <button onclick={archive}>Arsipkan (sudah tidak relevan)</button>
      <span class="grow"></span>
      <button class="danger" onclick={remove}>Hapus</button>
    </div>
  {/if}
</div>

<style>
  .bar {
    height: 6px;
    background: var(--surface-2);
    border-radius: 999px;
    overflow: hidden;
  }
  .bar div {
    height: 100%;
    background: var(--brand);
    transition: width 0.25s;
  }
  .item {
    padding: 1rem;
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr);
    gap: 1rem;
  }
  .item:not(:has(img)) {
    grid-template-columns: minmax(0, 1fr);
  }
  .item img {
    width: 180px;
    max-height: 220px;
    object-fit: cover;
    border-radius: 10px;
  }
  .link {
    justify-self: start;
    padding-left: 0;
  }
  .ask {
    padding: 1rem;
    display: grid;
    gap: 0.75rem;
  }
  @media (max-width: 560px) {
    .item {
      grid-template-columns: minmax(0, 1fr);
    }
    .item img {
      width: 100%;
    }
  }
</style>
