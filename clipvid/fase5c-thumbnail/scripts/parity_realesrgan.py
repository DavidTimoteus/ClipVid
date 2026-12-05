#!/usr/bin/env python3
"""Parity ONNX-vs-torch Real-ESRGAN x2plus (Fase 5c Tahap 2, Tugas B).

Menjalankan DUA jalur pada gambar uji yang SAMA dan melaporkan angka parity.

Jalur torch (upscaler-venv, torch 2.15.0+cpu, realesrgan 0.3.0):
    RealESRGANer.enhance persis seperti skrip kerja:
    tile=200, tile_pad=10, pre_pad=0, outscale=2 (=scale), half=False.
    torch.set_num_threads(2) seperti skrip kerja.
    Dijalankan lewat metode objek yang sama dengan enhance() (pre_process ->
    tile_process -> post_process -> clamp -> BGR -> round u8), hanya saja
    float pra-rounding ikut disimpan untuk diagnosis.

Jalur ONNX (rembg-venv, onnxruntime 1.32.0):
    Replikasi persis realesrgan/utils.py RealESRGANer.enhance + tile_process:
    - input BGR uint8 -> float32 /255 -> BGR->RGB
    - pre_pad=0; mod pad reflect agar H,W kelipatan 2 (mod_scale=2)
    - grid ceil(W/200) x ceil(H/200); tiap tile dipotong dengan pad 10 yang
      DIJEPIT ke tepi; inferensi ORT; hasil dipotong kembali ke area tanpa-pad
      dan DITEMPEL LANGSUNG (hard-cut, TANPA seam-blend)
    - buang mod_pad*scale; clamp(0,1); RGB->BGR; *255 round -> uint8
    ORT intra_op_num_threads=2 (menyamai thread torch di gerbang).

Mode:
    prep   --png P --out NPY [--crop 200]   (butuh cv2; jalankan di upscaler-venv)
    torch  --input NPY --tag TAG --workdir D
    onnx   --input NPY --tag TAG --workdir D
    compare --workdir D --tag TAG [--tag2 TAG2]

Tiap run jalur menyimpan: <tag>.<path>.png (u8 BGR), <tag>.<path>.float.npy
(float32 [0,1] BGR HWC pra-rounding), <tag>.<path>.meta.json (waktu wall
enhance + total, peak RSS via resource.getrusage ru_maxrss).

Gerbang: PSNR (u8, MAX=255) >= 60 dB per gambar.

Penggunaan (dari fase5c-thumbnail/):
    U=~/workspace/motion-klip/upscaler-venv/bin/python
    R=~/workspace/motion-klip/rembg-venv/bin/python
    $U scripts/parity_realesrgan.py prep --png tests/data/ref_kartu_facecam.png \
        --crop 200 --out work/parity_realesrgan/crop200.input.npy
    $U scripts/parity_realesrgan.py torch --input work/parity_realesrgan/crop200.input.npy \
        --tag crop200 --workdir work/parity_realesrgan
    $R scripts/parity_realesrgan.py onnx --input work/parity_realesrgan/crop200.input.npy \
        --tag crop200 --workdir work/parity_realesrgan
    $R scripts/parity_realesrgan.py compare --workdir work/parity_realesrgan --tag crop200
"""
import argparse
import json
import math
import os
import resource
import sys
import time

import numpy as np

SCALE = 2
TILE = 200
TILE_PAD = 10
PRE_PAD = 0
THREADS = 2

PTH = os.path.expanduser(
    "~/workspace/motion-klip/upscaler-venv/models/RealESRGAN_x2plus.pth")
ONNX = os.path.expanduser(
    "~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/"
    "models/RealESRGAN_x2plus.onnx")


def peak_rss_mib():
    # ru_maxrss di Linux = KiB, puncak proses ini (termasuk load model).
    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024.0


def psnr_u8(a, b):
    mse = float(np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2))
    if mse == 0:
        return float("inf")
    return 10 * np.log10(255.0 ** 2 / mse)


def psnr_f01(a, b):
    mse = float(np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2))
    if mse == 0:
        return float("inf")
    return 10 * np.log10(1.0 / mse)


def save_outputs(workdir, tag, path, out_u8, out_f01, meta):
    os.makedirs(workdir, exist_ok=True)
    png_path = os.path.join(workdir, f"{tag}.{path}.png")
    npy_path = os.path.join(workdir, f"{tag}.{path}.float.npy")
    meta_path = os.path.join(workdir, f"{tag}.{path}.meta.json")
    # PNG: tulis via PIL agar bisa jalan di kedua venv (rembg-venv tanpa cv2).
    # Input abu-abu -> PNG 'L' 2D; input BGR -> konversi ke RGB dulu.
    from PIL import Image
    if out_u8.ndim == 2:
        Image.fromarray(out_u8).save(png_path)
    else:
        Image.fromarray(out_u8[:, :, ::-1]).save(png_path)
    np.save(npy_path, out_f01.astype(np.float32))
    meta["png"] = png_path
    meta["float_npy"] = npy_path
    with open(meta_path, "w") as f:
        json.dump(meta, f, indent=2)
    print(f"saved: {png_path}\n       {npy_path}\n       {meta_path}")
    return png_path, npy_path, meta_path


def to_rgb_float(img_u8):
    """Cabang enhance() untuk input abu-abu (2D) vs BGR (3 kanal).

    Abu-abu: cv2.COLOR_GRAY2RGB (3 kanal identik), img_mode='L'.
    BGR: cv2.COLOR_BGR2RGB (balik kanal), img_mode='RGB'.
    Implementasi numpy murni (tanpa cv2) agar jalur ONNX (rembg-venv tanpa
    cv2) memakai kode konversi yang IDENTIK dengan jalur torch.
    Mengembalikan (rgb float [0,1], img_mode).
    """
    img = img_u8.astype(np.float32)
    assert np.max(img) <= 256, "input diduga 16-bit, di luar cakupan harness"
    img = img / 255.0
    if img.ndim == 2:
        return np.stack([img, img, img], axis=2), "L"
    return img[:, :, ::-1].copy(), "RGB"


def from_bgr_float(out_f01_bgr, img_mode):
    """Kebalikan to_rgb_float untuk output: BGR float [0,1] -> abu-abu 2D
    (cabang 'L': cv2.COLOR_BGR2GRAY, Y=0.299R+0.587G+0.114B) atau tetap BGR."""
    if img_mode == "L":
        return (0.114 * out_f01_bgr[:, :, 0] + 0.587 * out_f01_bgr[:, :, 1]
                + 0.299 * out_f01_bgr[:, :, 2])
    return out_f01_bgr


# ---------------------------------------------------------------- prep
def cmd_prep(args):
    import cv2
    im = cv2.imread(args.png, cv2.IMREAD_UNCHANGED)
    assert im is not None, f"tidak bisa baca {args.png}"
    assert im.ndim in (2, 3), f"bentuk tak terduga: {im.shape}"
    if im.ndim == 3:
        assert im.shape[2] == 3, f"bentuk tak terduga: {im.shape}"
    if args.crop:
        h, w = im.shape[:2]
        c = args.crop
        assert c <= h and c <= w, f"crop {c} > gambar {h}x{w}"
        y0, x0 = (h - c) // 2, (w - c) // 2
        im = im[y0:y0 + c, x0:x0 + c]
        print(f"crop tengah {c}x{c} dari {h}x{w} -> y0={y0} x0={x0}")
    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)
    np.save(args.out, im)
    print(f"prep: {args.png} -> {args.out} shape={im.shape} dtype={im.dtype} "
          f"range=[{im.min()},{im.max()}]")


# ---------------------------------------------------------------- torch
def cmd_torch(args):
    import torch
    from basicsr.archs.rrdbnet_arch import RRDBNet
    from realesrgan import RealESRGANer

    torch.set_num_threads(THREADS)
    bgr = np.load(args.input)
    assert bgr.dtype == np.uint8 and bgr.ndim in (2, 3)
    print(f"torch {torch.__version__} threads={THREADS} "
          f"input={bgr.shape} range=[{bgr.min()},{bgr.max()}]")

    t0 = time.time()
    ckpt = torch.load(PTH, map_location="cpu", weights_only=True)
    model = RRDBNet(num_in_ch=3, num_out_ch=3, num_feat=64,
                    num_block=23, num_grow_ch=32, scale=SCALE)
    model.load_state_dict(ckpt["params_ema"], strict=True)
    upsampler = RealESRGANer(scale=SCALE, model_path=PTH, model=model,
                             tile=TILE, tile_pad=TILE_PAD, pre_pad=PRE_PAD,
                             half=False, device=torch.device("cpu"))
    t_load = time.time() - t0
    print(f"model load: {t_load:.2f}s peak_rss={peak_rss_mib():.1f} MiB")

    # --- enhance() langkah demi langkah (realesrgan/utils.py), tapi float
    #     pra-rounding ikut disimpan. Input abu-abu -> cabang 'L'
    #     (GRAY2RGB, lalu output BGR2GRAY); input BGR -> cabang 'RGB'.
    import cv2
    t1 = time.time()
    img, img_mode = to_rgb_float(bgr)
    upsampler.pre_process(img)
    if upsampler.tile_size > 0:
        upsampler.tile_process()
    else:
        upsampler.process()
    output_img = upsampler.post_process()
    output_img = output_img.data.squeeze().float().cpu().clamp_(0, 1).numpy()
    out_f01_bgr = np.transpose(output_img[[2, 1, 0], :, :], (1, 2, 0))
    out_f01 = from_bgr_float(out_f01_bgr, img_mode)
    out_u8 = (out_f01 * 255.0).round().astype(np.uint8)
    dt_enhance = time.time() - t1
    print(f"enhance: {dt_enhance:.2f}s output={out_u8.shape} "
          f"peak_rss={peak_rss_mib():.1f} MiB")

    meta = {"path": "torch", "threads": THREADS, "tile": TILE,
            "tile_pad": TILE_PAD, "pre_pad": PRE_PAD, "scale": SCALE,
            "outscale": SCALE, "input_shape": list(bgr.shape),
            "output_shape": list(out_u8.shape),
            "load_s": round(t_load, 2), "enhance_s": round(dt_enhance, 2),
            "total_s": round(time.time() - t0, 2),
            "peak_rss_mib": round(peak_rss_mib(), 1),
            "rss_method": "resource.getrusage(RUSAGE_SELF).ru_maxrss "
                          "(puncak proses ini, termasuk load model)"}
    save_outputs(args.workdir, args.tag, "torch", out_u8, out_f01, meta)
    return 0


# ---------------------------------------------------------------- onnx
def onnx_enhance(bgr, sess):
    """Replikasi persis RealESRGANer.enhance + tile_process (utils.py).

    bgr: uint8 HxW (abu-abu, cabang 'L') atau HxWx3 (BGR, cabang 'RGB').
    Mengembalikan (u8, float [0,1]) dengan bentuk yang sama seperti enhance().
    """
    img, img_mode = to_rgb_float(bgr)
    # pre_process: HWC->CHW, pre_pad=0, mod pad reflect kelipatan mod_scale=2
    x = np.transpose(img, (2, 0, 1))[None, :, :, :].astype(np.float32)
    mod_scale = SCALE
    _, _, h, w = x.shape
    mod_pad_h = (mod_scale - h % mod_scale) % mod_scale
    mod_pad_w = (mod_scale - w % mod_scale) % mod_scale
    if mod_pad_h or mod_pad_w:
        x = np.pad(x, ((0, 0), (0, 0), (0, mod_pad_h), (0, mod_pad_w)),
                   mode="reflect")
    _, _, H, W = x.shape
    # tile_process: grid ceil, pad 10 dijepit tepi, tempel hard-cut
    out = np.zeros((1, 3, H * SCALE, W * SCALE), dtype=np.float32)
    tiles_x = math.ceil(W / TILE)
    tiles_y = math.ceil(H / TILE)
    n_tiles = tiles_x * tiles_y
    for y in range(tiles_y):
        for xx in range(tiles_x):
            ofs_x, ofs_y = xx * TILE, y * TILE
            in_sx, in_ex = ofs_x, min(ofs_x + TILE, W)
            in_sy, in_ey = ofs_y, min(ofs_y + TILE, H)
            in_sx_p = max(in_sx - TILE_PAD, 0)
            in_ex_p = min(in_ex + TILE_PAD, W)
            in_sy_p = max(in_sy - TILE_PAD, 0)
            in_ey_p = min(in_ey + TILE_PAD, H)
            tile_in = x[:, :, in_sy_p:in_ey_p, in_sx_p:in_ex_p]
            out_tile = sess.run(None, {"input": tile_in})[0]
            out_sx, out_ex = in_sx * SCALE, in_ex * SCALE
            out_sy, out_ey = in_sy * SCALE, in_ey * SCALE
            tw, th = in_ex - in_sx, in_ey - in_sy
            ots_x = (in_sx - in_sx_p) * SCALE
            ote_x = ots_x + tw * SCALE
            ots_y = (in_sy - in_sy_p) * SCALE
            ote_y = ots_y + th * SCALE
            out[:, :, out_sy:out_ey, out_sx:out_ex] = \
                out_tile[:, :, ots_y:ote_y, ots_x:ote_x]
            print(f"\tTile {y * tiles_x + xx + 1}/{n_tiles}")
    # post_process: buang mod_pad*scale (pre_pad=0 -> tidak ada)
    if mod_pad_h or mod_pad_w:
        out = out[:, :, 0:out.shape[2] - mod_pad_h * SCALE,
                  0:out.shape[3] - mod_pad_w * SCALE]
    out_f01_bgr = np.transpose(np.clip(out[0], 0, 1)[[2, 1, 0], :, :],
                               (1, 2, 0))
    out_f01 = from_bgr_float(out_f01_bgr, img_mode)
    out_u8 = (out_f01 * 255.0).round().astype(np.uint8)
    return out_u8, out_f01.astype(np.float32)


def cmd_onnx(args):
    import onnxruntime as ort

    bgr = np.load(args.input)
    assert bgr.dtype == np.uint8 and bgr.ndim in (2, 3)
    print(f"onnxruntime {ort.__version__} threads={THREADS} "
          f"input={bgr.shape} range=[{bgr.min()},{bgr.max()}]")

    t0 = time.time()
    so = ort.SessionOptions()
    so.intra_op_num_threads = THREADS
    so.inter_op_num_threads = 1
    sess = ort.InferenceSession(ONNX, so, providers=["CPUExecutionProvider"])
    t_load = time.time() - t0
    print(f"session load: {t_load:.2f}s providers={sess.get_providers()} "
          f"peak_rss={peak_rss_mib():.1f} MiB")
    print(f"inputs: {[(i.name, i.shape, i.type) for i in sess.get_inputs()]}")

    t1 = time.time()
    out_u8, out_f01 = onnx_enhance(bgr, sess)
    dt_enhance = time.time() - t1
    print(f"enhance: {dt_enhance:.2f}s output={out_u8.shape} "
          f"peak_rss={peak_rss_mib():.1f} MiB")

    meta = {"path": "onnx", "onnxruntime": ort.__version__,
            "intra_op_threads": THREADS, "tile": TILE,
            "tile_pad": TILE_PAD, "pre_pad": PRE_PAD, "scale": SCALE,
            "input_shape": list(bgr.shape),
            "output_shape": list(out_u8.shape),
            "load_s": round(t_load, 2), "enhance_s": round(dt_enhance, 2),
            "total_s": round(time.time() - t0, 2),
            "peak_rss_mib": round(peak_rss_mib(), 1),
            "rss_method": "resource.getrusage(RUSAGE_SELF).ru_maxrss "
                          "(puncak proses ini, termasuk load model)"}
    save_outputs(args.workdir, args.tag, "onnx", out_u8, out_f01, meta)
    return 0


# ---------------------------------------------------------------- compare
def cmd_compare(args):
    from PIL import Image
    wd = args.workdir
    tf = np.load(os.path.join(wd, f"{args.tag}.torch.float.npy"))
    of = np.load(os.path.join(wd, f"{args.tag}.onnx.float.npy"))
    tu = np.array(Image.open(os.path.join(wd, f"{args.tag}.torch.png")))
    ou = np.array(Image.open(os.path.join(wd, f"{args.tag}.onnx.png")))
    # PNG abu-abu (2D) langsung sebanding; PNG BGR disimpan sebagai RGB
    # (PIL) -> kembalikan ke BGR agar sebanding dengan float npy (BGR).
    if tu.ndim == 3:
        tu_bgr = tu[:, :, ::-1].copy()
        ou_bgr = ou[:, :, ::-1].copy()
    else:
        tu_bgr, ou_bgr = tu, ou
    assert tf.shape == of.shape, f"float shape {tf.shape} != {of.shape}"
    assert tu_bgr.shape == ou_bgr.shape, \
        f"png shape {tu_bgr.shape} != {ou_bgr.shape}"
    assert tf.shape == tu_bgr.shape, \
        f"float {tf.shape} != png {tu_bgr.shape}"

    d_f = np.abs(tf.astype(np.float64) - of.astype(np.float64))
    d_u = np.abs(tu_bgr.astype(np.float64) - ou_bgr.astype(np.float64))
    changed_f = (d_f > 0).mean() * 100 if d_f.ndim == 2 else \
        (d_f > 0).any(axis=2).mean() * 100
    changed_u = (d_u > 0).mean() * 100 if d_u.ndim == 2 else \
        (d_u > 0).any(axis=2).mean() * 100
    res = {
        "tag": args.tag,
        "shape": list(tf.shape),
        "float01": {"psnr_db": psnr_f01(of, tf),
                    "max_diff": float(d_f.max()),
                    "mean_diff": float(d_f.mean()),
                    "pct_px_changed": float(changed_f)},
        "uint8": {"psnr_db": psnr_u8(ou_bgr, tu_bgr),
                  "max_diff": float(d_u.max()),
                  "mean_diff": float(d_u.mean()),
                  "pct_px_changed": float(changed_u)},
        "gate_psnr_u8_ge_60db": bool(psnr_u8(ou_bgr, tu_bgr) >= 60),
    }
    print(json.dumps(res, indent=2))
    outp = os.path.join(wd, f"{args.tag}.parity.json")
    with open(outp, "w") as f:
        json.dump(res, f, indent=2)
    print(f"saved: {outp}")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("prep")
    p.add_argument("--png", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--crop", type=int, default=0,
                   help="crop tengah CxC (0 = tanpa crop)")
    p.set_defaults(fn=cmd_prep)

    p = sub.add_parser("torch")
    p.add_argument("--input", required=True)
    p.add_argument("--tag", required=True)
    p.add_argument("--workdir", required=True)
    p.set_defaults(fn=cmd_torch)

    p = sub.add_parser("onnx")
    p.add_argument("--input", required=True)
    p.add_argument("--tag", required=True)
    p.add_argument("--workdir", required=True)
    p.set_defaults(fn=cmd_onnx)

    p = sub.add_parser("compare")
    p.add_argument("--workdir", required=True)
    p.add_argument("--tag", required=True)
    p.set_defaults(fn=cmd_compare)

    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    sys.exit(main())
