#!/usr/bin/env python3
"""ClipVid gates video — G6, G7, G8, G10 (port Fase 1, digerakkan spec).

- G6 CUT COUNT: blackdetect default (d=0.1, -an) — 0 segmen hitam.
- G7 Frame identity: nearest-probe vs VOD, crop gameplay; kriteria
  mean|diff| < max_diff. Bila probe vs VOD gagal TAPI F1-vs-referensi
  < max_diff DAN korelasi vs VOD rendah (probe tidak andal — mis.
  sticker menutupi crop), penengah referensi yang menentukan.
  (Fase 1: clip 700 — v5-vs-VOD 11,27 r=-0,027, v5 SENDIRI gagal di
  situ; F1-vs-v5 4,67 r=0,887.)
- G8 VFX presence: pixel check di frame final asli (sticker merah,
  cash-pop emas, badge hijau, gold flash luma lift).
- G10 Outro residue: biru outro HARUS 0 sebelum outro_start dan ADA
  sesudahnya. Frame 780 TIDAK dicek — outro fade-in dari hitam, v5
  f780 juga 0,000 (kriteria lama salah).
"""
import os

import numpy as np
from PIL import Image

from . import common as C


def _probe_luma_diff(fin_path, src_path, crop_f, crop_s, resize):
    from PIL import Image
    fimg = np.asarray(Image.open(fin_path).convert("L"), dtype=float)
    simg = np.asarray(Image.open(src_path).convert("L"), dtype=float)
    fy0, fy1, fx0, fx1 = crop_f
    sy0, sy1, sx0, sx1 = crop_s
    fr = fimg[fy0:fy1, fx0:fx1]
    sr = np.asarray(
        Image.fromarray(simg[sy0:sy1, sx0:sx1].astype(np.uint8))
        .resize((resize[0], resize[1]), Image.LANCZOS), dtype=float)
    d = float(np.abs(fr - sr).mean())
    r = float(np.corrcoef(fr.ravel(), sr.ravel())[0, 1])
    return d, r


def gate_cut_count(ctx):
    spec = ctx["spec"]
    segs = C.blackdetect(spec["render"])
    ok = len(segs) == 0
    return {
        "id": "G6", "name": "CUT COUNT",
        "status": "PASS" if ok else "FAIL",
        "summary": f"{len(segs)} segmen hitam (blackdetect default)",
        "evidence": {"black_segments": segs},
        "checks": [{"name": "segmen hitam", "ok": ok, "count": len(segs)}],
        "notes": ["blackdetect=d=0.1 default + -an (pic_th BUKAN ambang "
                  "piksel — pelajaran 1 Des)."],
    }


def gate_frame_identity(ctx):
    spec = ctx["spec"]
    workdir = ctx["workdir"]
    segs = spec["segments"]  # [clip_start, clip_end, vod_start_s]
    probe = spec["probes"]

    def clip_to_vod(clip):
        for cs, ce, vs in segs:
            if cs <= clip < ce:
                return vs + (clip - cs) / 60.0

    points = probe["points"]
    vod_idxs = [int(round(clip_to_vod(c) * 60)) for c in points]
    # Frame VOD: pakai cache Fase 1 (src_01/02/03.png) bila ada —
    # ekstraksi ulang dari VOD 3,1 GB butuh ~15-30 menit. Bila cache
    # tidak ada, ekstrak sekali + pakai ulang (cache=True).
    legacy = spec.get("src_frame_cache")
    src = None
    if legacy:
        cands = [os.path.join(legacy["dir"],
                              legacy["pattern"].format(i + 1))
                 for i in range(len(points))]
        if all(os.path.exists(p) for p in cands):
            src = {vod_idxs[i]: cands[i] for i in range(len(points))}
    if src is None:
        src = C.extract_frames(spec["references"]["vod"], vod_idxs, "src",
                               workdir, cache=True)
    # Frame render: SELALU diekstrak ulang. Frame referensi (v5_final)
    # BOLEH tidak ada (klip baru tanpa referensi HyperFrames) — penengah
    # referensi dinonaktifkan, yang menentukan hanya probe langsung vs VOD.
    fin = C.extract_frames(spec["render"], points, "fin", workdir)
    ref = None
    if spec["references"].get("v5_final"):
        ref = C.extract_frames(spec["references"]["v5_final"], points, "v5",
                               workdir)
    checks = []
    n_ok = 0
    for i, clip in enumerate(points):
        d, r = _probe_luma_diff(fin[clip], src[vod_idxs[i]],
                                probe["crop_final"], probe["crop_src"],
                                probe["resize"])
        if ref is not None:
            dv, rv = _probe_luma_diff(fin[clip], ref[clip],
                                      probe["crop_final"], probe["crop_final"],
                                      probe["resize"])
        else:
            dv, rv = None, None
        # Aturan penengah: probe vs VOD lolos langsung, ATAU (F1-vs-ref
        # lolos DAN probe vs VOD tidak andal — r rendah). Tanpa referensi,
        # penengah tidak ada (arbiter False).
        direct = d < probe["max_diff"]
        arbiter = (ref is not None and dv < probe["max_diff"]
                   and r < probe["arbiter_max_r"])
        ok = direct or arbiter
        n_ok += bool(ok)
        checks.append({
            "name": f"clip {clip} (VOD {clip_to_vod(clip):.2f})",
            "ok": ok,
            "vs_vod_mean_diff": round(d, 2), "vs_vod_r": round(r, 3),
            "vs_ref_mean_diff": (round(dv, 2) if dv is not None else None),
            "vs_ref_r": (round(rv, 3) if rv is not None else None),
            "via": "langsung" if direct else ("penengah-ref" if arbiter
                                              else "gagal")})
    return {
        "id": "G7", "name": "Frame identity",
        "status": "PASS" if n_ok == len(points) else "FAIL",
        "summary": f"{n_ok}/{len(points)} probe lolos "
                   f"(max mean|diff| {probe['max_diff']})",
        "evidence": {},
        "checks": checks,
        "notes": ["Probe HARUS menghindari area sticker/overlay, atau "
                  "pakai F1-vs-referensi sebagai penengah (pelajaran §6.3 "
                  "Fase 1: probe clip 700 tertutup 3 sticker)."],
    }


def gate_vfx(ctx):
    spec = ctx["spec"]
    workdir = ctx["workdir"]
    vfx = spec["vfx"]
    # Hanya VFX yang dideklarasikan klip ini yang dicek — Nyolong punya
    # keempatnya (sticker, cash_pop, badge, flash); klip baru boleh hanya
    # punya sebagian (pilot: sticker saja). Dulu: cash_pop/badge/flash
    # diakses tanpa syarat -> KeyError bila tidak ada.
    need = sorted({p + 10 for _, _, p in vfx["stickers"]}
                  | ({vfx["cash_pop"]["frame"]} if "cash_pop" in vfx
                     else set())
                  | ({vfx["badge"]["frame"]} if "badge" in vfx else set())
                  | ({vfx["flash"]["f0"], vfx["flash"]["f1"]}
                     if "flash" in vfx else set()))
    fr = C.extract_frames(spec["render"], need, "vfx", workdir)
    checks = []
    n_ok = 0
    for (x, y, pop) in vfx["stickers"]:
        im = C.frame_rgb(fr[pop + 10])
        box = im[y: y + 92, x: x + 279, :]
        red = float(((box[:, :, 0] > 180) & (box[:, :, 1] < 80)
                     & (box[:, :, 2] < 80)).mean())
        ok = red > vfx["sticker_min_red"]
        n_ok += bool(ok)
        checks.append({"name": f"sticker ({x},{y}) pop {pop}",
                       "ok": ok, "red_frac": round(red, 3),
                       "min": vfx["sticker_min_red"]})
    if "cash_pop" in vfx:
        cp = vfx["cash_pop"]
        y0, y1, x0, x1 = cp["box"]
        im = C.frame_rgb(fr[cp["frame"]])
        gold = float(((im[y0:y1, x0:x1, 0] > 200) & (im[y0:y1, x0:x1, 1] > 180)
                      & (im[y0:y1, x0:x1, 2] < 100)).mean())
        ok = gold > cp["min_frac"]
        n_ok += bool(ok)
        checks.append({"name": f"cash-pop f{cp['frame']}", "ok": ok,
                       "gold_frac": round(gold, 3), "min": cp["min_frac"]})
    if "badge" in vfx:
        bd = vfx["badge"]
        y0, y1, x0, x1 = bd["box"]
        im = C.frame_rgb(fr[bd["frame"]])
        box = im[y0:y1, x0:x1, :]
        grn = float(((box[:, :, 0] < 100) & (box[:, :, 1] > 180)
                     & (box[:, :, 2] < 150)).mean())
        ok = grn > bd["min_frac"]
        n_ok += bool(ok)
        checks.append({"name": f"badge f{bd['frame']}", "ok": ok,
                       "green_frac": round(grn, 3), "min": bd["min_frac"]})
    if "flash" in vfx:
        fl = vfx["flash"]
        a0 = np.asarray(Image.open(fr[fl["f0"]]).convert("L"), dtype=float)
        a1 = np.asarray(Image.open(fr[fl["f1"]]).convert("L"), dtype=float)
        yy, xx = np.mgrid[0:1920, 0:1080]
        cx, cy = fl["center"]
        m = (xx - cx) ** 2 + (yy - cy) ** 2 < fl["radius"] ** 2
        lift = float(a1[m].mean() - a0[m].mean())
        ok = lift > fl["min_lift"]
        n_ok += bool(ok)
        checks.append({"name": "gold flash luma lift", "ok": ok,
                       "lift": round(lift, 2), "min": fl["min_lift"],
                       "frames": [fl["f0"], fl["f1"]]})
    return {
        "id": "G8", "name": "VFX presence",
        "status": "PASS" if n_ok == len(checks) else "FAIL",
        "summary": f"{n_ok}/{len(checks)} cek VFX lolos",
        "evidence": {},
        "checks": checks,
        "notes": [],
    }


def gate_outro(ctx):
    spec = ctx["spec"]
    workdir = ctx["workdir"]
    out = spec["outro"]
    fr = C.extract_frames(spec["render"], out["frames"], "out", workdir)

    def outro_blue(path):
        im = C.frame_rgb(path)
        band = im[1750:1920, :, :]
        return float(((band[:, :, 2] > band[:, :, 0] + 30)
                      & (band[:, :, 2] > 80)).mean())

    checks = []
    n_ok = 0
    for f in out["frames"]:
        b = outro_blue(fr[f])
        expect = f >= spec["outro_start"]
        ok = (b > out["min_blue_frac"]) == expect
        n_ok += bool(ok)
        checks.append({"name": f"frame {f}", "ok": ok,
                       "outro_blue_frac": round(b, 3),
                       "expected": "ADA" if expect else "TIDAK ADA"})
    return {
        "id": "G10", "name": "Outro residue",
        "status": "PASS" if n_ok == len(checks) else "FAIL",
        "summary": f"{n_ok}/{len(checks)} frame outro benar",
        "evidence": {},
        "checks": checks,
        "notes": ["Frame 780 TIDAK dicek — outro fade-in dari hitam "
                  "(v5 f780 juga 0,000)."],
    }
