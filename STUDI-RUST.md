# STUDI RUST MENDALAM untuk ClipVid

**Tanggal:** 5 Des 2026 · **Sifat:** riset + catatan saja — TIDAK ada kode diubah, TIDAK ada push GitHub, TIDAK ada kontak Boss.
**Perintah:** Boss 5 Des 15:18 WIB (loop stabilitas otonom ClipVid) — selipkan riset sistem terkait + pelajari sistem Rust dengan teliti.
**Status saat ditulis:** Fase 5a SELESAI + GO (Boss setuju lanjut 5b 5 Des 15:16 WIB); agen 5b sedang jalan paralel. Studi ini TIDAK boleh dipakai untuk mengubah arah 5b yang sedang jalan — ia bekal untuk keputusan berikutnya.

## Konvensi bukti

- **FAKTA** = dibaca langsung dari sumber (file kode / temuan RE / docs.rs) — sumber dicantumkan.
- **INFERENSI** = kesimpulan dari fakta, ditandai eksplisit; jangan dikutip sebagai fakta.
- **Belum diuji** = butuh spike sebelum dipakai sebagai dasar keputusan.

### Sumber yang dibaca (semua lokal, 5 Des 2026)

| Sumber | Isi yang dipakai |
|---|---|
| `super-engine-rust/RENCANA-FASE5-FULL-RUST.md` (§3.1, §4.1, §6, §8, §11) | Rencana Fase 5 + revisi RE + backlog fork L3/L8 + keputusan Boss Q1–Q7 |
| `fase3-skill/template/src/lib.rs` | `ClipVideo`, `render_frame`, `run_cli`, EncoderOptions L1/L2 |
| `fase3-skill/template/src/components.rs` | `SegmentScene`, `render_captions_v5()`, `image_at_width` (L4 direvert) |
| `fase5a-wrapper/src/wrapper.rs` (968 baris) | `clip gates` / `clip thumbnail`, `reports_match`, normalisasi volatil |
| `fase2-gates/gates/common.py` | `butter`/`sosfiltfilt`, `wav_corr`, `xcorr_lag`, `onset_rise`, `frame_luma`, `extract_frames` |
| `fase5-re-analysis/findings-b-onnx.md` | ONNX: u2net / Real-ESRGAN / GFPGAN / RetinaFace / ParseNet |
| `fase5-re-analysis/findings-c-gates.md` | Profiling gates: 27 invokasi ffmpeg, margin tiap gate, urutan port |
| `fase5-re-analysis/findings-d-fframes.md` | Internals fframes: L1–L12 |
| `~/workspace/fframes-analysis/fframes/src/audio_data.rs` | `AudioData::Lazy` |
| `~/workspace/fframes-analysis/fframes/src/renderer/encoder_frame.rs` | Jalur konversi RGBA→YUV420 |
| `~/workspace/fframes-analysis/fframes/src/renderer/pix_fmt.rs` | `YuvMatrix` Bt601/Bt709, `fill_yuv420_from_rgba_pixmap_*` |
| `~/workspace/fframes-analysis/fframes/src/scenes.rs` | `Overlap`, `to_frames`, `SceneInfo` |
| `~/workspace/fframes-analysis/fframes/src/audio_mix.rs` | `duck_db`, raised-cosine, `depth_db` |
| `~/workspace/fframes-analysis/fframes/src/renderer/media_directory.rs` | `process_media_source_with_options`, `decode_video_audio` |
| `~/workspace/fframes-analysis/fframes-media/src/audio_decoder.rs` | `decode_all_channels()` |
| `~/workspace/fframes-analysis/AGENTS.md` | Pedoman upstream: `render_frame` per frame, tanpa panic/I/O/alokasi berat |
| `fase3-skill/template/Cargo.toml` + `fase5a-wrapper/Cargo.toml` | Deps + `[profile.release]` |
| docs.rs / crates.io (web, 5 Des 2026) | `image` 0.25.10, `ort` 1.16.3 vs 2.0.0-rc.15, `ebur128` 0.1.5, `symphonia` |

---

## 1. Ringkasan eksekutif — 10 hal yang paling penting

1. **Jalur frame ClipVid adalah jalur alokasi-per-frame.** `render_frame` membangun seluruh pohon SVG per frame (lib.rs). Satu frame RGBA 1080×1920 = **8.294.400 byte (~7,9 MiB)**; copy per frame di 60 fps = ~475 MB/dtk trafik memori sia-sia. Aturan #1: jangan pernah `.to_vec()`/`.clone()` buffer frame di jalur panas; pakai referensi, `Cow`, dan precompute di konstruktor.
2. **Panic di render panjang = seluruh render mati.** `render_frame` jalan di beberapa thread; upstream melarang panic/I/O/alokasi berat di sana (AGENTS.md fframes). Semua kegagalan di jalur render harus `Result`, bukan `panic!`/`unwrap()`.
3. **LTO adalah jebakan yang sudah dua kali menggigit.** Fase 5e: `lto="fat"` di `fase5e/Cargo.toml` ternyata masih HIDUP walau laporan bilang "dibatalkan" — binary higiene 27,5 MB hampir pasti dibangun dengan LTO aktif. Template yang benar: `opt-level = 3`, **tanpa LTO**, tanpa `codegen-units=1` (komentar larangan ada di `template/Cargo.toml`). Jangan aktifkan sebelum masalah chown tarball + nasm teratasi permanen.
4. **Port gates ke Rust TIDAK akan mempercepat suite.** FAKTA (findings-c): satu run Nyolong = 177 dtk, Python murni **3,6 dtk (2%)**, ~90% dinding = ffmpeg (27 invokasi). Satu-satunya tuas kecepatan yang terbukti = restrukturisasi ekstraksi (27 invokasi → 1 gabungan). Jangan jual 5b sebagai "lebih cepat" — jual sebagai "satu binary + parity".
5. **Tiga angka yang menentukan GO/NO-GO 5b sudah diketahui, dan semuanya tipis.** Nenek G4 corr0 **0,903 vs ambang 0,9 (margin 0,003)** — paling tipis di suite; G1 Faaah #3 **1,26–1,27 vs 1,25**; G7 Nyolong f700 vs_vod **12,00 = tepat di ambang 12**. Port yang menggeser angka 0,004 saja bisa membalik verdict. Karena itu urutan port = G6 → G3 → G10 → G8 → G6b → G9 → G5 → G2 → G7 → G1 → G4 TERAKHIR, dan G4 dikunci dengan pasangan (render + spec) yang sama.
6. **Luma PIL ≠ luma crate `image`.** `common.py: frame_luma` memakai PIL `convert("L")` = **Rec.601** (0,299/0,587/0,114). `image::to_luma8()` memakai **Rec.709** (0,2126/0,7152/0,0722 — terkonfirmasi docs.rs `image` 0.25.10). Luma HARUS dihitung manual dengan bobot 601 — jangan panggil `to_luma8()`/`grayscale()` di gate mana pun.
7. **SOS scipy tidak punya padanan crate yang terjamin bit-identik.** `band()`/`lowpass()` memakai `scipy.signal.butter(4, …, output="sos")` + `sosfiltfilt`. Tidak ada crate yang terbukti menghasilkan koefisien SOS yang sama bit-per-bit. Solusi yang sudah diputuskan di rencana §3.1: **bake koefisien SOS ke dalam spec JSON** — jangan hitung ulang di Rust.
8. **Preload audio ~2,5 GB adalah perilaku default, bukan bug acak.** `process_media_source_with_options` (media_directory.rs) — untuk tiap mp4, bila `decode_video_audio` (default `true`), memanggil `PreloadedAudioData::decode_raw_file_stereo(None, path)`; `audio_decoder.rs: decode_all_channels()` mendekode **SELURUH file** ke `Vec<f32>` per kanal. VOD 110 menit → ~2,5 GB. `AudioData::Lazy` BUKAN streaming — ia mengembalikan 0/kosong/`None` di semua tempat ("tidak ada data", bukan "data malas"). Lihat §4.1 untuk opsi fork/upstream + workaround sisi ClipVid yang tidak butuh fork.
9. **Konversi RGBA→YUV420 di x86 adalah skalar — dan ada jalur sws_scale yang belum dipetakan.** `pix_fmt.rs`: `fill_yuv420_from_rgba_pixmap_accelerated` hanya NEON (`#[cfg(target_feature = "neon")]`, blok 8 piksel, `ld4`/`umull`/`addhn`); di non-NEON ia hanya memanggil fungsi skalar. `encoder_frame.rs` punya jalur `FrameFormatConvertor` sws_scale — **kapan jalur itu dipakai vs jalur skalar belum dipetakan** (pertanyaan terbuka §6, E-1). Jangan klaim "L8 butuh SIMD tulisan tangan" sebelum menjawab itu.
10. **GFPGAN adalah modul thumbnail tersulit — dan dua koreksi RE mengubah rencananya.** (a) `weight=0.5` adalah **NO-OP** (ditelan `**kwargs` di gfpgan 1.3.8) — jangan tulis kode blend di Rust. (b) PyTorch GFPGAN **non-deterministik antar-run** (PSNR 54,80 dB); baseline parity HARUS `randomize_noise=False` (bit-identik, terbukti). Plus: RetinaFace + ParseNet adalah **dua model tambahan** (109 + 85 MB) yang tidak disebut di rencana awal — GFPGAN Rust butuh 3 model, bukan 1.

---

## 2. (a) Konsep Rust yang paling berpengaruh ke ClipVid

### 2.1 Ownership / borrowing di jalur frame — aturan praktis

**FAKTA (lib.rs):** `ClipVideo::render_frame(frame, ctx) -> Svgr` dipanggil sekali per frame; `SegmentScene` menyimpan `gameplay: Clip::new(vod_file, …)` dan `facecam: Clip::new(vod_file, …)` — SATU decoder dipakai bersama lewat `decoder_key()` + cache konversi `(pts, options)` yang sama (findings-d). Hampir semua elemen yang digambar menginterpolasi `{…}` sehingga cache subtree statis upstream nyaris tidak terpakai oleh ClipVid.

**Aturan yang diturunkan:**

| Pola | Penilaian | Alasan |
|---|---|---|
| `&[u8]` / `&[f32]` slice ke buffer yang sudah ada | ✅ WAJIB di jalur panas | Tanpa copy; borrow checker menjamin buffer hidup selama frame diproses |
| `Cow<'_, [u8]>` untuk buffer yang kadang perlu dimiliki | ✅ untuk 5b/5c | Kasus: frame hasil decode ffmpeg (dipinjam) vs frame hasil resize (dimiliki). `Cow::Borrowed` di jalur umum, `Cow::Owned` hanya bila transformasi menulis |
| `.to_vec()` / `.clone()` pada RGBA 8,3 MB/frame | ❌ DILARANG di `render_frame` dan di gate per-frame | 1014 frame Nyolong × 8,3 MB = 8,4 GB copy per render bila sekali copy/frame; dua kali copy = 16,8 GB |
| `Arc<Vec<f32>>` untuk audio yang dipakai banyak gate | ✅ | Audio render ~17 dtk × 48 kHz × 2 kanal × 4 byte ≈ 6,5 MB — murah di-clone sebagai `Arc`, mahal sebagai `Vec` copy |
| `OnceLock` / `LazyLock` untuk tabel statis (koefisien SOS, bobot YUV, template caption) | ✅ (pola upstream) | Dihitung sekali, dibagikan ke semua thread tanpa `Mutex` per frame |

**INFERENSI:** pola `render_frame` fframes (pohon SVG dibangun per frame) berarti ClipVid sudah membayar alokasi pohon per frame; menambah copy buffer piksel di atasnya adalah tempat paling mudah memboroskan 2–3× waktu render. Audit alokasi per frame (mis. dengan `dhat`/`tracy`, atau sekadar menghitung `Vec::new` di `render_frame` + komponen) adalah spike murah sebelum 5b menyentuh gate video (G6/G6b/G7/G9).

### 2.2 Zero-copy — apa yang benar-benar bisa zero-copy, apa yang tidak

- **BISA zero-copy:** membaca frame PNG hasil ekstraksi ffmpeg (`image::open` → buffer → slice piksel tanpa copy ulang); membaca WAV/f32le hasil decode ffmpeg (baca byte → `bytemuck::cast_slice` ke `&[f32]` — tanpa crate audio sama sekali); meneruskan `&[u8]` mask u2net ke komposit.
- **TIDAK BISA zero-copy (dan jangan dipaksakan):** resize (Lanczos menulis buffer baru — tidak ada jalan keluar, yang ada hanya "alokasi sekali, pakai ulang buffer kerja"); konversi RGBA→YUV420 (menulis plane baru — kecuali bila encoder menerima RGBA langsung, tidak di jalur ini); `sosfiltfilt` (filter forward-backward menulis dua pass — buffer kerja 2× panjang sinyal, alokasikan sekali per gate, bukan per window).
- **Buffer kerja yang dipakai ulang (reusable scratch):** pola yang benar untuk 5b — `struct GateScratch { luma: Vec<f32>, band: Vec<f32>, … }` dibuat sekali per run gate, `clear()` + isi ulang per frame/window. Ini menghilangkan hampir semua alokasi per-frame di gate tanpa `unsafe`.

### 2.3 Error handling — Result vs panic di render panjang

**FAKTA (upstream AGENTS.md):** "`render_frame` runs once per frame on several threads — no panics, no I/O, no heavy allocation; precompute in constructor."

**Aturan untuk ClipVid:**

- Di `render_frame` dan komponen: **tidak ada `unwrap()`/`expect()` pada data yang berasal dari file/spec** (VTT hilang, frame di luar rentang, font tidak ketemu). Kembalikan `Err` yang diteruskan ke `run_cli` → `ExitCode` bukan-nol + pesan yang menyebut file + frame. Panic di satu thread render = seluruh proses mati di tengah render 300–600 dtk — biaya kegagalan paling mahal di sistem ini.
- `unwrap()` hanya boleh pada invarian yang dibuktikan oleh konstruktor (mis. `OnceLock::get()` setelah `set()` di konstruktor yang sama) — dan harus ada komentar yang menyebut pembuktiannya.
- Di `clip gates` (5a, sudah jadi): pola `Result<T, String>` + `ExitCode` sudah benar (wrapper.rs: `run_gates`/`run_thumbnail` mengembalikan `ExitCode`). Pertahankan pola yang sama di 5b — jangan ganti ke `anyhow` di tengah jalan hanya karena "lebih nyaman" (konsistensi > kenyamanan; `anyhow` menambah dependensi + mengubah format pesan error yang sudah dipakai `reports_match`).
- **Fail-fast sebelum kerja berat** (sudah dipraktikkan 5a: 6 kasus fail-fast, semua exit 2 sebelum kerja): validasi spec + keberadaan file model/asset di awal, SEBELUM render/gate yang makan menit. Ini aturan, bukan gaya.

### 2.4 FFI + build script — ffmpeg-sys dan link x264

**FAKTA (dari 5e + promosi + 5a):**

- `fframes` memakai `ffmpeg-sys-fframes` 9.0.0 dengan **prebuilt tarball**; build script-nya gagal `chown` karena VM memblokir syscall `chown` bahkan untuk root. Patch yang dipakai: `--no-same-owner` di `~/.cargo/registry/…/ffmpeg-sys-fframes-9.0.0/build_prebuilt.rs`.
- **Pelajaran keras (5e): mengedit source registry TIDAK memicu recompile build script** — harus `rm -rf target/release/build/ffmpeg-sys-fframes` untuk memaksa. Patch hilang bila source crate diekstrak ulang.
- **x264 dinamis, bukan statis:** `ldd` pada binary `clip` hanya menunjukkan `libx264.so.164` (findings-a). Prebuilt `libavcodec.a` butuh `x264_encoder_open_163`; Ubuntu noble hanya punya 164 → dipasang `libx264-163` dari mantic.deb (`dpkg -i`); `.deb` disimpan persisten di `~/workspace/tools/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb`; `scripts/ensure-libx264.sh` sudah diperbarui ke .163 — **JANGAN kembalikan ke .164**.
- Toolchain apt (nasm/yasm/clang + libx264-163) **hilang 3×** dalam ~2 hari (5e, promosi, 5a) — konsisten dengan reset image sistem. **Cek toolchain di awal setiap sesi** (`which nasm yasm clang; ls dist/lib; cargo --version`) sebelum build apa pun.

**Aturan untuk 5b/5c:**

- **Jangan `cargo clean` pada `CARGO_TARGET_DIR` bersama** (`fase0-trial/target`) — cold build ffmpeg 51 menit. Bersihkan hanya paket yang dibutuhkan (`cargo clean -p <paket>`).
- Dependensi baru 5b/5c (rustfft, ndarray, ebur128, hound, ort) adalah **crate Rust murni atau binding dinamis** — tidak ada yang menambah build script C berat, kecuali `ort` (lihat §3.3 soal `libonnxruntime`).
- Bila suatu saat `ort` butuh `libonnxruntime.so` dari sistem: pin jalurnya lewat `ORT_DYLIB_PATH` + catat SHA-256-nya, seperti model ONNX (keputusan Boss Q4: SHA-256 tercatat untuk model komunitas).

### 2.5 Profil release — pelajaran 5e soal LTO yang diam-diam hidup

**FAKTA (template/Cargo.toml + promosi 5e):**

```toml
[profile.release]
opt-level = 3
# LTO DILARANG (Fase 5e): lto="fat" + codegen-units=1 menginvalidasi
# fingerprint build script ffmpeg-sys-fframes -> re-run -> tarball
# prebuilt gagal chown -> fallback compile-from-source -> configure gagal.
```

- Binary template **40.338.680 → 29.244.232 B (−27,5%)** hanya dari `image` `default-features = false` (di `Cargo.toml` fframes yang dipakai bersama) — tanpa LTO. Binary higiene 5e 27,5 MB hampir pasti dibangun DENGAN LTO aktif karena `fase5e/Cargo.toml` masih memuat `lto="fat"` yang hidup.
- `strip` terverifikasi pada salinan (−11,6%) tapi TIDAK diterapkan ke binary produksi — strip simbol menyulitkan debug render yang gagal di tengah jalan; keputusan strip ditunda sampai sistem stabil (loop Boss 15:18: stabilitas dulu, optimasi ukuran belakangan).
- `codegen-units = 1` + LTO juga memperlambat build secara drastis (build paralel hilang) — di VM 4 vCPU ini mahal.

**Aturan:** profil release ClipVid = `opt-level = 3`, tanpa LTO, tanpa `codegen-units = 1`, tanpa strip — sampai ada keputusan Boss yang mengubahnya. Bila ada yang mengusulkan LTO lagi, tunjuk ke baris ini + ke insiden 5e.

---

## 3. (b) Per crate — API, jebakan, dan yang masih harus di-spike

### 3.1 `image` 0.25.x — baca frame, luma, resize

**Versi terkonfirmasi:** `image` **0.25.10** adalah rilis terbaru di docs.rs (di-crawl 5 hari lalu, 5 Des 2026). Fframes sudah memakai `image` (itu sumber dead weight `rav1e` 1,90 MiB di §11 rencana — AV1 encoder yang tidak pernah dipakai jalur H.264).

**API yang dipakai 5b/5c:**

| Kebutuhan | API | Catatan |
|---|---|---|
| Buka PNG hasil ekstraksi | `image::open(path)` → `DynamicImage` | Sama seperti yang dipakai gates Python (`Image.open`) |
| Akses piksel mentah | `img.as_bytes()` / `img.to_rgb8().as_raw()` | Tanpa copy bila sudah `RgbImage` |
| Resize | `image::imageops::resize(&img, w, h, FilterType::Lanczos3)` | Lihat jebakan di bawah |
| Simpan PNG bukti | `img.save(path)` | Untuk spot-check / bukti gate |

**Jebakan yang SUDAH diketahui (FAKTA):**

1. **Luma Rec.709 vs Rec.601 (KRITIS).** `to_luma8()` / `imageops::grayscale()` memakai bobot **709** (0,2126 / 0,7152 / 0,0722). Gates memakai PIL `convert("L")` = **601** (0,299 / 0,587 / 0,114). Selisihnya bukan pembulatan — pada piksel merah murni selisih luma = 0,0864 × 255 ≈ **22 tingkat**. Semua gate luma (G6b, G7, G9) akan bergeser bila salah memakai `to_luma8()`. **Solusi: tulis `fn luma601(r,g,b) -> f32` sendiri** (3 perkalian + 2 tambah per piksel; SIMD-kan nanti bila perlu, lihat §4.2).
2. **Lanczos PIL ≠ Lanczos3 crate `image` (BELUM DIUKUR).** PIL `Image.LANCZOS` dan `imageops::Lanczos3` sama-sama kernel Lanczos a=3, tapi implementasi (dukungan tepi, presisi fixed-point vs float, urutan pass horizontal/vertikal) berbeda. Dampaknya di 3 tempat: resize input u2net ke 320, resize mask kembali, resize alpha 2×, plus `video_gates.py:34` (resize perbandingan G7). **Jangan tetapkan ambang IoU ≥ 0,999 sebelum mengukur drift ini** (findings-b §8 butir 4; rencana §4.3 sudah diperbaiki dengan catatan yang sama).
3. **Default features menarik `rav1e` (~1,90 MiB) + format yang tidak dipakai.** Sudah diperbaiki di 5e (`default-features = false` di `Cargo.toml` fframes bersama). Setiap crate baru yang bergantung pada `image` harus dicek `cargo tree -e features -i image` — jangan biarkan satu dependensi menyalakan kembali `rav1e`/`avif`.
4. **`image` di debug mode sangat lambat** (docs.rs: "some functions are very slow in debug mode"). Semua pengukuran waktu gate HARUS di `--release` — angka debug bukan bukti apa pun.

**Yang masih harus di-spike (sebelum 5b menyentuh G6b/G7/G9):**

- **S-1.1:** ukur `|luma601_manual − PIL convert("L")|` pada 100 frame nyata (target: 0 atau ≤ 1 tingkat akibat pembulatan u8); ukur `|to_luma8 − PIL|` sebagai kontrol negatif (harus terlihat selisih ~22 tingkat pada merah murni — bila tidak terlihat, berarti asumsi 709 salah dan harus dikoreksi).
- **S-1.2:** ukur drift resize: PIL LANCZOS vs `imageops::Lanczos3` pada 1 frame 1080×1920 → 320×320 dan kembali; laporkan mean|diff| + max|diff| + PSNR. Keputusan ambang IoU/PSNR diambil DARI angka ini, bukan sebaliknya.

### 3.2 `imageproc` — komposit + teks thumbnail (5c)

**Peran:** `imageproc` adalah pendamping `image` untuk operasi di atas piksel: `drawing` (garis, poligon, teks via `ab_glyph`), `geometric_transformations`, `contrast`, `gradients`, `filter`, `corners`, `integral_image`, `hough`, `morphology`.

**API yang relevan untuk 5c:** `drawing::draw_text_mut` (dengan `ab_glyph::FontRef`), `drawing::draw_filled_rect_mut`, `drawing::draw_polygon_mut`, `geometric_transformations::warp` / `rotate`, `contrast::equalize_histogram` (bila dibutuhkan).

**Jebakan yang SUDAH diketahui (FAKTA dari rencana §4.1 + RE):**

- **Teks Anton via `ab_glyph` ≠ metrik PIL.** PIL `ImageFont` (FreeType) dan `ab_glyph` (fontdue/rasterizer berbeda) menghasilkan metrik advance/kerning yang berbeda — teks thumbnail **praktis tidak mungkin pixel-identik** dengan builder Python. Ini zona non-parity yang sudah diterima di rencana: gerbang thumbnail 5c memakai SSIM ≥ 0,98 + aturan 1–48 yang terukur + **uji buta Boss** ("sama/lebih baik"), bukan md5.
- Builder thumbnail Python adalah **per-klip, bukan generik** (451 builder; `build_facecam_cut_arc` didefinisikan ulang di 59 builder; `FACE_T` TIDAK ADA di kode mana pun — yang ada `PUPIL_HD`/`LEFT`/`TOP`/`SCALE`). Port 5c harus memakai nama field yang benar-benar hidup di kode (`thumbnail.json` 5a sudah memakai nama yang benar — pakai itu sebagai acuan, bukan ringkasan lama).

**Spike:** **S-2.1:** render satu baris teks Anton ("NYOLONG", 80px, italic 12°) via `ab_glyph` vs PIL pada kanvas yang sama; ukur pergeseran bbox + PSNR. Bila geser > 2 px, teks thumbnail butuh penyesuaian offset manual per string — catat sebagai biaya tetap 5c.

### 3.3 `ort` — ONNX Runtime (5c; keputusan Boss Q5: 1.16.3 stabil)

**Keputusan Boss (5 Des 13:32, Q5): `ort` yang stabil 1.16.3, bukan RC.**

**Versi terkonfirmasi (docs.rs/crates.io, 5 Des 2026):**

| Versi | Tanggal | ORT yang dibungkus | Status |
|---|---|---|---|
| **1.16.3** | 2023-11-12 | ONNX Runtime 1.16 | Stabil terakhir 1.x — **pilihan Boss** |
| 2.0.0-rc.15 | 2026-10-19 | ONNX Runtime 1.20 (rc.9) / 1.31 (rc.15, API 31) | Release candidate — DITOLAK Boss untuk sekarang |

**Perbedaan API 1.x vs 2.x (FAKTA, docs.rs):**

- **1.16.3:** `ort::init()` sekali (environment global), lalu `SessionBuilder::new(&env)?.with_model_from_file(path)?`; `Session::run(vec![input_tensor])`.
- **2.0:** API berubah signifikan — `Session::builder(&environment)?`, **satu environment per proses, tidak bisa dibangun ulang setelah di-drop**; `ort::init().with_global_thread_pool().commit()` harus dipanggil sekali SEBELUM session pertama. Migrasi 1.x → 2.0 bukan ganti nomor versi — ada panduan migrasi resmi ("Migrating from v1.x to v2.0"). **Bila suatu saat pindah ke 2.0, anggarkan setengah hari hanya untuk migrasi API + uji ulang.**
- **1.16.3 memakai `ort-sys` 1.x; 2.0 memakai `ort-sys` 2.x.** Keduanya membungkus `libonnxruntime` dinamis — **bukan** statis. Jalur library ditentukan `ORT_DYLIB_PATH` atau feature `load-dynamic` (2.0).

**Jebakan yang SUDAH diketahui:**

1. **Kompatibilitas `libonnxruntime.so` 1.32.0 (yang dibundel onnxruntime 1.32.0 di `rembg-venv`) dengan binding `ort` belum terverifikasi** (findings-b §9; rencana §10). `ort` 1.16.3 mengharapkan ORT 1.16.x; `ort` 2.0 alpha.1 secara eksplisit panic bila `GetVersionString` minor < 16 dan memberi warning bila > 16. **Jangan asumsikan `.so` 1.32 bisa dipakai oleh binding 1.16.3** — spike S-3.1 wajib sebelum satu baris kode 5c ditulis.
2. **BFC Arena CPU mengalokasikan 19–53 GB alamat virtual pada inferensi pertama** (default ORT; dilaporkan pemakai `ort` 2.x — perilaku ini ada di ORT sendiri, berlaku juga untuk 1.x). Di VM 7,7 GiB ini bukan OOM langsung (virtual, bukan RSS) tapi membuat RSS tidak terprediksi + membingungkan monitoring. **Nonaktifkan arena untuk sesi CPU** (`SessionOptions` — di 1.x: `with_disable_cpu_mem_arena` / setara; cek nama pastinya di docs 1.16.3 saat spike).
3. **Threading memengaruhi bit-identik.** Skrip kerja mengeset `torch.set_num_threads(2)`; `ort` `intra_op_num_threads` juga mengubah urutan reduksi floating-point. **Kunci angka thread di gerbang parity** (rekomendasi: `intra_op_num_threads = 2`, sama dengan sisi Python) bila menuntut md5/PSNR-inf.
4. **RAM per model (FAKTA, findings-b):** u2net ~914 MiB, GFPGAN 512² ~1,65 GiB, Real-ESRGAN tile kecil ~628 MiB. Di VM 7,7 GiB, **ketiganya tidak boleh hidup bersamaan** — jadwalkan sekuensial (satu sesi ORT aktif dalam satu waktu; drop session sebelum memuat model berikutnya) atau ukur ulang dengan cermat.
5. **Opset 11 didukung kedua sisi** (u2net opset 11, IR 6) — inferensi, bukan bukti binding jalan (lihat butir 1).

**API yang dipakai 5c (1.16.3):** `Environment::builder().with_name("clipvid").build()`, `SessionBuilder::new(&env)?.with_optimization_level(GraphOptimizationLevel::Basic)?.with_intra_threads(2)?.with_model_from_file(path)?`, `Value::from_array(ndarray::Array4)` untuk input NCHW fp32, `session.run(...)` → ambil output pertama saja (u2net punya 7 output; rembg hanya memakai `ort_outs[0]`).

**Spike wajib sebelum 5c:** **S-3.1:** proyek Rust percobaan: `ort` 1.16.3 + `libonnxruntime.so` dari `rembg-venv` (1.32.0) → muat `u2net.onnx`, jalankan 1 inferensi 320×320. Hasil yang dicatat: jalan / gagal + pesan error persis + versi ORT yang dilaporkan `GetVersionString`. Bila gagal: coba (a) unduh `libonnxruntime` 1.16.x resmi, (b) `ort` 2.0.0-rc.15 sebagai pembanding — dan laporkan ke parent sebelum memutuskan.

### 3.4 `rustfft` + `ndarray` — korelasi & filter (5b: G4, G2, G5)

**`rustfft`:** FFT Radix-4 + Bluestein (untuk panjang non-pangkat-2) — API: `FftPlanner::new().plan_fft_forward(n)` → `process(&mut buffer)`. Deterministik single-thread untuk input yang sama (INFERENSI — FFT adalah algoritma tetap; verifikasi di spike S-4.1).

**`ndarray`:** array N-dimensi (`Array1/2/4`), dipakai `ort` sebagai format tensor I/O (feature `ndarray` di `ort` 1.x memakai `ndarray` 0.15; di `ort` 2.x memakai 0.16 — **perhatikan: versi `ndarray` yang dipakai `ort` 1.16.3 adalah 0.15, jangan paksa 0.16 di workspace yang sama tanpa mengecek konflik**).

**Pemakaian di 5b:**

| Gate | Operasi Python | Padanan Rust |
|---|---|---|
| G4 (onset + lag) | `xcorr_lag`: `np.fft.rfft` → kalikan konjugat → `irfft`; lag ±60 ms | `rustfft` (atau `realfft`, wrapper di atas `rustfft` khusus sinyal real — **lebih tepat**: `rfft`/`irfft` langsung, tanpa membuang setengah spektrum) |
| G4/G5 | `wav_corr`: korelasi Pearson per lag, step 48 sampel, span ±480 | Loop langsung atas slice `&[f32]` (murah: durasi kata pendek); atau FFT bila window panjang |
| G2/G5 | `band()`: `butter(4, [lo,hi], output="sos")` + `sosfiltfilt` | **SOS dibake dari scipy ke spec JSON** (keputusan §3.1); implementasi `sosfiltfilt` = forward-backward Direct Form II Transposed atas seksi-seksi — ~40 baris, tanpa crate DSP |
| G2 | `env()`: RMS per frame (SPF = 800 sampel/frame @48 kHz) | Loop `chunks_exact(SPF)` + `sum(x²).sqrt()` — tanpa crate |
| G3 | ebur128 / loudnorm | Lihat §3.5 — tetap ffmpeg subprocess untuk decode + ebur128 filter, ATAU crate `ebur128` (spike S-5.1) |

**Jebakan:**

- **`rustfft` tidak punya `rfft` bawaan** — untuk sinyal real, pakai crate **`realfft`** (membungkus `rustfft`, memakai simetri Hermite) atau tulis sendiri packing real→kompleks. Jangan pakai FFT kompleks penuh untuk sinyal real bila mengejar bit-parity dengan `rfft` numpy — hasilnya sama secara matematis, tapi urutan operasi floating-point berbeda → korelasi peak bisa bergeser 1 ulasan (lag step 48 sampel, toleransi G4 ±1 frame = 800 sampel — aman, tapi catat).
- **FFTW tidak ada di Rust tanpa FFI** — jangan cari crate `fftw`; `rustfft` adalah jawabannya.
- **ndarray tanpa BLAS** = operasi elemen-wise murni Rust (cukup untuk kebutuhan gate). Jangan aktifkan feature `blas` — menambah dependensi sistem (OpenBLAS) yang tidak ada di VM.

**Spike:** **S-4.1:** `xcorr_lag` Rust (`realfft`) vs numpy pada 3 pasang audio nyata (Nyolong G4); laporkan Δlag (ms) + Δpeak. **S-4.2:** `sosfiltfilt` Rust (koefisien bake dari scipy) vs `scipy.signal.sosfiltfilt` pada 1 detik audio; laporkan max|Δ| per sampel. Ambang terima: max|Δ| ≤ 1e-6 (f32) — bila lebih besar, cek urutan operasi (Direct Form II vs Transposed).

### 3.5 `ebur128` — ukur LUFS (5b: G3)

**Versi terkonfirmasi:** `ebur128` **0.1.5** (docs.rs; rilis 0.1.10 tercatat di lib.rs Okt 2024 — **catatan: nomor versi di docs.rs vs lib.rs berbeda; cek `cargo search ebur128` saat spike, jangan percaya salah satu**). Port Rust dari libebur128 C; klaim: hasil sama dengan library C + lolos semua tes EBU TECH 3341/3342.

**API (FAKTA, docs.rs 0.1.5):** `EbuR128::new(channels: u32, rate: u32, mode: Mode)`; `add_frames_f32(&mut self, frames: &[f32])` (juga `add_frames_i16/i32/f64`); `loudness_global()` (LUFS terintegrasi), `loudness_momentary()` (400 ms), `loudness_shortterm()` (3 dtk), `loudness_range()` (LRA), `true_peak(channel)` (dBTP); `Mode::I | Mode::LRA | Mode::TRUE_PEAK` — kombinasi yang dipakai meter referensi (lihat contoh `sonarithm_dsp` di hasil pencarian: persis kombinasi ini).

**Jebakan:**

- **Crate ini MENGUKUR, bukan menormalisasi.** `loudnorm` ffmpeg (yang dipakai render fframes) adalah filter normalisasi dua-pass; `ebur128` hanya memberi angka. G3 gate memakai **angka LUFS hasil ukur** — jadi crate ini kandidat pengganti `ffmpeg -af ebur128` untuk pengukuran, BUKAN pengganti `loudnorm` di render.
- **Angka `ebur128` crate vs filter `ebur128` ffmpeg: BELUM terbukti sama.** Keduanya mengimplementasikan BS.1770 yang sama (K-weighting, gating −70 LUFS absolut / −10 LU relatif, blok 400 ms) dan keduanya mengklaim lolos TECH 3341 — tapi implementasi filter (koefisien biquad per sample rate, pembulatan) bisa berbeda di digit ke-3/ke-4. Toleransi G3 di §3.1 adalah |ΔLUFS| ≤ 0,01 — **ketat**. Spike S-5.1 wajib.
- Mode `HISTOGRAM` vs mode standar: `loudness_global` tanpa `HISTOGRAM` memakai histori penuh (default `ULONG_MAX` ≈ 50 hari) — untuk klip 17–24 dtk tidak masalah; jangan set `set_max_window` kecuali mengukur window tertentu.

**Spike:** **S-5.1:** `ebur128` crate vs `ffmpeg -af ebur128=framelog=verbose` pada Nyolong 5e + Nenek v2 5e (angka acuan: −14,3 / −14,0 LUFS). Laporkan ΔLUFS + ΔTP. Bila |ΔLUFS| > 0,01: G3 tetap ffmpeg subprocess (keputusan rencana §3.1 sudah mengantisipasi ini — decode/ebur128/loudnorm/blackdetect TETAP subprocess).

### 3.6 `hound` — baca WAV (5b, pendukung)

**Peran:** `hound` membaca/menulis WAV (PCM i16/i24/i32/f32). API: `WavReader::open(path)?.spec()` + `samples::<i16>()` / `samples::<f32>()`.

**Catatan praktis:**

- Gates Python mendekode audio via **ffmpeg ke f32le mentah lewat pipe** (`np.frombuffer(r.stdout, dtype=np.float32)`) — bukan via file WAV. Di Rust, padanan paling setia adalah **tetap ffmpeg subprocess → baca stdout → `bytemuck::cast_slice::<u8, f32>`** — tanpa `hound` sama sekali. `hound` hanya dibutuhkan bila 5b memutuskan menulis file WAV intermediate (mis. untuk debug gate atau untuk `ebur128` crate yang menerima slice — tetap tidak butuh file).
- **Jangan pakai `hound` untuk membaca mp3/aac/m4a** — ia HANYA WAV. Bila ada yang mengusulkan "pakai hound untuk decode audio", itu salah alat.

### 3.7 `symphonia` — KENAPA DITOLAK untuk decode audit

**Keputusan: decode audit TETAP ffmpeg subprocess. `symphonia` TIDAK dipakai untuk decode audit.** Alasan-alasan berikut semuanya FAKTA (sumber: rencana §3.1 + temuan RE + dokumentasi publik yang dicek 5 Des 2026):

1. **Symphonia mendekode dengan benar — tapi belum tentu SAMA PERSIS dengan ffmpeg.** Dekoder float ffmpeg vs fixed-point saja sudah berbeda ~77 dB SNR (angka dari proyek filmcraft yang memakai ffmpeg sebagai oracle). Gate G4 (korelasi onset, toleransi ±1 frame) dan G2 (energi pita) mungkin tahan terhadap selisih ini — tapi **belum ada yang mengukur**; dan yang lebih penting:
2. **Gate harus mengaudit byte yang SAMA dengan yang didengar/di-render.** Render ClipVid memakai ffmpeg (decode VOD + encode). Bila gate memakai decoder kedua (symphonia), maka gate dan render bisa berbeda pendapat tentang isi audio yang sama — false alarm atau defect yang lolos. Prinsip audit (AGENTS.md): audit harus memakai jalur ASLI yang dirender. Decoder kedua = jalur kedua = bukan audit.
3. **Cakupan codec tidak lengkap untuk kebutuhan kita.** Symphonia TIDAK punya decoder Opus yang stabil di jalur pure-Rust (docling-asr: Opus + AVI jatuh kembali ke binary ffmpeg). VOD YouTube modern sering Opus di dalam webm/mp4 — jalur symphonia akan gagal tepat pada file yang paling mungkin dipakai.
4. **Kepatuhan spek yang terlalu ketat menolak stream yang ditulis encoder nyata.** Contoh terdokumentasi: symphonia menolak setiap frame MP2 yang kombinasi bitrate/mode-nya tidak diizinkan ISO/IEC 11172-3 (mono > 192 kbit/s, stereo < 64 kbit/s) — sementara **ffmpeg menulis stream seperti itu secara default** (mono MP2 384 kbit/s). Stream yang ffmpeg tulis dan putar dengan baik akan "gagal decode" di symphonia. (Sumber: README filmcraft/mpa — proyek yang dibangun justru karena masalah ini.)
5. **Symphonia tidak mendekode VIDEO.** Frame extraction (G6/G6b/G7/G9) tetap butuh ffmpeg — jadi memakai symphonia tidak menghilangkan dependensi ffmpeg; ia hanya menambah decoder kedua + risiko divergensi.
6. **Tidak ada padanan `loudnorm` / `blackdetect` / `ebur128` filter di symphonia.** Ia hanya demux + decode. Tiga filter itu tetap subprocess ffmpeg apa pun yang terjadi.

**Yang BOLEH memakai symphonia (bukan audit):** alat bantu analisis offline yang tidak menentukan verdict (mis. inspeksi cepat metadata audio tanpa ffmpeg) — itupun hanya bila ffmpeg tidak tersedia. Untuk ClipVid, tidak ada kasus seperti itu: ffmpeg selalu ada.

---

## 4. (c) Internals fframes yang relevan

### 4.1 L3 — kenapa preload audio ~2,5 GB, dan opsi konkretnya

**Mekanisme (FAKTA, dibaca dari source 5 Des 2026):**

```
MediaDirectory::read_folder(path)
  → process_media_source_with_options(MediaProcessingOptions::default())
    → untuk tiap file mp4/webm/mkv/…:
        if options.decode_video_audio               // default: true
            && let Ok(audio) = PreloadedAudioData::decode_raw_file_stereo(None, path)
        → audio_hash.insert(filename, AudioData::Preloaded(audio))
```

`decode_raw_file_stereo` → `audio_decoder.rs`: `AudioDecoder::new` / `new_with_channels` (FFI mentah ffmpeg-sys: `avformat_open_input`, `avcodec_find_decoder`, `swr` resample ke f32 planar) → **`decode_all_channels()` mendekode SELURUH file ke `Vec<f32>` per kanal** → `Drop` membebaskan semua pointer mentah.

**Angka:** VOD 110 menit stereo 48 kHz f32 = 110 × 60 × 48000 × 2 × 4 byte ≈ **2,53 GB**. Klip hanya memakai ~20 dtk (≈ 7,7 MB). Rasio buang: **~99,7%** audio yang didekode tidak pernah dipakai.

**`AudioData::Lazy` bukan jawabannya.** FAKTA (audio_data.rs): `Lazy` mengembalikan 0 / kosong / `None` di semua tempat — ia adalah placeholder "tidak ada data", BUKAN streaming malas. Jangan merencanakan "pakai Lazy untuk audio" — itu salah baca API.

**Opsi konkret (urut dari yang paling murah):**

| Opsi | Cara | Biaya | Keterangan |
|---|---|---|---|
| **W-1 (workaround sisi ClipVid, tanpa fork)** | Sebelum render: ekstrak jendela audio klip dari VOD dengan ffmpeg (`-ss <t0> -t <dur+margin>` → wav f32 48 kHz) ke file temp; daftarkan file wav itu sebagai track audio (bukan VOD mp4) di `clip.json`/template | ~1 hari | **Rekomendasi pertama.** Tidak menyentuh fframes; memakai pola yang sama dengan metode Moni (jendela penuh → 1 file). Risiko: sinkronisasi offset jendela vs `Clip` video harus dijaga — tulis tes: bandingkan waveform wav jendela vs audio VOD pada rentang yang sama (xcorr lag harus 0) |
| **W-2 (fork kecil, API baru)** | Tambah `MediaProcessingOptions { decode_video_audio_window: Option<(f64, f64)> }` + teruskan ke `decode_raw_file_stereo` dengan seek (`av_seek_frame`) + batas durasi | ~2–3 hari + uji | Fork fframes (path dependency lokal — sudah begitu). Perlu memahami `decode_all_channels` + resampler state di tengah stream (flush `swr` di batas jendela). Upstream mungkin menerima sebagai PR (lihat U-1) |
| **U-1 (upstream proposal)** | Ajukan issue/PR ke fframes: `decode_video_audio` per-file (bukan global) + windowed decode; atau `AudioData::Streamed` yang benar-benar streaming | Tulis proposal 0,5 hari; realisasi tergantung upstream | Fframes aktif (v1.4.2, commit terakhir 2026). Proposal harus membawa angka: 2,5 GB → 7,7 MB + waktu decode yang dihemat |
| **W-3 (jangan dilakukan)** | Matikan `decode_video_audio` global lalu decode manual di template | Murah tapi rapuh | Mematikan global berarti SEMUA video kehilangan audio — termasuk file audio eksplisit yang memang harus di-preload. Hanya benar bila dibedakan per-file (itulah W-2) |

**INFERENSI:** W-1 cukup untuk seluruh kebutuhan ClipVid hari ini (klip selalu jendela 20–60 dtk dari VOD panjang). W-2/U-1 baru dibutuhkan bila ClipVid merender banyak klip dari VOD yang sama dalam satu proses, atau bila waktu decode audio VOD (bukan hanya RAM) terbukti memperlambat render secara material — **belum diukur**: ukur waktu `process_media_source` pada VOD #2 sebelum memutuskan W-2.

### 4.2 L8 — konversi RGBA→YUV420 skalar di x86, dan jalur SIMD yang tersedia

**Mekanisme (FAKTA, pix_fmt.rs + encoder_frame.rs, dibaca 5 Des 2026):**

- `YuvMatrix` Bt601: bobot [[66,129,25],[-38,-74,112],[112,-94,-18]]; Bt709: [[47,157,16],[-26,-86,112],[112,-102,-10]] (skala 8-bit, pembagi 256). L1 (5e) mengubah matriks yang dipakai encode dari 601 → 709 — itu seluruh perubahan L1.
- `fill_yuv420_from_rgba_pixmap_base`: loop skalar per piksel (R,G,B → Y, U, V dengan subsampling 2×2 untuk chroma).
- `fill_yuv420_from_rgba_pixmap_accelerated`: **hanya NEON** — `#[cfg(target_feature = "neon")]`, blok 8 piksel, instrinsik `ld4`/`umull`/`addhn`, ekor skalar. Pada non-NEON (`#[cfg(not(target_feature = "neon"))]`) fungsi ini **hanya memanggil fungsi skalar**.
- `encoder_frame.rs` punya **jalur kedua**: `FrameFormatConvertor` berbasis **sws_scale** (libswscale — SIMD di dalamnya, SSE/AVX di x86). **Kapan jalur sws_scale dipakai vs jalur skalar `fill_yuv420_*` belum dipetakan** (pertanyaan E-1 di §6).

**Jalur SIMD yang tersedia (urut dari yang paling murah):**

| Jalur | Cara | Catatan |
|---|---|---|
| **A. Pakai sws_scale yang sudah ada** | Petakan kondisi pemilihan jalur di `encoder_frame.rs`; bila jalur skalar yang terpilih untuk format kita, cari opsi untuk memaksa sws_scale | **Cek dulu sebelum menulis SIMD apa pun.** sws_scale adalah SIMD yang sudah teruji + sudah dibayar (FFmpeg sudah di-link) |
| **B. Intrinsik x86_64 tulisan tangan** | `std::arch::x86_64::_mm_*` (SSSE3/AVX2) + `is_x86_feature_detected!("avx2")` runtime dispatch + fallback skalar | `unsafe` + harus diuji di CPU VM ini (cek `lscpu`: AVX2 tersedia?). Perkiraan: 4–8× lebih cepat dari skalar untuk konversi ini — INFERENSI dari lebar vektor (8 piksel × 32-bit per instruksi AVX2), belum diukur |
| **C. Crate `yuv` / `libyuv` via FFI** | Crate `yuv` (Rust murni + SIMD) atau binding ke libyuv C | **Belum diverifikasi** — belum dibaca docs-nya; jangan jadikan rencana sebelum spike. libyuv menambah dependensi C baru (build script baru = risiko seperti ffmpeg-sys) |
| **D. Biarkan skalar** | — | **Opsi yang valid hari ini.** Konversi 1080×1920 = 2.073.600 piksel/frame; skalar ~2–4 ms/frame (INFERENSI — belum diukur). Pada render 250–580 dtk, konversi ≈ 2–4 dtk total per klip (1014–1458 frame) — **sekitar 1% waktu render**. L8 BUKAN bottleneck render; jangan optimalkan sebelum mengukur (temuan RE findings-d sudah menyimpulkan: tidak ada tuas kecepatan 2× di sini) |

**Rekomendasi:** lakukan **E-1** (petakan jalur sws_scale) + ukur waktu konversi per frame. Bila jalur skalar memang yang terpakai DAN konversi > 2% waktu render, baru pertimbangkan B. **Jangan mulai dari B.**

### 4.3 Ducking range-based (bukan level-based)

**Mekanisme (FAKTA, audio_mix.rs):** `duck_db` menerapkan pengurangan gain pada BGM selama **rentang waktu voice yang digabungkan** (merged voice ranges) — attack/hold/release raised-cosine per sampel, `depth_db` default **−12 dB**. Voice track sendiri tidak di-duck. Artinya: ducking mengikuti **jadwal kata** (range), bukan **level suara sesaat** — jeda antar kata di dalam satu range tetap ter-duck, dan suara keras yang pendek di luar range tidak memicu ducking.

**Implikasi untuk ClipVid (sudah dipraktikkan sejak Fase 1):** voice dipecah **per chunk VTT** (11 track untuk Nyolong) supaya range ducking mengikuti kata-kata, bukan satu blok panjang. Pola ini BENAR dan sudah terverifikasi (G2 Nyolong 1,83×; Nenek 3,20×). **Jangan "memperbaiki" ducking dengan mengganti ke level-based** — itu mengubah suara hasil (dan G2) tanpa alasan; range-based + voice-per-cue adalah desain yang disengaja.

**Catatan untuk 5b (G2):** gate G2 mengukur rasio energi BGM di jendela duck vs tidak-duck pada pita `bgm[0].band` (generalisasi Fase 4 — dulu hardcoded 200–4000 Hz). Port G2 harus memakai `band` dari spec, bukan hardcoded.

### 4.4 Overlap::Previous(0.5) + fade anchor — bug black-hole Fase 1

**Mekanisme (FAKTA, scenes.rs + findings-d):**

```rust
// scenes.rs — to_frames
Overlap::Previous(0.5) → (30, 0)  // pada 60 fps: scene diperpanjang 30 frame ke scene sebelumnya
```

`SceneInfo` menyimpan `duration_in_frames` **NOMINAL** + `start_frame`/`end_frame` **aktual** (rentang setelah overlap). Bug Fase 1: fade-out dihitung dari durasi nominal, sementara scene sebenarnya 30 frame lebih panjang → **30 frame hitam** (0,5 dtk) di batas S2/S3 Nyolong.

**Perbaikan ClipVid (Fase 1, satu baris):** anchor fade pada **end frame aktual** (`end_frame`), bukan durasi nominal. Sudah terverifikasi (gates 10/10 Fase 1; regression test black-hole di Fase 2 — fixture yang sengaja dibuat FAIL bila bug kembali).

**Pelajaran yang dibawa ke 5b/5c:**

- Setiap kali memakai `Overlap`, **tulis tes regresi yang membandingkan frame terakhir scene N dengan frame pertama scene N+1** — bukan hanya "render selesai tanpa error". Black-hole tidak tertangkap oleh "render sukses"; hanya tertangkap oleh perbandingan frame (itulah kenapa regression test Fase 2 ada).
- Bila fframes suatu saat mengubah semantik `Overlap`, regression test ini yang pertama memberi tahu — bukan Boss yang menonton klip dan menemukan layar hitam.
- **INFERENSI:** bug ini adalah bug ClipVid (pemakaian API), bukan bug engine — findings-d sudah menyimpulkan begitu. Jangan laporkan ke upstream sebagai bug fframes; bila mengajukan proposal upstream, ajukan sebagai "dokumentasikan bahwa fade dihitung dari durasi nominal" (dokumentasi, bukan perbaikan kode).

---

## 5. (d) Rekomendasi konkret untuk 5b + 5c

### 5.1 Fase 5b — gates native (sedang jalan; rekomendasi ini untuk sisa pekerjaan + verifikasi)

**Urutan (SUDAH DIPUTUSKAN di rencana §11 — jangan diubah):**
G6 → G3 → G10 → G8 → G6b → G9 → G5 → G2 → G7 → G1 → G4 TERAKHIR.

**Per gate — apa yang diuji dulu + risiko terbesar:**

| Gate | Uji dulu | Risiko terbesar |
|---|---|---|
| **G6** (black frame) | `luma601` manual vs PIL pada 100 frame (S-1.1) | Salah bobot luma (709 vs 601) — menggeser SEMUA ambang luma |
| **G3** (LUFS) | `ebur128` crate vs filter ffmpeg pada 2 render acuan (S-5.1) | \|ΔLUFS\| > 0,01 → G3 tetap subprocess; jangan paksakan crate |
| **G10** (durasi/fps) | Baca metadata via ffprobe subprocess (sudah begitu) — port hanya parsing | Hampir tanpa risiko; kerjakan pertama sebagai pemanasan |
| **G8** (VFX hadir) | Hanya gate VFX yang DIDEKLARASIKAN (generalisasi Fase 4) | Daftar VFX di spec tidak lengkap → false negative |
| **G6b** (kegelapan gameplay) | Sama S-1.1; margin tipis: frame tergelap legit f444 luma 12,80 vs ambang 12 (margin 0,80) | Pembulatan u8 di luma manual bisa menggeser 12,80 → di bawah ambang |
| **G9** (mata manusia) | Tetap manusia — port hanya menyiapkan bukti (frame + angka) | Jangan pernah klaim G9 "otomatis" — ini gerbang yang sengaja semi-otomatis |
| **G5** (kata terucap) | `onset_rise` + `env` — RMS per frame, tanpa crate | Ambang onset sensitif terhadap noise lantai; ukur pada 2 klip acuan |
| **G2** (ducking) | SOS bake + `sosfiltfilt` Rust vs scipy (S-4.2); pakai `bgm[0].band` dari spec | Koefisien SOS tidak bit-identik → rasio ducking bergeser; margin Nenek 3,20× longgar, Nyolong 1,83× lebih ketat |
| **G7** (vs VOD) | Drift resize Lanczos (S-1.2); baseline SUDAH Bt709 pasca-5e | Nyolong f700 = 12,00 tepat di ambang — drift resize 0,01 saja bisa membalik verdict |
| **G1** (SFX hadir) | `wav_corr` + dekomposisi energi pita (bukan Pearson mentah — pelajaran Misi Epic v4) | Margin Faaah #3 1,26–1,27 vs 1,25 — paling tipis kedua; `decomp_env_r` TIDAK stabil, jangan jadikan kriteria parity |
| **G4** (onset kata) | `xcorr_lag` Rust vs numpy (S-4.1); TERAKHIR | Margin 0,003 (Nenek corr0 0,903 vs 0,9) — gate paling rapuh di suite; kunci pasangan (render + spec) yang sama |

**Tiga aturan keras 5b:**

1. **Satu gate lolos parity = verdict sama + angka dalam toleransi §3.1 — dan Python (b) tetap jadi fallback sampai gate itu lolos.** Jangan hapus jalur Python sebelum parity terbukti pada DUA klip acuan (Nyolong v5 + Nenek v2).
2. **Restrukturisasi ekstraksi dikerjakan BERSAMAAN dengan port, bukan sesudahnya** — 27 invokasi ffmpeg → 1 invokasi gabungan (`select='gte(n,A)*lte(n,B)'` per rentang). Ini satu-satunya tuas kecepatan suite yang terbukti; port Python→Rust tanpa ini = suite tetap ~90–177 dtk.
3. **Jangan ubah ambang gate untuk membuat port "lolos".** Bila port gagal parity, yang salah adalah portnya — perbaiki portnya. Ambang hanya boleh berubah atas keputusan Boss dengan bukti (seperti generalisasi Fase 4 yang dicatat + diumumkan ke Moni).

### 5.2 Fase 5c — thumbnail native (setelah 5b; belum dimulai)

**Urutan (SUDAH DIPUTUSKAN di rencana §4.3 + findings-b §7 — jangan diubah):**
**Cutout u2net → Real-ESRGAN → komposit → GFPGAN TERAKHIR.**

| Modul | Uji dulu | Risiko terbesar |
|---|---|---|
| **Cutout u2net** | Spike S-3.1 (ort 1.16.3 + libonnxruntime 1.32.0) → replikasi pre/post rembg (§2 findings-b) → IoU mask vs rembg pada 3 cutout nyata | Drift LANCZOS (S-1.2); normalisasi relatif-max (`/ max(np.max)`) yang mudah terlewat; min-max per gambar + kasus tepi `ma == mi` (pembagian nol → NaN — putuskan perilaku eksplisit) |
| **Real-ESRGAN** | Export ONNX dari `.pth` resmi (`params_ema`!) via `torch.onnx.export` opset 14/17 → bandingkan 1 tile 200×200 vs torch (target PSNR ≥ 60 dB) | Tiling hard-cut (tempel langsung, TANPA blend — port yang mem-blend akan DIVERGEN); `pre_pad=0` (bukan default 10); thread count dikunci (memengaruhi bit-identik); waktu ORT di VM belum terukur (angka WASM tidak berlaku — torch CPU: 160² satu tile ≈ 40 dtk) |
| **Komposit** | `image` + `imageproc`: torn-cut + border putih 16–18px + teks Anton via `ab_glyph` (S-2.1) | Teks tidak pixel-identik (metrik `ab_glyph` ≠ PIL) — terima sebagai zona non-parity; gerbang = SSIM ≥ 0,98 + aturan 1–48 + uji buta Boss |
| **GFPGAN** | Kunci baseline `randomize_noise=False` di Python DULU → inventarisasi RetinaFace + ParseNet (arsitektur + post-processing) → export 3 model | 3 model (348 + 109 + 85 MB); ModulatedConv2d (grouped conv `groups=batch` + demodulasi) belum terbukti bisa di-export; paste-back ParseNet (blur 101×101 ganda + border 10 px + `warpAffine` CUBIC) adalah pekerjaan tersendiri; estimasi 2–4 minggu di rencana masih optimistis bila RetinaFace/ParseNet dihitung |

**Aturan keras 5c:**

- **Export sendiri dari `.pth` resmi** (SHA-256 tercatat di findings-b §1) — JANGAN unduh ONNX komunitas sebelum keputusan Boss Q4 dilaksanakan (Boss sudah membolehkan komunitas, tapi bukti disk mendukung export sendiri; provenance lebih bersih).
- **fp32 dulu.** Semua skrip kerja `half=False`; varian fp16/INT8 adalah optimasi yang mengubah angka — gerbang parity ditetapkan di fp32.
- **Satu sesi ORT aktif dalam satu waktu** (RAM: u2net 0,9 + GFPGAN 1,65 GiB di VM 7,7 GiB).
- **GO gate 5c tetap:** rebuild Bayi Alien v22 — TAPI file v22 + PNG-nya TIDAK ADA di disk lokal (Drive saja; findings-e). Sebelum 5c dimulai, unduh dari Drive ATAU ganti referensi ke Kartu v4 / Mancing v90 (yang file-nya ada lokal + sudah dipakai 5a).

---

## 6. (e) Pertanyaan yang masih terbuka + cara mengujinya

| # | Pertanyaan | Cara menguji | Dampak bila terjawab |
|---|---|---|---|
| **E-1** | Kapan `encoder_frame.rs` memakai jalur sws_scale vs jalur skalar `fill_yuv420_*`? | Baca `encoder_frame.rs` lengkap + cari kondisi pemilihan; render smoke 120 frame dengan log jalur yang aktif (tambah `eprintln!` sementara di salinan, bukan di template) | Menentukan apakah L8 butuh kerja sama sekali (bila sws_scale sudah terpakai → L8 selesai tanpa kode) |
| **E-2** | Berapa waktu konversi RGBA→YUV420 per frame (skalar) di VM ini? | Benchmark mikro: 100 frame 1080×1920 lewat `fill_yuv420_from_rgba_pixmap_base`, `--release`, ukur ms/frame | Menentukan apakah L8 layak dikerjakan (bila < 2% waktu render → jangan sentuh) |
| **E-3** | Apakah `ort` 1.16.3 jalan dengan `libonnxruntime.so` 1.32.0 dari `rembg-venv`? | Spike S-3.1 (proyek Rust percobaan + u2net.onnx) | Gerbang masuk 5c; bila gagal, tentukan sumber `.so` 1.16.x resmi |
| **E-4** | Berapa drift PIL LANCZOS vs `imageops::Lanczos3`? | Spike S-1.2 | Menentukan ambang IoU/PSNR yang jujur untuk 5b (G7) + 5c (cutout, alpha) |
| **E-5** | Apakah `ebur128` crate memberi LUFS yang sama dengan filter ffmpeg (dalam 0,01)? | Spike S-5.1 | Menentukan apakah G3 bisa native atau tetap subprocess |
| **E-6** | Apakah `sosfiltfilt` Rust (SOS bake) sama dengan scipy dalam 1e-6? | Spike S-4.2 | Menentukan apakah G2/G5 bisa native tanpa mengorbankan angka |
| **E-7** | Apakah `xcorr_lag` Rust (`realfft`) sama dengan numpy (Δlag, Δpeak)? | Spike S-4.1 | Menentukan apakah G4 bisa native; G4 adalah gate paling rapuh |
| **E-8** | Berapa waktu `process_media_source` (decode audio VOD penuh) pada VOD #2? | Ukur waktu + RSS saat template memuat VOD #2 (tanpa render) | Menentukan apakah W-2 (fork windowed decode) layak, atau W-1 cukup |
| **E-9** | Bisakah `torch.onnx.export` mengekspor GFPGANv1Clean (ModulatedConv2d) tanpa menulis ulang? | Coba export di `upscaler-venv` (torch 2.15), opset 14/17, `dynamo=False`; catat error pertama | Menentukan apakah GFPGAN 5c mungkin sama sekali, atau harus cari jalan lain (mis. ONNX komunitas — keputusan Boss Q4) |
| **E-10** | Berapa PSNR ONNX-vs-torch untuk Real-ESRGAN setelah export? | Export (E-9 untuk RE) → bandingkan 1 tile vs torch | Angka PSNR 101–127 dB dari web belum pernah direproduksi lokal — ini pengujian pertamanya |
| **E-11** | Apakah teks Anton via `ab_glyph` bergeser > 2 px vs PIL? | Spike S-2.1 | Menentukan biaya penyesuaian offset teks di 5c |
| **E-12** | Apakah `ort` 2.0.0-rc.15 menerima graf u2net opset 11 + 38 node `Resize`? | Proyek percobaan (bila E-3 gagal di 1.16.3) | Jalur cadangan bila 1.16.3 tidak bisa dipakai; keputusan pindah ke RC tetap butuh Boss (Q5 sudah memutuskan 1.16.3 — RC hanya pembanding) |
| **E-13** | Di mana file Bayi Alien v22 (builder + PNG acuan GO 5c)? | Cek Drive; bila tidak ada, tetapkan Kartu v4 / Mancing v90 sebagai referensi GO pengganti | Tanpa referensi yang ada di disk, GO gate 5c tidak bisa diuji lokal |
| **E-14** | Apakah `image` 0.25.x + `ort` 1.16.3 (`ndarray` 0.15) + `rustfft` 6.x bisa hidup satu workspace tanpa konflik versi? | `cargo tree` di proyek percobaan 5b/5c; catat duplikasi `ndarray` bila ada | Konflik versi dini = waktu yang hilang di tengah 5b; lebih murah dicek sekarang |

---

## Lampiran — versi + jalur yang dirujuk

- Rust edition workspace: **2024** (template + wrapper `Cargo.toml`).
- `fframes` v1.4.2 (path dependency lokal `~/workspace/fframes-analysis/fframes`; features: `cli`, `captions`, `compile-time-svgtree`, `h264`, `libav-agree-gpl`, `build-portable`).
- FFmpeg 9.0 statis di dalam binary (kecuali x264 dinamis .163 — lihat §2.4).
- `image` 0.25.10 · `ort` 1.16.3 (Boss) / 2.0.0-rc.15 (ditolak untuk sekarang) · `ebur128` 0.1.5 (cek ulang nomor versi saat spike — lib.rs menyebut 0.1.10) · `ort` 1.x memakai `ndarray` 0.15, 2.x memakai 0.16.
- Gates Python: 1.292 baris (runner + gates; 1.232 tanpa fixture); numpy 1.26.4, scipy 1.11.4, Pillow 10.2.0; **tanpa librosa**.
- Venv thumbnail: torch 2.15.0+cpu, basicsr 1.4.2, facexlib 0.3.0, gfpgan 1.3.8, realesrgan 0.3.0, onnxruntime 1.32.0, rembg 2.0.87.
- VM saat studi: 4 vCPU, RAM total ~7,9 GiB; `cargo`/`rustc` di `~/.cargo/bin` (bukan PATH default); `CARGO_TARGET_DIR` bersama = `fase0-trial/target` (jangan `cargo clean` di sana).
- File studi ini: `~/workspace/motion-klip/super-engine-rust/STUDI-RUST.md` (dibuat 5 Des 2026, tanpa mengubah kode apa pun).
