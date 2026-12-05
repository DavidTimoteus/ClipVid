#!/usr/bin/env python3
"""Buat fixture resize untuk unit test `pil_resize` (nilai harapan = Pillow).

Gambar sumber 7x5: acak deterministis (seed 42) + tepi tajam (kolom
hitam/putih berselang + baris bawah kontras) supaya tepi + pembulatan
ikut teruji. Harapan dibuat oleh Pillow 13.0.0 yang sama dengan yang
dipakai rembg — bila Pillow berubah versi, regenerate file ini.
"""
import os

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "tests", "data")
os.makedirs(OUT, exist_ok=True)

rng = np.random.default_rng(42)
arr = rng.integers(0, 256, size=(5, 7, 3), dtype=np.uint8)
arr[:, 0, :] = 0      # kolom hitam (tepi tajam kiri)
arr[:, 6, :] = 255    # kolom putih (tepi tajam kanan)
arr[4, :, :] = 0      # baris bawah hitam
arr[4, 3, :] = 255    # satu piksel putih di baris bawah
src = Image.fromarray(arr, "RGB")
src.save(os.path.join(OUT, "resize_src.png"))
src.convert("L").save(os.path.join(OUT, "resize_src_gray.png"))

for name, size in [
    ("resize_up_16x11.png", (16, 11)),
    ("resize_down_4x3.png", (4, 3)),
    ("resize_320x320.png", (320, 320)),
]:
    src.resize(size, Image.Resampling.LANCZOS).save(os.path.join(OUT, name))
src.convert("L").resize((16, 11), Image.Resampling.LANCZOS).save(
    os.path.join(OUT, "resize_gray_16x11.png")
)
print("fixtures written to", OUT)
