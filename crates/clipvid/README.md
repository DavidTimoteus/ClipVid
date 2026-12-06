# clipvid — builder video (render + komponen klip)

Library render ClipVid di atas fframes: `ClipVideo::from_spec` membangun
video fframes dari spec yang sudah divalidasi. Semua angka datang dari spec;
tidak ada konstanta klip hardcode di sini (kecuali perilaku animasi tetap
yang didokumentasikan di `components.rs`).

Sumber: `fase5b-gates/src/{lib,components}.rs` (kode render IDENTIK dengan
fase5e: Bt709 + audio 48 kHz; hanya beda komentar). Binary `clip` TIDAK di
sini — pindah ke `crates/clipvid-cli`.

## Isi

- `src/lib.rs` — `ClipVideo::from_spec`, `run_cli` (perintah fframes:
  `render`, `frame`, `strip`, `inspect`, `audio analyze`, `timeline`).
- `src/components.rs` — komponen klip: `Facecam` (crop + torn-cut border
  putih ~16–18px + grid tengah), `WordCaptions` (gaya v5, Reveal),
  `HitVfx` (flash + ring + speed lines, SVG polos), badge/banner/sticker,
  outro 4 dtk, grade Bt709.
- Spec di-re-export sebagai `crate::spec` (tipe dari `clipvid-spec`).

## Build / test

```bash
cargo build --release -p clipvid-cli   # binary `clip` memakai lib ini
cargo test -p clipvid
```

Catatan: crate ini bergantung fframes (butuh toolchain lengkap + libx264
ABI 163 — lihat `docs/build.md`). Build penuh TIDAK jalan di CI gratis;
itu job tahap 3 (butuh self-hosted runner).
