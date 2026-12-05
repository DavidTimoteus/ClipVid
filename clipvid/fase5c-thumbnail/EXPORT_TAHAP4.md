# EXPORT TAHAP 4 — GFPGAN + RetinaFace + ParseNet → ONNX + parity Python (fixed-noise)

**Status: ✅ TAHAP 4 (TUGAS 1/3 — export + parity Python) SELESAI — GO 3/3 model.**
Gerbang awal (tidak dilonggarkan): PSNR ONNX-vs-torch ≥ 60 dB per wajah (end-to-end)
+ mask IoU ≥ 0,999 — **lolos 3/3 wajah**.
**Tanggal:** 5 Des 2026. **Workdir:** `fase5c-thumbnail/`.
**Lingkup tugas ini SAJA:** export ONNX + parity Python. Port Rust dikerjakan agen lain.
Tidak ada push GitHub, simpan Drive, upload YouTube, atau kontak Boss.

---

## 1. Ringkasan eksekutif

| Model | ONNX | SHA-256 | Opset / IR | Checker | Parity dummy torch-vs-ORT | Verdict |
|---|---|---|---|---|---|---|
| GFPGANv1.4 | `models/GFPGANv1.4.onnx` (340.357.338 B) | `2caa3b37…a0dbe6` | 14 / 7 | OK | PSNR float 126,60 dB | ✅ GO |
| RetinaFace ResNet50 | `models/retinaface_resnet50.onnx` (109.111.446 B) | `805e23f7…0993c7` | 14 / 7 | OK | PSNR float 104,11–159,44 dB | ✅ GO |
| ParseNet | `models/parsenet.onnx` (85.337.384 B) | `ee0b3149…f34fb12` | 14 / 7 | OK | PSNR float 123,18 / 134,20 dB | ✅ GO |

**Parity pipeline lengkap (fixed-noise) — gerbang:**

| Wajah | RetinaFace box diff | GFPGAN restored PSNR u8 | ParseNet argmax agreement | Soft-mask IoU | End-to-end PSNR u8 | Gerbang |
|---|---|---|---|---|---|---|
| Kartu v4 facecam (280×260) | 0,0 px | 72,49 dB | 0,999996 | 1,000000 | **78,98 dB** | ✅ LOLOS |
| Cilukba (280×270) | 7,6e-06 px | 73,69 dB | 0,999996 | 1,000000 | **79,26 dB** | ✅ LOLOS |
| Prinsip Lelaki (200×210) | 7,6e-06 px | 73,20 dB | 0,999977 | 0,999948 | **73,02 dB** | ✅ LOLOS |

Kecepatan (2 run/wajah, thread dikunci 2): ORT 1,9–3,4× lebih cepat dari torch
pada GFPGAN (7,3–10,3 dtk vs 13,1–25,9 dtk) dan 1,3–2,9× pada ParseNet
(7,9–9,8 dtk vs 11,3–26,2 dtk); RetinaFace 0,24–0,85 dtk (ORT, run ke-2) vs
0,36–1,09 dtk (torch, run ke-2). **Catatan jujur RAM:** peak RSS proses ONNX
(3.121 MiB) LEBIH BESAR dari proses torch (1.763 MiB) — kedua proses sama-sama
meng-import torch (harness memakai torch untuk tensor/decode), jadi angka ini
bukan perbandingan runtime murni; ORT arena + graf 340 MB ikut terhitung.
Jangan klaim "ORT hemat RAM" dari angka ini.

---

## 2. Sumber bobot (.pth resmi di disk — TIDAK ada unduhan model)

| Model | Path `.pth` | Ukuran | md5 | SHA-256 | Isi state dict |
|---|---|---|---|---|---|
| GFPGANv1.4 | `upscaler-venv/models/GFPGANv1.4.pth` | 348.632.874 B | `94d73507…44f8` | `e2cd4703…be5ad` | `params_ema`, 285 tensor, 87.143.276 param |
| RetinaFace | `upscaler-venv/work/gfpgan/weights/detection_Resnet50_Final.pth` | 109.497.761 B | `bce939bc…56e` | `6d1de9c2…a16d` | raw dict, 456 tensor, 27.351.657 param, SEMUA key `module.` (di-strip) |
| ParseNet | `upscaler-venv/work/gfpgan/weights/parsing_parsenet.pth` | 85.331.193 B | `33d99568…496` | `3d558d8d…20de2` | raw dict, 238 tensor, 21.319.930 param |

md5 ketiga file cocok dengan inventaris Tahap 1 §2.3. Tidak ada ONNX komunitas
yang diunduh; semua ONNX di-export sendiri dari `.pth` resmi.

---

## 3. Arsitektur (dibaca dari kode asli — bukan tebakan)

### 3.1 GFPGAN — `gfpgan/archs/gfpganv1_clean_arch.py` (gfpgan 1.3.8)
- `GFPGANv1Clean(out_size=512, num_style_feat=512, channel_multiplier=2,
  decoder_load_path=None, fix_decoder=False, num_mlp=8, input_is_latent=True,
  different_w=True, narrow=1, sft_half=True)` — konstruktor yang dipakai
  `GFPGANer(arch='clean')`.
- `forward(x, return_rgb=False, randomize_noise=False)` → `(image, out_rgbs)`.
  Wrapper export hanya mengembalikan `image` (1,3,512,512), input [-1,1].
- `randomize_noise=False` memakai **15 buffer noise tersimpan** (`noise0..noise14`)
  → deterministik. `enhance()` TIDAK punya parameter `randomize_noise`
  (selalu default `True`) — harness parity memanggil forward langsung
  (konfirmasi Tahap 1 §3).
- `weight=0.5` yang dilempar `enhance()` adalah **NO-OP** (forward tidak
  menerimanya; masuk `**kwargs` dan diabaikan).
- **Batasan export (iterasi 1 GAGAL):** `ModulatedConv2d.forward`
  (`stylegan2_clean_arch.py`) me-reshape bobot ke `(b*out_ch, ...)` dan
  `F.conv2d(groups=b)` dengan `b` dinamis → tracer menolak:
  `SymbolicValueError: ONNX export of convolution for kernel of unknown shape`.
  **Solusi (iterasi 2, BERHASIL): batch dikunci = 1** (input tetap
  1×3×512×512; produksi selalu 1 wajah per inferensi). Bukan perubahan model.
- Peringatan exporter: DeprecationWarning legacy TorchScript exporter
  (sama seperti Tahap 2) + 1× TracerWarning "tensor to Python integer"
  (`int(out.size(1)//2)` pada split SFT — konstan untuk input 512, tidak
  berpengaruh).

### 3.2 RetinaFace — `facexlib/detection/retinaface.py` (facexlib 0.3.0)
- `RetinaFace(network_name='resnet50')`: backbone torchvision resnet50
  (`pretrained=False`) via `IntermediateLayerGetter` (layer2/3/4) → FPN
  (256 ch) → SSH ×3 → ClassHead/BboxHead/LandmarkHead.
- `forward(input)` menerima tensor yang **SUDAH dikurangi mean (104,117,123)**
  (pengurangan dilakukan di `detect_faces`, bukan di forward) dan
  mengembalikan `(bbox [1,N,4], softmax(conf) [1,N,2], landmark [1,N,10])`;
  N tergantung H/W input (anchor grid; 16.800 untuk 640×640). Decode + NMS
  tetap di sisi Python (numpy) — sama seperti `detect_faces()` asli.
- Input H/W dinamis (dummy export 640×640); output `anchors` dinamis.
- Peringatan: hanya deprecation `pretrained` torchvision (kosmetik).

### 3.3 ParseNet — `facexlib/parsing/parsenet.py` (facexlib 0.3.0)
- `ParseNet(in_size=512, out_size=512, parsing_ch=19)`: encoder ResBlock down
  (512→32), body 10× ResBlock, decoder ResBlock up (32→512);
  `forward(x)` → `(out_mask [1,19,512,512], out_img [1,3,512,512])`.
  Paste-back hanya memakai argmax mask; `out_img` tetap di-export agar graf utuh.
- Peringatan exporter: legacy-exporter DeprecationWarning + 3× UserWarning
  "Constant folding - Only steps=1 can be constant folded for onnx::Slice"
  (tidak diterapkan; tidak berpengaruh pada hasil — lihat parity §5).

### 3.4 Tabel ONNX

| Model | Input | Output | Node | Op terbanyak |
|---|---|---|---|---|
| GFPGANv1.4 | `input` FLOAT 1×3×512×512 (batch TERKUNCI 1) | `output` FLOAT 1×3×512×512 | 807 | Constant 237, Reshape 109, Conv 95, Add 88, Mul 60, LeakyRelu 59, Resize 42, Gemm 24 |
| retinaface_resnet50 | `input` FLOAT batch×3×height×width | `bbox` batch×anchors×4, `conf` batch×anchors×2, `landmark` batch×anchors×10 | 299 | Conv 82, Relu 52, Constant 50, Concat 19, Add 18 |
| parsenet | `input` FLOAT batch×3×512×512 | `mask` batch×19×512×512, `img` batch×3×512×512 | 780 | Constant 348, Reshape 76, Conv 47, Mul 40, ConstantOfShape 38, Concat 38, Slice 38, Transpose 38 |

Semua op standar ONNX; **tidak ada custom op**. Producer: pytorch 2.15.0,
opset 14, IR version 7 (ketiganya).

---

## 4. Lingkungan

- Python: `~/workspace/motion-klip/upscaler-venv/bin/python` — torch 2.15.0+cpu,
  gfpgan 1.3.8, facexlib 0.3.0, basicsr 1.4.2, onnx 1.23.2, cv2 5.1.0,
  numpy 2.5.4, PIL 13.0.0.
- **onnxruntime 1.32.0 di-install ke upscaler-venv** (`pip install
  'onnxruntime==1.32.0'` — wheel sudah ter-cache, tanpa unduhan jaringan;
  ikut `flatbuffers 25.12.19`). Dipakai untuk SEMUA inferensi ORT di tugas ini.
- Toolchain apt (nasm/yasm/clang) TIDAK dicek/di-restore — tugas ini tidak
  butuh mereka; tidak ada bukti perlu.
- Thread dikunci 2 di kedua jalur (torch `set_num_threads(2)`, ORT
  `intra_op_num_threads=2`) — sama seperti Tahap 2.

---

## 5. Verifikasi ONNX (input acak seed 0, torch-vs-ORT)

`scripts/verify_tahap4_onnx.py` → `work/tahap4/verify_onnx.json`.
Input sama persis di kedua sisi; RetinaFace memakai input mean-subtracted,
GFPGAN memakai `randomize_noise=False`.

| Model | Output | Shape | max\|diff\| | mean\|diff\| | PSNR float |
|---|---|---|---|---|---|
| GFPGAN | output | 1×3×512×512 | 3,64e-06 | 3,59e-07 | **126,60 dB** |
| RetinaFace | bbox | 1×16800×4 | 2,78e-05 | 3,00e-06 | 107,69 dB |
| RetinaFace | conf | 1×16800×2 | 1,19e-07 | 1,72e-09 | 159,44 dB |
| RetinaFace | landmark | 1×16800×10 | 4,80e-05 | 4,40e-06 | 104,11 dB |
| ParseNet | mask | 1×19×512×512 | 4,77e-06 | 5,30e-07 | 123,18 dB |
| ParseNet | img | 1×3×512×512 | 1,10e-06 | 1,55e-07 | 134,20 dB |

Waktu dummy tunggal (bukan benchmark): GFPGAN torch 15,61 dtk / ORT 14,00 dtk;
RetinaFace 2,61 / 2,22 dtk; ParseNet 17,53 / 14,93 dtk (termasuk overhead
pertama kali; angka per-wajah yang lebih rapi ada di §6).

---

## 6. Parity pipeline lengkap (referensi torch = fixed-noise)

Harness: `scripts/parity_tahap4.py` (mode `torch` / `onnx` / `compare` — tiap
mode 1 proses terpisah agar peak RSS bermakna). Pipeline IDENTIK di kedua
jalur, hanya backend model yang berbeda; glue disalin dari kode asli:
- **Deteksi:** replikasi `RetinaFace.detect_faces` (transform + mean-subtract
  + decode `PriorBox`/`decode`/`decode_landm` + filter conf > 0,97 + sort +
  `py_cpu_nms` 0,4); `eye_dist_threshold=5` seperti `enhance()`.
- **Align:** `cv2.estimateAffinePartial2D` (LMEDS) ke template 5 titik FFHQ
  512 + `warpAffine` (512×512, `borderValue=(135,133,132)`).
- **GFPGAN:** `img2tensor(/255, bgr2rgb)` + `normalize(0.5)` → forward
  `randomize_noise=False` → `tensor2img(rgb2bgr, min_max=(-1,1))`.
- **ParseNet + paste:** `paste_faces_to_input_image` (`use_parse=True`,
  `upscale_factor=2`): argmax → colormap → GaussianBlur 2× (101,101,11) →
  potong tepi 10 px → /255 → warp balik; background = resize LANCZOS4
  (`bg_upsampler=None`, sama di kedua jalur); `extra_offset = 0.5*2`.
- **Determinisme referensi torch (spot-check):** GFPGAN forward fixed-noise
  2× pada tensor aligned Kartu yang sama → max|diff| float **0,0**,
  u8 bit-identik (md5 restored `75214487…` cocok dengan file tersimpan).
  Catatan jujur: md5 ini BERBEDA dari md5 fixed-noise Tahap 1 (`07caa024…`)
  — kemungkinan input aligned Tahap 1 berbeda (jalur `has_aligned=True` +
  `cv2.resize`, atau crop lain); file kerja Tahap 1 di `/tmp` sudah tidak ada
  sehingga tidak bisa dibuktikan ulang. Yang digerbankan di sini adalah
  torch-vs-ONNX pada input aligned yang SAMA — itu terpenuhi.

### 6.1 Wajah uji

| Tag | Sumber | Ukuran (H×W) | md5 input | Deteksi torch (skor) |
|---|---|---|---|---|
| kartu | `kartu-rahasia/out/thumb_work/face_crop_raw.png` | 260×280 | `504720bf…` | 1 wajah, 0,997909 |
| cilukba | `cilukba-brankas/out/thumb_work/webcam_cand_701.5.png` | 270×280 | `23275870…` | 1 wajah, 0,995624 |
| prinsip | `prinsip-lelaki/out/thumb_work/face_crop_raw.png` | 210×200 | `0bab5911…` | 1 wajah, 0,998226 |

Salinan input ada di `work/tahap4/inputs/<tag>.png`. Ketiga wajah terdeteksi
(1 wajah tiap gambar) di KEDUA jalur, skor deteksi identik sampai 6 desimal.

### 6.2 Hasil per tahap (ONNX-vs-torch)

| Tahap | Kartu | Cilukba | Prinsip |
|---|---|---|---|
| RetinaFace box max diff | **0,0 px** | 7,6e-06 px | 7,6e-06 px |
| RetinaFace landmark max diff | 7,6e-06 px | 7,6e-06 px | 1,5e-05 px |
| RetinaFace skor diff | 0,0 | 0,0 | 0,0 |
| Aligned 512 max\|diff\| u8 (mean) | 1 (2,9e-05) | 1 (2,4e-05) | 1 (6,4e-05) |
| GFPGAN restored PSNR u8 / float | 72,49 / 83,17 dB | 73,69 / 80,19 dB | 73,20 / 81,26 dB |
| GFPGAN restored max\|diff\| u8 (mean; % px berubah) | 2 (0,0037; 1,02%) | 3 (0,0027; 0,68%) | 4 (0,0030; 0,80%) |
| ParseNet argmax agreement | 0,999996 | 0,999996 | 0,999977 |
| ParseNet argmax mean IoU (per kelas) | 0,999996 | 0,999998 | 0,999792 |
| ParseNet soft-mask PSNR float | inf (bit-identik) | inf (bit-identik) | 84,38 dB |
| ParseNet soft-mask IoU (bin >0,5) | **1,000000** | **1,000000** | **0,999948** |
| **End-to-end final PSNR u8 / float** | **78,98 / 81,66 dB** | **79,26 / 80,76 dB** | **73,02 / 76,81 dB** |
| End-to-end max\|diff\| u8 (mean; % px berubah) | 2 (0,00082; 0,23%) | 2 (0,00075; 0,20%) | 2 (0,0032; 0,88%) |

Selisih u8 hanya artefak batas pembulatan (±1–4 level pada <1% piksel),
kelas yang sama dengan Tahap 1/2. Kelas argmax dengan IoU terendah:
prinsip kelas 10 (0,998258) dan kelas 12 (0,999063) — tetap di atas 0,998.
**Gerbang LOLOS 3/3:** PSNR e2e ≥ 60 dB (terendah 73,02 dB, margin 13 dB)
dan mask IoU ≥ 0,999 (terendah 0,999948 — margin tipis tapi lolos; satu-satunya
wajah yang mask-nya tidak bit-identik).

Catatan: `aligned_512` md5 torch-vs-ONNX berbeda walau max|diff| hanya 1 —
selisih landmark ~1e-05 px cukup membalikkan pembulatan `warpAffine` pada
segelintir piksel. Bukan masalah; PSNR e2e tetap ≥ 73 dB.

### 6.3 Waktu + peak RSS (2 run tiap wajah; run1 = output tersimpan)

| Model / wajah | Torch run1 / run2 (dtk) | ORT run1 / run2 (dtk) | ORT vs torch |
|---|---|---|---|
| GFPGAN kartu | 25,88 / 25,29 | 10,34 / 7,65 | ~2,5–3,3× |
| GFPGAN cilukba | 23,17 / 24,22 | 7,30 / 7,72 | ~3,1× |
| GFPGAN prinsip | 15,41 / 13,14 | 7,40 / 7,36 | ~1,9× |
| ParseNet kartu | 25,40 / 26,23 | 8,76 / 9,81 | ~2,7× |
| ParseNet cilukba | 24,28 / 25,06 | 8,39 / 7,92 | ~2,9× |
| ParseNet prinsip | 11,32 / 11,87 | 8,04 / 8,94 | ~1,3× |
| RetinaFace kartu | 1,09 / 0,82 | 5,12* / 0,31 | (run2) ~2,6× |
| RetinaFace cilukba | 1,39 / 1,09 | 0,85 / 0,37 | ~2,9× |
| RetinaFace prinsip | 0,56 / 0,36 | 0,25 / 0,24 | ~1,5× |
| Load model (GFPGAN / RetinaFace / ParseNet) | 6,72 / 1,67 / 1,21 dtk | 3,44 / 0,86 / 0,70 dtk | ~2× |
| Peak RSS proses (3 model + harness) | **1.762,5 MiB** | **3.121,3 MiB** | lihat catatan §1 |

\* RetinaFace ORT kartu run1 5,12 dtk = pemanasan sesi pertama (graph opt +
alokasi arena); run2 0,31 dtk adalah angka yang sebanding.
Waktu torch bervariasi dengan beban VM bersamaan (agen lain jalan paralel di
workdir yang sama selama run ini; GFPGAN torch 25,9 dtk di sini vs 8–10 dtk
di Tahap 1) — angka indikatif, bukan benchmark ketat. Total pipeline
per wajah (torch): ~53–54 dtk (kartu/cilukba), ~27 dtk (prinsip);
(ORT): ~20 dtk (kartu), ~16 dtk (cilukba/prinsip) — di luar load model.

---

## 7. Deliverable

- `models/GFPGANv1.4.onnx`, `models/retinaface_resnet50.onnx`,
  `models/parsenet.onnx` (+ SHA-256 di §1)
- `EXPORT_TAHAP4.md` (file ini)
- `scripts/export_gfpgan_onnx.py`, `scripts/export_retinaface_onnx.py`,
  `scripts/export_parsenet_onnx.py` (bisa diulang; flag `--opset/--pth/--out`)
- `scripts/verify_tahap4_onnx.py` → `work/tahap4/verify_onnx.json`
- `scripts/parity_tahap4.py` (mode `torch`/`onnx`/`compare`)
- `work/tahap4/inputs/<tag>.png` (3 wajah uji)
- `work/tahap4/torch/<tag>.*` + `work/tahap4/onnx/<tag>.*` per wajah:
  `aligned_512.png`, `restored.png`, `restored_float.npy`, `argmax.png`,
  `mask_logits.npy`, `softmask.png`, `softmask_float.npy`, `final.png`,
  `final_float.npy`, `det.npy`, `meta.json` (+ `backend.json` per direktori)
- `work/tahap4/<tag>.parity.json` + `work/tahap4/parity_summary.json`

Catatan: `work/tahap4/` juga berisi file agen lain yang bekerja paralel
(`VALIDASI_HARNESS_TAHAP4.md`, `gfpgan_runs/`, `corrupt_shift5_recolor.png`)
— bukan milik tugas ini, tidak disentuh.

---

## 8. Masalah export + yang TIDAK dilakukan

1. **GFPGAN dynamic batch GAGAL (iterasi 1)** — `ModulatedConv2d` butuh batch
   statis; diatasi dengan batch=1 (lihat §3.1). Tidak dicoba: export dynamo
   (`dynamo=True`) — legacy exporter sudah berhasil + konsisten dengan Tahap 2.
2. **Tidak ada model yang NO-GO.** Ketiga model GO; tidak ada iterasi paksa
   di luar perbaikan batch di atas.
3. **Tidak diuji:** gambar besar / frame 1280×720 (input di sini facecam crop
   200–280 px, sesuai pemakaian thumbnail); batch > 1 (terkunci 1 di GFPGAN);
   `weight` GFPGAN (NO-OP, tidak berpengaruh).
4. **RENCANA §6 tidak diperbarui oleh tugas ini** — 3 agen Tahap 4 bekerja
   paralel di workdir yang sama; pembaruan status diserahkan ke koordinator
   agar tidak bentrok.
5. **Port Rust bukan lingkup tugas ini** (agen lain) — tapi catatan untuk
   mereka: GFPGAN ONNX input/output **fixed 1×3×512×512** (batch tidak
   dinamis); RetinaFace input H/W dinamis + output anchors dinamis
   (decode/NMS tetap di host); ParseNet output mask 19 kelas (argmax di host).
