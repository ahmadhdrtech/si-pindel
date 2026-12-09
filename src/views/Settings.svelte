<script lang="ts">
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, capturePlugin, errText, formatBytes, timeAgo, PARA_LABEL, REVIEW_DAYS, SOURCE_LABEL, type Rule } from "../lib/api";
  import { app } from "../lib/store.svelte";

  let settings = $state<Record<string, unknown>>({});
  let rules = $state<Rule[]>([]);
  let hotkey = $state<string | null>(null);
  let cache = $state<Awaited<ReturnType<typeof api.cacheInfo>> | null>(null);
  let overlay = $state<{ supported: boolean; granted: boolean; running: boolean; powerSave?: boolean } | null>(null);

  let rField = $state<"domain" | "keyword" | "source">("domain");
  let rPattern = $state("");
  let rContainer = $state<string>("");
  let rTag = $state("");

  async function load() {
    settings = await api.getSettings();
    rules = await api.listRules();
    hotkey = await api.hotkeyLabel();
    overlay = await capturePlugin.overlayStatus().catch(() => null);
    cache = await api.cacheInfo().catch(() => null);
  }

  let checking = $state(false);
  async function checkNow() {
    checking = true;
    try {
      const u = await app.checkUpdate(true);
      app.notify(u?.available ? `Versi baru ${u.tag} tersedia` : "Sudah versi terbaru ✓");
    } catch (e) {
      app.notify(errText(e));
    } finally {
      checking = false;
    }
  }

  async function toggleApp(k: string) {
    await app.saveSetting(k, !app.setting(k, false));
  }

  async function setCacheLimit(e: Event) {
    const v = Math.max(10, Math.min(10000, Number((e.currentTarget as HTMLInputElement).value) || 200));
    await app.saveSetting("thumb_cache_mb", v);
    cache = await api.cacheInfo();
    if (cache.removed) app.notify(`${cache.removed} thumbnail lama dihapus`);
  }

  async function exportMd() {
    try {
      const path = await api.exportMarkdown();
      app.notify(`Markdown diekspor: ${path}`);
    } catch (err) {
      app.notify(errText(err));
    }
  }
  $effect(() => {
    load();
    const onVis = () => document.visibilityState === "visible" && load();
    document.addEventListener("visibilitychange", onVis);
    return () => document.removeEventListener("visibilitychange", onVis);
  });

  const bool = (k: string, d = true) => (settings[k] === undefined ? d : Boolean(settings[k]));
  async function toggle(k: string, d = true) {
    const v = !bool(k, d);
    await api.setSetting(k, v);
    settings = { ...settings, [k]: v };
  }

  async function addRule(e: Event) {
    e.preventDefault();
    try {
      await api.createRule(rField, rPattern, rContainer ? Number(rContainer) : null, rTag || null);
      rPattern = "";
      rTag = "";
      rules = await api.listRules();
      app.notify("Aturan ditambahkan. Berlaku untuk capture berikutnya.");
    } catch (err) {
      app.notify(errText(err));
    }
  }

  async function delRule(r: Rule) {
    await api.deleteRule(r.id);
    rules = await api.listRules();
  }

  async function bubble() {
    try {
      if (!overlay?.granted) {
        await capturePlugin.requestOverlayPermission();
        app.notify("Izinkan “Tampilkan di atas aplikasi lain”, lalu kembali ke sini.");
        return;
      }
      if (overlay.running) await capturePlugin.stopBubble();
      else await capturePlugin.startBubble();
      await api.setSetting("bubble", !overlay.running);
      overlay = await capturePlugin.overlayStatus();
    } catch (err) {
      app.notify(errText(err));
    }
  }

  async function exportData() {
    try {
      const r = await api.exportJson();
      if (app.info?.platform === "android") {
        await writeText(r.json);
        app.notify("Backup disalin ke clipboard (juga disimpan di folder aplikasi)");
      } else {
        app.notify(`Backup disimpan: ${r.path}`);
      }
    } catch (err) {
      app.notify(errText(err));
    }
  }

  const fieldLabel = { domain: "Domain link", keyword: "Kata kunci", source: "Sumber" };
</script>

<div class="page">
  <h1>Pengaturan</h1>

  <section class="card block">
    <h2>Capture</h2>
    <label class="tog"><input type="checkbox" checked={bool("fetch_meta")} onchange={() => toggle("fetch_meta")} />
      <span><b>Ambil judul & deskripsi link otomatis</b><br /><span class="faint">Dari Open Graph / oEmbed. Matikan kalau mau 100% offline.</span></span></label>
    <label class="tog"><input type="checkbox" checked={bool("fetch_thumbnail")} onchange={() => toggle("fetch_thumbnail")} />
      <span><b>Simpan thumbnail kecil</b><br /><span class="faint">320px, ±15 KB per item.</span></span></label>
    <label class="tog"><input type="checkbox" checked={app.setting("enable_image", false)} onchange={() => toggleApp("enable_image")} />
      <span><b>Lampiran screenshot / foto</b><br /><span class="faint">Buat konten yang tidak bisa diambil lewat link (mis. post IG). Jadi thumbnail juga.</span></span></label>
    <label class="tog"><input type="checkbox" checked={app.setting("enable_voice", false)} onchange={() => toggleApp("enable_voice")} />
      <span><b>Voice note</b><br /><span class="faint">Rekam ide pakai suara. Disimpan sebagai audio, tanpa transkrip.</span></span></label>
    {#if hotkey}
      <p class="muted">Tangkap cepat dari mana saja: <kbd>{hotkey}</kbd>. Menutup jendela utama tidak mematikan app (lihat ikon tray).</p>
    {/if}
  </section>

  {#if overlay?.supported}
    <section class="card block">
      <h2>Gelembung mengambang (Android)</h2>
      <p class="muted">
        Gelembung kecil di atas aplikasi lain. Ketuk untuk menyimpan isi clipboard + catatan. Tidak membaca layar dan
        otomatis sembunyi saat mode hemat baterai.
      </p>
      <div class="row wrap">
        <button class:primary={!overlay.running} onclick={bubble}>
          {!overlay.granted ? "Beri izin tampil di atas aplikasi" : overlay.running ? "Matikan gelembung" : "Nyalakan gelembung"}
        </button>
        {#if overlay.powerSave}<span class="chip accent">Mode hemat baterai aktif</span>{/if}
      </div>
      <p class="faint">Cara lain yang paling hemat: tombol Bagikan → Si Pindel di YouTube, IG, TikTok, Telegram, WhatsApp, atau browser.</p>
    </section>
  {/if}

  <section class="card block">
    <h2>Review Inbox</h2>
    <p class="muted">Pengingat muncul di Inbox pada hari yang dipilih, kalau masih ada item yang belum diatur.</p>
    <label class="field">Hari review
      <select value={String(app.setting("review_day", 0))} onchange={(e) => app.saveSetting("review_day", Number(e.currentTarget.value))}>
        <option value="-1">Tidak usah diingatkan</option>
        {#each REVIEW_DAYS as d, i}<option value={String(i)}>{d}</option>{/each}
      </select>
    </label>
    <p class="faint">Item yang lebih dari 14 hari di Inbox diberi tanda ⏰.</p>
  </section>

  <section class="card block">
    <h2>Aturan otomatis</h2>
    <p class="muted">Tanpa AI: kalau cocok, item baru langsung masuk ke tempatnya dan/atau diberi tag.</p>
    {#if rules.length}
      <ul class="rules">
        {#each rules as r (r.id)}
          <li class="row">
            <span class="grow">
              <span class="chip">{fieldLabel[r.field]}</span>
              <b>{r.field === "source" ? SOURCE_LABEL[r.pattern] ?? r.pattern : r.pattern}</b>
              →
              {#if r.container_id}{app.container(r.container_id)?.name ?? "?"}{/if}
              {#if r.tag}<span class="chip accent">#{r.tag}</span>{/if}
            </span>
            <button class="ghost icon" onclick={() => delRule(r)} title="Hapus aturan">✕</button>
          </li>
        {/each}
      </ul>
    {/if}
    <form class="rule-form" onsubmit={addRule}>
      <select bind:value={rField}>
        <option value="domain">Domain link</option>
        <option value="keyword">Kata kunci</option>
        <option value="source">Sumber</option>
      </select>
      {#if rField === "source"}
        <select bind:value={rPattern}>
          <option value="">Pilih sumber…</option>
          {#each Object.entries(SOURCE_LABEL) as [k, v]}<option value={k}>{v}</option>{/each}
        </select>
      {:else}
        <input bind:value={rPattern} placeholder={rField === "domain" ? "contoh: github.com" : "contoh: resep"} />
      {/if}
      <select bind:value={rContainer}>
        <option value="">(tetap di Inbox)</option>
        {#each ["project", "area", "resource"] as k}
          <optgroup label={PARA_LABEL[k as "project"]}>
            {#each app.activeContainers.filter((c) => c.kind === k) as c}<option value={String(c.id)}>{c.name}</option>{/each}
          </optgroup>
        {/each}
      </select>
      <input bind:value={rTag} placeholder="tag (opsional)" />
      <button class="primary" disabled={!rPattern.trim() || (!rContainer && !rTag.trim())}>Tambah</button>
    </form>
  </section>

  <section class="card block">
    <h2>Data</h2>
    <p class="muted">Semua data tersimpan lokal di perangkat ini (SQLite). Tidak ada akun, tidak ada server.</p>
    {#if app.stats}
      <p class="faint">{app.stats.total} item · {app.stats.projects} project · {app.stats.areas} area · {app.stats.resources} resource · {app.stats.outputs} tulisan</p>
    {/if}
    <div class="row wrap">
      <button onclick={exportData}>Ekspor backup (JSON)</button>
      <button onclick={exportMd}>Ekspor Markdown (folder PARA)</button>
    </div>
    <label class="field">Batas cache thumbnail (MB)
      <input type="number" min="10" max="10000" value={app.setting("thumb_cache_mb", 200)} onchange={setCacheLimit} style="max-width:140px" />
    </label>
    {#if cache}
      <p class="faint">
        Thumbnail: {cache.thumbs} file, {formatBytes(cache.thumbs_bytes)} · Lampiran: {cache.attachments} file, {formatBytes(cache.attachments_bytes)}.
        Kalau lewat batas, thumbnail yang paling lama tidak dibuka dihapus duluan; link dan catatannya tetap aman.
      </p>
    {/if}
    {#if app.info}<p class="faint path">Lokasi: {app.info.data_dir}</p>{/if}
  </section>

  <section class="card block">
    <h2>Pembaruan</h2>
    <label class="tog"><input type="checkbox" checked={app.setting("check_updates", true)} onchange={() => app.saveSetting("check_updates", !app.setting("check_updates", true))} />
      <span><b>Cek versi baru otomatis</b><br /><span class="faint">Saat app dibuka (maks. tiap 6 jam), app membaca daftar rilis publik di GitHub. Tidak ada data catatan yang dikirim.</span></span></label>
    <div class="versions">
      <span class="muted">Versi terpasang</span>
      <b>v{app.info?.version}{app.info?.build ? ` · build ${app.info.build}` : " · build lokal"}{app.info?.channel && app.info.channel !== "main" ? ` · ${app.info.channel}` : ""}</b>
      <span class="muted">Versi terbaru</span>
      {#if app.lastCheck?.info.latest_tag}
        <b>
          {app.lastCheck.info.latest_tag}
          {#if app.lastCheck.info.latest_published_at}<span class="faint"> · {new Date(app.lastCheck.info.latest_published_at).toLocaleDateString("id-ID", { day: "numeric", month: "short", year: "numeric" })}</span>{/if}
          {#if app.lastCheck.info.available}<span class="chip accent">bisa diupdate</span>{:else}<span class="chip brand">sudah terbaru ✓</span>{/if}
        </b>
      {:else}
        <span class="faint">{app.info?.build ? "belum dicek" : "cek pembaruan hanya untuk build dari GitHub"}</span>
      {/if}
      {#if app.lastCheck}
        <span class="muted">Dicek</span>
        <span class="faint">{timeAgo(app.lastCheck.at)}</span>
      {/if}
    </div>
    <div class="row wrap">
      <button onclick={checkNow} disabled={checking || !app.info?.build}>{checking ? "Mengecek…" : "Cek sekarang"}</button>
      {#if app.update}
        {#if app.updating}
          <span class="muted">Mengunduh {app.updating.total > 0 ? `${Math.round((app.updating.done / app.updating.total) * 100)}%` : formatBytes(app.updating.done)}…</span>
        {:else}
          <button class="primary" onclick={() => app.installUpdate()}>⬆️ Update ke {app.update.tag}</button>
        {/if}
        <button class="ghost" onclick={() => app.update && openUrl(app.update.url)}>Lihat perubahan</button>
      {/if}
    </div>
    {#if app.info?.platform === "android"}
      <p class="faint">Update dipasang di atas versi lama, jadi catatan kamu tetap ada. Pertama kali, Android akan minta izin “Instal aplikasi tak dikenal” untuk Si Pindel.</p>
    {/if}
  </section>

  <section class="block about">
    <p class="faint">
      Si Pindel v{app.info?.version} · Simpenan Piandel · MIT License ·
      <button class="ghost linkish" onclick={() => openUrl("https://github.com/ahmadhdrtech/si-pindel")}>GitHub</button>
    </p>
  </section>
</div>

<style>
  .versions {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 0.35rem 1rem;
    align-items: center;
  }
  .versions b {
    font-weight: 600;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }
  .block {
    padding: 1rem;
    display: grid;
    gap: 0.7rem;
  }
  .tog {
    display: flex;
    gap: 0.7rem;
    align-items: flex-start;
    cursor: pointer;
  }
  .tog input {
    width: 20px;
    height: 20px;
    margin-top: 0.15rem;
    flex: none;
  }
  kbd {
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 0.05rem 0.4rem;
    font-size: 0.85rem;
  }
  .rules {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 0.3rem;
  }
  .rule-form {
    display: grid;
    grid-template-columns: 150px 1fr 1fr 140px auto;
    gap: 0.5rem;
  }
  .path {
    word-break: break-all;
  }
  .about {
    padding-top: 0;
  }
  .linkish {
    padding: 0;
    min-height: 0;
    text-decoration: underline;
  }
  @media (max-width: 760px) {
    .rule-form {
      grid-template-columns: 1fr 1fr;
    }
  }
</style>
