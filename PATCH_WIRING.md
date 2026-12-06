# PATCH_WIRING.md — ClipVid: fork fframes + ffmpeg-sys-fframes (audit §3.2)

> Dibuat 6 Des 2026 ~18:40 WIB oleh agen P1 (fork + patch, langkah 1–2 audit §3.2).
> **JANGAN commit ke ClipVid dulu** — wiring ini diterapkan saat migrasi workspace.
> Toolchain terpasang: cargo/rustc **1.100.1** (`/home/hatch/.cargo/bin`).
>
> ✅ **FINAL — Fix A sudah masuk fork (6 Des 2026 18:42 WIB, commit
> `8a151fc9…`).** Rev pin di bawah ini adalah rev fork yang memuat Fix A.
> Jangan pakai rev dasar `779928ac…` saja untuk build produksi (tanpa Fix A,
> TP pasca-encode AAC bisa +1,18 dBTP seperti Freestyle v2).

## 6. Fix A — SUDAH MASUK FORK (Freestyle v3, ceiling limiter -1,0 → -4,5 dBFS)

- **Status (6 Des 2026 18:42 WIB): SELESAI + TERVERIFIKASI.**
- **Commit fork:** `8a151fc9bcc9f26a61c642f394f5f8d7b5734148` (branch `main`,
  parent `4dbf1e8a88f7`), pesan
  `audio: lower limiter ceiling default -1.0 -> -4.5 dBFS (AAC true-peak headroom)`.
- **Sumber:** patch resmi Moni `patches/fframes-limiter-ceiling.patch`,
  sha256 `1d65c2ae5b5aa16d6e95a200467ee7a055ca18c647015e3f0cc50727fabaa919`
  (cocok). Diterapkan via `git apply` ke salinan `fframes/src/audio_mix.rs`
  dari fork main (byte-identik dengan checkout lokal rev 779928ac) lalu
  upload Contents API. Verifikasi: blob
  `a1784032ae0e73f64b4da591e8236c276bc5873e` — byte-identik dengan file hasil
  apply, memuat `ceiling_db: -4.5` + komentar lengkap, `ceiling_db: -1.`
  sudah tidak ada.
- **Isi perubahan:** `fframes/src/audio_mix.rs`, `LimiterOptions::default()`,
  `ceiling_db: -1.` → `-4.5` + komentar penjelasan (AAC +~2,0 dB;
  -3,5 masih gagal -0,71 dBTP pasca-encode; -4,5 → ~-1,7, margin ~0,7 dB;
  voice maks ~-9,7 dB tak tersentuh). Detail lengkap:
  `docs/fframes-fork.md`.
- **Keputusan image crate (koordinator, TERCATAT di `docs/fframes-fork.md`):**
  tweak lokal `image` png+jpeg saja TIDAK ikut ke fork — fork = upstream
  murni + Fix A saja. Terverifikasi: `fframes/Cargo.toml` fork tetap
  `image = "0.25.0"` (18:42 WIB).
- **Rev pin untuk build (memuat Fix A):**
  `8a151fc9bcc9f26a61c642f394f5f8d7b5734148` — ganti `779928ac…` di §1/§3
  dengan rev ini. (Rev dasar 779928ac tetap ancestor-nya.)
- **Dampak (terverifikasi dari laporan Moni 18:37 WIB):** Fix A yang membuat
  Freestyle v3 lolos audit — TP +1,18 → -2,34 dBTP, gates 11/11 PASS,
  hitungan stabilitas ClipVid kini **1/5**.

## 1. Fork fframes

- **URL:** https://github.com/DavidTimoteus/fframes
- **Upstream:** https://github.com/dmtrkovalenko/fframes
- **Rev yang dipakai (pinned, MEMUAT Fix A):**
  `8a151fc9bcc9f26a61c642f394f5f8d7b5734148`
  (`audio: lower limiter ceiling default -1.0 -> -4.5 dBFS (AAC true-peak headroom)`,
  branch `main`, 6 Des 2026 18:42 WIB).
- **Rev dasar:** `779928ac7f6deee550cf30a6865b689a0186ad08`
  (`fix(webvtt): accept a leading byte-order mark (#293)`, HEAD checkout analisis)
  — ancestor dari rev pin (parent rev pin = `4dbf1e8a88f7`, main sebelum Fix A).
- **Verifikasi:** `git ls-remote` fork → `main` = `4dbf1e8a88f7`; `git merge-base
  --is-ancestor 779928ac main` → **YA, 779928ac adalah ancestor fork main**.
- **Catatan jujur:** tag `v1.4.2` di fork mengarah ke commit lain
  (`b33f46b0…`, peeled dari tag object `43c75a2d…`), BUKAN ke `779928ac`.
  `779928ac` adalah commit main *setelah* tag v1.4.2, dengan `version = "1.4.2"`
  di `Cargo.toml` (belum ada rilis baru). Pin memakai rev commit, bukan tag —
  jadi ini tidak berpengaruh, tapi jangan ganti pin ke tag `v1.4.2` tanpa cek
  ulang (isinya lebih lama).

## 2. Fork rust-ffmpeg-sys + patch `--no-same-owner`

- **URL:** https://github.com/DavidTimoteus/rust-ffmpeg-sys
- **Upstream:** https://github.com/dmtrKovalenko/rust-ffmpeg-sys
- **Branch yang di-patch: `fframes`** (BUKAN `master`!)
  - `master` = crate `ffmpeg-sys-next` 9.0.0, **tidak punya** `build_prebuilt.rs`.
  - Branch `fframes` = sumber crate `ffmpeg-sys-fframes` 9.0.0 yang diterbitkan
    ke crates.io: `build_prebuilt.rs` + `build.rs` di branch ini **identik
    byte-per-byte** dengan registry lokal
    (`~/.cargo/registry/src/*/ffmpeg-sys-fframes-9.0.0/`), kecuali patch lokal.
    `Cargo.toml` branch vs registry hanya berbeda normalisasi cargo
    (registry = hasil generate otomatis); nama + versi sama:
    `ffmpeg-sys-fframes 9.0.0`.
- **Patch commit:** `d4ca8b80b4d61eaae879f57316bca300e0b9d479`
  - Pesan: `patch: tar --no-same-owner di build_prebuilt.rs (audit ClipVid §3.2)`
  - Parent (ujung branch upstream): `b9f59873b48334d1bf19861f6499a7cabe92c82b`
  - File: `build_prebuilt.rs` (repo root), blob SHA
    `509f08d2b97b4f1be58e2de32ab165a57168874e`, ukuran 8497 byte
  - Isi patch: `.arg("--no-same-owner")` di pemanggilan `tar -xzf` di `fn install`
    + komentar `PATCH FORK (6 Des 2026, audit ClipVid §3.2)` — sama persis
    maksudnya dengan patch lokal registry 5 Des 2026 (Fase 5e).
  - **Verifikasi:** GET Contents API `?ref=fframes` → SHA cocok dengan blob
    commit, isi byte-identik dengan file patch lokal, memuat
    `--no-same-owner`.
  - Commit dibuat via Git Data API (blob → tree → commit → update ref),
    karena helper `github_pat.py upload` meng-hardcode `branch: "main"`.

## 3. Snippet TOML untuk migrasi workspace

Tempel di `Cargo.toml` workspace root ClipVid (ganti path-dep fframes yang lama):

```toml
[patch.crates-io]
# ffmpeg-sys-fframes 9.0.0 dari fork (branch fframes) — membawa patch
# tar --no-same-owner (commit d4ca8b80). WAJIB: patch hanya aktif bila
# versi di fork == versi yang diminta fframes-media (9.0.0). JANGAN hapus
# patch registry lokal sebelum proof build lolos dari fork ini.
ffmpeg-sys-fframes = { git = "https://github.com/DavidTimoteus/rust-ffmpeg-sys", branch = "fframes" }

[workspace.dependencies]
fframes = { git = "https://github.com/DavidTimoteus/fframes", rev = "8a151fc9bcc9f26a61c642f394f5f8d7b5734148", features = ["cli", "captions", "compile-time-svgtree", "h264", "libav-agree-gpl", "build-portable"] }
```

Lalu tiap crate yang sekarang memakai:

```toml
fframes = { path = "/home/hatch/workspace/fframes-analysis/fframes", features = ["cli", "captions", "compile-time-svgtree", "h264", "libav-agree-gpl", "build-portable"] }
```

diganti menjadi `fframes.workspace = true` (atau `fframes = { workspace = true }`).

## 4. Toolchain

`rust-toolchain.toml` (di samping file ini): `channel = "1.100.1"`,
components `clippy`, `rustfmt` — sesuai rustc terpasang. **Bukan** `1.85.1`
dari contoh audit (itu contoh, bukan versi terpasang).

## 5. Proof build — DICOBA, TERHAMBAT BANDWIDTH (fetch repo 1,56 GB)

- `libx264.so.163` **SUDAH ADA** di `/usr/lib/x86_64-linux-gnu/` per
  6 Des 2026 ~18:45 WIB (restore Step 0 selesai).
- Crate uji: `/tmp/clipvid-proof/` — fframes dari git fork rev pin
  `8a151fc9…` (memuat Fix A) + `[patch.crates-io]` ke fork
  `rust-ffmpeg-sys` branch `fframes`.
- **Status proof (6 Des 2026 ~19:05 WIB): BELUM SELESAI — bukan gagal,
  melainkan fetch lambat.** `cargo tree -p ffmpeg-sys-fframes` tidak
  kunjung selesai karena cargo harus fetch SELURUH histori repo fframes:
  ukuran repo (GitHub API) **1.599.148 KB ≈ 1,56 GB**; setelah ~13 menit
  baru **438 MB** terunduh ke `~/.cargo/git/db/fframes-39b22aded26638b6/`
  (**~600 KB/s** via proxy VM). Penyebab lambat TERBUKTI di sisi cargo:
  `git-remote-https` hidup + db tumbuh stabil (±35–40 MB / 2 menit);
  `git clone --filter=blob:none` repo yang sama via git CLI selesai
  ~3 detik (tanpa blob) — jadi bukan GitHub-nya yang lambat, melainkan
  cargo butuh full history + proxy VM pelan.
- **Yang sudah dibuktikan tanpa build:** offline check
  `CARGO_NET_OFFLINE=true cargo tree` gagal dengan pesan jelas
  `revspec '8a151fc9…' not found` — artinya db cargo memang belum
  memuat commit Fix A saat itu (fetch belum selesai), BUKAN wiring salah.
  `CARGO_NET_GIT_FETCH_WITH_CLI=true` dipakai agar fetch lewat git CLI.
- **Cara lanjutkan (resume, bukan dari nol — objek yang sudah terunduh
  TETAP di db cargo):**
  `cd /tmp/clipvid-proof && CARGO_NET_GIT_FETCH_WITH_CLI=true cargo tree -p ffmpeg-sys-fframes`
  lalu `cargo build --release`. Estimasi: fetch sisa ~1,1 GB ≈ 30 menit
  lagi pada kecepatan ini, baru kemudian resolusi index + build (kompilasi
  fframes + ffmpeg-sys-fframes prebuilt download) — total bisa ~1 jam.
  Job tree dihentikan sementara 19:05 WIB (SIGTERM) untuk menghentikan
  pemakaian bandwidth; progress fetch TERSIMPAN di db cargo.
- Syarat proof yang sah: `cargo build --release` sukses **tanpa** patch
  registry manual, dan `cargo tree` menunjukkan `ffmpeg-sys-fframes`
  ter-resolve ke git fork. Registry lokal tetap ter-patch (tidak
  dipindah/dihapus) sebagai pengaman.
