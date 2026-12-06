//! Fase 5b — tipe laporan gerbang + pembulatan gaya Python.
//!
//! Struktur JSON laporan Rust MIRROR `gates_report.json` Python:
//! tiap gerbang = {id, name, status, summary, evidence, checks, notes}
//! (+ `elapsed_s` diisi runner); tiap check = {name, ok, + angka}.
//! Field `ok` boleh null (cek informatif) — karena itu `Option<bool>`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Satu cek di dalam gerbang: nama + ok + angka-angka (apa saja).
/// Dibangun sebagai `serde_json::Value` supaya urutan field + nama field
/// sama persis dengan dict Python (name, ok, lalu angka).
pub fn check(name: &str, ok: Option<bool>, extra: Vec<(&str, Value)>) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("name".to_string(), json!(name));
    m.insert(
        "ok".to_string(),
        match ok {
            Some(b) => json!(b),
            None => Value::Null,
        },
    );
    for (k, v) in extra {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

/// Hasil satu gerbang — mirror dict yang dikembalikan tiap `gate_*` Python.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GateResult {
    pub id: String,
    pub name: String,
    pub status: String,
    pub summary: String,
    pub evidence: Value,
    #[serde(default)]
    pub checks: Vec<Value>,
    #[serde(default)]
    pub notes: Vec<String>,
    /// Diisi runner (detik, 1 desimal — sama seperti run_gates.py).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elapsed_s: Option<f64>,
    /// Margin relatif terhadap ambang penentu (audit §7.2): jarak nilai
    /// terukur ke ambang, dibagi |ambang| — 0,02 = 2% dari ambang.
    /// None bila gerbang biner tanpa ambang numerik (G6) atau hasil
    /// ERROR (tidak ada pengukuran).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin: Option<f64>,
    /// Band margin: "aman" (≥5% dari ambang), "waspada" (2–5%),
    /// "kritis" (<2%). None bila tidak ada pengukuran (lihat `margin`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin_band: Option<String>,
}

/// Laporan lengkap `gates_report.json` (satu run `clip gates`).
/// `results` berurutan ALL_GATES; `verdict` = "PASS" bila semua PASS.
/// Field `schema` versi TIDAK ada di laporan ini — versioning skema hanya
/// untuk spec INPUT (clip/gates/thumbnail); laporan output berversi lewat
/// `clip` + `git_rev` di run report (lihat `schemas/README.md`).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GatesReport {
    pub clip: String,
    pub spec: String,
    pub render: String,
    pub render_md5: String,
    pub verdict: String,
    pub gates_pass: usize,
    pub gates_total: usize,
    pub elapsed_s: f64,
    pub results: Vec<GateResult>,
}

impl GateResult {
    pub fn new(
        id: &str,
        name: &str,
        status: &str,
        summary: String,
        evidence: Value,
        checks: Vec<Value>,
        notes: Vec<String>,
    ) -> Self {
        GateResult {
            id: id.to_string(),
            name: name.to_string(),
            status: status.to_string(),
            summary,
            evidence,
            checks,
            notes,
            elapsed_s: None,
            margin: None,
            margin_band: None,
        }
    }

    /// Pasang margin (relatif, sudah dibulatkan 4 desimal) + band-nya.
    /// None = tidak ada ambang numerik (band ikut None).
    pub fn with_margin(mut self, margin: Option<f64>) -> Self {
        self.margin = margin.map(|m| py_round(m, 4));
        self.margin_band = self.margin.map(|m| margin_band_of(m).to_string());
        self
    }

    /// Pasang band saja (gerbang biner seperti G6: PASS → "aman",
    /// FAIL → "kritis"; margin tetap None karena tak ada ambang).
    pub fn with_band(mut self, band: &str) -> Self {
        self.margin_band = Some(band.to_string());
        self
    }

    /// Serialisasi ke `serde_json::Value` (untuk merge laporan).
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).expect("GateResult selalu bisa di-JSON-kan")
    }
}

/// Pembulatan gaya Python `round(x, nd)` = round-half-even (banker).
/// Rust `.round()` = half-away-from-zero — TIDAK sama (mis. round(2.5, 0):
/// Python 2, Rust 3; round(12.95, 1): Python 12.9, Rust 13.0).
///
/// Implementasi: format desimal Rust membulatkan nilai double yang sama
/// persis ke digit yang diminta (pembulatan benar ke terdekat, tie ke
/// genap — sama seperti `repr`/`round` CPython yang memakai dtoa yang
/// benar), lalu parse kembali. Diverifikasi unit test melawan nilai
/// `round()` Python yang diukur langsung (lihat tests di bawah).
pub fn py_round(x: f64, nd: u32) -> f64 {
    if !x.is_finite() {
        return x;
    }
    // -0.0 -> 0.0 (Python round(-0.0, n) = -0.0; JSON menulis -0.0 juga,
    // tapi serde_json menulis -0.0 sama; biarkan apa adanya bila muncul).
    format!("{x:.prec$}", prec = nd as usize)
        .parse::<f64>()
        .unwrap_or(x)
}

/// Format float gaya Python untuk summary (`f"{x}"`): -14.3 -> "-14.3",
/// -14.0 -> "-14.0", None -> "None". Rust `{}` untuk f64 menulis "-14"
/// untuk -14.0 — TIDAK sama dengan Python. Dipakai di summary G3.
pub fn py_float_str(x: f64) -> String {
    if x == x.trunc() && x.is_finite() {
        format!("{x:.1}")
    } else {
        format!("{x}")
    }
}

/// Format float gaya Python untuk f-string `{x:.2f}` (dipakai note G3).
pub fn py_fmt2(x: f64) -> String {
    format!("{x:.2}")
}

/// Band margin (audit §7.2): kritis bila margin < 2% dari ambang,
/// waspada bila < 5%, selain itu aman. Margin negatif (gerbang FAIL)
/// selalu kritis.
pub fn margin_band_of(margin: f64) -> &'static str {
    if margin < 0.02 {
        "kritis"
    } else if margin < 0.05 {
        "waspada"
    } else {
        "aman"
    }
}

/// Margin relatif untuk ambang "nilai ≥ ambang": (nilai - ambang) /
/// |ambang|. Positif = lolos dengan sisa sebesar itu (relatif).
pub fn rel_ge(value: f64, threshold: f64) -> f64 {
    let denom = threshold.abs().max(1e-12);
    (value - threshold) / denom
}

/// Margin relatif untuk ambang "nilai ≤ ambang": (ambang - nilai) /
/// |ambang|.
pub fn rel_le(value: f64, threshold: f64) -> f64 {
    let denom = threshold.abs().max(1e-12);
    (threshold - value) / denom
}

/// Margin relatif untuk ambang pita "|nilai - target| ≤ tol":
/// (tol - |nilai - target|) / tol.
pub fn rel_band(value: f64, target: f64, tol: f64) -> f64 {
    let denom = tol.abs().max(1e-12);
    (tol - (value - target).abs()) / denom
}

/// Gabung margin jalur OR (gerbang lolos bila SATU jalur lolos):
/// ambil yang terbesar, abaikan NaN (jalur tanpa pengukuran).
/// NaN bila kedua jalur NaN.
pub fn margin_or(a: f64, b: f64) -> f64 {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => f64::NAN,
        (true, false) => b,
        (false, true) => a,
        (false, false) => a.max(b),
    }
}

/// Gabung margin jalur AND (gerbang lolos bila SEMUA lolos): ambil
/// yang terkecil, abaikan NaN. NaN bila keduanya NaN.
pub fn margin_and(a: f64, b: f64) -> f64 {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => f64::NAN,
        (true, false) => b,
        (false, true) => a,
        (false, false) => a.min(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn py_round_matches_python_measured_values() {
        // Nilai round() Python yang diukur langsung (python3, 5 Des 2026).
        // Kasus jebakan half-even: 12.95->12.9, 2.675->2.67, 0.125->0.12.
        let cases: &[(f64, u32, f64)] = &[
            (46.75, 1, 46.8),
            (12.95, 1, 12.9),
            (0.125, 1, 0.1),
            (0.125, 2, 0.12),
            (2.675, 1, 2.7),
            (2.675, 2, 2.67),
            (1.005, 2, 1.0),
            (0.145, 2, 0.14),
            (38.655, 2, 38.66),
            (70.05, 1, 70.0),
            (12.25, 1, 12.2),
            (-14.355, 2, -14.36),
            (-4.375, 2, -4.38),
            (0.045, 2, 0.04),
            (20.85, 1, 20.9),
            (0.2318, 3, 0.232),
        ];
        for (x, nd, want) in cases {
            assert_eq!(
                py_round(*x, *nd),
                *want,
                "py_round({x}, {nd}) harus {want} (Python)"
            );
        }
    }

    #[test]
    fn py_round_half_even_exact_ties() {
        // 2.5/3.5/0.5 persis di biner — tie ke genap.
        assert_eq!(py_round(2.5, 0), 2.0);
        assert_eq!(py_round(3.5, 0), 4.0);
        assert_eq!(py_round(0.5, 0), 0.0);
        assert_eq!(py_round(-2.5, 0), -2.0);
    }

    #[test]
    fn py_float_str_matches_python_fstring() {
        assert_eq!(py_float_str(-14.0), "-14.0");
        assert_eq!(py_float_str(-14.3), "-14.3");
        assert_eq!(py_float_str(-4.37), "-4.37");
        assert_eq!(py_float_str(0.5), "0.5");
    }

    #[test]
    fn margin_band_thresholds() {
        // Batas audit §7.2: kritis < 2%, waspada < 5%, else aman.
        assert_eq!(margin_band_of(-0.5), "kritis");
        assert_eq!(margin_band_of(0.0), "kritis");
        assert_eq!(margin_band_of(0.0199), "kritis");
        assert_eq!(margin_band_of(0.02), "waspada");
        assert_eq!(margin_band_of(0.0499), "waspada");
        assert_eq!(margin_band_of(0.05), "aman");
        assert_eq!(margin_band_of(0.61), "aman");
    }

    #[test]
    fn margin_helpers_match_audit_table() {
        // G4 Nenek: corr0 0,914 vs min 0,9 -> (0,914-0,9)/0,9 = 0,0156 kritis.
        let m = rel_ge(0.914, 0.9);
        assert!((m - 0.0156).abs() < 1e-3, "G4 margin {m}");
        assert_eq!(margin_band_of(m), "kritis");
        // G7 arbiter Nyolong f700: vs_ref 4,67 vs max 12 -> aman.
        let m7 = rel_le(4.67, 12.0);
        assert!((m7 - 0.6108).abs() < 1e-3, "G7 margin {m7}");
        assert_eq!(margin_band_of(m7), "aman");
        // G3 loudness: -14,04 vs target -14 tol 0,5 -> (0,5-0,04)/0,5.
        let m3 = rel_band(-14.04, -14.0, 0.5);
        assert!((m3 - 0.92).abs() < 1e-9, "G3 margin {m3}");
        assert_eq!(margin_band_of(m3), "aman");
    }
}
