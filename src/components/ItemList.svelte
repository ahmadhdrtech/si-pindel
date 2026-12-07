<script lang="ts">
  import type { Item } from "../lib/api";
  import ItemCard from "./ItemCard.svelte";

  let {
    items,
    empty = "Belum ada apa-apa di sini.",
    onchanged,
    context = null,
  }: { items: Item[]; empty?: string; onchanged?: () => void; context?: number | null } = $props();
</script>

{#if items.length === 0}
  <div class="empty"><span class="big">🗂️</span><p>{empty}</p></div>
{:else}
  <div class="list">
    {#each items as item (item.id)}
      <ItemCard {item} {context} onchanged={() => onchanged?.()} />
    {/each}
  </div>
{/if}

<style>
  .list {
    display: grid;
    gap: 0.65rem;
  }
</style>
