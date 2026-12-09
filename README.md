# Si Pindel

**Simpenan Piandel** (bahasa Jawa: simpanan yang andal). Second brain ringan untuk Android dan desktop, pakai metode **CODE** (Capture, Organize, Distill, Express) dan **PARA** (Projects, Areas, Resources, Archives).

Semua data tersimpan **lokal** di perangkat (SQLite). Tanpa akun, tanpa server, tanpa AI.

![Cari](docs/screenshot-search.png)

## Fitur (v0.2)

| Tahap | Yang bisa dilakukan |
| --- | --- |
| **Capture** | Tempel link atau tulis catatan/ide. Lampirkan **screenshot/foto** (untuk post yang tidak bisa diambil lewat link) atau **voice note** (tanpa transkrip). Android: **Bagikan → Si Pindel** dari YouTube, Instagram, TikTok, Telegram, WhatsApp, browser. Gelembung mengambang (opsional). Desktop: **Ctrl+Shift+Space** dari mana saja (isi clipboard berupa link otomatis terisi). |
| **Organize** | Semua masuk **Inbox** dulu, lalu pindahkan ke Project / Area / Resource. Project bisa punya tenggat, selesai → **Arsipkan**. **Aturan otomatis** (tanpa AI): domain, kata kunci, atau sumber → langsung ke tempatnya dan/atau diberi tag. Tag `#bebas`. **Saran folder** (tanpa AI) dari aturan, kata kunci nama/deskripsi folder, situs dan kreator yang sama, tag, dan aktivitas terakhir, lengkap dengan alasannya. **Review satu per satu**: item Inbox terlama dulu, dengan pertanyaan “buat proyek mana ini berguna?” dan pengingat mingguan; item >14 hari ditandai ⏰. Satu catatan bisa **ditautkan** ke beberapa project tanpa dipindah. Project bisa jadi **bagian dari Area**. |
| **Distill** | Progressive summarization: lapis 1 highlight, lapis 2 tandai inti (★), lapis 3 ringkasan versi sendiri. |
| **Express** | Editor tulisan yang menarik highlight/ringkasan dari item sumber, lalu salin sebagai Markdown. |
| **Home + Cari** | Halaman utama menggabungkan kotak tangkap, Inbox, dan pencarian. Full-text search (SQLite FTS5) ke judul, deskripsi, catatan, highlight, ringkasan, tag, dan URL. Filter sumber dan tag. `Ctrl+K`. Di Android, tombol kembali mengikuti hirarki halaman dan di Home perlu ditekan dua kali untuk keluar. |

Detail lain:

- Info link (judul, deskripsi, thumbnail) diambil otomatis dari oEmbed (YouTube, TikTok) atau Open Graph. Bisa dimatikan di Pengaturan.
- Thumbnail dikecilkan ke lebar 320px JPEG (±10–25 KB). Bisa dimatikan.
- Parameter pelacak (`utm_*`, `si`, `igsh`, `fbclid`, dll.) dibuang supaya link yang sama tidak tersimpan dua kali; capture ulang link yang sama menambahkan catatan ke item lama.
- Ekspor backup JSON, atau **ekspor Markdown** berstruktur folder PARA (cocok untuk Obsidian).
- Batas cache thumbnail (default 200 MB): kalau lewat, thumbnail yang paling lama tidak dibuka dihapus duluan; link dan catatan tetap aman.
- Catatan terkait di halaman item (situs/kreator/tag yang sama).
- Mode gelap mengikuti sistem.
- **Cek pembaruan**: app membaca daftar rilis di GitHub saat dibuka (maks. tiap 6 jam) dan menampilkan banner kalau ada versi baru, lengkap dengan tombol unduh APK/installer. Pengaturan menampilkan versi terpasang dan versi terbaru. Bisa dimatikan.
- Tulisan yang belum disimpan jadi **draft** otomatis, jadi tidak hilang saat pindah aplikasi.

| Desktop: tangkap cepat | Android (tampilan sempit) | Express |
| --- | --- | --- |
| ![Tangkap cepat](docs/screenshot-quick.png) | ![Mobile](docs/screenshot-mobile.png) | ![Express](docs/screenshot-express.png) |

## Android: share sheet dan gelembung

- **Bagikan → “Simpan ke Si Pindel”** muncul di menu share semua aplikasi yang membagikan teks/link. Si Pindel terbuka dengan lembar tangkap cepat yang sudah terisi.
- **Gelembung mengambang** (Pengaturan → Nyalakan gelembung) perlu izin “Tampilkan di atas aplikasi lain”. Ketuk gelembung → Si Pindel membuka lembar tangkap cepat dan membaca clipboard (Android hanya mengizinkan baca clipboard saat app di depan).
  - Tidak membaca layar, tidak memakai AccessibilityService.
  - Tidak ada timer/polling. Otomatis sembunyi saat **mode hemat baterai**.
  - Berjalan sebagai foreground service dengan notifikasi senyap yang punya tombol “Matikan”.

## Stack

- [Tauri 2](https://tauri.app) + Rust (core, database, ambil metadata)
- Svelte 5 + Vite (UI), tanpa framework UI tambahan
- SQLite (bundled) + FTS5
- Plugin Tauri lokal `plugins/tauri-plugin-capture` (Kotlin) untuk share sheet dan gelembung Android

## Menjalankan dari source

Prasyarat: [prasyarat Tauri 2](https://v2.tauri.app/start/prerequisites/) (Rust, [Bun](https://bun.sh); untuk Android: Android Studio/SDK, NDK, JDK 17).

```bash
bun install
bun run tauri dev               # desktop
bun run tauri build             # installer desktop

# Android
bun run tauri android init      # sekali saja, membuat src-tauri/gen/android
bun run tauri android dev       # ke HP/emulator yang terhubung
bun run tauri android build --apk
```

Tes:

```bash
cd src-tauri && cargo test   # database, pencarian, aturan, parser link, thumbnail
bun run check                 # type-check Svelte/TypeScript
```

## Build otomatis (GitHub Actions)

Workflow `.github/workflows/build.yml` menjalankan tes, lalu membangun:

- APK Android (arm64) dan installer desktop — diunduh dari halaman **[Releases](../../releases)** (bisa dari HP). Setiap commit yang di-push otomatis dibangun dan dipajang sebagai rilis + tag: `main` → `v<versi>-build.<n>` (Latest), branch lain → pre-release `v<versi>-<branch>.<n>`. Disimpan 10 terakhir per branch. Push tag `v*` (mis. `v0.2.0`) membuat rilis resmi.
- Installer Linux (`.deb`, `.AppImage`), Windows (`.msi`, `.exe`), macOS (`.dmg`)

APK dari CI ditandatangani dengan kunci sementara kalau secret `ANDROID_KEYSTORE_BASE64` belum diisi. Itu cukup untuk dicoba, tapi untuk update tanpa uninstall, isi secret berikut sekali:
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`.

## Struktur

```
src/                    UI Svelte (views/, components/, lib/)
src-tauri/src/db.rs     skema SQLite (migrasi v2) + PARA + FTS5 + aturan + saran folder
src-tauri/src/meta.rs   deteksi sumber, oEmbed/Open Graph, thumbnail
src-tauri/src/lib.rs    perintah Tauri, hotkey global, tray, jendela tangkap cepat
plugins/tauri-plugin-capture/android   ShareActivity, BubbleService (Kotlin)
```

## Rencana berikutnya

- iOS (share extension)
- Sinkronisasi cloud opsional (data tetap lokal-dulu)
- Konektor AI opsional dengan API key milik sendiri
- Impor dari Google Keep / Notion

## Lisensi

[MIT](LICENSE)
