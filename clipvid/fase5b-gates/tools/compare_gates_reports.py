#!/usr/bin/env python3
"""Bandingkan dua gates_report.json secara KANONIK (Fase 5a).

Pakai: python3 compare_gates_reports.py <report-A.json> <report-B.json>

`elapsed_s` (total + per gerbang) DIBUANG sebelum membandingkan — waktu
jalan memang beda tiap run. Nama outdir di path evidence G9 juga
dinormalisasi (work/<nama-run>/frames/...). Yang harus identik: verdict,
gates_pass/total, render_md5, dan status + summary + checks + evidence
tiap gerbang.
Exit 0 bila identik, 1 bila ada perbedaan (daftar gerbang yang berbeda
dicetak). Ini alat verifikasi independen (bukan bagian binary `clip`).
"""
import json
import os
import sys


def strip(o, tag=None):
    """Buang `elapsed_s` + normalisasi nama outdir di semua string.

    Waktu jalan memang beda tiap run; path evidence G9 juga mengandung
    NAMA outdir (work/<nama-run>/frames/...) — keduanya bukan perbedaan
    angka. Yang harus identik: verdict + angka tiap gerbang.
    """
    if isinstance(o, dict):
        return {k: strip(v, tag) for k, v in o.items() if k != "elapsed_s"}
    if isinstance(o, list):
        return [strip(v, tag) for v in o]
    if isinstance(o, str) and tag:
        s = o.replace(tag, "<OUTDIR>")
        # Path evidence G9 relatif terhadap cwd saat run (work/... vs
        # results/... vs absolut) — yang bermakna hanya ekor path
        # "<OUTDIR>/frames/...", bukan prefix cwd-nya.
        if "<OUTDIR>" in s:
            s = s[s.index("<OUTDIR>"):]
        return s
    return o


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    a = strip(json.load(open(sys.argv[1])), os.path.basename(os.path.dirname(os.path.abspath(sys.argv[1]))))
    b = strip(json.load(open(sys.argv[2])), os.path.basename(os.path.dirname(os.path.abspath(sys.argv[2]))))
    print(f"A: {sys.argv[1]}")
    print(f"   verdict={a.get('verdict')} {a.get('gates_pass')}/{a.get('gates_total')} "
          f"render_md5={a.get('render_md5')}")
    print(f"B: {sys.argv[2]}")
    print(f"   verdict={b.get('verdict')} {b.get('gates_pass')}/{b.get('gates_total')} "
          f"render_md5={b.get('render_md5')}")
    if a == b:
        print("IDENTIK (kanonik, tanpa elapsed_s)")
        return 0
    print("BERBEDA:")
    for key in ("verdict", "gates_pass", "gates_total", "render_md5", "clip"):
        if a.get(key) != b.get(key):
            print(f"  {key}: {a.get(key)!r} vs {b.get(key)!r}")
    ra = {r["id"]: r for r in a.get("results", [])}
    rb = {r["id"]: r for r in b.get("results", [])}
    for gid in sorted(set(ra) | set(rb)):
        if ra.get(gid) != rb.get(gid):
            print(f"  gerbang {gid} berbeda:")
            print(f"    A: {(ra.get(gid) or {}).get('summary')}")
            print(f"    B: {(rb.get(gid) or {}).get('summary')}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
