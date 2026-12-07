<script lang="ts">
  import { api, PARA_LABEL, errText, type Item, type ParaKind } from "../lib/api";
  import { app, go } from "../lib/store.svelte";
  import CaptureBar from "../components/CaptureBar.svelte";
  import ItemList from "../components/ItemList.svelte";

  let { id }: { id: number } = $props();

  const c = $derived(app.container(id));
  let items = $state<Item[]>([]);
  let editing = $state(false);
  let form = $state({ name: "", description: "", due_date: "", kind: "project" as ParaKind, area_id: "" });
  const area = $derived(c?.area_id != null ? app.container(c.area_id) : undefined);
  const areaProjects = $derived(c?.kind === "area" ? app.containers.filter((p) => p.area_id === id) : []);
  const areas = $derived(app.containers.filter((x) => x.kind === "area" && !x.archived && x.id !== id));

  $effect(() => {
    app.version;
    api.listItems({ scope: "container", container_id: id }).then((r) => (items = r));
  });

  function startEdit() {
    if (!c) return;
    form = { name: c.name, description: c.description, due_date: c.due_date ?? "", kind: c.kind, area_id: c.area_id == null ? "" : String(c.area_id) };
    editing = true;
  }

  async function saveEdit(e: Event) {
    e.preventDefault();
    try {
      const { area_id, ...rest } = form;
      await api.updateContainer(id, { ...rest, area_id: form.kind === "project" && area_id ? Number(area_id) : null });
      editing = false;
      await app.refresh();
    } catch (err) {
      app.notify(errText(err));
    }
  }

  async function toggleArchive() {
    if (!c) return;
    await api.updateContainer(id, { archived: !c.archived });
    app.notify(c.archived ? "Dikeluarkan dari arsip" : "Diarsipkan. Selamat, satu hal beres!");
    await app.refresh();
  }

  let confirmDelete = $state(false);
  async function remove() {
    if (!confirmDelete) {
      confirmDelete = true;
      setTimeout(() => (confirmDelete = false), 3000);
      return;
    }
    await api.deleteContainer(id);
    app.notify("Dihapus. Item di dalamnya kembali ke Inbox.");
    await app.refresh();
    go(c?.archived ? "para/archive" : `para/${c?.kind ?? "project"}`);
  }
</script>

<div class="page">
  {#if !c}
    <div class="empty">Tidak ditemukan.</div>
  {:else if editing}
    <form class="card stack edit" onsubmit={saveEdit}>
      <label class="field">Nama <input bind:value={form.name} /></label>
      <label class="field">Jenis
        <select bind:value={form.kind}>
          {#each ["project", "area", "resource"] as k}<option value={k}>{PARA_LABEL[k as ParaKind]}</option>{/each}
        </select>
      </label>
      <label class="field">Deskripsi / tujuan <textarea bind:value={form.description}></textarea></label>
      {#if form.kind === "project"}
        <label class="field">Tenggat <input type="date" bind:value={form.due_date} /></label>
        <label class="field">Bagian dari Area
          <select bind:value={form.area_id}>
            <option value="">(tidak ada)</option>
            {#each areas as a (a.id)}<option value={String(a.id)}>{a.name}</option>{/each}
          </select>
        </label>
      {/if}
      <div class="row">
        <button class="primary">Simpan</button>
        <button type="button" class="ghost" onclick={() => (editing = false)}>Batal</button>
      </div>
    </form>
  {:else}
    <div class="page-head">
      <div class="stack" style="gap:.3rem">
        <button class="ghost back" onclick={() => go(c.archived ? "para/archive" : `para/${c.kind}`)}>
          ← {c.archived ? "Archives" : PARA_LABEL[c.kind]}
        </button>
        <h1>{c.name}</h1>
        {#if c.description}<p class="muted">{c.description}</p>{/if}
        <div class="row wrap">
          {#if c.due_date}<span class="chip accent">⏳ Tenggat {c.due_date}</span>{/if}
          {#if area}<a class="chip brand" href="#/c/{area.id}">🧭 {area.name}</a>{/if}
          {#each areaProjects as p (p.id)}<a class="chip brand" href="#/c/{p.id}">🎯 {p.name}{p.archived ? " (arsip)" : ""}</a>{/each}
        </div>
      </div>
      <div class="row wrap">
        <button onclick={() => go(`express/new?items=${items.map((i) => i.id).join(",")}`)} disabled={!items.length}>
          ✍️ Express
        </button>
        <button onclick={startEdit}>Ubah</button>
        <button onclick={toggleArchive}>{c.archived ? "Aktifkan lagi" : "Arsipkan"}</button>
        <button class="danger" onclick={remove}>{confirmDelete ? "Yakin hapus?" : "Hapus"}</button>
      </div>
    </div>
    {#if !c.archived}<CaptureBar containerId={id} />{/if}
    <ItemList {items} context={id} empty="Kosong. Pindahkan item dari Inbox ke sini, atau capture langsung di atas." />
  {/if}
</div>

<style>
  .edit {
    padding: 1rem;
  }
  .back {
    justify-self: start;
    padding-left: 0;
    color: var(--ink-2);
  }
</style>
