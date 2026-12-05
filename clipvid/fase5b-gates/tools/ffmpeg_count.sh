#!/bin/bash
# Shim ffmpeg untuk MENGHITUNG invokasi (Fase 5b).
# Pakai: PATH="<dir-shim>:$PATH" clip gates ...
# Setiap pemanggilan ffmpeg dicatat (1 baris per invokasi) ke
# $FFMPEG_COUNT_LOG (default: ./ffmpeg_invocations.log), lalu
# diteruskan ke ffmpeg asli. Jangan dipakai di luar pengukuran.
LOG="${FFMPEG_COUNT_LOG:-./ffmpeg_invocations.log}"
echo "ffmpeg $*" >> "$LOG"
exec /usr/bin/ffmpeg "$@"
