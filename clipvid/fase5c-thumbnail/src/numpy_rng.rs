//! Port setia `numpy.random.default_rng(seed)` (numpy 1.26.4) ke Rust:
//! SeedSequence + PCG64 (XSL-RR 128/64) + `random()` (uniform double) +
//! `standard_normal()` (ziggurat, `distributions.c`).
//!
//! Sumber (dibaca langsung, bukan dari ingatan):
//! - `numpy/random/bit_generator.pyx` v1.26.4 — SeedSequence (`mix_entropy`,
//!   `generate_state`, konstanta INIT_A/MULT_A/INIT_B/MULT_B/MIX_MULT_*,
//!   XSHIFT=16) + `_int_to_uint32_array`.
//! - `numpy/random/_pcg64.pyx` v1.26.4 — `PCG64.__init__`:
//!   `val = seed_seq.generate_state(4, np.uint64)`,
//!   `pcg64_set_seed(state, val, val+2)`.
//! - `numpy/random/src/pcg64/pcg64.h` — `pcg_setseq_128_srandom_r`,
//!   `pcg_setseq_128_step_r` (MULTIPLIER 128-bit), `pcg_output_xsl_rr_128_64`.
//! - `numpy/random/_common.pxd` — `uint64_to_double` = `(r >> 11) * 2^-53`.
//! - `numpy/random/src/distributions/distributions.c` —
//!   `random_standard_normal` (ziggurat) + `random_uniform`.
//! - `numpy/random/src/distributions/ziggurat_constants.h` — tabel
//!   (`src/ziggurat.rs`, disalin verbatim oleh generator).
//!
//! Aritmetika: semua operasi u32/u64/u128 wrapping (C `uint32_t`/`uint64_t`,
//! `pcg128_t` emulasi). `f64::ln_1p`/`exp` Rust memanggil libm sistem yang
//! sama dengan C (`npy_log1p`/`exp` di glibc) — bit-identik di platform ini.
//! `u64 as f64` untuk nilai ≤ 2^52 adalah eksak (sama seperti cast C).

use crate::ziggurat::{FI_DOUBLE, KI_DOUBLE, WI_DOUBLE, ZIGGURAT_NOR_INV_R, ZIGGURAT_NOR_R};

const INIT_A: u32 = 0x43b0_d7e5;
const MULT_A: u32 = 0x931e_8875;
const INIT_B: u32 = 0x8b51_f9dd;
const MULT_B: u32 = 0x58f3_8ded;
const MIX_MULT_L: u32 = 0xca01_f9dd;
const MIX_MULT_R: u32 = 0x4973_f715;
const XSHIFT: u32 = 16;

/// PCG128 multiplier default (HIGH, LOW) — `PCG_DEFAULT_MULTIPLIER_128`.
const PCG_MULT: u128 = 0x2360_ed05_1fc6_5da4_4385_df64_9fcc_f645u128;

/// SeedSequence numpy (pool_size default 4). Hanya seed integer non-negatif
/// yang didukung (cukup untuk `default_rng(7)` / `default_rng(11)` di
/// builder v4); seed lain → panic eksplisit, bukan hasil salah.
#[derive(Debug, Clone)]
pub struct SeedSequence {
    pool: [u32; 4],
}

fn hashmix(value: u32, hash_const: &mut u32) -> u32 {
    // Cython: value ^= hash_const[0]; hash_const[0] *= MULT_A;
    //         value *= hash_const[0]; value ^= value >> XSHIFT.
    let mut v = value ^ *hash_const;
    *hash_const = hash_const.wrapping_mul(MULT_A);
    v = v.wrapping_mul(*hash_const);
    v ^= v >> XSHIFT;
    v
}

fn mix(x: u32, y: u32) -> u32 {
    let mut r = MIX_MULT_L.wrapping_mul(x).wrapping_sub(MIX_MULT_R.wrapping_mul(y));
    r ^= r >> XSHIFT;
    r
}

impl SeedSequence {
    pub fn new(seed: u64) -> Self {
        // _int_to_uint32_array(seed): kata 32-bit, LSB dulu; seed 0 -> [0].
        let mut entropy: Vec<u32> = Vec::new();
        let mut n = seed;
        if n == 0 {
            entropy.push(0);
        }
        while n > 0 {
            entropy.push((n & 0xffff_ffff) as u32);
            n >>= 32;
        }
        let mut pool = [0u32; 4];
        Self::mix_entropy(&mut pool, &entropy);
        Self { pool }
    }

    fn mix_entropy(mixer: &mut [u32; 4], entropy_array: &[u32]) {
        let mut hash_const = INIT_A;
        for i in 0..mixer.len() {
            if i < entropy_array.len() {
                mixer[i] = hashmix(entropy_array[i], &mut hash_const);
            } else {
                mixer[i] = hashmix(0, &mut hash_const);
            }
        }
        // Mix semua bit supaya bit akhir memengaruhi bit awal.
        for i_src in 0..mixer.len() {
            for i_dst in 0..mixer.len() {
                if i_src != i_dst {
                    let h = hashmix(mixer[i_src], &mut hash_const);
                    mixer[i_dst] = mix(mixer[i_dst], h);
                }
            }
        }
        // Sisa entropi (di luar pool) — tidak terjadi untuk seed int kecil.
        for i_src in mixer.len()..entropy_array.len() {
            for i_dst in 0..mixer.len() {
                let h = hashmix(entropy_array[i_src], &mut hash_const);
                mixer[i_dst] = mix(mixer[i_dst], h);
            }
        }
    }

    /// `generate_state(4, np.uint64)` — 4 kata u64, little-endian per
    /// pasangan u32 (state u32 di-view sebagai `<u8`, sesuai kode numpy).
    pub fn generate_state_u64_4(&self) -> [u64; 4] {
        // generate_state(n_words=8 u32): pool di-cycle, hash_const=INIT_B.
        let mut hash_const = INIT_B;
        let mut state32 = [0u32; 8];
        for i in 0..8 {
            let mut data_val = self.pool[i % 4];
            data_val ^= hash_const;
            hash_const = hash_const.wrapping_mul(MULT_B);
            data_val = data_val.wrapping_mul(hash_const);
            data_val ^= data_val >> XSHIFT;
            state32[i] = data_val;
        }
        // view '<u4' sebagai '<u8' little-endian: u64 = lo | hi<<32.
        let mut out = [0u64; 4];
        for i in 0..4 {
            out[i] = (state32[2 * i] as u64) | ((state32[2 * i + 1] as u64) << 32);
        }
        out
    }
}

/// PCG64 numpy (`PCG64(seed)`) — state 128-bit + inc 128-bit, XSL-RR 128/64.
#[derive(Debug, Clone)]
pub struct Pcg64 {
    state: u128,
    inc: u128,
}

impl Pcg64 {
    pub fn new(seed: u64) -> Self {
        let seq = SeedSequence::new(seed);
        let val = seq.generate_state_u64_4();
        // pcg64_set_seed: s = seed[0]<<64 | seed[1]; i = inc[0]<<64 | inc[1].
        let initstate = ((val[0] as u128) << 64) | val[1] as u128;
        let initseq = ((val[2] as u128) << 64) | val[3] as u128;
        let mut rng = Self { state: 0, inc: 0 };
        // pcg_setseq_128_srandom_r:
        rng.state = 0;
        rng.inc = (initseq << 1) | 1;
        rng.step();
        rng.state = rng.state.wrapping_add(initstate);
        rng.step();
        rng
    }

    #[inline]
    fn step(&mut self) {
        self.state = self.state.wrapping_mul(PCG_MULT).wrapping_add(self.inc);
    }

    /// `pcg64_next64`: step lalu output XSL-RR.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.step();
        let hi = (self.state >> 64) as u64;
        let lo = self.state as u64;
        let rot = (hi >> 58) as u32;
        (hi ^ lo).rotate_right(rot)
    }

    /// `uint64_to_double`: `(r >> 11) * 2^-53` — `Generator.random()` per elemen.
    #[inline]
    pub fn next_double(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / 9007199254740992.0)
    }

    /// `random_standard_normal` numpy (`distributions.c`) — ziggurat.
    /// `exp`/`ln_1p` = libm sistem (sama seperti C `exp`/`npy_log1p`).
    pub fn standard_normal(&mut self) -> f64 {
        loop {
            let r = self.next_u64();
            let idx = (r & 0xff) as usize;
            let r = r >> 8;
            let sign = r & 0x1;
            let rabs = (r >> 1) & 0x000f_ffff_ffff_ffff;
            let mut x = (rabs as f64) * WI_DOUBLE[idx];
            if sign & 0x1 != 0 {
                x = -x;
            }
            if rabs < KI_DOUBLE[idx] {
                return x; // 99,3% langsung kembali di sini
            }
            if idx == 0 {
                loop {
                    let xx = -ZIGGURAT_NOR_INV_R * (-self.next_double()).ln_1p();
                    let yy = -(-self.next_double()).ln_1p();
                    if yy + yy > xx * xx {
                        return if ((rabs >> 8) & 0x1) != 0 {
                            -(ZIGGURAT_NOR_R + xx)
                        } else {
                            ZIGGURAT_NOR_R + xx
                        };
                    }
                }
            } else if ((FI_DOUBLE[idx - 1] - FI_DOUBLE[idx]) * self.next_double()
                + FI_DOUBLE[idx])
                < (-0.5 * x * x).exp()
            {
                return x;
            }
        }
    }
}

/// `np.random.default_rng(seed)` — alias yang dipakai builder v4.
pub type DefaultRng = Pcg64;

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground truth dari numpy 1.26.4 yang terpasang di VM ini
    /// (`np.random.default_rng(11).normal(0,1,1172)` dst. — dicetak 5 Des 2026).
    #[test]
    fn seedsequence_generate_state_matches_numpy() {
        let s11 = SeedSequence::new(11).generate_state_u64_4();
        assert_eq!(
            s11,
            [
                3926704849073358691,
                2926583794887213564,
                215141457385765089,
                15564452721439488421
            ]
        );
        let s7 = SeedSequence::new(7).generate_state_u64_4();
        assert_eq!(
            s7,
            [
                16920295385781661272,
                610735763742393210,
                7078124019849193311,
                12917519645081627820
            ]
        );
    }

    #[test]
    fn pcg64_normal11_matches_numpy() {
        let mut rng = Pcg64::new(11);
        let first5: Vec<f64> = (0..5).map(|_| rng.standard_normal()).collect();
        let expected: [f64; 5] = [
            0.03419276725318417,
            1.3597475403099617,
            1.2247210785859324,
            -0.5103070767876675,
            -0.2979695111064471,
        ];
        for (i, (got, exp)) in first5.iter().zip(expected.iter()).enumerate() {
            assert!(
                got.to_bits() == exp.to_bits(),
                "normal11[{i}]: {got:?} != {exp:?} (bit)"
            );
        }
        // Lanjutkan sampai 1172 elemen, cek 3 terakhir.
        let mut last3 = [0.0f64; 3];
        for i in 5..1172 {
            let v = rng.standard_normal();
            if i >= 1169 {
                last3[i - 1169] = v;
            }
        }
        let expected_last: [f64; 3] = [
            -1.940383750108247,
            -0.1870741593687321,
            -0.7977706641384916,
        ];
        for (i, (got, exp)) in last3.iter().zip(expected_last.iter()).enumerate() {
            assert!(
                got.to_bits() == exp.to_bits(),
                "normal11 last[{i}]: {got:?} != {exp:?} (bit)"
            );
        }
    }

    #[test]
    fn pcg64_uniform7_matches_numpy() {
        let mut rng = Pcg64::new(7);
        let row0: Vec<f64> = (0..5).map(|_| rng.next_double()).collect();
        let expected: [f64; 5] = [
            0.625095466604667,
            0.8972138009695755,
            0.7756856902451935,
            0.22520718999059186,
            0.30016628491122543,
        ];
        for (i, (got, exp)) in row0.iter().zip(expected.iter()).enumerate() {
            assert!(
                got.to_bits() == exp.to_bits(),
                "uniform7[{i}]: {got:?} != {exp:?} (bit)"
            );
        }
    }

    #[test]
    fn pcg64_normal7_matches_numpy() {
        let mut rng = Pcg64::new(7);
        let first5: Vec<f64> = (0..5).map(|_| rng.standard_normal()).collect();
        let expected: [f64; 5] = [
            0.0012301533574825742,
            0.2987455375084699,
            -0.2741378553622176,
            -0.8905918387572742,
            -0.45467078517172255,
        ];
        for (i, (got, exp)) in first5.iter().zip(expected.iter()).enumerate() {
            assert!(
                got.to_bits() == exp.to_bits(),
                "normal7[{i}]: {got:?} != {exp:?} (bit)"
            );
        }
    }
}
