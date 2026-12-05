#!/usr/bin/env python3
"""ClipVid gate G6b — REGRESI LUBANG HITAM (baru di Fase 2).

Kasus asal (LAPORAN_FASE1 §6.3): render #3 Nyolong punya LUBANG HITAM
30 frame di batas S2/S3 — `Overlap::Previous(0.5)` memperpanjang scene
30f tapi fade-out dihitung dari durasi NOMINAL, sehingga S2 memudar ke
0 di global 472-502 padahal S3 baru mulai 502. f500 hitam total
(facecam siluet gelap, gameplay hitam; hanya overlay yang kelihatan).
G7 clip 500 saat itu: 18,89 (r=0,656); F1-vs-v5 full frame: 43,36.

Kenapa gerbang lama tidak menangkapnya: semua gerbang audio lolos;
VFX pixel-check lolos (overlay di level video, tidak kena opacity
scene); smoke check f460/f470 sebelum fade-out mulai. Hanya probe G7
clip 500 + eye-check f500 yang menangkapnya.

Gerbang ini menutup lubang itu secara LANGSUNG: untuk tiap batas
dissolve, sample tiap frame di jendela [B-30, B+30] dan ukur luma crop
gameplay + luma full-frame. Dissolve yang benar antara dua scene
terang TIDAK PERNAH menghasilkan frame (hampir) hitam — campuran
50/50 dua scene terang tetap terang. Jadi ambang ABSOLUT sudah cukup:
FAIL bila ada satu frame pun di jendela dengan luma crop gameplay
< min_game_luma ATAU luma full-frame < min_full_luma.

Fixture negatif: fixtures/nyolong_blackhole_f472_502.mp4 — salinan
render final Fase 1 yang frame 472-502-nya dihitamkan (sintetis,
mereproduksi persis signature cacat render #3 yang terdokumentasi;
file render #3 asli sudah tidak ada di disk). Gerbang ini HARUS FAIL
atas fixture itu dan PASS atas render final Fase 1.
"""
from . import common as C


def gate_blackhole(ctx):
    spec = ctx["spec"]
    workdir = ctx["workdir"]
    dis = spec["dissolve"]
    crop = spec["probes"]["crop_final"]
    checks = []
    worst = {"game": 255.0, "full": 255.0, "frame": None, "boundary": None}
    n_fail = 0
    for b in dis["boundaries"]:
        lo = max(0, b - dis["half_window"])
        hi = min(spec["total_frames"] - 1, b + dis["half_window"])
        idxs = list(range(lo, hi + 1, dis["step"]))
        if b not in idxs:
            idxs.append(b)
        idxs = sorted(set(idxs))
        fr = C.extract_frames(spec["render"], idxs, f"dis{b}", workdir)
        for f in idxs:
            game = C.frame_luma(fr[f], crop=crop)
            full = C.frame_luma(fr[f])
            if game < worst["game"]:
                worst.update({"game": game, "frame": f, "boundary": b})
            if full < worst["full"]:
                worst["full"] = full
            ok = (game >= dis["min_game_luma"]
                  and full >= dis["min_full_luma"])
            if not ok:
                n_fail += 1
            checks.append({"name": f"dissolve {b}: frame {f}",
                           "ok": ok,
                           "gameplay_crop_luma": round(game, 1),
                           "full_luma": round(full, 1),
                           "min_game_luma": dis["min_game_luma"],
                           "min_full_luma": dis["min_full_luma"]})
    passed = n_fail == 0
    return {
        "id": "G6b", "name": "Regresi lubang-hitam (dissolve)",
        "status": "PASS" if passed else "FAIL",
        "summary": (f"{n_fail} frame hitam di jendela dissolve"
                    if not passed else
                    "tidak ada frame hitam di jendela dissolve"),
        "evidence": {"worst_frame": worst,
                     "boundaries": dis["boundaries"],
                     "half_window": dis["half_window"]},
        "checks": checks,
        "notes": ["Ambang absolut (bukan relatif): dissolve benar antara "
                  "dua scene terang tidak pernah menghasilkan frame "
                  "hampir-hitam."],
    }
