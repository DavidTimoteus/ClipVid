#!/usr/bin/env python3
"""Bandingkan 1 PNG kandidat vs 1 PNG referensi (Fase 5c Tahap 4 — harness ukur GFPGAN).

Dipakai untuk parity GFPGAN: referensi = wajah hasil restore Python (fixed-noise),
kandidat = wajah hasil restore Rust/ONNX (fixed-noise). Input normalnya wajah
512x512 (output GFPGANer.enhance / restored_faces[0]); gambar ukuran lain tetap
diterima — zona wajah diskalakan proporsional terhadap ukuran gambar.

Gate Tahap 4 (SPEC_TAHAP4.md §7): PSNR >= 60 dB DAN SSIM >= 0,98 (global).
Gate ini TIDAK boleh dilonggarkan: baseline satu run acak punya lantai
~56 dB (LAPORAN_FASE5C_TAHAP1.md §3), jadi gate 60 dB hanya bisa lolos
dengan fixed-noise di kedua sisi.

    ~/workspace/motion-klip/upscaler-venv/bin/python scripts/measure_gfpgan.py \
        --ref REF.png --cand CAND.png [--json] [--no-skimage]

Exit code: 0 bila PSNR >= 60 DAN SSIM >= 0,98; 1 bila tidak; 2 bila error
(dimensi beda / file tidak bisa dibaca).

SSIM: scikit-image bila tersedia (venv upscaler-venv: scikit-image 0.26.0),
fallback implementasi sendiri (numpy+scipy, jendela seragam 7x7 seperti
default scikit-image, K1=0,01 K2=0,03) bila scikit-image tidak ada. Metode
yang dipakai selalu dilaporkan di output. Pola yang sama dengan
scripts/measure_thumbnail.py (Tahap 3); fallback divalidasi silang vs
scikit-image di work/tahap4/VALIDASI_HARNESS_TAHAP4.md.
"""

import argparse
import json
import math
import sys

import numpy as np
from PIL import Image

PSNR_GATE_DB = 60.0
SSIM_GATE = 0.98

# Zona wajah, sebagai fraksi (x0, y0, x1, y1) dari lebar/tinggi gambar.
# Acuan: template landmark FFHQ 512x512 (face_restoration_helper.py):
# mata y~240, hidung y~314, mulut y~371; wajah memenuhi hampir seluruh
# bidang 512x512 (border paste-back dihapus 10 px, lihat SPEC_TAHAP4 §5).
# Zona diskalakan proporsional, jadi berlaku juga untuk gambar yang bukan
# 512x512 (mis. wajah hasil paste-back ukuran asli).
ZONES_FRAC = {
    "wajah_tengah": (0.29, 0.29, 0.71, 0.88),   # mata+hidung+mulut (x150-365, y150-450 di 512)
    "mata": (0.29, 0.39, 0.71, 0.55),           # y200-280 di 512
    "hidung_mulut": (0.35, 0.55, 0.67, 0.82),  # y280-420 di 512
    "dahi_rambut": (0.0, 0.0, 1.0, 0.39),      # y0-200 di 512
    "pipi_dagu": (0.0, 0.82, 1.0, 1.0),        # y420-512 di 512
    "tepi_10px": None,                          # frame border 10 px (khusus, lihat bawah)
}


def load_rgb(path):
    return np.array(Image.open(path).convert("RGB"))


def psnr(a, b):
    """PSNR (dB) atas dua array uint8 bentuk sama; inf bila identik."""
    mse = float(np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2))
    if mse == 0.0:
        return math.inf
    return 10.0 * math.log10(255.0 ** 2 / mse)


def _ssim_numpy(a, b):
    """SSIM per kanal lalu dirata-rata (definisi standar).

    a, b: uint8 (H, W, 3). K1=0,01 K2=0,03 L=255. Jendela SERAGAM 7x7 —
    sama dengan default scikit-image (gaussian_weights=False, win_size=7),
    supaya nilai fallback cocok dengan skimage dalam ~0,001.
    """
    from scipy.ndimage import uniform_filter

    def ssim_channel(x, y):
        x = x.astype(np.float64)
        y = y.astype(np.float64)
        mu_x = uniform_filter(x, 7)
        mu_y = uniform_filter(y, 7)
        mu_xx = mu_x * mu_x
        mu_yy = mu_y * mu_y
        mu_xy = mu_x * mu_y
        sig_x = uniform_filter(x * x, 7) - mu_xx
        sig_y = uniform_filter(y * y, 7) - mu_yy
        sig_xy = uniform_filter(x * y, 7) - mu_xy
        c1 = (0.01 * 255) ** 2
        c2 = (0.03 * 255) ** 2
        num = (2 * mu_xy + c1) * (2 * sig_xy + c2)
        den = (mu_xx + mu_yy + c1) * (sig_x + sig_y + c2)
        return float(np.mean(num / den))

    return float(np.mean([ssim_channel(a[:, :, c], b[:, :, c]) for c in range(3)]))


def ssim(a, b, force_fallback=False):
    """Kembalikan (nilai, metode). Metode: 'scikit-image X.Y.Z' atau 'numpy-fallback'."""
    if not force_fallback:
        try:
            from skimage import __version__ as sk_ver
            from skimage.metrics import structural_similarity

            val = structural_similarity(a, b, channel_axis=-1, data_range=255)
            return float(val), "scikit-image %s" % sk_ver
        except ImportError:
            pass
    return _ssim_numpy(a, b), "numpy-fallback (uniform 7x7, seperti skimage)"


def fmt_psnr(v):
    return "inf" if math.isinf(v) else "%.2f" % v


def zone_slices(shape, frac):
    """Potong array (H, W, C) menurut fraksi (x0, y0, x1, y1)."""
    h, w = shape[:2]
    x0, y0, x1, y1 = frac
    return (slice(int(round(y0 * h)), int(round(y1 * h))),
            slice(int(round(x0 * w)), int(round(x1 * w))))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--ref", required=True, help="PNG referensi (restore Python fixed-noise)")
    ap.add_argument("--cand", required=True, help="PNG kandidat (restore Rust/ONNX fixed-noise)")
    ap.add_argument("--json", action="store_true", help="keluarkan JSON saja")
    ap.add_argument("--no-skimage", action="store_true",
                    help="paksa SSIM fallback numpy (untuk validasi silang)")
    args = ap.parse_args()

    try:
        ref = load_rgb(args.ref)
        cand = load_rgb(args.cand)
    except Exception as e:
        print("ERROR: tidak bisa membaca PNG: %s" % e, file=sys.stderr)
        return 2
    if ref.shape != cand.shape:
        print("ERROR: dimensi beda: ref %s vs cand %s" % (ref.shape, cand.shape),
              file=sys.stderr)
        return 2

    h, w = ref.shape[:2]
    g_ssim, method = ssim(ref, cand, force_fallback=args.no_skimage)
    g_psnr = psnr(ref, cand)
    diff = np.abs(ref.astype(np.int16) - cand.astype(np.int16))
    maxdiff = diff.max(axis=2)
    mean_abs = float(diff.mean())
    max_abs = int(diff.max())
    pct_changed = float((maxdiff > 0).mean() * 100)
    pct_changed_10 = float((maxdiff > 10).mean() * 100)

    zone_rows = []
    # separuh atas / bawah (generik, selalu ada)
    for name, (y0, y1) in [("atas (y0-%d)" % (h // 2), (0, h // 2)),
                           ("bawah (y%d-%d)" % (h // 2, h), (h // 2, h))]:
        zone_rows.append({
            "zone": name, "ssim": ssim(ref[y0:y1], cand[y0:y1],
                                       force_fallback=args.no_skimage)[0],
            "psnr": psnr(ref[y0:y1], cand[y0:y1]),
            "mean_abs_diff": float(diff[y0:y1].mean()),
        })
    # zona wajah (fraksi) + frame tepi 10 px
    for name, frac in ZONES_FRAC.items():
        if frac is None:
            # tepi 10 px: gabungan 4 strip pinggir (mask, bukan slice persegi)
            b = max(1, int(round(0.02 * min(h, w))))  # ~10 px pada 512
            m = np.zeros((h, w), dtype=bool)
            m[:b, :] = True
            m[-b:, :] = True
            m[:, :b] = True
            m[:, -b:] = True
            r = ref[m]
            c = cand[m]
            zone_rows.append({
                "zone": name, "ssim": None,
                "psnr": psnr(r, c), "mean_abs_diff": float(diff[m].mean()),
            })
            continue
        ys, xs = zone_slices(ref.shape, frac)
        r = ref[ys, xs]
        c = cand[ys, xs]
        zone_rows.append({
            "zone": name, "ssim": ssim(r, c, force_fallback=args.no_skimage)[0],
            "psnr": psnr(r, c), "mean_abs_diff": float(diff[ys, xs].mean()),
        })

    # 20 piksel dengan selisih terbesar (max-channel |diff|, lalu y, x)
    flat = maxdiff.reshape(-1)
    order = np.lexsort((np.arange(flat.size), -flat))[:20]
    top = []
    for idx in order:
        y, x = divmod(int(idx), w)
        top.append({
            "x": int(x), "y": int(y),
            "ref_rgb": [int(v) for v in ref[y, x]],
            "cand_rgb": [int(v) for v in cand[y, x]],
            "max_abs_diff": int(maxdiff[y, x]),
        })

    passed = (g_psnr >= PSNR_GATE_DB) and (g_ssim >= SSIM_GATE)
    report = {
        "ref": args.ref, "cand": args.cand,
        "size": [int(w), int(h)],
        "ssim_method": method,
        "psnr_db": ("inf" if math.isinf(g_psnr) else round(g_psnr, 4)),
        "ssim": round(g_ssim, 6),
        "mean_abs_diff": round(mean_abs, 4),
        "max_abs_diff": max_abs,
        "pct_pixels_changed": round(pct_changed, 4),
        "pct_pixels_changed_gt10": round(pct_changed_10, 4),
        "zones": [{**z, "ssim": (None if z["ssim"] is None else round(z["ssim"], 6)),
                   "psnr": ("inf" if math.isinf(z["psnr"]) else round(z["psnr"], 2)),
                   "mean_abs_diff": round(z["mean_abs_diff"], 4)}
                  for z in zone_rows],
        "top20_diff_pixels": top,
        "gate": {"psnr_db_min": PSNR_GATE_DB, "ssim_min": SSIM_GATE},
        "pass": bool(passed),
    }

    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print("ref : %s" % args.ref)
        print("cand: %s" % args.cand)
        print("ukuran: %dx%d | SSIM via %s" % (w, h, method))
        print("PSNR global: %s dB (gate >= %.0f) | SSIM global: %.6f (gate >= %.2f)"
              % (fmt_psnr(g_psnr), PSNR_GATE_DB, g_ssim, SSIM_GATE))
        print("mean|diff|: %.4f | max|diff|: %d | piksel berubah: %.4f%% (>10: %.4f%%)"
              % (mean_abs, max_abs, pct_changed, pct_changed_10))
        print("per zona:")
        for z in zone_rows:
            s = "  n/a " if z["ssim"] is None else "%.6f" % z["ssim"]
            print("  %-22s SSIM %s  PSNR %s dB  mean|diff| %.4f"
                  % (z["zone"], s, fmt_psnr(z["psnr"]), z["mean_abs_diff"]))
        print("20 piksel selisih terbesar (x, y, ref RGB, cand RGB, max|diff|):")
        for t in top:
            print("  (%4d,%4d) ref=%s cand=%s d=%d"
                  % (t["x"], t["y"], t["ref_rgb"], t["cand_rgb"], t["max_abs_diff"]))
        print("VERDICT: %s" % ("PASS (PSNR >= 60 dB DAN SSIM >= 0,98)"
                                if passed else "FAIL (gate tidak terpenuhi)"))
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
