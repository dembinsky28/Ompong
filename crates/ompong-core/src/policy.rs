//! Kebijakan privasi dan jaringan bawaan Ompong.
//!
//! Anti-lag dan privasi sejalan di sini: tidak ada IPC per permintaan ke host,
//! tidak ada saran pencarian yang mengirim ketikan, tidak ada preconnect ke
//! pihak ketiga, dan pemblokiran dilakukan deklaratif/native di mesin.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackingLevel {
    Basic,
    Balanced,
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SitePermission {
    Camera,
    Microphone,
    Location,
    Notifications,
    ClipboardRead,
    Sensors,
    LocalFonts,
}

#[derive(Debug, Clone)]
pub struct Policy {
    pub tracking: TrackingLevel,
    pub block_ads_trackers: bool,
    /// Saran pencarian daring: mati, ketikan tidak dikirim sebelum Enter.
    pub search_suggestions_online: bool,
    /// Telemetri buatan Ompong: mati dan tidak ada saklar tersembunyi.
    pub ompong_telemetry: bool,
    pub https_only_public: bool,
    pub password_autosave_engine: bool,
    pub general_autofill_engine: bool,
    /// Preconnect hanya ke origin yang sama setelah gestur pengguna.
    pub preconnect_third_party: bool,
    pub cache_limit_mb: u64,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            tracking: TrackingLevel::Strict,
            block_ads_trackers: true,
            search_suggestions_online: false,
            ompong_telemetry: false,
            https_only_public: true,
            password_autosave_engine: false,
            general_autofill_engine: false,
            preconnect_third_party: false,
            cache_limit_mb: 256,
        }
    }
}

impl Policy {
    /// Izin situs selalu ditolak dulu; pengguna memberi izin per situs/sesi.
    pub fn default_site_permission(&self, _p: SitePermission) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    Allow,
    /// Naikkan http publik menjadi https.
    UpgradeHttps,
    /// Tanya pengguna dulu (turun ke http / skema eksternal).
    AskUser,
    Block,
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |x| x.1);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = auth.rsplit_once('@').map_or(auth, |x| x.1);
    host.split(':').next().unwrap_or("")
}

fn is_local_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.ends_with(".local")
        || host.parse::<std::net::IpAddr>().is_ok_and(|ip| match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified()
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback() || v6.is_unspecified() || (v6.segments()[0] & 0xfe00) == 0xfc00
            }
        })
}

/// Keputusan navigasi tingkat atas dari ketikan pengguna/tautan.
/// `javascript:` dan `data:` tingkat atas diblokir; berkas lokal hanya dari
/// ketikan eksplisit pengguna (`typed_by_user`), bukan dari halaman web.
pub fn navigation_decision(url: &str, typed_by_user: bool, policy: &Policy) -> Navigation {
    let lower = url.trim().to_ascii_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("data:text/html") {
        return Navigation::Block;
    }
    if lower.starts_with("https://") || lower == "about:blank" || lower.starts_with("ompong://") {
        return Navigation::Allow;
    }
    if lower.starts_with("http://") {
        if is_local_host(host_of(&lower)) || !policy.https_only_public {
            return Navigation::Allow;
        }
        return Navigation::UpgradeHttps;
    }
    if lower.starts_with("file://") {
        return if typed_by_user {
            Navigation::Allow
        } else {
            Navigation::AskUser
        };
    }
    if lower.starts_with("chrome-extension://") || lower.starts_with("moz-extension://") {
        return Navigation::Allow;
    }
    // Skema aplikasi eksternal (mailto:, tel:, ms-...): selalu tanya.
    if lower.contains(':') {
        return Navigation::AskUser;
    }
    Navigation::AskUser
}

/// Mesin pencari bawaan bukan Google; saran hanya dari riwayat/bookmark lokal.
pub const DEFAULT_SEARCH: (&str, &str) = ("DuckDuckGo", "https://duckduckgo.com/?q=");
pub const SEARCH_ENGINES: [(&str, &str); 5] = [
    DEFAULT_SEARCH,
    ("Brave", "https://search.brave.com/search?q="),
    ("Google", "https://www.google.com/search?q="),
    ("Bing", "https://www.bing.com/search?q="),
    ("Ecosia", "https://www.ecosia.org/search?q="),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_private_and_fast() {
        let p = Policy::default();
        assert_eq!(p.tracking, TrackingLevel::Strict);
        assert!(!p.search_suggestions_online);
        assert!(!p.ompong_telemetry);
        assert!(!p.password_autosave_engine);
        assert!(!p.general_autofill_engine);
        assert!(!p.preconnect_third_party);
        assert!(!p.default_site_permission(SitePermission::Camera));
        assert_eq!(DEFAULT_SEARCH.0, "DuckDuckGo");
    }

    #[test]
    fn https_upgrade_except_local() {
        let p = Policy::default();
        assert_eq!(
            navigation_decision("http://contoh.id/x", true, &p),
            Navigation::UpgradeHttps
        );
        assert_eq!(
            navigation_decision("http://localhost:3000/x", true, &p),
            Navigation::Allow
        );
        assert_eq!(
            navigation_decision("http://192.168.1.1/", true, &p),
            Navigation::Allow
        );
        assert_eq!(
            navigation_decision("https://contoh.id/", false, &p),
            Navigation::Allow
        );
    }

    #[test]
    fn dangerous_schemes() {
        let p = Policy::default();
        assert_eq!(
            navigation_decision("javascript:alert(1)", true, &p),
            Navigation::Block
        );
        assert_eq!(
            navigation_decision("data:text/html,<b>x</b>", false, &p),
            Navigation::Block
        );
        assert_eq!(
            navigation_decision("file:///C:/x.html", true, &p),
            Navigation::Allow
        );
        assert_eq!(
            navigation_decision("file:///C:/x.html", false, &p),
            Navigation::AskUser
        );
        assert_eq!(
            navigation_decision("mailto:a@b.id", false, &p),
            Navigation::AskUser
        );
    }
}
