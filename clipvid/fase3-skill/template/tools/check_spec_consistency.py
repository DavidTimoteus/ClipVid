#!/usr/bin/env python3
"""check_spec_consistency.py — clip.json (render, Fase 3) vs gates spec JSON (audit, Fase 2).

Dua file JSON per klip itu SATU sumber kebenaran yang sama dari dua sisi:
clip.json = data render (segmen, VOD window, SFX, VFX), gates spec =
data audit (template audio, probe, ambang). Bila keduanya tidak selaras
(mis. SFX frame beda), gerbang mengaudit klip yang salah.

Pakai:
    python3 tools/check_spec_consistency.py \
        --clip examples/nyolong/clip.json \
        --gates ../../fase2-gates/specs/nyolong_f1.json

Exit 0 bila semua field bersama cocok, 1 bila ada yang beda (disebutkan
field-nya). Field yang HANYA ada di satu sisi (ambang audit, warna VFX)
tidak dicek — itu data audit, bukan data render.
"""
import argparse
import json
import sys
from pathlib import Path


def fail(msg, errors):
    errors.append(msg)
    print(f"  FAIL: {msg}")


def ok(msg):
    print(f"  ok: {msg}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--clip", required=True)
    ap.add_argument("--gates", required=True)
    args = ap.parse_args()

    clip = json.load(open(args.clip))
    gates = json.load(open(args.gates))
    errors = []

    print(f"clip : {args.clip} ({clip['clip']}, {clip['total_frames']}f)")
    print(f"gates: {args.gates}")

    # 1. total frames
    if clip["total_frames"] == gates["total_frames"]:
        ok(f"total_frames {clip['total_frames']}")
    else:
        fail(
            f"total_frames: clip {clip['total_frames']} != gates {gates['total_frames']}",
            errors,
        )

    # 2. segmen: [clip_start, clip_end, vod_window_start] per segmen
    gseg = gates["segments"]
    if len(clip["segments"]) != len(gseg):
        fail(
            f"segments: clip {len(clip['segments'])} != gates {len(gseg)}",
            errors,
        )
    else:
        acc = 0
        seg_ok = True
        for i, (s, g) in enumerate(zip(clip["segments"], gseg)):
            # gates menyimpan [boundary_start, boundary_end, vod_start]:
            # boundary = frame potong (452/532), BUKAN pre-roll dissolve
            # (422/502) — itu by design (dissolve pre-roll 0,5 dtk).
            if g[0] != acc or g[1] != acc + s["frames"]:
                fail(
                    f"segments[{i}]: gates [{g[0]}, {g[1]}] != boundary "
                    f"[{acc}, {acc + s['frames']}]",
                    errors,
                )
                seg_ok = False
            if abs(g[2] - s["vod_window_start"]) > 0.001:
                fail(
                    f"segments[{i}].vod_window_start: clip {s['vod_window_start']} "
                    f"!= gates {g[2]}",
                    errors,
                )
                seg_ok = False
            acc += s["frames"]
        if seg_ok:
            ok(f"segments {len(gseg)} (boundary frames + vod_window_start)")

    # 3. SFX: file template + frame impact harus sama persis.
    for s in clip["sfx"]:
        match = None
        for g in gates["sfx"]:
            if g["start"] == s["frame"] and g["template"].endswith(s["file"]):
                match = g
                break
        if match is None:
            fail(
                f"sfx {s['file']} frame {s['frame']}: tidak ada entri gates "
                f"dengan template + frame yang sama",
                errors,
            )
    if len(clip["sfx"]) == len(gates["sfx"]):
        ok(f"sfx {len(clip['sfx'])} (file + frame cocok dengan gates)")
    else:
        fail(
            f"sfx: clip {len(clip['sfx'])} != gates {len(gates['sfx'])}",
            errors,
        )

    # 4. BGM: file + jendela (gates menyimpan start dalam frame)
    for b in clip["bgm"]:
        g = next(
            (x for x in gates["bgm"] if x["template"].endswith(b["file"])), None
        )
        if g is None:
            fail(f"bgm {b['file']}: tidak ada di gates", errors)
        elif g["start"] != round(b["start"] * 60):
            fail(
                f"bgm {b['file']}: gates start {g['start']}f != clip "
                f"{round(b['start'] * 60)}f",
                errors,
            )
    if not errors:
        ok(f"bgm {len(clip['bgm'])} (file + start)")

    # 5. VFX: gates menyimpan FRAME PROBE (saat VFX terlihat penuh), bukan
    # frame pop — jadi yang dicek: probe frame ada di dalam rentang tampil
    # clip + box probe sama dengan rect VFX clip.
    gst = gates["vfx"]["stickers"]
    if len(clip["vfx"]["stickers"]) != len(gst):
        fail(
            f"stickers: clip {len(clip['vfx']['stickers'])} != gates {len(gst)}",
            errors,
        )
    else:
        for i, (s, g) in enumerate(zip(clip["vfx"]["stickers"], gst)):
            if (s["x"], s["y"], s["pop_frame"]) != tuple(g):
                fail(
                    f"stickers[{i}]: clip {(s['x'], s['y'], s['pop_frame'])} "
                    f"!= gates {tuple(g)}",
                    errors,
                )
        if not errors:
            ok(f"stickers {len(gst)} (x, y, pop_frame)")
    badge = clip["vfx"].get("badge")
    gbadge = gates["vfx"].get("badge")
    if badge and gbadge:
        # gates box = [y0, y1, x0, x1]; probe frame harus di dalam [pop, until)
        if gbadge["frame"] < badge["pop_frame"] or gbadge["frame"] >= badge["until_frame"]:
            fail(
                f"badge probe frame {gbadge['frame']} di luar tampil "
                f"[{badge['pop_frame']}, {badge['until_frame']})",
                errors,
            )
        elif gbadge["box"] != [badge["y"], badge["y"] + badge["h"],
                               badge["x"], badge["x"] + badge["w"]]:
            fail(f"badge box {gbadge['box']} != rect clip", errors)
        else:
            ok("badge (probe frame + box)")
    cash = clip["vfx"].get("cash_pop")
    gcash = gates["vfx"].get("cash_pop")
    if cash and gcash:
        if gcash["frame"] < cash["pop_frame"] or gcash["frame"] >= cash["out_end_frame"]:
            fail(
                f"cash_pop probe frame {gcash['frame']} di luar tampil "
                f"[{cash['pop_frame']}, {cash['out_end_frame']})",
                errors,
            )
        else:
            ok("cash_pop (probe frame di dalam rentang tampil)")
    flash = clip["vfx"].get("gold_flash")
    gflash = gates["vfx"].get("flash")
    if flash and gflash:
        # gates f0/f1 = jendela probe (sebelum vs sesudah flash); frame flash
        # clip harus ada di dalam jendela itu.
        if not (gflash["f0"] <= flash["frame"] <= gflash["f1"]):
            fail(
                f"gold_flash frame {flash['frame']} di luar jendela probe "
                f"[{gflash['f0']}, {gflash['f1']}]",
                errors,
            )
        else:
            ok(f"gold_flash (frame {flash['frame']} di jendela probe)")

    # 6. dissolve boundaries + outro_start
    bounds = []
    acc = 0
    for s in clip["segments"][:-1]:
        acc += s["frames"]
        bounds.append(acc)
    if bounds == gates["dissolve"]["boundaries"]:
        ok(f"dissolve boundaries {bounds}")
    else:
        fail(
            f"dissolve boundaries: clip {bounds} != gates "
            f"{gates['dissolve']['boundaries']}",
            errors,
        )
    outro_start = sum(s["frames"] for s in clip["segments"])
    if outro_start == gates["outro_start"]:
        ok(f"outro_start {outro_start}")
    else:
        fail(
            f"outro_start: clip {outro_start} != gates {gates['outro_start']}",
            errors,
        )

    # 7. words file
    # 7. Words file: gates memakai words.js (sumber), clip memakai
    # nyolong_words.captions.json (konversi JSON dari words.js yang sama).
    # Beda file itu disengaja — yang dicek: ISI-nya sama (teks + timing
    # kata). words.js = window.NYOLONG = {... "WORDS":[{text,start,end
    # frame}...]}; captions JSON = cues -> words [{text, start, end detik}].
    gw = gates["words_file"]
    if gw.endswith(".js"):
        raw = Path(gw).read_text()
        nyolong = json.JSONDecoder().raw_decode(raw[raw.index("{"):])[0]
        gw_words = [(w["text"], w["start"], w["end"]) for w in nyolong["WORDS"]]
        cues = json.loads(
            (Path(args.clip).parent / "media" / clip["captions"]["file"]).read_text()
        )["cues"]
        cw = []
        for cue in cues:
            for w in cue["words"]:
                cw.append((w["text"], round(w["start"] * 60), round(w["end"] * 60)))
        if gw_words != cw:
            n = sum(1 for a, b in zip(gw_words, cw) if a != b)
            fail(
                f"words: {len(cw)} kata captions vs {len(gw_words)} kata words.js, "
                f"{n} beda (teks/timing) — konversi captions JSON tidak setia",
                errors,
            )
        else:
            ok(f"words {len(cw)} kata identik (teks + timing frame) vs words.js")
    else:
        fail("words_file gates bukan .js — tidak bisa dibandingkan isinya", errors)

    print()
    if errors:
        print(f"HASIL: {len(errors)} KETIDAKCOCOKAN — perbaiki sebelum render/gates")
        return 1
    print("HASIL: COCOK — clip.json dan gates spec selaras")
    return 0


if __name__ == "__main__":
    sys.exit(main())
