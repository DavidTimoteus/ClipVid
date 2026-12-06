# clipvid-gates — 11 gerbang audit native Rust

Port 11 gerbang audit ke Rust native (Fase 5b): G1–G10 + G6b. ffmpeg CLI
tetap subprocess (decode audio, ebur128/loudnorm, blackdetect) — yang
native adalah logika gerbangnya.

Sumber: `fase5b-gates/src/gates/` (tidak diubah).

## Hasil terukur

- Parity vs suite Python: Nyolong 463 identik + 1 toleransi, Nenek 102/102
  BIT-IDENTIK; waktu suite −33%/−38%.
- Parity workspace 6 Des 2026: gates 11/11 PASS identik vs produksi fase5e
  (Nyolong + Nenek; `work/parity/GATES_PARITY.md`).

## Isi

- `src/gates/` — logika tiap gerbang + runner + report (`gates_report.json`).
- `src/lib.rs` — re-export (`NATIVE_GATES`, `is_native`, `report`, `runner`)
  supaya `clipvid-cli` memakai jalur yang sama seperti wrapper 5b.
- `specs/` — spec gerbang per klip (dipakai `clip gates`).

## Build / test

```bash
cargo test -p clipvid-gates
```

Dipakai lewat binary `clip`: `clip gates --spec <gates-spec.json>
--gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10` (flag butuh nilai:
daftar gerbang native; tanpa flag = fallback Python semua).
