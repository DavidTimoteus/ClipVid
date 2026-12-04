#!/usr/bin/env bash
# render.sh — HyperFrames render wrapper, tuned setup (lihat ../SETUP_HYPERFRAMES.md)
#
# Kenapa wrapper ini ada (terukur di VM ini, 3 Des 2026 — irisan 5 dtk/300 frame):
#   - TMPDIR + frames-cache DI workspace disk (bukan /tmp tmpfs 512 MB):
#     render mentah DITOLAK ("Low disk space, 0.5 GB free at /tmp") tanpa ini.
#   - PRODUCER_LOW_MEMORY_MODE=false: RAM total VM 7.934 MB < ambang CLI 8.192 MB,
#     jadi CLI otomatis lowMemoryMode -> memaksa screenshot + software GPU + worker 1.
#     Mematikan ini membuka jalur BeginFrame (Chrome 158 MASIH mendukungnya).
#   - PRODUCER_FORCE_SCREENSHOT=false: opt-out dari paksaan screenshot saat GPU software.
#   - --workers 1: 2 worker TERUKUR lebih lambat 39% (capture 0,778 vs 0,381 dtk/frame)
#     karena CPU efektif cuma ~1,5 core.
#   - --quality high untuk final, draft untuk iterasi/preview (lihat package.json).
#
# Hasil terukur (irisan 0-5 dtk, 300 frame, komposisi Bugatti #12):
#   T0 baseline (trial):  screenshot, 1 worker, high  -> wall 198 dtk (capture 0,381 dtk/frame)
#   T1c tuned:            beginframe, 1 worker, high  -> wall 159 dtk (capture 0,273 dtk/frame, -28%)
#   Proyeksi klip penuh 2957 frame: ~24 mnt (vs trial 31 mnt 49 dtk; Remotion 25 mnt).
#
# Pemakaian:
#   ./render.sh --output ../out/klip.mp4 [--quality high|draft] [--start 0 --end 5]
#   HF_WORK_DIR=/path/ke/work ./render.sh ...   (default: ../work dari folder hf/)
#   QUALITY=draft ./render.sh ...               (default: high)
#   FPS=24 ./render.sh ...                      (default: 60; untuk draft timing)
#   HF_WAIT=1 ./render.sh ...                   (default: gagal cepat bila ada render lain)
#
# JANGAN pass --fps/--quality/--workers di "$@" (duplikat flag — perilaku
# CLI tidak pasti); pakai env FPS/QUALITY di atas.
#
# Penjaga tambahan (rekonsiliasi audit Boss, 3 Des 2026 — lihat ../SETUP_HYPERFRAMES.md §10):
#   - chmod go-w "$HOME" tiap render (self-healing): runtime membuat
#     /home/hatch 2770 dan bisa mengembalikannya sendiri; CLI menolak
#     cache di bawah direktori group-writable ("Browser not available").
#   - Penjaga RAM: exit 70 bila MemAvailable < 800 MB; warning < 1500 MB.
#     (Ambang 1500 MB dari audit DITOLAK sebagai gate keras: render penuh
#     TERBUKTI jalan dengan available ~1,3 GB.)
#   - --no-wait: gagal cepat bila render lain sedang jalan (lock 1-per-akun).
#     (--strict SENGAJA tidak dipakai — lihat catatan di bawah.)
#
# TIDAK PERNAH: upload / simpan Drive dari wrapper ini. Render saja.
set -euo pipefail
cd "$(dirname "$0")"

WORK_DIR="${HF_WORK_DIR:-$PWD/../work}"
mkdir -p "$WORK_DIR/tmp" "$WORK_DIR/hf-cache"

export TMPDIR="$WORK_DIR/tmp"
export HYPERFRAMES_EXTRACT_CACHE_DIR="$WORK_DIR/hf-cache"
export PRODUCER_LOW_MEMORY_MODE=false
export PRODUCER_FORCE_SCREENSHOT=false

QUALITY="${QUALITY:-high}"

# Pre-check ringan: binary chrome-headless-shell harus bisa jalan.
# (Doctor lengkap sengaja tidak dijadikan gate: ia gagal untuk hal opsional
#  seperti whisper/TTS/BGM/Docker yang tidak memengaruhi render.)
# Jaga cache privat: CLI menolak cache yang group-writable (dir 770 di bawah
# ~/.cache/hyperframes/history + node-compile-cache membuat doctor ✗ Chrome
# meski binary-nya sudah benar; terukur 3 Des 2026 — chmod ini memperbaikinya).
# + /home/hatch sendiri: runtime membuatnya 2770 dan bisa mengembalikannya
# (kembali 2770 di 13:24; render 14:57 GAGAL "Browser not available" karenanya).
if [ -d "$HOME/.cache/hyperframes" ]; then
  chmod -R go-w "$HOME/.cache/hyperframes" 2>/dev/null || true
fi
chmod go-w "$HOME" 2>/dev/null || true

# Penjaga RAM (lihat §10): jangan mulai render bila mesin sudah sekarat.
AVAIL_MB=$(awk '/MemAvailable/ {print int($2/1024)}' /proc/meminfo)
if [ "$AVAIL_MB" -lt 800 ]; then
  echo "STOP: RAM available hanya ${AVAIL_MB} MB (< 800). Tutup proses lain dulu (ps aux --sort=-%mem)." >&2
  exit 70
elif [ "$AVAIL_MB" -lt 1500 ]; then
  echo "WARN: RAM available ${AVAIL_MB} MB — render tetap jalan, tapi JANGAN jalankan pekerjaan berat lain bersamaan." >&2
fi
CHROME_BIN="$(npx --yes hyperframes@0.10.10 browser path 2>/dev/null || true)"
if [ -n "$CHROME_BIN" ] && [ -x "$CHROME_BIN" ]; then
  "$CHROME_BIN" --version >/dev/null 2>&1 \
    || { echo "WARN: chrome-headless-shell tidak bisa jalan: $CHROME_BIN" >&2; }
else
  echo "WARN: chrome-headless-shell belum ter-cache; render akan mengunduhnya (browser ensure)." >&2
fi

# Matikan preview Studio yang tertinggal sebelum render (hemat RAM/CPU).
npx --yes hyperframes@0.10.10 preview --stop >/dev/null 2>&1 || true

# --no-wait: gagal cepat bila ada render lain (lock 1-per-akun);
# HF_WAIT=1 untuk kembali antre.
# (--strict SENGAJA tidak dipakai: komposisi Nyolong yang sedang dibangun
# punya 18 lint error video_nested_in_timed_element — satu pola struktur
# yang sama di semua scene — dan --strict akan memblokir rendernya.
# Lint tetap dijaga lewat `npm run check` setelah ubah komposisi.)
WAIT_FLAG="--no-wait"
[ "${HF_WAIT:-0}" = "1" ] && WAIT_FLAG="--wait"
npx --yes hyperframes@0.10.10 render \
  --fps "${FPS:-60}" \
  --quality "$QUALITY" \
  --workers 1 \
  $WAIT_FLAG \
  --frames-cache-dir "$WORK_DIR/hf-cache" \
  "$@"

# Hygiene: jangan tinggalkan preview workers idle (makan 1 core via swiftshader).
npx --yes hyperframes@0.10.10 preview --stop >/dev/null 2>&1 || true
