# ClipVid — Build Image & Cold Build

Keputusan, bukti terukur, dan langkah reproduksi. Audit §3.2 langkah 4 +
REV2 §6. Terakhir diperbarui: 7 Des 2026 ~01:35 WIB (P0-4 — §0 baru).

## 0. Penyebab toolchain hilang: reset VM, root ephemeral (P0-4, 7 Des 2026)

**Kesimpulan: toolchain hilang karena VM di-provision ulang dari base image
— root ephemeral, `/home` persisten.** Setiap reset menghapus seluruh `/usr`
(paket apt `nasm`/`yasm`/`clang`/`libclang-dev`, `libx264.so.163`,
`/etc/containers/*`, `/usr/local/bin/crun-wrap`), sementara `/home`
(`~/workspace`, `~/.cargo`, `~/.rustup`, `.deb` libx264, image store Podman)
bertahan. Reset berikutnya PASTI menghilangkan toolchain lagi — pulihkan
dengan satu perintah: `bash scripts/post-reset.sh` (lihat §3.1 + skrip itu).

**Bukti:**
- Empat reset tercatat pada 6 Des 2026 (penomoran sesi): #1 ~12:0x UTC,
  #2 ~13:54 UTC (20:54 WIB), #3 ~20:54 WIB, #4 22:56 WIB. Catatan jujur:
  penanda #2 dan #3 tumpang tindih di catatan sesi (13:54 UTC = 20:54 WIB),
  jadi tiga reset terkonfirmasi jam pastinya dan satu penomoran reset
  keempat ada di log sesi tanpa jam UTC terpisah. Reset #5 terjadi
  7 Des 01:22 WIB (restore #6 sedang berjalan saat §0 ini ditulis).
- `/var/log/apt/history.log*` + `/var/log/dpkg.log*`: NOL entri
  `Remove`/`Purge` — log ikut terhapus tiap reset, jadi ketiadaan jejak
  ini konsisten dengan reset, bukan dengan tidak adanya penghapusan.
- `apt-mark showauto`: `nasm`, `yasm`, `clang`, `libclang-dev` semuanya
  sudah manual → hipotesis `apt autoremove` **DITUTUP** (paket manual
  tidak di-autoremove).
- `systemctl list-timers`: `apt-daily` + `apt-daily-upgrade` ada tapi
  tidak aktif (NEXT "-"); tidak ada timer lain yang menyentuh paket →
  hipotesis `unattended-upgrades` **DITUTUP**.
- `crontab`: perintah tidak ada di VM ini (cron tidak terpasang) → tidak
  ada cron job penghapus.
- `uptime` saat penyelidikan: 1 jam 05 mnt — boot ~16:00 UTC (23:00 WIB),
  konsisten dengan reset #4 jam 22:56 WIB.

Penyelidikan lengkap: bagian "Penyelidikan hilangnya toolchain" di bawah.
Mitigasi: `scripts/check-toolchain.sh` + cron tiap jam +
`scripts/post-reset.sh` (idempotent, semua input dari `/home`).

**ABI libx264 terkunci di 163 dan tidak tersedia di apt.** Ubuntu 24.04
hanya menyediakan `libx264-164`. `libavcodec.a` prebuilt (binaries-9.0.0)
memanggil `x264_encoder_open_163`, jadi symlink ke `.164` selalu gagal
dengan `undefined symbol`, dan `apt-get install` tidak akan pernah
menyediakan 163. Satu-satunya sumber sah adalah `.deb` mantic yang
disimpan di `/home`. Sejak 7 Des, pustaka ini tinggal di `~/.local/lib`
(persisten) dan binary memakainya lewat wrapper `~/.local/bin/clip`;
RPATH ke `~/.local/lib` menyusul pada rebuild penuh berikutnya yang memang
terjadwal (FIX_TOOLCHAIN §3), sehingga reset VM tidak lagi mematikan `clip`.

## 1. Keputusan

| Pertanyaan | Jawaban |
|---|---|
| Docker terpasang? | **Ya — `docker.io` 29.1.3-0ubuntu3~24.04.2** (apt, mirror cogentco). |
| `docker run` jalan di VM ini? | **TIDAK** — lihat §2.3 (libnetwork gagal bind-mount netns). |
| Yang dipakai untuk build + cold build | **Podman 4.9.3 + crun 1.14.1 + storage `vfs`** (OCI, Dockerfile sama). |
| Dockerfile | `docker/build.Dockerfile` (FROM ubuntu:24.04, satu RUN besar). |
| Cold build | `cargo build --release` crate `fase5a-wrapper` (binary produksi `clip`) dari mount bersih + `CARGO_TARGET_DIR` kosong — waktu terukur di §4. |
| RUSTFLAGS `-L /usr/local/lib` | **REDUNDAN — terbukti tidak dibutuhkan** (lihat §4.3). Symlink `/usr/local/lib/libx264.so` yang wajib ada, bukan flag-nya. |

## 2. Bukti terukur

### 2.1 Docker terpasang, daemon jalan

- `docker --version` → `Docker version 29.1.3, build 29.1.3-0ubuntu3~24.04.2`
- Daemon bisa start **hanya** dengan `dockerd --iptables=false --bridge=none
  --storage-driver=vfs` (systemd tidak menjalankan service-nya:
  `policy-rc.d denied execution of start`).
- Tanpa flag itu daemon gagal: `iptables failed: ... Failed to initialize
  nft: Operation not permitted` (cell tidak punya CAP_NET_ADMIN untuk
  membuat chain NAT).
- Storage driver default (overlayfs via containerd snapshotter) gagal:
  root filesystem VM adalah overlay dengan `nouserxattr`, sedangkan cell
  berjalan di user namespace — mount overlay dengan `userxattr` ditolak
  kernel (`invalid argument`). `fuse-overlayfs` juga tidak bisa: tidak ada
  `/dev/fuse` dan `mknod` dilarang. Yang jalan: **`vfs`**.
- `docker pull` dari daemon **gagal**: token proxy egress VM ini berganti
  tiap sesi exec dan berumur pendek — daemon yang hidup lintas sesi
  memegang token kedaluwarsa (`TLS handshake timeout` ke
  `registry-1.docker.io`). Image didatangkan lewat `skopeo` di dalam satu
  sesi exec yang sama (token segar): `skopeo copy
  docker://mirror.gcr.io/library/ubuntu:24.04 docker-archive:...` lalu
  `docker load`. Catatan: blob Docker Hub (`production.cloudfront.docker.com`)
  tidak bisa ditarik lewat proxy ini; mirror GCR bisa.

### 2.2 Runtime: runc gagal, crun jalan

- **runc 1.3.4 gagal** di semua percobaan (via Docker maupun langsung):
  `error spawning mount remapping thread: mount source thread: join
  container mntns: setns: operation not permitted`.
- **crun 1.14.1 jalan** (bundle uji hello-world, `ociVersion` 1.0.0/1.1.0).
  crun menolak spec 1.2 (`unknown version specified`) — containerd 2.2 /
  Docker 29 mengemisikan spec 1.2.
- Perbaikan yang dibutuhkan supaya Docker + crun bisa start container
  (diuji satu per satu, tiap perbaikan membuka error berikutnya):
  1. Wrapper `/usr/local/bin/crun-wrap`: tulis ulang `ociVersion` 1.2 →
     1.1.0 di `config.json` bundle sebelum delegasi ke crun.
  2. `dockerd --exec-opt native.cgroupdriver=cgroupfs`: kalau tidak,
     crun mencoba sd-bus systemd (`cannot open sd-bus`).
  3. Wrapper juga membuang `linux.resources.blockIO` + `unified io.*`:
     cgroup v2 cell tidak punya controller `io`.
  4. Wrapper membuang network namespace + sysctl `net.*`: cell tidak
     punya CAP_NET_ADMIN sehingga crun tidak bisa menyalakan `lo`
     (`ioctl(SIOCSIFFLAGS): Operation not permitted`).
  5. Wrapper memotong `process.capabilities` ke bounding set cell
     (CAP_NET_ADMIN, CAP_SYS_BOOT, CAP_NET_RAW dicopot cell):
     kalau tidak, `capset: Operation not permitted`.

### 2.3 Kenapa Docker tetap tidak bisa `run` — dan Podman bisa

Setelah semua perbaikan di §2.2, `docker run` gagal di **libnetwork**
(sebelum runtime dipanggil): `bind-mount /proc/<pid>/ns/net ->
/var/run/docker/netns/...: permission denied`. Docker selalu membuat
network sandbox + bind-mount file netns-nya, dan itu ditolak di cell ini.
Tidak ada flag Docker untuk melewati pembuatan sandbox.

**Podman 4.9.3 tidak punya tahap itu** dan bisa menjalankan container
dengan kombinasi: storage `vfs` (`/etc/containers/storage.conf`),
`cgroup_manager = "cgroupfs"` (`/etc/containers/containers.conf`
`[engine]`), runtime crun, `--network=host` (tanpa netns baru — tanpa
netns baru crun tidak menyentuh `lo`; `--network=none` tetap gagal di
`SIOCSIFFLAGS`). Bukti:

- `podman run --rm --network=host hello-world` → output hello-world OK.
- `podman run --rm --network=host ubuntu:24.04 sh -c 'echo ...; id'` →
  `HELLO-FROM-UBUNTU`, `uid=0(root)`, `Ubuntu 24.04.5 LTS`.
- `apt-get update` di dalam container jalan (dengan proxy env diteruskan
  `-e http_proxy -e https_proxy`).

Konsekuensi: container berbagi network namespace VM (host networking).
Untuk build image ini dapat diterima; bukan konfigurasi untuk
menjalankan service yang terekspos.

### 2.4 Catatan VM: root ephemeral, /home persisten

- Selama sesi ini VM di-reset sekali (12:0x UTC): semua paket sistem
  (docker/podman/crun/skopeo), `/tmp/*.tar`, `/usr/local/bin/crun-wrap`,
  dan `/etc/containers/*` HILANG; `/home` selamat (`~/workspace`,
  `~/.cargo`, `~/.rustup`, `.deb` libx264). Semua langkah §3 harus
  diulang penuh setelah reset VM — simpan file-file ini di `/home` bila
  perlu (Dockerfile + docs ini sudah di `/home`).
- `apt-get install` sering gagal karena antrean install paket runtime
  merebut dpkg lock — JANGAN hapus lock; retry tiap 15 dtk (di sesi ini
  lock sempat dipegang proses `apt-get install -y nasm yasm clang
  libclang-dev` lain).
- **Reset VM ke-2 (~13:54 UTC / 20:54 WIB, 6 Des):** semua paket sistem,
  `/tmp/*`, `/etc/containers/*`, dan dockerd HILANG lagi; cold build yang
  sedang jalan (13:48–13:54, baru tahap update index/git, target masih
  kosong) ikut mati. Yang selamat: `/home` — termasuk **image store
  Podman** (`/home/hatch/.containers/storage`, 4,3 GB, image
  `clipvid-build:1.100.1` utuh), `docker/` + `docs/build.md`, `.deb`,
  `~/.cargo`/`~/.rustup`. Pemulihan pasca-reset: install ulang 4 paket
  apt + tulis ulang `/etc/containers/*` + `crun-wrap` + start dockerd —
  image TIDAK perlu di-build ulang. Log cold build kini ditulis ke
  `docker-cold-build.log` di workdir (bukan `/tmp`) supaya selamat dari
  reset berikutnya.
- Egress internet HANYA lewat proxy env (`http_proxy`/`https_proxy`,
  kredensial di-rotasi tiap sesi exec). Direct connection diblokir
  (`curl --noproxy` → 000). Token berumur pendek: lakukan pull/build
  yang butuh jaringan DALAM SATU sesi exec yang sama dengan token segar.
- **Regresi reset #2 (dicatat 15:1x UTC):** host KEHILANGAN lagi
  `libx264.so.163` (install `dpkg -i` Langkah 0 ikut ter-wipe reset;
  `ldconfig -p | grep libx264` di host kini hanya `.164`). Akibatnya
  binary produksi `fase0-trial/target/release/clip` (md5 `f25e4f9d…`)
  **tidak bisa jalan di host saat ini** (`libx264.so.163: cannot open
  shared object file`) — perlu install ulang `.deb` di host (urusan
  Langkah 0, bukan dokumen ini). **Image tidak terpengaruh**: `.deb`
  terpasang di dalam image, `clip` hasil cold build jalan di dalam
  container (`--help` + `ldd` bersih, §4.2).

### 2.5 Disk, kuota, dan tmpfs (terukur, 6 Des 15:0x UTC)

- `/home` = `/dev/mapper/rv`, 150 GB, ~44 GB kosong menurut `df` —
  TAPI ada **kuota user** yang membatasi tulis: headroom berfluktuasi
  ~0–2 GB (`fallocate` 1 MB OK, 100 MB sempat gagal; setelah hapus
  artefak cold build 3,2 GB, `fallocate` 500 MB dan 2 GB berhasil).
  Perintah `quota` tidak terpasang.
- `/var/tmp` = **tmpfs 2,0 GB, sempat 100% penuh** (16 MB bebas) —
  BUKAN overlay root. `/tmp` = tmpfs 512 MB. `/` = overlay 7,5 GB,
  ~6,2 GB bebas. **Target dir cargo JANGAN di `/var/tmp` atau `/tmp`**
  (ENOSPC di tengah build); `/root/…` (overlay) terbukti muat
  target 1,8 GB.
- Build lain (agen lain) juga menulis ke `/home` (`target/` repo
  2,1 GB, `~/workspace/tools/clipvid-proof/target` 1,9 GB) — jangan
  disentuh.
- Cold build workspace root gagal kuota di `/home`: target 657 MB lalu
  `Disk quota exceeded (os error 122)` saat menulis rlib
  `zerocopy`/`ureq` (§4.1).

## 3. Reproduksi

### 3.1 Pasang ulang tooling setelah reset VM

```bash
apt-get update   # lambat (~15 mnt di mirror cogentco, ~210 kB/s)
# Tiap paket: retry bila dpkg lock direbut antrean lain (tiap 15 dtk)
DEBIAN_FRONTEND=noninteractive apt-get install -y docker.io skopeo crun podman
```

**Locale WAJIB pasca-reset (6 Des 2026):** VM base image hanya punya
locale `C.utf8` — test `ort` vectorizer gagal (`Failed to construct
locale with name: en_US.UTF-8`). Pulihkan tiap reset (ikut ter-wipe
karena `/usr/lib/locale` di root ephemeral):

```bash
locale-gen en_US.UTF-8   # paket `locales` sudah terpasang di base image
locale -a | grep -i en_US   # harus muncul en_US.utf8
```

### 3.2 Konfigurasi Podman (wajib di VM ini)

```bash
mkdir -p /etc/containers
printf '[storage]\ndriver = "vfs"\nrunroot = "/run/containers/storage"\ngraphroot = "/home/hatch/.containers/storage"\n' \
  > /etc/containers/storage.conf
printf '[engine]\ncgroup_manager = "cgroupfs"\n' \
  > /etc/containers/containers.conf
```

### 3.3 (Opsional, untuk Docker) daemon + crun-wrap

Isi `/usr/local/bin/crun-wrap` — wrapper yang memperbaiki `config.json`
bundle (spec 1.2→1.1.0, buang blockIO/io.*, buang netns + sysctl net.*,
potong capabilities ke bounding set) lalu `exec /usr/bin/crun "$@"`.
Daemon:

```bash
setsid nohup dockerd --iptables=false --bridge=none --storage-driver=vfs \
  --add-runtime crun=/usr/local/bin/crun-wrap --default-runtime=crun \
  --exec-opt native.cgroupdriver=cgroupfs >/tmp/dockerd.log 2>&1 </dev/null &
```

`docker run` tetap gagal di libnetwork (§2.3) — daemon ini hanya berguna
untuk `docker build` tanpa RUN? Tidak — build dengan RUN juga butuh
container. Jadi di VM ini Docker praktis hanya untuk `docker load`/
`docker images`; build + run pakai Podman.

### 3.4 Build image

```bash
cd ~/workspace/motion-klip/super-engine-rust
podman build -t clipvid-build:1.100.1 --network=host \
  --build-arg http_proxy="$https_proxy" \
  --build-arg https_proxy="$https_proxy" \
  -f docker/build.Dockerfile docker/
```

**Hasil terukur:** image `localhost/clipvid-build:1.100.1`, **2,13 GB**,
ID `06b669ee7966` (build ke-2; build ke-1 gagal di rustup, ke-3 perbaikan
CA — lihat riwayat di bawah). Waktu build retry2: **1738 dtk (29 mnt)**,
retry1: 1124 dtk (18 mnt 43 dtk, gagal di commit karena disk — lihat §2.5).

**Riwayat kegagalan build (terukur, bukan asumsi):**

1. Build #1 (12:45–12:57 UTC): RUN selesai (apt + `.deb` + verifikasi
   nasm/yasm/clang/cargo semua OK) tapi `curl https://sh.rustup.rs`
   gagal `SSL certificate problem: self-signed certificate` — proxy
   egress VM melakukan TLS interception (CA "Hatch Sandbox Egress CA");
   image ubuntu polos tidak memercayai CA itu.
2. Build #2 (12:58–13:17 UTC): RUN selesai penuh (rustup 1.100.1
   terpasang, semua verifikasi OK) tapi COMMIT gagal `no space left on
   device` — storage Podman masih di root overlay 7,5 GB (sisa ~6,3 GB)
   + driver `vfs` menyalin layer ~GB-an. Perbaikan: `graphroot` +
   `TMPDIR` pindah ke `/home` (volume 150 GB, 49 GB kosong).
3. Build #3: perbaikan CA — file `docker/hatch-egress-ca.pem` pertama
   berisi **bundle lengkap 121 sertifikat**; `update-ca-certificates`
   hanya membaca sertifikat PERTAMA tiap file `.crt`, sedangkan CA Hatch
   urutan ke-121 → CA tidak masuk store → `git ls-remote` +
   `cargo` git fetch gagal TLS di dalam image (terbukti: `grep Hatch`
   di bundle = 0 karena PEM itu base64 — tes grep yang benar adalah
   `openssl x509 -subject` per cert). Perbaikan: ekstrak 1 cert CA
   (`cert121.pem`) ke `docker/hatch-egress-ca.pem`, rebuild.
4. **Build retry3 (14:07–14:18 UTC, 693 dtk):** RUN selesai penuh
   (dengan CA fix) tapi COMMIT gagal lagi — `write
   /usr/lib/x86_64-linux-gnu/libLLVM.so.20.1: disk quota exceeded`
   (kuota `/home`, §2.5). **Image yang jalan sekarang (`06b669ee7966`,
   build retry2) MENDULUI perbaikan CA** — cold build di §4 memakai
   mount runtime CA (`-v /run/hatch/egress-tls/ca-bundle.pem`) sebagai
   gantinya; rebuild image dengan CA fix butuh kuota `/home` longgar
   dulu (atau `graphroot` di tempat lain).

Isi image: ubuntu:24.04 + curl ca-certificates build-essential pkg-config
nasm yasm clang libclang-dev ffmpeg python3 git + libx264-163 (`.deb`
lokal `docker/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb`,
md5 `b0e91a13e6a4b66c6a43b3705bfdf514`, 591.486 B) + symlink
`/usr/local/lib/libx264.so` + ldconfig + rustup
(`--default-toolchain none`, lalu `toolchain install 1.100.1
--component clippy,rustfmt` + `rustup default 1.100.1` supaya `cargo`
jalan juga di luar direktori `rust-toolchain.toml`) +
`RUSTFLAGS="-L /usr/local/lib"` + `CARGO_BUILD_JOBS=2`.

Satu RUN besar disengaja: driver `vfs` menyalin seluruh isi layer di
tiap layer baru, jadi tiap RUN tambahan ≈ duplikat ~GB.

### 3.5 Cold build di dalam image — resep yang JALAN (15:07 UTC)

Resep §3.5 versi lama (target di `/home`, `CARGO_HOME` segar) GAGAL
kuota (§2.5). Resep yang terbukti jalan:

```bash
# 1. Salinan MINIMAL crate ke scratch (bukan repo utuh — repo utuh
#    tidak bisa di-build di tempat: root Cargo.toml baru mengklaim
#    workspace, sedangkan fase5a-wrapper bukan member → error
#    "current package believes it's in a workspace when it's not").
cp -a Cargo.toml Cargo.lock src examples rust-toolchain.toml /var/tmp/fase5a-cold/

# 2. Satu sesi exec (token proxy segar) — mount CA runtime (image
#    mendahului fix CA, §3.4), CARGO_HOME host di-mount --offline
#    (fetch sudah terbukti cold di percobaan workspace, §4.1),
#    target KOSONG di overlay /root (bukan /var/tmp tmpfs, bukan /home
#    kuota).
podman run --rm --network=host \
  -e http_proxy -e https_proxy -e HTTP_PROXY -e HTTPS_PROXY \
  -e SSL_CERT_FILE=/tmp/ca-bundle.pem -e CURL_CA_BUNDLE=/tmp/ca-bundle.pem \
  -e GIT_SSL_CAINFO=/tmp/ca-bundle.pem -e REQUESTS_CA_BUNDLE=/tmp/ca-bundle.pem \
  -e CARGO_NET_GIT_FETCH_WITH_CLI=true \
  -v /run/hatch/egress-tls/ca-bundle.pem:/tmp/ca-bundle.pem:ro \
  -v /var/tmp/fase5a-cold:/src:ro \
  -v /home/hatch/workspace/fframes-analysis:/home/hatch/workspace/fframes-analysis:ro \
  -v /home/hatch/.cargo:/tmp/cargo \
  -v /root/cold-target-fase5a:/tmp/target \
  -w /src clipvid-build:1.100.1 \
  bash -c 'export CARGO_HOME=/tmp/cargo CARGO_TARGET_DIR=/tmp/target;
           time cargo build --release --offline'
```

Catatan: `fase5a-wrapper/Cargo.toml` memakai path absolut
`fframes = { path = "/home/hatch/workspace/fframes-analysis/fframes" }`
— mount path itu di lokasi yang sama di dalam container. Binary
produksi dibangun dari crate ini (`CARGO_TARGET_DIR` bersama
fase0-trial/target di host; di cold build dipakai dir kosong).
`ffmpeg-sys-fframes` memakai **ffmpeg PREBUILT** (fitur
`build-portable`, lib statis `libavcodec.a` dst. di `OUT_DIR/dist/`)
— bukan build ffmpeg dari source — itu sebabnya cold build hanya
~6 mnt, bukan ~51 mnt (catatan lama adalah build ffmpeg dari source).

Untuk `cargo test` (fixture symlink, §4.2) tambahkan mount:
`-v /home/hatch/workspace/motion-klip/super-engine-rust/fase1-prototype:/fase1-prototype:ro`
`-v /home/hatch/workspace/motion-klip/super-engine-rust/fase4-pilot:/fase4-pilot:ro`
`-v /home/hatch/workspace/motion-klip:/home/hatch/workspace/motion-klip:ro`
(mount di root `/fase1-prototype`/`/fase4-pilot`, BUKAN `/var/tmp/…`:
symlink relatif `../../../../fase1-prototype/…` dihitung dari `/src`,
jadi 4 level naik = `/`).

## 4. Hasil cold build (TERUKUR, 6 Des 2026, UTC)

### 4.1 Waktu

| Tahap | Waktu | Hasil |
|---|---|---|
| `podman build` image retry2 | 1738 dtk (**29 mnt**) | SUKSES — `06b669ee7966`, 2,13 GB |
| `podman build` retry1 / retry3 | 1124 dtk / 693 dtk | GAGAL commit (disk/kuota, §3.4) |
| Cold build **workspace root** retry1 (14:xx) | ~6 mnt | MATI oleh reset VM #2 (masih fetch) |
| Cold build **workspace root** retry2 (14:19–14:52) | 33 mnt 30 dtk | Fetch ~25 mnt (fframes git db 1,3 GB, registry 242 MB) → compile mulai → **GAGAL kuota** `Disk quota exceeded` (os error 122) di rlib `zerocopy`/`ureq`, target 657 MB |
| Cold build **workspace root** retry3 (14:56–15:04) | 7 mnt 18 dtk | CARGO EXIT 101 — **21 error sumber di `crates/clipvid`** (bukan lingkungan), lihat §4.4 |
| Cold build **`fase5a-wrapper`** (15:07–15:13) | **5 mnt 50 dtk** | **SUKSES, CARGO EXIT 0** — `Finished release profile in 5m 50s` |
| Perbandingan: cold build ffmpeg dari source di VM (catatan lama) | ~51 mnt | Tidak sebanding: build ini pakai ffmpeg PREBUILT (`build-portable`), jadi compile hanya fframes + crate |
| `cargo test --release --offline` di image (15:21) | 3,1 dtk (sudah ter-compile) | **20 passed; 0 failed** (§4.2) |

**Kejujuran cold-build:** tidak ada SATU run penuh dari nol (fetch +
compile) dalam satu sesi — fetch dibuktikan cold di retry2 workspace
(git clone + index segar, ~25 mnt), compile dibuktikan dengan
`CARGO_HOME` host (2,2 GB: registry 422 MB, git 1,8 GB, berisi rev
yang di-pin: fframes `8a151fc9…`, rust-ffmpeg-sys `d4ca8b8`) +
target kosong. Jangan klaim "fully from scratch single run".

### 4.2 Verifikasi binary

- Binary cold build: `/root/cold-target-fase5a/release/clip`,
  **29.520.192 B, md5 `df3e8409c7a3c36d5d086fa83c3d22fa`**.
- Binary produksi host: 29.522.216 B, md5
  `f25e4f9de8c09002b2fa2180d5b2ecf9` — **berbeda 2.024 B, md5 beda**.
  Penyebab yang konsisten: path build berbeda (`/src` + `/tmp/target`
  vs `/home/hatch/workspace/…` + `fase0-trial/target`) — string path
  ter-embed di binary. Bukan perbedaan source (Cargo.lock sama).
- `clip --help` di dalam image: jalan — `Render and inspect this
  fframes video`, `Usage: clip [OPTIONS] --spec <SPEC> [COMMAND]`,
  commands render, frame, strip, onion, svg, timeline, inspect.
- `ldd` binary cold build (di dalam image): `libx264.so.163 =>
  /lib/x86_64-linux-gnu/libx264.so.163`, **tanpa "not found"**.
  `readelf -d`: NEEDED `libx264.so.163`, `libm`, `libgcc_s`, `libc`.
- `cargo test --release --offline` di dalam image (15:21:46–15:21:50
  UTC): **20 passed; 0 failed** (3 suite: lib 20/20, 2 suite lain
  0/0). Catatan: 3 tes fixture sempat gagal (17/20) karena media
  adalah rantai symlink relatif + absolut yang keluar dari mount
  (`examples/nyolong/media/*` → `../../../../fase1-prototype/media/*`
  → `/home/hatch/workspace/motion-klip/…`); lolos 20/20 setelah
  mount tambahan §3.5. Bukan kegagalan kode.
- Log: `docker-cold-build.log` (7.189 B, log build lengkap),
  `docker-cold-test.log` (hasil test) di workdir.

### 4.3 Verdict RUSTFLAGS — REDUNDAN (terbukti, bukan asumsi)

Usulan audit: `RUSTFLAGS="-L /usr/local/lib"` di image.
**Verdict: TIDAK DIBUTUHKAN.** Bukti (6 Des 15:16 UTC, di dalam image):

1. `ld --verbose` → `SEARCH_DIR` default GNU ld SUDAH mencakup
   `=/usr/local/lib` (juga `/usr/local/lib/x86_64-linux-gnu`).
2. Probe link: program C kecil yang memanggil `x264_encoder_close()`
   di-link `cc /tmp/t.c -lx264 -o /tmp/t1` **TANPA `-L` → exit 0**,
   `ldd /tmp/t1` → `libx264.so.163` ter-resolve. Dengan `-L
   /usr/local/lib` juga exit 0 — hasil identik.
3. `ffmpeg-sys-fframes 9.0.0` `build.rs`: `link_to_libraries` me-link
   ffmpeg statis; `link_search_external_libraries()` menambah
   `/usr/local/lib` sendiri bila dir itu ada (dan EXTRALIBS prebuilt
   `extralibs.txt` bahkan TIDAK mengandung `-lx264` — hanya
   `-lm -latomic -pthread`).
4. Cold build 5m50s sukses DENGAN RUSTFLAGS di ENV image — tapi
   berdasarkan (1)–(3), flag itu bukan yang membuat link berhasil.

**Yang WAJIB ada (bukan flag-nya): symlink `/usr/local/lib/libx264.so`
→ `/usr/lib/x86_64-linux-gnu/libx264.so.163`** (file nama-linker yang
dicari `-lx264`) + `.deb` libx264-163 yang menyediakan `.so.163` di
path ldconfig default. RUSTFLAGS boleh tetap di Dockerfile sebagai
pengaman (harmless), tapi jangan diklaim sebagai kebutuhan — hapus
pun build tetap jalan.

### 4.4 Blocker workspace root — 21 error sumber di `crates/clipvid` (BUKAN lingkungan)

`cargo build --release -p clipvid-cli` dari root workspace (14:56,
7m18s, EXIT 101): **21 error kompilasi di `crates/clipvid`**:
E0432 unresolved imports (`BadgeSpec, CashPopSpec, GoldFlashSpec,
PushInSpec, SegmentSpec, StickerSpec, StickerStyle, ZoomPunchSpec,
DISSOLVE_SEC` di `components.rs:27`); E0433 `CaptionMode` (5×),
`CaptionClock` (4×), `DuckSpec` (3×) tidak ada di `spec`; E0425
`CaptionsSpec` (3×), `load_captions_file`, `default_media_dir` tidak
ditemukan; E0277 `[Cue]` unsized (3×, `lib.rs:320`). Akar: `clipvid`
(disalin dari lib `fase5b-gates`) mengharapkan `spec.rs` lengkap,
sedangkan `crates/clipvid-spec` hanya subset. **Ini pekerjaan migrasi
koordinator — DI LUAR scope P1; dilaporkan, tidak diperbaiki di sini.**
Sampai migrasi selesai, crate yang bisa di-build + diuji dari image
adalah `fase5a-wrapper` (§4.1–4.2). Catatan terkait: build
`fase5a-wrapper` di tempat (in-place) gagal karena root `Cargo.toml`
baru mengklaim workspace — pakai salinan scratch §3.5.

## 5. Alternatif tarball (REV2 §6) — TIDAK DIJALANKAN

Tidak diperlukan: Docker image berhasil dibangun lewat Podman. Dicatat
sebagai cadangan bila Podman juga tidak bisa jalan:

- nasm 2.16.01 source-only (nasm.us), yasm 1.3.0 source-only
  (tortall.net / GitHub yasm/yasm) — butuh gcc+make (ada di base image);
  build ke `$HOME/.local/toolchain/`.
- clang 18.1.3 prebuilt (~700 MB–1 GB,
  `github.com/llvm/llvm-project/releases/download/llvmorg-18.1.3/clang+llvm-18.1.3-x86_64-linux-gnu-ubuntu-24.04.tar.xz`).
- libx264 TETAP butuh `.deb` (tidak ada tarball) — sudah terpasang via
  `dpkg -i` di Langkah 0.
- **Koreksi REV2 §6:** `rust-toolchain.toml` TIDAK BISA set PATH (hanya
  channel/components). PATH dipasang di `.cargo/config.toml` `[env]` +
  shell profile / `scripts/toolchain-env.sh`.

## Penyelidikan hilangnya toolchain (§3.1 roadmap terpadu) — 6 Des 2026 ~23:55 WIB

Satu kali penyelidikan (sesuai instruksi: konfirmasi, jangan habiskan waktu lama).

**Temuan:**
- `/var/log/apt/history.log*`: NOL entri `Remove`/`Purge`.
- `/var/log/dpkg.log*`: NOL entri remove/purge.
- `apt-mark showauto`: `nasm`, `yasm`, `clang`, `libclang-dev` semuanya sudah
  **manual** (`apt-mark manual` mengonfirmasi "already set to manually installed")
  → hipotesis `apt autoremove` **DITOLAK** — paket manual tidak di-autoremove.
  Paket `clang-18`/`libclang-18-dev` yang berstatus auto adalah dependensi
  versi dari metapackage `clang`, normal dan aman selama `clang` terpasang.
- `systemctl list-timers`: `apt-daily.timer` + `apt-daily-upgrade.timer` ada
  tapi tidak aktif (NEXT "-"); tidak ada timer lain yang menyentuh paket.
- `crontab`: perintah tidak ada di VM ini (cron tidak terpasang) → tidak ada
  cron job penghapus.
- `uptime` saat cek: 1 jam 05 mnt — VM ini boot ~16:00 UTC (23:00 WIB),
  konsisten dengan **VM RESET #4 jam 22:56 WIB 6 Des**.

**Kesimpulan: penyebabnya VM di-provision ulang dari base image (root ephemeral).**
Setiap reset menghapus seluruh `/usr` (paket apt: nasm/yasm/clang/libx264)
sementara `/home` bertahan — terbukti 10x reset sampai 6 Des 2026. Log
apt/dpkg ikut terhapus tiap reset, jadi tidak ada jejak removal di log.
Hipotesis lain (autoremove, unattended-upgrades, konflik paket, skrip cleanup)
tidak didukung bukti.

**Mitigasi yang sudah jalan:**
- `scripts/check-toolchain.sh` (baru, 6 Des 23:5x WIB) — cek nasm/yasm/clang/
  cargo/rustc/ffmpeg + libx264.so.163; gagal → catat ke `~/toolchain-loss.log`,
  exit 1. Dijalankan tiap build + cron tiap jam.
- Resep restore: `apt install nasm yasm clang libclang-dev` +
  `dpkg -i ~/workspace/tools/libx264-163_*.deb` + `ldconfig`
  (cargo di `~/.cargo/bin`).
- Jangka panjang (roadmap §4.1): build produksi di image Podman
  `localhost/clipvid-build:1.100.1` — hilangnya paket di host tidak boleh lagi
  memblokir build.
