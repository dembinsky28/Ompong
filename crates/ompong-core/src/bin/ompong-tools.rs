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

use std::io::Read;
use std::process::ExitCode;

use ompong_core::extension::{parse_manifest, permission_report, Risk};
use ompong_core::json::{parse, Json};
use ompong_core::shield::{Action, AdsMode, Category, Request, ResourceType, Shield, SiteSettings};
use ompong_core::tabs::{decide, Action as TabAction, GovernorConfig, Tab, TabState};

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

fn validate_extension() -> Result<String, String> {
    let input = parse(&stdin())?;
    let text = input
        .get("manifestText")
        .and_then(Json::as_str)
        .ok_or("manifestText wajib")?;
    match parse_manifest(text) {
        Ok(m) => {
            let perms: Vec<String> = permission_report(&m)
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
            Ok(format!(
                "{{\"ok\":true,\"name\":\"{}\",\"version\":\"{}\",\"manifestVersion\":{},\"hasPopup\":{},\"permissions\":[{}]}}",
                esc(&m.name),
                esc(&m.version),
                m.manifest_version,
                m.has_action_popup,
                perms.join(",")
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("shield-check") => shield_check(&args),
        Some("selectors") => selectors(&args),
        Some("validate-extension") => validate_extension(),
        Some("governor") => governor(),
        _ => Err("pakai: ompong-tools shield-check|selectors|validate-extension|governor".into()),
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
