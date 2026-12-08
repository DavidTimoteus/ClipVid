# LAPORAN FASE 5b — KONSOLIDASI AKHIR: semua 11 gerbang native

**Status: ✅ GO — Fase 5b SELESAI.**
**Binary final:** `target/release/clip` md5 `e8c0469b30646418403a49966a15e34b`, 30.129.568 B (sama dengan Stage 3 — TIDAK di-rebuild di Stage 4; md5 diverifikasi ulang di awal dan di akhir Stage 4).
**`cargo test --release`: 42/42 PASS, 0 warning** (di-rerun di Stage 4 dengan binary final).
**Tanggal:** 5 Des 2026. **Workdir:** `fase5b-gates/`.
**Laporan stage:** `LAPORAN_FASE5B_STAGE1.md` (315 baris), `LAPORAN_FASE5B_STAGE2.md` (389 baris), `LAPORAN_FASE5B_STAGE3.md`.
**Rencana:** `../RENCANA-FASE5-FULL-RUST.md` §6 Fase 5b + §3.1 (toleransi) + §3.3 (urutan port) + §8 (keputusan Boss Q1–Q6).

---

## 1. Ringkasan eksekutif

Fase 5b mem-port seluruh 11 gerbang `clip gates` dari Python ke Rust native, bertahap urutan risiko-naik (§3.3): Stage 1 G6/G3/G10/G8/G6b/G9 → Stage 2 G5/G2 → Stage 3 G7/G1/G4. Stage 4 (laporan ini) adalah integrasi + verifikasi akhir dengan run FRESH memakai binary final — bukan run lama yang dipakai ulang.

| Klip | Baseline Python (fresh Stage 4) | Hybrid native penuh (fresh Stage 4) | Parity harness | Invokasi ffmpeg | Waktu |
|---|---|---|---|---|---|
| Nyolong | 11/11 PASS, 85,6 dtk, 27 inv. | 11/11 PASS, 57,5 dtk, 17 inv. | **463 identik persis + 1 dalam toleransi, 0 beda** | 27 → **17** | −33% |
| Nenek | 11/11 PASS, 44,1 dtk, 12 inv. | 11/11 PASS, 27,2 dtk, 8 inv. | **102/102 bit-identik**, 0 dalam toleransi | 12 → **8** | −38% |
| Fixture blackhole | 7/11 PASS, 4 FAIL (G6, G6b, G7, G9), 116,4 dtk | 7/11 PASS, 4 FAIL (pola sama), 70,6 dtk | **463 identik + 2 dalam toleransi, 0 beda** | — | −39% |
| Default (tanpa flag) | — | perilaku 5a murni | kanonik IDENTIK vs baseline | — | — |

**Fallback: 0.** Semua 11 gerbang native; tidak ada gerbang yang kembali ke Python. `run_gates.py` tidak dipanggil sama sekali pada run native penuh (`kerja Python 0.0 dtk`).

**Bukti run-basi dikesampingkan:** semua laporan Stage 4 di `work/stage4-*` adalah run FRESH dengan binary final `e8c0469b…`, dan semuanya **kanonik IDENTIK** dengan run verifikasi koordinator `work/verify3-*` (baseline + hybrid, kedua klip) dan `work/stage3-fixture-rs` (fixture) — tanpa `elapsed_s`. Tidak ada satu angka pun dari laporan Stage 1–3 yang dipakai tanpa run ulang.

---

## 2. Hasil akhir per gerbang — native vs subprocess

| Gerbang | Stage port | Native? | Nyolong | Nenek | Fixture |
|---|---|---|---|---|---|
| G1 SFX sync | 3 | ✅ native | PASS 11/11 SFX | PASS 1/1 (dun_dun) | PASS (angka dalam toleransi, §5) |
| G2 BGM presence + ducking | 2 | ✅ native | PASS 1,83x | PASS 3,20x | PASS |
| G3 Loudnorm | 1 | ✅ native | PASS −14,3 LUFS | PASS −14,0 LUFS | PASS |
| G4 Dominance + A/V offset | 3 | ✅ native | PASS 3/3 | PASS 1/1 | PASS |
| G5 Word audit | 2 | ✅ native | PASS 18/31 kata | PASS 30/48 kata | PASS |
| G6 CUT COUNT | 1 | ✅ native | PASS 0 segmen | PASS 0 segmen | **FAIL** 1 segmen |
| G6b Regresi lubang-hitam | 1 | ✅ native | PASS 62/62 cek | PASS (0 cek, boundaries kosong) | **FAIL** 7 frame hitam |
| G7 Frame identity | 3 | ✅ native | PASS 3/3 probe | PASS 3/3 probe | **FAIL** clip 500: 26,11 |
| G8 VFX presence | 1 | ✅ native | PASS 8/8 | PASS 1/1 | PASS |
| G9 Eye-check | 1 | ✅ native | PASS 12/12 probe | PASS 12/12 probe | **FAIL** 11/12 |
| G10 Outro residue | 1 | ✅ native | PASS 5/5 | PASS 5/5 | PASS |

**SEMUA 11 native, 0 fallback.** Daftar fallback: **kosong** (lihat §9).

Cara pakai (lihat `README-5B.md`):

```bash
clip gates --spec <spec.json> --out <dir> \
  --gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10
```

Default tanpa `--gates-native` = perilaku 5a murni (semua Python) — terbukti kanonik IDENTIK vs baseline (§6).

---

## 3. Parity per gerbang (angka FRESH Stage 4)

Harness `tools/compare_rs_py.py` (exit 0 = verdict identik + semua angka identik/dalam toleransi §3.1). Ringkasan harness per klip: Nyolong **463 identik persis + 1 dalam toleransi + 0 beda**; Nenek **102 identik persis + 0 dalam toleransi + 0 beda**; fixture **463 identik + 2 dalam toleransi + 0 beda**.

### 3.1 Nyolong (render `851b5660…`, spec `nyolong_template_5e.json`)

| Gerbang | Hasil Stage 4 (Rust = Python) |
|---|---|
| G1 | 11/11 SFX; semua angka identik kecuali WOMP WOMP `decomp_peak` 0,2735 vs 0,2736 (§5). Faaah #3 ratio 1,37 (margin 0,12 vs ambang 1,25 — koreksi atas rencana, §7). Evidence decomp identik: gain 0,446 / resid 0,0476 / f1_rms 0,1433 |
| G2 | ducking dinamis 1,83x; semua angka identik persis |
| G3 | −14,3 LUFS / TP −4,37 dBTP; evidence ebur128 + loudnorm identik |
| G4 | onset batas 452 detected 454 (Δ +2, tol 2), batas 532 detected 535 (Δ −3, tol 3); xcorr −5,0 ms r 0,839 dan −5,3 ms r 0,638; corr0 broadband **0,976** (Δ mentah Rust-vs-Python 1,3e-05) |
| G5 | 18/31 kata dalam ±3f (band v5: 15/31); `delta_frames` IDENTIK di semua kata |
| G6 | 0 segmen hitam |
| G6b | 62/62 cek, tidak ada frame hitam di jendela dissolve |
| G7 | 3/3 probe: clip 200 8,27 (r 0,833), clip 500 4,64 (r 0,956), **clip 700 12,00 (r −0,029) — via "langsung"** (koreksi teks Stage 3, §8); vs_ref 6,03 / 4,35 / 3,69 |
| G8 | 8/8 cek VFX (red 0,148–0,149; gold 0,29; green 0,247; lift 38,66) |
| G9 | 12/12 probe; sheet 1080×1440 JPEG; `eye_check_human_required: true` |
| G10 | 5/5 frame outro benar |

### 3.2 Nenek v2 5e (render `e9df84bf…`, spec `nenek_v2_5e.json`)

| Gerbang | Hasil Stage 4 (Rust = Python, 102/102 bit-identik) |
|---|---|
| G1 | dun_dun (start 243): tpl_r_f1 0,340, env_r 0,962, peak/baseline 4,99, peak 0,1632, baseline 0,0327 |
| G2 | ducking dinamis 3,20x |
| G3 | −14,0 LUFS / TP −3,22 dBTP |
| G4 | corr0 broadband **0,914** (margin 0,014 vs min 0,9 — koreksi atas rencana, §7; Δ mentah 1,5e-05) |
| G5 | 30/48 kata dalam ±3f (band v5: 23/48) |
| G6 | 0 segmen hitam |
| G6b | boundaries kosong → 0 cek (sama seperti Python) |
| G7 | 3/3 probe: clip 251 2,00 (r 0,996), clip 700 1,86 (r 0,997), clip 1150 2,07 (r 0,997) |
| G8 | 1/1 cek VFX (red 0,162) |
| G9 | 12/12 probe |
| G10 | 5/5 frame outro benar |

### 3.3 Fixture blackhole (render `050a51f7…`, spec `nyolong_blackhole_fixture.json`)

Fixture negatif tetap FAIL dengan pola yang sama di Rust dan Python: **7/11 PASS, 4 FAIL (G6, G6b, G7, G9)** — frasa yang benar adalah "7/11 PASS, 4 FAIL", bukan "7/11 FAIL" (koreksi teks Stage 3, §8). Detail FAIL (identik di keduanya): G6 1 segmen hitam; G6b 7 frame hitam di jendela dissolve; G7 clip 500 **26,11** (vs_ref 22,73, via "gagal"; clip 700 12,06 via penengah-ref — di fixture arbiter memang dipakai); G9 11/12 frame lolos (f500 hitam). Parity: 463 identik + 2 dalam toleransi (BRUH + Faaah #5 `decomp_peak` 0,2734 vs 0,2735 — pola batas-bulat yang sama, §5), 0 beda.

---

## 4. Waktu run + invokasi ffmpeg (sebelum vs sesudah)

Waktu = `elapsed_s` di `gates_report.json` (wall total). Peringatan jujur yang sama seperti Stage 1–3: waktu absolut tidak stabil antar-run (beban VM bersama); yang stabil adalah jumlah invokasi ffmpeg dan struktur penghematannya.

| Run | Baseline Python | Native penuh | Hemat | Invokasi ffmpeg |
|---|---|---|---|---|
| Nyolong | 85,6 dtk | **57,5 dtk** | −33% | **27 → 17** |
| Nenek | 44,1 dtk | **27,2 dtk** | −38% | **12 → 8** |
| Fixture | 116,4 dtk | **70,6 dtk** | −39% | (tidak dihitung shim; struktur sama dengan Nyolong) |

Perbandingan dengan run sebelumnya (run FRESH masing-masing sesi, binary berbeda di Stage 1–2):

| Sesi | Nyolong Python → native | Nenek Python → native |
|---|---|---|
| Stage 1 (6 gerbang) | 87,7 → 67,0 dtk (27→23 inv.) | 44,7 → 35,1 dtk (12→10 inv.) |
| Stage 2 (8 gerbang) | — (464 exact) | — |
| Stage 3 (11 gerbang) | 88,9 → 57,6 dtk (27→17 inv.) | 43,5 → 29,1 dtk (12→8 inv.) |
| Verifikasi koordinator (11 gerbang) | 88,0 → 61,2 dtk | 47,5 → 27,8 dtk |
| **Stage 4 (11 gerbang)** | **85,6 → 57,5 dtk (27→17 inv.)** | **44,1 → 27,2 dtk (12→8 inv.)** |

Rincian invokasi native penuh (dihitung shim `tools/ffmpeg_count.sh`, log `work/ffmpeg_invocations_stage4_*.log`): Nyolong 17 = 1 ekstraksi gabungan (83 frame) + 1 v5 + 1 blackdetect + 2 loudnorm + 12 decode audio; Nenek 8 = 1 ekstraksi gabungan (16 frame) + 1 blackdetect + 2 loudnorm + 4 decode audio. Penghematan datang dari menghilangkan decode-prefix berulang + decode audio Python yang duplikatif (double-decode lunas di Stage 3), bukan dari bahasa Rust.

---

## 5. Temuan jujur — satu-satunya angka tidak bit-identik

**`decomp_peak` G1 jatuh tepat di batas pembulatan 4 desimal** — satu-satunya penyimpangan dari bit-identik di seluruh suite (3 kemunculan, pola yang sama):

| Kemunculan | Python | Rust | Δ mentah |
|---|---|---|---|
| Nyolong WOMP WOMP | 0,2736 (mentah 0,2735546684) | 0,2735 (mentah 0,2735499512) | 4,7e-06 |
| Fixture BRUH | 0,2735 | 0,2734 | ~5e-06 |
| Fixture Faaah #5 | 0,2735 | 0,2734 | ~5e-06 |

Akar (Stage 3 §5, tidak berubah): `env()` = max-abs window atas sinyal diff hasil `sosfiltfilt` + dekomposisi; gain decomp Rust vs Python berbeda ~1,8e-05 (akumulasi dot product f32: numpy pairwise vs Rust sekuensial f64 atas nilai f32), sehingga max envelope bergeser ~5e-06 melewati batas pembulatan 0,27355. Ini **batas presisi f32/f64, bukan divergensi logika** — semua nilai lain (termasuk rasio peak/baseline 3,04 / 1,43 / 1,37 dan verdict SFX) identik. Harness mengklasifikasikannya "dalam toleransi" (Δ tampil 0,0001 ≤ 0,0001). Tidak ada yang perlu diperbaiki: memaksa bit-identik di titik ini berarti meniru urutan akumulasi numpy bit-per-bit, biaya besar tanpa manfaat verdict.

---

## 6. Default tanpa flag tetap perilaku 5a

Run `work/stage4-default-nyolong/` (tanpa `--gates-native`): 11/11 PASS, **kanonik IDENTIK** vs baseline Stage 4 (`compare_gates_reports.py`, tanpa `elapsed_s`), 0 gerbang `[native]` di ringkasan konsol, kerja Python 87,7 dtk. Perilaku 5a tidak berubah oleh kehadiran kode native.

---

## 7. Koreksi atas rencana (angka margin + fixture)

Angka-angka ini sudah dikoreksi di Stage 3 dan dikonfirmasi ulang oleh run FRESH Stage 4 — dicatat di sini supaya laporan final tidak mengulangi angka rencana yang basi:

| Item | Angka rencana (lama) | Angka benar (spec/render saat ini) |
|---|---|---|
| G1 Faaah #3 margin | 1,27 vs ambang 1,25 (margin 0,01–0,02) | **1,37 vs 1,25 (margin 0,12)** — ratio mentah 1,37492, Δ Rust-vs-Python 8,8e-07 |
| G4 Nenek corr0 margin | 0,903 vs min 0,9 (margin 0,003) | **0,914 vs 0,9 (margin 0,014)** — Δ mentah 1,5e-05 |
| G7 fixture clip 500 | 18,89 | **26,11** (FAIL di Rust dan Python) |
| G7 Nyolong f700 | 12,02 (di rencana §8: "lolos via arbiter") | **12,00 via "langsung"** (replikasi PIL 0 piksel beda vs PIL di f700; nilai tampil identik) |

Tidak ada masalah margin di titik-titik ini; semuanya tetap lolos/FAIL sesuai harapan.

---

## 8. Koreksi 2 kesalahan teks di laporan Stage 3

Ditemukan koordinator; **jangan diulangi** — laporan final ini memakai frasa yang benar:

1. **Fixture "7/11 FAIL" → yang benar "7/11 PASS, 4 FAIL".** Tabel §1 Stage 3 menulis fixture "7/11 FAIL (G6, G6b, G7, G9)". Verdict keseluruhan fixture memang FAIL, tapi 7 dari 11 gerbang PASS dan hanya 4 yang FAIL (G6, G6b, G7, G9). Laporan ini (§1, §3.3) menulis "7/11 PASS, 4 FAIL".
2. **Nyolong f700 via "penengah-ref" → yang benar via "langsung".** Tabel §2.3 Stage 3 menulis Nyolong clip 700 via "penengah-ref". JSON Rust DAN Python (Stage 3, verifikasi koordinator, dan Stage 4 fresh) menulis `"via": "langsung"` untuk ketiga probe Nyolong (200/500/700). Yang via "penengah-ref" adalah clip 700 pada **fixture** (12,06) — bukan pada render final. Angka tidak terpengaruh oleh kedua koreksi ini.

---

## 9. Daftar fallback

**Kosong.** Tidak ada gerbang yang gagal parity setelah iterasi perbaikan; tidak ada gerbang yang tetap Python. Mekanisme fallback per gerbang (Python via wrapper 5a bila gerbang tidak disebut di `--gates-native`) tetap hidup di kode sebagai jaring pengaman, tapi **tidak terpakai** pada run native penuh — `run_gates.py` tidak dipanggil sama sekali.

---

## 10. Pelajaran toolchain + pelajaran run-basi

### 10.1 Toolchain (Stage 4)

- Kondisi awal Stage 4: `cargo`/`rustc` 1.100.1 ada di `~/.cargo/bin` (tetap TIDAK di PATH default); `libx264.so.163` ada (sudah dipulihkan koordinator saat verifikasi Stage 3); **`nasm`/`yasm`/`clang` HILANG lagi** (reset image sistem ke-6 kalinya untuk toolchain apt — pola yang sama seperti Stage 1–3 dan 5e).
- Dipulihkan di Stage 4: `apt-get update` (72,4 MB dalam 13 mnt 3 dtk — proxy lambat, bukan hang; pola yang sama dengan Stage 1: 72,3 MB dalam 12 mnt 43 dtk) + `apt-get install -y nasm yasm clang` → nasm 2.16.01, yasm, clang 18.1.3 (llvm-18). `libx264-163` TIDAK perlu di-install ulang kali ini (sudah ada dari pemulihan koordinator); .deb persisten tetap di `~/workspace/tools/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb`.
- **Tidak ada rebuild di Stage 4** — binary final `e8c0469b…` dari Stage 3 dipakai apa adanya (md5 diverifikasi di awal dan di akhir sesi, tetap sama). Pemulihan toolchain di sini bersifat kesiapan (bila suatu saat rebuild dibutuhkan), bukan prasyarat run.
- Jangan `cargo clean` target dir bersama (`fase0-trial/target`). Build 5b memakai `fase5b-gates/target` sendiri.

### 10.2 Pelajaran run-basi (diulang dari Stage 2, ditegakkan di Stage 4)

Semua perbandingan di laporan ini memakai run FRESH dengan binary final. Buktinya: baseline Stage 4 kanonik IDENTIK dengan baseline verifikasi koordinator (Nyolong + Nenek), hybrid Stage 4 kanonik IDENTIK dengan hybrid verifikasi koordinator, dan fixture-Rust Stage 4 kanonik IDENTIK dengan fixture-Rust Stage 3. Bila suatu angka di laporan ini tampak berbeda dari laporan stage sebelumnya, yang berlaku adalah angka Stage 4 (run segar) — dan dalam kasus ini tidak ada yang berbeda.

### 10.3 Batasan yang masih berlaku (dari Stage 1–3)

- **Cabang downscale `resize_lanczos_pil` belum teruji** pada data nyata — jangan pakai di luar G7 tanpa mengukur.
- **Contact sheet G9 tidak md5-identik** dengan PIL (resize CatmullRom + zune-jpeg vs BICUBIC + libjpeg) — by design; yang di-parity-kan hanya angka probe + verdict + daftar frame.
- **Tidak ada FFT** — korelasi langsung terbukti identik dengan numpy sirkular (Δpeak ≤ 2,4e-15, lag identik); cukup cepat (~0,5 dtk/jendela). Bila suatu saat dibutuhkan lag-range jauh lebih lebar, tinjau ulang opsi rustfft/FFT hand-roll.
- **`worst_frame` G6b menyimpan float mentah** — di semua run sejauh ini identik persis; selisih ulp terakhir secara teoretis mungkin di klip lain (harness menoleransi |Δluma| ≤ 0,1).
- **Waktu hemat bersifat indikatif** — waktu absolut run-to-run tidak stabil; yang stabil adalah jumlah invokasi ffmpeg.
- **Tidak ada uji beban konkuren** — semua run berurutan; peringatan suite "jangan jalankan dua run bersamaan" dipatuhi.

---

## 11. Gerbang GO Fase 5b — checklist akhir

| Kriteria GO (RENCANA §6) | Hasil |
|---|---|
| Verdict identik 11/11 di Nyolong v5 + Nenek v2 | ✅ 11/11 PASS keduanya, Rust = Python |
| Semua angka dalam toleransi §3.1 | ✅ Nyolong 463 identik + 1 dalam toleransi; Nenek 102/102 bit-identik; 0 di luar toleransi |
| Fixture blackhole tetap FAIL | ✅ 7/11 PASS, 4 FAIL (G6, G6b, G7, G9) — pola sama di Rust dan Python |
| `cargo test` hijau | ✅ **42/42 PASS, 0 warning** (rerun Stage 4) |
| Default tanpa flag tetap perilaku 5a | ✅ kanonik IDENTIK vs baseline |
| Invokasi ffmpeg turun | ✅ Nyolong 27→17, Nenek 12→8 (target Stage 3: ≤20 / 8 — terlampaui di Nyolong) |
| Kerja Python 0,0 dtk pada run native penuh | ✅ kedua klip + fixture |
| Exit code benar | ✅ 0 bila semua PASS, 1 bila ada FAIL (diuji: fixture G6b-only → 1, Nyolong G6-only → 0) |

**Verdict akhir Fase 5b: ✅ GO.** Semua 11 gerbang native, 0 fallback, parity dalam toleransi §3.1 (bahkan 565 dari 566 angka perbandingan di kedua klip identik persis — hanya 1 angka di batas bulat), fixture negatif tetap FAIL dengan pola sama, `cargo test` hijau, default 5a utuh. Tidak ada jalan parsial yang perlu diambil: hibrida permanen (rencana NO-GO §6) **tidak terjadi** — fase selesai penuh, bukan parsial.

---

## 12. File + bukti

Workdir `fase5b-gates/`:

- **`LAPORAN_FASE5B.md`** (ini) + `LAPORAN_FASE5B_STAGE1/2/3.md` + `README-5B.md` (ter-update ke status akhir Stage 4).
- `src/gates/*.rs` — 11 gerbang native + infrastruktur bersama (luma 601 Pillow eksak, `sosfilt`/`sosfiltfilt`, `resize_lanczos_pil`, xcorr langsung, `AudioCtx` lazy v5, runner + wrapper `--gates-native`).
- `tools/compare_rs_py.py` — harness parity (3 angka terpisah: identik / dalam-toleransi / beda); `tools/compare_gates_reports.py` — perbandingan kanonik; `tools/ffmpeg_count.sh` + `work/ffmpeg-shim/` — hitung invokasi.
- `work/stage4-*` (bukti Stage 4, JANGAN ditimpa — run FRESH binary final):
  - `stage4-baseline-{nyolong,nenek}/` — baseline Python 11/11 (kanonik IDENTIK vs `verify3-baseline-*`).
  - `stage4-hybrid-{nyolong,nenek}/` — hybrid native penuh 11/11, semua `[native]` (kanonik IDENTIK vs `verify3-hybrid-*`).
  - `stage4-fixture-{rs,py}/` — fixture 7/11 PASS, 4 FAIL pola sama (RS kanonik IDENTIK vs `stage3-fixture-rs`).
  - `stage4-default-nyolong/` — default tanpa flag, kanonik IDENTIK vs baseline.
  - `stage4-exit-check{,2}/` — propagasi exit code (FAIL → 1, PASS → 0).
  - `ffmpeg_invocations_stage4_{baseline,hybrid}_{nyolong,nenek}.log` — hitung invokasi shim per run.
- `work/verify3-*` tetap utuh (bukti verifikasi koordinator — tidak ditimpa).
- Binary final `target/release/clip` md5 `e8c0469b…` (30.129.568 B). `fase3-skill/template/` dan `fase5a-wrapper/` **tidak diubah** di tempat.

---

## 13. Catatan untuk koordinator / tahap berikut

1. **Fase 5b selesai penuh.** Tidak ada utang parity, tidak ada fallback, tidak ada gerbang yang tertinggal di Python. Yang tersisa dari Fase 5 adalah 5c (upscale Real-ESRGAN/GFPGAN → ONNX, menunggu sesudah 5b) — dan keputusan Boss soal 5b vs 5c sudah ada (lanjut 5b dulu; 5c menunggu sesudah 5b).
2. **Satu-satunya penyimpangan** (WOMP `decomp_peak` di batas bulat) didokumentasikan di §5 dengan akar penyebabnya; bukan fallback, bukan kegagalan parity, dan tidak perlu "diperbaiki".
3. **Dua koreksi teks Stage 3** (§8) sudah diterapkan di laporan ini; bila ada yang mengutip laporan Stage 3, pakai frasa yang benar: fixture "7/11 PASS, 4 FAIL"; Nyolong f700 via "langsung".
4. **Toolchain apt akan hilang lagi** pada reset image sistem berikutnya — cek `nasm`/`yasm`/`clang` + `libx264.so.163` di awal setiap sesi (`apt-get update` ~13 menit via proxy lambat + install; .deb libx264-163 persisten di `~/workspace/tools/`).
5. **Binary bersama `fase0-trial/target/release/clip` tidak tertimpa** oleh build 5b (build 5b memakai `fase5b-gates/target` sendiri sejak Stage 1).
6. Batasan yang dipatuhi: tidak hubungi Boss, tidak push GitHub, tidak simpan Drive, tidak upload YouTube. Tidak ada perubahan di `fase5a-wrapper/` / `fase3-skill/template/` / `fase2-gates/`.
