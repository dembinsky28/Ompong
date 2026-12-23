//! Alat pengembang: render wallpaper beranda ke PPM untuk dibandingkan
//! dengan design/mockups/v2-home.png tanpa menjalankan Wine.
//! Pakai: cargo run -p ompong-windows --example scene_ppm -- 1440 764 0 scene.ppm
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let w: i32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(1440);
    let h: i32 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(764);
    let idx: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(0);
    let out = args.get(3).cloned().unwrap_or_else(|| "scene.ppm".into());
    let px = ompong_windows::scene::render_wallpaper(w, h, idx);
    let mut buf = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in px {
        buf.push((p >> 16) as u8);
        buf.push((p >> 8) as u8);
        buf.push(p as u8);
    }
    std::fs::File::create(&out)
        .and_then(|mut f| f.write_all(&buf))
        .expect("tulis PPM");
    println!("{out}: {w}x{h} wallpaper {idx}");
}
