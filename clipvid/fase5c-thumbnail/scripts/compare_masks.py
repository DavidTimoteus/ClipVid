#!/usr/bin/env python3
"""Bandingkan dua mask (L, 0-255) ukuran sama: IoU biner + mean|diff|.

Pemakaian:
  python3 scripts/compare_masks.py <mask_a.png> <mask_b.png> [--threshold 128]
Keluar: satu baris `iou=... mean_abs_diff=... max_abs_diff=... pct_changed=...`
dan exit code 0 bila IoU >= 0.999 dan mean|diff| <= 1.0 (gerbang GO 5c),
1 bila tidak.
"""
import argparse
import sys

import numpy as np
from PIL import Image

GO_IOU = 0.999
GO_MEAN_ABS_DIFF = 1.0


def compare(a_path: str, b_path: str, threshold: int = 128):
    a = np.asarray(Image.open(a_path).convert("L")).astype(np.int32)
    b = np.asarray(Image.open(b_path).convert("L")).astype(np.int32)
    if a.shape != b.shape:
        raise SystemExit(f"shape mismatch: {a.shape} vs {b.shape}")
    diff = np.abs(a - b)
    ab = a >= threshold
    bb = b >= threshold
    inter = int(np.logical_and(ab, bb).sum())
    union = int(np.logical_or(ab, bb).sum())
    iou = inter / union if union else 1.0
    return {
        "iou": iou,
        "mean_abs_diff": float(diff.mean()),
        "max_abs_diff": int(diff.max()),
        "pct_changed": float((diff > 0).mean() * 100),
        "n_px": int(a.size),
        "inter": inter,
        "union": union,
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("a")
    ap.add_argument("b")
    ap.add_argument("--threshold", type=int, default=128)
    args = ap.parse_args()
    r = compare(args.a, args.b, args.threshold)
    print(
        f"iou={r['iou']:.6f} mean_abs_diff={r['mean_abs_diff']:.4f} "
        f"max_abs_diff={r['max_abs_diff']} pct_changed={r['pct_changed']:.2f}% "
        f"n_px={r['n_px']} inter={r['inter']} union={r['union']}"
    )
    ok = r["iou"] >= GO_IOU and r["mean_abs_diff"] <= GO_MEAN_ABS_DIFF
    print(f"gate_5c={'PASS' if ok else 'FAIL'} (IoU>=0.999 and mean|diff|<=1.0)")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
