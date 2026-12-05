# ClipVid Fase 5b — Gates native (stage 1–4, SELESAI)

**Status akhir: ✅ GO — semua 11 gerbang native, 0 fallback.** Binary final
`target/release/clip` md5 `e8c0469b30646418403a49966a15e34b` (30.129.568 B);
`cargo test` **42/42**, 0 warning. Nyolong 11/11 (463 angka identik + 1 dalam
toleransi), Nenek 11/11 (**102/102 bit-identik**), fixture blackhole 7/11 PASS,
4 FAIL (G6, G6b, G7, G9) pola sama di Rust dan Python. Default tanpa flag
tetap perilaku 5a (kanonik identik). Invokasi ffmpeg Nyolong 27→17, Nenek
12→8; kerja Python 0,0 dtk pada run native penuh. Detail + tabel parity +
temuan jujur: `LAPORAN_FASE5B.md` (konsolidasi akhir; laporan stage:
`LAPORAN_FASE5B_STAGE1/2/3.md`).

Workdir: salinan `fase5a-wrapper/` + `src/gates/` (gerbang native) +
integrasi `--gates-native` di `clip gates`.

## Pakai

```bash
# Build di workdir 5b SENDIRI (jangan timpa binary fase0-trial):
#   CARGO_TARGET_DIR=$PWD/target bash ../scripts/ensure-libx264.sh
#   (wajib sebelum build/test pertama — tanpa symlink libx264.so di
#   target lokal, link gagal `unable to find library -lx264`)
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR=$PWD/target

# Build + test (42 test: 30 stage 1 + 7 stage 2 + 5 stage 3)
cargo build --release
cargo test --release

# Perilaku 5a (default — semua Python, tidak berubah):
$CARGO_TARGET_DIR/release/clip gates --spec <gates-spec.json> --out <dir>

# Hybrid 5b — SEMUA 11 gerbang native (stage 3–4, final):
$CARGO_TARGET_DIR/release/clip gates --spec <gates-spec.json> --out <dir> \
  --gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10

# Sebagian native saja (boleh dikombinasikan dengan --gates):
$CARGO_TARGET_DIR/release/clip gates --spec <spec.json> --out <dir> \
  --gates G6,G3,G1 --gates-native G6
```

Gerbang native (final, stage 3–4): **SEMUA 11 — G1, G2, G3, G4, G5, G6, G6b, G7,
G8, G9, G10**. Tidak ada gerbang yang tetap Python; fallback kosong. Nama di
`--gates-native` yang belum native → error jelas, exit 2.

Setiap baris ringkasan ditandai `[native]` / `[python]`; laporan
gabungan ditulis ke `<out>/gates_report.json` + `.md` (struktur sama
seperti `run_gates.py`). Exit 0 = semua PASS, 1 = ada FAIL/ERROR.

## Verifikasi parity (Rust vs Python)

```bash
# 1. Baseline Python (tanpa flag) + hybrid (dengan flag), spec yang sama
# 2. Bandingkan:
python3 tools/compare_rs_py.py <laporan-rust.json> <laporan-python.json>
# Exit 0 = verdict identik + semua angka identik/dalam toleransi §3.1.
# Harness melaporkan 3 angka terpisah: IDENTIK persis / hanya-dalam-
# toleransi / beda — klaim "bit-identik" HANYA bila yang tengah = 0.
```

Hasil akhir stage 4 (5 Des 2026, run FRESH binary final `e8c0469b…`):
Nyolong **463 angka IDENTIK persis + 1 dalam toleransi** (WOMP WOMP
`decomp_peak` 0,2735 vs 0,2736 — batas bulat 4 desimal, Δ mentah 4,7e-06),
Nenek **102/102 bit-identik**, fixture blackhole **463 identik + 2 dalam
toleransi** (BRUH + Faaah #5, pola batas-bulat yang sama). Semua laporan
Stage 4 kanonik IDENTIK dengan run verifikasi koordinator (`work/verify3-*`).
Detail: `LAPORAN_FASE5B.md`.

## Filter SOS (stage 2)

Koefisien filter scipy di-bake sekali di Python, BUKAN dihitung Rust:

```bash
python3 tools/bake_sos.py   # -> specs/sos_coefficients.json (8 filter)
```

`src/gates/filter.rs` mengimplementasi `sosfilt` (DF-II transposed)
+ `sosfiltfilt` (odd-extension + `sosfilt_zi`, aturan padlen scipy
1.11.4 — dibaca dari sumber ter-install). Verifikasi vs scipy pada
audio nyata: max|Δ| ≤ 1,1e-11 (target < 1e-6) — lihat
`work/sosfilt_verify/verify_real_audio.py`.

## Catatan penting

- **Luma Rec.601 = rumus Pillow** `(R*19595 + G*38470 + B*7471 +
  0x8000) >> 16` — BUKAN `(299,587,114)/1000` (meleset 1 level di
  ~0,17% piksel) dan bukan float `0,299/0,587/0,114`. **Terbukti
  eksak (0 piksel beda) di 73 frame nyata = 151 juta piksel** (deep-
  dive Stage 2). Laporan `work/hybrid-nyolong/` (Stage 1) adalah
  run LAMA dengan rumus (299,587,114) — jangan dipakai sebagai
  pembanding; yang benar `work/hybrid-nyolong2/` (Stage 1 iterasi 2)
  dan `work/stage2-hybrid-nyolong/` (Stage 2).
- **Contact sheet G9 tidak md5-identik** dengan PIL (resize CatmullRom
  + zune-jpeg vs BICUBIC + libjpeg) — by design; yang di-parity-kan
  hanya angka probe + verdict + daftar frame.
- **Decode audio: 1x per file per run (sisi Rust)** — `AudioCtx`
  cache per path; f1/raw/template dipakai ulang lintas gerbang.
  **Stage 3: double-decode LUNAS** — semua 11 gerbang native,
  `run_gates.py` tidak dipanggil sama sekali, `build_ctx` Python
  tidak dibangun; invokasi ffmpeg Nyolong 27→17, Nenek 12→8
  (lihat LAPORAN_FASE5B_STAGE3.md §6).
- **Resize Lanczos: replikasi PIL, BUKAN crate `image`** — crate
  Lanczos3 menyimpang ±1 level di 5,9–9,7% piksel (Δd sampai 0,004;
  f700 Nyolong 12,00→11,99). `resize_lanczos_pil` (f64, normalisasi
  bobot SETELAH clip ke rentang valid + intermediate horizontal
  dibulatkan ke u8) hanya 0–14 piksel beda dari PIL per crop
  (max|Δ|=1), semua nilai tampil G7 identik. Cabang downscale belum
  teruji pada data nyata — jangan pakai di luar G7 tanpa mengukur.
- **xcorr: korelasi langsung, tanpa FFT** — terbukti identik dengan
  numpy sirkular (Δpeak ≤ 2,4e-15, lag identik) karena nfft ≥ 2n−1
  membuat suku wrap-around nol. Tidak ada rustfft di cache registry;
  tidak dibangun hand-roll FFT.
- **Satu angka tidak bit-identik di seluruh suite:** `decomp_peak`
  jatuh tepat di batas pembulatan 4 desimal (nilai mentah 0,27355±5e-06)
  — WOMP WOMP di render utama, BRUH + Faaah #5 di fixture. Akar:
  akumulasi dot product f32 (numpy pairwise vs Rust sekuensial f64).
  Verdict tidak berubah; bukan divergensi logika — jangan "perbaiki"
  dengan meniru urutan akumulasi numpy.
- Toolchain apt hilang tiap reset image sistem — cek `nasm/yasm/clang`
  + libx264 **.163** di awal setiap sesi (`scripts/ensure-libx264.sh`).
- Jangan `cargo clean` target dir bersama (`fase0-trial/target`).
  Build 5b memakai `fase5b-gates/target` sendiri (binary 5b TIDAK
  lagi menimpa `fase0-trial/target/release/clip`).

## Stage 3 + 4 (5 Des 2026) — G7 + G1 + G4 native, GO; integrasi + verifikasi akhir

Semua 11 gerbang native (`NATIVE_GATES` lengkap); binary
`e8c0469b…` (30.129.568 B); `cargo test` **42/42**, 0 warning (di-rerun
di Stage 4). Nyolong 11/11 (463 angka identik + 1 dalam toleransi),
Nenek 11/11 (**102/102 bit-identik**), fixture 7/11 PASS, 4 FAIL
(G6, G6b, G7, G9) pola sama (G7 FAIL, clip 500: 26,11). Default tanpa
flag tetap perilaku 5a (kanonik identik). Fallback: **0**. Invokasi
ffmpeg Nyolong 27→17, Nenek 12→8; waktu −33%/−38% (Stage 4 fresh).
Detail + tabel parity + angka mentah: `LAPORAN_FASE5B_STAGE3.md` +
`LAPORAN_FASE5B.md` (konsolidasi akhir).

**Koreksi teks (ditemukan koordinator, jangan diulangi):** fixture
adalah "7/11 PASS, 4 FAIL" (bukan "7/11 FAIL"); Nyolong f700 G7 via
"langsung" (bukan "penengah-ref" — itu clip 700 pada fixture, 12,06).
**Koreksi angka rencana:** Faaah #3 margin 0,12 (bukan 0,01–0,02);
Nenek corr0 margin 0,014 (bukan 0,003); fixture clip 500 26,11
(bukan 18,89); Nyolong f700 12,00 via "langsung".
