#!/usr/bin/env bash
# check-toolchain.sh — pemantau toolchain build ClipVid (§3.1 roadmap terpadu).
# Keluar 0 bila semua alat ada; keluar 1 + catat ke ~/toolchain-loss.log bila ada yang hilang.
# Dijalankan pada setiap build dan lewat cron tiap jam.
#
# Catatan VM ini: cargo/rustc tinggal di ~/.cargo/bin (BUKAN PATH default),
# jadi PATH diperluas dulu — `command -v cargo` polos akan GAGAL di cron.
set -u

export PATH="$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin"

missing=()

for binary in nasm yasm clang cargo rustc ffmpeg; do
  command -v "$binary" >/dev/null 2>&1 || missing+=("$binary")
done

if [ ! -e /usr/lib/x86_64-linux-gnu/libx264.so.163 ] &&
   [ ! -e /usr/local/lib/libx264.so.163 ]; then
  missing+=("libx264.so.163")
fi

if [ ${#missing[@]} -gt 0 ]; then
  echo "$(date -Is) TOOLCHAIN_MISSING: ${missing[*]}" |
    tee -a "$HOME/toolchain-loss.log" >&2
  exit 1
fi

echo "Toolchain OK"
