#!/usr/bin/env python3
"""Rust-anything parity harness (roadmap §5.4) — bukti paritas engine Rust
(`clip`) vs produksi fase5e, dengan kriteria yang SAMA dengan
work/parity/FRAME_PARITY.md dan work/parity/GATES_PARITY.md.

Kriteria (AMBANG TIDAK BOLEH DILUONGGARKAN — lihat README di samping):
  FRAME  : frame checkpoint pixel-identik (md5 PNG) ATAU PSNR >= 45 dB
           per frame. md5 mentah full-video TIDAK dipakai sebagai kriteria
           lolos/gagal: render x264 tidak bit-deterministik antar-run
           (FRAME_PARITY.md §Determinisme: 56/1014 frame beda, PSNR 51 dB
           = noise kuantisasi, konten identik). framemd5 penuh hanya info.
  GATES  : `clip gates` 11/11 PASS + laporan kanonik IDENTIK vs referensi
           5e (strip volatil, via work/parity/compare_reports.py).
           Dua selisih kosmetik TERDOKUMENTASI di GATES_PARITY.md boleh
           lolos sebagai COSMETIC-ONLY: (1) nama file evidence G9
           `all_NNNN` vs `eye_NNNN`; (2) pembulatan float 1e-4
           (mis. G1 decomp_peak 0,2735 vs 0,2736). Selain itu = FAIL.
  AUDIO  : mean loudness (volumedetect) IDENTIK (±0,1 dB). Max loudness
           BOLEH beda bila konsisten dengan Fix A ceiling limiter -4,5 dBFS
           (ws max <= -4,4 dBFS dan ws max < ref max) — pengecualian ini
           disengaja dan didokumentasikan, BUKAN celah: md5 audio
           ter-decode memang beda karena limiter (FRAME_PARITY.md).

Mode:
  light (default) : gates + bandingkan render yang SUDAH ADA
                    (work/parity/<klip>_ws.mp4 vs fase5e/out/*). TANPA render.
  full            : light + satu render penuh via `clip render`. Render
                    HANYA jalan bila preflight RAM lolos (MemAvailable
                    >= 4066 MB, aturan P-7). Bila preflight menolak, render
                    dicatat SKIPPED (bukan FAIL) dan artefak yang ada yang
                    dibandingkan.

Harness ini HANYA memanggil + membandingkan. Ia TIDAK mengubah logika
gates/render, TIDAK menyentuh folder fase* (read-only), TIDAK menghapus
atau menimpa work/parity/*.mp4 yang ada.

Penggunaan:
  python3 scripts/parity_harness.py nyolong [--mode light|full]
  python3 scripts/parity_harness.py nenek  [--mode light|full]
  python3 scripts/parity_harness.py --list
  python3 scripts/parity_harness.py nyolong --mode full --out-dir work/parity/harness_runs/nyolong_manual
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys
import time
from datetime import datetime, timedelta, timezone
from pathlib import Path

WIB = timezone(timedelta(hours=7))

ROOT = Path(__file__).resolve().parent.parent
CLIP = ROOT / "target" / "release" / "clip"
COMPARE_SCRIPT = ROOT / "work" / "parity" / "compare_reports.py"
RUNS_DIR = ROOT / "work" / "parity" / "harness_runs"

GATES_NATIVE = "G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10"
PSNR_MIN_DB = 45.0
MEAN_TOL_DB = 0.1
MAX_TOL_DB = 0.1
FIX_A_CEILING_DBFS = -4.5
RENDER_MIN_MEM_MB = 4066  # preflight P-7
CHECKPOINT_STEP = 100     # tiap 100 frame + frame terakhir

CLIPS = {
    "nyolong": {
        "clip_spec": "fase5e/work/nyolong_5e_clip.json",
        "media_dir": "crates/clipvid-spec/examples/nyolong/media",
        "gates_spec": "fase5e/nyolong_5e.json",
        "ref_mp4": "fase5e/out/nyolong_5e.mp4",
        "ws_mp4": "work/parity/nyolong_ws.mp4",
        "ref_gates_report": "fase5e/work/gates_nyolong_5e/gates_report.json",
        "frames": 1014,
    },
    "nenek": {
        "clip_spec": "fase5e/work/nenek_v2_5e_clip.json",
        "media_dir": "fase4-pilot/pilot/media",
        "gates_spec": "fase5e/nenek_v2_5e.json",
        "ref_mp4": "fase5e/out/nenek_horor_v2_5e.mp4",
        "ws_mp4": "work/parity/nenek_ws.mp4",
        "ref_gates_report": "fase5e/work/gates_nenek_5e/gates_report.json",
        "frames": 1458,
    },
}


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def md5_file(p: Path) -> str:
    h = hashlib.md5()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def mem_available_mb() -> int:
    m = re.search(r"MemAvailable:\s+(\d+)\s+kB", Path("/proc/meminfo").read_text())
    return int(m.group(1)) // 1024 if m else -1


def run(cmd, timeout=None):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)


def ffprobe_frames(mp4: Path) -> int:
    r = run(["ffprobe", "-v", "error", "-select_streams", "v:0",
             "-show_entries", "stream=nb_frames",
             "-of", "csv=p=0", str(mp4)])
    try:
        return int(r.stdout.strip().split(",")[-1])
    except (ValueError, IndexError):
        return -1


def framemd5(mp4: Path) -> str:
    """Hash framemd5 stream VIDEO saja (-map 0:v). Tanpa -map, output ikut
    memuat checksum paket AUDIO — dan audio memang beda karena Fix A,
    sehingga hash gabungan selalu beda walau semua frame video identik."""
    r = subprocess.run(["ffmpeg", "-v", "error", "-i", str(mp4),
                        "-map", "0:v", "-f", "framemd5", "-"],
                       capture_output=True, text=True)
    return hashlib.md5(r.stdout.encode()).hexdigest() if r.returncode == 0 else "ERROR"


def extract_checkpoints(mp4: Path, frames: list[int], outdir: Path) -> dict[int, Path]:
    """Satu invokasi ffmpeg select untuk semua checkpoint (cepat)."""
    outdir.mkdir(parents=True, exist_ok=True)
    sel = "+".join(f"eq(n\\,{n})" for n in frames)
    r = run(["ffmpeg", "-v", "error", "-i", str(mp4), "-vf",
             f"select='{sel}'", "-vsync", "0",
             str(outdir / "f_%04d.png")])
    if r.returncode != 0:
        raise RuntimeError(f"ekstrak frame gagal {mp4}: {r.stderr[-500:]}")
    files = sorted(outdir.glob("f_*.png"))
    if len(files) != len(frames):
        raise RuntimeError(f"ekstrak frame {mp4}: dapat {len(files)} dari {len(frames)}")
    return {n: f for n, f in zip(frames, files)}


def psnr_db(a: Path, b: Path) -> float:
    r = run(["ffmpeg", "-v", "info", "-i", str(a), "-i", str(b),
             "-lavfi", "psnr", "-f", "null", "-"])
    m = re.search(r"psnr_avg:\s*([0-9.]+|inf)", r.stderr)
    if not m:
        raise RuntimeError(f"psnr gagal {a} vs {b}: {r.stderr[-300:]}")
    return float("inf") if m.group(1) == "inf" else float(m.group(1))


def check_frames(ref_mp4: Path, ws_mp4: Path, total: int, workdir: Path) -> dict:
    frames = list(range(0, total, CHECKPOINT_STEP))
    if frames[-1] != total - 1:
        frames.append(total - 1)
    ref_png = extract_checkpoints(ref_mp4, frames, workdir / "frames_ref")
    ws_png = extract_checkpoints(ws_mp4, frames, workdir / "frames_ws")
    per_frame, n_identical, worst_psnr = [], 0, float("inf")
    for n in frames:
        a, b = ref_png[n], ws_png[n]
        if md5_file(a) == md5_file(b):
            n_identical += 1
            per_frame.append({"frame": n, "md5_identical": True, "psnr_db": None})
        else:
            p = psnr_db(a, b)
            worst_psnr = min(worst_psnr, p)
            per_frame.append({"frame": n, "md5_identical": False, "psnr_db": p})
    bad = [f for f in per_frame if not f["md5_identical"]
           and (f["psnr_db"] is None or f["psnr_db"] < PSNR_MIN_DB)]
    passed = not bad
    return {
        "verdict": "PASS" if passed else "FAIL",
        "checkpoints": len(frames),
        "md5_identical": n_identical,
        "psnr_min_db": None if n_identical == len(frames) else worst_psnr,
        "psnr_threshold_db": PSNR_MIN_DB,
        "frames_below_psnr_threshold": [f["frame"] for f in bad],
        "per_frame": per_frame,
        "framemd5_full_video": {
            "ref": framemd5(ref_mp4), "ws": framemd5(ws_mp4),
            "note": "INFO ONLY — bukan kriteria lolos/gagal (noise kuantisasi x264 antar-run)",
        },
    }


def _round_floats(v):
    # (dipakai hanya sebagai fallback tampilan; perbandingan kosmetik
    # memakai _tolerant_equal di bawah — pembulatan 4dp TIDAK cukup:
    # 0,2735 vs 0,2736 tetap beda setelah dibulatkan.)
    if isinstance(v, float):
        return round(v, 4)
    if isinstance(v, dict):
        return {k: _round_floats(x) for k, x in v.items()}
    if isinstance(v, list):
        return [_round_floats(x) for x in v]
    return v


FLOAT_TOL = 1e-4  # selisih pembulatan float terdokumentasi (GATES_PARITY.md)


def _tolerant_equal(a, b, tol=FLOAT_TOL) -> bool:
    """Deep-compare dengan toleransi float: dua float dianggap sama bila
    |a-b| <= 1e-4. Selain float: sama persis (dict/list rekursif)."""
    if isinstance(a, float) and isinstance(b, float):
        return abs(a - b) <= tol
    if isinstance(a, bool) or isinstance(b, bool):
        return a is b
    if isinstance(a, dict) and isinstance(b, dict):
        return set(a) == set(b) and all(
            _tolerant_equal(a[k], b[k], tol) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(
            _tolerant_equal(x, y, tol) for x, y in zip(a, b))
    return a == b


def _normalize_g9_names(v):
    """G9 evidence.frames: all_NNNN (native) vs eye_NNNN (5e) = nama saja.
    Normalisasi ke indeks urutan supaya perbandingan menilai ISI probe."""
    if isinstance(v, dict):
        out = {}
        for k, x in v.items():
            if k == "frames" and isinstance(x, list) and all(
                    isinstance(s, str) for s in x):
                out[k] = [f"frame_{i:04d}"
                          for i, s in enumerate(x)
                          if re.match(r"(all|eye)_\d+", Path(s).name)]
                if len(out[k]) != len(x):
                    out[k] = [_normalize_g9_names(s) for s in x]
            else:
                out[k] = _normalize_g9_names(x)
        return out
    if isinstance(v, list):
        return [_normalize_g9_names(x) for x in v]
    return v


def _strip_volatile(v):
    if isinstance(v, dict):
        v.pop("elapsed_s", None)
        v.pop("margin", None)
        v.pop("margin_band", None)
        for x in v.values():
            _strip_volatile(x)
    elif isinstance(v, list):
        for x in v:
            _strip_volatile(x)


def _normalize_outdir(v, tag):
    if isinstance(v, str):
        if tag in v:
            s = v.replace(tag, "<OUTDIR>")
            pos = s.find("<OUTDIR>")
            return s[pos:] if pos >= 0 else s
        return v
    if isinstance(v, dict):
        return {k: _normalize_outdir(x, tag) for k, x in v.items()}
    if isinstance(v, list):
        return [_normalize_outdir(x, tag) for x in v]
    return v


def _canonical(a_path: Path, b_path: Path):
    a = json.loads(a_path.read_text())
    b = json.loads(b_path.read_text())
    _strip_volatile(a)
    _strip_volatile(b)
    ta, tb = a_path.parent.name, b_path.parent.name
    if ta:
        a = _normalize_outdir(a, ta)
    if tb:
        b = _normalize_outdir(b, tb)
    return a, b


def check_gates(spec: Path, ref_report: Path, outdir: Path) -> dict:
    t0 = time.time()
    r = run([str(CLIP), "gates", "--spec", str(spec), "--out", str(outdir),
             "--gates-native", GATES_NATIVE], timeout=1800)
    elapsed = round(time.time() - t0, 1)
    report_path = outdir / "gates_report.json"
    res = {"command_exit": r.returncode, "elapsed_s": elapsed,
           "log_tail": (r.stdout + r.stderr)[-800:]}
    if r.returncode != 0 or not report_path.exists():
        res.update({"verdict": "FAIL", "reason": "clip gates gagal / laporan tidak ada"})
        return res
    rep = json.loads(report_path.read_text())
    results = {x.get("id"): x for x in rep.get("results", [])}
    passed = rep.get("verdict") == "PASS" and rep.get("gates_pass") == 11 \
        and rep.get("gates_total") == 11 \
        and all(x.get("status") == "PASS" for x in results.values())
    res.update({
        "verdict": "PASS" if passed else "FAIL",
        "gates_pass": rep.get("gates_pass"), "gates_total": rep.get("gates_total"),
        "render_md5": rep.get("render_md5"),
        "ref_render_md5": json.loads(ref_report.read_text()).get("render_md5"),
        "report": str(report_path),
    })
    # Bandingkan laporan kanonik vs referensi 5e (replika compare_reports.py).
    a, b = _canonical(report_path, ref_report)
    if a == b:
        res["compare"] = {"verdict": "IDENTIK", "cosmetic_only": False}
    else:
        a2 = _normalize_g9_names(json.loads(json.dumps(a)))
        b2 = _normalize_g9_names(json.loads(json.dumps(b)))
        if _tolerant_equal(a2, b2):
            res["compare"] = {
                "verdict": "COSMETIC-ONLY",
                "cosmetic_only": True,
                "note": ("Hanya 2 selisih terdokumentasi GATES_PARITY.md: "
                         "nama file evidence G9 all_ vs eye_ + pembulatan "
                         "float 1e-4 (mis. G1 decomp_peak). Pengukuran sama."),
            }
        else:
            diffs = []
            ar = {x.get("id"): x for x in a.get("results", [])}
            br = {x.get("id"): x for x in b.get("results", [])}
            for gid in sorted(set(ar) | set(br)):
                if ar.get(gid) != br.get(gid):
                    diffs.append(gid)
            res["compare"] = {"verdict": "BERBEDA", "cosmetic_only": False,
                              "gates_differing": diffs}
            res["verdict"] = "FAIL"
    if res["verdict"] == "PASS" and res.get("compare", {}).get("verdict") == "BERBEDA":
        res["verdict"] = "FAIL"
    return res


def volumedetect(mp4: Path) -> dict:
    r = run(["ffmpeg", "-i", str(mp4), "-vn", "-af", "volumedetect",
             "-f", "null", "-"])
    m = re.search(r"mean_volume:\s*(-?[0-9.]+) dB", r.stderr)
    x = re.search(r"max_volume:\s*(-?[0-9.]+) dB", r.stderr)
    if not m or not x:
        raise RuntimeError(f"volumedetect gagal {mp4}: {r.stderr[-300:]}")
    return {"mean_db": float(m.group(1)), "max_db": float(x.group(1))}


def check_audio(ref_mp4: Path, ws_mp4: Path) -> dict:
    ref = volumedetect(ref_mp4)
    ws = volumedetect(ws_mp4)
    dmean = abs(ws["mean_db"] - ref["mean_db"])
    dmax = abs(ws["max_db"] - ref["max_db"])
    mean_ok = dmean <= MEAN_TOL_DB
    if dmax <= MAX_TOL_DB:
        max_note, max_ok = "identik", True
    elif ws["max_db"] <= FIX_A_CEILING_DBFS + 0.1 and ws["max_db"] < ref["max_db"]:
        max_ok = True
        max_note = ("beda dijelaskan Fix A: ws max tepat di ceiling limiter "
                    "-4,5 dBFS — BUKAN regresi (FRAME_PARITY.md)")
    else:
        max_ok, max_note = False, "max beda di luar toleransi dan bukan Fix A"
    passed = mean_ok and max_ok
    return {
        "verdict": "PASS" if passed else "FAIL",
        "ref": ref, "ws": ws,
        "mean_diff_db": round(dmean, 2), "max_diff_db": round(dmax, 2),
        "mean_ok": mean_ok, "max_ok": max_ok, "max_note": max_note,
        "note": ("md5 audio ter-decode memang beda karena Fix A — bukan "
                 "kriteria; kriteria audio = loudness volumedetect."),
    }


def do_render(cfg: dict, out_mp4: Path) -> dict:
    mem = mem_available_mb()
    if mem < RENDER_MIN_MEM_MB:
        return {"status": "SKIPPED", "reason": "preflight",
                "mem_available_mb": mem, "mem_required_mb": RENDER_MIN_MEM_MB,
                "note": ("Preflight P-7 menolak render: MemAvailable "
                         f"{mem} MB < {RENDER_MIN_MEM_MB} MB. Bukan gagal — "
                         "bandingkan artefak yang ada.")}
    t0 = time.time()
    r = run([str(CLIP), "--spec", cfg["clip_spec"], "--media-dir", cfg["media_dir"],
             "render", "-o", str(out_mp4)], timeout=1800)
    return {"status": "RENDERED" if r.returncode == 0 else "FAILED",
            "exit": r.returncode, "elapsed_s": round(time.time() - t0, 1),
            "mem_available_mb": mem,
            "log_tail": (r.stdout + r.stderr)[-800:]}


def main() -> int:
    ap = argparse.ArgumentParser(description="ClipVid rust-anything parity harness (§5.4)")
    ap.add_argument("clip", nargs="?", choices=list(CLIPS) + ["--list"],
                    help="nama klip (nyolong / nenek)")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--mode", choices=["light", "full"], default="light")
    ap.add_argument("--out-dir", default=None)
    args = ap.parse_args()
    if args.list or args.clip == "--list":
        for name, c in CLIPS.items():
            print(f"{name}: {c['frames']} frame, ref={c['ref_mp4']}")
        return 0
    name = args.clip
    cfg = CLIPS[name]
    stamp = datetime.now(WIB).strftime("%Y%m%d-%H%M%S")
    outdir = Path(args.out_dir) if args.out_dir else RUNS_DIR / f"{name}_{stamp}"
    outdir.mkdir(parents=True, exist_ok=True)
    ref_mp4, ws_mp4 = ROOT / cfg["ref_mp4"], ROOT / cfg["ws_mp4"]

    # --- preflight berkas (fase* read-only: hanya baca, tidak pernah tulis)
    missing = [k for k, v in cfg.items()
               if k in ("clip_spec", "gates_spec", "ref_mp4", "ws_mp4",
                        "ref_gates_report") and not (ROOT / v).exists()]
    report = {
        "harness": "rust-anything parity harness (§5.4)",
        "clip": name, "mode": args.mode, "timestamp": stamp,
        "binary": str(CLIP), "binary_md5": md5_file(CLIP) if CLIP.exists() else None,
        "spec_sha256": sha256_file(ROOT / cfg["clip_spec"]),
        "mem_available_mb": mem_available_mb(),
        "out_dir": str(outdir),
    }
    if missing:
        report["verdict"] = "FAIL"
        report["error"] = f"berkas hilang: {missing}"
        write_report(outdir, report)
        print(f"FAIL: berkas hilang {missing}")
        return 1

    # --- render (hanya mode full; preflight RAM bisa menolak -> SKIPPED)
    render = {"status": "NOT-REQUESTED", "note": "mode light: tanpa re-render"}
    compare_mp4 = ws_mp4
    if args.mode == "full":
        render = do_render(cfg, outdir / f"{name}_ws_rerender.mp4")
        if render["status"] == "RENDERED":
            compare_mp4 = outdir / f"{name}_ws_rerender.mp4"
    report["render"] = render

    # --- frame (checkpoint + framemd5 info)
    total = ffprobe_frames(ref_mp4)
    if total <= 0:
        total = cfg["frames"]
    report["frames"] = check_frames(ref_mp4, compare_mp4, total, outdir)
    report["frames"]["total_frames"] = total
    report["frames"]["compared_mp4"] = str(compare_mp4)

    # --- gates
    report["gates"] = check_gates(ROOT / cfg["gates_spec"],
                                  ROOT / cfg["ref_gates_report"],
                                  outdir / "gates")

    # --- audio
    report["audio"] = check_audio(ref_mp4, compare_mp4)

    crit = [report["frames"]["verdict"], report["gates"]["verdict"],
            report["audio"]["verdict"]]
    report["verdict"] = "PASS" if all(v == "PASS" for v in crit) else "FAIL"
    write_report(outdir, report)

    print(f"== parity {name} [{args.mode}] -> {report['verdict']} ==")
    print(f"  render : {render['status']}"
          + (f" ({render.get('reason', '')})" if render['status'] == 'SKIPPED' else ""))
    f = report["frames"]
    print(f"  frames : {f['verdict']} — {f['md5_identical']}/{f['checkpoints']} checkpoint "
          f"md5-identik" + (f", PSNR min {f['psnr_min_db']} dB" if f['psnr_min_db'] is not None else "")
          + f" | framemd5 ref={f['framemd5_full_video']['ref'][:12]}… ws={f['framemd5_full_video']['ws'][:12]}… (info)")
    g = report["gates"]
    print(f"  gates  : {g['verdict']} — {g.get('gates_pass')}/{g.get('gates_total')} PASS, "
          f"compare={g.get('compare', {}).get('verdict')}")
    a = report["audio"]
    print(f"  audio  : {a['verdict']} — mean ref {a['ref']['mean_db']} dB vs ws "
          f"{a['ws']['mean_db']} dB (Δ{a['mean_diff_db']}); max ref {a['ref']['max_db']} "
          f"dB vs ws {a['ws']['max_db']} dB (Δ{a['max_diff_db']}) — {a['max_note']}")
    print(f"  laporan: {outdir / 'parity_report.json'}")
    return 0 if report["verdict"] == "PASS" else 1


def write_report(outdir: Path, report: dict):
    (outdir / "parity_report.json").write_text(
        json.dumps(report, indent=2, ensure_ascii=False))
    f, g, a = report.get("frames", {}), report.get("gates", {}), report.get("audio", {})
    md = f"""# Laporan paritas — {report['clip']} ({report['mode']})

- Waktu: {report['timestamp']} WIB · Binary: `{report['binary_md5']}` · Mode: {report['mode']}
- **VERDICT: {report['verdict']}**
- Render: {report['render']['status']}{" — " + report['render'].get('note', '') if report['render']['status'] == 'SKIPPED' else ''}

## Frame — {f.get('verdict', '?')}
- Checkpoint: {f.get('md5_identical', '?')}/{f.get('checkpoints', '?')} md5-identik
- PSNR min (frame non-identik): {f.get('psnr_min_db') if f.get('psnr_min_db') is not None else '— (semua checkpoint md5-identik, PSNR tidak diperlukan)'} (ambang {PSNR_MIN_DB} dB)
- framemd5 penuh (info): ref `{str(f.get('framemd5_full_video', {}).get('ref', ''))[:16]}…` vs ws `{str(f.get('framemd5_full_video', {}).get('ws', ''))[:16]}…`

## Gates — {g.get('verdict', '?')}
- {g.get('gates_pass', '?')}/{g.get('gates_total', '?')} PASS · compare laporan: {g.get('compare', {}).get('verdict', '?')}
- render_md5: `{g.get('render_md5')}` (ref 5e: `{g.get('ref_render_md5')}`)

## Audio — {a.get('verdict', '?')}
- mean: ref {a.get('ref', {}).get('mean_db')} dB vs ws {a.get('ws', {}).get('mean_db')} dB (Δ{a.get('mean_diff_db')} dB)
- max: ref {a.get('ref', {}).get('max_db')} dB vs ws {a.get('ws', {}).get('max_db')} dB (Δ{a.get('max_diff_db')} dB) — {a.get('max_note', '')}
"""
    (outdir / "parity_report.md").write_text(md)


if __name__ == "__main__":
    sys.exit(main())
