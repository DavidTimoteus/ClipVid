#!/usr/bin/env python3
"""Bandingkan restore GFPGAN default vs fixed-noise (Fase 5c Tahap 4, uji harness (c)).

BELUM DIJALANKAN oleh agen penulis spec — jalankan oleh koordinator/agen
berikutnya, karena eksekusi ini mengimpor dan menjalankan kode gfpgan/facexlib.
Lihat work/tahap4/VALIDASI_HARNESS_TAHAP4.md butir (c) untuk status + perintah.

Cara kerja (SPEC_TAHAP4.md §4.6, Opsi A — patch forward instance):
  1. Bangun GFPGANer persis seperti produksi Kartu (upscale_kartu_390.py:64-66):
     GFPGANv1.4.pth, upscale=1, arch='clean', channel_multiplier=2,
     bg_upsampler=None, device='cpu'.
  2. Input: kartu390_realesrgan2x.png (560x520 RGB, output Real-ESRGAN sebelum
     GFPGAN) -> BGR, seperti script Kartu.
  3. Default: enhance(...) 2x (randomize_noise=True, bawaan enhance).
  4. Fixed-noise: patch restorer.gfpgan.forward agar randomize_noise=False,
     lalu enhance(...) 2x.
  5. Simpan 4 PNG restored (BGR->RGB) + bandingkan dengan measure_gfpgan.py:
     default-run1 vs default-run2 (harus ~56 dB, TIDAK lolos gate 60 dB),
     fixed-run1 vs fixed-run2 (harus inf / bit-identik, md5 sama).

Jalankan dari workdir fase5c-thumbnail/:
    ~/workspace/motion-klip/upscaler-venv/bin/python \\
        scripts/run_gfpgan_fixed_noise.py --out work/tahap4/gfpgan_runs

Perkiraan waktu: init ~4 dtk + 4x enhance ~8-10 dtk = ~45 dtk (CPU).
"""

import argparse
import hashlib
import os
import subprocess
import sys

import cv2

VENV = "/home/hatch/workspace/motion-klip/upscaler-venv"
MODEL = os.path.join(VENV, "models", "GFPGANv1.4.pth")
INPUT = os.path.join(VENV, "work", "kartu390_realesrgan2x.png")


def md5(path):
    return hashlib.md5(open(path, "rb").read()).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", required=True, help="direktori output 4 PNG + hasil banding")
    ap.add_argument("--input", default=INPUT, help="PNG input (default: kartu390_realesrgan2x.png)")
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)

    import torch
    torch.set_num_threads(2)
    from gfpgan import GFPGANer

    restorer = GFPGANer(
        model_path=MODEL, upscale=1, arch="clean",
        channel_multiplier=2, bg_upsampler=None, device="cpu")
    bgr = cv2.imread(args.input)
    assert bgr is not None, "tidak bisa membaca %s" % args.input
    print("input", bgr.shape, flush=True)

    # --- default (acak), 2 run ---
    outs = {}
    for tag in ("default_run1", "default_run2"):
        _, _, restored = restorer.enhance(
            bgr, has_aligned=False, only_center_face=False,
            paste_back=True, weight=0.5)
        p = os.path.join(args.out, tag + ".png")
        cv2.imwrite(p, restored)
        outs[tag] = p
        print(tag, "->", p, "md5", md5(p), flush=True)

    # --- fixed-noise (patch forward), 2 run ---
    orig_forward = restorer.gfpgan.forward

    def fixed_forward(x, **kw):
        kw["randomize_noise"] = False
        return orig_forward(x, **kw)

    restorer.gfpgan.forward = fixed_forward
    try:
        for tag in ("fixed_run1", "fixed_run2"):
            _, _, restored = restorer.enhance(
                bgr, has_aligned=False, only_center_face=False,
                paste_back=True, weight=0.5)
            p = os.path.join(args.out, tag + ".png")
            cv2.imwrite(p, restored)
            outs[tag] = p
            print(tag, "->", p, "md5", md5(p), flush=True)
    finally:
        restorer.gfpgan.forward = orig_forward

    # --- bandingkan dengan harness ---
    here = os.path.dirname(os.path.abspath(__file__))
    harness = os.path.join(here, "measure_gfpgan.py")
    for a, b in (("default_run1", "default_run2"), ("fixed_run1", "fixed_run2")):
        print("=== %s vs %s ===" % (a, b), flush=True)
        r = subprocess.run(
            [sys.executable, harness, "--ref", outs[a], "--cand", outs[b]],
            capture_output=False)
        print("exit=%d (default diharapkan 1 / FAIL-gate; fixed diharapkan 0 / PASS)"
              % r.returncode, flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
