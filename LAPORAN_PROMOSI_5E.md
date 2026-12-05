# LAPORAN PROMOSI FASE 5e → TEMPLATE ClipVid

**Tanggal:** 5 Des 2026 ~11:47 WIB · **Status: SELESAI — terverifikasi penuh**
**Dasar:** Boss GO 5e 5 Des 11:22 WIB (tap widget: "Warna baru sama/lebih baik — GO 5e")
**Sumber bukti (beku, TIDAK diubah):** `fase5e/` + `LAPORAN_FASE5E.md` (224 baris)
**Target promosi:** `fase3-skill/template/` (template ASLI ClipVid)
**Aturan:** NO GitHub push · NO Drive save · NO YouTube upload · NO kontak Boss langsung

---

## Ringkasan eksekutif

| Yang dipromosikan | Hasil |
|---|---|
| L1 — `color_matrix = Bt709` di `src/lib.rs` | ✅ DONE + terverifikasi (ffprobe bt709) |
| L2 — `sample_rate: 48000` di `src/lib.rs` | ✅ DONE + terverifikasi (ffprobe 48 kHz) |
| Higiene — `image` default-features=false (di `fframes/Cargo.toml`, shared) | ✅ DONE — binary template 40.338.680 → 29.244.232 B (−27,5%) |
| Komentar L4-revert di `components.rs` (dokumentasi) | ✅ DONE |
| Runbook jebakan build di `template/README.md` + larangan LTO di `Cargo.toml` | ✅ DONE |
| `Cargo.lock` terbukti 5e disalin ke template | ✅ DONE (identik) |
| Dokumen: `RENCANA-FASE5-FULL-RUST.md` §6 + §8 Q7, `SKILL.md`, `references/components.md` | ✅ DONE |

**Verifikasi promosi (angka, bukan hanya PASS):** `cargo test --release` **12/12** · render Nyolong penuh dari template **252,2 dtk**, md5 `851b56605d0ff5a38176d7db51eeabad`, 21.193.190 B · **gates 11/11 PASS** (86,7 dtk, angka identik run 5e) · ffprobe **bt709/bt709/bt709 + 48000 Hz** · spot-check f200/500/700 vs render 5e: **PNG md5 IDENTIK, mean|diff| = 0,0, max = 0** · binary bersama `fase0-trial/target/release/clip` tertimpa dengan benar (md5 lama `1a92c3b6…` → baru `0e09aa95…`).

---

## §1 — Perubahan yang dipromosikan (diff eksak vs `fase5e/`)

### `template/src/lib.rs` — L1+L2 (satu-satunya perubahan perilaku)

```diff
 use fframes::captions::Captions;
 use fframes::cli::clap;
+use fframes::pix_fmt::YuvMatrix;
 use fframes::{
-    AudioMap, AudioMixOptions, AudioTimestamp::*, AudioTrack, Ducking, Duration, FFramesContext,
-    Frame, RenderOptions, Scene, Scenes, Svgr, Video, cli, svgr,
+    AudioMap, AudioMixOptions, AudioTimestamp::*, AudioTrack, Ducking, Duration, EncoderOptions,
+    FFramesContext, Frame, RenderOptions, Scene, Scenes, Svgr, Video, cli, svgr,
 };
 ...
             // Fase 5e L1+L2 (GO Boss 5 Des 11:22 WIB): matriks warna encode
             // Bt709 (cocok VOD; default Bt601 men-tag smpte170m) + audio
             // 48 kHz (default 44100).
+            video_encoder_options: EncoderOptions {
+                color_matrix: YuvMatrix::Bt709,
+                ..Default::default()
+            },
+            audio_encoder_options: EncoderOptions {
+                sample_rate: 48000,
+                ..Default::default()
+            },
```

### `template/src/components.rs` — komentar L4-revert (dokumentasi saja, nol perubahan perilaku)

Komentar 4 baris sebelum `let facecam = self.facecam.image(&frame, ctx);`: `image_at_width(360)` membuat facecam buram total (resize seluruh frame, bukan crop) — jangan coba lagi tanpa crop-first. (Kata-kata disesuaikan untuk template; isi sama dengan `fase5e/`.)

### `template/Cargo.toml` — larangan LTO (dokumentasi saja, TIDAK ada baris `lto`)

Komentar di `[profile.release]`: LTO DILARANG (pemicu jebakan rebuild §5.2 LAPORAN_FASE5E.md). Lihat §4.1 soal ketidaksesuaian `fase5e/Cargo.toml`.

### `template/Cargo.lock` — disalin dari `fase5e/Cargo.lock` (identik, diverifikasi `diff`)

Perbedaan vs lock lama template = efek `image` default-features=false (paket rav1e/exr/webp/tiff/dll hilang). Build memvalidasi lock tanpa perubahan.

### Higiene `image` — TIDAK ada file yang diubah di template

Perubahan hidup di `~/workspace/fframes-analysis/fframes/Cargo.toml:50` (dependensi path bersama):
```toml
image = { version = "0.25.0", default-features = false, features = ["png", "jpeg"] }
```
Sudah ada sejak 5e; template otomatis mendapatkannya lewat path dependency. Diverifikasi masih ada saat promosi.

### Dokumen

- `template/README.md` — sub-bab baru "Jebakan build (Fase 5e, 5 Des 2026)": (1) tarball prebuilt gagal chown + wajib `rm -rf target/release/build/ffmpeg-sys-fframes`; (2) toolchain apt bisa hilang + cara pulihkan; (3) x264 163-vs-164 + cara pasang .deb mantic + `ensure-libx264.sh`; (4) pola build 2 langkah. Plus 1 baris aturan keras: output default Bt709 + 48 kHz sejak 5e.
- `fase3-skill/SKILL.md` — "Output audio is 44.1 kHz (… limitation)" → **48 kHz sejak Fase 5e (L2)**.
- `fase3-skill/references/components.md` — "Audio render fframes = 44.1 kHz — batasan pipeline" → **48 kHz sejak Fase 5e (L2)**.
- `RENCANA-FASE5-FULL-RUST.md` — §6: status ✅ SELESAI + GO Boss 11:22 + ringkas hasil promosi; §8 Q7: ditandai **DIJAWAB** (GO 5e) + catatan jujur "vs_vod membaik" tidak terbukti.
- `scripts/ensure-libx264.sh` — sudah .163 sejak 5e (tidak diubah; diverifikasi isinya + dijalankan saat promosi).

---

## §2 — Yang SENGAJA tidak dipromosikan

| Item | Alasan |
|---|---|
| `spec.rs` — path tes `../fase4-pilot/pilot` (fase5e) | Spesifik lokasi salinan `fase5e/` (1 level lebih dangkal). Template tetap `../../fase4-pilot/pilot` — sudah benar di lokasinya. |
| LTO `lto="fat"` + `codegen-units=1` | **DILARANG** per brief + LAPORAN_FASE5E.md §5.2 (pemicu jebakan rebuild). Lihat §4.1: `fase5e/Cargo.toml` sendiri masih memuatnya hidup — ketidaksesuaian yang ditemukan saat promosi. |
| Strip binary (`strip` manual −11,6%) | Terverifikasi di copy saja, tidak diterapkan di 5e. Tidak diterapkan di promosi; opsional bila diperlukan. |
| L4 `image_at_width` / L5 hoist watermark | L4 GAGAL (di-revert), L5 hemat ≈ 0 — keduanya ditutup di 5e. |
| `PRD.md` / `design.md` | Tetap DRAFT sampai ClipVid GO sebagai engine utama — GO ClipVid masih ditahan (menunggu verdict preview v2 Highlight vs Reveal, urusan terpisah). |

---

## §3 — Verifikasi promosi (semua angka diukur sendiri)

### 3.1 Build template

- Build #1: **GAGAL link** `rust-lld: error: unable to find library -lx264` (build script re-run → OUT_DIR baru tanpa symlink — pola 2 langkah yang sudah didokumentasikan). → `ensure-libx264.sh` (2 symlink baru DIPULIHKAN ke `.163`) → build #2: **BUILD_EXIT=0** (2,06 dtk, hanya final link).
- Binary bersama `fase0-trial/target/release/clip`: **29.244.232 B, md5 `0e09aa95aefede59293b55b8425df6c4`** (sebelumnya hygiene 5e 27.475.112 B, md5 `1a92c3b6…`). Tertimpa dengan benar, tidak ada sisa build lama.
- **Catatan jujur ukuran:** 29.244.232 B > 27.475.112 B (+1.769.120 B, +6,4%). Penyebab yang paling masuk akal: binary higiene 5e dibangun DENGAN `lto="fat"` aktif (lihat §4.1), sementara template sengaja TANPA LTO. Penghematan vs binary pra-5e tetap besar: 40.338.680 → 29.244.232 B (**−27,5%**, bukan −31,9%).

### 3.2 `cargo test --release` — 12/12 PASS

`test result: ok. 12 passed; 0 failed` (lib `clipvid`) + 0 bin + 0 doc-test. TEST_EXIT=0.

### 3.3 Render Nyolong penuh dari template

- Perintah: `clip --spec examples/nyolong/clip.json render -o out/nyolong_promosi5e.mp4` (`FFRAMES_NUM_THREADS=2`, lihat §4.4 soal OOM).
- **RENDER_EXIT=0 — 252,2 dtk** (lebih cepat dari 416,1 dtk render 5e — VM lebih sepi + 2 thread; BUKAN klaim speedup engine).
- File: `template/out/nyolong_promosi5e.mp4`, md5 `851b56605d0ff5a38176d7db51eeabad`, 21.193.190 B, 1080×1920 60fps, 16,90 dtk (1014f).
- **ffprobe (template render):** `color_space=bt709`, `color_transfer=bt709`, `color_primaries=bt709`, audio `AAC 48000 Hz` — L1+L2 terkonfirmasi di file hasil template.
- md5 file BERBEDA dari render 5e (`16e642ee…`, 21.193.074 B) — selisih 116 B = noise kuantisasi x264 antar-build yang sudah diketahui; kesamaan dinilai dari piksel (§3.5), bukan md5 file.

### 3.4 Gates 11/11 PASS — spec baru `fase2-gates/specs/nyolong_template_5e.json`

Spec = salinan `nyolong_template.json` dengan `render` → `template/out/nyolong_promosi5e.mp4` + `render_md5` baru. Hasil: `results/nyolong_template_5e-promosi/gates_report.json` — `verdict: PASS`, `gates_pass: 11/11`, 86,7 dtk.

| Gerbang | Template (promosi) | 5e (referensi) |
|---|---|---|
| G1 SFX sync | 11/11 | 11/11 |
| G2 ducking | **1,83×** | 1,83× |
| G3 loudnorm | **−14,3 LUFS**, TP −4,37 | −14,3 LUFS, TP −4,37 |
| G4 dominance | 3/3 | 3/3 (onset +2/−3, corr 0,976) |
| G5 word audit | **18/31** | 18/31 |
| G6 CUT COUNT | 0 | 0 |
| G6b black-hole | PASS | PASS (worst luma 12,87) |
| G7 frame identity | 3/3 (max mean\|diff\| 12) | 3/3 (8,27/4,64/12,00) |
| G8 VFX | 8/8 | 8/8 |
| G9 eye-probe | 12/12 | 12/12 |
| G10 outro | 5/5 | 5/5 |

Angka tiap gerbang **identik** dengan run 5e (termasuk f700 vs_vod tepat di ambang 12 — margin nol, tetap lolos).

### 3.5 Spot-check frame vs render 5e — BIT-IDENTIK

Frame f200/f500/f700 diekstrak dari KEDUA render (`template/out/nyolong_promosi5e.mp4` vs `fase5e/out/nyolong_5e.mp4`), file di `template/work/spotcheck/`:

| Frame | md5 PNG promosi | md5 PNG fase5e | mean\|diff\| | max |
|---|---|---|---|---|
| f200 | `64750d5687b1` | `64750d5687b1` | **0,00** | 0 |
| f500 | `7fc3e7af565b` | `7fc3e7af565b` | **0,00** | 0 |
| f700 | `baf69bf9e7d1` | `baf69bf9e7d1` | **0,00** | 0 |

Md5 PNG **persis sama** dengan yang dilaporkan spot-check higiene 5e (`64750d56…` / `7fc3e7af…` / `baf69bf9…`) — tiga build independen (5e, higiene, template-promosi) menghasilkan piksel yang sama. Promosi terbukti tidak mengubah satu piksel pun vs bukti 5e.

---

## §4 — Temuan saat promosi (di luar rencana, semua dicatat jujur)

### 4.1 ⚠️ Ketidaksesuaian: `fase5e/Cargo.toml` masih memuat LTO hidup

`LAPORAN_FASE5E.md` §5.2 menyatakan LTO "di-revert" setelah build pertama gagal. **Faktanya file `fase5e/Cargo.toml` saat ini MASIH memuat `lto = "fat"` + `codegen-units = 1` tanpa komentar** (hanya komentar di atasnya yang bilang "DIBATALKAN"). Artinya binary higiene 5e (27.475.112 B) hampir pasti dibangun DENGAN LTO aktif — dan selisih ukuran vs binary template (29.244.232 B, tanpa LTO) konsisten dengan itu.

**Yang dilakukan:** template TIDAK ikut-ikutan — sesuai brief, LTO tetap mati di template + larangan didokumentasikan di `Cargo.toml` + README. `fase5e/` TIDAK diubah (beku sebagai bukti); ketidaksesuaian ini dicatat di sini + di komentar `template/Cargo.toml` agar tidak ada yang "memperbaiki" template dengan menyalin mentah `fase5e/Cargo.toml`. Bila suatu hari LTO mau diaktifkan, itu keputusan terpisah dengan gerbangnya sendiri — bukan bagian promosi ini.

### 4.2 Toolchain apt HILANG untuk kedua kalinya — dipulihkan

Saat promosi dimulai: `nasm`, `yasm`, `clang` **tidak ada** (`which` kosong) + `libx264.so.163` **hilang** dari `/usr/lib/x86_64-linux-gnu/` (hanya `.164`) + binary `clip` gagal jalan (`libx264.so.163: cannot open shared object file`). Padahal agen 5e baru memasang ketiganya ~1 jam sebelumnya. Ini pengulangan persis misteri §5.4 LAPORAN_FASE5E.md (Fase 3→5e). Pola: file di `/home/hatch` (patch registry, `fframes/Cargo.toml`, template) selamat; yang hilang hanya paket sistem (`/usr/bin`, `/usr/lib`) — konsisten dengan reset image sistem VM, bukan penghapusan manual.

**Pemulihan yang dilakukan:**
- `libx264-163`: unduh ulang .deb mantic dari `archive.ubuntu.com` (591.486 B, HTTP 200) → `dpkg -i` → `/usr/lib/x86_64-linux-gnu/libx264.so.163` (1.863.256 B, cocok dengan laporan 5e) + terdaftar di ldconfig. **.deb disimpan di `~/workspace/tools/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb`** untuk instal ulang berikutnya tanpa unduh.
- `nasm/yasm/clang/libclang-dev`: `apt-get update` sangat lambat (list 461 MB — apt mengunduh dari DUA mirror sekaligus, azure + cogentco; ~12 menit, nyaris macet di akhir) → update di-kill manual setelah list lengkap → `apt-get install` langsung dari list yang ada → **nasm 2.16.01, yasm, clang 18.1.3, libclang.so** terpasang. Cara ini didokumentasikan di `template/README.md`.

### 4.3 Build #1 gagal link — pola 2 langkah bekerja

Build script `ffmpeg-sys-fframes` re-run saat build template (pemicu pasti belum diidentifikasi — diduga perubahan `Cargo.lock`; fingerprint build script ikut berubah) → OUT_DIR baru tanpa symlink → link gagal `-lx264`. `ensure-libx264.sh` → 2 symlink DIPULIHKAN → build #2 sukses. Ini membuktikan runbook 2 langkah benar + `ensure-libx264.sh` (.163) berlaku untuk template.

### 4.4 Render #1 OOM-kill di 50% — retry sukses

Render pertama mati `Killed` di frame 507/1014 (2m23s, `subprocess.oom_killed`, VM 6 GB). Penyebab: beban bersamaan saat itu (proses `MainThread` 1,19 GB + tar/gzip lain yang terlihat di `ps`). Retry saat VM sepi + `FFRAMES_NUM_THREADS=2` → **sukses 252,2 dtk**. Pelajaran: jangan render penuh saat VM sedang sibuk; `FFRAMES_NUM_THREADS=2` adalah tuas penghemat memori yang aman (piksel terbukti identik, §3.5).

---

## §5 — File yang diubah / dibuat (promosi)

**Diubah di template:**
- `fase3-skill/template/src/lib.rs` (L1+L2)
- `fase3-skill/template/src/components.rs` (komentar L4)
- `fase3-skill/template/Cargo.toml` (komentar larangan LTO)
- `fase3-skill/template/Cargo.lock` (disalin dari fase5e — identik)
- `fase3-skill/template/README.md` (runbook jebakan build + aturan keras Bt709/48kHz)

**Diubah di skill (bukan template):**
- `fase3-skill/SKILL.md` (44.1 → 48 kHz)
- `fase3-skill/references/components.md` (44.1 → 48 kHz)

**Diubah di rencana:**
- `RENCANA-FASE5-FULL-RUST.md` (§6 status SELESAI + §8 Q7 DIJAWAB)

**Dibuat saat verifikasi:**
- `fase3-skill/template/out/nyolong_promosi5e.mp4` (md5 `851b5660…`)
- `fase3-skill/template/work/render_promosi5e.log`, `work/spotcheck/` (6 PNG f200/500/700 × 2 render)
- `fase2-gates/specs/nyolong_template_5e.json` + `fase2-gates/results/nyolong_template_5e-promosi/` (gates_report.json/.md)
- `~/workspace/tools/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb` (.deb mantic, untuk instal ulang)
- Laporan ini: `fase5e/LAPORAN_PROMOSI_5E.md`

**Tidak diubah:** `fase5e/` sebagai sumber bukti (kecuali laporan ini ditambahkan); `PRD.md`/`design.md` (tetap DRAFT); tidak ada push GitHub / simpan Drive / upload YouTube / kontak Boss.

---

## §6 — Penilaian akhir

| Kriteria promosi (brief) | Hasil |
|---|---|
| L1+L2 di template | ✅ Kode dipindah + ffprobe membuktikan di render template |
| `cargo build --release` | ✅ (build #2; #1 gagal link sesuai pola runbook) |
| `cargo test --release` 12/12 | ✅ |
| Render Nyolong + gates 11/11 | ✅ (angka identik 5e) |
| ffprobe bt709 + 48 kHz | ✅ |
| Spot-check vs render 5e ~0 | ✅ **0,00 persis** (md5 PNG identik) |
| Binary bersama tertimpa benar | ✅ (md5 `1a92c3b6…` → `0e09aa95…`, 29.244.232 B) |
| RENCANA + SKILL/references diperbarui | ✅ |
| PRD/design tetap DRAFT | ✅ (tidak disentuh) |

**Verdict: PROMOSI 5e SELESAI + TERVERIFIKASI.** Template ClipVid kini resmi memakai Bt709 + 48 kHz + higiene build (tanpa LTO). Klip baru yang dibangun dari template mulai sekarang otomatis mendapat format 5e. Yang masih menunggu keputusan Boss (urusan terpisah, bukan promosi ini): verdict preview v2 Highlight vs Reveal untuk GO ClipVid sebagai engine utama.
