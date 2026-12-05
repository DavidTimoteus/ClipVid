# Vendor: ort 1.16.3

`ort` 1.16.0–1.16.3 **yanked** di crates.io (diketahui 5 Des 2026) — cargo menolak
memilihnya untuk resolusi baru. Karena keputusan Boss Q5 mem-pin `ort` stabil
1.16.3 (bukan RC 2.0), sumber crate ini di-vendor dari arsip resmi crates.io:

- File: `ort-1.16.3.crate` dari https://static.crates.io/crates/ort/ort-1.16.3.crate
- SHA-256: `889dca4c98efa21b1ba54ddb2bde44fd4920d910f492b618351f839d8428d79d`
  (cocok dengan `cksum` entri 1.16.3 di sparse index crates.io — terverifikasi
  5 Des 2026 dari `~/.cargo/registry/index/.../.cache/3/o/ort`).
- Isi di-unpack apa adanya ke `vendor/ort-1.16.3/` (tidak ada patch).
- `Cargo.toml` memakai path dependency + `default-features = false` +
  `features = ["load-dynamic"]` — jadi tidak ada download binary ORT 1.16
  dari GitHub saat build; dylib dimuat runtime via `ORT_DYLIB_PATH`.
