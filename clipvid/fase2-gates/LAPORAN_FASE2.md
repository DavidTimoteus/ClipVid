# LAPORAN FASE 2 — Gerbang Audit ClipVid jadi Suite Otomatis + PRD/design diperbarui

**Tanggal:** 4 Desember 2026 (~19:48–21:00 WIB)
**Perintah:** Boss 4 Des 12:45 WIB (super engine Rust = prioritas) + verdict GO
Fase 1 + mode otonom semalaman ("jangan sampai nganggur")
**Lokasi kerja:** `~/workspace/motion-klip/super-engine-rust/fase2-gates/`
**Referensi:** `LAPORAN_FASE1.md` (§8 daftar pembaruan, §10 langkah berikut),
`PRD.md` + `design.md` (DRAFT), `RENCANA.md`, `LAPORAN_FASE0.md`,
skrip gerbang Fase 1 (`fase1-prototype/work/gate_*.py`)

---

## §0 — VERDIK: **GO** (lanjut ke Fase 3)

| Gerbang Fase 2 | Hasil |
|---|---|
| Suite jalan 1 perintah | **PASS** — `python3 run_gates.py --spec specs/nyolong_f1.json` (atau `bash run_gates.sh ...`), 87 dtk |
| 10/10 gerbang atas render Fase 1 | **PASS — 11/11** (10 gerbang + regresi G6b), `out/nyolong_f1.mp4` md5 `3e7bd4c8…` |
| Regresi lubang-hitam menangkap kasus Fase 1 | **PASS** — fixture sintetis f472–502: G6b FAIL (7 frame hitam), G6 FAIL (1 segmen), G7 FAIL (clip 500), G9 FAIL (f500) |
| PRD/design diperbarui dari §8 Fase 1 | **SELESAI** — TBD Fase 0 terjawab, temuan Fase 1 masuk, status tetap DRAFT sampai pilot Fase 4 |
| Kerapuhan link libx264 diperbaiki | **SELESAI (dengan catatan)** — skrip runbook `scripts/ensure-libx264.sh` + cadangan `~/.local/lib`; satu jalan buntu dicoba dan DITOLAK (lihat §7) |

**Catatan yang menyertai GO:**
1. G9 eye-check tetap semi-otomatis: probe angka + contact sheet otomatis,
   verdict akhir tetap mata manusia (ditandai `eye_check_human_required`
   di JSON). Ini BUKAN kekurangan yang disembunyikan — mata adalah
   penilai akhir menurut aturan Motion Klip.
2. Ambang G6b `min_game_luma = 12` margin-nya tipis di klip ini: frame
   legit tergelap di jendela dissolve (f444) = 12,80 vs ambang 12
   (margin 0,80). Frame lubang-hitam = 0,0 — jurangnya besar, tapi
   klip dengan scene lebih gelap WAJIB kalibrasi ulang ambang di spec-nya.
3. Suite ini Python + ffmpeg (numpy/scipy/Pillow). Port Rust-native
   (`cargo test`) ditunda ke Fase 3 sebagai opsi, bukan syarat gerbang.

---

## §1 — Ringkasan eksekutif

Fase 2 mem-port 10 gerbang audit yang di Fase 1 masih berupa tiga skrip
lepas + pekerjaan manual menjadi **satu suite yang jalan dengan satu
perintah, digerakkan oleh spec JSON per klip** — tanpa mengubah satu pun
logika pengukuran Fase 1. Buktinya: angka-angka suite atas render final
Fase 1 **identik** dengan audit manual Fase 1 (template r ka-ching 0,512,
sub-bass 0,813; ducking 1,83×; ebur128 −14,3 LUFS / TP −4,52; word audit
18/31; VFX 0,148–0,149 / 0,289 / 0,249 / lift 49,36 — semuanya cocok).

Perjalanan tidak mulus: run pertama suite memberi 3/11 PASS + 5 ERROR —
bukan karena gerbangnya salah, melainkan karena **tiga bug port + dua
kriteria yang tidak setia pada metode manual**. Semuanya diselidiki,
diperbaiki, dan diverifikasi ulang (lihat §6):
1. **Bug nama file frame** — `select` + `-vsync 0` menulis PNG berurutan
   (0001, 0002, …), bukan nomor frame-nya; suite memetakan nomor frame →
   semua gate video ERROR FileNotFoundError + G7 mengekstrak ulang VOD
   3,1 GB selama 31 menit (cache tidak kena).
2. **Kriteria G2 salah** — rasio BGM-band mix-penuh gap/voice (0,69)
   dijadikan penentu, padahal dialog mendominasi pita itu di jendela
   voice; audit manual tidak pernah memakai angka itu.
3. **Kriteria G3 salah sumber** — true peak dicari di ringkasan ebur128,
   padahal ffmpeg 8.1.2 tidak mencetak TP di sana; TP −4,52 di Fase 1
   berasal dari loudnorm.
4. **Kriteria G4 salah jendela + salah normalisasi** — korelasi broadband
   memakai jendela dekomposisi ([200,400] = gap tanpa dialog; [452,532]
   didominasi SFX ka-ching yang tidak ada di RAW) + normalisasi
   per-jendela yang meremehkan. Hasil 0,006 → 0,895 → 0,986 setelah
   diperbaiki (jendela dialog-padat bebas SFX).
5. **NaN bocor ke JSON** — Pearson r = NaN untuk frame hitam total
   (varians nol); sanitizer `to_jsonable` ditambahkan.

Dan satu insiden di luar suite: percobaan memperbaiki kerapuhan libx264
lewat `.cargo/config.toml` rustflags **GAGAL TOTAL** (memicu rebuild
ffmpeg 9.0 + configure gagal) — dipulihkan dalam 65 dtk setelah symlink
dikembalikan, dan jalan itu dicatat sebagai DILARANG (lihat §7).

---

## §2 — Yang dibangun

```
fase2-gates/
├── run_gates.py            # SATU perintah: --spec <klip>.json [--gates ...] [--out ...]
├── run_gates.sh            # wrapper: cek ffmpeg/python3/numpy/scipy/PIL
├── README.md               # cara jalan, tabel gerbang + kriteria, yang belum otomatis
├── gates/
│   ├── common.py           # decode audio, band/env, xcorr, ekstraksi frame,
│   │                       #   ebur128/loudnorm/blackdetect, load words.js
│   ├── audio_gates.py      # G1 SFX, G2 BGM+ducking, G4 dominance, G5 word audit
│   ├── loudnorm_gate.py    # G3 loudnorm
│   ├── video_gates.py      # G6 CUT COUNT, G7 frame identity, G8 VFX, G10 outro
│   ├── eye_gate.py         # G9 eye-check (probe + contact sheet)
│   └── blackhole_gate.py   # G6b regresi lubang-hitam (BARU)
├── specs/
│   ├── nyolong_f1.json             # spec Nyolong (semua angka dari Fase 1)
│   └── nyolong_blackhole_fixture.json
├── fixtures/
│   ├── make_blackhole_fixture.py   # generator fixture negatif
│   ├── nyolong_blackhole_f472_502.mp4  # md5 050a51f7…
│   └── README.md
└── results/
    ├── nyolong_f1-verify/  # gates_report.json + .md (11/11 PASS)
    └── blackhole-fixture/  # gates_report.json + .md (7/11 PASS — HARUS gagal)
```

**Keputusan desain (jujur): suite ini Python + ffmpeg, bukan Rust.**
Alasan: gerbang-gerbang ini pada dasarnya pemrosesan sinyal
(numpy/scipy + ffmpeg) yang SUDAH terbukti di Fase 1; menulis ulang
filter Butterworth / xcorr / least-squares di Rust hanya demi label
`cargo test` adalah pekerjaan ulang yang berisiko mengubah angka.
PRD FR-07 menuntut gerbang "bagian dari engine, bukan skrip luar" —
suite ini memenuhinya secara fungsi (satu perintah, spec terpusat,
laporan JSON); port Rust-native tetap opsi Fase 3.

**Spec JSON per klip.** Semua angka spesifik-klip (SFX, BGM, segmen,
VFX, probe, outro, ambang) hidup di `specs/<klip>.json` — TIDAK ADA
hardcode Nyolong di kode gerbang. Klip baru = salin spec + isi dari
pengukuran (words.js/VTT asli, template SFX/BGM, frame render).
Satu spec = satu klip.

---

## §3 — Hasil 11 gerbang atas render final Fase 1

Render: `fase1-prototype/out/nyolong_f1.mp4` — md5
`3e7bd4c878bb3b05fd211717dae9be68` (terverifikasi cocok dengan spec),
20.347.152 B, 1080×1920 60fps, 16,90 dtk. Waktu run suite: **87,6 dtk**.

| Gerbang | Hasil | Angka kunci (cocok dengan audit manual Fase 1) |
|---|---|---|
| G1 SFX sync | **PASS 11/11** | Template r: ka-ching 0,512, sub-bass 0,813, WOMP 0,394, AKH 0,335, BRUH 0,657 (identik §5.1); dekomp peak/baseline 1,26×–17,83× (min Faaah #3 1,26×, sesuai rentang 1,26×–2,76× laporan) |
| G2 BGM + ducking | **PASS** | Ducking dinamis 1,83× (target >1,15×); diff BGM-band gap/voice 2,17×; gain Scheming +0,19 stabil |
| G3 Loudnorm | **PASS** | ebur128 −14,3 LUFS (target −14 ±0,5); TP −4,52 dBTP (≤ −1); LRA 9,4 LU; loudnorm input_i −14,36 / input_lra 8,50 (identik ln_f1d.log) |
| G4 Dominance + A/V | **PASS 3/3** | Onset "guys," +2f (tol ±2), "Nice." −3f (tol ±3) — identik v5; xcorr jendela lag −4,9/−5,3 ms; corr broadband dialog @ lag 0 = 0,986 (≥0,9) |
| G5 Word audit | **PASS 18/31** | Dalam ±3f (band v5: 15/31) — identik §5.5 |
| G6 CUT COUNT | **PASS** | 0 segmen hitam (blackdetect default) |
| G6b Lubang-hitam | **PASS** | 0 frame hitam di jendela dissolve; frame legit tergelap f444 luma gameplay 12,80 (ambang 12 — lihat catatan margin di §0) |
| G7 Frame identity | **PASS 3/3** | clip 200: 8,26 (r=0,833); clip 500: 4,71 (r=0,957); clip 700: 12,02 → penengah-ref 4,67 (r=0,887) — identik §5.7 |
| G8 VFX presence | **PASS 8/8** | Sticker merah 0,148–0,149; cash-pop emas 0,289; badge hijau 0,249; gold flash lift +49,36 — identik §5.8 |
| G9 Eye-check | **PASS 12/12** | Probe angka lolos; contact sheet `frames/eye_contact_sheet.jpg`; **mata manusia tetap wajib** (`eye_check_human_required: true`) |
| G10 Outro residue | **PASS 5/5** | f700/f770 biru 0,000; f800/f900/f1000 biru 1,000 — identik §5.10 |

**VERDIK RUN: PASS — 11/11 (87,6 dtk), exit 0.**

---

## §4 — Regresi lubang-hitam: fixture negatif

**Fixture:** `fixtures/nyolong_blackhole_f472_502.mp4`
(md5 `050a51f7dc1bef79de0dac43a8a756bc`) — salinan render final Fase 1
yang frame 472–502-nya dihitamkan penuh (drawbox, audio disalin tanpa
perubahan). Mereproduksi signature cacat render #3 (LAPORAN_FASE1 §6.3).

**Kejujuran tentang fixture:** file render #3 asli SUDAH TIDAK ADA di
disk, jadi fixture ini SINTETIS. Perbedaan yang dicatat: cacat asli
adalah GRADIEN fade (S2 memudar 472 → 0 di 502), fixture ini HITAM
PENUH di 472–502. Keduanya sama-sama "frame di jendela dissolve menjadi
(hampir) hitam" — persis yang dideteksi G6b. Fixture ini BUKAN render
#3 asli; jangan klaim begitu.

**Hasil suite atas fixture (HARUS gagal — dan gagal dengan benar):**

| Gerbang | Hasil | Angka |
|---|---|---|
| G6 CUT COUNT | **FAIL** | 1 segmen hitam 7,867–8,383 dtk (= frame 472–502) |
| G6b Lubang-hitam | **FAIL** | 7 frame hitam di jendela dissolve (472–482 + 502; luma 0,0) |
| G7 Frame identity | **FAIL** | 2/3 — clip 500: vs VOD 26,11, vs ref 22,73 (render #3 asli: 18,89 — fixture full-black lebih parah, konsisten) |
| G9 Eye-check | **FAIL** | 11/12 — f500 luma full 0,0 / gameplay 0,0 |
| G1–G5, G8, G10 | PASS | Benar: audio tidak diubah (cacatnya video saja); VFX overlay tidak kena opacity scene (sesuai temuan Fase 1 — inilah kenapa G8 TIDAK BISA menangkap cacat ini) |

**VERDIK RUN FIXTURE: FAIL — 7/11 PASS (118,4 dtk), exit 1.**
Empat gerbang independen menangkap cacat yang sama — redundansi yang
sengaja: G6b adalah penangkap utamanya, G6/G7/G9 adalah jaring
pengaman kedua/ketiga/keempat.

---

## §5 — PRD.md + design.md diperbarui (§8 LAPORAN_FASE1)

Keduanya tetap **DRAFT sampai pilot Fase 4** — yang berubah adalah isi
TBD-nya, bukan statusnya.

**TBD Fase 0 — TERJAWAB (masuk PRD §11 + design §9):**
- NFR-1: ~3,3× vs HyperFrames final (jendela 10 dtk); 2,73× di klip
  penuh 16,9 dtk. Ambang Fase 2: ≥2× di klip 30–60 dtk (dikonfirmasi
  setelah diukur di klip panjang).
- Format spec: Rust-struct terbukti untuk satu klip; JSON/TOML
  diputuskan di Fase 3 (butuh klip kedua).
- Clip cukup untuk facecam PiP + torn-cut: YA.
- `normalize_lufs` ganti loudnorm: YA dengan catatan — bukan per-track,
  tapi trim master gain + ukur `audio analyze` + verifikasi ebur128
  independen. −14,0 LUFS tercapai.

**Temuan baru Fase 1 (masuk PRD FR-02/FR-05/FR-07 + design §3.4/§6/§8):**
- Pola audio: voice per-chunk VTT + gap-filler (tanpa `.voice()`);
  ducking range-based; `normalize_lufs` per-track DILARANG di mix
  multi-track.
- Semantik durasi scene: `Overlap::Previous` memperpanjang scene 30f;
  fade-out berjangkar di panjang scene sebenarnya + gerbang regresi G6b.
- Dissolve pre-roll (0,5 dtk SEBELUM cut) vs post-cut v5 — deviasi
  desain, belum dinilai Boss.
- Pipeline warna: `color-interpolation-filters="sRGB"` WAJIB;
  vignette % = dimensi penuh; koordinat gambar absolut.
- Audio 44,1 kHz (bukan 48 kHz) — batasan engine.
- Caption tegak 72px seragam vs italic/hero v5 — deviasi gaya, belum
  dinilai Boss. Warna: luma fframes ~6,5% lebih terang dari HyperFrames
  — belum dikalibrasi penuh.
- Gerbang G7/G10: probe hindari sticker (penengah referensi); frame 780
  tidak dicek (fade-in outro).
- Milestone Fase 0/1/2 ditandai SELESAI + GO di PRD §9.

**Yang masih TBD (jangan diputuskan sekarang):** format spec akhir
(Fase 3); kalibrasi penuh pipeline warna; verdict Boss atas caption
tegak 72px + dissolve pre-roll; VFX sprite per-hit (belum ada di Rust);
port Rust-native gerbang (opsi Fase 3).

---

## §6 — Bug port + kriteria yang diperbaiki (semua dari run pertama)

Run pertama suite: **3/11 PASS + 5 ERROR (32 menit)** — diselidiki satu
per satu, bukan dipaksa cocok:

1. **Bug nama file frame (5 ERROR).** `extract_frames` memetakan nomor
   frame ke nama file (`eye_0200.png`), padahal ffmpeg `select` +
   `-vsync 0` menulis PNG berurutan (`eye_0001.png`, …). Semua gate
   video ERROR FileNotFoundError. Perbaikan: pemetaan dari POSISI
   (1-based) — sama seperti skrip Fase 1 yang memakai indeks. Bonus:
   cache VOD Fase 1 (`src_01/02/03.png`) kini dipakai langsung via
   `spec.src_frame_cache`, sehingga G7 tidak mengekstrak ulang VOD
   3,1 GB (run pertama: 31 menit sia-sia). Waktu run penuh: 32 mnt →
   87 dtk.
2. **G2: rasio mix-penuh bukan penentu.** Rasio BGM-band gap/voice dari
   mix penuh = 0,69 (FAIL) — karena dialog mendominasi pita 200–4000 Hz
   di jendela voice. Audit manual Fase 1 tidak pernah memakai angka itu;
   bukti yang dipakai = diff (2,17×) + dinamis (1,83×). Perbaikan:
   rasio mix-penuh jadi informatif saja (`ok: None`).
3. **G3: TP dari sumber yang salah.** ebur128 ffmpeg 8.1.2 TIDAK mencetak
   true peak di ringkasannya (hanya Integrated + LRA) → TP None → FAIL.
   TP −4,52 di LAPORAN_FASE1 §5.3 berasal dari loudnorm (ln_f1d.log),
   bukan ebur128. Perbaikan: TP dari `loudnorm input_tp`; ebur128 tetap
   penentu integrated; selisih input_i vs ebur128 > 0,5 LU dicatat
   sebagai peringatan (outlier Fase 0).
4. **G4: jendela korelasi salah + normalisasi salah.** (a) Korelasi
   broadband memakai jendela dekomposisi [60,120]+[200,400] — [200,400]
   mengandung gap tanpa dialog (131–336f) → 0,895, di bawah ambang 0,9.
   Lebih parah: jendela [452,532]/[532,650] didominasi SFX (ka-ching,
   scratch, sub-bass) yang TIDAK ADA di RAW → korelasi 0,19–0,38.
   Perbaikan: jendela dialog-padat bebas SFX `[0,120]+[336,452]` (baru
   di spec: `dominance_corr_windows_frames`) → **0,986**. (b) Normalisasi
   lama menjumlahkan akar per-jendela (meremehkan); diganti
   num/sqrt(sum_x2·sum_y2) atas gabungan jendela. Catatan jujur: angka
   acuan 0,954 di LAPORAN_FASE1 tidak mencatat jendela persisnya; angka
   0,986 di sini terukur transparan dari jendela yang didokumentasikan.
5. **NaN bocor ke JSON.** Pearson r = NaN untuk frame hitam total
   (varians nol) → `json.dump` gagal di akhir run (semua gerbang sudah
   selesai dihitung!). Perbaikan: sanitizer `to_jsonable` (rekursif;
   np.bool_/integer/floating → Python; NaN → None) + `float()` eksplisit
   di corr0.
6. **Selisih kecil yang DITELUSURI dan dijelaskan (bukan dipaksa cocok):**
   gain dekomposisi 0,424 + residu 0,0641 di suite vs 0,451 / 0,0429 di
   LAPORAN_FASE1 §5.1. Menjalankan ulang skrip ASLI `gate_audio_f1b.py`
   sekarang memberi **0,424 / 0,0641 — identik dengan suite**. Jadi port
   setia pada skripnya; angka §5.1 berasal dari run skrip yang lebih
   awal. Rasio bukti (peak/baseline) tidak berubah.

---

## §7 — Link libx264: perbaikan + satu jalan buntu yang DITOLAK

**Keadaan awal (LAPORAN_FASE1 §6.5):** tidak ada dev symlink
`libx264.so` (hanya runtime berversi `libx264.so.164`); perbaikan Fase 1
adalah symlink di dalam `target/.../dist/lib` — **HILANG bila
`cargo clean`**. `apt install libx264-dev` TIDAK BISA (paket tidak
ditemukan di apt VM ini).

**Percobaan yang GAGAL (dicatat supaya tidak diulang):** membuat
`~/.local/lib/libx264.so` + `.cargo/config.toml` dengan
`rustflags = ["-L", "/home/hatch/.local/lib"]`, lalu memindahkan symlink
`dist/lib` untuk menguji. Hasil: build GAGAL — perubahan rustflags
menginvalidasi fingerprint SEMUA crate → cargo mencoba rebuild
ffmpeg-sys → `configure failed` (build.rs:1135) karena symlink sedang
hilang. **DILARANG memakai `.cargo/config.toml` rustflags `-L` untuk
ini.** (Config sudah dihapus; tidak ada jejaknya.)

**Perbaikan yang DITERAPKAN + TERVERIFIKASI:**
- `scripts/ensure-libx264.sh` — idempotent: memeriksa tiap
  `dist/lib` ffmpeg-sys (ADA DUA unit build: `1b4516b6…` dan
  `9fd27b5e…` — yang kedua ternyata BELUM PUNYA symlink sama sekali;
  skrip ini yang menemukannya) + memulihkan symlink bila hilang +
  cadangan `~/.local/lib/libx264.so` (home persisten).
- Verifikasi: setelah symlink dikembalikan + config dihapus,
  `cargo build --release --bin nyolong-clip` sukses **65 dtk, exit 0**
  (tanpa rebuild ffmpeg — make inkremental no-op; target dir sehat).
- Didokumentasikan di PRD §11 + design §8 (runbook) + header skrip.

---

## §8 — Yang TIDAK diuji / batasan

- **Bukan klip baru:** suite diverifikasi atas SATU klip (Nyolong 16,9
  dtk, 3 segmen). Klip 30–60 dtk / multi-segmen kompleks (Tawuran)
  belum dibangun di Rust — itu Fase 4 (pilot klip baru). Ambang G6b
  perlu kalibrasi ulang per klip (lihat §0 butir 2).
- **Gerbang KO belum ada sebagai gerbang terpisah** — Nyolong tidak
  punya KO; G2 memakai ducking sebagai pengganti (seperti audit manual
  Fase 1). Klip ber-KO butuh gerbang KO sendiri di spec-nya.
- **VFX sprite per-hit** belum diimplementasikan di Rust — pola VFX
  Nyolong (sticker/cash-pop/badge/flash) sudah terbukti, sprite per-hit
  butuh pembuktian sendiri (Fase 4).
- **Peak RAM** selama render tidak diukur (VM 7 GB; render jalan tanpa OOM).
- **Warna:** selisih luma ~6,5% antar-engine belum dikalibrasi penuh.
- **Caption + dissolve pre-roll:** deviasi vs v5 belum dinilai Boss.
- **Determinisme md5 render ulang** (PRD G4) belum diuji di Fase 2 —
  render ulang dari spec yang sama belum dibandingkan byte-nya.
- **Port Rust-native gerbang** (`cargo test`) belum dikerjakan — opsi
  Fase 3.

---

## §9 — Langkah berikut (Fase 3)

1. **Fase 3 — skill + template:** ekstrak `SegmentScene`/komponen jadi
   template klip generik; putuskan format spec (Rust struct vs JSON —
   butuh klip kedua untuk menilai); tulis skill "super-engine".
2. **Fase 4 — pilot:** satu klip BARU sepenuhnya di ClipVid (bukan
   Tawuran — terlalu besar untuk pilot pertama; pilih klip ~20–30 dtk);
   verdict Boss yang memutuskan lanjut/berhenti.
3. **Kalibrasi G6b per klip:** saat spec klip baru dibuat, ukur frame
   legit tergelap di jendela dissolve-nya dan tetapkan `min_game_luma`
   dengan margin yang sehat (bukan copy-paste 12).
4. **Jangan** push GitHub / simpan Drive / upload YouTube dari pekerjaan
   Fase 2 ini tanpa perintah Boss (sesuai larangan tugas).

---

## Lampiran — file + angka kunci

| File | Keterangan |
|---|---|
| `fase2-gates/run_gates.py` (200+ baris) + `run_gates.sh` | Runner satu perintah |
| `fase2-gates/gates/*.py` (7 modul) | G1–G10 + G6b, digerakkan spec |
| `fase2-gates/specs/nyolong_f1.json` | Spec Nyolong (semua angka dari Fase 1) |
| `fase2-gates/specs/nyolong_blackhole_fixture.json` | Spec fixture negatif |
| `fase2-gates/fixtures/nyolong_blackhole_f472_502.mp4` | Fixture negatif, md5 `050a51f7…` |
| `fase2-gates/results/nyolong_f1-verify/` | `gates_report.json` + `.md` — **11/11 PASS, 87,6 dtk** |
| `fase2-gates/results/blackhole-fixture/` | `gates_report.json` + `.md` — **7/11 PASS (HARUS gagal)** |
| `scripts/ensure-libx264.sh` | Runbook pulihkan symlink libx264 |
| `PRD.md` + `design.md` | Diperbarui dari §8 Fase 1 (tetap DRAFT sampai Fase 4) |
| `LAPORAN_FASE2.md` (file ini) | Laporan + verdik GO |

**Referensi:** LAPORAN_FASE1.md (§5 angka audit manual, §6.3 lubang
hitam, §8 pembaruan); LAPORAN_FASE0.md (TBD terjawab, beda warna);
`fase1-prototype/work/gate_audio_f1.py`, `gate_audio_f1b.py`,
`gate_video_f1.py` (sumber port); `fase1-prototype/work/gate_video/`
(cache frame VOD src_01/02/03.png + v5_01/02/03.png).
