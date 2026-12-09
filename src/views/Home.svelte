<script lang="ts">
  import { untrack } from "svelte";
  import { api, REVIEW_DAYS, SOURCE_LABEL, type Item } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import CaptureBar from "../components/CaptureBar.svelte";
  import ItemList from "../components/ItemList.svelte";

  /** Halaman utama: tangkap + Inbox + cari, jadi satu. */
  let { q = "", tag = "" }: { q?: string; tag?: string } = $props();

  let query = $state(untrack(() => q));
  let source = $state("");
  let activeTag = $state(untrack(() => tag));
  let showFilter = $state(untrack(() => !!tag));
  let onlyStale = $state(false);

  let inbox = $state<Item[]>([]);
  let results = $state<Item[]>([]);
  let tags = $state<[string, number][]>([]);
  let box: HTMLInputElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout>;

  const searching = $derived(!!(query.trim() || source || activeTag));
  const sources = ["web", "youtube", "instagram", "tiktok", "telegram", "whatsapp", "manual"];

  $effect(() => {
    app.version;
    api.listItems({ scope: onlyStale ? "stale" : "inbox" }).then((r) => (inbox = r));
  });

  $effect(() => {
    app.version;
    if (showFilter) api.listTags().then((t) => (tags = t));
  });

  $effect(() => {
    const f = { scope: "all" as const, query, source, tag: activeTag };
    app.version;
    clearTimeout(timer);
    if (!searching) {
      results = [];
      return;
    }
    timer = setTimeout(() => api.listItems(f).then((r) => (results = r)), 150);
  });

  $effect(() => {
    app.homeSearching = searching;
    return () => (app.homeSearching = false);
  });
  let seenClear = untrack(() => app.clearSearch);
  $effect(() => {
    if (app.clearSearch !== seenClear) {
      seenClear = app.clearSearch;
      untrack(clear);
    }
  });

  // Ctrl+K dari mana saja: fokus ke kotak cari.
  let seenFocus = untrack(() => app.searchFocus);
  $effect(() => {
    if (app.searchFocus !== seenFocus) {
      seenFocus = app.searchFocus;
      box?.focus();
    }
  });

  function syncUrl() {
    const p = new URLSearchParams();
    if (query.trim()) p.set("q", query.trim());
    if (activeTag) p.set("tag", activeTag);
    const qs = p.toString();
    history.replaceState(null, "", qs ? `#/?${qs}` : "#/");
  }

  function clear() {
    query = "";
    source = "";
    activeTag = "";
    syncUrl();
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>Home</h1>
      <p class="muted">Tangkap dulu, atur belakangan. Cari apa saja yang pernah kamu simpan.</p>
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

  <div class="searchbar row">
    <input
      type="search"
      bind:this={box}
      class="grow"
      placeholder="🔎 Cari judul, catatan, highlight, tag…"
      bind:value={query}
      onchange={syncUrl}
      onkeydown={(e) => e.key === "Escape" && clear()}
    />
    <button class="ghost" class:on={showFilter || source || activeTag} onclick={() => (showFilter = !showFilter)} title="Filter sumber & tag">⚙︎ Filter</button>
  </div>
  {#if showFilter}
    <div class="row wrap">
      <button class="chip" class:brand={source === ""} onclick={() => (source = "")}>Semua</button>
      {#each sources as s}
        <button class="chip" class:brand={source === s} onclick={() => (source = source === s ? "" : s)}>{SOURCE_LABEL[s]}</button>
      {/each}
    </div>
    {#if tags.length}
      <div class="row wrap">
        {#each tags as [t, n]}
          <button class="chip" class:accent={activeTag === t} onclick={() => ((activeTag = activeTag === t ? "" : t), syncUrl())}>#{t} <span class="faint">{n}</span></button>
        {/each}
      </div>
    {/if}
  {/if}

  {#if searching}
    <div class="row">
      <h2 class="grow">{results.length} hasil</h2>
      <button class="ghost" onclick={clear}>✕ Bersihkan</button>
    </div>
    <ItemList items={results} empty="Tidak ada yang cocok." />
    {#if results.length}
      <button class="ghost" onclick={() => go(`express/new?items=${results.slice(0, 30).map((i) => i.id).join(",")}`)}>✍️ Rangkai hasil ini di Express</button>
    {/if}
  {:else}
    {#if app.reviewDue}
      <div class="card banner row wrap">
        <span class="grow">📅 Hari {REVIEW_DAYS[app.setting("review_day", 0)]}: jadwal review Inbox. Ada {app.stats?.inbox} item menunggu.</span>
        <button class="primary" onclick={() => go("review")}>Mulai review</button>
        <button class="ghost" onclick={() => app.saveSetting("last_review_at", Date.now())}>Nanti</button>
      </div>
    {/if}

    <CaptureBar autofocus={app.info?.platform === "desktop"} />
    <h2>📥 Inbox{app.stats?.inbox ? ` · ${app.stats.inbox}` : ""}</h2>
    <ItemList items={inbox} empty={onlyStale ? "Tidak ada item lama. Mantap." : "Inbox bersih. Tempel link atau bagikan dari aplikasi lain ke Si Pindel."} />
  {/if}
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
  .searchbar {
    gap: 0.4rem;
  }
  h2 {
    margin: 0.4rem 0 0;
    font-size: 1rem;
  }
</style>
