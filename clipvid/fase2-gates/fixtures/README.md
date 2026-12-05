# Fixtures gerbang Fase 2

## `nyolong_blackhole_f472_502.mp4` (fixture negatif G6b)

- **Asal:** salinan render final Fase 1 (`nyolong_f1.mp4`,
  md5 `3e7bd4c878bb3b05fd211717dae9be68`) yang frame **472–502**-nya
  dihitamkan penuh (drawbox hitam, audio disalin tanpa perubahan).
- **md5:** `050a51f7dc1bef79de0dac43a8a756bc`
- **Yang direproduksi:** signature cacat render #3 (LAPORAN_FASE1 §6.3) —
  lubang hitam 30 frame di batas S2/S3 karena fade-out memakai durasi
  nominal padahal `Overlap::Previous(0.5)` memperpanjang scene 30f.
  f500 render #3 hitam total; G7 clip 500 saat itu 18,89 (r=0,656).
- **Yang TIDAK sama dengan aslinya:** cacat asli adalah GRADIEN fade
  (S2 memudar 472 → 0 di 502), fixture ini HITAM PENUH di 472–502.
  Keduanya sama-sama "frame di jendela dissolve menjadi (hampir)
  hitam" — persis yang dideteksi G6b. **Fixture ini BUKAN render #3
  asli** (file itu sudah tidak ada di disk); jangan klaim begitu.
- **Cara buat ulang:** `python3 make_blackhole_fixture.py`
- **Cara pakai:**
  ```bash
  python3 run_gates.py --spec specs/nyolong_blackhole_fixture.json --gates G6b
  # HARUS FAIL — bila PASS, gerbang regresinya rusak.
  ```
