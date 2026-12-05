# SPEC FASE 5c TAHAP 5 — Integrasi cutout + upscale + GFPGAN + compositing ke `clip thumbnail`

**Status dokumen:** DRAF desain (Tugas A — agen desain). **Tanggal:** 5 Des 2026 ~20:0x WIB.
**Workdir:** `fase5c-thumbnail/`. **Koordinator:** Tahap 5 dimulai 5 Des ~19:58 WIB
(RENCANA §6). **Tidak ada kode diubah, tidak ada push GitHub, simpan Drive, upload
YouTube, atau kontak Boss dalam penyusunan spec ini.**

**Konvensi (sama seperti SPEC_TAHAP3/4):** setiap klaim ditandai
**FAKTA** (terukur dari file/kode asli di disk, dengan nomor baris sumber),
**INFERENSI** (kesimpulan dari fakta, dengan confidence), atau
**BELUM DIKETAHUI** (dicari tapi tidak ditemukan — dirangkum di Lampiran A).
Jangan percaya ringkasan — semua klaim di sini saya baca dari file aslinya.

**Referensi yang dibaca penuh untuk spec ini:** `LAPORAN_FASE5C_TAHAP1.md`,
`TAHAP2.md`, `TAHAP3.md`, `TAHAP4.md`; `thumbnail_kartu_v4.json`;
`src/bin/thumbnail.rs`, `src/bin/cutout.rs`, `src/bin/upscale.rs`,
`src/bin/gfpgan.rs`; `fase5a-wrapper/src/wrapper.rs` (`run_thumbnail` +
`thumbnail_usage`); `fase5c-thumbnail/SPEC_TAHAP3.md` (§ thumbnail.json);
`RENCANA-FASE5-FULL-RUST.md` §6 Fase 5c + §4.3; `LAPORAN_FASE5A.md`;
skrip produksi asli `kartu-rahasia/out/thumb_work/upscale_kartu_390.py` dan
`make_cutout.py` (dibaca dari disk, bukan dari ringkasan).

---

## §0. Keputusan kunci (baca dulu — sisanya adalah penjabaran)

| # | Keputusan | Isi singkat |
|---|---|---|
| K0 | **Seam = (a) subprocess** | `wrapper.rs::run_thumbnail` memanggil 4 binary native `fase5c-thumbnail` (`cutout`, `upscale`, `gfpgan`, `thumbnail`) sebagai subprocess Rust, berurutan, bila `upscale.mode == "native"`. Opsi (b) library in-process **DITOLAK** — alasan di §2.1. |
| K1 | **CLI `clip thumbnail` TIDAK berubah** | Tetap `clip thumbnail --spec <thumbnail.json>`, tanpa flag baru. Pemilihan native-vs-Python lewat field spec `upscale.mode`: `"pinned"` (default, perilaku 5a) vs `"native"`. |
| K2 | **Jalur Python TIDAK dihapus di Tahap 5** | Jalur Python tetap default dan tetap jalan. Penghapusan butuh keputusan Boss tersendiri setelah native GO + uji buta (§3.3). |
| K3 | **Urutan produksi = cutout → Real-ESRGAN 2× → GFPGAN (upscale=1) → trim 440 → composite** | Urutan ini FAKTA dari skrip produksi asli (`upscale_kartu_390.py:62-72`) — BUKAN GFPGAN-dulu. |
| K4 | **Model cutout produksi = `u2net_human_seg`, BUKAN `u2net` biasa** | FAKTA dari `make_cutout.py` — Tahap 1 mem-port `u2net` biasa. Selisih mask keduanya di `face_crop_raw.png` adalah **BELUM DIKETAHUI** (Lampiran A1) dan menjadi gerbang pra-integrasi. |
| K5 | **Aset HD pinned TIDAK dibandingkan md5 dengan HD native** | HD pinned dibuat GFPGAN Python noise-acak; HD native fixed-noise. Yang dibandingkan: PNG final vs referensi v4 (SSIM/PSNR) + tiap modul vs baseline fixed-noise-nya (§4). |
| K6 | **Satu wajah saja** | Pipeline native Tahap 5 hanya mendukung facecam 1 wajah. Bila RetinaFace menemukan ≠1 wajah di atas ambang → fail-fast, bukan diam-diam pakai wajah pertama (§2.5). |
| K7 | **16:9 TIDAK diuji** | 16:9 v4 Kartu tidak ada (warisan Tahap 1–4). Gate hanya 9:16 + 3:4. |
| K8 | **Spec native = file BARU** | `thumbnail_kartu_v4_native.json` (salinan + field baru, Lampiran B). `thumbnail_kartu_v4.json` asli dan `examples/kartu-v4/thumbnail.json` 5a TIDAK BOLEH diubah isinya. |

---

## §1. Pipeline end-to-end persis

### §1.0 Gambaran — dari mana tiap input berasal

Satu-satunya klip referensi Tahap 5 adalah **Kartu Rahasia v4** (Boss valid
30 Nov 17:39 WIB; audit Mandor LOLOS). Referensi GO lokal (FAKTA,
LAPORAN_FASE5C_TAHAP1 §2.2, md5 diukur koordinator dari disk):

| Format | Path referensi | Ukuran | md5 |
|---|---|---|---|
| 9:16 | `kartu-rahasia/out/thumbnail_9x16_v4.png` | 1.497.312 B | `2e7ad1e53ad06bc0d16d8cc5c945e704` |
| 3:4 | `kartu-rahasia/out/thumbnail_3x4_v4.png` | 1.085.362 B | `d4d30bdbf78d8c9d7d55ca9f5ae4c882` |
| 16:9 | — | — | **v4 TIDAK PERNAH dibuat** (hanya v1/v2) — K7 |

Rantai provenance aset facecam (FAKTA — diverifikasi dari disk, bukan dari
ringkasan):

```
frame_390.png (1280x720 RGB, frame kunci VOD #1 03:17:06.50)
  -- crop (1000,460,1280,720) --> face_crop_raw.png (280x260 RGB)
  -- rembg u2net_human_seg ----> face_kartu_cutout.png (280x260 RGBA)
  -- Real-ESRGAN x2plus (RGB) + PIL LANCZOS 2x (alpha)
       --> windah_kartu_390_hd.png (560x520 RGBA)
  -- GFPGAN (RGB saja, upscale=1) + alpha2 ditempel lagi
       --> windah_kartu_390_hd.png (DITIMPA, isi baru, nama sama)
  -- trim hd[0:440] ------------> windah_kartu_390_hd_trim440.png (560x440 RGBA)
  -- builder v4 ----------------> thumbnail_9x16_v4.png / thumbnail_3x4_v4.png
```

**FAKTA — crop terverifikasi oleh saya (bukan klaim dokumen):**
`frame_390.png.crop((1000,460,1280,720))` == `face_crop_raw.png` piksel-identik
(max|diff| 0, mean|diff| 0,0; md5 piksel `41eb22140f5d` keduanya). Koordinat crop
dari docstring `make_cutout.py:14` (`Crop (1000,460,1280,720) = 280x260`).
`face_crop_raw.png` md5 file `504720bfb11e2b2821a8bcd3de91dff2` (280×260 RGB,
74.185 B). Ini membuktikan `face_crop_raw.png` adalah titik awal mentah yang
sah untuk rebuild native — tidak perlu menebak crop-nya.

**FAKTA — mana yang diganti Rust dan mana yang dihapus dari jalur:**

| Artefak lama (jalur Python / pinned) | Nasib di jalur native | Pengganti Rust |
|---|---|---|
| `face_crop_raw.png` (input mentah) | **TETAP — input tahap 1** | — (file yang sama dibaca) |
| `rembg remove()` + `u2net_human_seg` (Python) | **DIGANTI** | `cutout` binary + `u2net_human_seg.onnx` (§1.1) |
| `face_kartu_cutout.png` (pinned, 47.069 B, md5 `9ae88ba0…`) | **MENJADI OUTPUT antara** (dibangun ulang, bukan dibaca) | RGBA hasil langkah 1 (§1.1) |
| `RealESRGANer.enhance` torch (RGB, tile 200, pad 10) | **DIGANTI** | `upscale` binary + `RealESRGAN_x2plus.onnx` (§1.2) |
| `PIL LANCZOS 2×` untuk alpha | **DIGANTI** | `resize_gray_pil` di dalam `upscale --rgba` (§1.2) |
| `kartu390_realesrgan2x.png` (`upscaler-venv/work/`, intermediate) | **MENJADI OUTPUT antara** | RGBA 560×520 hasil langkah 2 |
| `GFPGANer.enhance` torch (RGB, upscale=1, `weight=0.5` NO-OP) | **DIGANTI** | `gfpgan` binary + 3 ONNX (§1.3) |
| `windah_kartu_390_hd.png` (pinned, 560×520 RGBA, 225.318 B) | **MENJADI OUTPUT antara** (dibangun ulang, bukan dibaca) | RGBA hasil langkah 3 (§1.3) |
| `windah_kartu_390_hd_trim440.png` (pinned, md5 `34e02d6d…`) | **MENJADI OUTPUT antara** (trim dari HD native) | rows [0:440] HD native (§1.4) |
| `build_thumbnails_v4_*.py` (builder Python) | **DIGANTI** | `thumbnail` binary (Tahap 3, sudah GO bit-identik) (§1.5) |
| `thumbnail_9x16_v4.png` / `thumbnail_3x4_v4.png` (referensi) | **TETAP — referensi yang TIDAK ditimpa** | Output native ditulis ke `work/tahap5/run-native/` (§2.6) |
| venv `upscaler-venv` + torch + gfpgan + basicsr + cv2 | **TIDAK DIPAKAI SAMA SEKALI di jalur native** | — (bukti: G5-1, §4) |
| `upscale_kartu_390.py` + `make_cutout.py` (skrip produksi) | **TIDAK DIJALANKAN di jalur native** | Tetap ada sebagai dokumentasi urutan (sumber §1.1–§1.4) |

**INFERENSI (confidence tinggi):** tidak ada langkah lain yang hilang di
antara keduanya — `upscale_kartu_390.py` (76 baris) + `make_cutout.py` +
builder v4 adalah seluruh rantai produksi Kartu; tidak ada skrip perantara
lain di `kartu-rahasia/out/thumb_work/` yang menyentuh facecam HD
(`ls` direktori: hanya kedua skrip itu + builder + aset).

### §1.1 Langkah 1 — Cutout: `face_crop_raw.png` → RGBA cutout 280×260

**Sumber kebenaran:** `make_cutout.py` (seluruh file, 42 baris) + `src/lib.rs`
(`CutoutSession`) + `src/bin/cutout.rs`.

**FAKTA — jalur Python asli (`make_cutout.py:28-33`):**

```python
os.environ['U2NET_HOME'] = '.../rembg-venv/models'
im = Image.open(WORK + 'face_crop_raw.png').convert('RGB')   # 280x260 RGB
session = new_session('u2net_human_seg')                      # <-- HUMAN_SEG
cut = remove(im, session=session)                             # RGBA 280x260
cut.save(WORK + 'face_kartu_cutout.png')
```

Perhatian: modelnya **`u2net_human_seg`**, bukan `u2net` biasa. Docstring
(`make_cutout.py:11-13`) menambahkan: tombol UI PlayStation di kanan crop
(x~240–275) BUKAN bagian orang — harus terbuang dari alpha; cek bbox alpha +
on-white. **FAKTA — file modelnya ada di disk dan strukturnya identik dengan
`u2net`** (saya ukur sendiri via `onnx`, 5 Des 2026):

| Model | Path | Ukuran | md5 | Graf |
|---|---|---|---|---|
| `u2net.onnx` (yang di-port Tahap 1) | `rembg-venv/models/models/u2net/u2net.onnx` | 175.997.641 B | `60024c5c…937298a77b` (LAPORAN_TAHAP1 §2.3) | input `input.1` [1,3,320,320], 7 output, opset 11 |
| `u2net_human_seg.onnx` (yang dipakai produksi) | `rembg-venv/models/models/u2net_human_seg/u2net_human_seg.onnx` | 175.997.641 B | `c09ddc2e0104f800e3e1bb4652583d1f` (saya ukur) | input `input.1` [1,3,320,320], 7 output, opset 11 — **identik** |

Ukuran file sama persis (175.997.641 B), graf sama persis (nama input,
jumlah output, opset) — hanya bobotnya berbeda (md5 berbeda). **INFERENSI
(confidence tinggi):** `CutoutSession` (yang membaca nama input dari metadata
sesi, `src/lib.rs:156-160`, fallback `"input.1"`) dapat memuat
`u2net_human_seg.onnx` tanpa perubahan kode — yang berubah hanya path model
yang diberikan. **BELUM DIKETAHUI (A1):** apakah mask `human_seg` pada
`face_crop_raw.png` sama dengan mask `u2net` yang diukur Tahap 1
(IoU 1,000000, mean|diff| 0,016 — LAPORAN_TAHAP1 §4, atas `u2net` biasa) dan
sama dengan alpha `face_kartu_cutout.png` yang dipakai builder v4. Ini
**gerbang pra-integrasi** (§4, G5-0): ukur dulu, jangan asumsikan.

**Kontrak langkah 1 (native):**

| Item | Spesifikasi |
|---|---|
| Perintah | `cutout --model <u2net_human_seg.onnx> --input face_crop_raw.png --output <tahap5-work>/mask.png --rgba-out <tahap5-work>/face_kartu_cutout_native.png --threads 2` |
| Input | `face_crop_raw.png`, 280×260 **RGB** (md5 `504720bf…`, field baru `facecam.asset_raw` + `asset_raw_md5`, Lampiran B) |
| Model | `u2net_human_seg.onnx` (field baru `facecam.cutout_model` + md5 `c09ddc2e…`, Lampiran B). **BUKAN** `u2net.onnx`. |
| Output mask | `mask.png`, **L 0–255, 280×260** — mask hasil `CutoutSession::mask` (`src/lib.rs:163-168`): min-max per gambar, `clip(0,1)*255`, uint8 **truncasi**, resize LANCZOS Pillow balik ke ukuran asli. Siapa yang pegang alpha: **mask inilah alpha** — tidak ada alpha lain di langkah ini. |
| Output RGBA | `face_kartu_cutout_native.png`, **RGBA 280×260**: RGB = piksel input RGB **byte-identik** (tanpa konversi, tanpa resize), A = mask L byte-identik. (Flag baru `--rgba-out`, §2.4. Alasan: `cutout` CLI hari ini hanya menulis mask — lihat `src/bin/cutout.rs:102-106` — dan perakitan RGB+mask tidak boleh dilakukan wrapper yang tidak punya dependensi `image`.) |
| Pre/post | Persis `rembg` (`src/lib.rs:1-14`): resize PIL-Lanczos → 320×320, normalisasi bagi **max-gambar** (bukan /255), mean/std ImageNet, output 0 dari 7, min-max per gambar. |
| Gate modul | IoU ≥ 0,999 + mean\|diff\| ≤ 1,0 vs alpha `face_kartu_cutout.png` (pinned) dan vs mask `rembg human_seg` Python — lihat G5-0 (§4). |
| Waktu acuan | Inferensi Rust 1,24–1,34 dtk + load 0,29–0,80 dtk (LAPORAN_TAHAP1 §4, VM 4 vCPU). |

**FAKTA — yang TIDAK dilakukan langkah 1:** tidak ada `remove()` latar
tambahan, tidak ada threshold alpha, tidak ada pembersihan tombol UI secara
khusus — semua itu (bila ada) sudah terkandung di dalam bobot `human_seg`
itu sendiri. Jangan tambahkan pembersihan manual.

### §1.2 Langkah 2 — Upscale Real-ESRGAN 2×: RGBA cutout 280×260 → RGBA HD 560×520

**Sumber kebenaran:** `upscale_kartu_390.py:40-57` + `src/upscale.rs`
(`UpscaleSession`) + `src/bin/upscale.rs` + LAPORAN_TAHAP2 §4.

**FAKTA — jalur Python asli (`upscale_kartu_390.py:40-57`):**

```python
im = Image.open(SRC).convert('RGBA')            # face_kartu_cutout.png 280x260
rgba = np.array(im); rgb = rgba[:, :, :3]; alpha = rgba[:, :, 3]
upsampler = RealESRGANer(scale=2, model_path=.../RealESRGAN_x2plus.pth,
                         model=RRDBNet(3,3,64,23,32,scale=2),
                         tile=200, tile_pad=10, pre_pad=0, half=False, device='cpu')
bgr = rgb[:, :, [2, 1, 0]].copy()
out_bgr, _ = upsampler.enhance(bgr, outscale=2)  # -> 560x520
rgb2 = out_bgr[:, :, [2, 1, 0]]
alpha2 = np.array(Image.fromarray(alpha).resize(
    (alpha.shape[1]*2, alpha.shape[0]*2), Image.LANCZOS))   # alpha 560x520
out_rgba = np.dstack([rgb2, alpha2])
Image.fromarray(out_rgba).save(WORK + 'kartu390_realesrgan2x.png')
```

Tiga hal yang wajib direplikasi persis (semuanya sudah diputuskan di Tahap 2,
LAPORAN_TAHAP2 §4 — tinggal dipakai, bukan diputuskan ulang):

1. **RGB lewat model, alpha TIDAK lewat model.** Alpha di-resize PIL LANCZOS
   2× secara terpisah (`upscale_kartu_390.py:55-56`). CLI `upscale` hari ini
   hanya meng-upscale RGB dan **memperingatkan** bila input ber-alpha
   (`src/bin/upscale.rs:14-18, 88-95`) — perilaku itu harus berubah untuk
   mode `--rgba` (§2.4), bukan diakali di wrapper.
2. **Tiling hard-cut tanpa seam-blend:** grid `ceil(W/200)×ceil(H/200)`,
   pad 10 dijepit ke tepi, tempel langsung (`src/upscale.rs`, LAPORAN_TAHAP2
   §4). `pre_pad=0` dikunci. Input H/W harus genap (TracerWarning
   `pixel_unshuffle`, LAPORAN_TAHAP2 §2) — 280×260 genap, 560×520 genap.
3. **Postprocess = round-half-to-EVEN** (numpy `.round()`), bukan truncasi
   dan bukan `f32::round()` half-away (`src/upscale.rs`, LAPORAN_TAHAP2 §4).
   **FAKTA — perangkap mode-L (LAPORAN_TAHAP2 §5.1):** PSNR Rust-vs-torch
   92,23 dB < ORT-Python-vs-torch 98,00 dB pada gambar yang sama, kemungkinan
   karena harness Python mereplikasi cabang `'L'` (GRAY2RGB → BGR2GRAY)
   sementara CLI Rust memperlakukan gambar L sebagai RGB 3-kanal. **Input
   produksi langkah ini adalah RGB (dari RGBA), bukan mode-L** — artefak itu
   tidak berlaku di jalur produksi; harness Tahap 5 WAJIB mengukur parity
   pada input RGB (bukan L) — lihat G5-0b (§4).

**Kontrak langkah 2 (native):**

| Item | Spesifikasi |
|---|---|
| Perintah | `upscale --model <RealESRGAN_x2plus.onnx> --input <tahap5-work>/face_kartu_cutout_native.png --output <tahap5-work>/kartu390_realesrgan2x_native.png --rgba --tile 200 --tile-pad 10 --threads 2` |
| Input | RGBA 280×260 (output langkah 1). Mode piksel: **RGBA** — RGB dan A masuk bersama, keluar bersama. |
| Model | `fase5c-thumbnail/models/RealESRGAN_x2plus.onnx` (67.075.983 B, SHA-256 `7be9134a…`, opset 14 — LAPORAN_TAHAP2 §2). |
| Output | `kartu390_realesrgan2x_native.png`, **RGBA 560×520**: RGB = output model 2× (round-half-even, clamp 0–1, ×255); A = alpha input di-resize **PIL-Lanczos 2×** (`pil_resize::resize_gray_pil`, port yang sama dengan mask Tahap 1 — LAPORAN_TAHAP1 §4.1). Siapa yang pegang alpha: **langkah inilah yang menggandakan alpha**; sebelum langkah ini alpha 280×260, sesudahnya 560×520. |
| Gate modul | (a) RGB: PSNR ≥ 60 dB vs torch `enhance` pada RGB cutout yang sama (G5-0b); (b) alpha: **0 piksel beda** vs `PIL Image.resize((560,520), LANCZOS)` atas alpha yang sama (G5-0c) — port resize sudah terbukti 0-beda pada mask (Tahap 1), tapi jalur alpha-2× ini belum pernah diuji. |
| Waktu acuan | ORT-Python 8,75 dtk (Kartu, 4 tile) vs torch 20,03 dtk (LAPORAN_TAHAP2 §3); Rust 10–19 dtk (LAPORAN_TAHAP2 §4, beban VM bervariasi). |

### §1.3 Langkah 3 — GFPGAN: RGB 560×520 → RGB 560×520 (restore) + alpha ditempel lagi

**Sumber kebenaran:** `upscale_kartu_390.py:62-72` + `SPEC_TAHAP4.md` +
`src/gfpgan.rs` (`GfpganSession::enhance`) + `src/bin/gfpgan.rs` +
LAPORAN_TAHAP4 §5.

**FAKTA — jalur Python asli (`upscale_kartu_390.py:62-72`) — URUTAN INI
MENGIKAT (K3):**

```python
restorer = GFPGANer(model_path=.../GFPGANv1.4.pth, upscale=1, arch='clean',
                    channel_multiplier=2, bg_upsampler=None, device='cpu')
bgr2 = cv2.cvtColor(rgb2, cv2.COLOR_RGB2BGR)     # rgb2 = output langkah 2 (560x520)
_, _, restored_bgr = restorer.enhance(bgr2, has_aligned=False,
                                      only_center_face=False,
                                      paste_back=True, weight=0.5)
restored_rgb = cv2.cvtColor(restored_bgr, cv2.COLOR_BGR2RGB)
final_rgba = np.dstack([restored_rgb, alpha2])   # alpha2 dari langkah 2, TAK TERSENTUH
Image.fromarray(final_rgba).save(OUT)            # windah_kartu_390_hd.png 560x520
```

**FAKTA yang mengikat dari SPEC_TAHAP4 / LAPORAN_TAHAP4:**

- **Urutan = Real-ESRGAN DULU, GFPGAN KEMUDIAN, dengan `upscale=1`.**
  GFPGAN menerima gambar yang SUDAH 560×520 dan mengembalikannya 560×520
  (paste-back ke background resize Lanczos4 yang identik bila upscale==1 —
  `src/gfpgan.rs:913-919`). Kebalikannya (GFPGAN-dulu-lalu-upscale) TIDAK
  PERNAH dilakukan produksi dan TIDAK BOLEH dipakai — alasan K3.
  **INFERENSI (confidence tinggi):** urutan ini juga satu-satunya yang
  konsisten dengan `GFPGANer(upscale=1)` di skrip + `bg_upsampler=None`.
- **`weight=0.5` adalah NO-OP** (SPEC_TAHAP4 §2.1 butir 1; LAPORAN_TAHAP4
  §2.1): `enhance(weight=0.5)` diteruskan ke `GFPGANv1Clean.forward(...,
  **kwargs)` yang menelannya tanpa membaca (`grep -c weight` = 0 pada file
  arsitektur). **Jangan di-port sebagai blend.**
- **Fixed-noise WAJIB:** `enhance()` tidak punya parameter
  `randomize_noise` (Tahap 1 §3; SPEC_TAHAP4 §2.1 butir 2). Baseline Python
  untuk parity = forward langsung / patch forward dengan
  `randomize_noise=False` (bit-identik, md5 `07caa024…` Tahap 1,
  `731fbac2…` Tahap 4 uji (c)). ONNX GFPGAN sudah mengunci 15 buffer noise
  sebagai initializer + **batch=1** (LAPORAN_TAHAP4 §4.3 butir 1:
  `ModulatedConv2d` butuh batch statis) — Rust selalu fixed-noise by
  construction (LAPORAN_TAHAP4 §5.3).
- **Deteksi = RetinaFace, conf > 0,97** (bukan 0,8 default), NMS IoU 0,4,
  mean BGR (104,117,123), tanpa resize (`src/gfpgan.rs:65-67, 778-819`).
  **Align** = template FFHQ 5 titik + affine least-squares (bukan LMEDS —
  selisih matriks ≤ 3,4e-05, LAPORAN_TAHAP4 §5.3) + warp border (135,133,132)
  BGR + crop 512×512. **ParseNet** = argmax 19 kelas → GaussianBlur
  (101,101) σ=11 dua kali → border 10 px dinolkan → warp mask INTER_AREA →
  blend float64 → **truncasi** uint8.
- **FAKTA — `upscale=1` BELUM PERNAH diukur parity-nya** (LAPORAN_TAHAP4
  §6.2: "upscale=1 (produksi Kartu — kode diparameterisasi, parity belum
  diukur)"). Harness Tahap 4 memakai `--upscale 2` pada input 200–280 px
  (`src/bin/gfpgan.rs:35-38`). Produksi memakai upscale=1 pada 560×520.
  Ini **BELUM DIKETAHUI (A2)** dan menjadi gerbang pra-integrasi G5-0d.

**Kontrak langkah 3 (native):**

| Item | Spesifikasi |
|---|---|
| Perintah | `gfpgan --input <tahap5-work>/kartu390_realesrgan2x_native.png --out-dir <tahap5-work>/gfpgan --tag kartu390 --models <fase5c>/models --upscale 1 --alpha <tahap5-work>/alpha2.png --threads 2` — lihat catatan alpha di bawah |
| Input | **RGB 560×520** (bukan RGBA — `cv2.imread` membuang alpha; CLI Rust mencatat hal yang sama, `src/bin/gfpgan.rs:62-66`). Input diambil dari RGBA langkah 2 dengan membuang kanal A (RGB byte-identik). |
| Model | 3 ONNX di `fase5c-thumbnail/models/`: `GFPGANv1.4.onnx` (SHA-256 `2caa3b37…`, 340.357.338 B), `retinaface_resnet50.onnx` (`805e23f7…`, 109.111.446 B), `parsenet.onnx` (`ee0b3149…`, 85.337.384 B) — LAPORAN_TAHAP4 §4.1. |
| Output RGB | `<tag>.final.png`, **RGB 560×520** (`final_bgr` → RGB, `src/bin/gfpgan.rs:108-112`). |
| Output RGBA | `<tag>.final_rgba.png`, **RGBA 560×520**: RGB = final, A = `alpha2` (alpha 560×520 dari langkah 2) **byte-identik, tanpa resize, tanpa filter** — pasangan `np.dstack([restored_rgb, alpha2])` (`upscale_kartu_390.py:71`). (Flag baru `--alpha`, §2.4.) File inilah `windah_kartu_390_hd.png` native (`upscale.output` di JSON, Lampiran B). |
| Output diagnosis | `<tag>.aligned_512.png`, `<tag>.restored.png` (wajah 512), `<tag>.argmax.png`, `<tag>.softmask.png`, `<tag>.meta.json` — sudah ada di CLI hari ini (`src/bin/gfpgan.rs:26-33`). `meta.json` WAJIB ditambah `n_faces_detected` (§2.4). |
| Gate modul | Wajah aligned 512: PSNR ≥ 60 dB + SSIM ≥ 0,98 vs torch **fixed-noise** pada input 560×520 yang sama, mask IoU ≥ 0,999 (G5-0d, diukur pada `upscale=1` — BUKAN angka Tahap 4 yang memakai upscale=2). E2E paste-back 62–68 dB dicatat sebagai angka sekunder (LAPORAN_TAHAP4 §5.5: artefak truncasi uint8, max\|diff\| ≤ 2, SSIM ≥ 0,99985 — bukan cacat). |
| Waktu acuan | GFPGAN Rust 8,4–10,3 dtk/wajah + ParseNet 10,4–12,4 dtk; total pipeline ~20–23 dtk/wajah di luar load model (LAPORAN_TAHAP4 §5.4). |

**FAKTA — perilaku tanpa wajah / multi-wajah (LAPORAN_TAHAP4 §6.2 +
`src/bin/gfpgan.rs:120-139`):** bila tidak ada wajah, `enhance()` mengembalikan
`None` (final = background saja, perilaku `enhance` asli) dan CLI menulis
meta `n_faces: 0` + exit 0 TANPA `final.png`. Bila multi-wajah, hanya wajah
pertama (skor tertinggi) yang dipakai (`src/gfpgan.rs:908-930`:
`dets.into_iter().next()`). Python `enhance(only_center_face=False)`
merestore SEMUA wajah — jadi perilaku multi-wajah Rust ≠ Python. Untuk Kartu
(1 wajah) hal ini moot; untuk generalisasi lihat K6 + §2.5 + A6.

### §1.4 Langkah 4 — Trim: HD 560×520 → HD trim440 560×440

**Sumber kebenaran:** SPEC_TAHAP3 §2.3 (A1) + `src/composite.rs:278-287`
(`build_facecam` memuat `facecam_path()` dan assert ukuran).

**FAKTA:** `windah_kartu_390_hd_trim440.png` == `windah_kartu_390_hd.png[0:440]`
persis — potong 80 baris bawah, tanpa geser, tanpa resize (SPEC_TAHAP3 §2.3;
LAPORAN_TAHAP3 §2.3: "mean|diff| 0,0"). Builder v4 HANYA memakai trim440
sebagai input facecam ("SATU-SATUNYA input facecam builder", SPEC_TAHAP3
§2.3). `thumbnail_kartu_v4.json`: `facecam.asset_hd =
"windah_kartu_390_hd_trim440.png"`, `asset_hd_size: [560, 440]`,
`asset_hd_md5: 34e02d6d7ed7d93a40c947c8bd030b49`.

**Kontrak langkah 4 (native):** trim adalah **irisan baris [0:440]** dari RGBA
560×520 langkah 3 — tanpa resampling, tanpa pergeseran, tanpa perubahan
alpha. Dilakukan di dalam binary `thumbnail` lewat flag baru
`--facecam-hd <path> --facecam-trim-rows 440` (§2.4): binary memuat HD
560×520, mengambil baris [0:440], lalu assert hasilnya == `asset_hd_size`
[560,440] (assert yang sudah ada di `composite.rs:285-287`). Alasan trim
ditaruh di `thumbnail`, bukan di wrapper atau binary baru: trim adalah
bagian dari "memuat input facecam untuk compositing", dan wrapper tidak punya
dependensi `image` (sengaja — §2.1). Nilai 440 TIDAK di-hardcode di binary:
diambil dari field baru `facecam.trim_rows` di spec native (Lampiran B) dan
divalidasi terhadap `asset_hd_size[1]` (harus sama — bila beda, exit 2).

### §1.5 Langkah 5 — Compositing: trim440 + aset lain → PNG per format

**Sumber kebenaran:** SPEC_TAHAP3 §1–§3 + `src/composite.rs`
(`build_facecam` + `render`) + `src/bin/thumbnail.rs` + LAPORAN_TAHAP3 §5.

**FAKTA — modul ini SUDAH GO bit-identik (Tahap 3):** rebuild Kartu v4
9:16 + 3:4 dari Rust **SSIM 1,000000, PSNR inf, 0 piksel beda** vs builder
Python (gate: ≥ 0,98 / ≥ 35 dB), audit aturan **22/22 PASS** kedua format,
`cargo test` 61 hijau saat itu (71 sekarang sesudah Tahap 4). Input facecam
di Tahap 3 adalah A1 pinned (trim440) — Tahap 5 mengganti A1 dengan trim440
native dari langkah 4; SELURUH sisa compositing (kertas/arc/teks/grid/kartu/
strip/bar, 14 perbedaan 9:16 vs 3:4) TIDAK BERUBAH.

**Kontrak langkah 5 (native):**

| Item | Spesifikasi |
|---|---|
| Perintah (per format) | `thumbnail --spec <spec-native> --format 9x16 --out <tahap5-work>/thumbnail_9x16_native.png --facecam-hd <tahap5-work>/windah_kartu_390_hd_native.png --facecam-trim-rows 440` (dan sekali lagi `--format 3x4`) |
| Input facecam | trim440 native 560×440 RGBA (langkah 4). **BUKAN** `asset_hd` pinned — flag `--facecam-hd` meng-override path yang dimuat `build_facecam` (yang hari ini selalu `facecam_path()` = `work_dir` + `asset_hd`, `src/thumbnail_json.rs:316-318`). |
| Input lain | Semua aset lain PERSIS seperti Tahap 3 (gameplay, sunset, kertas, font Anton 62 + Noto Bold 36 + Noto Regular 38, logo, watermark) — dibaca dari `thumbnail.json` + divalidasi `validate_static` (md5 aset, pin font, pin SHIFT 54). |
| Output | PNG **RGB** 1080×1920 (9:16) / 1080×1440 (3:4). **FAKTA:** md5 file PNG Rust ≠ md5 PNG PIL karena encoder berbeda (LAPORAN_TAHAP3 §6.2) — gate TIDAK PERNAH md5 file, melainkan piksel (SSIM/PSNR) + audit aturan (§4). |
| Facecam dibangun 2× | `thumbnail` binary membangun combo facecam sekali per proses (`src/bin/thumbnail.rs:88-94`) — dua format = dua proses = combo dibangun 2×. Inefisiensi yang DITERIMA untuk Tahap 5 (isolasi > kecepatan); optimasi satu proses dua format dicatat di §7, bukan dikerjakan sekarang. |
| Gate modul | Sudah lolos di Tahap 3; di Tahap 5 diulang sebagai regresi: rebuild dengan A1 pinned harus tetap 0 px beda (G5-7, §4). |

### §1.6 Ringkasan format data antar modul

| Batas | Data | Ukuran | Mode | Alpha dipegang oleh |
|---|---|---|---|---|
| Mentah → L1 | `face_crop_raw.png` | 280×260 | RGB | — (tidak ada alpha) |
| L1 → L2 | `face_kartu_cutout_native.png` | 280×260 | **RGBA** | mask u2net_human_seg (L) |
| L2 → L3 | `kartu390_realesrgan2x_native.png` | 560×520 | **RGBA** | alpha LANCZOS 2× (dari L1) |
| L3 internal | `restored` / `final.png` | 512 / 560×520 | RGB (BGR internal) | — (GFPGAN tidak menyentuh alpha) |
| L3 → L4 | `windah_kartu_390_hd_native.png` | 560×520 | **RGBA** | alpha2 passthrough byte-identik |
| L4 → L5 | trim440 native | 560×440 | **RGBA** | alpha2 baris [0:440] |
| L5 → akhir | `thumbnail_{9x16,3x4}_native.png` | 1080×1920 / 1080×1440 | **RGB** | — (output akhir RGB, seperti v4) |

**INFERENSI (confidence tinggi):** tidak ada konversi mode lain yang
tersembunyi — RGB↔BGR hanya terjadi di dalam langkah 2/3 (replikasi Python:
`BGR2RGB` membatalkan swap, LAPORAN_TAHAP2 §4; `rgb_image_to_bgr` di
`gfpgan.rs`) dan tidak pernah mengubah byte akhir di luar modul itu.

---

## §2. Seam integrasi ke `clip thumbnail` — KEPUTUSAN: opsi (a) subprocess

### §2.1 Keputusan + alasan

**DIPUTUSKAN: (a) `wrapper.rs` memanggil binary native `fase5c-thumbnail`
sebagai subprocess Rust.** Opsi (b) — modul dipindah jadi library bersama dan
`run_thumbnail` memanggil in-process — **DITOLAK untuk Tahap 5**.

**FAKTA-fakta yang memaksa keputusan ini:**

1. **Singleton `ort::Environment` — alasan teknis penentu.** `ort` 1.16.3
   hanya mengizinkan SATU `Environment` per proses (komentar di
   `src/lib.rs:121-124`: "hanya SATU `Environment` per proses (singleton)").
   Hari ini KETIGA sesi membangun Environment-nya sendiri:
   `CutoutSession::new` (`src/lib.rs:168`), `UpscaleSession::new`
   (`src/upscale.rs:430`), `GfpganSession::new` (`src/gfpgan.rs:649` —
   satu env dipakai bersama untuk 3 sesinya secara internal).
   Opsi (b) menuntut refactor ketiga konstruktor itu untuk menerima satu
   `Arc<Environment>` bersama — mengubah 3 modul yang SUDAH GO parity,
   demi integrasi. Opsi (a) mempertahankan invarian yang sudah terbukti
   ("satu proses = satu sesi", komentar di keempat `src/bin/*.rs`) tanpa
   menyentuh satu baris pun kode modul.
2. **Crate terpisah, toolchain terpisah.** `fase5c-thumbnail` adalah crate
   sendiri (edition 2021) dengan dependensi berat yang di-vendor/dipin:
   `ort` 1.16.3 via **path dependency ke `vendor/ort-1.16.3`**
   (yanked di crates.io, SHA-256 `889dca4c…`, `Cargo.toml:22-27`),
   `freetype-rs`, `rustybuzz`, `serde`, `md5`, `image` (png/jpeg saja).
   `fase5a-wrapper` adalah crate `clipvid-wrapper-5a` (edition 2024) yang
   SATU binary-nya (`clip`) juga mengandung render fframes + ffmpeg 9.0
   (build 51 menit cold, `CARGO_TARGET_DIR` bersama
   `fase0-trial/target` — komentar `Cargo.toml` 5a). Menggabungkan (b)
   berarti menyeret ort-vendored + freetype + rustybuzz ke dalam binary
   `clip`, berisiko menginvalidasi fingerprint build ffmpeg (preseden
   5e: LTO menginvalidasi fingerprint → fallback compile-from-source →
   configure gagal — komentar `Cargo.toml` 5a) dan menginvalidasi binary
   GO 5a (`e8c0469b…` untuk 5b / `e79ddafc…` untuk 5a, LAPORAN_FASE5A).
   Opsi (a) tidak menambah SATU dependensi pun ke `fase5a-wrapper`
   (hanya `std::process::Command`, yang sudah dipakai `run_thumbnail`
   untuk Python — `wrapper.rs:28-36`).
3. **Preseden rencana: (b) dulu, (a) bertahap — dan 5a sendiri adalah (b).**
   RENCANA §3.3 / baris 11: rekomendasi keseluruhan "(b) dulu di ketiga
   area, lalu (a) bertahap per modul — JANGAN port native sekaligus".
   Fase 5a membuktikan pola (b) bekerja untuk `clip thumbnail` (overhead
   0,18–0,35 dtk, LAPORAN_FASE5A §4). Tahap 5 adalah pergantian ISI
   subprocess (Python → binary Rust), bukan pergantian POLA — risiko
   terkecil, fallback paling bersih (mode `pinned` tetap memanggil Python
   yang sama persis).
4. **Isolasi kegagalan + determinisme per tahap.** Tiap subprocess = satu
   model load + satu tahap + satu exit code + stdout/stderr-nya sendiri.
   Bila GFPGAN gagal, cutout + upscale yang sudah selesai tetap ada di
   disk untuk diagnosis (dan untuk harness parity per modul). In-process
   akan menenggelamkan jejak itu ke dalam satu proses `clip`.
5. **Biaya (a) terukur kecil.** Overhead spawn 4 proses + 4× load model
   (u2net ~0,3–0,8 dtk; RE ~0,3–0,9 dtk; GFPGAN 3 model — load tidak
   dilaporkan terpisah di Tahap 4, total pipeline ~20–23 dtk/wajah di luar
   load, LAPORAN_TAHAP4 §5.4) — orde detik, bukan menit, dan jauh di bawah
   waktu Python yang digantikan (RE torch ~20 dtk + GFPGAN torch
   13–26 dtk). RENCANA §4.3 mensyaratkan "waktu per set ≤ waktu Python" —
   (a) memenuhinya dengan margin.

**INFERENSI (confidence sedang):** opsi (b) in-process mungkin menghemat
~2–5 dtk load model per run — penghematan yang tidak sebanding dengan risiko
refactor 3 modul GO + binary `clip` GO. Bila suatu hari penghematan itu
dibutuhkan, jalurnya adalah **binary orkestrator baru di dalam crate
`fase5c-thumbnail`** (satu proses, satu Environment bersama — refactor
terbatas di dalam crate itu), BUKAN memindahkan modul ke `clipvid-wrapper-5a`.
Jalur itu dicatat di §7 sebagai pekerjaan masa depan, bukan Tahap 5.

### §2.2 Arsitektur hasil keputusan (a)

```
clip thumbnail --spec thumbnail_kartu_v4_native.json
  └─ fase5a-wrapper/src/bin/clip.rs:23  (dispatch, TIDAK BERUBAH)
       └─ wrapper.rs::run_thumbnail(args)          [BERUBAH: tambah dispatch mode]
            ├─ mode == "pinned" (atau tidak ada) → jalur 5a LAMA, byte-per-byte
            │    (preflight venv+model+aset HD md5 → builder Python per format
            │     → validasi md5 == expected_md5) — TIDAK BERUBAH
            └─ mode == "native" → run_thumbnail_native() [BARU, di wrapper.rs]
                 ├─ preflight native (exit 2 bila gagal, §2.3)
                 ├─ (1) cutout    --model u2net_human_seg --input face_crop_raw
                 │        --output mask.png --rgba-out face_kartu_cutout_native.png
                 ├─ (2) upscale   --model RealESRGAN_x2plus.onnx --rgba --tile 200
                 │        --input cutout_native.png --output realesrgan2x_native.png
                 ├─ (3) gfpgan   --input realesrgan2x_native.png --upscale 1
                 │        --alpha alpha2.png --out-dir .../gfpgan --tag kartu390
                 │        → kartu390.final_rgba.png (= windah_kartu_390_hd_native.png)
                 ├─ (4) trim: dilakukan DI DALAM langkah 5 (flag --facecam-hd/--trim-rows)
                 ├─ (5a) thumbnail --format 9x16 --facecam-hd ... --facecam-trim-rows 440
                 ├─ (5b) thumbnail --format 3x4  --facecam-hd ... --facecam-trim-rows 440
                 └─ tulis tahap5-work/run-report.json + ringkasan stdout
```

**Resolusi path binary native (diputuskan, bukan ditebak):**

| Item | Aturan |
|---|---|
| Direktori binary | Env var `CLIPVID_FASE5C_DIR`, default `/home/hatch/workspace/motion-klip/super-engine-rust/fase5c-thumbnail`. Binary di `$CLIPVID_FASE5C_DIR/target/release/{cutout,upscale,gfpgan,thumbnail}`. |
| Model ONNX | `$CLIPVID_FASE5C_DIR/models/{RealESRGAN_x2plus.onnx,GFPGANv1.4.onnx,retinaface_resnet50.onnx,parsenet.onnx}`. |
| Model cutout | Dari spec field `facecam.cutout_model` (path absolut, Lampiran B) — BUKAN dari `CLIPVID_FASE5C_DIR`, karena modelnya milik `rembg-venv`. |
| `ORT_DYLIB_PATH` | Bila env var belum di-set, wrapper men-set-nya untuk anak-proses ke default `/home/hatch/workspace/motion-klip/rembg-venv/lib/python3.12/site-packages/onnxruntime/capi/libonnxruntime.so.1.32.0` (dylib yang dipakai semua parity Tahap 1–4, LAPORAN_TAHAP1 §4.4). Bila file itu tidak ada → preflight gagal (exit 2). Bila SUDAH di-set, pakai nilai itu apa adanya (jangan timpa). |
| Threads | `--threads 2` untuk ketiga CLI ONNX (dikunci di semua gerbang parity Tahap 1–4; thread memengaruhi urutan reduksi floating-point). |

**Direktori kerja native (diputuskan):** semua intermediate + output native
untuk satu run spec tinggal di `<dir-spec>/tahap5-work/` — yaitu direktori
`work/tahap5/` SUDAH ADA di `fase5c-thumbnail/` untuk spec kanonik
(`thumbnail_kartu_v4_native.json` tinggal di `fase5c-thumbnail/`, jadi
run-dir = `fase5c-thumbnail/work/tahap5/run-native/`). Nama file intermediate
tetap (deterministik, ditimpa tiap run):

```
work/tahap5/run-native/
  mask.png                          (L 280x260, langkah 1)
  face_kartu_cutout_native.png      (RGBA 280x260, langkah 1)
  kartu390_realesrgan2x_native.png  (RGBA 560x520, langkah 2)
  alpha2.png                        (L 560x520, diekstrak dari RGBA langkah 2 —
                                     lihat catatan di bawah)
  gfpgan/kartu390.final.png         (RGB 560x520, langkah 3)
  gfpgan/kartu390.final_rgba.png    (RGBA 560x520, langkah 3)
  gfpgan/kartu390.{aligned_512,restored,argmax,softmask}.png + .meta.json
  windah_kartu_390_hd_native.png    (salinan final_rgba, nama per upscale.output)
  thumbnail_9x16_native.png         (RGB 1080x1920, langkah 5a)
  thumbnail_3x4_native.png          (RGB 1080x1440, langkah 5b)
  run-report.json                   (perintah + exit code + waktu + md5 tiap langkah)
```

**Catatan `alpha2.png`:** alpha 560×520 hidup di dalam RGBA langkah 2;
langkah 3 (`gfpgan --alpha`) butuh alpha sebagai file terpisah (karena CLI
gfpgan menerima input RGB). Ekstraksi kanal A dari RGBA → L adalah operasi
trivial — **diputuskan: ekstraksi dilakukan oleh binary `upscale` itu
sendiri** (saat `--rgba`, tulis juga `<output-stem>.alpha.png` di samping
output, atau terima flag `--alpha-out <path>` — agen implementasi memilih;
kontraknya: file L 560×520 byte-identik dengan kanal A output RGBA).
Alternatif (wrapper mengekstrak) DITOLAK karena wrapper tidak punya
dependensi `image`. **INFERENSI (confidence tinggi):** ini satu-satunya
tempat di mana "siapa yang pegang alpha" berpindah file — didokumentasikan
di sini supaya tidak ada yang menebak.

### §2.3 Preflight native (fail-fast, exit 2 — sebelum kerja apa pun)

Meniru pola `run_thumbnail` 5a (`wrapper.rs`, preflight §2) — daftar periksa
native, SEMUA dicek sebelum langkah 1 berjalan; satu pun gagal → cetak daftar
+ exit 2, tanpa output setengah jadi:

1. Spec valid + `upscale.mode == "native"` (nilai lain selain
   `"pinned"`/`"native"` → exit 2, "mode tidak dikenal").
2. `$CLIPVID_FASE5C_DIR/target/release/{cutout,upscale,gfpgan,thumbnail}`
   ada + executable.
3. Keempat model ONNX ada (`models/` + `facecam.cutout_model` dari spec).
4. `ORT_DYLIB_PATH` (nilai env atau default) menunjuk file yang ada.
5. `facecam.asset_raw` ada + md5 == `asset_raw_md5` (Lampiran B).
6. Aset pinned `facecam.asset_hd` ada + md5 == `asset_hd_md5` (referensi /
   fallback — tetap dicek walau tidak dipakai sebagai input; alasannya
   `validate_static` di `thumbnail` binary juga mengeceknya, dan pinned
   asset adalah fallback bila native gagal).
7. Semua aset lain + `gameplay.asset` ada (sama seperti preflight 5a).
8. `work/tahap5/run-native/` dapat dibuat/ditulis.
9. **TIDAK ADA probe venv Python / `python` di jalur native** — sengaja
   tidak dicek, karena jalur native tidak boleh menyentuhnya (bukti G5-1).

### §2.4 File + fungsi yang BERUBAH (daftar persis — agen implementasi)

**Di `fase5c-thumbnail/` (crate modul — perubahan aditif saja):**

| File | Perubahan | Alasan |
|---|---|---|
| `src/bin/cutout.rs` | Tambah flag opsional `--rgba-out <path>`: tulis RGBA (RGB input byte-identik + A = mask). Perilaku tanpa flag TIDAK BERUBAH. | §1.1 — perakitan RGB+mask harus di crate yang punya `image`. |
| `src/bin/upscale.rs` | Tambah flag `--rgba`: bila input ber-alpha, output RGBA (RGB via model, A via `resize_gray_pil` LANCZOS 2×); tulis juga alpha terpisah (`--alpha-out <path>`, default `<output-stem>.alpha.png`). Tanpa flag: perilaku hari ini (RGB + warning stderr) TIDAK BERUBAH. | §1.2 — alpha 2× adalah bagian langkah 2, bukan kerja wrapper. |
| `src/bin/gfpgan.rs` | (a) Tambah flag `--alpha <alpha2.png>`: tulis `<tag>.final_rgba.png` (RGB = final, A = alpha passthrough byte-identik). Tanpa flag: perilaku hari ini TIDAK BERUBAH. (b) `meta.json`: tambah field `n_faces_detected` (jumlah deteksi di atas ambang SEBELUM mengambil wajah pertama). | §1.3 — `dstack` + K6 (wrapper harus bisa fail-fast bila ≠1 wajah). |
| `src/bin/thumbnail.rs` | Tambah flag opsional `--facecam-hd <path>` + `--facecam-trim-rows <n>`: override path HD yang dimuat `build_facecam` + iris baris [0:n] sebelum assert `asset_hd_size`. Tanpa flag: perilaku hari ini TIDAK BERUBAH. | §1.4 — trim adalah bagian memuat input facecam. |
| `src/thumbnail_json.rs` | Tambah field opsional di `Facecam`: `asset_raw`, `asset_raw_md5`, `cutout_model`, `cutout_model_md5`, `trim_rows` (semua `#[serde(default)]` — spec lama tanpa field ini tetap parse). `validate_static` diperluas: bila field-field itu ada, cek keberadaan + md5-nya. | Lampiran B — spec native butuh field baru tanpa merusak spec lama. |
| `src/composite.rs` | `build_facecam` menerima input HD dari parameter (path + trim opsional), bukan selalu `facecam_path()`. Bentuk persisnya (struct parameter / argumen tambahan) diserahkan ke agen implementasi; kontraknya: tanpa override, perilaku identik hari ini (termasuk assert ukuran + pin SHIFT). | §1.4/§1.5 — satu-satunya perubahan di dalam `composite.rs`. |
| `thumbnail_kartu_v4_native.json` | **File BARU** (Lampiran B). | K8 — spec asli tidak disentuh. |
| `Cargo.toml` / `Cargo.lock` | **TIDAK BERUBAH** (tidak ada dependensi baru). | Semua perubahan di atas hanya memakai dependensi yang sudah ada. |

**Di `fase5a-wrapper/` (crate pembungkus — hanya `wrapper.rs`):**

| File | Perubahan | Alasan |
|---|---|---|
| `src/wrapper.rs` | (1) `ThumbnailSpec::UpscaleSpec`: tambah pembacaan `mode` (sudah ada sebagai field `mode: String` — `wrapper.rs` struct `UpscaleSpec` sudah memilikinya, hanya `#[allow(dead_code)]`; jadikan hidup). (2) `run_thumbnail`: dispatch berdasarkan `mode` → `run_thumbnail_native()` bila `"native"`, jalur lama bila `"pinned"`/tidak ada. (3) Fungsi baru `run_thumbnail_native()` + helper preflight native + penulisan `run-report.json`. (4) `thumbnail_usage()`: dokumentasikan mode + env var (teks bantuan saja). | Inti seam (a). |
| `src/bin/clip.rs` | **TIDAK BERUBAH.** Dispatch `args[1] == "thumbnail"` tetap. | Menjaga binary `clip` GO 5a. |
| `Cargo.toml` / `Cargo.lock` | **TIDAK BERUBAH.** Tidak ada dependensi baru (tidak ada `image`, tidak ada `ort`, tidak ada path-dep ke `fase5c-thumbnail`). | §2.1 butir 2 — ini syarat keras, bukan preferensi. |
| `examples/kartu-v4/thumbnail.json` | **TIDAK BERUBAH** (mode tetap `"pinned"`). | Spec 5a adalah regresi G5-7. |
| `src/lib.rs`, `src/spec.rs`, `src/components.rs` | **TIDAK BERUBAH.** | Di luar cakupan Tahap 5. |

**TIDAK BOLEH berubah (daftar larangan eksplisit):**

- Template Fase 3 (`fase3-skill/template/`) dan binary `clip` hasil promosi
  5e — Tahap 5 tidak menyentuh render video sama sekali.
- `fase2-gates/`, `fase5b-gates/` — gates tidak disentuh.
- Builder Python v4 (`build_thumbnails_v4_*.py`), `lucia_v2_facecam.py`,
  `upscale_kartu_390.py`, `make_cutout.py` — sumber kebenaran, bukan yang
  diubah.
- File referensi `kartu-rahasia/out/thumbnail_{9x16,3x4}_v4.png` dan aset
  pinned (`windah_kartu_390_hd_trim440.png`, `face_kartu_cutout.png`,
  `face_crop_raw.png`) — tidak pernah ditimpa oleh run native.
- `thumbnail_kartu_v4.json` (spec pinned) — hanya dibaca.
- Perilaku `clip gates` — tidak disentuh.
- **Jalur Python `clip thumbnail` harus tetap jalan sampai native GO +
  uji buta + keputusan Boss (§3.3).** Setiap perubahan yang memutus jalur
  Python adalah regresi yang membatalkan Tahap 5, bukan kemajuan.

### §2.5 Kontrak error + exit code (native)

| Situasi | Perilaku |
|---|---|
| Preflight gagal (binary/model/aset/ORT hilang, md5 mentah tidak cocok, mode tidak dikenal) | stderr jelas + **exit 2**, sebelum langkah 1. Sama seperti konvensi 5a (`thumbnail_usage` + LAPORAN_FASE5A §4: exit 2 = spec/preflight gagal). |
| Satu langkah subprocess exit ≠ 0 | Wrapper berhenti SEGERA (langkah berikut TIDAK jalan), teruskan stderr anak apa adanya, **exit 1**. `run-report.json` mencatat langkah yang gagal + exit code-nya. |
| `gfpgan` meta `n_faces_detected != 1` (0 atau ≥2) | Wrapper gagalkan run (**exit 1**) dengan pesan eksplisit ("ditemukan N wajah, pipeline native Tahap 5 hanya mendukung 1"). Jangan lanjut ke compositing dengan gambar tanpa wajah / wajah salah. |
| `thumbnail` binary gagal validasi (aset/md5/pin font/SHIFT) | Exit 1 (perilaku binary itu sendiri, `src/bin/thumbnail.rs` mengembalikan `ExitCode::FAILURE`). |
| Output akhir hilang / dimensi salah | Wrapper memvalidasi seperti 5a: file ada, dimensi PNG sesuai `formats.*.size` (baca IHDR, `png_dimensions` di `wrapper.rs`). **TIDAK ada validasi md5 == `expected_md5`** untuk output native — md5 PNG Rust ≠ PIL by encoder (LAPORAN_TAHAP3 §6.2); yang berlaku adalah SSIM/PSNR oleh harness (§4). |
| Sukses | **Exit 0** + ringkasan stdout (per langkah: waktu + md5 output) + `run-report.json`. |

### §2.6 Alasan opsi (b) ditolak — ringkas untuk koordinator

| Keberatan terhadap (b) | Jawaban |
|---|---|
| "In-process lebih cepat (tanpa spawn + load ulang)" | Benar tapi kecil (~detik) dan bukan bottleneck — RENCANA §4.3 hanya menuntut ≤ waktu Python. Bukan alasan mengorbankan modul GO. |
| "Library bersama lebih rapi" | Rapi ≠ aman di sini: menggabungkan crate berarti menggabungkan risiko build (ffmpeg 51 menit + LTO + fingerprint) dengan risiko ort-vendored. Kerapian bisa dicapai nanti lewat binary orkestrator di crate `fase5c` (§7). |
| "Subprocess terasa seperti 5a, bukan kemajuan" | Kemajuan Tahap 5 adalah **isi** pipeline-nya (Python → Rust), bukan polanya. Pola (b) sudah terbukti di 5a; mengganti pola + isi sekaligus melanggar "JANGAN port native sekaligus" (RENCANA baris 11). |
| "Bagaimana bila Boss minta satu binary `clip` saja?" | Tetap satu binary `clip` dari sudut pengguna — subprocess adalah detail internal (sama seperti `clip gates` hari ini yang memanggil `run_gates.py`). Distribusi binary native `fase5c` ikut paket yang sama; bukan perintah baru yang terlihat pengguna. |

---

## §3. Antarmuka CLI — `clip thumbnail` tetap sama, tanpa flag baru

### §3.1 Keputusan: YA, tanpa flag baru

**Perintah tidak berubah:**

```bash
clip thumbnail --spec <thumbnail.json>
```

Satu-satunya yang berubah adalah **ISI spec** yang diberikan: spec dengan
`"upscale": {"mode": "native", ...}` menjalankan pipeline native; spec
dengan `"mode": "pinned"` (atau tanpa field `mode`) menjalankan pipeline
Python 5a persis seperti hari ini. **Tidak ada flag `--native`,
`--engine`, `--no-python`, atau sejenisnya — DITOLAK dengan alasan:**

1. **Satu sumber kebenaran.** Spec JSON sudah menjadi sumber kebenaran
   pipeline thumbnail sejak 5a (field `upscale.mode` sudah ada — nilainya
   `"pinned"`). Flag CLI akan menciptakan sumber kebenaran kedua yang bisa
   bertentangan dengan spec (flag `--native` + spec `pinned` = perilaku apa?).
   Menjawab pertanyaan itu saja sudah merupakan bug yang menunggu terjadi.
2. **Reproduksibilitas.** Run native dapat diulang dari SATU file spec
   (`thumbnail_kartu_v4_native.json`) tanpa mengingat flag apa yang dipakai
   di baris perintah. `run-report.json` mencatat spec yang dipakai — cukup.
3. **Kompatibilitas 5a.** `parse_thumbnail_args` hari ini hanya menerima
   `--spec` dan menolak flag asing (`wrapper.rs: parse_thumbnail_args` +
   test `thumbnail_args_require_spec`; LAPORAN_FASE5A §4: flag asing →
   exit 2). Menambah flag berarti mengubah parser yang sudah GO — tanpa
   manfaat yang tidak bisa dicapai field spec.

**FAKTA — parser saat ini (`wrapper.rs`, `parse_thumbnail_args`):** hanya
`--spec` + `--help`/`-h`; argumen lain → `Err("argumen tidak dikenal")` →
exit 2. Parser ini **TIDAK BERUBAH** di Tahap 5.

### §3.2 Masa transisi (berlaku sejak Tahap 5 GO sampai keputusan Boss)

| Aturan | Isi |
|---|---|
| Default = Python | Spec tanpa `mode`, atau `mode: "pinned"`, SELALU jalur Python 5a. Tidak ada perubahan perilaku default — ini yang melindungi semua klip lain yang memakai `clip thumbnail` hari ini. |
| Native = opt-in per spec | Hanya spec yang secara eksplisit menulis `"mode": "native"` yang memakai jalur native. Kartu adalah satu-satunya spec native di Tahap 5. |
| Kedua jalur hidup berdampingan | `clip thumbnail` mendukung keduanya dalam satu binary yang sama. Harness regresi (G5-7) menjalankan keduanya pada setiap perubahan wrapper. |
| Native BUKAN default untuk klip baru | Klip selain Kartu TIDAK BOLEH memakai mode native di Tahap 5 — alasannya K6 (satu wajah) + A6 (multi-wajah) + A2 (upscale=1 hanya teruji di Kartu). Perluasan ke klip lain adalah pekerjaan pasca-Tahap-5 (lihat §7). |
| Laporan per run | Setiap run native menulis `run-report.json` (§2.2) — mode, spec, perintah tiap langkah, exit code, waktu, md5 output. Tanpa laporan ini, run dianggap tidak tercatat (harness menolak memakai hasilnya). |

### §3.3 Kapan jalur Python boleh dihapus — JAWABAN: bukan di Tahap 5

**DILARANG menghapus jalur Python di Tahap 5.** Penghapusan hanya boleh
dipertimbangkan bila SEMUA kondisi berikut terpenuhi — dan itupun butuh
keputusan Boss tersendiri (bukan keputusan agen):

1. Tahap 5 GO penuh (§4, G5-1–G5-8) — termasuk determinisme 2 run + regresi
   Python hijau.
2. Uji buta Boss (§6) menyatakan set native **setara** dengan set Python
   untuk KEDUA format.
3. Native sudah dipakai sebagai jalur utama untuk ≥1 klip nyata SELAIN
   Kartu (generalisasi K6/A6 sudah diberesi), tanpa insiden, selama ≥1
   siklus rilis.
4. Boss secara eksplisit memerintahkan penghapusan (atau menyetujui usulan
   tertulis yang menyebut keempat kondisi di atas).

**INFERENSI (confidence tinggi):** bahkan setelah kondisi 1–4 terpenuhi,
penghapusan yang bijak adalah **menonaktifkan default** (jadikan Python
sebagai fallback tersembunyi) dulu, bukan menghapus kode — preseden 5b:
"gerbang yang gagal parity setelah 2 iterasi → gerbang itu tetap Python
(hibrida permanen)" (RENCANA baris 150). Hibrida permanen adalah hasil yang
dapat diterima, bukan kegagalan.

---

## §4. GO gate integrasi — dikunci DI AWAL (tidak dilonggarkan)

Gerbang ini ditetapkan SEBELUM implementasi selesai, mengikuti preseden
Tahap 1–4 (gerbang ditulis dulu, tidak dilonggarkan saat hasil sulit).
**16:9 v4 Kartu TIDAK ada — uji 9:16 + 3:4 saja (K7).** Semua pengukuran
memakai harness yang sudah ada + teruji: `scripts/measure_thumbnail.py`
(PSNR/SSIM, LAPORAN_TAHAP3 §3) dan `scripts/audit_rules.py` (22 aturan,
LAPORAN_TAHAP3 §3) — keduanya dijalankan koordinator/harness dari disk,
bukan dari klaim.

### §4.0 Gerbang pra-integrasi (harus lolos SEBELUM run end-to-end pertama)

| Gate | Kriteria | Mengapa dulu |
|---|---|---|
| **G5-0a** | Cutout `human_seg` (Rust, model `u2net_human_seg.onnx`) vs alpha `face_kartu_cutout.png`: **IoU ≥ 0,999 + mean\|diff\| ≤ 1,0** (gerbang yang sama dengan Tahap 1). | K4 — Tahap 1 mengukur `u2net` biasa; produksi memakai `human_seg`. Bila gagal: integrasi BERHENTI sampai diputuskan apakah mask `human_seg` memang berbeda (maka port-lah `human_seg` secara eksplisit — kode sama, model beda) atau ada bug. |
| **G5-0b** | Upscale RGB (Rust) vs torch `enhance` pada RGB cutout Kartu yang sama: **PSNR ≥ 60 dB** (input RGB, bukan mode-L — lihat §1.2 butir 3). | Menutup celah mode-L Tahap 2 §5.1 pada jalur produksi yang sebenarnya. |
| **G5-0c** | Alpha 2× Rust (`resize_gray_pil`) vs PIL `Image.resize((560,520), LANCZOS)`: **0 piksel beda**. | Jalur alpha belum pernah diuji; port resize sudah terbukti 0-beda pada mask, tapi bukan pada alpha ini. |
| **G5-0d** | GFPGAN Rust vs torch **fixed-noise** pada input 560×520 (RGB hasil langkah 2), **`upscale=1`**: wajah aligned 512 **PSNR ≥ 60 dB + SSIM ≥ 0,98**, mask IoU ≥ 0,999. | A2 — angka Tahap 4 (71,93–73,83 dB) memakai upscale=2 pada input 200–280 px; produksi memakai upscale=1 pada 560×520. Gate Tahap 4 TIDAK BOLEH dikutip sebagai bukti untuk konfigurasi ini. |

### §4.1 Gerbang integrasi (run end-to-end)

| Gate | Kriteria (per format 9:16 + 3:4, kecuali dinyatakan lain) | Alat |
|---|---|---|
| **G5-1 — nol Python** | `clip thumbnail --spec thumbnail_kartu_v4_native.json` exit 0 **dengan venv Python + `python` sistem dibuat tidak tersedia** (uji: `venv_python` di spec menunjuk path yang tidak ada + `python` = `/bin/false`; run native HARUS tetap sukses). Bukti tambahan: `run-report.json` tidak mencatat satu pun pemanggilan `python3`/`python`. | Harness (uji sabotase) |
| **G5-2 — piksel akhir** | **SSIM ≥ 0,98 + PSNR ≥ 35 dB** vs referensi v4 per format (9:16 md5 `2e7ad1e5…`, 3:4 `d4d30bdb…`). **Target ambisius: bit-identik** (0 piksel beda, SSIM 1,000000, PSNR inf) seperti Tahap 3 — dicatat sebagai target, bukan syarat lolos. | `scripts/measure_thumbnail.py --ref <v4> --cand <native>` |
| **G5-3 — audit aturan** | `audit_rules.py` **22/22 PASS** kedua format (ambang yang sama dengan Tahap 3; margin tipis #21/#22/#13/#7 adalah margin v4 sendiri, LAPORAN_TAHAP3 §6.4). | `scripts/audit_rules.py --png <native> --format 9x16\|3x4` |
| **G5-4 — test hijau** | `cargo test --release` hijau di **KEDUA** crate: `fase5c-thumbnail` (71 test saat Tahap 4 + test baru Tahap 5) dan `fase5a-wrapper` (test lama + test baru dispatch native). Dengan `ORT_DYLIB_PATH` ter-set (catatan lingkungan yang sudah ada, LAPORAN_TAHAP3 §5.4). | `cargo test --release` (koordinator rerun) |
| **G5-5 — determinisme** | **2 run native → PNG final piksel-identik** (max\|diff\| 0, 0 piksel beda, kedua format) DAN intermediate HD RGBA piksel-identik antar run. Ini bukti fixed-noise end-to-end (bukan hanya per modul). | Pixel-diff langsung (numpy), seperti LAPORAN_TAHAP3 §5.1 |
| **G5-6 — jejak modul** | Tiap intermediate lolos gate modulnya pada run end-to-end yang sama: mask IoU ≥ 0,999 (G5-0a), upscale RGB PSNR ≥ 60 dB (G5-0b), GFPGAN wajah-512 PSNR ≥ 60 dB + IoU ≥ 0,999 (G5-0d). | Harness parity (agen harness) |
| **G5-7 — regresi Python** | `clip thumbnail --spec examples/kartu-v4/thumbnail.json` (mode `pinned`) tetap **md5-identik** dengan referensi v4 kedua format (`expected_md5` cocok) — hasil yang sama dengan GO 5a (LAPORAN_FASE5A §4). | `clip thumbnail` + `md5sum` |
| **G5-8 — preflight** | Tiap kondisi gagal di §2.3 (binary hilang / model hilang / ORT hilang / md5 mentah tidak cocok / `n_faces_detected != 1`) → **exit 2 (preflight) atau exit 1 (tengah jalan)** dengan pesan jelas, tanpa output setengah jadi yang diklaim sukses. Minimal 3 kasus negatif diuji. | Harness (uji negatif) |

**NO-GO (mengikat — dari RENCANA §4.3/§6 + preseden 5b):**

- Bila G5-2 gagal di satu format pun → integrasi TIDAK GO; modul penyebab
  kembali ke meja parity (bukan ambang yang dilonggarkan).
- Bila G5-1 gagal (satu pun pemanggilan Python tersembunyi) → integrasi
  TIDAK GO, apapun skor pikselnya. "Tanpa satu pun subprocess Python"
  adalah syarat biner, bukan skor.
- Bila uji buta Boss (§6) membedakan set native sebagai **lebih jelek** di
  satu format pun → modul itu kembali ke Python (RENCANA baris 155) — Tahap 5
  tetap bisa dinyatakan selesai parsial (hibrida permanen), dengan catatan
  jujur mana yang native dan mana yang subprocess.

### §4.2 Yang BUKAN gate (jangan dijadikan syarat lolos)

- **md5 file PNG native vs `expected_md5`** — mustahil lolos by design
  (encoder PNG berbeda, LAPORAN_TAHAP3 §6.2). Yang diukur adalah piksel.
- **md5 HD native vs HD pinned** — mustahil lolos by design (noise acak
  vs fixed-noise, K5). Yang diukur adalah gate modul + piksel akhir.
- **Waktu per set ≤ waktu Python** (RENCANA §4.3) — dicatat sebagai
  **pengamatan** (waktu native vs Python diukur + dilaporkan), bukan gate
  keras Tahap 5: tidak ada angka waktu Python end-to-end yang terukur
  apel-ke-apel untuk pipeline thumbnail (angka RE/GFPGAN Python ada per
  modul, bukan per set). Bila native ternyata lebih lambat, itu temuan
  untuk §7, bukan NO-GO.
- **E2E paste-back GFPGAN ≥ 70 dB** — angka sekunder (LAPORAN_TAHAP4 §5.5:
  artefak truncasi uint8). Gate yang mengikat adalah wajah-512 (G5-0d).

---

## §5. Risiko tertinggi integrasi

Diurutkan berdasarkan (dampak × kemungkinan) — bukan berdasarkan urutan
pipeline. Setiap risiko membawa mitigasi yang sudah diputuskan, bukan
sekadar kekhawatiran.

| # | Risiko | Dampak bila terjadi | Mitigasi (diputuskan) |
|---|---|---|---|
| **R1** | **Cutout `human_seg` ≠ `u2net`** — mask produksi (`human_seg`) berbeda dari yang di-port Tahap 1 (`u2net`) pada `face_crop_raw.png`, sehingga alpha cutout native ≠ alpha yang dipakai builder v4 (K4, A1). | Tertinggi — alpha yang salah menggeser SEMUA tahap berikutnya (upscale RGB di tepi, GFPGAN, kertas/arc). Final PSNR bisa jatuh di bawah 35 dB walau tiap modul lain sempurna. | G5-0a SEBELUM run end-to-end. Bila IoU < 0,999: (i) pastikan model yang dipakai memang `human_seg` (bukan salah file); (ii) bila memang berbeda secara inheren, port-lah `human_seg` sebagai model cutout (kode sama — graf identik, §1.1) dan ukur ulang; (iii) bila tetap gagal setelah itu, Tahap 5 berhenti di cutout (hibrida: cutout tetap Python, sisa native). |
| **R2** | **GFPGAN `upscale=1` belum teruji** — parity Tahap 4 memakai upscale=2; produksi memakai upscale=1 pada input 2× lebih besar (A2). Jalur bg-resize Lanczos4 + paste-back pada upscale=1 (identitas) vs upscale=2 bisa berbeda perilakunya. | Tinggi — wajah hasil restore bisa bergeser sub-piksel di paste-back; E2E bisa jatuh; final PSNR terpengaruh. | G5-0d SEBELUM run end-to-end, pada input 560×520 yang sebenarnya. Bila gagal: selidiki bg-resize/paste-back (kode `gfpgan.rs:913-960` sudah mencatat identitas Lanczos4 — verifikasi klaim itu dengan uji). |
| **R3** | **Referensi v4 mengandung noise acak** — HD pinned dibuat GFPGAN Python noise-acak (default `enhance`, tanpa fixed-noise). Native fixed-noise berbeda realisasi noise-nya dari referensi — selisih wajah ±beberapa level di area wajah saja. Perkiraan kasar: global PSNR final mungkin ~40–65 dB (bukan inf seperti Tahap 3), karena wajah hanya sebagian frame. | Sedang — G5-2 (≥35 dB) kemungkinan besar tetap lolos, tapi **target ambisius bit-identik hampir pasti TIDAK tercapai**. Jangan salah membaca "tidak bit-identik" sebagai kegagalan. | G5-2 memakai ambang 35 dB (bukan bit-identik) sebagai syarat lolos; bit-identik hanya target. Bila PSNR final < 35 dB: ukur PSNR per zona (`measure_thumbnail.py` sudah menyediakan) — bila zona non-wajah 0-beda dan hanya zona wajah yang berbeda, itu bukti R3 (bukan bug compositing); eskalasi ke koordinator + uji buta yang memutuskan (mata Boss > angka). |
| **R4** | **Singleton `ort::Environment`** — seseorang "merapikan" integrasi menjadi in-process di tengah jalan dan memecahkan 3 modul GO. | Tinggi — regresi yang tidak perlu; 3 modul harus diuji ulang. | Keputusan (a) di §2.1 + larangan di §2.4 (tidak ada path-dep `fase5c` di `Cargo.toml` wrapper). Koordinator menolak PR apapun yang menambah dependensi itu. |
| **R5** | **Alpha 2× belum teruji** — `resize_gray_pil` terbukti 0-beda pada mask 320×320, tapi belum pernah dipakai untuk alpha 280×260 → 560×520 (A3). | Sedang — alpha yang meleset 1 level di tepi mengubah tepi kertas/arc (area yang diaudit aturan #5/#7). | G5-0c SEBELUM run end-to-end (0 piksel beda vs PIL). |
| **R6** | **Trim salah baris** — iris [0:440] terlihat trivial, tapi bila implementasi memakai `asset_hd_size` yang salah atau me-resize, kepala/pupil bergeser. | Sedang — SHIFT/pupil dihitung dari combo; trim yang salah menggeser segalanya. | Kontrak §1.4 (iris murni, assert ukuran) + `validate_static` pin SHIFT 54 tetap menangkapnya (bila trim salah, SHIFT hitung-ulang ≠ 54 → build gagal). |
| **R7** | **Multi-wajah / tanpa wajah di klip lain** — Rust hanya pakai wajah pertama; Python merestore semua (A6). | Rendah untuk Kartu (1 wajah, terverifikasi skor deteksi 0,997909 — LAPORAN_TAHAP4 §5.1), tinggi untuk generalisasi. | K6 + §2.5: fail-fast bila `n_faces_detected != 1`. Perluasan ke multi-wajah adalah pekerjaan pasca-Tahap-5 (§7). |
| **R8** | **Regresi jalur Python** — perubahan `run_thumbnail` (dispatch mode) secara tidak sengaja memutus jalur `pinned` yang sudah GO 5a. | Tinggi — jalur Python adalah fallback + jalur produksi hari ini. | G5-7 pada setiap perubahan wrapper + `examples/kartu-v4/thumbnail.json` tidak diubah + test wrapper lama harus tetap hijau (G5-4). |
| **R9** | **Lingkungan ORT** — `ORT_DYLIB_PATH` tidak di-set / dylib 1.32 tidak ada / `ort` 1.16.3 yanked bermasalah. | Rendah — pola ini sudah jalan di Tahap 1–4 (dylib 1.32 dari `rembg-venv`, warning saja). | Preflight §2.3 butir 4 + default path yang diputuskan di §2.2. Bila dylib hilang: exit 2 yang jelas, bukan panic di tengah run. |
| **R10** | **Toolchain apt hilang (lagi)** — nasm/yasm/clang hilang 7× selama Fase 5c (LAPORAN_TAHAP4 §6.1); build crate ini tidak butuh mereka, tapi build `clip` (fframes) butuh. | Rendah untuk modul (tidak butuh), sedang untuk binary `clip` bila harus di-rebuild. | Jangan rebuild `clip` bila tidak perlu (perubahan hanya di `wrapper.rs` — rebuild `clip` tetap diperlukan, tapi itu `cargo build` biasa, bukan cold build ffmpeg). Simpan `.deb` libx264-163 persisten di `~/workspace/tools/` (sudah ada, LAPORAN_TAHAP4 §6.1). |

**INFERENSI (confidence sedang):** risiko yang PALING MUNGKIN benar-benar
menggagalkan Tahap 5 adalah R1, bukan R2/R3 — karena R1 adalah satu-satunya
risiko yang mempertanyakan **input** pipeline (bukan akurasi modul yang sudah
terbukti). Itulah sebabnya G5-0a ditaruh pertama.

---

## §6. Spesifikasi paket uji buta Boss

**Status: PAKET INI DISIAPKAN DI TAHAP 5, BUKAN DIMINTA VERDICT-NYA.**
Jangan hubungi Boss untuk uji buta selama Tahap 5 (perintah tugas).
Paket disiapkan oleh agen harness, disimpan di
`fase5c-thumbnail/work/tahap5/paket_uji_buta/` (direktori ini SUDAH ADA —
dibuat sebelum Tahap 5), dan verdict diminta nanti oleh koordinator setelah
integrasi GO. Spec ini mengikat ISI paket dan KRITERIA "setara" — supaya
nanti tidak ada yang mengubah paket atau kriteria setelah melihat hasilnya.

### §6.1 Isi paket (wajib lengkap sebelum diserahkan)

| # | Item | Spesifikasi |
|---|---|---|
| P1 | Pasangan side-by-side per format | Untuk 9:16 dan 3:4: SATU gambar berdampingan (kiri/kanan diacak — urutan dicatat di file pendamping yang TIDAK disertakan dalam paket yang dilihat Boss) berisi PNG Python v4 (referensi) vs PNG native. Resolusi penuh (1080×1920 / 1080×1440). Nama file netral: `pasangan_9x16.png`, `pasangan_3x4.png` (tanpa kata "python"/"native"/"lama"/"baru" di nama file maupun di dalam gambar). |
| P2 | Contact sheet | Satu contact sheet per format (mengikuti gerbang judge-view RENCANA §4.3 / AGENTS.md "CARA KERJA BARU MAKE.FUN" butir 4: simulasi contact sheet + tes 300px): grid 2×2 berisi (a) referensi penuh, (b) native penuh, (c) crop wajah 2×, (d) crop kartu/teks 2×. Tujuannya: Boss melihat keseluruhan + detail dalam satu pandangan. |
| P3 | Tes 300px | Versi 300px-lebar dari tiap PNG final (referensi + native, kedua format) — simulasi "judge-view" (tampilan kecil). Bila cacat hanya terlihat di 300px (atau hanya hilang di 300px), itu dicatat terpisah. |
| P4 | Pasangan kontrol A/A | SATU pasangan tambahan di mana kedua sisi adalah PNG Python v4 yang SAMA (did uplikasi) — tanpa diberi tahu Boss. Tujuannya mengkalibrasi false-positive: bila Boss "membedakan" pasangan kontrol ini, maka kemampuan bedanya pada pasangan asli tidak dapat dipercaya begitu saja. |
| P5 | Lembar pertanyaan (tertulis) | Pertanyaan yang akan ditanyakan ke Boss nanti (lihat §6.2) — dicetak/disertakan sebagai file teks, BUKAN ditanyakan sekarang. |
| P6 | Catatan pengacakan | File `pengacakan.json` (DI LUAR paket yang dilihat Boss — disimpan di `work/tahap5/ukur/`): sisi mana (kiri/kanan) yang Python vs native untuk tiap pasangan + pasangan mana yang kontrol A/A. Tanpa file ini paket tidak valid (tidak bisa dinilai jawabannya). |
| P7 | Angka (untuk koordinator, BUKAN untuk Boss) | `measure_thumbnail.py` + `audit_rules.py` untuk kedua PNG native (SSIM/PSNR per zona + 22 aturan) — disimpan di `work/tahap5/ukur/`, tidak ditunjukkan ke Boss sebelum verdict (supaya verdict mata tidak terkontaminasi angka). |

**FAKTA — preseden yang diikuti:** RENCANA §4.3 (gerbang GO 5c): "Boss
menilai 3 set Rust vs Python secara buta dan menyatakan setara" — paket ini
adalah 1 set (Kartu) × 2 format; "3 set" di rencana merujuk pada rencana
awal Bayi Alien (yang referensinya tidak ada di lokal — diganti Kartu v4,
RENCANA baris 103/153). Jumlah set di Tahap 5 adalah 1 klip (Kartu) — bukan
3 — dan itu dicatat jujur di sini, bukan disembunyikan: generalisasi ke
klip ke-2/ke-3 adalah pekerjaan pasca-Tahap-5 (§7).

### §6.2 Kriteria "setara" — pertanyaan yang akan ditanyakan ke Boss nanti

Pertanyaan diajukan per format (9:16, lalu 3:4), dalam bahasa yang sama
dengan cara Boss biasa memberi verdict (singkat, langsung):

1. **"Dari pasangan ini, mana yang Python (lama) dan mana yang Rust
   (native) — atau tidak bisa dibedakan?"** (jawaban: kiri / kanan / tidak
   bisa bedakan + tingkat keyakinan: yakin / ragu-ragu).
2. **"Bila harus memilih satu untuk dipublikasikan, mana yang kamu pilih —
   atau sama saja?"** (jawaban: kiri / kanan / sama saja).
3. **"Ada cacat yang terlihat di salah satu sisi? (wajah, teks, kartu,
   warna, tepi kertas — sebutkan di mana.)"** (jawaban bebas + lokasi).
4. **(Sesudah semua pasangan dinilai)** "Secara keseluruhan, apakah set
   Rust ini setara dengan set Python?" (jawaban: setara / Rust lebih baik /
   Rust lebih jelek + alasannya satu kalimat).

**Aturan verdict (dikunci sekarang, tidak boleh diubah setelah jawaban
masuk):**

| Hasil | Verdict |
|---|---|
| Boss menjawab "tidak bisa bedakan" atau "sama saja" pada KEDUA format (pertanyaan 1+2), dan tidak menemukan cacat pada sisi native (pertanyaan 3), dan menjawab "setara" atau "Rust lebih baik" (pertanyaan 4) | **GO — setara.** Gerbang GO 5c (uji buta) LOLOS. |
| Boss membedakan dengan benar + memilih Python di SATU format, ATAU menemukan cacat nyata di sisi native satu format | **NO-GO untuk format itu** — modul penyebab kembali ke Python (RENCANA baris 155); format lain yang lolos tetap GO. |
| Boss "membedakan" pasangan kontrol A/A (P4) | **Hasil uji buta TIDAK DAPAT DIPERCAYA** — ulangi uji dengan pasangan baru (bukan langsung GO/NO-GO). |
| Boss menjawab "tidak bisa bedakan" tapi angka G5-2 gagal (< 35 dB) | **NO-GO** — mata tidak menggantikan gate angka; selidiki mengapa mata tidak melihat selisih sebesar itu (kemungkinan zona yang salah diukur). |

**Yang TIDAK BOLEH dilakukan saat uji buta nanti:** menunjukkan angka
SSIM/PSNR ke Boss sebelum ia menjawab; memberi tahu sisi mana yang native;
menanyakan verdict per modul (Boss menilai GAMBAR, bukan modul); mengulang
pertanyaan sampai jawabannya berubah.

---

## Lampiran A — BELUM DIKETAHUI (daftar lengkap)

Setiap butir mencantumkan di mana sudah dicari + apa yang harus dilakukan
agen harness/implementasi untuk menjawabnya. Tidak ada butir yang boleh
dijawab dengan tebakan.

| # | Butir | Sudah dicari di | Cara menjawab |
|---|---|---|---|
| **A1** | Apakah mask `u2net_human_seg` pada `face_crop_raw.png` sama dengan mask `u2net` (Tahap 1: IoU 1,000000) dan dengan alpha `face_kartu_cutout.png`? Selisihnya berapa (IoU / mean\|diff\|)? | `make_cutout.py` (model `human_seg`), LAPORAN_TAHAP1 §4 (model `u2net`), file `u2net_human_seg.onnx` ada (md5 `c09ddc2e…`) — tapi TIDAK ADA pengukuran mask `human_seg` vs `u2net` di laporan manapun. | G5-0a: jalankan `cutout --model u2net_human_seg.onnx` pada `face_crop_raw.png`, hitung IoU + mean\|diff\| vs alpha `face_kartu_cutout.png` dan vs mask `u2net` Rust. |
| **A2** | Berapa PSNR/SSIM GFPGAN Rust-vs-torch-fixed-noise pada konfigurasi PRODUKSI (`upscale=1`, input 560×520)? | LAPORAN_TAHAP4 §5.1 (71,93–73,83 dB — tapi `upscale=2`, input 200–280 px); §6.2 ("upscale=1 … parity belum diukur"). | G5-0d: ukur pada input 560×520 hasil langkah 2, `upscale=1`, wajah aligned 512. |
| **A3** | Apakah alpha 2× Rust (`resize_gray_pil`) 0-piksel-beda vs PIL LANCZOS pada alpha 280×260 → 560×520? | LAPORAN_TAHAP1 §4.1 (resize 0-beda — tapi pada resize 320×320 dan mask, bukan alpha 2× ini). | G5-0c: bandingkan langsung dengan `PIL Image.resize((560,520), LANCZOS)`. |
| **A4** | Berapa PSNR/SSIM global final native-vs-v4 yang sebenarnya (mengingat referensi mengandung noise acak, R3)? Perkiraan ~40–65 dB belum terukur. | Tidak ada pengukuran — run end-to-end pertama belum terjadi. | G5-2 + PSNR per zona: bila hanya zona wajah yang berbeda dan zona lain 0-beda, itu konfirmasi R3. |
| **A5** | Berapa waktu compositing Rust per format (`thumbnail` binary) dan total waktu run native end-to-end? | LAPORAN_TAHAP3 tidak melaporkan waktu `thumbnail` binary; waktu per modul ada (Tahap 1/2/4) tapi bukan total end-to-end. | Ukur di run G5-5 (waktu per langkah di `run-report.json`). Bukan gate keras (§4.2). |
| **A6** | Bagaimana perilaku native pada facecam multi-wajah (Python merestore semua; Rust hanya wajah pertama)? Dan pada tanpa wajah (CLI exit 0 tanpa `final.png`)? | `src/gfpgan.rs:908-930` (hanya wajah pertama) + `src/bin/gfpgan.rs:120-139` (n_faces=0 → exit 0, tanpa final) + LAPORAN_TAHAP4 §6.2. Tidak ada fixture multi-wajah / tanpa wajah. | Di luar Tahap 5 (Kartu = 1 wajah). Untuk generalisasi: buat fixture multi-wajah + tanpa wajah, ukur, lalu putuskan (fail-fast vs dukung). K6 mengunci perilaku Tahap 5: fail-fast bila `n_faces_detected != 1`. |
| **A7** | Apakah `face_kartu_cutout.png` yang dipakai builder v4 SAMA PERSIS dengan hasil `rembg human_seg` hari ini (atau dibuat dengan versi rembg/model yang berbeda di 28 Nov)? | `make_cutout.py` (28 Nov) + file cutout ada (md5 `9ae88ba0…`) — tapi tidak ada log versi rembg/model saat file itu dibuat. | G5-0a menjawab secara tidak langsung: bila IoU Rust-`human_seg` vs alpha pinned ≥ 0,999, maka rantai reproduksibel; bila tidak, selidiki versi rembg (`rembg-venv` hari ini vs saat itu). |
| **A8** | Berapa `load_time` ketiga model GFPGAN (RetinaFace + GFPGAN + ParseNet) secara terpisah? | LAPORAN_TAHAP4 §5.4 melaporkan total pipeline, bukan load per model. | Ukur di G5-5 (waktu per langkah sudah termasuk load; pisahkan bila perlu). Bukan gate. |
| **A9** | Nama persis flag baru (`--rgba-out`, `--rgba`, `--alpha`, `--facecam-hd`, `--facecam-trim-rows`) — apakah agen implementasi memakai nama ini atau nama lain? | Belum diputuskan oleh agen implementasi (mereka bekerja paralel dengan spec ini). | Spec ini mengikat KONTRAK (apa yang dilakukan flag itu), bukan namanya; nama final dicatat di laporan implementasi + koordinator memastikan wrapper memanggil nama yang benar. Bila nama berbeda, spec ini diperbarui (revisi kecil) — bukan wrapper yang menebak. |
| **A10** | Apakah `thumbnail` binary perlu tahu `trim_rows` dari spec, atau cukup dari `--facecam-trim-rows` CLI? | `thumbnail_kartu_v4.json` hari ini tidak punya field trim (trim sudah terjadi sebelum builder). | Lampiran B mengusulkan field `facecam.trim_rows` di spec native (single source of truth) + flag CLI sebagai override run. Bila agen implementasi memilih hanya-salah-satu, catat pilihannya di laporan + perbarui spec ini. |
| **A11** | 16:9 v4 Kartu — apakah akan dibuat (referensi untuk gate 16:9) atau format 16:9 tetap di luar cakupan 5c? | LAPORAN_TAHAP1 §2.2 ("v4 TIDAK PERNAH dibuat — hanya v1/v2"); diwariskan Tahap 2–4. | Keputusan Boss / koordinator pasca-Tahap-5. Bukan bagian Tahap 5 (K7). |
| **A12** | Apakah `ort` 1.16.3 (yanked, vendored) akan tetap dipertahankan bila vendor bermasalah, atau pindah ke 2.x stabil? | LAPORAN_TAHAP1 §4.3 (opsi (a)/(b) dicatat, keputusan "untuk nanti"). | Bukan Tahap 5. Dicatat di sini supaya tidak hilang. |

---

## Lampiran B — Perubahan `thumbnail.json` (spec native)

Spec native = **file baru** `fase5c-thumbnail/thumbnail_kartu_v4_native.json`:
salinan `thumbnail_kartu_v4.json` + perubahan di bawah ini. TIDAK ADA field
lama yang diubah nilainya (khususnya `facecam.asset_hd`,
`asset_hd_md5: 34e02d6d…`, `formats.*.expected_md5`, dan semua pin
geometri/teks — semuanya tetap, karena mereka adalah referensi + pin
validasi).

```diff
 {
   "clip": "Kartu Rahasia",
   "version": "v4",
+  "_meta": { ...tambah: "mode native — spec ini menjalankan pipeline Rust;
+             spec pinned (thumbnail_kartu_v4.json) tidak berubah" },
   "facecam": {
     "asset_hd": "windah_kartu_390_hd_trim440.png",      // TETAP (referensi/fallback)
     "asset_hd_md5": "34e02d6d7ed7d93a40c947c8bd030b49",  // TETAP
     "asset_hd_size": [560, 440],                        // TETAP
+    "asset_raw": "face_crop_raw.png",                   // BARU — input langkah 1
+    "asset_raw_md5": "504720bfb11e2b2821a8bcd3de91dff2", // BARU (saya ukur)
+    "cutout_model": "/home/hatch/workspace/motion-klip/rembg-venv/models/models/u2net_human_seg/u2net_human_seg.onnx",  // BARU
+    "cutout_model_md5": "c09ddc2e0104f800e3e1bb4652583d1f",  // BARU (saya ukur)
+    "trim_rows": 440,                                   // BARU — iris [0:440], §1.4
     ... (semua field lain TETAP)
   },
   "upscale": {
-    "mode": "pinned",
+    "mode": "native",                                    // DIUBAH — pemilih jalur (§3.1)
     "models": ["RealESRGAN_x2plus.pth", "GFPGANv1.4.pth"],  // TETAP (dokumentasi;
                                                              // model native adalah ONNX di fase5c/models/)
     "script": "upscale_kartu_390.py",                   // TETAP (dokumentasi urutan)
     "source": "face_kartu_cutout.png",                  // TETAP sebagai BASENAME output langkah 1
     "output": "windah_kartu_390_hd.png",                // TETAP sebagai BASENAME output langkah 3
     "venv_python": "/home/hatch/workspace/motion-klip/upscaler-venv/bin/python"  // TETAP
                                                              // (tidak dipakai jalur native — G5-1
                                                              // membuktikannya dengan menyabotase path ini)
   },
   ... (semua blok lain TETAP)
 }
```

**Catatan field:**

- `upscale.source` / `upscale.output` di mode native dibaca sebagai
  **basename** file intermediate di `work/tahap5/run-native/` (bukan path di
  `work_dir`) — lihat §2.2. Di mode pinned maknanya tetap seperti 5a
  (dokumentasi jalur pipeline).
- `upscale.models` (nama `.pth`) TETAP sebagai dokumentasi; model yang
  benar-benar dimuat jalur native adalah ONNX di `fase5c-thumbnail/models/`
  (§1.2/§1.3) + `facecam.cutout_model`. Jangan "memperbaiki" field ini
  menjadi nama ONNX — itu akan merusak 5a dan membingungkan provenance.
- `facecam.trim_rows` (440) HARUS sama dengan `asset_hd_size[1]` (440);
  `validate_static` gagalkan bila beda (kontrak §1.4).
- Field baru semuanya `#[serde(default)]` di `src/thumbnail_json.rs`
  (§2.4) — spec lama tanpa field ini tetap parse (kompatibilitas mundur).

---

## Lampiran C — Indeks sumber (file:baris yang dikutip)

| Sumber | Yang dikutip |
|---|---|
| `kartu-rahasia/out/thumb_work/upscale_kartu_390.py:40-57` | RE 2× RGB + alpha LANCZOS 2× + dstack |
| `kartu-rahasia/out/thumb_work/upscale_kartu_390.py:62-72` | GFPGAN `upscale=1`, `has_aligned=False`, `paste_back=True`, `weight=0.5`, dstack alpha2 |
| `kartu-rahasia/out/thumb_work/make_cutout.py:14,28-33` | Crop (1000,460,1280,720); `new_session('u2net_human_seg')` |
| `fase5c-thumbnail/thumbnail_kartu_v4.json` | Seluruh field (asset_hd, trim440 md5, `upscale.mode: "pinned"`, format + expected_md5) |
| `fase5c-thumbnail/src/bin/thumbnail.rs:88-94` | `build_facecam` sekali → `render` → simpan PNG RGB |
| `fase5c-thumbnail/src/bin/cutout.rs:14-18,102-106` | CLI cutout; hanya menulis mask |
| `fase5c-thumbnail/src/bin/upscale.rs:14-18,88-95` | Peringatan alpha; RGB saja |
| `fase5c-thumbnail/src/bin/gfpgan.rs:26-38,62-66,108-139` | Output per tag; `--upscale` default 2; alpha diabaikan; n_faces=0 → exit 0 tanpa final |
| `fase5c-thumbnail/src/lib.rs:121-124,156-168` | Singleton Environment; `CutoutSession::new`; mask = output 0, min-max, truncasi |
| `fase5c-thumbnail/src/upscale.rs:399-430` | `UpscaleSession`, `Environment::builder` sendiri |
| `fase5c-thumbnail/src/gfpgan.rs:65-67,649,778-819,908-960` | Conf 0,97; env sendiri; deteksi; `enhance` (wajah pertama, upscale param) |
| `fase5c-thumbnail/src/composite.rs:278-287,707-712` | `build_facecam` (load + assert ukuran); `render` per format |
| `fase5c-thumbnail/src/thumbnail_json.rs:29-66,308-318` | Schema `ThumbnailSpec`/`Facecam`; `facecam_path()` |
| `fase5c-thumbnail/Cargo.toml:22-27` | `ort` vendored path, `image` png/jpeg saja |
| `fase5a-wrapper/src/wrapper.rs` (`run_thumbnail`, `thumbnail_usage`, `parse_thumbnail_args`, `validate_thumbnail_output`, struct `UpscaleSpec`/`FacecamSpec`/`FormatSpec`) | Seluruh jalur Python 5a: preflight, builder per format, validasi md5 |
| `fase5a-wrapper/src/bin/clip.rs:23` | Dispatch `"thumbnail"` → `run_thumbnail` |
| `fase5a-wrapper/Cargo.toml` | Paket `clipvid-wrapper-5a`, edition 2024, `CARGO_TARGET_DIR` bersama, LTO dilarang |
| `fase5a-wrapper/LAPORAN_FASE5A.md:§4` | Overhead 0,18–0,35 dtk; exit 0/1/2; md5-identik 5a |
| `RENCANA-FASE5-FULL-RUST.md:§4.3, §6 (baris 103, 148-155)` | GO 5c (SSIM ≥ 0,98, PSNR ≥ 35 dB, aturan, Mandor, uji buta, ≤ waktu Python); status Tahap 1–5; NO-GO hibrida |
| `fase5c-thumbnail/SPEC_TAHAP3.md:§1, §2.3 (A1), §3.2/§3.3` | Geometri v4; trim440 == hd[0:440]; schema `thumbnail.json` |
| `fase5c-thumbnail/SPEC_TAHAP4.md:§2.1` | `weight=0.5` NO-OP; tanpa `randomize_noise`; batch=1; risiko R1–R4 |
| `fase5c-thumbnail/LAPORAN_FASE5C_TAHAP1.md:§2.2, §3, §4, §4.3` | Referensi v4; fixed-noise bit-identik; cutout IoU 1,000000; ort yanked + vendor |
| `fase5c-thumbnail/LAPORAN_FASE5C_TAHAP2.md:§2-§5` | ONNX RE SHA-256; parity 98–∞ dB; Rust 92,23 dB; perangkap mode-L; H/W genap |
| `fase5c-thumbnail/LAPORAN_FASE5C_TAHAP3.md:§5, §6` | Bit-identik 0 px; audit 22/22; md5 PNG ≠ PIL; `cargo test` 61 |
| `fase5c-thumbnail/LAPORAN_FASE5C_TAHAP4.md:§4-§6` | ONNX 3 model SHA-256; Rust 71,93–73,83 dB; E2E 62–68 dB (truncasi); upscale=1 belum diukur; 71 test |

---

## §7. Yang sengaja TIDAK diputuskan di Tahap 5 (pekerjaan masa depan)

1. **Binary orkestrator di crate `fase5c-thumbnail`** (satu proses, satu
   `Environment` bersama, semua modul in-process) — optimasi kecepatan
   pasca-Tahap-5, HANYA bila pengukuran (§4.2, A5) menunjukkan load model
   berulang menjadi masalah. Bukan Tahap 5.
2. **Satu proses `thumbnail` untuk dua format** (combo facecam dibangun
   sekali) — optimasi kecil, dicatat di §1.5.
3. **Dukungan multi-wajah / tanpa wajah** (A6) + generalisasi mode native
   ke klip selain Kartu (K6, §3.2).
4. **Referensi 16:9 v4** (A11) — buat v4 16:9 atau terima v2 sebagai
   referensi 16:9.
5. **Nasib `ort` 1.16.3 yanked** (A12) + provenance ONNX komunitas vs
   export-sendiri (keputusan Boss Q4 — Tahap 1–4 memakai export-sendiri).
6. **Penghapusan jalur Python** (§3.3) — butuh 4 kondisi + perintah Boss.

---

*— Akhir SPEC_TAHAP5.md — DRAF desain Tahap 5 (Tugas A). Implementasi +
harness bekerja paralel; konflik dimediasi koordinator. Revisi spec ini
hanya lewat koordinator (nomor revisi + alasan dicatat di sini bila ada).*
