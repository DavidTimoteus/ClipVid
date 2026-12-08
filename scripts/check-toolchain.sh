#!/usr/bin/env bash
# check-toolchain.sh — pemantau toolchain ClipVid.
# Memisahkan RUNTIME (clip bisa jalan) dari BUILD (bisa compile).
# Exit 0 = runtime dan build sehat. Exit 1 = runtime rusak (GAWAT).
# Exit 2 = runtime sehat, build toolchain hilang (bisa ditunda).
set -u
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin"

runtime_missing=()
build_missing=()

# --- RUNTIME: libx264 ABI 163 harus ada di salah satu lokasi, /home diutamakan
X264=""
for p in "$HOME/.local/lib/libx264.so.163" \
         /usr/lib/x86_64-linux-gnu/libx264.so.163 \
         /usr/local/lib/libx264.so.163; do
  [ -e "$p" ] && X264="$p" && break
done
[ -n "$X264" ] || runtime_missing+=("libx264.so.163")

REPO="$(cd "$(dirname "$0")/.." && pwd)"
# Binary produksi benar-benar bisa dieksekusi?
CLIP="${CLIP_BIN:-$REPO/target/release/clip}"
if [ -x "$CLIP" ]; then
  if ! LD_LIBRARY_PATH="$HOME/.local/lib:${LD_LIBRARY_PATH:-}" \
       "$CLIP" --help >/dev/null 2>&1; then
    runtime_missing+=("clip-tidak-bisa-jalan")
  fi
else
  # Tambahan di luar §5.1 dokumen: binary hilang = runtime rusak
  # (versi dokumen diam bila binary tidak ada).
  runtime_missing+=("clip-binary-hilang")
fi

# --- BUILD
for b in nasm yasm clang cargo rustc; do
  command -v "$b" >/dev/null 2>&1 || build_missing+=("$b")
done
command -v ffmpeg >/dev/null 2>&1 || build_missing+=("ffmpeg")

ts="$(date -Is)"
if [ ${#runtime_missing[@]} -gt 0 ]; then
  echo "$ts RUNTIME_BROKEN: ${runtime_missing[*]}" | tee -a "$HOME/toolchain-loss.log" >&2
  echo "Pulihkan: bash scripts/post-reset.sh (langkah runtime jalan < 1 mnt)" >&2
  exit 1
fi
if [ ${#build_missing[@]} -gt 0 ]; then
  echo "$ts BUILD_MISSING: ${build_missing[*]} (runtime OK, clip tetap jalan)" |
    tee -a "$HOME/toolchain-loss.log" >&2
  exit 2
fi
echo "Toolchain OK (runtime: $X264)"
