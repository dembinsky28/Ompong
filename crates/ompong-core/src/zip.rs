//! Pembongkar ZIP aman untuk payload ekstensi (CRX3), tanpa dependensi.
//!
//! Parser ZIP dan inflate (RFC 1951) ditulis orisinal di sini. Sikapnya
//! fail-closed: apa pun yang tidak jelas ditolak, bukan ditebak.
//!
//! Batas dan penolakan:
//! - Maksimal [`MAX_ZIP_ENTRIES`] entri, total hasil bongkar maksimal
//!   [`MAX_UNPACKED_BYTES`] (128 MiB), rasio kompresi per berkas dan total
//!   maksimal [`MAX_COMPRESSION_RATIO`]:1 untuk berkas >= 1 MiB (anti zip-bomb;
//!   berkas sah yang sangat kompresibel di atas rasio itu ikut tertolak —
//!   batas mutlak 128 MiB tetap penjaga utama memori).
//! - Hanya metode stored (0) dan deflate (8); terenkripsi ditolak.
//! - Path absolut, drive Windows, backslash, komponen `.`/`..`/kosong,
//!   nama cadangan Windows, dan karakter kontrol ditolak (anti traversal).
//! - Symlink dan tipe berkas Unix non-reguler (fifo/device/socket) ditolak.
//! - Path duplikat (termasuk beda huruf besar/kecil) dan konflik
//!   berkas-vs-direktori ditolak.
//! - CRC-32 dan ukuran hasil bongkar wajib cocok dengan header.
//! - Multi-disk dan EOCD ZIP64 ditolak; field ZIP64 di extra header
//!   didukung. Data lokal wajib sebelum central directory dan tidak
//!   tumpang tindih antar-entri.

use std::collections::HashSet;
use std::fmt;

pub const MAX_ZIP_ENTRIES: usize = 10_000;
pub const MAX_UNPACKED_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_COMPRESSION_RATIO: u64 = 200;
const MAX_PATH_BYTES: usize = 1024;
const RATIO_MIN_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    /// Path relatif ternormalisasi dengan pemisah `/`, tanpa slash akhir.
    pub path: String,
    pub is_dir: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipError(pub String);

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "zip: {}", self.0)
    }
}

impl std::error::Error for ZipError {}

fn err<T>(msg: impl Into<String>) -> Result<T, ZipError> {
    Err(ZipError(msg.into()))
}

/// Akhir rentang `[off, off + len)`; overflow adalah error, bukan panic
/// (offset ZIP64 dari berkas jahat bisa sebesar `u64::MAX`).
/// Semua aritmetika offset di modul ini wajib lewat sini/`checked_add`.
fn checked_end(off: usize, len: usize) -> Result<usize, ZipError> {
    off.checked_add(len)
        .ok_or_else(|| ZipError("offset meluap".into()))
}

fn u16le(b: &[u8], off: usize) -> Result<u16, ZipError> {
    b.get(off..checked_end(off, 2)?)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| ZipError("terpotong".into()))
}

fn u32le(b: &[u8], off: usize) -> Result<u32, ZipError> {
    b.get(off..checked_end(off, 4)?)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| ZipError("terpotong".into()))
}

/// Field u16 pada `base + delta`, penjumlahannya terperiksa.
fn u16le_at(b: &[u8], base: usize, delta: usize) -> Result<u16, ZipError> {
    u16le(b, checked_end(base, delta)?)
}

/// Field u32 pada `base + delta`, penjumlahannya terperiksa.
fn u32le_at(b: &[u8], base: usize, delta: usize) -> Result<u32, ZipError> {
    u32le(b, checked_end(base, delta)?)
}

/// Validasi satu path entri; mengembalikan (path ternormalisasi, is_dir).
fn validate_path(name: &[u8], utf8_flag: bool) -> Result<(String, bool), ZipError> {
    if name.is_empty() {
        return err("nama entri kosong");
    }
    if name.len() > MAX_PATH_BYTES {
        return err("path entri terlalu panjang");
    }
    if name.iter().any(|&c| c < 0x20 || c == 0x7f) {
        return err("path mengandung karakter kontrol");
    }
    if name.contains(&b'\\') {
        return err(format!(
            "path mengandung backslash: {:?}",
            String::from_utf8_lossy(name)
        ));
    }
    if name.contains(&b':') {
        return err("path mengandung ':' (drive/ADS Windows)");
    }
    if name[0] == b'/' {
        return err("path absolut ditolak");
    }
    if !utf8_flag && name.iter().any(|&c| c >= 0x80) {
        return err("nama non-ASCII tanpa flag UTF-8 ditolak");
    }
    let text = std::str::from_utf8(name).map_err(|_| ZipError("nama bukan UTF-8".into()))?;
    let is_dir = text.ends_with('/');
    let trimmed = if is_dir {
        &text[..text.len() - 1]
    } else {
        text
    };
    if trimmed.is_empty() {
        return err("path kosong");
    }
    for component in trimmed.split('/') {
        if component.is_empty() || component == "." || component == ".." {
            return err(format!("komponen path berbahaya: {text:?}"));
        }
        if component.len() > 255 {
            return err("komponen path terlalu panjang");
        }
        if component.ends_with('.') || component.ends_with(' ') {
            return err(format!("komponen path berakhir titik/spasi: {text:?}"));
        }
        let stem = component
            .split('.')
            .next()
            .unwrap_or(component)
            .to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        ) {
            return err(format!("nama cadangan Windows: {text:?}"));
        }
    }
    Ok((trimmed.to_string(), is_dir))
}

struct CentralEntry {
    path: String,
    is_dir: bool,
    method: u16,
    flags: u16,
    crc: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    local_offset: u64,
    name_bytes: Vec<u8>,
}

/// Baca field ZIP64 (extra id 0x0001) untuk nilai yang sentinel 0xFFFF_FFFF.
fn apply_zip64_extra(
    extra: &[u8],
    uncompressed: &mut u64,
    compressed: &mut u64,
    local_offset: &mut u64,
    disk_start: u16,
) -> Result<(), ZipError> {
    let mut i = 0usize;
    while i < extra.len() {
        let body_start = checked_end(i, 4)?;
        if body_start > extra.len() {
            return err("extra field terpotong");
        }
        let id = u16le(extra, i)?;
        let size = u16le_at(extra, i, 2)? as usize;
        let body_end = checked_end(body_start, size)?;
        let body = extra
            .get(body_start..body_end)
            .ok_or_else(|| ZipError("extra field terpotong".into()))?;
        if id == 0x0001 {
            let mut j = 0usize;
            let take64 = |j: &mut usize| -> Result<u64, ZipError> {
                let end = checked_end(*j, 8)?;
                let s = body
                    .get(*j..end)
                    .ok_or_else(|| ZipError("extra ZIP64 terpotong".into()))?;
                *j = end;
                Ok(u64::from_le_bytes(s.try_into().expect("8 byte")))
            };
            if *uncompressed == 0xFFFF_FFFF {
                *uncompressed = take64(&mut j)?;
            }
            if *compressed == 0xFFFF_FFFF {
                *compressed = take64(&mut j)?;
            }
            if *local_offset == 0xFFFF_FFFF {
                *local_offset = take64(&mut j)?;
            }
            if disk_start == 0xFFFF {
                return err("multi-disk ZIP64 ditolak");
            }
        }
        i = body_end;
    }
    Ok(())
}

/// Bongkar ZIP di memori dengan seluruh batas keamanan modul ini.
/// Mengembalikan entri dalam urutan central directory.
pub fn unpack_zip(bytes: &[u8]) -> Result<Vec<ZipEntry>, ZipError> {
    // --- End of central directory ---
    if bytes.len() < 22 {
        return err("terlalu kecil untuk ZIP");
    }
    let search_start = bytes.len().saturating_sub(22 + 65_535);
    let mut eocd: Option<usize> = None;
    let mut pos = bytes.len() - 22;
    loop {
        if bytes.get(pos..checked_end(pos, 4)?) == Some(&[0x50, 0x4b, 0x05, 0x06][..]) {
            let comment_len = u16le_at(bytes, pos, 20)? as usize;
            if checked_end(checked_end(pos, 22)?, comment_len)? == bytes.len() {
                eocd = Some(pos);
                break;
            }
        }
        if pos == search_start {
            break;
        }
        pos -= 1;
    }
    let eocd = eocd.ok_or_else(|| ZipError("EOCD tidak ditemukan".into()))?;
    let disk = u16le_at(bytes, eocd, 4)?;
    let cd_disk = u16le_at(bytes, eocd, 6)?;
    let entries_disk = u16le_at(bytes, eocd, 8)?;
    let entries_total = u16le_at(bytes, eocd, 10)?;
    let cd_size = u32le_at(bytes, eocd, 12)? as u64;
    let cd_offset = u32le_at(bytes, eocd, 16)? as u64;
    if disk != 0 || cd_disk != 0 || entries_disk != entries_total {
        return err("ZIP multi-disk ditolak");
    }
    if entries_total == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_offset == 0xFFFF_FFFF {
        return err("EOCD ZIP64 tidak didukung");
    }
    if entries_total as usize > MAX_ZIP_ENTRIES {
        return err(format!(
            "terlalu banyak entri: {entries_total} > {MAX_ZIP_ENTRIES}"
        ));
    }
    if cd_offset.checked_add(cd_size) != Some(eocd as u64) {
        return err("central directory tidak tepat sebelum EOCD (data sisipan?)");
    }
    let cd_start = cd_offset as usize;
    let cd_end = eocd;

    // --- Central directory ---
    let mut central: Vec<CentralEntry> = Vec::with_capacity(entries_total as usize);
    let mut p = cd_start;
    for _ in 0..entries_total {
        let name_start = checked_end(p, 46)?;
        if name_start > cd_end
            || bytes.get(p..checked_end(p, 4)?) != Some(&[0x50, 0x4b, 0x01, 0x02][..])
        {
            return err("central directory rusak");
        }
        let version_made_by = u16le_at(bytes, p, 4)?;
        let version_needed = u16le_at(bytes, p, 6)?;
        let flags = u16le_at(bytes, p, 8)?;
        let method = u16le_at(bytes, p, 10)?;
        let crc = u32le_at(bytes, p, 16)?;
        let mut compressed = u32le_at(bytes, p, 20)? as u64;
        let mut uncompressed = u32le_at(bytes, p, 24)? as u64;
        let name_len = u16le_at(bytes, p, 28)? as usize;
        let extra_len = u16le_at(bytes, p, 30)? as usize;
        let comment_len = u16le_at(bytes, p, 32)? as usize;
        let disk_start = u16le_at(bytes, p, 34)?;
        let ext_attr = u32le_at(bytes, p, 38)?;
        let mut local_offset = u32le_at(bytes, p, 42)? as u64;
        let name_end = checked_end(name_start, name_len)?;
        let extra_end = checked_end(name_end, extra_len)?;
        let entry_end = checked_end(extra_end, comment_len)?;
        if entry_end > cd_end {
            return err("entri central directory terpotong");
        }
        let name_bytes = bytes[name_start..name_end].to_vec();
        apply_zip64_extra(
            &bytes[name_end..extra_end],
            &mut uncompressed,
            &mut compressed,
            &mut local_offset,
            disk_start,
        )?;
        if disk_start != 0 {
            return err("ZIP multi-disk ditolak");
        }
        if version_needed > 45 {
            return err(format!("versi ZIP {version_needed} tidak didukung"));
        }
        if flags & 0x0001 != 0 || flags & 0x0040 != 0 || flags & 0x2000 != 0 {
            return err("entri terenkripsi ditolak");
        }
        // Bit yang diizinkan: 1-2 (opsi deflate), 3 (data descriptor),
        // 11 (nama UTF-8). Sisanya reserved/tidak dikenal.
        if flags & !0x080E != 0 {
            return err(format!("flag ZIP tidak dikenal: {flags:#06x}"));
        }
        if method != 0 && method != 8 {
            return err(format!("metode kompresi {method} tidak didukung"));
        }
        let (path, is_dir) = validate_path(&name_bytes, flags & 0x0800 != 0)?;
        // Tipe berkas Unix dari atribut eksternal (host 3 = Unix).
        if version_made_by >> 8 == 3 {
            let mode = ext_attr >> 16;
            let file_type = mode & 0o170000;
            if file_type == 0o120000 {
                return err(format!("symlink ditolak: {path:?}"));
            }
            if file_type != 0 && file_type != 0o100000 && file_type != 0o040000 {
                return err(format!("tipe berkas non-reguler ditolak: {path:?}"));
            }
            if file_type == 0o040000 && !is_dir {
                return err(format!("direktori tanpa slash akhir: {path:?}"));
            }
            if file_type == 0o100000 && is_dir {
                return err(format!("berkas reguler bernama direktori: {path:?}"));
            }
        }
        if is_dir && uncompressed != 0 {
            return err(format!("direktori berisi data: {path:?}"));
        }
        central.push(CentralEntry {
            path,
            is_dir,
            method,
            flags,
            crc,
            compressed_size: compressed,
            uncompressed_size: uncompressed,
            local_offset,
            name_bytes,
        });
        p = entry_end;
    }
    if p != cd_end {
        return err("central directory punya sisa byte");
    }

    // --- Batas ukuran/rasio dan duplikat, sebelum dekompresi apa pun ---
    let mut total_uncompressed: u64 = 0;
    let mut total_compressed: u64 = 0;
    let mut seen: HashSet<String> = HashSet::new();
    let mut files: HashSet<String> = HashSet::new();
    let mut implicit_dirs: HashSet<String> = HashSet::new();
    for e in &central {
        if e.uncompressed_size > MAX_UNPACKED_BYTES {
            return err(format!(
                "berkas {} terlalu besar: {} byte",
                e.path, e.uncompressed_size
            ));
        }
        total_uncompressed = total_uncompressed
            .checked_add(e.uncompressed_size)
            .ok_or_else(|| ZipError("total ukuran meluap".into()))?;
        total_compressed = total_compressed
            .checked_add(e.compressed_size)
            .ok_or_else(|| ZipError("total ukuran meluap".into()))?;
        if total_uncompressed > MAX_UNPACKED_BYTES {
            return err(format!(
                "total hasil bongkar melebihi {MAX_UNPACKED_BYTES} byte"
            ));
        }
        if e.uncompressed_size > 0 && e.compressed_size == 0 {
            return err(format!("ukuran terkompresi nol untuk {}", e.path));
        }
        if e.uncompressed_size >= RATIO_MIN_BYTES
            && e.uncompressed_size > e.compressed_size.saturating_mul(MAX_COMPRESSION_RATIO)
        {
            return err(format!(
                "rasio kompresi {} melebihi {MAX_COMPRESSION_RATIO}:1 (zip-bomb?)",
                e.path
            ));
        }
        let key = e.path.to_ascii_lowercase();
        if !seen.insert(key.clone()) {
            return err(format!("path duplikat: {:?}", e.path));
        }
        let mut ancestor_end = 0usize;
        while let Some(rel) = key[ancestor_end..].find('/') {
            let slash = checked_end(ancestor_end, rel)?;
            let ancestor = &key[..slash];
            if files.contains(ancestor) {
                return err(format!("konflik berkas/direktori di {ancestor:?}"));
            }
            implicit_dirs.insert(ancestor.to_string());
            ancestor_end = checked_end(slash, 1)?;
        }
        if !e.is_dir {
            if implicit_dirs.contains(&key) {
                return err(format!("konflik berkas/direktori di {:?}", e.path));
            }
            files.insert(key);
        }
    }
    if total_uncompressed >= RATIO_MIN_BYTES
        && total_uncompressed > total_compressed.saturating_mul(MAX_COMPRESSION_RATIO)
    {
        return err(format!(
            "rasio kompresi total melebihi {MAX_COMPRESSION_RATIO}:1 (zip-bomb?)"
        ));
    }

    // --- Header lokal, rentang data, dekompresi ---
    let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(central.len());
    let mut out: Vec<ZipEntry> = Vec::with_capacity(central.len());
    for e in &central {
        let off = usize::try_from(e.local_offset)
            .map_err(|_| ZipError("offset lokal terlalu besar".into()))?;
        // Offset ZIP64 raksasa (mis. u64::MAX) harus jadi error di sini,
        // bukan overflow panic pada `off + 30`.
        let local_name_start = checked_end(off, 30)
            .map_err(|_| ZipError(format!("offset lokal meluap untuk {}", e.path)))?;
        if local_name_start > cd_start
            || bytes.get(off..checked_end(off, 4)?) != Some(&[0x50, 0x4b, 0x03, 0x04][..])
        {
            return err(format!("header lokal rusak untuk {}", e.path));
        }
        let local_flags = u16le_at(bytes, off, 6)?;
        let local_method = u16le_at(bytes, off, 8)?;
        let local_crc = u32le_at(bytes, off, 14)?;
        let local_compressed = u32le_at(bytes, off, 18)?;
        let local_uncompressed = u32le_at(bytes, off, 22)?;
        let local_name_len = u16le_at(bytes, off, 26)? as usize;
        let local_extra_len = u16le_at(bytes, off, 28)? as usize;
        if local_flags & 0x0001 != 0 {
            return err("entri terenkripsi ditolak");
        }
        if local_method != e.method {
            return err(format!("metode lokal/central beda untuk {}", e.path));
        }
        let local_name_end = checked_end(local_name_start, local_name_len)?;
        let data_start = checked_end(local_name_end, local_extra_len)?;
        if data_start > cd_start {
            return err(format!("header lokal terpotong untuk {}", e.path));
        }
        if bytes[local_name_start..local_name_end] != e.name_bytes[..] {
            return err(format!("nama lokal/central beda untuk {}", e.path));
        }
        // Tanpa data descriptor, ukuran/CRC lokal wajib cocok dengan central
        // (kecuali sentinel ZIP64 yang nilainya ada di extra field).
        if e.flags & 0x0008 == 0 {
            if local_crc != e.crc {
                return err(format!("CRC lokal/central beda untuk {}", e.path));
            }
            if local_compressed != 0xFFFF_FFFF && local_compressed as u64 != e.compressed_size {
                return err(format!("ukuran lokal/central beda untuk {}", e.path));
            }
            if local_uncompressed != 0xFFFF_FFFF && local_uncompressed as u64 != e.uncompressed_size
            {
                return err(format!("ukuran lokal/central beda untuk {}", e.path));
            }
        }
        let comp_len = usize::try_from(e.compressed_size)
            .map_err(|_| ZipError("ukuran terkompresi terlalu besar".into()))?;
        let data_end = data_start
            .checked_add(comp_len)
            .ok_or_else(|| ZipError("rentang data meluap".into()))?;
        if data_end > cd_start {
            return err(format!("data {} melewati central directory", e.path));
        }
        ranges.push((off, data_end));
        let raw = &bytes[data_start..data_end];
        let expected = e.uncompressed_size as usize;
        let data = match e.method {
            0 => {
                if raw.len() != expected {
                    return err(format!("ukuran stored {} tidak cocok", e.path));
                }
                raw.to_vec()
            }
            8 => {
                inflate(raw, expected).map_err(|m| ZipError(format!("deflate {}: {m}", e.path)))?
            }
            _ => unreachable!("metode sudah divalidasi"),
        };
        if crc32(&data) != e.crc {
            return err(format!("CRC-32 tidak cocok untuk {}", e.path));
        }
        out.push(ZipEntry {
            path: e.path.clone(),
            is_dir: e.is_dir,
            data,
        });
    }
    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        if pair[1].0 < pair[0].1 {
            return err("rentang data entri tumpang tindih");
        }
    }
    Ok(out)
}

// ---------- CRC-32 (IEEE) ----------

const fn make_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

const CRC_TABLE: [u32; 256] = make_crc_table();

pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = CRC_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

// ---------- Inflate (RFC 1951) ----------

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u32, // 0..8, bit berikutnya di byte saat ini
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        BitReader {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    fn bit(&mut self) -> Result<u32, String> {
        let byte = *self.data.get(self.byte_pos).ok_or("deflate terpotong")?;
        let v = (byte >> self.bit_pos) & 1;
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.bit_pos = 0;
            self.byte_pos = self.byte_pos.saturating_add(1);
        }
        Ok(v as u32)
    }

    fn bits(&mut self, n: u32) -> Result<u32, String> {
        let mut v = 0u32;
        for i in 0..n {
            v |= self.bit()? << i;
        }
        Ok(v)
    }

    fn align_byte(&mut self) {
        if self.bit_pos != 0 {
            self.bit_pos = 0;
            self.byte_pos = self.byte_pos.saturating_add(1);
        }
    }

    /// Byte yang sudah terpakai (termasuk byte yang baru terpakai sebagian).
    fn consumed_bytes(&self) -> usize {
        self.byte_pos
            .saturating_add(if self.bit_pos > 0 { 1 } else { 0 })
    }
}

/// Kode Huffman kanonis: hitungan per panjang + simbol terurut.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn build(lengths: &[u8]) -> Result<Huffman, String> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err("panjang kode Huffman > 15".into());
            }
            counts[len as usize] += 1;
        }
        if counts[0] as usize == lengths.len() {
            // Tidak ada kode sama sekali; decode apa pun akan gagal.
            return Ok(Huffman {
                counts,
                symbols: Vec::new(),
            });
        }
        // Periksa over-subscribed / incomplete (aturan zlib): kode tak
        // lengkap hanya diizinkan bila hanya ada satu simbol berkode.
        let mut left: i32 = 1;
        for &count in counts.iter().skip(1) {
            left <<= 1;
            left -= count as i32;
            if left < 0 {
                return Err("kode Huffman over-subscribed".into());
            }
        }
        let coded = lengths.len() - counts[0] as usize;
        if left > 0 && coded > 1 {
            return Err("kode Huffman tidak lengkap".into());
        }
        let mut offsets = [0u16; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + counts[len];
        }
        let mut symbols = vec![0u16; coded];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                symbols[offsets[len as usize] as usize] = sym as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Huffman { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader) -> Result<u16, String> {
        if self.symbols.is_empty() {
            return Err("kode Huffman kosong dipakai".into());
        }
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..=15 {
            code |= br.bit()? as i32;
            let count = self.counts[len] as i32;
            if code - first < count {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("kode Huffman tidak sah".into())
    }
}

const LENGTH_BASE: [u32; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u32; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn inflate_block(
    br: &mut BitReader,
    lit: &Huffman,
    dist: &Huffman,
    out: &mut Vec<u8>,
    expected: usize,
) -> Result<(), String> {
    loop {
        let sym = lit.decode(br)?;
        match sym {
            0..=255 => {
                if out.len() >= expected {
                    return Err("hasil deflate melebihi ukuran header".into());
                }
                out.push(sym as u8);
            }
            256 => return Ok(()),
            257..=285 => {
                let idx = (sym - 257) as usize;
                let length = LENGTH_BASE[idx] + br.bits(LENGTH_EXTRA[idx])?;
                let dsym = dist.decode(br)? as usize;
                if dsym >= 30 {
                    return Err("simbol jarak tidak sah".into());
                }
                let distance = (DIST_BASE[dsym] + br.bits(DIST_EXTRA[dsym])?) as usize;
                if distance == 0 || distance > out.len() {
                    return Err("jarak deflate melebihi keluaran".into());
                }
                if out
                    .len()
                    .checked_add(length as usize)
                    .is_none_or(|end| end > expected)
                {
                    return Err("hasil deflate melebihi ukuran header".into());
                }
                let start = out.len() - distance;
                for i in 0..length as usize {
                    let b = out[start + i];
                    out.push(b);
                }
            }
            _ => return Err("simbol literal/panjang tidak sah".into()),
        }
    }
}

/// Inflate satu stream deflate mentah; hasil wajib tepat `expected` byte
/// dan stream wajib habis tepat (tanpa byte sisa).
pub(crate) fn inflate(data: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut br = BitReader::new(data);
    let mut out: Vec<u8> = Vec::with_capacity(expected.min(1024 * 1024));
    loop {
        let bfinal = br.bit()?;
        let btype = br.bits(2)?;
        match btype {
            0 => {
                br.align_byte();
                let header_end = br.byte_pos.checked_add(4).ok_or("offset deflate meluap")?;
                let header = br
                    .data
                    .get(br.byte_pos..header_end)
                    .ok_or("blok stored terpotong")?;
                let len = u16::from_le_bytes([header[0], header[1]]) as usize;
                let nlen = u16::from_le_bytes([header[2], header[3]]);
                if len as u16 != !nlen {
                    return Err("LEN/NLEN blok stored tidak cocok".into());
                }
                br.byte_pos = header_end;
                let chunk_end = br
                    .byte_pos
                    .checked_add(len)
                    .ok_or("offset deflate meluap")?;
                let chunk = br
                    .data
                    .get(br.byte_pos..chunk_end)
                    .ok_or("blok stored terpotong")?;
                if out.len().checked_add(len).is_none_or(|end| end > expected) {
                    return Err("hasil deflate melebihi ukuran header".into());
                }
                out.extend_from_slice(chunk);
                br.byte_pos = chunk_end;
            }
            1 => {
                let mut lit_lengths = [0u8; 288];
                lit_lengths[..144].fill(8);
                lit_lengths[144..256].fill(9);
                lit_lengths[256..280].fill(7);
                lit_lengths[280..].fill(8);
                let lit = Huffman::build(&lit_lengths)?;
                let dist = Huffman::build(&[5u8; 32])?;
                inflate_block(&mut br, &lit, &dist, &mut out, expected)?;
            }
            2 => {
                let hlit = br.bits(5)? as usize + 257;
                let hdist = br.bits(5)? as usize + 1;
                let hclen = br.bits(4)? as usize + 4;
                if hlit > 286 || hdist > 32 {
                    return Err("HLIT/HDIST terlalu besar".into());
                }
                const ORDER: [usize; 19] = [
                    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                ];
                let mut cl_lengths = [0u8; 19];
                for &idx in ORDER.iter().take(hclen) {
                    cl_lengths[idx] = br.bits(3)? as u8;
                }
                let cl = Huffman::build(&cl_lengths)?;
                let total = hlit + hdist;
                let mut lengths = vec![0u8; total];
                let mut i = 0usize;
                while i < total {
                    let sym = cl.decode(&mut br)?;
                    match sym {
                        0..=15 => {
                            lengths[i] = sym as u8;
                            i += 1;
                        }
                        16 => {
                            if i == 0 {
                                return Err("pengulangan panjang tanpa sebelumnya".into());
                            }
                            let prev = lengths[i - 1];
                            let repeat = 3 + br.bits(2)? as usize;
                            if i.checked_add(repeat).is_none_or(|end| end > total) {
                                return Err("pengulangan panjang meluap".into());
                            }
                            for _ in 0..repeat {
                                lengths[i] = prev;
                                i += 1;
                            }
                        }
                        17 => {
                            let repeat = 3 + br.bits(3)? as usize;
                            if i.checked_add(repeat).is_none_or(|end| end > total) {
                                return Err("pengulangan nol meluap".into());
                            }
                            i = i.checked_add(repeat).ok_or("offset deflate meluap")?;
                        }
                        18 => {
                            let repeat = 11 + br.bits(7)? as usize;
                            if i.checked_add(repeat).is_none_or(|end| end > total) {
                                return Err("pengulangan nol meluap".into());
                            }
                            i = i.checked_add(repeat).ok_or("offset deflate meluap")?;
                        }
                        _ => return Err("simbol panjang kode tidak sah".into()),
                    }
                }
                if lengths[256] == 0 {
                    return Err("kode akhir blok tidak ada".into());
                }
                let lit = Huffman::build(&lengths[..hlit])?;
                let dist = Huffman::build(&lengths[hlit..])?;
                inflate_block(&mut br, &lit, &dist, &mut out, expected)?;
            }
            _ => return Err("BTYPE 3 dicadangkan".into()),
        }
        if bfinal == 1 {
            break;
        }
    }
    if out.len() != expected {
        return Err(format!(
            "hasil deflate {} byte, header bilang {expected}",
            out.len()
        ));
    }
    if br.consumed_bytes() != data.len() {
        return Err("byte sisa sesudah stream deflate".into());
    }
    Ok(out)
}

// ---------- Pembantu fixture untuk tes modul lain ----------

#[cfg(test)]
pub(crate) mod test_support {
    use super::crc32;

    pub(crate) fn hex_decode(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex fixture"))
            .collect()
    }

    #[derive(Clone)]
    pub(crate) struct EntrySpec {
        pub name: String,
        pub method: u16,
        pub data: Vec<u8>,
        pub compressed: Option<Vec<u8>>,
        pub ext_attr: u32,
        pub version_made_by: u16,
        pub flags: u16,
        pub uncompressed_override: Option<u32>,
    }

    impl EntrySpec {
        pub fn stored(name: &str, data: &[u8]) -> Self {
            EntrySpec {
                name: name.into(),
                method: 0,
                data: data.to_vec(),
                compressed: None,
                ext_attr: 0o100644 << 16,
                version_made_by: (3 << 8) | 20,
                flags: 0x0800,
                uncompressed_override: None,
            }
        }

        pub fn deflated(name: &str, data: &[u8], compressed: Vec<u8>) -> Self {
            EntrySpec {
                method: 8,
                compressed: Some(compressed),
                ..Self::stored(name, data)
            }
        }
    }

    pub(crate) fn build_zip(entries: &[EntrySpec]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for e in entries {
            let offset = out.len() as u32;
            let compressed = e.compressed.clone().unwrap_or_else(|| e.data.clone());
            let crc = crc32(&e.data);
            let uncompressed = e.uncompressed_override.unwrap_or(e.data.len() as u32);
            let name = e.name.as_bytes();
            // Header lokal
            out.extend_from_slice(&0x04034b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&e.flags.to_le_bytes());
            out.extend_from_slice(&e.method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // waktu
            out.extend_from_slice(&0u16.to_le_bytes()); // tanggal
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            out.extend_from_slice(&uncompressed.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra
            out.extend_from_slice(name);
            out.extend_from_slice(&compressed);
            // Central directory
            central.extend_from_slice(&0x02014b50u32.to_le_bytes());
            central.extend_from_slice(&e.version_made_by.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&e.flags.to_le_bytes());
            central.extend_from_slice(&e.method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            central.extend_from_slice(&uncompressed.to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra
            central.extend_from_slice(&0u16.to_le_bytes()); // komentar
            central.extend_from_slice(&0u16.to_le_bytes()); // disk
            central.extend_from_slice(&0u16.to_le_bytes()); // atribut internal
            central.extend_from_slice(&e.ext_attr.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name);
        }
        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x06054b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    // Vektor deflate dibuat dengan zlib (Python) dari plaintext yang diketahui.
    const DEFLATE_TEXT_HEX: &str = "edccb10d80201005d0de292e541a0b06701a4240087267e0a88cbb1b76b0fced2b5e1cec350b537297acecaadb9e167434263389cc3ef178c95a0aa56be09ec90bab24927a0b9f4bc48103070e1c3870e0c081e3a7e303";
    const DEFLATE_ZEROS_2M_HEX: &str = "edc13101000000c2a0f54f6d0c1fa000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000be06";
    const DEFLATE_FIXED_HEX: &str =
        "cb48cdc9c957c84022f3730bf2f3d215928af2cb8b538b14522b4a52f38a33f3f3a0d2e5f9453929103600";

    #[test]
    fn crc32_known_answer() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn inflate_zlib_vectors() {
        let text =
            b"function halo(nama){return \"halo \"+nama;} // ekstensi contoh ompong\n".repeat(40);
        let out = inflate(&hex_decode(DEFLATE_TEXT_HEX), text.len()).unwrap();
        assert_eq!(out, text);
        let fixed_text = b"hello hello hello ompong browser extension hello world hello";
        let out = inflate(&hex_decode(DEFLATE_FIXED_HEX), fixed_text.len()).unwrap();
        assert_eq!(out, fixed_text);
        // Blok stored di dalam deflate.
        let stored = hex_decode("013c00c3ff68656c6c6f2068656c6c6f2068656c6c6f206f6d706f6e672062726f7773657220657874656e73696f6e2068656c6c6f20776f726c642068656c6c6f");
        assert_eq!(inflate(&stored, fixed_text.len()).unwrap(), fixed_text);
        // Ukuran yang diklaim salah dan byte sisa ditolak.
        assert!(inflate(&hex_decode(DEFLATE_FIXED_HEX), 10).is_err());
        let mut extra = hex_decode(DEFLATE_FIXED_HEX);
        extra.push(0);
        assert!(inflate(&extra, fixed_text.len()).is_err());
        assert!(inflate(&[0xff, 0xff, 0xff], 10).is_err());
    }

    #[test]
    fn unpack_stored_and_deflated() {
        let manifest = br#"{"name":"Contoh","version":"1.0","manifest_version":3}"#;
        let text =
            b"function halo(nama){return \"halo \"+nama;} // ekstensi contoh ompong\n".repeat(40);
        let mut dir = EntrySpec::stored("icons/", b"");
        dir.ext_attr = 0o040755 << 16;
        let zip = build_zip(&[
            EntrySpec::stored("manifest.json", manifest),
            EntrySpec::deflated("js/app.js", &text, hex_decode(DEFLATE_TEXT_HEX)),
            dir,
        ]);
        let entries = unpack_zip(&zip).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].data, manifest);
        assert_eq!(entries[1].data, text);
        assert!(entries[2].is_dir && entries[2].path == "icons");
    }

    #[test]
    fn rejects_traversal_and_absolute() {
        for name in [
            "../jahat.js",
            "a/../../jahat.js",
            "/absolut.js",
            "a//b.js",
            "./a.js",
            "a/./b.js",
            "C:/windows.js",
            "a\\b.js",
            "CON.txt",
            "a.js ",
        ] {
            let zip = build_zip(&[EntrySpec::stored(name, b"x")]);
            assert!(unpack_zip(&zip).is_err(), "harusnya ditolak: {name:?}");
        }
    }

    #[test]
    fn rejects_symlink_and_special_files() {
        let mut link = EntrySpec::stored("tautan", b"/etc/passwd");
        link.ext_attr = 0o120777 << 16;
        assert!(unpack_zip(&build_zip(&[link])).is_err());
        let mut fifo = EntrySpec::stored("fifo", b"");
        fifo.ext_attr = 0o010644 << 16;
        assert!(unpack_zip(&build_zip(&[fifo])).is_err());
    }

    #[test]
    fn rejects_duplicates_and_conflicts() {
        let dup = build_zip(&[
            EntrySpec::stored("a.js", b"1"),
            EntrySpec::stored("A.JS", b"2"),
        ]);
        assert!(unpack_zip(&dup).is_err());
        let conflict = build_zip(&[
            EntrySpec::stored("a", b"1"),
            EntrySpec::stored("a/b.js", b"2"),
        ]);
        assert!(unpack_zip(&conflict).is_err());
        let conflict2 = build_zip(&[
            EntrySpec::stored("a/b.js", b"2"),
            EntrySpec::stored("a", b"1"),
        ]);
        assert!(unpack_zip(&conflict2).is_err());
    }

    #[test]
    fn rejects_zip_bomb_ratio_and_oversize() {
        // 2 MiB nol terkompresi jadi ~2 KiB: rasio >1000:1.
        let zeros = vec![0u8; 2 * 1024 * 1024];
        let bomb = build_zip(&[EntrySpec::deflated(
            "bomb.bin",
            &zeros,
            hex_decode(DEFLATE_ZEROS_2M_HEX),
        )]);
        let e = unpack_zip(&bomb).unwrap_err();
        assert!(e.0.contains("rasio"), "{e}");
        // Klaim ukuran melebihi batas total ditolak sebelum dekompresi.
        let mut big = EntrySpec::stored("big.bin", b"x");
        big.uncompressed_override = Some((MAX_UNPACKED_BYTES + 1) as u32);
        assert!(unpack_zip(&build_zip(&[big])).is_err());
    }

    #[test]
    fn rejects_crc_mismatch_and_encrypted_and_bad_method() {
        let mut zip = build_zip(&[EntrySpec::stored("a.txt", b"isi asli")]);
        // Rusak byte data lokal (sesudah header 30 + nama 5).
        zip[35] ^= 0xFF;
        assert!(unpack_zip(&zip).is_err());

        let mut enc = EntrySpec::stored("a.txt", b"x");
        enc.flags |= 0x0001;
        assert!(unpack_zip(&build_zip(&[enc])).is_err());

        let mut method = EntrySpec::stored("a.txt", b"x");
        method.method = 9; // Deflate64 tidak didukung
        assert!(unpack_zip(&build_zip(&[method])).is_err());
    }

    /// ZIP satu entri stored yang field central-nya diganti sentinel ZIP64
    /// (0xFFFF_FFFF) dengan nilai asli di extra field 0x0001, urutan
    /// uncompressed, compressed, local_offset sesuai spesifikasi.
    /// `None` = field biasa tidak disentuh.
    fn zip64_sentinel_zip(
        uncompressed: Option<u64>,
        compressed: Option<u64>,
        local_offset: Option<u64>,
    ) -> Vec<u8> {
        let mut zip = build_zip(&[EntrySpec::stored("manifest.json", b"{}")]);
        let cd = zip
            .windows(4)
            .position(|w| w == [0x50, 0x4b, 0x01, 0x02])
            .expect("central directory");
        let name_len = u16::from_le_bytes(zip[cd + 28..cd + 30].try_into().unwrap()) as usize;
        let sentinel = 0xFFFF_FFFFu32.to_le_bytes();
        let mut body = Vec::new();
        if let Some(v) = uncompressed {
            zip[cd + 24..cd + 28].copy_from_slice(&sentinel);
            zip[22..26].copy_from_slice(&sentinel); // ukuran lokal ikut sentinel
            body.extend_from_slice(&v.to_le_bytes());
        }
        if let Some(v) = compressed {
            zip[cd + 20..cd + 24].copy_from_slice(&sentinel);
            zip[18..22].copy_from_slice(&sentinel);
            body.extend_from_slice(&v.to_le_bytes());
        }
        if let Some(v) = local_offset {
            zip[cd + 42..cd + 46].copy_from_slice(&sentinel);
            body.extend_from_slice(&v.to_le_bytes());
        }
        let mut extra = Vec::new();
        extra.extend_from_slice(&0x0001u16.to_le_bytes());
        extra.extend_from_slice(&(body.len() as u16).to_le_bytes());
        extra.extend_from_slice(&body);
        let extra_len = extra.len();
        zip[cd + 6..cd + 8].copy_from_slice(&45u16.to_le_bytes()); // versi ZIP64
        zip[cd + 30..cd + 32].copy_from_slice(&(extra_len as u16).to_le_bytes());
        let insert = cd + 46 + name_len;
        let _: Vec<u8> = zip.splice(insert..insert, extra).collect();
        let eocd = zip.len() - 22;
        let cd_size = u32::from_le_bytes(zip[eocd + 12..eocd + 16].try_into().unwrap());
        zip[eocd + 12..eocd + 16].copy_from_slice(&(cd_size + extra_len as u32).to_le_bytes());
        zip
    }

    #[test]
    fn rejects_zip64_giant_local_offset_without_panic() {
        // Regresi C1: local_offset ZIP64 = u64::MAX dulu panic overflow di
        // `off + 30` (exit 101), sekarang wajib error biasa.
        let e = unpack_zip(&zip64_sentinel_zip(None, None, Some(u64::MAX))).unwrap_err();
        assert!(e.0.contains("meluap"), "{e}");
        for offset in [
            u64::MAX - 1,
            u64::MAX - 29,
            u64::MAX - 30,
            u64::MAX - 31,
            1u64 << 63,
            0xFFFF_FFFF,
            0x1_0000_0000,
        ] {
            let zip = zip64_sentinel_zip(None, None, Some(offset));
            assert!(
                unpack_zip(&zip).is_err(),
                "offset {offset:#x} harus ditolak"
            );
        }
        // ZIP64 sah bernilai kecil tetap diterima (bukan penolakan membabi buta).
        let ok = zip64_sentinel_zip(Some(2), Some(2), Some(0));
        let entries = unpack_zip(&ok).unwrap();
        assert_eq!(entries[0].data, b"{}");
    }

    #[test]
    fn zip64_sentinel_structured_fuzz_never_panics() {
        // Kombinasi sentinel raksasa di ketiga field ZIP64.
        for (uncompressed, compressed, local_offset) in [
            (Some(u64::MAX), None, None),
            (None, Some(u64::MAX), None),
            (None, Some(u64::MAX - 64), None),
            (Some(u64::MAX), Some(u64::MAX), Some(u64::MAX)),
            (Some(2), Some(u64::MAX), Some(u64::MAX - 30)),
            (Some(u64::MAX - 1), Some(2), Some(0)),
        ] {
            let zip = zip64_sentinel_zip(uncompressed, compressed, local_offset);
            assert!(
                unpack_zip(&zip).is_err(),
                "sentinel {uncompressed:?}/{compressed:?}/{local_offset:?} harus ditolak"
            );
        }
        // Fuzz terstruktur deterministik: nilai raksasa pseudo-acak bergiliran
        // masuk ke ketiga field sentinel; hasil wajib Err, tidak pernah panic.
        let mut seed = 0x9E3779B97F4A7C15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for i in 0..512 {
            let v = next() | (1u64 << 62);
            let zip = match i % 3 {
                0 => zip64_sentinel_zip(None, None, Some(v)),
                1 => zip64_sentinel_zip(None, Some(v), None),
                _ => zip64_sentinel_zip(Some(v), None, None),
            };
            assert!(
                unpack_zip(&zip).is_err(),
                "nilai sentinel {v:#x} harus ditolak"
            );
        }
    }

    #[test]
    fn rejects_garbage_and_truncation() {
        assert!(unpack_zip(b"").is_err());
        assert!(unpack_zip(b"bukan zip sama sekali, panjang cukup").is_err());
        let zip = build_zip(&[EntrySpec::stored("a.txt", b"halo")]);
        assert!(unpack_zip(&zip[..zip.len() - 5]).is_err());
        let mut appended = zip.clone();
        appended.extend_from_slice(b"sampah");
        assert!(unpack_zip(&appended).is_err());
    }
}
