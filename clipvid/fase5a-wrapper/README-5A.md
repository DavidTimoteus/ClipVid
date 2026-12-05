# ClipVid Fase 5a — Pembungkus Rust (`clip gates` + `clip thumbnail`)

Salinan template Fase 3 + dua subcommand pembungkus. **Bukan port native:**
kedua perintah memanggil KODE PYTHON YANG SAMA PERSIS via subprocess,
lalu memvalidasi outputnya. Karena kode penghitungnya sama, angka/md5
harus IDENTIK dengan menjalankan script Python langsung (keputusan Boss
5 Des 13:32 WIB, Q2: "usahakan sama persis" — untuk 5a terpenuhi
by construction).

**Yang TIDAK ada di sini (keputusan Boss Q6):** `clip upload` /
`clip drive-save` — upload + Drive DI LUAR ClipVid, tetap kerjaan worker
via jalur Python/CLI. Fase 5d DIBATALKAN sebagai bagian ClipVid.

## Build

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR=~/workspace/motion-klip/super-engine-rust/fase0-trial/target
cd ~/workspace/motion-klip/super-engine-rust/fase5a-wrapper
cargo build --release        # ~30 dtk incremental (ffmpeg dipakai ulang)
cargo test --release         # 20/20 (12 template + 8 wrapper)
```

Nama paket dibedakan (`clipvid-wrapper-5a`) supaya tidak tabrakan
fingerprint dengan template di target dir bersama. Binary tetap `clip`
(`$CARGO_TARGET_DIR/release/clip`). Bila link gagal `-lx264`, jalankan
`scripts/ensure-libx264.sh` (versi .163 — JANGAN .164); bila toolchain
apt (nasm/yasm/clang) hilang, `apt-get update && apt-get install -y
nasm yasm clang libclang-dev` + `dpkg -i ~/workspace/tools/libx264-163_*.deb`.

## Pakai

```bash
B=$CARGO_TARGET_DIR/release/clip

# Gates: panggil run_gates.py, teruskan exit code, cetak ringkasan.
$B gates --spec ../../fase2-gates/specs/nyolong_template_5e.json \
  --out work/gates-nyolong
$B gates --spec <spec.json> [--out <dir>] [--gates G1,G2] [--gates-dir <dir>]

# Thumbnail: preflight -> builder per format -> validasi output.
$B thumbnail --spec examples/kartu-v4/thumbnail.json

# Perintah fframes tetap jalan seperti template (render/timeline/dll):
$B --spec examples/nyolong/clip.json timeline
```

Exit code: `gates` = sama dengan `run_gates.py` (0 PASS, 1 FAIL, 2 input
error); `thumbnail` = 0 semua format lolos validasi, 1 build/validasi
gagal, 2 spec/preflight gagal (fail-fast, sebelum kerja).

## `thumbnail.json`

Satu file, satu set thumbnail. Nama field memakai nama YANG HIDUP DI KODE
builder (mis. `facecam.{asset_hd, pupil_hd, scale, pupil_canvas,
arc_base}`, `gameplay.asset`, `card.lines`, `card.y0`,
`label_strip.{labels, gold_last, gold_cx}`, `overrides."3x4"`).
**`FACE_T` TIDAK ADA** di builder mana pun — jangan pakai nama itu.

Tahap upscale adalah **PINNED ARTIFACT** (`upscale.mode: "pinned"`):
aset HD yang sudah tervalidasi dipakai ulang dengan md5 tercatat, TIDAK
di-re-run. Alasan: GFPGAN PyTorch TIDAK deterministik (2 run → PSNR
54,80 dB antar-run, temuan RE 5 Des) dan trim HD→trim440 tidak punya
skrip — menjalankan ulang upscale akan MERUSAK md5-identik yang jadi
gerbang GO 5a. Wrapper tetap memverifikasi venv + model ada (fail-fast
bila hilang). Lihat LAPORAN_FASE5A.md §5.

## Verifikasi independen

```bash
# Bandingkan dua gates_report.json secara kanonik (buang elapsed_s +
# normalisasi nama/prefix outdir di path evidence G9):
python3 tools/compare_gates_reports.py <A.json> <B.json>  # exit 0 = identik
```

Hasil lengkap + angka + md5: [LAPORAN_FASE5A.md](LAPORAN_FASE5A.md).
