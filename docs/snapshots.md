# Snapshot insta (§5.3 roadmap)

`insta` mengunci bentuk laporan + pesan error supaya perubahan perilaku
tertangkap test, bukan lolos diam-diam. Snapshot HANYA mengunci output —
tidak ada ambang gate / logika render yang diubah oleh test ini.

## Yang di-snapshot

| Crate | Test | Fixture / sumber |
|---|---|---|
| `clipvid-gates` | `tests/gates_report_snapshots.rs` | `work/parity/gates_nyolong_ws_v2/gates_report.json`, `work/parity/gates_nenek_ws_v2/gates_report.json` (11/11 PASS) |
| `clipvid-spec` | `tests/validator_snapshots.rs` | Spec contoh Nyolong (`crates/clipvid-spec/examples/nyolong/clip.json`) + mutasi |
| `clipvid-cli` | `tests/run_report_snapshots.rs` | `work/runs/gates-1796577322/report.json` (run `clip gates`) |
| `clipvid-cli` | `tests/review_summary_snapshot.rs` | `tests/fixtures/review-gates-nyolong.json` (salinan `fase5e/work/gates_nyolong_5e/gates_report.json`, laporan gates Python Nyolong 5e, 11/11 PASS, tanpa band margin) |

File snapshot (standar insta, jangan edit manual):

- `crates/clipvid-gates/tests/snapshots/*.snap`
- `crates/clipvid-spec/tests/snapshots/*.snap`
- `crates/clipvid-cli/tests/snapshots/*.snap`

## Normalisasi (field volatil di-strip)

- **Gates report:** `elapsed_s` (top + per gerbang); `render` / `spec`
  absolut → basename. `render_md5` dipertahankan (deterministik).
  `margin` / `margin_band` dipertahankan — snapshot ini yang mengunci
  nilai margin; ambang gate TIDAK boleh dilonggarkan.
- **Validator errors:** pesan error serde dari `from_str` (tanpa path
  absolut); `validate()` mengembalikan `errors: Vec<String>`.
- **Run report:** `run_id`, `started_utc`, `wall_seconds`,
  `peak_rss_mb` dihapus; `binary_md5` → `<binary-md5>` (berubah tiap
  rebuild); `output.path` / `output.ffprobe.format.filename` absolut →
  basename. Struktur + field deterministik dipertahankan.

## Menjalankan

```bash
export PATH="$HOME/.cargo/bin:$PATH"
bash scripts/ensure-libx264.sh   # sebelum build apapun (symlink libx264)
cargo test -p clipvid-gates -p clipvid-spec -p clipvid-cli
cargo test --release              # full workspace (bila sempat)
```

## Update snapshot (bila perubahan memang disengaja)

1. Jalankan test — insta gagal dan menulis `*.snap.new` di samping
   snapshot lama.
2. Tinjau diff-nya:
   ```bash
   cargo insta review   # butuh cargo-insta; atau: diff file .snap vs .snap.new
   ```
   atau terima semua sekaligus (hanya bila SUDAH meninjau diff):
   ```bash
   INSTA_UPDATE=always cargo test -p clipvid-gates -p clipvid-spec -p clipvid-cli
   ```
3. `git diff` pada file `.snap` — commit diff snapshot BERSAMA perubahan
   kode yang menyebabkannya, supaya reviewer melihat keduanya.
4. JANGAN terima snapshot baru bila diff-nya tidak bisa dijelaskan
   (mis. angka gates / margin berubah tanpa alasan) — itu sinyal regresi.

Tanpa `cargo-insta`, `INSTA_UPDATE=always` adalah cara update yang
didukung (insta 1.x bawaan).

## TODO (belum ada perilaku untuk di-snapshot)

- **Penolakan versi schema tak dikenal:** `ClipSpec` kini punya field
  `schema: Option<u32>` (schemars §6, 7 Des 2026), tapi loader TIDAK
  menolak versi tak dikenal — hanya mencatatnya (test
  `unknown_schema_version_recorded_not_rejected` di `clipvid-spec`
  mengunci perilaku itu). Snapshot pesan "unsupported schema version N"
  baru bisa dibuat setelah penolakan + `clip migrate` mendarat (§9.7
  roadmap).
