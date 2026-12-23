//! Renderer wallpaper beranda murni (tanpa GDI): gradasi langit/laut
//! ber-dither Bayer (tanpa pita/banding), bintang, bulan cincin bercelah
//! dengan glow, bukit jauh, pulau, palem, perahu, dan pantulan air —
//! mengikuti `design/mockups/v2-home.png`.
//!
//! Hasilnya buffer piksel `0xAARRGGBB` seukuran area konten; platform
//! menyalinnya sekali ke DIB dan mem-blit dari cache, jadi biaya render
//! hanya dibayar saat ukuran/wallpaper berubah. Logika ini teruji di Linux.

use crate::theme::{self, Rgb, Wallpaper};

/// Bayer 4x4 untuk dither terurut: memecah pita gradasi 8-bit menjadi
/// tekstur halus yang tidak terlihat sebagai garis.
const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

fn dither_offset(x: i32, y: i32) -> f32 {
    (BAYER[(y & 3) as usize][(x & 3) as usize] as f32 / 16.0 - 0.5) * 2.4
}

fn pack(c: Rgb) -> u32 {
    0xFF00_0000 | ((c.0 as u32) << 16) | ((c.1 as u32) << 8) | c.2 as u32
}

fn unpack(p: u32) -> (f32, f32, f32) {
    (
        ((p >> 16) & 0xFF) as f32,
        ((p >> 8) & 0xFF) as f32,
        (p & 0xFF) as f32,
    )
}

fn clamp255(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Campur warna `src` di atas piksel `dst` dengan alpha 0..1.
fn blend(dst: u32, src: Rgb, alpha: f32) -> u32 {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return dst;
    }
    let (r, g, b) = unpack(dst);
    pack(Rgb(
        clamp255(r + (src.0 as f32 - r) * a),
        clamp255(g + (src.1 as f32 - g) * a),
        clamp255(b + (src.2 as f32 - b) * a),
    ))
}

/// Tambah cahaya (glow): menaikkan kanal menuju warna cahaya, tidak
/// pernah menggelapkan.
fn glow(dst: u32, light: Rgb, amount: f32) -> u32 {
    blend(dst, light, amount.clamp(0.0, 1.0))
}

/// Interpolasi multi-stop dengan posisi stop tidak merata (mockup: langit
/// lama gelap di atas, cepat memerah dekat horizon).
fn stops_at(stops: &[(f32, Rgb)], t: f32) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let span = (w[1].0 - w[0].0).max(f32::EPSILON);
            let f = ((t - w[0].0) / span).clamp(0.0, 1.0);
            // Smoothstep agar sambungan stop tidak membentuk garis.
            let f = f * f * (3.0 - 2.0 * f);
            return (
                w[0].1 .0 as f32 + (w[1].1 .0 as f32 - w[0].1 .0 as f32) * f,
                w[0].1 .1 as f32 + (w[1].1 .1 as f32 - w[0].1 .1 as f32) * f,
                w[0].1 .2 as f32 + (w[1].1 .2 as f32 - w[0].1 .2 as f32) * f,
            );
        }
    }
    let last = stops[stops.len() - 1].1;
    (last.0 as f32, last.1 as f32, last.2 as f32)
}

/// Hash deterministik untuk bintang/kilau (tanpa RNG eksternal).
fn hash(mut n: u64) -> u64 {
    n ^= n >> 33;
    n = n.wrapping_mul(0xff51_afd7_ed55_8ccd);
    n ^= n >> 33;
    n = n.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    n ^= n >> 33;
    n
}

struct Canvas {
    w: i32,
    h: i32,
    px: Vec<u32>,
}

impl Canvas {
    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            None
        } else {
            Some((y * self.w + x) as usize)
        }
    }
    fn blend_at(&mut self, x: i32, y: i32, src: Rgb, alpha: f32) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = blend(self.px[i], src, alpha);
        }
    }
    /// Cap lingkaran lembut (untuk batang/daun palem dan tiang perahu).
    fn stamp(&mut self, cx: f32, cy: f32, r: f32, color: Rgb, alpha: f32) {
        let r = r.max(0.6);
        let x0 = (cx - r - 1.0).floor() as i32;
        let x1 = (cx + r + 1.0).ceil() as i32;
        let y0 = (cy - r - 1.0).floor() as i32;
        let y1 = (cy + r + 1.0).ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                let a = ((r + 0.5 - d).clamp(0.0, 1.0)) * alpha;
                if a > 0.0 {
                    self.blend_at(x, y, color, a);
                }
            }
        }
    }
    /// Kurva kuadratik Bézier sebagai rangkaian cap menyusut.
    fn curve(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        r0: f32,
        r1: f32,
        color: Rgb,
    ) {
        let approx_len = ((p2.0 - p0.0).powi(2) + (p2.1 - p0.1).powi(2)).sqrt()
            + ((p1.0 - p0.0).powi(2) + (p1.1 - p0.1).powi(2)).sqrt();
        let steps = (approx_len * 2.0).clamp(8.0, 400.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let mt = 1.0 - t;
            let x = mt * mt * p0.0 + 2.0 * mt * t * p1.0 + t * t * p2.0;
            let y = mt * mt * p0.1 + 2.0 * mt * t * p1.1 + t * t * p2.1;
            self.stamp(x, y, r0 + (r1 - r0) * t, color, 1.0);
        }
    }
    fn polygon(&mut self, pts: &[(f32, f32)], color: Rgb) {
        if pts.len() < 3 {
            return;
        }
        let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
        let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
        for y in min_y..=max_y {
            let fy = y as f32 + 0.5;
            let mut nodes: Vec<f32> = Vec::new();
            for i in 0..pts.len() {
                let (x0, y0) = pts[i];
                let (x1, y1) = pts[(i + 1) % pts.len()];
                if (y0 <= fy && y1 > fy) || (y1 <= fy && y0 > fy) {
                    nodes.push(x0 + (fy - y0) / (y1 - y0) * (x1 - x0));
                }
            }
            nodes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            for pair in nodes.as_chunks::<2>().0 {
                let x0 = pair[0].ceil() as i32;
                let x1 = pair[1].floor() as i32;
                for x in x0..=x1 {
                    self.blend_at(x, y, color, 1.0);
                }
            }
        }
    }
}

/// Satu palem siluet: batang melengkung + pelepah melengkung menjuntai.
fn palm(c: &mut Canvas, base: (f32, f32), crown: (f32, f32), scale: f32, color: Rgb) {
    let bend = (
        crown.0 + (base.0 - crown.0) * 0.25,
        (base.1 + crown.1) / 2.0,
    );
    c.curve(base, bend, crown, 3.6 * scale, 2.0 * scale, color);
    // Pelepah: arah menyebar, ujung menjuntai ke bawah (gravitasi).
    let fronds: [(f32, f32); 8] = [
        (-1.00, -0.34),
        (-0.82, -0.62),
        (-0.45, -0.85),
        (-0.08, -0.95),
        (0.34, -0.88),
        (0.72, -0.66),
        (0.98, -0.36),
        (1.05, 0.02),
    ];
    for (i, (dx, dy)) in fronds.iter().enumerate() {
        let len = (86.0 + ((i * 37) % 23) as f32) * scale;
        let tip = (crown.0 + dx * len, crown.1 + dy * len + 34.0 * scale);
        let ctrl = (
            crown.0 + dx * len * 0.55,
            crown.1 + dy * len * 0.72 - 8.0 * scale,
        );
        c.curve(crown, ctrl, tip, 3.1 * scale, 0.8 * scale, color);
        // Anak daun pendek di separuh luar pelepah agar tidak seperti lidi.
        for k in 1..=4 {
            let t = 0.45 + k as f32 * 0.13;
            let mt = 1.0 - t;
            let x = mt * mt * crown.0 + 2.0 * mt * t * ctrl.0 + t * t * tip.0;
            let y = mt * mt * crown.1 + 2.0 * mt * t * ctrl.1 + t * t * tip.1;
            let leaf = 17.0 * scale * (1.0 - t * 0.45);
            c.curve(
                (x, y),
                (x + dx * leaf * 0.30, y + leaf * 0.45),
                (x + dx * leaf * 0.38, y + leaf),
                1.3 * scale,
                0.5 * scale,
                color,
            );
        }
    }
    // Kelapa: dua bulatan kecil di pangkal pelepah.
    c.stamp(
        crown.0 - 5.0 * scale,
        crown.1 + 6.0 * scale,
        4.0 * scale,
        color,
        1.0,
    );
    c.stamp(
        crown.0 + 5.0 * scale,
        crown.1 + 7.0 * scale,
        3.4 * scale,
        color,
        1.0,
    );
}

/// Render wallpaper beranda seukuran `width`x`height` (piksel fisik).
/// Mengembalikan tepat `width*height` piksel `0xAARRGGBB`.
pub fn render_wallpaper(width: i32, height: i32, wallpaper_index: usize) -> Vec<u32> {
    let w = width.max(1);
    let h = height.max(1);
    let wp: &Wallpaper = theme::wallpaper(wallpaper_index);
    let mut c = Canvas {
        w,
        h,
        px: vec![0; (w * h) as usize],
    };
    let horizon = (h as f32 * 0.69) as i32;
    let sky_stops = [
        (0.0, wp.sky[0]),
        (0.40, wp.sky[1]),
        (0.63, wp.sky[2]),
        (0.83, wp.sky[3]),
        (1.0, wp.sky[4]),
    ];
    let sea_stops = [
        (0.0, wp.sea[0]),
        (0.45, wp.sea[0].lerp(wp.sea[1], 0.55)),
        (1.0, wp.sea[1]),
    ];

    // --- langit + laut ber-dither, satu baris piksel sekali jalan ---
    for y in 0..h {
        let (r, g, b) = if y < horizon {
            stops_at(&sky_stops, y as f32 / horizon.max(1) as f32)
        } else {
            stops_at(
                &sea_stops,
                (y - horizon) as f32 / (h - horizon).max(1) as f32,
            )
        };
        for x in 0..w {
            let d = dither_offset(x, y);
            c.px[(y * w + x) as usize] =
                pack(Rgb(clamp255(r + d), clamp255(g + d), clamp255(b + d)));
        }
    }

    // --- bintang deterministik, memudar mendekati horizon ---
    let star_count = ((w * horizon) / 3600).clamp(80, 560);
    for i in 0..star_count {
        let n = hash(0x9E37_79B9 ^ (i as u64).wrapping_mul(0x2545_F491));
        let x = (n % w as u64) as i32;
        let y = ((n >> 21) % (horizon.max(2) as u64)) as i32;
        let fade = 1.0 - (y as f32 / horizon.max(1) as f32).powi(2) * 0.85;
        let bright = 0.35 + ((n >> 42) % 65) as f32 / 100.0;
        let a = (fade * bright).clamp(0.0, 1.0);
        c.blend_at(x, y, Rgb(255, 252, 240), a);
        if bright > 0.88 {
            // Bintang terang: salib kecil sangat redup.
            c.blend_at(x - 1, y, Rgb(255, 252, 240), a * 0.35);
            c.blend_at(x + 1, y, Rgb(255, 252, 240), a * 0.35);
            c.blend_at(x, y - 1, Rgb(255, 252, 240), a * 0.35);
            c.blend_at(x, y + 1, Rgb(255, 252, 240), a * 0.35);
        }
    }

    // --- bulan cincin bercelah + glow (identitas logo Ompong) ---
    let moon_cx = w as f32 * 0.822;
    let moon_cy = h as f32 * 0.215;
    let moon_r = (w as f32 * 0.045).clamp(26.0, 86.0);
    let thick = moon_r * 0.42;
    let center_r = moon_r - thick / 2.0;
    let cream_top = Rgb::hex(0xFFF7E0);
    let cream_bottom = Rgb::hex(0xF3D9A4);
    let warm = Rgb::hex(0xFFDF9E);
    // Glow luar + pusat cahaya di dalam cincin.
    let glow_r = moon_r * 3.1;
    let gx0 = (moon_cx - glow_r).floor() as i32;
    let gx1 = (moon_cx + glow_r).ceil() as i32;
    let gy0 = (moon_cy - glow_r).floor() as i32;
    let gy1 = (moon_cy + glow_r).ceil() as i32;
    for y in gy0..=gy1 {
        for x in gx0..=gx1 {
            let d = ((x as f32 - moon_cx).powi(2) + (y as f32 - moon_cy).powi(2)).sqrt();
            if d < glow_r {
                let f = 1.0 - d / glow_r;
                let amount = f * f * 0.34;
                if let Some(i) = c.idx(x, y) {
                    c.px[i] = glow(c.px[i], warm, amount);
                }
            }
            if d < center_r {
                // Pusat cincin lebih terang ke tengah, seperti mockup.
                let f = 1.0 - d / center_r.max(1.0);
                if let Some(i) = c.idx(x, y) {
                    c.px[i] = glow(c.px[i], Rgb::hex(0xFFE9BC), f.powf(1.2) * 0.62);
                }
            }
        }
    }
    // Cincin dengan celah baji kanan-atas seperti mockup: ujung potongan
    // rata mengikuti arah radial (bukan cap lingkaran, yang membuat
    // ujung bawah celah melorot ke kanan-bawah dan cincin terbaca
    // huruf "C"). Sudut matematis: 0 = kanan, 90 = atas.
    let gap_lo = 30.0f32.to_radians(); // batas bawah celah
    let gap_hi = 64.0f32.to_radians(); // batas atas celah
    let rx0 = (moon_cx - moon_r - 2.0).floor() as i32;
    let rx1 = (moon_cx + moon_r + 2.0).ceil() as i32;
    let ry0 = (moon_cy - moon_r - 2.0).floor() as i32;
    let ry1 = (moon_cy + moon_r + 2.0).ceil() as i32;
    for y in ry0..=ry1 {
        for x in rx0..=rx1 {
            let dx = x as f32 - moon_cx;
            let dy = y as f32 - moon_cy;
            let d = (dx * dx + dy * dy).sqrt();
            let mut ang = (-dy).atan2(dx);
            if ang < 0.0 {
                ang += std::f32::consts::TAU;
            }
            if ang > gap_lo && ang < gap_hi {
                continue; // celah: hanya glow/langit di belakangnya
            }
            let dist_ring = (d - center_r).abs();
            let a = ((thick / 2.0 + 0.6 - dist_ring).clamp(0.0, 1.0)).powf(0.8);
            if a > 0.0 {
                let t = ((y as f32 - (moon_cy - moon_r)) / (2.0 * moon_r)).clamp(0.0, 1.0);
                c.blend_at(x, y, cream_top.lerp(cream_bottom, t), a);
            }
        }
    }

    // --- bukit jauh di horizon: punggungan poligon lurus seperti
    // mockup v2 (puncak bersudut, lereng garis lurus), bukan gundukan
    // membulat. Titik kontrol (fraksi lebar, angkat fraksi tinggi).
    let hill_color = wp.sky[2].lerp(Rgb::hex(0x2A1430), 0.55);
    const RIDGE: [(f32, f32); 9] = [
        (0.00, 0.028),
        (0.09, 0.046),
        (0.17, 0.058),
        (0.30, 0.030),
        (0.44, 0.062),
        (0.58, 0.034),
        (0.74, 0.042),
        (0.88, 0.036),
        (1.00, 0.038),
    ];
    let mut hill_top = vec![0f32; w as usize];
    for x in 0..w {
        let fx = x as f32 / w.max(1) as f32;
        let mut lift = RIDGE[RIDGE.len() - 1].1;
        for seg in RIDGE.windows(2) {
            if fx <= seg[1].0 {
                let f = ((fx - seg[0].0) / (seg[1].0 - seg[0].0)).clamp(0.0, 1.0);
                lift = seg[0].1 + (seg[1].1 - seg[0].1) * f;
                break;
            }
        }
        hill_top[x as usize] = horizon as f32 - lift * h as f32;
    }
    for x in 0..w {
        let top = hill_top[x as usize];
        for y in (top.floor() as i32)..=horizon {
            let a = ((y as f32 + 1.0 - top).clamp(0.0, 1.0)) * 0.92;
            c.blend_at(x, y, hill_color, a);
        }
    }

    // --- pantulan bulan + kilau air ---
    let sea_h = (h - horizon).max(1) as f32;
    for row in 0..46 {
        let t = row as f32 / 46.0;
        let y = horizon + 6 + (t * sea_h * 0.92) as i32;
        if y >= h - 4 {
            break;
        }
        let n = hash(0x51AB ^ (row as u64).wrapping_mul(0x9E37_79B9));
        // Ruas pantulan di bawah bulan: makin lebar & renggang ke bawah.
        let segments = 3;
        for s in 0..segments {
            let m = hash(n ^ (s as u64).wrapping_mul(0x85EB_CA6B));
            let spread = moon_r * (0.9 + t * 1.5);
            let cx = moon_cx + ((m % 1000) as f32 / 1000.0 - 0.5) * spread;
            let len = (14.0 + (m >> 20) as f32 % 46.0) * (0.7 + t);
            let alpha = (0.55 - t * 0.38).max(0.08);
            let x0 = (cx - len / 2.0) as i32;
            let x1 = (cx + len / 2.0) as i32;
            for x in x0..=x1 {
                let edge = 1.0 - ((x as f32 - cx) / (len / 2.0).max(1.0)).abs();
                c.blend_at(x, y, Rgb::hex(0xFFCF8F), alpha * edge.clamp(0.0, 1.0));
                c.blend_at(
                    x,
                    y + 1,
                    Rgb::hex(0xFFCF8F),
                    alpha * 0.4 * edge.clamp(0.0, 1.0),
                );
            }
        }
        // Kilau umum di kanan seperti mockup.
        if row % 3 == 0 {
            let m = hash(n ^ 0xC2B2_AE35);
            let cx = w as f32 * (0.66 + ((m % 140) as f32) / 1000.0);
            let len = 26.0 + ((m >> 16) % 60) as f32;
            for x in (cx - len / 2.0) as i32..=(cx + len / 2.0) as i32 {
                c.blend_at(x, y, Rgb::hex(0xE8B27A), 0.28);
            }
        }
    }

    // --- pulau depan kiri/kanan: gundukan elips halus ---
    let island = wp.island;
    let mounds = [
        (
            -0.04 * w as f32,
            h as f32 * 1.16,
            0.50 * w as f32,
            0.34 * h as f32,
        ),
        (
            1.03 * w as f32,
            h as f32 * 1.13,
            0.44 * w as f32,
            0.38 * h as f32,
        ),
    ];
    for y in horizon..h {
        for x in 0..w {
            for (cx, cy, rx, ry) in mounds {
                let e = ((x as f32 - cx) / rx).powi(2) + ((y as f32 - cy) / ry).powi(2);
                if e < 1.02 {
                    let a = ((1.0 - e) * 60.0).clamp(0.0, 1.0);
                    c.blend_at(x, y, island, a);
                }
            }
        }
    }

    // --- perahu layar kecil di tengah laut ---
    let boat_x = w as f32 * 0.485;
    let boat_y = horizon as f32 + sea_h * 0.30;
    let bs = (w as f32 / 1440.0).clamp(0.55, 1.5);
    let hull_color = Rgb::hex(0x120C28);
    c.polygon(
        &[
            (boat_x - 30.0 * bs, boat_y),
            (boat_x + 30.0 * bs, boat_y),
            (boat_x + 18.0 * bs, boat_y + 13.0 * bs),
            (boat_x - 18.0 * bs, boat_y + 13.0 * bs),
        ],
        hull_color,
    );
    c.curve(
        (boat_x, boat_y),
        (boat_x, boat_y - 26.0 * bs),
        (boat_x, boat_y - 52.0 * bs),
        1.8 * bs,
        1.4 * bs,
        hull_color,
    );
    // Layar utama + layar depan.
    c.polygon(
        &[
            (boat_x + 3.0 * bs, boat_y - 50.0 * bs),
            (boat_x + 3.0 * bs, boat_y - 4.0 * bs),
            (boat_x + 24.0 * bs, boat_y - 4.0 * bs),
        ],
        Rgb::hex(0x1D1440),
    );
    c.polygon(
        &[
            (boat_x - 3.0 * bs, boat_y - 44.0 * bs),
            (boat_x - 3.0 * bs, boat_y - 4.0 * bs),
            (boat_x - 19.0 * bs, boat_y - 4.0 * bs),
        ],
        Rgb::hex(0x170F36),
    );
    // Pantulan perahu: garis putus redup di bawah lambung.
    for i in 0..5 {
        let y = boat_y as i32 + 18 + i * 6;
        let len = (34 - i * 5).max(8) as f32 * bs;
        for x in (boat_x - len / 2.0) as i32..=(boat_x + len / 2.0) as i32 {
            c.blend_at(x, y, Rgb::hex(0x8A6A9E), 0.20 - i as f32 * 0.03);
        }
    }

    // --- palem siluet ---
    let palm_color = Rgb::hex(0x0A071E);
    let ps = (w as f32 / 1440.0).clamp(0.55, 1.6);
    palm(
        &mut c,
        (w as f32 * 0.128, h as f32 * 1.0),
        (w as f32 * 0.108, horizon as f32 + sea_h * 0.34),
        ps,
        palm_color,
    );
    palm(
        &mut c,
        (w as f32 * 0.866, horizon as f32 + sea_h * 0.86),
        (w as f32 * 0.842, horizon as f32 - h as f32 * 0.015),
        ps * 1.12,
        palm_color,
    );
    palm(
        &mut c,
        (w as f32 * 0.920, horizon as f32 + sea_h * 0.92),
        (w as f32 * 0.902, horizon as f32 + sea_h * 0.16),
        ps * 0.82,
        palm_color,
    );

    c.px
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(p: u32) -> (u8, u8, u8) {
        (
            ((p >> 16) & 0xFF) as u8,
            ((p >> 8) & 0xFF) as u8,
            (p & 0xFF) as u8,
        )
    }

    #[test]
    fn size_and_determinism() {
        let a = render_wallpaper(720, 420, 0);
        let b = render_wallpaper(720, 420, 0);
        assert_eq!(a.len(), 720 * 420);
        assert_eq!(a, b, "render harus deterministik");
        assert_eq!(render_wallpaper(1, 1, 0).len(), 1);
    }

    #[test]
    fn gradient_has_no_wide_bands() {
        // Di zona transisi langit, baris berurutan tidak boleh membentuk
        // pita datar lebar: dither membuat piksel sebaris bervariasi dan
        // nilai rata-rata bergerak halus (selisih antarbaris kecil).
        let (w, h) = (720, 600);
        let px = render_wallpaper(w, h, 0);
        let horizon = (h as f32 * 0.69) as i32;
        let mut prev_mean: Option<f32> = None;
        let mut run = 0usize;
        for y in (horizon * 55 / 100)..(horizon - 48) {
            let row = &px[(y * w) as usize..((y + 1) * w) as usize];
            // Kolom kiri; bintang/bukit adalah outlier jarang, jadi pakai
            // persentil 10/90 dan median, bukan min/max.
            let mut sample: Vec<u8> = row[..240].iter().map(|p| rgb(*p).0).collect();
            sample.sort_unstable();
            let p10 = sample[sample.len() / 10] as i32;
            let p90 = sample[sample.len() * 9 / 10] as i32;
            assert!(
                p90 - p10 <= 5,
                "variasi dither liar di baris {y}: {p10}..{p90}"
            );
            let mean = sample[sample.len() / 2] as f32;
            if let Some(p) = prev_mean {
                assert!(
                    (mean - p).abs() <= 4.0,
                    "lompatan pita di baris {y}: {p} -> {mean}"
                );
                // Pita lama: warna sama membentang ~9 baris lalu melompat.
                // Gradasi ber-dither bergerak hampir tiap baris.
                run = if mean == p { run + 1 } else { 0 };
                assert!(run <= 5, "pita datar {run} baris di baris {y}");
            }
            prev_mean = Some(mean);
        }
    }

    #[test]
    fn moon_ring_with_gap_and_glow() {
        let (w, h) = (1440, 764);
        let px = render_wallpaper(w, h, 0);
        let at = |x: i32, y: i32| rgb(px[(y * w + x) as usize]);
        let cx = (w as f32 * 0.822) as i32;
        let cy = (h as f32 * 0.215) as i32;
        let r = (w as f32 * 0.045) as i32;
        // Sisi kiri cincin: krem terang.
        let (lr, lg, lb) = at(cx - r + 8, cy);
        assert!(
            lr > 230 && lg > 200 && lb > 150,
            "cincin kiri bukan krem: {lr},{lg},{lb}"
        );
        // Celah kanan-atas (45 derajat): bukan krem, langit/glow saja.
        let gap_x = cx + (r as f32 * 0.707) as i32;
        let gap_y = cy - (r as f32 * 0.707) as i32;
        let (gr, _, _) = at(gap_x, gap_y);
        assert!(gr < 200, "celah bulan tertutup cincin: merah {gr}");
        // Tepat di bawah celah (10 derajat, kanan) dan di atasnya
        // (80 derajat) cincin tetap krem: celah tidak melorot ke
        // kanan-bawah seperti cap membulat lama.
        for deg in [10.0f32, 80.0] {
            let rad = deg.to_radians();
            let px_x = cx + (r as f32 * 0.79 * rad.cos()) as i32;
            let px_y = cy - (r as f32 * 0.79 * rad.sin()) as i32;
            let (rr, gg, _) = at(px_x, px_y);
            assert!(
                rr > 220 && gg > 190,
                "cincin hilang di {deg} derajat: {rr},{gg}"
            );
        }
        // Glow: titik di luar cincin dekat bulan lebih terang dari langit
        // jauh pada ketinggian sama.
        let near = at(cx - r - 40, cy).0 as i32;
        let far = at(120, cy).0 as i32;
        assert!(near > far + 12, "glow bulan lemah: dekat {near} jauh {far}");
        // Pusat cincin bercahaya (lebih terang dari langit sekitar).
        let center = at(cx, cy).0 as i32;
        assert!(center > far + 25, "pusat bulan gelap: {center} vs {far}");
    }

    #[test]
    fn horizon_warm_and_silhouettes_dark() {
        let (w, h) = (1440, 764);
        let px = render_wallpaper(w, h, 0);
        let at = |x: i32, y: i32| rgb(px[(y * w + x) as usize]);
        let horizon = (h as f32 * 0.69) as i32;
        // Langit tepat di atas horizon (tengah, bebas bukit tinggi): oranye.
        let (r, g, b) = at(w * 62 / 100, horizon - 40);
        assert!(
            r > 180 && r > g && g > b,
            "horizon tidak hangat: {r},{g},{b}"
        );
        // Pulau kanan bawah gelap.
        let (r, g, b) = at(w - 60, h - 30);
        assert!(r < 60 && g < 60 && b < 90, "pulau tidak gelap: {r},{g},{b}");
        // Perahu: lambung gelap di tengah laut.
        let boat_y = horizon + ((h - horizon) as f32 * 0.30) as i32 + 6;
        let (r, g, b) = at((w as f32 * 0.485) as i32, boat_y);
        assert!(r < 70 && g < 70, "perahu hilang: {r},{g},{b}");
    }
}
