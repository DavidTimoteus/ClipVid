#!/usr/bin/env python3
"""ClipVid gates — util bersama (fase2-gates).

Fungsi-fungsi ini adalah port langsung dari skrip gerbang Fase 1
(work/gate_audio_f1.py, gate_audio_f1b.py, gate_video_f1.py) — logika
pengukuran TIDAK diubah, hanya dipindah ke modul bersama + dibuat
digerakkan oleh spec JSON (bukan hardcode Nyolong di badan skrip).

Aturan yang diwarisi dari Fase 1 (jangan diubah tanpa mencatat):
- Audio di-decode mono 48 kHz f32le (fframes render 44,1 kHz — ffmpeg
  me-resample ke 48 kHz di sini, sama seperti gerbang Fase 1).
- SPF = 800 sampel/frame @60fps.
- Frame VOD diekstrak sekali + dipakai ulang (decode `select` dari VOD
  3,1 GB butuh ~15-20 menit — frame sumber deterministik).
- Frame render SELALU diekstrak ulang (file render bisa diganti antar run).
- blackdetect: invocation benar = default saja + `-an`
  (`blackdetect=d=0.1`, pic_th BUKAN ambang piksel).
"""
import json
import os
import subprocess

import numpy as np
from PIL import Image
from scipy.signal import butter, sosfiltfilt

SR = 48000
SPF = SR // 60  # 800 sampel per frame @60fps


# ---------------------------------------------------------------- ffmpeg --
def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def decode_audio(path, sr=SR):
    """Decode audio jadi mono float32 @sr (sama seperti gerbang Fase 1)."""
    r = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-ac", "1",
         "-ar", str(sr), "-f", "f32le", "-"],
        capture_output=True, check=True)
    return np.frombuffer(r.stdout, dtype=np.float32)


# ---------------------------------------------------------------- signal --
def band(a, lo, hi, sr=SR):
    sos = butter(4, [lo, hi], btype="band", fs=sr, output="sos")
    return sosfiltfilt(sos, a)


def lowpass(a, cutoff, sr=SR):
    sos = butter(4, cutoff, btype="low", fs=sr, output="sos")
    return sosfiltfilt(sos, a)


def env(a, lo, hi, sr=SR):
    """Envelope RMS per frame (SPF sampel/frame) dari pita [lo, hi]."""
    x = band(a, lo, hi, sr)
    n = len(x) // SPF
    return np.sqrt(np.mean(x[: n * SPF].reshape(n, SPF) ** 2, axis=1))


def wav_corr(tb, rb, start, dur_f, step=48, span=480):
    """Korelasi template-vs-render, lag-search ±span sampel (step).

    Mengembalikan (r_terbaik, lag_sampel). Sama seperti gate_audio_f1.py.
    """
    n = min(len(tb), dur_f * SPF)
    best = (-2, 0)
    for lag in range(-span, span + 1, step):
        s = start * SPF + lag
        seg = rb[s: s + n]
        m = min(len(tb), len(seg))
        a, b = tb[:m], seg[:m]
        if a.std() == 0 or b.std() == 0:
            continue
        r = float(np.corrcoef(a, b)[0, 1])
        if r > best[0]:
            best = (r, lag)
    return best


def xcorr_lag(a, b, max_ms=60, sr=SR):
    """Lag (ms) + peak korelasi ternormalisasi antara dua sinyal."""
    n = len(a)
    nfft = 1 << (2 * n - 1).bit_length()
    A = np.fft.rfft(a, nfft)
    B = np.fft.rfft(b, nfft)
    cc = np.fft.irfft(A * np.conj(B), nfft)
    m = int(max_ms * sr / 1000)
    lags = np.arange(-m, m + 1)
    vals = np.array([cc[l % nfft] for l in lags])
    i = int(np.argmax(vals))
    peak = vals[i] / np.sqrt(np.sum(a ** 2) * np.sum(b ** 2))
    return lags[i] / sr * 1000.0, float(peak)


def onset_rise(audio):
    """Envelope naik (max-rise) per frame — detektor onset kata (G4/G5).

    Mengembalikan rise_s (smoothed) + fungsi onset_of(clip_start).
    Sama seperti gate_audio_f1.py.
    """
    nf = len(audio) // SPF
    rms = np.sqrt(np.mean(audio[: nf * SPF].reshape(nf, SPF) ** 2, axis=1))
    rise = np.zeros(nf)
    rise[2:] = rms[2:] - rms[:-2]
    rise_s = np.convolve(rise, np.ones(3) / 3, mode="same")
    return rise_s, nf


def onset_of(rise_s, nf, cs):
    lo, hi = max(2, cs - 6), min(nf - 1, cs + 6)
    return int(lo + np.argmax(rise_s[lo: hi + 1]))


# ---------------------------------------------------------------- frames --
def extract_frames(video, idxs, prefix, outdir, cache=False):
    """Ekstrak frame-frame `idxs` (sorted) dari `video` dalam SATU
    invocation ffmpeg `select`. Mengembalikan {frame: path_png}.

    cache=True: lewati ekstraksi bila semua PNG sudah ada (hanya untuk
    frame SUMBER yang deterministik, mis. VOD — lihat docstring modul).
    """
    os.makedirs(outdir, exist_ok=True)
    idxs = sorted(set(int(i) for i in idxs))
    # PENTING: ffmpeg `select` + `-vsync 0` menulis PNG berurutan
    # (0001, 0002, ...) SESUAI URUTAN idxs — bukan nomor frame-nya.
    # Jadi path dipetakan dari POSISI (1-based), bukan dari nomor frame
    # (pelajaran Fase 2: pemetaan nomor-frame membuat semua gate video
    # ERROR FileNotFoundError).
    outs = {f: os.path.join(outdir, f"{prefix}_{i + 1:04d}.png")
            for i, f in enumerate(idxs)}
    if cache and all(os.path.exists(p) for p in outs.values()):
        return outs
    sel = "+".join(f"eq(n\\,{i})" for i in idxs)
    # -vsync 0 + select: PNG keluar urut sesuai idxs yang di-select.
    subprocess.run(
        ["ffmpeg", "-nostdin", "-y", "-v", "error", "-i", video,
         "-vf", f"select='{sel}'", "-vsync", "0",
         os.path.join(outdir, f"{prefix}_%04d.png")],
        check=True)
    return outs


def frame_luma(path, crop=None):
    """Mean luma (0-255) satu frame PNG; crop = (y0, y1, x0, x1) atau None."""
    im = np.asarray(Image.open(path).convert("L"), dtype=float)
    if crop is not None:
        y0, y1, x0, x1 = crop
        im = im[y0:y1, x0:x1]
    return float(im.mean())


def frame_rgb(path):
    return np.asarray(Image.open(path).convert("RGB"), dtype=float)


# ------------------------------------------------------------- loudness ---
def ebur128(path):
    """Ukur loudness BS.1770 via filter ebur128 (independen dari engine).

    Mengembalikan dict {integrated, true_peak, lra} (float) atau None bila
    parse gagal. Kriteria PASS ada di spec (G3).
    """
    r = run(["ffmpeg", "-nostdin", "-i", path, "-af",
             "ebur128=framelog=verbose", "-f", "null", "-"])
    out = (r.stderr or "") + (r.stdout or "")
    vals = {}
    for line in out.splitlines():
        line = line.strip()
        if "Integrated loudness:" in line:
            # "Integrated loudness:\n    I:         -14.3 LUFS"
            pass
        if line.startswith("I:"):
            try:
                vals["integrated"] = float(line.split()[1])
            except (ValueError, IndexError):
                pass
        elif line.startswith("True Peak:") or line.startswith("Peak:"):
            try:
                vals["true_peak"] = float(line.split()[1])
            except (ValueError, IndexError):
                pass
        elif line.startswith("LRA:"):
            try:
                vals["lra"] = float(line.split()[1])
            except (ValueError, IndexError):
                pass
    return vals or None


def loudnorm_measure(path, target_i=-14.0, target_tp=-1.0, target_lra=11.0):
    """Single-pass loudnorm (cross-check G3 — BUKAN kriteria PASS utama).

    Fase 0 menemukan loudnorm single-pass bisa outlier (input_i -12,68
    padahal ebur128 -14,0); angka ini dilaporkan sebagai bukti silang,
    bukan penentu lolos/gagal.
    """
    r = run(["ffmpeg", "-nostdin", "-i", path, "-af",
             f"loudnorm=I={target_i}:TP={target_tp}:LRA={target_lra}:"
             "print_format=json",
             "-f", "null", "-"])
    out = (r.stderr or "") + (r.stdout or "")
    start = out.find("{")
    end = out.rfind("}")
    if start < 0 or end < 0:
        return None
    try:
        d = json.loads(out[start: end + 1])
    except json.JSONDecodeError:
        return None
    try:
        return {
            "input_i": float(d["input_i"]),
            "input_tp": float(d["input_tp"]),
            "input_lra": float(d["input_lra"]),
            "target_offset": float(d.get("target_offset", 0.0)),
        }
    except (KeyError, ValueError, TypeError):
        return None


def blackdetect(path):
    """CUT COUNT via blackdetect default (d=0.1, -an). Mengembalikan
    daftar (start_s, end_s, dur_s) segmen hitam."""
    r = run(["ffmpeg", "-nostdin", "-an", "-i", path,
             "-vf", "blackdetect=d=0.1", "-f", "null", "-"])
    out = (r.stderr or "") + (r.stdout or "")
    segs = []
    for line in out.splitlines():
        if "black_start" in line:
            try:
                parts = dict(
                    kv.split(":") for kv in
                    line[line.index("black_start"):].split())
                segs.append((float(parts["black_start"]),
                             float(parts["black_end"]),
                             float(parts["black_duration"])))
            except (ValueError, KeyError):
                continue
    return segs


# ------------------------------------------------------------------ misc --
def load_words(words_file):
    """Baca WORDS dari words.js (window.NYOLONG = {...}) — sumber asli."""
    s = open(words_file).read()
    d = json.loads(s[s.index("{"): s.rindex("}") + 1])
    return d["WORDS"]


def md5_of(path):
    import hashlib
    h = hashlib.md5()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()
