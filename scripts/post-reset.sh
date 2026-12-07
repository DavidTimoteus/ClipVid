#!/bin/bash
# post-reset.sh — pulihkan toolchain ClipVid pasca VM reset (satu perintah).
#
# Penyebab toolchain hilang: VM di-provision ulang dari base image
# (root ephemeral, /home persisten) — lihat docs/build.md §0.
# Jalankan setelah reset (atau kapan saja — IDEMPOTEN, aman diulang):
#   bash scripts/post-reset.sh
#
# Urutan (FIX_TOOLCHAIN §5.2, 7 Des 2026): runtime dulu, build belakangan.
#   0. FASE 1 runtime (<1 menit, tanpa apt/jaringan/sudo): pulihkan
#      libx264.so.163 ke ~/.local/lib + pasang wrapper ~/.local/bin/clip.
#      Binary clip bisa jalan lagi sebelum apt mulai.
#   1. FASE 2 cache .deb offline (bila ada): dpkg -i apt-cache/*.deb.
#   2. Cadangan apt: update + install nasm yasm clang libclang-dev (+ cron)
#      — dilewati bila check-toolchain.sh sudah 0. Retry bila dpkg lock
#      direbut proses lain (tiap 15 dtk, maks 20x).
#   3. dpkg -i libx264-163 .deb dari /home ke /usr (supaya tool lain yang
#      mencari di path sistem tetap terlayani; BUKAN lagi syarat clip jalan).
#   4. locale-gen en_US.UTF-8.
#   5. Tulis ulang /etc/containers/storage.conf + containers.conf
#      (Podman: driver vfs, graphroot di /home, cgroupfs).
#   6. Pasang /usr/local/bin/crun-wrap dari scripts/crun-wrap (repo).
#   7. Pasang ulang crontab `clipvid-toolchain-watch` (cek tiap jam).
#   8. Verifikasi: scripts/check-toolchain.sh (exit 0 = pulih penuh,
#      exit 2 = runtime OK, build belum).
#
# Semua input dari /home — tidak ada unduhan selain apt. Target: runtime
# (clip jalan) <1 menit setelah reset; build kembali <20 menit.
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
log() { echo "[$(date -Is)] $*"; }
log "post-reset mulai (repo: $REPO)"

# ===== FASE 1: RUNTIME (tanpa apt, tanpa jaringan, tanpa sudo) =====
# Tujuan: binary clip bisa jalan dalam hitungan detik setelah reset.
log "FASE 1 runtime mulai"
mkdir -p "$HOME/.local/lib" "$HOME/.local/bin"

if [ ! -e "$HOME/.local/lib/libx264.so.163" ]; then
  DEB=""
  for cand in "$REPO/docker/libx264-163_"*.deb \
              "$HOME/workspace/tools/runtime-libs/libx264-163_"*.deb \
              "$HOME/workspace/tools/libx264-163_"*.deb; do
    [ -e "$cand" ] && DEB="$cand" && break
  done
  if [ -n "$DEB" ]; then
    tmpx="$(mktemp -d)"
    dpkg-deb -x "$DEB" "$tmpx" &&
      cp -a "$tmpx/usr/lib/x86_64-linux-gnu/libx264.so.163" "$HOME/.local/lib/" &&
      log "libx264.so.163 dipulihkan ke ~/.local/lib dari $DEB"
    rm -rf "$tmpx"
  elif [ -e "$HOME/workspace/tools/runtime-libs/libx264.so.163" ]; then
    cp -a "$HOME/workspace/tools/runtime-libs/libx264.so.163" "$HOME/.local/lib/"
    log "libx264.so.163 dipulihkan dari cadangan runtime-libs"
  else
    log "GAWAT: sumber libx264.so.163 tidak ditemukan di /home — lihat FIX_TOOLCHAIN §2b"
  fi
fi
ln -sf "$HOME/.local/lib/libx264.so.163" "$HOME/.local/lib/libx264.so"

# Wrapper clip (ikut hilang bila pernah ditaruh di /usr/local/bin)
if [ ! -x "$HOME/.local/bin/clip" ]; then
  cp "$REPO/scripts/clip-wrapper.sh" "$HOME/.local/bin/clip"
  chmod +x "$HOME/.local/bin/clip"
  log "wrapper clip terpasang di ~/.local/bin/clip"
fi
log "FASE 1 selesai — clip seharusnya sudah bisa jalan"

# ===== FASE 2: BUILD (apt, lambat) =====
# Coba cache .deb offline dulu; apt-get update hanya bila cache tidak ada.
if ls "$HOME/workspace/tools/apt-cache/"*.deb >/dev/null 2>&1; then
  sudo dpkg -i "$HOME/workspace/tools/apt-cache/"*.deb || true
  sudo dpkg --configure -a || true
  sudo ldconfig
  log "build toolchain dipulihkan dari cache .deb lokal (tanpa jaringan)"
fi

# Cadangan apt — lewati bila check-toolchain.sh sudah 0 (Fase 1+2 cukup).
if ! bash "$REPO/scripts/check-toolchain.sh" >/dev/null 2>&1; then
# 2. apt — update + install dengan retry dpkg lock.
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

# 3. libx264 ABI 163 (.deb dari /home — repo dulu, lalu cadangan tools/).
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
else
  log "check-toolchain.sh sudah 0 — lewati apt + dpkg libx264 (Fase 1+2 cukup)"
fi

# 4. Locale (base image hanya punya C.utf8; test ort butuh en_US.UTF-8).
sudo locale-gen en_US.UTF-8 || true
if locale -a 2>/dev/null | grep -qi "en_US"; then
  log "locale en_US.UTF-8 OK"
else
  log "PERINGATAN: locale en_US.UTF-8 tidak muncul"
fi

# 5. Konfigurasi Podman (ter-wipe tiap reset — tulis ulang dari /home).
sudo mkdir -p /etc/containers
printf '[storage]\ndriver = "vfs"\nrunroot = "/run/containers/storage"\ngraphroot = "/home/hatch/.containers/storage"\n' \
  | sudo tee /etc/containers/storage.conf >/dev/null
printf '[engine]\ncgroup_manager = "cgroupfs"\n' \
  | sudo tee /etc/containers/containers.conf >/dev/null
mkdir -p /home/hatch/.containers/storage
log "/etc/containers/* ditulis ulang"

# 6. crun-wrap (dari repo — skrip asli hilang saat reset, kini tersimpan di repo).
sudo cp "$REPO/scripts/crun-wrap" /usr/local/bin/crun-wrap
sudo chmod +x /usr/local/bin/crun-wrap
log "crun-wrap terpasang: $(/usr/local/bin/crun-wrap --version 2>&1 | head -1 || echo 'terpasang (cek versi gagal — normal bila crun tidak merespons)')"

# 7. Crontab pengawas toolchain (cron tidak terpasang di base image —
#    sudah di-install di langkah 2; crontab lama ikut ter-wipe reset).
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

# 8. Verifikasi akhir.
bash "$REPO/scripts/check-toolchain.sh"
rc=$?
log "check-toolchain exit=$rc"
if [ "$rc" -eq 0 ]; then
  log "post-reset SELESAI: toolchain pulih penuh"
elif [ "$rc" -eq 2 ]; then
  log "post-reset SEBAGIAN: runtime OK (clip jalan), build toolchain belum — apt bila perlu"
else
  log "post-reset BELUM pulih (check-toolchain exit $rc) — cek log di atas"
fi
exit "$rc"
