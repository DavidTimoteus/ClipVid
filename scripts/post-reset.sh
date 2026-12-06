#!/bin/bash
# post-reset.sh — pulihkan toolchain ClipVid pasca VM reset (satu perintah).
#
# Penyebab toolchain hilang: VM di-provision ulang dari base image
# (root ephemeral, /home persisten) — lihat docs/build.md §0.
# Jalankan setelah reset (atau kapan saja — IDEMPOTEN, aman diulang):
#   bash scripts/post-reset.sh
#
# Langkah:
#   1. apt-get update + install nasm yasm clang libclang-dev (+ cron)
#      — retry bila dpkg lock direbut proses lain (tiap 15 dtk, maks 20x).
#   2. dpkg -i libx264-163 .deb dari /home (repo: docker/, cadangan:
#      ~/workspace/tools/).
#   3. locale-gen en_US.UTF-8.
#   4. Tulis ulang /etc/containers/storage.conf + containers.conf
#      (Podman: driver vfs, graphroot di /home, cgroupfs).
#   5. Pasang /usr/local/bin/crun-wrap dari scripts/crun-wrap (repo).
#   6. Pasang ulang crontab `clipvid-toolchain-watch` (cek tiap jam).
#   7. Verifikasi: scripts/check-toolchain.sh (exit 0 = pulih).
#
# Semua input dari /home — tidak ada unduhan selain apt. Target pemulihan:
# build kembali <20 menit setelah reset (diukur saat reset berikutnya).
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
log() { echo "[$(date -Is)] $*"; }
log "post-reset mulai (repo: $REPO)"

# 1. apt — update + install dengan retry dpkg lock.
sudo apt-get update
log "apt-get update selesai (exit $?)"
apt_install_with_retry() {
  local attempt=1
  while [ "$attempt" -le 20 ]; do
    if sudo DEBIAN_FRONTEND=noninteractive apt-get install -y "$@"; then
      log "apt install selesai (percobaan $attempt): $*"
      return 0
    fi
    log "apt install gagal / lock direbut (percobaan $attempt) — retry 15 dtk"
    sleep 15
    attempt=$((attempt + 1))
  done
  log "apt install GAGAL setelah 20 percobaan: $*"
  return 1
}
apt_install_with_retry nasm yasm clang libclang-dev cron

# 2. libx264 ABI 163 (.deb dari /home — repo dulu, lalu cadangan tools/).
DEB=""
for cand in "$REPO/docker/libx264-163_"*.deb "$HOME/workspace/tools/libx264-163_"*.deb; do
  [ -e "$cand" ] && DEB="$cand" && break
done
if [ -n "$DEB" ]; then
  sudo dpkg -i "$DEB"
  log "dpkg -i libx264 selesai (exit $?): $DEB"
else
  log "PERINGATAN: .deb libx264-163 tidak ditemukan di /home — lewati"
fi
sudo ldconfig

# 3. Locale (base image hanya punya C.utf8; test ort butuh en_US.UTF-8).
sudo locale-gen en_US.UTF-8 || true
if locale -a 2>/dev/null | grep -qi "en_US"; then
  log "locale en_US.UTF-8 OK"
else
  log "PERINGATAN: locale en_US.UTF-8 tidak muncul"
fi

# 4. Konfigurasi Podman (ter-wipe tiap reset — tulis ulang dari /home).
sudo mkdir -p /etc/containers
printf '[storage]\ndriver = "vfs"\nrunroot = "/run/containers/storage"\ngraphroot = "/home/hatch/.containers/storage"\n' \
  | sudo tee /etc/containers/storage.conf >/dev/null
printf '[engine]\ncgroup_manager = "cgroupfs"\n' \
  | sudo tee /etc/containers/containers.conf >/dev/null
mkdir -p /home/hatch/.containers/storage
log "/etc/containers/* ditulis ulang"

# 5. crun-wrap (dari repo — skrip asli hilang saat reset, kini tersimpan di repo).
sudo cp "$REPO/scripts/crun-wrap" /usr/local/bin/crun-wrap
sudo chmod +x /usr/local/bin/crun-wrap
log "crun-wrap terpasang: $(/usr/local/bin/crun-wrap --version 2>&1 | head -1 || echo 'terpasang (cek versi gagal — normal bila crun tidak merespons)')"

# 6. Crontab pengawas toolchain (cron tidak terpasang di base image —
#    sudah di-install di langkah 1; crontab lama ikut ter-wipe reset).
if command -v crontab >/dev/null 2>&1; then
  CRON_LINE="0 * * * * bash $REPO/scripts/check-toolchain.sh >> $HOME/toolchain-watch.log 2>&1"
  if crontab -l 2>/dev/null | grep -qF "check-toolchain.sh"; then
    log "crontab clipvid-toolchain-watch sudah ada — tidak diubah"
  else
    (crontab -l 2>/dev/null; echo "$CRON_LINE") | crontab -
    log "crontab clipvid-toolchain-watch terpasang (tiap jam)"
  fi
else
  log "PERINGATAN: perintah crontab tidak ada walau paket cron terpasang — lewati"
fi

# 7. Verifikasi akhir.
bash "$REPO/scripts/check-toolchain.sh"
rc=$?
log "check-toolchain exit=$rc"
if [ "$rc" -eq 0 ]; then
  log "post-reset SELESAI: toolchain pulih"
else
  log "post-reset BELUM pulih (check-toolchain exit $rc) — cek log di atas"
fi
exit "$rc"
