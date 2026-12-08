# Portable reproducible build image for ClipVid (no VM-specific proxy CA or
# local .deb required).
#
# Ubuntu 22.04 (jammy) ships libx264-163 (ABI 163) natively via apt, matching
# prebuilt ffmpeg-sys-fframes (binaries-9.0.0) without manual .deb injection.
#
# Build from repo root:
#   docker build -f docker/portable.Dockerfile -t clipvid:0.6.0 .
FROM ubuntu:22.04

RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
         curl ca-certificates \
         build-essential pkg-config \
         nasm yasm clang libclang-dev \
         libx264-dev ffmpeg python3 git \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
         | sh -s -- -y --default-toolchain none --profile minimal \
    && /root/.cargo/bin/rustup toolchain install 1.100.1 \
         --component clippy,rustfmt \
    && /root/.cargo/bin/rustup default 1.100.1 \
    && rm -rf /var/lib/apt/lists/* /root/.rustup/downloads/*

ENV PATH="/root/.cargo/bin:${PATH}"

WORKDIR /src
COPY . .

RUN cargo build --release -p clipvid-cli \
    && ./target/release/clip --help >/dev/null

ENTRYPOINT ["/src/target/release/clip"]
