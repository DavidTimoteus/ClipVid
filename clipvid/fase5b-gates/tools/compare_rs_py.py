#!/usr/bin/env python3
"""Bandingkan laporan gates RUST vs PYTHON per gerbang (Fase 5b).

Pakai: python3 compare_rs_py.py <report-rust.json> <report-python.json>
       [--gates G2,G3,G5,G6,G6b,G8,G9,G10]

Perbandingan:
- verdict per gerbang HARUS identik (kriteria GO utama).
- tiap angka dalam toleransi §3.1 RENCANA: |ΔLUFS| ≤ 0,01,
  |Δluma| ≤ 0,1, |Δfraksi/lift| ≤ 0,001/0,01, onset ±0 (tidak ada di
  stage 1), hitung berapa angka yang IDENTIK persis vs dalam toleransi.
- `elapsed_s` dibuang (waktu jalan memang beda tiap run).
- Nama outdir di path evidence dinormalisasi (seperti
  compare_gates_reports.py). Path evidence G9 TIDAK dibandingkan
  mentah: Rust memakai ekstraksi gabungan (all_XXXX.png) sementara
  Python per-gerbang (eye_XXXX.png) — yang dibandingkan hanya
  basename contact sheet + jumlah frame + flag human_required.
  Perbedaan layout ini ekspektasi desain, bukan divergensi angka.

Exit 0 bila semua verdict identik + semua angka dalam toleransi,
1 bila ada yang di luar toleransi / verdict berbeda.
"""
import json
import os
import sys

# toleransi §3.1 (+ turunan untuk fraksi/lift yang dibulatkan 3/2 desimal)
# + kunci G5/G2 (Stage 2): delta_frames HARUS identik (±0 frame);
# ratio 2 desimal -> 0.01; gap/voice_rms 4 desimal -> 0.0001.
# + kunci G1/G4/G7 (Stage 3): mean|diff| G7 -> 0.2 (RENCANA §3.1 revisi
# dua-lapis: verdict identik + <=0,2 sementara, karena drift resize
# PIL-vs-crate terukur 0,05-0,2; replikasi PIL Stage 3 menekan drift
# aktual ke <=0,00005 — 0,2 hanya jaring pengaman, bukan target);
# decomp_peak_baseline -> 0,005 (satu-satunya penentu Faaah #3);
# decomp_peak/baseline 4 desimal -> 0,0001.
TOL = {
    "lufs": 0.01,      # value_lufs, input_i, target_offset
    "luma": 0.1,       # full_luma, gameplay_crop_luma, lift? (lift: 0.01)
    "lift": 0.01,
    "frac": 0.001,     # red_frac, gold_frac, green_frac, outro_blue_frac
    "r": 0.001,        # korelasi (template_r_f1, r, decomp_env_r)
    "ratio": 0.01,     # ratio ducking (2 desimal)
    "rms4": 0.0001,    # gap_rms, voice_rms, resid, f1_rms (4 desimal)
    "gain": 0.001,     # mean_gain_*, decomp_gain (3 desimal)
    "lag_ms": 0.1,     # template_lag_ms (1 desimal)
    "exact_int": 0.0,  # delta_frames, count, total, min_count (int)
    "mean_diff": 0.2,  # vs_vod_mean_diff, vs_ref_mean_diff (G7, §3.1 revisi)
    "peak_baseline": 0.005,  # decomp_peak_baseline (G1, penentu Faaah #3)
    "default": 0.001,
}

NUMERIC_KEYS_LUFS = {"value_lufs", "input_i", "input_tp", "target_offset", "value_dbtp"}
NUMERIC_KEYS_LUMA = {"full_luma", "gameplay_crop_luma", "game", "full"}
NUMERIC_KEYS_FRAC = {"red_frac", "gold_frac", "green_frac", "outro_blue_frac"}
NUMERIC_KEYS_LIFT = {"lift"}
NUMERIC_KEYS_R = {"template_r_f1", "r", "decomp_env_r", "template_r_v5",
                  "template_env_r_f1", "template_env_r_v5", "control_r",
                  "vs_vod_r", "vs_ref_r"}
NUMERIC_KEYS_RATIO = {"ratio"}
NUMERIC_KEYS_RMS4 = {"gap_rms", "voice_rms", "decomp_resid_dialog_rms", "f1_dialog_rms",
                     "decomp_peak", "decomp_baseline"}
NUMERIC_KEYS_GAIN = {"mean_gain_gap", "mean_gain_voice", "decomp_gain_raw_to_f1"}
NUMERIC_KEYS_LAG = {"template_lag_ms"}
NUMERIC_KEYS_INT = {"delta_frames", "count", "total", "min_count"}
NUMERIC_KEYS_MEAN_DIFF = {"vs_vod_mean_diff", "vs_ref_mean_diff"}
NUMERIC_KEYS_PEAK_BASELINE = {"decomp_peak_baseline"}


def tol_for(key):
    if key in NUMERIC_KEYS_LUFS:
        return TOL["lufs"]
    if key in NUMERIC_KEYS_LUMA:
        return TOL["luma"]
    if key in NUMERIC_KEYS_FRAC:
        return TOL["frac"]
    if key in NUMERIC_KEYS_LIFT:
        return TOL["lift"]
    if key in NUMERIC_KEYS_R or key.endswith("_r"):
        return TOL["r"]
    if key in NUMERIC_KEYS_RATIO:
        return TOL["ratio"]
    if key in NUMERIC_KEYS_RMS4:
        return TOL["rms4"]
    if key in NUMERIC_KEYS_GAIN:
        return TOL["gain"]
    if key in NUMERIC_KEYS_LAG:
        return TOL["lag_ms"]
    if key in NUMERIC_KEYS_INT:
        return TOL["exact_int"]
    if key in NUMERIC_KEYS_MEAN_DIFF:
        return TOL["mean_diff"]
    if key in NUMERIC_KEYS_PEAK_BASELINE:
        return TOL["peak_baseline"]
    return TOL["default"]


def strip(o, tag=None):
    """Buang `elapsed_s` + normalisasi nama outdir di semua string."""
    if isinstance(o, dict):
        return {k: strip(v, tag) for k, v in o.items() if k != "elapsed_s"}
    if isinstance(o, list):
        return [strip(v, tag) for v in o]
    if isinstance(o, str) and tag:
        s = o.replace(tag, "<OUTDIR>")
        if "<OUTDIR>" in s:
            s = s[s.index("<OUTDIR>"):]
        return s
    return o


def load(path):
    tag = os.path.basename(os.path.dirname(os.path.abspath(path)))
    return strip(json.load(open(path)), tag)


def cmp_numbers(a, b, where, stats):
    """Bandingkan dua nilai JSON (rekursif untuk dict/list angka)."""
    if isinstance(a, bool) or isinstance(b, bool):
        if a is not b:
            stats["bad"].append(f"{where}: {a!r} vs {b!r}")
        return
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        key = where.split(".")[-1]
        tol = tol_for(key)
        d = abs(a - b)
        # +1e-9: selisih dihitung dalam float biner — 46.9-46.8 =
        # 0.10000000000000142, bukan 0.1 persis; tanpa epsilon, beda
        # tepat-satu-langkah-pembulatan (0,1) akan salah dinyatakan gagal.
        if d == 0:
            stats["exact"] += 1
        elif d <= tol + 1e-9:
            stats["within"].append(f"{where}: {a} vs {b} (Δ={d:.4g} ≤ {tol})")
        else:
            stats["bad"].append(f"{where}: {a} vs {b} (Δ={d:.4g} > {tol})")
        return
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a:
                stats["bad"].append(f"{where}.{k}: hilang di Rust")
            elif k not in b:
                stats["bad"].append(f"{where}.{k}: hilang di Python")
            else:
                cmp_numbers(a[k], b[k], f"{where}.{k}", stats)
        return
    if isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            stats["bad"].append(f"{where}: panjang list {len(a)} vs {len(b)}")
            return
        for i, (x, y) in enumerate(zip(a, b)):
            cmp_numbers(x, y, f"{where}[{i}]", stats)
        return
    if a != b:
        stats["bad"].append(f"{where}: {a!r} vs {b!r}")


def cmp_gate(gid, ra, rb, stats):
    """Bandingkan satu gerbang: status + summary + checks + evidence."""
    print(f"\n### {gid} — Rust: {ra.get('status')} | Python: {rb.get('status')}")
    if ra.get("status") != rb.get("status"):
        stats["bad"].append(f"{gid}: status {ra.get('status')} vs {rb.get('status')}")
        print("  VERDICT BERBEDA!")
    else:
        print(f"  verdict identik ({ra.get('status')})")
    if ra.get("summary") != rb.get("summary"):
        stats["bad"].append(f"{gid}: summary {ra.get('summary')!r} vs {rb.get('summary')!r}")
        print(f"  summary BERBEDA:\n    Rust:   {ra.get('summary')}\n    Python: {rb.get('summary')}")
    else:
        print(f"  summary identik: {ra.get('summary')}")
    ca, cb = ra.get("checks", []), rb.get("checks", [])
    if len(ca) != len(cb):
        stats["bad"].append(f"{gid}: jumlah checks {len(ca)} vs {len(cb)}")
        print(f"  jumlah checks BERBEDA: {len(ca)} vs {len(cb)}")
    for i, (x, y) in enumerate(zip(ca, cb)):
        if x.get("name") != y.get("name"):
            stats["bad"].append(f"{gid} check[{i}]: nama {x.get('name')!r} vs {y.get('name')!r}")
        if x.get("ok") != y.get("ok"):
            stats["bad"].append(f"{gid} check[{i}] {x.get('name')}: ok {x.get('ok')} vs {y.get('ok')}")
        for k in sorted(set(x) | set(y)):
            if k in ("name", "ok"):
                continue
            cmp_numbers(x.get(k), y.get(k), f"{gid}.{x.get('name')}.{k}", stats)
    # evidence — kecuali G9 (layout path ekstraksi beda by design)
    if gid == "G9":
        ea, eb = ra.get("evidence", {}), rb.get("evidence", {})
        sa = os.path.basename(ea.get("contact_sheet", ""))
        sb = os.path.basename(eb.get("contact_sheet", ""))
        if sa != sb:
            stats["bad"].append(f"G9: contact sheet {sa} vs {sb}")
        elif len(ea.get("frames", [])) != len(eb.get("frames", [])):
            stats["bad"].append(
                f"G9: jumlah frame evidence {len(ea.get('frames', []))} vs {len(eb.get('frames', []))}")
        elif ea.get("eye_check_human_required") != eb.get("eye_check_human_required"):
            stats["bad"].append("G9: eye_check_human_required berbeda")
        else:
            print(f"  evidence G9 cocok (sheet {sa}, {len(ea.get('frames', []))} frame, human_required={ea.get('eye_check_human_required')})")
    else:
        cmp_numbers(ra.get("evidence", {}), rb.get("evidence", {}), f"{gid}.evidence", stats)
    if ra.get("notes") != rb.get("notes"):
        stats["bad"].append(f"{gid}: notes berbeda")
        print(f"  notes BERBEDA:\n    Rust:   {ra.get('notes')}\n    Python: {rb.get('notes')}")
    else:
        print("  notes identik")


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    gates_filter = None
    if "--gates" in sys.argv:
        i = sys.argv.index("--gates")
        gates_filter = set(sys.argv[i + 1].split(","))
    a = load(sys.argv[1])  # Rust
    b = load(sys.argv[2])  # Python
    print(f"Rust:   {sys.argv[1]}")
    print(f"  verdict={a.get('verdict')} {a.get('gates_pass')}/{a.get('gates_total')} render_md5={a.get('render_md5')}")
    print(f"Python: {sys.argv[2]}")
    print(f"  verdict={b.get('verdict')} {b.get('gates_pass')}/{b.get('gates_total')} render_md5={b.get('render_md5')}")
    stats = {"exact": 0, "within": [], "bad": []}
    if a.get("render_md5") != b.get("render_md5"):
        stats["bad"].append(f"render_md5 {a.get('render_md5')} vs {b.get('render_md5')}")
    ra = {r["id"]: r for r in a.get("results", [])}
    rb = {r["id"]: r for r in b.get("results", [])}
    for gid in sorted(set(ra) | set(rb)):
        if gates_filter and gid not in gates_filter:
            continue
        if gid not in ra:
            stats["bad"].append(f"{gid}: hilang di laporan Rust")
            continue
        if gid not in rb:
            stats["bad"].append(f"{gid}: hilang di laporan Python")
            continue
        cmp_gate(gid, ra[gid], rb[gid], stats)
    print("\n================ RINGKASAN ================")
    print(f"angka IDENTIK persis : {stats['exact']}")
    print(f"angka dalam toleransi: {len(stats['within'])}")
    for w in stats["within"]:
        print(f"  ~ {w}")
    print(f"PERBEDAAN DI LUAR TOLERANSI / verdict: {len(stats['bad'])}")
    for x in stats["bad"]:
        print(f"  ✗ {x}")
    if stats["bad"]:
        print("HASIL: TIDAK PARITY")
        return 1
    if stats["within"]:
        # JANGAN klaim "bit-identik" bila ada satu pun angka yang hanya
        # dalam toleransi (pelajaran Stage 1 — koreksi koordinator).
        print("HASIL: PARITY LOLOS (verdict identik + semua angka identik/dalam toleransi)")
        print(f"CATATAN: {len(stats['within'])} angka HANYA-dalam-toleransi (bukan bit-identik) — lihat daftar di atas")
        return 0
    print("HASIL: PARITY BIT-IDENTIK (verdict identik + semua angka identik persis)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
