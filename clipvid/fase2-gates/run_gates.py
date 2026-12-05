#!/usr/bin/env python3
"""ClipVid audit gates — runner SATU perintah (Fase 2).

Jalan:
    python3 run_gates.py --spec specs/nyolong_f1.json
    python3 run_gates.py --spec specs/nyolong_f1.json --gates G1,G2,G3
    python3 run_gates.py --spec specs/nyolong_f1.json --out results/run1

Setiap gerbang: input = file render final + spec JSON; output = PASS/FAIL
+ angka + bukti (bukan sekadar "lolos"). Hasil ditulis ke
<out>/gates_report.json + <out>/gates_report.md, exit code 0 bila
semua gerbang PASS, 1 bila ada yang FAIL.

Gerbang (urutan jalan = urutan audit manual Fase 1):
  G1  SFX sync            (template corr + dekomposisi)
  G2  BGM presence+ducking
  G3  Loudnorm            (ebur128; loudnorm = bukti silang)
  G4  Dominance + A/V offset
  G5  Word audit
  G6  CUT COUNT           (blackdetect)
  G6b Regresi lubang-hitam (dissolve — BARU Fase 2)
  G7  Frame identity      (nearest-probe + penengah referensi)
  G8  VFX presence
  G9  Eye-check           (probe otomatis + contact sheet; mata tetap wajib)
  G10 Outro residue

Catatan performa (Fase 1 §7.8): frame VOD diekstrak sekali dan dipakai
ulang (cache di <out>/frames_src/); frame render selalu diekstrak ulang.
Jangan jalankan dua run gates / render bersamaan di CPU yang sama.
"""
import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from gates import common as C  # noqa: E402
from gates import audio_gates, blackhole_gate, eye_gate  # noqa: E402
from gates import loudnorm_gate, video_gates  # noqa: E402

ALL_GATES = [
    ("G1", audio_gates.gate_sfx),
    ("G2", audio_gates.gate_bgm),
    ("G3", loudnorm_gate.gate_loudnorm),
    ("G4", audio_gates.gate_dominance),
    ("G5", audio_gates.gate_word_audit),
    ("G6", video_gates.gate_cut_count),
    ("G6b", blackhole_gate.gate_blackhole),
    ("G7", video_gates.gate_frame_identity),
    ("G8", video_gates.gate_vfx),
    ("G9", eye_gate.gate_eye_check),
    ("G10", video_gates.gate_outro),
]


def build_ctx(spec, outdir):
    """Konteks bersama: decode audio sekali, kata sekali, workdir."""
    workdir = os.path.join(outdir, "frames")
    os.makedirs(workdir, exist_ok=True)
    ctx = {"spec": spec, "workdir": workdir}
    ctx["f1"] = C.decode_audio(spec["render"])
    # v5_final BOLEH null (klip baru tanpa referensi HyperFrames — pilot
    # Fase 4): gerbang yang memakai v5 (G1 template_r_v5, G4 xcorr,
    # G7 penengah) melewatinya bila None; yang menentukan (dekomposisi,
    # corr0, probe langsung) memakai f1 + raw saja.
    ctx["v5"] = (C.decode_audio(spec["references"]["v5_final"])
                 if spec["references"].get("v5_final") else None)
    ctx["raw"] = C.decode_audio(spec["references"]["v5_raw_dialog"])
    ctx["words"] = C.load_words(spec["words_file"])
    return ctx


def to_jsonable(o):
    """Bersihkan skalar numpy (bool_/integer/floating) dari hasil gerbang
    supaya json.dump tidak gagal — jaring pengaman, bukan pengganti
    float()/bool() eksplisit di tiap gerbang."""
    import numpy as np
    if isinstance(o, dict):
        return {k: to_jsonable(v) for k, v in o.items()}
    if isinstance(o, (list, tuple)):
        return [to_jsonable(v) for v in o]
    if isinstance(o, np.bool_):
        return bool(o)
    if isinstance(o, np.integer):
        return int(o)
    if isinstance(o, np.floating):
        return float(o)
    if isinstance(o, float) and o != o:  # NaN (mis. Pearson r frame hitam)
        return None
    return o


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--spec", required=True, help="spec JSON klip")
    ap.add_argument("--out", default=None,
                    help="direktori hasil (default: results/<nama-spec>-<waktu>)")
    ap.add_argument("--gates", default=None,
                    help="subset gerbang, pisah koma (mis. G1,G2,G3)")
    args = ap.parse_args()

    with open(args.spec) as f:
        spec = json.load(f)
    spec_name = os.path.splitext(os.path.basename(args.spec))[0]
    outdir = args.out or os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "results",
        f"{spec_name}-{time.strftime('%Y%m%d-%H%M%S')}")
    os.makedirs(outdir, exist_ok=True)

    # --- verifikasi input: render harus cocok md5 spec (bila tercantum) ---
    if spec.get("render_md5"):
        actual = C.md5_of(spec["render"])
        if actual != spec["render_md5"]:
            print(f"PERINGATAN: md5 render {actual} != md5 spec "
                  f"{spec['render_md5']} — render BUKAN file yang "
                  "dispesifikasi (hasil tetap diukur, tapi dicatat).")
    # v5_final opsional (klip baru tanpa referensi HyperFrames): hanya
    # vod + v5_raw_dialog yang wajib ada.
    for key in ("v5_raw_dialog", "vod"):
        p = spec["references"][key]
        if not os.path.exists(p):
            print(f"ERROR: referensi hilang: {key} = {p}")
            return 2
    if spec["references"].get("v5_final") and not os.path.exists(
            spec["references"]["v5_final"]):
        print(f"ERROR: referensi hilang: v5_final = "
              f"{spec['references']['v5_final']}")
        return 2
    if not os.path.exists(spec["render"]):
        print(f"ERROR: render hilang: {spec['render']}")
        return 2

    wanted = None
    if args.gates:
        wanted = {g.strip() for g in args.gates.split(",")}
    t0 = time.time()
    ctx = build_ctx(spec, outdir)
    results = []
    for gid, fn in ALL_GATES:
        if wanted and gid not in wanted:
            continue
        t1 = time.time()
        try:
            res = fn(ctx)
        except Exception as e:  # noqa: BLE001 — satu gerbang gagal != suite mati
            import traceback
            traceback.print_exc()
            res = {"id": gid, "name": fn.__name__, "status": "ERROR",
                   "summary": f"exception: {e}", "evidence": {},
                   "checks": [], "notes": []}
        res["elapsed_s"] = round(time.time() - t1, 1)
        results.append(res)
        mark = {"PASS": "PASS", "FAIL": "FAIL", "ERROR": "ERROR"}.get(res["status"], "?")
        print(f"[{mark}] {res['id']} {res['name']} — {res['summary']} "
              f"({res['elapsed_s']}s)")

    n_pass = sum(1 for r in results if r["status"] == "PASS")
    verdict = "PASS" if n_pass == len(results) else "FAIL"
    report = {
        "clip": spec.get("_meta", {}).get("clip", spec_name),
        "spec": os.path.abspath(args.spec),
        "render": spec["render"],
        "render_md5": C.md5_of(spec["render"]),
        "verdict": verdict,
        "gates_pass": n_pass, "gates_total": len(results),
        "elapsed_s": round(time.time() - t0, 1),
        "results": results,
    }
    with open(os.path.join(outdir, "gates_report.json"), "w") as f:
        json.dump(to_jsonable(report), f, indent=2, ensure_ascii=False)
    md = [f"# Hasil gates — {report['clip']}",
          f"**Verdik: {verdict} ({n_pass}/{len(results)} PASS)** — "
          f"{report['elapsed_s']} dtk",
          f"Render: `{spec['render']}` (md5 `{report['render_md5']}`)",
          "",
          "| Gerbang | Hasil | Ringkasan |",
          "|---|---|---|"]
    for r in results:
        md.append(f"| {r['id']} {r['name']} | **{r['status']}** | {r['summary']} |")
    md.append("")
    for r in results:
        md.append(f"## {r['id']} {r['name']} — {r['status']}")
        md.append(f"{r['summary']}")
        for c in r.get("checks", []):
            detail = {k: v for k, v in c.items()
                      if k not in ("name", "ok")}
            md.append(f"- [{'OK' if c.get('ok') else ('—' if c.get('ok') is None else 'FLAG')}] "
                      f"{c['name']}: {detail}")
        for n in r.get("notes", []):
            md.append(f"> {n}")
        md.append("")
    with open(os.path.join(outdir, "gates_report.md"), "w") as f:
        f.write("\n".join(md))
    print(f"\nVERDIK: {verdict} — {n_pass}/{len(results)} PASS "
          f"({report['elapsed_s']} dtk)")
    print(f"Laporan: {outdir}/gates_report.json + gates_report.md")
    return 0 if verdict == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
