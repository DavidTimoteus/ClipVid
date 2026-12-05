# LAPORAN FASE 5b — STAGE 3: G7 + G1 + G4 native (gerbang tersulit)

**Status: ✅ GO — native penuh, 11/11 PASS kedua klip, 0 fallback.**
**Binary:** `target/release/clip` md5 `e8c0469b30646418403a49966a15e34b`, 30.129.568 B (stage 2: `d679a8ca…`, 29.994.664 B).
**`cargo test --release`: 42/42 PASS, 0 warning** (37 lama + 5 baru: `pixels::resize_lanczos_pil_identity_and_constant`, `sfx::median_*` ×2, `dominance::xcorr_matches_numpy_*`, `frame_identity::clip_to_vod_*`).
**Tanggal:** 5 Des 2026. **Workdir:** `fase5b-gates/`.

---

## 1. Ringkasan eksekutif

Tiga gerbang tersulit Fase 5b kini native di Rust, dan **seluruh suite 11 gerbang jalan tanpa Python sama sekali** (`kerja Python 0.0 dtk`, `build_ctx` tidak dibangun — utang double-decode Stage 2 lunas).

| Klip | Baseline Python (fresh) | Hybrid native penuh | Parity harness | Invokasi ffmpeg | Waktu |
|---|---|---|---|---|---|
| Nyolong | 11/11 PASS, 88,9 dtk, 27 inv. | 11/11 PASS, 57,6 dtk, 17 inv. | 463 identik persis + 1 dalam toleransi, 0 beda | 27 → **17** (target ≤20 ✅, Stage 2: 24) | −35% |
| Nenek | 11/11 PASS, 43,5 dtk, 12 inv. | 11/11 PASS, 29,1 dtk, 8 inv. | **102/102 bit-identik**, 0 dalam toleransi | 12 → **8** (target 8 ✅, Stage 2: 11) | −33% |
| Fixture blackhole | 7/11 FAIL (G6, G6b, G7, G9) | 7/11 FAIL (pola sama) | 463 identik + 2 dalam toleransi, 0 beda | — | — |
| Default (tanpa flag) | — | perilaku 5a murni | kanonik IDENTIK vs baseline | — | — |

**Fallback: 0.** Ketiga gerbang lolos parity penuh; tidak ada gerbang yang kembali ke Python.

Satu-satunya angka yang tidak bit-identik di seluruh suite: `decomp_peak` WOMP WOMP (Nyolong, 0,2735 vs 0,2736) — selisih mentah 4,7e-06, nilai mentah jatuh tepat di batas pembulatan 4 desimal (0,27355). Bukan divergensi logika; lihat §5.

---

## 2. Tugas 1 — G7 Frame identity: drift Lanczos, lalu replikasi PIL

### 2.1 Keputusan: crate `image` DITOLAK, resize kompatibel-PIL diimplementasi

Ukuran drift crate `image` Lanczos3 vs PIL LANCZOS pada crop_src nyata (3 probe × 2 klip):

| Probe | PIL vs_vod (mentah) | crate vs_vod (mentah) | Δd | Akibat |
|---|---|---|---|---|
| Nyolong f200 | 8,272953125 | 8,27295 | −0,00003 | aman |
| Nyolong f500 | 4,6407291667 | 4,64073 | +0,00000 | aman |
| **Nyolong f700** | **11,9959427083** | **11,9945208333** | **−0,00405** | **12,00 → 11,99 (membalik tampilan, di ambang max_diff 12)** |
| Nenek f251 | 2,0007715379 | 2,00073 | −0,00004 | aman |
| Nenek f700 | 1,8604487183 | 1,86044 | −0,00001 | aman |
| Nenek f1150 | 2,0709457215 | 2,07096 | +0,00002 | aman |

Piksel: 5,9–9,7% piksel resize crate berbeda tepat ±1 level dari PIL (max|Δ|=1). Drift 0,004 di f700 memang membalik nilai tampilannya (12,00 → 11,99) — verdict tidak berubah (keduanya < 12, lolos), tapi angka tampil tidak identik dan margin ke ambang hanya 0,004. Crate ditolak.

### 2.2 Replikasi PIL (f64, `pixels.rs::resize_lanczos_pil`)

Tiga kunci yang membuat replikasi ini akurat (ditemukan lewat prototipe numpy `work/stage3-g7-drift/proto_pil_resize.py`):

1. **Bobot dinormalisasi SETELAH dipotong ke rentang valid** di tepi (normalisasi sebelum clip → max|Δ| sampai 29).
2. **Intermediate horizontal DIBULATKAN ke u8** (`floor(x+0.5)`) sebelum pass vertikal — PIL membulatkan tiap pass, bukan f64-throughout.
3. Penjumlahan sekuensial, pembulatan akhir `floor(x+0.5)`.

Hasil vs PIL (crop resize 480×400 / 511×383):

| Probe | Piksel beda vs PIL | max\|Δ\| | d mentah Rust vs PIL | Nilai bulat |
|---|---|---|---|---|
| Nyolong f200 | 2 / 192.000 | 1 | identik (8,272953125) | 8,27 = 8,27 |
| Nyolong f500 | 1 / 192.000 | 1 | Δ 0,0000052 | 4,64 = 4,64 |
| **Nyolong f700** | **0 / 192.000** | **0** | **identik (11,995942708333333)** | **12,00 = 12,00** |
| Nenek f251 | 9 / 195.713 | 1 | Δ 0,000046 | 2,00 = 2,00 |
| Nenek f700 | 14 / 195.713 | 1 | Δ 0,000010 | 1,86 = 1,86 |
| Nenek f1150 | 7 / 195.713 | 1 | Δ 0,000016 | 2,07 = 2,07 |

Total 33 piksel beda 1 level dari ~1,17 juta piksel. Sisa 1–14 piksel bukan tie .5 (kecuali 3 kasus eksak-.5 yang PIL bulatkan half-up); mereka mengelompok di kolom tertentu — presisi bobot/urutan penjumlahan di pass horizontal. Dampak pada mean|diff| ≤ 0,00005. **Semua nilai tampil G7 (2 desimal) identik dengan PIL di kedua klip.**

Catatan: cabang downscale (`fscale = max(1, in/out)`) belum diuji pada data nyata — jangan pakai di luar G7 tanpa mengukur. Resize vs_ref adalah skala identitas (480×400 → 480×400) — eksak by construction.

### 2.3 Tabel parity G7 (Rust vs Python, nilai tampil)

| Klip | Probe | vs_vod mean\|diff\| | vs_vod r | vs_ref mean\|diff\| | via | Verdict |
|---|---|---|---|---|---|---|
| Nyolong | clip 200 | 8,27 = 8,27 | 0,833 = 0,833 | 6,03 = 6,03 | langsung | ✅ |
| Nyolong | clip 500 | 4,64 = 4,64 | 0,956 = 0,956 | 4,35 = 4,35 | langsung | ✅ |
| Nyolong | **clip 700** | **12,00 = 12,00** | −0,029 = −0,029 | 3,69 = 3,69 | penengah-ref | ✅ |
| Nenek | clip 251 | 2,00 = 2,00 | 0,996 = 0,996 | — | langsung | ✅ |
| Nenek | clip 700 | 1,86 = 1,86 | 0,997 = 0,997 | — | langsung | ✅ |
| Nenek | clip 1150 | 2,07 = 2,07 | 0,997 = 0,997 | — | langsung | ✅ |

Logika direct/arbiter identik dengan Python (termasuk `max_diff` dicetak sebagai int "12"). Fixture: clip 500 **26,11 = 26,11** (FAIL di keduanya; angka 18,89 di rencana berasal dari varian fixture/spec lama — yang berlaku sekarang 26,11), clip 700 12,06 via penengah-ref identik.

---

## 3. Tugas 2 — G1 SFX sync

Reuse `AudioCtx::decomp` + cache `band`/`env` Stage 2; template decode di-cache per path (faaah_trim.wav dipakai 5 SFX → 1 decode). Kind `env` (scratch): korelasi envelope + kontrol window `[start−300, …]` dengan quirk numpy (slice negatif → kosong) direplikasi, tidak "diperbaiki". `corr_or_nan`: kosong → NaN; panjang tidak cocok → Err (ValueError Python → gate ERROR).

### 3.1 Tabel parity G1 — Nyolong (11 SFX)

| SFX | start | via | tpl_r_f1 | tpl_r_v5 | env_r | peak/baseline | peak | baseline |
|---|---|---|---|---|---|---|---|---|
| ka-ching | 450 | template+decomp | 0,510 = | 0,548 = | 0,396 = | 20,85 = | 0,2318 = | 0,0111 = |
| scratch | 565 | +decomp | — | — | −0,064 = | 10,74 = | 0,4016 = | 0,0374 = |
| sub-bass | 566 | template+decomp | 0,814 = | 0,850 = | 0,842 = | 17,02 = | 0,0744 = | 0,0044 = |
| WOMP WOMP | 643 | template+decomp | 0,394 = | 0,358 = | 0,130 = | 3,04 = | **0,2735 vs 0,2736** | 0,0900 = |
| AKH | 674 | template+decomp | 0,335 = | 0,105 = | 0,347 = | 2,01 = | 0,3611 = | 0,1796 = |
| BRUH | 747 | template+decomp | 0,657 = | 0,731 = | 0,254 = | 1,43 = | 0,2715 = | 0,1892 = |
| Faaah #1 | 641 | +decomp | 0,159 = | 0,043 = | −0,722 = | 2,68 = | 0,3566 = | 0,1330 = |
| Faaah #2 | 666 | +decomp | 0,189 = | 0,176 = | −0,210 = | 2,16 = | 0,3611 = | 0,1675 = |
| **Faaah #3** | **691** | **+decomp** | **0,098 =** | **0,052 =** | **0,459 =** | **1,37 =** | **0,2970 =** | **0,2160 =** |
| Faaah #4 | 716 | +decomp | 0,192 = | 0,120 = | 0,684 = | 1,53 = | 0,3172 = | 0,2074 = |
| Faaah #5 | 741 | +decomp | 0,200 = | 0,192 = | −0,075 = | 1,37 = | 0,2715 = | 0,1988 = |

Nenek dun_dun (start 243): tpl_r_f1 0,340 =, env_r 0,962 =, peak/baseline 4,99 =, peak 0,1632 =, baseline 0,0327 =. Evidence decomp identik: Nyolong gain 0,446 / resid 0,0476 / f1_rms 0,1433; Nenek 0,527 / 0,0869 / 0,2139.

### 3.2 Angka mentah titik sensitif (probe `work/stage3-g1g4-verify/`)

| Titik | Python mentah | Rust mentah | Δ mentah | Kriteria |
|---|---|---|---|---|
| Faaah #3 ratio | 1,3749193459 | 1,3749202262 | **8,8e-07** | ≤ 0,005 ✅ (jauh di bawah) |
| Faaah #3 peak | 0,2970152532 | 0,2970106312 | 4,6e-06 | — |
| WOMP peak | 0,2735546684 | 0,2735499512 | 4,7e-06 | batas bulat 0,27355 (§5) |
| sub-bass ratio | 17,0192527562 | 17,0163568264 | 2,9e-03 | < 0,005 ✅ (baseline kecil 0,0044 → rasio sensitif; nilai bulat tetap 17,02 = 17,02) |
| decomp gain Nyolong | 0,4460853636 | 0,4460676251 | 1,8e-05 | — |
| decomp gain Nenek | 0,5272236466 | 0,5271290903 | 9,5e-05 | — |

Koreksi atas rencana: margin Faaah #3 di spec/render ini adalah **1,37 vs ambang 1,25 (margin 0,12)**, bukan 1,27 vs 1,25 (margin 0,01–0,02) — angka rencana berasal dari varian spec/render lain (fixture: start +3). Tidak ada masalah margin di sini.

---

## 4. Tugas 3 — G4 Dominance + A/V offset

Reuse `onset_rise`/`onset_of` yang sama dengan G5 (tanpa duplikasi logika). corr0 f64 dot product di jendela spec dengan normalisasi gabungan.

### 4.1 xcorr: korelasi langsung (opsi c) — TERBUKTI sama dengan numpy

Tidak ada rustfft di cache registry (236 crate, tidak ada rustfft) dan tidak perlu FFT hand-roll: korelasi langsung hanya di lag yang dibutuhkan (±2880 sampel, O(n·lags) ≈ 2,8e8 operasi, ~0,5 dtk/jendela di release) **identik** dengan korelasi sirkular numpy `C.xcorr_lag` — buktinya nfft ≥ 2n−1 (zero-padding) membuat suku wrap-around nol, jadi sirkular == linear untuk |lag| < n. Verifikasi di jendela nyata (`work/stage3-xcorr-verify/real_windows.json`):

| Jendela | numpy lag / peak | direct lag / peak | Δlag | Δpeak |
|---|---|---|---|---|
| batas 452 (422..482f) | −4,958333 ms / 0,8386914037313087 | −4,958333 ms / 0,8386914037313065 | 0 | 2,2e-15 |
| batas 532 (502..562f) | −5,270833 ms / 0,6380837522117653 | −5,270833 ms / 0,638083752211763 | 0 | 2,3e-15 |

Konvensi tanda diverifikasi: sinyal tertunda 100 sampel → numpy lag −2,0833 ms, r 0,99835.

### 4.2 Tabel parity G4

| Klip | Cek | Rust | Python |
|---|---|---|---|
| Nyolong | batas 452 "guys," onset | detected 454, Δ +2 (tol 2) | sama |
| Nyolong | batas 532 "Nice." onset | detected 535, Δ −3 (tol 3) | sama |
| Nyolong | xcorr 422..482f | lag −5,0 ms, r 0,839 | sama |
| Nyolong | xcorr 502..562f | lag −5,3 ms, r 0,638 | sama |
| Nyolong | corr0 broadband | **0,976** (mentah 0,9755575847) | **0,976** (mentah 0,9755443772), Δ mentah 1,3e-05 |
| Nenek | corr0 broadband | **0,914** (mentah 0,9137178816) | **0,914** (mentah 0,9137329235), Δ mentah 1,5e-05 |

Koreksi atas rencana: margin Nenek corr0 di render ini adalah **0,914 vs min 0,9 (margin 0,014)**, bukan 0,903 (margin 0,003) — angka rencana dari render lama. Δ Rust-vs-Python 1,5e-05, jauh di bawah kriteria 0,001.

---

## 5. Temuan jujur — satu-satunya angka tidak bit-identik

**WOMP WOMP `decomp_peak`: Rust 0,2735 vs Python 0,2736** (Nyolong; di fixture, BRUH + Faaah #5 yang kena, 0,2734 vs 0,2735 — pola yang sama). Nilai mentah: Python 0,2735546684 vs Rust 0,2735499512 — selisih 4,7e-06, jatuh tepat di batas pembulatan 4 desimal (0,27355). Akar: `env()` = max-abs window atas sinyal diff hasil `sosfiltfilt` + dekomposisi; gain decomp Rust vs Python berbeda 1,8e-05 (akumulasi dot product f32: numpy pairwise vs Rust sekuensial f64 atas nilai f32), sehingga max envelope bergeser ~5e-06. Ini **batas presisi f32/f64, bukan divergensi logika** — semua nilai lain (termasuk rasio peak/baseline 3,04 dan verdict SFX) identik. Tidak ada yang perlu diperbaiki: memaksa bit-identik di titik ini berarti meniru urutan akumulasi numpy bit-per-bit, biaya besar tanpa manfaat verdict. Harness mengklasifikasikannya "dalam toleransi" (Δ 0,0001 ≤ 0,0001) — jujur dilaporkan, bukan disembunyikan.

---

## 6. Tugas 4 — Hapus double-decode + integrasi

- **AudioCtx v5 lazy:** field `v5: Option<Rc<Vec<f32>>>` + `v5()`/`has_v5()`; v5 hanya di-decode saat gerbang yang membutuhkannya jalan (G1/G4/G5). Nenek (v5_final null) tidak pernah decode v5 — terbukti: 4 file audio unik, bukan 5.
- **Runner:** `run_native` mengekstrak G7 (v5 1 invokasi + src VOD 1 invokasi, atau 0 bila cache legacy lengkap) dan mengeksekusi semua 11 gerbang. `wrapper.rs`: bila **semua 11** gerbang native, `run_gates.py` **TIDAK dipanggil sama sekali** → `build_ctx` Python (decode f1/v5/raw eager) tidak dibangun → double-decode hilang. Bila sebagian native, Python tetap jalan untuk sisanya (fallback per gerbang hidup).
- **Flag `--gates-native`** kini menerima semua 11 gerbang; validasi menolak nama yang belum native. Default tanpa flag = perilaku 5a murni — terbukti kanonik IDENTIK vs baseline (`compare_gates_reports.py`).
- **Teks bantuan `clip gates`** diperbarui (stage 2 → stage 3, semua 11 native).

### Invokasi ffmpeg (dihitung shim `tools/ffmpeg_count.sh`, log di `work/ffmpeg_invocations_s3_*.log`)

| Klip | Baseline Python | Stage 2 hybrid | **Stage 3 native penuh** | Rincian Stage 3 |
|---|---|---|---|---|
| Nyolong | 27 | 24 | **17** | 1 ekstraksi gabungan (83 frame) + 1 v5 + 1 blackdetect + 2 loudnorm + 12 decode audio |
| Nenek | 12 | 11 | **8** | 1 ekstraksi gabungan (16 frame) + 1 blackdetect + 2 loudnorm + 4 decode audio |

Target tugas (Nyolong 24→20, Nenek 11→8) **terlampaui di Nyolong (17)** karena tidak ada lagi decode Python yang duplikatif. Waktu total: Nyolong 88,9 → 57,6 dtk; Nenek 43,5 → 29,1 dtk.

---

## 7. Kode (baru/diubah di `fase5b-gates/`)

| File | Isi |
|---|---|
| `src/gates/frame_identity.rs` (baru) | G7: `clip_to_vod`, `vod_idxs`, `needed_frames`, `legacy_src_paths`, `gate_frame_identity` (direct/arbiter identik Python) + unit test |
| `src/gates/sfx.rs` (baru) | G1: template cache per path, `wav_corr` f1+v5, kind `env` + kontrol window (quirk numpy direplikasi), decomp peak/baseline + `median`/`corr_or_nan` + unit test |
| `src/gates/dominance.rs` (baru) | G4: onset reuse word_audit, corr0, `xcorr_lag` korelasi langsung + unit test vs nilai numpy |
| `src/gates/pixels.rs` | `resize_lanczos_pil` (replikasi PIL f64 + round intermediate u8), `probe_luma_diff`, `crop_gray`, `load_luma` + unit test |
| `src/gates/audio.rs` | `SignalId::V5` + `v5()`/`has_v5()` lazy; `signal_f64` menangani V5 |
| `src/gates/spec.rs` | `ProbesSpec` (+crop_src/points/resize/max_diff/arbiter_max_r), `Segment=[f64;3]`, `SrcFrameCacheSpec`, `SfxSpec`, `DominanceSpec`, `ReferencesSpec.vod`, `GatesSpec` (+segments/src_frame_cache/sfx/dominance/…) + `Default` |
| `src/gates/mod.rs` | `NATIVE_GATES` = semua 11; modul `dominance`, `frame_identity`, `sfx` |
| `src/gates/runner.rs` | union frame += titik G7; `need_video`/`need_audio` mencakup G7/G1/G4; §1a ekstraksi G7; loop 11 gerbang |
| `src/wrapper.rs` | semua-11-native → skip `run_gates.py` sepenuhnya; teks bantuan stage 3 |
| `tools/compare_rs_py.py` | toleransi Stage 3: `vs_*_mean_diff` 0,2 (§3.1 revisi, jaring pengaman), `decomp_peak_baseline` 0,005, `decomp_peak/baseline` 0,0001, kunci r G1/G4/G7 |
| `examples/probe_lanczos.rs` | contoh verifikasi resize memakai fungsi lib (bukan crate) |
| `examples/probe_g1g4.rs` (baru) | angka mentah G1/G4 Rust tanpa pembulatan |

---

## 8. Bukti di `work/`

- `stage3-baseline-{nyolong,nenek}/` — baseline Python fresh 11/11 (kanonik IDENTIK vs Stage 2).
- `stage3-hybrid-{nyolong,nenek}/` — hybrid native penuh 11/11, semua `[native]`.
- `stage3-fixture-{py,rs}/` — fixture 7/11 FAIL pola sama (G6, G6b, G7, G9).
- `stage3-default-nyolong/` — default tanpa flag, kanonik IDENTIK vs baseline.
- `stage3-g7py-{nyolong,nenek}/` — baseline G7-only Python + frame.
- `stage3-g7-drift/` — `probe_pil.py`, `proto_pil_resize.py`, `pil-{nyolong,nenek}/`, `crate-{nyolong,nenek}/`, `rs-{nyolong,nenek}/` (resize Rust), `rs-{nyolong,nenek}.json`.
- `stage3-xcorr-verify/verify_real_windows.py` + `real_windows.json` — xcorr numpy vs direct di jendela nyata.
- `stage3-g1g4-verify/` — `probe_g1g4_py.py`, `py-*.json`, `rs-*.json` (angka mentah).
- `ffmpeg_invocations_s3_*.log` — hitung invokasi shim per run.
- `stage3-cargo-test-final.log` — 42/42 PASS, 0 warning.

---

## 9. Gerbang GO Stage 3 — checklist

- [x] `cargo test` hijau: **42/42** (37 lama + 5 baru), 0 warning.
- [x] G7 verdict + mean|diff|/r dalam toleransi kedua klip — **identik persis di semua 6 probe**, termasuk f700 12,00 tepat di ambang (0 piksel beda vs PIL di f700).
- [x] G1 semua angka SFX dalam toleransi — **identik kecuali 1 angka di batas bulat** (WOMP peak, Δ mentah 4,7e-06); Faaah #3 Δ mentah 8,8e-07 (kriteria ≤ 0,005).
- [x] G4 onset ±0 frame + corr0 Δ ≤ 0,001 (aktual 1,3e-05 / 1,5e-05) + xcorr lag identik, peak Δ ≤ 2,4e-15.
- [x] Fixture blackhole tetap FAIL — **G7 FAIL** (clip 500: 26,11) + G6/G6b/G9 FAIL, pola sama di Python dan Rust.
- [x] Full suite 11/11 PASS kedua klip, **native penuh, 0 fallback**.
- [x] Default tanpa flag tetap perilaku 5a (kanonik identik).
- [x] Invokasi ffmpeg turun melampaui target (Nyolong 27→17, Nenek 12→8); waktu −35%/−33%.

**Verdict Stage 3: GO.** Daftar fallback: **kosong**. Satu-satunya penyimpangan (WOMP `decomp_peak` di batas bulat 4 desimal) didokumentasikan di §5 dengan akar penyebabnya; bukan fallback, bukan kegagalan parity.

---

## 10. Catatan untuk koordinator / tahap berikut

1. **Pelajaran run basi (diulang dari Stage 2):** semua perbandingan di laporan ini memakai run FRESH dengan binary final `e8c0469b…`. Baseline Stage 3 kanonik identik dengan Stage 2 — tidak ada angka lama yang dipakai.
2. **Koreksi angka rencana:** Faaah #3 margin 0,12 (bukan 0,01–0,02) dan Nenek corr0 margin 0,014 (bukan 0,003) pada spec/render saat ini; angka rencana berasal dari varian lama. Fixture clip 500 kini 26,11 (bukan 18,89). Semua tetap lolos/FAIL sesuai harapan.
3. **Cabang downscale `resize_lanczos_pil` belum teruji** pada data nyata — bila dipakai di luar G7, ukur dulu.
4. **Tidak ada FFT** yang dibangun — korelasi langsung terbukti identik dengan numpy (Δpeak ≤ 2,4e-15) dan cukup cepat (~0,5 dtk/jendela). Bila suatu saat dibutuhkan lag-range jauh lebih lebar, tinjau ulang opsi rustfft/FFT hand-roll.
5. Binary bersama `fase0-trial` **tidak** tertimpa (binary 5b tetap di `fase5b-gates/target/release/clip`).
