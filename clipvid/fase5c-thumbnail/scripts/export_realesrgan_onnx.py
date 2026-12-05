#!/usr/bin/env python3
"""Export Real-ESRGAN x2plus (.pth resmi xinntao) -> ONNX.

Fase 5c Tahap 2 (ClipVid). Sumber bobot: .pth resmi di disk (params_ema saja),
TIDAK ada unduhan model dari internet.

Penggunaan:
    ~/workspace/motion-klip/upscaler-venv/bin/python \
        scripts/export_realesrgan_onnx.py [--opset 14] [--size 64]

Verifikasi setelah export (lihat EXPORT.md):
    1. onnx.checker.check_model (bisa di venv ini, onnx 1.23.2)
    2. Inferensi onnxruntime di rembg-venv (ort 1.32.0), input 64x64 acak
       -> output harus (1, 3, 128, 128) untuk scale=2.
"""
import argparse
import hashlib
import json
import os
import sys

import torch
from basicsr.archs.rrdbnet_arch import RRDBNet

PTH = os.path.expanduser(
    "~/workspace/motion-klip/upscaler-venv/models/RealESRGAN_x2plus.pth")
OUT = os.path.expanduser(
    "~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/"
    "models/RealESRGAN_x2plus.onnx")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--opset", type=int, default=14,
                    help="ONNX opset version (default 14)")
    ap.add_argument("--size", type=int, default=64,
                    help="H/W input dummy untuk tracing (default 64)")
    ap.add_argument("--pth", default=PTH)
    ap.add_argument("--out", default=OUT)
    args = ap.parse_args()

    print(f"torch: {torch.__version__}")
    print(f"pth: {args.pth}")
    print(f"pth sha256: {sha256(args.pth)}")
    print(f"pth size: {os.path.getsize(args.pth)} B")

    # 1. Muat state dict (params_ema) ke RRDBNet scale=2, strict.
    ckpt = torch.load(args.pth, map_location="cpu", weights_only=True)
    assert set(ckpt.keys()) == {"params_ema"}, \
        f"top-level keys tak terduga: {list(ckpt.keys())}"
    sd = ckpt["params_ema"]
    print(f"state dict: {len(sd)} tensor, "
          f"{sum(t.numel() for t in sd.values())} param")

    model = RRDBNet(num_in_ch=3, num_out_ch=3, num_feat=64,
                    num_block=23, num_grow_ch=32, scale=2)
    missing, unexpected = model.load_state_dict(sd, strict=False)
    assert not missing and not unexpected, \
        f"load tidak strict: missing={missing} unexpected={unexpected}"
    print("load_state_dict strict: OK (0 missing, 0 unexpected)")
    model.eval()

    # 2. Export ONNX (legacy exporter, dynamo=False).
    dummy = torch.randn(1, 3, args.size, args.size)
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    torch.onnx.export(
        model, dummy, args.out,
        input_names=["input"], output_names=["output"],
        dynamic_axes={
            "input": {0: "batch", 2: "height", 3: "width"},
            "output": {0: "batch", 2: "height", 3: "width"},
        },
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
