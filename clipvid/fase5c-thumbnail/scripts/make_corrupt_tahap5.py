#!/usr/bin/env python3
"""Buat PNG corrupt untuk validasi harness Tahap 5 (resep sama seperti Tahap 3).

Resep (VALIDASI_HARNESS.md Tahap 3 §3b): np.roll 5 px (y dan x) + piksel
pink (euclid <= 60 ke (220,46,124)) -> hijau (0,180,0).
Disimpan ke work/tahap5/corrupt/ (persisten, bukan /tmp — /tmp Tahap 3 hilang).
"""

import numpy as np
from PIL import Image

BASE = "/home/hatch/workspace/motion-klip/super-engine-rust/fase5c-thumbnail"
REF9 = "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumbnail_9x16_v4.png"
REF3 = "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumbnail_3x4_v4.png"
PINK = np.array([220, 46, 124], dtype=np.float32)

for ref, out in ((REF9, f"{BASE}/work/tahap5/corrupt/thumbnail_9x16_corrupt.png"),
                 (REF3, f"{BASE}/work/tahap5/corrupt/thumbnail_3x4_corrupt.png")):
    a = np.array(Image.open(ref).convert("RGB"))
    c = np.roll(a, shift=(5, 5), axis=(0, 1))
    d = np.sqrt(((c.astype(np.float32) - PINK) ** 2).sum(axis=2))
    c[d <= 60] = (0, 180, 0)
    Image.fromarray(c.astype(np.uint8)).save(out)
    print(f"{out}  pink->hijau: {int((d <= 60).sum())} px")
