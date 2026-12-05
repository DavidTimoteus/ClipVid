#!/usr/bin/env python3
"""Buat fixture negatif regresi lubang-hitam (Fase 2, G6b).

Kasus asal (LAPORAN_FASE1 §6.3): render #3 Nyolong — S2 memudar ke 0
di global 472-502 karena fade-out memakai durasi NOMINAL padahal
`Overlap::Previous(0.5)` memperpanjang scene 30f; S3 baru mulai 502.
Hasil: lubang hitam 472-502 (f500 hitam total, hanya overlay yang
kelihatan). File render #3 asli sudah TIDAK ADA di disk, jadi fixture
ini mereproduksi signature cacatnya secara sintetis: salinan render
final Fase 1 (yang BENAR) dengan frame 472-502 dihitamkan penuh.

Perbedaan yang jujur dicatat: cacat asli adalah GRADIEN fade (S2
memudar 472 -> 0 di 502), sedangkan fixture ini HITAM PENUH di
472-502. Keduanya sama-sama "frame di jendela dissolve menjadi
(hampir) hitam" — persis yang dideteksi gerbang G6b. Fixture ini
BUKAN render #3 asli; jangan klaim begitu.

Jalan: python3 fixtures/make_blackhole_fixture.py
Output: fixtures/nyolong_blackhole_f472_502.mp4 (+ md5 di stdout)
"""
import hashlib
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = ("/home/hatch/workspace/motion-klip/super-engine-rust/"
       "fase1-prototype/out/nyolong_f1.mp4")
OUT = os.path.join(HERE, "nyolong_blackhole_f472_502.mp4")
BLACK_START, BLACK_END = 472, 502  # jendela lubang hitam render #3


def md5_of(path):
    h = hashlib.md5()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    if not os.path.exists(SRC):
        print(f"ERROR: sumber hilang: {SRC}")
        return 2
    cmd = ["ffmpeg", "-nostdin", "-y", "-i", SRC,
           "-vf", ("drawbox=x=0:y=0:w=1080:h=1920:color=black:t=fill:"
                   f"enable='between(n,{BLACK_START},{BLACK_END})'"),
           "-c:a", "copy", "-c:v", "libx264", "-pix_fmt", "yuv420p",
           "-crf", "18", OUT]
    subprocess.run(cmd, check=True, capture_output=True)
    print(f"fixture: {OUT}")
    print(f"md5: {md5_of(OUT)}")
    print(f"frame hitam: {BLACK_START}-{BLACK_END} "
          f"(jendela lubang hitam render #3, LAPORAN_FASE1 §6.3)")
    print("audio: disalin tanpa perubahan (cacatnya video saja).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
