#!/usr/bin/env python3
"""Harness end-to-end Fase 5c Tahap 5 — ukur hasil integrasi `clip thumbnail`.

Pakai ulang harness Tahap 3 (TIDAK ditulis ulang):
- scripts/measure_thumbnail.py — PSNR + SSIM global + per zona + diff piksel
- scripts/audit_rules.py        — audit 22 aturan terukur SPEC_TAHAP3 §4.1

Gate E2E (sama seperti Tahap 3, tidak dilonggarkan):
  per format: PSNR >= 35 dB DAN SSIM >= 0,98  +  audit 22/22 PASS
  determinisme: run1 vs run2 harus PSNR inf / SSIM 1,0 / 0 px beda

    python3 scripts/measure_e2e.py --cand9 CAND_9x16.png --cand3 CAND_3x4.png
        [--ref9 REF9.png] [--ref3 REF3.png] [--out HASIL.json]
        [--determinism RUN1_9x16.png RUN2_9x16.png RUN1_3x4.png RUN2_3x4.png]

Referensi default = PNG v4 Python (md5 terverifikasi Tahap 3):
  9:16 2e7ad1e53ad06bc0d16d8cc5c945e704
  3:4  d4d30bdbf78d8c9d7d55ca9f5ae4c882

Exit: 0 bila kedua format lolos measure + audit (+ determinisme bila diminta);
      1 bila ada yang gagal; 2 bila error (file hilang / dimensi beda).

Catatan: script ini hanya MEMANGGIL kedua script Tahap 3 sebagai subprocess
(harness Python memanggil harness Python — bukan jalur thumbnail Rust).
Jalur thumbnail Rust sendiri diaudit terpisah (tidak ada Command::new di src).
"""

import argparse
import hashlib
import json
import subprocess
import sys

VENV_PY = "/home/hatch/workspace/motion-klip/upscaler-venv/bin/python"
REF9 = "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumbnail_9x16_v4.png"
REF3 = "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumbnail_3x4_v4.png"
REF_MD5 = {
    REF9: "2e7ad1e53ad06bc0d16d8cc5c945e704",
    REF3: "d4d30bdbf78d8c9d7d55ca9f5ae4c882",
}
SCRIPTS = "/home/hatch/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/scripts"


def md5(path):
    h = hashlib.md5()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def run_json(cmd):
    """Jalankan script harness Tahap 3 dengan --json; kembalikan (report, exit)."""
    p = subprocess.run(cmd, capture_output=True, text=True)
    try:
        return json.loads(p.stdout), p.returncode
    except json.JSONDecodeError:
        return {"_raw_stdout": p.stdout, "_stderr": p.stderr}, p.returncode


def measure_format(ref, cand, fmt):
    """Satu format: measure + audit. Kembalikan dict hasil."""
    mrep, mexit = run_json([VENV_PY, f"{SCRIPTS}/measure_thumbnail.py",
                            "--ref", ref, "--cand", cand, "--json"])
    arep, aexit = run_json([VENV_PY, f"{SCRIPTS}/audit_rules.py",
                            "--png", cand, "--format", fmt, "--json"])
    # audit_rules.py --json: {"rules": [...], "passed": n, "total": n, ...}
    # bentuk pastinya dibaca toleran: hitung dari daftar rules bila ada.
    audit_pass = None
    audit_total = None
    audit_gated = None  # string "22/22" dari audit_rules.py (aturan PNG saja)
    audit_failed = []
    if isinstance(arep, dict) and "rules" in arep:
        decided = [r for r in arep["rules"] if str(r.get("status", "")).upper() in ("PASS", "FAIL")]
        audit_total = len(decided)
        audit_pass = sum(1 for r in decided if str(r.get("status", "")).upper() == "PASS")
        audit_failed = [r.get("rule", "?") for r in decided
                        if str(r.get("status", "")).upper() == "FAIL"]
        # audit_rules.py juga melaporkan "22/22" (aturan PNG) dan "23/23"
        # (decidable = 22 PNG + cek aset #2) sebagai string.
        gated_str = arep.get("gated_png_rules_pass")
        if gated_str:
            audit_gated = gated_str
    elif isinstance(arep, dict):
        audit_pass = arep.get("passed", arep.get("pass_count"))
        audit_total = arep.get("total", arep.get("decided"))
    return {
        "format": fmt,
        "ref": ref, "ref_md5": md5(ref), "ref_md5_expected": REF_MD5.get(ref),
        "cand": cand, "cand_md5": md5(cand),
        "measure": mrep, "measure_exit": mexit,
        "audit": arep, "audit_exit": aexit,
        "audit_pass": audit_pass, "audit_total": audit_total,
        "audit_gated_png": audit_gated,  # "22/22" bila ada
        "audit_failed": audit_failed,
        "pass": bool(mexit == 0 and aexit == 0),
    }


def determinism_pair(ref, cand):
    """Bandingkan dua run pipeline yang sama: harus identik piksel."""
    mrep, mexit = run_json([VENV_PY, f"{SCRIPTS}/measure_thumbnail.py",
                            "--ref", ref, "--cand", cand, "--json"])
    return {
        "run1": ref, "run1_md5": md5(ref),
        "run2": cand, "run2_md5": md5(cand),
        "md5_identical": md5(ref) == md5(cand),
        "measure": mrep, "measure_exit": mexit,
        "identical_pixels": (mrep.get("pct_pixels_changed") == 0
                             and mrep.get("max_abs_diff") == 0),
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--ref9", default=REF9)
    ap.add_argument("--ref3", default=REF3)
    ap.add_argument("--cand9", required=True, help="PNG hasil integrasi 9:16")
    ap.add_argument("--cand3", required=True, help="PNG hasil integrasi 3:4")
    ap.add_argument("--out", help="tulis laporan gabungan JSON ke file ini")
    ap.add_argument("--determinism", nargs=4, metavar=("R1_9", "R2_9", "R1_3", "R2_3"),
                    help="4 PNG: run1/run2 per format — uji determinisme")
    args = ap.parse_args()

    report = {"harness": "measure_e2e.py (Tahap 5, pakai ulang Tahap 3)",
              "gate": {"psnr_db_min": 35.0, "ssim_min": 0.98, "audit": "22/22"},
              "formats": {}}
    overall = True
    for fmt, ref, cand in (("9x16", args.ref9, args.cand9),
                           ("3x4", args.ref3, args.cand3)):
        try:
            r = measure_format(ref, cand, fmt)
        except FileNotFoundError as e:
            print(f"ERROR: {e}", file=sys.stderr)
            return 2
        report["formats"][fmt] = r
        overall = overall and r["pass"]
        m = r["measure"]
        print(f"[{fmt}] ref md5 {r['ref_md5'][:8]}… "
              f"(cocok expected: {r['ref_md5'] == r['ref_md5_expected']}) | "
              f"cand md5 {r['cand_md5']}")
        print(f"[{fmt}] PSNR {m.get('psnr_db')} dB | SSIM {m.get('ssim')} | "
              f"mean|diff| {m.get('mean_abs_diff')} | max|diff| {m.get('max_abs_diff')} | "
              f"px berubah {m.get('pct_pixels_changed')}% | measure exit {r['measure_exit']}")
        print(f"[{fmt}] audit {r['audit_pass']}/{r['audit_total']} decidable PASS "
              f"(aturan PNG: {r.get('audit_gated_png')}, exit {r['audit_exit']})"
              + (f" | FAIL: {r['audit_failed']}" if r["audit_failed"] else ""))
        print(f"[{fmt}] VERDICT: {'PASS' if r['pass'] else 'FAIL'}")

    if args.determinism:
        r1_9, r2_9, r1_3, r2_3 = args.determinism
        det = {"9x16": determinism_pair(r1_9, r2_9),
               "3x4": determinism_pair(r1_3, r2_3)}
        report["determinism"] = det
        for fmt, d in det.items():
            ok = d["md5_identical"] and d["identical_pixels"]
            overall = overall and ok
            print(f"[determinisme {fmt}] md5 sama: {d['md5_identical']} | "
                  f"PSNR {d['measure'].get('psnr_db')} | SSIM {d['measure'].get('ssim')} | "
                  f"px berubah {d['measure'].get('pct_pixels_changed')}% | "
                  f"{'IDENTIK' if ok else 'BERBEDA'}")

    report["pass"] = bool(overall)
    print(f"VERDICT E2E: {'PASS' if overall else 'FAIL'}")
    if args.out:
        with open(args.out, "w") as f:
            json.dump(report, f, indent=2, default=str)
        print(f"laporan JSON: {args.out}")
    return 0 if overall else 1


if __name__ == "__main__":
    sys.exit(main())
