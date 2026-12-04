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
#   PROFILE=smoke|preview|review|final ./render.sh ...
#     smoke   = draft  + FPS 15 + range 0-2 dtk   (cek komposisi tidak rusak)
#     preview = draft  + FPS 30 + range perubahan (evaluasi edit visual)
#     review  = standard + FPS 30 + full          (review editorial)
#     final   = high   + FPS 60 + full            (publikasi; sama dengan default)
#   Env QUALITY/FPS/START/END mengalahkan default profil; argumen --start/--end
#   di "$@" mengalahkan semuanya. Resolusi TIDAK dibedakan antar profil:
#   CLI 0.10.10 tidak punya preset 720p/540p (--resolution hanya
#   landscape/portrait/4k/square) — komposisi tetap 1080x1920.
#
# JANGAN pass --fps/--quality/--workers di "$@" (ditolak wrapper ini —
# duplikat flag, perilaku CLI tidak pasti); pakai env FPS/QUALITY/PROFILE.
#
# Penjaga tambahan (rekonsiliasi audit Boss, 3 Des 2026 — lihat ../SETUP_HYPERFRAMES.md §10):
#   - chmod go-w "$HOME" BERSYARAT (Fase 1, dipersempit dari tiap-render
#     tanpa syarat): hanya bila $HOME sedang group-writable. Runtime
#     membuat /home/hatch 2770 dan bisa mengembalikannya sendiri; CLI
#     menolak cache di bawah direktori group-writable ("Browser not
#     available" — terukur 3 Des 2026, render 14:57 gagal di 2770,
#     lolos lagi sesudah chmod). Bila sudah 750, ini no-op — tidak ada
#     side effect. Bukti Fase 1 (lihat §11): slice 5 dtk tanpa chmod
#     lolos saat $HOME 750; kasus 2770 tidak ter-reproduksi di Fase 1
#     (state berubah oleh render proyek lain sebelum sempat diuji),
#     jadi chmod dipertahankan dalam bentuk bersyarat ini berdasarkan
#     bukti 3 Des, bukan dihapus permanen. JANGAN hapus catatan ini.
#   - Penjaga RAM: exit 70 bila MemAvailable < 800 MB; warning < 1500 MB.
#     (Ambang 1500 MB dari audit DITOLAK sebagai gate keras: render penuh
#     TERBUKTI jalan dengan available ~1,3 GB.)
#   - --no-wait: gagal cepat bila ada render lain (lock 1-per-akun).
#     (--strict SENGAJA tidak dipakai — lihat catatan di bawah.)
#
# Fase 1 (4 Des 2026 — audit HyperFrames Boss §9): trap cleanup, fail-fast
# Chrome/FFmpeg/disk, validasi QUALITY/FPS + tolak flag duplikat, profil
# render, run report JSON di work/runs/<run-id>/ (CLI/Chrome/FFmpeg version,
# wall time, peak RSS sampel pohon proses, hash aset, output md5).
#
# TIDAK PERNAH: upload / simpan Drive dari wrapper ini. Render saja.
set -euo pipefail
cd "$(dirname "$0")"

# ---------- run identity / log ----------
RUN_ID="$(date +%Y%m%d-%H%M%S)-$$"
START_EPOCH="$(date +%s)"
WORK_DIR="${HF_WORK_DIR:-$PWD/../work}"
RUN_DIR="$WORK_DIR/runs/$RUN_ID"
mkdir -p "$WORK_DIR/tmp" "$WORK_DIR/hf-cache" "$RUN_DIR"
LOG_FILE="$RUN_DIR/render.log"
REPORT_FILE="$RUN_DIR/report.json"
RSS_PEAK_FILE="$RUN_DIR/peak_rss_kb"
echo 0 > "$RSS_PEAK_FILE"
: > "$LOG_FILE"

log() { echo "$*" | tee -a "$LOG_FILE"; }

# ---------- peak RSS sampler (Fase 1, aproksimasi) ----------
# Menjumlah VmRSS pohon proses render tiap 2 dtk; dicatat sebagai aproksimasi
# (bukan angka cgroup) — lihat report.json: peak_rss_mb_approx.
collect_tree() {
  echo "$1"
  local c
  for c in $(ps -o pid= --ppid "$1" 2>/dev/null); do collect_tree "$c"; done
}
sample_rss() {
  local root_pid=$1 out=$2 peak=0
  while kill -0 "$root_pid" 2>/dev/null; do
    local total=0 pid rss
    for pid in $(collect_tree "$root_pid"); do
      rss=$(awk '/VmRSS/ {print $2}' "/proc/$pid/status" 2>/dev/null)
      total=$((total + ${rss:-0}))
    done
    [ "$total" -gt "$peak" ] && peak=$total
    echo "$peak" > "$out"
    sleep 2
  done
}

# ---------- cleanup trap (Fase 1) ----------
# Dipasang AWAL supaya kegagalan preflight pun tercatat di report.json.
RENDER_CODE=0
SAMPLER_PID=""
write_report() {
  local end_epoch wall peak_kb out_md5 out_size out_dur
  end_epoch="$(date +%s)"
  wall=$((end_epoch - START_EPOCH))
  peak_kb="$(cat "$RSS_PEAK_FILE" 2>/dev/null || echo 0)"
  [ -z "$peak_kb" ] && peak_kb=0
  out_md5=""; out_size=""; out_dur=""
  if [ -n "${OUTPUT_PATH:-}" ] && [ -f "$OUTPUT_PATH" ]; then
    out_md5="$(md5sum "$OUTPUT_PATH" | awk '{print $1}')"
    out_size="$(stat -c %s "$OUTPUT_PATH")"
    out_dur="$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$OUTPUT_PATH" 2>/dev/null || echo "")"
  fi
  cat > "$REPORT_FILE" <<EOF
{
  "run_id": "$RUN_ID",
  "started_at": "$(date -d "@$START_EPOCH" -u +%Y-%m-%dT%H:%M:%SZ)",
  "ended_at": "$(date -d "@$end_epoch" -u +%Y-%m-%dT%H:%M:%SZ)",
  "wall_seconds": $wall,
  "exit_code": $RENDER_CODE,
  "profile": "${PROFILE:-final}",
  "quality": "${QUALITY:-}",
  "fps": ${FPS:-0},
  "workers": 1,
  "cli_version": "${CLI_VERSION:-unknown}",
  "chrome_version": "${CHROME_VERSION:-unknown}",
  "ffmpeg_version": "${FFMPEG_VERSION:-unknown}",
  "ffprobe_version": "${FFPROBE_VERSION:-unknown}",
  "ram_available_mb_at_start": ${AVAIL_MB:-0},
  "disk_free_mb_work_dir": $((${WORK_FREE_KB:-0}/1024)),
  "peak_rss_mb_approx": $((peak_kb/1024)),
  "producer_env": {
    "PRODUCER_LOW_MEMORY_MODE": "${PRODUCER_LOW_MEMORY_MODE:-unset}",
    "PRODUCER_FORCE_SCREENSHOT": "${PRODUCER_FORCE_SCREENSHOT:-unset}",
    "PRODUCER_EXPERIMENTAL_FAST_CAPTURE": "${PRODUCER_EXPERIMENTAL_FAST_CAPTURE:-unset}"
  },
  "assets_md5": $ASSETS_JSON,
  "output": {
    "path": "${OUTPUT_PATH:-}",
    "md5": "$out_md5",
    "bytes": "${out_size:-}",
    "duration_seconds": "$out_dur"
  },
  "log": "render.log"
}
EOF
}
cleanup() {
  local code=$?
  RENDER_CODE=$code
  [ -n "$SAMPLER_PID" ] && kill "$SAMPLER_PID" 2>/dev/null || true
  # Matikan preview Studio yang tertinggal (hemat RAM/CPU).
  [ -x "${HF_BIN:-}" ] && "$HF_BIN" preview --stop >/dev/null 2>&1 || true
  write_report
  echo "report: $REPORT_FILE (exit=$RENDER_CODE)" | tee -a "$LOG_FILE"
}
trap cleanup EXIT INT TERM

# Default aset (ditulis ulang nanti sebelum render); membuat report tetap
# valid JSON bila preflight gagal sebelum hash aset dihitung.
ASSETS_JSON="{}"

export TMPDIR="$WORK_DIR/tmp"
export HYPERFRAMES_EXTRACT_CACHE_DIR="$WORK_DIR/hf-cache"
export PRODUCER_LOW_MEMORY_MODE=false
export PRODUCER_FORCE_SCREENSHOT=false

# ---------- binary lokal (Fase 1: reproducible, bukan npx) ----------
HF_BIN="$PWD/node_modules/.bin/hyperframes"
if [ ! -x "$HF_BIN" ]; then
  echo "STOP: binary lokal hyperframes tidak ada: $HF_BIN" >&2
  echo "Jalankan dulu: npm ci   (atau: npm install) di folder hf/" >&2
  exit 70
fi

# ---------- profil render (Fase 1) ----------
# Profil menentukan default QUALITY/FPS/range; env eksplisit mengalahkannya.
PROFILE="${PROFILE:-}"
case "$PROFILE" in
  ""|final)   PROFILE_QUALITY=high;     PROFILE_FPS=60; PROFILE_START=""; PROFILE_END="";;
  smoke)      PROFILE_QUALITY=draft;    PROFILE_FPS=15; PROFILE_START=0;  PROFILE_END=2;;
  preview)    PROFILE_QUALITY=draft;    PROFILE_FPS=30; PROFILE_START=""; PROFILE_END="";;
  review)     PROFILE_QUALITY=standard; PROFILE_FPS=30; PROFILE_START=""; PROFILE_END="";;
  *) echo "STOP: PROFILE tidak dikenal: '$PROFILE' (smoke|preview|review|final)" >&2; exit 64;;
esac
QUALITY="${QUALITY:-$PROFILE_QUALITY}"
FPS="${FPS:-$PROFILE_FPS}"
START="${START:-$PROFILE_START}"
END="${END:-$PROFILE_END}"

# ---------- validasi input (Fase 1) ----------
case "$QUALITY" in
  high|draft|standard|looks|delivery) ;;
  *) echo "STOP: QUALITY tidak valid: '$QUALITY' (high|draft|standard|looks|delivery)" >&2; exit 64;;
esac
case "$FPS" in
  15|24|30|60) ;;
  *) echo "STOP: FPS tidak valid: '$FPS' (15|24|30|60)" >&2; exit 64;;
esac

# Tolak flag yang sudah diatur wrapper (duplikat = perilaku CLI tidak pasti).
HAS_START=0; HAS_END=0; OUTPUT_PATH=""
PREV=""
for a in "$@"; do
  case "$a" in
    --workers|--workers=*|--fps|--fps=*|--quality|--quality=*)
      echo "STOP: flag '$a' dilarang di argumen — pakai env FPS/QUALITY/PROFILE." >&2; exit 64;;
    --start)  HAS_START=1;;
    --start=*) HAS_START=1;;
    --end)    HAS_END=1;;
    --end=*)  HAS_END=1;;
    --output) PREV=output;;
    --output=*) OUTPUT_PATH="${a#--output=}";;
    *) if [ "$PREV" = "output" ]; then OUTPUT_PATH="$a"; PREV=""; fi;;
  esac
done
# Range profil smoke hanya bila tidak ada --start/--end di argumen.
EXTRA_RANGE=()
if [ "$HAS_START" = 0 ] && [ -n "$START" ]; then EXTRA_RANGE+=(--start "$START"); fi
if [ "$HAS_END" = 0 ] && [ -n "$END" ]; then EXTRA_RANGE+=(--end "$END"); fi

# ---------- preflight: Chrome fail-fast (Fase 1) ----------
# Jaga cache privat: CLI menolak cache yang group-writable (dir 770 di bawah
# ~/.cache/hyperframes/history + node-compile-cache membuat doctor ✗ Chrome
# meski binary-nya sudah benar; terukur 3 Des 2026 — chmod ini memperbaikinya).
if [ -d "$HOME/.cache/hyperframes" ]; then
  chmod -R go-w "$HOME/.cache/hyperframes" 2>/dev/null || true
fi
# Self-healing $HOME (Fase 1, bersyarat — lihat header): chmod hanya bila
# $HOME sedang group-writable; no-op bila sudah 750.
if [ -n "$(find "$HOME" -maxdepth 0 -perm -g=w 2>/dev/null)" ]; then
  chmod go-w "$HOME" 2>/dev/null || true
  log "chmod go-w \$HOME (tadi group-writable)"
fi
CHROME_BIN="$("$HF_BIN" browser path 2>/dev/null || true)"
if [ -n "$CHROME_BIN" ] && [ -x "$CHROME_BIN" ]; then
  if ! "$CHROME_BIN" --version >/dev/null 2>&1; then
    echo "STOP: chrome-headless-shell ada tapi tidak bisa jalan: $CHROME_BIN" >&2
    echo "Jalankan: ../scripts/apply-vm-tuning.sh lalu coba lagi." >&2
    exit 70
  fi
else
  echo "WARN: chrome-headless-shell belum ter-cache; render akan mengunduhnya (browser ensure)." >&2
fi

# ---------- preflight: FFmpeg + FFprobe (Fase 1) ----------
for tool in ffmpeg ffprobe; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "STOP: $tool tidak ditemukan di PATH." >&2; exit 70
  fi
  if ! "$tool" -version >/dev/null 2>&1; then
    echo "STOP: $tool ada tapi tidak bisa jalan." >&2; exit 70
  fi
done

# ---------- preflight: disk (Fase 1) ----------
# Render butuh ruang untuk frames-cache + output; tolak bila free < 2 GB.
free_kb() { df -k --output=avail "$1" 2>/dev/null | tail -1 | tr -d ' '; }
WORK_FREE_KB="$(free_kb "$WORK_DIR")"
if [ "${WORK_FREE_KB:-0}" -lt 2097152 ]; then
  echo "STOP: disk bebas di $WORK_DIR hanya $((WORK_FREE_KB/1024)) MB (< 2 GB)." >&2; exit 70
fi
if [ -n "$OUTPUT_PATH" ]; then
  OUT_DIR="$(dirname "$OUTPUT_PATH")"
  [ -d "$OUT_DIR" ] || mkdir -p "$OUT_DIR"
  OUT_FREE_KB="$(free_kb "$OUT_DIR")"
  if [ "${OUT_FREE_KB:-0}" -lt 2097152 ]; then
    echo "STOP: disk bebas di $OUT_DIR hanya $((OUT_FREE_KB/1024)) MB (< 2 GB)." >&2; exit 70
  fi
fi

# ---------- penjaga RAM (tetap dari §10) ----------
AVAIL_MB=$(awk '/MemAvailable/ {print int($2/1024)}' /proc/meminfo)
if [ "$AVAIL_MB" -lt 800 ]; then
  echo "STOP: RAM available hanya ${AVAIL_MB} MB (< 800). Tutup proses lain dulu (ps aux --sort=-%mem)." >&2
  exit 70
elif [ "$AVAIL_MB" -lt 1500 ]; then
  echo "WARN: RAM available ${AVAIL_MB} MB — render tetap jalan, tapi JANGAN jalankan pekerjaan berat lain bersamaan." >&2
fi

# ---------- versi + hash aset (untuk report) ----------
CLI_VERSION="$("$HF_BIN" --version 2>/dev/null | head -1 || echo unknown)"
CHROME_VERSION="$([ -n "${CHROME_BIN:-}" ] && "$CHROME_BIN" --version 2>/dev/null || echo unknown)"
FFMPEG_VERSION="$(ffmpeg -version 2>/dev/null | head -1 || echo unknown)"
FFPROBE_VERSION="$(ffprobe -version 2>/dev/null | head -1 || echo unknown)"
asset_hash() { [ -f "$1" ] && md5sum "$1" | awk '{print $1}' || echo "missing"; }
ASSETS_JSON=$(cat <<EOF
{"index.html":"$(asset_hash index.html)","words.js":"$(asset_hash words.js)","master.webm":"$(asset_hash master.webm)","outro_1080p60.mp4":"$(asset_hash outro_1080p60.mp4)","gsap.min.js":"$(asset_hash gsap.min.js)","Kanit-Black.ttf":"$(asset_hash Kanit-Black.ttf)","watermark_kacaunk.png":"$(asset_hash watermark_kacaunk.png)","watermark_resmi.png":"$(asset_hash watermark_resmi.png)","grain.png":"$(asset_hash grain.png)","package.json":"$(asset_hash package.json)","render.sh":"$(asset_hash render.sh)"}
EOF
)

log "run_id=$RUN_ID profile=${PROFILE:-final} quality=$QUALITY fps=$FPS workers=1"
log "cli=$CLI_VERSION chrome=$CHROME_VERSION"
log "ffmpeg=$FFMPEG_VERSION"
log "PRODUCER_LOW_MEMORY_MODE=${PRODUCER_LOW_MEMORY_MODE:-unset} PRODUCER_FORCE_SCREENSHOT=${PRODUCER_FORCE_SCREENSHOT:-unset} PRODUCER_EXPERIMENTAL_FAST_CAPTURE=${PRODUCER_EXPERIMENTAL_FAST_CAPTURE:-unset}"
log "work_dir=$WORK_DIR run_dir=$RUN_DIR output=${OUTPUT_PATH:-<default>}"

# Matikan preview Studio yang tertinggal sebelum render (hemat RAM/CPU).
"$HF_BIN" preview --stop >/dev/null 2>&1 || true

# --no-wait: gagal cepat bila ada render lain (lock 1-per-akun);
# HF_WAIT=1 untuk kembali antre.
# (--strict SENGAJA tidak dipakai: komposisi Nyolong yang sedang dibangun
# punya 18 lint error video_nested_in_timed_element — satu pola struktur
# yang sama di semua scene — dan --strict akan memblokir rendernya.
# Lint tetap dijaga lewat `npm run check` setelah ubah komposisi.)
WAIT_FLAG="--no-wait"
[ "${HF_WAIT:-0}" = "1" ] && WAIT_FLAG="--wait"
set +e
"$HF_BIN" render \
  --fps "$FPS" \
  --quality "$QUALITY" \
  --workers 1 \
  $WAIT_FLAG \
  --frames-cache-dir "$WORK_DIR/hf-cache" \
  "${EXTRA_RANGE[@]}" \
  "$@" > "$RUN_DIR/render-stdout.log" 2>&1 &
RENDER_PID=$!
sample_rss "$RENDER_PID" "$RSS_PEAK_FILE" &
SAMPLER_PID=$!
wait "$RENDER_PID"
RENDER_CODE=$?
kill "$SAMPLER_PID" 2>/dev/null || true
SAMPLER_PID=""
set -e
cat "$RUN_DIR/render-stdout.log" | tee -a "$LOG_FILE"
if [ "$RENDER_CODE" -ne 0 ]; then
  log "STOP: render gagal (exit=$RENDER_CODE). Lihat $RUN_DIR/render-stdout.log"
  exit "$RENDER_CODE"
fi
log "render selesai (exit=0, wall=$(( $(date +%s) - START_EPOCH )) dtk)"
