#!/usr/bin/env python3
"""Bandingkan dua gates_report.json secara kanonik — replika persis
`reports_match` di crates/clipvid-cli/src/wrapper.rs:
- buang `elapsed_s` rekursif,
- normalisasi nama outdir (tag = nama dir induk file laporan) di semua string.
Keluar 0 bila identik, 1 bila beda (cetak gerbang yang berbeda).
"""
import json
import sys
from pathlib import Path


def strip_volatile(v):
    if isinstance(v, dict):
        v.pop("elapsed_s", None)
        # Margin + band adalah metadata turunan (audit §7.2) — baseline
        # Python lama tidak punya field ini; bandingkan pengukurannya.
        v.pop("margin", None)
        v.pop("margin_band", None)
        for x in v.values():
            strip_volatile(x)
    elif isinstance(v, list):
        for x in v:
            strip_volatile(x)


def normalize_outdir(v, tag):
    if isinstance(v, str):
        if tag in v:
            s = v.replace(tag, "<OUTDIR>")
            pos = s.find("<OUTDIR>")
            if pos >= 0:
                s = s[pos:]
            return s
        return v
    if isinstance(v, dict):
        return {k: normalize_outdir(x, tag) for k, x in v.items()}
    if isinstance(v, list):
        return [normalize_outdir(x, tag) for x in v]
    return v


def outdir_tag(p: Path) -> str:
    return p.parent.name


def main(a_path: str, b_path: str) -> int:
    a = json.loads(Path(a_path).read_text())
    b = json.loads(Path(b_path).read_text())
    strip_volatile(a)
    strip_volatile(b)
    ta, tb = outdir_tag(Path(a_path)), outdir_tag(Path(b_path))
    if ta:
        a = normalize_outdir(a, ta)
    if tb:
        b = normalize_outdir(b, tb)
    if a == b:
        print(f"IDENTIK: {a_path} == {b_path}")
        return 0
    a_res = {r.get("id", "?"): r for r in a.get("results", [])}
    b_res = {r.get("id", "?"): r for r in b.get("results", [])}
    for gid in sorted(set(a_res) | set(b_res)):
        ar, br = a_res.get(gid), b_res.get(gid)
        if ar is None:
            print(f"{gid}: hilang di laporan A")
        elif br is None:
            print(f"{gid}: hilang di laporan B")
        elif ar != br:
            print(f"{gid}: isi berbeda")
            for k in sorted(set(ar) | set(br)):
                if ar.get(k) != br.get(k):
                    print(f"  field {k}:")
                    print(f"    A: {json.dumps(ar.get(k), ensure_ascii=False)[:300]}")
                    print(f"    B: {json.dumps(br.get(k), ensure_ascii=False)[:300]}")
    if a.get("verdict") != b.get("verdict"):
        print(f"verdict: {a.get('verdict')} vs {b.get('verdict')}")
    if a.get("render_md5") != b.get("render_md5"):
        print(f"render_md5: {a.get('render_md5')} vs {b.get('render_md5')}")
    for k in sorted(set(a) | set(b)):
        if k not in ("results", "verdict", "render_md5") and a.get(k) != b.get(k):
            print(f"top-level {k}: {json.dumps(a.get(k))[:200]} vs {json.dumps(b.get(k))[:200]}")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
