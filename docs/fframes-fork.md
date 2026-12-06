# Fork fframes — DavidTimoteus/fframes

Alasan fork (audit ClipVid v2 §3.2 langkah 1): build ClipVid tidak boleh bergantung
pada path absolut `/home/hatch/workspace/fframes-analysis/fframes` dan patch
registry manual. Fork mem-pin fframes lewat git rev + `[patch.crates-io]`.

- Upstream: https://github.com/dmtrkovalenko/fframes
- Rev dasar: `779928ac7f6deee550cf30a6865b689a0186ad08` (v1.4.2) — rev yang
  dipakai binary produksi `clip` (md5 `f25e4f9d…`).
- Fork: https://github.com/DavidTimoteus/fframes

## Patch di fork (di atas rev dasar, masing-masing commit terpisah)

### 1. Fix A — ceiling limiter -1,0 → -4,5 dBFS (WAJIB, 6 Des 2026)

- Sumber: Moni (Freestyle v3), diff resmi diterima 6 Des 18:40 WIB.
- File patch (lokal, terverifikasi): `patches/fframes-limiter-ceiling.patch`,
  sha256 `1d65c2ae5b5aa16d6e95a200467ee7a055ca18c647015e3f0cc50727fabaa919`.
- Isi: `fframes/src/audio_mix.rs`, `LimiterOptions::default()`,
  `ceiling_db: -1.` → `-4.5`, beserta komentar penjelasan lengkap.
- Alasan (dari komentar patch + audit Freestyle v3): TP pasca-encode AAC v2
  +1,18 dBTP (batas -1,0) — AAC menambah ~+2,0 dB di atas TP pra-encode.
  Uji -3,5: pra-encode TP -3,0 tapi pasca-encode AAC masih -0,71 dBTP
  (AAC +2,29 dB; puncak pindah ke gunshot #6) — masih di atas batas.
  -4,5 memberi pra-encode ~-4,0 dan pasca-encode ~-1,7 (margin ~0,7 dB).
  Voice (maks ~-9,7 dB) tidak tersentuh limiter; hanya puncak gunshot dijepit.
- Verifikasi: `git apply --check` patch terhadap checkout lokal rev 779928ac
  LOLOS (6 Des 18:41 WIB). Base commit Moni 779928a = rev fork yang sama.
- Dampak terukur: Freestyle v3 TP +1,18 → -2,34 dBTP; gates 11/11 PASS;
  hitungan stabilitas ClipVid 1/5 (klip #1).
- Commit SHA di fork: `8a151fc9bcc9f26a61c642f394f5f8d7b5734148`
  (branch `main`, parent `4dbf1e8a88f7`, pesan
  `audio: lower limiter ceiling default -1.0 -> -4.5 dBFS (AAC true-peak headroom)`,
  6 Des 2026 18:42 WIB, agen P1). Verifikasi: Contents API `fframes/src/audio_mix.rs`
  blob `a1784032ae0e73f64b4da591e8236c276bc5873e` — byte-identik dengan file
  hasil `git apply` patch resmi, memuat `ceiling_db: -4.5` + komentar lengkap,
  `ceiling_db: -1.` sudah tidak ada. Rev pin untuk build:
  `8a151fc9bcc9f26a61c642f394f5f8d7b5734148` (memuat rev dasar 779928ac +
  Fix A). `Cargo.toml` fork tetap `image = "0.25.0"` (tweak png+jpeg TIDAK
  ikut — terverifikasi 6 Des 18:42 WIB).

## Keputusan: tweak image crate (png+jpeg saja) TIDAK ikut ke fork

- Tweak lokal yang dimaksud: `fframes/Cargo.toml` —
  `image = "0.25.0"` (upstream, fitur default penuh) →
  `image = { version = "0.25.0", default-features = false,
  features = ["png", "jpeg"] }`.
- Fakta yang diverifikasi dari kode (6 Des 18:41 WIB, koordinator):
  1. Upstream HEAD rev 779928ac memakai `image = "0.25.0"` — restriksi
     png+jpeg BUKAN upstream; di checkout lokal Sye pun statusnya
     perubahan BELUM di-commit (`git status`: `M fframes/Cargo.toml`).
  2. `fframes-media/src/images.rs:89,210` — `image::load_from_memory(bytes)`
     di `new_from_bytes()` + `decode_image()` mendekode gambar apa pun yang
     dirujuk markup SVG (format ditebak dari byte). Dengan fitur png+jpeg
     saja, gambar webp/gif/bmp/avif GAGAL decode.
  3. Pemakaian ClipVid hari ini memang hanya PNG (watermark/grain/stiker
     PNG; frame hasil ekstrak PNG) — tapi fframes adalah library generik dan
     ClipVid bisa memakai aset format lain di masa depan; kegagalan saat itu
     berupa error decode yang membingungkan.
  4. Keuntungan tweak (build lebih kecil) marginal; risikonya nyata.
     Bila pengurangan ukuran build diinginkan, itu perubahan deliberate
     tersendiri dengan tes — bukan diselundupkan bersama Fix A.
- KEPUTUSAN (default sesuai perintah): tweak TIDAK diikutkan ke fork.
  Fork = upstream murni + Fix A saja. Verifikasi: `Cargo.toml` fork harus
  tetap `image = "0.25.0"` (bukan baris yang direstriksi).
- Catatan: binary produksi saat ini dibangun dari checkout lokal yang
  MEMUAT tweak (dirty) — mengembalikan fitur penuh di fork TIDAK mengubah
  perilaku PNG/JPEG (superset), hanya menambah codec yang ter-compile.

## Kebijakan pemeliharaan fork

- Rebase/cek upstream per kuartal (audit §13); jangan biarkan fork tertinggal.
- Setiap patch lokal WAJIB commit terpisah dengan pesan yang menjelaskan
  alasan (bukan "tweak"), + dicatat di file ini.
- Jangan pernah commit file `ANALISIS.md` (untracked di checkout lokal) atau
  perubahan dirty lain ke fork — fork hanya berisi upstream + patch tercatat.
