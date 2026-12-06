<script lang="ts">
  import { untrack } from "svelte";
  import { api, SOURCE_LABEL, type Item } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import ItemList from "../components/ItemList.svelte";

  let { q = "", tag = "" }: { q?: string; tag?: string } = $props();

  let query = $state(untrack(() => q));
  let source = $state("");
  let activeTag = $state(untrack(() => tag));
  let items = $state<Item[]>([]);
  let tags = $state<[string, number][]>([]);
  let timer: ReturnType<typeof setTimeout>;
  let box: HTMLInputElement | undefined = $state();
  $effect(() => box?.focus());

  $effect(() => {
    app.version;
    api.listTags().then((t) => (tags = t));
  });

  $effect(() => {
    const f = { scope: "all" as const, query, source, tag: activeTag };
    app.version;
    clearTimeout(timer);
    timer = setTimeout(() => api.listItems(f).then((r) => (items = r)), 150);
  });

  const sources = ["web", "youtube", "instagram", "tiktok", "telegram", "whatsapp", "manual"];
</script>

<div class="page">
  <h1>Cari</h1>
  <input
    type="search"
    bind:this={box}
    placeholder="Cari judul, catatan, highlight, ringkasan, tag…"
    bind:value={query}
    onchange={() => history.replaceState(null, "", `#/search?q=${encodeURIComponent(query)}`)}
  />
  <div class="row wrap">
    <button class="chip" class:brand={source === ""} onclick={() => (source = "")}>Semua</button>
    {#each sources as s}
      <button class="chip" class:brand={source === s} onclick={() => (source = source === s ? "" : s)}>{SOURCE_LABEL[s]}</button>
    {/each}
  </div>
  {#if tags.length}
    <div class="row wrap">
      {#each tags as [t, n]}
        <button class="chip" class:accent={activeTag === t} onclick={() => (activeTag = activeTag === t ? "" : t)}>#{t} <span class="faint">{n}</span></button>
      {/each}
    </div>
  {/if}
  <ItemList {items} empty={query ? "Tidak ada yang cocok." : "Belum ada item."} />
  {#if items.length}<button class="ghost" onclick={() => go(`express/new?items=${items.slice(0, 30).map((i) => i.id).join(",")}`)}>✍️ Rangkai hasil ini di Express</button>{/if}
</div>
