//! Penggambaran GDI double-buffered: chrome gelap mockup v2 (tab pill,
//! address pill gradien, bookmark bar, memory pill, ikon Shield/ekstensi),
//! beranda wallpaper/jam/search/shortcut, pengaturan sidebar+hero, unduhan,
//! panel Shield, dan kartu resume tab tidur.
//!
//! `unsafe` hanya untuk panggilan GDI; setiap blok didahului SAFETY.

use std::cell::RefCell;
use std::collections::HashMap;

use ompong_core::tabs::TabState;
use windows::Win32::Foundation::{COLORREF, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetLocalTime;

use super::{download_rows, resume_button, App, SETTINGS_SECTIONS};
use crate::layout::{self, Hit, Rect};
use crate::model::{self, DownloadState, View};
use crate::scene;
use crate::theme::{self, Rgb};

struct Painter {
    hdc: HDC,
    scale: f32,
    fonts: HashMap<(i32, i32), HFONT>,
}

impl Painter {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }
    fn rect(&self, r: Rect) -> RECT {
        RECT {
            left: self.s(r.x),
            top: self.s(r.y),
            right: self.s(r.right()),
            bottom: self.s(r.bottom()),
        }
    }
    fn fill(&mut self, r: Rect, color: Rgb) {
        let rc = self.rect(r);
        // SAFETY: brush dibuat, dipakai, dihapus dalam blok ini; rc valid.
        unsafe {
            let brush = CreateSolidBrush(COLORREF(color.colorref()));
            FillRect(self.hdc, &rc, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
    }
    fn round(&mut self, r: Rect, radius: i32, fill: Rgb, border: Option<Rgb>) {
        let rc = self.rect(r);
        // SAFETY: brush/pen dibuat-dipakai-dihapus; objek lama dipulihkan.
        unsafe {
            let brush = CreateSolidBrush(COLORREF(fill.colorref()));
            let pen = CreatePen(
                PS_SOLID,
                self.s(1).max(1),
                COLORREF(border.unwrap_or(fill).colorref()),
            );
            let old_brush = SelectObject(self.hdc, HGDIOBJ(brush.0));
            let old_pen = SelectObject(self.hdc, HGDIOBJ(pen.0));
            let d = self.s(radius * 2);
            let _ = RoundRect(self.hdc, rc.left, rc.top, rc.right, rc.bottom, d, d);
            SelectObject(self.hdc, old_brush);
            SelectObject(self.hdc, old_pen);
            let _ = DeleteObject(HGDIOBJ(brush.0));
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }
    /// Isi rect fisik dengan gradien horizontal multi-stop lewat
    /// GradientFill GDI (interpolasi per-piksel, tanpa pita strip).
    fn gradient_fill(&mut self, rc: RECT, stops: &[Rgb]) {
        if stops.len() < 2 {
            return;
        }
        let seg_w = (rc.right - rc.left) as f32 / (stops.len() - 1) as f32;
        for i in 0..stops.len() - 1 {
            let x0 = rc.left + (seg_w * i as f32).round() as i32;
            let x1 = if i + 2 == stops.len() {
                rc.right
            } else {
                rc.left + (seg_w * (i + 1) as f32).round() as i32 + 1
            };
            let vertex = |x: i32, y: i32, c: Rgb| TRIVERTEX {
                x,
                y,
                Red: (c.0 as u16) << 8,
                Green: (c.1 as u16) << 8,
                Blue: (c.2 as u16) << 8,
                Alpha: 0xFF00,
            };
            let verts = [
                vertex(x0, rc.top, stops[i]),
                vertex(x1, rc.bottom, stops[i + 1]),
            ];
            let mesh = GRADIENT_RECT {
                UpperLeft: 0,
                LowerRight: 1,
            };
            // SAFETY: verts/mesh hidup selama panggilan; klip (bila ada)
            // dipasang pemanggil dan dipulihkan sesudahnya.
            unsafe {
                let _ = GradientFill(
                    self.hdc,
                    &verts,
                    &mesh as *const GRADIENT_RECT as *const core::ffi::c_void,
                    1,
                    GRADIENT_FILL_RECT_H,
                );
            }
        }
    }
    /// Pill dengan bingkai gradien merek (address/search mockup v2).
    fn gradient_pill(&mut self, r: Rect, inner: Rgb) {
        let rc = self.rect(r);
        // SAFETY: region klip dibuat-dipakai-dihapus; klip dipulihkan ke
        // None sebelum region dihapus.
        unsafe {
            let d = rc.bottom - rc.top;
            let rgn = CreateRoundRectRgn(rc.left, rc.top, rc.right + 1, rc.bottom + 1, d, d);
            SelectClipRgn(self.hdc, Some(rgn));
            self.gradient_fill(rc, &theme::GRADIENT);
            SelectClipRgn(self.hdc, None);
            let _ = DeleteObject(HGDIOBJ(rgn.0));
        }
        self.round(r.inset(2, 2), r.h / 2 - 2, inner, None);
    }
    fn font(&mut self, size: i32, weight: i32) -> HFONT {
        let key = (self.s(size), weight);
        if let Some(f) = self.fonts.get(&key) {
            return *f;
        }
        let face = super::wide("Segoe UI");
        // SAFETY: face UTF-16 NUL-terminated; font disimpan di cache painter
        // dan dihapus di Drop.
        let font = unsafe {
            CreateFontW(
                -key.0,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                windows::core::PCWSTR(face.as_ptr()),
            )
        };
        self.fonts.insert(key, font);
        font
    }
    fn text(&mut self, r: Rect, text: &str, size: i32, weight: i32, color: Rgb, align: u32) {
        let font = self.font(size, weight);
        let mut rc = self.rect(r);
        let mut buf: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: font cache valid; buf/rc hidup selama DrawTextW; mode latar
        // transparan agar teks di atas pill/wallpaper bersih.
        unsafe {
            let old = SelectObject(self.hdc, HGDIOBJ(font.0));
            SetBkMode(self.hdc, TRANSPARENT);
            let _ = SetTextColor(self.hdc, COLORREF(color.colorref()));
            DrawTextW(
                self.hdc,
                &mut buf,
                &mut rc,
                DRAW_TEXT_FORMAT(align | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_END_ELLIPSIS.0),
            );
            SelectObject(self.hdc, old);
        }
    }
    fn text_wrap(&mut self, r: Rect, text: &str, size: i32, color: Rgb) {
        let font = self.font(size, 400);
        let mut rc = self.rect(r);
        let mut buf: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: seperti text(); DT_WORDBREAK untuk catatan panel.
        unsafe {
            let old = SelectObject(self.hdc, HGDIOBJ(font.0));
            SetBkMode(self.hdc, TRANSPARENT);
            let _ = SetTextColor(self.hdc, COLORREF(color.colorref()));
            DrawTextW(self.hdc, &mut buf, &mut rc, DT_LEFT | DT_WORDBREAK);
            SelectObject(self.hdc, old);
        }
    }
    fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: Rgb, width: i32) {
        // SAFETY: pen dibuat-dipakai-dihapus; posisi pena dipindah dulu.
        unsafe {
            let pen = CreatePen(PS_SOLID, self.s(width).max(1), COLORREF(color.colorref()));
            let old = SelectObject(self.hdc, HGDIOBJ(pen.0));
            let _ = MoveToEx(self.hdc, self.s(x1), self.s(y1), None);
            let _ = LineTo(self.hdc, self.s(x2), self.s(y2));
            SelectObject(self.hdc, old);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }
    fn polyline(&mut self, pts: &[(i32, i32)], color: Rgb, width: i32) {
        for w in pts.windows(2) {
            self.line(w[0].0, w[0].1, w[1].0, w[1].1, color, width);
        }
    }
    fn circle(&mut self, cx: i32, cy: i32, r: i32, fill: Option<Rgb>, border: Rgb, width: i32) {
        // SAFETY: brush/pen dibuat-dipakai-dihapus; NULL_BRUSH untuk tanpa isi.
        unsafe {
            let brush = match fill {
                Some(c) => CreateSolidBrush(COLORREF(c.colorref())),
                None => HBRUSH(GetStockObject(NULL_BRUSH).0),
            };
            let pen = CreatePen(PS_SOLID, self.s(width).max(1), COLORREF(border.colorref()));
            let old_b = SelectObject(self.hdc, HGDIOBJ(brush.0));
            let old_p = SelectObject(self.hdc, HGDIOBJ(pen.0));
            let _ = Ellipse(
                self.hdc,
                self.s(cx - r),
                self.s(cy - r),
                self.s(cx + r),
                self.s(cy + r),
            );
            SelectObject(self.hdc, old_b);
            SelectObject(self.hdc, old_p);
            if fill.is_some() {
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn arc(
        &mut self,
        cx: i32,
        cy: i32,
        r: i32,
        start_deg: f32,
        end_deg: f32,
        color: Rgb,
        width: i32,
    ) {
        let pt = |deg: f32| {
            let rad = deg.to_radians();
            (
                self.s(cx + (r as f32 * rad.cos()) as i32),
                self.s(cy - (r as f32 * rad.sin()) as i32),
            )
        };
        let (x1, y1) = pt(start_deg);
        let (x2, y2) = pt(end_deg);
        // SAFETY: pen dibuat-dipakai-dihapus; Arc menggambar berlawanan arah
        // jarum jam dari titik awal ke akhir.
        unsafe {
            let pen = CreatePen(PS_SOLID, self.s(width).max(1), COLORREF(color.colorref()));
            let old = SelectObject(self.hdc, HGDIOBJ(pen.0));
            let _ = Arc(
                self.hdc,
                self.s(cx - r),
                self.s(cy - r),
                self.s(cx + r),
                self.s(cy + r),
                x1,
                y1,
                x2,
                y2,
            );
            SelectObject(self.hdc, old);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }
    fn polygon(&mut self, pts: &[(i32, i32)], fill: Rgb) {
        let points: Vec<POINT> = pts
            .iter()
            .map(|(x, y)| POINT {
                x: self.s(*x),
                y: self.s(*y),
            })
            .collect();
        // SAFETY: brush/pen sewarna dibuat-dipakai-dihapus; points hidup
        // selama Polygon.
        unsafe {
            let brush = CreateSolidBrush(COLORREF(fill.colorref()));
            let pen = CreatePen(PS_SOLID, 1, COLORREF(fill.colorref()));
            let old_b = SelectObject(self.hdc, HGDIOBJ(brush.0));
            let old_p = SelectObject(self.hdc, HGDIOBJ(pen.0));
            let _ = Polygon(self.hdc, &points);
            SelectObject(self.hdc, old_b);
            SelectObject(self.hdc, old_p);
            let _ = DeleteObject(HGDIOBJ(brush.0));
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }
    /// Logo Ompong: cincin gradien bercelah di kanan-atas.
    fn logo(&mut self, cx: i32, cy: i32, r: i32) {
        // Cincin gradien bercelah kanan-atas; lebar gores cukup ramping
        // agar celah tetap terlihat pada ukuran kecil.
        let width = (r * 2 / 7).max(2);
        for i in 0..40 {
            let a0 = 58.0 + i as f32 * 8.6;
            if a0 > 360.0 + 16.0 {
                break;
            }
            let color = theme::gradient_at(i as f32 / 40.0);
            self.arc(cx, cy, r, a0, a0 + 8.8, color, width);
        }
    }
    /// Lingkaran terisi gradien merek horizontal (tombol cari beranda).
    fn gradient_circle(&mut self, cx: i32, cy: i32, r: i32) {
        let rc = RECT {
            left: self.s(cx - r),
            top: self.s(cy - r),
            right: self.s(cx + r),
            bottom: self.s(cy + r),
        };
        // SAFETY: region elips klip dibuat-dipakai-dihapus; klip dipulihkan
        // sebelum region dihapus, seperti gradient_pill.
        unsafe {
            let rgn = CreateEllipticRgn(rc.left, rc.top, rc.right + 1, rc.bottom + 1);
            SelectClipRgn(self.hdc, Some(rgn));
            self.gradient_fill(rc, &theme::GRADIENT);
            SelectClipRgn(self.hdc, None);
            let _ = DeleteObject(HGDIOBJ(rgn.0));
        }
    }
    /// Ubin membulat bergradasi vertikal dua warna (tile shortcut/bookmark).
    fn gradient_tile(&mut self, r: Rect, radius: i32, top: Rgb, bottom: Rgb) {
        let rc = self.rect(r);
        // SAFETY: klip round-rect dibuat-dipakai-dihapus seperti di atas.
        unsafe {
            let d = self.s(radius * 2);
            let rgn = CreateRoundRectRgn(rc.left, rc.top, rc.right + 1, rc.bottom + 1, d, d);
            SelectClipRgn(self.hdc, Some(rgn));
            let rows = (rc.bottom - rc.top).max(1);
            for i in 0..rows {
                let color = top.lerp(bottom, i as f32 / rows.max(1) as f32);
                let brush = CreateSolidBrush(COLORREF(color.colorref()));
                let strip = RECT {
                    left: rc.left,
                    top: rc.top + i,
                    right: rc.right,
                    bottom: rc.top + i + 1,
                };
                FillRect(self.hdc, &strip, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            SelectClipRgn(self.hdc, None);
            let _ = DeleteObject(HGDIOBJ(rgn.0));
        }
    }
    /// Logo tile shortcut/bookmark: tanda khas tiap layanan, bukan huruf
    /// polos di atas kotak datar. Digambar vektor sederhana (bukan aset
    /// merek) agar rapi pada ukuran kecil maupun besar.
    fn tile_logo(&mut self, name: &str, r: Rect) {
        let cx = r.x + r.w / 2;
        let cy = r.y + r.h / 2;
        let u = r.w.min(r.h) / 2;
        match name {
            "YouTube" => {
                self.gradient_tile(r, r.w / 4, Rgb::hex(0x8B5CF6), Rgb::hex(0x6D28D9));
                // Tombol putar: segitiga putih di tengah.
                let t = (u / 2).max(3);
                self.polygon(
                    &[(cx - t / 2, cy - t), (cx - t / 2, cy + t), (cx + t, cy)],
                    theme::TEXT,
                );
            }
            "Google" => {
                self.gradient_tile(r, r.w / 4, Rgb::hex(0x4F7CF0), Rgb::hex(0x3B4FD8));
                self.text(
                    r,
                    "G",
                    (r.h * 62 / 100).max(10),
                    700,
                    theme::TEXT,
                    DT_CENTER.0,
                );
                // Aksen empat warna di sudut bawah ubin.
                let cols = [0xEA4335, 0xFBBC05, 0x34A853, 0x4285F4];
                let seg = (r.w / 5).max(2);
                for (i, c) in cols.iter().enumerate() {
                    self.fill(
                        Rect::new(r.x + 3 + i as i32 * seg, r.bottom() - 4, seg - 1, 2),
                        Rgb::hex(*c),
                    );
                }
            }
            "Wikipedia" => {
                self.gradient_tile(r, r.w / 4, Rgb::hex(0xF0644A), Rgb::hex(0xD63A2A));
                self.text(
                    r,
                    "W",
                    (r.h * 58 / 100).max(10),
                    700,
                    theme::TEXT,
                    DT_CENTER.0,
                );
            }
            "Drive" => {
                self.gradient_tile(r, r.w / 4, Rgb::hex(0x2E9BE8), Rgb::hex(0x1B6FD0));
                // Segitiga Drive tiga warna disederhanakan.
                let t = (u * 3 / 5).max(4);
                self.polygon(
                    &[(cx, cy - t), (cx - t, cy + t), (cx + t, cy + t)],
                    Rgb::hex(0xFFCF63),
                );
                self.polygon(
                    &[(cx, cy - t), (cx + t, cy + t), (cx + t / 3, cy + t)],
                    Rgb::hex(0x34A853),
                );
            }
            "GitHub" => {
                self.gradient_tile(r, r.w / 4, Rgb::hex(0x1FA37A), Rgb::hex(0x0E7A5C));
                // Kepala kucing sederhana: lingkaran + dua telinga.
                let hr = (u * 3 / 5).max(4);
                self.polygon(
                    &[
                        (cx - hr, cy - hr / 2),
                        (cx - hr, cy - hr - 2),
                        (cx - hr / 3, cy - hr / 2),
                    ],
                    theme::TEXT,
                );
                self.polygon(
                    &[
                        (cx + hr, cy - hr / 2),
                        (cx + hr, cy - hr - 2),
                        (cx + hr / 3, cy - hr / 2),
                    ],
                    theme::TEXT,
                );
                self.circle(cx, cy, hr, Some(theme::TEXT), theme::TEXT, 1);
                self.circle(
                    cx - hr / 3,
                    cy - 1,
                    1,
                    Some(Rgb::hex(0x0E7A5C)),
                    Rgb::hex(0x0E7A5C),
                    1,
                );
                self.circle(
                    cx + hr / 3,
                    cy - 1,
                    1,
                    Some(Rgb::hex(0x0E7A5C)),
                    Rgb::hex(0x0E7A5C),
                    1,
                );
            }
            _ => {
                let initial = name.chars().next().unwrap_or('O').to_string();
                self.gradient_tile(r, r.w / 4, theme::PANEL2, theme::PANEL);
                self.text(
                    r,
                    &initial,
                    (r.h * 58 / 100).max(10),
                    700,
                    theme::TEXT,
                    DT_CENTER.0,
                );
            }
        }
    }
    fn icon(&mut self, kind: &str, r: Rect, color: Rgb) {
        let cx = r.x + r.w / 2;
        let cy = r.y + r.h / 2;
        let u = r.w.min(r.h) / 2 - 4; // setengah ukuran ikon
        match kind {
            "back" => self.polyline(
                &[(cx + u / 2, cy - u), (cx - u / 2, cy), (cx + u / 2, cy + u)],
                color,
                2,
            ),
            "forward" => self.polyline(
                &[(cx - u / 2, cy - u), (cx + u / 2, cy), (cx - u / 2, cy + u)],
                color,
                2,
            ),
            "reload" => {
                self.arc(cx, cy, u - 1, 40.0, 380.0, color, 2);
                self.polyline(
                    &[
                        (cx + u - 5, cy - u - 2),
                        (cx + u + 1, cy - u + 4),
                        (cx + u - 6, cy - u + 5),
                    ],
                    color,
                    2,
                );
            }
            "home" => {
                self.polyline(&[(cx - u, cy), (cx, cy - u), (cx + u, cy)], color, 2);
                self.polyline(
                    &[
                        (cx - u + 2, cy - 2),
                        (cx - u + 2, cy + u),
                        (cx + u - 2, cy + u),
                        (cx + u - 2, cy - 2),
                    ],
                    color,
                    2,
                );
            }
            "shield" => {
                // Perisai terisi (bukan garis tipis) agar terbaca pada
                // ukuran toolbar 24px, dengan centang kontras di tengah.
                let body = [
                    (cx, cy - u),
                    (cx + u - 1, cy - u + 4),
                    (cx + u - 1, cy + 1),
                    (cx + u - 4, cy + u - 5),
                    (cx, cy + u),
                    (cx - u + 4, cy + u - 5),
                    (cx - u + 1, cy + 1),
                    (cx - u + 1, cy - u + 4),
                ];
                self.polygon(&body, color);
                // Sorotan separuh kiri: kesan permukaan, bukan bidang datar.
                self.polygon(
                    &[
                        (cx, cy - u + 2),
                        (cx - u + 3, cy - u + 5),
                        (cx - u + 3, cy + 1),
                        (cx, cy + u - 3),
                    ],
                    color.lerp(theme::TEXT, 0.22),
                );
                self.polyline(
                    &[(cx - 5, cy - 1), (cx - 1, cy + 4), (cx + 6, cy - 5)],
                    Rgb::hex(0x06231C),
                    3,
                );
            }
            "puzzle" => {
                // Potongan puzzle: badan + knob atas + knob kanan + lekuk
                // bawah + lubang tengah, siluet terbaca di ukuran toolbar.
                let body = Rect::new(cx - u + 3, cy - u + 7, 2 * u - 8, 2 * u - 9);
                self.round(body, 3, color, Some(theme::PANEL2));
                self.circle(cx - 3, cy - u + 6, 5, Some(color), theme::PANEL2, 1);
                self.circle(body.right() - 1, cy + 1, 4, Some(color), theme::PANEL2, 1);
                self.circle(
                    cx - 2,
                    body.bottom() - 1,
                    5,
                    Some(theme::PANEL2),
                    theme::PANEL2,
                    1,
                );
                self.circle(cx - 3, cy + 1, 2, Some(theme::PANEL2), theme::PANEL2, 1);
            }
            "gauge" => {
                self.arc(cx, cy + 2, u, 0.0, 180.0, color, 2);
                self.line(cx, cy + 2, cx + u - 3, cy - u + 3, color, 2);
                self.circle(cx, cy + 2, 2, Some(color), color, 1);
            }
            "moon" => {
                self.arc(cx, cy, u, 60.0, 300.0, color, 2);
                self.arc(cx + u / 2, cy - 2, u - 3, 80.0, 280.0, color, 2);
            }
            "search" => {
                // Kaca pembesar proporsional di semua ukuran: lensa
                // besar di kiri-atas, gagang pendek 45 derajat mulai
                // tepat di tepi lensa (rumus lama membuat lensa mungil
                // dan gagang panjang miring aneh di address bar 20px).
                let r = (u * 3 / 5).max(3);
                let lx = cx - u / 4;
                let ly = cy - u / 4;
                let width = if u >= 9 { 3 } else { 2 };
                self.circle(lx, ly, r, None, color, width);
                let edge = (r as f32 * 0.707) as i32;
                self.line(lx + edge, ly + edge, cx + u - 1, cy + u - 1, color, width);
            }
            "lock" => {
                self.round(
                    Rect::new(cx - u + 3, cy - 1, 2 * u - 6, u + 2),
                    3,
                    theme::PANEL2,
                    Some(color),
                );
                self.arc(cx, cy - 1, u - 4, 0.0, 180.0, color, 2);
            }
            "plus" => {
                self.line(cx - u + 2, cy, cx + u - 2, cy, color, 2);
                self.line(cx, cy - u + 2, cx, cy + u - 2, color, 2);
            }
            "x" => {
                self.line(cx - 5, cy - 5, cx + 5, cy + 5, color, 2);
                self.line(cx + 5, cy - 5, cx - 5, cy + 5, color, 2);
            }
            "dots" => {
                for dx in [-7, 0, 7] {
                    self.circle(cx + dx, cy, 2, Some(color), color, 1);
                }
            }
            "palette" => {
                self.circle(cx, cy, u, None, color, 2);
                for (dx, dy) in [(-4, -3), (3, -5), (5, 2)] {
                    self.circle(cx + dx, cy + dy, 2, Some(color), color, 1);
                }
            }
            "bolt" => self.polygon(
                &[
                    (cx + 2, cy - u),
                    (cx - u + 2, cy + 2),
                    (cx - 1, cy + 2),
                    (cx - 2, cy + u),
                    (cx + u - 2, cy - 2),
                    (cx + 1, cy - 2),
                ],
                color,
            ),
            "gear" => {
                self.circle(cx, cy, u - 3, None, color, 2);
                self.circle(cx, cy, 3, None, color, 2);
                for i in 0..8 {
                    let a = (i as f32 * 45.0).to_radians();
                    self.line(
                        cx + ((u - 2) as f32 * a.cos()) as i32,
                        cy + ((u - 2) as f32 * a.sin()) as i32,
                        cx + (u as f32 * a.cos()) as i32,
                        cy + (u as f32 * a.sin()) as i32,
                        color,
                        2,
                    );
                }
            }
            "download" => {
                self.line(cx, cy - u, cx, cy + u - 4, color, 2);
                self.polyline(
                    &[(cx - 5, cy + u - 9), (cx, cy + u - 3), (cx + 5, cy + u - 9)],
                    color,
                    2,
                );
                self.line(cx - u, cy + u, cx + u, cy + u, color, 2);
            }
            _ => {}
        }
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        for (_, font) in self.fonts.drain() {
            // SAFETY: font cache tidak lagi dipilih ke DC mana pun.
            unsafe {
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
        }
    }
}

pub(crate) fn draw(app: &App, target: HDC) {
    // SAFETY: DC memori + bitmap dibuat, digambar, di-blit, lalu dihapus
    // berurutan; objek bitmap lama dipulihkan sebelum DeleteDC.
    unsafe {
        let mem = CreateCompatibleDC(Some(target));
        let bmp = CreateCompatibleBitmap(target, app.width.max(1), app.height.max(1));
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        {
            let mut p = Painter {
                hdc: mem,
                scale: app.scale,
                fonts: HashMap::new(),
            };
            draw_all(app, &mut p);
        }
        let _ = BitBlt(
            target,
            0,
            0,
            app.width,
            app.height,
            Some(mem),
            0,
            0,
            SRCCOPY,
        );
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
    }
}

fn draw_all(app: &App, p: &mut Painter) {
    let (lw, lh) = app.logical_size();
    let c = app.chrome();
    p.fill(Rect::new(0, 0, lw, lh), theme::CHROME);
    draw_tabs(app, p, &c);
    draw_toolbar(app, p, &c);
    if app.browser.settings.show_bookmark_bar {
        draw_bookmarks(app, p, &c);
    }
    match app.browser.active_tab().view {
        View::Home => draw_home(app, p, c.content),
        View::Web => p.fill(c.content, theme::CHROME2),
        View::Resume => draw_resume(app, p, c.content),
        View::Settings => draw_settings(app, p, c.content),
        View::Downloads => draw_downloads(app, p, c.content),
    }
    if app.browser.active_tab().loading {
        // Garis progres gradien di bawah toolbar.
        let w = (lw / 3).max(120);
        let x = ((app.tick as i32 * 180) % (lw + w)) - w;
        for i in 0..24 {
            let seg = Rect::new(x + w * i / 24, c.content.y - 3, w / 24 + 1, 3);
            p.fill(seg, theme::gradient_at(i as f32 / 23.0));
        }
    }
    if app.browser.shield_panel_open {
        draw_shield_panel(app, p, &c);
    }
    if let Some(status) = &app.browser.status {
        // Toast di tengah-bawah, bukan kiri-bawah: tidak menutupi kaki
        // sidebar pengaturan maupun pill Tab privat/Wallpaper beranda.
        // Lebar dijepit menyisakan ruang kedua sudut itu.
        let max_w = (lw - 368).max(220);
        let w = (status.chars().count() as i32 * 8 + 36).min(max_w);
        let r = Rect::new((lw - w) / 2, lh - 54, w, 38);
        p.round(r, 19, theme::PANEL2, Some(theme::LINE));
        p.text(r.inset(16, 0), status, 13, 600, theme::TEXT, DT_LEFT.0);
    }
}

fn draw_tabs(app: &App, p: &mut Painter, c: &layout::Chrome) {
    for (i, tab) in app.browser.tabs.iter().enumerate() {
        let r = c.tabs[i];
        let active = i == app.browser.active;
        if active {
            p.round(r, 10, theme::PANEL2, None);
            // Garis bawah gradien tab aktif (mockup v2).
            for seg in 0..24 {
                let x = r.x + 34 + (r.w - 68) * seg / 24;
                p.fill(
                    Rect::new(x, r.bottom() - 3, (r.w - 68) / 24 + 1, 3),
                    theme::gradient_at(seg as f32 / 23.0),
                );
            }
        } else if app.hover == Hit::Tab(i) {
            p.round(r, 10, theme::HOVER, None);
        }
        // Ikon tab: logo (beranda), bulan (tidur), perisai (privat), huruf.
        let icon_r = Rect::new(r.x + 10, r.y + 8, 20, 20);
        if tab.private {
            p.icon("shield", icon_r, theme::TEAL);
        } else if tab.view == View::Home {
            p.logo(icon_r.x + 10, icon_r.y + 10, 8);
        } else if tab.core.state != TabState::Live {
            p.icon("moon", icon_r, theme::MUTED2);
        } else {
            let initial = tab.title.chars().next().unwrap_or('O').to_string();
            p.round(
                icon_r,
                6,
                theme::TILE_COLORS[i % theme::TILE_COLORS.len()],
                None,
            );
            p.text(icon_r, &initial, 12, 700, theme::TEXT, DT_CENTER.0);
        }
        let title_color = if active { theme::TEXT } else { theme::MUTED };
        p.text(
            Rect::new(r.x + 38, r.y, r.w - 68, r.h),
            &tab.title,
            14,
            if active { 600 } else { 400 },
            title_color,
            DT_LEFT.0,
        );
        if active || app.hover == Hit::Tab(i) || app.hover == Hit::TabClose(i) {
            p.icon("x", c.tab_close[i].inset(2, 6), theme::MUTED);
        }
    }
    if app.hover == Hit::NewTab {
        p.round(c.new_tab, 8, theme::HOVER, None);
    }
    p.icon("plus", c.new_tab, theme::TEXT);
    // Kontrol jendela.
    let controls = [
        (c.min_btn, Hit::Minimize),
        (c.max_btn, Hit::Maximize),
        (c.close_btn, Hit::CloseWindow),
    ];
    for (r, hit) in controls {
        if app.hover == hit {
            let color = if hit == Hit::CloseWindow {
                theme::DANGER
            } else {
                theme::HOVER
            };
            p.fill(r, color);
        }
        let cx = r.x + r.w / 2;
        let cy = r.y + r.h / 2;
        match hit {
            Hit::Minimize => p.line(cx - 6, cy + 4, cx + 6, cy + 4, theme::TEXT, 2),
            Hit::Maximize => {
                p.round(
                    Rect::new(cx - 6, cy - 6, 12, 12),
                    2,
                    theme::CHROME,
                    Some(theme::TEXT),
                );
            }
            _ => p.icon("x", Rect::new(cx - 8, cy - 8, 16, 16), theme::TEXT),
        }
    }
}

/// Badge angka di sudut kanan-atas ikon toolbar; lebar mengikuti
/// jumlah digit teks badge ("0" sempit, "99+" lebih lebar).
fn draw_badge(p: &mut Painter, anchor: Rect, count: usize) {
    let text = crate::extensions::badge_text(count);
    let w = 14 + text.len() as i32 * 7;
    let badge = Rect::new(anchor.right() - w + 8, anchor.y - 6, w, 16);
    p.round(badge, 8, theme::TEAL, None);
    p.text(badge, &text, 10, 700, Rgb::hex(0x06231C), DT_CENTER.0);
}

fn draw_toolbar(app: &App, p: &mut Painter, c: &layout::Chrome) {
    let tab = app.browser.active_tab();
    let nav = [
        (c.back, "back", tab.can_go_back, Hit::Back),
        (c.forward, "forward", tab.can_go_forward, Hit::Forward),
        (c.reload, "reload", true, Hit::Reload),
        (c.home, "home", true, Hit::Home),
    ];
    for (r, kind, enabled, hit) in nav {
        if app.hover == hit && enabled {
            p.round(r, 9, theme::HOVER, None);
        }
        p.icon(
            kind,
            r.inset(4, 4),
            if enabled { theme::TEXT } else { theme::DIM },
        );
    }
    // Address pill gradien + ikon kunci/cari.
    p.gradient_pill(c.address_pill, theme::ADDR_BG);
    let secure = tab.url.starts_with("https://");
    p.icon(
        if secure { "lock" } else { "search" },
        Rect::new(c.address_pill.x + 12, c.address_pill.y + 10, 20, 20),
        theme::MUTED,
    );
    // Ikon Shield + badge hitungan tab aktif.
    let shield_bg = if app.browser.shield_panel_open {
        theme::HOVER
    } else {
        theme::PANEL2
    };
    p.round(
        c.shield,
        9,
        shield_bg,
        Some(theme::TEAL.lerp(theme::PANEL, 0.4)),
    );
    p.icon(
        "shield",
        c.shield.inset(3, 3),
        if app.browser.settings.shield_enabled {
            theme::TEAL
        } else {
            theme::DIM
        },
    );
    // Badge angka selalu tampil (termasuk 0) seperti mockup v2, agar
    // hitungan Shield/ekstensi terbaca tanpa membuka panel.
    let blocked = app.shared.counters.borrow().stats(tab.id()).total() as usize;
    draw_badge(p, c.shield, blocked);
    // Ikon ekstensi: puzzle teal terisi + badge jumlah terpasang.
    let ext_bg = if app.hover == Hit::Extensions {
        theme::HOVER
    } else {
        theme::PANEL2
    };
    p.round(c.extensions, 9, ext_bg, Some(theme::LINE));
    p.icon("puzzle", c.extensions.inset(3, 3), theme::TEAL);
    draw_badge(p, c.extensions, app.extensions.len());
    // Memory pill.
    p.round(c.memory_pill, 19, theme::PANEL, Some(theme::LINE));
    p.icon(
        "gauge",
        Rect::new(c.memory_pill.x + 10, c.memory_pill.y + 9, 20, 20),
        theme::TEAL,
    );
    p.text(
        Rect::new(
            c.memory_pill.x + 34,
            c.memory_pill.y,
            c.memory_pill.w - 40,
            c.memory_pill.h,
        ),
        &app.browser.memory_pill_text(),
        13,
        600,
        theme::TEXT,
        DT_LEFT.0,
    );
    if app.hover == Hit::Menu {
        p.round(c.menu, 9, theme::HOVER, None);
    }
    p.icon("dots", c.menu, theme::TEXT);
}

fn draw_bookmarks(app: &App, p: &mut Painter, c: &layout::Chrome) {
    let _ = app;
    for (i, b) in model::BOOKMARKS.iter().enumerate() {
        let _ = i;
        let r = c.bookmarks[i];
        if app.hover == Hit::Bookmark(i) {
            p.round(r, 8, theme::HOVER, None);
        }
        let tile = Rect::new(r.x + 4, r.y + 5, 18, 18);
        p.tile_logo(b.name, tile);
        p.text(
            Rect::new(r.x + 28, r.y, r.w - 30, r.h),
            b.name,
            13,
            400,
            theme::TEXT.lerp(theme::MUTED, 0.25),
            DT_LEFT.0,
        );
    }
    p.line(
        0,
        c.content.y - 1,
        c.content.right(),
        c.content.y - 1,
        theme::LINE,
        1,
    );
}

// Cache bitmap wallpaper: render scene murni sekali per ukuran/wallpaper,
// lalu BitBlt. Tanpa cache, gradasi per-piksel digambar ulang tiap detik
// oleh timer jam.
thread_local! {
    static WALLPAPER_CACHE: RefCell<Option<(i32, i32, usize, HBITMAP)>> =
        const { RefCell::new(None) };
}

fn draw_wallpaper(p: &mut Painter, content: Rect, wallpaper_index: usize) {
    let rc = p.rect(content);
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);
    WALLPAPER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let stale = cache
            .as_ref()
            .is_none_or(|(cw, ch, idx, _)| *cw != w || *ch != h || *idx != wallpaper_index);
        if stale {
            if let Some((_, _, _, old)) = cache.take() {
                // SAFETY: bitmap cache lama tidak sedang dipilih ke DC mana
                // pun (DC blit dibuat sesaat dan dihapus di bawah).
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(old.0));
                }
            }
            let pixels = scene::render_wallpaper(w, h, wallpaper_index);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down, sama dengan urutan scene
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            // SAFETY: info valid selama panggilan; bits hasil menunjuk
            // memori DIB sebesar w*h*4 byte yang dimiliki bitmap.
            let bmp =
                unsafe { CreateDIBSection(Some(p.hdc), &info, DIB_RGB_COLORS, &mut bits, None, 0) };
            match bmp {
                Ok(bmp) if !bits.is_null() => {
                    // SAFETY: bits berukuran tepat pixels.len()*4 byte.
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            pixels.as_ptr(),
                            bits as *mut u32,
                            pixels.len(),
                        );
                    }
                    *cache = Some((w, h, wallpaper_index, bmp));
                }
                _ => {
                    // DIB gagal (sumber daya habis): latar polos jujur,
                    // bukan crash; percobaan berikutnya mengulang render.
                    p.fill(content, theme::CHROME2);
                    return;
                }
            }
        }
        if let Some((_, _, _, bmp)) = cache.as_ref() {
            // SAFETY: DC memori dibuat, bitmap cache dipilih, di-blit ke
            // area konten, objek lama dipulihkan, DC dihapus. Bitmap cache
            // sendiri tetap hidup untuk paint berikutnya.
            unsafe {
                let mem = CreateCompatibleDC(Some(p.hdc));
                let old = SelectObject(mem, HGDIOBJ(bmp.0));
                let _ = BitBlt(p.hdc, rc.left, rc.top, w, h, Some(mem), 0, 0, SRCCOPY);
                SelectObject(mem, old);
                let _ = DeleteDC(mem);
            }
        }
    });
}

fn draw_home(app: &App, p: &mut Painter, content: Rect) {
    // Wallpaper: gradasi ber-dither, bulan bercelah+glow, palem, perahu,
    // pantulan air — dirender modul scene murni, di-cache sebagai DIB.
    draw_wallpaper(p, content, app.browser.settings.wallpaper);

    let home = layout::home(content, model::shortcuts().len() + 1);
    // SAFETY: GetLocalTime mengembalikan SYSTEMTIME lokal, tanpa prasyarat.
    let now = unsafe { GetLocalTime() };
    let clock = format!("{:02}:{:02}", now.wHour, now.wMinute);
    // Bayangan lembut jam/sapaan agar terbaca di atas langit terang.
    p.text(
        Rect::new(content.x, home.clock_y + 3, content.w, 120),
        &clock,
        104,
        500,
        Rgb::hex(0x1A1030),
        DT_CENTER.0,
    );
    p.text(
        Rect::new(content.x, home.clock_y, content.w, 120),
        &clock,
        104,
        500,
        theme::TEXT,
        DT_CENTER.0,
    );
    let greet = format!(
        "{}  \u{00b7}  {}",
        model::greeting(now.wHour as u32),
        model::date_line(
            now.wDayOfWeek as u32,
            now.wDay as u32,
            now.wMonth as u32,
            now.wYear as i32
        )
    );
    p.text(
        Rect::new(content.x, home.clock_y + 118, content.w, 30),
        &greet,
        17,
        600,
        theme::TEXT,
        DT_CENTER.0,
    );
    // Search pill gradien + logo + tombol cari lingkaran gradien penuh.
    // Placeholder "Cari di web atau ketik alamat" adalah teks EDIT yang
    // dikelola platform (lihat search_placeholder di mod.rs) agar tampil
    // sama di Windows asli maupun Wine.
    p.gradient_pill(home.search_pill, Rgb::hex(0x12202B));
    p.logo(home.search_pill.x + 34, home.search_pill.y + 31, 13);
    let go_cx = home.search_pill.right() - 32;
    let go_cy = home.search_pill.y + 31;
    p.gradient_circle(go_cx, go_cy, 24);
    p.icon(
        "search",
        Rect::new(go_cx - 13, go_cy - 13, 26, 26),
        Rgb::hex(0x0A2018),
    );
    // Shortcut: tile gelap berbayang + logo berwarna + label.
    for (i, r) in home.shortcuts.iter().enumerate() {
        let tile = Rect::new(r.x, r.y, r.w, r.w);
        // Bayangan jatuh lembut dua lapis.
        p.round(
            Rect::new(tile.x + 2, tile.y + 7, tile.w, tile.h),
            23,
            Rgb::hex(0x0D0A1E),
            None,
        );
        p.round(tile, 23, Rgb::hex(0x1B1530), Some(theme::LINE));
        if let Some(b) = model::shortcuts().get(i) {
            let inner = Rect::new(r.x + 21, r.y + 21, 42, 42);
            p.tile_logo(b.name, inner);
            p.text(
                Rect::new(r.x - 8, tile.bottom() + 6, r.w + 16, 22),
                b.name,
                14,
                600,
                theme::TEXT,
                DT_CENTER.0,
            );
        } else {
            let inner = Rect::new(r.x + 21, r.y + 21, 42, 42);
            p.round(inner, 12, Rgb::hex(0x37314F), None);
            p.icon("plus", inner.inset(10, 10), theme::TEXT);
            p.text(
                Rect::new(r.x - 8, tile.bottom() + 6, r.w + 16, 22),
                "Tambah",
                14,
                600,
                theme::TEXT,
                DT_CENTER.0,
            );
        }
    }
    // Pill sudut: tab privat + wallpaper.
    for (r, kind, label) in [
        (home.private_pill, "moon", "Tab privat"),
        (home.wallpaper_pill, "palette", "Wallpaper"),
    ] {
        p.round(r, 22, Rgb::hex(0x141022), Some(theme::LINE));
        p.icon(kind, Rect::new(r.x + 14, r.y + 12, 20, 20), theme::LIME);
        p.text(
            Rect::new(r.x + 42, r.y, r.w - 46, r.h),
            label,
            14,
            600,
            theme::TEXT,
            DT_LEFT.0,
        );
    }
    if app.browser.active_tab().private {
        p.text(
            Rect::new(content.x, content.y + 14, content.w, 24),
            "Mode privat \u{2014} riwayat & cookie sesi ini tidak disimpan",
            14,
            600,
            theme::LIME,
            DT_CENTER.0,
        );
    }
}

fn draw_resume(app: &App, p: &mut Painter, content: Rect) {
    p.fill(content, theme::CHROME2);
    let tab = app.browser.active_tab();
    let cx = content.x + content.w / 2;
    let cy = content.y + content.h / 2;
    p.icon("moon", Rect::new(cx - 36, cy - 170, 72, 72), theme::MUTED2);
    p.text(
        Rect::new(content.x + 60, cy - 80, content.w - 120, 40),
        &tab.title,
        26,
        600,
        theme::TEXT,
        DT_CENTER.0,
    );
    p.text(
        Rect::new(content.x + 60, cy - 36, content.w - 120, 26),
        &tab.url,
        15,
        400,
        theme::MUTED,
        DT_CENTER.0,
    );
    p.text(
        Rect::new(content.x + 60, cy + 2, content.w - 120, 24),
        "Tab ini tidur agar RAM kecil. Mesin belum memuatnya.",
        14,
        400,
        theme::MUTED2,
        DT_CENTER.0,
    );
    let btn = resume_button(content);
    p.gradient_pill(btn, theme::PANEL2);
    p.text(btn, "Muat tab", 16, 700, theme::TEXT, DT_CENTER.0);
}

fn draw_settings(app: &App, p: &mut Painter, content: Rect) {
    p.fill(content, Rgb::hex(0x14101F));
    let rows_data = app.settings_rows();
    let (sidebar, rows) = layout::settings_rows(content, rows_data.len());
    p.round(sidebar, 18, theme::PANEL, None);
    p.logo(sidebar.x + 40, sidebar.y + 42, 17);
    p.text(
        Rect::new(sidebar.x + 68, sidebar.y + 24, 180, 36),
        "Ompong",
        22,
        700,
        theme::TEXT,
        DT_LEFT.0,
    );
    let icons = ["palette", "puzzle", "bolt", "shield", "gear", "download"];
    for (i, name) in SETTINGS_SECTIONS.iter().enumerate() {
        let r = Rect::new(
            sidebar.x + 14,
            sidebar.y + 84 + i as i32 * 54,
            sidebar.w - 28,
            50,
        );
        if i == app.settings_section {
            p.round(r, 12, theme::TEAL.lerp(theme::PANEL, 0.72), None);
            p.fill(Rect::new(sidebar.x, r.y + 12, 4, 26), theme::TEAL);
        }
        p.icon(
            icons[i],
            Rect::new(r.x + 13, r.y + 14, 22, 22),
            if i == app.settings_section {
                theme::TEAL
            } else {
                theme::MUTED
            },
        );
        p.text(
            Rect::new(r.x + 46, r.y, r.w - 52, r.h),
            name,
            16,
            600,
            if i == app.settings_section {
                theme::TEXT
            } else {
                theme::MUTED
            },
            DT_LEFT.0,
        );
    }
    let footer = format!(
        "{} tab · {} tidur\n~{} MB renderer · shell {} MB",
        app.browser.tabs.len(),
        app.browser.sleeping_count(),
        app.browser.estimated_mb(),
        app.shell_mb
    );
    p.text_wrap(
        Rect::new(sidebar.x + 22, sidebar.bottom() - 58, sidebar.w - 44, 48),
        &footer,
        13,
        theme::MUTED2,
    );
    // Hero gradien: GradientFill GDI per segmen stop merek (interpolasi
    // per-piksel oleh GDI), bukan strip FillRect yang ber-pita vertikal.
    let card_x = sidebar.right() + 30;
    let card_w = (content.right() - card_x - 26).max(280);
    let hero = Rect::new(card_x, content.y + 20, card_w, 150);
    // SAFETY: klip round-rect untuk gradien hero, dipulihkan sesudahnya;
    // vertex/mesh GradientFill hidup selama panggilan.
    unsafe {
        let rc = p.rect(hero);
        let rgn = CreateRoundRectRgn(
            rc.left,
            rc.top,
            rc.right + 1,
            rc.bottom + 1,
            p.s(40),
            p.s(40),
        );
        SelectClipRgn(p.hdc, Some(rgn));
        let stops: Vec<Rgb> = theme::GRADIENT
            .iter()
            .map(|c| c.lerp(Rgb::hex(0x2456C8), 0.25))
            .collect();
        p.gradient_fill(rc, &stops);
        SelectClipRgn(p.hdc, None);
        let _ = DeleteObject(HGDIOBJ(rgn.0));
    }
    // Watermark ikon bagian di kanan hero (mockup v2-settings).
    let wm = theme::gradient_at(0.9).lerp(theme::TEXT, 0.45);
    let wm_cx = hero.right() - 96;
    let wm_cy = hero.y + hero.h / 2;
    p.circle(wm_cx, wm_cy, 58, None, wm, 2);
    p.circle(wm_cx, wm_cy, 42, None, wm, 2);
    p.icon(
        icons[app.settings_section],
        Rect::new(wm_cx - 24, wm_cy - 24, 48, 48),
        wm,
    );
    p.text(
        Rect::new(hero.x + 38, hero.y + 30, hero.w - 76, 48),
        SETTINGS_SECTIONS[app.settings_section],
        36,
        600,
        theme::TEXT,
        DT_LEFT.0,
    );
    let subtitle = match app.settings_section {
        0 => "Wallpaper, bilah bookmark, dan tema gelap Ompong",
        1 => "Pasang berkas .crx terverifikasi atau folder unpacked — izin ditampilkan dulu",
        2 => "Tab governor: banyak tab, renderer hidup sedikit",
        3 => "Ompong Shield dan mode privat",
        4 => "Pencarian dan sesi",
        _ => "Folder dan daftar unduhan",
    };
    p.text(
        Rect::new(hero.x + 38, hero.y + 84, hero.w - 76, 28),
        subtitle,
        16,
        400,
        theme::TEXT,
        DT_LEFT.0,
    );
    // Baris pengaturan.
    for (i, row) in rows_data.iter().enumerate() {
        let r = rows[i];
        p.round(r, 16, theme::PANEL, Some(theme::LINE));
        p.text(
            Rect::new(r.x + 22, r.y + 6, r.w - 200, 26),
            &row.label,
            16,
            600,
            theme::TEXT,
            DT_LEFT.0,
        );
        p.text(
            Rect::new(r.x + 22, r.y + 30, r.w - 200, 22),
            &row.value,
            13,
            400,
            theme::MUTED,
            DT_LEFT.0,
        );
        if let Some(on) = row.toggle {
            let sw = Rect::new(r.right() - 76, r.y + 15, 52, 28);
            p.round(
                sw,
                14,
                if on { theme::TEAL } else { Rgb::hex(0x453E63) },
                None,
            );
            let knob_x = if on { sw.right() - 25 } else { sw.x + 3 };
            p.circle(
                knob_x + 11,
                sw.y + 14,
                11,
                Some(theme::TEXT),
                theme::TEXT,
                1,
            );
        } else {
            // Label sesuai aksi baris (Pasang/Pilih/Buka/...), bukan
            // "Ubah" untuk semua; baris info tanpa label aksi.
            let label = super::setting_action_label(row.action);
            if !label.is_empty() {
                p.text(
                    Rect::new(r.right() - 140, r.y, 116, r.h),
                    label,
                    14,
                    600,
                    theme::TEAL,
                    DT_RIGHT.0,
                );
            }
        }
        if matches!(row.action, super::SettingAction::ExtensionItem(_)) {
            let (_, delete) = layout::extension_row_buttons(r);
            p.round(delete, 16, Rgb::hex(0x3A1F2E), Some(theme::DANGER));
            p.text(delete, "Hapus", 13, 600, theme::DANGER, DT_CENTER.0);
        }
    }
}

fn draw_downloads(app: &App, p: &mut Painter, content: Rect) {
    p.fill(content, Rgb::hex(0x14101F));
    p.text(
        Rect::new(content.x + 40, content.y + 28, 500, 44),
        "Unduhan",
        32,
        600,
        theme::TEXT,
        DT_LEFT.0,
    );
    if app.browser.downloads.is_empty() {
        p.icon(
            "download",
            Rect::new(content.x + 40, content.y + 96, 36, 36),
            theme::MUTED2,
        );
        p.text(
            Rect::new(content.x + 88, content.y + 100, content.w - 128, 28),
            "Belum ada unduhan sesi ini.",
            16,
            400,
            theme::MUTED,
            DT_LEFT.0,
        );
        return;
    }
    let rows = download_rows(content, app.browser.downloads.len());
    for (i, d) in app.browser.downloads.iter().enumerate() {
        let r = rows[i];
        p.round(r, 14, theme::PANEL, Some(theme::LINE));
        p.icon(
            "download",
            Rect::new(r.x + 16, r.y + 16, 28, 28),
            theme::TEAL,
        );
        p.text(
            Rect::new(r.x + 58, r.y + 8, r.w - 230, 24),
            &d.file_name,
            15,
            600,
            theme::TEXT,
            DT_LEFT.0,
        );
        p.text(
            Rect::new(r.x + 58, r.y + 32, r.w - 230, 20),
            &format!("{} · {}", d.progress_text(), d.url),
            12,
            400,
            theme::MUTED,
            DT_LEFT.0,
        );
        let btn = Rect::new(r.right() - 150, r.y + 12, 126, 32);
        p.round(btn, 16, theme::PANEL2, Some(theme::LINE));
        p.text(
            btn,
            if d.state == DownloadState::Running {
                "Batalkan"
            } else {
                "Buka folder"
            },
            13,
            600,
            theme::TEXT,
            DT_CENTER.0,
        );
    }
}

fn draw_shield_panel(app: &App, p: &mut Painter, c: &layout::Chrome) {
    let panel = layout::shield_panel(c.content, c.shield);
    p.round(panel, 18, Rgb::hex(0x1E1A30), Some(theme::LINE));
    let tab = app.browser.active_tab();
    let stats = app.shared.counters.borrow().stats(tab.id());
    p.icon(
        "shield",
        Rect::new(panel.x + 20, panel.y + 18, 36, 36),
        theme::TEAL,
    );
    p.text(
        Rect::new(panel.x + 66, panel.y + 16, panel.w - 150, 26),
        "Ompong Shield",
        17,
        700,
        theme::TEXT,
        DT_LEFT.0,
    );
    let host = ompong_core::shield::host_of(&tab.url);
    p.text(
        Rect::new(panel.x + 66, panel.y + 42, panel.w - 150, 20),
        &if host.is_empty() {
            "Beranda — belum ada situs".into()
        } else {
            format!(
                "{host} · {}",
                if app.browser.settings.shield_enabled {
                    "aktif"
                } else {
                    "mati"
                }
            )
        },
        12,
        400,
        theme::MUTED,
        DT_LEFT.0,
    );
    let on = app.browser.settings.shield_enabled;
    let sw = Rect::new(panel.right() - 76, panel.y + 22, 52, 28);
    p.round(
        sw,
        14,
        if on { theme::TEAL } else { Rgb::hex(0x453E63) },
        None,
    );
    p.circle(
        if on { sw.right() - 14 } else { sw.x + 14 },
        sw.y + 14,
        11,
        Some(theme::TEXT),
        theme::TEXT,
        1,
    );
    p.text(
        Rect::new(panel.x + 22, panel.y + 78, 150, 52),
        &stats.total().to_string(),
        42,
        600,
        theme::TEXT,
        DT_LEFT.0,
    );
    p.text(
        Rect::new(panel.x + 110, panel.y + 102, 220, 24),
        "diblokir di tab ini",
        13,
        400,
        theme::MUTED,
        DT_LEFT.0,
    );
    let chips = [
        format!("Iklan {}", stats.ads),
        format!("Pelacak {}", stats.trackers),
        format!(
            "Lainnya {}",
            stats.social + stats.fingerprinting + stats.other
        ),
    ];
    let mut x = panel.x + 22;
    for chip in chips {
        let w = chip.chars().count() as i32 * 8 + 28;
        let r = Rect::new(x, panel.y + 140, w, 30);
        p.round(r, 15, theme::TEAL.lerp(theme::PANEL, 0.82), None);
        p.text(r, &chip, 13, 600, Rgb::hex(0x8FF0D8), DT_CENTER.0);
        x += w + 8;
    }
    let filters = app
        .engines
        .get(&tab.id())
        .map(|e| e.filters_registered)
        .unwrap_or(0);
    let lines = [
        (
            "Daftar filter bawaan",
            format!("{} domain aturan", app.shield_domains.len()),
        ),
        (
            "Filter terdaftar di tab ini",
            format!("{filters} pola WebView2"),
        ),
        ("Cookie pihak ketiga", "Mengikuti profil WebView2".into()),
        ("Naikkan ke HTTPS", "Aktif untuk ketikan pengguna".into()),
    ];
    let mut y = panel.y + 192;
    for (label, value) in lines {
        p.line(
            panel.x + 22,
            y - 6,
            panel.right() - 22,
            y - 6,
            theme::LINE,
            1,
        );
        p.text(
            Rect::new(panel.x + 22, y, panel.w - 44, 22),
            label,
            14,
            600,
            theme::TEXT,
            DT_LEFT.0,
        );
        p.text(
            Rect::new(panel.x + 22, y + 22, panel.w - 44, 20),
            &value,
            12,
            400,
            theme::MUTED,
            DT_LEFT.0,
        );
        y += 52;
    }
    p.text_wrap(
        Rect::new(panel.x + 22, panel.bottom() - 52, panel.w - 44, 44),
        "Iklan yang menyatu dengan stream video tidak selalu bisa dipisah. \
         Shield memblokir jaringan yang cocok dengan daftar filter.",
        11,
        theme::MUTED,
    );
}
