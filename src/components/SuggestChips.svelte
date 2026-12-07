<script lang="ts">
  import { api, errText, type Item, type Suggestion } from "../lib/api";
  import { app } from "../lib/store.svelte";

  /** Saran folder PARA berbasis aturan + riwayat. Ketuk = pindahkan. */
  let {
    item,
    big = false,
    onmoved,
  }: { item: Item; big?: boolean; onmoved?: (item: Item) => void } = $props();

  let list = $state<Suggestion[]>([]);

  $effect(() => {
    const id = item.id;
    item.updated_at; // muat ulang saat judul/tag/metadata berubah
    api.suggest(id).then((r) => (list = r)).catch(() => (list = []));
  });

  const icon: Record<string, string> = { project: "🎯", area: "🧭", resource: "📚" };

  async function move(s: Suggestion) {
    try {
      const updated = await api.updateItem(item.id, { container_id: s.container_id });
      app.notify(`Dipindah ke ${s.name}`);
      await app.refresh();
      onmoved?.(updated);
    } catch (e) {
      app.notify(errText(e));
    }
  }
</script>

{#if list.length}
  <div class="sugg" class:big>
    {#if !big}<span class="faint lbl">Saran:</span>{/if}
    {#each list as s (s.container_id)}
      <button class="chip brand" title={s.reasons.join(" · ")} onclick={() => move(s)}>
        {icon[s.kind]} {s.name}
        {#if big}<span class="why">{s.reasons.join(" · ")}</span>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .sugg {
    display: flex;
    gap: 0.35rem;
    align-items: center;
    flex-wrap: wrap;
    min-width: 0;
  }
  .lbl {
    font-size: 0.78rem;
  }
  .sugg button {
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    padding: 0.2rem 0.6rem;
  }
  .big {
    display: grid;
    gap: 0.5rem;
  }
  .big button {
    max-width: none;
    font-size: 1rem;
    padding: 0.7rem 0.9rem;
    border-radius: 12px;
    display: grid;
    justify-items: start;
    gap: 0.1rem;
    text-align: left;
  }
  .why {
    font-size: 0.78rem;
    opacity: 0.75;
    font-weight: 400;
  }
</style>
