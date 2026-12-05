#!/usr/bin/env python3
"""Verifikasi 3 ONNX Tahap 4: inferensi ORT dummy + parity torch-vs-ORT.

Fase 5c Tahap 4 (ClipVid). Menjalankan tiap model sekali via torch dan sekali
via onnxruntime pada input acak yang SAMA (seed 0), lalu membandingkan
output (max|diff|, mean|diff|, PSNR float). RetinaFace memakai input
mean-subtracted (104,117,123) seperti detect_faces; GFPGAN memakai
randomize_noise=False (fixed-noise) di sisi torch.

Penggunaan:
    ~/workspace/motion-klip/upscaler-venv/bin/python \
        scripts/verify_tahap4_onnx.py [--out work/tahap4/verify_onnx.json]
"""
import argparse
import hashlib
import json
import os
import sys
import time

import numpy as np
import torch

BASE = os.path.expanduser(
    "~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail")
MODELS = os.path.join(BASE, "models")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def psnr(a, b):
    mse = float(np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2))
    return float("inf") if mse == 0 else float(20 * np.log10(1.0 / np.sqrt(mse)))


def compare(name, t_out, o_out):
    """t_out/o_out: list array float yang sudah disamakan skalanya."""
    assert len(t_out) == len(o_out)
    rows = []
    for i, (t, o) in enumerate(zip(t_out, o_out)):
        assert t.shape == o.shape, f"{name}[{i}] shape beda: {t.shape} vs {o.shape}"
        d = np.abs(t.astype(np.float64) - o.astype(np.float64))
        rows.append({
            "output": i, "shape": list(t.shape),
            "max_abs_diff": float(d.max()), "mean_abs_diff": float(d.mean()),
            "psnr_float": psnr(t, o),
        })
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", default=os.path.join(BASE, "work", "tahap4",
                                                  "verify_onnx.json"))
    args = ap.parse_args()

    import onnxruntime as ort
    print(f"onnxruntime: {ort.__version__} | torch: {torch.__version__}")
    torch.set_num_threads(2)
    results = {}

    # ---------- GFPGAN ----------
    from gfpgan.archs.gfpganv1_clean_arch import GFPGANv1Clean
    pth = os.path.expanduser(
        "~/workspace/motion-klip/upscaler-venv/models/GFPGANv1.4.pth")
    ck = torch.load(pth, map_location="cpu", weights_only=True)["params_ema"]
    m = GFPGANv1Clean(out_size=512, num_style_feat=512, channel_multiplier=2,
                      decoder_load_path=None, fix_decoder=False, num_mlp=8,
                      input_is_latent=True, different_w=True, narrow=1,
                      sft_half=True)
    m.load_state_dict(ck, strict=True)
    m.eval()
    torch.manual_seed(0)
    x = torch.randn(1, 3, 512, 512)
    with torch.no_grad():
        t0 = time.time()
        t_g = m(x, return_rgb=False, randomize_noise=False)[0].numpy()
        t_torch = time.time() - t0
    sess = ort.InferenceSession(
        os.path.join(MODELS, "GFPGANv1.4.onnx"),
        providers=["CPUExecutionProvider"],
        sess_options=ort.SessionOptions())
    t0 = time.time()
    o_g = sess.run(None, {"input": x.numpy()})[0]
    t_ort = time.time() - t0
    results["gfpgan"] = {
        "onnx": "GFPGANv1.4.onnx",
        "onnx_sha256": sha256(os.path.join(MODELS, "GFPGANv1.4.onnx")),
        "torch_s": round(t_torch, 3), "ort_s": round(t_ort, 3),
        "compare": compare("gfpgan", [t_g], [o_g]),
    }
    print("gfpgan:", json.dumps(results["gfpgan"]["compare"]))

    # ---------- RetinaFace ----------
    from facexlib.detection.retinaface import RetinaFace
    from copy import deepcopy
    pth = os.path.expanduser(
        "~/workspace/motion-klip/upscaler-venv/work/gfpgan/weights/"
        "detection_Resnet50_Final.pth")
    sd = torch.load(pth, map_location="cpu", weights_only=True)
    for k, v in deepcopy(sd).items():
        if k.startswith("module."):
            sd[k[7:]] = v
            sd.pop(k)
    rf = RetinaFace(network_name="resnet50", half=False,
                    device=torch.device("cpu"))
    rf.load_state_dict(sd, strict=True)
    rf.eval()
    torch.manual_seed(0)
    xr = torch.randn(1, 3, 640, 640)  # sudah mean-subtracted (input forward)
    with torch.no_grad():
        t0 = time.time()
        t_r = [o.numpy() for o in rf(xr)]
        t_torch = time.time() - t0
    sess = ort.InferenceSession(
        os.path.join(MODELS, "retinaface_resnet50.onnx"),
        providers=["CPUExecutionProvider"])
    t0 = time.time()
    o_r = sess.run(None, {"input": xr.numpy()})
    t_ort = time.time() - t0
    results["retinaface"] = {
        "onnx": "retinaface_resnet50.onnx",
        "onnx_sha256": sha256(os.path.join(MODELS, "retinaface_resnet50.onnx")),
        "torch_s": round(t_torch, 3), "ort_s": round(t_ort, 3),
        "compare": compare("retinaface", t_r, o_r),
    }
    print("retinaface:", json.dumps(results["retinaface"]["compare"]))

    # ---------- ParseNet ----------
    from facexlib.parsing.parsenet import ParseNet
    pth = os.path.expanduser(
        "~/workspace/motion-klip/upscaler-venv/work/gfpgan/weights/"
        "parsing_parsenet.pth")
    pn = ParseNet(in_size=512, out_size=512, parsing_ch=19)
    pn.load_state_dict(torch.load(pth, map_location="cpu", weights_only=True),
                       strict=True)
    pn.eval()
    torch.manual_seed(0)
    xp = torch.randn(1, 3, 512, 512)
    with torch.no_grad():
        t0 = time.time()
        t_p = [o.numpy() for o in pn(xp)]
        t_torch = time.time() - t0
    sess = ort.InferenceSession(
        os.path.join(MODELS, "parsenet.onnx"),
        providers=["CPUExecutionProvider"])
    t0 = time.time()
    o_p = sess.run(None, {"input": xp.numpy()})
    t_ort = time.time() - t0
    results["parsenet"] = {
        "onnx": "parsenet.onnx",
        "onnx_sha256": sha256(os.path.join(MODELS, "parsenet.onnx")),
        "torch_s": round(t_torch, 3), "ort_s": round(t_ort, 3),
        "compare": compare("parsenet", t_p, o_p),
    }
    print("parsenet:", json.dumps(results["parsenet"]["compare"]))

    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    with open(args.out, "w") as f:
        json.dump(results, f, indent=2)
    print(f"ditulis: {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
