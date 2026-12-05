# LAPORAN Fase 5b Stage 2 — Luma deep-dive + SOS/sosfiltfilt + G5 + G2

**Tanggal:** 5 Des 2026, ~16:00–16:35 WIB. **Workdir:**
`~/workspace/motion-klip/super-engine-rust/fase5b-gates/` (lanjutan
Stage 1, workdir yang sama — tidak ada workdir baru).
**Verdik: GO — semua gerbang stage 2 LOLOS, parity BIT-IDENTIK.**

**Batasan yang dipatuhi:** tidak hubungi Boss, tidak push GitHub,
tidak simpan Drive, tidak upload YouTube. Tidak ada perubahan di
`fase5a-wrapper/` / `fase3-skill/template/` / `fase2-gates/`.
Build 5b kini di `fase5b-gates/target` sendiri — binary bersama
`fase0-trial/target/release/clip` (5a/5b lama) TIDAK lagi tertimpa.

## 1. Ringkasan hasil

| Item | Hasil |
|---|---|
| `cargo test --release` | **37/37 hijau** (30 lama + 7 baru: 3 filter + 4 audio), 0 warning |
| Gerbang native stage 2 | **8/8 native, 0 fallback**: G2, G3, G5, G6, G6b, G8, G9, G10 |
| Parity Nyolong template (851b5660…) | verdict identik 8/8 native, **464 angka IDENTIK persis, 0 dalam toleransi** (full 11/11: 464 exact) |
| Parity Nenek v2 5e (e9df84bf…) | verdict identik 8/8 native, **102 angka IDENTIK persis, 0 dalam toleransi** |
| G5 delta_frames | **IDENTIK di semua kata**: Nyolong 18/31 (13 flag), Nenek 30/48 (18 flag) — onset ±0 frame |
| G2 | semua angka identik persis (Nyolong dinamis 1,83x; Nenek 3,20x) |
| Fixture blackhole | G6b FAIL (7 frame hitam) + G9 FAIL (11/12) di Rust == Python; parity kasus FAIL **279 angka IDENTIK persis** |
| sosfiltfilt vs scipy (audio nyata) | max\|Δ| ≤ **1,1e-11** (target < 1e-6) — 7 filter × 2 klip |
| Luma deep-dive | rumus Stage 1 **TERBUKTI eksak** (0 piksel beda di 73 frame = 151 juta piksel); 7 angka koordinator berasal dari **laporan Stage 1 yang basi** (rumus lama) — lihat §2 |
| Baseline 5a di workdir 5b | Nyolong + Nenek 11/11 PASS, **IDENTIK kanonik** vs laporan 5a (dijalankan ulang segar di Stage 2) |
| Default tanpa flag | perilaku 5a (semua Python) **IDENTIK kanonik** + 12 invokasi (Nenek) — tidak berubah |
| Binary `clip` (5b stage 2) | md5 `d679a8cac027ed645c54ef7cb8334f45`, 29.994.664 B, di `fase5b-gates/target/release/clip` |

Target Boss Q2 ("usahakan sama persis") **terpenuhi penuh**: 464 +
102 + 279 = **845 angka IDENTIK persis, 0 hanya-dalam-toleransi** —
bukan hanya dalam toleransi §3.1.

## 2. Tugas 1 — Luma deep-dive (SELESAI, akar ditemukan)

### 2.1 Reproduksi temuan koordinator

Perbandingan laporan Stage 1 tersimpan `work/hybrid-nyolong/` vs
baseline Python: **271 exact, 8 dalam toleransi** — 7 angka luma beda
0,1 setelah pembulatan 1 desimal (G6b f434 full 46,9 vs 46,8; f504
crop 18,1 vs 18,0; f536 crop 20,4 vs 20,3; f546 full 46,1 vs 46,0;
f550 full 46,3 vs 46,2; G9 f517 crop 16,4 vs 16,3; f568 full 45,8 vs
45,7) + `worst_frame.full` mentah beda 0,0015 (39,5838 vs 39,5823).
Persis seperti laporan koordinator.

### 2.2 Penyelidikan empiris

**Langkah 1 — singkirkan ekstraksi.** md5 PNG Rust (union) vs Python
(per-gerbang): **62/62 identik** untuk semua frame dissolve.
Ekstraksi BUKAN penyebab.

**Langkah 2 — uji 15 kandidat rumus L vs PIL** di 7 frame yang
terbukti beda (`work/luma/investigate.py`):

| Kandidat | Piksel beda (7 frame, 14,5 jt) |
|---|---|
| **A: `(R*19595+G*38470+B*7471+0x8000)>>16` (Stage 1)** | **0** |
| I: sama, bias 0x7FFF | **0** |
| K3: koef B 7470 | 181 |
| K1: koef G 38469 | 212 |
| K2: koef R 19594 | 348 |
| E: float rint(0,299/0,587/0,114) | 92.407 |
| C: float floor(+0,5) | 194.022 |
| B: `(R*299+G*587+B*114+500)//1000` | 221.880 |
| G: 10-bit fixed-point | 314.304 |
| F/F2: LUT per-channel | ~4,8 jt |
| H/D/N: 8-bit / tanpa bias / float floor | ~6,6–7,0 jt |

**Langkah 3 — validasi rumus A di SEMUA frame** (62 dissolve + 12
eye + 3 probe G7 = **73 frame unik**): **0 piksel beda dari
151.372.800 piksel.** Rumus I (0x7FFF) beda 9 piksel di 3 frame
(f426: 2, f468: 3, f470: 4) — jadi A, bukan I, yang eksak.

**Langkah 4 — mean eksak (integer-sum).** Probe Rust
(`examples/probe_luma.rs`) atas PNG yang sama mengembalikan mean
yang SAMA PERSIS dengan `integer_sum / n` (f434 full
46,849695698302469; f442 full 39,582348572530861) — mean Rust =
mean eksak, bukan aproksimasi. Penjumlahan f64 sekuensial vs pairwise
numpy tidak pernah jadi masalah (selisih ~1e-11, dibuktikan probe).

### 2.3 Akar sebenarnya: laporan Stage 1 yang basi

Rumus B (lama, sudah diganti di Stage 1 iterasi 2) mereproduksi
**SEMUA** 7 angka + `worst_frame.full` persis:

| Frame | Rumus B (lama) | Laporan `hybrid-nyolong/` | Rumus A (benar) |
|---|---|---|---|
| f434 full | 46,8514 → **46,9** | 46,9 | 46,8497 → 46,8 |
| f504 crop | 18,0500 → **18,1** | 18,1 | 18,0395 → 18,0 |
| f536 crop | 20,3555 → **20,4** | 20,4 | 20,3371 → 20,3 |
| f546 full | 46,0612 → **46,1** | 46,1 | 46,0482 → 46,0 |
| f550 full | 46,2575 → **46,3** | 46,3 | 46,2418 → 46,2 |
| f517 crop | 16,3571 → **16,4** | 16,4 | 16,3425 → 16,3 |
| f568 full | 45,7847 → **45,8** | 45,8 | 45,7482 → 45,7 |
| worst full (f442) | **39,5838937114** | 39,583893711419755 | 39,58234857253086 |

**Kesimpulan:** `work/hybrid-nyolong/` adalah run **iterasi 1 Stage 1**
(dengan rumus B yang sudah diganti) — agen Stage 1 menjalankan
iterasi 2 dengan rumus A tapi menyimpan laporannya di
`work/hybrid-nyolong2/` dan tidak menimpa/menandai `hybrid-nyolong/`
sebagai basi. Bukti: `hybrid-nyolong2/` vs baseline Python = **464
angka IDENTIK persis, 0 dalam toleransi** (diverifikasi ulang di
Stage 2, §6). Laporan Nenek (`hybrid-nenek5e/`) tidak basi (102 exact).
**Rumus luma Stage 1 TIDAK salah — yang salah label/penyimpanan
laporan.** Pelajaran dicatat di README-5B.md: `hybrid-nyolong/`
jangan dipakai sebagai pembanding.

### 2.4 Perbaikan kosmetik + harness (tugas)

- `DissolveSpec.min_game_luma/min_full_luma` kini disimpan sebagai
  `serde_json::Value` mentah dari spec (bukan f64): laporan kini
  menulis `"min_game_luma": 12` (int), bukan `12.0` — sama persis
  dengan Python. Logika perbandingan memakai accessor `*_f64()`.
  (VFX `min` lain sudah float di spec — tidak perlu diubah.)
- `tools/compare_rs_py.py`: toleransi kunci G5/G2 ditambah
  (`delta_frames` tol 0 = harus identik; `ratio` 0,01; `gap_rms`/
  `voice_rms` 0,0001; `mean_gain_*` 0,001; `template_lag_ms` 0,1);
  hasil akhir kini membedakan **"PARITY BIT-IDENTIK"** (0 dalam
  toleransi) vs "PARITY LOLOS + CATATAN: N angka hanya-dalam-toleransi
  (bukan bit-identik)" — klaim "bit-identik" tidak bisa lagi keluar
  bila ada satu pun angka yang hanya dalam toleransi.

## 3. Tugas 2 — SOS bake + sosfiltfilt (SELESAI)

### 3.1 Bake: `specs/sos_coefficients.json` (8 filter)

`tools/bake_sos.py` mengumpulkan pita dari spec (jangan tebak):
sfx[].band + bgm[].band kedua klip + lowpass 2000 Hz (G4, dibake
sekarang supaya nanti tidak perlu bake ulang). Dihitung sekali di
Python (`scipy.signal.butter(4, Wn, fs=48000, output='sos')`,
scipy 1.11.4), disimpan presisi penuh (repr float64 → round-trip
eksak).

| Kunci | Pita | Section | padlen scipy |
|---|---|---|---|
| band_200_4000 | BGM Nyolong | 4 | 27 |
| band_300_3000 | SFX Nyolong | 4 | 27 |
| band_2000_8000 | ka-ching | 4 | 27 |
| band_30_120 | sub-bass | 4 | 27 |
| band_250_900 | WOMP WOMP | 4 | 27 |
| band_30_1000 | dun_dun (Nenek) | 4 | 27 |
| band_30_200 | BGM Nenek | 4 | 27 |
| low_2000 | G4 lowpass | 2 | 15 |

Keputusan desain (didokumentasikan): file JSON ini sumber kebenaran
tunggal; Rust membacanya via `include_str!` (dibak ke binary) — tidak
ada lookup path runtime, tidak ada perubahan spec gates (angka lama
tetap; field baru di spec TIDAK dipakai untuk SOS). Bila spec menambah
pita baru, jalankan ulang `bake_sos.py`; Rust gagal jelas bila kunci
tidak ada. `SosBank::from_json` menegaskan `padlen` terbake ==
aturan scipy (jaring pengaman bila file ditulis tangan).

### 3.2 Implementasi: `src/gates/filter.rs`

Aturan direplikasi dari **sumber scipy 1.11.4 ter-install**
(`_signaltools.py`, dibaca langsung — bukan hafalan):
- `padlen = 3 * (2*n_sections + 1 - min(#(b2==0), #(a2==0)))`.
- Odd extension: kiri `2*x[0] - x[edge..1]`, kanan
  `2*x[-1] - x[-2..-edge-1]`.
- `sosfilt_zi`: per section `zi = scale * lfilter_zi(b, a)`; bentuk
  tertutup orde-2: B0 = b1−a1·b0, B1 = b2−a2·b0, det = 1+a1+a2,
  z0 = (B0+B1)/det, z1 = (1+a1)·z0 − B0; scale *= H(1) tiap section.
- `sosfilt`: cascade Direct-Form II Transposed per section.
- Maju `zi·ext[0]`, mundur `zi·y[-1]`, balik + potong `edge`.
- Semua f64 — `scipy.signal.sosfilt` meng-upcast ke float64 (sos
  float64; terverifikasi `C.band(f1,…).dtype == float64`).

### 3.3 Verifikasi numerik (SEBELUM dipakai di gerbang)

| Uji | Hasil |
|---|---|
| Unit test `sosfilt_zi` vs scipy (8 filter) | max\|Δ| **4,1e-12** (ambang test 1e-9; scipy memakai `np.linalg.solve`, rumus tertutup menghitung langsung — selisihnya noise f64) |
| Unit test `sosfiltfilt` vs scipy, sinyal 512 sampel (8 filter, `specs/sos_verify.json`) | max\|Δ| **6,5e-12** (ambang test 1e-9) |
| Audio nyata, tiap filter × f1 kedua klip (`work/sosfilt_verify/verify_real_audio.py`) | max\|Δ| **2,5e-12 – 1,1e-11**; env max\|Δ| ≤ 2e-12 — **~100.000x di bawah target 1e-6** |

Target tugas (|Δ| < 1e-6) terlampaui dengan margin ~5 orde — tidak
perlu mengukur "dampak ke angka G1/G2" karena tidak ada dampak yang
terukur (G2 parity bit-identik, §5).

### 3.4 Cache band/env

`AudioCtx` menghitung tiap (sinyal, filter) SEKALI per run. Hit cache
terukur (run G5+G2): Nyolong band 2 / env 0 / decomp 1; Nenek band 1 /
env 0 / decomp 1. Python menghitung `band(f1, 200, 4000)` 3x per run
G2 (2 presence + 1 env); Rust 1x. Penghematan waktu filter murni:
scipy `band(f1)` 0,030 dtk/panggilan → hemat ~0,06 dtk/run — kecil
(kerja numerik hanya ~2% suite); nilai cache adalah struktural
(tidak ada hitung ulang, tidak ada decode ganda), bukan wall-clock.
Waktu gerbang G2: Rust 0,4–0,5 dtk vs Python 0,6–0,7 dtk (§6).

## 4. Tugas 3 — Port G5 (SELESAI, iterasi 1)

`src/gates/audio.rs` (`onset_rise`, `onset_of`) + `src/gates/word_audit.rs`:
- `onset_rise`: RMS per frame SPF=800 (f64; numpy menghitung float32
  — selisih ~1e-7 relatif), `rise[2:] = rms[2:] − rms[:-2]`,
  konvolusi 3-tap mode='same' ala numpy dengan **urutan jumlah persis**
  `np.convolve` (suku `rise[i+1]·w + rise[i]·w + rise[i−1]·w`,
  tepi = 0).
- `onset_of`: argmax pertama di `[cs−6, cs+6]` dijepit `[2, nf−1]`
  (seperti `np.argmax`).
- Kata dibaca dari `words.js` (`window.X = {...}` → JSON → WORDS).

Parity: **delta_frames IDENTIK di semua 31 + 48 kata** (Nyolong 18/31,
Nenek 30/48 — sama persis dengan angka tugas). G5+G2-only: Nyolong 30
angka exact, Nenek 33 angka exact (0 dalam toleransi).

## 5. Tugas 4 — Port G2 (SELESAI, iterasi 1)

`src/gates/bgm.rs` (di atas `AudioCtx` + `filter.rs`):
- Dekomposisi (`decomp()` di `audio.rs`, dihitung SEKALI, dipakai
  ulang G1/G2/G4 nanti): gain + diff + resid/f1_rms. `wav_corr`
  mereplikasi perilaku tepi numpy (slice negatif → kosong, `std==0`
  → lewati, `m<2` → lewati, Pearson f64).
- Presence per template BGM (`wav_corr` + band, cache per path).
- Ducking langsung + diff (env di `bgm[0].band`).
- Ducking dinamis: `n_win = bgm[0].dur // 30` (**16** Nyolong,
  **40** Nenek — diturunkan dari spec, bukan hardcode 16),
  jendela 0,5 dtk (24.000 sampel), gain per jendela, split
  gap/voice dari `gap_seconds`.

### Tabel parity G2

| Cek | Nyolong (Rust == Python) | Nenek (Rust == Python) |
|---|---|---|
| Presence Scheming / bgm_detective | r 0,069 / lag 0,0 ms | r 0,536 / lag 0,0 ms |
| Presence Covert Affair | r 0,017 / lag 1,0 ms | — (1 BGM) |
| Ducking langsung (mix) | gap 0,0706 / voice 0,1020 / ratio 0,69 | gap 0,0886 / voice 0,0589 / ratio 1,50 |
| Ducking diff (BGM-band) | gap 0,0202 / voice 0,0122 / ratio **1,65** | gap 0,0803 / voice 0,0258 / ratio **3,11** |
| Ducking dinamis | gain gap 0,334 / voice 0,183 / ratio **1,83x** (16 jendela) | gain gap 0,322 / voice 0,100 / ratio **3,20x** (40 jendela) |

Semua angka **identik persis** (bukan hanya dalam toleransi) di kedua
klip — termasuk `template_r_f1` 3 desimal dan `mean_gain_*` 3 desimal.

## 6. Integrasi + verifikasi akhir

- Flag `--gates-native` diperluas: `G2,G3,G5,G6,G6b,G8,G9,G10`.
  Default tanpa flag tetap perilaku 5a (semua Python) — dibuktikan
  IDENTIK kanonik (Nenek, 12 invokasi).
- Nama belum native di flag (mis. `--gates-native G1`) → error jelas,
  exit 2 (diuji).
- `run_native` membangun SATU `AudioCtx` per run (lazy — gagal audio
  hanya menggagalkan G5/G2, bukan gerbang video) + SATU ekstraksi
  frame gabungan; urutan eksekusi mengikuti ALL_GATES Python.
- Per-gate fallback ke Python tetap hidup (gerbang yang tidak disebut
  di `--gates-native` jalan Python) — **0 fallback terpakai** di
  stage 2 (tidak ada gerbang yang gagal parity; iterasi 1 langsung
  lolos untuk G5+G2).

### Full suite hybrid (8 native + 3 Python)

| Run | Verdict | Waktu total | Invokasi ffmpeg |
|---|---|---|---|
| Nyolong hybrid stage 2 | **11/11 PASS** | 67,2 dtk | **24** |
| Nyolong baseline Python (segar) | 11/11 PASS | 85,1 dtk | 27 |
| Nenek hybrid stage 2 | **11/11 PASS** | 33,6 dtk | **11** |
| Nenek baseline Python (segar) | 11/11 PASS | 43,7 dtk | 12 |

Baseline segar Stage 2 IDENTIK kanonik dengan baseline Stage 1
(`compare_gates_reports.py`: IDENTIK 2/2). Waktu per gerbang audio:
G2 Rust 0,5/0,4 dtk vs Python 0,6/0,6 dtk; G5 0,0 vs 0,0 dtk
(didominasi decode — gerbang audio bukan penentu waktu suite).

### Fixture blackhole — regresi tidak rusak

| Uji | Rust native | Python | Parity |
|---|---|---|---|
| G6b atas fixture | **FAIL — 7 frame hitam** | FAIL — sama persis | 279 angka IDENTIK persis |
| G9 atas fixture | **FAIL — 11/12 frame lolos** | FAIL — sama persis | termasuk di 279 angka |

Exit code: fixture G6b-only = **1**; Nyolong G6-only = **0**;
`--gates-native G1` = **2**. Bukti: `work/stage2-fixture/`,
`work/stage2-fixture-exit/`.

## 7. Invokasi ffmpeg — sebelum vs sesudah (jujur)

| Run | Baseline Python | Hybrid stage 1 | Hybrid stage 2 | vs baseline | vs stage 1 |
|---|---|---|---|---|---|
| Nyolong | 27 (17 dec + 7 extr + 3) | 23 | **24** (18 dec + 3 extr + 3) | **−3** | **+1** |
| Nenek | 12 (5 dec + 4 extr + 3) | 10 | **11** (6 dec + 2 extr + 3) | **−1** | **+1** |

**Kejujuran yang diminta tugas:** total invokasi hybrid Stage 2
**NAIK 1** dibanding Stage 1, walaupun decode sisi Rust sudah
di-cache per path. Sebabnya: f1/raw masih di-decode **dua kali**
per run — sekali oleh `build_ctx` Python (untuk G1/G4 yang masih
Python) dan sekali oleh `AudioCtx` Rust (untuk G2/G5). Rinciannya:

- Nyolong decode: Python 14 (ctx f1+v5+raw = 3, G1 template 11) +
  Rust 4 (f1, raw, scheming, covert) = 18 (baseline 17 → +1).
  Tanpa cache per path, sisi Rust saja butuh 6 decode (f1 2x untuk
  G5+G2, scheming 2x untuk presence + ducking) — cache menghemat 2.
- Nenek decode: Python 3 (ctx f1+raw = 2, G1 template 1) + Rust 3
  (f1, raw, bgm_detective) = 6 (baseline 5 → +1). Tanpa cache sisi
  Rust butuh 5 (f1 2x, bgm_detective 2x) — cache menghemat 2.
- Ekstraksi frame tetap hemat (Nyolong 7→3, Nenek 4→2 — dari Stage 1).

**Yang memang file unik tak tergabung:** v5_final (hanya dipakai
G1/G4 Python — 1 invokasi Nyolong), 11 template SFX Nyolong + 1
Nenek (hanya G1 Python), 2 ekstraksi G7 (fin + v5_final; src VOD
pakai cache). File-file ini baru bisa bergabung saat **G1+G4+G7
native (Stage 3/4)** — saat itu `build_ctx` Python tidak lagi
dibutuhkan dan decode f1/raw/v5 + semua template pindah ke
`AudioCtx` (proyeksi: Nyolong 24 → 20, Nenek 11 → 8; hitungan:
Nyolong = video 4 + audio unik 16, Nenek = video 4 + audio unik 4).
Koreksi atas perkiraan awal: G1+G4 native SAJA belum menghemat —
selama G7 masih jalan via `run_gates.py`, `build_ctx` tetap
men-decode f1/v5/raw secara eager (untuk G7 yang tidak butuh audio
sama sekali). Jadi hemat penuh butuh G7 native JUGA, atau lazy-decode
di `run_gates.py`. Mengubah `run_gates.py` sekarang untuk lazy-decode
TIDAK menghemat apa pun selama G1/G4 masih Python (ctx tetap
dibutuhkan mereka) — jadi `fase2-gates/` tetap tidak disentuh.

## 8. Gerbang GO stage 2 — checklist

| Gerbang | Hasil |
|---|---|
| `cargo test` hijau (30 lama + 7 baru) | ✅ **37/37**, 0 warning |
| G5 delta_frames IDENTIK di kedua klip | ✅ 31 + 48 kata, semua flag identik |
| G2 verdict + semua angka dalam toleransi (target identik) | ✅ **semua identik persis** (30 + 33 angka G5+G2-only) |
| Fixture blackhole tetap FAIL (G6b/G9) | ✅ FAIL/FAIL atas fixture (279 identik), PASS atas final |
| Full suite hybrid 11/11 PASS kedua klip | ✅ Nyolong 464 exact, Nenek 102 exact |
| Laporan luma deep-dive + angka piksel-beda sebelum vs sesudah | ✅ §2 (A: 0/151 jt piksel; B: 221.880/14,5 jt piksel di 7 frame) |
| Gerbang gagal parity setelah 2 iterasi → tetap Python | ✅ tidak ada yang gagal — 0 fallback; iterasi 1 langsung lolos |

## 9. Temuan jujur + yang belum terbukti

1. **Laporan Stage 1 yang basi, bukan rumus luma** — temuan
   terpenting stage 2 (§2.3). Klaim "319 angka IDENTIK" Stage 1
   tetap benar (itu iterasi 2, `hybrid-nyolong2/`), tapi file
   `work/hybrid-nyolong/` yang tersimpan adalah iterasi 1 (rumus
   lama). Koordinator yang membandingkan file itu wajar menemukan
   7 angka beda. Pelajaran: simpan SATU laporan kanonik per run +
   tandai run lama sebagai basi; jangan biarkan dua laporan
   "hybrid-nyolong" dan "hybrid-nyolong2" tanpa penjelasan.
2. **Invokasi NAIK 1 vs Stage 1** (§7) — double-decode f1/raw
   (Python ctx + Rust) sampai G1+G4 native. Bukan kegagalan cache
   (cache menghemat 2/run) — tapi batas struktural tahap ini.
3. **Rust `sosfiltfilt` sedikit lebih lambat per panggilan dari
   scipy** (0,075 dtk termasuk IO file vs 0,030 dtk scipy, 812k
   sampel) — tidak berpengaruh ke waktu suite (kerja numerik ~2%
   total; G2 Rust 0,4–0,5 dtk vs Python 0,6–0,7 dtk sudah termasuk
   decode). Bila nanti G1/G4 native dan filter dipanggil puluhan
   kali, ini layak diukur ulang — bukan sekarang.
4. **`wav_corr` quirk numpy direplikasi, bukan diperbaiki.**
   Untuk `start=0` (BGM pertama), lag negatif menghasilkan slice
   kosong (bukan jendela sebelum awal) — Rust mereplikasi persis
   (`numpy_slice` + lewati bila `m<2`) supaya `r` identik. Bila
   suatu hari logika Python ini "diperbaiki", Rust harus ikut.
5. **RMS `onset_rise` f64 vs numpy float32** (~1e-7 relatif) —
   tidak memengaruhi satu pun delta_frames di kedua klip (onset
   ±0 frame terbukti), tapi secara teoretis dua nilai rise yang
   nyaris seri bisa membalik argmax di klip lain. Harness memantau
   ini (tol `delta_frames` = 0, gagal bila ada 1 kata bergeser).
6. **Waktu hemat bersifat indikatif** — waktu absolut run-to-run
   tidak stabil (beban VM bersama); yang stabil adalah jumlah
   invokasi ffmpeg dan struktur penghematannya.
7. **Tidak ada uji beban konkuren** — semua run berurutan;
   peringatan suite "jangan jalankan dua run bersamaan" dipatuhi.
8. **Binary 5b TIDAK lagi menimpa binary bersama** —
   `fase0-trial/target/release/clip` tetap build 5b stage 1
   (`a97441bb…`); binary stage 2 (`d679a8ca…`) hidup di
   `fase5b-gates/target/release/clip`. (Sengaja: memisahkan target
   dir per workdir mencegah tabrakan fingerprint antar-fase.)

## 10. File + bukti

Workdir `fase5b-gates/`:
- `src/gates/filter.rs` (baru) + `src/gates/audio.rs` (baru) +
  `src/gates/bgm.rs` (baru, G2) + `src/gates/word_audit.rs` (baru,
  G5) + `src/gates/{mod,spec,runner}.rs` + `src/wrapper.rs`
  (integrasi `--gates-native` diperluas) + `src/bin/clip.rs` (doc).
- `specs/sos_coefficients.json` (baru — 8 filter, bake scipy) +
  `specs/sos_verify.json` (baru — referensi scipy untuk unit test).
- `tools/bake_sos.py` (baru) + `tools/compare_rs_py.py`
  (toleransi G5/G2 + verdict BIT-IDENTIK vs hanya-dalam-toleransi).
- `examples/sosfilt_probe.rs` + `examples/probe_luma.rs` (probe dev).
- `README-5B.md` (diperbarui stage 2) + `LAPORAN_FASE5B_STAGE2.md`
  (ini).
- `work/` — bukti stage 2: `stage2-g5g2-{nyolong,nenek}(-py)`,
  `stage2-hybrid-{nyolong,nenek}`, `stage2-baseline-{nyolong,nenek}`,
  `stage2-default-nenek`, `stage2-fixture{,-exit}`,
  `stage2-exit-check{,2,3}`, log invokasi ffmpeg 8 run
  (`ffmpeg_invocations_s2_*.log`), `luma/investigate*.py` (deep-dive
  + angka eksak), `sosfilt_verify/verify_real_audio.py` (+ f32/f64
  artefak per filter).

**Tidak disentuh di luar workdir 5b kecuali membaca** — pengecualian:
symlink/paket sistem dari pemulihan toolchain tidak diperlukan lagi
di stage ini (toolchain utuh sejak Stage 1).
