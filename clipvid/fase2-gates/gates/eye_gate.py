#!/usr/bin/env python3
"""ClipVid gate G9 — Eye-check (semi-otomatis).

Eye-check TIDAK BISA penuh otomatis: mata manusia tetap penilai akhir
(aturan Motion Klip: audit hanya sah bila mata melihat frame aslinya).
Yang diotomatisasi di sini:
- ekstrak SEMUA frame yang wajib dilihat mata (daftar di spec),
- probe angka tiap frame (luma full-frame + luma crop gameplay) untuk
  menangkap anomali kasat-angka (frame hitam tak terduga, dissolve
  yang salah) SEBELUM mata melihat,
- susun contact sheet (montage) + daftar path frame untuk diverifikasi
  mata.

PASS = semua probe angka lolos. Hasil JSON selalu menandai
`eye_check_human_required: true` — verdict final tetap butuh mata
manusia melihat contact sheet-nya. Jangan klaim "eye-check lolos"
hanya dari angka.
"""
import os

from PIL import Image

from . import common as C


def gate_eye_check(ctx):
    spec = ctx["spec"]
    workdir = ctx["workdir"]
    eye = spec["eye_check"]
    frames = eye["frames"]
    fr = C.extract_frames(spec["render"], frames, "eye", workdir)
    crop = spec["probes"]["crop_final"]
    checks = []
    n_ok = 0
    for f in frames:
        full = C.frame_luma(fr[f])
        game = C.frame_luma(fr[f], crop=crop)
        # Frame pre-outro TIDAK BOLEH hitam; frame outro boleh gelap
        # (fade-in dari hitam) tapi tidak boleh 0 total setelah 800.
        if f < spec["outro_start"]:
            ok = full > eye["min_full_luma_pre_outro"] and game > eye["min_game_luma"]
        else:
            ok = full > eye["min_full_luma_outro"]
        n_ok += bool(ok)
        checks.append({"name": f"frame {f}", "ok": ok,
                       "full_luma": round(full, 1),
                       "gameplay_crop_luma": round(game, 1)})
    # Contact sheet 4 kolom x 3 baris (thumbnail 270x480)
    sheet_path = os.path.join(workdir, "eye_contact_sheet.jpg")
    thumbs = []
    for f in frames:
        im = Image.open(fr[f]).convert("RGB").resize((270, 480))
        thumbs.append((f, im))
    cols, rows = 4, 3
    sheet = Image.new("RGB", (cols * 270, rows * 480), (20, 20, 20))
    for i, (f, im) in enumerate(thumbs):
        sheet.paste(im, ((i % cols) * 270, (i // cols) * 480))
    sheet.save(sheet_path, quality=85)
    return {
        "id": "G9", "name": "Eye-check (probe otomatis + daftar mata)",
        "status": "PASS" if n_ok == len(frames) else "FAIL",
        "summary": f"{n_ok}/{len(frames)} frame lolos probe angka; "
                   "mata manusia tetap wajib melihat contact sheet",
        "evidence": {"contact_sheet": sheet_path,
                     "frames": [fr[f] for f in frames],
                     "eye_check_human_required": True},
        "checks": checks,
        "notes": ["Probe angka TIDAK menggantikan mata: lubang hitam "
                  "Fase 1 ketemu justru karena mata melihat f500 — probe "
                  "ini hanya jaring pengaman pertama."],
    }
