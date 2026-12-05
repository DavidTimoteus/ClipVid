#!/usr/bin/env python3
"""Baseline rembg u2net (ASLI, bukan reimplementasi) untuk gerbang parity 5c.

Menjalankan `U2netSession.predict` persis seperti pipeline thumbnail:
resize LANCZOS 320 -> normalisasi max-gambar -> ONNX (output 0) ->
min-max per gambar -> uint8 -> resize LANCZOS ke ukuran asli.

Pemakaian:
  rembg-venv/bin/python scripts/baseline_rembg.py [--out DIR]
Keluar: tests/data/ref_<nama>.png (mask referensi) + ringkasan waktu/RAM.
Model: rembg-venv/models/models/u2net/u2net.onnx (md5 60024c...).
"""
import argparse
import os
import resource
import time

os.environ.setdefault(
    "U2NET_HOME", os.path.expanduser("~/workspace/motion-klip/rembg-venv/models")
)
from PIL import Image  # noqa: E402
from rembg import new_session  # noqa: E402

HOME = os.path.expanduser("~")
TESTS = {
    "kartu_facecam": f"{HOME}/workspace/motion-klip/kartu-rahasia/out/thumb_work/face_crop_raw.png",
    "cilukba_facecam": f"{HOME}/workspace/motion-klip/cilukba-brankas/out/thumb_work/webcam_cand_701.5.png",
    "kartu_frame": f"{HOME}/workspace/motion-klip/kartu-rahasia/out/thumb_work/frame_390.png",
}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=None)
    args = ap.parse_args()
    here = os.path.dirname(os.path.abspath(__file__))
    out_dir = args.out or os.path.join(here, "..", "tests", "data")
    os.makedirs(out_dir, exist_ok=True)

    t0 = time.perf_counter()
    session = new_session("u2net")
    load_s = time.perf_counter() - t0
    print(f"session_load_s={load_s:.2f} providers={session.inner_session.get_providers()}")
    print(f"ort_version={__import__('onnxruntime').__version__}")

    for name, path in TESTS.items():
        img = Image.open(path)
        t0 = time.perf_counter()
        mask = session.predict(img)[0]
        dt = time.perf_counter() - t0
        out = os.path.join(out_dir, f"ref_{name}.png")
        mask.save(out)
        rss_mib = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024.0
        print(
            f"{name}: size={img.size} predict_s={dt:.2f} "
            f"mask_mode={mask.mode} mask_size={mask.size} "
            f"peak_rss_mib={rss_mib:.1f} -> {out}"
        )


if __name__ == "__main__":
    main()
