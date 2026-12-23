//! Logika murni host ekstensi Windows: rencana pasang dari manifest/CRX
//! (validator `ompong-core`), teks dialog izin, dan transisi daftar
//! ekstensi terpasang. Platform (`platform/webview.rs`) hanya mengeksekusi
//! rencana ini lewat `ICoreWebView2Profile7::AddBrowserExtension` dan
//! melaporkan hasilnya kembali ke sini. Teruji di Linux.

use ompong_core::crx::{verify_crx, CrxExtension};
use ompong_core::extension::{parse_manifest, permission_report, Manifest, PermissionInfo, Risk};

/// Ekstensi yang dilaporkan profil WebView2 (`ICoreWebView2BrowserExtension`
/// hanya memberi Id/Name/IsEnabled; versi tidak tersedia dari API itu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledExtension {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

/// Rencana pasang yang sudah lolos validator core dan siap ditampilkan
/// sebagai dialog izin sebelum pengguna menyetujui.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub name: String,
    pub version: String,
    pub manifest_version: u64,
    /// ID terverifikasi CRX; `None` untuk folder unpacked (ID ditentukan
    /// WebView2 dari path/kunci manifest saat dipasang).
    pub verified_id: Option<String>,
    pub permissions: Vec<PermissionInfo>,
}

impl InstallPlan {
    pub fn max_risk(&self) -> Option<Risk> {
        self.permissions.iter().map(|p| p.risk).max()
    }

    /// Teks dialog izin bahasa manusia. Semua izin manifest tampil —
    /// termasuk opsional dan yang tidak dikenal — urut risiko tertinggi
    /// (urutan dari `permission_report` core).
    pub fn dialog_text(&self, source: &str) -> String {
        let mut out = format!(
            "Pasang ekstensi \"{}\" versi {} (Manifest V{})?\nSumber: {source}\n",
            self.name, self.version, self.manifest_version
        );
        if let Some(id) = &self.verified_id {
            out.push_str(&format!("ID terverifikasi tanda tangan CRX3: {id}\n"));
        }
        if self.permissions.is_empty() {
            out.push_str(
                "\nEkstensi ini tidak meminta izin khusus menurut manifest-nya.\n\
                 Tetap hanya pasang dari sumber yang Anda percaya.",
            );
        } else {
            out.push_str("\nEkstensi ini meminta izin berikut:\n");
            for p in &self.permissions {
                let risk = match p.risk {
                    Risk::Rendah => "rendah",
                    Risk::Sedang => "sedang",
                    Risk::Tinggi => "TINGGI",
                    Risk::Kritis => "KRITIS",
                };
                let optional = if p.optional {
                    " (opsional, diminta belakangan)"
                } else {
                    ""
                };
                out.push_str(&format!("• [{}] {}{}\n", risk, p.label_id, optional));
            }
            out.push_str(
                "\nIzin di atas berlaku selama ekstensi aktif. \
                 Anda dapat menonaktifkan atau menghapusnya di Pengaturan → Ekstensi.",
            );
        }
        out
    }
}

fn plan_from_manifest(manifest: &Manifest, verified_id: Option<String>) -> InstallPlan {
    InstallPlan {
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        manifest_version: manifest.manifest_version,
        verified_id,
        permissions: permission_report(manifest),
    }
}

/// Rencana pasang folder unpacked dari teks `manifest.json`-nya.
pub fn plan_from_manifest_text(text: &str) -> Result<InstallPlan, String> {
    let manifest = parse_manifest(text).map_err(|e| format!("manifest.json tidak sah: {e}"))?;
    Ok(plan_from_manifest(&manifest, None))
}

/// Rencana pasang berkas `.crx`: tanda tangan CRX3, identitas, ZIP aman,
/// dan manifest diverifikasi `ompong-core` sebelum apa pun ditulis ke disk.
/// Mengembalikan juga paket terverifikasi untuk diekstrak platform.
pub fn plan_from_crx(bytes: &[u8]) -> Result<(InstallPlan, CrxExtension), String> {
    let crx = verify_crx(bytes, None).map_err(|e| format!("CRX ditolak: {e}"))?;
    let plan = plan_from_manifest(&crx.manifest, Some(crx.id.clone()));
    Ok((plan, crx))
}

/// Komponen path relatif yang aman untuk ekstraksi CRX (pertahanan kedua di
/// atas validasi ZIP core): menolak absolut, `..`, drive Windows, dan
/// pemisah backslash. `None` = path harus ditolak.
pub fn safe_relative_components(path: &str) -> Option<Vec<String>> {
    if path.is_empty() || path.contains('\\') || path.contains(':') || path.starts_with('/') {
        return None;
    }
    let mut out = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        // Nama yang ditolak/diabaikan Windows: akhiran titik/spasi
        // dipotong diam-diam oleh Win32 (bisa menabrak berkas lain) dan
        // nama perangkat cadangan (CON, NUL, COM1, ...) bukan berkas.
        if part.ends_with('.') || part.ends_with(' ') {
            return None;
        }
        let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
        const RESERVED: &[&str] = &[
            "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
            "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
        ];
        if RESERVED.contains(&stem.as_str()) {
            return None;
        }
        out.push(part.to_string());
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Tulis berkas CRX terverifikasi ke folder tujuan. Seluruh path
/// divalidasi (termasuk duplikat case-insensitive, yang bertabrakan di
/// filesystem Windows) SEBELUM folder lama disentuh, jadi paket buruk
/// tidak menghapus versi terpasang lalu gagal di tengah. Folder lama
/// versi sama dibersihkan agar tidak ada sisa berkas versi sebelumnya.
/// Logika ini murni `std::fs` agar teruji di Linux; platform hanya
/// memanggilnya sesudah dialog izin disetujui.
pub fn extract_crx(dest: &std::path::Path, crx: &CrxExtension) -> Result<(), String> {
    let mut targets: Vec<(std::path::PathBuf, bool, &[u8])> = Vec::with_capacity(crx.files.len());
    let mut seen: Vec<String> = Vec::with_capacity(crx.files.len());
    for entry in &crx.files {
        let Some(parts) = safe_relative_components(&entry.path) else {
            return Err(format!("Path berkas ekstensi ditolak: {}", entry.path));
        };
        let key = parts.join("/").to_lowercase();
        if seen.contains(&key) {
            return Err(format!(
                "Path berkas ekstensi duplikat (bertubrukan di Windows): {}",
                entry.path
            ));
        }
        seen.push(key);
        let mut target = dest.to_path_buf();
        for part in parts {
            target.push(part);
        }
        targets.push((target, entry.is_dir, &entry.data));
    }
    if dest.exists() {
        std::fs::remove_dir_all(dest)
            .map_err(|e| format!("Folder ekstensi lama tidak bisa dibersihkan: {e}"))?;
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("Folder ekstensi gagal dibuat: {e}"))?;
    for (target, is_dir, data) in targets {
        if is_dir {
            std::fs::create_dir_all(&target)
                .map_err(|e| format!("Folder {} gagal dibuat: {e}", target.display()))?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Folder induk {} gagal dibuat: {e}", target.display()))?;
            }
            std::fs::write(&target, data)
                .map_err(|e| format!("Berkas {} gagal ditulis: {e}", target.display()))?;
        }
    }
    Ok(())
}

/// Jendela daftar ekstensi yang tampil (maksimum `page` baris) untuk
/// offset gulir `offset`: offset dijepit agar jendela tidak pernah
/// melewati akhir daftar, dan daftar pendek selalu tampil utuh.
/// Mengembalikan rentang indeks `[start, end)`.
pub fn list_window(total: usize, offset: usize, page: usize) -> (usize, usize) {
    if total == 0 || page == 0 {
        return (0, 0);
    }
    let start = offset.min(total.saturating_sub(page));
    (start, (start + page).min(total))
}

/// Teks badge angka toolbar (Shield/ekstensi): selalu tampil termasuk
/// 0 (mockup v2), dibatasi "99+" agar pill tidak melebar tanpa batas.
pub fn badge_text(count: usize) -> String {
    if count > 99 {
        "99+".into()
    } else {
        count.to_string()
    }
}

/// Urutkan daftar dari profil: aktif dulu, lalu nama (case-insensitive).
pub fn sort_extensions(list: &mut [InstalledExtension]) {
    list.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then(a.id.cmp(&b.id))
    });
}

/// Sisipkan/perbarui satu ekstensi (hasil AddBrowserExtension) tanpa duplikat.
pub fn upsert(list: &mut Vec<InstalledExtension>, ext: InstalledExtension) {
    if let Some(slot) = list.iter_mut().find(|e| e.id == ext.id) {
        *slot = ext;
    } else {
        list.push(ext);
    }
    sort_extensions(list);
}

pub fn remove_by_id(list: &mut Vec<InstalledExtension>, id: &str) -> bool {
    let before = list.len();
    list.retain(|e| e.id != id);
    list.len() != before
}

pub fn set_enabled(list: &mut [InstalledExtension], id: &str, enabled: bool) -> bool {
    match list.iter_mut().find(|e| e.id == id) {
        Some(e) => {
            e.enabled = enabled;
            true
        }
        None => false,
    }
}

/// Ringkasan satu baris untuk baris status Pengaturan → Ekstensi.
pub fn summary_text(list: &[InstalledExtension]) -> String {
    if list.is_empty() {
        return "Belum ada ekstensi terpasang di profil ini".into();
    }
    let active = list.iter().filter(|e| e.enabled).count();
    format!(
        "{} ekstensi terpasang · {} aktif · {} nonaktif",
        list.len(),
        active,
        list.len() - active
    )
}

/// Label nilai baris satu ekstensi di pengaturan.
pub fn row_value(ext: &InstalledExtension) -> String {
    format!(
        "{} · {} — saklar untuk aktif/nonaktif, tombol Hapus untuk menghapus",
        ext.id,
        if ext.enabled { "aktif" } else { "nonaktif" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{
      "name": "Contoh Aman", "version": "1.2.3", "manifest_version": 3,
      "permissions": ["storage", "cookies", "izinBaruAneh"],
      "host_permissions": ["<all_urls>"],
      "optional_permissions": ["history"],
      "content_scripts": [{"matches": ["https://*.contoh.id/*"], "js": ["a.js"]}]
    }"#;

    #[test]
    fn dialog_lists_every_permission_with_risk() {
        let plan = plan_from_manifest_text(MANIFEST).unwrap();
        assert_eq!(plan.max_risk(), Some(Risk::Kritis));
        let text = plan.dialog_text("folder pilihan Anda");
        for want in [
            "Contoh Aman",
            "1.2.3",
            "Manifest V3",
            "KRITIS",
            "SEMUA situs",
            "tidak dikenal",
            "opsional",
            "contoh.id",
        ] {
            assert!(text.contains(want), "dialog kehilangan {want:?}:\n{text}");
        }
        // Risiko tertinggi tampil sebelum yang rendah.
        assert!(text.find("KRITIS").unwrap() < text.find("rendah").unwrap());
    }

    #[test]
    fn dialog_without_permissions_says_so() {
        let plan =
            plan_from_manifest_text(r#"{"name":"Polos","version":"0.1","manifest_version":3}"#)
                .unwrap();
        assert!(plan.permissions.is_empty());
        assert!(plan.dialog_text("x").contains("tidak meminta izin khusus"));
    }

    #[test]
    fn bad_manifest_and_bad_crx_rejected() {
        assert!(plan_from_manifest_text("{}").is_err());
        assert!(plan_from_manifest_text("bukan json").is_err());
        assert!(plan_from_crx(b"bukan crx sama sekali").is_err());
        assert!(plan_from_crx(&[]).is_err());
    }

    #[test]
    fn safe_components_reject_traversal() {
        assert_eq!(
            safe_relative_components("js/content.js"),
            Some(vec!["js".into(), "content.js".into()])
        );
        for bad in [
            "../evil.js",
            "a/../../evil",
            "/abs.js",
            "C:/evil",
            "a\\b.js",
            "",
            "a//b",
            "./a",
            "CON",
            "js/nul.txt",
            "js/com1",
            "berkas.",
            "folder /a.js",
        ] {
            assert_eq!(safe_relative_components(bad), None, "harus ditolak: {bad}");
        }
        // Nama mirip cadangan tetapi sah tetap lolos.
        assert!(safe_relative_components("console.js").is_some());
        assert!(safe_relative_components("js/null-utils.js").is_some());
    }

    fn fake_crx(files: Vec<(&str, bool, &[u8])>) -> CrxExtension {
        CrxExtension {
            id: "abcdefghijklmnopabcdefghijklmnop".into(),
            manifest: parse_manifest(r#"{"name":"Uji","version":"1.0","manifest_version":3}"#)
                .unwrap(),
            files: files
                .into_iter()
                .map(|(path, is_dir, data)| ompong_core::zip::ZipEntry {
                    path: path.into(),
                    is_dir,
                    data: data.to_vec(),
                })
                .collect(),
            proofs: Vec::new(),
            total_unpacked_bytes: 0,
        }
    }

    fn temp_dest(tag: &str) -> std::path::PathBuf {
        let dest =
            std::env::temp_dir().join(format!("ompong-ext-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dest);
        dest
    }

    #[test]
    fn extract_writes_nested_files_and_clears_stale() {
        let dest = temp_dest("ok");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("sisa-lama.txt"), b"lama").unwrap();
        let crx = fake_crx(vec![
            ("manifest.json", false, b"{}"),
            ("js", true, b""),
            ("js/content.js", false, b"console.log(1)"),
            ("icons/16.png", false, b"\x89PNG"),
        ]);
        extract_crx(&dest, &crx).unwrap();
        assert_eq!(
            std::fs::read(dest.join("js/content.js")).unwrap(),
            b"console.log(1)"
        );
        assert!(dest.join("icons/16.png").exists());
        assert!(
            !dest.join("sisa-lama.txt").exists(),
            "sisa versi lama harus bersih"
        );
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn extract_rejects_traversal_without_touching_existing() {
        let dest = temp_dest("jahat");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("terpasang.txt"), b"versi lama").unwrap();
        for files in [
            vec![("../evil.js", false, &b"x"[..])],
            vec![("a/../../evil.js", false, &b"x"[..])],
            vec![("/abs.js", false, &b"x"[..])],
            // Duplikat case-insensitive bertabrakan di Windows.
            vec![("A.js", false, &b"1"[..]), ("a.js", false, &b"2"[..])],
        ] {
            let crx = fake_crx(files);
            assert!(extract_crx(&dest, &crx).is_err());
            // Validasi mendahului penghapusan: versi lama utuh.
            assert_eq!(
                std::fs::read(dest.join("terpasang.txt")).unwrap(),
                b"versi lama"
            );
        }
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn list_window_clamps_offset() {
        assert_eq!(list_window(0, 0, 6), (0, 0));
        assert_eq!(list_window(4, 0, 6), (0, 4));
        assert_eq!(list_window(4, 3, 6), (0, 4), "daftar pendek utuh");
        assert_eq!(list_window(20, 0, 6), (0, 6));
        assert_eq!(list_window(20, 6, 6), (6, 12));
        assert_eq!(list_window(20, 14, 6), (14, 20));
        assert_eq!(list_window(20, 99, 6), (14, 20), "offset dijepit");
        assert_eq!(list_window(20, 0, 0), (0, 0));
    }

    #[test]
    fn badge_text_always_shows_count() {
        assert_eq!(badge_text(0), "0");
        assert_eq!(badge_text(12), "12");
        assert_eq!(badge_text(99), "99");
        assert_eq!(badge_text(100), "99+");
        assert_eq!(badge_text(10_000), "99+");
    }

    #[test]
    fn dialog_shows_verified_id_only_for_crx() {
        let mut plan = plan_from_manifest_text(MANIFEST).unwrap();
        assert!(!plan.dialog_text("folder").contains("ID terverifikasi"));
        plan.verified_id = Some("abcdefghijklmnopabcdefghijklmnop".into());
        let text = plan.dialog_text("berkas uji.crx");
        assert!(text.contains("ID terverifikasi tanda tangan CRX3"));
        assert!(text.contains("abcdefghijklmnopabcdefghijklmnop"));
        assert!(text.contains("berkas uji.crx"));
    }

    #[test]
    fn list_transitions() {
        let mut list = Vec::new();
        upsert(
            &mut list,
            InstalledExtension {
                id: "b".into(),
                name: "Beta".into(),
                enabled: false,
            },
        );
        upsert(
            &mut list,
            InstalledExtension {
                id: "a".into(),
                name: "Alfa".into(),
                enabled: true,
            },
        );
        // Aktif dulu walau nama belakangan.
        assert_eq!(list[0].id, "a");
        // Upsert id sama memperbarui, bukan menduplikat.
        upsert(
            &mut list,
            InstalledExtension {
                id: "a".into(),
                name: "Alfa 2".into(),
                enabled: true,
            },
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Alfa 2");
        assert!(set_enabled(&mut list, "b", true));
        assert!(!set_enabled(&mut list, "tidak-ada", true));
        assert!(summary_text(&list).contains("2 ekstensi"));
        assert!(remove_by_id(&mut list, "a"));
        assert!(!remove_by_id(&mut list, "a"));
        assert!(row_value(&list[0]).contains("aktif"));
    }
}
