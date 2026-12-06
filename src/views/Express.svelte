<script lang="ts">
  import { api, timeAgo, type Output } from "../lib/api";
  import { app, go } from "../lib/store.svelte";

  let outputs = $state<Output[]>([]);
  $effect(() => {
    app.version;
    api.listOutputs().then((o) => (outputs = o));
  });
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>Express</h1>
      <p class="muted">Ubah yang kamu kumpulkan jadi sesuatu: tulisan, rencana, konten, keputusan.</p>
    </div>
    <button class="primary" onclick={() => go("express/new")}>＋ Tulisan baru</button>
  </div>
  {#if outputs.length === 0}
    <div class="empty">
      <span class="big">✍️</span>
      <p>Belum ada tulisan. Buka satu item atau project lalu tekan “Express”, atau mulai dari kosong.</p>
    </div>
  {:else}
    <div class="stack">
      {#each outputs as o (o.id)}
        <button class="card out" onclick={() => go(`express/${o.id}`)}>
          <div class="row">
            <h2 class="grow">{o.title}</h2>
            <span class="chip" class:brand={o.status === "done"}>{o.status === "done" ? "selesai" : "draft"}</span>
          </div>
          <p class="muted ex">{o.body.slice(0, 220) || "(kosong)"}</p>
          <p class="faint">{o.item_ids.length} sumber · diubah {timeAgo(o.updated_at)}</p>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .out {
    text-align: left;
    padding: 1rem;
    display: grid;
    gap: 0.35rem;
  }
  .ex {
    white-space: pre-line;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
