#!/usr/bin/env bash
# Wrapper clip — memaksa loader memakai libx264.so.163 dari /home (persisten).
# Perlu karena /usr ikut terhapus tiap VM reset dan noble hanya punya ABI .164.
export LD_LIBRARY_PATH="$HOME/.local/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
BIN="${CLIP_BIN:-}"
if [ -z "$BIN" ]; then
  for cand in \
    "$HOME/workspace/motion-klip/super-engine-rust/target/release/clip" \
    "$HOME/workspace/motion-klip/super-engine-rust/fase0-trial/target/release/clip" \
    "$HOME/workspace/motion-klip/clipvid-git/target/release/clip"; do
    [ -x "$cand" ] && BIN="$cand" && break
  done
fi
[ -n "$BIN" ] || { echo "clip: binary tidak ditemukan, set CLIP_BIN" >&2; exit 127; }
exec "$BIN" "$@"
