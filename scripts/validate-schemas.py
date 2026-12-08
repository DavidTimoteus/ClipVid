#!/usr/bin/env python3
"""Validasi spec nyata + kasus negatif terhadap schemas/*.schema.json.

Pakai:  python3 scripts/validate-schemas.py
Butuh:  pip package `jsonschema` (sudah ada di VM, 4.10.3).
        Jalankan SETELAH `bash scripts/gen-schemas.sh` (schema harus segar).

Yang divalidasi (per file: PASS/FAIL + alasan):
  clip-spec:
    - fase5e/work/nyolong_5e_clip.json, fase5e/work/nenek_v2_5e_clip.json
    - crates/clipvid-spec/examples/nyolong/clip.json
    - fase4-pilot/pilot/clip.json
  captions-file:
    - crates/clipvid-spec/examples/nyolong/media/nyolong_words.captions.json
  gates-spec (CATATAN: fase5e/nyolong_5e.json + nenek_v2_5e.json adalah
  GATES spec, bukan clip spec — isinya ambang/probe/template audit):
    - fase5e/nyolong_5e.json, fase5e/nenek_v2_5e.json
    - fase2-gates/specs/nyolong_template_5e.json, fase2-gates/specs/nenek.json,
      fase2-gates/specs/nenek_v2.json
  gates-report:
    - fase5e/work/gates_nyolong_5e/gates_report.json
    - fase5e/work/gates_nenek_5e/gates_report.json

Kasus negatif (semuanya HARUS ditolak schema):
  N1 clip tanpa field wajib `clip`
  N2 clip dengan `fps` bertipe string (bukan integer)
  N3 gates-report tanpa field wajib `verdict`

Exit code 0 bila semua positif PASS + semua negatif ditolak; 1 bila ada
yang menyimpang. TIDAK menyentuh folder fase* (hanya baca).
"""

import copy
import json
import sys
from pathlib import Path

import jsonschema

ROOT = Path(__file__).resolve().parent.parent
SCHEMAS = ROOT / "schemas"

CASES = {
    "clip-spec.schema.json": [
        "fase5e/work/nyolong_5e_clip.json",
        "fase5e/work/nenek_v2_5e_clip.json",
        "crates/clipvid-spec/examples/nyolong/clip.json",
        "fase4-pilot/pilot/clip.json",
    ],
    "captions-file.schema.json": [
        "crates/clipvid-spec/examples/nyolong/media/nyolong_words.captions.json",
    ],
    "gates-spec.schema.json": [
        "fase5e/nyolong_5e.json",
        "fase5e/nenek_v2_5e.json",
        "fase2-gates/specs/nyolong_template_5e.json",
        "fase2-gates/specs/nenek.json",
        "fase2-gates/specs/nenek_v2.json",
    ],
    "gates-report.schema.json": [
        "fase5e/work/gates_nyolong_5e/gates_report.json",
        "fase5e/work/gates_nenek_5e/gates_report.json",
    ],
}


def load_schema(name):
    with open(SCHEMAS / name, encoding="utf-8") as f:
        return json.load(f)


def check(schema_name, path, expect_valid=True):
    schema = load_schema(schema_name)
    with open(ROOT / path, encoding="utf-8") as f:
        doc = json.load(f)
    validator = jsonschema.Draft202012Validator(schema)
    errors = sorted(validator.iter_errors(doc), key=lambda e: list(e.path))
    ok = not errors
    want = "PASS" if expect_valid else "DITOLAK"
    got = "PASS" if ok else "DITOLAK"
    status = "OK " if got == want else "GAGAL"
    detail = "" if ok else f" — {errors[0].message} (di {list(errors[0].path)})"
    print(f"[{status}] {schema_name} vs {path}: harap {want}, dapat {got}{detail}")
    return got == want


def main():
    all_ok = True
    for schema_name, paths in CASES.items():
        for rel in paths:
            if not (ROOT / rel).exists():
                print(f"[LEWAT] {rel} tidak ada — dilewati (bukan gagal)")
                continue
            all_ok &= check(schema_name, rel, expect_valid=True)

    # --- kasus negatif (mutasi dari file nyata yang ada di repo) ---
    clip_candidates = [
        "fase5e/work/nyolong_5e_clip.json",
        "crates/clipvid-spec/examples/nyolong/clip.json",
    ]
    base_clip_path = next((ROOT / p for p in clip_candidates if (ROOT / p).exists()), None)
    if base_clip_path is None:
        print("[GAGAL] tidak ada file clip.json acuan untuk kasus negatif")
        return 1
    base_clip = json.loads(base_clip_path.read_text(encoding="utf-8"))
    n1 = copy.deepcopy(base_clip)
    del n1["clip"]
    n2 = copy.deepcopy(base_clip)
    n2["fps"] = "60"

    report_candidates = [
        "fase5e/work/gates_nyolong_5e/gates_report.json",
        "work/parity/gates_nyolong_ws_v2/gates_report.json",
    ]
    base_report_path = next((ROOT / p for p in report_candidates if (ROOT / p).exists()), None)
    if base_report_path is None:
        print("[GAGAL] tidak ada file gates_report.json acuan untuk kasus negatif")
        return 1
    base_report = json.loads(base_report_path.read_text(encoding="utf-8"))
    n3 = copy.deepcopy(base_report)
    del n3["verdict"]

    for name, schema_name, doc in [
        ("N1 clip tanpa field wajib 'clip'", "clip-spec.schema.json", n1),
        ("N2 clip fps='60' (string)", "clip-spec.schema.json", n2),
        ("N3 gates-report tanpa 'verdict'", "gates-report.schema.json", n3),
    ]:
        schema = load_schema(schema_name)
        validator = jsonschema.Draft202012Validator(schema)
        errors = list(validator.iter_errors(doc))
        ok = bool(errors)
        print(
            f"[{'OK ' if ok else 'GAGAL'}] negatif {name}: "
            f"harap DITOLAK, dapat {'DITOLAK' if ok else 'PASS (lolos!)'}"
            + (f" — {errors[0].message}" if ok else "")
        )
        all_ok &= ok

    print("HASIL:", "SEMUA OK" if all_ok else "ADA YANG GAGAL")
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
