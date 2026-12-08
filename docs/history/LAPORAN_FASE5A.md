# LAPORAN Fase 5a — Pembungkus Rust ClipVid (`clip gates` + `clip thumbnail`)

**Tanggal:** 5 Des 2026, ~06:36–07:00 WIB. **Workdir:**
`~/workspace/motion-klip/super-engine-rust/fase5a-wrapper/` (salinan
template Fase 3 + `src/wrapper.rs`; template asli TIDAK diubah).
**Verdik: GO — semua gerbang 5a LOLOS** (bukti angka + md5 di bawah).

**Batasan yang dipatuhi:** tidak hubungi Boss, tidak push GitHub, tidak
simpan Drive, tidak upload YouTube. Tidak ada `clip upload` /
`clip drive-save` (Q6).

## 1. Keputusan Boss Q1–Q6 (final, 5 Des 13:32 WIB — sudah dicatat di RENCANA §8)

| # | Keputusan | Dampak ke 5a |
|---|---|---|
| Q1 | **Bungkus (wrapper) dulu** | 5a = subprocess, bukan native |
| Q2 | **Usahakan sama persis** (bit-identik) | Terpenuhi by construction (kode Python yang sama); dibuktikan md5/angka, bukan klaim |
| Q3 | **Tetap pakai GFPGAN** (jangan drop) | 5a hanya membungkus pipeline Python yang ada |
| Q4 | Model ONNX komunitas **BOLEH** | Tidak relevan untuk 5a; dicatat untuk 5c |
| Q5 | `ort` stabil **1.16.3** | Tidak relevan untuk 5a; dicatat untuk 5c |
| Q6 | **Upload + Drive DI LUAR ClipVid** (kerjaan worker) | `clip upload`/`clip drive-save` TIDAK dibangun; **Fase 5d DIBATALKAN** sebagai bagian ClipVid |

Toleransi numerik GO (§3.1 rencana) ditetapkan tertulis sebelum kerja:
untuk 5a targetnya **identik** — verdict sama + angka per gerbang sama +
md5 output sama. Toleransi §3.1 (|Δr| ≤ 0,001 dls.) hanya lantai minimum
untuk 5b nanti, bukan target 5a.

## 2. Yang dibangun

- `src/wrapper.rs` (36,5 KB) — `clip gates` + `clip thumbnail`,
  preflight fail-fast, pembanding kanonik laporan gates
  (`reports_match`), validasi PNG (header IHDR + md5 via `md5sum`).
  Tanpa dependensi baru (std + serde/serde_json yang sudah ada).
- `src/bin/clip.rs` — dispatch: argumen pertama `gates`/`thumbnail` →
  wrapper; selain itu → `clipvid::run_cli()` template (perilaku render
  TIDAK berubah).
- `src/lib.rs` — tambah `pub mod wrapper;`. `Cargo.toml` — nama paket
  dibedakan jadi `clipvid-wrapper-5a` (lib tetap `clipvid`, bin tetap
  `clip`) supaya tidak tabrakan fingerprint dengan template di
  `CARGO_TARGET_DIR` bersama.
- `examples/kartu-v4/thumbnail.json` — spec thumbnail Kartu v4 (field
  dari kode builder; `FACE_T` tidak dipakai — memang tidak ada).
- `tools/compare_gates_reports.py` — pembanding kanonik independen.
- `README-5A.md` — cara pakai.

**Binary:** `fase0-trial/target/release/clip`, md5
`e79ddafcbdc4a3ee1c18eafedc91e5e9`, 29.464.136 B. **Catatan:**
binary bersama ini sebelumnya adalah binary template promosi 5e
(md5 `0e09aa95…`) — build 5a menimpanya (pola yang sama seperti 5e).
Perilaku render diverifikasi ulang: `timeline` Nyolong benar +
smoke render `0..120` 37,3 dtk, `work/smoke120.mp4` md5
`7125d1fe5f4e7bef5bf2bbbb08f42b17`.

**Perubahan kecil di salinan (bukan template):** (a) symlink media
`examples/nyolong/media/*` di-re-point dari `../../../../../` ke
`../../../../fase1-prototype/media/` — salinan ini satu level lebih
dangkal dari template, symlink relatif lama menunjuk ke
`motion-klip/fase1-prototype/` yang tidak ada (pola yang sama dipakai
fase5e); (b) test `pilot_nenek_…` di `src/spec.rs`: path
`../../fase4-pilot/` → `../fase4-pilot/` (alasan sama; isi test tidak
berubah).

## 3. `clip gates` — hasil

Perintah: `clip gates --spec <gates-spec.json> --out <dir>` → panggil
`python3 fase2-gates/run_gates.py`, teruskan exit code, cetak ringkasan
dari `gates_report.json`.

| Run | Render md5 | Verdict | Python | Overhead wrapper |
|---|---|---|---|---|
| Langsung Nyolong | `851b5660…` | **11/11 PASS** (87,4 dtk) | — | — |
| Wrapper Nyolong | `851b5660…` | **11/11 PASS** (84,7 dtk lap.; Python 85,5 dtk) | 85,5 dtk | **0,01 dtk** |
| Langsung Nenek v2 5e | `e9df84bf…` | **11/11 PASS** (44,6 dtk) | — | — |
| Wrapper Nenek v2 5e | `e9df84bf…` | **11/11 PASS** (42,2 dtk lap.; Python 43,0 dtk) | 43,0 dtk | **0,01 dtk** |

Angka per gerbang (identik di keempat run + identik dengan baseline
tersimpan):

| Gerbang | Nyolong (template 5e) | Nenek v2 5e |
|---|---|---|
| G1 SFX sync | 11/11 | 1/1 |
| G2 ducking | 1,83× | 3,20× |
| G3 loudnorm | −14,3 LUFS, TP −4,37 | −14,0 LUFS, TP −3,22 |
| G4 dominance | 3/3 | 1/1 |
| G5 word audit | 18/31 | 30/48 |
| G6 CUT COUNT | 0 segmen | 0 segmen |
| G6b black-hole | lolos | lolos |
| G7 frame identity | 3/3 | 3/3 |
| G8 VFX | 8/8 | 1/1 |
| G9 eye-check (probe) | 12/12 | 12/12 |
| G10 outro | 5/5 | 5/5 |

**Perbandingan kanonik** (`tools/compare_gates_reports.py`, exit 0 =
identik) — 4/4 IDENTIK:

| Pasangan | Hasil |
|---|---|
| langsung vs wrapper — Nyolong | IDENTIK |
| langsung vs wrapper — Nenek 5e | IDENTIK |
| wrapper vs baseline tersimpan — Nyolong (`results/nyolong_template_5e-promosi/`) | IDENTIK |
| wrapper vs baseline tersimpan — Nenek (`fase5e/work/gates_nenek_5e/`) | IDENTIK |

**Catatan jujur soal "md5-identik" laporan:** md5 MENTAH
`gates_report.json` memang BERBEDA antar-run (langsung Nyolong
`cf4ea435…` vs wrapper `ce8538cc…`; Nenek `d8c79695…` vs
`78976ae2…`). Penyebabnya DUA field yang memang harus beda tiap run,
dan keduanya BUKAN angka ukur: (1) `elapsed_s` (total + per gerbang)
— waktu jalan beda 87,4 vs 84,7 dtk; (2) path evidence G9
(`work/<nama-run>/frames/eye_*.png` — nama outdir + prefix cwd
`work/` vs `results/`). Setelah kedua field itu dinormalisasi,
seluruh isi laporan — verdict, semua angka, semua checks/evidence —
IDENTIK byte-per-byte secara kanonik (termasuk ukuran file: selisih
13 byte persis = 13 path G9 × selisih 1 karakter nama outdir).
Pembanding kanonik ini ada di `tools/compare_gates_reports.py` +
`wrapper::reports_match` (diuji unit test). Klaim "identik" di laporan
ini selalu berarti **kanonik** dalam arti itu — bukan md5 mentah.

Bukti: `work/gates-direct-nyolong/`, `work/gates-wrapper-nyolong/`,
`work/gates-direct-nenek5e/`, `work/gates-wrapper-nenek5e/` (masing-masing
`gates_report.json` + `.md` + `frames/` + `.log`).
Tambahan: subset `--gates G6` via wrapper (binary final): PASS 1/1,
overhead 0,01 dtk, exit 0 — exit code diteruskan dengan benar.

## 4. `clip thumbnail` — hasil

Referensi: **Kartu Rahasia v4** (lengkap di lokal; Bayi Alien v22
TIDAK ada di disk — sesuai rencana §4.3). Set v4 = **9:16 + 3:4**
(tidak ada builder v4 16:9; 16:9 tetap Drive-only per aturan 46/48).

| Format | Builder langsung | Via `clip thumbnail` | Referensi tersimpan |
|---|---|---|---|
| 9:16 (1080×1920) | 6,4 dtk, md5 `2e7ad1e53ad06bc0d16d8cc5c945e704` | 5,9 dtk, md5 **`2e7ad1e53ad06bc0d16d8cc5c945e704`** | `2e7ad1e5…` ✅ |
| 3:4 (1080×1440) | 5,8 dtk, md5 `d4d30bdbf78d8c9d7d55ca9f5ae4c882` | 5,8 dtk, md5 **`d4d30bdbf78d8c9d7d55ca9f5ae4c882`** | `d4d30bdb…` ✅ |

Kedua PNG **byte-identik** (md5 mentah, bukan kanonik) di 3 run
berturut-turut: langsung, wrapper (2×). Ukuran: 9:16 = 1.497.312 B,
3:4 = 1.085.362 B. Backup pra-uji di `work/kartu-v4-backup/` (md5 sama
dengan hasil akhir — file di `kartu-rahasia/out/` kembali ke isi yang
sama persis setelah rebuild). Overhead wrapper thumbnail: **0,18 dtk**
(run ke-2) / **0,35 dtk** (run final) — di luar kerja Python ~12 dtk.

**`thumbnail.json`:** field memakai nama yang hidup di kode builder
v4 — `facecam.{asset_hd, pupil_hd, scale, pupil_canvas, arc_base}`,
`gameplay.{asset, frame, crop, x_bias}`, `card.{lines, y0, size}`,
`label_strip.{labels, gold_last, gold_cx}`, `overrides."3x4"`
(`card_y0` 751, `facecam_left` −124). Nilai diverifikasi dari source
builder: SCALE 1,95, PUPIL_HD (347,5, 179,0), ARC_BASE 710, kartu
700×460 di y0 760, teks "KARTU TCG GTA 6?!" / "GUA ORANG PERTAMA?!",
pink = "TCG" saja, emas TERAKHIR cx 0,88. Spec diuji unit test
(parse + semua file yang di-pin ada di disk).

## 5. Tahap upscale — keputusan desain (jujur)

`clip thumbnail` TIDAK me-re-run script upscale (`upscale_kartu_390.py`).
Alasan, dengan bukti:

1. **GFPGAN PyTorch tidak deterministik** (temuan RE 5 Des): 2 run pada
   wajah aligned yang sama → PSNR **54,80 dB** antar-run, 19,3% piksel
   berubah. Menjalankan ulang upscale akan menghasilkan aset HD dengan
   md5 BERBEDA → builder output berbeda → gerbang GO "md5-identik"
   gagal BY DESIGN, bukan karena wrapper rusak.
2. **Trim HD→trim440 tidak punya skrip.** Upscale menghasilkan
   `windah_kartu_390_hd.png` (560×520); builder memakai
   `windah_kartu_390_hd_trim440.png` (560×440, md5 `34e02d6d…`) yang
   dibuat manual tanpa skrip yang tersimpan. Menjalankan upscale saja
   tidak mereproduksi input builder.
3. Karena itu tahap upscale di 5a adalah **PINNED ARTIFACT**: wrapper
   memverifikasi aset HD ada + md5 cocok dengan spec → SKIP dengan
   alasan tercatat; bila hilang/md5 tidak cocok → **fail-fast exit 2**
   dengan pesan yang menjelaskan kenapa rebuild diam-diam dilarang
   (diuji: `work/thumb-bad-md5.json` → exit 2). Venv + model tetap
   diverifikasi ada di preflight (fail-fast bila hilang).

Jalur eksekusi upscale yang benar (dengan baseline fixed-noise
`randomize_noise=False`) adalah pekerjaan **5c**, bukan 5a.

**Catatan terkait:** skrip audit lama `verify_9x16.py` / `verify_3x4.py`
TIDAK dipakai sebagai tahap audit wrapper — keduanya meng-hardcode path
PNG **v1** + estimasi pupil v1, jadi mengaudit file yang salah untuk
v4. Audit wrapper = validasi output (file ada, dimensi PNG dari header
IHDR, md5 = `expected_md5`) + klaim md5 dari stdout builder
("SAVED … md5 …") dicocokkan. Audit Mandor v4 sendiri sudah LOLOS
sebelum 5a (`AUDIT_MANDOR_v4.md`); 5a membuktikan pipeline-nya
mereproduksi artefak yang sama byte-per-byte.

## 6. Fail-fast — diuji (semua exit 2, sebelum kerja apa pun)

| Kasus | Hasil |
|---|---|
| `thumbnail` aset facecam hilang (`work/thumb-bad-asset.json`) | exit 2, "preflight GAGAL: facecam.asset_hd …" |
| `thumbnail` builder hilang (`work/thumb-bad-builder.json`) | exit 2, "preflight GAGAL: formats.9x16.builder …" |
| `thumbnail` md5 aset HD tidak cocok (`work/thumb-bad-md5.json`) | exit 2 + penjelasan larangan rebuild diam-diam |
| `thumbnail` flag asing (`--nope`) | exit 2 + usage |
| `gates` tanpa `--spec` | exit 2 + usage |
| `gates` spec tidak ada | exit 2, "gates spec tidak ditemukan" |

PNG v4 di disk TIDAK berubah selama semua uji fail-fast (md5 tetap
`2e7ad1e5…` / `d4d30bdb…` sesudahnya).

## 7. `cargo test` — 20/20 hijau, 0 warning

12 test template (validasi spec Nyolong + Nenek + fidelity Fase 1) +
8 test wrapper baru: parse argumen gates/thumbnail, tolak flag asing,
strip `elapsed_s`, deteksi beda angka nyata, baca dimensi PNG dari
IHDR, `reports_match` (abaikan waktu + outdir), spec Kartu v4 parse +
semua file yang di-pin ada.

## 8. Gerbang GO 5a — checklist

| Gerbang | Hasil |
|---|---|
| Kedua perintah output md5-identik vs Python langsung | ✅ thumbnail md5 mentah identik (2 format); gates identik kanonik 4/4 (lihat §3 soal `elapsed_s` + path G9) |
| Gates 11/11 PASS Nyolong template (851b5660…) + Nenek v2 5e (e9df84bf…) | ✅ keduanya, angka per gerbang identik dengan run sebelumnya + baseline tersimpan |
| Overhead subprocess < 5 dtk per perintah | ✅ gates 0,01 dtk; thumbnail 0,18–0,35 dtk |
| Venv/model/token hilang → error jelas SEBELUM kerja | ✅ 6 kasus fail-fast, semua exit 2 (venv/model dicek di preflight; token N/A — tidak ada perintah upload/drive di 5a) |
| `cargo test` hijau | ✅ 20/20, 0 warning |

## 9. Temuan jujur + yang belum terbukti

1. **Overhead pertama thumbnail 7,37 dtk — DIPERBAIKI.** Run wrapper
   pertama mengukur overhead 7,37 dtk (> gerbang 5 dtk). Penyebab:
   preflight menjalankan `venv_python -c "import torch, …"` (~7 dtk).
   Import torch hanya relevan bila upscale benar-benar dijalankan —
   di 5a tidak. Probe diganti ringan (`--version` + cek file model),
   diukur ulang 2×: **0,18 dtk dan 0,35 dtk**. Pelajaran: preflight
   harus semurah mungkin; cek berat milik jalur eksekusi, bukan wrapper.
2. **Overhead gates "0,00 dtk" pada run pertama** adalah artefak
   pembulatan 2 desimal (pre+pasca < 0,005 dtk). Format diubah ke 3
   desimal; run final: **0,01 dtk**.
3. **G9 eye-check manusia TETAP wajib dan BELUM dilakukan di 5a.**
   Suite hanya membuktikan probe angka 12/12 + contact sheet ada.
   Verdict mata manusia atas render Nyolong/Nenek sudah ada dari
   Fase 4/5e (bukan diulang di 5a) — 5a tidak mengklaim eye-check baru.
4. **Jalan buntu yang dihindari:** membandingkan laporan gates dengan
   md5 mentah terlihat "gagal" (G9 saja) sampai ditemukan bahwa
   evidence G9 berisi path outdir + prefix cwd. Perbandingan kanonik
   yang benar mendokumentasikan DUA normalisasi (waktu + path).
   Tanpa ini, verifikator berikutnya akan mengulang kebingungan yang sama.
5. **Toolchain apt hilang ke-3 kalinya** (nasm/yasm/clang + libx264-163
   lenyap dari sistem; file `/home/hatch` selamat — konsisten dengan
   reset image sistem). Dipulihkan: `apt-get update + install nasm yasm
   clang libclang-dev` + `dpkg -i ~/workspace/tools/libx264-163_*.deb`
   + `scripts/ensure-libx264.sh` (OK). **Catatan untuk semua fase
   berikut: cek toolchain di AWAL setiap sesi kerja, jangan asumsikan
   masih ada.**
6. **`reports_match` (Rust) belum terpakai binary** — verifikasi
   perbandingan dilakukan lewat `tools/compare_gates_reports.py` +
   unit test. Fungsinya sama; pengkabelan ke subcommand `clip gates
   --compare` ditunda (di luar scope 5a).
7. **16:9 Kartu v4 tidak ada** — bukan kekurangan wrapper; memang tidak
   ada builder v4 16:9 (hanya v1/v2). Bila suatu saat dibutuhkan, perlu
   builder baru + spec baru, bukan perubahan wrapper.
8. **Tidak ada uji beban konkuren.** Semua run gates/thumbnail
   dijalankan berurutan di VM sepi (load ~0,7). Peringatan suite
   "jangan jalankan dua run bersamaan" dipatuhi.

## 10. File + bukti

Workdir `fase5a-wrapper/`: `src/wrapper.rs`, `src/bin/clip.rs`,
`src/lib.rs`, `Cargo.toml`, `examples/kartu-v4/thumbnail.json`,
`tools/compare_gates_reports.py`, `README-5A.md`, `LAPORAN_FASE5A.md`
(ini), `work/` (log + laporan gates 4 run + `gates-final-smoke/` +
`smoke120.mp4` + `kartu-v4-backup/` + 3 spec fail-fast).

**Tidak disentuh di luar workdir 5a kecuali membaca** — pengecualian
yang memang menjadi scope uji: rebuild in-place PNG Kartu v4
(`kartu-rahasia/out/thumbnail_{9x16,3x4}_v4.png`, isi akhir md5-identik
dengan sebelum uji; backup di `work/kartu-v4-backup/`) dan laporan
gates di `work/` (bukan di `fase2-gates/results/`).

## 11. Langkah berikut (belum dikerjakan — butuh keputusan)

- **Fase 5b** (gates native bertahap, urutan risiko-naik G6→G3→G10→G8→
  G6b→G9→G5→G2→G7→G1→G4 terakhir + restrukturisasi ekstraksi ffmpeg)
  — prasyarat 5a GO terpenuhi; mulai hanya atas perintah.
- **Fase 5c** — thumbnail native; prasyarat: baseline GFPGAN
  fixed-noise + referensi GO (Kartu v4 kini siap sebagai referensi
  lokal pengganti Bayi Alien v22) + `thumbnail.json` sudah dipakai di
  1 klip nyata (Kartu v4, 5a ini).
- PRD/design tetap DRAF (tidak disentuh di 5a); update dari hasil
  Fase 4/5a menunggu keputusan Boss soal GO ClipVid.
