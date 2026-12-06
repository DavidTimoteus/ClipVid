# ClipVid build image — audit §3.2 langkah 4 (VERIFIKASI-AUDIT-V2.md)
#
# Build (dari root repo super-engine-rust, pakai podman — lihat docs/build.md
# kenapa bukan docker di VM ini):
#   podman build -t clipvid-build:1.100.1 \
#     --network=host \
#     --build-arg http_proxy="$https_proxy" \
#     --build-arg https_proxy="$https_proxy" \
#     -f docker/build.Dockerfile docker/
#
# Catatan proxy: nilai build-arg TIDAK dibake ke image (hanya dipakai di RUN
# apt/rustup, tidak masuk ENV/layer). Token proxy VM ini berumur pendek dan
# berganti tiap sesi exec — selalu oper token segar saat build.
#
# RUSTFLAGS="-L /usr/local/lib": usulan audit §3.2 langkah 4. Larangan
# RUSTFLAGS di repo berlaku untuk target dir LAMA (fingerprint rusak);
# image ini fresh tanpa fingerprint lama, jadi usulan ini diuji di sini
# lewat cold build, bukan diterima mentah-mentah (REV2 §1 baris 12).
# Hasil uji cold build: lihat docs/build.md.
FROM ubuntu:24.04

ARG http_proxy=""
ARG https_proxy=""
ARG HTTP_PROXY=""
ARG HTTPS_PROXY=""

# Satu RUN besar (sengaja): storage driver vfs di VM ini menyalin SELURUH
# isi layer di tiap layer baru, jadi tiap RUN tambahan = ~GB duplikat.
# Semua provisioning (apt + .deb + rustup) dalam satu layer.
COPY libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb /tmp/libx264-163.deb
# CA egress proxy VM (MITM "Hatch Sandbox Egress CA") — tanpa ini curl/rustup/
# cargo/git di dalam image gagal TLS (curl error 60, self-signed certificate).
# HANYA sertifikat CA-nya (1 cert, diekstrak dari
# /run/hatch/egress-tls/ca-bundle.pem) — JANGAN salin bundle lengkap ke sini:
# update-ca-certificates hanya membaca sertifikat PERTAMA dari tiap file .crt,
# dan CA ini urutan ke-121 dari 121 di bundle (kesalahan build pertama:
# bundle lengkap ikut di-COPY tapi CA tidak masuk store, git/cargo gagal TLS).
# BUKAN rahasia (sertifikat publik CA), tapi hanya berlaku di VM ini —
# rebuild image bila CA berganti.
COPY hatch-egress-ca.pem /tmp/hatch-egress-ca.pem

RUN export http_proxy="${http_proxy:-$HTTP_PROXY}" \
      https_proxy="${https_proxy:-$HTTPS_PROXY}" \
      HTTP_PROXY="${HTTP_PROXY:-$http_proxy}" \
      HTTPS_PROXY="${HTTPS_PROXY:-$https_proxy}" \
    && apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
         curl ca-certificates \
         build-essential pkg-config \
         nasm yasm clang libclang-dev \
         ffmpeg python3 git \
    && cp /tmp/hatch-egress-ca.pem /usr/local/share/ca-certificates/hatch-egress-ca.crt \
    && update-ca-certificates \
    && rm /tmp/hatch-egress-ca.pem \
    && dpkg -i /tmp/libx264-163.deb \
    && ln -sf /usr/lib/x86_64-linux-gnu/libx264.so.163 /usr/local/lib/libx264.so \
    && ldconfig \
    && rm /tmp/libx264-163.deb \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
         | sh -s -- -y --default-toolchain none --profile minimal \
    && /root/.cargo/bin/rustup toolchain install 1.100.1 \
         --component clippy,rustfmt \
    && /root/.cargo/bin/rustup default 1.100.1 \
    && rm -rf /var/lib/apt/lists/* /root/.rustup/downloads/* \
    && ldconfig -p | grep libx264 \
    && nasm -v && yasm --version | head -1 && clang --version | head -1 \
    && /root/.cargo/bin/cargo --version && /root/.cargo/bin/rustc --version

ENV PATH="/root/.cargo/bin:${PATH}"
# CA bundle sistem kini memuat CA egress (lihat COPY di atas) — tegaskan
# untuk tool yang membaca env (cargo/rustup/curl/requests).
ENV SSL_CERT_FILE="/etc/ssl/certs/ca-certificates.crt"
ENV CURL_CA_BUNDLE="/etc/ssl/certs/ca-certificates.crt"
ENV REQUESTS_CA_BUNDLE="/etc/ssl/certs/ca-certificates.crt"
# Bukti RUSTFLAGS (bukan asumsi): lihat docs/build.md § Cold build.
ENV RUSTFLAGS="-L /usr/local/lib"
ENV CARGO_BUILD_JOBS=2

WORKDIR /src
