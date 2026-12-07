<script lang="ts">
  import { api, REVIEW_DAYS, type Item } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import CaptureBar from "../components/CaptureBar.svelte";
  import ItemList from "../components/ItemList.svelte";

  let items = $state<Item[]>([]);
  let onlyStale = $state(false);

  $effect(() => {
    app.version;
    api.listItems({ scope: onlyStale ? "stale" : "inbox" }).then((r) => (items = r));
  });
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>Inbox</h1>
      <p class="muted">Capture dulu, atur belakangan. Pindahkan tiap item ke Project, Area, atau Resource.</p>
    </div>
    <div class="row wrap">
      {#if app.stats?.stale}
        <button class="chip accent" class:on={onlyStale} onclick={() => (onlyStale = !onlyStale)}>
          ⏰ {app.stats.stale} lebih dari 14 hari
        </button>
      {/if}
      {#if app.stats?.inbox}<button class="primary" onclick={() => go("review")}>Review ({app.stats.inbox})</button>{/if}
    </div>
  </div>

  {#if app.reviewDue}
    <div class="card banner row wrap">
      <span class="grow">📅 Hari {REVIEW_DAYS[app.setting("review_day", 0)]}: jadwal review Inbox. Ada {app.stats?.inbox} item menunggu.</span>
      <button class="primary" onclick={() => go("review")}>Mulai review</button>
      <button class="ghost" onclick={() => app.saveSetting("last_review_at", Date.now())}>Nanti</button>
    </div>
  {/if}

  <CaptureBar autofocus />
  <ItemList {items} empty={onlyStale ? "Tidak ada item lama. Mantap." : "Inbox bersih. Tempel link atau bagikan dari aplikasi lain ke Si Pindel."} />
</div>

<style>
  .banner {
    padding: 0.7rem 0.9rem;
    background: var(--accent-soft);
    border-color: var(--accent);
  }
  .on {
    outline: 2px solid var(--accent);
  }
</style>
