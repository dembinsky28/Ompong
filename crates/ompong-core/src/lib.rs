//! Ompong core: logika murni tanpa ketergantungan OS/mesin web.
//! Semua keputusan yang bisa dites tanpa Windows/macOS/Android/iOS tinggal di sini:
//! anggaran tab/RAM, manifest & izin ekstensi, kebijakan privasi/jaringan,
//! Ompong Shield, dan verifikasi paket ekstensi CRX3 + ZIP aman.

pub(crate) mod bigint;
pub mod crx;
pub mod extension;
pub mod json;
pub mod policy;
pub mod sha256;
pub mod shield;
pub mod tabs;
pub mod zip;
