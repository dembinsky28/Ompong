//! Titik masuk Ompong Browser (Windows). Di non-Windows: stub jujur.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    // GUI subsystem diaktifkan lewat atribut di platform; di sini cukup jalan.
    if let Err(e) = ompong_windows::platform::run() {
        eprintln!("Ompong gagal dimulai: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "ompong-windows adalah shell khusus Windows (Win32 + WebView2) dan \
         tidak berjalan di platform ini. Logika murninya teruji lewat \
         `cargo test -p ompong-windows`."
    );
    std::process::exit(2);
}
