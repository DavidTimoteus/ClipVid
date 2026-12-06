# Golden frames — regresi render workspace

Frame checkpoint referensi untuk job regresi CI tahap 4 (audit §9).
**Belum di-wire ke CI tahap 1-2** — data ini disiapkan untuk job `regression`
nanti (render Nyolong + Nenek dari workspace, bandingkan dengan frame di sini).

## Asal frame

- Sumber: `work/parity/frames_nyolong_ws/` (12 PNG) dan
  `work/parity/frames_nenek_ws/` (16 PNG) — frame checkpoint hasil render
  workspace 6 Des 2026 (`work/parity/FRAME_PARITY.md`).
- Render workspace itu **LOLOS parity** vs binary produksi fase5e:
  Nyolong 1014/1014 frame pixel-identik, Nenek 1458/1458 pixel-identik,
  gates 11/11 PASS di kedua sisi.
- Checkpoint sumber diambil tiap 100 frame: Nyolong 0, 100, …, 1000, 1013;
  Nenek 0, 100, …, 1400, 1457. Urutan file `f_0001.png…` = urutan frame itu.
- Salinan di sini md5-identik dengan sumbernya (dicek saat penyalinan).

## Isi

| Klip | Frame (dari total) | File golden | Sumber |
|---|---|---|---|
| Nyolong (1014f) | 0 | `nyolong/frame_0000.png` | `frames_nyolong_ws/f_0001.png` |
| Nyolong | 300 | `nyolong/frame_0300.png` | `frames_nyolong_ws/f_0004.png` |
| Nyolong | 500 | `nyolong/frame_0500.png` | `frames_nyolong_ws/f_0006.png` |
| Nyolong | 800 | `nyolong/frame_0800.png` | `frames_nyolong_ws/f_0009.png` |
| Nyolong | 1000 | `nyolong/frame_1000.png` | `frames_nyolong_ws/f_0011.png` |
| Nenek v2 (1458f) | 0 | `nenek/frame_0000.png` | `frames_nenek_ws/f_0001.png` |
| Nenek v2 | 400 | `nenek/frame_0400.png` | `frames_nenek_ws/f_0005.png` |
| Nenek v2 | 700 | `nenek/frame_0700.png` | `frames_nenek_ws/f_0008.png` |
| Nenek v2 | 1100 | `nenek/frame_1100.png` | `frames_nenek_ws/f_0012.png` |
| Nenek v2 | 1400 | `nenek/frame_1400.png` | `frames_nenek_ws/f_0015.png` |

Target awalnya frame 0, 250, 500, 750, 1000 (Nyolong) dan 0, 350, 700, 1050,
1400 (Nenek), tapi checkpoint sumber hanya ada tiap 100 frame — jadi dipakai
yang **terdekat**: 250 → 300, 750 → 800, 350 → 400, 1050 → 1100 (seri:
jaraknya sama ke atas/bawah, dibulatkan ke atas — sekaligus paling dekat
dengan titik kuartil sebenarnya dari total frame).

Semua PNG 1080×1920, 8-bit RGB — ukuran frame final.

## Cara membandingkan (untuk job regresi tahap 4)

1. Render klip dari workspace (`clip render` + spec yang sama).
2. Ekstrak frame yang sama dari render baru (ffmpeg `select`, PNG lossless).
3. Hitung **mean |diff|** per frame vs file golden di sini (bandingkan piksel,
   mis. via PIL/numpy atau `ffmpeg`).
4. **Lolos bila mean diff < 2,0** di semua 10 frame (ambang audit §9/§14).
   Idealnya 0,0 (pixel-identik) seperti hasil parity 6 Des 2026.

Catatan: ambang 2,0 adalah batas regresi, bukan target — hasil parity
sekarang 0,0 di semua frame checkpoint (md5 PNG sama). Bila suatu frame
melewati 2,0, itu regresi render dan wajib diselidiki sebelum merge.

## Yang TIDAK ada di sini

- Fixture negatif blackhole (`tests/fixtures/`) — itu bagian job regresi
  tahap 4 juga, tapi belum dibuat (tugas terpisah).
- Frame checkpoint lengkap (12 + 16) — tetap di `work/parity/` (tidak masuk
  git: `work/` di-ignore). Hanya 5 per klip yang jadi golden di repo.
