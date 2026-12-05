#!/usr/bin/env python3
"""ClipVid gate G3 — Loudnorm (port Fase 1, digerakkan spec).

Kriteria PASS:
- Integrated loudness dari ebur128 independen (BS.1770 murni):
  -14 LUFS ± tol spec.
- True peak dari loudnorm single-pass `input_tp` (TP ≤ max_tp spec).
  Alasan: ringkasan ebur128 di ffmpeg 8.1.2 TIDAK mencetak true peak
  (hanya Integrated + LRA) — TP -4,52 di LAPORAN_FASE1 §5.3 juga
  berasal dari loudnorm (ln_f1d.log), bukan dari ebur128. loudnorm
  input_i dilaporkan sebagai bukti silang vs ebur128 integrated
  (Fase 0: loudnorm single-pass pernah outlier, input_i -12,68
  padahal ebur128 -14,0 — selisih besar dicatat, bukan penentu gagal).
"""
from . import common as C


def gate_loudnorm(ctx):
    spec = ctx["spec"]
    ln = spec["loudnorm"]
    eb = C.ebur128(spec["render"])
    lnm = C.loudnorm_measure(spec["render"])
    checks = []
    notes = []
    if eb is None and lnm is None:
        return {"id": "G3", "name": "Loudnorm", "status": "FAIL",
                "summary": "ebur128 + loudnorm gagal di-parse",
                "evidence": {}, "checks": [],
                "notes": ["ffmpeg -af ebur128 / loudnorm tidak "
                          "menghasilkan ringkasan."]}
    integ = (eb or {}).get("integrated")
    lra = (eb or {}).get("lra")
    tp = (lnm or {}).get("input_tp")
    ok_i = integ is not None and abs(integ - ln["target_lufs"]) <= ln["tol"]
    ok_tp = tp is not None and tp <= ln["max_tp"]
    checks.append({"name": "Integrated loudness (ebur128)",
                   "ok": ok_i, "value_lufs": integ,
                   "target": ln["target_lufs"], "tol": ln["tol"]})
    checks.append({"name": "True peak (loudnorm input_tp)",
                   "ok": ok_tp, "value_dbtp": tp, "max": ln["max_tp"]})
    if lra is not None:
        checks.append({"name": "Loudness range (ebur128)",
                       "ok": None, "value_lu": round(lra, 2)})
    if lnm is not None:
        checks.append({"name": "loudnorm single-pass (bukti silang)",
                       "ok": None,
                       "input_i": lnm["input_i"],
                       "input_tp": lnm["input_tp"],
                       "input_lra": lnm["input_lra"],
                       "target_offset": lnm["target_offset"]})
        if integ is not None and abs(lnm["input_i"] - integ) > 0.5:
            notes.append(f"PERHATIAN: loudnorm input_i {lnm['input_i']} "
                         f"berbeda {abs(lnm['input_i'] - integ):.2f} LU dari "
                         f"ebur128 {integ} — seperti outlier Fase 0; "
                         "yang menentukan tetap ebur128.")
    notes.append("Kalibrasi master gain fframes tidak 1:1 (limiter -1 dBFS "
                 "memangkas ~1,9 dB di gain 0) — selisih 0,3 LU dari "
                 "target masih di dalam toleransi, tidak dikejar.")
    ok = ok_i and ok_tp
    return {
        "id": "G3", "name": "Loudnorm",
        "status": "PASS" if ok else "FAIL",
        "summary": f"ebur128 {integ} LUFS, TP {tp} dBTP "
                   f"(target {ln['target_lufs']} ±{ln['tol']}, TP ≤ {ln['max_tp']})",
        "evidence": {"ebur128": eb, "loudnorm_single_pass": lnm},
        "checks": checks,
        "notes": notes,
    }
