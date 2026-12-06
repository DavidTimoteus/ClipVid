# clipvid-spec — format `clip.json` + validasi

Satu klip = satu file `clip.json` (data, bukan kode) yang di-parse ke
`ClipSpec` bertipe + divalidasi saat load (`deny_unknown_fields` — field
tak dikenal ditolak).

**Kunci CI gratis:** crate ini **TANPA dependensi fframes**, jadi
`cargo fmt --check`, `cargo clippy`, dan `cargo test` untuk crate ini bisa
jalan di runner GitHub-hosted gratis (audit §4.3, §9 — CI tahap 1-2).

Sumber: `fase3-skill/template/src/spec.rs` (tidak diubah kecuali path test
yang mengikuti lokasi workspace).

## Isi

- `src/spec.rs` — semua struct spec (`ClipSpec`, `SegmentSpec`, `SfxSpec`,
  `BgmSpec`, `VfxSpec`, …) + `load()` + validator + tes unit.
- `examples/nyolong/clip.json` — spec contoh Nyolong (dipakai validasi JSON
  di CI + tes `valid_nyolong_spec_passes`).

## Build / test

```bash
cargo fmt --check -p clipvid-spec   # harus hijau (gerbang CI lint)
cargo clippy -p clipvid-spec
cargo test -p clipvid-spec          # 12 tes (6 Des 2026)
```
