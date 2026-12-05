#!/usr/bin/env python3
"""Export ParseNet (.pth resmi facexlib) -> ONNX.

Fase 5c Tahap 4 (ClipVid). Sumber bobot: .pth resmi di disk,
TIDAK ada unduhan model dari internet.

Arsitektur (dari kode asli facexlib 0.3.0):
- facexlib.parsing.parsenet.ParseNet(in_size=512, out_size=512,
  parsing_ch=19) — encoder ResBlock down (512->32), body 10x ResBlock,
  decoder ResBlock up (32->512); forward(x) -> (out_mask, out_img):
  mask [1, 19, 512, 512] (logit 19 kelas parsing), img [1, 3, 512, 512].
- State dict .pth: raw dict (tanpa prefix), load strict.
- Dipakai GFPGANer/FaceRestoreHelper.paste_faces_to_input_image untuk mask:
  argmax kelas -> colormap -> GaussianBlur 2x (101,101,11) -> potong tepi
  10px -> /255 -> warp balik. Mask dipakai HANYA dari argmax; out_img
  tidak dipakai paste-back (tetap di-export agar graf utuh).

Penggunaan:
    ~/workspace/motion-klip/upscaler-venv/bin/python \
        scripts/export_parsenet_onnx.py [--opset 14]
"""
import argparse
import hashlib
import os
import sys

import torch

PTH = os.path.expanduser(
    "~/workspace/motion-klip/upscaler-venv/work/gfpgan/weights/"
    "parsing_parsenet.pth")
OUT = os.path.expanduser(
    "~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/"
    "models/parsenet.onnx")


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
    ap.add_argument("--pth", default=PTH)
    ap.add_argument("--out", default=OUT)
    args = ap.parse_args()

    print(f"torch: {torch.__version__}")
    print(f"pth: {args.pth}")
    print(f"pth sha256: {sha256(args.pth)}")
    print(f"pth size: {os.path.getsize(args.pth)} B")

    # 1. Muat state dict ke ParseNet, strict.
    from facexlib.parsing.parsenet import ParseNet
    load_net = torch.load(args.pth, map_location="cpu", weights_only=True)
    assert isinstance(load_net, dict) and "params_ema" not in load_net
    print(f"state dict: {len(load_net)} tensor, "
          f"{sum(t.numel() for t in load_net.values())} param")

    model = ParseNet(in_size=512, out_size=512, parsing_ch=19)
    missing, unexpected = model.load_state_dict(load_net, strict=False)
    assert not missing and not unexpected, \
        f"load tidak strict: missing={missing} unexpected={unexpected}"
    print("load_state_dict strict: OK (0 missing, 0 unexpected)")
    model.eval()

    # 2. Export ONNX (legacy exporter, dynamo=False).
    dummy = torch.randn(1, 3, 512, 512)
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    torch.onnx.export(
        model, dummy, args.out,
        input_names=["input"],
        output_names=["mask", "img"],
        dynamic_axes={
            "input": {0: "batch"},
            "mask": {0: "batch"},
            "img": {0: "batch"},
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
