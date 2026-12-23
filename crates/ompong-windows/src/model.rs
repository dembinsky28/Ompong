//! Model browser murni (tanpa Win32/WebView2): tab, navigasi, pengaturan,
//! unduhan, dan integrasi tab governor `ompong-core`. Semua keputusan yang
//! bisa dites di Linux tinggal di sini; `platform` hanya mengeksekusi.

use ompong_core::policy::{navigation_decision, Navigation, Policy, SEARCH_ENGINES};
use ompong_core::tabs::{self, Action as GovernorAction, GovernorConfig, Tab as CoreTab, TabState};

/// Perkiraan RAM satu renderer hidup (MB) selama platform belum mengukur
/// proses WebView2 per tab. Heuristik jujur, bukan pengukuran.
pub const ESTIMATED_RENDERER_MB: u64 = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Beranda native (wallpaper/jam/search/shortcut). Mesin belum tentu jalan.
    Home,
    /// Halaman web di controller WebView2 tab aktif.
    Web,
    /// Tab hasil restore/discard: metadata saja, klik untuk memuat (lazy).
    Resume,
    Settings,
    Downloads,
}

#[derive(Debug, Clone)]
pub struct TabEntry {
    pub core: CoreTab,
    pub title: String,
    pub url: String,
    pub private: bool,
    pub view: View,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
}

impl TabEntry {
    fn new(id: u64, now: u64, private: bool) -> Self {
        Self {
            core: CoreTab::new(id, now),
            title: if private {
                "Tab privat".into()
            } else {
                "Tab baru".into()
            },
            url: String::new(),
            private,
            view: View::Home,
            can_go_back: false,
            can_go_forward: false,
            loading: false,
        }
    }
    pub fn id(&self) -> u64 {
        self.core.id
    }
    pub fn is_home(&self) -> bool {
        self.view == View::Home
    }
}

/// Hasil resolusi teks yang diketik pengguna di address/search bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Home,
    Settings,
    Downloads,
    /// URL web final yang boleh dinavigasikan mesin.
    Web(String),
    /// Ditolak kebijakan (mis. `javascript:` tingkat atas).
    Blocked(String),
    /// Skema eksternal: platform harus bertanya dulu, tidak membuka diam-diam.
    AskExternal(String),
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Apakah teks tampak seperti host/URL (bukan kata pencarian)?
fn looks_like_host(s: &str) -> bool {
    if s.contains(char::is_whitespace) {
        return false;
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map_or(host, |x| x.1);
    let host = host.split(':').next().unwrap_or("");
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok()
        || (host.contains('.')
            && !host.starts_with(['.', '-'])
            && !host.ends_with(['.', '-'])
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            && host
                .rsplit('.')
                .next()
                .is_some_and(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic())))
}

/// Skema yang hanya boleh dibuka dari ketikan eksplisit pengguna. Dari
/// halaman (`window.open`, tautan, redirect) maupun bookmark/sesi, skema ini
/// ditolak mentah — core memberi `AskUser` untuk `file:` dan `Allow` untuk
/// ekstensi, tetapi shell tidak punya dialog konfirmasi maupun host ekstensi,
/// jadi jawaban jujurnya adalah blokir, bukan tanya yang tidak pernah ditanya.
fn user_only_scheme(lower: &str) -> bool {
    lower.starts_with("file:")
        || lower.starts_with("chrome-extension:")
        || lower.starts_with("moz-extension:")
}

/// Keputusan navigasi tingkat atas untuk URL yang datang dari halaman
/// (`NavigationStarting`, `window.open`): selalu `typed_by_user=false`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageNavigation {
    Allow,
    /// Batalkan, lalu navigasikan versi https-nya (http publik / downgrade).
    UpgradeHttps(String),
    Blocked(String),
    /// Skema eksternal: batalkan, jangan buka aplikasi lain diam-diam.
    AskExternal(String),
}

pub fn page_navigation(url: &str) -> PageNavigation {
    let text = url.trim();
    let lower = text.to_ascii_lowercase();
    if user_only_scheme(&lower) || lower.starts_with("ompong://") {
        return PageNavigation::Blocked(text.to_string());
    }
    // blob: isinya dibuat halaman itu sendiri (PDF/pratinjau unduhan); tidak
    // memberi akses berkas lokal. Core menjawab AskUser untuk skema asing,
    // pengecualian sadar ini dicatat di README crate.
    if lower.starts_with("blob:") {
        return PageNavigation::Allow;
    }
    match navigation_decision(text, false, &Policy::default()) {
        Navigation::Allow => PageNavigation::Allow,
        Navigation::UpgradeHttps => {
            PageNavigation::UpgradeHttps(format!("https://{}", &text["http://".len()..]))
        }
        Navigation::AskUser => PageNavigation::AskExternal(text.to_string()),
        Navigation::Block => PageNavigation::Blocked(text.to_string()),
    }
}

/// Resolusi alamat. `typed_by_user=true` HANYA untuk teks yang benar-benar
/// diketik pengguna di address/search bar (atau perintah internal aplikasi);
/// URL dari halaman, bookmark, shortcut, dan sesi restore memakai `false`
/// sehingga `file:`/`chrome-extension:`/`ompong://` dari sumber itu ditolak.
pub fn resolve_input(input: &str, search_engine: usize, typed_by_user: bool) -> Destination {
    let text = input.trim();
    if text.is_empty() {
        return Destination::Home;
    }
    let lower = text.to_ascii_lowercase();
    if typed_by_user {
        match lower.as_str() {
            "ompong://home" | "ompong://beranda" | "about:home" => return Destination::Home,
            "ompong://settings" | "ompong://pengaturan" | "ompong://ekstensi" => {
                return Destination::Settings
            }
            "ompong://downloads" | "ompong://unduhan" => return Destination::Downloads,
            _ => {}
        }
    } else if lower.starts_with("ompong://") || lower == "about:home" {
        return Destination::Blocked(text.to_string());
    }
    let policy = Policy::default();
    let has_scheme = lower.contains("://")
        || [
            "javascript:",
            "data:",
            "file:",
            "mailto:",
            "tel:",
            "about:",
            "blob:",
            "chrome-extension:",
            "moz-extension:",
        ]
        .iter()
        .any(|p| lower.starts_with(p));
    if has_scheme {
        if !typed_by_user {
            return match page_navigation(text) {
                PageNavigation::Allow => Destination::Web(text.to_string()),
                PageNavigation::UpgradeHttps(u) => Destination::Web(u),
                PageNavigation::AskExternal(u) => Destination::AskExternal(u),
                PageNavigation::Blocked(u) => Destination::Blocked(u),
            };
        }
        return match navigation_decision(text, true, &policy) {
            Navigation::Allow => Destination::Web(text.to_string()),
            Navigation::UpgradeHttps => {
                Destination::Web(format!("https://{}", &text["http://".len()..]))
            }
            Navigation::AskUser => Destination::AskExternal(text.to_string()),
            Navigation::Block => Destination::Blocked(text.to_string()),
        };
    }
    if looks_like_host(text) {
        let host = text.split(['/', '?', '#']).next().unwrap_or("");
        let local = host
            .split(':')
            .next()
            .is_some_and(|h| h.eq_ignore_ascii_case("localhost"))
            || host
                .split(':')
                .next()
                .is_some_and(|h| h.parse::<std::net::IpAddr>().is_ok());
        let scheme = if local { "http" } else { "https" };
        return Destination::Web(format!("{scheme}://{text}"));
    }
    let (_, prefix) = SEARCH_ENGINES[search_engine.min(SEARCH_ENGINES.len() - 1)];
    Destination::Web(format!("{prefix}{}", percent_encode(text)))
}

/// Argumen baris perintah pertama yang bukan flag: URL atau path berkas
/// lokal yang dibuka saat aplikasi mulai (mis. `Ompong.exe halaman.html`,
/// `Ompong.exe https://contoh.id`). Path Windows (`C:\\...` / `\\\\server`)
/// diubah jadi URL `file:///`; flag (`--...`) dan argumen kosong diabaikan.
/// Ini juga jalur uji jujur di Wine: memuat halaman lokal tanpa klik.
pub fn startup_input(args: &[String]) -> Option<String> {
    let arg = args
        .iter()
        .map(|a| a.trim())
        .find(|a| !a.is_empty() && !a.starts_with('-'))?;
    let bytes = arg.as_bytes();
    let is_drive_path = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    if is_drive_path || arg.starts_with("\\\\") {
        let normalized = arg.replace('\\', "/");
        let mut url = String::from("file:///");
        for (i, ch) in normalized.chars().enumerate() {
            match ch {
                ' ' => url.push_str("%20"),
                '#' => url.push_str("%23"),
                '?' => url.push_str("%3F"),
                // Huruf drive + ':' dipertahankan; ':' lain di-encode.
                ':' if i != 1 => url.push_str("%3A"),
                _ => url.push(ch),
            }
        }
        return Some(url);
    }
    Some(arg.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub name: &'static str,
    pub url: &'static str,
    pub initial: char,
}

pub const BOOKMARKS: &[Bookmark] = &[
    Bookmark {
        name: "YouTube",
        url: "https://www.youtube.com",
        initial: 'Y',
    },
    Bookmark {
        name: "Google",
        url: "https://www.google.com",
        initial: 'G',
    },
    Bookmark {
        name: "Wikipedia",
        url: "https://id.wikipedia.org",
        initial: 'W',
    },
    Bookmark {
        name: "Drive",
        url: "https://drive.google.com",
        initial: 'D',
    },
    Bookmark {
        name: "GitHub",
        url: "https://github.com",
        initial: 'G',
    },
];

pub fn shortcuts() -> &'static [Bookmark] {
    &BOOKMARKS[..3]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub search_engine: usize,
    pub show_bookmark_bar: bool,
    pub shield_enabled: bool,
    pub wallpaper: usize,
    pub max_live: usize,
    pub ram_budget_mb: u64,
    pub suspend_after_secs: u64,
    pub discard_after_secs: u64,
    pub download_dir: String,
    pub restore_session: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let gov = GovernorConfig::default();
        Self {
            search_engine: 0,
            show_bookmark_bar: true,
            shield_enabled: true,
            wallpaper: 0,
            max_live: gov.max_live,
            ram_budget_mb: gov.ram_budget_mb,
            suspend_after_secs: gov.suspend_after_secs,
            discard_after_secs: gov.discard_after_secs,
            download_dir: String::new(), // kosong = folder Downloads bawaan OS
            restore_session: true,
        }
    }
}

impl Settings {
    pub fn governor(&self) -> GovernorConfig {
        GovernorConfig {
            max_live: self.max_live.max(1),
            ram_budget_mb: self.ram_budget_mb,
            suspend_after_secs: self.suspend_after_secs,
            discard_after_secs: self.discard_after_secs,
        }
    }
    /// Format `kunci=nilai` per baris; tanpa dependensi serialisasi.
    pub fn serialize(&self) -> String {
        format!(
            "search_engine={}\nshow_bookmark_bar={}\nshield_enabled={}\nwallpaper={}\n\
             max_live={}\nram_budget_mb={}\nsuspend_after_secs={}\ndiscard_after_secs={}\n\
             download_dir={}\nrestore_session={}\n",
            self.search_engine,
            self.show_bookmark_bar as u8,
            self.shield_enabled as u8,
            self.wallpaper,
            self.max_live,
            self.ram_budget_mb,
            self.suspend_after_secs,
            self.discard_after_secs,
            self.download_dir.replace(['\n', '\r'], ""),
            self.restore_session as u8,
        )
    }
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "search_engine" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.search_engine = n.min(SEARCH_ENGINES.len() - 1);
                    }
                }
                "show_bookmark_bar" => s.show_bookmark_bar = v == "1",
                "shield_enabled" => s.shield_enabled = v == "1",
                "wallpaper" => {
                    if let Ok(n) = v.parse() {
                        s.wallpaper = n;
                    }
                }
                "max_live" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.max_live = n.clamp(1, 64);
                    }
                }
                "ram_budget_mb" => {
                    if let Ok(n) = v.parse() {
                        s.ram_budget_mb = n;
                    }
                }
                "suspend_after_secs" => {
                    if let Ok(n) = v.parse() {
                        s.suspend_after_secs = n;
                    }
                }
                "discard_after_secs" => {
                    if let Ok(n) = v.parse() {
                        s.discard_after_secs = n;
                    }
                }
                "download_dir" => s.download_dir = v.to_string(),
                "restore_session" => s.restore_session = v == "1",
                _ => {}
            }
        }
        s
    }
    pub fn cycle_max_live(&mut self) {
        self.max_live = match self.max_live {
            0..=3 => 4,
            4..=7 => 8,
            8..=11 => 12,
            12..=15 => 16,
            _ => 3,
        };
    }
    pub fn cycle_ram_budget(&mut self) {
        self.ram_budget_mb = match self.ram_budget_mb {
            0..=449 => 450,
            450..=899 => 900,
            900..=1499 => 1500,
            1500..=2999 => 3000,
            _ => 0,
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadState {
    Running,
    Completed,
    Interrupted,
    Canceled,
}

#[derive(Debug, Clone)]
pub struct Download {
    pub id: u64,
    pub file_name: String,
    pub path: String,
    pub url: String,
    pub received: i64,
    pub total: i64, // -1/0 = tidak diketahui
    pub state: DownloadState,
}

impl Download {
    pub fn progress_text(&self) -> String {
        let mb = |b: i64| format!("{:.1} MB", b.max(0) as f64 / 1_048_576.0);
        match self.state {
            DownloadState::Completed => format!("Selesai · {}", mb(self.received)),
            DownloadState::Canceled => "Dibatalkan".into(),
            DownloadState::Interrupted => format!("Terputus · {}", mb(self.received)),
            DownloadState::Running if self.total > 0 => format!(
                "{} dari {} ({}%)",
                mb(self.received),
                mb(self.total),
                (self.received.max(0) * 100 / self.total).min(100)
            ),
            DownloadState::Running => format!("{} · ukuran belum diketahui", mb(self.received)),
        }
    }
}

/// Nama berkas aman dari URL/jalur usulan mesin: buang direktori dan karakter
/// terlarang Windows, jangan pernah kosong/titik-titik.
pub fn safe_file_name(proposed: &str, url: &str) -> String {
    let from_url = url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("");
    let raw = if proposed.trim().is_empty() {
        from_url
    } else {
        proposed.rsplit(['\\', '/']).next().unwrap_or(proposed)
    };
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || (c as u32) < 0x20 {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "unduhan".into()
    } else {
        cleaned
    }
}

/// Sisipkan ` (n)` sebelum ekstensi bila nama sudah dipakai.
pub fn dedupe_file_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 1..10_000 {
        let candidate = format!("{stem} ({n}){ext}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    format!("{stem} (salinan){ext}")
}

/// Sapaan + tanggal Indonesia untuk beranda. `weekday`: 0=Minggu..6=Sabtu.
pub fn greeting(hour: u32) -> &'static str {
    match hour {
        4..=10 => "Selamat pagi",
        11..=14 => "Selamat siang",
        15..=18 => "Selamat sore",
        _ => "Selamat malam",
    }
}

pub fn date_line(weekday: u32, day: u32, month: u32, year: i32) -> String {
    const DAYS: [&str; 7] = [
        "Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu",
    ];
    const MONTHS: [&str; 12] = [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ];
    let d = DAYS[(weekday % 7) as usize];
    let m = MONTHS[(month.clamp(1, 12) - 1) as usize];
    format!("{d}, {day} {m} {year}")
}

/// Domain aturan `||domain^` dari daftar filter, untuk mendaftarkan filter
/// WebResourceRequested per domain (bukan `*` yang menyadap semua permintaan).
pub fn shield_filter_domains(list: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in list.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("||") else {
            continue;
        };
        let domain: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.')
            .collect();
        let domain = domain.trim_matches('.').to_ascii_lowercase();
        if domain.contains('.') && !out.contains(&domain) {
            out.push(domain);
        }
    }
    out
}

pub struct Browser {
    pub tabs: Vec<TabEntry>,
    pub active: usize,
    next_id: u64,
    pub settings: Settings,
    pub downloads: Vec<Download>,
    next_download_id: u64,
    /// Mesin WebView2 sudah pernah dibuat? Beranda pertama tidak membuatnya.
    pub engine_started: bool,
    pub status: Option<String>,
    pub shield_panel_open: bool,
}

impl Browser {
    pub fn new(now: u64) -> Self {
        Self {
            tabs: vec![TabEntry::new(1, now, false)],
            active: 0,
            next_id: 2,
            settings: Settings::default(),
            downloads: Vec::new(),
            next_download_id: 1,
            engine_started: false,
            status: None,
            shield_panel_open: false,
        }
    }

    /// Restore sesi lazy: semua tab Discarded (metadata saja), tab aktif
    /// menampilkan Resume, mesin TIDAK dimulai.
    pub fn restore(now: u64, saved: &[(String, String)], active: usize) -> Self {
        let mut b = Self::new(now);
        if saved.is_empty() {
            return b;
        }
        b.tabs = saved
            .iter()
            .enumerate()
            .map(|(i, (title, url))| {
                let mut t = TabEntry::new(i as u64 + 1, now, false);
                t.title = if title.is_empty() {
                    url.clone()
                } else {
                    title.clone()
                };
                t.url = url.clone();
                t.view = View::Resume;
                t.core.state = TabState::Discarded;
                t
            })
            .collect();
        b.next_id = saved.len() as u64 + 1;
        b.active = active.min(saved.len() - 1);
        b
    }

    /// Baris sesi `judul\turl` untuk tab non-privat ber-URL; tab privat dan
    /// beranda tidak pernah disimpan.
    pub fn session_lines(&self) -> (Vec<String>, usize) {
        let mut lines = Vec::new();
        let mut active_saved = 0;
        for (i, t) in self.tabs.iter().enumerate() {
            if t.private || t.url.is_empty() {
                continue;
            }
            if i == self.active {
                active_saved = lines.len();
            }
            let title = t.title.replace(['\t', '\n', '\r'], " ");
            lines.push(format!("{title}\t{}", t.url));
        }
        (lines, active_saved)
    }

    pub fn active_tab(&self) -> &TabEntry {
        &self.tabs[self.active]
    }
    pub fn active_tab_mut(&mut self) -> &mut TabEntry {
        let i = self.active;
        &mut self.tabs[i]
    }
    pub fn tab_mut(&mut self, id: u64) -> Option<&mut TabEntry> {
        self.tabs.iter_mut().find(|t| t.id() == id)
    }

    pub fn new_tab(&mut self, now: u64, private: bool) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(TabEntry::new(id, now, private));
        self.active = self.tabs.len() - 1;
        id
    }

    /// Tutup tab; mengembalikan id yang ditutup (platform menutup controller).
    /// Tab terakhir diganti beranda baru agar jendela tidak kosong.
    pub fn close_tab(&mut self, index: usize, now: u64) -> Option<u64> {
        if index >= self.tabs.len() {
            return None;
        }
        let removed = self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.tabs.push(TabEntry::new(self.next_id, now, false));
            self.next_id += 1;
            self.active = 0;
        } else if self.active > index || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        Some(removed.id())
    }

    pub fn activate(&mut self, index: usize, now: u64) {
        if index < self.tabs.len() {
            self.active = index;
            self.tabs[index].core.last_used = now;
            self.shield_panel_open = false;
        }
    }

    pub fn cycle_tab(&mut self, forward: bool, now: u64) {
        let n = self.tabs.len();
        if n < 2 {
            return;
        }
        let next = if forward {
            (self.active + 1) % n
        } else {
            (self.active + n - 1) % n
        };
        self.activate(next, now);
    }

    /// Terapkan tujuan navigasi ke tab aktif. `true` bila platform harus
    /// memastikan controller tab ini ada lalu Navigate ke `url`.
    pub fn navigate_active(&mut self, dest: Destination, now: u64) -> bool {
        self.shield_panel_open = false;
        match dest {
            Destination::Home => {
                let t = self.active_tab_mut();
                t.view = View::Home;
                t.url.clear();
                t.title = if t.private {
                    "Tab privat".into()
                } else {
                    "Tab baru".into()
                };
                t.can_go_back = false;
                t.can_go_forward = false;
                t.loading = false;
                false
            }
            Destination::Settings => {
                self.active_tab_mut().view = View::Settings;
                false
            }
            Destination::Downloads => {
                self.active_tab_mut().view = View::Downloads;
                false
            }
            Destination::Web(url) => {
                let t = self.active_tab_mut();
                t.url = url;
                t.view = View::Web;
                t.loading = true;
                t.core.last_used = now;
                true
            }
            Destination::Blocked(u) => {
                self.status = Some(format!("Navigasi diblokir kebijakan: {u}"));
                false
            }
            Destination::AskExternal(u) => {
                self.status = Some(format!("Skema eksternal tidak dibuka otomatis: {u}"));
                false
            }
        }
    }

    /// Controller yang baru selesai dibuat masih diinginkan tabnya? Tab yang
    /// sudah ditutup, dibuang governor (Resume), atau pindah ke
    /// beranda/pengaturan saat controller dibuat tidak boleh menerima engine
    /// yatim — platform menutup controller itu langsung. Tab Web yang
    /// controller-nya sedang dibuat memang berstatus Discarded (belum Live),
    /// jadi yang menentukan adalah view, bukan state governor.
    pub fn controller_wanted(&self, id: u64) -> bool {
        self.tabs
            .iter()
            .find(|t| t.id() == id)
            .is_some_and(|t| t.view == View::Web)
    }

    /// Tab aktif perlu controller hidup? (Web + belum Live, atau Resume dimuat)
    pub fn active_needs_engine(&self) -> bool {
        let t = self.active_tab();
        t.view == View::Web && t.core.state != TabState::Live
    }

    pub fn mark_live(&mut self, id: u64, now: u64) {
        if let Some(t) = self.tab_mut(id) {
            t.core.state = TabState::Live;
            t.core.estimated_mb = ESTIMATED_RENDERER_MB;
            t.core.last_used = now;
        }
        self.engine_started = true;
    }

    /// Jalankan governor core; kembalikan tindakan untuk dieksekusi platform
    /// (TrySuspend / Close controller). State model diperbarui di sini.
    pub fn governor_tick(&mut self, now: u64) -> Vec<GovernorAction> {
        let cores: Vec<CoreTab> = self.tabs.iter().map(|t| t.core.clone()).collect();
        let active_id = self.active_tab().id();
        let actions = tabs::decide(&cores, active_id, now, &self.settings.governor());
        if actions.is_empty() {
            return actions;
        }
        let mut cores = cores;
        tabs::apply(&mut cores, &actions);
        for (t, c) in self.tabs.iter_mut().zip(cores) {
            t.core.state = c.state;
            t.core.estimated_mb = c.estimated_mb;
            if c.state == TabState::Discarded && t.view == View::Web {
                t.view = View::Resume;
                t.loading = false;
            }
        }
        actions
    }

    pub fn live_count(&self) -> usize {
        self.tabs
            .iter()
            .filter(|t| t.core.state == TabState::Live)
            .count()
    }
    pub fn sleeping_count(&self) -> usize {
        self.tabs
            .iter()
            .filter(|t| t.core.state != TabState::Live)
            .count()
    }
    pub fn estimated_mb(&self) -> u64 {
        self.tabs
            .iter()
            .filter(|t| t.core.state != TabState::Discarded)
            .map(|t| t.core.estimated_mb)
            .sum()
    }
    /// Teks memory pill: perkiraan renderer + jumlah tab tidur.
    pub fn memory_pill_text(&self) -> String {
        if !self.engine_started {
            return "Mesin belum jalan".into();
        }
        format!(
            "~{} MB · {} tidur",
            self.estimated_mb(),
            self.sleeping_count()
        )
    }

    pub fn add_download(&mut self, d: Download) -> u64 {
        let id = self.next_download_id;
        self.next_download_id += 1;
        self.downloads.insert(0, Download { id, ..d });
        id
    }
    pub fn any_downloading(&self) -> bool {
        self.downloads
            .iter()
            .any(|d| d.state == DownloadState::Running)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_arg_url_and_local_path() {
        assert_eq!(startup_input(&[]), None);
        assert_eq!(startup_input(&["--flag".into()]), None);
        assert_eq!(
            startup_input(&["--x".into(), "https://contoh.id".into()]),
            Some("https://contoh.id".into())
        );
        assert_eq!(
            startup_input(&[r"C:\Users\Bos\halaman uji.html".into()]),
            Some("file:///C:/Users/Bos/halaman%20uji.html".into())
        );
    }

    #[test]
    fn resolve_url_search_and_internal() {
        assert_eq!(
            resolve_input("youtube.com/watch?v=1", 0, true),
            Destination::Web("https://youtube.com/watch?v=1".into())
        );
        assert_eq!(
            resolve_input("localhost:8080/x", 0, true),
            Destination::Web("http://localhost:8080/x".into())
        );
        assert_eq!(
            resolve_input("http://contoh.id/a", 0, true),
            Destination::Web("https://contoh.id/a".into()),
            "http publik dinaikkan ke https"
        );
        assert_eq!(
            resolve_input("browser ringan & cepat", 0, true),
            Destination::Web("https://duckduckgo.com/?q=browser%20ringan%20%26%20cepat".into())
        );
        assert_eq!(
            resolve_input("ompong://pengaturan", 0, true),
            Destination::Settings
        );
        assert_eq!(resolve_input("  ", 0, true), Destination::Home);
        assert!(matches!(
            resolve_input("javascript:alert(1)", 0, true),
            Destination::Blocked(_)
        ));
        assert!(matches!(
            resolve_input("mailto:a@b.id", 0, true),
            Destination::AskExternal(_)
        ));
        // Kata tunggal tanpa titik = pencarian, bukan host.
        assert!(
            matches!(resolve_input("rust", 2, true), Destination::Web(u) if u.contains("google"))
        );
    }

    #[test]
    fn page_and_bookmark_urls_are_not_typed_by_user() {
        // Ketikan eksplisit pengguna: berkas lokal dan halaman internal boleh.
        assert_eq!(
            resolve_input("file:///C:/dokumen.html", 0, true),
            Destination::Web("file:///C:/dokumen.html".into())
        );
        // Dari halaman/bookmark/sesi (typed=false): ditolak, bukan ditanya.
        for url in [
            "file:///C:/dokumen.html",
            "chrome-extension://abcdef/popup.html",
            "moz-extension://abcdef/popup.html",
            "ompong://pengaturan",
            "javascript:alert(1)",
            "data:text/html,<b>x</b>",
        ] {
            assert!(
                matches!(resolve_input(url, 0, false), Destination::Blocked(_)),
                "{url} dari halaman harus diblokir"
            );
            assert!(
                matches!(page_navigation(url), PageNavigation::Blocked(_)),
                "{url} di NavigationStarting harus diblokir"
            );
        }
        // Bookmark https biasa tetap jalan; http publik dinaikkan.
        assert_eq!(
            resolve_input("https://www.youtube.com", 0, false),
            Destination::Web("https://www.youtube.com".into())
        );
        assert_eq!(
            page_navigation("http://contoh.id/a"),
            PageNavigation::UpgradeHttps("https://contoh.id/a".into())
        );
        assert_eq!(page_navigation("https://contoh.id/"), PageNavigation::Allow);
        assert_eq!(
            page_navigation("http://localhost:3000/"),
            PageNavigation::Allow
        );
        assert!(matches!(
            page_navigation("mailto:a@b.id"),
            PageNavigation::AskExternal(_)
        ));
        assert_eq!(
            page_navigation("blob:https://contoh.id/1234"),
            PageNavigation::Allow
        );
    }

    #[test]
    fn controller_only_wanted_by_live_web_tab() {
        let mut b = Browser::new(0);
        let id = b.active_tab().id();
        assert!(!b.controller_wanted(id), "beranda tidak butuh engine");
        assert!(!b.controller_wanted(999), "tab hilang tidak butuh engine");
        b.navigate_active(resolve_input("contoh.id", 0, true), 1);
        assert!(b.controller_wanted(id), "tab Web menunggu controller");
        // Governor membuang tab sebelum controller jadi: view Resume.
        b.tabs[0].view = View::Resume;
        b.tabs[0].core.state = TabState::Discarded;
        assert!(!b.controller_wanted(id));
        b.close_tab(0, 2);
        assert!(!b.controller_wanted(id), "tab tertutup tidak butuh engine");
    }

    #[test]
    fn lazy_home_then_engine_only_on_web() {
        let mut b = Browser::new(0);
        assert!(!b.engine_started);
        assert!(!b.active_needs_engine());
        let dest = resolve_input("contoh.id", 0, true);
        assert!(b.navigate_active(dest, 1));
        assert!(b.active_needs_engine());
        assert!(!b.engine_started, "model tidak menyalakan mesin sendiri");
        b.mark_live(b.active_tab().id(), 2);
        assert!(b.engine_started);
        assert!(!b.active_needs_engine());
    }

    #[test]
    fn restore_is_lazy_and_private_not_saved() {
        let saved = vec![
            ("Satu".into(), "https://satu.id".into()),
            ("Dua".into(), "https://dua.id".into()),
        ];
        let mut b = Browser::restore(10, &saved, 1);
        assert_eq!(b.tabs.len(), 2);
        assert!(b.tabs.iter().all(|t| t.core.state == TabState::Discarded));
        assert_eq!(b.active_tab().view, View::Resume);
        assert!(!b.engine_started);
        b.new_tab(11, true);
        let dest = resolve_input("rahasia.id", 0, true);
        b.navigate_active(dest, 12);
        let (lines, _) = b.session_lines();
        assert_eq!(lines.len(), 2, "tab privat tidak masuk sesi: {lines:?}");
        assert!(lines.iter().all(|l| !l.contains("rahasia")));
    }

    #[test]
    fn governor_discards_lru_beyond_max_live() {
        let mut b = Browser::new(0);
        b.settings.max_live = 2;
        b.settings.ram_budget_mb = 0;
        b.settings.discard_after_secs = 0;
        for i in 0..3 {
            let id = if i == 0 {
                b.active_tab().id()
            } else {
                b.new_tab(i, false)
            };
            b.navigate_active(resolve_input(&format!("situs{i}.id"), 0, true), i);
            b.mark_live(id, i);
        }
        // 3 live, batas 2, aktif = tab terakhir -> LRU (tab pertama) dibuang;
        // core juga boleh menidurkan tab bebas lain saat kelebihan renderer.
        let actions = b.governor_tick(3);
        assert!(matches!(actions[0], GovernorAction::Discard(id) if id == b.tabs[0].id()));
        assert_eq!(b.tabs[0].view, View::Resume);
        assert!(b.live_count() <= 2);
    }

    #[test]
    fn close_last_tab_reopens_home() {
        let mut b = Browser::new(0);
        let first = b.active_tab().id();
        assert_eq!(b.close_tab(0, 1), Some(first));
        assert_eq!(b.tabs.len(), 1);
        assert_eq!(b.active_tab().view, View::Home);
        assert_ne!(b.active_tab().id(), first);
    }

    #[test]
    fn settings_roundtrip_and_clamps() {
        let s = Settings {
            search_engine: 2,
            show_bookmark_bar: false,
            max_live: 12,
            download_dir: r"D:\Unduhan".into(),
            ..Settings::default()
        };
        let back = Settings::parse(&s.serialize());
        assert_eq!(back, s);
        let clamped = Settings::parse("search_engine=99\nmax_live=0\nasing=1\n");
        assert_eq!(clamped.search_engine, SEARCH_ENGINES.len() - 1);
        assert_eq!(clamped.max_live, 1);
    }

    #[test]
    fn download_names_safe_and_deduped() {
        assert_eq!(
            safe_file_name("", "https://x.id/a/b%20c.zip?dl=1"),
            "b%20c.zip"
        );
        assert_eq!(safe_file_name(r"C:\jahat\..\evil.exe", ""), "evil.exe");
        assert_eq!(safe_file_name("a<b>:c.txt", ""), "a_b__c.txt");
        assert_eq!(safe_file_name("...", ""), "unduhan");
        let taken = |n: &str| n == "a.zip" || n == "a (1).zip";
        assert_eq!(dedupe_file_name("a.zip", taken), "a (2).zip");
        assert_eq!(dedupe_file_name("b.zip", taken), "b.zip");
    }

    #[test]
    fn greeting_date_and_shield_domains() {
        assert_eq!(greeting(7), "Selamat pagi");
        assert_eq!(greeting(19), "Selamat malam");
        assert_eq!(date_line(3, 23, 12, 2026), "Rabu, 23 Desember 2026");
        let domains = shield_filter_domains(
            "! Category: ads\n||doubleclick.net^\n||ads.contoh.id/path\n@@||boleh.id^\n##.iklan\n||doubleclick.net^\n",
        );
        assert_eq!(domains, vec!["doubleclick.net", "ads.contoh.id"]);
    }
}
