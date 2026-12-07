<script lang="ts">
  import { api, PARA_LABEL, PARA_HINT, errText, type ParaKind } from "../lib/api";
  import { app, go } from "../lib/store.svelte";

  let { kind }: { kind: ParaKind | "archive" } = $props();

  let name = $state("");
  let due = $state("");

  const list = $derived(
    kind === "archive" ? app.containers.filter((c) => c.archived) : app.containers.filter((c) => c.kind === kind && !c.archived),
  );

  async function create(e: Event) {
    e.preventDefault();
    if (kind === "archive" || !name.trim()) return;
    try {
      const c = await api.createContainer(kind, name.trim(), "", kind === "project" && due ? due : null);
      name = "";
      due = "";
      await app.refresh();
      go(`c/${c.id}`);
    } catch (err) {
      app.notify(errText(err));
    }
  }

  function dueLabel(d: string | null) {
    if (!d) return "";
    const days = Math.ceil((new Date(d).getTime() - Date.now()) / 86400000);
    if (days < 0) return `lewat ${-days} hari`;
    if (days === 0) return "hari ini";
    return `${days} hari lagi`;
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>{kind === "archive" ? "Archives" : PARA_LABEL[kind]}</h1>
      <p class="muted">
        {kind === "archive" ? "Project selesai dan hal yang sudah tidak aktif. Tetap bisa dicari." : PARA_HINT[kind]}
      </p>
    </div>
  </div>

  {#if kind !== "archive"}
    <form class="card row wrap newc" onsubmit={create}>
      <input class="grow" placeholder="Nama {PARA_LABEL[kind].slice(0, -1).toLowerCase()} baru" bind:value={name} />
      {#if kind === "project"}
        <input type="date" bind:value={due} title="Tenggat (opsional)" style="width:auto" />
      {/if}
      <button class="primary" disabled={!name.trim()}>Tambah</button>
    </form>
  {/if}

  {#if list.length === 0}
    <div class="empty">
      <span class="big">{kind === "archive" ? "🗄️" : "📁"}</span>
      <p>Belum ada. {kind === "project" ? "Contoh: “Renovasi dapur”, “Belajar Rust sampai bisa bikin app”." : ""}</p>
    </div>
  {:else}
    <div class="grid">
      {#each list as c (c.id)}
        <button class="card cbox" onclick={() => go(`c/${c.id}`)}>
          <div class="row">
            <h2 class="grow">{c.name}</h2>
            <span class="chip">{c.item_count}</span>
          </div>
          {#if c.description}<p class="muted desc">{c.description}</p>{/if}
          {#if c.kind === "area"}
            {@const ps = app.containers.filter((p) => p.area_id === c.id && !p.archived)}
            {#if ps.length}<p class="faint">🎯 {ps.map((p) => p.name).join(", ")}</p>{/if}
          {:else if c.kind === "project" && c.area_id != null}
            <p class="faint">🧭 {app.container(c.area_id)?.name}</p>
          {/if}
          <div class="row wrap">
            {#if kind === "archive"}<span class="chip">{PARA_LABEL[c.kind].slice(0, -1)}</span>{/if}
            {#if c.due_date}<span class="chip accent">⏳ {dueLabel(c.due_date)}</span>{/if}
          </div>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .newc {
    padding: 0.6rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 0.7rem;
  }
  .cbox {
    text-align: left;
    display: grid;
    gap: 0.4rem;
    padding: 0.9rem;
    align-content: start;
    min-height: 92px;
  }
  .desc {
    font-size: 0.88rem;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
