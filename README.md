# ClipVid — Super Engine Rust untuk Motion Klip

Satu engine render klip berbahasa Rust (di atas `fframes`): satu klip = satu
`clip.json` bertipe → render native → audit 11 gerbang —
tanpa browser, tanpa Chrome.

**⭐ Engine utama Motion Klip — GO Boss 5 Des 2026 23:09 WIB** ("Udah pas, GO
ClipVid"). Benchmark 6 Des 2026: binary workspace ClipVid merender klip
Nyolong dalam median 369,8 dtk (3 run: 282,5 / 369,8 / 502,8 dtk — sebaran
lebar, tergantung beban VM). Klaim lama 2,5–3,3× vs HyperFrames (254,5 vs
695,4 dtk) DITARIK: HyperFrames belum diukur ulang dengan metodologi yang
sama (`bench/README.md`). Status fase terkini: [`docs/roadmap.md`](docs/roadmap.md).

## Mulai cepat

```bash
# Prasyarat: Rust 1.100.1 (lihat rust-toolchain.toml) + libx264 ABI 163
# (di VM ephemeral pulihkan via: bash scripts/post-reset.sh — lihat docs/build.md)
cargo build --release -p clipvid-cli        # binary: target/release/clip

# Render penuh (dengan audio window decode + preflight RAM terkalibrasi)
./target/release/clip --spec crates/clipvid-spec/examples/nyolong/clip.json render -o out/nyolong.mp4

# Render bertahap & resumable (disarankan untuk VM RAM mepet / klip panjang)
./target/release/clip chunk-render --spec crates/clipvid-spec/examples/nyolong/clip.json -o out/nyolong.mp4 --chunk-frames 640 --resume
# Atau via flag di subcommand render:
./target/release/clip render --chunk-frames 640 --resume --spec crates/clipvid-spec/examples/nyolong/clip.json -o out/nyolong.mp4

# Render ulang audio saja (video lama dipakai ulang byte-identik)
./target/release/clip render --audio-only --reuse-video out/nyolong.mp4 --spec clip.json -o out/nyolong_v2.mp4 --run-report work/runs/render-.../report.json

# Audit 11 gerbang (native Rust) + paket review + deteksi hit
./target/release/clip gates --spec <gates-spec.json> --gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10
./target/release/clip review --spec clip.json --render out/nyolong.mp4 --gates-spec <gates-spec.json>
./target/release/clip hits suggest --spec clip.json --render out/nyolong.mp4
```

### Tuning RAM & Konkurensi

- `CLIPVID_THREADS` (default dibatasi `<= 2`, atau override via `FFRAMES_NUM_THREADS`) — membatasi jumlah worker thread paralel untuk menghemat pool dekoder/pixmap.
- `CLIPVID_SVG_CACHE` (default `16`) — kapasitas LRU `SvgrCache` per worker.
- `CLIPVID_NO_VOICE_WINDOW=1` — menonaktifkan optimasi audio window decode (`voice_window.rs`).

Output standar: 1080×1920 60fps, −14 LUFS / TP ≤ −1 dBTP, outro 4 dtk.
Satu klip = satu `clip.json` (lihat contoh di
`crates/clipvid-spec/examples/nyolong/clip.json`).

## Isi repo

| Path | Isi |
|---|---|
| `crates/` | Workspace Cargo — 4 crate (satu sumber kebenaran) |
| `crates/clipvid-spec/` | Format `clip.json` + validasi + migrasi v1→v2 (tanpa `fframes`) |
| `crates/clipvid/` | Builder video: Facecam, WordCaptions, HitVfx, audio window, preflight RAM terkalibrasi |
| `crates/clipvid-gates/` | 11 gerbang audit native Rust (`clip gates`) |
| `crates/clipvid-cli/` | Binary `clip`: render, `chunk-render`, `audio-only`, `gates`, `review`, `init`, `hits`, `migrate` |
| `PRD.md`, `design.md` | Persyaratan + arsitektur |
| `docs/roadmap.md` | Status fase terkini (pengganti `RENCANA.md`) |
| `docs/build.md`, `docs/fframes-fork.md` | Build yang bisa diulang (fork `fframes`, patch `ffmpeg-sys`) |
| `docs/history/` | Arsip laporan fase, verifikasi historis, dan rencana lama |
| `docker/` | `portable.Dockerfile` (Ubuntu 22.04 + `libx264-163` apt) & `build.Dockerfile` (VM Hatch) |
| `tests/golden/` | Golden frames Nyolong + Nenek (regresi render) |
| `legacy/hyperframes/` | HyperFrames = jalur lama |
| `fase*/` | Riwayat fase 0–5e (kode lama, beku — jangan build dari sini) |
| `bench/` | Metodologi + hasil benchmark |

## CI & Reproducible Build

`.github/workflows/ci.yml`:
- `lint` (`ubuntu-latest`): `cargo fmt --check`, `cargo clippy -- -D warnings` (`clipvid-spec` + `clipvid-gates`), `cargo deny check licenses`, `cargo deny check sources`, `shellcheck scripts/*.sh`, `scripts/validate-schemas.py`.
- `test-spec` (`ubuntu-latest`): `cargo nextest run -p clipvid-spec`.
- `test-gates` (`ubuntu-latest`): `cargo nextest run -p clipvid-gates`.
- `build-full` (`ubuntu-22.04`, `libx264-163` native): `cargo fmt`, `cargo clippy`, dan `cargo test -p clipvid -p clipvid-cli`.

Untuk build container portabel tanpa ketergantungan host lokal:

```bash
docker build -f docker/portable.Dockerfile -t clipvid:0.6.0 .
```

## Determinisme (PRD G4)

Render ulang spec yang sama = **frame checkpoint pixel-identik + gates
report identik** (terbukti parity workspace 6 Des 2026: Nyolong 1014/1014,
Nenek 1458/1458 frame vs produksi fase5e, gates 11/11 identik). Render ulang
penuh bisa beda puluhan frame (56/1014 di satu uji ulang — noise kuantisasi
x264, PSNR ~51 dB, konten identik di mata), jadi "deterministik" dinilai
dengan toleransi PSNR, bukan md5 file MP4.

## Lisensi

Kode ClipVid: **GPL-3.0-or-later** (`LICENSE`) — binary `clip` terikat GPL
(`fframes` `libav-agree-gpl` + `x264`). Lisensi dependensi + model:
`THIRD_PARTY_NOTICES.md`; allowlist lisensi CI: `deny.toml`.
