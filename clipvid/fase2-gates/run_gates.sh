#!/bin/bash
# ClipVid gates — wrapper satu perintah.
#   bash run_gates.sh --spec specs/nyolong_f1.json [--out results/...]
# Cek dependensi (ffmpeg, python3 + numpy/scipy/PIL), lalu jalankan runner.
set -euo pipefail
cd "$(dirname "$0")"
for bin in ffmpeg ffprobe python3; do
  command -v "$bin" >/dev/null || { echo "ERROR: $bin tidak ada di PATH"; exit 2; }
done
python3 -c "import numpy, scipy, PIL" || { echo "ERROR: butuh numpy/scipy/Pillow (python3)"; exit 2; }
exec python3 run_gates.py "$@"
