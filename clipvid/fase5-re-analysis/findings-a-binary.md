# Findings (a) — Binary `clip` ClipVid (RE statis + profiling)

**Tanggal:** 5 Des 2026 ~00:45–01:00 WIB
**Analis:** subagent RE (a) — riset saja, tidak ada kode diubah, tidak ada push, tidak ada kontak Boss.
**Otorisasi (REA gate):** artefak milik Boss sendiri — binary hasil build proyek ClipVid dari source di workspace ini. Analisis read-only; triage dijalankan atas COPY di `/tmp/re-a/clip` (sha256 identik dengan aslinya).

## 0. Identitas artefak

| Item | Nilai (terukur) |
|---|---|
| Path | `~/workspace/motion-klip/super-engine-rust/fase0-trial/target/release/clip` |
| Ukuran | **40.338.416 B** (38,47 MiB), 4 Des 2026 15:40 WIB |
| SHA-256 | `c46e1b74b42df53df1b084408dd54b4fe8cd6c0ae98e031b5784bdd35a178f90` |
| BuildID | `sha1: 0d36e7a64f0059bfd955c692992109220c96e73c` |
| `file` | `ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), dynamically linked, interpreter /lib64/ld-linux-x86-64.so.2, for GNU/Linux 3.2.0` |
| Stripped? | **TIDAK** — 61.185 simbol (`nm`), `.symtab` 174.150 B + `.strtab` 303.345 B |
| Toolchain (`.comment`) | `rustc version 1.100.1 (20ddd0171 2026-11-25)` · `GCC: (Ubuntu 13.3.0-6ubuntu2~24.04.1) 13.3.0` · `Linker: LLD 23.1.5` |
| DWARF | **Tidak ada** section `.debug_*` |
| checksec | Full RELRO, canary, NX, PIE, no RPATH/RUNPATH, FORTIFY yes (8 fortified / 24 fortifiable), 63.502 simbol |
| Copy `build/clipvid-template/*/out/clip` | **Byte-identik** — md5 `cc2a36e02a04216bb9c67523f16b51e1` (sama dengan `target/release/clip`) |

## 1. Linkage — FFmpeg statis, x264 dinamis, TIDAK ada subprocess ffmpeg

`ldd` (lengkap — hanya 5 baris):

```
linux-vdso.so.1
libx264.so.164 => /lib/x86_64-linux-gnu/libx264.so.164
libm.so.6, libgcc_s.so.1, libc.so.6, /lib64/ld-linux-x86-64.so.2
```

- **libav\* TIDAK muncul di `ldd`** — FFmpeg ter-link **statis** ke dalam binary. Bukti string: `a=tool:libavformat 63.1.103`, `FFmpeg v%d.%d.%d / libavcodec build: %d`, dan ribuan path sumber `libavcodec/*.c`, `libavformat/*.c`, `libswscale/*.h`. `Cargo.lock`: `ffmpeg-sys-fframes 9.0.0` (fork ffmpeg-sys-next; build FFmpeg 9.0 dari source, 51 menit cold di Fase 0).
- **x264 dinamis** — 16 simbol dinamis `x264_*` (`x264_encoder_open_164`, `x264_encoder_encode`, `x264_param_default_preset`, …). String `ff_libx264_encoder` / `ff_libx264rgb_encoder` ada di dalam FFmpeg statis, tapi implementasi x264-nya dari `.so` sistem. **Implikasi portabilitas:** binary tidak jalan di mesin tanpa `libx264.so.164` — padahal FFmpeg-nya sudah statis.
- **Tidak ada pemanggilan ffmpeg CLI.** String `ffmpeg` telanjang muncul tepat **1×** — di dalam konteks pesan error `libavformat/flvenc.c` (`-bsf:v %s_mp4toannexb … option with ffmpeg`), bukan nama executable. `ffprobe`: **0×**. Jadi decode/encode/mux seluruhnya in-process via libav\* — konsisten dengan RENCANA §2 butir 3 ("ffmpeg CLI tetap subprocess" adalah rencana untuk gates, bukan kondisi render saat ini).
- **ONNX: TIDAK ADA.** Grep `onnx|onnxruntime` → 0 hit nyata (satu-satunya yang cocok adalah false positive `short-term` yang mengandung `ort-`). Konsisten dengan RENCANA §4: ONNX baru rencana Fase 5c.
- **tiny-skia: ADA** — `tiny-skia-0.12.0` (path registry di strings + simbol `tiny_skia_path`, `usvgr`). Juga `rustybuzz` (text shaping), `resvg/usvg` (`usvgr`), `rav1e 0.8.1` + `ravif 0.13.0` + `av-scenechange 0.14.1` (lihat §3 — dead weight).

## 2. Ukuran section — `.text` didominasi kode C FFmpeg

`readelf -SW` (byte):

| Section | Ukuran | Keterangan |
|---|---|---|
| `.text` | **26.990.844 (25,75 MiB)** | kode |
| `.rodata` | 3.865.560 (3,69 MiB) | konstanta/tabel |
| `.data` | 270.344 | data writable |
| `.bss` | 8.339.540 (7,95 MiB) | NOBITS — **tidak menambah ukuran file**, tapi menambah RSS |
| `.symtab` + `.strtab` | 477.495 (0,46 MiB) | simbol (bisa di-strip) |
| `.gcc_except_table` | 337.360 | unwinding C++ (FFmpeg C) |
| `.eh_frame_hdr` | 230.124 | |

Klasifikasi **semua 61.185 simbol** `nm --size-sort` berdasarkan nama (total simbol terklasifikasi 37,4 MB — sisanya alignment/padding):

| Kategori | Byte | Simbol | Keterangan |
|---|---|---|---|
| `text-other` (C/asm, nama non-`ff_`/`av_`) | 13.938.278 | 14.063 | Mayoritas fungsi internal FFmpeg (`inter_pred_*`, `decode_frame`, `wtf_*`, `planarCopyWrapper`, `cfhd_decode`, `g723_1_decode_frame`, `vp8/vp9_decode_mb_row_*`, …) |
| `text-rust` (simbol `_R*`) | 8.619.860 | 12.469 | Semua kode Rust |
| `text-ffmpeg` (prefix `ff_`/`av_`/`sws_`/`swr_`) | 3.117.121 | 4.940 | API publik FFmpeg |
| `bss` | 8.334.504 | 729 | Tabel codec FFmpeg |
| `rodata-sym` | 2.390.265 | 6.342 | |
| `data-sym` | 1.007.368 | 4.586 | |

**Kesimpulan ukur:** kode C/FFmpeg ≈ **17,06 MB (~66% dari `.text`)**, kode Rust ≈ **8,62 MB (~33%)**. Binary 40 MB ini pada dasarnya adalah "satu FFmpeg statis lengkap + runtime Rust 8,6 MB".

Simbol `.text` terbesar (tunggal):

| Simbol | Byte | Asal |
|---|---|---|
| `planarCopyWrapper` | 168.782 | swscale |
| `inter_pred_scaled_16bpp` | 72.408 | FFmpeg (VVC/inter) |
| `inter_pred_scaled_8bpp` | 69.652 | FFmpeg |
| `wtf_44` | 69.814 | FFmpeg (VC-1/WMV?) |
| `inter_pred_8bpp` | 65.937 | FFmpeg |
| `inter_pred_16bpp` | 63.775 | FFmpeg |
| `adpcm_decode_frame` | 56.497 | FFmpeg (ADPCM — tidak pernah dipakai klip ini) |
| `vp8_decode_mb_row_no_filter` / `vp9_decode_block` | ~38–40 rb | FFmpeg (VP8/VP9 — tidak dipakai) |

Simbol `.bss` terbesar (tabel codec, menambah RSS, bukan ukuran file): `film_grain_db` 692.248 B, `tables_data` 616.848 B, `table_data.0` 524.288 B, `table_data` 514.400 + 467.712 B, `dv_vlc_map` 262.144 B, `ff_apv_decode_lut` 196.608 B.

## 3. Breakdown crate Rust — dead weight terukur ±2,9 MiB

Parse mangling v0 (`Cs<hash>_<len><crate>`) atas simbol Rust (total 8,71 MiB):

| Crate | MiB | Simbol | Dipakai render klip? |
|---|---|---|---|
| `rav1e` | **1,90** | 1.128 | **TIDAK** — encoder AV1, ditarik `ravif` via `image` (dukungan AVIF). Render klip hanya H.264 |
| `core` | 1,27 | 4.149 | ya (std core) |
| `alloc` | 0,55 | 1.469 | ya |
| `exr` | **0,53** | 209 | **TIDAK** — decoder OpenEXR, dari `image` default features |
| `usvgr` | 0,38 | 349 | ya (SVG) |
| `fframes` | 0,37 | 317 | ya (framework) |
| `image` | 0,28 | 603 | ya (PNG/JPEG media) |
| `std` | 0,26 | 642 | ya |
| `clap_builder` | 0,24 | 302 | ya (CLI) |
| `rustybuzz` | 0,24 | 286 | ya (teks) |
| `zune_jpeg` | 0,23 | 126 | ya (JPEG) |
| `serde_json` | 0,23 | 228 | ya (clip.json) |
| `image_webp` | **0,22** | 139 | **TIDAK** — decoder WebP, dari `image` default features |
| `tiny_skia` | 0,18 | 247 | ya (CPU rasterizer) |
| `ttf_parser` | 0,15 | 199 | ya (font) |
| `rayon` | 0,13 | 277 | ya (paralelisasi) |
| `clipvid` (kode sendiri) | **0,12** | 88 | ya — kode template sendiri hanya 0,12 MiB |
| `av_scenechange` | **0,11** | 135 | **TIDAK** — deteksi scene-change untuk AV1 |
| `tiff` | **0,10** | 163 | **TIDAK** — decoder TIFF, dari `image` default features |
| `png` | 0,10 | 159 | ya |
| `ravif` | **0,05** | 30 | **TIDAK** — encoder AVIF |
| `fframes_media` | 0,03 | 48 | ya |

**Dead weight Rust yang bisa dicopot tanpa mengubah satu piksel output: `rav1e` 1,90 + `exr` 0,53 + `image_webp` 0,22 + `av_scenechange` 0,11 + `tiff` 0,10 + `ravif` 0,05 ≈ 2,91 MiB (~11% dari `.text`, ~7% dari ukuran file).** Caranya: `image` dengan `default-features = false` + hanya format yang dipakai (png, jpeg, gif? — media klip: PNG + JPEG saja sejauh ini). Catatan: ini estimasi dari ukuran simbol, bukan hasil rebuild — angka final harus diukur dari rebuild.

Di sisi C, decoder yang **jelas tidak pernah dipakai** klip Motion Klip tapi ikut ter-link statis (simbolnya ada): VVC (`ff_vvc_*`), DCA/DTS (`ff_dca_*`), VP8/VP9, CFHD (`cfhd_decode`), G.723.1, ADPCM, APV (`ff_apv_decode_lut`), AV1 decode, dsb. Ukurannya tidak saya atribusikan per-decoder (simbol C tidak berlabel per-decoder secara rapi), tapi pola ini yang membuat 17 MB kode C — build FFmpeg yang di-slim (`--disable-decoders` kecuali h264/aac/png/pcm/… + `--disable-muxers/demuxers` kecuali mp4/mov/wav/image2) berpotensi memotong beberapa MB lagi. **Belum terukur — butuh rebuild untuk angka pasti.**

## 4. Profil build — tidak ada LTO / strip / codegen-units

`fase3-skill/template/Cargo.toml` (`[profile.release]`):

```toml
opt-level = 3
# (komentar: "Same posture as the fframes example templates: fast release rebuilds.")
```

**Tidak ada:** `lto`, `codegen-units = 1`, `strip = true`, `panic = "abort"`. `Cargo.lock`: 278 crate. Features fframes yang dipakai: `cli, captions, compile-time-svgtree, h264, libav-agree-gpl, build-portable`.

## 5. r2 (radare2 5.5.0) — info binary + fungsi render loop

**Catatan:** `r2 -A` (analisis penuh) **tidak selesai dalam 600 dtk** — dibunuh `timeout 600` tanpa output (binary 40 MB + VM berbeban; analisis r2 atas 61 ribu simbol memang berat). Yang di bawah ini didapat dari `r2 -qc 'i; ie'` (cepat, tanpa analisis) + `nm` (simbol lengkap — binary tidak di-strip, jadi daftar fungsi sudah tersedia tanpa disassembly).

`r2 -qc 'i'` (ringkas, terverifikasi sama dengan `readelf`/`checksec`):

```
file /tmp/re-a/clip | size 0x26783f0 | humansz 38.5M
format elf64 | type DYN (Shared object file) | arch x86 | bits 64
class ELF64 | endian little | machine AMD x86-64 | os linux
compiler GCC: (Ubuntu 13.3.0-6ubuntu2~24.04.1) 13.3.0 | lang c
canary true | nx true | pic true | relro full | rpath NONE
intrp /lib64/ld-linux-x86-64.so.2 | stripped false | lsyms true
[Entrypoints] vaddr=0x006ffd20 paddr=0x006fed20
```

Entry point `0x6ffd20` = `_start`; `main` di `0x6ffe50` (keduanya `T` di `nm`).

**Fungsi utama render loop (dari `nm`, nama mangling v0 — dibaca apa adanya):**

| Alamat | Fungsi (demangle manual dari mangling v0) | Peran |
|---|---|---|
| `0x70c840` | `clipvid::run_cli` (`T`) | Entry CLI template (dipanggil `main` di `src/bin/clip.rs`) |
| `0x8b3430` | `fframes::renderer::cli::Runner<ClipVideo, CpuRenderingBackend>::run_cli::run` | Menjalankan subcommand CLI |
| `0x8ad200` | `…Runner…::run_cli::execute` | Eksekusi perintah render |
| `0x83f210` | `fframes::renderer::renderer::render<CpuRenderingBackend, ClipVideo>` | Render loop utama (CPU backend) |
| `0x83ee80` | `…CpuRenderingBackend::render_backend…` (memakai `std::thread::scoped::scope`) | Render per-frame multi-thread |
| `0x867e80` | `fframes::renderer::frame_guard::render_frame_guarded<ClipVideo>` | Pembungkus render_frame + pelaporan panic per-frame |
| `0x867050` | `…CpuRenderingBackend…` via `std::thread::spawn_unchecked` | Spawn thread worker render |
| — | `fframes::renderer::segment_writer::SegmentWriter`, `encoder_frame::EncoderFrame`, `cpu::CpuEncoderFrameRenderer` | Penulis segmen paralel + frame encoder |
| `0x7d9b40` | `rav1e::encoder::encode_frame` | **Dead code** — encoder AV1, tidak pernah dipanggil jalur H.264 (mendukung §3) |

**Pemakaian thread (simbol):** `rayon` 872 simbol + `rayon_core::registry::WorkerThread` + `crossbeam_epoch` + `parking_lot` — thread pool rayon dipakai render CPU + rav1e (lagi-lagi AV1). Tidak ada `tokio` (0 simbol). Tidak ada full disassembly yang dijalankan — tidak diperlukan untuk pertanyaan tugas ini, dan `r2 -A` 600 dtk tidak selesai.

## 6. Thread + format piksel (dari simbol + sumber fframes)

- **Threading render:** `rayon` ada (872 simbol `rayon*`, `crossbeam` 114, `tokio` **0**). `fframes/src/renderer/cpu.rs:41-44`: jumlah thread render default = `rayon::current_num_threads()` (di VM ini = 4 logical core). `render_frame` jalan sekali per frame di beberapa thread (AGENTS.md fframes §3).
- **Threading encoder:** segmen ≤1 detik di-encode paralel, tiap segmen default 1 thread codec (`encoder.rs`: "Intermediate segments encode in parallel and default to one codec thread each. Override this with `("threads", "N")`"). Template **tidak meng-override** `EncoderOptions` (grep `preset|threads|EncoderOptions|codec_params` di `template/src/` = 0 hasil relevan) → berlaku default fframes.
- **Encoder default (template tidak mengubah):** `preferred_encoder: None` (dipilih dari ekstensi → libx264 untuk .mp4), `pixel_format: yuv420p`, `color_matrix: Bt601` (default), `gop_size: 24`, `codec_params: None` → **preset x264 default (medium)**, tanpa CRF eksplisit. Terverifikasi di output (§7): `color_space=smpte170m`.
- **Konversi RGBA → yuv420p: skalar di x86_64.** `fframes/src/renderer/pix_fmt.rs`: `fill_yuv420_from_rgba_pixmap_accelerated` versi SIMD hanya `#[cfg(target_feature = "neon")]` (ARM). Di x86_64, versi non-NEON memanggil `fill_yuv420_from_rgba_pixmap_base` — loop per-piksel skalar (2.073.600 piksel/frame @1080×1920, chroma di-subsample 2×2 dari piksel genap saja). Tidak ada path SSE2/AVX2. Ini hot path per-frame yang belum dioptimasi di arsitektur ini.
- **Matriks warna:** default `YuvMatrix::Bt601` (bobot Y `66/129/25`, limited range 16–235). Output ter-tag `smpte170m` — konsisten dengan yang dirender, tapi **bukan** Bt709 yang biasa diasumsikan untuk HD. Bukan bug (player decode sesuai tag; gates G7 memakai PIL `convert("L")` = 601 juga), tapi keputusan yang patut dicatat: bila suatu hari pindah ke Bt709, angka G7 akan bergeser.
- **Rangkaian render → encode:** tiny-skia rasterisasi RGBA → konversi skalar ke yuv420p → libx264 (dinamis) → mux MP4 via libavformat statis (tag `Lavf63.1.103` di output). Audio: decode in-process (libavcodec statis), mix di Rust, encode AAC.

## 7. Profiling — SATU smoke render 180f (terukur, dengan catatan beban)

Perintah (persis dari `fase3-skill/SKILL.md` §5):

```
clip --spec examples/nyolong/clip.json render 0..180 -o /tmp/re-a/out/smoke180.mp4
```

`/usr/bin/time` **tidak ada** di VM ini → ukur dengan Python (`subprocess` + `resource.getrusage(RUSAGE_CHILDREN)`).

| Metrik | Nilai terukur | Baseline Fase 3 (LAPORAN_FASE3 §5.3) |
|---|---|---|
| Exit code | 0 | — |
| Wall time total | **141,2 dtk** | — |
| Waktu render internal (laporan clip) | **84,0 dtk** (180f → **0,467 dtk/frame**) | `0..240` → 82,8 dtk (0,345 dtk/frame); `640..700` → 32,3 dtk (0,538 dtk/frame) |
| Sisa wall time di luar render (startup + persiapan media + encode audio) | **≈57 dtk (~40% wall time)** | tidak dilaporkan terpisah |
| Max RSS (anak) | **3.597,8 MB** | tidak diukur |
| Output | `smoke180.mp4`, 2.854.149 B, md5 `7701be81785d738145214fc7349b937c` | — |

Verifikasi output (`ffprobe`): `h264, 1080×1920, 60fps, 180 frame, 3,00 dtk, yuv420p, color_space=smpte170m, 7.393.581 bps video; aac 44,1 kHz stereo 200 kbps; encoder Lavf63.1.103`. Log progres clip: `frames 18/180 (10%) 14,3s` → `180/180 (100%) 83,7s` → `encoding audio` → `wrote … in 84.0s`.

**⚠️ Catatan kejujuran pengukuran:** angka ini diukur **di bawah beban bersamaan** — saat render saya jalan, VM juga menjalankan: (1) render probe subagent RE lain (`clip … render 0..120`, PID 170259), (2) `r2 -A` atas binary ini (PID 165916, ~35% CPU), (3) `run_gates.py` subagent lain. Load average saat itu 2,68–4,96 di 4 vCPU. Jadi **0,467 dtk/frame lebih lambat dari baseline Fase 3 (0,345) kemungkinan besar karena kontaminasi beban, bukan karena binary melambat** — jangan dikutip sebagai regresi. Yang tetap valid sebagai temuan: (a) max RSS 3,6 GB untuk render 3 detik, (b) ~57 dtk wall time di luar render 84 dtk, (c) output valid 180f. Untuk angka dtk/frame yang bersih, ulangi render saat CPU sepi.

**Tidak diukur:** render penuh 280+ dtk (dilarang tugas ini); breakdown CPU per-fase (rasterisasi vs konversi YUV vs x264) — butuh `perf` (belum dicoba).

## 8. Simpulan — apa yang BISA dioptimasi di engine-nya sendiri

Diurutkan dari yang paling murah/aman ke yang butuh rebuild + uji parity. Semua rekomendasi punya bukti angka di atas; tidak ada yang mengubah piksel output bila dilakukan benar (kecuali butir 5, yang memang mengubah preset).

1. **Copot format `image` yang tidak dipakai (murah, tanpa risiko piksel).** `image` dengan `default-features = false` + hanya `png` + `jpeg`: menghapus `rav1e` (~1,90 MiB), `exr` (0,53), `image-webp` (0,22), `tiff` (0,10), `ravif` + `av-scenechange` (0,16) ≈ **±2,9 MiB teks Rust**. Bukti: §3. Satu-satunya risiko: media klip yang suatu hari memakai WebP/AVIF/TIFF/EXR — tidak ada di media saat ini (PNG/JPEG/WAV/MP4).
2. **Aktifkan LTO + `codegen-units = 1` + `strip = true` (murah, ukur ulang).** Profil release saat ini hanya `opt-level = 3` (§4). LTO lintas-crate memungkinkan LLVM membuang kode Rust yang tak terjangkau; strip menghapus 0,46 MiB `.symtab`/`.strtab` (kecil, tapi gratis — dengan catatan: simbol berguna untuk RE/debug; simpan binary ber-simbol sebagai artefak terpisah bila di-strip). Ekspektasi: beberapa ratus KB–1 MB; **harus diukur dari rebuild**, jangan diklaim sebelum itu.
3. **Slim build FFmpeg statis (sedang, butuh rebuild + uji parity).** 17 MB kode C, mayoritas decoder/demuxer/muxer yang tidak pernah dipakai klip ini (VVC, DCA, VP8/VP9, CFHD, G.723.1, ADPCM, APV, … — §2). Build dengan `--disable-decoders`/`--disable-demuxers`/`--disable-muxers` kecuali yang dipakai (h264, aac, png, pcm/wav, mp3?; mp4/mov, wav, image2; swscale saja) + `--disable-filters` kecuali yang dipakai. Potensi: beberapa MB. Risiko: decoder yang ternyata dipakai diam-diam (mis. png di dalam mp4? tidak — tapi verifikasi dengan render penuh + gates 11/11 sesudah rebuild). Ini satu-satunya optimasi ukuran yang besar; butir 1–2 hanya ~3 MB.
4. **Konversi RGBA→yuv420p pakai SIMD x86_64 atau libswscale (sedang, hot path nyata).** Saat ini loop skalar per-piksel 2,07 juta px/frame (§6). Opsi: (a) port pola NEON yang sudah ada ke SSE2/AVX2 (fframes upstream mungkin sudah punya — cek versi fframes lebih baru dulu); (b) pakai `sws_scale` dari libswscale yang sudah ter-link statis (tapi matriks/rounding harus sama persis dengan `pix_fmt.rs` — Bt601, floor chroma — kalau tidak, piksel bergeser dan gates G7 berubah; uji parity frame-by-frame wajib); (c) paralelkan konversi dengan rayon per-baris. Keuntungan: bagian dari 0,35–0,47 dtk/frame; besarnya belum terukur (butuh `perf`).
5. **Encoder: pertimbangkan preset + thread (murah, tapi mengubah output — butuh keputusan Boss).** Default saat ini: preset x264 medium, segmen ≤1 dtk paralel @1 thread. Untuk smoke/draft sudah ada `--draft` (preset fastest). Untuk final, `veryfast` akan memangkas waktu encode secara signifikan dengan biaya ukuran/bitrate — tapi itu trade-off kualitas vs kecepatan yang hanya Boss yang putuskan; **jangan diubah diam-diam**.
6. **Selidiki max RSS 3,6 GB untuk render 3 detik (temuan profiling, bukan teori).** Satu frame RGBA 1080×1920 = 8,3 MB; 180 frame sekaligus pun baru 1,5 GB. Ada ~2 GB lain: buffer segmen paralel × frame yang di-buffer + cache decoder VOD + pixmap tiny-skia. Di VM 7,7 GB yang dipakai bersama agen lain, ini bottleneck praktis. Opsi: kurangi paralelisme segmen, streaming frame ke encoder tanpa menahan semuanya, atau batasi cache decoder. Butuh profiling memori lanjutan (bukan bagian tugas ini).
7. **Selidiki ~57 dtk startup/persiapan (temuan profiling).** Untuk smoke 3 detik, 40% wall time bukan render. Kandidat: load + decode semua audio (BGM/SFX/voice) di muka, probe/seek VOD, registrasi font, page-in binary 40 MB. Bila media di-load malas (lazy), smoke iteration jauh lebih cepat. Butuh breakdown waktu startup (log `--json` per-tahap atau `strace -c`).
8. **Statiskan x264 atau bundle `.so`-nya (portabilitas, bukan kecepatan).** Binary saat ini gagal jalan di mesin tanpa `libx264.so.164` sistem, padahal FFmpeg-nya sudah statis (§1). Opsi: build x264 statis ke dalam FFmpeg, atau kirim `.so` bersama binary. Risiko kecil, manfaat: binary benar-benar mandiri.
9. **Yang TIDAK direkomendasikan:** (a) ganti matriks warna Bt601 → Bt709 demi "standar HD" — akan menggeser angka G7 dan konsistensi dengan gates (PIL 601); (b) copot `tiny-skia`/`usvgr`/`rustybuzz` — itu inti renderer; (c) klaim optimasi ukuran dari strip simbol sebagai kemenangan besar — hanya 0,46 MB dari 40 MB.

### Angka kunci (ringkas)

- Binary 40.338.416 B; `.text` 25,75 MiB (FFmpeg C ~66% / Rust ~33%); `.bss` 7,95 MiB (tidak di file).
- Dead weight Rust terukur ±2,9 MiB (dominan `rav1e` 1,90 MiB — AV1, tidak pernah dipakai).
- Profil release: hanya `opt-level = 3` (tanpa LTO/strip/codegen-units).
- Render 180f: wall 141,2 dtk, render internal 84,0 dtk (0,467 dtk/f — terkontaminasi beban bersamaan), max RSS 3,60 GB, output valid 180f yuv420p smpte170m.
- ONNX: tidak ada. Subprocess ffmpeg: tidak ada. x264: dinamis (`libx264.so.164`).

## Lampiran — perintah yang dijalankan (reproduksibilitas)

```bash
cp <binary> /tmp/re-a/clip   # triage di COPY; sha256 copy = asli
sha256sum /tmp/re-a/clip; file /tmp/re-a/clip; ldd /tmp/re-a/clip
/usr/bin/checksec --file=/tmp/re-a/clip
readelf -SW /tmp/re-a/clip; readelf -lW /tmp/re-a/clip
nm --size-sort /tmp/re-a/clip | tail -40        # simbol terbesar
nm -D /tmp/re-a/clip | grep -i x264            # simbol dinamis x264
strings -a -n 6 /tmp/re-a/clip | grep -iE 'libavcodec|libavformat|onnx|libx264|tiny.?skia|fframes'
# klasifikasi ukuran simbol + breakdown crate: python3 (parse nm, regex mangling v0)
timeout 600 r2 -A -qc 'i; aflq' /tmp/re-a/clip  # lihat §5
python3 -c '...subprocess.run([clip, --spec, examples/nyolong/clip.json, render, 0..180, -o, /tmp/re-a/out/smoke180.mp4])...'
ffprobe -v error -show_format -show_streams /tmp/re-a/out/smoke180.mp4
```
