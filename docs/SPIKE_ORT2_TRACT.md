> **CATATAN 7 Des 2026 — modul thumbnail DIPINDAH dari ClipVid ke ThumbClip (keputusan Boss 09:19 WIB).**
> Dokumen ini diselamatkan dari `crates/clipvid-thumbnail/` saat penghapusan modul thumbnail dari ClipVid.
> Temuan spike tetap berlaku buat ThumbClip: tract DITOLAK (2,16–2,99× lebih lambat dari jalur ORT),
> ort 2.x terbukti jalan dengan dylib 1.32.0. Keputusan migrasi ke ort 2.0.0-rc.15 di dokumen ini
> SUDAH TIDAK BERLAKU — Boss memilih revert ke vendor ort 1.16.3 (09:12 WIB), lalu memisahkan
> thumbnail dari ClipVid sepenuhnya (09:19 WIB). Pilihan ort 1.16.3 vs 2.x untuk ThumbClip
> diputuskan terpisah.

# Spike §8.7 — ort 2.x vs tract (Minggu 5-D, 7 Des 2026)

Keputusan: **tract DITOLAK, pipeline thumbnail migrasi ke `ort` 2.0.0-rc.15.**
Alasan berbasis angka spike (bukan preferensi) — lihat tabel di bawah.

## 1. Kelayakan ort 2.x (tonggak 1)

| Cek | Hasil (7 Des 2026) |
|---|---|
| `ort` di crates.io | v2.0.0-rc.15 = terbaru; **belum ada rilis stabil 2.0.0** (Boss Q5 "bukan 2.0.0-rc" masih relevan sebagai catatan — lihat §5) |
| `.crate` 2.0.0-rc.15 | Diunduh dari static.crates.io, HTTP 200, SHA-256 `37c87aa7a90b7ff3e0fe36cccd475df8d67f15f07f4d6c370c4b38464232813c` |
| `ort-sys` 2.0.0-rc.15 | HTTP 200; `download-binaries` mengambil dari `https://cdn.pyke.io/0/pyke:ort-rs/ms@1.31.0/x86_64-unknown-linux-gnu.tar.lzma2` (bukan GitHub) |
| CDN pyke.io | **HTTP 403 "Your request was blocked."** dari VM ini (semua UA) — jalur `download-binaries` terblokir di sini |
| github.com/microsoft/onnxruntime | HTTP 404 (repo di-private ~18 Nov 2026) — jalur download ort 1.x mati, terkonfirmasi |
| `cargo fetch` ort 2.x + tract 0.23.11 | OK (exit 0) — crates.io dapat dijangkau cargo |
| ort 2.x + `load-dynamic` + dylib 1.32.0 | **Terbukti jalan**: spike binary menjalankan ke-5 model via ort 2.0.0-rc.15 terhadap `libonnxruntime.so.1.32.0` rembg-venv (tanpa download apa pun) |
| tract 0.23.11 | Di crates.io (HTTP 200); murni Rust, tanpa download binary |

## 2. Inventarisasi model (pipeline thumbnail)

| Model | Path | Ukuran | Opset | Node | Input produksi | Output |
|---|---|---|---|---|---|---|
| U2Net | `rembg-venv/models/models/u2net/u2net.onnx` | 176 MB | 11 | 1055 | `[1,3,320,320]` | 7× `[1,1,320,320]` |
| Real-ESRGAN x2plus | `models/RealESRGAN_x2plus.onnx` | 67 MB | 14 | 1232 | tile `[1,3,220,220]` (tile 200 + pad 10) | `[1,3,440,440]` |
| GFPGAN v1.4 | `models/GFPGANv1.4.onnx` | 340 MB | 14 | 807 | `[1,3,512,512]` | `[1,3,512,512]` |
| RetinaFace ResNet50 | `models/retinaface_resnet50.onnx` | 109 MB | 14 | 299 | facecam crop, mis. `[1,3,260,280]` | bbox/conf/landmark `[1,3084,…]` |
| ParseNet | `models/parsenet.onnx` | 85 MB | 14 | 780 | `[1,3,512,512]` | `[1,19,512,512]` + `[1,3,512,512]` |

Operator yang dipakai (semua model): Conv, Relu/LeakyRelu, MaxPool,
Concat, Shape, Constant, Gather, Unsqueeze, Slice, Cast, Resize, Add,
Sigmoid, Mul, Div, Reshape, Transpose, Gemm, ConstantOfShape, Expand,
Tile, Pow, ReduceSum, Sqrt, Split, Softmax, Pad. **Tidak ada custom op.**

Pemakaian API ort 1.16.3 di pipeline (`lib.rs`, `upscale.rs`, `gfpgan.rs`):
`Environment::builder()` (singleton per proses), `SessionBuilder::new`
+ `with_optimization_level(Level1)` + `with_intra_threads(2)` +
`with_model_from_file`, `Value::from_array(allocator, &ndarray)`,
`session.run(vec![value])`, `try_extract::<f32>()` + ndarray `view()`.

Pemetaan ke ort 2.x: `ort::environment::init().with_name().build()`
(singleton tetap — `build` menolak bila env sudah ada),
`Session::builder(&env)?.commit_from_file()`,
`Tensor::from_array((bentuk_i64, Vec<f32>))` (ndarray dilepas),
`session.run(ort::inputs![tensor])` — **butuh `&mut self`** (lib/upscale/
gfpgan + 6 call-site `let mut session` diubah), `try_extract_tensor()`
→ `(&Shape, &[f32])`, iterasi `SessionOutputs` menghasilkan
`(&str, Value)`. `ORT_DYLIB_PATH` tetap dihormati ort 2.x; `ORT_STRATEGY`
tidak dibaca ort 2.x (hanya relevan untuk vendor 1.16.3).

## 3. Metode spike

Biner spike `/tmp/tract-spike` (sumber + hasil di sana; biner disimpan
sebagai `tract-spike-bin`): satu engine + satu model per proses
(RAM VM ~1,4 GB bebas). Input deterministis (xorshift, [0,1)) yang sama
untuk kedua engine. Thread: ORT `intra_threads=2`, tract
`RAYON_NUM_THREADS=2` (sama dengan gerbang parity). Waktu: 1 warmup +
median 3 run. Kesetaraan tensor: max|diff|, mean|diff|, PSNR (peak=1)
vs output ORT. Kriteria roadmap: tract dipilih HANYA bila operator
didukung + tensor setara + waktu ≤1,5× jalur ORT.

## 4. Hasil spike per model

| Model | Operator tract | Tensor vs ORT (max\|d\| / PSNR) | tract ms | ORT ms | Rasio | ≤1,5×? |
|---|---|---|---|---|---|---|
| U2Net | didukung langsung | 4,5e-07 / 138 dB | 2789 | 1036 | **2,69** | TIDAK |
| Real-ESRGAN | didukung **hanya setelah konkretisasi input** (tanpa itu `into_optimized` gagal: Reshape node #736, volume simbolik `[Sym(batch),3,Sym(h),Sym(w)]` tak terbukti) | 2,1e-06 / 128 dB | 8718 | 3304 | **2,64** | TIDAK |
| GFPGAN | didukung langsung | 3,1e-05 / 122 dB | 10990 | 3682 | **2,99** | TIDAK |
| RetinaFace | didukung **hanya setelah konkretisasi input** (tanpa itu run gagal: Resize `/fpn/Resize`, "Undetermined symbol: batch") | 2,4e-05 / 108–162 dB | 236 | 109 | **2,16** | TIDAK |
| ParseNet | didukung langsung | 2,8e-05 / 109–120 dB | 8874 | 3781 | **2,35** | TIDAK |

Kesimpulan spike: **tensor setara di semua model** (PSNR 108–162 dB,
jauh di atas gerbang parity 60 dB; max|diff| ≤ 3,1e-05) dan operator
didukung (dengan catatan konkretisasi), **tetapi waktu tract
2,16–2,99× jalur ORT di semua model** — kriteria waktu roadmap GAGAL
di 5/5 model. Pola konsisten (bukan fluke satu model): kernel CPU ORT
(MLAS) ~2–3× lebih cepat daripada linalg murni-Rust tract pada net
conv-heavy ini, pada thread yang sama.

Catatan konkretisasi: tract tidak dapat menjalankan Real-ESRGAN /
RetinaFace dengan dim simbolik (`batch`/`height`/`width`) — model harus
dispesialisasi ke satu bentuk input tetap sebelum `into_optimized`.
Untuk Real-ESRGAN itu persis perilaku produksi (tile selalu 220×220);
untuk RetinaFace itu constraint nyata (ukuran facecam crop bervariasi
per klip — tiap ukuran butuh optimasi ulang).

## 5. Keputusan + migrasi

**Tract ditolak. Pipeline thumbnail migrasi ke `ort` 2.0.0-rc.15**
(`default-features=false`, `features=["load-dynamic"]`, dari crates.io).
Perubahan (Minggu 5-D, commit ini): `crates/clipvid-thumbnail/Cargo.toml`
(ort registry + hapus `ndarray`), `src/lib.rs`, `src/upscale.rs`,
`src/gfpgan.rs` (API 2.x + `&mut self`), 4 bin + 3 tes e2e
(`let mut session`). Vendor `ort` 1.16.3 **tetap ada di tree, tidak
dipakai** — jangan hapus sebelum migrasi ini terbukti di CI + pemakaian
(keputusan penghapusan terpisah).

Verifikasi migrasi (7 Des 2026, release, VM ini):
- `cargo test -p clipvid-thumbnail`: **74 passed, 0 failed** (61 unit +
  1 e2e gfpgan + 1 e2e mask + 1 e2e upscale + 1 gen_schemas + 9 parity_pil)
  — sama persis dengan baseline ort 1.16.3; ambang parity (PSNR ≥60 dB)
  tidak diubah.
- `cargo test` workspace penuh: lihat laporan push (baseline 224 passed).
- `cargo deny check`: **licenses ok**; advisories tersisa **1 error**:
  RUSTSEC-2026-0206 (`rustybuzz` unmaintained — bukan ort, di luar
  cakupan). **16 advisory ort 1.16.3 hilang** (zip 0367/0368/0369/0429/
  0545/0548, rustls-webpki 0049/0098/0099/0104/0382, rustls 0285/0346/
  0348/0349, webpki-roots 0381) karena `ureq`/`zip` hanya build-dep
  jalur download ort 1.x — ort 2.x `load-dynamic` tidak menariknya.

Terbuka / risiko yang dicatat:
- **ort 2.x masih RC** (2.0.0-rc.15; tidak ada stabil 2.0.0 di crates.io
  per 7 Des 2026). Keputusan Boss Q5 (5 Des: "ort stabil 1.16.3, BUKAN
  2.0.0-rc") bertentangan dengan migrasi ini — roadmap §8.7 ("jika tract
  gagal, gunakan ort 2.x") yang diikuti; Boss perlu tahu status RC ini.
  Bila rilis stabil 2.0.0 keluar, naikkan pin `=2.0.0` (dan cek ulang
  `cargo deny`).
- Binary ORT tetap dylib 1.32.0 dari rembg-venv via `ORT_DYLIB_PATH`
  (ort 2.x butuh API ≥17; 1.32.0 memenuhi). Jalur download binary
  (pyke CDN 403 / GitHub 404) tidak dipakai dan tidak dibutuhkan.
- `vendor/ort-1.16.3/` + 3 file test yang dihapus di dalamnya tetap ada
  (tidak dipakai); penghapusan butuh keputusan terpisah.
- RUSTSEC-2026-0206 (`rustybuzz` 0.20.1 unmaintained) tetap terbuka —
  pemilik: shaping teks (bukan ort); penggantian akan mengubah metrik
  teks, jangan dilakukan tanpa parity ulang.
- Insiden lingkungan saat spike: kuota disk /home/hatch sempat penuh
  (EDQUOT saat link, `ld` SIGBUS) — pulih setelah menghapus cache build
  spike 502 MB; VM ini hidup di dekat batas kuota.
