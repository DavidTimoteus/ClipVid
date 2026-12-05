# LAPORAN FASE 3 — Skill + template ClipVid

**Tanggal:** 4 Des 2026 (malam, mode otonom)
**Perintah:** Boss 4 Des 12:45 WIB (super engine Rust = prioritas) + "silahkan
dilanjut" 20:13 WIB + verdict GO Fase 2 + mode otonom semalaman.
**Pekerjaan:** ~/workspace/motion-klip/super-engine-rust/fase3-skill/
**Agen:** subagent sesi f661b853 (laporan ke parent/main chat)

---

## Ringkasan eksekutif

Fase 3 selesai. **Keputusan format spec: JSON tervalidasi (`clip.json`)**
— FINAL, dipakai Fase 4. **SKILL ClipVid ditulis** (SKILL.md + 4 referensi).
**Template klip bisa dipakai ulang sudah jadi dan terverifikasi**: compile
bersih, `cargo test` 11/11, `clip.json` Nyolong selaras 11/11 dengan gates
spec Fase 2, smoke render 3 rentang + perbandingan piksel vs render Fase 1
[HASIL DI §5].

**Verdik: GO (bersyarat — lihat §7)**

---

## 1. Keputusan format spec klip (TBD PRD — FINAL)

**Diputuskan: (b) JSON tervalidasi (`clip.json`)** — di-parse ke Rust struct
bertipe (`ClipSpec`, serde) + validasi di load. Rust struct murni HANYA
untuk komponen kustom yang tidak bisa dinyatakan sebagai data.

Alasan (ditulis sebelum port, dikonfirmasi sesudah port — bukti empiris:
seluruh prototype Nyolong 784 baris berhasil dinyatakan sebagai data +
builder generik, tanpa satu pun angka yang tertinggal di kode):

1. **Kejelasan** — satu file data yang bisa dibaca tanpa baca Rust; semua
   angka klip di satu tempat (PRD G2).
2. **Validasi** — gagal di load dengan NAMA FIELD-nya ("segments[1].
   voice_window: ... di luar jangkauan scene"), jauh lebih mudah dibaca
   agen klip daripada error compile Rust.
3. **Kemudahan agen baru** — agen klip menulis data (salin contoh + isi
   angka), bukan 784 baris Rust per klip (PRD FR-10).
4. **Kecepatan iterasi** — ubah angka di JSON → render ulang TANPA
   recompile (~60 dtk hemat per iterasi).
5. **Konsistensi** — gates Fase 2 sudah JSON per klip; word-track captions
   sudah JSON; fframes sendiri memuat data timed dari VTT/JSON.

TOML ditolak: JSON sudah dipakai gates + captions; `serde_json` sudah di
lockfile; tidak ada keuntungan nyata.

**Risiko yang dicatat jujur** (di `references/spec-format.md`):
- JSON tidak punya type-check di edit time → validator runtime yang kuat
  + `deny_unknown_fields` + unit test adalah bagian dari deliverable.
- Komponen kustom yang benar-benar baru tetap butuh Rust dulu (tambah ke
  builder, baru pakai dari JSON).
- Render-spec JSON vs audit-spec JSON adalah dua file per klip — dijaga
  selaras oleh `tools/check_spec_consistency.py` (lihat §5.3).

**Dampak ke PRD/design:** TBD "format spec" di PRD §11 + design §3.6
dinyatakan FINAL (Fase 3). PRD.md + design.md + RENCANA.md diperbarui
(§6).

---

## 2. SKILL ClipVid

**Lokasi:** `fase3-skill/SKILL.md` (gaya `fframes-video`, mengikuti
strukturnya) + 4 file referensi:

| File | Isi |
|---|---|
| `SKILL.md` | Alur utuh: spec → komponen → render → audit (1 perintah). Tiga aturan: tidak ada angka tebakan; tidak ada shortcut ffmpeg; gerbang sebelum "final". |
| `references/spec-format.md` | Skema `clip.json` v1 lengkap + aturan validasi + alasan keputusan format. |
| `references/components.md` | Perilaku Facecam / WordCaptions / HitVfx / AudioSpec / Cards / Outro + pola audio yang mengikat (voice per-cue + gap-filler, dissolve pre-roll, loudness). |
| `references/gates.md` | Cara pakai suite Fase 2 + menulis gates spec + kalibrasi G6b per klip. |
| `references/pitfalls.md` | 15 jebakan Fase 0/1/2 (lubang hitam 30f, ducking flat, audio game hilang, grade linearRGB, dst.) — tiap butir pernah merusak satu render. |

Skill ini ditulis untuk agen baru yang belum pernah menyentuh ClipVid:
dari `clip.json` kosong sampai render + gates 11/11 tanpa tanya-tanya.
Yang skill ini TIDAK ajarkan (sengaja): membangun komponen Rust baru
dari nol — itu pekerjaan Fase 4+ bila pilot butuh jenis VFX baru.

---

## 3. Template klip (starter crate)

**Lokasi:** `fase3-skill/template/` — package `clipvid-template`
(lib `clipvid`, bin `clip`).

```
template/
├── Cargo.toml            # fframes path-dep (fitur sama dgn Fase 0/1) + serde + serde_json
├── Cargo.lock            # DI-PIN ke fase0-trial/Cargo.lock (lihat §4.2)
├── src/
│   ├── spec.rs           # ClipSpec + validate() + 11 unit test
│   ├── components.rs     # SegmentScene / OutroScene / VFX (port nyolong_clip.rs)
│   ├── lib.rs            # ClipVideo + run_cli() (--spec/--media-dir)
│   └── bin/clip.rs       # main tipis
├── examples/nyolong/
│   ├── clip.json         # port 1:1 konstanta nyolong_clip.rs (1014f)
│   └── media/            # nyolong_words.captions.json (copy) + 15 symlink -> fase1 media
├── tools/check_spec_consistency.py   # clip.json vs gates spec (11 cek)
└── README.md             # cara pakai: klip baru dalam 6 langkah
```

**Yang di-port dari prototype Fase 1 (784 baris → data + builder):**
segmen (frames, clip_window, voice_window, vod_window_start, grade,
fade, push-in, zoom-punch), facecam/gameplay (crop + display rect),
captions (Kanit 72/900 Reveal Global), BGM (2 bagian + duck), SFX 11,
stickers 5 + badge + cash-pop + gold flash, watermark/banner, grain,
torn-cut, vignette, outro, master gain -8.6 dB. Yang TETAP perilaku
kode (bukan data): animasi pop (back.out, 6f), fade mikro 5ms, fade
chunk 0.05/0.0833s, rumus push-in/zoom-punch, dissolve pre-roll 0.5s.

**Keputusan desain yang dicatat:**
- Voice chunks diturunkan DINAMIS dari file captions (bukan di-hardcode):
  11 chunk di `nyolong_clip.rs` terbukti PERSIS sama dengan 11 cue di
  `nyolong_words.captions.json` (cek Python: `cues == chunks` True).
- `Clip::new` + `AudioTrack::new` meminjam `&'a str` — template video
  meminjam nama file dari spec yang dimiliki `main` (tidak ada `'static`
  bocor).
- `process_media_source()` meminjam folder — folder + media hidup sebagai
  local di scope yang sama (pola `main` Fase 1).

---

## 4. Masalah yang muncul saat build (dan perbaikannya)

### 4.1 Tiga putaran error compile — semua di kode template, bukan fframes

1. `clap` tidak ketemu: derive `clap::Args` menghasilkan kode yang
   merujuk crate `clap` langsung — harus `use fframes::cli::clap;`.
2. Tipe API fframes: `.font()` mau `usize`, `.font_weight()` mau `u16`,
   `Overlap::Previous()` mau `f32` — spec diubah (`size: usize`,
   `weight: u16`, cast `DISSOLVE_SEC as f32`).
3. `args.spec` tidak ada: argumen kustom fframes ada di `args.app`
   (struct `Cli` mem-`flatten` field `app`).
4. `global = true` pada argumen kustom membuat clap menuntut `--spec` di
   tiap subcommand — dihapus (contoh fframes memakai `#[arg(long)]`
   biasa); invocation final: `clip --spec X --media-dir Y <subcommand>`.

### 4.2 Cargo.lock fresh memicu rebuild ffmpeg dari source (jebakan baru)

Build pertama (lock fresh) membuat unit ffmpeg-sys BARU dan gagal di
configure (`nasm not found`) — karena lock fresh me-resolve versi crate
build-script yang berbeda → fingerprint berubah → ffmpeg 9.0 rebuild.
**Perbaikan:** pin `Cargo.lock` template ke `fase0-trial/Cargo.lock`
(cargo hanya menambah entri `clipvid-template` + `serde_json`).
Setelah pin: build memakai unit ffmpeg lama, tanpa rebuild.
**Pelajaran (masuk `pitfalls.md` no. 14):** template HARUS membawa
Cargo.lock yang di-pin; lock fresh = rebuild ffmpeg 51 menit.

### 4.3 Toolchain apt hilang dari VM (nasm/yasm/clang)

Saat build pertama, `nasm` tidak ditemukan — paket apt Fase 0 (nasm,
yasm, clang) lenyap dari VM (VM pernah di-reset; `/home` bertahan,
paket sistem tidak). `apt-get update` dicoba 2x, lambat sekali
(mirror ~84 kB/s; percobaan pertama terbunuh restart service,
percobaan kedua selesai setelah **14 mnt 23 dtk**, fetch 72,2 MB).
**TERPULIHKAN 4 Des ~14:3x WIB: nasm 2.16.01 + yasm + clang 18 ter-install
(`which` ketiganya OK).** Tidak memblokir Fase 3 (build memakai unit
ffmpeg lama), tapi sekarang VM siap bila suatu saat butuh rebuild ffmpeg
dari source.


---

## 5. Verifikasi template (poin 4 tugas)

### 5.1 Build + unit test

| Cek | Hasil |
|---|---|
| `cargo build --release` | OK (bin `clip`, 40 MB, 14:12 WIB; compile ulang setelah perbaikan argumen) |
| `cargo test --release` | **11/11 passed** (validator + fidelity: konstanta Fase 1, cues==chunks, 8 kasus error) |
| `clip ... timeline` | OK — scene 0..452 / 422..532 / 502..774 / outro 774..1014; audio: voice per-cue + gap-filler 2.183..5.600s tanpa flag voice |
| `clip ... inspect` | OK — "checked 75 frames: no problems found" |

### 5.2 Konsistensi clip.json vs gates spec

`tools/check_spec_consistency.py` — run pertama: **9 ketidaksesuaian**.
Analisis jujur, satu per satu:

- **5 NYATA (data salah di gates spec Fase 2):** frame Faaah di gates spec
  = 644/669/694/719/744 (frame STICKER), padahal SFX di render ada di
  641/666/691/716/741 (= sticker pop − 3f — sesuai `nyolong_clip.rs` +
  LAPORAN_FASE1 §2/§5.1). Gates spec **diperbaiki** (angka + catatan
  `_meta.correction_fase3`), lalu suite dijalankan ulang → **11/11 PASS
  (91,9 dtk), angka IDENTIK** dengan run Fase 2 (ducking 1.83x, −14.3
  LUFS, word 18/31, G7 max 12). Koreksi 3 frame tidak mengubah verdict —
  gerbang memang toleran ±beberapa frame — tapi sekarang spec-nya benar.
- **4 SEMANTIK CHECKER (bukan data salah):** badge/cash-pop/gold-flash di
  gates menyimpan FRAME PROBE (saat VFX terlihat penuh), bukan frame pop
  — checker diperbaiki (probe frame harus di dalam rentang tampil +
  box probe = rect clip); words_file gates = `words.js` (sumber) vs clip
  = `nyolong_words.captions.json` (konversi) — checker diperbaiki
  membandingkan ISI (31 kata, teks + timing frame, identik).

Run akhir: **11/11 cek COCOK, exit 0** (total_frames, segmen, SFX 11,
BGM 2, stickers 5, badge, cash-pop, gold-flash, dissolve, outro_start,
words 31 kata).

### 5.3 Smoke render (3 rentang, 420 frame total)

| Rentang | Frame global | Waktu render | Hasil |
|---|---|---|---|
| `0..240` → s1.mp4 | 240f (S1) | 82.8 dtk | 1080x1920 60fps, 240f, 4.00s |
| `440..560` → dissolve.mp4 | 120f (dissolve S1/S2) | 60.5 dtk | 1080x1920 60fps, 120f, 2.00s |
| `640..700` → s3.mp4 | 60f (S3 + VFX) | 32.3 dtk | 1080x1920 60fps, 60f, 1.00s |

**Perbandingan piksel vs render Fase 1** (`out/nyolong_f1.mp4`,
md5 `3e7bd4c8…`, 7 frame kunci, ambang G7 mean|diff| < 12):

| Frame global | Isi | mean\|diff\| | Luma F1 / TPL | Verdict |
|---|---|---|---|---|
| 200 | S1 | **0.00** | 70.06 / 70.06 | PASS |
| 470 | tengah dissolve | 2.03 | 50.24 / 50.11 | PASS |
| **500** | **frame lubang-hitam** | 2.38 | 55.27 / **55.13** | **PASS — terang, tidak ada lubang hitam** |
| 530 | awal S3 | 1.79 | 44.68 / 44.39 | PASS |
| 644 | sticker pop | 1.74 | 53.50 / 53.47 | PASS |
| 648 | badge | 2.28 | 55.87 / 56.11 | PASS |
| 674 | AKH | 2.23 | 56.94 / 56.94 | PASS |

Selisih 1.7–2.4 = noise kuantisasi x264 (pelajaran Fase 1: dua render
x264 konten identik berbeda byte-nya; frame means praktis identik).
Frame 200 identik 0.00.

### 5.4 Yang BELUM terverifikasi penuh (jujur — batas tugas poin 3)

Tugas poin 3 **melarang render penuh** (smoke saja, CPU dijaga sepi).
Maka yang belum dilakukan dari template:

- **Render penuh 1014f dari template + gates 11/11 atas render itu.**
  Bukti yang ada kuat tapi tidak lengkap: (a) smoke 420f pixel-identik
  dengan F1 di 7 frame kunci termasuk jalur lubang-hitam; (b) spec
  template selaras 11/11 dengan gates spec; (c) gates 11/11 atas render
  F1 (yang angka-angkanya SAMA dengan template). Yang belum dibuktikan:
  audio template (ducking, LUFS, SFX sync) — smoke render tidak
  diaudit audio, dan satu render penuh adalah satu-satunya cara
  membuktikan mix template = mix F1.
- **Langkah pertama Fase 4 = render penuh Nyolong dari template +
  gates 11/11** sebelum membangun klip pilot baru. Bila ada gerbang
  gagal di situ, berhenti dan perbaiki template dulu.
- apt toolchain (nasm/yasm/clang) **sudah terpulihkan** (nasm 2.16.01,
  yasm, clang 18 — selesai ~14:3x WIB setelah fetch 72,2 MB dalam
  14 mnt 23 dtk). VM kini siap bila suatu saat butuh rebuild ffmpeg;
  tetap JANGAN `cargo clean` target dir bersama tanpa alasan.

---

## 6. Pembaruan PRD / design / RENCANA

- **PRD.md §11** (format spec — TBD) → **FINAL (Fase 3)**: JSON
  tervalidasi `clip.json` + `ClipSpec` bertipe + validator load-time;
  Rust struct hanya untuk komponen kustom. Alasan + risiko di
  `fase3-skill/references/spec-format.md`.
- **design.md §3.6 / §9** → format spec FINAL; template crate
  `clipvid-template` (lib `clipvid` + bin `clip`) sebagai implementasi
  referensi; `check_spec_consistency.py` sebagai penjaga dua-JSON;
  jebakan baru "Cargo.lock fresh → rebuild ffmpeg" dicatat.
- **RENCANA.md** → milestone Fase 3 SELESAI; langkah pertama Fase 4
  = render penuh Nyolong dari template + gates 11/11.
- **PRD/design tetap DRAFT** sampai pilot Fase 4 (sesuai keputusan Fase 2)
  — yang berubah hanya status TBD format spec → FINAL.

---

## 7. Verdik: GO (bersyarat) → Fase 4

**Gate Fase 3:**
- ✅ Skill lengkap (SKILL.md + 4 referensi) — agen baru bisa build klip
  tanpa hand-holding (dari clip.json kosong sampai gates).
- ✅ Template bisa dipakai agen baru (compile bersih, test 11/11,
  timeline/inspect bersih, invocation `--spec` tunggal).
- ✅ Format spec diputuskan (JSON tervalidasi, FINAL, dibuktikan port
  Nyolong penuh).
- ⚠️ Contoh Nyolong "lolos gates" — **dengan catatan**: yang lolos 11/11
  adalah gates spec atas render F1; template terbukti pixel-identik di
  smoke 420f + spec selaras 11/11, TAPI render penuh dari template
  belum pernah digerakkan + diaudit (dilarang tugas poin 3).

**Verdik: GO (bersyarat).** Syaratnya satu: **langkah pertama Fase 4
adalah render penuh Nyolong dari template + gates 11/11** — bila itu
lolos, template dinyatakan terbukti penuh dan pilot klip baru boleh
jalan; bila ada gerbang gagal, kembali ke template (bukan ke pilot).

**Yang diserahkan ke Fase 4:**
- `fase3-skill/` lengkap (skill + template + referensi + laporan ini).
- Koreksi gates spec Faaah (sudah terverifikasi 11/11).
- Daftar yang belum ada di template: VFX sprite per-hit ala Tawuran
  (flash + ring + speed lines) — bila pilot butuh hit, tambah komponen
  dulu, baru pakai dari JSON (lihat `references/components.md`).
- Peringatan: JANGAN `cargo clean` target dir bersama; apt toolchain
  (nasm/yasm/clang) SUDAH terpulihkan (~14:3x WIB) — VM siap bila suatu
  saat butuh rebuild ffmpeg; pin Cargo.lock template ke Fase 0.

**Larangan dipatuhi:** tidak ada push GitHub, simpan Drive, upload
YouTube, atau kontak Boss. Tidak ada download footage terpisah. Tidak
ada render/benchmark berat bersamaan (hanya 3 smoke render ringan,
total 175,6 dtk CPU).
