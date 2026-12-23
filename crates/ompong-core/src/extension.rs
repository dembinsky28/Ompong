//! Manifest dan izin ekstensi Chrome (MV2/MV3).
//!
//! Prinsip Ompong: dialog izin tidak boleh memberi rasa aman palsu. Semua izin
//! yang diminta manifest — termasuk optional_permissions,
//! optional_host_permissions, dan content_scripts.matches — diterjemahkan ke
//! bahasa manusia; izin yang tidak dikenal ditandai eksplisit, bukan disembunyikan.
//! Verifikasi tanda tangan CRX3 dan pembongkaran ZIP aman ada di
//! [`crate::crx`] dan [`crate::zip`]; keputusan terima/tolak manifest dan
//! izinnya memakai aturan di sini.

use crate::json::{parse, Json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    Rendah,
    Sedang,
    Tinggi,
    Kritis,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionInfo {
    pub key: String,
    pub label_id: String,
    pub risk: Risk,
    /// true bila izin ini opsional (diminta belakangan saat runtime).
    pub optional: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub manifest_version: u64,
    pub description: String,
    pub permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    pub optional_permissions: Vec<String>,
    pub optional_host_permissions: Vec<String>,
    pub content_script_matches: Vec<String>,
    pub has_background: bool,
    pub has_action_popup: bool,
    pub has_options: bool,
    pub update_url: Option<String>,
    pub key_present: bool,
}

pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let v = parse(text)?;
    let name = v
        .get("name")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty() {
        return Err("manifest tanpa name".into());
    }
    let version = v
        .get("version")
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if parse_version(&version).is_none() {
        return Err(format!("version tidak sah: {version:?}"));
    }
    let mv = v
        .get("manifest_version")
        .and_then(Json::as_u64)
        .unwrap_or(0);
    if mv != 2 && mv != 3 {
        return Err(format!("manifest_version {mv} tidak dikenal"));
    }
    let mut matches = Vec::new();
    if let Some(scripts) = v.get("content_scripts").and_then(Json::as_arr) {
        for s in scripts {
            if let Some(m) = s.get("matches") {
                matches.extend(m.string_list());
            }
        }
    }
    Ok(Manifest {
        name,
        version,
        manifest_version: mv,
        description: v
            .get("description")
            .and_then(Json::as_str)
            .unwrap_or("")
            .into(),
        permissions: v
            .get("permissions")
            .map(Json::string_list)
            .unwrap_or_default(),
        host_permissions: v
            .get("host_permissions")
            .map(Json::string_list)
            .unwrap_or_default(),
        optional_permissions: v
            .get("optional_permissions")
            .map(Json::string_list)
            .unwrap_or_default(),
        optional_host_permissions: v
            .get("optional_host_permissions")
            .map(Json::string_list)
            .unwrap_or_default(),
        content_script_matches: matches,
        has_background: v.get("background").is_some(),
        has_action_popup: v
            .get("action")
            .and_then(|a| a.get("default_popup"))
            .is_some()
            || v.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .is_some(),
        has_options: v.get("options_page").is_some() || v.get("options_ui").is_some(),
        update_url: v
            .get("update_url")
            .and_then(Json::as_str)
            .map(str::to_owned),
        key_present: v.get("key").is_some(),
    })
}

/// ID ekstensi Chrome: 32 huruf a-p (hasil pemetaan nibble hash kunci publik).
pub fn valid_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// Versi ekstensi "1.2.3.4" -> [1,2,3,4]; menolak kosong/non-angka/terlalu panjang.
pub fn parse_version(v: &str) -> Option<Vec<u32>> {
    if v.is_empty() || v.len() > 32 {
        return None;
    }
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() > 4 {
        return None;
    }
    parts.iter().map(|p| p.parse::<u32>().ok()).collect()
}

/// true bila `new` benar-benar lebih baru dari `old` (anti-downgrade update).
pub fn is_newer(new: &str, old: &str) -> bool {
    match (parse_version(new), parse_version(old)) {
        (Some(a), Some(b)) => {
            let n = a.len().max(b.len());
            for i in 0..n {
                let (x, y) = (
                    a.get(i).copied().unwrap_or(0),
                    b.get(i).copied().unwrap_or(0),
                );
                if x != y {
                    return x > y;
                }
            }
            false
        }
        _ => false,
    }
}

fn catalog(key: &str) -> Option<(&'static str, Risk)> {
    use Risk::*;
    Some(match key {
        "activeTab" => ("Mengakses tab yang sedang dibuka saat ikon diklik", Rendah),
        "alarms" => ("Menjadwalkan tugas latar", Rendah),
        "storage" => ("Menyimpan data ekstensi sendiri", Rendah),
        "unlimitedStorage" => ("Menyimpan data tanpa batas kuota", Sedang),
        "contextMenus" => ("Menambah menu klik kanan", Rendah),
        "notifications" => ("Menampilkan notifikasi", Sedang),
        "idle" => ("Mengetahui kapan komputer menganggur", Sedang),
        "power" => ("Mengatur mode hemat daya komputer", Sedang),
        "tabs" => ("Melihat alamat dan judul semua tab", Tinggi),
        "tabGroups" => ("Melihat dan mengatur grup tab", Sedang),
        "sessions" => ("Melihat tab dan jendela yang baru ditutup", Tinggi),
        "history" => ("Membaca dan menghapus riwayat penjelajahan", Tinggi),
        "topSites" => ("Melihat situs yang paling sering dibuka", Tinggi),
        "bookmarks" => ("Membaca dan mengubah bookmark", Tinggi),
        "readingList" => ("Membaca daftar bacaan", Sedang),
        "cookies" => (
            "Membaca dan mengubah cookie semua situs yang diizinkan",
            Kritis,
        ),
        "scripting" => ("Menjalankan skrip di halaman web", Kritis),
        "webRequest" => ("Melihat dan mengubah permintaan jaringan", Kritis),
        "webRequestBlocking" => (
            "Memblokir/mengubah permintaan jaringan secara langsung",
            Kritis,
        ),
        "declarativeNetRequest" => (
            "Memblokir/mengalihkan permintaan dengan aturan deklaratif",
            Tinggi,
        ),
        "declarativeNetRequestWithHostAccess" => {
            ("Aturan jaringan deklaratif dengan akses host", Kritis)
        }
        "declarativeNetRequestFeedback" => ("Melihat aturan jaringan mana yang cocok", Sedang),
        "proxy" => ("Mengatur proxy: mengalihkan seluruh trafik browser", Kritis),
        "debugger" => ("Mengendalikan halaman lewat protokol debugger", Kritis),
        "nativeMessaging" => ("Berkomunikasi dengan aplikasi lain di komputer", Kritis),
        "management" => ("Melihat dan mengatur ekstensi lain", Kritis),
        "privacy" => ("Mengubah pengaturan privasi browser", Kritis),
        "contentSettings" => (
            "Mengubah izin konten situs (cookie, JavaScript, lokasi)",
            Kritis,
        ),
        "browsingData" => ("Menghapus riwayat, cookie, dan data penjelajahan", Kritis),
        "downloads" => ("Mengatur unduhan", Tinggi),
        "downloads.open" => ("Membuka berkas hasil unduhan", Tinggi),
        "downloads.ui" => ("Mengubah tampilan unduhan", Sedang),
        "clipboardRead" => ("Membaca papan klip", Tinggi),
        "clipboardWrite" => ("Menulis ke papan klip", Sedang),
        "geolocation" => ("Mengakses lokasi geografis", Tinggi),
        "identity" => ("Meminta token masuk akun Google", Kritis),
        "identity.email" => ("Melihat alamat email akun", Tinggi),
        "webNavigation" => ("Mengamati navigasi semua tab", Tinggi),
        "webAuthenticationProxy" => ("Menangani autentikasi WebAuthn/passkey", Kritis),
        "system.cpu" | "system.memory" | "system.storage" | "system.display" => {
            ("Membaca informasi perangkat keras komputer", Sedang)
        }
        "tts" => ("Menggunakan suara sintesis", Rendah),
        "search" => ("Mengubah mesin pencari bawaan", Tinggi),
        "favicon" => ("Membaca ikon situs", Rendah),
        "sidePanel" => ("Menampilkan panel samping", Rendah),
        "offscreen" => ("Menjalankan dokumen latar tersembunyi", Sedang),
        "background" => ("Berjalan terus di latar", Sedang),
        "gcm" => ("Menerima pesan push Google", Sedang),
        "fileSystem" | "fileBrowserHandler" => ("Mengakses berkas di komputer", Kritis),
        "hid" | "usb" | "serial" | "bluetooth" => ("Mengakses perangkat keras terhubung", Kritis),
        "vpnProvider" => ("Menjadi penyedia VPN", Kritis),
        "certificateProvider" => ("Menyediakan sertifikat klien", Kritis),
        "platformKeys" => ("Mengakses kunci/sertifikat platform", Kritis),
        "enterprise.deviceAttributes"
        | "enterprise.hardwarePlatform"
        | "enterprise.networkingAttributes" => ("Membaca atribut perangkat perusahaan", Tinggi),
        _ => return None,
    })
}

fn host_label(pattern: &str) -> (String, Risk) {
    if pattern == "<all_urls>" || pattern == "*://*/*" {
        (
            "Membaca dan mengubah data di SEMUA situs".into(),
            Risk::Kritis,
        )
    } else if pattern.contains("*://*") || pattern.starts_with("*://") {
        (
            format!("Mengakses situs yang cocok dengan {pattern}"),
            Risk::Tinggi,
        )
    } else {
        (format!("Mengakses {pattern}"), Risk::Sedang)
    }
}

fn push_info(out: &mut Vec<PermissionInfo>, key: &str, optional: bool) {
    if out.iter().any(|p| p.key == key && p.optional == optional) {
        return;
    }
    let (label, risk) = if key.contains("://") || key == "<all_urls>" {
        host_label(key)
    } else {
        match catalog(key) {
            Some((l, r)) => (l.to_string(), r),
            None => (
                format!("Izin tidak dikenal Ompong: {key} — perlakukan sebagai berisiko"),
                Risk::Tinggi,
            ),
        }
    };
    out.push(PermissionInfo {
        key: key.into(),
        label_id: label,
        risk,
        optional,
    });
}

/// Seluruh izin yang harus ditampilkan sebelum pasang, urut risiko tertinggi.
/// Daftar kosong berarti benar-benar tidak meminta izin khusus.
pub fn permission_report(m: &Manifest) -> Vec<PermissionInfo> {
    let mut out = Vec::new();
    for k in &m.permissions {
        push_info(&mut out, k, false);
    }
    for k in &m.host_permissions {
        push_info(&mut out, k, false);
    }
    for k in &m.content_script_matches {
        push_info(&mut out, k, false);
    }
    for k in &m.optional_permissions {
        push_info(&mut out, k, true);
    }
    for k in &m.optional_host_permissions {
        push_info(&mut out, k, true);
    }
    out.sort_by(|a, b| b.risk.cmp(&a.risk).then(a.key.cmp(&b.key)));
    out
}

/// Izin baru yang diminta versi update dibanding versi terpasang.
/// Update dengan izin baru tidak boleh dipasang diam-diam.
pub fn new_permissions(old: &Manifest, new: &Manifest) -> Vec<PermissionInfo> {
    let old_keys: Vec<String> = permission_report(old).into_iter().map(|p| p.key).collect();
    permission_report(new)
        .into_iter()
        .filter(|p| !old_keys.contains(&p.key))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "name": "Contoh", "version": "1.2", "manifest_version": 3,
      "permissions": ["storage", "cookies", "izinAnehBaru"],
      "host_permissions": ["<all_urls>"],
      "optional_permissions": ["history"],
      "optional_host_permissions": ["https://contoh.id/*"],
      "content_scripts": [{"matches": ["https://*.contoh.id/*"], "js": ["a.js"]}],
      "action": {"default_popup": "pop.html"},
      "options_ui": {"page": "opt.html"}
    }"#;

    #[test]
    fn report_covers_optional_and_unknown() {
        let m = parse_manifest(SAMPLE).unwrap();
        let r = permission_report(&m);
        let keys: Vec<&str> = r.iter().map(|p| p.key.as_str()).collect();
        for want in [
            "storage",
            "cookies",
            "izinAnehBaru",
            "<all_urls>",
            "history",
            "https://contoh.id/*",
            "https://*.contoh.id/*",
        ] {
            assert!(keys.contains(&want), "hilang {want}: {keys:?}");
        }
        assert_eq!(r[0].risk, Risk::Kritis);
        let unknown = r.iter().find(|p| p.key == "izinAnehBaru").unwrap();
        assert!(unknown.label_id.contains("tidak dikenal"));
        assert!(r.iter().find(|p| p.key == "history").unwrap().optional);
        assert!(m.has_action_popup && m.has_options);
    }

    #[test]
    fn rejects_bad_manifest() {
        assert!(parse_manifest("{}").is_err());
        assert!(parse_manifest(r#"{"name":"X","version":"a.b","manifest_version":3}"#).is_err());
        assert!(parse_manifest(r#"{"name":"X","version":"1","manifest_version":9}"#).is_err());
    }

    #[test]
    fn id_and_version_rules() {
        assert!(valid_extension_id("ddkjiahejlhfcafbddmgiahcphecmpfh"));
        assert!(!valid_extension_id("ddkjiahejlhfcafbddmgiahcphecmpf")); // 31
        assert!(!valid_extension_id("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"));
        assert!(is_newer("1.10", "1.9"));
        assert!(!is_newer("1.9", "1.10"));
        assert!(!is_newer("2.0", "2.0.0"));
    }

    #[test]
    fn update_permission_escalation_detected() {
        let old = parse_manifest(SAMPLE).unwrap();
        let new = parse_manifest(&SAMPLE.replace("\"storage\"", "\"storage\", \"proxy\"")).unwrap();
        let added = new_permissions(&old, &new);
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].key, "proxy");
        assert_eq!(added[0].risk, Risk::Kritis);
    }
}
