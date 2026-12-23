//! Profil pengguna: bookmark, riwayat, pengaturan, unduhan, override Shield
//! per situs, registri ekstensi + storage-nya. Satu berkas JSON di direktori
//! profil (atomik lewat tulis-sementara-lalu-rename). Tab privat tidak pernah
//! masuk riwayat/unduhan tercatat di sini sebagai riwayat.

use crate::jsonx;
use ompong_core::json::{parse, Json};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    pub added: u64,
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visited: u64,
    pub visits: u64,
}

#[derive(Debug, Clone)]
pub struct Download {
    pub guid: String,
    pub url: String,
    pub filename: String,
    pub path: String,
    pub state: String, // inProgress | completed | canceled
    pub received: u64,
    pub total: u64,
    pub started: u64,
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub homepage: String,
    pub search_url: String, // mengandung %s
    pub download_dir: String,
    pub shield_enabled: bool,
    pub shield_aggressive: bool,
    pub https_upgrade: bool,
    pub block_third_party_cookies: bool,
    pub show_bookmark_bar: bool,
    pub restore_tabs: bool,
    /// Wallpaper beranda: "senja" (bawaan) | "malam" | "fajar".
    pub wallpaper: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            homepage: "ompong://home".into(),
            search_url: "https://duckduckgo.com/?q=%s".into(),
            download_dir: String::new(), // diisi dari profil saat muat
            shield_enabled: true,
            shield_aggressive: false,
            https_upgrade: true,
            block_third_party_cookies: true,
            show_bookmark_bar: true,
            restore_tabs: false,
            wallpaper: "senja".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtRecord {
    pub id: String,
    pub dir: String, // relatif terhadap profil: extensions/<id>
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub badge: String,
    pub popup: Option<String>,
    pub permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    /// content_scripts mentah dari manifest: [{matches:[], js:[], run_at}]
    pub content_scripts: Vec<Json>,
    pub storage: Json, // objek storage.local
}

pub struct Store {
    pub profile_dir: PathBuf,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub downloads: Vec<Download>,
    pub settings: Settings,
    /// host -> Shield aktif? (override panel per situs)
    pub site_shield: Vec<(String, bool)>,
    pub extensions: Vec<ExtRecord>,
    /// URL tab sesi terakhir (untuk restore_tabs).
    pub session_tabs: Vec<String>,
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Store {
    pub fn load(profile_dir: PathBuf) -> Store {
        let mut store = Store {
            profile_dir,
            bookmarks: Vec::new(),
            history: Vec::new(),
            downloads: Vec::new(),
            settings: Settings::default(),
            site_shield: Vec::new(),
            extensions: Vec::new(),
            session_tabs: Vec::new(),
        };
        let default_dl = store
            .profile_dir
            .join("downloads")
            .to_string_lossy()
            .into_owned();
        store.settings.download_dir = default_dl;
        let file = store.profile_dir.join("state.json");
        match std::fs::read_to_string(&file) {
            Ok(text) => {
                if let Ok(v) = parse(&text) {
                    store.apply_json(&v);
                }
            }
            Err(_) => {
                // Profil baru: bookmark awal seperti mockup v2 (bisa dihapus
                // pengguna; tidak ditanam ulang bila state.json sudah ada).
                let now = now_secs();
                store.bookmarks = [
                    ("https://www.youtube.com", "YouTube"),
                    ("https://www.google.com", "Google"),
                    ("https://id.wikipedia.org", "Wikipedia"),
                    ("https://drive.google.com", "Drive"),
                    ("https://github.com", "GitHub"),
                ]
                .iter()
                .map(|(url, title)| Bookmark {
                    url: url.to_string(),
                    title: title.to_string(),
                    added: now,
                })
                .collect();
            }
        }
        store
    }

    fn apply_json(&mut self, v: &Json) {
        if let Some(items) = v.get("bookmarks").and_then(Json::as_arr) {
            self.bookmarks = items
                .iter()
                .filter_map(|b| {
                    Some(Bookmark {
                        url: jsonx::get_str(b, "url")?.to_string(),
                        title: jsonx::get_str(b, "title").unwrap_or("").to_string(),
                        added: jsonx::get_u64(b, "added").unwrap_or(0),
                    })
                })
                .collect();
        }
        if let Some(items) = v.get("history").and_then(Json::as_arr) {
            self.history = items
                .iter()
                .filter_map(|h| {
                    Some(HistoryEntry {
                        url: jsonx::get_str(h, "url")?.to_string(),
                        title: jsonx::get_str(h, "title").unwrap_or("").to_string(),
                        visited: jsonx::get_u64(h, "visited").unwrap_or(0),
                        visits: jsonx::get_u64(h, "visits").unwrap_or(1),
                    })
                })
                .collect();
        }
        if let Some(items) = v.get("downloads").and_then(Json::as_arr) {
            self.downloads = items
                .iter()
                .filter_map(|d| {
                    Some(Download {
                        guid: jsonx::get_str(d, "guid")?.to_string(),
                        url: jsonx::get_str(d, "url").unwrap_or("").to_string(),
                        filename: jsonx::get_str(d, "filename").unwrap_or("").to_string(),
                        path: jsonx::get_str(d, "path").unwrap_or("").to_string(),
                        state: jsonx::get_str(d, "state")
                            .unwrap_or("completed")
                            .to_string(),
                        received: jsonx::get_u64(d, "received").unwrap_or(0),
                        total: jsonx::get_u64(d, "total").unwrap_or(0),
                        started: jsonx::get_u64(d, "started").unwrap_or(0),
                    })
                })
                .collect();
        }
        if let Some(s) = v.get("settings") {
            let d = &mut self.settings;
            if let Some(x) = jsonx::get_str(s, "homepage") {
                d.homepage = x.into();
            }
            if let Some(x) = jsonx::get_str(s, "search_url") {
                d.search_url = x.into();
            }
            if let Some(x) = jsonx::get_str(s, "download_dir") {
                if !x.is_empty() {
                    d.download_dir = x.into();
                }
            }
            if let Some(x) = jsonx::get_bool(s, "shield_enabled") {
                d.shield_enabled = x;
            }
            if let Some(x) = jsonx::get_bool(s, "shield_aggressive") {
                d.shield_aggressive = x;
            }
            if let Some(x) = jsonx::get_bool(s, "https_upgrade") {
                d.https_upgrade = x;
            }
            if let Some(x) = jsonx::get_bool(s, "block_third_party_cookies") {
                d.block_third_party_cookies = x;
            }
            if let Some(x) = jsonx::get_bool(s, "show_bookmark_bar") {
                d.show_bookmark_bar = x;
            }
            if let Some(x) = jsonx::get_bool(s, "restore_tabs") {
                d.restore_tabs = x;
            }
            if let Some(x) = jsonx::get_str(s, "wallpaper") {
                if matches!(x, "senja" | "malam" | "fajar") {
                    d.wallpaper = x.into();
                }
            }
        }
        if let Some(Json::Obj(map)) = v.get("site_shield") {
            self.site_shield = map
                .iter()
                .filter_map(|(k, val)| match val {
                    Json::Bool(b) => Some((k.clone(), *b)),
                    _ => None,
                })
                .collect();
        }
        if let Some(items) = v.get("extensions").and_then(Json::as_arr) {
            self.extensions = items
                .iter()
                .filter_map(|e| {
                    Some(ExtRecord {
                        id: jsonx::get_str(e, "id")?.to_string(),
                        dir: jsonx::get_str(e, "dir").unwrap_or("").to_string(),
                        name: jsonx::get_str(e, "name").unwrap_or("").to_string(),
                        version: jsonx::get_str(e, "version").unwrap_or("").to_string(),
                        description: jsonx::get_str(e, "description").unwrap_or("").to_string(),
                        enabled: jsonx::get_bool(e, "enabled").unwrap_or(true),
                        badge: jsonx::get_str(e, "badge").unwrap_or("").to_string(),
                        popup: jsonx::get_str(e, "popup").map(str::to_string),
                        permissions: e
                            .get("permissions")
                            .map(Json::string_list)
                            .unwrap_or_default(),
                        host_permissions: e
                            .get("host_permissions")
                            .map(Json::string_list)
                            .unwrap_or_default(),
                        content_scripts: e
                            .get("content_scripts")
                            .and_then(Json::as_arr)
                            .map(|a| a.to_vec())
                            .unwrap_or_default(),
                        storage: e
                            .get("storage")
                            .cloned()
                            .unwrap_or_else(|| jsonx::obj(vec![])),
                    })
                })
                .collect();
        }
        if let Some(items) = v.get("session_tabs") {
            self.session_tabs = items.string_list();
        }
    }

    pub fn to_json(&self) -> Json {
        jsonx::obj(vec![
            (
                "bookmarks",
                jsonx::arr(
                    self.bookmarks
                        .iter()
                        .map(|b| {
                            jsonx::obj(vec![
                                ("url", jsonx::s(&b.url)),
                                ("title", jsonx::s(&b.title)),
                                ("added", jsonx::u(b.added)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "history",
                jsonx::arr(
                    self.history
                        .iter()
                        .map(|h| {
                            jsonx::obj(vec![
                                ("url", jsonx::s(&h.url)),
                                ("title", jsonx::s(&h.title)),
                                ("visited", jsonx::u(h.visited)),
                                ("visits", jsonx::u(h.visits)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "downloads",
                jsonx::arr(
                    self.downloads
                        .iter()
                        .map(|d| {
                            jsonx::obj(vec![
                                ("guid", jsonx::s(&d.guid)),
                                ("url", jsonx::s(&d.url)),
                                ("filename", jsonx::s(&d.filename)),
                                ("path", jsonx::s(&d.path)),
                                ("state", jsonx::s(&d.state)),
                                ("received", jsonx::u(d.received)),
                                ("total", jsonx::u(d.total)),
                                ("started", jsonx::u(d.started)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("settings", self.settings_json()),
            (
                "site_shield",
                jsonx::obj(
                    self.site_shield
                        .iter()
                        .map(|(k, v)| (k.as_str(), jsonx::b(*v)))
                        .collect(),
                ),
            ),
            (
                "extensions",
                jsonx::arr(self.extensions.iter().map(ext_json).collect()),
            ),
            (
                "session_tabs",
                jsonx::arr(self.session_tabs.iter().map(|u| jsonx::s(u)).collect()),
            ),
        ])
    }

    pub fn settings_json(&self) -> Json {
        let s = &self.settings;
        jsonx::obj(vec![
            ("homepage", jsonx::s(&s.homepage)),
            ("search_url", jsonx::s(&s.search_url)),
            ("download_dir", jsonx::s(&s.download_dir)),
            ("shield_enabled", jsonx::b(s.shield_enabled)),
            ("shield_aggressive", jsonx::b(s.shield_aggressive)),
            ("https_upgrade", jsonx::b(s.https_upgrade)),
            (
                "block_third_party_cookies",
                jsonx::b(s.block_third_party_cookies),
            ),
            ("show_bookmark_bar", jsonx::b(s.show_bookmark_bar)),
            ("restore_tabs", jsonx::b(s.restore_tabs)),
            ("wallpaper", jsonx::s(&s.wallpaper)),
        ])
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(&self.profile_dir);
        let tmp = self.profile_dir.join("state.json.tmp");
        let dst = self.profile_dir.join("state.json");
        if std::fs::write(&tmp, jsonx::to_string(&self.to_json())).is_ok() {
            let _ = std::fs::rename(&tmp, &dst);
        }
    }

    pub fn record_history(&mut self, url: &str, title: &str) {
        if url.starts_with("ompong://") || url == "about:blank" || url.is_empty() {
            return;
        }
        if let Some(h) = self.history.iter_mut().find(|h| h.url == url) {
            h.visited = now_secs();
            h.visits += 1;
            if !title.is_empty() {
                h.title = title.to_string();
            }
        } else {
            self.history.insert(
                0,
                HistoryEntry {
                    url: url.to_string(),
                    title: title.to_string(),
                    visited: now_secs(),
                    visits: 1,
                },
            );
        }
        self.history.sort_by_key(|a| std::cmp::Reverse(a.visited));
        self.history.truncate(2000);
    }

    pub fn site_shield_enabled(&self, host: &str) -> Option<bool> {
        self.site_shield
            .iter()
            .find(|(h, _)| h == host)
            .map(|(_, v)| *v)
    }

    pub fn set_site_shield(&mut self, host: &str, enabled: bool) {
        if let Some(e) = self.site_shield.iter_mut().find(|(h, _)| h == host) {
            e.1 = enabled;
        } else {
            self.site_shield.push((host.to_string(), enabled));
        }
    }
}

pub fn ext_json(e: &ExtRecord) -> Json {
    jsonx::obj(vec![
        ("id", jsonx::s(&e.id)),
        ("dir", jsonx::s(&e.dir)),
        ("name", jsonx::s(&e.name)),
        ("version", jsonx::s(&e.version)),
        ("description", jsonx::s(&e.description)),
        ("enabled", jsonx::b(e.enabled)),
        ("badge", jsonx::s(&e.badge)),
        (
            "popup",
            e.popup.as_deref().map(jsonx::s).unwrap_or(Json::Null),
        ),
        (
            "permissions",
            jsonx::arr(e.permissions.iter().map(|p| jsonx::s(p)).collect()),
        ),
        (
            "host_permissions",
            jsonx::arr(e.host_permissions.iter().map(|p| jsonx::s(p)).collect()),
        ),
        ("content_scripts", jsonx::arr(e.content_scripts.clone())),
        ("storage", e.storage.clone()),
    ])
}
