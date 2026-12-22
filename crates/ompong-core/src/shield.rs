//! Ompong Shield: mesin filter iklan/pelacak orisinal Ompong.
//!
//! Subset sintaks EasyList/AdGuard yang aman dan cepat:
//! `||domain^`, `||domain/path`, pengecualian `@@`, opsi `$third-party`,
//! `~third-party`, tipe sumber daya, `domain=`, `important`; kosmetik
//! `##selector`, pengecualian `#@#`, dan scriptlet `##+js(nama,args)` yang
//! hanya boleh merujuk registry internal (tidak pernah mengevaluasi kode
//! dari daftar filter).
//!
//! Anti-lag: aturan jaringan diindeks per domain (hash map), lookup hanya
//! memeriksa sufiks host permintaan, bukan memindai seluruh daftar. Keputusan
//! dibuat native/deklaratif di mesin; tidak ada IPC per permintaan ke host
//! dan tidak ada script berinterval di halaman.
//!
//! Batas jujur: iklan first-party/SSAI yang menyatu dengan stream (sebagian
//! iklan YouTube/Spotify) tidak selalu bisa dipisah oleh filter jaringan.
//! Shield berlapis (jaringan + kosmetik + scriptlet registry), dan klaim
//! pemblokiran ditentukan matriks uji situs nyata, bukan modul ini.

use std::collections::HashMap;

/// Batas keras agar daftar jahat/rusak tidak menghabiskan memori.
pub const MAX_RULES: usize = 200_000;
pub const MAX_LINE_BYTES: usize = 2_048;
pub const MAX_SELECTOR_BYTES: usize = 512;
pub const MAX_LIST_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Ads,
    Trackers,
    Social,
    Fingerprinting,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceType {
    Script,
    Image,
    Stylesheet,
    Xhr,
    Media,
    Document,
    Font,
    Subframe,
    Other,
}

impl ResourceType {
    fn from_option(name: &str) -> Option<Self> {
        Some(match name {
            "script" => Self::Script,
            "image" => Self::Image,
            "stylesheet" => Self::Stylesheet,
            "xhr" | "xmlhttprequest" => Self::Xhr,
            "media" => Self::Media,
            "document" => Self::Document,
            "font" => Self::Font,
            "subframe" | "subdocument" => Self::Subframe,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsMode {
    Off,
    Standard,
    Aggressive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookieMode {
    BlockThirdParty,
    AllowAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FingerprintMode {
    Off,
    Standard,
    Strict,
}

/// Pengaturan Shield per situs (panel perisai di toolbar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteSettings {
    pub enabled: bool,
    pub mode: AdsMode,
    pub cookies: CookieMode,
    pub fingerprint: FingerprintMode,
    pub https_upgrade: bool,
    pub block_scripts: bool,
    pub block_social_embeds: bool,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: AdsMode::Standard,
            cookies: CookieMode::BlockThirdParty,
            fingerprint: FingerprintMode::Standard,
            https_upgrade: true,
            block_scripts: false,
            block_social_embeds: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Request {
    pub url: String,
    /// Host halaman yang memicu permintaan (untuk third-party/domain=).
    pub page_host: String,
    pub resource_type: ResourceType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Allow,
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub action: Action,
    /// Aturan pemicu (teks asli), untuk panel/audit. None = tidak ada aturan.
    pub rule: Option<String>,
    pub category: Category,
}

impl Decision {
    fn allow() -> Self {
        Self {
            action: Action::Allow,
            rule: None,
            category: Category::Other,
        }
    }
}

#[derive(Debug, Clone)]
struct NetworkRule {
    raw: String,
    exception: bool,
    important: bool,
    domain: String,
    path: Option<String>,
    third_party: Option<bool>,
    types: Vec<ResourceType>,
    neg_types: Vec<ResourceType>,
    page_domains: Vec<String>,
    page_domains_excluded: Vec<String>,
    category: Category,
}

#[derive(Debug, Clone)]
struct CosmeticRule {
    domains: Vec<String>,
    excluded_domains: Vec<String>,
    selector: String,
    exception: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scriptlet {
    pub name: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone)]
struct ScriptletRule {
    domains: Vec<String>,
    excluded_domains: Vec<String>,
    scriptlet: Scriptlet,
}

/// Registry scriptlet internal. Daftar filter hanya boleh menyebut nama di
/// sini; implementasinya kode Ompong sendiri di lapisan mesin, bukan kode
/// dari daftar. Nama lain ditolak saat parse.
pub const SCRIPTLET_REGISTRY: &[&str] = &[
    "yt-ad-skip-guard",
    "spotify-upsell-hide",
    "fingerprint-noise",
    "social-embed-placeholder",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    pub line: usize,
    pub text: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct Shield {
    /// Indeks domain -> indeks aturan jaringan.
    by_domain: HashMap<String, Vec<usize>>,
    network: Vec<NetworkRule>,
    cosmetic: Vec<CosmeticRule>,
    scriptlets: Vec<ScriptletRule>,
}

fn valid_domain(d: &str) -> bool {
    !d.is_empty()
        && d.len() <= 253
        && d.contains('.')
        && !d.starts_with(['.', '-'])
        && !d.ends_with(['.', '-'])
        && d.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && d.split('.')
            .all(|label| !label.is_empty() && label.len() <= 63)
}

/// Host dari URL (tanpa port/userinfo), huruf kecil. Kosong bila tidak ada.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = auth.rsplit_once('@').map_or(auth, |x| x.1);
    let host = host.split(':').next().unwrap_or("");
    // Kontrak: lapisan mesin memberi URL ternormalisasi. Host dengan
    // backslash/kontrol/persen ditolak agar tidak ada differential parser.
    if host.len() > 253
        || host
            .bytes()
            .any(|b| b <= b' ' || b == b'\\' || b == b'%' || b == b'[' || b == b']')
    {
        return String::new();
    }
    host.trim_end_matches('.').to_ascii_lowercase()
}

fn path_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    match rest.find('/') {
        Some(i) => &rest[i..],
        None => "/",
    }
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain
        || (host.len() > domain.len()
            && host.ends_with(domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.')
}

/// Public suffix dua label yang umum (PSL ringkas yang dibundel). Aturan
/// yang domainnya persis public suffix ditolak: `||co.id^` akan memblokir
/// seluruh situs .co.id termasuk bank.
const PUBLIC_SUFFIXES: &[&str] = &[
    "co.id",
    "ac.id",
    "go.id",
    "or.id",
    "sch.id",
    "web.id",
    "my.id",
    "biz.id",
    "desa.id",
    "mil.id",
    "net.id",
    "ponpes.id",
    "github.io",
    "gitlab.io",
    "co.uk",
    "org.uk",
    "ac.uk",
    "com.au",
    "net.au",
    "org.au",
    "co.jp",
    "com.br",
    "com.cn",
    "com.tw",
    "com.hk",
    "com.sg",
    "com.my",
    "co.kr",
    "co.in",
    "com.mx",
    "com.ar",
    "com.co",
    "com.pe",
    "com.ve",
    "co.za",
    "com.ng",
    "com.eg",
    "com.pk",
    "com.bd",
    "com.vn",
    "com.ph",
    "co.th",
    "com.tr",
    "com.pl",
    "com.ru",
    "com.ua",
    "appspot.com",
    "herokuapp.com",
    "netlify.app",
    "vercel.app",
    "pages.dev",
    "workers.dev",
    "firebaseapp.com",
];

fn is_public_suffix(domain: &str) -> bool {
    PUBLIC_SUFFIXES.contains(&domain)
}

/// Domain registrable perkiraan: 3 label bila berakhiran public suffix
/// dua label, selain itu 2 label.
fn registrable_domain(host: &str) -> &str {
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() <= 2 {
        return host;
    }
    let last_two = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    let take = if is_public_suffix(&last_two) { 3 } else { 2 };
    let skip = labels.len().saturating_sub(take);
    let offset: usize = labels[..skip].iter().map(|l| l.len() + 1).sum();
    &host[offset..]
}

/// Perkiraan same-site: satu host adalah sufiks host lain. Sederhana dan
/// konservatif; public-suffix list penuh adalah pekerjaan lapisan mesin.
fn same_site(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && registrable_domain(a) == registrable_domain(b)
}

fn parse_domain_list(spec: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let (mut inc, mut exc) = (Vec::new(), Vec::new());
    for part in spec.split('|') {
        let part = part.trim().to_ascii_lowercase();
        if part.is_empty() {
            continue;
        }
        let (neg, dom) = match part.strip_prefix('~') {
            Some(d) => (true, d.to_string()),
            None => (false, part),
        };
        if !valid_domain(&dom) || is_public_suffix(&dom) {
            return Err(format!("domain tidak valid/public suffix: {dom}"));
        }
        if neg {
            exc.push(dom);
        } else {
            inc.push(dom);
        }
    }
    Ok((inc, exc))
}

fn parse_network(
    raw: &str,
    exception: bool,
    body: &str,
    category: Category,
) -> Result<NetworkRule, String> {
    let (pattern, options) = match body.split_once('$') {
        Some((p, o)) => (p, Some(o)),
        None => (body, None),
    };
    let pattern = pattern.trim();
    if pattern.starts_with('/') {
        return Err("aturan regex tidak didukung".into());
    }
    let anchored = pattern
        .strip_prefix("||")
        .ok_or("aturan jaringan harus diawali ||")?;
    let anchored = anchored.strip_suffix('^').unwrap_or(anchored);
    let (domain, path) = match anchored.find('/') {
        Some(i) => (&anchored[..i], Some(anchored[i..].to_string())),
        None => (anchored, None),
    };
    let domain = domain
        .strip_suffix('^')
        .unwrap_or(domain)
        .to_ascii_lowercase();
    if domain.contains('*') {
        return Err("wildcard domain tidak didukung".into());
    }
    if !valid_domain(&domain) || is_public_suffix(&domain) {
        return Err(format!("domain aturan tidak valid/public suffix: {domain}"));
    }
    if let Some(p) = &path {
        if p.len() > 512 || p.contains([' ', '<', '>', '"', '^', '*']) {
            return Err("path aturan tidak valid".into());
        }
    }
    let mut rule = NetworkRule {
        raw: raw.to_string(),
        exception,
        important: false,
        domain,
        path,
        third_party: None,
        types: Vec::new(),
        neg_types: Vec::new(),
        page_domains: Vec::new(),
        page_domains_excluded: Vec::new(),
        category,
    };
    if let Some(opts) = options {
        for opt in opts.split(',') {
            let opt = opt.trim().to_ascii_lowercase();
            if opt.is_empty() {
                continue;
            }
            match opt.as_str() {
                "important" => rule.important = true,
                "third-party" => rule.third_party = Some(true),
                "~third-party" | "first-party" => rule.third_party = Some(false),
                _ if opt.starts_with("domain=") => {
                    let (inc, exc) = parse_domain_list(&opt["domain=".len()..])?;
                    if inc.is_empty() && exc.is_empty() {
                        return Err("domain= kosong".into());
                    }
                    rule.page_domains = inc;
                    rule.page_domains_excluded = exc;
                }
                _ => {
                    let (neg, name) = match opt.strip_prefix('~') {
                        Some(n) => (true, n),
                        None => (false, opt.as_str()),
                    };
                    match ResourceType::from_option(name) {
                        Some(t) if neg => rule.neg_types.push(t),
                        Some(t) => rule.types.push(t),
                        // Opsi tak dikenal (redirect, csp, removeparam, ...)
                        // ditolak: lebih aman daripada diam-diam salah tafsir.
                        None => return Err(format!("opsi tidak didukung: {opt}")),
                    }
                }
            }
        }
    }
    Ok(rule)
}

fn valid_selector(sel: &str) -> bool {
    // Selector elemen struktural telanjang bisa menyembunyikan seluruh
    // halaman/form login: tolak. Selector harus spesifik (kelas/id/atribut
    // atau elemen kustom berstrip).
    let bare = sel.trim().to_ascii_lowercase();
    if matches!(
        bare.as_str(),
        "html"
            | "body"
            | "*"
            | ":root"
            | "main"
            | "form"
            | "input"
            | "button"
            | "a"
            | "div"
            | "span"
            | "section"
            | "header"
            | "footer"
            | "nav"
    ) {
        return false;
    }
    !sel.is_empty()
        && sel.len() <= MAX_SELECTOR_BYTES
        && !sel.contains(['{', '}', '<', '>', ';'])
        && !sel.to_ascii_lowercase().contains("javascript:")
        && !sel.to_ascii_lowercase().contains("expression(")
        && !sel.to_ascii_lowercase().contains("url(")
        && !sel.to_ascii_lowercase().contains("-moz-binding")
        && sel.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
}

fn parse_cosmetic_domains(spec: &str) -> Result<(Vec<String>, Vec<String>), String> {
    if spec.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let (mut inc, mut exc) = (Vec::new(), Vec::new());
    for part in spec.split(',') {
        let part = part.trim().to_ascii_lowercase();
        if part.is_empty() {
            continue;
        }
        let (neg, dom) = match part.strip_prefix('~') {
            Some(d) => (true, d.to_string()),
            None => (false, part),
        };
        if !valid_domain(&dom) || is_public_suffix(&dom) {
            return Err(format!("domain kosmetik tidak valid: {dom}"));
        }
        if neg {
            exc.push(dom);
        } else {
            inc.push(dom);
        }
    }
    if inc.is_empty() && exc.is_empty() {
        return Err("spesifikasi domain kosmetik kosong".into());
    }
    Ok((inc, exc))
}

fn parse_scriptlet(spec: &str) -> Result<Scriptlet, String> {
    // Bentuk: +js(nama, arg1, arg2)
    let inner = spec
        .strip_prefix("+js(")
        .and_then(|s| s.strip_suffix(')'))
        .ok_or("scriptlet harus berbentuk +js(nama,args)")?;
    let mut parts = inner.split(',').map(|p| p.trim().to_string());
    let name = parts.next().unwrap_or_default();
    if !SCRIPTLET_REGISTRY.contains(&name.as_str()) {
        return Err(format!("scriptlet tidak ada di registry: {name}"));
    }
    let args: Vec<String> = parts.collect();
    if args.len() > 4
        || args.iter().any(|a| {
            a.is_empty()
                || a.len() > 128
                || !a
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
        })
    {
        return Err("argumen scriptlet tidak valid".into());
    }
    Ok(Scriptlet { name, args })
}

impl Shield {
    /// Parse daftar filter. Baris rusak/berbahaya ditolak dan dilaporkan,
    /// baris lain tetap dipakai. `! Category: ads|trackers|social|
    /// fingerprinting|other` menetapkan kategori aturan berikutnya.
    pub fn from_list(text: &str) -> (Shield, Vec<Rejected>) {
        // Daftar eksternal (EasyList/uBlock) tidak punya komentar kategori
        // Ompong: kategori bawaan Ads agar aturan impor benar-benar aktif
        // di mode standar, bukan diam-diam no-op.
        Self::from_list_with_default(text, Category::Ads)
    }

    pub fn from_list_with_default(
        text: &str,
        default_category: Category,
    ) -> (Shield, Vec<Rejected>) {
        let mut shield = Shield::default();
        let mut rejected: Vec<Rejected> = Vec::new();
        // Daftar penolakan dibatasi agar daftar rusak tidak jadi DoS memori;
        // sisanya hanya dihitung dan diringkas di entri terakhir.
        let mut rejected_overflow = 0usize;
        let push_rejected = |rejected: &mut Vec<Rejected>, overflow: &mut usize, r: Rejected| {
            if rejected.len() < 1_000 {
                rejected.push(r);
            } else {
                *overflow += 1;
            }
        };
        if text.len() > MAX_LIST_BYTES {
            rejected.push(Rejected {
                line: 0,
                text: String::new(),
                reason: "daftar melebihi batas ukuran".into(),
            });
            return (shield, rejected);
        }
        let mut category = default_category;
        for (i, raw_line) in text.lines().enumerate() {
            let line_no = i + 1;
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if line.len() > MAX_LINE_BYTES {
                push_rejected(
                    &mut rejected,
                    &mut rejected_overflow,
                    Rejected {
                        line: line_no,
                        text: line.chars().take(80).collect(),
                        reason: "baris melebihi batas".into(),
                    },
                );
                continue;
            }
            if let Some(comment) = line.strip_prefix('!') {
                if let Some(cat) = comment.trim().strip_prefix("Category:") {
                    match cat.trim().to_ascii_lowercase().as_str() {
                        "ads" => category = Category::Ads,
                        "trackers" => category = Category::Trackers,
                        "social" => category = Category::Social,
                        "fingerprinting" => category = Category::Fingerprinting,
                        "other" => category = Category::Other,
                        other => push_rejected(
                            &mut rejected,
                            &mut rejected_overflow,
                            Rejected {
                                line: line_no,
                                text: line.chars().take(80).collect(),
                                reason: format!("kategori tidak dikenal: {other}"),
                            },
                        ),
                    }
                }
                continue;
            }
            if line.starts_with('[') {
                continue; // header [Adblock Plus] dsb.
            }
            let total = shield.network.len() + shield.cosmetic.len() + shield.scriptlets.len();
            if total >= MAX_RULES {
                push_rejected(
                    &mut rejected,
                    &mut rejected_overflow,
                    Rejected {
                        line: line_no,
                        text: line.chars().take(80).collect(),
                        reason: "jumlah aturan melebihi batas".into(),
                    },
                );
                break;
            }
            if let Err(reason) = shield.add_line(line, category) {
                push_rejected(
                    &mut rejected,
                    &mut rejected_overflow,
                    Rejected {
                        line: line_no,
                        text: line.chars().take(120).collect(),
                        reason,
                    },
                );
            }
        }
        if rejected_overflow > 0 {
            rejected.push(Rejected {
                line: 0,
                text: String::new(),
                reason: format!("dan {rejected_overflow} baris ditolak lainnya"),
            });
        }
        (shield, rejected)
    }

    fn add_line(&mut self, line: &str, category: Category) -> Result<(), String> {
        // Kosmetik / scriptlet: [domains]##... atau [domains]#@#...
        if let Some(idx) = line.find("##") {
            let (domains, rest) = line.split_at(idx);
            let body = &rest[2..];
            let (inc, exc) = parse_cosmetic_domains(domains)?;
            if let Some(scriptlet_spec) = body.strip_prefix("+js") {
                if inc.is_empty() {
                    return Err("scriptlet global tanpa domain ditolak".into());
                }
                let scriptlet = parse_scriptlet(&format!("+js{scriptlet_spec}"))?;
                self.scriptlets.push(ScriptletRule {
                    domains: inc,
                    excluded_domains: exc,
                    scriptlet,
                });
                return Ok(());
            }
            if !valid_selector(body) {
                return Err("selector kosmetik tidak valid/berbahaya".into());
            }
            self.cosmetic.push(CosmeticRule {
                domains: inc,
                excluded_domains: exc,
                selector: body.to_string(),
                exception: false,
            });
            return Ok(());
        }
        if let Some(idx) = line.find("#@#") {
            let (domains, rest) = line.split_at(idx);
            let body = &rest[3..];
            let (inc, exc) = parse_cosmetic_domains(domains)?;
            if !valid_selector(body) {
                return Err("selector pengecualian tidak valid".into());
            }
            self.cosmetic.push(CosmeticRule {
                domains: inc,
                excluded_domains: exc,
                selector: body.to_string(),
                exception: true,
            });
            return Ok(());
        }
        // Jaringan.
        let (exception, body) = match line.strip_prefix("@@") {
            Some(b) => (true, b),
            None => (false, line),
        };
        let rule = parse_network(line, exception, body, category)?;
        let idx = self.network.len();
        self.by_domain
            .entry(rule.domain.clone())
            .or_default()
            .push(idx);
        self.network.push(rule);
        Ok(())
    }

    pub fn rule_counts(&self) -> (usize, usize, usize) {
        (
            self.network.len(),
            self.cosmetic.len(),
            self.scriptlets.len(),
        )
    }

    fn rule_matches(&self, rule: &NetworkRule, req: &Request, host: &str) -> bool {
        if !host_matches(host, &rule.domain) {
            return false;
        }
        if let Some(path) = &rule.path {
            if !path_of(&req.url).starts_with(path.as_str()) {
                return false;
            }
        }
        let page = req.page_host.to_ascii_lowercase();
        if let Some(tp) = rule.third_party {
            let is_third = !same_site(host, &page);
            if is_third != tp {
                return false;
            }
        }
        if !rule.types.is_empty() && !rule.types.contains(&req.resource_type) {
            return false;
        }
        if rule.neg_types.contains(&req.resource_type) {
            return false;
        }
        if !rule.page_domains.is_empty()
            && !rule.page_domains.iter().any(|d| host_matches(&page, d))
        {
            return false;
        }
        if rule
            .page_domains_excluded
            .iter()
            .any(|d| host_matches(&page, d))
        {
            return false;
        }
        true
    }

    /// Keputusan untuk satu permintaan. Prioritas: pengecualian important >
    /// blokir important > pengecualian > blokir.
    pub fn check(&self, req: &Request, settings: &SiteSettings) -> Decision {
        if !settings.enabled {
            return Decision::allow();
        }
        let host = host_of(&req.url);
        if host.is_empty() {
            return Decision::allow();
        }
        // Lookup hanya sufiks host: a.b.example.com -> b.example.com -> ...
        let mut best: Option<(u8, &NetworkRule)> = None;
        let mut suffix: &str = &host;
        loop {
            if let Some(indices) = self.by_domain.get(suffix) {
                for &idx in indices {
                    let rule = &self.network[idx];
                    if !self.rule_matches(rule, req, &host) {
                        continue;
                    }
                    if !self.category_enabled(rule, req, &host, settings) {
                        continue;
                    }
                    let tier = match (rule.exception, rule.important) {
                        (true, true) => 4,
                        (false, true) => 3,
                        (true, false) => 2,
                        (false, false) => 1,
                    };
                    if best.is_none_or(|(t, _)| tier > t) {
                        best = Some((tier, rule));
                    }
                }
            }
            match suffix.find('.') {
                Some(i) => suffix = &suffix[i + 1..],
                None => break,
            }
        }
        // Pengecualian eksplisit menang atas blokir-script per situs;
        // mode Off mematikan aturan daftar, bukan pengaturan script pengguna.
        if let Some((_, rule)) = best {
            if rule.exception {
                return Decision {
                    action: Action::Allow,
                    rule: Some(rule.raw.clone()),
                    category: rule.category,
                };
            }
            if settings.mode != AdsMode::Off {
                return Decision {
                    action: Action::Block,
                    rule: Some(rule.raw.clone()),
                    category: rule.category,
                };
            }
        }
        if settings.block_scripts && req.resource_type == ResourceType::Script {
            return Decision {
                action: Action::Block,
                rule: Some("site-setting:block-scripts".into()),
                category: Category::Other,
            };
        }
        Decision::allow()
    }

    fn category_enabled(
        &self,
        rule: &NetworkRule,
        req: &Request,
        host: &str,
        settings: &SiteSettings,
    ) -> bool {
        if rule.exception {
            return true;
        }
        match rule.category {
            Category::Ads | Category::Trackers => {
                // Mode standar tidak memblokir pelacak first-party situs itu
                // sendiri (mengurangi kerusakan); agresif memblokir semua.
                !(settings.mode == AdsMode::Standard
                    && rule.category == Category::Trackers
                    && same_site(host, &req.page_host.to_ascii_lowercase()))
            }
            Category::Social => settings.block_social_embeds,
            Category::Fingerprinting => settings.fingerprint != FingerprintMode::Off,
            Category::Other => settings.mode == AdsMode::Aggressive,
        }
    }

    /// Selector kosmetik yang berlaku di host halaman (pengecualian menang).
    pub fn selectors_for(&self, page_host: &str, settings: &SiteSettings) -> Vec<String> {
        if !settings.enabled || settings.mode == AdsMode::Off {
            return Vec::new();
        }
        let host = page_host.to_ascii_lowercase();
        let applies = |r: &CosmeticRule| {
            (r.domains.is_empty() || r.domains.iter().any(|d| host_matches(&host, d)))
                && !r.excluded_domains.iter().any(|d| host_matches(&host, d))
        };
        let exceptions: Vec<&str> = self
            .cosmetic
            .iter()
            .filter(|r| r.exception && applies(r))
            .map(|r| r.selector.as_str())
            .collect();
        self.cosmetic
            .iter()
            .filter(|r| !r.exception && applies(r) && !exceptions.contains(&r.selector.as_str()))
            .map(|r| r.selector.clone())
            .collect()
    }

    /// Scriptlet registry yang berlaku di host halaman.
    pub fn scriptlets_for(&self, page_host: &str, settings: &SiteSettings) -> Vec<Scriptlet> {
        if !settings.enabled || settings.mode == AdsMode::Off {
            return Vec::new();
        }
        let host = page_host.to_ascii_lowercase();
        self.scriptlets
            .iter()
            .filter(|r| match r.scriptlet.name.as_str() {
                "fingerprint-noise" => settings.fingerprint != FingerprintMode::Off,
                "social-embed-placeholder" => settings.block_social_embeds,
                _ => true,
            })
            .filter(|r| {
                (r.domains.is_empty() || r.domains.iter().any(|d| host_matches(&host, d)))
                    && !r.excluded_domains.iter().any(|d| host_matches(&host, d))
            })
            .map(|r| r.scriptlet.clone())
            .collect()
    }
}

/// Penghitung blokir per tab/situs untuk badge dan panel Shield.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ShieldStats {
    pub ads: u64,
    pub trackers: u64,
    pub social: u64,
    pub fingerprinting: u64,
    pub other: u64,
}

impl ShieldStats {
    pub fn record(&mut self, decision: &Decision) {
        if decision.action != Action::Block {
            return;
        }
        match decision.category {
            Category::Ads => self.ads = self.ads.saturating_add(1),
            Category::Trackers => self.trackers = self.trackers.saturating_add(1),
            Category::Social => self.social = self.social.saturating_add(1),
            Category::Fingerprinting => self.fingerprinting = self.fingerprinting.saturating_add(1),
            Category::Other => self.other = self.other.saturating_add(1),
        }
    }

    pub fn total(&self) -> u64 {
        self.ads + self.trackers + self.social + self.fingerprinting + self.other
    }
}

#[derive(Debug, Default)]
pub struct TabCounters {
    per_tab: HashMap<u64, ShieldStats>,
}

impl TabCounters {
    pub fn record(&mut self, tab_id: u64, decision: &Decision) {
        self.per_tab.entry(tab_id).or_default().record(decision);
    }

    pub fn stats(&self, tab_id: u64) -> ShieldStats {
        self.per_tab.get(&tab_id).copied().unwrap_or_default()
    }

    pub fn reset_tab(&mut self, tab_id: u64) {
        self.per_tab.remove(&tab_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(url: &str, page: &str, t: ResourceType) -> Request {
        Request {
            url: url.into(),
            page_host: page.into(),
            resource_type: t,
        }
    }

    fn shield(list: &str) -> Shield {
        let (s, rejected) = Shield::from_list(list);
        assert!(rejected.is_empty(), "ditolak: {rejected:?}");
        s
    }

    #[test]
    fn domain_anchor_and_subdomain() {
        let s = shield("! Category: ads\n||doubleclick.net^\n");
        let d = s.check(
            &req(
                "https://ad.doubleclick.net/x.js",
                "contoh.id",
                ResourceType::Script,
            ),
            &SiteSettings::default(),
        );
        assert_eq!(d.action, Action::Block);
        assert_eq!(d.category, Category::Ads);
        assert!(d.rule.is_some());
        // Bukan sufiks domain: tidak boleh kena.
        let d = s.check(
            &req(
                "https://doubleclick.net.evil.id/x.js",
                "contoh.id",
                ResourceType::Script,
            ),
            &SiteSettings::default(),
        );
        assert_eq!(d.action, Action::Allow);
    }

    #[test]
    fn path_rule() {
        let s = shield("! Category: ads\n||youtube.com/pagead/\n");
        assert_eq!(
            s.check(
                &req(
                    "https://www.youtube.com/pagead/ad.js",
                    "youtube.com",
                    ResourceType::Script
                ),
                &SiteSettings::default()
            )
            .action,
            Action::Block
        );
        assert_eq!(
            s.check(
                &req(
                    "https://www.youtube.com/watch?v=x",
                    "youtube.com",
                    ResourceType::Document
                ),
                &SiteSettings::default()
            )
            .action,
            Action::Allow
        );
    }

    #[test]
    fn exception_wins_and_important_overrides() {
        let s = shield(
            "! Category: ads\n||ads.contoh.id^\n@@||ads.contoh.id/baik/\n||kuat.contoh.id^$important\n@@||kuat.contoh.id^\n",
        );
        let set = SiteSettings::default();
        assert_eq!(
            s.check(
                &req("https://ads.contoh.id/baik/x", "a.id", ResourceType::Image),
                &set
            )
            .action,
            Action::Allow
        );
        assert_eq!(
            s.check(
                &req("https://ads.contoh.id/jahat/x", "a.id", ResourceType::Image),
                &set
            )
            .action,
            Action::Block
        );
        // Blokir important mengalahkan pengecualian biasa.
        assert_eq!(
            s.check(
                &req("https://kuat.contoh.id/x", "a.id", ResourceType::Image),
                &set
            )
            .action,
            Action::Block
        );
    }

    #[test]
    fn third_party_and_type_options() {
        let s = shield(
            "! Category: trackers\n||tracker.id^$third-party,script\n! Category: ads\n||gambar.id^$image,~third-party\n",
        );
        let set = SiteSettings::default();
        assert_eq!(
            s.check(
                &req("https://tracker.id/t.js", "berita.id", ResourceType::Script),
                &set
            )
            .action,
            Action::Block
        );
        // Tipe salah: lolos.
        assert_eq!(
            s.check(
                &req("https://tracker.id/t.png", "berita.id", ResourceType::Image),
                &set
            )
            .action,
            Action::Allow
        );
        // First-party: opsi third-party tidak cocok.
        assert_eq!(
            s.check(
                &req(
                    "https://tracker.id/t.js",
                    "tracker.id",
                    ResourceType::Script
                ),
                &set
            )
            .action,
            Action::Allow
        );
        assert_eq!(
            s.check(
                &req("https://gambar.id/a.png", "gambar.id", ResourceType::Image),
                &set
            )
            .action,
            Action::Block
        );
    }

    #[test]
    fn domain_option_scopes_rule() {
        let s = shield("! Category: ads\n||iklan.id^$domain=berita.id|~sub.berita.id\n");
        let set = SiteSettings::default();
        assert_eq!(
            s.check(
                &req("https://iklan.id/x", "www.berita.id", ResourceType::Script),
                &set
            )
            .action,
            Action::Block
        );
        assert_eq!(
            s.check(
                &req("https://iklan.id/x", "sub.berita.id", ResourceType::Script),
                &set
            )
            .action,
            Action::Allow
        );
        assert_eq!(
            s.check(
                &req("https://iklan.id/x", "lain.id", ResourceType::Script),
                &set
            )
            .action,
            Action::Allow
        );
    }

    #[test]
    fn cosmetic_and_exception_per_domain() {
        let s = shield(
            "youtube.com##.ytp-ad-overlay-container\n##.banner-iklan\nyoutube.com#@#.banner-iklan\n",
        );
        let set = SiteSettings::default();
        let yt = s.selectors_for("www.youtube.com", &set);
        assert!(yt.contains(&".ytp-ad-overlay-container".to_string()));
        assert!(!yt.contains(&".banner-iklan".to_string()));
        let lain = s.selectors_for("contoh.id", &set);
        assert!(lain.contains(&".banner-iklan".to_string()));
        assert!(!lain.contains(&".ytp-ad-overlay-container".to_string()));
    }

    #[test]
    fn scriptlet_registry_only() {
        let (s, rejected) = Shield::from_list(
            "youtube.com##+js(yt-ad-skip-guard)\ncontoh.id##+js(eval-jahat,alert(1))\n",
        );
        assert_eq!(rejected.len(), 1);
        let got = s.scriptlets_for("www.youtube.com", &SiteSettings::default());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "yt-ad-skip-guard");
        assert!(s
            .scriptlets_for("contoh.id", &SiteSettings::default())
            .is_empty());
    }

    #[test]
    fn site_settings_off_aggressive_and_scripts() {
        let s = shield(
            "! Category: trackers\n||contoh.id/analytics.js\n! Category: other\n||lain.id/widget.js\n",
        );
        let r = req(
            "https://contoh.id/analytics.js",
            "contoh.id",
            ResourceType::Script,
        );
        // Standar: pelacak first-party dibiarkan.
        assert_eq!(s.check(&r, &SiteSettings::default()).action, Action::Allow);
        // Agresif: diblokir, kategori other ikut diblokir.
        let agg = SiteSettings {
            mode: AdsMode::Aggressive,
            ..SiteSettings::default()
        };
        assert_eq!(s.check(&r, &agg).action, Action::Block);
        assert_eq!(
            s.check(
                &req(
                    "https://lain.id/widget.js",
                    "contoh.id",
                    ResourceType::Script
                ),
                &agg
            )
            .action,
            Action::Block
        );
        // Shield mati per situs: semua lolos.
        let off = SiteSettings {
            enabled: false,
            ..agg
        };
        assert_eq!(s.check(&r, &off).action, Action::Allow);
        assert!(s.selectors_for("contoh.id", &off).is_empty());
        // Blokir script per situs.
        let noscript = SiteSettings {
            block_scripts: true,
            ..SiteSettings::default()
        };
        assert_eq!(s.check(&r, &noscript).action, Action::Block);
        assert_eq!(
            s.check(
                &req("https://contoh.id/a.png", "contoh.id", ResourceType::Image),
                &noscript
            )
            .action,
            Action::Allow
        );
    }

    #[test]
    fn social_and_fingerprint_toggles() {
        let s = shield(
            "! Category: social\n||connect.facebook.net^\n! Category: fingerprinting\n||fpjs.io^\n",
        );
        let set = SiteSettings::default();
        assert_eq!(
            s.check(
                &req(
                    "https://connect.facebook.net/sdk.js",
                    "a.id",
                    ResourceType::Script
                ),
                &set
            )
            .action,
            Action::Block
        );
        let allow_social = SiteSettings {
            block_social_embeds: false,
            fingerprint: FingerprintMode::Off,
            ..set
        };
        assert_eq!(
            s.check(
                &req(
                    "https://connect.facebook.net/sdk.js",
                    "a.id",
                    ResourceType::Script
                ),
                &allow_social
            )
            .action,
            Action::Allow
        );
        assert_eq!(
            s.check(
                &req("https://fpjs.io/x.js", "a.id", ResourceType::Script),
                &allow_social
            )
            .action,
            Action::Allow
        );
    }

    #[test]
    fn dangerous_and_broken_rules_rejected() {
        let (s, rejected) = Shield::from_list(
            "||ok.id^\n/iklan.*/\n||*.wildcard.id^\n||jahat.id^$redirect=noop.js\n||jahat2.id^$csp=script-src\ncontoh.id##.x{background:url(javascript:alert(1))}\ncontoh.id##+js(tidak-ada)\nbukan-aturan\n||tanpa-titik^\n",
        );
        assert_eq!(s.rule_counts().0, 1);
        assert_eq!(rejected.len(), 8, "{rejected:?}");
    }

    #[test]
    fn counters_per_tab() {
        let s =
            shield("! Category: ads\n||doubleclick.net^\n! Category: trackers\n||hotjar.com^\n");
        let set = SiteSettings::default();
        let mut counters = TabCounters::default();
        for url in [
            "https://doubleclick.net/a",
            "https://doubleclick.net/b",
            "https://hotjar.com/c",
            "https://contoh.id/d",
        ] {
            let d = s.check(&req(url, "berita.id", ResourceType::Script), &set);
            counters.record(7, &d);
        }
        let stats = counters.stats(7);
        assert_eq!(stats.ads, 2);
        assert_eq!(stats.trackers, 1);
        assert_eq!(stats.total(), 3);
        counters.reset_tab(7);
        assert_eq!(counters.stats(7).total(), 0);
    }

    #[test]
    fn youtube_spotify_fixture() {
        // Fixture menyerupai permintaan nyata; bukan bukti situs nyata.
        let s = shield(
            "! Category: ads\n||youtube.com/pagead/\n||youtube.com/api/stats/ads\n||open.spotify.com/ads/\nyoutube.com##ytd-ad-slot-renderer\nyoutube.com##.ytp-ad-overlay-container\nopen.spotify.com##[aria-label=\"Advertisement\"]\nyoutube.com##+js(yt-ad-skip-guard)\nopen.spotify.com##+js(spotify-upsell-hide)\n",
        );
        let set = SiteSettings::default();
        assert_eq!(
            s.check(
                &req(
                    "https://www.youtube.com/pagead/conversion.js",
                    "youtube.com",
                    ResourceType::Script
                ),
                &set
            )
            .action,
            Action::Block
        );
        // Stream video tidak boleh ikut terblokir.
        assert_eq!(
            s.check(
                &req(
                    "https://rr1.googlevideo.com/videoplayback?id=x",
                    "youtube.com",
                    ResourceType::Media
                ),
                &set
            )
            .action,
            Action::Allow
        );
        assert_eq!(
            s.check(
                &req(
                    "https://open.spotify.com/ads/banner.png",
                    "open.spotify.com",
                    ResourceType::Image
                ),
                &set
            )
            .action,
            Action::Block
        );
        assert!(s
            .selectors_for("www.youtube.com", &set)
            .contains(&"ytd-ad-slot-renderer".to_string()));
        assert_eq!(s.scriptlets_for("open.spotify.com", &set).len(), 1);
    }

    #[test]
    fn lookup_scales_with_many_rules() {
        // 50 ribu aturan: lookup harus tetap cepat karena indeks domain.
        let mut list = String::from("! Category: ads\n");
        for i in 0..50_000 {
            list.push_str(&format!("||iklan{i}.example.com^\n"));
        }
        let (s, rejected) = Shield::from_list(&list);
        assert!(rejected.is_empty());
        let set = SiteSettings::default();
        let start = std::time::Instant::now();
        let mut blocked = 0;
        for i in 0..10_000 {
            let url = format!("https://iklan{}.example.com/x.js", i % 50_000);
            if s.check(&req(&url, "berita.id", ResourceType::Script), &set)
                .action
                == Action::Block
            {
                blocked += 1;
            }
            let miss = s.check(
                &req(
                    "https://aman.contoh.id/x.js",
                    "berita.id",
                    ResourceType::Script,
                ),
                &set,
            );
            assert_eq!(miss.action, Action::Allow);
        }
        assert_eq!(blocked, 10_000);
        // Batas longgar anti-regresi linear-scan, bukan benchmark resmi.
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "lookup terlalu lambat: {:?}",
            start.elapsed()
        );
    }
    #[test]
    fn default_list_parses_clean() {
        let list = include_str!("../../../assets/filters/ompong-default.txt");
        let (s, rejected) = Shield::from_list(list);
        assert!(rejected.is_empty(), "daftar bawaan ditolak: {rejected:?}");
        let (network, cosmetic, scriptlets) = s.rule_counts();
        assert!(network > 200, "aturan jaringan: {network}");
        assert!(cosmetic >= 20, "aturan kosmetik: {cosmetic}");
        assert!(scriptlets >= 2, "scriptlet: {scriptlets}");
        let set = SiteSettings::default();
        assert_eq!(
            s.check(
                &req(
                    "https://www.youtube.com/pagead/x.js",
                    "youtube.com",
                    ResourceType::Script
                ),
                &set
            )
            .action,
            Action::Block
        );
        assert_eq!(
            s.check(
                &req(
                    "https://rr2.googlevideo.com/videoplayback?id=y",
                    "youtube.com",
                    ResourceType::Media
                ),
                &set
            )
            .action,
            Action::Allow
        );
    }
    #[test]
    fn audit_regressions() {
        let set = SiteSettings::default();
        // K3: daftar impor tanpa kategori aktif di mode standar.
        let s = shield("||doubleclick.net^\n");
        assert_eq!(
            s.check(
                &req("https://doubleclick.net/x", "a.id", ResourceType::Script),
                &set
            )
            .action,
            Action::Block
        );
        // K4/S2/S3: selector telanjang, domain kosong, path ^ ditolak.
        let (_, rejected) = Shield::from_list(
            ",##body\ncontoh.id##body\n||iklan.id^$domain=\n||contoh.id/ads^banner\n||co.id^\n##+js(fingerprint-noise)\n",
        );
        assert_eq!(rejected.len(), 6, "{rejected:?}");
        // S1: subdomain saudara same-site; public suffix tidak diblokir.
        let s = shield("! Category: trackers\n||spclient.wg.spotify.com^$third-party\n");
        assert_eq!(
            s.check(
                &req(
                    "https://spclient.wg.spotify.com/x",
                    "open.spotify.com",
                    ResourceType::Xhr
                ),
                &set
            )
            .action,
            Action::Allow
        );
        // S4: daftar penolakan dibatasi.
        let bad = "x\n".repeat(50_000);
        let (_, rejected) = Shield::from_list(&bad);
        assert!(rejected.len() <= 1_001, "{}", rejected.len());
        // K1: anti-fraud lolos di standar, diblokir di agresif.
        let list = include_str!("../../../assets/filters/ompong-default.txt");
        let (s, rejected) = Shield::from_list(list);
        assert!(rejected.is_empty(), "{rejected:?}");
        let bank = req(
            "https://h.online-metrix.net/fp.js",
            "www.bca.co.id",
            ResourceType::Script,
        );
        assert_eq!(s.check(&bank, &set).action, Action::Allow);
        let agg = SiteSettings {
            mode: AdsMode::Aggressive,
            ..set
        };
        assert_eq!(s.check(&bank, &agg).action, Action::Block);
        // K2: tidak ada scriptlet global di daftar bawaan.
        assert!(s.scriptlets_for("www.bca.co.id", &set).is_empty());
    }
}
