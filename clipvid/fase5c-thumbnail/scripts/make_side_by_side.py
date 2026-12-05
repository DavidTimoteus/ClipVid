#!/usr/bin/env python3
"""Bangun paket uji buta: side-by-side old (Python v4) vs new (Rust integrasi).

- Per format: 1 PNG berdampingan (kiri = Python v4, kanan = Rust) + label
  netral "A" / "B" (bukan "Python"/"Rust" — supaya Boss menilai gambarnya,
  bukan labelnya). Pemetaan A/B diacak per format dan DICATAT di file
  kunci terpisah (kunci.txt) yang TIDAK ikut ke paket Boss.
- 1 contact sheet per format: potongan zona kunci (facecam, kartu, teks,
  strip, gameplay) berdampingan A/B dalam satu gambar.
- Skala 50% untuk SBS (540 px lebar per panel) supaya file tetap ringan
  tapi detail masih terlihat; contact sheet memakai crop 100%.

    python3 scripts/make_side_by_side.py --new9 NEW9.png --new3 NEW3.png
        --out work/tahap5/paket_uji_buta [--seed N]

Referensi old = PNG v4 Python (md5 dicek sebelum dipakai).
"""

import argparse
import hashlib
import json
import random

import numpy as np
from PIL import Image, ImageDraw, ImageFont

REF9 = "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumbnail_9x16_v4.png"
REF3 = "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumbnail_3x4_v4.png"
REF_MD5 = {"9x16": "2e7ad1e53ad06bc0d16d8cc5c945e704",
           "3x4": "d4d30bdbf78d8c9d7d55ca9f5ae4c882"}

# Zona crop 100% untuk contact sheet (y0, y1, x0, x1) per format.
ZONES = {
    "9x16": {
        "facecam": (150, 730, 200, 880),
        "kartu_teks": (751, 960, 257, 822),
        "strip_label": (1560, 1660, 0, 1080),
        "gameplay": (1220, 1560, 0, 1080),
    },
    "3x4": {
        "facecam": (150, 730, 200, 880),
        "kartu_teks": (751, 949, 257, 822),
        "strip_label": (1229, 1304, 0, 1080),
        "gameplay": (1211, 1440, 0, 1080),
    },
}
LABEL_H = 64
GAP = 16


def md5(path):
    h = hashlib.md5()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def label_bar(w, text, font):
    bar = Image.new("RGB", (w, LABEL_H), (20, 20, 20))
    d = ImageDraw.Draw(bar)
    d.text((16, 14), text, fill=(255, 255, 255), font=font)
    return bar


def side_by_side(old, new, a_is_old, out_path, font):
    """SBS 50%: panel kiri A, kanan B. Kembalikan (A=old?, B=old?)."""
    a_img, b_img = (old, new) if a_is_old else (new, old)
    pw = old.width // 2
    a_s = a_img.resize((pw, old.height // 2), Image.LANCZOS)
    b_s = b_img.resize((pw, old.height // 2), Image.LANCZOS)
    canvas = Image.new("RGB", (pw * 2 + GAP, a_s.height + LABEL_H), (40, 40, 40))
    canvas.paste(label_bar(pw, "A", font), (0, 0))
    canvas.paste(label_bar(pw, "B", font), (pw + GAP, 0))
    canvas.paste(a_s, (0, LABEL_H))
    canvas.paste(b_s, (pw + GAP, LABEL_H))
    canvas.save(out_path)
    return out_path


def contact_sheet(old, new, a_is_old, fmt, out_path, font):
    """Crop zona 100%, A di atas B per zona, zona ditumpuk vertikal."""
    rows = []
    for name, (y0, y1, x0, x1) in ZONES[fmt].items():
        o = old.crop((x0, y0, x1, y1))
        n = new.crop((x0, y0, x1, y1))
        a_c, b_c = (o, n) if a_is_old else (n, o)
        w = o.width
        row = Image.new("RGB", (w, LABEL_H + o.height * 2 + GAP), (40, 40, 40))
        row.paste(label_bar(w, f"{name} — A", font), (0, 0))
        row.paste(a_c, (0, LABEL_H))
        row.paste(label_bar(w, f"{name} — B", font), (0, LABEL_H + o.height))
        row.paste(b_c, (0, LABEL_H * 2 + o.height))
        rows.append(row)
    total_h = sum(r.height for r in rows) + GAP * (len(rows) - 1)
    sheet = Image.new("RGB", (rows[0].width, total_h), (40, 40, 40))
    y = 0
    for r in rows:
        sheet.paste(r, (0, y))
        y += r.height + GAP
    sheet.save(out_path)
    return out_path


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--new9", required=True, help="PNG Rust integrasi 9:16")
    ap.add_argument("--new3", required=True, help="PNG Rust integrasi 3:4")
    ap.add_argument("--out", required=True, help="direktori paket uji buta")
    ap.add_argument("--seed", type=int, default=5,
                    help="seed acak pemetaan A/B (default 5)")
    args = ap.parse_args()

    import os
    os.makedirs(args.out, exist_ok=True)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 36)
    except OSError:
        font = ImageFont.load_default()

    rng = random.Random(args.seed)
    kunci = {"seed": args.seed, "pemetaan": {}, "md5": {}}
    for fmt, ref_path, new_path in (("9x16", REF9, args.new9), ("3x4", REF3, args.new3)):
        assert md5(ref_path) == REF_MD5[fmt], f"md5 referensi {fmt} TIDAK COCOK!"
        old = Image.open(ref_path).convert("RGB")
        new = Image.open(new_path).convert("RGB")
        assert old.size == new.size, f"dimensi {fmt} beda: {old.size} vs {new.size}"
        a_is_old = rng.choice([True, False])
        kunci["pemetaan"][fmt] = {"A": "Python v4 (old)" if a_is_old else "Rust integrasi (new)",
                                  "B": "Rust integrasi (new)" if a_is_old else "Python v4 (old)"}
        kunci["md5"][fmt] = {"old": md5(ref_path), "new": md5(new_path)}
        side_by_side(old, new, a_is_old,
                     f"{args.out}/sbs_{fmt.replace('x', '')}.png", font)
        contact_sheet(old, new, a_is_old, fmt,
                      f"{args.out}/contact_{fmt.replace('x', '')}.png", font)
        print(f"[{fmt}] A = {kunci['pemetaan'][fmt]['A']}; "
              f"SBS + contact sheet ditulis.")
    with open(f"{args.out}/kunci.txt", "w") as f:
        json.dump(kunci, f, indent=2)
    print(f"kunci pemetaan A/B (RAHASIA, jangan ikut ke paket Boss): {args.out}/kunci.txt")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
