//! Shell Win32 Ompong: jendela custom-frame gelap, chrome yang digambar
//! sendiri (tab pill/address pill/bookmark/memory pill), beranda native,
//! pengaturan, unduhan, panel Shield. Mesin WebView2 di `webview.rs` dan
//! hanya dimulai saat navigasi web pertama (lazy).
//!
//! Satu-satunya modul `unsafe` di crate ini (bersama `paint`/`webview`);
//! setiap blok `unsafe` didahului komentar SAFETY yang menyebut invariantnya.

pub mod paint;
pub mod webview;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use ompong_core::shield::{Shield, TabCounters};
use ompong_core::tabs::{Action as GovernorAction, TabState};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2BrowserExtension, ICoreWebView2Controller,
    ICoreWebView2DownloadOperation, ICoreWebView2Environment,
};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateSolidBrush, EndPaint, InvalidateRect, ScreenToClient,
    UpdateWindow, HFONT, PAINTSTRUCT,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{EM_SETCUEBANNER, EM_SETSEL};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_ESCAPE, VK_F5, VK_LEFT, VK_MENU, VK_RIGHT,
    VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::Shell::{
    DefSubclassProc, SHBrowseForFolderW, SHGetPathFromIDListW, SetWindowSubclass, ShellExecuteW,
    BROWSEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::extensions::{self, InstalledExtension};
use crate::layout::{self, Chrome, Hit, Rect};
use crate::model::{self, Browser, Destination, Settings, View};
use crate::theme::{self, Rgb};

pub(crate) const WM_ENGINE: u32 = WM_APP + 1;
pub(crate) const WM_EDIT: u32 = WM_APP + 2;
const TIMER_ID: usize = 1;

const MENU_NEW_TAB: usize = 1001;
const MENU_PRIVATE: usize = 1002;
const MENU_SETTINGS: usize = 1003;
const MENU_DOWNLOADS: usize = 1004;
const MENU_BOOKMARKS: usize = 1005;
const MENU_QUIT: usize = 1006;
const MENU_EXTENSIONS: usize = 1007;

/// Placeholder search beranda: teks EDIT yang dikelola shell (bukan cue
/// banner, yang tidak dirender Wine dan hilang saat fokus).
pub(crate) const SEARCH_PLACEHOLDER: &str = "Cari di web atau ketik alamat";

/// Keadaan bersama dengan callback WebView2 (semua di thread UI yang sama).
pub(crate) struct Shared {
    pub shield_enabled: Cell<bool>,
    pub download_dir: RefCell<String>,
    pub counters: RefCell<TabCounters>,
}

pub(crate) struct Engine {
    pub controller: ICoreWebView2Controller,
    pub webview: ICoreWebView2,
    pub page_host: Rc<RefCell<String>>,
    pub filters_registered: usize,
    /// Handler+filter Shield sudah terpasang di controller ini (handler-nya
    /// sendiri tetap menghormati saklar bersama saat dimatikan).
    pub shield_wired: bool,
    /// URL navigasi yang dimulai aplikasi sendiri (ketikan pengguna/bookmark/
    /// upgrade https) dan sudah lolos resolusi model: `NavigationStarting`
    /// mengizinkannya sekali, walau keputusan typed=false akan menolaknya
    /// (mis. `file:` yang diketik eksplisit).
    pub allowed_nav: Rc<RefCell<Option<String>>>,
    /// Target upgrade https terakhir; redirect https->http berulang ke target
    /// yang sama diblokir agar tidak berputar.
    pub upgrade_guard: Rc<RefCell<Option<String>>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingAction {
    Wallpaper,
    BookmarkBar,
    SearchEngine,
    Shield,
    MaxLive,
    RamBudget,
    SuspendAfter,
    DownloadDir,
    RestoreSession,
    /// Baris informasi saja (tanpa aksi/label tombol).
    Info,
    InstallCrx,
    InstallFolder,
    RefreshExtensions,
    ExtensionItem(usize),
    PrivateTab,
    DownloadsOpen,
}

pub(crate) struct SettingRow {
    pub label: String,
    pub value: String,
    pub action: SettingAction,
    pub toggle: Option<bool>,
}

/// Label tombol kanan baris pengaturan sesuai aksinya; kosong untuk
/// baris info/saklar. "Ubah" hanya untuk nilai yang memang diubah.
pub(crate) fn setting_action_label(action: SettingAction) -> &'static str {
    match action {
        SettingAction::Wallpaper | SettingAction::SearchEngine => "Ganti \u{203a}",
        SettingAction::InstallCrx | SettingAction::InstallFolder => "Pasang \u{203a}",
        SettingAction::RefreshExtensions => "Muat ulang \u{203a}",
        SettingAction::MaxLive | SettingAction::RamBudget | SettingAction::SuspendAfter => {
            "Ubah \u{203a}"
        }
        SettingAction::DownloadDir => "Pilih \u{203a}",
        SettingAction::PrivateTab | SettingAction::DownloadsOpen => "Buka \u{203a}",
        SettingAction::BookmarkBar
        | SettingAction::Shield
        | SettingAction::RestoreSession
        | SettingAction::ExtensionItem(_)
        | SettingAction::Info => "",
    }
}

pub(crate) const SETTINGS_SECTIONS: &[&str] = &[
    "Tampilan", "Ekstensi", "Performa", "Privasi", "Umum", "Unduhan",
];

pub(crate) struct App {
    pub hwnd: HWND,
    pub addr_edit: HWND,
    pub search_edit: HWND,
    pub browser: Browser,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
    pub hover: Hit,
    pub env: Option<ICoreWebView2Environment>,
    pub env_pending: bool,
    pub pending_tabs: Vec<u64>,
    pub engines: HashMap<u64, Engine>,
    pub shield: Rc<Shield>,
    pub shield_domains: Vec<String>,
    pub shared: Rc<Shared>,
    pub download_ops: HashMap<u64, ICoreWebView2DownloadOperation>,
    pub settings_section: usize,
    /// Daftar ekstensi profil default dari WebView2 (cermin logika murni).
    pub extensions: Vec<InstalledExtension>,
    /// Handle COM ekstensi per ID untuk Enable/Remove.
    pub ext_handles: HashMap<String, ICoreWebView2BrowserExtension>,
    /// Status host ekstensi untuk baris pengaturan (jujur, bukan klaim).
    pub ext_status: String,
    /// Offset gulir daftar ekstensi (baris pertama yang tampil).
    pub ext_offset: usize,
    /// Pengguna membuka UI ekstensi: host profil harus disiapkan.
    pub ext_wanted: bool,
    /// Controller tersembunyi pemilik profil default bila belum ada tab web
    /// biasa; dibuat hanya atas permintaan UI ekstensi (lazy tetap berlaku
    /// untuk beranda biasa).
    pub ext_host: Option<(ICoreWebView2Controller, ICoreWebView2)>,
    pub ext_host_pending: bool,
    /// Folder ekstensi yang sudah disetujui dialog izin, menunggu profil.
    pub ext_pending_install: Option<PathBuf>,
    /// Teks search EDIT saat ini adalah placeholder, bukan ketikan.
    pub search_placeholder: bool,
    edit_font: HFONT,
    edit_font_scale: f32,
    pub shell_mb: u64,
    pub data_dir: PathBuf,
    started: Instant,
    tick: u64,
}

impl App {
    pub fn now(&self) -> u64 {
        self.started.elapsed().as_secs()
    }
    pub fn chrome(&self) -> Chrome {
        let (w, h) = self.logical_size();
        layout::chrome(
            w,
            h,
            self.browser.tabs.len(),
            self.browser.active,
            self.browser.settings.show_bookmark_bar,
            model::BOOKMARKS.len(),
        )
    }
    pub fn logical_size(&self) -> (i32, i32) {
        (
            (self.width as f32 / self.scale).round() as i32,
            (self.height as f32 / self.scale).round() as i32,
        )
    }
    pub fn to_logical(&self, px: i32, py: i32) -> (i32, i32) {
        (
            (px as f32 / self.scale).round() as i32,
            (py as f32 / self.scale).round() as i32,
        )
    }
    pub fn invalidate(&self) {
        // SAFETY: hwnd jendela utama yang hidup selama App ada; rect None =
        // seluruh client area, erase=false karena paint double-buffered.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn display_url(&self) -> String {
        let t = self.browser.active_tab();
        match t.view {
            View::Home => String::new(),
            View::Settings => "ompong://pengaturan".into(),
            View::Downloads => "ompong://unduhan".into(),
            View::Web | View::Resume => t.url.clone(),
        }
    }

    /// Samakan posisi/visibilitas EDIT dan controller dengan layout + view.
    fn ensure_edit_font(&mut self) {
        if (self.edit_font_scale - self.scale).abs() < 0.01 && !self.edit_font.0.is_null() {
            return;
        }
        let face = wide("Segoe UI");
        // SAFETY: font baru dibuat lalu dipasang ke kedua EDIT; font lama
        // dihapus setelah tidak dipakai EDIT mana pun.
        unsafe {
            let font = windows::Win32::Graphics::Gdi::CreateFontW(
                -(15.0 * self.scale).round() as i32,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                windows::Win32::Graphics::Gdi::DEFAULT_CHARSET,
                windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS,
                windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS,
                windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY,
                0,
                PCWSTR(face.as_ptr()),
            );
            for edit in [self.addr_edit, self.search_edit] {
                let _ = SendMessageW(
                    edit,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            if !self.edit_font.0.is_null() {
                let _ = windows::Win32::Graphics::Gdi::DeleteObject(
                    windows::Win32::Graphics::Gdi::HGDIOBJ(self.edit_font.0),
                );
            }
            self.edit_font = font;
            self.edit_font_scale = self.scale;
        }
    }

    pub fn sync_children(&mut self, force_addr_text: bool) {
        self.ensure_edit_font();
        let c = self.chrome();
        let s = self.scale;
        let place = |hwnd: HWND, r: Rect, visible: bool| {
            // SAFETY: hwnd anak milik jendela utama; koordinat fisik hasil
            // skala DPI dari rect logis yang valid.
            unsafe {
                let _ = MoveWindow(
                    hwnd,
                    (r.x as f32 * s).round() as i32,
                    (r.y as f32 * s).round() as i32,
                    (r.w as f32 * s).round() as i32,
                    (r.h as f32 * s).round() as i32,
                    true,
                );
                let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
            }
        };
        place(self.addr_edit, c.address_edit, true);
        let home = layout::home(c.content, model::shortcuts().len() + 1);
        let on_home = self.browser.active_tab().view == View::Home;
        place(self.search_edit, home.search_edit, on_home);
        if on_home {
            self.refresh_search_placeholder();
        }
        // Teks address: jangan timpa ketikan pengguna yang sedang fokus.
        // SAFETY: GetFocus tidak punya prasyarat selain thread UI.
        let addr_focused = unsafe { GetFocus() } == self.addr_edit;
        if force_addr_text || !addr_focused {
            set_edit_text(self.addr_edit, &self.display_url());
        }
        // Controller: hanya tab aktif yang tampil, bounds = rect konten.
        let active_id = self.browser.active_tab().id();
        let show_web = self.browser.active_tab().view == View::Web;
        let bounds = RECT {
            left: (c.content.x as f32 * s).round() as i32,
            top: (c.content.y as f32 * s).round() as i32,
            right: (c.content.right() as f32 * s).round() as i32,
            bottom: (c.content.bottom() as f32 * s).round() as i32,
        };
        for (id, engine) in &self.engines {
            // SAFETY: controller hidup di map; bounds di dalam client area.
            unsafe {
                let _ = engine.controller.SetBounds(bounds);
                let _ = engine.controller.SetIsVisible(show_web && *id == active_id);
            }
        }
        self.invalidate();
    }

    /// Teks yang benar-benar diketik pengguna (address/search bar) atau
    /// perintah internal aplikasi: satu-satunya jalur `typed_by_user=true`.
    pub fn navigate_input(&mut self, text: &str) {
        let dest = model::resolve_input(text, self.browser.settings.search_engine, true);
        self.apply_destination(dest);
    }

    /// URL bukan ketikan: bookmark/shortcut. `file:`/`chrome-extension:`/
    /// `ompong://` dari sini ditolak model.
    pub fn navigate_bookmark(&mut self, url: &str) {
        let dest = model::resolve_input(url, self.browser.settings.search_engine, false);
        self.apply_destination(dest);
    }

    /// `window.open` dari halaman: tab baru HANYA bila URL lolos kebijakan
    /// typed=false; yang ditolak tidak meninggalkan tab kosong.
    pub fn open_page_window(&mut self, url: &str, private: bool) {
        let dest = model::resolve_input(url, self.browser.settings.search_engine, false);
        match dest {
            Destination::Web(_) => {
                let now = self.now();
                self.browser.new_tab(now, private);
                self.apply_destination(dest);
            }
            other => self.apply_destination(other),
        }
    }

    fn apply_destination(&mut self, dest: Destination) {
        let now = self.now();
        if self.browser.navigate_active(dest, now) {
            self.ensure_active_engine();
        }
        self.sync_children(true);
        self.save_session();
    }

    /// Pastikan controller tab aktif ada (membuat environment bila perlu).
    /// Inilah satu-satunya jalan mesin WebView2 dimulai: lazy.
    pub fn ensure_active_engine(&mut self) {
        let tab = self.browser.active_tab();
        if tab.view != View::Web {
            return;
        }
        let (id, private, url) = (tab.id(), tab.private, tab.url.clone());
        if let Some(engine) = self.engines.get(&id) {
            // Controller sudah ada: resume bila tidur, lalu navigasi.
            if self.browser.active_tab().core.state == TabState::Suspended {
                webview::resume(engine);
                self.browser.mark_live(id, self.now());
            }
            webview::navigate(engine, &url);
            return;
        }
        if !self.pending_tabs.contains(&id) {
            self.pending_tabs.push(id);
        }
        if self.env.is_none() {
            if !self.env_pending {
                self.env_pending = true;
                webview::create_environment(self.hwnd, &self.data_dir);
            }
        } else {
            self.create_pending_controllers();
        }
        let _ = private;
    }

    pub fn create_pending_controllers(&mut self) {
        let Some(env) = self.env.clone() else { return };
        let pending = std::mem::take(&mut self.pending_tabs);
        for id in pending {
            let Some(tab) = self.browser.tabs.iter().find(|t| t.id() == id) else {
                continue;
            };
            if tab.view != View::Web || self.engines.contains_key(&id) {
                continue;
            }
            if let Err(e) = webview::create_controller(self.hwnd, &env, id, tab.private) {
                self.browser.status = Some(e);
                if let Some(t) = self.browser.tab_mut(id) {
                    t.view = View::Home;
                    t.loading = false;
                }
            }
        }
    }

    pub fn activate(&mut self, index: usize) {
        let now = self.now();
        self.browser.activate(index, now);
        let tab = self.browser.active_tab();
        if tab.view == View::Web {
            // Tab web yang controller-nya masih ada: resume/navigasi ulang
            // hanya bila tidur; bila Live cukup tampilkan.
            if tab.core.state == TabState::Suspended {
                if let Some(engine) = self.engines.get(&tab.id()) {
                    webview::resume(engine);
                }
                let id = tab.id();
                self.browser.mark_live(id, now);
            } else if !self.engines.contains_key(&tab.id()) {
                self.ensure_active_engine();
            }
        }
        self.sync_children(true);
    }

    pub fn new_tab(&mut self, private: bool) {
        let now = self.now();
        self.browser.new_tab(now, private);
        self.sync_children(true);
        self.focus_search_or_addr();
    }

    pub fn close_tab(&mut self, index: usize) {
        let now = self.now();
        if let Some(id) = self.browser.close_tab(index, now) {
            if let Some(engine) = self.engines.remove(&id) {
                webview::close(engine);
            }
            self.pending_tabs.retain(|p| *p != id);
            self.shared.counters.borrow_mut().reset_tab(id);
        }
        self.sync_children(true);
        self.save_session();
    }

    pub fn focus_addr(&mut self) {
        set_edit_text(self.addr_edit, &self.display_url());
        // SAFETY: edit anak hidup; EM_SETSEL memilih semua teks.
        unsafe {
            let _ = SetFocus(Some(self.addr_edit));
            let _ = SendMessageW(self.addr_edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }
    pub fn focus_search_or_addr(&mut self) {
        // Mockup v2: karet di address bar, placeholder search beranda
        // terlihat. Mengetik langsung tetap menuju alamat/pencarian.
        self.focus_addr();
    }

    /// Samakan teks placeholder search dengan keadaan fokus/isi EDIT.
    /// Placeholder adalah teks sungguhan berflag agar tampil identik di
    /// Windows dan Wine (cue banner tidak dirender Wine).
    pub fn refresh_search_placeholder(&mut self) {
        // SAFETY: GetFocus tanpa prasyarat di thread UI.
        let focused = unsafe { GetFocus() } == self.search_edit;
        if focused {
            if self.search_placeholder {
                set_edit_text(self.search_edit, "");
                self.search_placeholder = false;
            }
            return;
        }
        if !self.search_placeholder && edit_text(self.search_edit).is_empty() {
            set_edit_text(self.search_edit, SEARCH_PLACEHOLDER);
            self.search_placeholder = true;
        }
    }

    pub fn go_back(&mut self) {
        if let Some(e) = self.active_engine() {
            webview::go_back(e);
        }
    }
    pub fn go_forward(&mut self) {
        if let Some(e) = self.active_engine() {
            webview::go_forward(e);
        }
    }
    pub fn reload_or_stop(&mut self) {
        let loading = self.browser.active_tab().loading;
        if let Some(e) = self.active_engine() {
            if loading {
                webview::stop(e);
            } else {
                webview::reload(e);
            }
        } else if self.browser.active_tab().view == View::Resume {
            self.load_resume_tab();
        }
    }
    fn active_engine(&self) -> Option<&Engine> {
        self.engines.get(&self.browser.active_tab().id())
    }
    pub fn load_resume_tab(&mut self) {
        let url = self.browser.active_tab().url.clone();
        if url.is_empty() {
            return;
        }
        // URL sesi bukan ketikan: berkas sesi yang diubah tangan tidak boleh
        // membuka file:/chrome-extension: hanya dengan klik Resume.
        let dest = model::resolve_input(&url, self.browser.settings.search_engine, false);
        self.apply_destination(dest);
    }

    /// Eksekusi tindakan governor core: suspend sungguhan / tutup controller.
    pub fn governor_tick(&mut self) {
        let now = self.now();
        let actions = self.browser.governor_tick(now);
        for action in actions {
            match action {
                GovernorAction::Suspend(id) => {
                    if let Some(engine) = self.engines.get(&id) {
                        webview::try_suspend(self.hwnd, engine, id);
                    }
                }
                GovernorAction::Discard(id) => {
                    if let Some(engine) = self.engines.remove(&id) {
                        webview::close(engine);
                    }
                }
            }
        }
        if !self.browser.tabs.is_empty() {
            self.sync_children(false);
        }
    }

    pub fn settings_rows(&self) -> Vec<SettingRow> {
        let s = &self.browser.settings;
        let row = |label: &str, value: String, action, toggle| SettingRow {
            label: label.into(),
            value,
            action,
            toggle,
        };
        match self.settings_section {
            0 => vec![
                row(
                    "Wallpaper beranda",
                    theme::wallpaper(s.wallpaper).name.into(),
                    SettingAction::Wallpaper,
                    None,
                ),
                row(
                    "Bilah bookmark",
                    if s.show_bookmark_bar {
                        "Tampil"
                    } else {
                        "Sembunyi"
                    }
                    .into(),
                    SettingAction::BookmarkBar,
                    Some(s.show_bookmark_bar),
                ),
                row(
                    "Tema",
                    "Gelap (bawaan Ompong)".into(),
                    SettingAction::Info,
                    None,
                ),
            ],
            1 => {
                let mut rows = vec![
                    row(
                        "Pasang ekstensi (.crx)",
                        "Tanda tangan CRX3 diverifikasi, izin ditampilkan sebelum pasang".into(),
                        SettingAction::InstallCrx,
                        None,
                    ),
                    row(
                        "Pasang folder unpacked",
                        "Folder berisi manifest.json; izin ditampilkan sebelum pasang".into(),
                        SettingAction::InstallFolder,
                        None,
                    ),
                    row(
                        "Daftar ekstensi profil",
                        self.ext_status.clone(),
                        SettingAction::RefreshExtensions,
                        None,
                    ),
                ];
                // Jendela 6 baris agar muat layar; daftar penuh bisa
                // digulir (roda tetikus/PageUp/PageDown di bagian ini),
                // indikator posisi selalu dinyatakan bila ada sisanya.
                let (start, end) =
                    extensions::list_window(self.extensions.len(), self.ext_offset, 6);
                for (i, ext) in self.extensions[start..end].iter().enumerate() {
                    rows.push(row(
                        &ext.name,
                        extensions::row_value(ext),
                        SettingAction::ExtensionItem(start + i),
                        Some(ext.enabled),
                    ));
                }
                if self.extensions.len() > 6 {
                    rows.push(row(
                        "Daftar ekstensi",
                        format!(
                            "Menampilkan {}\u{2013}{} dari {} \u{00b7} gulir roda tetikus atau PageUp/PageDown untuk sisanya",
                            start + 1,
                            end,
                            self.extensions.len()
                        ),
                        SettingAction::Info,
                        None,
                    ));
                }
                rows
            }
            2 => vec![
                row(
                    "Maksimum tab hidup",
                    format!("{} renderer", s.max_live),
                    SettingAction::MaxLive,
                    None,
                ),
                row(
                    "Anggaran RAM renderer",
                    if s.ram_budget_mb == 0 {
                        "Tanpa batas".into()
                    } else {
                        format!("{} MB", s.ram_budget_mb)
                    },
                    SettingAction::RamBudget,
                    None,
                ),
                row(
                    "Tidurkan tab setelah",
                    format!("{} detik tak dilihat", s.suspend_after_secs),
                    SettingAction::SuspendAfter,
                    None,
                ),
                row(
                    "Mesin WebView2",
                    if self.browser.engine_started {
                        "Sudah jalan (lazy, sejak situs pertama)"
                    } else {
                        "Belum jalan — beranda native"
                    }
                    .into(),
                    SettingAction::Info,
                    None,
                ),
            ],
            3 => vec![
                row(
                    "Ompong Shield",
                    if s.shield_enabled { "Aktif" } else { "Mati" }.into(),
                    SettingAction::Shield,
                    Some(s.shield_enabled),
                ),
                row(
                    "Tab privat baru",
                    "InPrivate WebView2, tidak masuk sesi".into(),
                    SettingAction::PrivateTab,
                    None,
                ),
                row(
                    "Telemetri Ompong",
                    "Mati, tanpa saklar tersembunyi".into(),
                    SettingAction::Info,
                    None,
                ),
            ],
            4 => vec![
                row(
                    "Mesin pencari",
                    model::Settings::default().search_engine.to_string(),
                    SettingAction::SearchEngine,
                    None,
                ),
                row(
                    "Pulihkan sesi saat mulai",
                    if s.restore_session {
                        "Ya, lazy (tab tidur)"
                    } else {
                        "Tidak"
                    }
                    .into(),
                    SettingAction::RestoreSession,
                    Some(s.restore_session),
                ),
            ],
            _ => vec![
                row(
                    "Folder unduhan",
                    if s.download_dir.is_empty() {
                        "Downloads bawaan Windows".into()
                    } else {
                        s.download_dir.clone()
                    },
                    SettingAction::DownloadDir,
                    None,
                ),
                row(
                    "Daftar unduhan",
                    format!("{} berkas sesi ini", self.browser.downloads.len()),
                    SettingAction::DownloadsOpen,
                    None,
                ),
            ],
        }
        .into_iter()
        .map(|mut r| {
            if r.action == SettingAction::SearchEngine {
                r.value = ompong_core::policy::SEARCH_ENGINES[s
                    .search_engine
                    .min(ompong_core::policy::SEARCH_ENGINES.len() - 1)]
                .0
                .into();
            }
            r
        })
        .collect()
    }

    pub fn apply_setting(&mut self, action: SettingAction) {
        let s = &mut self.browser.settings;
        match action {
            SettingAction::Wallpaper => {
                s.wallpaper = (s.wallpaper + 1) % theme::WALLPAPERS.len();
            }
            SettingAction::BookmarkBar => s.show_bookmark_bar = !s.show_bookmark_bar,
            SettingAction::SearchEngine => {
                s.search_engine = (s.search_engine + 1) % ompong_core::policy::SEARCH_ENGINES.len();
            }
            SettingAction::Shield => {
                s.shield_enabled = !s.shield_enabled;
                let enabled = s.shield_enabled;
                self.shared.shield_enabled.set(enabled);
                if enabled {
                    // Tab yang sudah hidup saat Shield dinyalakan ikut
                    // didaftarkan filternya sekarang, bukan menunggu tab
                    // berikutnya; handler lama yang sudah terpasang cukup
                    // membaca saklar bersama.
                    let wired = self.wire_shield_on_live_engines();
                    self.browser.status = Some(if wired > 0 {
                        format!("Shield aktif — filter dipasang ke {wired} tab yang sudah hidup")
                    } else {
                        "Shield aktif".into()
                    });
                } else {
                    self.browser.status = Some("Shield dimatikan".into());
                }
            }
            SettingAction::MaxLive => s.cycle_max_live(),
            SettingAction::RamBudget => s.cycle_ram_budget(),
            SettingAction::SuspendAfter => {
                s.suspend_after_secs = match s.suspend_after_secs {
                    0..=29 => 30,
                    30..=59 => 60,
                    60..=179 => 180,
                    _ => 15,
                };
            }
            SettingAction::RestoreSession => {
                s.restore_session = !s.restore_session;
                if !s.restore_session {
                    // Restore dimatikan: sesi lama dihapus sekarang, bukan
                    // dibiarkan menunggu di disk.
                    let _ = std::fs::remove_file(self.data_dir.join("session.txt"));
                }
            }
            SettingAction::DownloadDir => {
                if let Some(dir) = pick_folder(self.hwnd, "Pilih folder unduhan Ompong") {
                    self.browser.settings.download_dir = dir.clone();
                    *self.shared.download_dir.borrow_mut() = dir;
                }
            }
            SettingAction::PrivateTab => {
                self.new_tab(true);
                return;
            }
            SettingAction::DownloadsOpen => {
                let now = self.now();
                self.browser.navigate_active(Destination::Downloads, now);
            }
            SettingAction::Info => {}
            SettingAction::InstallCrx => self.install_crx_flow(),
            SettingAction::InstallFolder => self.install_folder_flow(),
            SettingAction::RefreshExtensions => {
                self.ext_wanted = true;
                self.ensure_extension_host();
            }
            SettingAction::ExtensionItem(i) => self.toggle_extension(i),
        }
        self.save_settings();
        self.sync_children(false);
    }

    /// Daftarkan handler+filter Shield ke controller hidup yang belum punya.
    /// Mengembalikan jumlah tab yang baru dipasangi.
    fn wire_shield_on_live_engines(&mut self) -> usize {
        let Some(env) = self.env.clone() else {
            return 0;
        };
        let ids: Vec<u64> = self
            .engines
            .iter()
            .filter(|(_, e)| !e.shield_wired)
            .map(|(id, _)| *id)
            .collect();
        let mut wired = 0;
        for id in ids {
            let registered = match self.engines.get(&id) {
                Some(engine) => webview::register_shield(
                    self.hwnd,
                    &env,
                    self.shield.clone(),
                    self.shared.clone(),
                    &self.shield_domains,
                    id,
                    engine,
                ),
                None => continue,
            };
            if let Some(engine) = self.engines.get_mut(&id) {
                engine.shield_wired = true;
                engine.filters_registered = registered;
                wired += 1;
            }
        }
        wired
    }

    /// Profil default (bukan InPrivate) sebagai Profile7 bila sudah ada
    /// controller tab biasa atau host ekstensi tersembunyi.
    pub fn extension_profile(
        &self,
    ) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile7> {
        if let Some((_, webview)) = &self.ext_host {
            return webview::profile7(webview);
        }
        // Tab privat memakai profil InPrivate terpisah: ekstensi tidak
        // dipasang ke sana.
        for tab in &self.browser.tabs {
            if !tab.private {
                if let Some(engine) = self.engines.get(&tab.id()) {
                    return webview::profile7(&engine.webview);
                }
            }
        }
        None
    }

    /// Siapkan host ekstensi atas permintaan eksplisit pengguna: buat
    /// environment bila perlu, lalu controller tersembunyi pemilik profil
    /// default, lalu muat daftar (+ pasang yang menunggu persetujuan).
    /// Beranda biasa tidak pernah memanggil ini, jadi lazy start utuh.
    pub fn ensure_extension_host(&mut self) {
        if let Some(profile) = self.extension_profile() {
            self.refresh_extensions(&profile);
            if let Some(folder) = self.ext_pending_install.take() {
                webview::add_extension(self.hwnd, &profile, &folder);
                self.ext_status = "Memasang ekstensi ke profil WebView2\u{2026}".into();
            }
            self.invalidate();
            return;
        }
        if self.ext_host.is_some() {
            // Host sudah ada tetapi Profile7 tidak tersedia: runtime
            // WebView2 terlalu tua untuk API ekstensi. Berhenti di sini,
            // jangan membuat controller host berulang-ulang.
            self.ext_status =
                "Runtime WebView2 terlalu tua untuk ekstensi (ICoreWebView2Profile7 tidak tersedia); perbarui Microsoft Edge WebView2 Runtime"
                    .into();
            self.log_line(&self.ext_status.clone());
            self.invalidate();
            return;
        }
        self.ext_status = "Menyiapkan profil WebView2 untuk ekstensi\u{2026}".into();
        if self.env.is_none() {
            if !self.env_pending {
                self.env_pending = true;
                webview::create_environment(self.hwnd, &self.data_dir);
            }
        } else if !self.ext_host_pending {
            if let Some(env) = self.env.clone() {
                self.ext_host_pending = true;
                if let Err(e) = webview::create_ext_host(self.hwnd, &env) {
                    self.ext_host_pending = false;
                    self.ext_status = e;
                }
            }
        }
        self.invalidate();
    }

    pub fn refresh_extensions(
        &mut self,
        profile: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile7,
    ) {
        self.ext_status = "Memuat daftar ekstensi dari profil\u{2026}".into();
        webview::list_extensions(self.hwnd, profile);
    }

    fn toggle_extension(&mut self, index: usize) {
        let Some(ext) = self.extensions.get(index).cloned() else {
            return;
        };
        match self.ext_handles.get(&ext.id) {
            Some(handle) => {
                webview::set_extension_enabled(self.hwnd, handle, &ext.id, !ext.enabled);
                self.ext_status = format!(
                    "{} ekstensi \u{201c}{}\u{201d}\u{2026}",
                    if ext.enabled {
                        "Menonaktifkan"
                    } else {
                        "Mengaktifkan"
                    },
                    ext.name
                );
            }
            None => {
                self.ext_status = "Handle ekstensi belum dimuat; muat ulang daftar dulu".into();
                self.ext_wanted = true;
                self.ensure_extension_host();
            }
        }
        self.invalidate();
    }

    pub fn remove_extension(&mut self, index: usize) {
        let Some(ext) = self.extensions.get(index).cloned() else {
            return;
        };
        let text = format!(
            "Hapus ekstensi \u{201c}{}\u{201d} ({}) dari profil Ompong?\n\n\
             Ekstensi dan data lokalnya di profil ini akan dihapus WebView2.",
            ext.name, ext.id
        );
        if !confirm_dialog(self.hwnd, "Hapus ekstensi", &text) {
            return;
        }
        match self.ext_handles.get(&ext.id) {
            Some(handle) => {
                webview::remove_extension(self.hwnd, handle, &ext.id);
                self.ext_status = format!("Menghapus \u{201c}{}\u{201d}\u{2026}", ext.name);
            }
            None => {
                self.ext_status = "Handle ekstensi belum dimuat; muat ulang daftar dulu".into();
            }
        }
        self.invalidate();
    }

    /// Alur pasang .crx: pilih berkas -> verifikasi CRX3+manifest core ->
    /// dialog izin -> ekstrak aman ke data dir -> AddBrowserExtension.
    fn install_crx_flow(&mut self) {
        let Some(path) = pick_crx_file(self.hwnd) else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                self.browser.status = Some(format!("Berkas CRX tidak terbaca: {e}"));
                self.invalidate();
                return;
            }
        };
        let (plan, crx) = match extensions::plan_from_crx(&bytes) {
            Ok(v) => v,
            Err(e) => {
                message_dialog(self.hwnd, "Ekstensi ditolak", &e);
                self.ext_status = e;
                self.invalidate();
                return;
            }
        };
        let source = format!("berkas {}", path.display());
        if !confirm_dialog(self.hwnd, "Izin ekstensi", &plan.dialog_text(&source)) {
            self.ext_status = "Pemasangan dibatalkan pengguna".into();
            self.invalidate();
            return;
        }
        // Ekstrak ke folder khusus per ID+versi; path tiap berkas sudah
        // divalidasi ZIP core dan diperiksa ulang di sini.
        let dest = self
            .data_dir
            .join("extensions")
            .join(format!("{}-{}", crx.id, plan.version));
        if let Err(e) = extensions::extract_crx(&dest, &crx) {
            message_dialog(self.hwnd, "Ekstensi gagal diekstrak", &e);
            self.ext_status = e;
            self.invalidate();
            return;
        }
        self.queue_install(dest);
    }

    /// Alur pasang folder unpacked: pilih folder -> baca manifest.json ->
    /// validator core -> dialog izin -> AddBrowserExtension(folder).
    fn install_folder_flow(&mut self) {
        let Some(folder) = pick_folder(self.hwnd, "Pilih folder ekstensi (berisi manifest.json)")
        else {
            return;
        };
        let manifest_path = PathBuf::from(&folder).join("manifest.json");
        let text = match std::fs::read_to_string(&manifest_path) {
            Ok(t) => t,
            Err(e) => {
                let msg = format!("manifest.json tidak ditemukan/terbaca di folder itu: {e}");
                message_dialog(self.hwnd, "Folder bukan ekstensi", &msg);
                self.ext_status = msg;
                self.invalidate();
                return;
            }
        };
        let plan = match extensions::plan_from_manifest_text(&text) {
            Ok(p) => p,
            Err(e) => {
                message_dialog(self.hwnd, "Ekstensi ditolak", &e);
                self.ext_status = e;
                self.invalidate();
                return;
            }
        };
        let source = format!("folder {folder}");
        if !confirm_dialog(self.hwnd, "Izin ekstensi", &plan.dialog_text(&source)) {
            self.ext_status = "Pemasangan dibatalkan pengguna".into();
            self.invalidate();
            return;
        }
        self.queue_install(PathBuf::from(folder));
    }

    fn queue_install(&mut self, folder: PathBuf) {
        self.ext_pending_install = Some(folder);
        self.ext_wanted = true;
        self.ensure_extension_host();
    }

    /// Catat diagnostik mesin/ekstensi ke data dir agar kegagalan runtime
    /// (mis. WebView2 tidak ada di Wine) punya bukti persis, bukan tebakan.
    pub fn log_line(&self, line: &str) {
        use std::io::Write;
        let _ = std::fs::create_dir_all(&self.data_dir);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.data_dir.join("ompong.log"))
        {
            let _ = writeln!(f, "{line}");
        }
    }

    pub fn save_settings(&self) {
        let _ = std::fs::create_dir_all(&self.data_dir);
        let _ = std::fs::write(
            self.data_dir.join("settings.txt"),
            self.browser.settings.serialize(),
        );
    }
    pub fn save_session(&self) {
        if !self.browser.settings.restore_session {
            // Restore mati: jangan simpan, dan hapus sesi lama yang mungkin
            // tertinggal dari sebelum pengaturan dimatikan.
            let _ = std::fs::remove_file(self.data_dir.join("session.txt"));
            return;
        }
        let (lines, active) = self.browser.session_lines();
        let _ = std::fs::create_dir_all(&self.data_dir);
        let mut text = format!("active={active}\n");
        for line in lines {
            text.push_str(&line);
            text.push('\n');
        }
        let _ = std::fs::write(self.data_dir.join("session.txt"), text);
    }
    pub fn shutdown(&mut self) {
        self.save_settings();
        self.save_session();
        for (_, engine) in self.engines.drain() {
            webview::close(engine);
        }
        if let Some((controller, _)) = self.ext_host.take() {
            // SAFETY: controller host ditutup sekali saat shutdown.
            unsafe {
                let _ = controller.SetIsVisible(false);
                let _ = controller.Close();
            }
        }
    }
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_edit_text(hwnd: HWND, text: &str) {
    let w = wide(text);
    // SAFETY: buffer UTF-16 NUL-terminated hidup selama panggilan.
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
    }
}

fn edit_text(hwnd: HWND) -> String {
    // SAFETY: edit hidup; panjang ditanya dulu lalu buffer sebesar itu +1.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

fn pick_folder(owner: HWND, title_text: &str) -> Option<String> {
    let title = wide(title_text);
    let info = BROWSEINFOW {
        hwndOwner: owner,
        lpszTitle: PCWSTR(title.as_ptr()),
        ulFlags: 0x0001 | 0x0040, // BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE
        ..Default::default()
    };
    // SAFETY: info + title hidup selama panggilan modal; PIDL hasil dibebaskan
    // dengan CoTaskMemFree sesuai kontrak SHBrowseForFolderW.
    unsafe {
        let pidl = SHBrowseForFolderW(&info);
        if pidl.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, &mut buf).as_bool();
        windows::Win32::System::Com::CoTaskMemFree(Some(pidl as *const _));
        if !ok {
            return None;
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

/// Dialog Ya/Tidak dengan bawaan "Tidak" (Enter tidak memasang apa pun).
fn confirm_dialog(owner: HWND, title: &str, text: &str) -> bool {
    let title_w = wide(title);
    let text_w = wide(text);
    // SAFETY: string UTF-16 NUL-terminated hidup selama panggilan modal.
    let result = unsafe {
        MessageBoxW(
            Some(owner),
            PCWSTR(text_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    result == IDYES
}

fn message_dialog(owner: HWND, title: &str, text: &str) {
    let title_w = wide(title);
    let text_w = wide(text);
    // SAFETY: seperti confirm_dialog.
    unsafe {
        let _ = MessageBoxW(
            Some(owner),
            PCWSTR(text_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

/// Pemilih berkas .crx bawaan Windows.
fn pick_crx_file(owner: HWND) -> Option<PathBuf> {
    // Filter berpasangan label/pola, diakhiri NUL ganda.
    let filter: Vec<u16> = "Ekstensi Chrome (*.crx)\0*.crx\0Semua berkas (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = wide("Pilih berkas ekstensi .crx");
    let mut file = vec![0u16; 1024];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: windows::core::PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // SAFETY: semua buffer hidup selama panggilan modal; lpstrFile menunjuk
    // buffer file yang cukup besar dan diisi path NUL-terminated oleh dialog.
    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let end = file.iter().position(|c| *c == 0).unwrap_or(file.len());
    if end == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&file[..end])))
}

pub(crate) fn open_in_explorer(path: &str) {
    let verb = wide("open");
    let file = wide("explorer.exe");
    let params = wide(&format!("/select,\"{path}\""));
    // SAFETY: semua string UTF-16 NUL-terminated hidup selama panggilan.
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn shell_memory_mb() -> u64 {
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: counters diinisialisasi dengan cb yang benar; handle proses
    // sendiri selalu valid.
    unsafe {
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb).is_ok() {
            return (counters.WorkingSetSize / (1024 * 1024)) as u64;
        }
    }
    0
}

fn data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local).join("Ompong");
        }
    }
    std::env::temp_dir().join("Ompong")
}

fn load_browser(dir: &std::path::Path, settings: &Settings) -> Browser {
    let mut browser = Browser::new(0);
    if !settings.restore_session {
        let _ = std::fs::remove_file(dir.join("session.txt"));
    }
    if settings.restore_session {
        if let Ok(text) = std::fs::read_to_string(dir.join("session.txt")) {
            let mut active = 0usize;
            let mut saved = Vec::new();
            for line in text.lines() {
                if let Some(v) = line.strip_prefix("active=") {
                    active = v.parse().unwrap_or(0);
                } else if let Some((title, url)) = line.split_once('\t') {
                    if !url.is_empty() {
                        saved.push((title.to_string(), url.to_string()));
                    }
                }
            }
            browser = Browser::restore(0, &saved, active);
        }
    }
    browser.settings = settings.clone();
    browser
}

/// Jalankan shell. Mengembalikan Err hanya untuk kegagalan awal (jendela/COM).
pub fn run() -> Result<(), String> {
    // SAFETY: dipanggil sekali di thread utama sebelum jendela dibuat;
    // WebView2 mewajibkan apartment STA.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| format!("CoInitializeEx gagal: {e}"))?;
    }
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let settings = std::fs::read_to_string(dir.join("settings.txt"))
        .map(|t| Settings::parse(&t))
        .unwrap_or_default();
    let browser = load_browser(&dir, &settings);

    // SAFETY: GetModuleHandleW(None) = modul proses sendiri, selalu valid.
    let instance = unsafe { GetModuleHandleW(None) }.map_err(|e| e.to_string())?;
    let class_name = w!("OmpongBrowserWindow");
    // SAFETY: WNDCLASSW diisi lengkap; wndproc 'static; brush latar gelap
    // dimiliki kelas (tidak dibebaskan, hidup seumur proses).
    let atom = unsafe {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: CreateSolidBrush(COLORREF(theme::CHROME.colorref())),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc)
    };
    if atom == 0 {
        return Err("RegisterClassW gagal".into());
    }
    // Frame kustom: popup + thick frame (resize/snap native), tanpa caption
    // sistem; min/max/close digambar sendiri di tab strip seperti mockup.
    let style = WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
    // SAFETY: kelas terdaftar; parameter lain standar, lpParam kosong karena
    // App dipasang ke GWLP_USERDATA sebelum jendela ditampilkan.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("Ompong Browser"),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1440,
            900,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW gagal: {e}"))?;

    // SAFETY: hwnd baru dibuat dan valid.
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let make_edit = |cue: &str, id: usize| -> Result<HWND, String> {
        // SAFETY: kelas EDIT bawaan sistem; anak dari jendela utama.
        let edit = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                100,
                24,
                Some(hwnd),
                Some(HMENU(id as *mut _)),
                Some(instance.into()),
                None,
            )
        }
        .map_err(|e| format!("EDIT gagal: {e}"))?;
        let cue_w = wide(cue);
        // SAFETY: EM_SETCUEBANNER menyalin teks cue; buffer hidup saat kirim.
        unsafe {
            let _ = SendMessageW(
                edit,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(cue_w.as_ptr() as isize)),
            );
            // Subclass untuk Enter/Esc/pintasan; refdata 0 = address, 1 = search.
            let _ = SetWindowSubclass(edit, Some(edit_subclass), 1, 0);
        }
        Ok(edit)
    };
    let addr_edit = make_edit("Cari di web atau ketik alamat", 2001)?;
    let search_edit = make_edit("Cari di web atau ketik alamat", 2002)?;
    // SAFETY: subclass kedua edit dibedakan lewat dwRefData.
    unsafe {
        let _ = SetWindowSubclass(search_edit, Some(edit_subclass), 2, 1);
    }

    let (shield, _rejected) = Shield::from_list(include_str!(
        "../../../../assets/filters/ompong-default.txt"
    ));
    let shield_domains = model::shield_filter_domains(include_str!(
        "../../../../assets/filters/ompong-default.txt"
    ));
    let app = App {
        hwnd,
        addr_edit,
        search_edit,
        browser,
        width: 1440,
        height: 900,
        scale: if scale > 0.0 { scale } else { 1.0 },
        hover: Hit::None,
        env: None,
        env_pending: false,
        pending_tabs: Vec::new(),
        engines: HashMap::new(),
        shield: Rc::new(shield),
        shield_domains,
        shared: Rc::new(Shared {
            shield_enabled: Cell::new(settings.shield_enabled),
            download_dir: RefCell::new(settings.download_dir.clone()),
            counters: RefCell::new(TabCounters::default()),
        }),
        download_ops: HashMap::new(),
        settings_section: 0,
        extensions: Vec::new(),
        ext_handles: HashMap::new(),
        ext_offset: 0,
        ext_status: "Belum dimuat — buka bagian ini untuk memuat daftar dari profil WebView2"
            .into(),
        ext_wanted: false,
        ext_host: None,
        ext_host_pending: false,
        ext_pending_install: None,
        search_placeholder: false,
        edit_font: HFONT(std::ptr::null_mut()),
        edit_font_scale: 0.0,
        shell_mb: shell_memory_mb(),
        data_dir: dir,
        started: Instant::now(),
        tick: 0,
    };
    let boxed = Box::into_raw(Box::new(RefCell::new(app)));
    // SAFETY: boxed unik, dibebaskan di WM_DESTROY; jendela belum ditampilkan
    // sehingga tidak ada pesan yang membaca userdata sebelum ini.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, boxed as isize);
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const _,
            4,
        );
        let _ = SetTimer(Some(hwnd), TIMER_ID, 1000, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
    }
    with_app(hwnd, |app| {
        app.sync_children(true);
        app.focus_search_or_addr();
        // Argumen baris perintah (URL/path lokal) dibuka seperti ketikan
        // pengguna; tanpa argumen beranda native tampil, mesin tetap lazy.
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let Some(input) = model::startup_input(&args) {
            if input.eq_ignore_ascii_case("ompong://ekstensi") {
                app.settings_section = 1;
                app.ext_wanted = true;
                app.navigate_input(&input);
                app.ensure_extension_host();
            } else {
                app.navigate_input(&input);
            }
        }
    });

    let mut msg = MSG::default();
    loop {
        // SAFETY: msg valid; GetMessageW memblokir sampai pesan berikutnya.
        let result = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if result.0 <= 0 {
            break;
        }
        // SAFETY: msg diisi GetMessageW.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

/// Akses App dari userdata. `None` bila belum dipasang atau sedang dipinjam
/// (pesan bersarang dari panggilan Win32 sinkron) — pemanggil harus aman
/// melewatkannya.
fn with_app<R>(hwnd: HWND, f: impl FnOnce(&mut App) -> R) -> Option<R> {
    // SAFETY: userdata hanya pernah diisi Box<RefCell<App>> oleh run() dan
    // dibebaskan di WM_DESTROY setelah pesan terakhir diproses.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut RefCell<App>;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: ptr valid selama jendela hidup (lihat di atas); RefCell menjaga
    // tidak ada dua &mut App bersamaan.
    let cell = unsafe { &*ptr };
    cell.try_borrow_mut().ok().map(|mut app| f(&mut app))
}

extern "system" fn edit_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    refdata: usize,
) -> LRESULT {
    if refdata == 1 && (msg == WM_SETFOCUS || msg == WM_KILLFOCUS) {
        // SAFETY: parent jendela utama; PostMessage asinkron.
        unsafe {
            if let Ok(parent) = GetParent(hwnd) {
                let _ = PostMessageW(
                    Some(parent),
                    WM_EDIT,
                    WPARAM(if msg == WM_SETFOCUS { 4 } else { 5 }),
                    LPARAM(refdata as isize),
                );
            }
        }
    }
    if msg == WM_KEYDOWN {
        let vk = wparam.0 as u32;
        // SAFETY: GetKeyState tanpa prasyarat di thread UI.
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let code: Option<usize> = match (vk, ctrl) {
            (0x0D, _) => Some(if refdata == 1 { 2 } else { 1 }), // Enter
            (0x1B, _) => Some(3),                                // Esc
            _ if ctrl && matches!(vk, 0x54 | 0x57 | 0x4E | 0x4C | 0x52 | 0x4A | 0x09) => {
                Some(100 + vk as usize)
            }
            _ => None,
        };
        if let Some(code) = code {
            // SAFETY: parent adalah jendela utama; PostMessage asinkron,
            // tidak meminjam App dari dalam subclass.
            unsafe {
                if let Ok(parent) = GetParent(hwnd) {
                    let _ = PostMessageW(
                        Some(parent),
                        WM_EDIT,
                        WPARAM(code),
                        LPARAM(refdata as isize),
                    );
                }
            }
            return LRESULT(0);
        }
    }
    // SAFETY: meneruskan ke proc EDIT asli sesuai kontrak subclass.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

fn key_down(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    // SAFETY: GetKeyState tanpa prasyarat di thread UI.
    (unsafe { GetKeyState(vk.0 as i32) }) < 0
}

/// Pintasan bersama (jendela utama, EDIT, accelerator WebView2).
/// `vk` kode virtual-key. Mengembalikan true bila ditangani.
pub(crate) fn handle_shortcut(app: &mut App, vk: u32, ctrl: bool, shift: bool, alt: bool) -> bool {
    const VK_T: u32 = 0x54;
    const VK_W: u32 = 0x57;
    const VK_N: u32 = 0x4E;
    const VK_L: u32 = 0x4C;
    const VK_R: u32 = 0x52;
    const VK_J: u32 = 0x4A;
    match (vk, ctrl, shift, alt) {
        (VK_T, true, false, false) => app.new_tab(false),
        (VK_N, true, true, false) => app.new_tab(true),
        (VK_W, true, false, false) => {
            let i = app.browser.active;
            app.close_tab(i);
        }
        (VK_L, true, false, false) => app.focus_addr(),
        (VK_R, true, false, false) => app.reload_or_stop(),
        (VK_J, true, false, false) => {
            let now = app.now();
            app.browser.navigate_active(Destination::Downloads, now);
            app.sync_children(true);
        }
        (v, true, s, false) if v == VK_TAB.0 as u32 => {
            let now = app.now();
            app.browser.cycle_tab(!s, now);
            let idx = app.browser.active;
            app.activate(idx);
        }
        (v, false, false, true) if v == VK_LEFT.0 as u32 => app.go_back(),
        (v, false, false, true) if v == VK_RIGHT.0 as u32 => app.go_forward(),
        (v, false, false, false) if v == VK_F5.0 as u32 => app.reload_or_stop(),
        (v, false, false, false) if v == VK_ESCAPE.0 as u32 => {
            if app.browser.shield_panel_open {
                app.browser.shield_panel_open = false;
                app.invalidate();
            } else if app.browser.active_tab().loading {
                app.reload_or_stop();
            } else {
                return false;
            }
        }
        // PageUp/PageDown menggulir daftar ekstensi (6 baris tampil).
        (0x21, false, false, false) | (0x22, false, false, false)
            if app.browser.active_tab().view == View::Settings
                && app.settings_section == 1
                && app.extensions.len() > 6 =>
        {
            let max_off = app.extensions.len() - 6;
            app.ext_offset = if vk == 0x22 {
                (app.ext_offset + 6).min(max_off)
            } else {
                app.ext_offset.saturating_sub(6)
            };
            app.invalidate();
        }
        _ => return false,
    }
    true
}

fn show_menu(app: &mut App) {
    let c = app.chrome();
    let mut pt = windows::Win32::Foundation::POINT {
        x: (c.menu.x as f32 * app.scale) as i32,
        y: (c.menu.bottom() as f32 * app.scale) as i32,
    };
    // SAFETY: menu popup dibuat, diisi, ditampilkan modal, lalu dihancurkan;
    // perintah kembali sebagai WM_COMMAND ke jendela utama.
    unsafe {
        let _ = ClientToScreen(app.hwnd, &mut pt);
        if let Ok(menu) = CreatePopupMenu() {
            let add = |id: usize, text: &str| {
                let w = wide(text);
                let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(w.as_ptr()));
            };
            add(MENU_NEW_TAB, "Tab baru\tCtrl+T");
            add(MENU_PRIVATE, "Tab privat baru\tCtrl+Shift+N");
            add(MENU_SETTINGS, "Pengaturan");
            add(MENU_EXTENSIONS, "Ekstensi");
            add(MENU_DOWNLOADS, "Unduhan\tCtrl+J");
            add(
                MENU_BOOKMARKS,
                if app.browser.settings.show_bookmark_bar {
                    "Sembunyikan bilah bookmark"
                } else {
                    "Tampilkan bilah bookmark"
                },
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(MENU_QUIT, "Keluar");
            let _ = SetForegroundWindow(app.hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_TOPALIGN,
                pt.x,
                pt.y,
                None,
                app.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
        }
    }
}

fn on_click(app: &mut App, px: i32, py: i32) {
    let (lx, ly) = app.to_logical(px, py);
    let c = app.chrome();
    // Panel Shield di atas segalanya saat terbuka.
    if app.browser.shield_panel_open {
        let panel = layout::shield_panel(c.content, c.shield);
        if panel.contains(lx, ly) {
            let toggle = Rect::new(panel.right() - 76, panel.y + 22, 52, 28);
            if toggle.contains(lx, ly) {
                app.apply_setting(SettingAction::Shield);
            }
            return;
        }
        app.browser.shield_panel_open = false;
        app.invalidate();
        // klik diteruskan ke bawah
    }
    match layout::hit_test(&c, lx, ly) {
        Hit::Tab(i) => app.activate(i),
        Hit::TabClose(i) => app.close_tab(i),
        Hit::NewTab => app.new_tab(false),
        Hit::Back => app.go_back(),
        Hit::Forward => app.go_forward(),
        Hit::Reload => app.reload_or_stop(),
        Hit::Home => app.navigate_input("ompong://beranda"),
        Hit::Address => app.focus_addr(),
        Hit::Shield => {
            app.browser.shield_panel_open = !app.browser.shield_panel_open;
            app.invalidate();
        }
        Hit::Extensions => {
            app.settings_section = 1;
            app.ext_wanted = true;
            app.navigate_input("ompong://pengaturan");
            app.ensure_extension_host();
        }
        Hit::MemoryPill => {
            app.settings_section = 2;
            app.navigate_input("ompong://pengaturan");
        }
        Hit::Menu => show_menu(app),
        Hit::Bookmark(i) => {
            if let Some(b) = model::BOOKMARKS.get(i) {
                let url = b.url.to_string();
                app.navigate_bookmark(&url);
            }
        }
        Hit::Content => on_content_click(app, &c, lx, ly),
        _ => {}
    }
}

fn on_content_click(app: &mut App, c: &Chrome, lx: i32, ly: i32) {
    match app.browser.active_tab().view {
        View::Home => {
            let home = layout::home(c.content, model::shortcuts().len() + 1);
            if home.private_pill.contains(lx, ly) {
                app.new_tab(true);
            } else if home.wallpaper_pill.contains(lx, ly) {
                app.apply_setting(SettingAction::Wallpaper);
            } else if home.search_pill.contains(lx, ly) {
                // SAFETY: edit pencarian anak hidup.
                unsafe {
                    let _ = SetFocus(Some(app.search_edit));
                }
            } else {
                for (i, r) in home.shortcuts.iter().enumerate() {
                    if r.contains(lx, ly) {
                        if let Some(b) = model::shortcuts().get(i) {
                            let url = b.url.to_string();
                            app.navigate_bookmark(&url);
                        } else {
                            app.browser.status =
                                Some("Shortcut kustom belum tersedia di shell ini".into());
                            app.invalidate();
                        }
                    }
                }
            }
        }
        View::Resume => {
            let btn = resume_button(c.content);
            if btn.contains(lx, ly) {
                app.load_resume_tab();
            }
        }
        View::Settings => {
            let (sidebar, rows) = layout::settings_rows(c.content, app.settings_rows().len());
            for (i, _) in SETTINGS_SECTIONS.iter().enumerate() {
                let r = Rect::new(
                    sidebar.x + 14,
                    sidebar.y + 84 + i as i32 * 54,
                    sidebar.w - 28,
                    50,
                );
                if r.contains(lx, ly) {
                    app.settings_section = i;
                    if i == 1 {
                        app.ext_wanted = true;
                        app.ensure_extension_host();
                    }
                    app.invalidate();
                    return;
                }
            }
            let actions: Vec<SettingAction> =
                app.settings_rows().iter().map(|r| r.action).collect();
            for (i, r) in rows.iter().enumerate() {
                if r.contains(lx, ly) {
                    if let Some(action) = actions.get(i) {
                        if let SettingAction::ExtensionItem(ext_index) = action {
                            let (_, delete) = layout::extension_row_buttons(*r);
                            if delete.contains(lx, ly) {
                                app.remove_extension(*ext_index);
                                return;
                            }
                        }
                        app.apply_setting(*action);
                    }
                    return;
                }
            }
        }
        View::Downloads => {
            let rows = download_rows(c.content, app.browser.downloads.len());
            for (i, r) in rows.iter().enumerate() {
                if r.contains(lx, ly) {
                    if let Some(d) = app.browser.downloads.get(i).cloned() {
                        let action_btn = Rect::new(r.right() - 150, r.y + 12, 126, 32);
                        if action_btn.contains(lx, ly) {
                            if d.state == model::DownloadState::Running {
                                if let Some(op) = app.download_ops.get(&d.id) {
                                    webview::cancel_download(op);
                                }
                                if let Some(rec) =
                                    app.browser.downloads.iter_mut().find(|x| x.id == d.id)
                                {
                                    rec.state = model::DownloadState::Canceled;
                                }
                                app.invalidate();
                            } else if !d.path.is_empty() {
                                open_in_explorer(&d.path);
                            }
                        }
                    }
                    return;
                }
            }
        }
        View::Web => {}
    }
}

pub(crate) fn resume_button(content: Rect) -> Rect {
    Rect::new(
        content.x + content.w / 2 - 110,
        content.y + content.h / 2 + 60,
        220,
        48,
    )
}

pub(crate) fn download_rows(content: Rect, count: usize) -> Vec<Rect> {
    let x = content.x + 40;
    let w = (content.w - 80).max(280);
    (0..count)
        .map(|i| Rect::new(x, content.y + 110 + i as i32 * 72, w, 60))
        .collect()
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 {
                // Frame kustom: seluruh jendela adalah client area. Saat
                // maximize, sisipkan inset agar tidak tertutup tepi layar.
                // SAFETY: lparam menunjuk NCCALCSIZE_PARAMS valid dari sistem
                // bila wparam TRUE.
                unsafe {
                    if IsZoomed(hwnd).as_bool() {
                        let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                        let inset = 8;
                        params.rgrc[0].left += inset;
                        params.rgrc[0].top += inset;
                        params.rgrc[0].right -= inset;
                        params.rgrc[0].bottom -= inset;
                    }
                }
                return LRESULT(0);
            }
        }
        WM_NCHITTEST => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let hit = with_app(hwnd, |app| {
                let mut pt = windows::Win32::Foundation::POINT { x, y };
                // SAFETY: pt valid; konversi layar -> client.
                unsafe {
                    let _ = ScreenToClient(hwnd, &mut pt);
                }
                let border = (8.0 * app.scale) as i32;
                let (w, h) = (app.width, app.height);
                // SAFETY: IsZoomed tanpa prasyarat.
                if !unsafe { IsZoomed(hwnd) }.as_bool() {
                    let left = pt.x < border;
                    let right = pt.x >= w - border;
                    let top = pt.y < border;
                    let bottom = pt.y >= h - border;
                    return match (left, right, top, bottom) {
                        (true, _, true, _) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, _, _, _) => HTLEFT,
                        (_, true, _, _) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (_, _, _, true) => HTBOTTOM,
                        _ => HTCLIENT,
                    };
                }
                let (lx, ly) = app.to_logical(pt.x, pt.y);
                match layout::hit_test(&app.chrome(), lx, ly) {
                    Hit::Minimize => HTMINBUTTON,
                    Hit::Maximize => HTMAXBUTTON,
                    Hit::CloseWindow => HTCLOSE,
                    Hit::Drag => HTCAPTION,
                    _ => HTCLIENT,
                }
            });
            // Saat tidak maximize, tombol jendela/drag tetap harus bekerja:
            // hit di atas hanya memeriksa border, jadi periksa ulang di sini.
            if let Some(code) = hit {
                if code != HTCLIENT {
                    return LRESULT(code as isize);
                }
                let inner = with_app(hwnd, |app| {
                    let mut pt = windows::Win32::Foundation::POINT { x, y };
                    // SAFETY: pt valid.
                    unsafe {
                        let _ = ScreenToClient(hwnd, &mut pt);
                    }
                    let (lx, ly) = app.to_logical(pt.x, pt.y);
                    match layout::hit_test(&app.chrome(), lx, ly) {
                        Hit::Minimize => HTMINBUTTON,
                        Hit::Maximize => HTMAXBUTTON,
                        Hit::CloseWindow => HTCLOSE,
                        Hit::Drag => HTCAPTION,
                        _ => HTCLIENT,
                    }
                });
                return LRESULT(inner.unwrap_or(HTCLIENT) as isize);
            }
            return LRESULT(HTCLIENT as isize);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: BeginPaint/EndPaint berpasangan di handler ini.
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            with_app(hwnd, |app| paint::draw(app, hdc));
            // SAFETY: ps dari BeginPaint di atas.
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as i32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as i32;
            with_app(hwnd, |app| {
                app.width = w.max(1);
                app.height = h.max(1);
                app.sync_children(false);
            });
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as f32;
            // SAFETY: lparam menunjuk RECT saran sistem yang valid.
            let suggested = unsafe { *(lparam.0 as *const RECT) };
            with_app(hwnd, |app| {
                app.scale = (dpi / 96.0).max(0.5);
                // SAFETY: rect saran dari WM_DPICHANGED.
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                app.sync_children(false);
            });
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            with_app(hwnd, |app| {
                let (lx, ly) = app.to_logical(x, y);
                let hit = layout::hit_test(&app.chrome(), lx, ly);
                if hit != app.hover {
                    app.hover = hit;
                    app.invalidate();
                }
            });
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            // Gulir daftar ekstensi di Pengaturan bagian Ekstensi.
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            with_app(hwnd, |app| {
                if app.browser.active_tab().view == View::Settings
                    && app.settings_section == 1
                    && app.extensions.len() > 6
                {
                    let max_off = app.extensions.len() - 6;
                    app.ext_offset = if delta < 0 {
                        (app.ext_offset + 1).min(max_off)
                    } else {
                        app.ext_offset.saturating_sub(1)
                    };
                    app.invalidate();
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            with_app(hwnd, |app| on_click(app, x, y));
            return LRESULT(0);
        }
        WM_LBUTTONDBLCLK => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            with_app(hwnd, |app| {
                let (lx, ly) = app.to_logical(x, y);
                if layout::hit_test(&app.chrome(), lx, ly) == Hit::Drag {
                    app.new_tab(false);
                }
            });
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let handled = with_app(hwnd, |app| {
                handle_shortcut(
                    app,
                    vk,
                    key_down(VK_CONTROL),
                    key_down(VK_SHIFT),
                    key_down(VK_MENU),
                )
            })
            .unwrap_or(false);
            if handled {
                return LRESULT(0);
            }
        }
        WM_TIMER => {
            with_app(hwnd, |app| {
                app.tick += 1;
                app.shell_mb = shell_memory_mb();
                if app.tick % 5 == 0 {
                    app.governor_tick();
                }
                // Jam beranda + pill memori diperbarui tiap detik.
                app.invalidate();
            });
            return LRESULT(0);
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let handled = with_app(hwnd, |app| {
                match id {
                    MENU_NEW_TAB => app.new_tab(false),
                    MENU_PRIVATE => app.new_tab(true),
                    MENU_SETTINGS => app.navigate_input("ompong://pengaturan"),
                    MENU_EXTENSIONS => {
                        app.settings_section = 1;
                        app.ext_wanted = true;
                        app.navigate_input("ompong://pengaturan");
                        app.ensure_extension_host();
                    }
                    MENU_DOWNLOADS => app.navigate_input("ompong://unduhan"),
                    MENU_BOOKMARKS => app.apply_setting(SettingAction::BookmarkBar),
                    MENU_QUIT => {
                        // Lewat shutdown yang sama dengan WM_CLOSE: simpan
                        // pengaturan/sesi dan tutup controller dulu.
                        app.shutdown();
                        // SAFETY: menutup jendela utama sendiri.
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    _ => {}
                }
            })
            .is_some();
            if handled && id >= MENU_NEW_TAB {
                return LRESULT(0);
            }
        }
        WM_EDIT => {
            with_app(hwnd, |app| match wparam.0 {
                1 => {
                    let text = edit_text(app.addr_edit);
                    app.navigate_input(&text);
                }
                2 => {
                    if !app.search_placeholder {
                        let text = edit_text(app.search_edit);
                        set_edit_text(app.search_edit, "");
                        app.navigate_input(&text);
                    }
                }
                4 | 5 => app.refresh_search_placeholder(),
                3 => {
                    let _ = handle_shortcut(app, VK_ESCAPE.0 as u32, false, false, false);
                }
                code if code >= 100 => {
                    let vk = (code - 100) as u32;
                    let _ = handle_shortcut(app, vk, true, key_down(VK_SHIFT), false);
                }
                _ => {}
            });
            return LRESULT(0);
        }
        WM_ENGINE => {
            // SAFETY: lparam adalah Box<EngineEvent> dari webview::post,
            // kepemilikan berpindah ke sini tepat sekali.
            let event = unsafe { Box::from_raw(lparam.0 as *mut webview::EngineEvent) };
            with_app(hwnd, |app| webview::on_event(app, *event));
            return LRESULT(0);
        }
        WM_CTLCOLOREDIT => {
            // SAFETY: brush statis sekali buat, hidup seumur proses; warna
            // teks/latar diset pada DC edit yang diberikan sistem.
            unsafe {
                use windows::Win32::Graphics::Gdi::{SetBkColor, SetTextColor};
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
                let is_search = GetDlgCtrlID(HWND(lparam.0 as *mut _)) == 2002;
                let bg = if is_search {
                    Rgb::hex(0x12202B)
                } else {
                    theme::ADDR_BG
                };
                // Placeholder search redup seperti mockup; ketikan pengguna
                // tetap terang. Keadaan dibaca dari App tanpa meminjam
                // mutabel (paint bisa bersarang di dalam handler lain).
                let placeholder =
                    is_search && with_app(hwnd, |app| app.search_placeholder).unwrap_or(false);
                let fg = if placeholder {
                    theme::MUTED
                } else {
                    theme::TEXT
                };
                let _ = SetTextColor(hdc, COLORREF(fg.colorref()));
                let _ = SetBkColor(hdc, COLORREF(bg.colorref()));
                static BRUSH_ADDR: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
                static BRUSH_SEARCH: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
                let cell = if is_search {
                    &BRUSH_SEARCH
                } else {
                    &BRUSH_ADDR
                };
                let brush = *cell.get_or_init(|| {
                    // Brush latar EDIT, hidup seumur proses (blok unsafe luar).
                    CreateSolidBrush(COLORREF(bg.colorref())).0 as isize
                });
                return LRESULT(brush);
            }
        }
        WM_GETMINMAXINFO => {
            // SAFETY: lparam menunjuk MINMAXINFO valid dari sistem.
            unsafe {
                let info = &mut *(lparam.0 as *mut MINMAXINFO);
                info.ptMinTrackSize.x = 760;
                info.ptMinTrackSize.y = 500;
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            with_app(hwnd, |app| app.shutdown());
            // SAFETY: menutup jendela utama sendiri setelah simpan sesi.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return LRESULT(0);
        }
        WM_DESTROY => {
            // SAFETY: userdata Box<RefCell<App>> dari run(); diambil dan
            // dibebaskan sekali di sini, lalu loop pesan berhenti.
            unsafe {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RefCell<App>;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                let _ = KillTimer(Some(hwnd), TIMER_ID);
                PostQuitMessage(0);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: pesan lain diteruskan ke proc bawaan sesuai kontrak Win32.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

// Interface dipakai untuk cast COM di webview.rs; jaga impor tetap terpakai.
#[allow(dead_code)]
fn _assert_interface<T: Interface>() {}
