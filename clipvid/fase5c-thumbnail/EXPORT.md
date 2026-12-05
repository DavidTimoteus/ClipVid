# EXPORT — Real-ESRGAN x2plus → ONNX (Fase 5c Tahap 2)

**Status: ✅ SELESAI + TERVERIFIKASI.** Export dari `.pth` resmi xinntao (bukan unduhan
ONNX komunitas). Tanggal: 5 Des 2026. Tidak ada push GitHub, simpan Drive, upload
YouTube, atau kontak Boss.

## Artefak

| Item | Nilai |
|---|---|
| File ONNX | `fase5c-thumbnail/models/RealESRGAN_x2plus.onnx` |
| Ukuran | 67.075.983 B |
| SHA-256 | `7be9134a164902c49c9e5a65278da9eb4abfbf2b0c7dd1221daec2748421da00` |
| Sumber `.pth` | `upscaler-venv/models/RealESRGAN_x2plus.pth` (67.061.725 B) |
| SHA-256 `.pth` | `49fafd45f8fd7aa8d31ab2a22d14d91b536c34494a5cfe31eb5d89c2fa266abb` (cocok findings-b §1) |
| md5 `.pth` | `f2a8176bb1c58ede774b27bdfebbf2c7` (cocok LAPORAN_FASE5C_TAHAP1 §2.3) |
| Opset | **14** (percobaan pertama, langsung berhasil — 17/11 tidak dicoba) |
| IR version | 7 |
| Producer | pytorch 2.15.0 |
| Node | 1.232 |
| Initializer | 702 tensor, 16.703.171 parameter (fp32) |

## Graf

- Input: `input` FLOAT, shape simbolik `[batch, 3, height, width]` (dinamis batch/H/W)
- Output: `output` FLOAT, shape simbolik `[batch, 3, height, width]` (ukuran = 2× input)
- Op types: Conv 351, LeakyRelu 279, Concat 278, Constant 111, Mul 93, Add 93,
  Unsqueeze 8, Shape 4, Gather 4, Cast 4, Div 2, Resize 2, Reshape 2, Transpose 1
- **Tidak ada custom op / op di luar skema ONNX.**
- `pixel_unshuffle` (scale=2) ter-export sebagai Reshape+Transpose (bukan
  `SpaceToDepth`) — tetap op standar. 2 node `Resize` = 2× upsample nearest ×2.
- Catatan tracer: `arch_util.py:202` memberi TracerWarning (`assert hh % scale == 0`
  di `pixel_unshuffle` diperlakukan sebagai konstanta) — **input H dan W HARUS genap**,
  bila tidak SpaceToDepth/Reshape di dalam graf akan gagal di runtime. Bukan masalah
  untuk pipeline thumbnail (input selalu kelipatan 2 via mod-pad).

## Flag export

```
torch.onnx.export(model, dummy (1,3,64,64), out,
    input_names=["input"], output_names=["output"],
    dynamic_axes={"input": {0:"batch", 2:"height", 3:"width"},
                  "output": {0:"batch", 2:"height", 3:"width"}},
    opset_version=14, dynamo=False)
```
- Model: `RRDBNet(num_in_ch=3, num_out_ch=3, num_feat=64, num_block=23,
  num_grow_ch=32, scale=2)` dari `basicsr` 1.4.2 (kode asli dibaca:
  `upscaler-venv/lib/python3.12/site-packages/basicsr/archs/rrdbnet_arch.py`).
- Bobot: `params_ema` (satu-satunya top-level key); `load_state_dict` strict:
  **0 missing, 0 unexpected** (702 tensor).
- `dynamo=False` = legacy TorchScript exporter (peringatan deprecation PyTorch ≥2.9
  muncul tapi export berhasil penuh).

## Lingkungan

- Export: `upscaler-venv` — torch **2.15.0+cpu**, basicsr 1.4.2, realesrgan 0.3.0.
- Paket `onnx` **1.23.2** di-install ke upscaler-venv untuk tugas ini
  (`pip install onnx`; ikut ter-install `ml_dtypes 0.7.0`). torch/basicsr/realesrgan
  **tidak** diubah/di-install ulang.
- Verifikasi ORT: `rembg-venv` — onnxruntime **1.32.0**, onnx 1.23.2.

## Verifikasi (semua run asli, 5 Des 2026)

1. **`onnx.checker.check_model`: OK** (di skrip export, onnx 1.23.2).
2. **Inferensi onnxruntime 1.32.0, CPU** — `scripts/verify_realesrgan_onnx.py`,
   input acak seed 0, 64×64, fp32 [0,1):
   - Session load 0,61 dtk; run **0,35 dtk** (torch forward yang sama: 1,01 dtk).
   - Output shape **(1, 3, 128, 128)** ✅ — scale=2 persis.
   - Output range [0,3881, 0,6564], sama dengan torch.
3. **Parity ONNX vs torch (input yang sama, seed 0):**
   - max|diff| = **0,000001** · mean|diff| = **0,00000010** · **PSNR = 138,03 dB**
   - Gerbang parity Tahap 2 (PSNR ≥ 60 dB) **lolos dengan margin ~78 dB**.
   - Catatan: torch forward memakai `torch.set_num_threads(4)`; ORT default thread.

## Reproduksi

```bash
# Export ulang (opset 14)
~/workspace/motion-klip/upscaler-venv/bin/python \
    scripts/export_realesrgan_onnx.py --opset 14
# Verifikasi + parity (butuh file input/torch dari /tmp bila ingin parity)
~/workspace/motion-klip/rembg-venv/bin/python \
    scripts/verify_realesrgan_onnx.py --input /tmp/re_x2_input.npy \
    --torch-out /tmp/re_x2_torch_out.npy
```

## Skrip

- `scripts/export_realesrgan_onnx.py` — export (bisa diulang, argumen `--opset`,
  `--size`, `--pth`, `--out`).
- `scripts/verify_realesrgan_onnx.py` — verifikasi ORT + shape check + parity opsional
  vs output torch (`--torch-out`).
- Scratch (bukan deliverable): `/tmp/re_x2_torch_forward.py`,
  `/tmp/re_x2_input.npy`, `/tmp/re_x2_torch_out.npy`, `/tmp/re_x2_ort_out.npy`.

## Batasan / langkah berikut

- Parity diukur pada **satu** input acak 64×64 — cukup untuk membuktikan export
  benar, belum gerbang parity penuh modul (ii): gerbang itu memakai tile nyata
  200×200 + pre/post `RealESRGANer` (tiling hard-cut, `pre_pad=0`, alpha LANCZOS)
  vs baseline Python, sesuai findings-b §4.
- Input H/W harus genap (lihat catatan tracer di atas).
- GFPGAN + RetinaFace + ParseNet masih `.pth` — export-nya pekerjaan terpisah.
