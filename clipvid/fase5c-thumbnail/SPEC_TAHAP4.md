# SPESIFIKASI PIPELINE GFPGAN — Face Restore untuk Thumbnail (Fase 5c Tahap 4)

**Status:** SPEC SAJA — riset + tulis + harness ukur. TIDAK ada kode diubah, TIDAK ada
export ONNX, TIDAK ada port Rust. Export ONNX + port Rust dikerjakan agen lain dari
spec ini.
**Tanggal:** 5 Des 2026. **Workdir:** `~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/`
**Referensi GO:** Kartu Rahasia v4 — `windah_kartu_390_hd.png` (560×520 RGBA,
md5 `31772ec1f8f18c77ccc2eae499d7391e`, dari SPEC_TAHAP3 §2.3) sebagai hasil akhir
rantai Real-ESRGAN + GFPGAN; facecam HD trim440 (560×440) sebagai input compositing.
**Dokumen pendukung:** `LAPORAN_FASE5C_TAHAP1.md` §3 (baseline fixed-noise + 2 temuan
metode `enhance()`), `LAPORAN_FASE5C_TAHAP3.md` §2–§3 (pola spec + harness),
`SPEC_TAHAP3.md` (gaya penulisan), `LAPORAN_FASE5C_TAHAP2.md` (export Real-ESRGAN).

## Konvensi baca

- **FAKTA** = angka/teks disalin dari file sumber yang dibaca (nama file + nomor baris
  dicantumkan). Semua path paket di bawah ini relatif terhadap
  `~/workspace/motion-klip/upscaler-venv/lib/python3.12/site-packages/`.
- **INFERENSI (confidence)** = angka yang dihitung dari fakta (aritmetika deterministik)
  atau diukur dari file `.pth` di disk — confidence ditulis eksplisit.
- **BELUM DIKETAHUI** = dicari di lokasi yang disebutkan, tidak ketemu — JANGAN ditebak.
  Daftar lengkapnya di Lampiran A.
- Semua koordinat (x, y) dalam piksel, origin pojok kiri-atas, kecuali dinyatakan lain.
- Semua warna/kanal mengikuti urutan yang ditulis eksplisit (BGR vs RGB — JANGAN tertukar:
  OpenCV = BGR, tensor GFPGAN = RGB, lihat §8).

## Versi paket yang dibaca (FAKTA — file `version.py` masing-masing paket)

| Paket | Versi | File |
|---|---|---|
| gfpgan | **1.3.8** | `gfpgan/version.py:3` (`__version__ = '1.3.8'`) |
| facexlib | **0.3.0** | `facexlib/version.py:3` |
| basicsr | **1.4.2** | `basicsr/version.py:3` |
| realesrgan | 0.3.0 | `realesrgan-0.3.0.dist-info` (hanya dipakai sebelum GFPGAN) |
| torch (venv) | 2.15.0+cpu | terukur `torch.__version__` |
| opencv-python (venv) | 5.1.0 | terukur `cv2.__version__` |
| numpy (venv) | 2.5.4 | terukur `numpy.__version__` |
| scikit-image (venv) | 0.26.0 | terukur (dipakai harness) |

## Model di disk (FAKTA — md5 terukur 5 Des 2026, cocok LAPORAN_FASE5C_TAHAP1 §2.3)

| Model | Path | Ukuran | md5 |
|---|---|---|---|
| GFPGANv1.4 | `upscaler-venv/models/GFPGANv1.4.pth` | 348.632.874 B | `94d73507…47bc44f8` |
| RetinaFace ResNet50 | `upscaler-venv/work/gfpgan/weights/detection_Resnet50_Final.pth` | 109.497.761 B | `bce939bc…932e56e` |
| ParseNet | `upscaler-venv/work/gfpgan/weights/parsing_parsenet.pth` | 85.331.193 B | `33d99568…a28496` |

Catatan path bobot deteksi/parsing: `GFPGANer.__init__` memanggil `FaceRestoreHelper(...
model_rootpath='gfpgan/weights')` (`gfpgan/utils.py:79-87`) — path **relatif terhadap
CWD proses** saat jalan. Di produksi, script dijalankan dengan CWD
`upscaler-venv/work/` sehingga `work/gfpgan/weights/` ketemu. Port Rust WAJIB memakai
path absolut (jangan tiru perilaku CWD-relatif ini).

## KOREKSI terhadap premis tugas (penting — dibuktikan dari disk)

1. **`weight=0.5` adalah NO-OP di gfpgan 1.3.8 — BUKAN parameter yang berpengaruh.**
   Bukti rantai penuh (lihat §4.5): `enhance(..., weight=0.5)` (`gfpgan/utils.py:102`)
   meneruskan `weight=weight` ke `self.gfpgan(...)` (`utils.py:125`); `GFPGANv1Clean.forward`
   dideklarasikan `def forward(self, x, return_latents=False, return_rgb=True,
   randomize_noise=True, **kwargs)` (`gfpgan/archs/gfpganv1_clean_arch.py:277`) — `weight`
   masuk `**kwargs` dan **tidak pernah dibaca** di badan forward (277–324) maupun di
   `StyleGAN2GeneratorCSFT.forward` (`gfpganv1_clean_arch.py:34-118`, tidak punya
   parameter `weight`). Arsitektur `original` sama: `GFPGANv1.forward(..., **kwargs)`
   (`gfpgan/archs/gfpganv1_arch.py:360`). Jadi mengubah `weight` 0,0–1,0 TIDAK mengubah
   satu piksel pun output. **JANGAN masukkan `weight` ke spec/port sebagai blend
   GFPGAN-vs-input** — tidak ada operasi blend seperti itu di 1.3.8. (Docstring
   `upscale_kartu_390.py:5` yang menulis "GFPGAN face restore weight 0.5" adalah
   penamaan yang menyesatkan; nilai itu diteruskan tapi ditelan.)
2. **`GFPGANer.enhance()` TIDAK punya parameter `randomize_noise`** (konfirmasi
   LAPORAN_FASE5C_TAHAP1 §3 temuan 1). Signature persis (`gfpgan/utils.py:102`):
   `enhance(self, img, has_aligned=False, only_center_face=False, paste_back=True,
   weight=0.5)`. Fixed-noise hanya bisa dicapai dengan mem-patch forward atau memanggil
   forward langsung — lihat §4.6.
3. **BiSeNet TIDAK dipakai pipeline ini.** `FaceRestoreHelper.__init__` memanggil
   `init_parsing_model(model_name='parsenet', ...)` secara eksplisit
   (`facexlib/utils/face_restoration_helper.py:100-103` — baris tepatnya di bawah §5).
   `BiSeNet` (`facexlib/parsing/bisenet.py`) hanya ada sebagai alternatif
   `init_parsing_model(model_name='bisenet')` (`facexlib/parsing/__init__.py:8-16`)
   yang tidak pernah dipilih. Jangan port BiSeNet.
4. **Skrip eksperimen fixed-noise Tahap 1 SUDAH HILANG dari disk.** File
   `/tmp/gfpgan-fixed-noise/` (`exp_fixed_noise.py`, `results.json`, 4 PNG) yang
   dicatat LAPORAN_FASE5C_TAHAP1 §3 **tidak ada lagi** (`ls: cannot access` 5 Des 2026
   — `/tmp` ephemeral). Angka baseline §3 Tahap 1 (default PSNR 56,31 dB, fixed-noise
   bit-identik md5 `07caa024…`) hanya tersisa sebagai angka di laporan, BUKAN file yang
   bisa di-rerun. Validasi harness §7(c) karena itu WAJIB diulang dari nol oleh
   koordinator (perintah persis di `work/tahap4/VALIDASI_HARNESS_TAHAP4.md`).
5. **`has_aligned=True` mengembalikan `restored_img=None`.** (`gfpgan/utils.py:136-148`:
   cabang paste-back mensyaratkan `not has_aligned`.) Dengan `has_aligned=True`,
   wajah hasil restore HANYA ada di `restored_faces[0]` (konfirmasi temuan 2 Tahap 1).
   Jalur produksi Kartu memakai `has_aligned=False`, jadi butir ini tidak berpengaruh
   ke hasil Kartu — tapi harness parity WAJIB memakai jalur yang sama
   (`has_aligned=False`, `paste_back=True`) bila membandingkan gambar hasil paste-back,
   atau jalur `has_aligned=True` + `restored_faces[0]` bila membandingkan wajah 512×512.

---

# §1. PIPELINE GFPGAN LANGKAH DEMI LANGKAH (gambaran utuh)

Satu panggilan produksi (Kartu — `kartu-rahasia/out/thumb_work/upscale_kartu_390.py:62-72`):

```python
from gfpgan import GFPGANer
restorer = GFPGANer(
    model_path=os.path.join(MODELS, 'GFPGANv1.4.pth'), upscale=1, arch='clean',
    channel_multiplier=2, bg_upsampler=None, device='cpu')
bgr2 = cv2.cvtColor(rgb2, cv2.COLOR_RGB2BGR)   # rgb2 = output Real-ESRGAN, 560x520 RGB
_, _, restored_bgr = restorer.enhance(bgr2, has_aligned=False, only_center_face=False,
                                       paste_back=True, weight=0.5)
```

Alur di dalam `enhance` (`gfpgan/utils.py:102-148`, `@torch.no_grad()`):

| # | Langkah | Fungsi | Input → Output |
|---|---|---|---|
| 0 | Bersihkan state | `face_helper.clean_all()` (`utils.py:103`) | semua list dikosongkan |
| 1 | Baca gambar | `read_image` (§2.0) | BGR uint8 (H,W,3) |
| 2 | Deteksi wajah | RetinaFace ResNet50 (§2) | N deteksi: box + skor + 5 landmark |
| 3 | Filter mata | `eye_dist_threshold=5` (`utils.py:111`) | buang wajah bermata terlalu dekat |
| 4 | Align + crop | `align_warp_face` (§3) | N wajah 512×512 BGR uint8 |
| 5 | Normalisasi | `img2tensor` + `normalize` (§4.1) | tensor (N,3,512,512) RGB float32 [-1,1] |
| 6 | GFPGAN forward | `GFPGANv1Clean` (§4) | tensor (N,3,512,512) RGB float32, kisaran ~[-1,1] |
| 7 | Ke uint8 | `tensor2img` (§4.1) | N wajah 512×512 BGR uint8 |
| 8 | (opsional) ParseNet | `face_parse` (§5) | mask wajah float [0,1] per wajah |
| 9 | Paste-back | `paste_faces_to_input_image` (§6) | gambar ukuran asli BGR uint8 |
| 10 | Kembalikan | `return cropped, restored, restored_img` | Kartu memakai `[2]` saja |

**Invarian produksi Kartu:** input `bgr2` = 560×520 BGR uint8 (output Real-ESRGAN x2
dari cutout 280×260); `upscale=1` → output `restored_bgr` = 560×520 BGR uint8;
`bg_upsampler=None` → background = resize LANCZOS4 gambar input sendiri (§6.1);
`only_center_face=False` → SEMUA wajah yang lolos filter diproses (Kartu: 1 wajah);
`weight=0.5` → NO-OP (§4.5). Setelah GFPGAN, script Kartu menempelkan kembali
alpha hasil Real-ESRGAN (`alpha2`) di luar GFPGAN (`upscale_kartu_390.py`, baris
akhir: `final_rgba = np.dstack([restored_rgb, alpha2])`) — **alpha TIDAK pernah
melewati GFPGAN** (GFPGAN hanya melihat RGB/BGR 3 kanal).

**Semua script upscale lain di `upscaler-venv/work/upscale_*.py` memakai parameter
yang SAMA** (dicek via grep: `upscale=1, arch='clean'`, `has_aligned=False,
only_center_face=False, paste_back=True, weight=0.5` — contoh `upscale_cilukba.py:67-71`,
`upscale_bugatti_132.py:70-74`, `upscale_mobildewa.py`, `upscale_rudal.py`, dan
belasan lainnya). Tidak ada satu pun script produksi yang memakai `has_aligned=True`
atau `only_center_face=True`. Jadi spec ini hanya mendokumentasikan jalur
`has_aligned=False` sebagai jalur produksi; jalur `has_aligned=True` didokumentasikan
di §7 semata-mata sebagai jalur harness (wajah 512×512).

---

# §2. DETEKSI WAJAH — RetinaFace ResNet50

## §2.0 Baca gambar — `FaceRestoreHelper.read_image`
(`facexlib/utils/face_restoration_helper.py:108-121`)

- Input boleh path string (`cv2.imread`) atau array. Kartu: array BGR uint8 (560,520,3).
- Bila `np.max(img) > 256` (gambar 16-bit): `img = img / 65535 * 255` (float64).
- Bila 2-D (grayscale): `cv2.cvtColor(img, cv2.COLOR_GRAY2BGR)`.
- Bila 4 kanal (RGBA): `img = img[:, :, 0:3]` — **alpha dibuang**.
- Hasil: `self.input_img`, BGR uint8 (H, W, 3), nilai [0, 255].

## §2.1 Inisialisasi model
(`facexlib/detection/__init__.py:8-31`, `facexlib/utils/face_restoration_helper.py:97-99`)

- `init_detection_model('retinaface_resnet50', half=False, device='cpu',
  model_rootpath='gfpgan/weights')`.
- URL resmi (tidak diunduh bila file sudah ada di `model_rootpath`):
  `https://github.com/xinntao/facexlib/releases/download/v0.1.0/detection_Resnet50_Final.pth`.
- Bobot `.pth` memakai prefix kunci `'module.'` — di-strip saat load
  (`detection/__init__.py`: loop `deepcopy`, `load_net[k[7:]]`, `strict=True`).
- `half=False` → inferensi float32 penuh (bukan float16).

## §2.2 Arsitektur RetinaFace
(`facexlib/detection/retinaface.py:71-143`, `facexlib/detection/retinaface_net.py`)

- Konfigurasi `resnet50` (`retinaface.py:36-58`, `generate_config`):
  `min_sizes=[[16,32],[64,128],[256,512]]`, `steps=[8,16,32]`, `variance=[0.1,0.2]`,
  `clip=False`, `image_size=840` (tidak dipakai di jalur test), `return_layers`
  `{layer2:1, layer3:2, layer4:3}`, `in_channel=256`, `out_channel=256`.
- Backbone: `torchvision.models.resnet50(pretrained=False)` via
  `IntermediateLayerGetter` (layer2/3/4 → 512/1024/2048 kanal).
- FPN (`retinaface_net.py:66-98`): 3 level, semua ke 256 kanal.
- SSH (`retinaface_net.py:36-64`): 3 modul (satu per level FPN).
- Tiga head per level (`retinaface_net.py:138-196`, `make_*_head(fpn_num=3,
  inchannels=256, anchor_num=2)`):
  - ClassHead: 2 logit per anchor (latar / wajah).
  - BboxHead: 4 nilai per anchor (offset box).
  - LandmarkHead: 10 nilai per anchor (5 titik × 2 koordinat).
- `forward` (`retinaface.py:120-143`): fase `'test'` → klasifikasi di-`softmax(dim=-1)`;
  output `(bbox_regressions, conf_softmax, ldm_regressions)` yang digabung
  (`torch.cat(..., dim=1)`) atas 3 level.

## §2.3 Transform input deteksi — `RetinaFace.transform`
(`facexlib/detection/retinaface.py:165-190`)

- `target_size=1600`, `max_size=2150` (`retinaface.py:84`) — **TIDAK BERLAKU** di jalur
  produksi karena `use_origin_size=True` (default `detect_faces`, baris 197):
  `resize = 1`, gambar TIDAK di-resize (catatan: bila `use_origin_size=False`,
  resize = 1600/min(H,W), dibatasi agar max(H,W)×resize ≤ 2150, interpolasi
  `cv2.INTER_LINEAR`).
- Gambar ke float32, transpose ke (1, 3, H, W) — **tanpa** pembagian 255.
- Pengurangan mean BGR (`retinaface.py:86,203`): `image = image - mean_tensor`,
  `mean_tensor = [104, 117, 123]` (B, G, R) sebagai tensor (1,1,1,3)... tepatnya
  `torch.tensor([[[[104.]], [[117.]], [[123.]]]])` bentuk (1,3,1,1) — dikurangkan
  per kanal: B−104, G−117, R−123. **Tidak ada pembagian std.**
- Tensor bentuk: (1, 3, H, W) float32. Kartu: (1, 3, 520, 560).

## §2.4 PriorBox (anchor)
(`facexlib/detection/retinaface_utils.py:8-33`)

- `feature_maps = [[ceil(H/step), ceil(W/step)] for step in [8,16,32]]`.
- Tiap sel feature map × tiap `min_size` → 1 anchor (cx, cy, s_kx, s_ky) ternormalisasi
  [0,1]: `cx=(j+0.5)*step/W`, `cy=(i+0.5)*step/H`, `s_kx=min_size/W`, `s_ky=min_size/H`.
- Jumlah anchor (INFERENSI, confidence TINGGI — aritmetika eksak dari rumus):
  untuk input Kartu 560×520 (W=560, H=520):
  level 0 (step 8): ceil(520/8)×ceil(560/8) = 65×70 = 4.550 sel × 2 ukuran = 9.100;
  level 1 (step 16): 33×35 = 1.155 × 2 = 2.310;
  level 2 (step 32): 17×18 = 306 × 2 = 612.
  **Total = 12.022 anchor.** Untuk gambar lain, hitung ulang dari rumus yang sama
  (jumlah anchor BERGANTUNG pada ukuran input — risiko port, lihat §10 R2).
- `clip=False` → anchor di luar [0,1] tidak di-clip.

## §2.5 Decode + threshold + NMS — `RetinaFace.detect_faces`
(`facexlib/detection/retinaface.py:192-233`)

1. Forward → `(loc, conf, landmarks, priors)`.
2. Decode box (`retinaface_utils.py:254-271`, `variance=[0.1, 0.2]`):
   `cx = prior_cx + loc_x * 0.1 * prior_w`; `cy = prior_cy + loc_y * 0.1 * prior_h`;
   `w = prior_w * exp(loc_w * 0.2)`; `h = prior_h * exp(loc_h * 0.2)`;
   lalu ke sudut: `x1 = cx − w/2`, `y1 = cy − h/2`, `x2 = cx + w/2`, `y2 = cy + h/2`.
   Dikalikan `scale = [W, H, W, H]` dan dibagi `resize` (=1) → koordinat piksel asli.
3. Decode landmark (`retinaface_utils.py:274-294`): tiap titik
   `pt = prior_center + pre * 0.1 * prior_size`, dikali `scale1` (10 elemen
   [W,H]×5) / resize.
4. Skor = `conf[:, 1]` (kolom wajah setelah softmax).
5. **Ambang confidence: skor > 0,97** — BUKAN 0,8 default `detect_faces`!
   `FaceRestoreHelper.get_face_landmarks_5` memanggil
   `self.face_det.detect_faces(input_img, 0.97)` (helper:141-142, argumen posisi
   ke-2 = `conf_threshold`). Ini ambang SANGAT ketat (hanya deteksi sangat yakin).
6. Urutkan skor menurun.
7. **NMS IoU = 0,4** (`nms_threshold` default, `retinaface.py:196,227`).
   `py_cpu_nms` (`retinaface_utils.py:39-47`): meski bernama "Pure Python NMS",
   implementasinya mendelegasikan ke **`torchvision.ops.nms(boxes, scores,
   iou_threshold=0.4)`** — NMS biasa (bukan batched, bukan soft-NMS).
8. Return: array (N, 15) float32 — kolom:
   `[x1, y1, x2, y2, score, le_x, le_y, re_x, re_y, nose_x, nose_y,
   ml_x, ml_y, mr_x, mr_y]`
   dengan urutan landmark FAKTA dari `decode_landm` (pasangan pre[:,0:2], [:,2:4],
   [:,4:6], [:,6:8], [:,8:10]): **mata kiri, mata kanan, hidung, mulut kiri,
   mulut kanan**. (Nama "kiri/kanan" dari sudut pandang gambar.)

## §2.6 Filter di helper — `get_face_landmarks_5`
(`facexlib/utils/face_restoration_helper.py:123-177`, dipanggil `utils.py:111`)

- `resize=None` → `scale=1`, input ukuran penuh (tidak ada resize
  `INTER_LANCZOS4` di jalur ini — cabang `resize is not None` tidak terpakai).
- **Filter jarak mata:** `eye_dist = ||(bbox[5]−bbox[7], bbox[6]−bbox[8])||`
  = jarak Euclidean mata kiri–mata kanan dalam piksel gambar asli; wajah dengan
  `eye_dist < 5` **dibuang** (`eye_dist_threshold=5`, `utils.py:111`).
  Untuk wajah Kartu (lebar ~100 px di cutout 280×260, ~200 px setelah Real-ESRGAN
  2×), jarak mata ≫ 5 — filter ini hanya membuang deteksi palsu kecil.
- Landmark yang disimpan: 5 titik dari kolom bbox 5..14
  (`landmark = [[bbox[i], bbox[i+1]] for i in range(5, 15, 2)]`, helper:160-162).
- `det_faces` menyimpan `bbox[0:5]` = [x1, y1, x2, y2, score].
- `only_center_face=False` (produksi) → TIDAK ada pemilihan satu wajah; semua wajah
  yang lolos diproses berurutan. `only_keep_largest=False` juga.
  (Bila `only_center_face=True`: pilih wajah yang pusat box-nya terdekat dengan
  pusat gambar, `get_center_face`, helper:34-46.)
- Bila 0 wajah → return 0; `align_warp_face` tidak jalan; `cropped_faces` kosong;
  `enhance` tetap jalan (loop restore kosong) dan `paste_faces_to_input_image`
  mengembalikan background resize saja. **Tidak ada exception bila wajah tidak
  ditemukan** — perilaku ini harus direplikasi (bukan fail).
- `pad_blur=False` (default helper di `GFPGANer`, `utils.py:79-87`) → seluruh cabang
  pad/blur di `get_face_landmarks_5` (helper:182-232) TIDAK jalan.

---

# §3. ALIGN + CROP — template landmark 512×512

## §3.1 Template wajah (FAKTA eksak)
(`facexlib/utils/face_restoration_helper.py:67-79`)

`template_3points=False` (default) → template 5 titik FFHQ untuk 512×512:

```
face_template (512x512) = [
  [192.98138, 239.94708],   # mata kiri
  [318.90277, 240.19360],   # mata kanan
  [256.63416, 314.01935],   # hidung
  [201.26117, 371.41043],   # mulut kiri
  [313.08905, 371.15118],   # mulut kanan
]
```

- `face_template = template * (face_size / 512.0)` dengan `face_size=512` → faktor 1,0
  (tidak berubah). `crop_ratio=(1,1)` → tidak ada offset tambahan
  (`face_size=(512,512)`, helper:60-62).
- (Template 3 titik `[[192,240],[319,240],[257,371]]` hanya bila
  `template_3points=True` — TIDAK dipakai.)

## §3.2 Estimasi affine — `align_warp_face`
(`facexlib/utils/face_restoration_helper.py:234-264`)

- `affine_matrix = cv2.estimateAffinePartial2D(landmark, face_template,
  method=cv2.LMEDS)[0]` — partial affine 2×3 (skala + rotasi + translasi,
  TANPA shear), diestimasi robust dengan **LMEDS** (least-median-of-squares).
  Komentar kode: "use cv2.LMEDS method for the equivalence to skimage transform".
  Hanya elemen `[0]` (matriks) dipakai; inliers `[1]` dibuang.
- Matriks disimpan di `self.affine_matrices` (per wajah, urutan deteksi).
- **Risiko port utama** (§10 R1): LMEDS adalah estimator iteratif data-dependent
  (sampling acak + median residual) — hasilnya deterministik hanya bila seed/RNG
  OpenCV sama; reimplementasi eksak di Rust butuh port algoritma LMEDS OpenCV
  (bukan sekadar least-squares).

## §3.3 Warp + crop

- `cropped_face = cv2.warpAffine(input_img, affine_matrix, (512, 512),
  borderMode=BORDER_CONSTANT, borderValue=(135, 133, 132))`
  (`face_restoration_helper.py:257-258`).
- Ukuran output: **(512, 512)** = `self.face_size`.
- Interpolasi: default `warpAffine` = **`INTER_LINEAR`** (tidak ditulis eksplisit —
  default OpenCV).
- Nilai border: **(135, 133, 132) BGR** ("gray") — piksel di luar gambar asli diisi
  abu-abu ini, BUKAN hitam. Ini penting: tepi crop yang keluar dari frame berisi
  abu-abu, dan GFPGAN melihatnya sebagai bagian wajah.
- `border_mode` default `'constant'` (parameter `align_warp_face`).
- Hasil: `self.cropped_faces`, BGR uint8 (512, 512, 3) per wajah, urutan = urutan
  deteksi (skor menurun setelah NMS).

---

# §4. GFPGAN FORWARD — `GFPGANv1Clean` (arch='clean')

## §4.0 Konstruksi — `GFPGANer.__init__`
(`gfpgan/utils.py:32-100`)

```python
GFPGANer(model_path, upscale=2, arch='clean', channel_multiplier=2,
         bg_upsampler=None, device=None)
# produksi Kartu: upscale=1, arch='clean', channel_multiplier=2,
#                 bg_upsampler=None, device='cpu'
```

- `arch='clean'` → `GFPGANv1Clean(out_size=512, num_style_feat=512,
  channel_multiplier=2, decoder_load_path=None, fix_decoder=False, num_mlp=8,
  input_is_latent=True, different_w=True, narrow=1, sft_half=True)`
  (`utils.py:40-53`).
- `fix_decoder=False` (clean) vs `True` (original) — hanya relevan saat training.
- Bobot: `torch.load(model_path)`; kunci `'params_ema'` bila ada, else `'params'`
  (`utils.py:92-97`); `load_state_dict(..., strict=True)`. File GFPGANv1.4.pth
  berisi **285 tensor** di bawah `'params_ema'` (terukur dari disk).
- `FaceRestoreHelper(upscale=1, face_size=512, crop_ratio=(1,1),
  det_model='retinaface_resnet50', save_ext='png', use_parse=True, device='cpu',
  model_rootpath='gfpgan/weights')` (`utils.py:79-87`).
- `device='cpu'` eksplisit di semua script produksi; `torch.set_num_threads(2)`
  di `upscale_kartu_390.py` (hanya kecepatan; lihat catatan numerik §10 R9).

## §4.1 Normalisasi input/output di `enhance`
(`gfpgan/utils.py:118-135`, `basicsr/utils/img_util.py:9-95`)

Per wajah `cropped_face` (BGR uint8, 512×512):

1. `cropped_face / 255.` → float64 [0, 1] (pembagian numpy atas uint8 → float64).
2. `img2tensor(..., bgr2rgb=True, float32=True)` (`img_util.py:9-36`):
   `cv2.cvtColor(img, COLOR_BGR2RGB)` (bila dtype float64 → cast float32 dulu),
   lalu `transpose(2,0,1)` → tensor (3, 512, 512) float32, kanal **RGB**.
3. `normalize(t, (0.5,0.5,0.5), (0.5,0.5,0.5), inplace=True)` (torchvision):
   **`x_norm = (x − 0.5) / 0.5 = 2x − 1`**, kisaran **[-1, 1]**.
4. `unsqueeze(0)` → (1, 3, 512, 512), ke device.
5. Forward (§4.2–§4.4) → output tensor (1, 3, 512, 512), kisaran ~[-1, 1]
   (TIDAK ada tanh di ujung decoder — lihat §4.4).
6. `tensor2img(output.squeeze(0), rgb2bgr=True, min_max=(-1, 1))`
   (`img_util.py:38-95`):
   - `.clamp_(-1, 1)` (in-place), lalu `(x − (−1)) / (1 − (−1)) = (x+1)/2` → [0, 1].
   - transpose ke (512, 512, 3), `cv2.cvtColor(RGB2BGR)`.
   - `out_type=np.uint8`: `img_np = (img_np * 255.0).round()` — **PEMBULATAN
     round-half-even numpy** (bukan truncasi!), lalu `.astype(np.uint8)`.
7. `restored_face.astype('uint8')` (redundan — sudah uint8).
8. Bila forward melempar `RuntimeError` → **`restored_face = cropped_face`**
   (fallback diam-diam, `utils.py:128-131`): wajah input dipakai apa adanya,
   TANPA pesan error selain `print`. Port Rust harus memutuskan perilaku yang
   sama (lihat §10 R8).

## §4.2 Encoder UNet — `GFPGANv1Clean.forward`
(`gfpgan/archs/gfpganv1_clean_arch.py:277-324`, `__init__` 174-275)

`log_size = log2(512) = 9`. `narrow=1` → `unet_narrow = 0.5`.
Tabel kanal encoder (`channel_multiplier=2`):

| Tahap | Operasi | Kanal in → out | Resolusi |
|---|---|---|---|
| `conv_body_first` | Conv2d 1×1 | 3 → **32** | 512×512 |
| down ×7 (`ResBlock`, mode='down') | LeakyReLU(0.2) → Conv 3×3 → bilinear ×0.5 → LeakyReLU → Conv 3×3; skip Conv 1×1 | 32→64→128→256→256→256→256→256 | 512→256→128→64→32→16→8→4 |
| `final_conv` | Conv2d 3×3 + LeakyReLU(0.2) | 256 → 256 | 4×4 |
| `final_linear` | Linear | 256×4×4 = 4096 → **8192** | — |
| up ×7 (`ResBlock`, mode='up') | seperti down, bilinear ×2 | 256→256→256→256→256→128→64→32 | 4→8→16→32→64→128→256→512 |
| `toRGB` ×7 | Conv2d 1×1 → 3 kanal | 256/256/256/256/128/64/32 → 3 | 8…512 |

- `ResBlock` (`gfpganv1_clean_arch.py:120-151`): `conv1` (3×3, in→in) +
  `leaky_relu_(0.2)` + `F.interpolate(scale_factor, bilinear, align_corners=False)`
  + `conv2` (3×3, in→out) + `leaky_relu_`; skip: interpolate + Conv 1×1 (tanpa bias);
  `out = out + skip`. **Tidak ada normalisasi (BN/IN) di encoder.**
- `style_code`: `final_linear(feat.view(B, -1))` → (B, 8192); `different_w=True` →
  `view(B, 16, 512)` (16 = `num_latent`, lihat §4.4).
- Skip UNet: `unet_skips` disimpan tiap level down (insert(0, ...)), lalu
  `feat = feat + unet_skips[i]` sebelum tiap `ResBlock` up (penjumlahan, bukan concat).
- Kondisi SFT: tiap level up menghasilkan `scale = condition_scale[i](feat)` dan
  `shift = condition_shift[i](feat)`, masing-masing `Sequential(Conv2d(ch,ch,3,1,1),
  LeakyReLU(0.2), Conv2d(ch,ch,3,1,1))` — dengan `sft_half=True`, kanal output
  kondisi = kanal feat level itu: **[256, 256, 256, 256, 128, 64, 32]**
  (level 8, 16, 32, 64, 128, 256, 512). Total 14 kondisi (7 scale + 7 shift),
  disimpan berurutan `[scale0, shift0, scale1, shift1, …]`.
- `return_rgb=False` di `enhance` → `out_rgbs` (dari `toRGB`) dihitung TAPI dibuang
  (return value `[0]` saja yang dipakai, `utils.py:125`).

## §4.3 Decoder StyleGAN2 + SFT — `StyleGAN2GeneratorCSFT`
(`gfpgan/archs/gfpganv1_clean_arch.py:11-118`, `gfpgan/archs/stylegan2_clean_arch.py`)

- `num_layers = (9−2)×2+1 = 15` StyleConv; `num_latent = 9×2−2 = 16`
  (`stylegan2_clean_arch.py:244-245`).
- Kanal decoder (tanpa faktor 0.5 — beda dari encoder!):
  `{'4':512, '8':512, '16':512, '32':512, '64':512, '128':256, '256':128, '512':64}`.
- `constant_input`: parameter terlatih (1, 512, 4, 4), di-`repeat` per batch.
- `style_conv1`: StyleConv 512→512 (3×3, tanpa upsample); `to_rgb1`: ToRGB 512→3
  (1×1, tanpa upsample).
- 7 level (`style_convs` + `to_rgbs`): tiap level 2 StyleConv (pertama
  `sample_mode='upsample'` = bilinear ×2 sebelum konvolusi) + 1 ToRGB
  (1×1, `upsample=True` — skip di-interpolasi ×2 lalu dijumlah):
  (512→512 @8), (512→512 @16), (512→512 @32), (512→512 @64),
  (512→256 @128), (256→128 @256), (128→64 @512).
- **SFT** (`gfpganv1_clean_arch.py:34-118`, loop decoder): setelah `conv1` tiap
  level, bila `i < len(conditions)`: `out` dibelah 2 di kanal
  (`torch.split(out, out.size(1)//2, dim=1)`); separuh KEDUA dimodulasi:
  `out_sft = out_sft * conditions[i−1] + conditions[i]`, lalu `cat` kembali.
  Indeks `i` decoder = 1, 3, 5, 7, 9, 11, 13 → pasangan kondisi (0,1), (2,3), …,
  (12,13). Kanal `out_sft` = kanal_out/2 = [256, 256, 256, 256, 128, 64, 32] —
  **persis sama** dengan kanal kondisi §4.2 (konsistensi ini WAJIB dicek saat export:
  bila tidak cocok, broadcast gagal).
- `StyleConv` (`stylegan2_clean_arch.py:106-139`):
  `ModulatedConv2d(x, style) * sqrt(2)` → `+ weight * noise` → `+ bias` →
  `LeakyReLU(0.2, inplace)`.
- `ModulatedConv2d` (`stylegan2_clean_arch.py:24-104`):
  - Modulasi: `style` (B, 512) → `Linear(512 → in_ch)` (bias di-init 1) →
    `weight = base_weight * style` (bentuk (B, out_ch, in_ch, 3, 3)).
  - Demodulasi (`demodulate=True`; ToRGB memakai `False`):
    `demod = rsqrt(sum(weight², dim=[2,3,4]) + 1e-8)`; `weight *= demod`.
  - `weight.view(B*out_ch, in_ch, 3, 3)`; input `view(1, B*in_ch, H, W)`;
    **`F.conv2d(..., groups=B)`** — konvolusi grup dengan grup = ukuran batch
    (inilah yang membuat export ONNX sensitif terhadap batch, §10 R3).
  - Upsample (bila `sample_mode='upsample'`): `F.interpolate` bilinear
    `align_corners=False` ×2 SEBELUM konvolusi. Padding = 1 (kernel 3×3).
  - `weight` dasar di-init `randn / sqrt(in_ch * 9)`; bias ModulatedConv2d = TIDAK
    ADA (bias ada di StyleConv, bentuk (1, out_ch, 1, 1), init 0).
- `ToRGB` (`stylegan2_clean_arch.py:141-175`): ModulatedConv2d 1×1, `demodulate=False`
  + bias (1, 3, 1, 1); `out = conv + bias`; bila `skip is not None` dan `upsample`:
  `skip = interpolate(skip, ×2, bilinear)`; `out = out + skip`.
- `NormStyleCode` + style MLP (8× Linear 512→512 + LeakyReLU 0.2) **TIDAK dipakai**
  di jalur ini: `input_is_latent=True` → `style_code` (16, 512) dipakai langsung
  sebagai latent (`gfpganv1_clean_arch.py:277-324` → decoder `input_is_latent=True`).
- Output decoder: (B, 3, 512, 512), TANPA tanh/aktivasi akhir (jumlah ToRGB mentah).
  Nilai di luar [-1, 1] dipotong di `tensor2img` (§4.1 langkah 6).

## §4.4 Noise — sumber non-determinisme (INTI Tahap 4)

- **15 buffer noise** terdaftar di `StyleGAN2GeneratorClean.__init__`
  (`stylegan2_clean_arch.py:253-256`):
  `self.noises.register_buffer(f'noise{layer_idx}', torch.randn(1, 1, res, res))`
  untuk `layer_idx` 0..14. Bentuk terukur dari `GFPGANv1.4.pth` (`params_ema`):

| Buffer | Bentuk | Dipakai di |
|---|---|---|
| noise0 | (1, 1, 4, 4) | `style_conv1` |
| noise1 | (1, 1, 8, 8) | level 8, conv1 |
| noise2 | (1, 1, 8, 8) | level 8, conv2 |
| noise3 | (1, 1, 16, 16) | level 16, conv1 |
| noise4 | (1, 1, 16, 16) | level 16, conv2 |
| noise5 | (1, 1, 32, 32) | level 32, conv1 |
| noise6 | (1, 1, 32, 32) | level 32, conv2 |
| noise7 | (1, 1, 64, 64) | level 64, conv1 |
| noise8 | (1, 1, 64, 64) | level 64, conv2 |
| noise9 | (1, 1, 128, 128) | level 128, conv1 |
| noise10 | (1, 1, 128, 128) | level 128, conv2 |
| noise11 | (1, 1, 256, 256) | level 256, conv1 |
| noise12 | (1, 1, 256, 256) | level 256, conv2 |
| noise13 | (1, 1, 512, 512) | level 512, conv1 |
| noise14 | (1, 1, 512, 512) | level 512, conv2 |

  Pemetaan indeks → pemakaian (`gfpganv1_clean_arch.py:34-118`): `style_conv1`
  ← noise[0]; `zip(style_convs[::2], style_convs[1::2], noise[1::2], noise[2::2])`
  → conv1 level ← noise ganjil, conv2 level ← noise genap.
- **Nilai buffer berasal dari checkpoint** (`load_state_dict`, `strict=True`):
  `torch.randn` di `__init__` HANYA nilai awal sebelum load — setelah load,
  buffer = noise terlatih dari `GFPGANv1.4.pth`. Export ONNX WAJIB memakai nilai
  checkpoint ini, bukan `randn` baru.
- **Bobot noise per StyleConv** (`StyleConv.weight`, skalar (1,), init 0):
  terukur dari checkpoint: `style_conv1.weight = −0.00351`,
  `style_convs.0.weight = −0.00283`, `style_convs.1.weight = +0.00020` (contoh —
  semua 15 bernilai kecil tapi TAK NOL). Rumus injeksi
  (`stylegan2_clean_arch.py:126-139`):
  `out = out + self.weight * noise`, dengan `noise` bentuk (B, 1, H, W)
  (broadcast ke semua kanal).
- **Jalur acak (default):** `randomize_noise=True` (default `GFPGANv1Clean.forward`,
  baris 277) → `noise = [None] * 15` → tiap `StyleConv.forward` menjalankan
  `noise = out.new_empty(B, 1, H, W).normal_()` (baris 134-136) — noise BARU dari
  RNG global torch SETIAP forward. Inilah penyebab baseline Tahap 1:
  default run1 vs run2 = PSNR **56,31 dB**, max|diff| 9, 28,55% piksel berubah.
- **Jalur fixed-noise:** `randomize_noise=False` → `noise = [getattr(self.noises,
  f'noise{i}') for i in range(15)]` (baris 325-327 di `stylegan2_clean_arch.py`,
  dan pola sama di `gfpganv1_clean_arch.py:34-118`). Hasil bit-identik
  (Tahap 1: md5 `07caa024…` sama untuk 2 run).

## §4.5 Bukti `weight=0.5` NO-OP (lengkap)

1. `enhance(self, img, has_aligned=False, only_center_face=False, paste_back=True,
   weight=0.5)` — `weight` parameter formal (`gfpgan/utils.py:102`).
2. Satu-satunya pemakaian: `output = self.gfpgan(cropped_face_t, return_rgb=False,
   weight=weight)[0]` (`utils.py:125`).
3. `GFPGANv1Clean.forward(self, x, return_latents=False, return_rgb=True,
   randomize_noise=True, **kwargs)` (`gfpganv1_clean_arch.py:277`) — tidak ada
   parameter bernama `weight`; `weight` jatuh ke `**kwargs`.
4. Badan forward (277–324) TIDAK PERNAH membaca `kwargs` — tidak ada `kwargs[`,
   `kwargs.get`, atau `**kwargs` lanjutan ke decoder (decoder dipanggil dengan
   argumen eksplisit `return_latents`, `input_is_latent`, `randomize_noise` saja).
5. `StyleGAN2GeneratorCSFT.forward` (34–118) juga tidak punya parameter `weight`.
6. **Kesimpulan: `weight` tidak berpengaruh sama sekali di 1.3.8.**
   Port Rust/ONNX TIDAK BOLEH mengimplementasikan "blend 0.5" apa pun.
   (Untuk konteks: di beberapa versi/skrip GFPGAN lama, `weight` sempat dipakai
   untuk pencampuran — di 1.3.8 tidak. Jangan tiru dokumentasi lama.)

## §4.6 Cara fixed-noise yang BENAR (patch forward — metode Tahap 1)

`enhance()` tidak meneruskan `randomize_noise`, jadi satu-satunya cara adalah
di bawah level `enhance` (temuan Tahap 1 §3):

- **Opsi A — patch forward instance (dipakai eksperimen Tahap 1):**
  ```python
  orig_forward = restorer.gfpgan.forward
  def fixed_forward(x, **kw):
      kw['randomize_noise'] = False
      return orig_forward(x, **kw)
  restorer.gfpgan.forward = fixed_forward
  # lalu panggil restorer.enhance(...) seperti biasa
  ```
  `GFPGANv1Clean.forward` menerima `randomize_noise` sebagai parameter bernama
  (baris 277) dan meneruskannya ke decoder (`... randomize_noise=randomize_noise`,
  baris ~320). Patch ini TIDAK mengubah `enhance` — seluruh langkah 1–9 §1
  tetap sama, hanya noise yang diganti buffer checkpoint.
- **Opsi B — panggil forward langsung:** replikasi langkah 5–7 §4.1 secara manual
  (img2tensor → normalize → `restorer.gfpgan(t, return_rgb=False,
  randomize_noise=False)[0]` → tensor2img), lalu paste-back manual bila perlu.
  Lebih banyak kode tiruan → Opsi A direkomendasikan untuk harness.
- **Yang TIDAK bisa:** `restorer.enhance(..., randomize_noise=False)` —
  `TypeError` (parameter tidak ada). Jangan tulis itu di skrip mana pun.
- Harness parity Tahap 4 (§7) memakai Opsi A di kedua sisi pembanding
  (referensi Python fixed-noise vs kandidat Rust/ONNX fixed-noise).
  Script siap-jalan (BELUM dieksekusi agen ini — lihat VALIDASI §(c)):
  `scripts/run_gfpgan_fixed_noise.py`.

---

# §5. PARSING WAJAH — ParseNet (mask paste-back)

## §5.0 Pemakaian di helper

- `FaceRestoreHelper.__init__`: `self.use_parse = True` dan
  `self.face_parse = init_parsing_model(model_name='parsenet', device=...,
  model_rootpath=...)` — dipanggil dari `GFPGANer.__init__` (`utils.py:79-87`).
- `init_parsing_model` (`facexlib/parsing/__init__.py:8-24`):
  `model_name='parsenet'` → `ParseNet(in_size=512, out_size=512, parsing_ch=19)`,
  URL resmi `.../v0.2.2/parsing_parsenet.pth` (tidak diunduh bila file ada).
  `load_state_dict(..., strict=True)`; kunci `.pth` TANPA prefix `'module.'`
  (terukur: `encoder.0.conv2d.weight`, … — 238 tensor).
- ParseNet HANYA dipanggil di `paste_faces_to_input_image` bila `use_parse=True`
  (helper:304-331). Bila `use_parse=False`, mask diganti kotak + erosi + blur
  (helper:332-352) — jalur ini TIDAK dipakai produksi (didokumentasikan singkat
  di §6.4 untuk kelengkapan).

## §5.1 Arsitektur ParseNet
(`facexlib/parsing/parsenet.py:140-194`)

Parameter konstruksi: `in_size=512, out_size=512, min_feat_size=32, base_ch=64,
parsing_ch=19, res_depth=10, relu_type='LeakyReLU', norm_type='bn',
ch_range=[32, 256]`.

- `down_steps = log2(512 // 32) = 4`; `up_steps = log2(512 // 32) = 4`.
- Encoder: `ConvLayer(3, 64, 3)` (stride 1) + 4× `ResidualBlock` down
  (stride 2): kanal 64→128→256→256→256 (clip atas 256; `head_ch` internal
  terus berlipat 64→128→256→512→1024 — yang di-clip hanya kanal bloknya).
  Resolusi: 512→256→128→64→32. Body bekerja pada 32×32, 256 kanal.
- Body: 10× `ResidualBlock(256, 256)` (tanpa resample).
- Decoder: 4× `ResidualBlock` up (nearest ×2): kanal 256→256→256→128→64;
  resolusi 32→64→128→256→512. Kanal akhir 64 — TERBUKTI dari bobot:
  `out_mask_conv.conv2d.weight` bentuk (19, 64, 3, 3) dan
  `out_img_conv.conv2d.weight` bentuk (3, 64, 3, 3) (terukur dari `.pth`).
- `ResidualBlock` (`parsenet.py:113-137`): shortcut (identitas bila kanal sama,
  else `ConvLayer` 3×3) + `conv1` + `conv2`, `identity + res`;
  default `relu_type='prelu'` (PReLU per-kanal), `norm_type='bn'`
  (BatchNorm2d affine=True — saat eval memakai statistik tersimpan, BUKAN batch).
- `ConvLayer` (`parsenet.py:74-110`): `ReflectionPad2d(ceil((k−1)/2))` (=1 untuk
  k=3) → Conv2d (stride 2 bila `scale='down'`, 1 bila lain) → Norm → Relu.
  `scale='up'` → `F.interpolate(..., scale_factor=2, mode='nearest')` SEBELUM pad+conv.
  Bias conv = False bila norm BN (karena `if norm_type in ['bn']: bias = False`).
- `forward` (`parsenet.py:188-194`):
  `feat = encoder(x)`; `x = feat + body(feat)`; `x = decoder(x)`;
  `out_img = out_img_conv(x)`; `out_mask = out_mask_conv(x)`;
  **`return out_mask, out_img`** — mask DULU. Helper memakai `[0]` = mask logits
  (1, 19, 512, 512). `out_img` (RGB hasil rekonstruksi parsing) TIDAK PERNAH dipakai
  di pipeline ini.

## §5.2 Kelas parsing (19) + MASK_COLORMAP

- `out = face_parse(face_input)[0]` → `out.argmax(dim=1)` → peta kelas
  (512, 512), nilai 0–18 (helper:309-310).
- Nama kelas (INFERENSI, confidence TINGGI — urutan standar CelebAMask-HQ yang
  dipakai facexlib; TIDAK ADA daftar nama di kode facexlib; bukti konsistensi:
  MASK_COLORMAP di bawah mengecualikan persis kelas non-wajah):

| Id | Kelas | Di mask? |
|---|---|---|
| 0 | background | TIDAK (0) |
| 1 | skin | YA (255) |
| 2 | nose | YA |
| 3 | eye_g (kacamata) | YA |
| 4 | l_eye | YA |
| 5 | r_eye | YA |
| 6 | l_brow | YA |
| 7 | r_brow | YA |
| 8 | l_ear | YA |
| 9 | r_ear | YA |
| 10 | mouth | YA |
| 11 | u_lip | YA |
| 12 | l_lip | YA |
| 13 | hair | YA |
| 14 | hat | TIDAK (0) |
| 15 | earring | YA |
| 16 | neck | TIDAK (0) |
| 17 | neck_l | TIDAK (0) |
| 18 | cloth | TIDAK (0) |

- `MASK_COLORMAP` (helper:313, FAKTA eksak):
  `[0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 255, 0, 0, 0]`
  — `mask[out == idx] = color` per kelas (helper:314-315). Mask awal float64
  (`np.zeros(out.shape)`), nilai 0 atau 255.

## §5.3 Blur + tepi mask (FAKTA eksak — helper:316-331)

1. `mask = cv2.GaussianBlur(mask, (101, 101), 11)` — kernel 101×101, sigma 11,
   borderType default OpenCV = `BORDER_REFLECT_101` (BORDER_DEFAULT).
2. Diulang SEKALI LAGI dengan parameter yang sama (dua kali total — BUKAN sekali).
3. **Nol-kan border 10 px:** `thres = 10`;
   `mask[:10, :] = 0; mask[-10:, :] = 0; mask[:, :10] = 0; mask[:, -10:] = 0`.
   (Fungsi: menghapus tepi hitam/buram hasil warp; wajah hasil restore TIDAK
   pernah menempel sampai tepi gambar paste-back.)
4. `mask = mask / 255.` → float [0, 1].
5. `mask = cv2.resize(mask, restored_face.shape[:2])` — dsize = (512, 512) =
   ukuran yang sama (no-op untuk wajah 512×512). CATATAN: argumen kedua
   `cv2.resize` adalah (width, height) sementara `shape[:2]` adalah
   (height, width) — keduanya 512 sehingga tidak teramati; jangan tiru pola ini
   untuk ukuran non-persegi.
6. `mask = cv2.warpAffine(mask, inverse_affine, (w_up, h_up), flags=3)` —
   `flags=3` = **interpolasi `INTER_AREA`** (konstanta OpenCV: NEAREST=0, LINEAR=1,
   CUBIC=2, AREA=3). Berbeda dari warp wajah (default INTER_LINEAR, §6.2)!
   Border default (0) — luar mask = 0 (tidak ada wajah).
7. `inv_soft_mask = mask[:, :, None]` → (H_up, W_up, 1) float64.

## §5.4 Input ParseNet (normalisasi)

- `face_input = cv2.resize(restored_face, (512, 512), interpolation=INTER_LINEAR)`
  (helper:306) — no-op ukuran (restored_face sudah 512×512).
- `img2tensor(face_input.astype('float32') / 255., bgr2rgb=True, float32=True)`
  (helper:307; `facexlib/utils/misc.py:img2tensor` — fungsi yang sama polanya
  dengan basicsr: BGR→RGB, (3,512,512) float32).
- `normalize(face_input, (0.5,0.5,0.5), (0.5,0.5,0.5), inplace=True)` → [-1, 1].
- `unsqueeze(0)` → (1, 3, 512, 512); `face_parse(...)` di `torch.no_grad()`.
- PERHATIAN: ParseNet menerima wajah HASIL RESTORE (bukan wajah asli) sebagai
  input — mask dihitung dari wajah yang sudah diperbaiki GFPGAN.

---

# §6. PASTE-BACK — `paste_faces_to_input_image`

(`facexlib/utils/face_restoration_helper.py:281-365`)

## §6.1 Background

- `h_up, w_up = int(h * upscale_factor), int(w * upscale_factor)` — produksi
  `upscale_factor=1` → ukuran sama dengan input. Kartu: (520, 560).
- `bg_upsampler=None` → `upsample_img = cv2.resize(input_img, (w_up, h_up),
  interpolation=INTER_LANCZOS4)` (helper:287). **Meski ukurannya sama, resize
  tetap dijalankan** (LANCZOS4 atas ukuran identik — hampir identitas; port Rust
  harus memverifikasi apakah hasil resize-sama-ukuran ini bit-identik dengan input
  atau ada selisih ±1; lihat Lampiran A butir A9).
- Bila `bg_upsampler` ada (bukan produksi Kartu): `bg_img = upsampler.enhance(img,
  outscale=upscale)[0]` lalu tetap di-resize ke (w_up, h_up) LANCZOS4.
- Assert: `len(restored_faces) == len(inverse_affine_matrices)`, bila tidak —
  `AssertionError` (helper:292).

## §6.2 Inverse affine

- `get_inverse_affine` (helper:266-276): per wajah,
  `inverse_affine = cv2.invertAffineTransform(affine_matrix)`;
  `inverse_affine *= upscale_factor` (×1 di produksi → tidak berubah).
- Di paste-back (helper:293-300): bila `upscale_factor > 1`,
  `extra_offset = 0.5 * upscale_factor`, else **`extra_offset = 0`**;
  `inverse_affine[:, 2] += extra_offset` — **di produksi = +0 (no-op)**,
  TAPI perhatikan: operasi ini mengubah matriks tersimpan in-place (bila
  `paste_faces_to_input_image` dipanggil 2× tanpa `get_inverse_affine` ulang,
  offset menumpuk — tidak terjadi di `enhance` karena sekali jalan).
- `inv_restored = cv2.warpAffine(restored_face, inverse_affine, (w_up, h_up))`
  (helper:300) — default: interpolasi **INTER_LINEAR**, borderMode
  **BORDER_CONSTANT**, borderValue 0 (hitam). Wajah 512×512 di-warp balik ke
  posisi/orientasi/skala aslinya di gambar ukuran penuh.

## §6.3 Rumus blend (use_parse=True — jalur produksi)

Per wajah, berurutan (wajah berikutnya menimpa yang sebelumnya di area mask
yang tumpang tindih):

```
pasted_face   = inv_restored                                  # (H_up, W_up, 3) uint8
inv_soft_mask = mask_parse_warp                               # (H_up, W_up, 1) float64 [0,1]
upsample_img  = inv_soft_mask * pasted_face
              + (1 - inv_soft_mask) * upsample_img            # float64
```

- Perkalian dalam float64 (mask dari `np.zeros` float64, §5.2).
- Setelah SEMUA wajah: `upsample_img.astype(np.uint8)` — **TRUNCASI** (bukan
  `.round()` seperti `tensor2img`!). Beda pembulatan ini penting untuk parity
  bit-level: 200,9 → 200 di sini, tapi 201 di `tensor2img`.
- Bila `np.max(upsample_img) > 256` (tidak pernah untuk jalur uint8) → cast
  uint16 — cabang mati di produksi.
- **Kasus RGBA:** bila `upsample_img` punya 4 kanal (helper:354-357), alpha
  dipisah (`alpha = upsample_img[:, :, 3:]`), blend hanya atas 3 kanal RGB,
  lalu alpha digabung kembali. TIDAK terjadi di Kartu (input BGR 3 kanal;
  alpha ditempel script Kartu SETELAH GFPGAN).

## §6.4 Jalur tanpa parsing (TIDAK dipakai produksi — dokumentasi saja)

Bila `use_parse=False` (helper:332-352): mask = matriks 1 (512,512) float32 →
warpAffine → erosi dengan kernel `ones(2*upscale, 2*upscale)` → `pasted_face =
inv_mask_erosion * inv_restored`; `w_edge = int(sqrt(total_face_area)) // 20`;
`erosion_radius = w_edge*2`; erosi lagi → `inv_mask_center`;
`inv_soft_mask = GaussianBlur(inv_mask_center, (blur_size+1, blur_size+1), 0)`
dengan `blur_size = w_edge*2` (ukuran kernel GANJIL karena +1 — bila `blur_size`
genap, +1 membuatnya ganjil; bila sudah ganjil, +1 membuatnya genap — perilaku
OpenCV atas kernel genap di sini TIDAK diverifikasi, lihat Lampiran A butir A8).
Jalur ini tidak perlu di-port kecuali ada yang memakainya nanti.

---

# §7. JALUR KHUSUS — `has_aligned`, `only_center_face`, multi-wajah

## §7.1 `has_aligned=True` (harness wajah 512×512)

- `img = cv2.resize(img, (512, 512))` — default INTER_LINEAR (`utils.py:106-107`).
- `cropped_faces = [img]` — TANPA deteksi, TANPA landmark, TANPA affine.
- Loop restore sama (§4.1). `add_restored_face` sama.
- Return: `(cropped_faces, restored_faces, None)` — `restored_img=None` SELALU
  (`utils.py:147-148`), walau `paste_back=True`.
- **Penggunaan harness:** bandingkan `restored_faces[0]` (512×512 BGR uint8)
  referensi vs kandidat dengan `measure_gfpgan.py` — ini menguji GFPGAN forward
  MURNI tanpa RetinaFace/ParseNet/paste-back. Direkomendasikan sebagai gerbang
  pertama Tahap 4 sebelum gerbang paste-back penuh.

## §7.2 `only_center_face=True` (tidak dipakai produksi)

- `get_face_landmarks_5(only_center_face=True)` → setelah deteksi, pilih SATU
  wajah yang pusat box-nya terdekat dengan pusat gambar
  (`get_center_face`, helper:34-46, jarak Euclidean pusat box ke (w/2, h/2)).
- `only_keep_largest` (parameter lain, tidak dipakai `enhance`) → wajah dengan
  luas box terbesar (`get_largest_face`, helper:12-31; luas dihitung setelah
  clamp box ke dalam gambar).

## §7.3 Multi-wajah (produksi: `only_center_face=False`)

- Semua wajah lolos filter mata diproses; `cropped_faces`/`restored_faces`/
  `affine_matrices` berurutan = urutan skor menurun pasca-NMS.
- Paste-back: wajah dipaste BERURUTAN; di area tumpang tindih, wajah yang
  dipaste BELAKANGAN menang (blend atas hasil blend sebelumnya).
- Kartu: 1 wajah — perilaku multi-wajah tidak teramati di referensi GO.
  Harness parity Tahap 4 cukup memakai 1 wajah (Kartu); gambar multi-wajah
  dicatat sebagai uji tambahan bila ada (Lampiran A butir A10).

---

# §8. SEMUA KONSTANTA + RUMUS NORMALISASI + BENTUK TENSOR

## §8.1 Tabel konstanta (satu tempat — semua FAKTA dari bagian di atas)

| Konstanta | Nilai | Sumber |
|---|---|---|
| `face_size` | 512 × 512 | `utils.py:79-87` |
| `crop_ratio` | (1, 1) | idem |
| `out_size` (GFPGAN) | 512 | `utils.py:40-53` |
| `num_style_feat` | 512 | idem |
| `num_mlp` | 8 | idem |
| `channel_multiplier` | 2 | idem |
| `narrow` | 1 | idem |
| `sft_half` | True | idem |
| `different_w` | True | idem |
| `input_is_latent` | True | idem |
| `num_latent` | 16 | `stylegan2_clean_arch.py:245` |
| `num_layers` (noise) | 15 | `stylegan2_clean_arch.py:244` |
| `upscale` (GFPGANer) | 1 | `upscale_kartu_390.py:65` |
| `bg_upsampler` | None | idem |
| `weight` | 0.5 (NO-OP) | §4.5 |
| `eye_dist_threshold` | 5 px | `utils.py:111` |
| `conf_threshold` (deteksi) | **0,97** | helper:141 |
| `nms_threshold` | 0,4 (IoU) | `retinaface.py:196` |
| RetinaFace mean BGR | (104, 117, 123) | `retinaface.py:86` |
| RetinaFace variance | [0,1, 0,2] | `retinaface.py:44` |
| RetinaFace min_sizes | [[16,32],[64,128],[256,512]] | `retinaface.py:38` |
| RetinaFace steps | [8, 16, 32] | idem |
| Template mata kiri | (192.98138, 239.94708) | helper:73 |
| Template mata kanan | (318.90277, 240.19360) | helper:73 |
| Template hidung | (256.63416, 314.01935) | helper:73 |
| Template mulut kiri | (201.26117, 371.41043) | helper:74 |
| Template mulut kanan | (313.08905, 371.15118) | helper:74 |
| `warpAffine` borderValue | (135, 133, 132) BGR | helper:257-258 |
| Normalisasi GFPGAN | mean 0,5 / std 0,5 → `2x−1` | `utils.py:121` |
| Normalisasi ParseNet | mean 0,5 / std 0,5 → `2x−1` | helper:307-308 |
| ParseNet kelas | 19 | `parsing/__init__.py:15` |
| Mask blur | GaussianBlur (101,101), σ=11, ×2 | helper:317-318 |
| Mask border nol | 10 px keempat sisi | helper:319-323 |
| Mask warp flags | 3 (= INTER_AREA) | helper:328 |
| `extra_offset` (upscale=1) | 0 | helper:295-299 |
| Background resize | INTER_LANCZOS4 | helper:287 |
| `tensor2img` min_max | (−1, 1), `.round()` | `utils.py:127`, `img_util.py:38-95` |
| Paste-back cast akhir | `.astype(uint8)` = truncasi | helper:360-363 |
| LeakyReLU slope | 0,2 (semua) | berbagai file arch |
| ModulatedConv demod eps | 1e-8 | `stylegan2_clean_arch.py:56` |
| NormStyleCode eps | 1e-8 | `stylegan2_clean_arch.py:18` |
| StyleConv pengali | √2 (`2**0.5`) | `stylegan2_clean_arch.py:130` |

## §8.2 Bentuk tensor tiap tahap (B = jumlah wajah, produksi Kartu B=1)

| Tahap | Bentuk | Dtype | Kisaran |
|---|---|---|---|
| Input `enhance` | (520, 560, 3) BGR | uint8 | [0, 255] |
| Input RetinaFace | (1, 3, 520, 560) | float32 | B−104 dst, ~[−123, 151] |
| Deteksi out | (N, 15) | float32 | box px + skor + landmark |
| Landmark | (5, 2) per wajah | float64* | px gambar asli |
| `cropped_face` | (512, 512, 3) BGR | uint8 | [0, 255] |
| Input GFPGAN | (1, 3, 512, 512) RGB | float32 | [−1, 1] |
| Encoder feat akhir | (1, 256, 4, 4) | float32 | — |
| `style_code` | (1, 16, 512) | float32 | — |
| Kondisi SFT | 14 × (1, C, R, R), C/R §4.2 | float32 | — |
| Output GFPGAN | (1, 3, 512, 512) RGB | float32 | ~[−1, 1] (clamp di tensor2img) |
| `restored_face` | (512, 512, 3) BGR | uint8 | [0, 255] |
| Input ParseNet | (1, 3, 512, 512) RGB | float32 | [−1, 1] |
| ParseNet mask logits | (1, 19, 512, 512) | float32 | — |
| Peta kelas | (512, 512) | int64 | 0–18 |
| Mask parse | (512, 512) | float64 | 0 / 255 → [0, 1] |
| Mask warp | (520, 560) | float64 | [0, 1] |
| `restored_img` | (520, 560, 3) BGR | uint8 | [0, 255] |

\* `estimateAffinePartial2D` menerima float64 (landmark dari bbox float32 di-cast
oleh OpenCV); nilai piksel template float64. Presisi float64-vs-float32 di
langkah affine dicatat sebagai risiko kecil (§10 R7).

## §8.3 Rumus normalisasi (kumpul — jangan sampai tertukar)

1. **GFPGAN in:** `x_rgb_f32 = (BGR_uint8 / 255) [BGR→RGB]`, lalu `(x − 0.5)/0.5`.
   Urutan: bagi 255 DULU (float64), lalu BGR→RGB + cast float32 (`img2tensor`),
   lalu normalize. Hasil = `2·(v/255) − 1` per kanal.
2. **GFPGAN out:** `clamp(x, −1, 1)` → `(x+1)/2` → `×255` → `.round()` → uint8,
   lalu RGB→BGR.
3. **ParseNet in:** sama seperti (1) atas `restored_face`.
4. **RetinaFace in:** TIDAK dibagi 255; float32 langsung; kurang (104,117,123).
5. **Mask:** kelas → {0, 255} → blur ×2 → border 0 → `/255` → warp INTER_AREA.
6. **Blend akhir:** float64 → truncasi ke uint8.

---

# §9. GERBANG GO TAHAP 4 + HARNESS UKUR

## §9.1 Gerbang (ditetapkan di awal, TIDAK dilonggarkan)

Parity GFPGAN fixed-noise, per wajah uji (minimal wajah Kartu 512×512):

- **PSNR global ≥ 60 dB DAN SSIM global ≥ 0,98** — keduanya, bukan salah satu.
- Alasan angka 60 dB: lantai acak ~56 dB (Tahap 1 §3) — gate 60 dB hanya bisa
  lolos bila KEDUA sisi fixed-noise; gate 35 dB ala Tahap 3 akan lolos bahkan
  untuk dua run acak yang berbeda (56 dB > 35 dB) sehingga TIDAK membuktikan apa-apa.
- Per-zona (harness melaporkan, tidak menggagalkan sendiri kecuali global gagal):
  wajah_tengah, mata, hidung_mulut, dahi_rambut, pipi_dagu, tepi_10px — zona mana
  pun dengan PSNR < 50 dB WAJIB diselidiki walau global lolos (menandakan selisih
  lokal sistematis, mis. SFT atau mask).
- Determinisme kandidat: 2 run kandidat fixed-noise harus bit-identik
  (max|diff| = 0) — bila tidak, kandidat masih mengandung sumber acak.
- Perintah persis (dari workdir `fase5c-thumbnail/`, Python venv):
  ```
  ~/workspace/motion-klip/upscaler-venv/bin/python scripts/measure_gfpgan.py \
      --ref <restore_python_fixed.png> --cand <restore_rust_fixed.png>
  ```
  Exit 0 = PASS; 1 = FAIL; 2 = error (dimensi beda / file tidak terbaca).
  Varian: `--json` (keluaran JSON saja), `--no-skimage` (paksa fallback numpy).

## §9.2 Harness — `scripts/measure_gfpgan.py`

- Pola yang sama dengan `scripts/measure_thumbnail.py` (Tahap 3): SSIM scikit-image
  0.26.0 + fallback numpy (jendela seragam 7×7, K1=0,01 K2=0,03) + PSNR +
  mean/max|diff| + % piksel berubah (+% >10) + 20 piksel selisih terbesar.
- Zona wajah diskalakan proporsional dari fraksi (§8 ZONES_FRAC di script):
  wajah_tengah, mata, hidung_mulut, dahi_rambut, pipi_dagu (fraksi dari template
  FFHQ §3.1) + tepi_10px (frame border ~2% sisi, tanpa SSIM — hanya PSNR/mean).
  Untuk gambar non-512×512 zona diskalakan otomatis; untuk gambar hasil paste-back
  ukuran asli, zona wajah tetap bermakna secara proporsional.
- Validasi harness: `work/tahap4/VALIDASI_HARNESS_TAHAP4.md` — (a) self vs self,
  (b) corrupt, (c) default-run1 vs run2 (~56 dB) + fixed-run1 vs run2 (inf).
  (c) BELUM dijalankan agen ini — lihat catatan di dokumen validasi.

---

# §10. RISIKO PORT (peringkat tertinggi dulu)

| # | Risiko | Dampak bila salah | Mitigasi / catatan |
|---|---|---|---|
| R1 | **`cv2.estimateAffinePartial2D` LMEDS** — estimator robust iteratif, sampling acak internal OpenCV. Tidak ada padanan ONNX; di Rust harus diimplementasi (atau diganti least-squares — HASILNYA BERBEDA: LMEDS tahan outlier landmark, LS tidak). Affine yang sedikit berbeda → seluruh wajah bergeser/ter-skala → PSNR jatuh di semua zona. | TINGGI — seluruh pipeline | Port algoritma LMEDS OpenCV setia (termasuk RNG-nya) ATAU buktikan least-squares cukup dekat pada wajah uji (ukur selisih matriks affine). Uji: bandingkan matriks affine Rust vs Python per wajah uji sebelum lanjut. |
| R2 | **RetinaFace: jumlah anchor & NMS bergantung ukuran input.** PriorBox dihitung dari (H,W) input; NMS `torchvision.ops.nms` punya semantik tie-break + presisi float tertentu. Gambar bukan 560×520 → anchor lain → deteksi bisa beda. | TINGGI | Export RetinaFace dengan ukuran input TETAP (560×520 untuk Kartu) ATAU implementasi PriorBox + NMS di Rust dan uji parity deteksi (box+landmark) per ukuran. NMS ONNX (`NonMaxSuppression`) punya parameter center_point_box=0 — verifikasi padanannya. |
| R3 | **ModulatedConv2d batch-grup.** `conv2d(groups=B)` dengan weight di-reshape `(B·out_ch, in_ch, 3, 3)` — B ada di dalam bentuk tensor. Export ONNX dengan batch dinamis akan GAGAL / salah; batch harus di-freeze = 1 (atau B diekspos sebagai input dinamis dengan reshape yang benar). Demodulasi memakai `rsqrt(sum + 1e-8)` per (B, out_ch) — presisi f32 vs f64 di ORT bisa bergeser. | TINGGI | Export batch=1 tetap; verifikasi parity per StyleConv. Alternatif: reimplementasi modulated-conv sebagai conv biasa dengan weight yang sudah dimodulasi/didemodulasi di host (hitung weight (out_ch,in_ch,3,3) per wajah di Rust, lalu Conv biasa) — menghilangkan grup-B dari graph. |
| R4 | **Noise: default path tidak bisa di-export deterministik.** `StyleConv` memanggil `.normal_()` bila noise None — di ONNX ini jadi `RandomNormal` (acak tiap run). Parity ≥60 dB HANYA mungkin bila graph di-export dengan `randomize_noise=False` dan 15 buffer checkpoint dijadikan input/konstanta graph. | TINGGI | Export dengan `randomize_noise=False`; jadikan 15 noise buffer sebagai initializer ONNX (nilai dari `params_ema`, BUKAN randn baru). Uji: 2 run ONNX harus bit-identik. |
| R5 | **SFT half-split harus cocok persis.** Kondisi (256,256,256,256,128,64,32) vs separuh kanal decoder (512,512,512,512,256,128,64)/2. Satu level salah kanal → broadcast error / hasil salah. | SEDANG-TINGGI | Uji bentuk tiap kondisi saat export; assert di Rust sebelum inferensi. |
| R6 | **GaussianBlur ParseNet (101×101, σ=11, ×2) + border REFLECT_101.** Kernel besar; implementasi naif O(101²) per piksel atas 512×512 ≈ 2,7 G operasi per blur (×2). Butuh separable / aproksimasi yang terbukti setara (bandingkan mask hasil, bukan asumsi). | SEDANG | Port blur separable OpenCV (dua pass 1-D) + verifikasi parity mask (mean\|diff\| mask < ambang). Perhatikan border REFLECT_101, bukan zero-pad. |
| R7 | **Presisi float: f32 vs f64 di titik-titik kritis.** (a) affine LMEDS float64; (b) blend paste-back float64 lalu truncasi; (c) `img2tensor` membagi dalam float64 lalu cast f32; (d) akumulasi konvolusi f32 di torch vs ORT. Selisih 1-ulp bisa membesar melewati batas `.round()` di `tensor2img` (batas 0,5/255) → piksel ±1 tersebar. | SEDANG | Gate 60 dB memberi ruang (±1 level tersebar ≈ PSNR ~48-55 dB… HITUNG: MSE 1/3 per piksel → PSNR ≈ 10·log10(255²/(1/3)) ≈ 52,9 dB — MASIH DI BAWAH 60 dB!). Jadi parity bit-level TIDAK BOLEH dianggap remeh: selisih ±1 yang tersebar di >~30% piksel saja sudah menggagalkan gate. Target implementasi harus sedekat mungkin ke bit-identik, bukan "±1 boleh". |
| R8 | **Fallback diam-diam `RuntimeError → cropped_face`.** Bila forward gagal (mis. OOM / bentuk aneh), Python memakai wajah ASLI tanpa error. Rust harus memutuskan: tiru fallback ini (dan laporkan) atau fail keras. Beda keputusan → hasil beda total untuk wajah itu. | SEDANG | Putuskan di spec implementasi; bila meniru, log peringatan + kembalikan wajah asli. |
| R9 | **Non-determinisme thread CPU.** `torch.set_num_threads(2)`; reduksi oneDNN/MKL bisa berubah urutan dengan jumlah thread → hasil f32 bisa berbeda 1-ulp antar konfigurasi thread. | RENDAH-SEDANG | Pin jumlah thread ORT = 1 (atau sama dengan referensi) saat uji parity; catat thread yang dipakai di laporan parity. |
| R10 | **Warp affine: INTER_LINEAR vs INTER_AREA + border.** Wajah di-warp LINEAR, mask di-warp AREA (`flags=3`) — dua interpolasi berbeda di SATU pipeline; tertukar → tepi mask salah → halo di paste-back. Background resize LANCZOS4 ukuran-sama (§6.1) belum terbukti bit-identik. | SEDANG | Implementasi warp bilinear + area-downsample terpisah; uji parity warp per tahap (bukan hanya akhir). |
| R11 | **`torch.load` tanpa `weights_only` + prefix `module.`.** RetinaFace `.pth` memakai prefix `module.` (harus di-strip); GFPGAN/ParseNet tidak. Exporter harus menangani keduanya; jangan asumsi satu pola kunci. | RENDAH | Daftar kunci diverifikasi saat export (285 GFPGAN / 456 RetinaFace / 238 ParseNet). |
| R12 | **Model provenance ONNX.** Tidak ada rilis resmi ONNX untuk ketiganya (Tahap 1 §2.4) — export-sendiri dari `.pth` resmi adalah satu-satunya jalur (keputusan Tahap 2). Risiko: `torch.onnx.export` atas graph dengan control-flow data-dependent (NMS, LMEDS, `random.randint` di jalur mixing — tidak terpakai karena 1 style) bisa gagal/salah diam-diam. | SEDANG | Export per sub-model (RetinaFace / GFPGAN-forward / ParseNet) secara terpisah; JANGAN satu graph end-to-end. Verifikasi tiap ONNX vs torch (PSNR ≥ 60 dB) SEBELUM port Rust. |
| R13 | **`has_aligned` + `only_center_face` tidak teruji di referensi GO.** Referensi Kartu hanya memakai `has_aligned=False, only_center_face=False`. Jalur lain didokumentasikan dari kode, bukan dari hasil. | RENDAH | Bila harness memakai `has_aligned=True`, itu pengujian komponen (GFPGAN murni), bukan reproduksi Kartu — bedakan keduanya di laporan. |
| R14 | **Ukuran model + waktu.** GFPGANv1.4 348 MB (.pth) + RetinaFace 109 MB + ParseNet 85 MB; inferensi CPU ~8–10 dtk/wajah (Tahap 1). ONNX + ORT diharapkan lebih cepat (pengalaman Real-ESRGAN Tahap 2: 1,4–3,3×), tapi belum terukur untuk GFPGAN. | RENDAH | Ukur waktu/RAM saat export (Tahap 2 untuk Real-ESRGAN sudah jadi pola). |

## Catatan atas R7 (penting — hitung sendiri sebelum mengklaim "±1 boleh")

PSNR untuk selisih seragam ±1 level: MSE = 1² = 1 (bila SEMUA piksel beda 1) →
PSNR = 10·log10(65025/1) ≈ **48,13 dB < 60 dB**. Bila hanya 10% piksel beda ±1:
MSE = 0,1 → PSNR ≈ 58,13 dB — MASIH di bawah gate. Bila 1% piksel beda ±1:
MSE = 0,01 → PSNR ≈ 68,13 dB — baru lolos. **Jadi gate 60 dB praktis menuntut
>99% piksel bit-identik** (untuk selisih ±1). Ini sengaja: parity GFPGAN harus
hampir bit-identik, bukan "kualitas serupa". Jangan longgarkan gate dengan alasan
"±1 tidak kelihatan" — baseline acak saja sudah 56 dB; gate 60 dB hanya punya
makna bila implementasi mendekati bit-identik.

---

# LAMPIRAN A — BELUM DIKETAHUI (dicari, tidak ketemu — jangan ditebak)

| # | Item | Lokasi yang sudah dicari |
|---|---|---|
| A1 | Nama kelas parsing 1–18 (hanya urutan standar CelebAMask-HQ + bukti colormap, §5.2). Tidak ada daftar nama kelas di `facexlib/parsing/*` maupun komentar. | `facexlib/parsing/bisenet.py`, `parsenet.py`, `__init__.py`, `face_restoration_helper.py` (grep `skin\|nose\|mouth\|hair`) |
| A2 | Nilai eksak bobot noise `StyleConv.weight` ke-15 (hanya 3 contoh diukur §4.4: style_conv1, style_convs.0/.1). Daftar lengkap belum diekstrak dari `.pth`. | Belum dibaca penuh — `GFPGANv1.4.pth` `params_ema` (butuh 1 perintah torch, belum dijalankan) |
| A3 | Perilaku `cv2.warpAffine` mask dengan `flags=3` (INTER_AREA) saat UPSCALE (bukan downscale): mask 512×512 → 520×560 adalah upscale ringan; rumus AREA untuk upscale di OpenCV (bila ada) belum diverifikasi. | Dokumentasi OpenCV `INTER_AREA` ("for decimation"); kode `face_restoration_helper.py:328` tidak berkomentar |
| A4 | Apakah `cv2.resize` LANCZOS4 ukuran-sama (§6.1) bit-identik dengan input — belum diuji (butuh 1 run perbandingan piksel). | Belum diuji |
| A5 | `torchvision.ops.nms` tie-break deterministik + urutan keluaran bila IoU/skor seri persis — tidak didokumentasikan di `torchvision` yang terpasang. | Docstring `torchvision.ops.nms` (tidak dibaca penuh) |
| A6 | Seed/RNG internal `cv2.estimateAffinePartial2D` LMEDS — apakah deterministik antar run/proses (RNG OpenCV global) — belum diuji (butuh 2 run + bandingkan matriks). | Belum diuji |
| A7 | Alasan `weight` pernah ada sebagai parameter (riwayat API GFPGAN pra-1.3.8) — tidak relevan untuk port, dicatat saja. | Tidak dicari (di luar kebutuhan port) |
| A8 | Perilaku kernel genap di `cv2.GaussianBlur` jalur `use_parse=False` (§6.4) — jalur tidak dipakai produksi, tidak diverifikasi. | `face_restoration_helper.py:332-352` (dibaca, tapi perilaku kernel genap tidak diuji) |
| A9 | Lihat A4 (duplikat yang disengaja — dua tempat menyebutkannya: §6.1 dan sini). | — |
| A10 | Gambar uji multi-wajah + wajah tidak terdeteksi untuk parity — belum ada fixture-nya di `work/tahap4/` (baru 1 wajah Kartu). | `work/tahap4/` (baru berisi corrupt test harness) |
| A11 | Apakah `FaceRestoreHelper` pernah dipanggil dengan `det_model` lain di repo ini (mis. `retinaface_mobile0.25`) — grep cepat hanya menemukan `retinaface_resnet50` di `gfpgan/utils.py`; script lain tidak diperiksa satu per satu. | `gfpgan/utils.py:79-87` (satu-satunya konstruksi helper di paket) |
| A12 | Nilai `mean_latent` / truncation — tidak dipakai (`truncation=1` default, `truncation_latent=None`), dicatat supaya tidak dicari lagi. | `stylegan2_clean_arch.py:298-368` |

---

# LAMPIRAN B — INVENTARIS FILE SUMBER (yang dibaca sampai habis / relevan)

| File | Baris | Yang dipakai di spec |
|---|---|---|
| `gfpgan/utils.py` | 148 | `GFPGANer` (§1, §4.0, §4.5, §7) |
| `gfpgan/archs/gfpganv1_clean_arch.py` | 324 | `GFPGANv1Clean` + `StyleGAN2GeneratorCSFT` (§4.2–§4.4) |
| `gfpgan/archs/stylegan2_clean_arch.py` | 368 | ModulatedConv2d, StyleConv, ToRGB, noise (§4.3–§4.4) |
| `gfpgan/archs/gfpganv1_arch.py` | 439 | `GFPGANv1` original — HANYA untuk bukti NO-OP `weight` (§4.5); TIDAK dipakai pipeline |
| `facexlib/utils/face_restoration_helper.py` | 374 | Helper: template, align, parse, paste (§2, §3, §5, §6) |
| `facexlib/detection/retinaface.py` | 366 | RetinaFace + detect_faces (§2) |
| `facexlib/detection/retinaface_utils.py` | ~310 | PriorBox, decode, NMS (§2) |
| `facexlib/detection/__init__.py` | 31 | init + strip `module.` (§2.1) |
| `facexlib/parsing/parsenet.py` | 194 | ParseNet (§5.1) |
| `facexlib/parsing/__init__.py` | 24 | init parsenet (§5.0) |
| `facexlib/parsing/bisenet.py` | 140 | HANYA untuk konfirmasi TIDAK dipakai |
| `basicsr/utils/img_util.py` | 172 | `img2tensor` / `tensor2img` (§4.1) |
| `kartu-rahasia/out/thumb_work/upscale_kartu_390.py` | 72 | Panggilan produksi Kartu (§1) |
| `upscaler-venv/work/upscale_*.py` | — | Konfirmasi semua script memakai parameter sama (§1) |
| `fase5c-thumbnail/scripts/measure_gfpgan.py` | — | Harness ukur (§9.2) |
| `fase5c-thumbnail/work/tahap4/VALIDASI_HARNESS_TAHAP4.md` | — | Validasi harness (§9.2) |

File `.pth` yang dibaca kuncinya (bukan di-load sebagai model):
`GFPGANv1.4.pth` (285 tensor `params_ema`, 15 noise buffer + contoh bobot noise),
`detection_Resnet50_Final.pth` (456 tensor, prefix `module.`),
`parsing_parsenet.pth` (238 tensor, `out_mask_conv` (19,64,3,3)).

---

# LAMPIRAN C — PEMAKAIAN DI PIPELINE THUMBNAIL (KARTU, LENGKAP)

```
face_kartu_cutout.png (280x260 RGBA)
  → Real-ESRGAN x2plus (tile=200, half=False) → rgb2 560x520 RGB
  → alpha resize LANCZOS x2 → alpha2 560x520
  → GFPGAN enhance(bgr2, has_aligned=False, only_center_face=False,
                   paste_back=True, weight=0.5 [NO-OP])
       → restored_bgr 560x520 BGR
  → BGR→RGB → dstack(restored_rgb, alpha2)
  → windah_kartu_390_hd.png (560x520 RGBA, md5 31772ec1…)
  → trim 80 baris bawah → windah_kartu_390_hd_trim440.png (560x440)
       (SPEC_TAHAP3 §2.3: trim440 == hd[0:440] persis)
  → builder v4 (compositing, SPEC_TAHAP3 §1.0)
```

- GFPGAN HANYA menyentuh kanal RGB; alpha TIDAK melewati GFPGAN (ditempel ulang
  dari `alpha2` hasil resize LANCZOS alpha cutout — BUKAN dari GFPGAN).
- `torch.set_num_threads(2)` di script Kartu; init GFPGAN ~4,1 dtk; tiap run
  enhance ~8–10 dtk (CPU, Tahap 1 §3).
- Tidak ada script produksi yang memanggil `GFPGANer` dengan parameter berbeda
  dari yang di §1 — bila ada klip baru yang memakai parameter lain, spec ini
  harus direvisi (bukan diasumsikan sama).
