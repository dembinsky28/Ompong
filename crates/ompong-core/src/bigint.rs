//! Bilangan bulat besar minimal untuk verifikasi tanda tangan (RSA/ECDSA).
//!
//! Hanya operasi yang dibutuhkan verifikasi kunci publik: tambah, kurang,
//! kali, bagi-sisa, dan pangkat modular lewat perkalian Montgomery.
//! BUKAN untuk operasi kunci privat produksi: tidak constant-time dan tidak
//! diaudit sebagai pustaka kriptografi. Semua masukan di jalur verifikasi
//! bersifat publik (kunci publik, tanda tangan, hash pesan).

use std::cmp::Ordering;

/// Bilangan bulat tak bertanda, limb 64-bit little-endian, ternormalisasi
/// (tanpa limb nol di ujung; nol = vektor kosong).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BigUint {
    limbs: Vec<u64>,
}

impl BigUint {
    pub(crate) fn zero() -> Self {
        BigUint { limbs: Vec::new() }
    }

    pub(crate) fn one() -> Self {
        BigUint { limbs: vec![1] }
    }

    pub(crate) fn from_u64(v: u64) -> Self {
        if v == 0 {
            Self::zero()
        } else {
            BigUint { limbs: vec![v] }
        }
    }

    pub(crate) fn from_bytes_be(bytes: &[u8]) -> Self {
        let mut limbs = Vec::with_capacity(bytes.len().div_ceil(8));
        let mut i = bytes.len();
        while i > 0 {
            let start = i.saturating_sub(8);
            let mut limb = 0u64;
            for &b in &bytes[start..i] {
                limb = (limb << 8) | b as u64;
            }
            limbs.push(limb);
            i = start;
        }
        let mut out = BigUint { limbs };
        out.normalize();
        out
    }

    /// Representasi big-endian tepat `len` byte; None bila tidak muat.
    pub(crate) fn to_bytes_be(&self, len: usize) -> Option<Vec<u8>> {
        if self.bit_len() > len * 8 {
            return None;
        }
        let mut out = vec![0u8; len];
        for (i, limb) in self.limbs.iter().enumerate() {
            let bytes = limb.to_be_bytes();
            for (j, b) in bytes.iter().enumerate() {
                let pos = len as isize - (i as isize * 8) - (8 - j as isize);
                if pos >= 0 {
                    out[pos as usize] = *b;
                } else if *b != 0 {
                    return None;
                }
            }
        }
        Some(out)
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub(crate) fn is_odd(&self) -> bool {
        self.limbs.first().map(|l| l & 1 == 1).unwrap_or(false)
    }

    pub(crate) fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(top) => (self.limbs.len() - 1) * 64 + (64 - top.leading_zeros() as usize),
        }
    }

    pub(crate) fn bit(&self, i: usize) -> bool {
        self.limbs
            .get(i / 64)
            .map(|l| (l >> (i % 64)) & 1 == 1)
            .unwrap_or(false)
    }

    fn limb(&self, i: usize) -> u64 {
        self.limbs.get(i).copied().unwrap_or(0)
    }

    fn normalize(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    pub(crate) fn add(&self, other: &BigUint) -> BigUint {
        let n = self.limbs.len().max(other.limbs.len());
        let mut limbs = Vec::with_capacity(n + 1);
        let mut carry = 0u128;
        for i in 0..n {
            let cur = self.limb(i) as u128 + other.limb(i) as u128 + carry;
            limbs.push(cur as u64);
            carry = cur >> 64;
        }
        if carry > 0 {
            limbs.push(carry as u64);
        }
        let mut out = BigUint { limbs };
        out.normalize();
        out
    }

    /// self - other; None bila hasilnya negatif.
    pub(crate) fn checked_sub(&self, other: &BigUint) -> Option<BigUint> {
        if self < other {
            return None;
        }
        let mut limbs = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0i128;
        for i in 0..self.limbs.len() {
            let cur = self.limb(i) as i128 - other.limb(i) as i128 - borrow;
            if cur < 0 {
                limbs.push((cur + (1i128 << 64)) as u64);
                borrow = 1;
            } else {
                limbs.push(cur as u64);
                borrow = 0;
            }
        }
        let mut out = BigUint { limbs };
        out.normalize();
        Some(out)
    }

    pub(crate) fn mul(&self, other: &BigUint) -> BigUint {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut limbs = vec![0u64; self.limbs.len() + other.limbs.len()];
        for i in 0..self.limbs.len() {
            let mut carry = 0u128;
            for j in 0..other.limbs.len() {
                let cur =
                    limbs[i + j] as u128 + self.limbs[i] as u128 * other.limbs[j] as u128 + carry;
                limbs[i + j] = cur as u64;
                carry = cur >> 64;
            }
            let mut idx = i + other.limbs.len();
            while carry > 0 {
                let cur = limbs[idx] as u128 + carry;
                limbs[idx] = cur as u64;
                carry = cur >> 64;
                idx += 1;
            }
        }
        let mut out = BigUint { limbs };
        out.normalize();
        out
    }

    fn shl1_with_bit(&mut self, bit: bool) {
        let mut carry = if bit { 1u64 } else { 0 };
        for limb in self.limbs.iter_mut() {
            let next = *limb >> 63;
            *limb = (*limb << 1) | carry;
            carry = next;
        }
        if carry > 0 {
            self.limbs.push(carry);
        }
    }

    fn set_bit(&mut self, i: usize) {
        let idx = i / 64;
        if self.limbs.len() <= idx {
            self.limbs.resize(idx + 1, 0);
        }
        self.limbs[idx] |= 1u64 << (i % 64);
    }

    /// Pembagian biner sederhana. Cukup cepat untuk ukuran yang dipakai
    /// (reduksi awal dan aritmetika skalar 256-bit); jalur berat memakai
    /// Montgomery. Panik bila pembagi nol (kesalahan pemanggil internal).
    pub(crate) fn divmod(&self, divisor: &BigUint) -> (BigUint, BigUint) {
        assert!(!divisor.is_zero(), "divmod dengan nol");
        if self < divisor {
            return (Self::zero(), self.clone());
        }
        let mut quotient = Self::zero();
        let mut remainder = Self::zero();
        for i in (0..self.bit_len()).rev() {
            remainder.shl1_with_bit(self.bit(i));
            if remainder >= *divisor {
                remainder = remainder
                    .checked_sub(divisor)
                    .expect("remainder >= divisor");
                quotient.set_bit(i);
            }
        }
        (quotient, remainder)
    }

    pub(crate) fn rem(&self, divisor: &BigUint) -> BigUint {
        self.divmod(divisor).1
    }
}

impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for i in (0..self.limbs.len()).rev() {
            if self.limbs[i] != other.limbs[i] {
                return self.limbs[i].cmp(&other.limbs[i]);
            }
        }
        Ordering::Equal
    }
}

impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Konteks perkalian Montgomery untuk modulus ganjil (modulus RSA, prima
/// lapangan P-256, dan orde kurva semuanya ganjil).
pub(crate) struct MontCtx {
    modulus: BigUint,
    n_limbs: usize,
    /// -modulus^{-1} mod 2^64
    n0inv: u64,
    /// R^2 mod modulus, R = 2^(64*n_limbs)
    r2: BigUint,
}

impl MontCtx {
    pub(crate) fn new(modulus: BigUint) -> Option<Self> {
        if !modulus.is_odd() || modulus <= BigUint::one() {
            return None;
        }
        let n_limbs = modulus.limbs.len();
        // Invers modulus mod 2^64 lewat iterasi Newton, lalu negasikan.
        let m0 = modulus.limb(0);
        let mut inv = 1u64;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(m0.wrapping_mul(inv)));
        }
        let n0inv = inv.wrapping_neg();
        // r2 = 2^(128*n_limbs) mod modulus
        let mut r2 = BigUint::one();
        for _ in 0..128 * n_limbs {
            r2.shl1_with_bit(false);
        }
        let r2 = r2.rem(&modulus);
        Some(MontCtx {
            modulus,
            n_limbs,
            n0inv,
            r2,
        })
    }

    /// (a * b * R^{-1}) mod modulus; a dan b harus < modulus.
    #[allow(clippy::needless_range_loop)] // indeks limb memang posisional
    fn mont_mul(&self, a: &BigUint, b: &BigUint) -> BigUint {
        let n = self.n_limbs;
        let mut t = vec![0u64; n + 2];
        for i in 0..n {
            // t += a_i * b
            let ai = a.limb(i) as u128;
            let mut carry = 0u128;
            for j in 0..n {
                let cur = t[j] as u128 + ai * b.limb(j) as u128 + carry;
                t[j] = cur as u64;
                carry = cur >> 64;
            }
            let mut idx = n;
            while carry > 0 {
                let cur = t[idx] as u128 + carry;
                t[idx] = cur as u64;
                carry = cur >> 64;
                idx += 1;
            }
            // t += m_i * modulus dengan m_i dipilih agar t[0] menjadi 0,
            // lalu geser kanan satu limb (bagi 2^64).
            let mi = t[0].wrapping_mul(self.n0inv) as u128;
            let mut carry = 0u128;
            for j in 0..n {
                let cur = t[j] as u128 + mi * self.modulus.limb(j) as u128 + carry;
                t[j] = cur as u64;
                carry = cur >> 64;
            }
            let mut idx = n;
            while carry > 0 {
                let cur = t[idx] as u128 + carry;
                t[idx] = cur as u64;
                carry = cur >> 64;
                idx += 1;
            }
            debug_assert_eq!(t[0], 0, "reduksi Montgomery gagal menolkan limb");
            t.rotate_left(1);
            // rotate_left memindahkan t[0] lama (0) ke posisi terakhir.
        }
        let mut out = BigUint { limbs: t };
        out.normalize();
        if out >= self.modulus {
            out = out
                .checked_sub(&self.modulus)
                .expect("hasil Montgomery < 2*modulus");
        }
        out
    }

    /// x (direduksi mod modulus) ke representasi Montgomery.
    pub(crate) fn to_mont(&self, x: &BigUint) -> BigUint {
        let reduced = if x >= &self.modulus {
            x.rem(&self.modulus)
        } else {
            x.clone()
        };
        self.mont_mul(&reduced, &self.r2)
    }

    #[allow(clippy::wrong_self_convention)] // konversi representasi, bukan konstruktor
    pub(crate) fn from_mont(&self, x: &BigUint) -> BigUint {
        self.mont_mul(x, &BigUint::one())
    }

    /// Perkalian dalam representasi Montgomery.
    pub(crate) fn mul(&self, a: &BigUint, b: &BigUint) -> BigUint {
        self.mont_mul(a, b)
    }

    /// (base^exp) mod modulus, hasil dalam representasi biasa.
    pub(crate) fn pow(&self, base: &BigUint, exp: &BigUint) -> BigUint {
        self.from_mont(&self.pow_mont(&self.to_mont(base), exp))
    }

    /// Pangkat dalam representasi Montgomery: base_mont^exp, hasil tetap
    /// representasi Montgomery. Untuk inversi Fermat di lapangan EC.
    pub(crate) fn pow_mont(&self, base_mont: &BigUint, exp: &BigUint) -> BigUint {
        let mut result = self.to_mont(&BigUint::one());
        for i in (0..exp.bit_len()).rev() {
            result = self.mont_mul(&result, &result);
            if exp.bit(i) {
                result = self.mont_mul(&result, base_mont);
            }
        }
        result
    }

    /// Invers modular untuk modulus prima (Fermat): a^(m-2) mod m.
    /// Pemanggil memastikan modulus prima dan a tidak habis dibagi modulus.
    pub(crate) fn inv_prime(&self, a: &BigUint) -> BigUint {
        let exp = self
            .modulus
            .checked_sub(&BigUint::from_u64(2))
            .expect("modulus > 2");
        self.pow(a, &exp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_hex(s: &str) -> BigUint {
        let bytes: Vec<u8> = (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect();
        BigUint::from_bytes_be(&bytes)
    }

    #[test]
    fn arithmetic_basics() {
        let a = from_hex("ffffffffffffffff"); // 2^64-1
        let b = a.add(&BigUint::one());
        assert_eq!(b.bit_len(), 65);
        assert_eq!(b.checked_sub(&a), Some(BigUint::one()));
        assert_eq!(a.checked_sub(&b), None);
        let sq = a.mul(&a); // 2^128 - 2^65 + 1
        assert_eq!(
            sq.to_bytes_be(16).unwrap(),
            from_hex("fffffffffffffffe0000000000000001")
                .to_bytes_be(16)
                .unwrap()
        );
        let (q, r) = sq.divmod(&a);
        assert_eq!(q, a);
        assert!(r.is_zero());
        let (q, r) = from_hex("01000000000000000000").divmod(&from_hex("03"));
        assert_eq!(
            q.mul(&from_hex("03")).add(&r),
            from_hex("01000000000000000000")
        );
        assert!(r < from_hex("03"));
    }

    #[test]
    fn montgomery_pow_known_answers() {
        // Contoh klasik RSA buku teks: 65^17 mod 3233 = 2790, 2790^2753 mod 3233 = 65.
        let ctx = MontCtx::new(BigUint::from_u64(3233)).unwrap();
        assert_eq!(
            ctx.pow(&BigUint::from_u64(65), &BigUint::from_u64(17)),
            BigUint::from_u64(2790)
        );
        assert_eq!(
            ctx.pow(&BigUint::from_u64(2790), &BigUint::from_u64(2753)),
            BigUint::from_u64(65)
        );
        // Modulus besar: (m-1)^2 mod m = 1, dan invers Fermat pada prima Mersenne 2^127-1.
        let m = from_hex("7fffffffffffffffffffffffffffffff");
        let ctx = MontCtx::new(m.clone()).unwrap();
        let minus_one = m.checked_sub(&BigUint::one()).unwrap();
        assert_eq!(ctx.pow(&minus_one, &BigUint::from_u64(2)), BigUint::one());
        let inv = ctx.inv_prime(&BigUint::from_u64(12345));
        assert_eq!(BigUint::from_u64(12345).mul(&inv).rem(&m), BigUint::one());
        // Modulus genap / kecil ditolak.
        assert!(MontCtx::new(BigUint::from_u64(100)).is_none());
        assert!(MontCtx::new(BigUint::one()).is_none());
    }

    #[test]
    fn montgomery_mul_matches_naive() {
        // Bandingkan representasi Montgomery dengan hitungan naif untuk
        // beberapa nilai pseudo-acak deterministik di modulus 256-bit.
        let m = from_hex("ffffffff00000001000000000000000000000000ffffffffffffffffffffffff");
        let ctx = MontCtx::new(m.clone()).unwrap();
        let mut seed = 0x12345678u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..20 {
            let a =
                BigUint::from_bytes_be(&(0..32).map(|_| (next() % 251) as u8).collect::<Vec<_>>())
                    .rem(&m);
            let b =
                BigUint::from_bytes_be(&(0..32).map(|_| (next() % 241) as u8).collect::<Vec<_>>())
                    .rem(&m);
            let via_mont = ctx.from_mont(&ctx.mul(&ctx.to_mont(&a), &ctx.to_mont(&b)));
            assert_eq!(via_mont, a.mul(&b).rem(&m));
        }
    }
}
