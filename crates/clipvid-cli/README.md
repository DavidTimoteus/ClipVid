# clipvid-cli — binary `clip` (render + gates + thumbnail)

Binary produksi ClipVid. **Pertama kalinya render + gates + thumbnail
ketiganya native dalam satu binary** (sebelum workspace: produksi 5a =
gates Python + thumbnail native; 5b = gates native + thumbnail Python).

Sumber: bin dari `fase5b-gates/src/bin/clip.rs`; wrapper = gabungan fase5a
(thumbnail native) + fase5b (gates native) — lihat `src/wrapper.rs`.

## Perintah

```bash
clip --spec <clip.json> render [RANGE] [-o out.mp4]   # render klip
clip --spec <clip.json> frame / strip / inspect / timeline
clip --spec <clip.json> audio analyze
clip gates --spec <gates-spec.json> [--gates-native G1,...]  # 11 gerbang
clip thumbnail --spec <thumbnail.json>                       # set thumbnail
```

`gates` / `thumbnail` HARUS jadi argumen pertama; bila bukan, perintah
diteruskan ke `clipvid::run_cli()` (perilaku render template Fase 3).

## Build / test

```bash
cargo build --release -p clipvid-cli   # binary di target/release/clip
cargo test -p clipvid-cli
```

Build release butuh toolchain lengkap + libx264 ABI 163 (lihat
`docs/build.md` + `scripts/ensure-libx264.sh`). Binary workspace
6 Des 2026: md5 `a35f5581…`, `cargo test` workspace 135 passed + 1 ignored,
parity Nyolong 1014/1014 + Nenek 1458/1458 frame pixel-identik.
