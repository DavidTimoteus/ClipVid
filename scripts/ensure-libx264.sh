#!/bin/bash
# ClipVid runbook — pulihkan symlink libx264 bila build gagal
#   rust-lld: error: unable to find library -lx264
# Akar: tidak ada libx264.so dev symlink (hanya runtime berversi
# /lib/x86_64-linux-gnu/libx264.so.163); symlink lama hidup di dalam
# target/.../dist/lib dan HILANG bila `cargo clean`.
# CATATAN 5 Des 2026 (Fase 5e): prebuilt libavcodec.a (binaries-9.0.0)
# mereferensikan x264_encoder_open_163 — HARUS .163, BUKAN .164 (noble
# hanya menyediakan 164; libx264-163 dipasang dari .deb mantic
# libx264-163_0.163.3060+git5db6aa6-2build1). Bila symlink menunjuk .164,
# link gagal "undefined symbol: x264_encoder_open_163".
# Skrip ini idempotent — jalankan sebelum `cargo build` bila ragu.
# (JANGAN pakai .cargo/config.toml rustflags -L: perubahan rustflags
#  menginvalidasi fingerprint SEMUA crate -> rebuild ffmpeg 9.0 dari
#  source + configure gagal bila symlink sedang hilang. Terbukti
#  Fase 2, 4 Des ~19:50 WIB.)
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO/target}"
# 7 Des 2026 (FIX_TOOLCHAIN §5.4): fase0-trial BUKAN lagi target build —
# binary produksi di $TARGET_DIR; target trial lama dihapus dari skrip ini.
# Sumber libx264: /usr dulu, lalu /usr/local, lalu ~/.local/lib (persisten).
SRC=""
for cand in /usr/lib/x86_64-linux-gnu/libx264.so.163 \
            /usr/local/lib/libx264.so.163 \
            "$HOME/.local/lib/libx264.so.163"; do
  [ -e "$cand" ] && SRC="$cand" && break
done
[ -n "$SRC" ] || { echo "ERROR: libx264.so.163 tidak ada di mana pun"; exit 2; }
for d in "$TARGET_DIR"/release/build/ffmpeg-sys-fframes/*/out/dist/lib; do
  [ -d "$d" ] || continue
  if [ -e "$d/libx264.so" ]; then
    echo "OK: $d/libx264.so sudah ada"
  else
    ln -sf "$SRC" "$d/libx264.so"
    echo "DIPULIHKAN: $d/libx264.so -> $SRC"
  fi
done
# Cadangan di luar target/ (home persisten): berguna bila seseorang
# menjalankan build darurat dengan RUSTFLAGS="-L $HOME/.local/lib".
mkdir -p "$HOME/.local/lib"
ln -sf "$SRC" "$HOME/.local/lib/libx264.so"
echo "OK: ~/.local/lib/libx264.so"
