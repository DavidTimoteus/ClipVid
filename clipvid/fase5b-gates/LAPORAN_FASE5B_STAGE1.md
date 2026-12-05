# LAPORAN Fase 5b Stage 1 — Infrastruktur bersama + gerbang murah (G6, G3, G10, G8, G6b, G9)

**Tanggal:** 5 Des 2026, ~15:18–16:05 WIB. **Workdir:**
`~/workspace/motion-klip/super-engine-rust/fase5b-gates/` (salinan
`fase5a-wrapper/` — SALIN, bukan pindah; `fase5a-wrapper/` dan
`fase3-skill/template/` TIDAK diubah).
**Verdik: GO — semua gerbang stage 1 LOLOS** (parity bit-identik, bukti
angka di bawah).

**Batasan yang dipatuhi:** tidak hubungi Boss, tidak push GitHub, tidak
simpan Drive, tidak upload YouTube. Tidak ada perubahan di
`fase5a-wrapper/` / `fase3-skill/template/` / `fase2-gates/`.

## 1. Ringkasan hasil

| Item | Hasil |
|---|---|
| `cargo test --release` | **30/30 hijau** (20 lama 5a/template + 10 baru 5b), 0 warning baru |
| Gerbang native stage 1 | **6/6 native, 0 fallback**: G6, G3, G10, G8, G6b, G9 |
| Parity Nyolong template (851b5660…) | verdict identik 6/6, **319 angka IDENTIK persis**, 0 dalam toleransi, 0 beda |
| Parity Nenek v2 5e (e9df84bf…) | verdict identik 6/6, **51 angka IDENTIK persis**, 0 dalam toleransi, 0 beda |
| Fixture blackhole | G6b FAIL (7 frame hitam) + G9 FAIL (11/12) di Rust == Python; parity kasus FAIL **279 angka IDENTIK persis** |
| Baseline 5a di workdir 5b | Nyolong + Nenek 11/11 PASS, **IDENTIK kanonik** vs laporan 5a |
| Smoke render 0..120 | md5 **`7125d1fe…` IDENTIK** dengan 5a — jalur render tak berubah |
| Binary `clip` (5b) | md5 `a97441bb427ec6599e45c07b07544324`, 29.839.320 B (5a: `e79ddafc…`, 29.464.136 B — binary bersama di `fase0-trial/target` tertimpa, pola yang sama seperti 5a/5e) |

Target Boss Q2 ("usahakan sama persis") **terpenuhi**: bukan hanya
dalam toleransi §3.1 — semua 649 angka yang dibandingkan (319 + 51 +
279) IDENTIK persis, tanpa satu pun yang hanya "dalam toleransi".

## 2. Langkah 0 — toolchain dipulihkan (hilang ke-4 kalinya)

Kondisi awal sesi: `nasm`/`yasm`/`clang` KOSONG, libx264 hanya .164.
Dipulihkan: `apt-get update` (72,3 MB dalam 12 mnt 43 dtk — proxy
lambat, bukan hang; `/var/lib/apt/lists/partial` tumbuh 328 MB selama
jalan) + `apt-get install -y nasm yasm clang libclang-dev` +
`dpkg -i ~/workspace/tools/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb`
+ `scripts/ensure-libx264.sh` (OK, 4 symlink dist/lib sudah ada).
Verifikasi: nasm/yasm/clang ada, ffmpeg/ffprobe 8.1.2 jalan, cargo
1.100.1 di `~/.cargo/bin` (tetap TIDAK di PATH default — semua perintah
cargo di laporan ini memakai `PATH="$HOME/.cargo/bin:$PATH"`).

## 3. Langkah 1 — baseline di workdir 5b

Perintah 5a tanpa flag (default = semua Python) di workdir baru:

| Run | Verdict | Waktu laporan | Invokasi ffmpeg |
|---|---|---|---|
| Nyolong template (`nyolong_template_5e.json`) | 11/11 PASS, md5 `851b5660…` | 87,7 dtk | **27** (17 decode audio + 7 ekstraksi frame + blackdetect + ebur128 + loudnorm) |
| Nenek v2 5e (`fase5e/nenek_v2_5e.json`) | 11/11 PASS, md5 `e9df84bf…` | 44,7 dtk | **12** (5 decode audio + 4 ekstraksi + blackdetect + ebur128 + loudnorm) |

Perbandingan kanonik (`tools/compare_gates_reports.py`, exit 0):
baseline 5b vs laporan 5a tersimpan — **IDENTIK 2/2** (Nyolong +
Nenek). Angka 27 invokasi/run Nyolong persis seperti profiling
RENCANA §11.1(c). Bukti: `work/baseline-5b-nyolong/`,
`work/baseline-5b-nenek5e/` + log invokasi
`work/ffmpeg_invocations_baseline_*.log`.

Catatan: spec Nenek yang dipakai adalah `fase5e/nenek_v2_5e.json`
(render `fase5e/out/nenek_horor_v2_5e.mp4`, md5 `e9df84bf…`) —
BUKAN `fase2-gates/specs/nenek_v2.json` (render Fase 4, md5
`1907cb…`). Inilah pasangan (render + spec) yang dipakai verifikasi 5a.

## 4. Langkah 2 — infrastruktur bersama (`src/gates/`)

| Modul | Isi |
|---|---|
| `gates/mod.rs` | `NATIVE_GATES = [G6, G3, G10, G8, G6b, G9]`, `FrameCache`, `is_native` |
| `gates/report.rs` | `GateResult` mirror JSON Python (id, name, status, summary, evidence, checks, notes, elapsed_s) + `py_round` + `py_float_str` |
| `gates/spec.rs` | `GatesSpec` — subset spec yang dipakai gerbang native (field lain diabaikan) |
| `gates/ffmpeg.rs` | `decode_audio` (invokasi SAMA PERSIS `ffmpeg -v error -i … -ac 1 -ar 48000 -f f32le -`), `extract_frames` (1 invocation `select`), `blackdetect`, `ebur128`, `loudnorm_measure` |
| `gates/pixels.rs` | Load PNG (crate `image`), luma 601, fraksi piksel, mask lingkaran, contact sheet |
| `gates/runner.rs` | Union frame → 1 ekstraksi gabungan → jalankan gerbang native → hitung invokasi |
| `gates/{cut_count,loudnorm,outro,vfx,blackhole,eye}.rs` | Keenam gerbang (lihat §5) |
| `tools/compare_rs_py.py` | Harness parity Rust-vs-Python (baru) |
| `tools/ffmpeg_count.sh` + `work/ffmpeg-shim/` | Shim pencatat invokasi ffmpeg (pengukuran saja) |

### 4.1 Kalibrasi luma — dua kali salah, ketiga benar (temuan terpenting stage 1)

1. **Percobaan 1 — rumus float** `0,299R+0,587G+0,114B`: mean crop
   meleset s.d. 0,04 vs PIL — ditolak sebelum dipakai (terlalu dekat
   ke batas |Δluma| ≤ 0,1).
2. **Percobaan 2 — rumus integer** `(R*299+G*587+B*114+500)//1000`:
   cocok s.d. 5e-7 pada 2 frame kalibrasi pertama (fin_01, src_01) —
   dipakai, lalu parity pertama Nyolong menemukan **3 angka luma
   round-1 desimal meleset 0,1** (G6b f434 full 46,9 vs 46,8; f504
   crop 18,1 vs 18,0; f546 full 46,1 vs 46,0). Akar: pada frame
   `all_0008.png` rumus ini berbeda 1 level di **3.539/2.073.600
   piksel (semua searah)** → mean meleset 0,0017 → membalik
   pembulatan di batas .x5. Dua frame kalibrasi pertama kebetulan
   seimbang (±1 saling meniadakan) — kalibrasi 2 frame TIDAK cukup.
3. **Rumus benar — fixed-point 16-bit Pillow**
   `(R*19595 + G*38470 + B*7471 + 0x8000) >> 16`: **0 piksel berbeda
   vs PIL pada 3 frame** (all_0008, fin_01, src_01), mean identik
   bit-per-bit. Setelah perbaikan ini parity Nyolong jadi 319/319
   IDENTIK persis (iterasi 2). Spot check: L(255,0,0)=76,
   L(0,255,0)=150, L(0,0,255)=29 — sama dengan PIL.
   Pelajaran dicatat di `pixels.rs`: jangan kalibrasi rumus dari 2
   frame saja; uji sampai 0 piksel berbeda.

### 4.2 Pembulatan gaya Python

`py_round` memakai format desimal Rust (`{:.n}`) + parse kembali —
round-half-even seperti Python `round()`. Diverifikasi unit test
melawan nilai Python yang diukur langsung, termasuk jebakan:
`round(12.95,1)=12.9`, `round(2.675,2)=2.67`, `round(0.125,2)=0.12`,
`round(2.5,0)=2`. Rust `.round()` (half-away) memberi hasil lain di
semua kasus itu — tidak dipakai.

### 4.3 `decode_audio` (infra untuk tahap berikut)

Diuji unit test dengan nilai eksak dari Python: file
`sfx_kaching.wav` → **81.602 sampel**, 3 sampel pertama
`[-0.05679642, -0.10323483, -0.05109951]` — sama persis. Invokasi
ffmpeg identik dengan `common.decode_audio`; konversi byte→f32
`from_le_bytes` terbukti benar.

### 4.4 Ekstraksi terstruktur — 1 invokasi gabungan

Union semua frame yang dibutuhkan gerbang video native, diurutkan,
satu `select='eq(n\,…)+…'` + `-vsync 0`, map posisi→frame (pelajaran
Fase 2: PNG keluar urut sesuai idxs, bukan nomor frame). PNG hasil
ekstraksi gabungan **byte-identik** dengan ekstraksi per-gerbang
Python (md5 `e1fb7477…` sama untuk frame 434) — jadi penyatuan
invokasi tidak mengubah satu piksel pun.

## 5. Langkah 3 — gerbang murah (native semua, 0 fallback)

Urutan pengerjaan risiko-naik sesuai tugas (G6 → G3 → G10 → G8 →
G6b → G9). Semua diuji parity vs Python di Nyolong + Nenek.

### 5.1 Tabel parity per gerbang

| Gerbang | Native? | Nyolong: verdict + angka | Nenek: verdict + angka |
|---|---|---|---|
| G6 CUT COUNT | ✅ native | PASS identik, 0 segmen; evidence `black_segments` identik | PASS identik, 0 segmen |
| G3 Loudnorm | ✅ native | PASS identik: −14,3 LUFS / TP −4,37; evidence ebur128 + loudnorm identik | PASS identik: −14,0 LUFS / TP −3,22 |
| G10 Outro residue | ✅ native | PASS identik 5/5 (fraksi biru 0,000 / 1,000) | PASS identik 5/5 |
| G8 VFX presence | ✅ native | PASS identik 8/8 (red 0,148–0,149; gold 0,29; green 0,247; lift 38,66) | PASS identik 1/1 (red 0,162) |
| G6b Regresi lubang-hitam | ✅ native | PASS identik 62/62 cek (luma per frame identik) | PASS identik (boundaries kosong → 0 cek, sama seperti Python) |
| G9 Eye-check | ✅ native | PASS identik 12/12 probe; sheet 1080×1440 JPEG | PASS identik 12/12 probe; sheet 1080×1440 JPEG |

Rincian angka: harness `tools/compare_rs_py.py` — Nyolong **319
identik / 0 dalam toleransi / 0 beda**; Nenek **51 identik / 0 / 0**.
Per gerbang: summary + notes + evidence (kecuali path G9, lihat
§5.2) juga identik, bukan hanya verdict.

### 5.2 G9 — kejujuran soal contact sheet

Contact sheet **TIDAK dituntut md5-identik** (sesuai tugas) dan memang
tidak identik: resize PIL default BICUBIC + encoder libjpeg vs crate
`image` CatmullRom + zune-jpeg. Bukti isinya sama: mean luma sheet
Rust **54,17** vs Python **54,13**; ukuran 314.577 B vs 260.594 B
(encoder berbeda). Yang di-parity-kan — angka probe luma + verdict +
daftar frame (12) + `eye_check_human_required: true` — semuanya
identik. Verdict mata manusia tetap wajib (aturan Motion Klip);
stage 1 tidak mengklaim eye-check manusia baru.

### 5.3 Catatan per gerbang (jebakan yang ditangani)

- **G3**: parse ebur128 mereplikasi keanehan Python — baris
  `"Integrated loudness:"` diabaikan (no-op), hanya `I:` / `True
  Peak:` / `Peak:` / `LRA:` yang dibaca; ffmpeg 8.1.2 tidak mencetak
  true peak di ebur128 (evidence memang tanpa `true_peak`). JSON
  loudnorm berisi **string** (`"input_i": "-14.36"`) — parser Rust
  menerima string-atau-angka (jebakan pertama: `as_f64()` saja
  mengembalikan None). Summary memakai format float gaya Python
  (`-14.0`, bukan `-14`).
- **G8 flash**: `np.mgrid[0:1920, 0:1080]` direplikasi persis —
  yy=baris, xx=kolom, center=[cx=kolom, cy=baris]; lift 38,66 identik.
- **G6b**: `worst_frame` menyimpan luma mentah (tak dibulatkan,
  seperti Python); update hanya bila `game` membaik strict-`<`
  (frame/boundary ikut), `full` hanya nilainya. Pada kedua klip
  nilai mentah ini pun identik persis (bukan hanya dalam toleransi)
  — risiko selisih ulp terakhir dari urutan penjumlahan tidak muncul
  di run ini, tapi tetap dicatat sebagai risiko teoretis untuk klip
  lain (yang dipantau harness: toleransi |Δluma| ≤ 0,1).
- **G10**: band `im[1750:1920]` + syarat `B > R+30 & B > 80`;
  frame 780 memang tidak dicek (bukan di spec).
- **G6**: parse `black_start` mulai dari index kemunculan token
  (prefix `[Parsed_blackdetect_0 …]` terbuang, seperti Python).

## 6. Integrasi — `clip gates --gates-native`

- Flag baru `--gates-native G6,G3,G10,G8,G6b,G9` (daftar gerbang yang
  jalan native; yang tidak disebut tetap fallback Python 5a).
  **Default tanpa flag = perilaku 5a** (semua Python) — tidak berubah,
  dibuktikan baseline §3 IDENTIK kanonik.
- Nama gerbang yang belum native di flag (mis. `--gates-native G1`)
  → error jelas, exit 2 (fail-fast). `--gates` subset + native
  dikombinasikan: native ∩ subset jalan Rust, sisanya Python
  (diuji: `--gates G6,G3,G1 --gates-native G6` → G6 native, G3+G1
  Python, 3/3 PASS).
- Laporan digabung jadi satu `gates_report.json` + `gates_report.md`
  (struktur sama seperti `run_gates.py`: clip, spec, render,
  render_md5, verdict, gates_pass/total, elapsed_s, results urutan
  ALL_GATES). Setiap baris ringkasan ditandai `[native]` / `[python]`.
- Exit code: 0 bila semua PASS, 1 bila ada FAIL/ERROR (sama seperti
  `run_gates.py`), 2 bila argumen/preflight gagal. Diuji: fixture
  G6b-only → exit 1; Nyolong G6-only → exit 0; native tak dikenal →
  exit 2.

## 7. Waktu run + invokasi ffmpeg (sebelum vs sesudah)

Waktu laporan `elapsed_s` (wall total hybrid vs baseline Python
murni). Peringatan jujur: waktu absolut tidak stabil antar-run
(RENCANA §11.1(c): 92→177 dtk untuk run yang sama); angka di bawah
adalah run yang diukur di sesi ini, bukan janji.

| Run | Baseline Python | Hybrid 5b | Hemat | Invokasi ffmpeg |
|---|---|---|---|---|
| Nyolong | 87,7 dtk | **67,0 dtk** | ~20,7 dtk | **27 → 23** (ekstraksi frame 7 → 3: 1 gabungan native + 2 Python G7) |
| Nenek 5e | 44,7 dtk | **35,1 dtk** | ~9,6 dtk | **12 → 10** (ekstraksi frame 4 → 2: 1 gabungan native + 1 Python G7) |

Sisi native saja: Nyolong 4 invokasi (1 ekstraksi 83 frame unik +
blackdetect + ebur128 + loudnorm) dalam 42,9 dtk; Nenek 4 invokasi
(1 ekstraksi 16 frame unik + 3) dalam 26,7 dtk. Sisa waktu adalah
gerbang Python (G1/G2/G4/G5/G7 — termasuk 17 decode audio Nyolong
yang belum direstrukturisasi; itu pekerjaan tahap berikut).

Waktu per gerbang (elapsed_s di laporan; Rust TIDAK termasuk waktu
ekstraksi gabungan — ekstraksi diamortisasi di "native dalam X dtk"):

| Gerbang | Nyolong Python → Rust | Nenek Python → Rust |
|---|---|---|
| G3 | 7,7 → 7,1 dtk | 10,7 → 10,3 dtk (didominasi ffmpeg ebur128/loudnorm — identik by construction) |
| G6 | 3,7 → 3,6 dtk (blackdetect) | 4,3 → 4,3 dtk |
| G6b | 33,2 → 4,2 dtk | 0,0 → 0,0 dtk (boundaries kosong) |
| G8 | 6,3 → 0,4 dtk | 4,5 → 0,1 dtk |
| G9 | 9,4 → 2,0 dtk | 11,0 → 2,3 dtk |
| G10 | 5,9 → 0,2 dtk | 7,0 → 0,2 dtk |

Ekstraksi gabungan (turunan): ~25,4 dtk Nyolong, ~9,5 dtk Nenek —
satu decode prefix 0..frame-terakhir, sama seperti satu ekstraksi
Python ke frame terjauh. Penghematan datang dari menghilangkan
decode-prefix BERULANG (7→1 ekstraksi), bukan dari bahasa Rust —
sesuai prediksi RENCANA §11.1(c).

## 8. Fixture blackhole — regresi tidak rusak

| Uji | Rust native | Python | Parity |
|---|---|---|---|
| G6b atas fixture (`nyolong_blackhole_f472_502.mp4`) | **FAIL — 7 frame hitam di jendela dissolve** | FAIL — sama persis | 279 angka IDENTIK persis (kasus FAIL) |
| G9 atas fixture | **FAIL — 11/12 frame lolos** (f500 hitam) | FAIL — sama persis | termasuk di 279 angka |
| G6b atas render final | PASS (lihat §5.1) | PASS | — |

Exit code fixture G6b-only = 1. Bukti:
`work/fixture-native/`, `work/fixture-python/`.

## 9. Gerbang GO stage 1 — checklist

| Gerbang | Hasil |
|---|---|
| `cargo test` hijau (20 lama + 10 baru) | ✅ 30/30, 0 warning baru |
| Tiap gerbang ported: verdict IDENTIK + angka dalam toleransi §3.1 (target identik) di Nyolong + Nenek, dibuktikan harness parity | ✅ 6/6 native; 319 + 51 angka IDENTIK persis (0 hanya-dalam-toleransi) |
| Fixture blackhole: G6b (+G9) TETAP FAIL atas fixture, PASS atas render final | ✅ FAIL/FAIL atas fixture (parity 279 identik), PASS/PASS atas final |
| Jumlah invokasi ffmpeg/run + waktu total tercatat sebelum vs sesudah | ✅ §7 (27→23 Nyolong, 12→10 Nenek; hemat ~20,7 / ~9,6 dtk) |
| Gerbang gagal parity setelah 2 iterasi → tetap Python | ✅ tidak ada yang gagal — 0 fallback; iterasi 1 menemukan 3 angka luma meleset 0,1 (akar: rumus luma, §4.1), iterasi 2 parity penuh |

## 10. Temuan jujur + yang belum terbukti

1. **Rumus luma (299,587,114) ternyata salah** — kalibrasi 2 frame
   memberi rasa aman palsu (cocok 5e-7). Yang benar fixed-point
   16-bit Pillow; bukti 0 piksel berbeda di 3 frame. Pelajaran:
   kalibrasi rumus harus sampai 0 piksel berbeda, bukan "mean cocok".
2. **Harness parity pertama salah mengira 3 angka gagal** — selisih
   `46.9 − 46.8` dalam float biner = 0,10000000000000142 > 0,1.
   Perbandingan toleransi kini memakai epsilon 1e-9. Setelah rumus
   luma diperbaiki, ketiga angka itu identik persis — epsilon tidak
   lagi menutupi apa pun, hanya pengaman repr.
3. **Contact sheet G9 tidak md5-identik** (by design, §5.2) — mean
   luma sheet selisih 0,04; isi sama. Bila suatu saat sheet dituntut
   identik, perlu replikasi resize BICUBIC PIL + encoder libjpeg
   (di luar scope stage 1).
4. **`worst_frame` G6b menyimpan float mentah** — di run ini identik
   persis, tapi selisih ulp terakhir secara teoretis mungkin di klip
   lain (urutan penjumlahan numpy pairwise vs Rust sekuensial).
   Harness menoleransi |Δluma| ≤ 0,1; bukan masalah praktis.
5. **Waktu hemat bersifat indikatif** — waktu absolut run-to-run
   tidak stabil (beban VM bersama); yang stabil adalah jumlah
   invokasi ffmpeg (27→23, 12→10) dan struktur penghematannya.
6. **Tidak ada uji beban konkuren** — semua run berurutan di VM sepi;
   peringatan suite "jangan jalankan dua run bersamaan" dipatuhi.
7. **G6b Nenek 0 cek** — bukan kekurangan Rust; spec Nenek memang
   `boundaries: []` (klip 1 segmen). Jaring pengaman frame hitam di
   Nenek adalah G6 + G9 (keduanya native + parity identik).
8. **Binary bersama tertimpa** — `fase0-trial/target/release/clip`
   kini build 5b (`a97441bb…`), bukan lagi 5a (`e79ddafc…`). Perilaku
   render dibuktikan tetap identik (smoke 0..120 md5 `7125d1fe…`
   sama); perilaku `clip gates` default dibuktikan IDENTIK kanonik
   (§3). Bila koordinator butuh binary 5a kembali, rebuild dari
   `fase5a-wrapper/` (sumbernya tidak diubah).
9. **Yang belum dikerjakan (tahap 5b berikut):** G5, G2, G7, G1, G4
   (tetap Python; urutan §3.3) — termasuk bake koefisien SOS scipy ke
   spec (prasyarat G1/G2/G4/G5) + restrukturisasi decode audio
   (17 invokasi/run Nyolong adalah sisa dominan). `decode_audio`
   Rust sudah ada + teruji eksak (§4.3) sebagai fondasi itu.

## 11. File + bukti

Workdir `fase5b-gates/`: `src/gates/*.rs` (12 modul), `src/wrapper.rs`
(integrasi `--gates-native` + merge), `src/lib.rs` (`pub mod gates`),
`src/bin/clip.rs` (doc), `Cargo.toml` (paket `clipvid-gates-5b` +
`image` direct dep — sudah di tree fframes, tanpa crate baru),
`tools/compare_rs_py.py`, `tools/ffmpeg_count.sh`,
`README-5B.md`, `LAPORAN_FASE5B_STAGE1.md` (ini),
`work/` (baseline 5b Nyolong/Nenek, hybrid Nyolong/Nyolong2/Nenek,
fixture native/python, split, exit-check, smoke120.mp4 md5
`7125d1fe…`, log invokasi ffmpeg 4 run). `work/` juga memuat salinan
artefak 5a dari copy workdir (bukan hasil 5b) — run 5b memakai nama
`baseline-5b-*` / `hybrid-*` / `fixture-*`.

**Tidak disentuh di luar workdir 5b kecuali membaca** — pengecualian:
binary bersama `fase0-trial/target/release/clip` (tertimpa build 5b,
pola 5a/5e) dan symlink/paket sistem dari pemulihan toolchain (§2).
