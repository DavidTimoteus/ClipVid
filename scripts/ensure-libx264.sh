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
TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/workspace/motion-klip/super-engine-rust/target}"
# Target dir lama (fase0-trial) tetap dicakup — binary produksi lama di sana.
EXTRA_TARGET_DIR="$HOME/workspace/motion-klip/super-engine-rust/fase0-trial/target"
SRC=/usr/lib/x86_64-linux-gnu/libx264.so.163
[ -e "$SRC" ] || { echo "ERROR: $SRC tidak ada"; exit 2; }
for TARGET in "$TARGET_DIR" "$EXTRA_TARGET_DIR"; do
for d in "$TARGET"/release/build/ffmpeg-sys-fframes/*/out/dist/lib; do
  [ -d "$d" ] || continue
  if [ -e "$d/libx264.so" ]; then
    echo "OK: $d/libx264.so sudah ada"
  else
    ln -sf "$SRC" "$d/libx264.so"
    echo "DIPULIHKAN: $d/libx264.so -> $SRC"
  fi
done
done
# Cadangan di luar target/ (home persisten): berguna bila seseorang
# menjalankan build darurat dengan RUSTFLAGS="-L $HOME/.local/lib".
mkdir -p "$HOME/.local/lib"
ln -sf "$SRC" "$HOME/.local/lib/libx264.so"
echo "OK: ~/.local/lib/libx264.so"
