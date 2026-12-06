#!/usr/bin/env bash
# Regenerate schemas/*.schema.json dari tipe Rust (schemars, roadmap §6).
#
#   bash scripts/gen-schemas.sh
#
# Menjalankan test `gen_schemas` di tiga crate (spec, gates, thumbnail);
# tiap test menulis 1-2 file schema ke schemas/ dari SATU sumber kebenaran
# (struct Rust). Tidak butuh ffmpeg/libx264 — ketiga crate itu tidak
# bergantung pada fframes — jadi ensure-libx264.sh TIDAK diperlukan di sini.
# Setelah jalan, cek `git diff schemas/` (harus kosong bila struct tak berubah).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --release -p clipvid-spec -p clipvid-gates -p clipvid-thumbnail \
    --test gen_schemas
echo "[gen-schemas] OK — schemas/:"
ls -la schemas/*.schema.json
