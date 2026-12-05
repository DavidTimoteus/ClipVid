#!/usr/bin/env python3
"""Bandingkan 1 PNG kandidat vs 1 PNG referensi (Fase 5c Tahap 3 — harness ukur).

Gate Tahap 3 (SPEC_TAHAP3.md §5.1): PSNR >= 35 dB DAN SSIM >= 0,98 (global).
SSIM/PSNR dihitung pada RGB final (PNG hasil save).

    python3 scripts/measure_thumbnail.py --ref REF.png --cand CAND.png [--json] [--no-skimage]

Exit code: 0 bila PSNR >= 35 DAN SSIM >= 0,98; 1 bila tidak; 2 bila error
(dimensi beda / file tidak bisa dibaca).

SSIM: scikit-image bila tersedia (venv upscaler-venv: scikit-image 0.26.0),
fallback implementasi sendiri (numpy+scipy, jendela seragam 7x7 seperti
default scikit-image, K1=0,01 K2=0,03) bila scikit-image tidak ada. Metode
yang dipakai selalu dilaporkan di output. Fallback divalidasi silang vs
scikit-image di work/tahap3/VALIDASI_HARNESS.md.
"""

import argparse
import json
import math
import sys

import numpy as np
from PIL import Image

PSNR_GATE_DB = 35.0
SSIM_GATE = 0.98

# Zona ukur per format (SPEC §5.1.1). card/strip/bar mengikuti layout §6.
ZONES = {
    "9x16": {
        "facecam/kertas": (0, 730),
        "kartu": (751, 1220),
        "teks_kartu": (774, 958),   # bbox highlight biru (akan dipotong x257-822)
        "strip_label": (1560, 1660),
        "gameplay_bawah": (1220, 1560),
        "bar_bawah": (1690, 1920),
    },
    "3x4": {
        "facecam/kertas": (0, 730),
        "kartu": (751, 1211),
        "teks_kartu": (765, 949),
        "strip_label": (1229, 1304),
        "gameplay_bawah": (1211, 1440),
        "bar_bawah": (1326, 1440),
    },
}
# x-range khusus zona teks kartu (highlight rect [257,774,822,958] / [257,765,822,949])
ZONE_X = {"teks_kartu": (257, 822)}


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


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--ref", required=True, help="PNG referensi (v4 Python)")
    ap.add_argument("--cand", required=True, help="PNG kandidat (hasil Rust)")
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
    fmt = "9x16" if h == 1920 else ("3x4" if h == 1440 else "unknown")
    zones = ZONES.get(fmt, {})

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
    for name, (y0, y1) in zones.items():
        x0, x1 = ZONE_X.get(name, (0, w))
        r = ref[y0:y1, x0:x1]
        c = cand[y0:y1, x0:x1]
        zone_rows.append({
            "zone": name, "ssim": ssim(r, c, force_fallback=args.no_skimage)[0],
            "psnr": psnr(r, c), "mean_abs_diff": float(diff[y0:y1, x0:x1].mean()),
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
        "size": [int(w), int(h)], "format": fmt,
        "ssim_method": method,
        "psnr_db": ("inf" if math.isinf(g_psnr) else round(g_psnr, 4)),
        "ssim": round(g_ssim, 6),
        "mean_abs_diff": round(mean_abs, 4),
        "max_abs_diff": max_abs,
        "pct_pixels_changed": round(pct_changed, 4),
        "pct_pixels_changed_gt10": round(pct_changed_10, 4),
        "zones": [{**z, "ssim": round(z["ssim"], 6),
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
        print("ukuran: %dx%d (%s) | SSIM via %s" % (w, h, fmt, method))
        print("PSNR global: %s dB (gate >= %.0f) | SSIM global: %.6f (gate >= %.2f)"
              % (fmt_psnr(g_psnr), PSNR_GATE_DB, g_ssim, SSIM_GATE))
        print("mean|diff|: %.4f | max|diff|: %d | piksel berubah: %.4f%% (>10: %.4f%%)"
              % (mean_abs, max_abs, pct_changed, pct_changed_10))
        print("per zona:")
        for z in zone_rows:
            print("  %-22s SSIM %.6f  PSNR %s dB  mean|diff| %.4f"
                  % (z["zone"], z["ssim"], fmt_psnr(z["psnr"]), z["mean_abs_diff"]))
        print("20 piksel selisih terbesar (x, y, ref RGB, cand RGB, max|diff|):")
        for t in top:
            print("  (%4d,%4d) ref=%s cand=%s d=%d"
                  % (t["x"], t["y"], t["ref_rgb"], t["cand_rgb"], t["max_abs_diff"]))
        print("VERDICT: %s" % ("PASS (PSNR >= 35 dB DAN SSIM >= 0,98)"
                                if passed else "FAIL (gate tidak terpenuhi)"))
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
