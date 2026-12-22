//! Ompong core: logika murni tanpa ketergantungan OS/mesin web.
//! Semua keputusan yang bisa dites tanpa Windows/macOS/Android/iOS tinggal di sini:
//! anggaran tab/RAM, manifest & izin ekstensi, dan kebijakan privasi/jaringan, dan Ompong Shield.

pub mod extension;
pub mod json;
pub mod policy;
pub mod shield;
pub mod tabs;
