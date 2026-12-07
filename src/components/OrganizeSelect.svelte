<script lang="ts">
  import { api, PARA_LABEL, errText, type ParaKind } from "../lib/api";
  import { app } from "../lib/store.svelte";

  let {
    value = null,
    onchange,
    compact = false,
    allowInbox = true,
  }: { value?: number | null; onchange: (id: number | null) => void; compact?: boolean; allowInbox?: boolean } = $props();

  const kinds: ParaKind[] = ["project", "area", "resource"];
  let creating = $state<ParaKind | null>(null);
  let newName = $state("");
  let sel: HTMLSelectElement | undefined = $state();

  function handle(e: Event) {
    const v = (e.currentTarget as HTMLSelectElement).value;
    if (v.startsWith("new:")) {
      creating = v.slice(4) as ParaKind;
      newName = "";
      if (sel) sel.value = value == null ? "" : String(value);
      return;
    }
    onchange(v === "" ? null : Number(v));
  }

  async function create(e: Event) {
    e.preventDefault();
    if (!creating || !newName.trim()) return;
    try {
      const c = await api.createContainer(creating, newName.trim());
      await app.refresh();
      creating = null;
      onchange(c.id);
    } catch (err) {
      app.notify(errText(err));
    }
  }
</script>

{#if creating}
  <form class="row new" onsubmit={create}>
    <!-- svelte-ignore a11y_autofocus -->
    <input autofocus placeholder="Nama {PARA_LABEL[creating].slice(0, -1).toLowerCase()} baru" bind:value={newName} />
    <button class="primary" type="submit">Buat</button>
    <button type="button" class="ghost" onclick={() => (creating = null)}>Batal</button>
  </form>
{:else}
  <select
    bind:this={sel}
    class:compact
    value={value == null ? "" : String(value)}
    onchange={handle}
    aria-label="Pindahkan ke PARA"
  >
    {#if allowInbox}<option value="">📥 Inbox (belum diatur)</option>{:else}<option value="" disabled>Pilih folder…</option>{/if}
    {#each kinds as k}
      <optgroup label={PARA_LABEL[k]}>
        {#each app.activeContainers.filter((c) => c.kind === k) as c (c.id)}
          <option value={String(c.id)}>{c.name}</option>
        {/each}
        <option value={`new:${k}`}>＋ {PARA_LABEL[k].slice(0, -1)} baru…</option>
      </optgroup>
    {/each}
  </select>
{/if}

<style>
  select.compact {
    width: auto;
    max-width: 200px;
    padding: 0.3rem 0.5rem;
    font-size: 0.85rem;
    min-height: 34px;
  }
  .new input {
    min-width: 140px;
  }
</style>
