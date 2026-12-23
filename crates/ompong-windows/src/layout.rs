//! Geometri chrome (satuan logis/DIP, mengikuti mockup v2) + hit-testing
//! murni. Platform mengalikan dengan skala DPI dan menggambar hasilnya.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
    pub fn inset(&self, dx: i32, dy: i32) -> Rect {
        Rect::new(
            self.x + dx,
            self.y + dy,
            (self.w - 2 * dx).max(0),
            (self.h - 2 * dy).max(0),
        )
    }
}

pub const TAB_STRIP_H: i32 = 46;
pub const TOOLBAR_H: i32 = 54;
pub const BOOKMARK_H: i32 = 36;
pub const TAB_ACTIVE_W: i32 = 276;
pub const TAB_W: i32 = 196;
pub const TAB_MIN_W: i32 = 72;
pub const WIN_BTN_W: i32 = 46;

#[derive(Debug, Clone, PartialEq)]
pub struct Chrome {
    pub tabs: Vec<Rect>,
    pub tab_close: Vec<Rect>,
    pub new_tab: Rect,
    pub min_btn: Rect,
    pub max_btn: Rect,
    pub close_btn: Rect,
    pub back: Rect,
    pub forward: Rect,
    pub reload: Rect,
    pub home: Rect,
    pub address_pill: Rect,
    pub address_edit: Rect,
    pub shield: Rect,
    pub extensions: Rect,
    pub memory_pill: Rect,
    pub menu: Rect,
    pub bookmarks: Vec<Rect>,
    pub content: Rect,
}

/// Lebar tab menyusut merata saat tab banyak (ratusan tab tetap muat strip;
/// yang tidak muat dipotong dari kanan — daftar tab penuh belum ada).
pub fn tab_widths(available: i32, count: usize, active: usize) -> Vec<i32> {
    if count == 0 {
        return Vec::new();
    }
    let gap = 6;
    let total_gap = gap * (count as i32 - 1);
    let ideal: Vec<i32> = (0..count)
        .map(|i| if i == active { TAB_ACTIVE_W } else { TAB_W })
        .collect();
    let ideal_total: i32 = ideal.iter().sum();
    if ideal_total + total_gap <= available {
        return ideal;
    }
    let each = ((available - total_gap) / count as i32).max(TAB_MIN_W);
    (0..count)
        .map(|i| {
            if i == active {
                (each + 40).min(TAB_ACTIVE_W)
            } else {
                each
            }
        })
        .collect()
}

pub fn chrome(
    width: i32,
    height: i32,
    tab_count: usize,
    active: usize,
    show_bookmarks: bool,
    bookmark_count: usize,
) -> Chrome {
    let width = width.max(480);
    let height = height.max(360);
    // --- tab strip ---
    let close_btn = Rect::new(width - WIN_BTN_W, 0, WIN_BTN_W, TAB_STRIP_H);
    let max_btn = Rect::new(width - 2 * WIN_BTN_W, 0, WIN_BTN_W, TAB_STRIP_H);
    let min_btn = Rect::new(width - 3 * WIN_BTN_W, 0, WIN_BTN_W, TAB_STRIP_H);
    let avail = min_btn.x - 10 - 44; // ruang tab + tombol +
    let widths = tab_widths(avail, tab_count, active);
    let mut tabs = Vec::new();
    let mut tab_close = Vec::new();
    let mut x = 10;
    for w in widths {
        let r = Rect::new(x, 6, w, 36);
        tab_close.push(Rect::new(r.right() - 28, 6, 24, 36));
        tabs.push(r);
        x += w + 6;
    }
    let new_tab = Rect::new(x, 7, 32, 32);
    // --- toolbar ---
    let ty = TAB_STRIP_H + 10;
    let back = Rect::new(12, ty, 34, 34);
    let forward = Rect::new(50, ty, 34, 34);
    let reload = Rect::new(88, ty, 34, 34);
    let home = Rect::new(126, ty, 34, 34);
    let menu = Rect::new(width - 46, ty, 34, 34);
    let memory_pill = Rect::new(menu.x - 168, ty - 2, 160, 38);
    let extensions = Rect::new(memory_pill.x - 40, ty + 1, 32, 32);
    let shield = Rect::new(extensions.x - 40, ty + 1, 32, 32);
    let addr_x = home.right() + 8;
    let address_pill = Rect::new(
        addr_x,
        TAB_STRIP_H + 7,
        (shield.x - 10 - addr_x).max(120),
        40,
    );
    let address_edit = Rect::new(
        address_pill.x + 40,
        address_pill.y + 9,
        (address_pill.w - 56).max(40),
        22,
    );
    // --- bookmark bar ---
    let mut bookmarks = Vec::new();
    let content_y = if show_bookmarks {
        let by = TAB_STRIP_H + TOOLBAR_H;
        let mut bx = 16;
        for _ in 0..bookmark_count {
            bookmarks.push(Rect::new(bx, by + 4, 118, 28));
            bx += 128;
        }
        by + BOOKMARK_H
    } else {
        TAB_STRIP_H + TOOLBAR_H
    };
    let content = Rect::new(0, content_y, width, (height - content_y).max(0));
    Chrome {
        tabs,
        tab_close,
        new_tab,
        min_btn,
        max_btn,
        close_btn,
        back,
        forward,
        reload,
        home,
        address_pill,
        address_edit,
        shield,
        extensions,
        memory_pill,
        menu,
        bookmarks,
        content,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Tab(usize),
    TabClose(usize),
    NewTab,
    Minimize,
    Maximize,
    CloseWindow,
    Back,
    Forward,
    Reload,
    Home,
    Address,
    Shield,
    Extensions,
    MemoryPill,
    Menu,
    Bookmark(usize),
    Content,
    /// Area seret jendela (tab strip kosong).
    Drag,
    None,
}

pub fn hit_test(c: &Chrome, px: i32, py: i32) -> Hit {
    for (i, r) in c.tab_close.iter().enumerate() {
        if r.contains(px, py) && c.tabs[i].contains(px, py) {
            return Hit::TabClose(i);
        }
    }
    for (i, r) in c.tabs.iter().enumerate() {
        if r.contains(px, py) {
            return Hit::Tab(i);
        }
    }
    let simple = [
        (c.new_tab, Hit::NewTab),
        (c.min_btn, Hit::Minimize),
        (c.max_btn, Hit::Maximize),
        (c.close_btn, Hit::CloseWindow),
        (c.back, Hit::Back),
        (c.forward, Hit::Forward),
        (c.reload, Hit::Reload),
        (c.home, Hit::Home),
        (c.address_pill, Hit::Address),
        (c.shield, Hit::Shield),
        (c.extensions, Hit::Extensions),
        (c.memory_pill, Hit::MemoryPill),
        (c.menu, Hit::Menu),
    ];
    for (r, hit) in simple {
        if r.contains(px, py) {
            return hit;
        }
    }
    for (i, r) in c.bookmarks.iter().enumerate() {
        if r.contains(px, py) {
            return Hit::Bookmark(i);
        }
    }
    if py < TAB_STRIP_H {
        return Hit::Drag;
    }
    if c.content.contains(px, py) {
        return Hit::Content;
    }
    Hit::None
}

/// Geometri beranda di dalam rect konten.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeLayout {
    pub clock_y: i32,
    pub search_pill: Rect,
    pub search_edit: Rect,
    pub shortcuts: Vec<Rect>,
    pub private_pill: Rect,
    pub wallpaper_pill: Rect,
}

pub fn home(content: Rect, shortcut_count: usize) -> HomeLayout {
    let cx = content.x + content.w / 2;
    // Mockup v2: jam mulai ~15% tinggi konten, search pill tepat di bawah
    // sapaan (bukan jauh di tengah), shortcut menempel di bawahnya.
    let clock_y = content.y + (content.h * 15 / 100).clamp(40, 112);
    let search_w = 764.min(content.w * 88 / 100).max(280);
    let search_pill = Rect::new(cx - search_w / 2, clock_y + 158, search_w, 62);
    let search_edit = Rect::new(
        search_pill.x + 64,
        search_pill.y + 18,
        (search_pill.w - 140).max(80),
        26,
    );
    let tile = 84;
    let gap = 34;
    let total = shortcut_count as i32 * tile + (shortcut_count.saturating_sub(1)) as i32 * gap;
    let mut shortcuts = Vec::new();
    let mut sx = cx - total / 2;
    for _ in 0..shortcut_count {
        shortcuts.push(Rect::new(sx, search_pill.bottom() + 44, tile, tile + 30));
        sx += tile + gap;
    }
    HomeLayout {
        clock_y,
        search_pill,
        search_edit,
        shortcuts,
        private_pill: Rect::new(content.x + 20, content.bottom() - 64, 148, 44),
        wallpaper_pill: Rect::new(content.right() - 168, content.bottom() - 64, 148, 44),
    }
}

/// Panel Shield melayang di bawah ikon perisai (mockup: 384 lebar).
pub fn shield_panel(content: Rect, shield: Rect) -> Rect {
    let w = 384.min(content.w - 24).max(280);
    let x = (shield.right() - w).clamp(content.x + 12, content.right() - w - 12);
    Rect::new(x, content.y + 8, w, 430.min(content.h - 16).max(200))
}

/// Baris pengaturan/unduhan: sidebar + kartu isi (mockup settings).
pub fn settings_rows(content: Rect, row_count: usize) -> (Rect, Vec<Rect>) {
    let sidebar = Rect::new(content.x + 26, content.y + 20, 288, (content.h - 46).max(0));
    let card_x = sidebar.right() + 30;
    let card_w = (content.right() - card_x - 26).max(280);
    let mut rows = Vec::new();
    let mut y = content.y + 20 + 150 + 20; // di bawah hero gradien
    for _ in 0..row_count {
        rows.push(Rect::new(card_x, y, card_w, 56));
        y += 64;
    }
    (sidebar, rows)
}

/// Geometri tombol pada baris ekstensi terpasang: saklar aktif/nonaktif di
/// kanan (sama seperti saklar pengaturan lain) dan tombol Hapus di kirinya.
/// Paint dan hit-test memakai rect yang sama persis dari sini.
pub fn extension_row_buttons(row: Rect) -> (Rect, Rect) {
    let toggle = Rect::new(row.right() - 76, row.y + 15, 52, 28);
    let delete = Rect::new(row.right() - 176, row.y + 13, 88, 32);
    (toggle, delete)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_geometry_and_hits() {
        let c = chrome(1440, 900, 2, 0, true, 5);
        assert_eq!(c.tabs[0].w, TAB_ACTIVE_W);
        assert_eq!(c.content.y, TAB_STRIP_H + TOOLBAR_H + BOOKMARK_H);
        assert_eq!(hit_test(&c, c.tabs[1].x + 10, 20), Hit::Tab(1));
        assert_eq!(hit_test(&c, c.tab_close[0].x + 5, 20), Hit::TabClose(0));
        assert_eq!(hit_test(&c, c.back.x + 5, c.back.y + 5), Hit::Back);
        assert_eq!(hit_test(&c, c.shield.x + 5, c.shield.y + 5), Hit::Shield);
        assert_eq!(hit_test(&c, 1430, 10), Hit::CloseWindow);
        assert_eq!(hit_test(&c, 720, 500), Hit::Content);
        assert!(c.address_pill.w > 400);
        assert!(c.address_edit.x > c.address_pill.x);
    }

    #[test]
    fn many_tabs_shrink_but_stay_clickable() {
        let widths = tab_widths(1200, 500, 0);
        assert_eq!(widths.len(), 500);
        assert!(widths.iter().all(|w| *w >= TAB_MIN_W));
        assert!(widths[0] > widths[1], "tab aktif lebih lebar");
        let few = tab_widths(1200, 2, 1);
        assert_eq!(few, vec![TAB_W, TAB_ACTIVE_W]);
    }

    #[test]
    fn extension_buttons_inside_row_and_disjoint() {
        let row = Rect::new(400, 200, 800, 56);
        let (toggle, delete) = extension_row_buttons(row);
        assert!(toggle.right() <= row.right() && toggle.x >= row.x);
        assert!(delete.right() < toggle.x, "Hapus tidak menimpa saklar");
        assert!(delete.contains(delete.x + 4, delete.y + 4));
    }

    #[test]
    fn home_layout_centered() {
        let content = Rect::new(0, 136, 1440, 764);
        let h = home(content, 4);
        assert_eq!(h.search_pill.w, 764);
        assert_eq!(h.search_pill.x + h.search_pill.w / 2, 720);
        assert_eq!(h.shortcuts.len(), 4);
        assert!(h.private_pill.bottom() <= content.bottom());
        let small = home(Rect::new(0, 100, 700, 500), 4);
        assert!(small.search_pill.w <= 700 * 88 / 100);
    }
}
