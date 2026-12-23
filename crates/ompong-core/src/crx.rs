//! Verifikasi paket ekstensi CRX3 dan pembongkaran ZIP-nya, tanpa dependensi.
//!
//! Implementasi orisinal: parser header CRX3 (protobuf `CrxFileHeader`),
//! parser kunci publik SubjectPublicKeyInfo (DER), verifikasi tanda tangan
//! RSA PKCS#1 v1.5 SHA-256 dan ECDSA P-256 SHA-256, penurunan ID ekstensi,
//! lalu pembongkaran ZIP aman lewat [`crate::zip`] dan validasi
//! `manifest.json` lewat [`crate::extension::parse_manifest`].
//!
//! Format (spesifikasi CRX3 Chromium):
//! `Cr24` | versi u32 LE = 3 | panjang header u32 LE | protobuf header | ZIP.
//! Field header: `sha256_with_rsa` = 2, `sha256_with_ecdsa` = 3 (keduanya
//! berulang `AsymmetricKeyProof{public_key=1, signature=2}`),
//! `signed_header_data` = 10000 (protobuf `SignedData{crx_id=1}`, 16 byte).
//! Data yang ditandatangani:
//! `"CRX3 SignedData\0" || len(signed_header_data) u32 LE ||
//! signed_header_data || payload ZIP`.
//!
//! Aturan terima (fail-closed):
//! - Setiap proof yang ada wajib bertanda tangan sah. Minimal satu proof
//!   wajib kunci publiknya ber-hash SHA-256 (16 byte pertama) sama dengan
//!   `crx_id`; ID ekstensi adalah pemetaan nibble byte itu ke huruf a-p.
//!   (Paket Chrome Web Store membawa proof kedua milik Google yang tidak
//!   cocok `crx_id` — itu diizinkan selama tanda tangannya sah.)
//! - RSA: modulus 2048-4096 bit ganjil, eksponen ganjil >= 3 dan <= 33 bit,
//!   padding PKCS#1 v1.5 diperiksa utuh byte-per-byte terhadap DigestInfo
//!   SHA-256 yang diharapkan.
//! - ECDSA: hanya kurva P-256, titik kunci publik wajib di kurva, r/s dalam
//!   [1, n-1]. Tanda tangan diterima dalam bentuk DER (yang dihasilkan
//!   Chrome/OpenSSL) maupun mentah r||s 64 byte.
//! - Bila manifest membawa field `key`, kunci itu wajib menghasilkan ID
//!   yang sama dengan `crx_id`.
//! - Bila pemanggil memberi `expected_id`, ID terverifikasi wajib persis
//!   sama; paket sah milik ekstensi lain (substitusi) ditolak.
//!
//! Catatan keamanan: aritmetika bilangan besar di [`crate::bigint`] hanya
//! menyentuh data publik (kunci publik, tanda tangan, hash) dan tidak
//! constant-time; jangan pakai untuk operasi kunci privat.

use std::fmt;

use crate::bigint::{BigUint, MontCtx};
use crate::extension::{parse_manifest, valid_extension_id, Manifest};
use crate::json::Json;
use crate::sha256::{sha256, Sha256};
use crate::zip::{unpack_zip, ZipEntry, ZipError};

/// Batas ukuran berkas CRX utuh yang diterima (header + payload terkompresi).
pub const MAX_CRX_BYTES: usize = 160 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 1024 * 1024;
const MAX_PROOFS: usize = 8;
const MAX_PUBLIC_KEY_BYTES: usize = 4096;
const MAX_SIGNATURE_BYTES: usize = 1024;
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofKind {
    Rsa,
    Ecdsa,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedProof {
    pub kind: ProofKind,
    /// ID ekstensi yang diturunkan dari kunci publik proof ini.
    pub extension_id: String,
    /// true bila kunci ini yang menentukan identitas paket (cocok crx_id).
    pub matches_crx_id: bool,
}

#[derive(Debug, Clone)]
pub struct CrxExtension {
    /// ID ekstensi 32 huruf a-p dari crx_id yang terverifikasi.
    pub id: String,
    pub manifest: Manifest,
    /// Seluruh berkas hasil bongkar (termasuk manifest.json), sudah aman.
    pub files: Vec<ZipEntry>,
    pub proofs: Vec<VerifiedProof>,
    pub total_unpacked_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrxError(pub String);

impl fmt::Display for CrxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "crx: {}", self.0)
    }
}

impl std::error::Error for CrxError {}

impl From<ZipError> for CrxError {
    fn from(e: ZipError) -> Self {
        CrxError(e.to_string())
    }
}

fn err<T>(msg: impl Into<String>) -> Result<T, CrxError> {
    Err(CrxError(msg.into()))
}

/// ID ekstensi dari kunci publik SPKI DER: SHA-256, 16 byte pertama,
/// tiap nibble dipetakan ke huruf 'a'..'p'.
pub fn extension_id_from_public_key(spki_der: &[u8]) -> String {
    let digest = sha256(spki_der);
    id_from_crx_id(&digest[..16])
}

fn id_from_crx_id(crx_id: &[u8]) -> String {
    let mut out = String::with_capacity(32);
    for &b in crx_id {
        out.push((b'a' + (b >> 4)) as char);
        out.push((b'a' + (b & 0x0F)) as char);
    }
    out
}

// ---------- Protobuf (subset wire format yang dibutuhkan) ----------

struct ProtoReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> ProtoReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        ProtoReader { buf, pos: 0 }
    }

    fn varint(&mut self) -> Result<u64, CrxError> {
        let mut value: u64 = 0;
        for i in 0..10 {
            let byte = *self
                .buf
                .get(self.pos)
                .ok_or_else(|| CrxError("protobuf terpotong".into()))?;
            self.pos += 1;
            if i == 9 && byte > 1 {
                return err("varint protobuf meluap");
            }
            value |= ((byte & 0x7F) as u64) << (i * 7);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        err("varint protobuf terlalu panjang")
    }

    /// (nomor field, wire type) berikutnya, atau None di akhir buffer.
    fn next_field(&mut self) -> Result<Option<(u64, u64)>, CrxError> {
        if self.pos >= self.buf.len() {
            return Ok(None);
        }
        let tag = self.varint()?;
        let field = tag >> 3;
        let wire = tag & 7;
        if field == 0 {
            return err("nomor field protobuf nol");
        }
        Ok(Some((field, wire)))
    }

    fn bytes(&mut self) -> Result<&'a [u8], CrxError> {
        let len = self.varint()?;
        let len = usize::try_from(len).map_err(|_| CrxError("panjang protobuf meluap".into()))?;
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| CrxError("panjang protobuf meluap".into()))?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or_else(|| CrxError("protobuf terpotong".into()))?;
        self.pos = end;
        Ok(slice)
    }

    fn skip(&mut self, wire: u64) -> Result<(), CrxError> {
        match wire {
            0 => {
                self.varint()?;
            }
            1 => {
                self.pos = self
                    .pos
                    .checked_add(8)
                    .filter(|&p| p <= self.buf.len())
                    .ok_or_else(|| CrxError("protobuf terpotong".into()))?;
            }
            2 => {
                self.bytes()?;
            }
            5 => {
                self.pos = self
                    .pos
                    .checked_add(4)
                    .filter(|&p| p <= self.buf.len())
                    .ok_or_else(|| CrxError("protobuf terpotong".into()))?;
            }
            _ => return err(format!("wire type protobuf {wire} tidak didukung")),
        }
        Ok(())
    }
}

struct RawProof {
    kind: ProofKind,
    public_key: Vec<u8>,
    signature: Vec<u8>,
}

fn parse_proof(kind: ProofKind, buf: &[u8]) -> Result<RawProof, CrxError> {
    let mut reader = ProtoReader::new(buf);
    let mut public_key: Option<Vec<u8>> = None;
    let mut signature: Option<Vec<u8>> = None;
    while let Some((field, wire)) = reader.next_field()? {
        match (field, wire) {
            (1, 2) => {
                if public_key.is_some() {
                    return err("public_key ganda di proof");
                }
                let key = reader.bytes()?;
                if key.is_empty() || key.len() > MAX_PUBLIC_KEY_BYTES {
                    return err("ukuran kunci publik tidak wajar");
                }
                public_key = Some(key.to_vec());
            }
            (2, 2) => {
                if signature.is_some() {
                    return err("signature ganda di proof");
                }
                let sig = reader.bytes()?;
                if sig.is_empty() || sig.len() > MAX_SIGNATURE_BYTES {
                    return err("ukuran tanda tangan tidak wajar");
                }
                signature = Some(sig.to_vec());
            }
            _ => reader.skip(wire)?,
        }
    }
    Ok(RawProof {
        kind,
        public_key: public_key.ok_or_else(|| CrxError("proof tanpa public_key".into()))?,
        signature: signature.ok_or_else(|| CrxError("proof tanpa signature".into()))?,
    })
}

fn parse_header(buf: &[u8]) -> Result<(Vec<RawProof>, Vec<u8>), CrxError> {
    let mut reader = ProtoReader::new(buf);
    let mut proofs = Vec::new();
    let mut signed_header_data: Option<Vec<u8>> = None;
    while let Some((field, wire)) = reader.next_field()? {
        match (field, wire) {
            (2, 2) | (3, 2) => {
                if proofs.len() >= MAX_PROOFS {
                    return err("terlalu banyak proof");
                }
                let kind = if field == 2 {
                    ProofKind::Rsa
                } else {
                    ProofKind::Ecdsa
                };
                proofs.push(parse_proof(kind, reader.bytes()?)?);
            }
            (10000, 2) => {
                if signed_header_data.is_some() {
                    return err("signed_header_data ganda");
                }
                let data = reader.bytes()?;
                if data.len() > 1024 {
                    return err("signed_header_data terlalu besar");
                }
                signed_header_data = Some(data.to_vec());
            }
            _ => reader.skip(wire)?,
        }
    }
    let signed_header_data =
        signed_header_data.ok_or_else(|| CrxError("signed_header_data tidak ada".into()))?;
    if proofs.is_empty() {
        return err("tidak ada proof tanda tangan");
    }
    Ok((proofs, signed_header_data))
}

fn parse_crx_id(signed_header_data: &[u8]) -> Result<[u8; 16], CrxError> {
    let mut reader = ProtoReader::new(signed_header_data);
    let mut crx_id: Option<[u8; 16]> = None;
    while let Some((field, wire)) = reader.next_field()? {
        match (field, wire) {
            (1, 2) => {
                if crx_id.is_some() {
                    return err("crx_id ganda");
                }
                let bytes = reader.bytes()?;
                crx_id = Some(
                    bytes
                        .try_into()
                        .map_err(|_| CrxError("crx_id harus 16 byte".into()))?,
                );
            }
            _ => reader.skip(wire)?,
        }
    }
    crx_id.ok_or_else(|| CrxError("crx_id tidak ada di signed_header_data".into()))
}

// ---------- DER (subset ketat untuk SPKI dan tanda tangan ECDSA) ----------

struct DerReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> DerReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        DerReader { buf, pos: 0 }
    }

    fn is_done(&self) -> bool {
        self.pos == self.buf.len()
    }

    /// Baca satu TLV dengan tag persis; panjang DER definite dan minimal.
    fn tlv(&mut self, tag: u8) -> Result<&'a [u8], CrxError> {
        let actual = *self
            .buf
            .get(self.pos)
            .ok_or_else(|| CrxError("DER terpotong".into()))?;
        if actual != tag {
            return err(format!("tag DER {actual:#04x}, harap {tag:#04x}"));
        }
        self.pos += 1;
        let first_len = *self
            .buf
            .get(self.pos)
            .ok_or_else(|| CrxError("DER terpotong".into()))?;
        self.pos += 1;
        let len = if first_len < 0x80 {
            first_len as usize
        } else {
            let n = (first_len & 0x7F) as usize;
            if n == 0 {
                return err("panjang DER indefinite ditolak");
            }
            if n > 4 {
                return err("panjang DER terlalu besar");
            }
            let bytes = self
                .buf
                .get(self.pos..self.pos + n)
                .ok_or_else(|| CrxError("DER terpotong".into()))?;
            if bytes[0] == 0 {
                return err("panjang DER tidak minimal");
            }
            self.pos += n;
            let mut value = 0usize;
            for &b in bytes {
                value = (value << 8) | b as usize;
            }
            if value < 0x80 {
                return err("panjang DER tidak minimal");
            }
            value
        };
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| CrxError("panjang DER meluap".into()))?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or_else(|| CrxError("DER terpotong".into()))?;
        self.pos = end;
        Ok(slice)
    }

    fn finish(&self) -> Result<(), CrxError> {
        if self.is_done() {
            Ok(())
        } else {
            err("sisa byte di DER")
        }
    }
}

/// INTEGER DER tak bertanda: tolak negatif dan encoding tidak minimal.
fn der_unsigned_int(bytes: &[u8]) -> Result<BigUint, CrxError> {
    if bytes.is_empty() {
        return err("INTEGER DER kosong");
    }
    if bytes[0] & 0x80 != 0 {
        return err("INTEGER DER negatif");
    }
    let body = if bytes[0] == 0 {
        if bytes.len() == 1 {
            return Ok(BigUint::zero());
        }
        if bytes[1] & 0x80 == 0 {
            return err("INTEGER DER tidak minimal");
        }
        &bytes[1..]
    } else {
        bytes
    };
    Ok(BigUint::from_bytes_be(body))
}

enum Spki {
    Rsa {
        modulus: BigUint,
        exponent: BigUint,
        modulus_bytes: usize,
    },
    EcP256 {
        x: BigUint,
        y: BigUint,
    },
}

const OID_RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
const OID_EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const OID_PRIME256V1: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

fn parse_spki(spki: &[u8]) -> Result<Spki, CrxError> {
    let mut outer = DerReader::new(spki);
    let body = outer.tlv(0x30)?;
    outer.finish()?;
    let mut reader = DerReader::new(body);
    let alg = reader.tlv(0x30)?;
    let bit_string = reader.tlv(0x03)?;
    reader.finish()?;
    if bit_string.is_empty() || bit_string[0] != 0 {
        return err("BIT STRING kunci publik tidak sah");
    }
    let key_bytes = &bit_string[1..];

    let mut alg_reader = DerReader::new(alg);
    let oid = alg_reader.tlv(0x06)?;
    if oid == OID_RSA_ENCRYPTION {
        // Parameter wajib NULL atau tidak ada.
        if !alg_reader.is_done() {
            let params = alg_reader.tlv(0x05)?;
            if !params.is_empty() {
                return err("parameter RSA bukan NULL");
            }
            alg_reader.finish()?;
        }
        let mut key_reader = DerReader::new(key_bytes);
        let rsa_body = key_reader.tlv(0x30)?;
        key_reader.finish()?;
        let mut rsa_reader = DerReader::new(rsa_body);
        let modulus = der_unsigned_int(rsa_reader.tlv(0x02)?)?;
        let exponent = der_unsigned_int(rsa_reader.tlv(0x02)?)?;
        rsa_reader.finish()?;
        let bits = modulus.bit_len();
        if !(2048..=4096).contains(&bits) {
            return err(format!("modulus RSA {bits} bit di luar 2048-4096"));
        }
        if !modulus.is_odd() {
            return err("modulus RSA genap");
        }
        if exponent < BigUint::from_u64(3) || !exponent.is_odd() || exponent.bit_len() > 33 {
            return err("eksponen RSA tidak wajar");
        }
        Ok(Spki::Rsa {
            modulus_bytes: bits.div_ceil(8),
            modulus,
            exponent,
        })
    } else if oid == OID_EC_PUBLIC_KEY {
        let curve_oid = alg_reader.tlv(0x06)?;
        alg_reader.finish()?;
        if curve_oid != OID_PRIME256V1 {
            return err("kurva EC bukan P-256");
        }
        if key_bytes.len() != 65 || key_bytes[0] != 0x04 {
            return err("titik EC bukan uncompressed P-256");
        }
        let x = BigUint::from_bytes_be(&key_bytes[1..33]);
        let y = BigUint::from_bytes_be(&key_bytes[33..65]);
        ec_validate_point(&x, &y)?;
        Ok(Spki::EcP256 { x, y })
    } else {
        err("algoritma kunci publik tidak dikenal")
    }
}

// ---------- RSA PKCS#1 v1.5 SHA-256 ----------

/// DigestInfo SHA-256 (prefix DER sebelum hash 32 byte).
const SHA256_DIGEST_INFO_PREFIX: &[u8] = &[
    0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05,
    0x00, 0x04, 0x20,
];

fn verify_rsa(
    modulus: &BigUint,
    exponent: &BigUint,
    modulus_bytes: usize,
    signature: &[u8],
    digest: &[u8; 32],
) -> Result<(), CrxError> {
    if signature.len() != modulus_bytes {
        return err("panjang tanda tangan RSA tidak sama dengan modulus");
    }
    let sig_int = BigUint::from_bytes_be(signature);
    if sig_int >= *modulus {
        return err("tanda tangan RSA >= modulus");
    }
    let ctx = MontCtx::new(modulus.clone()).ok_or_else(|| CrxError("modulus RSA sah?".into()))?;
    let recovered = ctx
        .pow(&sig_int, exponent)
        .to_bytes_be(modulus_bytes)
        .ok_or_else(|| CrxError("hasil RSA tidak muat".into()))?;
    // Bangun EM yang diharapkan dan bandingkan utuh.
    let digest_info_len = SHA256_DIGEST_INFO_PREFIX.len() + 32;
    if modulus_bytes < digest_info_len + 11 {
        return err("modulus RSA terlalu kecil untuk PKCS#1 v1.5 SHA-256");
    }
    let mut expected = vec![0u8; modulus_bytes];
    expected[1] = 0x01;
    let ps_end = modulus_bytes - digest_info_len - 1;
    for b in &mut expected[2..ps_end] {
        *b = 0xFF;
    }
    expected[ps_end] = 0x00;
    expected[ps_end + 1..ps_end + 1 + SHA256_DIGEST_INFO_PREFIX.len()]
        .copy_from_slice(SHA256_DIGEST_INFO_PREFIX);
    expected[modulus_bytes - 32..].copy_from_slice(digest);
    let mut diff = 0u8;
    for (a, b) in recovered.iter().zip(expected.iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return err("tanda tangan RSA tidak sah");
    }
    Ok(())
}

// ---------- ECDSA P-256 SHA-256 ----------

fn p256_p() -> BigUint {
    BigUint::from_bytes_be(&[
        0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff,
    ])
}

fn p256_b() -> BigUint {
    BigUint::from_bytes_be(&[
        0x5a, 0xc6, 0x35, 0xd8, 0xaa, 0x3a, 0x93, 0xe7, 0xb3, 0xeb, 0xbd, 0x55, 0x76, 0x98, 0x86,
        0xbc, 0x65, 0x1d, 0x06, 0xb0, 0xcc, 0x53, 0xb0, 0xf6, 0x3b, 0xce, 0x3c, 0x3e, 0x27, 0xd2,
        0x60, 0x4b,
    ])
}

fn p256_g() -> (BigUint, BigUint) {
    (
        BigUint::from_bytes_be(&[
            0x6b, 0x17, 0xd1, 0xf2, 0xe1, 0x2c, 0x42, 0x47, 0xf8, 0xbc, 0xe6, 0xe5, 0x63, 0xa4,
            0x40, 0xf2, 0x77, 0x03, 0x7d, 0x81, 0x2d, 0xeb, 0x33, 0xa0, 0xf4, 0xa1, 0x39, 0x45,
            0xd8, 0x98, 0xc2, 0x96,
        ]),
        BigUint::from_bytes_be(&[
            0x4f, 0xe3, 0x42, 0xe2, 0xfe, 0x1a, 0x7f, 0x9b, 0x8e, 0xe7, 0xeb, 0x4a, 0x7c, 0x0f,
            0x9e, 0x16, 0x2b, 0xce, 0x33, 0x57, 0x6b, 0x31, 0x5e, 0xce, 0xcb, 0xb6, 0x40, 0x68,
            0x37, 0xbf, 0x51, 0xf5,
        ]),
    )
}

fn p256_n() -> BigUint {
    BigUint::from_bytes_be(&[
        0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63,
        0x25, 0x51,
    ])
}

/// Aritmetika lapangan P-256 dalam representasi Montgomery.
struct Field {
    ctx: MontCtx,
    p: BigUint,
}

impl Field {
    fn new() -> Field {
        let p = p256_p();
        Field {
            ctx: MontCtx::new(p.clone()).expect("p ganjil"),
            p,
        }
    }

    fn to(&self, x: &BigUint) -> BigUint {
        self.ctx.to_mont(x)
    }

    fn from(&self, x: &BigUint) -> BigUint {
        self.ctx.from_mont(x)
    }

    fn add(&self, a: &BigUint, b: &BigUint) -> BigUint {
        let sum = a.add(b);
        if sum >= self.p {
            sum.checked_sub(&self.p).expect("sum >= p")
        } else {
            sum
        }
    }

    fn sub(&self, a: &BigUint, b: &BigUint) -> BigUint {
        if a >= b {
            a.checked_sub(b).expect("a >= b")
        } else {
            a.add(&self.p).checked_sub(b).expect("a+p >= b")
        }
    }

    fn mul(&self, a: &BigUint, b: &BigUint) -> BigUint {
        self.ctx.mul(a, b)
    }

    fn mul_small(&self, a: &BigUint, k: u64) -> BigUint {
        // k kecil (2,3,4,8): penjumlahan berulang lebih sederhana.
        let mut out = BigUint::zero();
        for _ in 0..k {
            out = self.add(&out, a);
        }
        out
    }

    fn inv(&self, a: &BigUint) -> BigUint {
        let exp = self.p.checked_sub(&BigUint::from_u64(2)).expect("p > 2");
        self.ctx.pow_mont(a, &exp)
    }
}

/// Titik Jacobian (X, Y, Z) representasi Montgomery; Z=0 = tak hingga.
#[derive(Clone)]
struct Jacobian {
    x: BigUint,
    y: BigUint,
    z: BigUint,
}

impl Jacobian {
    fn infinity() -> Jacobian {
        Jacobian {
            x: BigUint::zero(),
            y: BigUint::one(),
            z: BigUint::zero(),
        }
    }

    fn is_infinity(&self) -> bool {
        self.z.is_zero()
    }
}

fn ec_double(f: &Field, p: &Jacobian) -> Jacobian {
    if p.is_infinity() || p.y.is_zero() {
        return Jacobian::infinity();
    }
    // Rumus a=-3: delta=Z^2, gamma=Y^2, beta=X*gamma,
    // alpha=3*(X-delta)*(X+delta)
    let delta = f.mul(&p.z, &p.z);
    let gamma = f.mul(&p.y, &p.y);
    let beta = f.mul(&p.x, &gamma);
    let alpha = f.mul_small(&f.mul(&f.sub(&p.x, &delta), &f.add(&p.x, &delta)), 3);
    let x3 = f.sub(&f.mul(&alpha, &alpha), &f.mul_small(&beta, 8));
    let z3 = f.sub(
        &f.sub(&f.mul(&f.add(&p.y, &p.z), &f.add(&p.y, &p.z)), &gamma),
        &delta,
    );
    let y3 = f.sub(
        &f.mul(&alpha, &f.sub(&f.mul_small(&beta, 4), &x3)),
        &f.mul_small(&f.mul(&gamma, &gamma), 8),
    );
    Jacobian {
        x: x3,
        y: y3,
        z: z3,
    }
}

fn ec_add(f: &Field, p: &Jacobian, q: &Jacobian) -> Jacobian {
    if p.is_infinity() {
        return q.clone();
    }
    if q.is_infinity() {
        return p.clone();
    }
    let z1z1 = f.mul(&p.z, &p.z);
    let z2z2 = f.mul(&q.z, &q.z);
    let u1 = f.mul(&p.x, &z2z2);
    let u2 = f.mul(&q.x, &z1z1);
    let s1 = f.mul(&f.mul(&p.y, &q.z), &z2z2);
    let s2 = f.mul(&f.mul(&q.y, &p.z), &z1z1);
    if u1 == u2 {
        if s1 != s2 {
            return Jacobian::infinity();
        }
        return ec_double(f, p);
    }
    let h = f.sub(&u2, &u1);
    let two_h = f.mul_small(&h, 2);
    let i = f.mul(&two_h, &two_h);
    let j = f.mul(&h, &i);
    let r = f.mul_small(&f.sub(&s2, &s1), 2);
    let v = f.mul(&u1, &i);
    let x3 = f.sub(&f.sub(&f.mul(&r, &r), &j), &f.mul_small(&v, 2));
    let y3 = f.sub(
        &f.mul(&r, &f.sub(&v, &x3)),
        &f.mul_small(&f.mul(&s1, &j), 2),
    );
    let z_sum = f.add(&p.z, &q.z);
    let z3 = f.mul(&f.sub(&f.sub(&f.mul(&z_sum, &z_sum), &z1z1), &z2z2), &h);
    Jacobian {
        x: x3,
        y: y3,
        z: z3,
    }
}

fn ec_scalar_mul(f: &Field, k: &BigUint, affine_x: &BigUint, affine_y: &BigUint) -> Jacobian {
    let point = Jacobian {
        x: f.to(affine_x),
        y: f.to(affine_y),
        z: f.to(&BigUint::one()),
    };
    let mut result = Jacobian::infinity();
    for i in (0..k.bit_len()).rev() {
        result = ec_double(f, &result);
        if k.bit(i) {
            result = ec_add(f, &result, &point);
        }
    }
    result
}

fn ec_to_affine(f: &Field, p: &Jacobian) -> Option<(BigUint, BigUint)> {
    if p.is_infinity() {
        return None;
    }
    let z_inv = f.inv(&p.z);
    let z_inv2 = f.mul(&z_inv, &z_inv);
    let z_inv3 = f.mul(&z_inv2, &z_inv);
    Some((f.from(&f.mul(&p.x, &z_inv2)), f.from(&f.mul(&p.y, &z_inv3))))
}

fn ec_validate_point(x: &BigUint, y: &BigUint) -> Result<(), CrxError> {
    let f = Field::new();
    if *x >= f.p || *y >= f.p {
        return err("koordinat EC di luar lapangan");
    }
    // y^2 ?= x^3 - 3x + b (mod p)
    let xm = f.to(x);
    let ym = f.to(y);
    let lhs = f.mul(&ym, &ym);
    let rhs = f.add(
        &f.sub(&f.mul(&f.mul(&xm, &xm), &xm), &f.mul_small(&xm, 3)),
        &f.to(&p256_b()),
    );
    if lhs != rhs {
        return err("titik EC tidak di kurva P-256");
    }
    Ok(())
}

fn parse_ecdsa_signature(signature: &[u8]) -> Result<(BigUint, BigUint), CrxError> {
    if signature.len() == 64 {
        // Bentuk mentah r||s.
        return Ok((
            BigUint::from_bytes_be(&signature[..32]),
            BigUint::from_bytes_be(&signature[32..]),
        ));
    }
    let mut outer = DerReader::new(signature);
    let body = outer.tlv(0x30)?;
    outer.finish()?;
    let mut reader = DerReader::new(body);
    let r = der_unsigned_int(reader.tlv(0x02)?)?;
    let s = der_unsigned_int(reader.tlv(0x02)?)?;
    reader.finish()?;
    Ok((r, s))
}

fn verify_ecdsa(
    qx: &BigUint,
    qy: &BigUint,
    signature: &[u8],
    digest: &[u8; 32],
) -> Result<(), CrxError> {
    let (r, s) = parse_ecdsa_signature(signature)?;
    let n = p256_n();
    if r.is_zero() || r >= n || s.is_zero() || s >= n {
        return err("r/s ECDSA di luar [1, n-1]");
    }
    let scalar_ctx = MontCtx::new(n.clone()).expect("n ganjil");
    let w = scalar_ctx.inv_prime(&s);
    let z = BigUint::from_bytes_be(digest).rem(&n);
    let u1 = z.mul(&w).rem(&n);
    let u2 = r.mul(&w).rem(&n);
    let f = Field::new();
    let (gx, gy) = p256_g();
    let p1 = ec_scalar_mul(&f, &u1, &gx, &gy);
    let p2 = ec_scalar_mul(&f, &u2, qx, qy);
    let sum = ec_add(&f, &p1, &p2);
    let (x, _y) =
        ec_to_affine(&f, &sum).ok_or_else(|| CrxError("hasil ECDSA titik tak hingga".into()))?;
    if x.rem(&n) != r {
        return err("tanda tangan ECDSA tidak sah");
    }
    Ok(())
}

// ---------- Base64 (field key manifest) ----------

fn base64_decode(text: &str) -> Result<Vec<u8>, CrxError> {
    fn value(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let cleaned: Vec<u8> = text
        .bytes()
        .filter(|c| !matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
        .collect();
    if cleaned.is_empty() || cleaned.len() % 4 == 1 {
        return err("base64 kunci manifest tidak sah");
    }
    let mut out = Vec::with_capacity(cleaned.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut acc_bits = 0u32;
    let mut padding = 0usize;
    for (i, &c) in cleaned.iter().enumerate() {
        if c == b'=' {
            padding += 1;
            if padding > 2 || i < cleaned.len().saturating_sub(2) {
                return err("padding base64 tidak sah");
            }
            continue;
        }
        if padding > 0 {
            return err("data sesudah padding base64");
        }
        let v = value(c).ok_or_else(|| CrxError("karakter base64 tidak sah".into()))?;
        acc = (acc << 6) | v;
        acc_bits += 6;
        if acc_bits >= 8 {
            acc_bits -= 8;
            out.push((acc >> acc_bits) as u8);
        }
    }
    Ok(out)
}

// ---------- API utama ----------

/// Verifikasi berkas CRX3 utuh: header, tanda tangan, identitas, ZIP aman,
/// dan manifest. Mengembalikan ekstensi siap pasang (belum ditulis ke disk;
/// penulisan adalah tugas platform dan wajib memakai `files[].path` yang
/// sudah tervalidasi di sini).
///
/// `expected_id`: bila `Some`, ID ekstensi terverifikasi wajib persis sama
/// dengan nilai itu — paket bertanda tangan sah tetapi milik ekstensi lain
/// (substitusi saat unduh/pasang ulang) ditolak sebelum ZIP dibongkar.
/// `None` hanya untuk pemakaian yang memang belum tahu ID yang diharapkan
/// (mis. inspeksi berkas pilihan pengguna), bukan untuk jalur pasang/update.
pub fn verify_crx(bytes: &[u8], expected_id: Option<&str>) -> Result<CrxExtension, CrxError> {
    if let Some(expected) = expected_id {
        if !valid_extension_id(expected) {
            return err(format!(
                "ID ekstensi yang diharapkan tidak sah: {expected:?}"
            ));
        }
    }
    if bytes.len() > MAX_CRX_BYTES {
        return err(format!("berkas CRX melebihi {MAX_CRX_BYTES} byte"));
    }
    if bytes.len() < 12 || &bytes[..4] != b"Cr24" {
        return err("magic bukan Cr24");
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().expect("4 byte"));
    if version != 3 {
        return err(format!("versi CRX {version}, hanya 3 yang didukung"));
    }
    let header_len = u32::from_le_bytes(bytes[8..12].try_into().expect("4 byte")) as usize;
    if header_len > MAX_HEADER_BYTES {
        return err("header CRX terlalu besar");
    }
    let header_end = 12usize
        .checked_add(header_len)
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| CrxError("header CRX terpotong".into()))?;
    let (raw_proofs, signed_header_data) = parse_header(&bytes[12..header_end])?;
    let crx_id = parse_crx_id(&signed_header_data)?;
    let payload = &bytes[header_end..];
    if payload.is_empty() {
        return err("payload ZIP kosong");
    }

    // Hash data yang ditandatangani persis seperti spesifikasi CRX3.
    let mut hasher = Sha256::new();
    hasher.update(b"CRX3 SignedData\0");
    hasher.update(&(signed_header_data.len() as u32).to_le_bytes());
    hasher.update(&signed_header_data);
    hasher.update(payload);
    let digest = hasher.finalize();

    let mut proofs = Vec::with_capacity(raw_proofs.len());
    let mut seen_keys: Vec<&[u8]> = Vec::new();
    let mut identity_found = false;
    for proof in &raw_proofs {
        if seen_keys.contains(&proof.public_key.as_slice()) {
            return err("kunci publik proof duplikat");
        }
        seen_keys.push(&proof.public_key);
        match (proof.kind, parse_spki(&proof.public_key)?) {
            (
                ProofKind::Rsa,
                Spki::Rsa {
                    modulus,
                    exponent,
                    modulus_bytes,
                },
            ) => verify_rsa(
                &modulus,
                &exponent,
                modulus_bytes,
                &proof.signature,
                &digest,
            )?,
            (ProofKind::Ecdsa, Spki::EcP256 { x, y }) => {
                verify_ecdsa(&x, &y, &proof.signature, &digest)?
            }
            _ => return err("jenis proof tidak cocok dengan algoritma kunci publik"),
        }
        let key_hash = sha256(&proof.public_key);
        let matches = key_hash[..16] == crx_id;
        identity_found |= matches;
        proofs.push(VerifiedProof {
            kind: proof.kind,
            extension_id: extension_id_from_public_key(&proof.public_key),
            matches_crx_id: matches,
        });
    }
    if !identity_found {
        return err("tidak ada kunci publik yang cocok dengan crx_id (kunci salah?)");
    }
    let id = id_from_crx_id(&crx_id);
    if let Some(expected) = expected_id {
        if id != expected {
            return err(format!(
                "ID ekstensi {id} tidak cocok dengan ID yang diharapkan {expected} (substitusi paket?)"
            ));
        }
    }

    let files = unpack_zip(payload)?;
    let total_unpacked_bytes = files.iter().map(|f| f.data.len() as u64).sum();
    let manifest_entry = files
        .iter()
        .find(|f| !f.is_dir && f.path == "manifest.json")
        .ok_or_else(|| CrxError("manifest.json tidak ada di akar ZIP".into()))?;
    if manifest_entry.data.len() > MAX_MANIFEST_BYTES {
        return err("manifest.json terlalu besar");
    }
    let manifest_text = std::str::from_utf8(&manifest_entry.data)
        .map_err(|_| CrxError("manifest.json bukan UTF-8".into()))?;
    let manifest = parse_manifest(manifest_text).map_err(CrxError)?;

    // Field key manifest (bila ada) wajib menunjuk identitas yang sama.
    if manifest.key_present {
        let parsed = crate::json::parse(manifest_text).map_err(CrxError)?;
        let key_b64 = parsed
            .get("key")
            .and_then(Json::as_str)
            .ok_or_else(|| CrxError("field key manifest bukan string".into()))?;
        let key_der = base64_decode(key_b64)?;
        if extension_id_from_public_key(&key_der) != id {
            return err("field key manifest tidak cocok dengan crx_id");
        }
    }

    Ok(CrxExtension {
        id,
        manifest,
        files,
        proofs,
        total_unpacked_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension::{permission_report, valid_extension_id};
    use crate::zip::test_support::{build_zip, hex_decode, EntrySpec};

    // Fixture eksternal: CRX3 utuh dibuat dengan Python (protobuf manual +
    // zipfile) dan ditandatangani OpenSSL, bukan oleh kode di crate ini.
    // Manifest: "Ekstensi Uji Ompong" 2.3.1, izin storage+tabs+host contoh.id.
    const RSA_CRX_HEX: &str = "43723234030000004502000012ac040aa60230820122300d06092a864886f70d01010105000382010f003082010a0282010100b1770a3c97784095b3cb31bbe4691aa5db4512e23fe428a49f213d21b5f58be2e9f8f9555a8b16234195968c35461d936604ce0ad6ab29c7f16c3b7772bc424be2df4e319882094ab4dc5bae5277b0e887438c0a498b489c7f5e9e4d6f9aa8c159aa14508edc6d3711df7736c1397d48cec069b180b7cc19ee5676c3db65c94258eaa447b5773f769dbcdc27536465e62b191f69f3d81bcf1e1d409223ea0539150fdba7fc03a58e1fe529f98de5bb7453868e9078d380a731139b76361aa4baecdbd84ba9fd68ec75089b0fd6edd6fbe323cb66208e63964e77a7e54e48a15d98ddef829919f5ca9e346289fb09c448efcc070584e39b67f22e432ba2431eb50203010001128002482b1efbc3e416da926e0d0593d963bedf731f0486994d95be233d9f39197599c7978a1b055f5b1c93d7c24bc229207578e04ea8d378b51eac991b4665674d4d954374954028cf04057d5f75e30604d0c9df53dfce314ff701cbab0c8698500ecb1cab71cb23135f1849ace61adf7683f803cb1c7f775791d0a1f2c152b9d9b2f7a8c346724defd3220bde558ad8dd9d266bf5268931e4dd683cf057e8bd07331300b9eade78892af5c3a24fa31fca375ea34ff46a329978dcd01c761b8255da8860a26bb3308f15b7377dc5ff805a4858c597191108bab4f6fc4b0ea95b6568a59cf73a7503d9a0a0c298c49272d6cb1223e21bf525cb65af57e3d946ac8a2d82f104120a10c3eb2b399227fe30409f3ed8e8047e56504b030414000000080068a4965d68684338750000009b0000000d0000006d616e69666573742e6a736f6e5d8bb10ec2300c057f25f288aa44d0ad3b331313aaaa504c6350ec28b65810ff4e3221b13dddbb7b03c78c3039383ed59095dcf941ee948bf0068383175625e16e1cfce8f79de5c87447b5e5778e0d17ac99b4036de4026a52e386bdb0785598db48d2b27f3199159d4258854d92a75bd8c1fcf902504b030414000000080068a4965d42331f522500000030020000060000006170702e6a734bcecf2bcecf49d5cbc94fd750ca48ccc957c8cf2dc8cf4b57d2b4e64a1e951b9543930300504b0102140314000000080068a4965d68684338750000009b0000000d00000000000000000000008001000000006d616e69666573742e6a736f6e504b0102140314000000080068a4965d42331f5225000000300200000600000000000000000000008001a00000006170702e6a73504b050600000000020002006f000000e90000000000";
    const RSA_CRX_ID: &str = "mdolcldjjcchpodaeajpdonioiaehofg";
    const ECDSA_CRX_HEX: &str = "4372323403000000bf0000001aa6010a5b3059301306072a8648ce3d020106082a8648ce3d03010703420004b7099591c605841823822829798de7e14119488c1f4f0f9300fe26039b007ae4b3408230842a208d89f0e7a2b1e4d4fa51d1d04658c9fee90dac4af52cad4507124730450220060525be01a8f30bdeb3722e4c62727c2633a6b849ae62977ce6459bf3d33a450221008b81a3d3f371a8474b5ab4bb61686edd8e9a44c61d26bcd58feb89c5bd42485782f104120a10f0e2c42d762d4c443f40cebbeb6c63f8504b030414000000080068a4965d68684338750000009b0000000d0000006d616e69666573742e6a736f6e5d8bb10ec2300c057f25f288aa44d0ad3b331313aaaa504c6350ec28b65810ff4e3221b13dddbb7b03c78c3039383ed59095dcf941ee948bf0068383175625e16e1cfce8f79de5c87447b5e5778e0d17ac99b4036de4026a52e386bdb0785598db48d2b27f3199159d4258854d92a75bd8c1fcf902504b030414000000080068a4965d42331f522500000030020000060000006170702e6a734bcecf2bcecf49d5cbc94fd750ca48ccc957c8cf2dc8cf4b57d2b4e64a1e951b9543930300504b0102140314000000080068a4965d68684338750000009b0000000d00000000000000000000008001000000006d616e69666573742e6a736f6e504b0102140314000000080068a4965d42331f5225000000300200000600000000000000000000008001a00000006170702e6a73504b050600000000020002006f000000e90000000000";
    const ECDSA_CRX_ID: &str = "paocmecnhgcnemeedpeamollolgmgdpi";
    // Kunci publik + tanda tangan OpenSSL atas pesan KAT di bawah.
    const RSA_SPKI_HEX: &str = "30820122300d06092a864886f70d01010105000382010f003082010a0282010100b1770a3c97784095b3cb31bbe4691aa5db4512e23fe428a49f213d21b5f58be2e9f8f9555a8b16234195968c35461d936604ce0ad6ab29c7f16c3b7772bc424be2df4e319882094ab4dc5bae5277b0e887438c0a498b489c7f5e9e4d6f9aa8c159aa14508edc6d3711df7736c1397d48cec069b180b7cc19ee5676c3db65c94258eaa447b5773f769dbcdc27536465e62b191f69f3d81bcf1e1d409223ea0539150fdba7fc03a58e1fe529f98de5bb7453868e9078d380a731139b76361aa4baecdbd84ba9fd68ec75089b0fd6edd6fbe323cb66208e63964e77a7e54e48a15d98ddef829919f5ca9e346289fb09c448efcc070584e39b67f22e432ba2431eb50203010001";
    const RSA_SIG_HEX: &str = "51fa72b3559bf2853fa70b1fdc8aedfc097e4874d2c02bd74f177a18b8282aa4974bf24eb9c3066f27b9efd46e4f4e9a4c4100a84cbf1d379671ae72d05a434aa0b8035c027c115f7d2b27e47037ba63bf1cdac72ea727c2c6fec41f946ae451b093f4a900615a5408dcbf89df6b222e9f5824d5a8c07eb7f80355a288e2cc747c5195abcf1f4df3ccdb5d8792040ab8438e2c74ac2d397d1b768657fdae9cd294fad8cd3fd10d264b7a4341684bea4ec8747f7f7ea9932d015b773987c1298fa5581f67f85cd65bc131e2a02522ea7d8b6125c19126ebf2f0bbf59d765ab55ebfe87819632806b03fafe1e1a4c2f9f1167542d54fe6c747b45a05ca9e6abfb2";
    const EC_SPKI_HEX: &str = "3059301306072a8648ce3d020106082a8648ce3d03010703420004b7099591c605841823822829798de7e14119488c1f4f0f9300fe26039b007ae4b3408230842a208d89f0e7a2b1e4d4fa51d1d04658c9fee90dac4af52cad4507";
    const EC_SIG_HEX: &str = "30460221008da3c561b3f7677265219a1ca048e828666a289624ddac8bcc7085776d828c43022100d899f4e568b651fdeeb60cc2b86935bc2d1b347d75319784927c44740e1adc5f";
    const RSA2_SPKI_HEX: &str = "30820122300d06092a864886f70d01010105000382010f003082010a0282010100c9f5c421add6f6cd985efea723f2725fd60e8bfb84faf455f89b4819798aba89a3e57d6a93b1e633824582bfc2d22d459f61983e2ccef413cea687622274296f474ade3b0b6df40eafc6851b0f0b21e66e481f7e2719804f189385039a15c9d3d8ddff25eeaa1949eb896d34a9c1c71393e2880073904b500438e0bb1075570b560e1d92bd2b94cdf82d3ea0309285177af108facdcab11f7a4383b4c6a5efb1f2a370368f61f2c93f0588635f1f3c7917b8f53d75b273cb90ea1740c979b8a1f639ede1822eb65fe4ef759a2529b5bd7b8bdecc04a1706b6b9835d6ae51abbb914bacdbb71349e9e792c18dab1c50b290e08ac76f66a1fac8e77dbef73052e30203010001";
    const RSA_SPKI_B64: &str = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAsXcKPJd4QJWzyzG75GkapdtFEuI/5CiknyE9IbX1i+Lp+PlVWosWI0GVlow1Rh2TZgTOCtarKcfxbDt3crxCS+LfTjGYgglKtNxbrlJ3sOiHQ4wKSYtInH9enk1vmqjBWaoUUI7cbTcR33c2wTl9SM7AabGAt8wZ7lZ2w9tlyUJY6qRHtXc/dp283CdTZGXmKxkfafPYG88eHUCSI+oFORUP26f8A6WOH+Up+Y3lu3RTho6QeNOApzETm3Y2GqS67NvYS6n9aOx1CJsP1u3W++Mjy2YgjmOWTnen5U5IoV2Y3e+CmRn1yp40Yon7CcRI78wHBYTjm2fyLkMrokMetQIDAQAB";
    // Eksponen privat kunci RSA UJI SEKALI PAKAI di atas, hanya untuk membuat
    // fixture tanda tangan di tes. Bukan rahasia produksi; jangan dipakai
    // untuk menandatangani apa pun di luar tes ini.
    const RSA_TEST_D_HEX: &str = "161ce2a77d2a41f09ac2d1737ba3c5c06feb91f84e2f6f09b5930de1284c01e912f01a9abcef02cc542ceb0c3fcbce534d0d8137b985acc2ef68109add8441708a42faa529bf33a032f16d9d1c4532192f584682b64f9c35ca95d97cdafb61ac175b9eda10e067881ffa8134cf41361abf39c63c6a1bbcdb68518422a5dbc4dc2c948ff2c660c997b5290c1efb33db2e082d0e7b77d71b48672bf3f1b23da71c725b0bf20b32284cdfb7f62a02b549e0669e667d0a747399e157d7ac810e3bf58dfaa5a0aa29c85bd16a4cacecafe3ed5cb8033ca9bb91c697c37daf91d9da0efff3445fb107c6c813b20ed3e71eb7ce85b2bf478b21cb006dec598257dfbb4b";
    const KAT_MESSAGE: &[u8] = b"Ompong CRX3 known answer test message";

    fn manifest_json() -> Vec<u8> {
        br#"{"name":"Contoh","version":"1.0","manifest_version":3,"permissions":["storage"]}"#
            .to_vec()
    }

    fn good_payload() -> Vec<u8> {
        build_zip(&[
            EntrySpec::stored("manifest.json", &manifest_json()),
            EntrySpec::stored("app.js", b"console.log(1);"),
        ])
    }

    // --- pembangun fixture protobuf ---
    fn varint(mut n: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let b = (n & 0x7F) as u8;
            n >>= 7;
            if n == 0 {
                out.push(b);
                return out;
            }
            out.push(b | 0x80);
        }
    }

    fn proto_field(number: u64, data: &[u8]) -> Vec<u8> {
        let mut out = varint((number << 3) | 2);
        out.extend(varint(data.len() as u64));
        out.extend_from_slice(data);
        out
    }

    fn signed_header_data(crx_id: &[u8]) -> Vec<u8> {
        proto_field(1, crx_id)
    }

    fn digest_for(signed: &[u8], payload: &[u8]) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"CRX3 SignedData\0");
        h.update(&(signed.len() as u32).to_le_bytes());
        h.update(signed);
        h.update(payload);
        h.finalize()
    }

    fn assemble(
        proofs: &[(ProofKind, Vec<u8>, Vec<u8>)],
        signed: &[u8],
        payload: &[u8],
    ) -> Vec<u8> {
        let mut header = Vec::new();
        for (kind, spki, sig) in proofs {
            let mut proof = proto_field(1, spki);
            proof.extend(proto_field(2, sig));
            header.extend(proto_field(
                match kind {
                    ProofKind::Rsa => 2,
                    ProofKind::Ecdsa => 3,
                },
                &proof,
            ));
        }
        header.extend(proto_field(10000, signed));
        let mut out = b"Cr24".to_vec();
        out.extend(3u32.to_le_bytes());
        out.extend((header.len() as u32).to_le_bytes());
        out.extend(header);
        out.extend_from_slice(payload);
        out
    }

    fn rsa_sign(digest: &[u8; 32]) -> Vec<u8> {
        // Tanda tangan PKCS#1 v1.5 dengan kunci uji (lihat peringatan di atas).
        let spki = hex_decode(RSA_SPKI_HEX);
        let (modulus, modulus_bytes) = match parse_spki(&spki).unwrap() {
            Spki::Rsa {
                modulus,
                modulus_bytes,
                ..
            } => (modulus, modulus_bytes),
            _ => panic!("spki rsa"),
        };
        let digest_info_len = SHA256_DIGEST_INFO_PREFIX.len() + 32;
        let mut em = vec![0u8; modulus_bytes];
        em[1] = 0x01;
        let ps_end = modulus_bytes - digest_info_len - 1;
        for b in &mut em[2..ps_end] {
            *b = 0xFF;
        }
        em[ps_end + 1..ps_end + 1 + SHA256_DIGEST_INFO_PREFIX.len()]
            .copy_from_slice(SHA256_DIGEST_INFO_PREFIX);
        em[modulus_bytes - 32..].copy_from_slice(digest);
        let d = BigUint::from_bytes_be(&hex_decode(RSA_TEST_D_HEX));
        let ctx = MontCtx::new(modulus).unwrap();
        ctx.pow(&BigUint::from_bytes_be(&em), &d)
            .to_bytes_be(modulus_bytes)
            .unwrap()
    }

    fn rsa_crx(payload: &[u8], crx_id: &[u8]) -> Vec<u8> {
        let spki = hex_decode(RSA_SPKI_HEX);
        let signed = signed_header_data(crx_id);
        let sig = rsa_sign(&digest_for(&signed, payload));
        assemble(&[(ProofKind::Rsa, spki, sig)], &signed, payload)
    }

    fn rsa_crx_id() -> Vec<u8> {
        sha256(&hex_decode(RSA_SPKI_HEX))[..16].to_vec()
    }

    // --- ECDSA fixture: skalar uji tetap, tanda tangan dibuat di tes ---
    fn ec_test_key() -> (BigUint, Vec<u8>) {
        let n = p256_n();
        let d = BigUint::from_bytes_be(&sha256(b"ompong-ecdsa-test-key"))
            .rem(&n.checked_sub(&BigUint::one()).unwrap())
            .add(&BigUint::one());
        let f = Field::new();
        let (gx, gy) = p256_g();
        let q = ec_to_affine(&f, &ec_scalar_mul(&f, &d, &gx, &gy)).unwrap();
        let mut spki = hex_decode("3059301306072a8648ce3d020106082a8648ce3d03010703420004");
        spki.extend(q.0.to_bytes_be(32).unwrap());
        spki.extend(q.1.to_bytes_be(32).unwrap());
        (d, spki)
    }

    fn der_int(x: &BigUint) -> Vec<u8> {
        let mut body = x.to_bytes_be(32).unwrap();
        while body.len() > 1 && body[0] == 0 && body[1] & 0x80 == 0 {
            body.remove(0);
        }
        if body[0] & 0x80 != 0 {
            body.insert(0, 0);
        }
        let mut out = vec![0x02, body.len() as u8];
        out.extend(body);
        out
    }

    fn ecdsa_sign(d: &BigUint, digest: &[u8; 32]) -> Vec<u8> {
        let n = p256_n();
        let mut seed = d.to_bytes_be(32).unwrap();
        seed.extend_from_slice(digest);
        let k = BigUint::from_bytes_be(&sha256(&seed))
            .rem(&n.checked_sub(&BigUint::one()).unwrap())
            .add(&BigUint::one());
        let f = Field::new();
        let (gx, gy) = p256_g();
        let point = ec_to_affine(&f, &ec_scalar_mul(&f, &k, &gx, &gy)).unwrap();
        let r = point.0.rem(&n);
        let z = BigUint::from_bytes_be(digest).rem(&n);
        let ctx = MontCtx::new(n.clone()).unwrap();
        let s = ctx.inv_prime(&k).mul(&z.add(&r.mul(d)).rem(&n)).rem(&n);
        let mut body = der_int(&r);
        body.extend(der_int(&s));
        let mut out = vec![0x30, body.len() as u8];
        out.extend(body);
        out
    }

    #[test]
    fn kat_openssl_rsa_and_ecdsa() {
        let digest = sha256(KAT_MESSAGE);
        match parse_spki(&hex_decode(RSA_SPKI_HEX)).unwrap() {
            Spki::Rsa {
                modulus,
                exponent,
                modulus_bytes,
            } => {
                verify_rsa(
                    &modulus,
                    &exponent,
                    modulus_bytes,
                    &hex_decode(RSA_SIG_HEX),
                    &digest,
                )
                .unwrap();
                // Digest lain (tamper pesan) ditolak.
                assert!(verify_rsa(
                    &modulus,
                    &exponent,
                    modulus_bytes,
                    &hex_decode(RSA_SIG_HEX),
                    &sha256(b"pesan lain"),
                )
                .is_err());
            }
            _ => panic!("spki rsa"),
        }
        match parse_spki(&hex_decode(EC_SPKI_HEX)).unwrap() {
            Spki::EcP256 { x, y } => {
                verify_ecdsa(&x, &y, &hex_decode(EC_SIG_HEX), &digest).unwrap();
                assert!(verify_ecdsa(&x, &y, &hex_decode(EC_SIG_HEX), &sha256(b"lain")).is_err());
                // Bentuk mentah r||s dari tanda tangan DER yang sama diterima.
                let (r, s) = parse_ecdsa_signature(&hex_decode(EC_SIG_HEX)).unwrap();
                let mut raw = r.to_bytes_be(32).unwrap();
                raw.extend(s.to_bytes_be(32).unwrap());
                verify_ecdsa(&x, &y, &raw, &digest).unwrap();
            }
            _ => panic!("spki ec"),
        }
    }

    #[test]
    fn external_openssl_crx_fixtures_verify() {
        for (hex, want_id, kind) in [
            (RSA_CRX_HEX, RSA_CRX_ID, ProofKind::Rsa),
            (ECDSA_CRX_HEX, ECDSA_CRX_ID, ProofKind::Ecdsa),
        ] {
            let ext = verify_crx(&hex_decode(hex), None).unwrap();
            assert_eq!(ext.id, want_id);
            assert!(valid_extension_id(&ext.id));
            assert_eq!(ext.manifest.name, "Ekstensi Uji Ompong");
            assert_eq!(ext.manifest.version, "2.3.1");
            assert_eq!(ext.proofs.len(), 1);
            assert_eq!(ext.proofs[0].kind, kind);
            assert!(ext.proofs[0].matches_crx_id);
            let keys: Vec<String> = permission_report(&ext.manifest)
                .into_iter()
                .map(|p| p.key)
                .collect();
            assert!(keys.contains(&"storage".to_string()));
            assert!(keys.contains(&"tabs".to_string()));
            assert!(keys.contains(&"https://contoh.id/*".to_string()));
            assert!(ext.files.iter().any(|f| f.path == "app.js"));
        }
    }

    #[test]
    fn internal_rsa_and_ecdsa_crx_verify() {
        let payload = good_payload();
        let ext = verify_crx(&rsa_crx(&payload, &rsa_crx_id()), None).unwrap();
        assert_eq!(
            ext.id,
            extension_id_from_public_key(&hex_decode(RSA_SPKI_HEX))
        );
        assert_eq!(ext.manifest.name, "Contoh");

        let (d, spki) = ec_test_key();
        let crx_id = sha256(&spki)[..16].to_vec();
        let signed = signed_header_data(&crx_id);
        let sig = ecdsa_sign(&d, &digest_for(&signed, &payload));
        let crx = assemble(&[(ProofKind::Ecdsa, spki.clone(), sig)], &signed, &payload);
        let ext = verify_crx(&crx, None).unwrap();
        assert_eq!(ext.id, extension_id_from_public_key(&spki));
        assert_eq!(ext.proofs[0].kind, ProofKind::Ecdsa);
    }

    #[test]
    fn second_proof_with_other_key_allowed_if_signed() {
        // Pola Chrome Web Store: proof identitas RSA + proof ECDSA lain yang
        // tanda tangannya sah tetapi tidak menentukan ID.
        let payload = good_payload();
        let signed = signed_header_data(&rsa_crx_id());
        let digest = digest_for(&signed, &payload);
        let (d, ec_spki) = ec_test_key();
        let crx = assemble(
            &[
                (ProofKind::Rsa, hex_decode(RSA_SPKI_HEX), rsa_sign(&digest)),
                (ProofKind::Ecdsa, ec_spki, ecdsa_sign(&d, &digest)),
            ],
            &signed,
            &payload,
        );
        let ext = verify_crx(&crx, None).unwrap();
        assert_eq!(ext.proofs.len(), 2);
        assert!(ext.proofs[0].matches_crx_id);
        assert!(!ext.proofs[1].matches_crx_id);
    }

    #[test]
    fn tamper_payload_header_and_signature_rejected() {
        let crx = hex_decode(RSA_CRX_HEX);
        // Byte terakhir payload (EOCD) dan byte data ZIP di tengah payload.
        let mut tampered = crx.clone();
        let last = tampered.len() - 30;
        tampered[last] ^= 0x01;
        assert!(verify_crx(&tampered, None).is_err());
        // Header: ubah satu byte crx_id di signed_header_data (akhir header).
        let header_len = u32::from_le_bytes(crx[8..12].try_into().unwrap()) as usize;
        let mut tampered = crx.clone();
        tampered[12 + header_len - 1] ^= 0x01;
        assert!(verify_crx(&tampered, None).is_err());
        // Tanda tangan: byte di tengah header.
        let mut tampered = crx.clone();
        tampered[12 + header_len / 2] ^= 0x01;
        assert!(verify_crx(&tampered, None).is_err());
        // Magic dan versi.
        let mut tampered = crx.clone();
        tampered[0] = b'X';
        assert!(verify_crx(&tampered, None).is_err());
        let mut tampered = crx;
        tampered[4] = 2;
        assert!(verify_crx(&tampered, None).is_err());
    }

    #[test]
    fn wrong_key_rejected() {
        let payload = good_payload();
        // Ditandatangani kunci RSA uji, tetapi crx_id milik kunci lain.
        let other_id = sha256(&hex_decode(RSA2_SPKI_HEX))[..16].to_vec();
        assert!(verify_crx(&rsa_crx(&payload, &other_id), None).is_err());
        // Proof memakai kunci publik lain dengan tanda tangan kunci uji.
        let signed = signed_header_data(&rsa_crx_id());
        let sig = rsa_sign(&digest_for(&signed, &payload));
        let crx = assemble(
            &[(ProofKind::Rsa, hex_decode(RSA2_SPKI_HEX), sig)],
            &signed,
            &payload,
        );
        assert!(verify_crx(&crx, None).is_err());
        // Jenis proof tidak cocok algoritma kunci.
        let crx = assemble(
            &[(ProofKind::Ecdsa, hex_decode(RSA_SPKI_HEX), vec![1, 2, 3])],
            &signed,
            &payload,
        );
        assert!(verify_crx(&crx, None).is_err());
    }

    #[test]
    fn expected_id_match_accepted_substitution_rejected() {
        // I1: paket sah milik ekstensi lain tidak boleh lolos sebagai
        // ekstensi yang diharapkan, walau tanda tangannya sah.
        let rsa_crx = hex_decode(RSA_CRX_HEX);
        let ext = verify_crx(&rsa_crx, Some(RSA_CRX_ID)).unwrap();
        assert_eq!(ext.id, RSA_CRX_ID);
        // Substitusi: mengharapkan ID fixture ECDSA, menerima paket RSA.
        let e = verify_crx(&rsa_crx, Some(ECDSA_CRX_ID)).unwrap_err();
        assert!(e.0.contains("tidak cocok"), "{e}");
        assert!(
            e.0.contains(RSA_CRX_ID) && e.0.contains(ECDSA_CRX_ID),
            "{e}"
        );
        // Dan sebaliknya.
        let ecdsa_crx = hex_decode(ECDSA_CRX_HEX);
        assert_eq!(
            verify_crx(&ecdsa_crx, Some(ECDSA_CRX_ID)).unwrap().id,
            ECDSA_CRX_ID
        );
        assert!(verify_crx(&ecdsa_crx, Some(RSA_CRX_ID)).is_err());
        // ID harapan berbentuk sah tetapi bukan milik siapa pun: ditolak.
        assert!(verify_crx(&rsa_crx, Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")).is_err());
        // ID harapan tidak sah bentuknya: ditolak, bukan diabaikan.
        for bad in [
            "",
            "pendek",
            "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
            RSA_CRX_ID.get(..31).unwrap(),
        ] {
            assert!(verify_crx(&rsa_crx, Some(bad)).is_err(), "{bad:?}");
        }
        // Tanpa harapan, perilaku lama tetap: paket sah diterima.
        assert!(verify_crx(&rsa_crx, None).is_ok());
    }

    #[test]
    fn dangerous_zip_inside_signed_crx_rejected() {
        // Tanda tangan sah, isi ZIP berbahaya: tetap ditolak di lapisan ZIP.
        let traversal = build_zip(&[
            EntrySpec::stored("manifest.json", &manifest_json()),
            EntrySpec::stored("../jahat.js", b"x"),
        ]);
        assert!(verify_crx(&rsa_crx(&traversal, &rsa_crx_id()), None).is_err());

        let mut link = EntrySpec::stored("tautan", b"/etc/passwd");
        link.ext_attr = 0o120777 << 16;
        let symlink = build_zip(&[EntrySpec::stored("manifest.json", &manifest_json()), link]);
        assert!(verify_crx(&rsa_crx(&symlink, &rsa_crx_id()), None).is_err());

        let mut big = EntrySpec::stored("big.bin", b"x");
        big.uncompressed_override = Some((crate::zip::MAX_UNPACKED_BYTES + 1) as u32);
        let bomb = build_zip(&[EntrySpec::stored("manifest.json", &manifest_json()), big]);
        assert!(verify_crx(&rsa_crx(&bomb, &rsa_crx_id()), None).is_err());
    }

    #[test]
    fn manifest_problems_rejected() {
        // Tanpa manifest.json di akar.
        let payload = build_zip(&[EntrySpec::stored("app.js", b"x")]);
        assert!(verify_crx(&rsa_crx(&payload, &rsa_crx_id()), None).is_err());
        // Manifest rusak.
        let payload = build_zip(&[EntrySpec::stored("manifest.json", b"{rusak")]);
        assert!(verify_crx(&rsa_crx(&payload, &rsa_crx_id()), None).is_err());
        // Field key menunjuk kunci lain.
        let manifest = format!(
            r#"{{"name":"Contoh","version":"1.0","manifest_version":3,"key":"{}"}}"#,
            base64_encode(&hex_decode(RSA2_SPKI_HEX))
        );
        let payload = build_zip(&[EntrySpec::stored("manifest.json", manifest.as_bytes())]);
        assert!(verify_crx(&rsa_crx(&payload, &rsa_crx_id()), None).is_err());
        // Field key yang benar diterima.
        let manifest = format!(
            r#"{{"name":"Contoh","version":"1.0","manifest_version":3,"key":"{RSA_SPKI_B64}"}}"#
        );
        let payload = build_zip(&[EntrySpec::stored("manifest.json", manifest.as_bytes())]);
        assert!(verify_crx(&rsa_crx(&payload, &rsa_crx_id()), None).is_ok());
    }

    #[test]
    fn mutations_and_truncations_never_panic() {
        // Mutasi pseudo-acak deterministik atas fixture sah: hasil boleh
        // Ok/Err, tetapi tidak boleh panik (parser menghadapi byte jahat).
        let crx = hex_decode(RSA_CRX_HEX);
        let mut seed = 0x9E3779B97F4A7C15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..300 {
            let mut mutated = crx.clone();
            for _ in 0..(next() % 8 + 1) {
                let idx = (next() as usize) % mutated.len();
                mutated[idx] = next() as u8;
            }
            let _ = verify_crx(&mutated, None);
            let cut = (next() as usize) % crx.len();
            let _ = verify_crx(&crx[..cut], None);
        }
        // Byte acak murni berbagai ukuran.
        for len in [0usize, 3, 11, 12, 64, 500, 4096] {
            let garbage: Vec<u8> = (0..len).map(|_| next() as u8).collect();
            let _ = verify_crx(&garbage, None);
            let _ = crate::zip::unpack_zip(&garbage);
        }
    }

    fn base64_encode(data: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
            out.push(ALPHABET[(n >> 18) as usize & 63] as char);
            out.push(ALPHABET[(n >> 12) as usize & 63] as char);
            out.push(if chunk.len() > 1 {
                ALPHABET[(n >> 6) as usize & 63] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                ALPHABET[n as usize & 63] as char
            } else {
                '='
            });
        }
        out
    }
}
