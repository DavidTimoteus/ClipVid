# Format spec klip ClipVid v1 — keputusan Fase 3 (FINAL)

**Status: FINAL (Fase 3, 4 Des 2026)** — diputuskan dari port Nyolong ke-2
(JSON + builder generik). PRD FR-01 / design §3.6: TBD ini TERJAWAB.

## Keputusan: JSON tervalidasi (`clip.json`), bukan Rust struct murni

Satu klip = satu file `clip.json` (data) yang di-parse ke `ClipSpec` bertipe
(Rust struct, serde) + divalidasi di load. Rust struct murni HANYA untuk
komponen kustom yang tidak bisa dinyatakan sebagai data.

### Alasan (ditulis sebelum port, dikonfirmasi sesudah port)

| Kriteria | JSON tervalidasi | Rust struct murni |
|---|---|---|
| **Kejelasan** | Satu file data yang bisa dibaca Sye/Moni/Boss tanpa baca Rust; semua angka klip di satu tempat (PRD G2) | Angka tersebar di kode 784 baris, bercampur logika |
| **Validasi** | serde + validator kustom → gagal di load dengan NAMA FIELD-nya (PRD FR-01: "ditolak sebelum render") | Gagal di compile time — error Rust jauh lebih sulit dibaca agen klip daripada `segments[1].voice_window: ... di luar jangkauan scene` |
| **Kemudahan agen baru** | Agen klip menulis data (salin contoh + isi angka) — PRD FR-10 | Tiap klip = tulis/ubah kode Rust (butuh paham borrow, lifetime, svgr!) |
| **Kecepatan iterasi** | Ubah angka di JSON → render ulang TANPA recompile (~60 dtk hemat per iterasi) | Tiap ubah angka = recompile |
| **Konsistensi** | Gates Fase 2 sudah JSON per klip; word-track captions sudah JSON; fframes sendiri memuat data timed dari VTT/JSON | Format ketiga yang berbeda |
| **Bukti empiris** | Seluruh isi `nyolong_clip.rs` (784 baris) berhasil dinyatakan sebagai data + builder generik — kecuali perilaku animasi tetap (back.out, pop 6f) yang memang BUKAN data klip | Satu klip terbukti, tapi klip kedua akan mengulang 784 baris yang sama |

### Kenapa bukan TOML

JSON sudah dipakai gates + captions; `serde_json` sudah di lockfile
(1.0.154); tooling checker Python (`json`) lebih mudah; TOML tidak memberi
keuntungan nyata (komentar diganti field `_comment` / `note`).

### Risiko yang dicatat jujur

1. **JSON tidak punya type-check di edit time** — mitigasi: validator
   runtime yang kuat + `deny_unknown_fields` (typo ditolak di load, bukan
   diabaikan diam-diam) + unit test di `spec.rs`.
2. **Klip dengan komponen kustom yang benar-benar baru tetap butuh Rust**
   — format JSON tidak menghilangkannya. Solusi: tambah jenis komponen ke
   `components.rs` + field spec + unit test DULU, baru pakai dari JSON
   (contoh yang belum ada: VFX sprite per-hit Tawuran — flash + ring +
   speed lines).
3. **Duplikasi data render vs audit** — `clip.json` (data render) dan
   gates spec JSON (data audit: template audio, probe, ambang) adalah dua
   file dengan isi yang tumpang tindih sebagian. Penjaganya:
   `tools/check_spec_consistency.py` (cek field bersama: segmen, SFX,
   BGM, VFX, dissolve, outro_start, words file). Jalankan sebelum gates.

## Skema `clip.json` (v1)

Semua field wajib kecuali yang ditandai opsional. Field tidak dikenal
DITOLAK (`deny_unknown_fields`). Angka waktu dalam detik (global klip)
kecuali dinyatakan frame.

```jsonc
{
  "_comment": "catatan manusia (diabaikan builder)",
  "clip": "nyolong",                 // slug — nama output default
  "title": "Alhamdulillah Berhasil Nyolong",  // metadata YT (tidak di-render)
  "fps": 60,
  "width": 1080, "height": 1920,     // standar Motion Klip (lainnya = warning)
  "total_frames": 1014,              // = sum(segmen) + outro.frames
  "vod": "vod-gameplay-02.mp4",      // 1 file video+audio (metode Moni)

  "facecam": {
    "crop": [1560, 820, 360, 180],   // dokumentasi: kotak webcam piksel VOD
    "display": [-4680, -2460, 5760, 3240],  // OTORITATIF: gambar di kanvas
    "clip_rect": [0, 0, 1080, 540]   // clip-path kanvas facecam
  },
  "gameplay": {
    "crop": [350, 0, 845, 1080],
    "display": [-447, 540, 2454, 1380],
    "clip_rect": [0, 540, 1080, 1380]
  },

  "segments": [
    {
      "name": "S1",
      "frames": 452,                 // nominal (tanpa pre-roll dissolve)
      "clip_window": [949.92, 957.45],   // detik VOD yang dimainkan Clip
      "voice_window": [0.0, 7.5333],     // detik global klip yang dicakup voice
      "vod_window_start": 949.92,        // detik VOD pada voice_window[0]
      "grade": {"sat": 1.05, "con": 1.03, "bri": 1.0},
      "fade_in": false, "fade_out": true,
      "push_in": {"from": 1.0, "to": 1.05, "origin": [540, 1230]},  // opsional
      "zoom_punch": null,            // opsional (lihat S3)
      "note": "catatan manusia (opsional)"
    }
    // S2: clip_window [1004.26, 1006.10] = vod 1004.76 + 0.5s pre-roll
    //     (fade_in) — pre-roll HARUS 0.5s bila fade_in, 0 bila tidak.
    // S3: zoom_punch {"scale": 1.12, "snap_at": 1.1, "snap_frames": 6,
    //     "hold_until": 4.2833, "release_frames": 15, "origin": [345, 225]}
  ],

  "captions": {
    "file": "nyolong_words.captions.json",  // word-track dari VTT asli
    "font": "Kanit", "font_file": "Kanit-Black.ttf",
    "size": 72, "weight": 900, "line_height": 1.15,
    "mode": "Reveal", "clock": "Global",
    "rect": [40, 745, 1000, 90],
    "active": "#ffd166", "spoken": "#ffffff",
    "outline": ["#000000", 3.0],
    // Gaya v5 (opsional — default = gaya lama: tegak, 1 ukuran, fill datar):
    // "hero_words": ["Bugatinya", "bug."],  // cocok teks persis di word-track
    // "hero_size": 80,                       // kata hero 80px (biasa 72px)
    // "italic_skew_deg": 12.0,              // italic sintetis (skewX, derajat)
    // "word_gap": 30                         // jarak antar-kata (px)
  },

  "bgm": [
    {"file": "scheming_8s.wav", "start": 0.0, "end": 8.0,
     "fade_in": 0.1, "fade_out": 0.5,
     "duck": {"type": "depth", "db": -6.0}},
    {"file": "covert_480_774.wav", "start": 8.0, "end": 12.9,
     "fade_in": 0.5, "fade_out": 0.0,
     "duck": {"type": "under_voice"}}
    // duck: {"type":"none"} | {"type":"under_voice"} | {"type":"depth","db":N}
  ],

  "sfx": [
    {"file": "sfx_kaching.wav", "frame": 450, "gain_db": 0.0}
    // frame = frame impact TERUKUR (onset 1-2f SEBELUM kontak visual)
  ],

  "vfx": {
    "sticker_style": {               // gaya bersama semua sticker
      "w": 279, "h": 92, "font_size": 52, "text_color": "#E60026",
      "bg_color": "#FFFDF5", "border_color": "#FFFFFF", "border_width": 5,
      "shadow_offset": [4, 6], "shadow_opacity": 0.35,
      "text_offset": [29, 58], "skew_deg": -12,
      "pop_frames": 6, "pop_from_scale": 1.8, "back_out_s": 2.5,
      "corner_radius": 12
    },
    "stickers": [
      {"text": "DOSA +++", "x": 70, "y": 1060, "rot_deg": -8,
       "pop_frame": 644, "until_frame": 774}
    ],
    "badge": {"text": "AURA +9999", "x": 770, "y": 1030, "w": 301, "h": 70,
      "font_size": 44, "text_color": "#00E676", "bg_color": "#001408",
      "bg_opacity": 0.82, "border_color": "#00E676", "border_width": 3,
      "rot_deg": -2, "text_offset": [21, 45], "skew_deg": -12,
      "pop_frame": 452, "out_frame": 644, "until_frame": 650,
      "corner_radius": 12},
    "cash_pop": {"text": "+$1,449", "center": [540, 892],
      "text_pos": [540, 906], "font_size": 64, "fill": "#FFE500",
      "stroke": "#000000", "stroke_width": 3, "skew_deg": -12,
      "pop_frame": 452, "out_start_frame": 522, "out_end_frame": 532},
    "gold_flash": {"frame": 568, "rise_frames": 2, "fall_frames": 10,
      "peak": 0.5}
    // badge / cash_pop / gold_flash boleh null (tidak ada di klip)
  },

  "watermark": {"file": "watermark_kacaunk.png", "frames": [48, 774]},
  "banner": {"file": "watermark_resmi.png", "frames": [48, 774],
    "y": 540, "height": 188},
  "grain": {"file": "grain.png", "opacity": 0.05},
  "torn_cut": {"points": "0,529 90,525 ... 1080,540 0,540",
    "until_frame": 774},
  "vignette": {"cx": 0.5, "cy": 0.46, "r": 0.75,
    "transparent_until": 0.55, "max_opacity": 0.3},
  "outro": {"file": "outro_1080p60.mp4", "frames": 240,
    "range": [0.0, 4.0]},
  "master_gain_db": -8.6
}
```

## Aturan validasi (yang dicek `spec.validate()`)

**Error (gagal load):** fps 1..=120; `total_frames` = sum(segmen) +
outro.frames; semua file media ada; segmen pertama tidak `fade_in`;
segmen terakhir tidak `fade_out`; pre-roll = 0.5s bila `fade_in`, 0 bila
tidak; `vod_window_start` di dalam `clip_window`; `voice_window` di dalam
jangkauan scene + tidak tumpang tindih antar-segmen; SFX/VFX frame di dalam
klip; rect caption/VFX di dalam kanvas; grade 0.2..=3.0; master gain
-40..=6; cue captions valid (terurut, tidak tumpang tindih, kata di dalam
cue); torn-cut minimal 4 titik.

**Warning (cetak, lanjut):** kanvas bukan 1080x1920; gap antar
`voice_window` segmen (voice hilang di situ?).

**Yang TIDAK dicek validator** (tanggung jawab agen + gerbang): apakah
frame impact SFX benar-benar di kontak visual (G1/G8 yang membuktikan);
apakah `master_gain_db` menghasilkan -14 LUFS (G3); apakah ambang G6b
tepat untuk klip ini (kalibrasi manual — lihat `gates.md`).
