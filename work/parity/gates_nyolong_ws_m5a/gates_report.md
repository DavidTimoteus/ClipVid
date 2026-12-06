# Hasil gates — Nyolong 5e (L1 Bt709 + L2 48kHz) — rebuild dari template Fase 3 + patch fase5e/src/lib.rs
**Verdik: PASS (11/11 PASS)** — 50.9 dtk
Render: `/home/hatch/workspace/motion-klip/super-engine-rust/fase5e/out/nyolong_5e.mp4` (md5 `16e642ee29adb5120ac018e8b92c53da`)

| Gerbang | Hasil | Margin | Ringkasan |
|---|---|---|---|
| G1 SFX sync | **PASS** | aman 0.0925 | 11/11 SFX terbukti di frame yang benar |
| G2 BGM presence + ducking | **PASS** | aman 0.5905 | ducking dinamis 1.83x (target >1.15x) |
| G3 Loudnorm | **PASS** | aman 0.3286 | ebur128 -14.34 LUFS, TP -4.37 dBTP (target -14.0 ±0.5, TP ≤ -1.0) |
| G4 Dominance + A/V offset | **PASS** | kritis 0.0000 | 3/3 cek penentu lolos |
| G5 Word audit | **PASS** | aman 0.2000 | 18/31 kata dalam ±3f (band v5: 15/31) |
| G6 CUT COUNT | **PASS** | aman | 0 segmen hitam (blackdetect default) |
| G6b Regresi lubang-hitam (dissolve) | **PASS** | aman 0.0722 | tidak ada frame hitam di jendela dissolve |
| G7 Frame identity | **PASS** | aman 0.3106 | 3/3 probe lolos (max mean|diff| 12) |
| G8 VFX presence | **PASS** | aman 1.9601 | 8/8 cek VFX lolos |
| G9 Eye-check (probe otomatis + daftar mata) | **PASS** | aman 1.0428 | 12/12 frame lolos probe angka; mata manusia tetap wajib melihat contact sheet |
| G10 Outro residue | **PASS** | aman 1.0000 | 5/5 frame outro benar |

## G1 SFX sync — PASS
11/11 SFX terbukti di frame yang benar
- [OK] ka-ching: {"decomp_baseline":0.0111,"decomp_env_r":0.396,"decomp_peak":0.2318,"decomp_peak_baseline":20.85,"start_frame":450,"template_lag_ms":0.0,"template_r_f1":0.51,"template_r_v5":0.548,"via":"template+decomp"}
- [OK] scratch: {"control_r":-0.379,"decomp_baseline":0.0374,"decomp_env_r":-0.064,"decomp_peak":0.4016,"decomp_peak_baseline":10.74,"start_frame":565,"template_env_r_f1":0.172,"template_env_r_v5":0.273,"via":"+decomp"}
- [OK] sub-bass: {"decomp_baseline":0.0044,"decomp_env_r":0.842,"decomp_peak":0.0744,"decomp_peak_baseline":17.02,"start_frame":566,"template_lag_ms":0.0,"template_r_f1":0.814,"template_r_v5":0.85,"via":"template+decomp"}
- [OK] WOMP WOMP: {"decomp_baseline":0.09,"decomp_env_r":0.13,"decomp_peak":0.2735,"decomp_peak_baseline":3.04,"start_frame":643,"template_lag_ms":0.0,"template_r_f1":0.394,"template_r_v5":0.358,"via":"template+decomp"}
- [OK] AKH: {"decomp_baseline":0.1796,"decomp_env_r":0.347,"decomp_peak":0.3611,"decomp_peak_baseline":2.01,"start_frame":674,"template_lag_ms":0.0,"template_r_f1":0.335,"template_r_v5":0.105,"via":"template+decomp"}
- [OK] BRUH: {"decomp_baseline":0.1892,"decomp_env_r":0.254,"decomp_peak":0.2715,"decomp_peak_baseline":1.43,"start_frame":747,"template_lag_ms":0.0,"template_r_f1":0.657,"template_r_v5":0.731,"via":"template+decomp"}
- [OK] Faaah #1: {"decomp_baseline":0.133,"decomp_env_r":-0.722,"decomp_peak":0.3566,"decomp_peak_baseline":2.68,"start_frame":641,"template_lag_ms":0.0,"template_r_f1":0.159,"template_r_v5":0.043,"via":"+decomp"}
- [OK] Faaah #2: {"decomp_baseline":0.1675,"decomp_env_r":-0.21,"decomp_peak":0.3611,"decomp_peak_baseline":2.16,"start_frame":666,"template_lag_ms":0.0,"template_r_f1":0.189,"template_r_v5":0.176,"via":"+decomp"}
- [OK] Faaah #3: {"decomp_baseline":0.216,"decomp_env_r":0.459,"decomp_peak":0.297,"decomp_peak_baseline":1.37,"start_frame":691,"template_lag_ms":0.0,"template_r_f1":0.098,"template_r_v5":0.052,"via":"+decomp"}
- [OK] Faaah #4: {"decomp_baseline":0.2074,"decomp_env_r":0.684,"decomp_peak":0.3172,"decomp_peak_baseline":1.53,"start_frame":716,"template_lag_ms":0.0,"template_r_f1":0.192,"template_r_v5":0.12,"via":"+decomp"}
- [OK] Faaah #5: {"decomp_baseline":0.1988,"decomp_env_r":-0.075,"decomp_peak":0.2715,"decomp_peak_baseline":1.37,"start_frame":741,"template_lag_ms":0.0,"template_r_f1":0.2,"template_r_v5":0.192,"via":"+decomp"}
> Template langsung gagal untuk SFX yang tenggelam di bawah dialog+BGM (scratch, Faaah) — itu keterbatasan metode, bukan cacat render; dekomposisi adalah buktinya.

## G2 BGM presence + ducking — PASS
ducking dinamis 1.83x (target >1.15x)
- [—] BGM presence Scheming Weasel 0-8s: {"template_lag_ms":0.0,"template_r_f1":0.069}
- [—] BGM presence Covert Affair 8-12.9s: {"template_lag_ms":1.0,"template_r_f1":0.017}
- [—] Ducking langsung (mix, gap/voice) — informatif: {"gap_rms":0.0706,"note":"dialog mendominasi pita di jendela voice; bukan penentu","ratio":0.69,"voice_rms":0.102}
- [OK] Ducking diff (BGM-band, gap/voice): {"gap_rms":0.0202,"ratio":1.65,"voice_rms":0.0122}
- [OK] Ducking dinamis (gain/0,5 dtk, gap/voice): {"mean_gain_gap":0.334,"mean_gain_voice":0.183,"ratio":1.83,"target":1.15}
> Covert template r~0,01 di F1 MAUPUN v5 — korelasi langsung tenggelam oleh voice; bukti presence Covert adalah dekomposisi + ducking, bukan r.

## G3 Loudnorm — PASS
ebur128 -14.34 LUFS, TP -4.37 dBTP (target -14.0 ±0.5, TP ≤ -1.0)
- [OK] Integrated loudness (ebur128): {"target":-14.0,"tol":0.5,"value_lufs":-14.34}
- [OK] True peak (loudnorm input_tp): {"max":-1.0,"value_dbtp":-4.37}
- [—] Loudness range (ebur128): {"value_lu":8.5}
> LUFS + true peak diukur crate ebur128 native (roadmap §8.1) — parity vs ffmpeg loudnorm: ΔLUFS ≤ 0,06, ΔTP 0,00 dB (4 render, 7 Des 2026).
> Kalibrasi master gain fframes tidak 1:1 (limiter -1 dBFS memangkas ~1,9 dB di gain 0) — selisih 0,3 LU dari target masih di dalam toleransi, tidak dikejar.

## G4 Dominance + A/V offset — PASS
3/3 cek penentu lolos
- [OK] batas 452: "guys," onset: {"delta_frames":2,"detected_frame":454,"tol_frames":2}
- [OK] batas 532: "Nice." onset: {"delta_frames":-3,"detected_frame":535,"tol_frames":3}
- [—] xcorr F1-vs-v5 jendela 422..482f: {"lag_ms":-5.0,"r":0.839}
- [—] xcorr F1-vs-v5 jendela 502..562f: {"lag_ms":-5.3,"r":0.638}
- [OK] Korelasi broadband dialog @ lag 0 (F1-vs-RAW): {"min":0.9,"r":0.976}
> xcorr SELURUH klip -5,1 ms adalah artefak (outro + beda mix), BUKAN offset A/V — yang menentukan adalah korelasi dialog @ lag 0.

## G5 Word audit — PASS
18/31 kata dalam ±3f (band v5: 15/31)
- [OK] kata dalam toleransi: {"count":18,"min_count":15,"total":31}
> Flag yang tersisa sejenis artefak metode (kata tengah kalimat, serangan lembut) — sama polanya di v5.

## G6 CUT COUNT — PASS
0 segmen hitam (blackdetect default)
- [OK] segmen hitam: {"count":0}
> blackdetect=d=0.1 default + -an (pic_th BUKAN ambang piksel — pelajaran 1 Des).

## G6b Regresi lubang-hitam (dissolve) — PASS
tidak ada frame hitam di jendela dissolve
- [OK] dissolve 452: frame 422: {"full_luma":80.7,"gameplay_crop_luma":46.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 424: {"full_luma":73.5,"gameplay_crop_luma":41.3,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 426: {"full_luma":66.9,"gameplay_crop_luma":37.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 428: {"full_luma":60.8,"gameplay_crop_luma":33.6,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 430: {"full_luma":55.5,"gameplay_crop_luma":30.2,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 432: {"full_luma":50.6,"gameplay_crop_luma":26.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 434: {"full_luma":46.8,"gameplay_crop_luma":22.7,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 436: {"full_luma":43.5,"gameplay_crop_luma":19.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 438: {"full_luma":41.4,"gameplay_crop_luma":16.5,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 440: {"full_luma":40.3,"gameplay_crop_luma":14.9,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 442: {"full_luma":39.6,"gameplay_crop_luma":13.5,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 444: {"full_luma":39.6,"gameplay_crop_luma":12.9,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 446: {"full_luma":40.9,"gameplay_crop_luma":13.4,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 448: {"full_luma":42.3,"gameplay_crop_luma":13.9,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 450: {"full_luma":43.9,"gameplay_crop_luma":14.5,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 452: {"full_luma":45.1,"gameplay_crop_luma":15.7,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 454: {"full_luma":47.4,"gameplay_crop_luma":16.4,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 456: {"full_luma":47.7,"gameplay_crop_luma":16.6,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 458: {"full_luma":47.9,"gameplay_crop_luma":16.9,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 460: {"full_luma":47.7,"gameplay_crop_luma":16.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 462: {"full_luma":47.8,"gameplay_crop_luma":17.0,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 464: {"full_luma":48.5,"gameplay_crop_luma":17.7,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 466: {"full_luma":48.5,"gameplay_crop_luma":17.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 468: {"full_luma":48.9,"gameplay_crop_luma":18.4,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 470: {"full_luma":49.6,"gameplay_crop_luma":19.3,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 472: {"full_luma":50.0,"gameplay_crop_luma":19.7,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 474: {"full_luma":50.7,"gameplay_crop_luma":20.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 476: {"full_luma":51.3,"gameplay_crop_luma":20.6,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 478: {"full_luma":51.5,"gameplay_crop_luma":21.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 480: {"full_luma":50.7,"gameplay_crop_luma":21.3,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 452: frame 482: {"full_luma":51.6,"gameplay_crop_luma":22.0,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 502: {"full_luma":55.1,"gameplay_crop_luma":20.2,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 504: {"full_luma":51.9,"gameplay_crop_luma":18.0,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 506: {"full_luma":49.3,"gameplay_crop_luma":17.2,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 508: {"full_luma":46.8,"gameplay_crop_luma":16.4,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 510: {"full_luma":44.9,"gameplay_crop_luma":15.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 512: {"full_luma":43.2,"gameplay_crop_luma":16.3,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 514: {"full_luma":41.7,"gameplay_crop_luma":16.2,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 516: {"full_luma":41.1,"gameplay_crop_luma":16.0,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 518: {"full_luma":40.8,"gameplay_crop_luma":16.6,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 520: {"full_luma":40.5,"gameplay_crop_luma":16.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 522: {"full_luma":40.0,"gameplay_crop_luma":16.7,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 524: {"full_luma":40.1,"gameplay_crop_luma":17.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 526: {"full_luma":40.8,"gameplay_crop_luma":17.2,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 528: {"full_luma":42.2,"gameplay_crop_luma":17.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 530: {"full_luma":44.3,"gameplay_crop_luma":18.6,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 532: {"full_luma":45.8,"gameplay_crop_luma":19.4,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 534: {"full_luma":45.9,"gameplay_crop_luma":19.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 536: {"full_luma":46.4,"gameplay_crop_luma":20.3,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 538: {"full_luma":46.6,"gameplay_crop_luma":20.3,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 540: {"full_luma":45.6,"gameplay_crop_luma":20.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 542: {"full_luma":46.0,"gameplay_crop_luma":20.2,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 544: {"full_luma":46.1,"gameplay_crop_luma":20.0,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 546: {"full_luma":46.0,"gameplay_crop_luma":19.8,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 548: {"full_luma":46.3,"gameplay_crop_luma":20.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 550: {"full_luma":46.2,"gameplay_crop_luma":19.9,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 552: {"full_luma":46.1,"gameplay_crop_luma":19.9,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 554: {"full_luma":46.4,"gameplay_crop_luma":20.0,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 556: {"full_luma":46.4,"gameplay_crop_luma":20.1,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 558: {"full_luma":46.3,"gameplay_crop_luma":20.0,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 560: {"full_luma":46.4,"gameplay_crop_luma":20.4,"min_full_luma":8,"min_game_luma":12}
- [OK] dissolve 532: frame 562: {"full_luma":46.2,"gameplay_crop_luma":20.4,"min_full_luma":8,"min_game_luma":12}
> Ambang absolut (bukan relatif): dissolve benar antara dua scene terang tidak pernah menghasilkan frame hampir-hitam.

## G7 Frame identity — PASS
3/3 probe lolos (max mean|diff| 12)
- [OK] clip 200 (VOD 953.25): {"via":"langsung","vs_ref_mean_diff":6.03,"vs_ref_r":0.909,"vs_vod_mean_diff":8.27,"vs_vod_r":0.833}
- [OK] clip 500 (VOD 1005.56): {"via":"langsung","vs_ref_mean_diff":4.35,"vs_ref_r":0.809,"vs_vod_mean_diff":4.64,"vs_vod_r":0.956}
- [OK] clip 700 (VOD 1182.10): {"via":"langsung","vs_ref_mean_diff":3.69,"vs_ref_r":0.932,"vs_vod_mean_diff":12.0,"vs_vod_r":-0.029}
> Probe HARUS menghindari area sticker/overlay, atau pakai F1-vs-referensi sebagai penengah (pelajaran §6.3 Fase 1: probe clip 700 tertutup 3 sticker).

## G8 VFX presence — PASS
8/8 cek VFX lolos
- [OK] sticker (70,1060) pop 644: {"min":0.05,"red_frac":0.148}
- [OK] sticker (640,1080) pop 669: {"min":0.05,"red_frac":0.148}
- [OK] sticker (110,1330) pop 694: {"min":0.05,"red_frac":0.149}
- [OK] sticker (600,1380) pop 719: {"min":0.05,"red_frac":0.148}
- [OK] sticker (330,1620) pop 744: {"min":0.05,"red_frac":0.149}
- [OK] cash-pop f470: {"gold_frac":0.29,"min":0.02}
- [OK] badge f460: {"green_frac":0.247,"min":0.02}
- [OK] gold flash luma lift: {"frames":[566,570],"lift":38.66,"min":2.0}

## G9 Eye-check (probe otomatis + daftar mata) — PASS
12/12 frame lolos probe angka; mata manusia tetap wajib melihat contact sheet
- [OK] frame 200: {"full_luma":70.0,"gameplay_crop_luma":50.2}
- [OK] frame 437: {"full_luma":42.7,"gameplay_crop_luma":18.1}
- [OK] frame 460: {"full_luma":47.7,"gameplay_crop_luma":16.8}
- [OK] frame 470: {"full_luma":49.6,"gameplay_crop_luma":19.3}
- [OK] frame 500: {"full_luma":55.4,"gameplay_crop_luma":21.8}
- [OK] frame 517: {"full_luma":40.9,"gameplay_crop_luma":16.3}
- [OK] frame 527: {"full_luma":41.2,"gameplay_crop_luma":17.3}
- [OK] frame 568: {"full_luma":45.7,"gameplay_crop_luma":20.4}
- [OK] frame 600: {"full_luma":48.5,"gameplay_crop_luma":22.7}
- [OK] frame 650: {"full_luma":56.7,"gameplay_crop_luma":37.1}
- [OK] frame 750: {"full_luma":59.6,"gameplay_crop_luma":75.7}
- [OK] frame 800: {"full_luma":91.6,"gameplay_crop_luma":84.7}
> Probe angka TIDAK menggantikan mata: lubang hitam Fase 1 ketemu justru karena mata melihat f500 — probe ini hanya jaring pengaman pertama.

## G10 Outro residue — PASS
5/5 frame outro benar
- [OK] frame 700: {"expected":"TIDAK ADA","outro_blue_frac":0.0}
- [OK] frame 770: {"expected":"TIDAK ADA","outro_blue_frac":0.0}
- [OK] frame 800: {"expected":"ADA","outro_blue_frac":1.0}
- [OK] frame 900: {"expected":"ADA","outro_blue_frac":1.0}
- [OK] frame 1000: {"expected":"ADA","outro_blue_frac":1.0}
> Frame 780 TIDAK dicek — outro fade-in dari hitam (v5 f780 juga 0,000).
