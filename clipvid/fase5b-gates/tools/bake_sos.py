#!/usr/bin/env python3
"""Bake koefisien SOS scipy ke specs/sos_coefficients.json (Fase 5b Stage 2).

Mitigasi §3.1 RENCANA: tidak ada crate Rust yang menjamin koefisien SOS
scipy bit-identik — jadi hitung SEKALI di Python (scipy.signal.butter)
dan simpan sebagai data. Rust (src/gates/filter.rs) membaca file ini
(via include_str! — dibak ke binary) dan TIDAK pernah menghitung butter.

Filter yang dikumpulkan (jangan tebak — dari spec + kode):
- tiap sfx[].band + bgm[].band di KEDUA spec (Nyolong template 5e +
  Nenek v2 5e) — dipakai band() / env() di G1/G2,
- lowpass 2000 Hz — dipakai C.lowpass() di G4 (dibake sekarang juga
  supaya G4 nanti tidak perlu bake ulang).
Kunci: "band_<lo>_<hi>" / "low_<cutoff>". Tiap entri: sos (nsec x 6,
float64 presisi penuh — json.dump memakai repr, round-trip eksak),
n_sections, padlen (aturan scipy: edge = 3*ntaps, ntaps =
2*nsec+1-min(zeros b2, zeros a2) — lihat filter.rs).

Jalankan ulang bila spec menambah pita baru; file ini sumber kebenaran
tunggal untuk filter (Rust gagal jelas bila kunci tidak ada).
"""
import json
import os
import sys

import scipy
from scipy.signal import butter

HERE = os.path.dirname(os.path.abspath(__file__))
WORKDIR = os.path.dirname(HERE)
SPECS = [
    "/home/hatch/workspace/motion-klip/super-engine-rust/fase2-gates/specs/nyolong_template_5e.json",
    "/home/hatch/workspace/motion-klip/super-engine-rust/fase5e/nenek_v2_5e.json",
]
OUT = os.path.join(WORKDIR, "specs", "sos_coefficients.json")
FS = 48000
ORDER = 4


def padlen(sos):
    import numpy as np
    sos = np.asarray(sos)
    nsec = sos.shape[0]
    ntaps = 2 * nsec + 1 - min(int((sos[:, 2] == 0).sum()),
                               int((sos[:, 5] == 0).sum()))
    return 3 * ntaps


def main():
    bands = set()
    for sp in SPECS:
        d = json.load(open(sp))
        for s in d.get("sfx", []):
            bands.add(("band", tuple(s["band"])))
        for b in d.get("bgm", []):
            bands.add(("band", tuple(b["band"])))
    bands.add(("low", (2000,)))  # G4 lowpass — dari audio_gates.py
    filters = {}
    for kind, w in sorted(bands):
        if kind == "band":
            lo, hi = w
            key = f"band_{lo}_{hi}"
            sos = butter(ORDER, [lo, hi], btype="band", fs=FS, output="sos")
        else:
            (cut,) = w
            key = f"low_{cut}"
            sos = butter(ORDER, cut, btype="low", fs=FS, output="sos")
        sos = [[float(v) for v in row] for row in sos]
        filters[key] = {
            "kind": kind,
            "wn": list(w),
            "order": ORDER,
            "fs": FS,
            "n_sections": len(sos),
            "padlen": padlen(sos),
            "sos": sos,
        }
        print(f"{key}: {len(sos)} sections, padlen={filters[key]['padlen']}")
    doc = {
        "_meta": {
            "generator": "tools/bake_sos.py",
            "scipy": scipy.__version__,
            "note": "Koefisien butter(4, Wn, fs=48000, output='sos') — "
                    "sumber kebenaran tunggal; Rust tidak menghitung butter.",
        },
        "filters": filters,
    }
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w") as f:
        json.dump(doc, f, indent=1)
    print(f"ditulis: {OUT} ({len(filters)} filter)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
