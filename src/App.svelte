<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, applySafeArea, capturePlugin, formatBytes, setDirs, PARA_LABEL, type ParaKind, type PendingShare } from "./lib/api";
  import { onBackButtonPress, exit } from "@tauri-apps/api/app";
  import { app, go, level, replaceRoute } from "./lib/store.svelte";
  import Home from "./views/Home.svelte";
  import Para from "./views/Para.svelte";
  import ContainerView from "./views/ContainerView.svelte";
  import ItemView from "./views/ItemView.svelte";
  import Express from "./views/Express.svelte";
  import OutputEditor from "./views/OutputEditor.svelte";
  import Settings from "./views/Settings.svelte";
  import Quick from "./views/Quick.svelte";
  import Review from "./views/Review.svelte";

  let ready = $state(false);
  /** Lembar tangkap cepat di Android (dari share sheet / gelembung). */
  let sheet = $state<{ text: string; clipboard: boolean } | null>(null);

  async function checkShares() {
    if (app.info?.platform !== "android") return;
    try {
      const { shares } = await capturePlugin.pendingShares();
      const last = shares[shares.length - 1] as PendingShare | undefined;
      if (!last) return;
      const texts = shares.filter((s) => s.type === "share" && s.text).map((s) => [s.subject, s.text].filter(Boolean).join(" "));
      sheet = last.type === "bubble" && texts.length === 0 ? { text: "", clipboard: true } : { text: texts.join("\n"), clipboard: false };
    } catch {}
  }

  /**
   * Tombol kembali Android mengikuti hirarki, bukan riwayat panjang:
   * item → daftar asalnya, folder → PARA, menu utama → Home,
   * Home → "tekan sekali lagi untuk keluar".
   */
  let lastBackAt = 0;
  function handleBack() {
    if (sheet) {
      sheet = null;
      return;
    }
    const r = app.route;
    if (r.name === "home" && app.homeSearching) {
      app.clearSearch++;
      return;
    }
    switch (r.name) {
      case "item": {
        const back = app.listHash && !app.listHash.startsWith("#/item") ? app.listHash : "#/";
        return replaceRoute(back);
      }
      case "container": {
        const c = app.container(r.id);
        return replaceRoute(c?.archived ? "para/archive" : `para/${c?.kind ?? "project"}`);
      }
      case "output":
        return replaceRoute("express");
    }
    if (level(r) > 0) return replaceRoute("home");
    const now = Date.now();
    if (now - lastBackAt < 2000) {
      exit(0).catch(() => {});
    } else {
      lastBackAt = now;
      app.notify("Tekan kembali sekali lagi untuk keluar");
    }
  }

  $effect(() => {
    let unlisten: (() => void) | undefined;
    (async () => {
      app.info = await api.appInfo();
      setDirs(app.info);
      await app.refresh();
      ready = true;
      // Info link yang tertunda (disimpan saat offline) diambil lagi.
      api.retryPendingMeta().catch(() => {});
      // Cek versi baru di GitHub Releases (maks. tiap 6 jam, bisa dimatikan).
      app.checkUpdate().catch(() => {});
      const un = await listen("item-updated", () => app.refresh());
      unlisten = un;
      if (app.info.platform === "android") {
        onBackButtonPress(handleBack).catch(() => {});
        capturePlugin.safeArea().then(applySafeArea).catch(() => {});
        capturePlugin.onInsets(applySafeArea).catch(() => {});
        await checkShares();
        capturePlugin.onShare(checkShares).catch(() => {});
        // Gelembung dinyalakan lagi kalau sebelumnya aktif.
        const s = await api.getSettings();
        if (s.bubble) {
          const st = await capturePlugin.overlayStatus().catch(() => null);
          if (st?.granted && !st.running) capturePlugin.startBubble().catch(() => {});
        }
      }
    })();
    const onVis = () => {
      if (document.visibilityState !== "visible") return;
      checkShares();
      app.checkUpdate().catch(() => {});
    };
    document.addEventListener("visibilitychange", onVis);
    const onOnline = () => api.retryPendingMeta().catch(() => {});
    window.addEventListener("online", onOnline);
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (app.route.name !== "home") go("home");
        app.searchFocus++;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      unlisten?.();
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("online", onOnline);
      window.removeEventListener("keydown", onKey);
    };
  });

  const r = $derived(app.route);
  const paraKinds: (ParaKind | "archive")[] = ["project", "area", "resource", "archive"];
  const paraName = (k: ParaKind | "archive") => (k === "archive" ? "Archives" : PARA_LABEL[k]);
  const statFor = (k: ParaKind | "archive") =>
    !app.stats ? 0 : k === "project" ? app.stats.projects : k === "area" ? app.stats.areas : k === "resource" ? app.stats.resources : app.stats.archived;
  const isPara = $derived(r.name === "para" || r.name === "container");
  const currentKind = $derived(
    r.name === "para" ? r.kind : r.name === "container" ? ((c) => (c?.archived ? "archive" : c?.kind))(app.container(r.id)) : null,
  );
</script>

{#if r.name === "quick"}
  <Quick />
{:else}
  <div class="shell">
    <nav class="side">
      <div class="brand row">
        <img src="/icon.png" alt="" width="28" height="28" />
        <div>
          <b>Si Pindel</b>
          <div class="faint tiny">Simpenan Piandel</div>
        </div>
      </div>
      <div class="group faint">CODE</div>
      <a href="#/" class:active={r.name === "home"}>🏠 Home {#if app.stats?.inbox}<span class="count">{app.stats.inbox}</span>{/if}</a>
      {#if app.stats?.inbox}
        <a class="sub" href="#/review" class:active={r.name === "review"}>Review satu per satu{app.reviewDue ? " · hari ini" : ""}</a>
      {/if}
      <button class="ghost navbtn" onclick={() => (app.route.name !== "home" && go("home"), app.searchFocus++)}>🔎 Cari <span class="faint kbd">Ctrl K</span></button>
      <a href="#/express" class:active={r.name === "express" || r.name === "output"}>✍️ Express</a>
      <div class="group faint">PARA</div>
      {#each paraKinds as k}
        <a href="#/para/{k}" class:active={isPara && currentKind === k}>
          {k === "project" ? "🎯" : k === "area" ? "🧭" : k === "resource" ? "📚" : "🗄️"}
          {paraName(k)}
          <span class="count faint">{statFor(k)}</span>
        </a>
        {#if k === "project" && isPara && currentKind === "project"}
          {#each app.activeContainers.filter((c) => c.kind === "project").slice(0, 8) as c (c.id)}
            <a class="sub" href="#/c/{c.id}" class:active={r.name === "container" && r.id === c.id}>{c.name}</a>
          {/each}
        {/if}
      {/each}
      <span class="grow"></span>
      {#if app.info?.platform === "desktop"}
        <button class="ghost quickbtn" onclick={() => api.showQuickCapture()}>⚡ Tangkap cepat</button>
      {/if}
      <a href="#/settings" class:active={r.name === "settings"}>⚙️ Pengaturan</a>
    </nav>

    <main>
      {#if app.updateBanner}
        {@const u = app.updateBanner}
        <div class="update" role="status">
          <span class="grow">🎉 Versi baru <b>{u.tag}</b> tersedia.</span>
          {#if app.updating}
            <span class="muted">Mengunduh {app.updating.total > 0 ? `${Math.round((app.updating.done / app.updating.total) * 100)}%` : formatBytes(app.updating.done)}…</span>
          {:else}
            <button class="primary" onclick={() => app.installUpdate()}>Update sekarang</button>
          {/if}
          <button class="ghost" onclick={() => openUrl(u.url)}>Lihat</button>
          <button class="ghost" onclick={() => app.dismissUpdate()} title="Ingatkan lagi kalau ada versi yang lebih baru">Nanti</button>
        </div>
      {/if}
      {#if isPara}
        <div class="tabs">
          {#each paraKinds as k}
            <a href="#/para/{k}" class:active={currentKind === k}>{paraName(k)}</a>
          {/each}
        </div>
      {/if}
      {#if !ready}
        <div class="empty">Memuat…</div>
      {:else if r.name === "home"}
        <Home q={r.q} tag={r.tag} />
      {:else if r.name === "para"}
        {#key r.kind}<Para kind={r.kind} />{/key}
      {:else if r.name === "container"}
        {#key r.id}<ContainerView id={r.id} />{/key}
      {:else if r.name === "item"}
        {#key r.id}<ItemView id={r.id} />{/key}
      {:else if r.name === "express"}
        <Express />
      {:else if r.name === "output"}
        {#key `${r.id}-${r.from.join(",")}`}<OutputEditor id={r.id} from={r.from} />{/key}
      {:else if r.name === "settings"}
        <Settings />
      {:else if r.name === "review"}
        <Review />
      {/if}
    </main>

    <nav class="bottom">
      <a href="#/" class:active={r.name === "home" || r.name === "review"}><span>🏠</span>Home{#if app.stats?.inbox}<i class="dot">{app.stats.inbox}</i>{/if}</a>
      <a href="#/para/project" class:active={isPara}><span>🗂️</span>PARA</a>
      <a href="#/express" class:active={r.name === "express" || r.name === "output"}><span>✍️</span>Express</a>
      <a href="#/settings" class:active={r.name === "settings"}><span>⚙️</span>Atur</a>
    </nav>
  </div>

  {#if sheet}
    <div class="backdrop" role="presentation" onclick={() => (sheet = null)}></div>
    <div class="sheet card" role="dialog" aria-label="Tangkap cepat">
      <Quick initialText={sheet.text} useClipboard={sheet.clipboard} onclose={() => (sheet = null)} />
    </div>
  {/if}
{/if}

{#if app.toast}
  <div class="toast" role="status">{app.toast}</div>
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: var(--nav-w) minmax(0, 1fr);
    height: 100%;
    /* Jangan sampai konten tertutup status bar / notch (Android edge-to-edge, iPhone). */
    padding-top: var(--safe-t);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 1rem 0.7rem;
    border-right: 1px solid var(--line);
    background: var(--surface);
    overflow-y: auto;
  }
  .brand {
    padding: 0 0.5rem 0.8rem;
    gap: 0.6rem;
  }
  .tiny {
    font-size: 0.72rem;
  }
  .group {
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    padding: 0.8rem 0.6rem 0.25rem;
  }
  .side a {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.45rem 0.6rem;
    border-radius: 8px;
    text-decoration: none;
    color: var(--ink);
  }
  .side a:hover {
    background: var(--surface-2);
  }
  .side a.active {
    background: var(--brand-soft);
    color: var(--brand);
    font-weight: 600;
  }
  .side a.sub {
    padding-left: 2.1rem;
    font-size: 0.88rem;
    color: var(--ink-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: block;
  }
  .count {
    margin-left: auto;
    font-size: 0.78rem;
  }
  .side a .count:not(.faint) {
    background: var(--accent);
    color: #2b1d05;
    border-radius: 999px;
    padding: 0 0.45rem;
    font-weight: 600;
  }
  .kbd {
    margin-left: auto;
    font-size: 0.7rem;
  }
  .navbtn {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.45rem 0.6rem;
    border-radius: 8px;
    text-align: left;
    font: inherit;
    color: var(--ink);
    width: 100%;
  }
  .quickbtn {
    text-align: left;
    margin-bottom: 0.2rem;
  }
  main {
    overflow-y: auto;
    height: 100%;
  }
  .tabs {
    display: flex;
    gap: 0.3rem;
    padding: 0.8rem 1.25rem 0;
    max-width: 860px;
    margin: 0 auto;
    overflow-x: auto;
  }
  .tabs a {
    padding: 0.35rem 0.8rem;
    border-radius: 999px;
    text-decoration: none;
    background: var(--surface-2);
    color: var(--ink-2);
    font-size: 0.88rem;
    white-space: nowrap;
  }
  .tabs a.active {
    background: var(--brand);
    color: var(--brand-ink);
  }
  .bottom {
    display: none;
  }
  .update {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.4rem;
    max-width: 860px;
    margin: 0.8rem auto 0;
    padding: 0.6rem 0.8rem;
    border-radius: var(--radius);
    background: var(--accent-soft);
    border: 1px solid var(--accent);
    width: calc(100% - 2.5rem);
  }
  .update .grow {
    min-width: 12rem;
  }
  .toast {
    position: fixed;
    left: 50%;
    bottom: calc(1.2rem + var(--safe-b));
    transform: translateX(-50%);
    background: var(--ink);
    color: var(--bg);
    padding: 0.55rem 1rem;
    border-radius: 999px;
    font-size: 0.9rem;
    z-index: 50;
    max-width: 90vw;
    box-shadow: var(--shadow);
  }
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 35%);
    z-index: 30;
  }
  .sheet {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 31;
    border-radius: 18px 18px 0 0;
    padding-bottom: var(--safe-b);
    max-height: 85vh;
    overflow-y: auto;
  }

  @media (max-width: 760px) {
    .shell {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .side {
      display: none;
    }
    .bottom {
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      border-top: 1px solid var(--line);
      background: var(--surface);
      padding-bottom: var(--safe-b);
    }
    .bottom a {
      display: grid;
      justify-items: center;
      gap: 1px;
      padding: 0.45rem 0 0.4rem;
      font-size: 0.72rem;
      text-decoration: none;
      color: var(--ink-2);
    }
    .bottom a {
      position: relative;
    }
    .bottom a span {
      font-size: 1.15rem;
    }
    .bottom .dot {
      position: absolute;
      top: 0.2rem;
      left: calc(50% + 0.5rem);
      font-style: normal;
      font-size: 0.65rem;
      font-weight: 700;
      background: var(--accent);
      color: #2b1d05;
      border-radius: 999px;
      padding: 0 0.35rem;
      line-height: 1.3;
    }
    .bottom a.active {
      color: var(--brand);
      font-weight: 600;
    }
    .toast {
      bottom: calc(4.6rem + var(--safe-b));
    }
    .tabs {
      padding: 0.8rem 1rem 0;
    }
  }
</style>
