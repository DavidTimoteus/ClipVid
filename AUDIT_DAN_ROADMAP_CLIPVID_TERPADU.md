# Audit dan Roadmap Peningkatan ClipVid Terpadu

**Tanggal konsolidasi:** 6 Desember 2026  
**Repo utama:** `https://github.com/DavidTimoteus/ClipVid`  
**Status dokumen:** Menggantikan `AUDIT_CLIPVID_v2.md`, `REFERENSI_REPO_CLIPVID.md`, dan `REFERENSI_REPO_CLIPVID_v2.md`.

Dokumen ini menggabungkan:

1. Audit sistem ClipVid.
2. Dua koreksi dari pemilik sistem.
3. Rencana perbaikan teknis.
4. Rekomendasi peningkatan produk dan alur kerja.
5. Referensi repo open source yang relevan.
6. Urutan implementasi dan gerbang penerimaan.

---

## Ringkasan Eksekutif

ClipVid telah membuktikan bahwa engine Rust-nya dapat mengungguli HyperFrames pada klip nyata. Hasil yang sudah tercatat mencakup render Nyolong sekitar 254 detik dibanding HyperFrames 695 detik, gerbang native Rust dengan parity 102/102 terhadap Python pada Nenek, dan thumbnail native dengan SSIM lebih dari 0,999 serta audit 22/22.

Namun, sistem belum aman disebut stabil karena tiga masalah utama:

1. **Build tidak bisa direproduksi.** Toolchain `nasm`, `yasm`, `clang`, dan `libx264` telah hilang delapan kali dari VM. Pada pemeriksaan terakhir, komponen tersebut sedang hilang lagi. VM saat ini tidak dapat membangun ClipVid sampai toolchain dipulihkan.
2. **Belum ada satu binary yang lengkap.** Tidak ada crate yang sekaligus memiliki render terbaru, gates native, thumbnail native, Bt709, dan audio 48 kHz. Binary produksi masih menggabungkan sebagian fitur native dengan fallback Python.
3. **Struktur repo masih berupa salinan per fase.** Perbaikan harus disalin ke banyak folder, sumber produksi tidak jelas, dan hasil setiap fase berpotensi menyimpang.

Prioritasnya bukan menambah fitur baru. Urutan yang benar:

1. Pulihkan dan bekukan lingkungan build.
2. Fork dan pin dependensi yang sekarang bergantung pada path lokal.
3. Bentuk satu Cargo workspace dan satu binary `clip`.
4. Buktikan parity render, gates, dan thumbnail.
5. Tambahkan lisensi, CI, schema, snapshot, benchmark, dan run report.
6. Baru kerjakan optimasi serta fitur baru.

Target akhirnya adalah satu sistem dengan perintah:

```text
clip init
clip validate
clip render
clip gates
clip thumbnail
clip review
clip migrate
```

Semua perintah harus memakai satu `clip.json`, satu workspace, satu binary produksi, serta menghasilkan laporan terstruktur.

---

## 1. Kondisi Sistem Saat Ini

| Lapisan | Implementasi | Status |
|---|---|---|
| Render | Rust, fframes, tiny-skia, FFmpeg/libav | Berjalan |
| Spesifikasi | `clip.json`, serde, `deny_unknown_fields` | Berjalan |
| Audio | Voice, BGM ducking, SFX, master gain | Berjalan |
| Warna dan audio akhir | Bt709 dan 48 kHz di Fase 5e | Berjalan di crate tertentu |
| Gates | 11 gerbang native Rust di Fase 5b | Belum terintegrasi ke binary produksi lengkap |
| Thumbnail | Native Rust, ONNX Runtime, GFPGAN, Real-ESRGAN, U2Net | Berjalan di Fase 5c |
| Upload | Python dan Google/YouTube tooling | Sengaja di luar ClipVid |
| Build | Rust + fframes + ffmpeg-sys + libx264 | Sedang rusak dan tidak reproducible |
| CI | Tidak ada workflow aktif | Belum ada |
| Lisensi root | Tidak ada | Kritis |
| Struktur kode | Crate salinan per fase | Kritis |

Kondisi mesin yang tercatat:

- 4 vCPU shared, sekitar 1,5 core efektif.
- RAM sekitar 7,7 GB.
- Tidak ada GPU.
- `/tmp` sekitar 512 MB.
- Swap sekitar 1 GB.
- Cold build FFmpeg dan dependensi native pernah membutuhkan sekitar 51 menit.

---

## 2. Hal yang Sudah Kuat dan Harus Dipertahankan

### 2.1 Keputusan berbasis bukti

Setiap fase memiliki gerbang GO/NO-GO. Fase yang tidak memberi manfaat nyata tidak dipaksakan. Pola ini harus dipertahankan untuk semua dependensi dan optimasi baru.

### 2.2 Spec sebagai data

Klip tidak dikodekan langsung dalam Rust. `clip.json` mendeskripsikan timeline, segmen, subtitle, audio, dan komponen visual. Pendekatan ini tepat untuk membuat engine dapat dipakai ulang.

### 2.3 Gerbang kualitas domain-specific

ClipVid tidak hanya memeriksa apakah video berhasil dibuat. Sistem memeriksa loudness, true peak, sinkronisasi, black frame, frame identity, subtitle, VFX, serta beberapa karakteristik klip yang relevan.

### 2.4 Fallback belum dihapus

Jalur Python dan HyperFrames masih tersedia. Ini keputusan yang benar sampai binary Rust terpadu telah membuktikan parity.

### 2.5 Dokumentasi jebakan teknis

Perbedaan Rec.601 dan Rec.709, determinisme GFPGAN, keterbatasan shader di CPU, aturan fade, dan masalah sinkronisasi audio telah didokumentasikan. Pengetahuan ini harus dipindahkan ke dokumentasi aktif, bukan dibiarkan tersebar dalam laporan fase.

---

## 3. Temuan Kritis

## 3.1 Toolchain hilang delapan kali

Toolchain bukan sekadar pernah bermasalah. `nasm`, `yasm`, `clang`, dan `libx264` telah hilang delapan kali dan sedang tidak tersedia lagi pada pemeriksaan terakhir.

Dampaknya:

- VM tidak bisa membangun ClipVid.
- Freestyle v2 atau perubahan yang memerlukan compile tidak dapat dimulai.
- Binary produksi hanya bisa dipakai selama artefak lama masih tersedia.
- `cargo clean` berisiko membuat sistem tidak dapat dipulihkan dengan cepat.
- Bus factor sistem praktis menjadi satu VM dan satu set artefak lokal.

### Perbaikan langsung

Pulihkan toolchain:

```bash
sudo apt-get update
sudo apt-get install -y \
  nasm yasm clang libclang-dev \
  build-essential pkg-config

bash clipvid/scripts/ensure-libx264.sh
```

Setelah itu, periksa penyebab hilangnya:

```bash
grep -E "Remove|Purge" /var/log/apt/history.log*
grep -E "remove|purge" /var/log/dpkg.log*
apt-mark showauto | grep -E "nasm|yasm|clang|libclang"
systemctl list-timers --all
crontab -l
sudo crontab -l
```

Kemungkinan yang harus diuji:

- `apt autoremove`.
- `unattended-upgrades`.
- Konflik paket libx264 dari distro berbeda.
- Root disk VM bersifat ephemeral.
- VM dipulihkan dari snapshot.
- Skrip cleanup atau provisioning provider.

### Pemantau toolchain

Tambahkan `scripts/check-toolchain.sh` dan jalankan pada setiap build serta melalui cron.

```bash
#!/usr/bin/env bash
set -u

missing=()

for binary in nasm yasm clang cargo; do
  command -v "$binary" >/dev/null 2>&1 || missing+=("$binary")
done

if [ ! -e /usr/lib/x86_64-linux-gnu/libx264.so.163 ] &&
   [ ! -e /usr/local/lib/libx264.so.163 ]; then
  missing+=("libx264.so.163")
fi

if [ ${#missing[@]} -gt 0 ]; then
  echo "$(date -Is) TOOLCHAIN_MISSING: ${missing[*]}" |
    tee -a "$HOME/toolchain-loss.log" >&2
  exit 1
fi

echo "Toolchain OK"
```

### Penyelesaian struktural

Build produksi harus dilakukan di image Docker yang terkontrol. Hilangnya paket di host tidak boleh lagi memblokir build.

---

## 3.2 Dependensi terikat satu mesin

Masalah yang ditemukan:

- `fframes` menggunakan path absolut di `/home/hatch/...`.
- `ffmpeg-sys-fframes` pernah dipatch langsung di Cargo registry.
- `CARGO_TARGET_DIR` menunjuk ke folder fase lama.
- libx264 menggunakan ABI dan symlink yang bergantung pada konfigurasi VM.
- Tidak ada `rust-toolchain.toml`.

### Perbaikan

1. Fork fframes ke organisasi atau akun pemilik ClipVid.
2. Pin dengan commit hash melalui `git` dan `rev`.
3. Fork `ffmpeg-sys-fframes`.
4. Pindahkan patch `--no-same-owner` ke fork tersebut.
5. Gunakan `[patch.crates-io]`.
6. Tambahkan `rust-toolchain.toml`.
7. Gunakan target directory workspace, bukan folder Fase 0.

Contoh struktur dependency:

```toml
[workspace.dependencies]
fframes = {
  git = "https://github.com/DavidTimoteus/fframes",
  rev = "COMMIT_YANG_SUDAH_DIVERIFIKASI"
}

[patch.crates-io]
ffmpeg-sys-fframes = {
  git = "https://github.com/DavidTimoteus/ffmpeg-sys-fframes",
  rev = "COMMIT_PATCH_YANG_SUDAH_DIVERIFIKASI"
}
```

Toolchain:

```toml
[toolchain]
channel = "1.85.1"
components = ["clippy", "rustfmt"]
```

Nomor versi harus disesuaikan dengan toolchain yang telah membuktikan build berhasil.

---

## 3.3 Tidak ada crate yang lengkap

Koreksi penting dari pemilik sistem:

- Crate gates-native tidak memiliki thumbnail-native.
- Crate thumbnail-native masih memakai gates Python.
- Crate terbaru membawa Bt709 dan 48 kHz, tetapi belum terbukti menggabungkan seluruh fitur.
- Tidak ada satu crate pun yang memiliki gates-native dan thumbnail-native sekaligus.

Maka migrasi workspace bukan sekadar memindahkan file. Ini pekerjaan integrasi beberapa implementasi.

### Sumber integrasi

| Sumber | Fitur yang diambil |
|---|---|
| Fase 5e | Render terbaru, Bt709, audio 48 kHz |
| Fase 5b | Gates native Rust |
| Fase 5c | Thumbnail native |
| Fase 5a | CLI dan orchestration |
| Python fallback | Sumber pembanding parity |

### Target workspace

```text
ClipVid/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── deny.toml
├── crates/
│   ├── clipvid-spec/
│   ├── clipvid-core/
│   ├── clipvid-gates/
│   ├── clipvid-thumbnail/
│   └── clipvid-cli/
├── schemas/
├── clips/
├── templates/
├── tests/
│   ├── fixtures/
│   ├── golden/
│   └── snapshots/
├── tools/
│   └── python-fallback/
├── legacy/
│   └── hyperframes/
├── docker/
└── docs/
```

### Tahapan integrasi

| Tahap | Pekerjaan | Gerbang |
|---|---|---|
| 1 | Pindahkan render Fase 5e | Frame checkpoint identik atau dalam toleransi yang disetujui |
| 2 | Gabungkan gates Fase 5b | Nenek 102/102 parity, Nyolong 11/11 |
| 3 | Gabungkan thumbnail Fase 5c | Audit 22/22, SSIM di atas 0,999, deterministik |
| 4 | Satukan CLI | Render, gates, dan thumbnail berjalan dari satu binary |
| 5 | Uji end-to-end | Satu klip penuh selesai tanpa Python pada jalur utama |
| 6 | Arsipkan folder fase | Hanya setelah semua gerbang lolos |

Folder fase lama tidak boleh dihapus sebelum Tahap 5 selesai.

---

## 3.4 Lisensi belum aman

Repo root belum memiliki `LICENSE`, sementara binary menggunakan fitur GPL melalui FFmpeg/libav dan x264.

### Perbaikan

Tambahkan:

- `LICENSE` dengan GPL-3.0-or-later.
- `THIRD_PARTY_NOTICES.md`.
- `deny.toml`.
- Daftar lisensi model ONNX.
- Hash dan sumber model.
- Lisensi font.
- Status aset channel.

`cargo-deny` harus menolak sumber git yang tidak disetujui dan dependensi berlisensi AGPL yang tidak disengaja.

Contoh aturan:

```toml
[licenses]
allow = [
  "GPL-3.0",
  "GPL-3.0-or-later",
  "MIT",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "Zlib",
  "MPL-2.0",
  "OFL-1.1"
]

[sources]
unknown-git = "deny"

[bans]
multiple-versions = "warn"
deny = [
  { name = "dssim" },
  { name = "dssim-core" }
]
```

`dssim` tidak boleh di-link karena lisensinya AGPL atau komersial.

---

## 3.5 Dokumen saling bertentangan

Masalah yang harus dibereskan:

- Dokumen lama menyebut engine Rust masih rencana.
- Beberapa dokumen menyebut thumbnail di luar engine.
- README memberi kesan satu binary sudah memiliki semua fitur.
- Ada beberapa file `RENCANA.md` dengan konteks berbeda.
- Path dan perintah di `SKILL.md` masih menunjuk ke folder fase.
- Beberapa instruksi masih mengarahkan agen ke gates Python sebagai jalur utama.

### Struktur dokumentasi baru

```text
README.md
docs/
├── architecture.md
├── build.md
├── roadmap.md
├── gates.md
├── benchmark.md
├── decision-log.md
├── dependencies.md
└── history/
    ├── fase0/
    ├── fase1/
    └── ...
skills/
└── clipvid/
    ├── SKILL.md
    └── references/
legacy/
└── hyperframes/
```

README hanya menjelaskan kondisi yang benar sekarang. Sejarah fase dipindahkan ke `docs/history/`.

---

## 4. Build yang Bisa Diulang

## 4.1 Docker, cargo-chef, dan sccache

Tiga alat memiliki tugas berbeda:

- **Docker:** membekukan toolchain sistem.
- **cargo-chef:** memisahkan layer dependensi dari kode aplikasi.
- **sccache:** menyimpan hasil kompilasi Rust, C, dan C++.

Urutannya wajib:

1. Fork dan pin fframes.
2. Fork dan pin ffmpeg-sys.
3. Bentuk workspace.
4. Baru gunakan cargo-chef.

Dependensi path lokal membuat cargo-chef tidak efektif.

### Gerbang build reproducible

Build dinyatakan aman kalau:

1. Clone baru dapat dibangun tanpa patch registry manual.
2. Container baru menghasilkan binary `clip`.
3. `cargo test` workspace lolos.
4. Gates Nyolong dan Nenek lolos.
5. Thumbnail lolos audit.
6. Build kedua setelah perubahan kecil jauh di bawah cold build 51 menit.
7. Host yang kehilangan `nasm`, `yasm`, dan `clang` tetap dapat membangun melalui image.

---

## 5. CI, Pengujian, dan Parity

## 5.1 Struktur CI

| Job | Runner | Isi |
|---|---|---|
| `lint` | GitHub-hosted | fmt, clippy, shellcheck, cargo-deny |
| `spec-test` | GitHub-hosted | Validator, schema, migrasi spec |
| `snapshot` | GitHub-hosted | Snapshot error dan report kecil |
| `build-full` | Self-hosted atau container cache | Build seluruh workspace |
| `regression` | Self-hosted, manual atau terjadwal | Nyolong dan Nenek |
| `benchmark` | Self-hosted | Hyperfine, 3 run median |

## 5.2 nextest

Gunakan `cargo-nextest` untuk memisahkan tes cepat dan lambat.

- `fast`: schema, validator, migrasi, unit test.
- `slow`: render fixture, gates, thumbnail.
- Retry hanya untuk tes lingkungan yang memang rawan noise.
- Tes deterministik tidak boleh disembunyikan dengan retry.

## 5.3 insta

Gunakan `insta` untuk mengunci:

- `gates_report.json`.
- Error validator.
- Hasil migrasi schema.
- Normalized run report.

Field nondeterministik seperti waktu, path absolut, dan run ID harus dinormalisasi.

## 5.4 rust-anything

Gunakan `rust-anything` sebagai harness migrasi, bukan sebagai engine produksi.

Cocok untuk:

- Gates Python ke Rust.
- Validator lama ke `clipvid-spec`.
- Thumbnail Python ke Rust.
- Perbandingan perilaku CLI lama dan baru.

Yang dibandingkan:

- Exit code.
- Output terstruktur.
- Error code.
- stdout dan stderr penting.
- Hasil report setelah field nondeterministik dihapus.

Setelah parity dibuktikan, `insta` menjaga perilaku Rust agar tidak berubah.

---

## 6. Spec Tunggal

Saat ini render spec dan gates spec masih dapat berada di file terpisah. Ini bertentangan dengan target satu spesifikasi untuk satu klip.

### Target

Satu `clip.json` memuat:

- Metadata.
- Timeline.
- Segmen.
- Caption.
- Voice window.
- BGM.
- SFX dan hit.
- VFX.
- Thumbnail.
- Audit configuration.
- Schema version.

Contoh konsep:

```json
{
  "$schema": "../../schemas/clip.v2.schema.json",
  "schema": 2,
  "timeline": {},
  "audio": {},
  "captions": {},
  "hits": [],
  "thumbnail": {},
  "audit": {}
}
```

### schemars

Gunakan `schemars` untuk menghasilkan JSON Schema dari tipe Rust.

Manfaat:

- Editor memberikan autocomplete.
- Salah nama field tertangkap sebelum compile.
- CI dapat memvalidasi spec tanpa membangun fframes.
- Schema tidak ditulis manual terpisah dari struct Rust.

Aturan semantik tetap harus diperiksa validator Rust, misalnya:

- Frame SFX di luar durasi.
- `end` lebih kecil dari `start`.
- VFX menutupi facecam atau caption.
- `TODO_MEASURE` masih tersisa.
- Schema version tidak didukung.

---

## 7. Benchmark dan Observability

## 7.1 hyperfine

Benchmark tidak boleh lagi berdasarkan satu run.

Metode:

- Minimal tiga run.
- Gunakan median.
- Laporkan min dan max.
- Catat load average dan RAM.
- Untuk membandingkan ClipVid dan HyperFrames, run harus diselang-seling agar noise VM terbagi.

Hasil disimpan di:

```text
bench/results/YYYY-MM-DD-<clip>.json
```

## 7.2 tracing

Tambahkan `tracing` pada library dan subscriber hanya di `clipvid-cli`.

Run report harus mencatat:

| Field | Isi |
|---|---|
| `run_id` | Identitas run |
| `spec_sha256` | Hash spec normal |
| `git_rev` | Commit ClipVid |
| `binary_sha256` | Identitas binary |
| `fframes_rev` | Commit engine |
| `rustc_version` | Toolchain |
| `wall_seconds` | Waktu total |
| `stage_seconds.decode` | Decode |
| `stage_seconds.audio` | Audio processing |
| `stage_seconds.render` | Rasterisasi |
| `stage_seconds.encode` | Encoding |
| `stage_seconds.mux` | Mux |
| `peak_rss_mb` | Memori puncak |
| `output` | Path, hash, ffprobe |

Overhead tracing harus di bawah satu persen. Jika span per frame terlalu mahal, gunakan agregasi per 60 frame.

## 7.3 criterion

Gunakan Criterion hanya untuk fungsi kecil:

- RGBA ke YUV420.
- Komposit pixmap.
- Loudness native.
- Parser spec.
- Layout subtitle.

Render penuh tetap diukur dengan hyperfine.

---

## 8. Peningkatan Performa

## 8.1 ebur128

Gunakan `ebur128` untuk LUFS dan true peak native Rust.

Sebelum mengganti FFmpeg `loudnorm`, wajib parity pada Nyolong, Nenek, dan Bugatti:

- Selisih integrated LUFS kurang dari 0,1.
- Selisih true peak kurang dari 0,1 dB.
- Ambang gerbang tidak dilonggarkan.

Kalau true peak tidak parity karena perbedaan oversampling, pertahankan FFmpeg untuk true peak dan gunakan ebur128 hanya untuk LUFS.

## 8.2 Ekstraksi frame FFmpeg gabungan

Gates tidak perlu memanggil FFmpeg puluhan kali untuk frame berbeda.

Gunakan:

- Satu input seek.
- Filter `select`.
- Satu proses untuk beberapa checkpoint.
- Output frame dengan nama deterministik.

Report sebelum dan sesudah harus identik.

## 8.3 Audio VOD panjang

`decode_all_channels` berpotensi memuat seluruh audio VOD ke RAM. Untuk VOD panjang, ini dapat memakai beberapa gigabyte.

Pilihan:

1. Potong voice window ke WAV sementara dengan satu invokasi FFmpeg.
2. Gunakan Symphonia untuk codec yang didukung.
3. Pertahankan FFmpeg untuk Opus jika Symphonia belum mendukungnya.

Jangan memilih Symphonia sebelum memeriksa codec dengan `ffprobe`.

Target:

- Peak RSS VOD dua jam di bawah 5 GB.
- Korelasi sampel terhadap jalur lama di atas 0,9999.
- Tidak ada pergeseran onset lebih dari satu sampel.

## 8.4 rubato

Periksa bagaimana audio 44,1 kHz dikonversi ke 48 kHz.

Jika jalur sekarang sudah memakai FFmpeg swresample dengan benar, rubato tidak diperlukan. Jika ada resampling linear buatan sendiri, gunakan rubato dan buktikan:

- G1 sampai G4 tetap sama.
- Loudness tidak bergeser lebih dari 0,1 LU.
- Onset SFX tidak bergeser.

## 8.5 yuvutils-rs

Kandidat untuk mengganti konversi RGBA ke YUV420 skalar.

Wajib menggunakan:

- BT.709.
- Limited range.
- Runtime SIMD dispatch.

Jangan menyalin contoh BT.601 dari README pustaka.

Gerbang:

- Mean diff frame checkpoint di bawah 0,5.
- `ffprobe` tetap menunjukkan Bt709.
- Waktu turun pada median tiga run.

## 8.6 Cache elemen SVG statis

Ambil pola dari `resvg/usvg`:

- Parse badge, banner, watermark, dan dekorasi statis sekali.
- Render menjadi pixmap cache.
- Per frame hanya komposit elemen statis.
- Render ulang hanya subtitle, animasi, dan VFX dinamis.

Target:

- Alokasi per frame turun.
- Frame output identik.
- Waktu `render_frame` turun terukur.

## 8.7 ONNX: ort 2.x atau tract

`ort` 1.16.3 yang di-vendor harus diganti setelah workspace stabil.

Dua opsi:

1. Migrasi ke `ort` 2.x.
2. Spike `tract`, engine ONNX Rust-native.

Uji tract terhadap lima model thumbnail:

- U2Net.
- Real-ESRGAN.
- GFPGAN.
- RetinaFace.
- ParseNet.

Pilih tract hanya jika operator didukung, tensor setara, dan waktu tidak lebih dari 1,5 kali jalur ORT. Jika tidak, gunakan `ort` 2.x.

---

## 9. Peningkatan Alur Kerja

## 9.1 `clip init`

Menghasilkan draf `clip.json` dari VOD, VTT, dan jendela waktu.

```text
clip init \
  --vod media/vod.mp4 \
  --vtt media/captions.vtt \
  --window 161.733..207.0 \
  --output clips/nama/clip.json
```

Yang dapat diisi otomatis:

- Durasi.
- FPS.
- Caption track.
- Voice window.
- Total frame.
- Metadata media.
- Kandidat scene boundary.

Yang tidak boleh ditebak:

- Frame impact.
- Hero words.
- Master gain.
- VFX anchor.
- Pilihan thumbnail akhir.

Field yang belum diukur diberi status `TODO_MEASURE`, dan validator harus menolak render final.

PySceneDetect dapat dipakai untuk mengusulkan batas scene. Hasilnya hanya kandidat, bukan keputusan otomatis.

## 9.2 `clip hits suggest`

Gunakan onset detector untuk menghasilkan kandidat hit.

Aubio boleh digunakan sebagai alat pembanding algoritma, bukan harus menjadi dependency produksi.

Gerbang:

- Minimal 8 dari 10 impact referensi muncul dalam jarak ±2 frame.
- Pengguna tetap memilih frame akhir setelah melihat contact sheet.

## 9.3 `clip review`

Satu perintah menghasilkan:

- Preview 480p.
- Contact sheet 12 frame.
- Eye-check frames.
- `gates_report.md`.
- Ringkasan margin.
- Metadata output.

Contoh ringkasan:

```text
11/11 PASS
2 gates critical
Duration: 49.27s
Integrated loudness: -14.06 LUFS
True peak: -1.24 dBTP
```

## 9.4 Iterasi audio tanpa render video ulang

Tambahkan mode native:

```text
clip render --audio-only --reuse-video out/klip.mp4
```

Engine hanya boleh memakai ulang video jika `video_hash` spec tidak berubah.

Jika VFX berubah bersama SFX, engine harus menolak audio-only render dan meminta render penuh.

## 9.5 HitVfx

Gabungkan SFX dan VFX dalam satu objek hit:

```json
{
  "frame": 472,
  "sfx": {
    "file": "punch.wav",
    "gain_db": -3.0
  },
  "vfx": {
    "flash": true,
    "ring": true,
    "speed_lines": true,
    "anchor": [540, 980]
  }
}
```

Validator harus memastikan VFX tidak menutupi:

- Wajah.
- Subtitle.
- Badge.
- Banner.
- Elemen UI penting.

## 9.6 Preflight RAM

Sebelum render:

- Baca durasi VOD.
- Perkirakan kebutuhan decode audio.
- Baca `MemAvailable`.
- Tolak render jika margin tidak aman.
- Sarankan audio-window extraction.

Ini lebih baik daripada gagal setelah render berjalan beberapa menit.

## 9.7 Schema migration

Tambahkan:

```text
clip migrate clip.json
```

Perintah harus:

- Membaca versi lama.
- Menghasilkan versi baru.
- Menampilkan diff.
- Tidak menimpa file tanpa konfirmasi.
- Menjaga output render tetap sama.

---

## 10. Gerbang Kualitas yang Lebih Jelas

Beberapa gerbang lolos dengan margin tipis:

| Gerbang | Nilai yang tercatat | Ambang | Kondisi |
|---|---:|---:|---|
| G4 Nenek | 0,903 | 0,9 | Sangat tipis |
| G1 Nyolong | 1,26–1,27 | 1,25 | Tipis |
| G7 Nyolong | 12,02 | 12 | Melewati ambang, lolos melalui arbiter |
| G6b/G9 Nyolong | 12,82 | 12 | Relatif tipis |

Jangan melonggarkan ambang. Tambahkan status margin:

- **Aman:** margin lebih dari 5%.
- **Waspada:** margin 2–5%.
- **Kritis:** margin kurang dari 2%.

Ringkasan CLI:

```text
11/11 PASS
Safe: 8
Warning: 1
Critical: 2
Manual eye-check required
```

VMAF dan MS-SSIM dapat ditambahkan sebagai metrik informasi untuk G7. Jangan langsung mengganti mean diff sebelum ada data dari minimal lima klip.

---

## 11. Repo Open Source yang Direkomendasikan

## 11.1 Build dan supply chain

| Repo | URL | Fungsi | Keputusan |
|---|---|---|---|
| cargo-chef | `github.com/LukeMathWalker/cargo-chef` | Cache dependency layer Docker | Pakai |
| sccache | `github.com/mozilla/sccache` | Cache Rust/C/C++ | Pakai |
| cargo-deny | `github.com/EmbarkStudios/cargo-deny` | Lisensi, advisory, sources | Pakai |
| nextest | `github.com/nextest-rs/nextest` | Test runner | Pakai |
| hyperfine | `github.com/sharkdp/hyperfine` | Benchmark statistik | Pakai |

## 11.2 Parity, schema, dan observability

| Repo | URL | Fungsi | Keputusan |
|---|---|---|---|
| rust-anything | `github.com/erkamyaman/rust-anything` | Harness parity Python ke Rust | Pakai untuk migrasi |
| tracing | `github.com/tokio-rs/tracing` | Stage timing dan structured log | Pakai |
| insta | `github.com/mitsuhiko/insta` | Snapshot report dan error | Pakai |
| schemars | `github.com/GREsau/schemars` | JSON Schema dari tipe Rust | Pakai |
| criterion.rs | `github.com/bheisler/criterion.rs` | Microbenchmark | Pakai terbatas |

## 11.3 Audio dan video

| Repo | URL | Fungsi | Keputusan |
|---|---|---|---|
| ebur128 | `github.com/sdroege/ebur128` | LUFS dan true peak | Pakai setelah parity |
| Symphonia | `github.com/pdeljanov/Symphonia` | Decode audio Rust | Spike berdasarkan codec |
| rubato | `github.com/HEnquist/rubato` | Resampling audio | Pakai hanya jika diperlukan |
| yuvutils-rs | `github.com/awxkee/yuvutils-rs` | RGB/YUV SIMD | Spike |
| resvg | `github.com/linebender/resvg` | Pola cache/render SVG | Ambil polanya |
| VMAF | `github.com/Netflix/vmaf` | Quality metric | Metrik pendamping |
| tract | `github.com/sonos/tract` | ONNX Rust-native | Spike |
| ort | `github.com/pykeio/ort` | ONNX Runtime binding | Kandidat utama jika tract gagal |

## 11.4 Workflow dan analisis

| Repo | URL | Fungsi | Keputusan |
|---|---|---|---|
| PySceneDetect | `github.com/Breakthrough/PySceneDetect` | Kandidat batas scene | Pakai sebagai tooling |
| aubio | `github.com/aubio/aubio` | Onset detection | Alat pembanding |
| cosmic-text | `github.com/pop-os/cosmic-text` | Pengukuran dan layout teks | Rujukan |
| vello | `github.com/linebender/vello` | Renderer 2D alternatif | Jangka panjang saja |

## 11.5 Tidak disarankan sekarang

| Repo | Alasan |
|---|---|
| dssim | AGPL atau lisensi komersial; jangan di-link |
| rust-ffmpeg | Menambah binding kedua dan status pemeliharaan tidak cocok untuk migrasi sekarang |
| ffmpeg-sidecar | Fitur download binary dapat merusak pin versi; tidak dibutuhkan untuk core |
| burn | Terlalu besar untuk lima model inference tetap |
| cargo-zigbuild | Tidak menyelesaikan masalah utama build Linux x86_64 |
| rav1e | Target produksi masih H.264 |
| vello sebagai pengganti tiny-skia | Akan mengubah golden frame dan belum terbukti bermanfaat di VM 1,5 core |

---

## 12. Roadmap Terpadu

## Minggu 1: Pulihkan dan bekukan build

| Hari | Pekerjaan | Gerbang |
|---|---|---|
| 1 | Pulihkan toolchain, periksa penyebab kehilangan, pasang monitor | Binary lama dapat dibangun lagi |
| 1 | Tambahkan LICENSE, NOTICES, `.gitignore` | Repo aman secara dasar |
| 2 | Fork fframes dan ffmpeg-sys, pin commit | Tidak ada path dependency |
| 2 | Tambahkan rust-toolchain dan sccache | Build berhasil tanpa registry patch |
| 3 | Docker + cargo-chef | Cold dan warm build tercatat |
| 4–5 | Mulai workspace terpadu | Render Fase 5e berpindah dan lolos parity |

## Minggu 2: Satu binary produksi

| Hari | Pekerjaan | Gerbang |
|---|---|---|
| 1 | Integrasi gates native | Nenek 102/102, Nyolong 11/11 |
| 2 | Integrasi thumbnail native | 22/22 dan SSIM lebih dari 0,999 |
| 3 | Satukan CLI | Render, gates, thumbnail dari satu binary |
| 4 | End-to-end Nyolong dan Nenek | Tidak membutuhkan Python di jalur utama |
| 5 | Arsipkan struktur fase dan perbarui dokumentasi | README menunjuk satu workspace |

## Minggu 3: CI dan kontrak data

| Hari | Pekerjaan | Gerbang |
|---|---|---|
| 1 | cargo-deny, nextest, CI lint | Hijau pada push |
| 2 | schemars dan schema version | Semua spec valid |
| 3 | insta snapshots | Perubahan report terdeteksi |
| 4 | rust-anything parity fixtures | Python dan Rust match |
| 5 | Golden frames dan fixture negatif | Regresi visual tertangkap |

## Minggu 4: Pengukuran dan workflow

| Hari | Pekerjaan | Gerbang |
|---|---|---|
| 1 | tracing dan run report | Stage time tersedia |
| 2 | hyperfine benchmark | Median tiga run tercatat |
| 3 | Margin band dan VMAF informasi | Gate kritis terlihat |
| 4 | `clip review` | Paket review satu perintah |
| 5 | `clip init` dan preflight RAM | Draf spec terukur, OOM dicegah |

## Minggu 5 dan seterusnya: Optimasi

Urutan:

1. ebur128 parity.
2. Ekstraksi FFmpeg gabungan.
3. Audio window decode.
4. Resampling bila diperlukan.
5. YUV SIMD.
6. SVG static cache.
7. `clip hits suggest`.
8. HitVfx.
9. ort 2.x atau tract.
10. Audio-only render.

---

## 13. Gerbang Penerimaan Akhir

ClipVid baru layak disebut stabil ketika semua syarat berikut terpenuhi:

| Area | Syarat |
|---|---|
| Build | Clone baru dapat dibangun melalui container |
| Dependency | Tidak ada path absolut atau patch registry |
| Workspace | Satu workspace dan satu binary `clip` |
| Render | Output Nyolong dan Nenek parity dengan jalur referensi |
| Gates | Native Rust, 102/102 dan 11/11 |
| Thumbnail | Native, 22/22, SSIM lebih dari 0,999 |
| Spec | Satu `clip.json` per klip |
| Schema | Versioned dan dapat dimigrasikan |
| CI | fmt, clippy, deny, tests, snapshots hijau |
| Benchmark | Median tiga run dengan min-max |
| Observability | Run report dan stage timing tersedia |
| Lisensi | LICENSE dan NOTICES lengkap |
| Dokumentasi | README dan SKILL tidak memakai path fase lama |
| Fallback | Python dan HyperFrames diarsipkan tetapi belum dihapus total |

---

## 14. Risiko Utama

| Risiko | Kemungkinan | Dampak | Mitigasi |
|---|---|---|---|
| Toolchain hilang lagi | Tinggi | Build berhenti | Docker dan monitor |
| Konflik ORT dengan FFmpeg native | Sedang | Binary gabungan gagal link | Integrasi bertahap; spike tract |
| Workspace mengubah output | Sedang | Klip berbeda | rust-anything, golden frame, snapshot |
| cargo-chef tidak efektif | Tinggi jika fframes masih path lokal | Warm build tetap lambat | Fork dan pin dulu |
| Symphonia tidak mendukung Opus | Tinggi untuk WebM | Audio spike gagal | Gunakan FFmpeg window extraction |
| ebur128 berbeda pada true peak | Sedang | Gate audio bergeser | Pertahankan FFmpeg untuk TP |
| YUV memakai BT.601 | Sedang | Warna berubah | Hard-code BT.709 dan gate ffprobe |
| Model ONNX tidak didukung tract | Sedang–tinggi | Migrasi gagal | Gunakan ort 2.x |
| Gerbang tipis memberi false decision | Tinggi | Re-render atau cacat lolos | Margin band dan eye-check |
| Dependensi berlisensi tidak cocok | Sedang | Risiko distribusi | cargo-deny dan NOTICES |

---

## Next Steps

1. Pulihkan `nasm`, `yasm`, `clang`, dan `libx264`, lalu buktikan binary yang sekarang masih dapat dibangun.
2. Periksa log apt, dpkg, timer, cron, dan riwayat VM untuk menemukan penyebab toolchain hilang delapan kali.
3. Pasang `check-toolchain.sh` pada setiap build dan cron tiap jam.
4. Backup fork lokal fframes, Cargo registry yang dipatch, target directory, model, dan binary produksi sebelum mengubah struktur.
5. Tambahkan `LICENSE`, `THIRD_PARTY_NOTICES.md`, dan `.gitignore` yang melindungi model, target, media, serta rahasia.
6. Fork dan pin fframes serta ffmpeg-sys. Hapus path absolut dan patch registry.
7. Buat image Docker dengan cargo-chef dan gunakan sccache untuk build VM serta CI.
8. Bentuk workspace tunggal dan integrasikan render Fase 5e, gates Fase 5b, thumbnail Fase 5c, serta CLI Fase 5a.
9. Buktikan parity pada setiap tahap. Jangan menunggu integrasi selesai untuk menguji semuanya sekaligus.
10. Setelah satu binary lolos, pasang CI, schema, snapshot, rust-anything harness, golden frame, tracing, dan benchmark.
11. Tunda HitVfx, YUV SIMD, tract, dan optimasi lain sampai build reproducible serta workspace terpadu selesai.
12. Jadikan dokumen ini satu-satunya roadmap aktif. Dokumen fase lama dipindahkan ke `docs/history/`.