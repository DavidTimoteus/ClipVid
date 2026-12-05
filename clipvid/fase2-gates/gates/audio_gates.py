#!/usr/bin/env python3
"""ClipVid gates audio — G1, G2, G4, G5 (port Fase 1, digerakkan spec).

Sumber metode: work/gate_audio_f1.py (template corr + word audit +
dominance) dan work/gate_audio_f1b.py (dekomposisi mix - dialog-only).
Logika pengukuran TIDAK diubah; yang berubah: semua angka spesifik-klip
(nama SFX, pita, frame, ambang) dibaca dari spec JSON.

Kriteria PASS (dikalibrasi dari audit manual Fase 1, LAPORAN_FASE1 §5):
- G1: tiap SFX lolos bila template r > 0,3 ATAU dekomposisi
  peak/baseline >= 1,25x. (Audit manual: template langsung hanya 5/11 —
  scratch + 5x Faaah tenggelam di bawah dialog+BGM di pita yang sama di
  KEDUA engine; dekomposisi memberi peak/baseline 1,26x-2,76x untuk
  ke-8 SFX itu. Env-r > 0,3 TIDAK dipakai sebagai syarat — bentuk
  envelope template vs diff tidak cocok untuk burst pendek.)
- G2: ducking dinamis (gain BGM per 0,5 dtk, gap vs voice) > 1,15x DAN
  BGM-band diff gap/voice > 1,0. Presence: gain Scheming stabil > 0,1.
- G4: onset kata pertama tiap batas dalam toleransi spec + korelasi
  broadband dialog @ lag 0 >= 0,9.
- G5: jumlah kata dalam +-3f >= min_count spec (band v5).
"""
import numpy as np

from . import common as C


def _decode_all(ctx):
    spec = ctx["spec"]
    base = spec["base_dir"]
    f1 = C.decode_audio(spec["render"])
    # v5_final boleh null (klip baru tanpa referensi HyperFrames).
    v5 = (C.decode_audio(spec["references"]["v5_final"])
          if spec["references"].get("v5_final") else None)
    raw = C.decode_audio(spec["references"]["v5_raw_dialog"])
    return f1, v5, raw


# ------------------------------------------------------------------ G1 --
def gate_sfx(ctx):
    """[G1] SFX sync — bukti gabungan template + dekomposisi."""
    spec = ctx["spec"]
    base = spec["base_dir"]
    f1, v5, raw = ctx["f1"], ctx["v5"], ctx["raw"]
    checks = []

    # --- dekomposisi: diff = F1 - gain * RAW(dialog-only) ---
    L = min(len(f1), len(raw))
    mask = np.zeros(L, dtype=bool)
    for a, b in spec["decomp"]["dialog_windows_frames"]:
        mask[a * C.SPF: b * C.SPF] = True
    g = float(np.dot(f1[:L][mask], raw[:L][mask])
              / np.dot(raw[:L][mask], raw[:L][mask]))
    diff = f1[:L] - g * raw[:L]
    resid = float(np.sqrt(np.mean(diff[mask] ** 2)))
    f1_rms = float(np.sqrt(np.mean(f1[:L][mask] ** 2)))

    for sfx in spec["sfx"]:
        name = sfx["name"]
        t = C.decode_audio(base + "/" + sfx["template"])
        lo, hi = sfx["band"]
        start, dur = sfx["start"], sfx["dur"]
        # (a) korelasi template langsung (mix penuh)
        if sfx["kind"] == "wav":
            tb = C.band(t, lo, hi)
            rf, lf = C.wav_corr(tb, C.band(f1, lo, hi), start, dur)
            # template_r_v5 hanya laporan; None bila tak ada referensi.
            if v5 is not None:
                rv, lv = C.wav_corr(tb, C.band(v5, lo, hi), start, dur)
            else:
                rv, lv = None, None
            tpl_ok = rf > 0.3
            detail = {"template_r_f1": round(rf, 3),
                      "template_r_v5": (round(rv, 3)
                                        if rv is not None else None),
                      "template_lag_ms": round(lf / 48, 1)}
        else:  # 'env' — scratch: korelasi envelope + kontrol
            te = C.env(t, lo, hi)[:dur]
            ef = C.env(f1, lo, hi)[start: start + dur]
            ev = (C.env(v5, lo, hi)[start: start + dur]
                  if v5 is not None else None)
            cf = C.env(f1, lo, hi)[start - 300: start - 300 + dur]
            rf = float(np.corrcoef(te, ef)[0, 1])
            rv = (float(np.corrcoef(te, ev)[0, 1])
                  if ev is not None else None)
            rc = float(np.corrcoef(te, cf)[0, 1])
            tpl_ok = rf > 0.5 and rf > rc + 0.2
            detail = {"template_env_r_f1": round(rf, 3),
                      "template_env_r_v5": (round(rv, 3)
                                            if rv is not None else None),
                      "control_r": round(rc, 3)}
        # (b) dekomposisi: env template vs diff + peak/baseline
        te = C.env(t, lo, hi)[:dur]
        de = C.env(diff, lo, hi)[start: start + dur]
        be = C.env(diff, lo, hi)[max(0, start - 240): max(1, start - 30)]
        cd = float(np.corrcoef(te, de)[0, 1])
        bmed = float(np.median(be))
        peak = float(np.max(de))
        ratio = peak / bmed if bmed > 0 else 0.0
        dec_ok = ratio >= spec["sfx_decomp_min_peak_baseline"]
        detail.update({"decomp_env_r": round(cd, 3),
                       "decomp_peak_baseline": round(ratio, 2),
                       "decomp_peak": round(peak, 4),
                       "decomp_baseline": round(bmed, 4)})
        ok = bool(tpl_ok or dec_ok)
        checks.append({"name": name, "start_frame": start, "ok": ok,
                       "via": ("template" if tpl_ok else "")
                       + ("+decomp" if dec_ok else ""),
                       **detail})
    n_ok = sum(c["ok"] for c in checks)
    return {
        "id": "G1", "name": "SFX sync",
        "status": "PASS" if n_ok == len(checks) else "FAIL",
        "summary": f"{n_ok}/{len(checks)} SFX terbukti di frame yang benar",
        "evidence": {"decomp_gain_raw_to_f1": round(g, 3),
                     "decomp_resid_dialog_rms": round(resid, 4),
                     "f1_dialog_rms": round(f1_rms, 4)},
        "checks": checks,
        "notes": ["Template langsung gagal untuk SFX yang tenggelam di "
                  "bawah dialog+BGM (scratch, Faaah) — itu keterbatasan "
                  "metode, bukan cacat render; dekomposisi adalah buktinya."],
    }


# ------------------------------------------------------------------ G2 --
def gate_bgm(ctx):
    """[G2] BGM presence + ducking (pengganti gerbang KO — Nyolong tak
    punya KO; untuk klip ber-KO, gerbang KO terpisah di spec)."""
    spec = ctx["spec"]
    base = spec["base_dir"]
    f1, v5, raw = ctx["f1"], ctx["v5"], ctx["raw"]
    L = min(len(f1), len(raw))
    mask = np.zeros(L, dtype=bool)
    for a, b in spec["decomp"]["dialog_windows_frames"]:
        mask[a * C.SPF: b * C.SPF] = True
    g = float(np.dot(f1[:L][mask], raw[:L][mask])
              / np.dot(raw[:L][mask], raw[:L][mask]))
    diff = f1[:L] - g * raw[:L]

    checks = []
    # --- presence: korelasi template BGM (dilaporkan; Covert tenggelam
    # di kedua engine — r~0,01 di v5 juga, jadi bukan kriteria PASS) ---
    for bgm in spec["bgm"]:
        t = C.decode_audio(base + "/" + bgm["template"])
        lo, hi = bgm["band"]
        tb = C.band(t, lo, hi)
        rf, lf = C.wav_corr(tb, C.band(f1, lo, hi),
                            bgm["start"], bgm["dur"])
        checks.append({"name": f"BGM presence {bgm['name']}",
                       "ok": None,  # bukti pendukung, bukan penentu
                       "template_r_f1": round(rf, 3),
                       "template_lag_ms": round(lf / 48, 1)})
    # --- ducking langsung (mix penuh): BGM-band gap vs voice ---
    # Pita BGM diambil dari spec (bgm[0].band), BUKAN hardcode 200-4000:
    # 200-4000 hanya benar bila BGM-nya mid-rich (Nyolong: Scheming).
    # BGM yang hidup di sub-bass (pilot: bgm_detective, 99% energi di
    # 20-200 Hz) TIDAK TERLIHAT di 200-4000 — rasio diff di sana 0,48x
    # padahal ducking aslinya 3,08x (di pita BGM sendiri) / 3,20x
    # (dinamis). Untuk Nyolong band spec = [200,4000] -> angka identik.
    blo, bhi = spec["bgm"][0]["band"]
    gap_f, voice_f = spec["ducking"]["gap_frames"], spec["ducking"]["voice_frames"]
    ef1 = C.env(f1, blo, bhi)
    gap = float(np.mean(ef1[gap_f[0]: gap_f[1]]))
    voice = float(np.mean(ef1[voice_f[0]: voice_f[1]]))
    direct_ratio = gap / voice if voice > 0 else 0.0
    # --- ducking dari diff ---
    ed = C.env(diff, blo, bhi)
    dgap = float(np.mean(ed[gap_f[0]: gap_f[1]]))
    dvoice = float(np.mean(ed[voice_f[0]: voice_f[1]]))
    diff_ratio = dgap / dvoice if dvoice > 0 else 0.0
    # --- ducking DINAMIS: gain BGM per 0,5 dtk ---
    # Jumlah jendela DITURUNKAN dari spec (bgm[0].dur, dalam frame;
    # 1 jendela = 30 frame), BUKAN hardcode 16 — 16 hanya benar bila
    # BGM 0-8 dtk (Nyolong: Scheming dur 480f = 16 jendela). Klip baru
    # (pilot: BGM dur 1218f) butuh 40 jendela; hardcode 16 membuat gap
    # di luar 0-8 dtk tak terukur (gg kosong -> rasio nan).
    bgm = C.decode_audio(base + "/" + spec["ducking"]["scheming_template"])
    n_win = spec["bgm"][0]["dur"] // 30
    gg, vg = [], []
    for w in range(n_win):
        s0, s1 = w * 24000, (w + 1) * 24000
        t = bgm[s0: s1]
        d = diff[s0: s1]
        gw = float(np.dot(d, t) / np.dot(t, t)) if np.dot(t, t) > 0 else 0.0
        (gg if spec["ducking"]["gap_seconds"][0] <= w * 0.5
         < spec["ducking"]["gap_seconds"][1] else vg).append(gw)
    dyn_ratio = float(np.mean(gg) / np.mean(vg)) if vg and np.mean(vg) != 0 else 0.0
    checks.append({"name": "Ducking langsung (mix, gap/voice) — informatif",
                   "ok": None,
                   "gap_rms": round(gap, 4), "voice_rms": round(voice, 4),
                   "ratio": round(direct_ratio, 2),
                   "note": "dialog mendominasi pita di jendela voice; "
                           "bukan penentu"})
    checks.append({"name": "Ducking diff (BGM-band, gap/voice)",
                   "ok": diff_ratio > 1.0,
                   "gap_rms": round(dgap, 4), "voice_rms": round(dvoice, 4),
                   "ratio": round(diff_ratio, 2)})
    checks.append({"name": "Ducking dinamis (gain/0,5 dtk, gap/voice)",
                   "ok": dyn_ratio > spec["ducking"]["min_dynamic_ratio"],
                   "mean_gain_gap": round(float(np.mean(gg)), 3),
                   "mean_gain_voice": round(float(np.mean(vg)), 3),
                   "ratio": round(dyn_ratio, 2),
                   "target": spec["ducking"]["min_dynamic_ratio"]})
    decisive = [c for c in checks if c["ok"] is not None]
    ok = all(c["ok"] for c in decisive)
    return {
        "id": "G2", "name": "BGM presence + ducking",
        "status": "PASS" if ok else "FAIL",
        "summary": f"ducking dinamis {dyn_ratio:.2f}x "
                   f"(target >{spec['ducking']['min_dynamic_ratio']}x)",
        "evidence": {"scheming_gain_stable": "lihat gain/0,5 dtk di checks"},
        "checks": checks,
        "notes": ["Covert template r~0,01 di F1 MAUPUN v5 — korelasi "
                  "langsung tenggelam oleh voice; bukti presence Covert "
                  "adalah dekomposisi + ducking, bukan r."],
    }


# ------------------------------------------------------------------ G4 --
def gate_dominance(ctx):
    """[G4] Dominance + A/V offset — onset kata pertama tiap batas +
    korelasi broadband dialog @ lag 0."""
    spec = ctx["spec"]
    f1, v5 = ctx["f1"], ctx["v5"]
    words = ctx["words"]
    rise_s, nf = C.onset_rise(f1)
    checks = []
    for dom in spec["dominance"]:
        w = next(w for w in words if w["text"] == dom["first_word"])
        det = C.onset_of(rise_s, nf, w["start"])
        d = det - w["start"]
        checks.append({"name": f"batas {dom['boundary']}: "
                               f"\"{dom['first_word']}\" onset",
                       "ok": abs(d) <= dom["tol"],
                       "detected_frame": det, "delta_frames": d,
                       "tol_frames": dom["tol"]})
    # xcorr F1-vs-v5 per jendela batas (LP 2 kHz) — dilaporkan; dilewati
    # bila tak ada referensi v5 (klip baru).
    f1_lp = C.lowpass(f1, 2000)
    v5_lp = C.lowpass(v5, 2000) if v5 is not None else None
    for dom in spec["dominance"]:
        if v5_lp is None:
            continue
        b = dom["boundary"]
        s1 = max(0, (b - 30) * C.SPF)
        s2 = min(len(v5_lp), len(f1_lp), (b + 30) * C.SPF)
        ms, peak = C.xcorr_lag(f1_lp[s1: s2], v5_lp[s1: s2])
        checks.append({"name": f"xcorr F1-vs-v5 jendela {b - 30}..{b + 30}f",
                       "ok": None, "lag_ms": round(ms, 1),
                       "r": round(peak, 3)})
    # korelasi broadband dialog @ lag 0 — F1 vs RAW (dialog-only), BUKAN
    # vs v5-final: v5-final mengandung BGM+SFX yang mendekorelasi sinyal
    # broadband (angka acuan Fase 1: 0,954, dari F1-vs-RAW). Jendela HARUS
    # dialog-padat DAN bebas SFX (spec dominance_corr_windows_frames):
    # jendela [200,400] mengandung gap tanpa dialog (131-336f) dan
    # [452,532]/[532,650] didominasi SFX (ka-ching/scratch/sub-bass) yang
    # TIDAK ADA di RAW — korelasi di sana 0,19-0,38 dan BUKAN bukti
    # dialog tidak sinkron. Normalisasi yang benar: num / sqrt(sum_x2 *
    # sum_y2) atas gabungan jendela.
    raw = ctx["raw"]
    num = sum_x2 = sum_y2 = 0.0
    for a, b in spec["dominance_corr_windows_frames"]:
        x = f1[a * C.SPF: b * C.SPF]
        y = raw[a * C.SPF: b * C.SPF]
        n = min(len(x), len(y))
        num += float(np.dot(x[:n], y[:n]))
        sum_x2 += float(np.sum(x[:n] ** 2))
        sum_y2 += float(np.sum(y[:n] ** 2))
    corr0 = num / np.sqrt(sum_x2 * sum_y2) if sum_x2 > 0 and sum_y2 > 0 else 0.0
    corr0 = float(corr0)  # jangan biarkan np.float64 bocor ke JSON
    checks.append({"name": "Korelasi broadband dialog @ lag 0 (F1-vs-RAW)",
                   "ok": corr0 >= spec["dominance_corr0_min"],
                   "r": round(float(corr0), 3),
                   "min": spec["dominance_corr0_min"]})
    decisive = [c for c in checks if c["ok"] is not None]
    ok = all(c["ok"] for c in decisive)
    return {
        "id": "G4", "name": "Dominance + A/V offset",
        "status": "PASS" if ok else "FAIL",
        "summary": f"{sum(c['ok'] for c in decisive)}/{len(decisive)} "
                   "cek penentu lolos",
        "evidence": {},
        "checks": checks,
        "notes": ["xcorr SELURUH klip -5,1 ms adalah artefak (outro + "
                  "beda mix), BUKAN offset A/V — yang menentukan adalah "
                  "korelasi dialog @ lag 0."],
    }


# ------------------------------------------------------------------ G5 --
def gate_word_audit(ctx):
    """[G5] Word audit — onset max-rise tiap kata vs timing VTT."""
    spec = ctx["spec"]
    words = ctx["words"]
    f1 = ctx["f1"]
    rise_s, nf = C.onset_rise(f1)
    tol = spec["word_audit"]["tol_frames"]
    ok_n = 0
    flags = []
    for w in words:
        det = C.onset_of(rise_s, nf, w["start"])
        d = det - w["start"]
        if abs(d) <= tol:
            ok_n += 1
        else:
            flags.append({"word": w["text"], "delta_frames": d})
    passed = ok_n >= spec["word_audit"]["min_count"]
    return {
        "id": "G5", "name": "Word audit",
        "status": "PASS" if passed else "FAIL",
        "summary": f"{ok_n}/{len(words)} kata dalam ±{tol}f "
                   f"(band v5: {spec['word_audit']['min_count']}/{len(words)})",
        "evidence": {"flags": flags},
        "checks": [{"name": "kata dalam toleransi", "ok": passed,
                    "count": ok_n, "total": len(words),
                    "min_count": spec["word_audit"]["min_count"]}],
        "notes": ["Flag yang tersisa sejenis artefak metode (kata tengah "
                  "kalimat, serangan lembut) — sama polanya di v5."],
    }
