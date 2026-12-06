# clipvid-thumbnail — pipeline thumbnail native Rust

Pipeline thumbnail HD native Rust (Fase 5c, GO PENUH 5 Des 21:06 WIB):
cutout u2net → Real-ESRGAN x2 → GFPGAN → compositing Kartu.
Rebuild Kartu v4: PSNR 55,51 dB (9:16) / 54,16 dB (3:4), SSIM 0,999+,
audit 22/22; uji buta Boss: SETARA builder Python v4.

Sumber: `fase5c-thumbnail` (Tahap 1–5, tidak diubah kecuali nama paket/lib
+ versi workspace). **Edisi 2021** (seperti aslinya) — jangan paksa 2024
tanpa menguji ulang parity Tahap 1–4.

## Isi

- `src/` — `composite.rs`, `upscale.rs`, `gfpgan.rs`, `pil*.rs`,
  `thumbnail_json.rs` (spec `thumbnail.json`), `numpy_rng.rs`,
  `ziggurat.rs`.
- `src/bin/` — binary kecil: `cutout`, `upscale`, `thumbnail`, `gfpgan`.
- `vendor/` — `ort` 1.16.3 di-vendor (di-yank dari crates.io; alasan +
  sumber + SHA-256 di `VENDOR.md`).
- `models/` — symlink ke `fase5c-thumbnail/models/` (model ONNX TIDAK
  di-repo — bawa sendiri, lihat `THIRD_PARTY_NOTICES.md`).

## Build / test

```bash
cargo test -p clipvid-thumbnail
```

Dipakai lewat binary `clip`: `clip thumbnail --spec <thumbnail.json>`
(lihat `crates/clipvid-cli/README.md`).

Batasan `ort` 1.16.3: hanya SATU `Environment` per proses (singleton) —
`CutoutSession::new` hanya boleh dipanggil sekali per proses.
