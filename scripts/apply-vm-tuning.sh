#!/usr/bin/env bash
# apply-vm-tuning.sh — Terapkan ulang tuning VM untuk HyperFrames setelah VM diganti.
# Dijalankan SEKALI per VM baru (atau kapan pun render gagal karena izin cache).
# Semua perubahan di sini bersifat runtime-only: /etc, /usr, /proc/sys, dan /root
# HILANG saat VM diganti — karena itu skrip ini disimpan di workspace (durable).
#
# Yang DITERAPKAN (terukur 3 Des 2026):
#   1. chmod go-w $HOME — /home/hatch dibuat 2770 (group-writable) oleh runtime;
#      CLI HyperFrames MENOLAK cache di bawah direktori group-writable ("Browser not
#      available"). Tanpa ini SEMUA render gagal. Pernah kembali 2770 sendiri
#      (mtime 13:24), jadi render.sh juga menjalankan chmod ini tiap render.
#   2. chmod -R go-w ~/.cache/hyperframes — CLI membuat sendiri subdir 770 di sini.
#   3. browser ensure — unduh ulang chrome-headless-shell bila belum ada.
#
# Yang TIDAK BISA di VM ini (sudah dites, jangan buang waktu mencoba lagi):
#   - zram: modul kernel tidak ada (modprobe: FATAL: Module zram not found).
#   - sysctl (vm.swappiness dkk.): /proc/sys read-only ("Read-only file system").
#     swappiness TERKUNCI di 1; swapfile 8 GB tidak ada gunanya tanpa itu.
#   - earlyoom: tidak dipasang — tidak pernah ada OOM (oomKills: 0 di semua run);
#     penjaga RAM pra-render di render.sh sudah mencakup mode gagalnya.
#   - swap 1 GB SUDAH ADA (/dev/loop0, 193 MB terpakai) — audit yang mengira 0 salah.
#   - /dev/shm 794 MB (< 1 GB ideal) tidak pernah menyebabkan crash.
set -euo pipefail

chmod go-w "$HOME" 2>/dev/null || true
if [ -d "$HOME/.cache/hyperframes" ]; then
  chmod -R go-w "$HOME/.cache/hyperframes" 2>/dev/null || true
fi

cd "$(dirname "$0")/../hf"
npx --yes hyperframes@0.10.10 browser ensure

echo "OK: home $(stat -c %a "$HOME"), browser ensure lolos, swappiness tetap $(cat /proc/sys/vm/swappiness) (terkunci, tidak bisa diubah)."
