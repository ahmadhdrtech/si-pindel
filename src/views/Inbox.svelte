<script lang="ts">
  import { api, type Item } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import CaptureBar from "../components/CaptureBar.svelte";
  import ItemList from "../components/ItemList.svelte";

  let items = $state<Item[]>([]);

  $effect(() => {
    app.version;
    api.listItems({ scope: "inbox" }).then((r) => (items = r));
  });
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>Inbox</h1>
      <p class="muted">Capture dulu, atur belakangan. Pindahkan tiap item ke Project, Area, atau Resource.</p>
    </div>
    {#if app.stats}<span class="chip">{app.stats.inbox} menunggu diatur</span>{/if}
  </div>
  <CaptureBar autofocus />
  <ItemList {items} empty="Inbox bersih. Tempel link atau bagikan dari aplikasi lain ke Si Pindel." />
</div>
