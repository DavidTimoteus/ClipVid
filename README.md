# ClipVid — Super Engine Rust untuk Motion Klip

Satu engine render klip berbahasa Rust (di atas fframes): satu klip = satu
`clip.json` bertipe → render native → audit 11 gerbang → thumbnail set HD —
tanpa browser, tanpa Chrome.

**⭐ Engine utama Motion Klip — GO Boss 5 Des 2026 23:09 WIB** ("Udah pas, GO
ClipVid"). Benchmark 6 Des 2026: binary workspace ClipVid merender klip
Nyolong dalam median 369,8 dtk (3 run: 282,5 / 369,8 / 502,8 dtk — sebaran
lebar, tergantung beban VM). Klaim lama 2,5–3,3× vs HyperFrames (254,5 vs
695,4 dtk) DITARIK: HyperFrames belum diukur ulang dengan metodologi yang
sama (`bench/README.md`). Status fase terkini: `docs/roadmap.md`.

## Mulai cepat

```bash
# Prasyarat: Rust 1.100.1 (lihat rust-toolchain.toml) + libx264 ABI 163
# (pulihkan bila hilang: bash scripts/ensure-libx264.sh — lihat docs/build.md)
cargo build --release -p clipvid-cli        # binary: target/release/clip

# Render klip contoh (Nyolong)
./target/release/clip --spec crates/clipvid-spec/examples/nyolong/clip.json render -o out/nyolong.mp4

# Audit 11 gerbang (native Rust)
./target/release/clip gates --spec <gates-spec.json> --gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10

# Thumbnail set HD (cutout + Real-ESRGAN + GFPGAN, native Rust)
./target/release/clip thumbnail --spec <thumbnail.json>
```

Output: 1080×1920 60fps, −14 LUFS / TP ≤ −1 dBTP, outro 4 dtk.
Satu klip = satu `clip.json` (lihat contoh di
`crates/clipvid-spec/examples/nyolong/clip.json`).

## Isi repo

| Path | Isi |
|---|---|
| `crates/` | Workspace Cargo — 5 crate (satu sumber kebenaran, audit §4.3) |
| `crates/clipvid-spec/` | Format `clip.json` + validasi (tanpa fframes — kunci CI gratis) |
| `crates/clipvid/` | Builder video: Facecam, WordCaptions, HitVfx, audio (Bt709/48 kHz) |
| `crates/clipvid-gates/` | 11 gerbang audit native Rust (`clip gates`) |
| `crates/clipvid-thumbnail/` | Pipeline thumbnail native (`clip thumbnail`) |
| `crates/clipvid-cli/` | Binary `clip`: render + gates + thumbnail |
| `PRD.md`, `design.md` | Persyaratan + arsitektur |
| `docs/roadmap.md` | Status fase terkini (pengganti `RENCANA.md`) |
| `docs/build.md`, `docs/fframes-fork.md`, `PATCH_WIRING.md` | Build yang bisa diulang (fork fframes, patch ffmpeg-sys) |
| `tests/golden/` | Golden frames Nyolong + Nenek (regresi render) |
| `legacy/hyperframes/` | HyperFrames = jalur lama (rencana trial 3 Des 2026) |
| `fase*/` | Riwayat fase 0–5e (kode lama, beku — jangan build dari sini) |
| `bench/` | Metodologi + hasil benchmark |

## CI

`.github/workflows/ci.yml` — tahap 1 (`lint`: fmt, clippy, cargo-deny,
shellcheck, validasi JSON spec) + tahap 2 (`test-spec`: `cargo test
-p clipvid-spec`), di runner GitHub-hosted gratis. Tahap 3 (`build-full`) +
4 (`regression`) butuh self-hosted runner — belum ada.

## Determinisme (PRD G4)

Render ulang spec yang sama = **frame checkpoint pixel-identik + gates
report identik** (terbukti parity workspace 6 Des 2026: Nyolong 1014/1014,
Nenek 1458/1458 frame vs produksi fase5e, gates 11/11 identik). Render ulang
penuh bisa beda puluhan frame (56/1014 di satu uji ulang — noise kuantisasi
x264, PSNR ~51 dB, konten identik di mata), jadi "deterministik" dinilai
dengan toleransi PSNR, bukan md5 file MP4. Md5 thumbnail PNG re-run
identik = syarat tetap. Md5 file MP4 penuh = bonus, bukan syarat.

## Lisensi

Kode ClipVid: **GPL-3.0-or-later** (`LICENSE`) — binary `clip` terikat GPL
(fframes `libav-agree-gpl` + x264). Lisensi dependensi + model:
`THIRD_PARTY_NOTICES.md`; allowlist lisensi CI: `deny.toml`.
