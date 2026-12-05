#!/usr/bin/env python3
"""Export RetinaFace ResNet50 (.pth resmi facexlib) -> ONNX.

Fase 5c Tahap 4 (ClipVid). Sumber bobot: .pth resmi di disk,
TIDAK ada unduhan model dari internet.

Arsitektur (dari kode asli facexlib 0.3.0):
- facexlib.detection.retinaface.RetinaFace(network_name='resnet50'):
  backbone torchvision resnet50 (pretrained=False) via IntermediateLayerGetter
  (layer2/3/4) -> FPN (256 ch) -> SSH x3 -> ClassHead/BboxHead/LandmarkHead.
- forward(input) menerima tensor yang SUDAH dikurangi mean (104,117,123)
  (pengurangan mean dilakukan di detect_faces, BUKAN di forward) dan
  mengembalikan (bbox_regressions, softmax(classifications), ldm_regressions):
  bbox [1, N, 4], conf [1, N, 2], landmark [1, N, 10]; N tergantung H/W
  input (anchor grid). Decode + NMS tetap di sisi Python (numpy), sama
  seperti detect_faces() asli.
- State dict .pth: raw dict, SEMUA key ber-prefix 'module.' -> di-strip
  (persis init_detection_model).
- Input H/W dinamis (export pakai 640x640 sebagai dummy); di pipeline nyata
  input = ukuran gambar asli (use_origin_size=True).

Penggunaan:
    ~/workspace/motion-klip/upscaler-venv/bin/python \
        scripts/export_retinaface_onnx.py [--opset 14]
"""
import argparse
import hashlib
import os
import sys
from copy import deepcopy

import torch

PTH = os.path.expanduser(
    "~/workspace/motion-klip/upscaler-venv/work/gfpgan/weights/"
    "detection_Resnet50_Final.pth")
OUT = os.path.expanduser(
    "~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/"
    "models/retinaface_resnet50.onnx")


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
    ap.add_argument("--size", type=int, default=640,
                    help="H/W input dummy untuk tracing (default 640)")
    ap.add_argument("--pth", default=PTH)
    ap.add_argument("--out", default=OUT)
    args = ap.parse_args()

    print(f"torch: {torch.__version__}")
    print(f"pth: {args.pth}")
    print(f"pth sha256: {sha256(args.pth)}")
    print(f"pth size: {os.path.getsize(args.pth)} B")

    # 1. Muat state dict (strip prefix 'module.') ke RetinaFace, strict.
    from facexlib.detection.retinaface import RetinaFace
    load_net = torch.load(args.pth, map_location="cpu", weights_only=True)
    assert isinstance(load_net, dict) and "params_ema" not in load_net
    n_prefixed = sum(1 for k in load_net if k.startswith("module."))
    for k, v in deepcopy(load_net).items():
        if k.startswith("module."):
            load_net[k[7:]] = v
            load_net.pop(k)
    print(f"state dict: {len(load_net)} tensor, "
          f"{sum(t.numel() for t in load_net.values())} param "
          f"({n_prefixed} key 'module.' di-strip)")

    model = RetinaFace(network_name="resnet50", half=False,
                       device=torch.device("cpu"))
    missing, unexpected = model.load_state_dict(load_net, strict=False)
    assert not missing and not unexpected, \
        f"load tidak strict: missing={missing} unexpected={unexpected}"
    print("load_state_dict strict: OK (0 missing, 0 unexpected)")
    model.eval()

    # 2. Export ONNX (legacy exporter, dynamo=False).
    #    Input = tensor float yang SUDAH dikurangi mean (104,117,123).
    dummy = torch.randn(1, 3, args.size, args.size)
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    torch.onnx.export(
        model, dummy, args.out,
        input_names=["input"],
        output_names=["bbox", "conf", "landmark"],
        dynamic_axes={
            "input": {0: "batch", 2: "height", 3: "width"},
            "bbox": {0: "batch", 1: "anchors"},
            "conf": {0: "batch", 1: "anchors"},
            "landmark": {0: "batch", 1: "anchors"},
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
