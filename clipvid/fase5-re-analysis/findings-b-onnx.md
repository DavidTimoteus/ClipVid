# Temuan RE (b) — Model ONNX / Thumbnail ClipVid

**Tanggal:** 5 Des 2026 · **Sifat:** riset saja — TIDAK ada kode diubah, TIDAK ada push GitHub, TIDAK ada kontak Boss.
**Otorisasi (REA skill gate):** artefak milik Boss sendiri (model + venv + skrip di `~/workspace/motion-klip/`), tugas dari parent orchestrator. Analisis read-only; semua file asli hanya dibaca (checksum dicatat, tidak dimodifikasi). `onnx` 1.23.2 di-install ke `rembg-venv` (satu-satunya perubahan lingkungan; instalasi paket, bukan perubahan kode proyek).
**Skrip kerja (scratch, bukan deliverable):** `/tmp/re-b/inspect_onnx.py`, `run_u2net.py`, `inspect_pth.py`, `test_gfpgan_determinism.py`, `test_re_determinism.py`.

---

## 0. Ringkasan eksekutif

1. **Klaim "Real-ESRGAN + GFPGAN tersedia sebagai ONNX komunitas" TIDAK bisa dikonfirmasi dari disk: TIDAK ADA satu pun file `.onnx` RealESRGAN/GFPGAN di seluruh `~/workspace/motion-klip/`** (find kosong; satu-satunya `.onnx` model di luar venv-test-data adalah u2net, u2net_human_seg, isnet-general-use, dan YuNet). Angka PSNR 101–127 dB di §4.1 adalah klaim web, bukan hasil ukur lokal — dan belum ada satu pun export ONNX yang pernah dijalankan di VM ini.
2. **Koreksi terbesar — `weight=0.5` GFPGAN adalah NO-OP.** Di gfpgan 1.3.8 yang ter-install, `GFPGANer.enhance(..., weight=0.5)` meneruskan `weight` ke `GFPGANv1Clean.forward(x, return_latents=False, return_rgb=True, randomize_noise=True, **kwargs)` — dan `**kwargs` menelannya tanpa dipakai. Hal yang sama berlaku untuk arsitektur `original` (`GFPGANv1.forward`, baris 353, juga `**kwargs`). Jadi **tidak ada blend 0.5 apa pun yang terjadi di pipeline nyata**; §4.1 butir (3) ("perilaku blend `weight=0.5` harus direplikasi eksak") mereplikasi sesuatu yang tidak ada. Semua skrip upscale nyata memakai `arch='clean'`.
3. **Koreksi terbesar kedua — noise GFPGAN: sisi PyTorch sendiri TIDAK deterministik.** `GFPGANer.enhance` tidak pernah mengeset `randomize_noise=False`, jadi tiap forward menggambar noise baru (`StyleConv.forward`: `noise = out.new_empty(b,1,h,w).normal_()` bila `noise is None`). **Terukur:** dua `enhance()` pada wajah aligned yang sama → max|diff| = 6.0, 19,30% piksel berubah, **PSNR = 54,80 dB** antar-run. Dengan `randomize_noise=False` (noise tersimpan dari `.pth`) hasilnya **bit-identik** (max|diff| = 0.0, PSNR = inf). Implikasi: gerbang parity GFPGAN vs torch HARUS memakai fixed-noise, kalau tidak gerbangnya flaky secara inheren — dan angka PSNR "85,6 dB" di §9 hanya bermakna bila dibandingkan dalam mode fixed-noise.
4. **Real-ESRGAN adalah lawan yang deterministik: bit-identik antar-run** (max|diff| = 0.0, PSNR = inf, input acak 160×160, 39,9 dtk/run, ~628 MiB). Arsitekturnya sepenuhnya op standar ONNX (pixel-unshuffle = SpaceToDepth, nearest-upsample, LeakyReLU 0,2, konvolusi) — kandidat export paling bersih kedua.
5. **Cutout u2net tetap modul PALING siap** — dan ini sekarang terbukti dengan run nyata, bukan asumsi: ONNX sudah ada + resmi (md5 cocok dengan checksum rembg), opset 11, 1.055 node, 44,0 jt parameter, inferensi 320×320 **3,3–3,8 dtk, ~914 MiB** di VM ini (4 vCPU). Tapi "siap" bukan "trivial": pre/post-processing rembg (normalisasi ImageNet, resize LANCZOS 320, min-max per-gambar, resize mask LANCZOS kembali) harus direplikasi eksak.
6. **Jebakan yang TIDAK ada di §4: pipeline GFPGAN sebenarnya memakai DUA model .pth lain** — RetinaFace `detection_Resnet50_Final.pth` (109.497.761 B) + ParseNet `parsing_parsenet.pth` (85.331.193 B). Keduanya harus ikut di-export/di-port (atau diganti) sebelum GFPGAN bisa jalan di Rust. YuNet (`face_detection_yunet_2023mar.onnx`) **bukan** bagian pipeline thumbnail — ia dipakai `clip-prep/facecam.py` via OpenCV `FaceDetectorYN`, bukan oleh GFPGANer.

---

## 1. Inventaris artefak (fakta, terverifikasi 5 Des 2026)

| Artefak | Ukuran (B) | SHA-256 | Keterangan |
|---|---|---|---|
| `rembg-venv/models/models/u2net/u2net.onnx` | 175.997.641 | `8d10d2f3bb75ae3b6d527c77944fc5e7dcd94b29809d47a739a7a728a912b491` | md5 `60024c5c889badc19c04ad937298a77b` = **persis checksum resmi rembg** (`u2net.py: download_models`, `md5:60024c…`) — file = artefak rilis resmi danielgatis/rembg, bukan re-export |
| `clip-prep/models/face_detection_yunet_2023mar.onnx` | 232.589 | `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4` | YuNet; dipakai `clip-prep/facecam.py` via `cv2.FaceDetectorYN_create(score_threshold=0.6, nms_threshold=0.3, top_k=10)` |
| `upscaler-venv/models/RealESRGAN_x2plus.pth` | 67.061.725 | `49fafd45f8fd7aa8d31ab2a22d14d91b536c34494a5cfe31eb5d89c2fa266abb` | `params_ema` saja; 16.703.171 param |
| `upscaler-venv/models/RealESRGAN_x4plus.pth` | 67.040.989 | `4fa0d38905f75ac06eb49a7951b426670021be3018265fd191d2125df9d682f1` | `params_ema` saja; 16.697.987 param |
| `upscaler-venv/models/GFPGANv1.4.pth` | 348.632.874 | `e2cd4703ab14f4d01fd1383a8a8b266f9a5833dacee8e6a79d3bf21a1b6be5ad` | `params_ema` saja; 87.143.276 param |
| `upscaler-venv/work/gfpgan/weights/detection_Resnet50_Final.pth` | 109.497.761 | `6d1de9c2944f2ccddca5f5e010ea5ae64a39845a86311af6fdf30841b0a5a16d` | RetinaFace-ResNet50 (detektor wajah GFPGANer); duplikat juga di `upscaler-venv/gfpgan/weights/` |
| `upscaler-venv/work/gfpgan/weights/parsing_parsenet.pth` | 85.331.193 | `3d558d8d0e42c20224f13cf5a29c79eba2d59913419f945545d8cf7b72920de2` | ParseNet (mask paste-back GFPGANer, `use_parse=True`); duplikat juga di `upscaler-venv/gfpgan/weights/` |

Juga ada (tidak dianalisis mendalam): `rembg-venv/models/models/isnet-general-use/isnet-general-use.onnx`, `u2net_human_seg/u2net_human_seg.onnx` (ada duplikat jalur aneh `models/models/u2net_human_seg/` — kemungkinan artefak resolve rembg; tidak dipakai pipeline thumbnail).

**Find ONNX RealESRGAN/GFPGAN — HASIL NEGATIF (fakta):**
```
find ~/workspace/motion-klip -iname '*realesrgan*.onnx' -o -iname '*gfpgan*.onnx' -o -iname '*esrgan*.onnx'
# → (kosong, rc=0)
find ~/workspace -iname '*.onnx'   # → hanya test-data onnxruntime/onnx di dalam venv + magika + silero_vad + 4 model di atas
grep -rn "torch.onnx\|onnx" upscaler-venv/work/*.py  # → (kosong) — tidak ada kode export di skrip kerja
```
Versi lingkungan terverifikasi: `rembg-venv`: onnxruntime **1.32.0**, rembg **2.0.87**, onnx **1.23.2** (baru di-install untuk analisis ini), numpy 2.5.5, Pillow 13.0.0. `upscaler-venv`: torch **2.15.0+cpu**, torchvision 0.29.2+cpu, basicsr 1.4.2, facexlib 0.3.0, gfpgan 1.3.8, realesrgan 0.3.0, numpy 2.5.4, Pillow 13.0.0, scipy 1.18.1. Python 3.12.3. VM: 4 vCPU, RAM total 7.934 MB (saat run u2net: available ~1.298 MB — mesin sedang sibuk; angka waktu/RAM di bawah adalah apa adanya di kondisi itu).

---

## 2. u2net.onnx — inspeksi graf + run inferensi nyata

Perintah: `rembg-venv/bin/python /tmp/re-b/inspect_onnx.py` (pakai paket `onnx` 1.23.2) + `run_u2net.py` (onnxruntime 1.32.0, CPU, 4 thread).

```
FILE: .../rembg-venv/models/models/u2net/u2net.onnx
ir_version: 6
opset: [('ai.onnx', 11)]
producer: pytorch 1.9 | model_version: 0
nodes: 1055
op types: 13 | top-10: [('Constant', 266), ('Concat', 127), ('Conv', 119), ('Shape', 114),
    ('Relu', 112), ('Gather', 76), ('Unsqueeze', 76), ('Slice', 38), ('Cast', 38), ('Resize', 38)]
initializers: 238
initializer params (elements): 43981069
sparse_initializers: 0
INPUT: input.1 elem_type=1 shape=[1, 3, 320, 320]
OUTPUT: 1959 elem_type=1 shape=[1, 1, 320, 320]
OUTPUT: 1960 elem_type=1 shape=[1, 1, 320, 320]
OUTPUT: 1961..1965 (5 output, shape simbolik dinamis)
value_info entries: 0
ops NOT in onnx schema (custom/domain): []
checker: OK
```

Fakta penting:
- **Opset 11, IR 6, producer PyTorch 1.9** — graf tua tapi sepenuhnya op standar; `ort` 2.0-rc (ORT 1.20) maupun 1.16.3 sama-sama mendukung opset 11 (inferensi — belum diuji dengan crate `ort`, lihat §8).
- **7 output** (d0 + 6 side-output). rembg hanya memakai `ort_outs[0]` (`u2net.py: predict`: `pred = ort_outs[0][:, 0, :, :]`). Di Rust cukup minta output pertama — menghemat 6/7 alokasi output.
- **38 node `Resize`** — upsampling antar-level di dalam U²-Net; `Resize` opset 11 memakai atribut `scales`/`sizes` lama. Ini op yang paling rawan beda perilaku antar-runtime (mode nearest/linear + `coordinate_transformation_mode` / `nearest_mode` / `exclude_outside`). Parity gate harus membandingkan mask, bukan berasumsi.
- **43.981.069 parameter initializer** (fp32 ≈ 176 MB — cocok dengan ukuran file; nyaris seluruh file adalah bobot).

### Run inferensi (input acak, 320×320, CPU)

```
session load: 3.0s | providers=['CPUExecutionProvider']
inputs: [('input.1', [1, 3, 320, 320], 'tensor(float)')]
run 0: 3.80s | n_out=7 ... out0 range=[0.0000,0.0048] mean=0.0000 | maxrss=645 MiB
run 1: 3.62s | ... maxrss=912 MiB
run 2: 3.29s | ... maxrss=914 MiB
```

- **Waktu: 3,3–3,8 dtk/run; RAM puncak ~914 MiB** (termasuk Python + ORT; model 176 MB). Jauh lebih cepat dari perkiraan kasar di rencana (tidak ada estimasi waktu cutout di §4 — sekarang ada: ~3,5 dtk).
- Output nyaris nol karena input acak mentah [0,1) tanpa normalisasi rembg — BUKAN bug model; rembg menormalisasi dulu (lihat bawah). Jangan jadikan nilai ini sebagai baseline kualitas.
- Praktis di VM ini: YA, tanpa kendala.

### Pre/post-processing rembg yang WAJIB direplikasi (kutipan kode)

`rembg/sessions/base.py: normalize` (dipakai semua sesi rembg):
```python
im = img.convert("RGB").resize(size, Image.Resampling.LANCZOS)   # (320, 320)
im_ary = np.array(im)
im_ary = im_ary / max(np.max(im_ary), 1e-6)                      # skala ke [0,1] RELATIF thd max gambar!
tmpImg[:, :, 0] = (im_ary[:, :, 0] - 0.485) / 0.229               # ImageNet mean/std
tmpImg[:, :, 1] = (im_ary[:, :, 1] - 0.456) / 0.224
tmpImg[:, :, 2] = (im_ary[:, :, 2] - 0.406) / 0.225
# → NCHW fp32, nama input dari session (di sini 'input.1')
```
Perhatian: pembagi `max(np.max(im_ary), 1e-6)` adalah **max piksel gambar itu sendiri** (bukan 255) — gambar gelap (max kecil) ikut ter-boost. Ini perilaku yang mudah terlewat.

`rembg/sessions/u2net.py: predict`:
```python
ort_outs = self.inner_session.run(None, self.normalize(img, (0.485,0.456,0.406), (0.229,0.224,0.225), (320,320)))
pred = ort_outs[0][:, 0, :, :]
ma = np.max(pred); mi = np.min(pred)
pred = (pred - mi) / (ma - mi)              # min-max PER GAMBAR (bukan sigmoid murni!)
mask = Image.fromarray((pred.clip(0,1)*255).astype("uint8"), mode="L")
mask = mask.resize(img.size, Image.Resampling.LANCZOS)   # kembali ke ukuran asli
```
Jadi mask akhir = output mentah d0 → **min-max normalize per gambar** → uint8 → **resize LANCZOS ke ukuran asli**. Tidak ada sigmoid eksplisit di sisi Python (sigmoid sudah di dalam graf? output d0 range [0, 0.0048] pada input acak menyiratkan output mentah memang sudah kecil — d0 kemungkinan sudah lewat sigmoid di graf; jangan berasumsi, bandingkan mask akhir saja di gerbang parity). Tidak ada alpha-matting di jalur ini (default `rembg.remove` — pemakaian di `build_thumbnails_v16.py` memakai alpha rembg apa adanya).

**Implikasi port:** modul cutout Rust = ORT session + resize LANCZOS ke 320 (perlu Lanczos yang cocok dengan PIL — `image` crate Lanczos3 ≠ PIL LANCZOS secara bit; toleransi IoU ≥ 0,999 di §4.3 mungkin terlalu ketat bila resize-nya tidak bit-identik — uji dulu, jangan tetapkan 0,999 sebelum ada angka) + normalisasi ImageNet + min-max + resize LANCZOS kembali. Semua langkah di luar model adalah tempat drift bersembunyi.

---

## 3. YuNet — inspeksi graf + pemakaian sebenarnya

```
FILE: .../clip-prep/models/face_detection_yunet_2023mar.onnx
ir_version: 6
opset: [('ai.onnx', 11)]
producer: pytorch 1.7 | model_version: 0
nodes: 106
op types: 8 | top-10: [('Conv', 53), ('Relu', 15), ('Transpose', 12), ('Reshape', 12),
    ('Sigmoid', 6), ('MaxPool', 4), ('Resize', 2), ('Add', 2)]
initializers: 112
initializer params (elements): 53121          # hanya ~53 ribu parameter — model mungil
INPUT: input elem_type=1 shape=[1, 3, 640, 640]
OUTPUT: cls_8 [1,6400,1]  cls_16 [1,1600,1]  cls_32 [1,400,1]
        obj_8/obj_16/obj_32 (sama)  bbox_8/16/32 [1,·,4]  kps_8/16/32 [1,·,10]
value_info entries: 94
checker: OK
```

Fakta penting:
- Graf mungil (106 node, 53k param) — inferensi akan jauh di bawah 1 dtk; **tidak sempat di-run** karena bukan bagian pipeline thumbnail (prioritas waktu ke GFPGAN/Real-ESRGAN). Bukan kekurangan bukti yang material: pemakaiannya sudah jelas dari kode.
- **Pemakaian sebenarnya: BUKAN onnxruntime.** `clip-prep/facecam.py:208` memakai `cv2.FaceDetectorYN_create(model, ..., score_threshold=0.6, nms_threshold=0.3, top_k=10)` — OpenCV DNN yang menelan ONNX mentah + melakukan sendiri decode bbox/keypoint + NMS. Output mentah 12 tensor di atas (cls/obj/bbox/kps × stride 8/16/32, total 8.400 anchor) **tidak pernah disentuh langsung oleh kode kita**.
- **Koreksi terhadap §4:** YuNet disebut di §4.1 butir (2) sebagai bagian dari "detektor (RetinaFace/YuNet)" untuk GFPGAN — itu keliru untuk pipeline yang sebenarnya berjalan: **GFPGANer memakai RetinaFace (`det_model='retinaface_resnet50'`, §6), bukan YuNet**. YuNet hidup di `clip-prep` (tahap persiapan klip, deteksi wajah per frame VOD), jalur yang berbeda. Port Rust untuk thumbnail TIDAK butuh YuNet; port untuk clip-prep butuh replikasi post-processing `FaceDetectorYN` (decode + NMS + top_k) — atau tetap memanggil OpenCV.
- Input graf **fixed [1,3,640,640]** — pemakaian di `facecam.py:77-81` mengeset `detector.setInputSize((w,h))` per frame; OpenCV menangani resize/pad internal. Bila di-port via `ort` mentah, resize + letterbox + decode menjadi tanggung jawab port.

---

## 4. RealESRGAN x2plus / x4plus (.pth) — arsitektur dari state dict

Perintah: `upscaler-venv/bin/python /tmp/re-b/inspect_pth.py` (`torch.load(..., weights_only=True)`, tanpa membangun model).

```
RealESRGAN_x2plus.pth: top-level keys: ['params_ema']  (BUKAN 'params')
  tensors=702 | total params: 16,703,171 (66.8 MB fp32) | dtypes: all float32
  top prefixes: body 690, conv_first 2, conv_body 2, conv_up1 2, conv_up2 2, conv_hr 2, conv_last 2
  conv_first.weight (64, 12, 3, 3)    # ← 12 = 3 ch × 2² : BUKTI pixel-unshuffle scale=2
  conv_last.weight  (3, 64, 3, 3)
  body.0 / body.22: rdb{1,2,3}.conv{1..5}  # 23 blok RRDB (body.0 … body.22)
  noise keys: []  |  non-float tensors: []
RealESRGAN_x4plus.pth: sama, 16,697,987 param
  conv_first.weight (64, 3, 3, 3)      # ← 3 ch: TIDAK ada unshuffle (scale=4)
```

Arsitektur (dikonfirmasi dari `basicsr/archs/rrdbnet_arch.py`, RRDBNet — yang dipakai skrip kerja: `RRDBNet(num_in_ch=3, num_out_ch=3, num_feat=64, num_block=23, num_grow_ch=32, scale=2)`):
- scale=2: `pixel_unshuffle(x, 2)` → 12 ch → `conv_first` → 23× RRDB (tiap RRDB = 3× RDB; tiap RDB = 5 conv 3×3, growth 32, LeakyReLU 0,2, residual ×0,2; RRDB residual ×0,2) → `conv_body` residual → upsample: `F.interpolate(nearest, ×2) + conv_up1` → `nearest ×2 + conv_up2` → `conv_hr` → `conv_last`.
- scale=4: tanpa unshuffle, upsample yang sama (2×2×).
- **Semua op ekspor-ramah:** Conv 3×3, LeakyReLU(0.2), PixelUnshuffle ≡ ONNX `SpaceToDepth`, `Resize` nearest, Add/Mul konstanta 0,2. Tidak ada custom op, tidak ada noise, tidak ada kontrol aliran data-dependent.
- `params_ema` (bukan `params`) — export HARUS memakai `params_ema`; memakai `params` (tidak ada di file ini) akan gagal, dan `load_state_dict(..., strict=True)` di `RealESRGANer` akan menolak bila satu kunci pun hilang — daftar 702 kunci di atas adalah daftar lengkap yang harus cocok.

### Determinisme + waktu (terukur, input acak 160×160 BGR, tile=200)

```
init: 3.2s maxrss=522 MiB
run 0: 39.9s shape=(320, 320, 3) mode=RGB | run 1: 39.8s
run1 vs run2: max|diff|=0.0 mean|diff|=0.000000 PSNR=inf dB
```

- **Bit-identik antar-run** — gerbang PSNR ≥ 60 dB vs torch (§4.3) realistis untuk modul ini, bahkan md5-identik pun dimungkinkan bila tiling + pre/post direplikasi bit-tepat (catatan: `torch.set_num_threads(2)` di skrip kerja vs 4 di tes saya — jumlah thread dapat memengaruhi urutan reduksi floating point; kunci thread count di gerbang).
- **Waktu: ~40 dtk untuk SATU tile 160×160** (4 thread, CPU). Konsisten dengan angka rencana (input 783×920 → RE 308 dtk, banyak tile). Artinya estimasi "Real-ESRGAN x2 512² ≈ 18 dtk (WASM fp16)" di §4.1 tidak sebanding dengan CPU VM ini — fp32 torch CPU di VM ini jauh lebih lambat; ekspektasi waktu ORT harus diukur ulang dari nol, jangan diwarisi dari angka WASM.
- RAM kecil (~628 MiB) untuk input kecil; skala dengan jumlah tile aktif (satu tile aktif dalam satu waktu — `tile_process` memproses tile berurutan, bukan paralel).

### Pre/post-processing + tiling yang WAJIB direplikasi (kutipan `realesrgan/utils.py`)

`RealESRGANer.enhance(img, outscale)` — `img` BGR uint8 (skrip kerja: `bgr = rgb[:, :, [2,1,0]]`):
```python
img = img.astype(np.float32)
max_range = 65535 if np.max(img) > 256 else 255     # deteksi 16-bit dari nilai max!
img = img / max_range
# RGBA → pisah alpha; L → gray→RGB; RGB → cv2.COLOR_BGR2RGB
pre_process:  HWC→CHW fp32;  pre_pad reflect (0 di skrip kerja — pre_pad=0!)
              mod pad reflect agar H,W kelipatan 2 (scale=2 → mod_scale=2)
tile_process (tile=200, tile_pad=10): grid ceil(W/200) × ceil(H/200); tiap tile
  dipotong dengan pad 10 (dijepit ke tepi), di-infer, lalu hasil dipotong kembali
  ke area tanpa-pad dan DITEMPEL LANGSUNG (assignment, TANPA feather/blend):
  self.output[:, :, out_y0:out_y1, out_x0:out_x1] = output_tile[:, :, ...]
post_process: buang mod_pad*scale lalu pre_pad*scale
output: clamp(0,1) → transpose → RGB→BGR ([[2,1,0]]) → round → uint8
        bila outscale != scale: cv2.resize(..., INTER_LANCZOS4)   # tidak terjadi di skrip kerja (outscale=2=scale)
```
**Jebakan tiling:** tidak ada seam-blend — batas tile adalah hard-cut pada hasil inferensi tile ber-pad. Port yang memakai blend (mis. meniru ONNX komunitas yang mem-blend) akan menghasilkan piksel BERBEDA dari baseline Python walau modelnya sama. Replikasi = grid ceil + pad dijepit tepi + tempel langsung. Juga: `pre_pad=0` di semua skrip kerja (bukan default 10) — jangan pakai default library.

**Jalur alpha (fakta dari skrip kerja, BUKAN dari RealESRGANer):** skrip kerja TIDAK memakai jalur RGBA `RealESRGANer` (yang akan menjalankan alpha lewat model sebagai gambar gray→RGB). Mereka menjalankan `enhance(bgr)` pada RGB saja, lalu:
```python
alpha2 = np.array(Image.fromarray(alpha).resize((alpha.shape[1]*2, alpha.shape[0]*2), Image.LANCZOS))
out_rgba = np.dstack([rgb2, alpha2])
```
Jadi alpha = **PIL LANCZOS 2×** — sepenuhnya di luar model. Port Rust butuh Lanczos PIL-kompatibel untuk alpha ini juga (atau terima drift kecil di alpha — alpha memengaruhi komposit akhir, jadi drift di sini terlihat).

---

## 5. GFPGAN v1.4 (.pth) — arsitektur dari state dict

```
GFPGANv1.4.pth: top-level keys: ['params_ema']
  tensors=285 | total params: 87,143,276 (348.6 MB fp32) | dtypes: all float32
  top prefixes: stylegan_decoder 139, conv_body_down 35, conv_body_up 35,
    condition_scale 28, condition_shift 28, toRGB 14, conv_body_first 2, final_conv 2, final_linear 2
  stylegan_decoder.style_mlp.1.weight (512, 512) ...  # MLP 8 lapis, 512-dim
  stylegan_decoder.to_rgb1.modulated_conv.weight (1, 3, 512, 1, 1)
  noise keys: 15  stylegan_decoder.noises.noise0 … noise14   # buffer noise TERSIMPAN
  non-float tensors: []
```

Arsitektur (dikonfirmasi dari `gfpgan/archs/gfpganv1_clean_arch.py`, `GFPGANv1Clean`, yang dipakai skrip kerja: `GFPGANer(..., arch='clean', channel_multiplier=2, ...)`):
- **Encoder U-Net:** `conv_body_first` 3→32 (1×1) → 7× `ResBlock` down (bilinear ½ + conv 3×3, LeakyReLU 0,2, skip 1×1) → `final_conv` → `final_linear` (32·4·4 → 16·512, karena `different_w=True`: satu latent `w` 512-dim PER LAPIS, 16 lapis) → style code.
- **SFT conditions:** tiap level up menghasilkan `condition_scale` + `condition_shift` (2 conv 3×3 + LeakyReLU 0,2 tiap satu); `sft_half=True` → SFT hanya diterapkan ke **separuh** kanal: `out_same, out_sft = split(out, C//2); out_sft = out_sft * conditions[i-1] + conditions[i]`.
- **Decoder StyleGAN2-CSFT** (`stylegan2_clean_arch.py`): `constant_input` (4×4, learned) → `style_conv1` → `to_rgb1` → 7 pasang StyleConv (upsample bilinear ×2) + ToRGB (skip accumulation). `StyleConv.forward`:
```python
out = self.modulated_conv(x, style) * 2**0.5     # ModulatedConv2d: modulasi bobot + demodulasi + grouped conv
if noise is None:
    noise = out.new_empty(b, 1, h, w).normal_()  # ← ACAK tiap forward bila randomize_noise=True
out = out + self.weight * noise                   # self.weight = kekuatan noise (parameter, terlatih)
out = out + self.bias
out = self.activate(out)                          # LeakyReLU(0.2)
```
- **Tidak ada custom CUDA op di jalur clean** (tidak ada `FusedLeakyReLU` di `gfpganv1_clean_arch.py` / `stylegan2_clean_arch.py`; `FusedLeakyReLU` hanya ada di `gfpganv1_arch.py` (original) + `stylegan2_bilinear_arch.py` — keduanya TIDAK dipakai). Semua op: Conv 1×1/3×3, Linear, bilinear Resize, LeakyReLU, Mul/Add, grouped Conv, Reshape/Transpose. **Secara teori bisa di-export** — tapi ModulatedConv2d adalah pola berat: modulasi bobot per-batch (weight × style → reshape → grouped conv dengan `groups=batch`) + demodulasi (`rsqrt(sum(w²)+eps)`). ONNX bisa menyatakannya, tapi (a) bentuknya dinamis terhadap batch, (b) verifikasi numeriknya butuh export sungguhan. Ini pekerjaan export tersulit di antara ketiganya.
- **15 buffer noise tersimpan** (`noises.noise0..14`, bentuk 1×1×4×4 s.d. 1×1×512×512): hanya dipakai bila `randomize_noise=False`. Bila di-export sebagai initializer tetap → ONNX deterministik. Bila di-export sebagai input → pemanggil Rust harus memasok noise (dan dari mana?).

### Yang HARUS dipertahankan saat export ONNX (checklist)

1. `params_ema` (satu-satunya kunci di file); `load_state_dict(..., strict=True)` — 285 tensor, tidak boleh ada yang hilang/lebih.
2. Urutan pre-processing `GFPGANer.enhance`: `cropped_face / 255.` → `img2tensor(..., bgr2rgb=True)` → `normalize((0.5,0.5,0.5),(0.5,0.5,0.5))` → tensor [-1,1] RGB, NCHW. Output: `tensor2img(..., rgb2bgr=True, min_max=(-1,1))` → clamp [-1,1] → [0,255] uint8 BGR.
3. `different_w=True` → latent berbentuk (B, 16, 512), bukan (B, 512).
4. `sft_half=True` → split kanal separuh di tiap level SFT (bukan seluruh kanal).
5. Noise: putuskan SATU perilaku dan kunci di spec — (a) fixed stored noise (deterministik, parity terukur) atau (b) noise input dari luar. Default PyTorch adalah (c) acak tiap run — **tidak bisa direplikasi di ONNX secara bermakna** dan tidak boleh jadi baseline.
6. `return_rgb=False` di `enhance` — output `out_rgbs` (7 gambar RGB intermediate dari `toRGB`) dibuang; ONNX cukup mengeluarkan `image` saja.
7. `truncation=1` (default) — tidak ada truncation latent; jangan tambahkan.
8. Input HARUS wajah **sudah di-align 512×512** (lihat §6) — model ONNX tidak menerima gambar mentah.

### Determinisme — BUKTI EMPIRIS (bukan teori)

Perintah: `upscaler-venv/bin/python /tmp/re-b/test_gfpgan_determinism.py` (CWD `upscaler-venv/work` agar `model_rootpath='gfpgan/weights'` ketemu; input = cutout nyata `cilukba-brankas/out/thumb_work/windah_cilukba_cutout.png`, 280×270 RGBA → `has_aligned=True` → resize 512).

```
GFPGANer init: 10.8s | maxrss=1248 MiB
enhance #0: 17.5s shape=(512, 512, 3) dtype=uint8 range=[0,255] mean=26.92 maxrss=1632 MiB
enhance #1: 17.8s shape=(512, 512, 3) dtype=uint8 range=[0,255] mean=26.92 maxrss=1648 MiB
enhance() run1 vs run2: max|diff|=6.0 mean|diff|=0.1996 pct px changed=19.30% PSNR=54.80 dB
direct forward randomize_noise=False #0/#1: max|diff|=0.0 mean|diff|=0.0000 PSNR=inf dB
```

- **Satu run `enhance` 512² ≈ 17,5–17,8 dtk, RAM puncak ~1,65 GiB** (init 10,8 dtk termasuk load RetinaFace + ParseNet). Konsisten dengan angka rencana (GFPGAN ~176 dtk untuk input 560×540 + deteksi + paste-back + background).
- **PyTorch run-to-run PSNR hanya 54,80 dB** (19,3% piksel berubah, selisih maks 6 tingkat). Ini adalah batas atas parity yang bisa dituntut dari ONNX bila baseline-nya "satu run PyTorch acak" — **gerbang PSNR ≥ 60 dB untuk GFPGAN MUSTAHIL dipenuhi dengan baseline acak**; baseline harus di-fix dulu (`randomize_noise=False` → bit-identik, terbukti).
- Catatan: `mean=26.92` rendah karena input cutout berlatar hitam (alpha diabaikan — `enhance` menerima BGR 3 kanal; latar hitam ikut di-restore). Itu perilaku jalur `has_aligned`, bukan anomali.

### `weight=0.5` adalah NO-OP — bukti kode

`gfpgan/utils.py: enhance` (gfpgan 1.3.8):
```python
output = self.gfpgan(cropped_face_t, return_rgb=False, weight=weight)[0]
```
`gfpgan/archs/gfpganv1_clean_arch.py: GFPGANv1Clean.forward`:
```python
def forward(self, x, return_latents=False, return_rgb=True, randomize_noise=True, **kwargs):
```
`gfpgan/archs/gfpganv1_arch.py:353 GFPGANv1.forward` (arsitektur `original`):
```python
def forward(self, x, return_latents=False, return_rgb=True, randomize_noise=True, **kwargs):
```
**Tidak ada satu pun pemakaian `weight` di badan kedua `forward`** — `weight` lenyap di `**kwargs`. (Di versi GFPGAN yang jauh lebih lama, `weight` pernah mem-blend output dengan input; di 1.3.8 yang ter-install ini sudah tidak ada.) Semua skrip kerja memanggil `restorer.enhance(..., weight=0.5)` dengan `arch='clean'` — nilai 0.5 tidak memengaruhi satu piksel pun. **Koreksi §4.1 butir (3): hapus "blend `weight=0.5`" dari daftar yang harus direplikasi; yang benar-benar harus direplikasi adalah SFT + noise + paste-back ( §6).** Komentar "GFPGAN face restore weight 0.5" di kepala tiap skrip kerja adalah dokumentasi yang menyesatkan — tapi perilaku nyatanya konsisten: tidak ada blend.

---

## 6. Pipeline di sekeliling GFPGAN — yang HARUS dibangun sendiri di Rust

`GFPGANer.enhance(img, has_aligned=False, only_center_face=False, paste_back=True, weight=0.5)` — jalur yang dipakai skrip kerja (`upscale_cilukba.py:66-70`, pola sama di semua `upscale_*.py`: `GFPGANer(model_path=...GFPGANv1.4.pth, upscale=1, arch='clean', channel_multiplier=2, bg_upsampler=None, device='cpu')`, lalu `enhance(bgr2, has_aligned=False, only_center_face=False, paste_back=True, weight=0.5)`):

1. `FaceRestoreHelper(upscale=1, face_size=512, crop_ratio=(1,1), det_model='retinaface_resnet50', use_parse=True, device=cpu, model_rootpath='gfpgan/weights')`.
2. `read_image(img)`: BGR uint8; 16-bit → /65535*255; gray → BGR; RGBA → buang alpha.
3. `get_face_landmarks_5(only_center_face=False, eye_dist_threshold=5)`: **RetinaFace, confidence 0.97** (`self.face_det.detect_faces(input_img, 0.97)`); wajah dengan jarak mata < 5 px dibuang. Landmark 5 titik per wajah.
4. `align_warp_face()`: affine parsial 5-titik → template FFHQ 512:
   ```
   face_template = [[192.98138, 239.94708], [318.90277, 240.1936], [256.63416, 314.01935],
                    [201.26117, 371.41043], [313.08905, 371.15118]]
   affine = cv2.estimateAffinePartial2D(landmark, template, method=cv2.LMEDS)[0]
   cropped = cv2.warpAffine(input, affine, (512,512), borderMode=BORDER_CONSTANT,
                            borderValue=(135,133,132))   # abu-abu, BGR
   ```
   Metode `LMEDS` (bukan `RANSAC`/least-squares biasa) — hasil affine bisa berbeda 1 px bila metode estimasi berbeda.
5. Forward GFPGAN per wajah (§5).
6. `paste_faces_to_input_image(upsample_img=bg_img)` — `bg_upsampler=None` di skrip kerja, jadi background = `cv2.resize(input, (w_up,h_up), INTER_LANCZOS4)`; `upscale=1` → ukuran sama. `get_inverse_affine(None)`: `inverse = invertAffine(affine) * upscale_factor`, lalu **offset tambahan** `inverse_affine[:,2] += 0.5 * upscale_factor` bila `upscale_factor > 1` (tidak terjadi di sini karena upscale=1 → offset 0).
7. **Paste-back memakai ParseNet, BUKAN mask kotak** (`use_parse=True`): wajah restore di-resize 512 → normalisasi [-1,1] → ParseNet → argmax 19 kelas → colormap `[0,255,255,...]` (0 = background/kulit? kelas 0,14,16,17,18 → 0; sisanya 255) → **GaussianBlur (101,101) σ=11 DUA KALI** → tepi 10 px di-nol-kan → /255 → resize ke ukuran wajah → `warpAffine(..., flags=3)` (INTER_LINEAR? flags=3 = INTER_CUBIC? — `flags=3` di `warpAffine` = interpolasi CUBIC (3), bukan default LINEAR) → `upsample = mask * pasted + (1-mask) * background`.
   - Jalur mask-kotak (`use_parse=False`, TIDAK dipakai): erosi `2*upscale` + erosi lagi `w_edge*2` + GaussianBlur `w_edge*2+1` dengan `w_edge = int(sqrt(total_face_area)) // 20` — hanya relevan bila ParseNet di-drop.
8. **RetinaFace + ParseNet adalah DUA MODEL TAMBAHAN yang harus di-port** (109 MB + 85 MB `.pth`, §1). Keduanya .pth PyTorch (torchvision ResNet-50 backbone + FPN untuk RetinaFace; parsing net 19-kelas) — export ONNX masing-masing adalah proyek sendiri, dengan post-processing sendiri (decode anchor + NMS untuk RetinaFace; argmax + colormap + blur untuk ParseNet).

**Urutan operasi lengkap skrip kerja (satu facecam, contoh `upscale_cilukba.py`):**
```
cutout RGBA (280×270) → pisah RGB/alpha
  → Real-ESRGAN x2 (BGR, tile=200/pad=10/pre_pad=0) → RGB 560×540
  → alpha PIL LANCZOS 2× → RGBA 560×540 (disimpan sementara)
  → GFPGANer (RGB 560×540, upscale=1, arch clean, weight=0.5 [no-op])
      → RetinaFace deteksi → align 512 → GFPGAN → ParseNet mask → paste-back
  → gabung RGB hasil + alpha2 → PNG final
```
Total terukur di rencana: RE 308 dtk + GFPGAN ~176 dtk = 487 dtk untuk input 783×920 (log laugh_fist). Angka baru dari RE ini: u2net ~3,5 dtk, RE 160² ~40 dtk, GFPGAN 512² ~17,5 dtk (+ init 10,8 dtk).

---

## 7. Jawaban atas tiga pertanyaan tugas

### (i) Modul thumbnail mana yang PALING siap di-port ke `ort`?

| Modul | Kesiapan | Bukti |
|---|---|---|
| **1. Cutout u2net** | **PALING SIAP — bisa mulai sekarang** | ONNX resmi sudah di disk (md5 cocok rilis rembg); op standar; run nyata 3,5 dtk / 914 MiB; pre/post kecil dan sudah dipetakan eksak (§2). Satu-satunya pekerjaan: ORT session + 2× resize LANCZOS + normalisasi. |
| **2. Real-ESRGAN x2plus** | **Siap kedua — export dulu, lalu port** | Tidak ada ONNX di disk, tapi arsitektur 100% op standar; deterministik bit-identik (PSNR inf antar-run) sehingga parity bisa diukur ketat; 16,7 jt param (67 MB). Pekerjaan: `torch.onnx.export` (uji opset 11/14/17) + tiling hard-cut + pre/post. Risiko utama: drift Resize/Lanczos, bukan model. |
| **3. YuNet** | Siap secara graf, **TIDAK dibutuhkan thumbnail** | Graf mungil 53k param, tapi pemakainya OpenCV `FaceDetectorYN` (clip-prep), bukan thumbnail. Jangan port untuk Fase 5c; bila clip-prep di-port, replikasi post-processing OpenCV. |
| **4. GFPGAN + RetinaFace + ParseNet** | **PALING BELUM SIAP — terakhir, sesuai §4.3** | 3 model (348 + 109 + 85 MB), ModulatedConv2d + SFT-half + noise; baseline PyTorch non-deterministik (PSNR 54,8 dB antar-run) sehingga gerbang parity harus di-fix dulu; paste-back ParseNet (blur 101×101 ganda) adalah pekerjaan tersendiri. Estimasi 2–4 minggu di §4.2 masih optimistis bila RetinaFace/ParseNet dihitung — keduanya tidak disebut di §4 sama sekali. |

### (ii) Apa yang masih belum bisa dipastikan tanpa export ONNX sungguhan?

1. **PSNR ONNX-vs-torch untuk Real-ESRGAN maupun GFPGAN** — angka 101–127 dB (§4.1/§9) adalah klaim komunitas dari web, bukan pengukuran lokal; tidak ada satu pun file ONNX-nya di disk untuk diuji. Yang terukur lokal hanyalah: torch-vs-torch Real-ESRGAN = inf dB; torch-vs-torch GFPGAN (acak) = 54,8 dB, (fixed-noise) = inf dB.
2. **Apakah `torch.onnx.export` (torch 2.15) berhasil untuk GFPGANv1Clean** tanpa menulis ulang ModulatedConv2d (grouped conv dengan `groups=batch` + demodulasi dinamis) — dan opset berapa yang dibutuhkan. `pixel_unshuffle` → `SpaceToDepth` untuk Real-ESRGAN hampir pasti jalan; ModulatedConv2d belum tentu.
3. **Kompatibilitas `libonnxruntime.so` 1.32.0 (yang dibundel onnxruntime 1.32.0 di `rembg-venv`) dengan binding `ort` 2.0.0-rc.15 (ORT 1.20)** — masih belum terverifikasi, seperti sudah dicatat §10 rencana. Opset 11 didukung kedua sisi (inferensi), tapi itu bukan bukti binding-nya jalan.
4. **Drift numerik resize LANCZOS (PIL) vs Lanczos3 (crate `image`)** pada 3 tempat: resize input u2net 320, resize mask kembali, resize alpha 2×, resize background LANCZOS4 (OpenCV) di paste-back. Besar drift belum diukur; ambang IoU ≥ 0,999 (§4.3) belum terbukti dapat dicapai.
5. **Waktu inferensi ORT di VM ini** untuk Real-ESRGAN/GFPGAN (belum ada satu pun run ONNX-nya). Angka WASM di §4.1 tidak dapat dipakai sebagai estimasi VM.
6. **Apakah `ort` 1.16.3 (ORT 1.17?) atau 2.0.0-rc.15 menerima graf opset 11 + 38 node `Resize` u2net tanpa error** — kemungkinan besar ya, tapi "kemungkinan besar" bukan verifikasi.
7. **Perilaku `F.interpolate(..., mode='nearest')` di RRDBNet vs ONNX `Resize` nearest** (aturan `coordinate_transformation_mode`/`nearest_mode`) — butuh perbandingan piksel setelah export.

### (iii) Koreksi terhadap klaim §4.1 / §9

| Klaim rencana | Status setelah bukti disk | Koreksi |
|---|---|---|
| "Real-ESRGAN → ONNX: TERSEDIA" + "GFPGAN → ONNX: TERSEDIA" | **Tidak terkonfirmasi lokal** | Tidak ada file ONNX-nya di disk; tidak ada kode export; PSNR 101–127 dB / 85,6 dB adalah angka web yang belum direproduksi. Ubah menjadi: "tersedia dari komunitas (web), belum ada di disk, belum teruji" — dan butuh keputusan Boss soal provenance komunitas (§8 butir 4) SEBELUM mengunduh. |
| "Noise StyleGAN di-fix deterministik di ONNX → output tidak akan sama persis dengan satu run PyTorch" | **Mekanisme terbalik** | Sisi PyTorch sendiri acak tiap run (PSNR 54,8 dB antar-run, terukur). ONNX fixed-noise justru LEBIH deterministik daripada baseline. Gerbang yang benar: bandingkan ONNX vs torch-dengan-`randomize_noise=False`, bukan vs satu run acak. |
| "Perilaku blend `weight=0.5` … harus direplikasi eksak" | **SALAH — tidak ada blend** | `weight` ditelan `**kwargs` di kedua arsitektur gfpgan 1.3.8. Hapus dari daftar replikasi. (Bila suatu saat pindah ke versi GFPGAN yang memakai weight, cek ulang.) |
| "detektor (RetinaFace/YuNet) + landmark + align + paste-back" | **Separuh salah** | Thumbnail memakai **RetinaFace**, bukan YuNet. YuNet = clip-prep. Tambahkan: paste-back memakai **ParseNet** (model ketiga) — tidak disebut di §4. |
| "Cutout sudah ONNX hari ini (u2net.onnx ~168 MiB)" | **BENAR + diperkuat** | md5 cocok checksum resmi rembg; run nyata 3,5 dtk. Tambahan: pre/post rembg (normalisasi relatif-max + min-max per gambar + LANCZOS) wajib direplikasi; ambang IoU 0,999 belum terbukti. |
| "Real-ESRGAN x2 512² ≈ 18 dtk (WASM fp16)" sebagai acuan waktu | **Menyesatkan untuk VM ini** | Torch CPU fp32 di VM ini: 160² satu tile ≈ 40 dtk. Estimasi waktu ORT harus diukur dari nol; jangan warisi angka WASM. |
| "GFPGAN 512² ≈ 10–20 dtk (WASM 1 thread)" | **Kebetulan cocok** | Terukur torch CPU: 17,5–17,8 dtk per wajah 512² (+ init 10,8 dtk, RAM 1,65 GiB). Angka ini sekarang berdasar ukur lokal, bukan WASM. |
| Ukuran file §9: RealESRGAN_x2plus 67.061.725 B; GFPGANv1.4 348.632.874 B; u2net 175.997.641 B | **BENAR semua** | Cocok dengan `ls`/`sha256sum` 5 Des 2026. |

---

## 8. Jebakan baru untuk Fase 5c (di luar yang sudah ada di §4.1)

1. **`weight=0.5` hantu** — jangan tulis kode blend di Rust; tidak ada yang di-blend. (§5)
2. **Baseline GFPGAN harus di-fix dulu** — sebelum gerbang parity apa pun, kunci `randomize_noise=False` di sisi Python (atau kunci seed + noise tensor). Tanpa itu, gerbang PSNR berapapun flaky. (§5)
3. **RetinaFace + ParseNet ikut dihitung** — 2 model + 2 export + 2 post-processing (NMS/anchor-decode; argmax 19-kelas + blur 101×101 ganda + border 10 px). Bila keduanya tidak di-port, GFPGAN Rust tidak bisa menerima gambar mentah — hanya wajah aligned 512². (§6)
4. **Tiling Real-ESRGAN hard-cut, bukan blend** — port yang mem-blend seam akan DIVERGEN dari baseline, bukan konvergen. Grid `ceil`, pad dijepit tepi, tempel langsung. (§4)
5. **`pre_pad=0`, bukan default 10** — semua skrip kerja mengeset `pre_pad=0`; memakai default library mengubah tepi output. (§4)
6. **Normalisasi rembg memakai max-gambar, bukan 255** — `im_ary / max(np.max(im_ary), 1e-6)`; gambar gelap ikut ter-boost. (§2)
7. **Min-max mask per gambar** — `(pred-mi)/(ma-mi)`; bila `ma==mi` (gambar kosong) terjadi pembagian nol → NaN. Kasus tepi ini ada di kode asli; port harus memutuskan perilakunya secara eksplisit. (§2)
8. **Deteksi 16-bit dari nilai max** — `max_range = 65535 bila np.max(img) > 256` di `RealESRGANer.enhance`; gambar 8-bit dengan piksel 255 tidak terpicu, tapi gambar dengan nilai > 256 (tidak mungkin di uint8) — logika ini hanya relevan untuk input uint16. Jangan tiru mentah-mentah tanpa memahami tipe input Rust. (§4)
9. **Affine LMEDS + `borderValue=(135,133,132)`** — warp wajah memakai estimasi LMEDS dan latar abu-abu spesifik; ganti metode estimasi = geser 1 px = wajah tidak aligned = GFPGAN menerima input yang salah. (§6)
10. **`warpAffine` paste-back memakai `flags=3` (CUBIC)** untuk mask, sementara background memakai `INTER_LANCZOS4` — dua interpolasi berbeda di satu fungsi; jangan samakan. (§6)
11. **Thread count memengaruhi bit-identik** — skrip kerja mengeset `torch.set_num_threads(2)`; ORT `intra_op_num_threads` juga memengaruhi urutan reduksi. Kunci angka thread di gerbang parity bila menuntut md5/PSNR-inf. (§4)
12. **Model `params_ema` vs `params`** — ketiga `.pth` hanya berisi `params_ema`; export yang memuat `params` akan gagal. (§4, §5)
13. **YuNet bukan jalan pintas detektor GFPGAN** — YuNet tidak memberi landmark 5-titik yang dibutuhkan template FFHQ (ia memberi 5 keypoint: 2 mata + hidung + 2 mulut — sebenarnya formatnya mirip; tapi `FaceRestoreHelper` memakai RetinaFace dengan confidence 0.97 + eye-dist 5 px; mengganti detektor mengubah wajah mana yang terdeteksi dan landmark-nya, jadi BUKAN substitusi drop-in). (§3, §6)
14. **RAM: GFPGAN 512² butuh ~1,65 GiB sendirian; u2net ~0,9 GiB** — di VM 7,7 GiB, menjalankan keduanya bersamaan + Real-ESRGAN tile besar dalam satu proses Rust harus dijadwalkan berurutan atau diukur ulang; jangan asumsikan ketiganya muat bersamaan dengan aman. (§2, §5)
15. **Tidak ada `half=True` di mana pun** — semua skrip kerja `half=False` (fp32). Varian fp16/INT8 ONNX (disebut §10 rencana) adalah optimasi yang mengubah angka; gerbang parity harus ditetapkan di fp32 dulu. (§4)

## 9. Yang belum dikerjakan / batas analisis ini

- **Tidak ada export ONNX yang dijalankan** (sesuai tugas: verifikasi klaim, bukan export). Semua pernyataan soal export-ability adalah analisis op-per-op dari kode + state dict, bukan hasil export.
- **YuNet tidak di-run** (bukan jalur thumbnail; grafnya kecil dan pemakainya jelas dari kode).
- **RetinaFace/ParseNet tidak di-run mandiri** — hanya dibuktikan keberadaan file + pemakaiannya di `FaceRestoreHelper`/`GFPGANer`; arsitektur detail keduanya (backbone, anchor) belum dipetakan — itu pekerjaan lanjutan bila 5c sampai ke GFPGAN.
- **Tidak ada pengecekan web** untuk klaim PSNR komunitas (§4.1) — tugas ini verifikasi dari artefak disk; angka web dicatat sebagai "belum direproduksi lokal", bukan dibantah.
- **Tidak ada pengujian crate `ort`** (versi, kompatibilitas `libonnxruntime.so` 1.32) — butuh proyek Rust percobaan; tetap terbuka seperti di §10 rencana.
- **Tidak ada kontak Boss / perubahan kode / push** — sesuai tugas.

## 10. Saran langkah konkret berikutnya (untuk 5c, bukan eksekusi sekarang)

1. **Cutout dulu:** `ort` session u2net + replikasi §2; gerbang: IoU mask vs rembg pada 3 cutout nyata (bukan ambang 0,999 buta — ukur dulu berapa IoU yang dihasilkan replikasi LANCZOS terbaik, lalu tetapkan ambang).
2. **Export Real-ESRGAN:** `torch.onnx.export(RRDBNet(scale=2), dummy (1,3,H,W), opset_version=14 atau 17, dynamo=False)` dari `upscaler-venv` (torch 2.15); bandingkan vs torch pada 1 tile 200×200 (PSNR; harapkan ≥ 60 dB, idealnya inf-ish bila op sama). Kunci `torch.set_num_threads` sama di kedua sisi.
3. **Kunci baseline GFPGAN:** patch skrip uji (bukan produksi) untuk `randomize_noise=False` saat mengukur parity; putuskan fixed-noise sebagai perilaku ONNX.
4. **Inventarisasi RetinaFace/ParseNet** sebelum janji estimasi GFPGAN: petakan arsitektur + post-processing keduanya seperti §5–§6 di atas.
5. **Keputusan Boss (§8 rencana butir 4)** tetap berlaku: ONNX komunitas boleh dipakai atau harus export sendiri dari `.pth` resmi? Bukti disk di sini **mendukung export sendiri** — `.pth` resmi ada di disk dengan SHA-256 tercatat, dan export Real-ESRGAN/GFPGAN dari bobot itu menghilangkan pertanyaan provenance.

---

## Lampiran — perintah + output mentah yang dikutip

- `find ... -iname '*realesrgan*.onnx' -o -iname '*gfpgan*.onnx'` → kosong.
- `sha256sum` 5 file model → lihat §1.
- `md5sum u2net.onnx` → `60024c5c889badc19c04ad937298a77b` (cocok `u2net.py`).
- `inspect_onnx.py` → output lengkap §2 (u2net) dan §3 (YuNet).
- `run_u2net.py` → load 3,0 dtk; run 3,80 / 3,62 / 3,29 dtk; maxrss 914 MiB.
- `inspect_pth.py` → §4 (16.703.171 / 16.697.987 param) dan §5 (87.143.276 param, 15 noise).
- `test_gfpgan_determinism.py` → init 10,8 dtk; enhance 17,5 / 17,8 dtk; PSNR antar-run 54,80 dB; fixed-noise PSNR inf.
- `test_re_determinism.py` → init 3,2 dtk; run 39,9 / 39,8 dtk; PSNR antar-run inf.
- Versi: `pip list` kedua venv → §1.
