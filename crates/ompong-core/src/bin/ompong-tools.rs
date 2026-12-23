//! ompong-tools: jembatan CLI ke ompong-core untuk prototipe dan harness E2E.
//!
//! Subcommand (stdin JSON, stdout JSON satu baris):
//! - `shield-check --list <path> [--mode standard|aggressive|off]`
//!   stdin: array {"url","pageHost","resourceType"} ->
//!   array {"url","action":"block|allow","category","rule"}
//! - `selectors --list <path> --host <host>` -> {"host","selectors":[...]}
//! - `validate-extension` stdin {"manifestText"} ->
//!   {"ok":bool,"name","version","manifestVersion","permissions":[{key,label,risk,optional}],"error"}
//! - `governor` stdin {"tabs":[{id,state,lastUsed,pinned,audible,downloading,formDirty,estimatedMb}],"activeId","now","config":{maxLive,ramBudgetMb,suspendAfterSecs,discardAfterSecs}}
//!   -> {"actions":[{"action":"suspend|discard","id"}]}
//! - `verify-crx <file> [--expected-id <id>]` -> {"ok":bool,"id","name","version","manifestVersion",
//!   "permissions":[{key,label,risk,optional}],"proofs":[{kind,extensionId,
//!   matchesCrxId}],"fileCount","totalUnpackedBytes"} atau {"ok":false,"error"}
//!   dengan exit code gagal.
//! - `verify-zip <file>` -> sama seperti verify-crx tanpa tanda tangan
//!   (paket unpacked/ZIP resmi), {"ok":bool,"signed":false,...}.

use std::io::Read;
use std::process::ExitCode;

use ompong_core::crx::{verify_crx, ProofKind, MAX_CRX_BYTES};
use ompong_core::extension::{parse_manifest, permission_report, Manifest, Risk};
use ompong_core::json::{parse, Json};
use ompong_core::shield::{Action, AdsMode, Category, Request, ResourceType, Shield, SiteSettings};
use ompong_core::tabs::{decide, Action as TabAction, GovernorConfig, Tab, TabState};
use ompong_core::zip::unpack_zip;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn stdin() -> String {
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    s
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn load_shield(args: &[String]) -> Result<Shield, String> {
    let path = arg(args, "--list").ok_or("--list wajib")?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("baca {path}: {e}"))?;
    let (shield, rejected) = Shield::from_list(&text);
    if !rejected.is_empty() {
        eprintln!("peringatan: {} aturan ditolak", rejected.len());
    }
    Ok(shield)
}

fn category_name(c: Category) -> &'static str {
    match c {
        Category::Ads => "ads",
        Category::Trackers => "trackers",
        Category::Social => "social",
        Category::Fingerprinting => "fingerprinting",
        Category::Other => "other",
    }
}

fn resource_type(name: &str) -> ResourceType {
    match name.to_ascii_lowercase().as_str() {
        "script" => ResourceType::Script,
        "image" => ResourceType::Image,
        "stylesheet" => ResourceType::Stylesheet,
        "xhr" | "fetch" | "xmlhttprequest" => ResourceType::Xhr,
        "media" => ResourceType::Media,
        "document" => ResourceType::Document,
        "font" => ResourceType::Font,
        "subframe" | "subdocument" | "iframe" => ResourceType::Subframe,
        _ => ResourceType::Other,
    }
}

fn shield_check(args: &[String]) -> Result<String, String> {
    let shield = load_shield(args)?;
    let mode = arg(args, "--mode").unwrap_or_else(|| "standard".into());
    let settings = SiteSettings {
        enabled: mode != "off",
        mode: match mode.as_str() {
            "aggressive" => AdsMode::Aggressive,
            "off" => AdsMode::Off,
            _ => AdsMode::Standard,
        },
        ..SiteSettings::default()
    };
    let input = parse(&stdin())?;
    let items = input.as_arr().ok_or("stdin harus array JSON")?;
    let mut out = String::from("[");
    for (i, item) in items.iter().enumerate() {
        let url = item.get("url").and_then(Json::as_str).unwrap_or("");
        let page = item.get("pageHost").and_then(Json::as_str).unwrap_or("");
        let rt = item
            .get("resourceType")
            .and_then(Json::as_str)
            .unwrap_or("other");
        let d = shield.check(
            &Request {
                url: url.to_string(),
                page_host: page.to_string(),
                resource_type: resource_type(rt),
            },
            &settings,
        );
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"url\":\"{}\",\"action\":\"{}\",\"category\":\"{}\",\"rule\":{}}}",
            esc(url),
            if d.action == Action::Block {
                "block"
            } else {
                "allow"
            },
            category_name(d.category),
            d.rule
                .as_ref()
                .map(|r| format!("\"{}\"", esc(r)))
                .unwrap_or_else(|| "null".into())
        ));
    }
    out.push(']');
    Ok(out)
}

fn selectors(args: &[String]) -> Result<String, String> {
    let shield = load_shield(args)?;
    let host = arg(args, "--host").ok_or("--host wajib")?;
    let sels = shield.selectors_for(&host, &SiteSettings::default());
    let list: Vec<String> = sels.iter().map(|s| format!("\"{}\"", esc(s))).collect();
    Ok(format!(
        "{{\"host\":\"{}\",\"selectors\":[{}]}}",
        esc(&host),
        list.join(",")
    ))
}

fn permissions_json(m: &Manifest) -> String {
    let perms: Vec<String> = permission_report(m)
        .iter()
        .map(|p| {
            format!(
                "{{\"key\":\"{}\",\"label\":\"{}\",\"risk\":\"{}\",\"optional\":{}}}",
                esc(&p.key),
                esc(&p.label_id),
                match p.risk {
                    Risk::Rendah => "rendah",
                    Risk::Sedang => "sedang",
                    Risk::Tinggi => "tinggi",
                    Risk::Kritis => "kritis",
                },
                p.optional
            )
        })
        .collect();
    perms.join(",")
}

fn validate_extension() -> Result<String, String> {
    let input = parse(&stdin())?;
    let text = input
        .get("manifestText")
        .and_then(Json::as_str)
        .ok_or("manifestText wajib")?;
    match parse_manifest(text) {
        Ok(m) => {
            let perms = permissions_json(&m);
            Ok(format!(
                "{{\"ok\":true,\"name\":\"{}\",\"version\":\"{}\",\"manifestVersion\":{},\"hasPopup\":{},\"permissions\":[{}]}}",
                esc(&m.name),
                esc(&m.version),
                m.manifest_version,
                m.has_action_popup,
                perms
            ))
        }
        Err(e) => Ok(format!(
            "{{\"ok\":false,\"error\":\"{}\",\"permissions\":[]}}",
            esc(&e)
        )),
    }
}

fn governor() -> Result<String, String> {
    let input = parse(&stdin())?;
    let now = input.get("now").and_then(Json::as_u64).unwrap_or(0);
    let active = input.get("activeId").and_then(Json::as_u64).unwrap_or(0);
    let cfgj = input.get("config").cloned().unwrap_or(Json::Null);
    let cfg = GovernorConfig {
        max_live: cfgj.get("maxLive").and_then(Json::as_u64).unwrap_or(8) as usize,
        ram_budget_mb: cfgj
            .get("ramBudgetMb")
            .and_then(Json::as_u64)
            .unwrap_or(900),
        suspend_after_secs: cfgj
            .get("suspendAfterSecs")
            .and_then(Json::as_u64)
            .unwrap_or(30),
        discard_after_secs: cfgj
            .get("discardAfterSecs")
            .and_then(Json::as_u64)
            .unwrap_or(600),
    };
    let mut tabs = Vec::new();
    if let Some(items) = input.get("tabs").and_then(Json::as_arr) {
        for t in items {
            let state = match t.get("state").and_then(Json::as_str).unwrap_or("live") {
                "suspended" => TabState::Suspended,
                "discarded" => TabState::Discarded,
                _ => TabState::Live,
            };
            let flag = |k: &str| matches!(t.get(k), Some(Json::Bool(true)));
            tabs.push(Tab {
                id: t.get("id").and_then(Json::as_u64).unwrap_or(0),
                state,
                last_used: t.get("lastUsed").and_then(Json::as_u64).unwrap_or(now),
                pinned: flag("pinned"),
                audible: flag("audible"),
                downloading: flag("downloading"),
                form_dirty: flag("formDirty"),
                estimated_mb: t.get("estimatedMb").and_then(Json::as_u64).unwrap_or(0),
            });
        }
    }
    let actions: Vec<String> = decide(&tabs, active, now, &cfg)
        .iter()
        .map(|a| match a {
            TabAction::Suspend(id) => format!("{{\"action\":\"suspend\",\"id\":{id}}}"),
            TabAction::Discard(id) => format!("{{\"action\":\"discard\",\"id\":{id}}}"),
        })
        .collect();
    Ok(format!("{{\"actions\":[{}]}}", actions.join(",")))
}

/// Parse argumen verify-crx: tepat satu path berkas dan opsional
/// `--expected-id <id>` (atau `--expected-id=<id>`), urutan bebas.
/// Apa pun yang tidak dikenal ditolak (fail-closed), bukan diabaikan.
fn parse_verify_crx_args(args: &[String]) -> Result<(String, Option<String>), String> {
    const USAGE: &str = "pakai: ompong-tools verify-crx <file> [--expected-id <id>]";
    let mut path: Option<String> = None;
    let mut expected_id: Option<String> = None;
    let mut iter = args.iter().skip(1);
    while let Some(a) = iter.next() {
        if a == "--expected-id" {
            if expected_id.is_some() {
                return Err(format!("--expected-id ganda; {USAGE}"));
            }
            expected_id = Some(iter.next().cloned().ok_or(USAGE)?);
        } else if let Some(id) = a.strip_prefix("--expected-id=") {
            if expected_id.is_some() {
                return Err(format!("--expected-id ganda; {USAGE}"));
            }
            if id.is_empty() {
                return Err(USAGE.into());
            }
            expected_id = Some(id.to_string());
        } else if a.starts_with("--") {
            return Err(format!("opsi tidak dikenal {a:?}; {USAGE}"));
        } else if path.is_none() {
            path = Some(a.clone());
        } else {
            return Err(format!("argumen berlebih {a:?}; {USAGE}"));
        }
    }
    Ok((path.ok_or(USAGE)?, expected_id))
}

/// Hasil verify-crx: Ok(JSON) bila sah, Err(JSON) bila ditolak/gagal baca.
/// Keduanya dicetak ke stdout; Err membuat exit code gagal.
fn verify_crx_cmd(args: &[String]) -> Result<String, String> {
    let fail = |msg: &str| -> String { format!("{{\"ok\":false,\"error\":\"{}\"}}", esc(msg)) };
    let (path, expected_id) = parse_verify_crx_args(args).map_err(|e| fail(&e))?;
    let meta = std::fs::metadata(&path).map_err(|e| fail(&format!("baca {path}: {e}")))?;
    if meta.len() > MAX_CRX_BYTES as u64 {
        return Err(fail(&format!("berkas melebihi {MAX_CRX_BYTES} byte")));
    }
    let file = std::fs::File::open(&path).map_err(|e| fail(&format!("baca {path}: {e}")))?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_CRX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| fail(&format!("baca {path}: {e}")))?;
    match verify_crx(&bytes, expected_id.as_deref()) {
        Ok(ext) => {
            let proofs: Vec<String> = ext
                .proofs
                .iter()
                .map(|p| {
                    format!(
                        "{{\"kind\":\"{}\",\"extensionId\":\"{}\",\"matchesCrxId\":{}}}",
                        match p.kind {
                            ProofKind::Rsa => "rsa",
                            ProofKind::Ecdsa => "ecdsa",
                        },
                        esc(&p.extension_id),
                        p.matches_crx_id
                    )
                })
                .collect();
            Ok(format!(
                "{{\"ok\":true,\"id\":\"{}\",\"name\":\"{}\",\"version\":\"{}\",\"manifestVersion\":{},\"permissions\":[{}],\"proofs\":[{}],\"fileCount\":{},\"totalUnpackedBytes\":{}}}",
                esc(&ext.id),
                esc(&ext.manifest.name),
                esc(&ext.manifest.version),
                ext.manifest.manifest_version,
                permissions_json(&ext.manifest),
                proofs.join(","),
                ext.files.len(),
                ext.total_unpacked_bytes
            ))
        }
        Err(e) => Err(fail(&e.to_string())),
    }
}

/// Paket ZIP ekstensi (unpacked) tanpa tanda tangan CRX: bongkar aman +
/// validasi manifest/izin. Untuk paket resmi yang didistribusikan sebagai ZIP.
fn verify_zip_cmd(args: &[String]) -> Result<String, String> {
    let fail = |msg: &str| -> String { format!("{{\"ok\":false,\"error\":\"{}\"}}", esc(msg)) };
    let path = match args.get(1) {
        Some(p) => p.clone(),
        None => return Err(fail("pakai: ompong-tools verify-zip <file>")),
    };
    let meta = std::fs::metadata(&path).map_err(|e| fail(&format!("baca {path}: {e}")))?;
    if meta.len() > MAX_CRX_BYTES as u64 {
        return Err(fail(&format!("berkas melebihi {MAX_CRX_BYTES} byte")));
    }
    let bytes = std::fs::read(&path).map_err(|e| fail(&format!("baca {path}: {e}")))?;
    let entries = unpack_zip(&bytes).map_err(|e| fail(&e.to_string()))?;
    let manifest_entry = entries
        .iter()
        .find(|e| !e.is_dir && e.path == "manifest.json")
        .ok_or_else(|| fail("manifest.json tidak ada di akar paket"))?;
    let text = String::from_utf8_lossy(&manifest_entry.data);
    let manifest = parse_manifest(&text).map_err(|e| fail(&e))?;
    let total: u64 = entries.iter().map(|e| e.data.len() as u64).sum();
    Ok(format!(
        "{{\"ok\":true,\"signed\":false,\"name\":\"{}\",\"version\":\"{}\",\"manifestVersion\":{},\"permissions\":[{}],\"fileCount\":{},\"totalUnpackedBytes\":{}}}",
        esc(&manifest.name),
        esc(&manifest.version),
        manifest.manifest_version,
        permissions_json(&manifest),
        entries.iter().filter(|e| !e.is_dir).count(),
        total
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(
        args.first().map(String::as_str),
        Some("verify-crx") | Some("verify-zip")
    ) {
        let cmd = if args[0] == "verify-zip" {
            verify_zip_cmd
        } else {
            verify_crx_cmd
        };
        return match cmd(&args) {
            Ok(out) => {
                println!("{out}");
                ExitCode::SUCCESS
            }
            Err(out) => {
                println!("{out}");
                ExitCode::FAILURE
            }
        };
    }
    let result = match args.first().map(String::as_str) {
        Some("shield-check") => shield_check(&args),
        Some("selectors") => selectors(&args),
        Some("validate-extension") => validate_extension(),
        Some("governor") => governor(),
        _ => Err(
            "pakai: ompong-tools shield-check|selectors|validate-extension|governor|verify-crx|verify-zip"
                .into(),
        ),
    };
    match result {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ompong-tools: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_verify_crx_args;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn verify_crx_args_expected_id_both_orders() {
        let id = "mdolcldjjcchpodaeajpdonioiaehofg";
        assert_eq!(
            parse_verify_crx_args(&args(&["verify-crx", "a.crx"])).unwrap(),
            ("a.crx".to_string(), None)
        );
        assert_eq!(
            parse_verify_crx_args(&args(&["verify-crx", "a.crx", "--expected-id", id])).unwrap(),
            ("a.crx".to_string(), Some(id.to_string()))
        );
        assert_eq!(
            parse_verify_crx_args(&args(&["verify-crx", "--expected-id", id, "a.crx"])).unwrap(),
            ("a.crx".to_string(), Some(id.to_string()))
        );
        assert_eq!(
            parse_verify_crx_args(&args(&[
                "verify-crx",
                "a.crx",
                &format!("--expected-id={id}")
            ]))
            .unwrap(),
            ("a.crx".to_string(), Some(id.to_string()))
        );
    }

    #[test]
    fn verify_crx_args_reject_garbage() {
        for bad in [
            vec!["verify-crx"],
            vec!["verify-crx", "a.crx", "--expected-id"],
            vec!["verify-crx", "a.crx", "--expected-id="],
            vec![
                "verify-crx",
                "a.crx",
                "--expected-id",
                "x",
                "--expected-id",
                "y",
            ],
            vec!["verify-crx", "a.crx", "--tidak-dikenal"],
            vec!["verify-crx", "a.crx", "b.crx"],
        ] {
            assert!(parse_verify_crx_args(&args(&bad)).is_err(), "{bad:?}");
        }
    }
}
