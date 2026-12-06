# Hasil gates — Nenek-Nenek Horor v2 5e (L1 Bt709 + L2 48kHz) — rebuild caption-fix v2 + patch fase5e/src/lib.rs
**Verdik: PASS (11/11 PASS)** — 18.3 dtk
Render: `/home/hatch/workspace/motion-klip/super-engine-rust/fase5e/out/nenek_horor_v2_5e.mp4` (md5 `e9df84bf66e8c0dda8d82a39f9b2377f`)

| Gerbang | Hasil | Margin | Ringkasan |
|---|---|---|---|
| G1 SFX sync | **PASS** | aman 2.9954 | 1/1 SFX terbukti di frame yang benar |
| G2 BGM presence + ducking | **PASS** | aman 1.7864 | ducking dinamis 3.20x (target >1.15x) |
| G3 Loudnorm | **PASS** | aman 0.9771 | ebur128 -13.99 LUFS, TP -3.21 dBTP (target -14.0 ±0.5, TP ≤ -1.0) |
| G4 Dominance + A/V offset | **PASS** | kritis 0.0152 | 1/1 cek penentu lolos |
| G5 Word audit | **PASS** | aman 0.3043 | 30/48 kata dalam ±3f (band v5: 23/48) |
| G6 CUT COUNT | **PASS** | aman | 0 segmen hitam (blackdetect default) |
| G6b Regresi lubang-hitam (dissolve) | **PASS** | aman 20.2500 | tidak ada frame hitam di jendela dissolve |
| G7 Frame identity | **PASS** | aman 0.8274 | 3/3 probe lolos (max mean|diff| 12) |
| G8 VFX presence | **PASS** | aman 2.2398 | 1/1 cek VFX lolos |
| G9 Eye-check (probe otomatis + daftar mata) | **PASS** | aman 6.1950 | 12/12 frame lolos probe angka; mata manusia tetap wajib melihat contact sheet |
| G10 Outro residue | **PASS** | aman 1.0000 | 5/5 frame outro benar |

## G1 SFX sync — PASS
1/1 SFX terbukti di frame yang benar
- [OK] dun_dun: {"decomp_baseline":0.0327,"decomp_env_r":0.962,"decomp_peak":0.1632,"decomp_peak_baseline":4.99,"start_frame":243,"template_lag_ms":0.0,"template_r_f1":0.34,"template_r_v5":null,"via":"template+decomp"}
> Template langsung gagal untuk SFX yang tenggelam di bawah dialog+BGM (scratch, Faaah) — itu keterbatasan metode, bukan cacat render; dekomposisi adalah buktinya.

## G2 BGM presence + ducking — PASS
ducking dinamis 3.20x (target >1.15x)
- [—] BGM presence bgm_detective 0-20.3s: {"template_lag_ms":0.0,"template_r_f1":0.536}
- [—] Ducking langsung (mix, gap/voice) — informatif: {"gap_rms":0.0886,"note":"dialog mendominasi pita di jendela voice; bukan penentu","ratio":1.5,"voice_rms":0.0589}
- [OK] Ducking diff (BGM-band, gap/voice): {"gap_rms":0.0803,"ratio":3.11,"voice_rms":0.0258}
- [OK] Ducking dinamis (gain/0,5 dtk, gap/voice): {"mean_gain_gap":0.322,"mean_gain_voice":0.1,"ratio":3.2,"target":1.15}
> Covert template r~0,01 di F1 MAUPUN v5 — korelasi langsung tenggelam oleh voice; bukti presence Covert adalah dekomposisi + ducking, bukan r.

## G3 Loudnorm — PASS
ebur128 -13.99 LUFS, TP -3.21 dBTP (target -14.0 ±0.5, TP ≤ -1.0)
- [OK] Integrated loudness (ebur128): {"target":-14.0,"tol":0.5,"value_lufs":-13.99}
- [OK] True peak (loudnorm input_tp): {"max":-1.0,"value_dbtp":-3.21}
- [—] Loudness range (ebur128): {"value_lu":11.7}
> LUFS + true peak diukur crate ebur128 native (roadmap §8.1) — parity vs ffmpeg loudnorm: ΔLUFS ≤ 0,06, ΔTP 0,00 dB (4 render, 7 Des 2026).
> Kalibrasi master gain fframes tidak 1:1 (limiter -1 dBFS memangkas ~1,9 dB di gain 0) — selisih 0,3 LU dari target masih di dalam toleransi, tidak dikejar.

## G4 Dominance + A/V offset — PASS
1/1 cek penentu lolos
- [OK] Korelasi broadband dialog @ lag 0 (F1-vs-RAW): {"min":0.9,"r":0.914}
> xcorr SELURUH klip -5,1 ms adalah artefak (outro + beda mix), BUKAN offset A/V — yang menentukan adalah korelasi dialog @ lag 0.

## G5 Word audit — PASS
30/48 kata dalam ±3f (band v5: 23/48)
- [OK] kata dalam toleransi: {"count":30,"min_count":23,"total":48}
> Flag yang tersisa sejenis artefak metode (kata tengah kalimat, serangan lembut) — sama polanya di v5.

## G6 CUT COUNT — PASS
0 segmen hitam (blackdetect default)
- [OK] segmen hitam: {"count":0}
> blackdetect=d=0.1 default + -an (pic_th BUKAN ambang piksel — pelajaran 1 Des).

## G6b Regresi lubang-hitam (dissolve) — PASS
tidak ada frame hitam di jendela dissolve
> Ambang absolut (bukan relatif): dissolve benar antara dua scene terang tidak pernah menghasilkan frame hampir-hitam.

## G7 Frame identity — PASS
3/3 probe lolos (max mean|diff| 12)
- [OK] clip 251 (VOD 1986.68): {"via":"langsung","vs_ref_mean_diff":null,"vs_ref_r":null,"vs_vod_mean_diff":2.0,"vs_vod_r":0.996}
- [OK] clip 700 (VOD 1994.17): {"via":"langsung","vs_ref_mean_diff":null,"vs_ref_r":null,"vs_vod_mean_diff":1.86,"vs_vod_r":0.997}
- [OK] clip 1150 (VOD 2001.67): {"via":"langsung","vs_ref_mean_diff":null,"vs_ref_r":null,"vs_vod_mean_diff":2.07,"vs_vod_r":0.997}
> Probe HARUS menghindari area sticker/overlay, atau pakai F1-vs-referensi sebagai penengah (pelajaran §6.3 Fase 1: probe clip 700 tertutup 3 sticker).

## G8 VFX presence — PASS
1/1 cek VFX lolos
- [OK] sticker (700,1500) pop 251: {"min":0.05,"red_frac":0.162}

## G9 Eye-check (probe otomatis + daftar mata) — PASS
12/12 frame lolos probe angka; mata manusia tetap wajib melihat contact sheet
- [OK] frame 30: {"full_luma":117.7,"gameplay_crop_luma":140.0}
- [OK] frame 251: {"full_luma":106.7,"gameplay_crop_luma":63.2}
- [OK] frame 260: {"full_luma":109.7,"gameplay_crop_luma":64.8}
- [OK] frame 437: {"full_luma":121.1,"gameplay_crop_luma":73.1}
- [OK] frame 500: {"full_luma":123.5,"gameplay_crop_luma":74.5}
- [OK] frame 600: {"full_luma":123.6,"gameplay_crop_luma":74.4}
- [OK] frame 700: {"full_luma":123.1,"gameplay_crop_luma":74.2}
- [OK] frame 950: {"full_luma":102.9,"gameplay_crop_luma":80.9}
- [OK] frame 1000: {"full_luma":93.0,"gameplay_crop_luma":57.6}
- [OK] frame 1150: {"full_luma":81.5,"gameplay_crop_luma":66.0}
- [OK] frame 1210: {"full_luma":80.0,"gameplay_crop_luma":59.1}
- [OK] frame 1300: {"full_luma":106.9,"gameplay_crop_luma":84.7}
> Probe angka TIDAK menggantikan mata: lubang hitam Fase 1 ketemu justru karena mata melihat f500 — probe ini hanya jaring pengaman pertama.

## G10 Outro residue — PASS
5/5 frame outro benar
- [OK] frame 1150: {"expected":"TIDAK ADA","outro_blue_frac":0.0}
- [OK] frame 1210: {"expected":"TIDAK ADA","outro_blue_frac":0.0}
- [OK] frame 1260: {"expected":"ADA","outro_blue_frac":1.0}
- [OK] frame 1350: {"expected":"ADA","outro_blue_frac":1.0}
- [OK] frame 1440: {"expected":"ADA","outro_blue_frac":1.0}
> Frame 780 TIDAK dicek — outro fade-in dari hitam (v5 f780 juga 0,000).
