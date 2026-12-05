#!/usr/bin/env python3
"""Verifikasi RealESRGAN_x2plus.onnx dengan onnxruntime (rembg-venv).

Jalankan dengan python rembg-venv (onnxruntime 1.32.0):
    ~/workspace/motion-klip/rembg-venv/bin/python \
        scripts/verify_realesrgan_onnx.py [--input /tmp/re_x2_input.npy] \
        [--torch-out /tmp/re_x2_torch_out.npy]

- Memuat ONNX, menjalankan SATU inferensi pada input acak 64x64 (seed 0 bila
  tidak ada file input), memeriksa output shape (1,3,128,128) untuk scale=2.
- Bila --torch-out diberikan, membandingkan output ORT vs torch (PSNR,
  max|diff|, mean|diff|) — gerbang parity Tahap 2: PSNR >= 60 dB.
"""
import argparse
import time

import numpy as np
import onnxruntime as ort

ONNX = "/home/hatch/workspace/motion-klip/super-engine-rust/" \
       "fase5c-thumbnail/models/RealESRGAN_x2plus.onnx"


def psnr(a, b):
    mse = float(np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2))
    if mse == 0:
        return float("inf")
    return 10 * np.log10(1.0 / mse)  # input di [0,1)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--onnx", default=ONNX)
    ap.add_argument("--input", default=None,
                    help="file .npy input (bila kosong: acak seed 0, 64x64)")
    ap.add_argument("--torch-out", default=None,
                    help="file .npy output torch untuk perbandingan parity")
    ap.add_argument("--out", default="/tmp/re_x2_ort_out.npy")
    args = ap.parse_args()

    print(f"onnxruntime: {ort.__version__}")
    t0 = time.time()
    sess = ort.InferenceSession(args.onnx, providers=["CPUExecutionProvider"])
    print(f"session load: {time.time() - t0:.2f}s "
          f"providers={sess.get_providers()}")
    print(f"inputs: {[(i.name, i.shape, i.type) for i in sess.get_inputs()]}")
    print(f"outputs: {[(o.name, o.shape, o.type) for o in sess.get_outputs()]}")

    if args.input:
        x = np.load(args.input).astype(np.float32)
    else:
        rng = np.random.default_rng(0)
        x = rng.random((1, 3, 64, 64), dtype=np.float32)
    print(f"input: shape={x.shape} dtype={x.dtype} "
          f"range=[{x.min():.4f},{x.max():.4f}]")

    t0 = time.time()
    y = sess.run(None, {"input": x})[0]
    dt = time.time() - t0
    print(f"run: {dt:.2f}s | output shape={y.shape} dtype={y.dtype} "
          f"range=[{y.min():.4f},{y.max():.4f}]")
    np.save(args.out, y)

    assert y.shape == (1, 3, x.shape[2] * 2, x.shape[3] * 2), \
        f"shape output salah: {y.shape}"
    print(f"shape check: OK (scale=2, {x.shape[2]}x{x.shape[3]} -> "
          f"{y.shape[2]}x{y.shape[3]})")

    if args.torch_out:
        yt = np.load(args.torch_out)
        assert yt.shape == y.shape, f"shape torch {yt.shape} != ort {y.shape}"
        d = np.abs(y - yt)
        print(f"parity vs torch: max|diff|={d.max():.6f} "
              f"mean|diff|={d.mean():.8f} PSNR={psnr(y, yt):.2f} dB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
