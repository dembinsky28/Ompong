//! Ompong Browser — shell Windows native (Win32 + WebView2).
//!
//! Pembagian tegas:
//! - `model`, `layout`, `theme`, `scene`, `extensions`: logika murni,
//!   `forbid(unsafe_code)`, teruji di Linux.
//! - `platform` (hanya `cfg(windows)`): satu-satunya tempat `unsafe`,
//!   setiap blok diberi komentar SAFETY.
//! - Di non-Windows binary adalah stub jujur yang menyatakan shell ini
//!   khusus Windows; tidak ada klaim berjalan di Linux.

#[forbid(unsafe_code)]
pub mod extensions;
#[forbid(unsafe_code)]
pub mod layout;
#[forbid(unsafe_code)]
pub mod model;
#[forbid(unsafe_code)]
pub mod scene;
#[forbid(unsafe_code)]
pub mod theme;

#[cfg(windows)]
pub mod platform;
