#!/usr/bin/env python3
"""Generate PIL ground-truth fixtures for the Rust parity test
`tests/parity_pil.rs`.

Inputs are seeded random images (numpy default_rng(42)); expected outputs
are produced by Pillow 10.2.0 itself. The Rust test must reproduce them
pixel-exactly (0 px diff).

Usage: python3 scripts/gen_parity_fixtures.py   (from fase5c-thumbnail/)
Output: tests/data/parity/*.png
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OUT = os.path.join(ROOT, "tests", "data", "parity")
os.makedirs(OUT, exist_ok=True)

rng = np.random.default_rng(42)
W, H = 120, 90

in_rgba = Image.fromarray(
    rng.integers(0, 256, (H, W, 4), dtype=np.uint8), "RGBA"
)
in_rgba2 = Image.fromarray(
    rng.integers(0, 256, (H, W, 4), dtype=np.uint8), "RGBA"
)
in_rgb = Image.fromarray(rng.integers(0, 256, (H, W, 3), dtype=np.uint8), "RGB")
in_gray = Image.fromarray(rng.integers(0, 256, (H, W), dtype=np.uint8), "L")

for name, im in [
    ("in_rgba", in_rgba),
    ("in_rgba2", in_rgba2),
    ("in_rgb", in_rgb),
    ("in_gray", in_gray),
]:
    im.save(os.path.join(OUT, f"{name}.png"))

# --- filter PIL ---
in_rgba.filter(ImageFilter.GaussianBlur(1)).save(f"{OUT}/blur1.png")
in_rgba.filter(ImageFilter.GaussianBlur(2)).save(f"{OUT}/blur2.png")
in_rgba.filter(ImageFilter.GaussianBlur(2.5)).save(f"{OUT}/blur2_5.png")
in_rgba.filter(ImageFilter.GaussianBlur(14)).save(f"{OUT}/blur14.png")
in_rgba.filter(ImageFilter.GaussianBlur(18)).save(f"{OUT}/blur18.png")
in_gray.filter(ImageFilter.GaussianBlur(1)).save(f"{OUT}/blur_gray1.png")
in_gray.filter(ImageFilter.MaxFilter(37)).save(f"{OUT}/max37.png")
in_rgb.filter(ImageFilter.UnsharpMask(2, 20, 2)).save(f"{OUT}/unsharp.png")

# --- enhance ---
ImageEnhance.Brightness(in_rgb).enhance(0.92).save(f"{OUT}/bright092.png")
ImageEnhance.Brightness(in_gray).enhance(1.03).save(f"{OUT}/bright103.png")
ImageEnhance.Contrast(in_gray).enhance(0.95).save(f"{OUT}/contrast095.png")
ImageEnhance.Contrast(in_rgb).enhance(1.2).save(f"{OUT}/contrast12.png")

# --- composite / convert / cover_crop ---
Image.alpha_composite(in_rgba, in_rgba2).save(f"{OUT}/composite.png")
in_rgb.convert("L").save(f"{OUT}/gray.png")


def cover_crop(im, tw, th, x_bias=0.0, y_bias=0.0):
    w, h = im.size
    s = max(tw / w, th / h)
    nw, nh = round(w * s), round(h * s)
    r = im.resize((nw, nh), Image.LANCZOS)
    x0 = int((nw - tw) * (0.5 + x_bias * 0.5))
    y0 = int((nh - th) * (0.5 + y_bias * 0.5))
    return r.crop((x0, y0, x0 + tw, y0 + th))


cover_crop(in_rgb, 80, 60, x_bias=0.7).save(f"{OUT}/cover_crop.png")

# --- draw: RGBA 200x200 ---
c = Image.new("RGBA", (200, 200), (0, 0, 0, 0))
d = ImageDraw.Draw(c)
d.line([(0, 10), (199, 10)], fill=(255, 255, 255, 90), width=2)
d.line([(10, 0), (10, 199)], fill=(255, 255, 255, 90), width=2)
d.line([(20, 180), (180, 20)], fill=(255, 255, 255, 255), width=5)
d.rectangle([30, 40, 90, 120], fill=(200, 30, 40, 255))
d.rounded_rectangle([100, 20, 190, 110], radius=28, fill=(10, 200, 60, 255))
d.ellipse([120, 120, 180, 180], fill=(0, 0, 255, 255))
d.ellipse([10, 130, 70, 190], outline=(255, 255, 0, 255), width=3)
d.arc([100, 120, 190, 190], 200, 340, fill=(255, 255, 255, 255), width=5)
d.arc([100, 120, 190, 190], 20, 160, fill=(255, 255, 255, 255), width=5)
c.save(f"{OUT}/draw_rgba.png")

# --- draw: L 200x200 ---
g = Image.new("L", (200, 200), 0)
dg = ImageDraw.Draw(g)
dg.rounded_rectangle([5, 5, 54, 54], radius=10, fill=255)
dg.ellipse([100, 100, 159, 159], fill=255)
dg.rectangle([70, 10, 120, 60], fill=200)
dg.ellipse([130, 10, 190, 70], outline=128, width=6)
dg.arc([10, 100, 90, 180], 200, 340, fill=255, width=5)
g.save(f"{OUT}/draw_gray.png")

print(f"fixtures written to {OUT}: {len(os.listdir(OUT))} files")

# --- resize RGBA (premultiplied RGBa): aset v4 asli ---
# Image.resize RGBA = convert RGBa -> resize -> convert RGBA (Image.py).
A1 = "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumb_work/windah_kartu_390_hd_trim440.png"
B3 = "/home/hatch/workspace/user/media_library/image/Kacauunk_Watermark_Subscribe_150x150.png"
Image.open(A1).convert("RGBA").resize((1092, 858), Image.LANCZOS).save(
    f"{OUT}/rgba_resize_facecam_1092x858.png"
)
Image.open(B3).convert("RGBA").resize((68, 68), Image.LANCZOS).save(
    f"{OUT}/rgba_resize_watermark_68x68.png"
)
