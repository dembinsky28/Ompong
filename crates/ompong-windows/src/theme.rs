//! Palet gelap Ompong dari `design/mockups/v2.html` (identitas sendiri,
//! bukan aset Madify). Warna RGB murni agar bisa dites tanpa GDI.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn hex(v: u32) -> Self {
        Self((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    /// Format COLORREF Win32 (0x00BBGGRR).
    pub const fn colorref(self) -> u32 {
        (self.0 as u32) | ((self.1 as u32) << 8) | ((self.2 as u32) << 16)
    }
    pub fn lerp(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb(f(self.0, other.0), f(self.1, other.1), f(self.2, other.2))
    }
}

pub const CHROME: Rgb = Rgb::hex(0x171423);
pub const CHROME2: Rgb = Rgb::hex(0x1E1A2E);
pub const PANEL: Rgb = Rgb::hex(0x241F38);
pub const PANEL2: Rgb = Rgb::hex(0x2B2544);
pub const ADDR_BG: Rgb = Rgb::hex(0x211C33);
pub const TEXT: Rgb = Rgb::hex(0xF4F2FA);
pub const MUTED: Rgb = Rgb::hex(0xA49EC0);
pub const MUTED2: Rgb = Rgb::hex(0x7E78A0);
pub const DIM: Rgb = Rgb::hex(0x5D5780);
pub const TEAL: Rgb = Rgb::hex(0x14C8A8);
pub const GREEN: Rgb = Rgb::hex(0x7EE06B);
pub const LIME: Rgb = Rgb::hex(0xD8E94E);
pub const BLUE: Rgb = Rgb::hex(0x2E7FE8);
pub const LINE: Rgb = Rgb::hex(0x37314F);
pub const HOVER: Rgb = Rgb::hex(0x322B4E);
pub const DANGER: Rgb = Rgb::hex(0xE0524D);

/// Gradien merek biru -> teal -> hijau -> lime (mockup v2).
pub const GRADIENT: [Rgb; 4] = [BLUE, TEAL, GREEN, LIME];

pub fn gradient_at(t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0) * (GRADIENT.len() - 1) as f32;
    let i = (t.floor() as usize).min(GRADIENT.len() - 2);
    GRADIENT[i].lerp(GRADIENT[i + 1], t - i as f32)
}

/// Wallpaper beranda: pita langit/ laut per varian (senja, malam, fajar teal).
pub struct Wallpaper {
    pub name: &'static str,
    pub sky: [Rgb; 5],
    pub sea: [Rgb; 2],
    pub island: Rgb,
}

pub const WALLPAPERS: &[Wallpaper] = &[
    Wallpaper {
        name: "Senja pulau",
        sky: [
            Rgb::hex(0x0D1030),
            Rgb::hex(0x23205C),
            Rgb::hex(0x4B2A72),
            Rgb::hex(0xA03D63),
            Rgb::hex(0xF59A3C),
        ],
        sea: [Rgb::hex(0x7A3560), Rgb::hex(0x0A0C26)],
        island: Rgb::hex(0x120D2B),
    },
    Wallpaper {
        name: "Malam dalam",
        sky: [
            Rgb::hex(0x05071C),
            Rgb::hex(0x10163E),
            Rgb::hex(0x1C2456),
            Rgb::hex(0x2A3A72),
            Rgb::hex(0x3E5A8C),
        ],
        sea: [Rgb::hex(0x1C2A52), Rgb::hex(0x04061A)],
        island: Rgb::hex(0x080A1E),
    },
    Wallpaper {
        name: "Fajar teal",
        sky: [
            Rgb::hex(0x06222E),
            Rgb::hex(0x0A3D4A),
            Rgb::hex(0x0E6E66),
            Rgb::hex(0x57B98A),
            Rgb::hex(0xE8E39A),
        ],
        sea: [Rgb::hex(0x14665E), Rgb::hex(0x041E26)],
        island: Rgb::hex(0x06222A),
    },
];

pub fn wallpaper(index: usize) -> &'static Wallpaper {
    &WALLPAPERS[index % WALLPAPERS.len()]
}

/// Warna langit pada posisi vertikal `t` (0 atas .. 1 horizon).
pub fn sky_at(w: &Wallpaper, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0) * (w.sky.len() - 1) as f32;
    let i = (t.floor() as usize).min(w.sky.len() - 2);
    w.sky[i].lerp(w.sky[i + 1], t - i as f32)
}

/// Warna ubin bookmark/shortcut per indeks (huruf awal di atasnya).
pub const TILE_COLORS: [Rgb; 5] = [
    Rgb::hex(0x8B5CF6),
    Rgb::hex(0x7C6CF0),
    Rgb::hex(0xE0524D),
    Rgb::hex(0x2E7FE8),
    Rgb::hex(0x14C8A8),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_and_gradient() {
        assert_eq!(Rgb(0x14, 0xC8, 0xA8).colorref(), 0x00A8C814);
        assert_eq!(gradient_at(0.0), BLUE);
        assert_eq!(gradient_at(1.0), LIME);
        assert_eq!(gradient_at(-1.0), BLUE);
        let mid = gradient_at(0.5);
        assert!(mid.1 > 180, "tengah gradien kehijauan: {mid:?}");
    }

    #[test]
    fn wallpaper_wraps_and_sky_endpoints() {
        assert_eq!(wallpaper(3).name, WALLPAPERS[0].name);
        let w = wallpaper(0);
        assert_eq!(sky_at(w, 0.0), w.sky[0]);
        assert_eq!(sky_at(w, 1.0), w.sky[4]);
    }
}
