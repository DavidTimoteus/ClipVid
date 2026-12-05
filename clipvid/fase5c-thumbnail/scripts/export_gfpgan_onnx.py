#!/usr/bin/env python3
"""Export GFPGANv1.4 (.pth resmi TencentARC) -> ONNX.

Fase 5c Tahap 4 (ClipVid). Sumber bobot: .pth resmi di disk (params_ema),
TIDAK ada unduhan model dari internet.

Arsitektur (dari kode asli gfpgan 1.3.8):
- GFPGANv1Clean(out_size=512, num_style_feat=512, channel_multiplier=2,
  decoder_load_path=None, fix_decoder=False, num_mlp=8,
  input_is_latent=True, different_w=True, narrow=1, sft_half=True)
- forward(x, return_rgb=False, randomize_noise=False) -> (image, out_rgbs);
  wrapper di sini hanya mengembalikan image (1, 3, 512, 512).
- randomize_noise=False memakai 15 buffer noise tersimpan (noise0..noise14)
  -> deterministik / fixed-noise (baseline Tahap 1: bit-identik).
- `weight` yang dilempar enhance() TIDAK dipakai forward (NO-OP di 1.3.8).

Penggunaan:
    ~/workspace/motion-klip/upscaler-venv/bin/python \
        scripts/export_gfpgan_onnx.py [--opset 14]

Verifikasi setelah export (lihat scripts/verify_gfpgan_onnx.py):
    1. onnx.checker.check_model
    2. Inferensi onnxruntime 1.32.0 (venv ini), input 512x512 acak
       -> output harus (1, 3, 512, 512).
    3. Parity torch-vs-ORT pada tensor input yang sama.
"""
import argparse
import hashlib
import os
import sys

import torch
import torch.nn as nn

PTH = os.path.expanduser(
    "~/workspace/motion-klip/upscaler-venv/models/GFPGANv1.4.pth")
OUT = os.path.expanduser(
    "~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/"
    "models/GFPGANv1.4.onnx")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


class GFPGANExportWrapper(nn.Module):
    """Wrapper export: input tensor [-1,1] (1,3,512,512) -> image [-1,1].

    Fixed-noise: randomize_noise=False (buffer noise tersimpan dipakai).
    return_rgb=False agar hanya image yang di-export.
    """

    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, x):
        image, _ = self.model(x, return_rgb=False, randomize_noise=False)
        return image


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--opset", type=int, default=14,
                    help="ONNX opset version (default 14)")
    ap.add_argument("--pth", default=PTH)
    ap.add_argument("--out", default=OUT)
    args = ap.parse_args()

    print(f"torch: {torch.__version__}")
    print(f"pth: {args.pth}")
    print(f"pth sha256: {sha256(args.pth)}")
    print(f"pth size: {os.path.getsize(args.pth)} B")

    # 1. Muat state dict (params_ema) ke GFPGANv1Clean, strict.
    from gfpgan.archs.gfpganv1_clean_arch import GFPGANv1Clean
    ckpt = torch.load(args.pth, map_location="cpu", weights_only=True)
    assert set(ckpt.keys()) == {"params_ema"}, \
        f"top-level keys tak terduga: {list(ckpt.keys())}"
    sd = ckpt["params_ema"]
    print(f"state dict: {len(sd)} tensor, "
          f"{sum(t.numel() for t in sd.values())} param")

    model = GFPGANv1Clean(
        out_size=512, num_style_feat=512, channel_multiplier=2,
        decoder_load_path=None, fix_decoder=False, num_mlp=8,
        input_is_latent=True, different_w=True, narrow=1, sft_half=True)
    missing, unexpected = model.load_state_dict(sd, strict=False)
    assert not missing and not unexpected, \
        f"load tidak strict: missing={missing} unexpected={unexpected}"
    print("load_state_dict strict: OK (0 missing, 0 unexpected)")
    n_noise = [n for n, _ in model.named_buffers() if n.startswith("stylegan_decoder.noises.")]
    print(f"noise buffers tersimpan (fixed-noise): {len(n_noise)} "
          f"({n_noise[0].split('.')[-1]}..{n_noise[-1].split('.')[-1]})")
    model.eval()

    wrapper = GFPGANExportWrapper(model)
    wrapper.eval()

    # 2. Export ONNX (legacy exporter, dynamo=False).
    #    CATATAN (iterasi 1 GAGAL): dynamic batch TIDAK bisa — ModulatedConv2d
    #    (stylegan2_clean_arch.py) me-reshape bobot ke (b*out_ch, ...) dan
    #    memanggil F.conv2d(groups=b) dengan b dinamis; tracer menolak dengan
    #    "ONNX export of convolution for kernel of unknown shape".
    #    Batch DIKUNCI = 1 (produksi selalu 1 wajah per inferensi); input
    #    1x3x512x512 tetap. Ini batasan export yang didokumentasikan, bukan
    #    perubahan model.
    dummy = torch.randn(1, 3, 512, 512)
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    torch.onnx.export(
        wrapper, dummy, args.out,
        input_names=["input"], output_names=["output"],
        opset_version=args.opset,
        dynamo=False,
    )
    print(f"exported: {args.out} ({os.path.getsize(args.out)} B)")
    print(f"onnx sha256: {sha256(args.out)}")

    # 3. Checker (paket onnx di venv ini).
    import onnx
    m = onnx.load(args.out)
    onnx.checker.check_model(m)
    print(f"checker: OK | ir_version={m.ir_version} "
          f"opset={[(o.domain or 'ai.onnx', o.version) for o in m.opset_import]} "
          f"producer={m.producer_name} {m.producer_version} "
          f"nodes={len(m.graph.node)}")
    print("input:  " + ", ".join(
        f"{i.name} {onnx.helper.printable_type(i.type)}"
        for i in m.graph.input))
    print("output: " + ", ".join(
        f"{o.name} {onnx.helper.printable_type(o.type)}"
        for o in m.graph.output))
    return 0


if __name__ == "__main__":
    sys.exit(main())
