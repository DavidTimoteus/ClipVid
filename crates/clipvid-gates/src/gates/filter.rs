//! Fase 5b Stage 2 — filter SOS scipy + sosfiltfilt zero-phase.
//!
//! Aturan scipy 1.11.4 yang direplikasi (dibaca dari sumber ter-install
//! `/usr/lib/python3/dist-packages/scipy/signal/_signaltools.py`, BUKAN
//! hafalan — 5 Des 2026):
//! - `sosfiltfilt(sos, x, padtype='odd', padlen=None)`:
//!   `ntaps = 2*n_sections + 1 - min(#(sos[:,2]==0), #(sos[:,5]==0))`,
//!   `edge = padlen = 3*ntaps` (bila padlen tidak disebut).
//! - Odd extension (`odd_ext`): kiri `2*x[0] - x[edge..1]`, kanan
//!   `2*x[-1] - x[-2..-edge-1]` — panjang `edge` tiap sisi.
//! - `zi = sosfilt_zi(sos)`: per section `zi[s] = scale * lfilter_zi(b, a)`
//!   dengan `scale` = hasil kali H(1) section sebelumnya; `lfilter_zi`
//!   menyelesaikan `zi = A*zi + B` (A = companion(a).T, B = b[1:]-a[1:]*b[0])
//!   — bentuk tertutup orde-2 dipakai di sini (lihat `sosfilt_zi`).
//! - Maju: `sosfilt(sos, ext, zi=zi*ext[0])`; mundur:
//!   `sosfilt(sos, reverse(y), zi=zi*y[-1])`; balik + potong `edge`.
//! - `sosfilt` = cascade Direct-Form II Transposed per section
//!   (scipy: "series of second-order filters with direct-form II
//!   transposed structure").
//!
//! Koefisien TIDAK dihitung di Rust (mitigasi §3.1: tidak ada crate yang
//! menjamin koefisien SOS scipy bit-identik) — dibaca dari
//! `specs/sos_coefficients.json` (tools/bake_sos.py, scipy butter(4, …,
//! fs=48000, output='sos')), dibak ke binary via include_str!.
//! Semua komputasi f64 — `scipy.signal.sosfilt` meng-upcast ke float64
//! karena sos float64 (terverifikasi: `C.band(f1,…).dtype == float64`).

use serde_json::Value;
use std::collections::HashMap;

/// Satu filter SOS: section [b0, b1, b2, a0=1, a1, a2] + padlen scipy.
#[derive(Debug, Clone)]
pub struct SosFilter {
    pub key: String,
    pub sections: Vec<[f64; 6]>,
    pub padlen: usize,
}

/// Bank semua filter dari specs/sos_coefficients.json (sumber kebenaran
/// tunggal; kunci "band_<lo>_<hi>" / "low_<cutoff>").
#[derive(Debug, Clone)]
pub struct SosBank {
    pub filters: HashMap<String, SosFilter>,
}

const SOS_JSON: &str = include_str!("../../specs/sos_coefficients.json");

impl SosBank {
    pub fn load() -> Result<SosBank, String> {
        Self::from_json(SOS_JSON)
    }

    pub fn from_json(text: &str) -> Result<SosBank, String> {
        let doc: Value = serde_json::from_str(text)
            .map_err(|e| format!("sos_coefficients.json bukan JSON valid: {e}"))?;
        let mut filters = HashMap::new();
        let obj = doc
            .get("filters")
            .and_then(|f| f.as_object())
            .ok_or("sos_coefficients.json: field `filters` hilang")?;
        for (key, v) in obj {
            let n_sections = v
                .get("n_sections")
                .and_then(|n| n.as_u64())
                .ok_or(format!("filter {key}: n_sections hilang"))?
                as usize;
            let padlen = v
                .get("padlen")
                .and_then(|n| n.as_u64())
                .ok_or(format!("filter {key}: padlen hilang"))?
                as usize;
            let sos = v
                .get("sos")
                .and_then(|s| s.as_array())
                .ok_or(format!("filter {key}: sos hilang"))?;
            if sos.len() != n_sections {
                return Err(format!(
                    "filter {key}: sos punya {} section, n_sections={n_sections}",
                    sos.len()
                ));
            }
            let mut sections = Vec::with_capacity(n_sections);
            for (i, row) in sos.iter().enumerate() {
                let arr = row
                    .as_array()
                    .ok_or(format!("filter {key}: sos[{i}] bukan array"))?;
                if arr.len() != 6 {
                    return Err(format!("filter {key}: sos[{i}] panjang {}", arr.len()));
                }
                let mut s = [0.0f64; 6];
                for (j, c) in arr.iter().enumerate() {
                    s[j] = c
                        .as_f64()
                        .ok_or(format!("filter {key}: sos[{i}][{j}] bukan angka"))?;
                }
                if s[3] != 1.0 {
                    return Err(format!(
                        "filter {key}: sos[{i}][3] (a0) = {} — harus 1.0 (butter)",
                        s[3]
                    ));
                }
                sections.push(s);
            }
            // Padlen yang dibake HARUS sama dengan aturan scipy (jaring
            // pengaman bila file ditulis tangan / scipy berubah).
            let expect = padlen_rule(&sections);
            if expect != padlen {
                return Err(format!(
                    "filter {key}: padlen terbake {padlen} != aturan scipy {expect}"
                ));
            }
            filters.insert(
                key.clone(),
                SosFilter {
                    key: key.clone(),
                    sections,
                    padlen,
                },
            );
        }
        Ok(SosBank { filters })
    }

    pub fn get(&self, key: &str) -> Result<&SosFilter, String> {
        self.filters
            .get(key)
            .ok_or(format!("filter SOS '{key}' tidak ada di sos_coefficients.json (jalankan tools/bake_sos.py)"))
    }

    pub fn band(&self, lo: i64, hi: i64) -> Result<&SosFilter, String> {
        self.get(&format!("band_{lo}_{hi}"))
    }

    pub fn low(&self, cutoff: i64) -> Result<&SosFilter, String> {
        self.get(&format!("low_{cutoff}"))
    }
}

/// Aturan padlen scipy (`sosfiltfilt`, padlen=None):
/// `3 * (2*n_sections + 1 - min(#(b2==0), #(a2==0)))`.
pub fn padlen_rule(sections: &[[f64; 6]]) -> usize {
    let n = sections.len();
    let zb = sections.iter().filter(|s| s[2] == 0.0).count();
    let za = sections.iter().filter(|s| s[5] == 0.0).count();
    3 * (2 * n + 1 - zb.min(za))
}

/// `sosfilt_zi` scipy — kondisi awal steady-state step response.
/// Per section (b0,b1,b2, a0=1,a1,a2), `lfilter_zi` orde-2 tertutup:
/// B0 = b1-a1*b0, B1 = b2-a2*b0, det = 1+a1+a2,
/// z0 = (B0+B1)/det, z1 = (1+a1)*z0 - B0
/// (diturunkan dari `zi = A*zi + B`, A = companion(a).T — diverifikasi
/// unit test melawan nilai scipy langsung).
/// zi[section] dikali `scale` = hasil kali H(1) = (b0+b1+b2)/(1+a1+a2)
/// semua section sebelumnya.
pub fn sosfilt_zi(sections: &[[f64; 6]]) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(sections.len());
    let mut scale = 1.0f64;
    for s in sections {
        let (b0, b1, b2, a1, a2) = (s[0], s[1], s[2], s[4], s[5]);
        let b_0 = b1 - a1 * b0;
        let b_1 = b2 - a2 * b0;
        let det = 1.0 + a1 + a2;
        let z0 = (b_0 + b_1) / det;
        let z1 = (1.0 + a1) * z0 - b_0;
        out.push([scale * z0, scale * z1]);
        scale *= (b0 + b1 + b2) / det;
    }
    out
}

/// `sosfilt` scipy — cascade DF-II Transposed, `zi` kondisi awal
/// per section [z0, z1]. Satu pass maju; `zi` TIDAK diubah (salinan).
pub fn sosfilt(sections: &[[f64; 6]], x: &[f64], zi: &[[f64; 2]]) -> Vec<f64> {
    let nsec = sections.len();
    let mut z: Vec<[f64; 2]> = zi.to_vec();
    // Bila zi tidak diberikan (kosong) → rest (nol semua), seperti scipy.
    if z.len() != nsec {
        z = vec![[0.0, 0.0]; nsec];
    }
    let mut y = Vec::with_capacity(x.len());
    for &xn in x {
        let mut v = xn;
        for (s, st) in sections.iter().zip(z.iter_mut()) {
            let (b0, b1, b2, a1, a2) = (s[0], s[1], s[2], s[4], s[5]);
            let yn = b0 * v + st[0];
            st[0] = b1 * v - a1 * yn + st[1];
            st[1] = b2 * v - a2 * yn;
            v = yn;
        }
        y.push(v);
    }
    y
}

/// `sosfiltfilt` scipy (padtype='odd', padlen=None) — zero-phase
/// forward-backward dengan odd-extension + zi. Gagal bila x terlalu
/// pendek (scipy: len(x) harus > padlen).
pub fn sosfiltfilt(filter: &SosFilter, x: &[f64]) -> Result<Vec<f64>, String> {
    let edge = filter.padlen;
    if x.len() <= edge {
        return Err(format!(
            "sosfiltfilt: panjang sinyal {} <= padlen {edge} (filter {})",
            x.len(),
            filter.key
        ));
    }
    let n = x.len();
    // Odd extension: kiri 2*x[0]-x[edge..1], kanan 2*x[-1]-x[-2..-edge-1].
    let mut ext = Vec::with_capacity(n + 2 * edge);
    for i in 0..edge {
        ext.push(2.0 * x[0] - x[edge - i]);
    }
    ext.extend_from_slice(x);
    for i in 0..edge {
        ext.push(2.0 * x[n - 1] - x[n - 2 - i]);
    }
    let zi = sosfilt_zi(&filter.sections);
    // Maju, zi dikali sampel pertama ext.
    let zi_f: Vec<[f64; 2]> = zi
        .iter()
        .map(|z| [z[0] * ext[0], z[1] * ext[0]])
        .collect();
    let y1 = sosfilt(&filter.sections, &ext, &zi_f);
    // Mundur, zi dikali sampel terakhir output maju.
    let y1_last = *y1.last().unwrap();
    let zi_b: Vec<[f64; 2]> = zi
        .iter()
        .map(|z| [z[0] * y1_last, z[1] * y1_last])
        .collect();
    let mut y2 = sosfilt(&filter.sections, &y1.iter().rev().copied().collect::<Vec<_>>(), &zi_b);
    y2.reverse();
    // Potong edge tiap sisi.
    Ok(y2[edge..edge + n].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_fixture() -> Value {
        let path = format!(
            "{}/specs/sos_verify.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path)
            .expect("specs/sos_verify.json harus ada (dibuat tools/bake_sos.py)");
        serde_json::from_str(&text).expect("sos_verify.json valid")
    }

    #[test]
    fn sos_bank_loads_all_eight_filters() {
        let bank = SosBank::load().expect("bank SOS harus termuat");
        assert_eq!(bank.filters.len(), 8);
        for key in [
            "band_200_4000",
            "band_300_3000",
            "band_2000_8000",
            "band_30_120",
            "band_250_900",
            "band_30_1000",
            "band_30_200",
            "low_2000",
        ] {
            let f = bank.get(key).expect("filter ada");
            assert_eq!(f.padlen, padlen_rule(&f.sections));
        }
        assert_eq!(bank.band(200, 4000).unwrap().sections.len(), 4);
        assert_eq!(bank.low(2000).unwrap().sections.len(), 2);
        assert!(bank.band(123, 456).is_err(), "pita tak dikenal → error jelas");
    }

    #[test]
    fn sosfilt_zi_matches_scipy() {
        let bank = SosBank::load().unwrap();
        let fx = verify_fixture();
        let mut worst = 0.0f64;
        for (key, fv) in fx["filters"].as_object().unwrap() {
            let f = bank.get(key).unwrap();
            let zi = sosfilt_zi(&f.sections);
            for (s, row) in fv["zi"].as_array().unwrap().iter().enumerate() {
                for (j, v) in row.as_array().unwrap().iter().enumerate() {
                    let d = (zi[s][j] - v.as_f64().unwrap()).abs();
                    worst = worst.max(d);
                }
            }
        }
        // Ambang 1e-9 (bukan 1e-12): scipy menghitung lfilter_zi lewat
        // np.linalg.solve (LU), rumus tertutup di sini menghitung langsung
        // — keduanya benar secara matematis, selisihnya noise f64
        // (~4e-12 terukur). Target tugas |Δ| < 1e-6, jadi 1e-9 masih
        // 1000x lebih ketat.
        assert!(
            worst < 1e-9,
            "sosfilt_zi vs scipy: max|Δ| {worst} (harus < 1e-9)"
        );
    }

    #[test]
    fn sosfiltfilt_matches_scipy_all_filters() {
        let bank = SosBank::load().unwrap();
        let fx = verify_fixture();
        let x: Vec<f64> = fx["x"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let mut worst = 0.0f64;
        let mut worst_key = String::new();
        for (key, fv) in fx["filters"].as_object().unwrap() {
            let f = bank.get(key).unwrap();
            let y = sosfiltfilt(f, &x).expect("sosfiltfilt jalan");
            assert_eq!(y.len(), x.len());
            for (i, v) in fv["y"].as_array().unwrap().iter().enumerate() {
                let d = (y[i] - v.as_f64().unwrap()).abs();
                if d > worst {
                    worst = d;
                    worst_key = key.clone();
                }
            }
        }
        // Ambang 1e-9: akumulasi pembulatan f64 atas 2 pass x 4 section
        // (~6,5e-12 terukur). Target tugas |Δ| < 1e-6, jadi 1e-9 masih
        // 1000x lebih ketat.
        assert!(
            worst < 1e-9,
            "sosfiltfilt vs scipy ({worst_key}): max|Δ| {worst} (harus < 1e-9)"
        );
    }
}
