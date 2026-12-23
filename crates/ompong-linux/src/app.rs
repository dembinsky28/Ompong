//! Logika shell: tab di atas target CDP, navigasi, Ompong Shield lewat
//! intersepsi Fetch (daftar filter tertanam dari assets/filters), unduhan,
//! tab privat (browser context terpisah), dan snapshot state untuk UI.

use crate::cdp::{own_rss_kb, tree_rss_kb, Cdp};
use crate::ext;
use crate::jsonx;
use crate::store::{now_secs, Download, Store};
use ompong_core::json::Json;
use ompong_core::shield::{
    host_of, Action, AdsMode, Category, CookieMode, FingerprintMode, Request, ResourceType, Shield,
    SiteSettings, TabCounters,
};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

pub const FILTER_LIST: &str = include_str!("../../../assets/filters/ompong-default.txt");
const CDP_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct BlockedReq {
    pub url: String,
    pub rule: String,
    pub category: String,
    pub at: u64,
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u64,
    pub target_id: String,
    pub session: String,
    pub url: String,
    pub title: String,
    pub private: bool,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub main_frame: String,
    pub blocked: Vec<BlockedReq>,
    pub bootstrap_ids: Vec<String>,
    pub screencasting: bool,
    /// Konteks eksekusi isolated world per-ekstensi per
    /// frame di tab ini, dilacak dari Runtime.executionContextCreated.
    /// Dipakai deliver runtime.sendMessage agar evaluate berjalan di
    /// isolated world, bukan main world halaman.
    pub ext_contexts: Vec<ExtContext>,
}

#[derive(Debug, Clone)]
pub struct ExtContext {
    pub ext_id: String,
    pub frame_id: String,
    pub context_id: i64,
}

impl Tab {
    pub fn is_internal(&self) -> bool {
        self.url.starts_with("ompong://")
    }
}

pub struct App {
    pub store: Store,
    pub shield: Shield,
    pub rule_counts: (usize, usize, usize),
    pub tabs: Vec<Tab>,
    pub active: u64,
    pub next_tab: u64,
    pub private_context: Option<String>,
    pub viewport: (u32, u32),
    pub api_base: String,
    pub ext_secret: String,
    pub engine_product: String,
    pub counters: TabCounters,
    pub subscribers: Vec<mpsc::Sender<String>>,
    pub mem_cache: (u64, u64, u64), // (detik, engine_kb, shell_kb)
    pub quit: bool,
}

pub struct Shared {
    pub app: Mutex<App>,
    pub cdp: Arc<Cdp>,
}

impl Shared {
    pub fn new(
        cdp: Arc<Cdp>,
        store: Store,
        api_base: String,
        _token: String,
        ext_secret: String,
    ) -> Shared {
        let (shield, rejected) = Shield::from_list(FILTER_LIST);
        let rule_counts = shield.rule_counts();
        if !rejected.is_empty() {
            eprintln!(
                "ompong: {} baris daftar filter ditolak parser core",
                rejected.len()
            );
        }
        Shared {
            app: Mutex::new(App {
                store,
                shield,
                rule_counts,
                tabs: Vec::new(),
                active: 0,
                next_tab: 1,
                private_context: None,
                viewport: (1280, 800),
                api_base,
                ext_secret,
                engine_product: String::new(),
                counters: TabCounters::default(),
                subscribers: Vec::new(),
                mem_cache: (0, 0, 0),
                quit: false,
            }),
            cdp,
        }
    }

    // ---------- util ----------

    pub fn broadcast(&self, event: Json) {
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!("[dbg] broadcast mulai");
        }
        let text = jsonx::to_string(&event);
        let mut app = self.app.lock().unwrap();
        app.subscribers.retain(|tx| tx.send(text.clone()).is_ok());
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!("[dbg] broadcast selesai");
        }
    }

    pub fn push_state(&self) {
        let state = self.state_json();
        self.broadcast(jsonx::obj(vec![
            ("type", jsonx::s("state")),
            ("state", state),
        ]));
    }

    fn tab_session(&self, id: u64) -> Option<(String, String, bool)> {
        let app = self.app.lock().unwrap();
        app.tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| (t.session.clone(), t.url.clone(), t.private))
    }

    pub fn active_id(&self) -> u64 {
        self.app.lock().unwrap().active
    }

    // ---------- tab ----------

    pub fn new_tab(&self, url: Option<&str>, private: bool) -> Result<u64, String> {
        let (homepage, viewport) = {
            let app = self.app.lock().unwrap();
            (app.store.settings.homepage.clone(), app.viewport)
        };
        let target_url = url.unwrap_or(&homepage).to_string();
        let context_id = if private {
            Some(self.private_context()?)
        } else {
            None
        };
        let mut params = vec![("url", jsonx::s("about:blank"))];
        if let Some(ctx) = &context_id {
            params.push(("browserContextId", jsonx::s(ctx)));
        }
        let created =
            self.cdp
                .call(None, "Target.createTarget", jsonx::obj(params), CDP_TIMEOUT)?;
        let target_id = jsonx::get_str(&created, "targetId")
            .ok_or("Target.createTarget tanpa targetId")?
            .to_string();
        let attached = self.cdp.call(
            None,
            "Target.attachToTarget",
            jsonx::obj(vec![
                ("targetId", jsonx::s(&target_id)),
                ("flatten", jsonx::b(true)),
            ]),
            CDP_TIMEOUT,
        )?;
        let session = jsonx::get_str(&attached, "sessionId")
            .ok_or("attach tanpa sessionId")?
            .to_string();
        let sid = Some(session.as_str());
        let _ = self
            .cdp
            .call(sid, "Page.enable", jsonx::obj(vec![]), CDP_TIMEOUT);
        // Runtime.enable per sesi tab: tanpa ini event
        // executionContextCreated/Destroyed isolated world ekstensi tidak
        // dikirim mesin, dan deliver pesan tidak punya contextId.
        let _ = self
            .cdp
            .call(sid, "Runtime.enable", jsonx::obj(vec![]), CDP_TIMEOUT);
        let _ = self.cdp.call(
            sid,
            "Fetch.enable",
            jsonx::obj(vec![(
                "patterns",
                jsonx::arr(vec![jsonx::obj(vec![("urlPattern", jsonx::s("*"))])]),
            )]),
            CDP_TIMEOUT,
        );
        let _ = self.cdp.call(
            sid,
            "Emulation.setDeviceMetricsOverride",
            metrics_params(viewport),
            CDP_TIMEOUT,
        );
        let bootstrap_ids = self.register_bootstraps(&session);
        let id = {
            let mut app = self.app.lock().unwrap();
            let id = app.next_tab;
            app.next_tab += 1;
            app.tabs.push(Tab {
                id,
                target_id,
                session: session.clone(),
                url: "ompong://home".into(),
                title: "Tab baru".into(),
                private,
                loading: false,
                can_back: false,
                can_forward: false,
                main_frame: String::new(),
                blocked: Vec::new(),
                bootstrap_ids,
                screencasting: false,
                ext_contexts: Vec::new(),
            });
            app.active = id;
            id
        };
        self.refresh_screencast();
        if !target_url.starts_with("ompong://") {
            self.navigate(id, &target_url)?;
        } else {
            let mut app = self.app.lock().unwrap();
            if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == id) {
                tab.url = target_url.clone();
                tab.title = internal_title(&target_url).to_string();
            }
            drop(app);
            self.save_session();
            self.push_state();
        }
        Ok(id)
    }

    fn private_context(&self) -> Result<String, String> {
        {
            let app = self.app.lock().unwrap();
            if let Some(ctx) = &app.private_context {
                return Ok(ctx.clone());
            }
        }
        let created = self.cdp.call(
            None,
            "Target.createBrowserContext",
            jsonx::obj(vec![("disposeOnDetach", jsonx::b(true))]),
            CDP_TIMEOUT,
        )?;
        let ctx = jsonx::get_str(&created, "browserContextId")
            .ok_or("createBrowserContext tanpa id")?
            .to_string();
        self.app.lock().unwrap().private_context = Some(ctx.clone());
        Ok(ctx)
    }

    pub fn close_tab(&self, id: u64) -> Result<(), String> {
        let (target_id, was_active, remaining, private_left) = {
            let mut app = self.app.lock().unwrap();
            let pos = app
                .tabs
                .iter()
                .position(|t| t.id == id)
                .ok_or("tab tidak ditemukan")?;
            let tab = app.tabs.remove(pos);
            app.counters.reset_tab(id);
            let was_active = app.active == id;
            if was_active {
                app.active = app.tabs.last().map(|t| t.id).unwrap_or(0);
            }
            let private_left = app.tabs.iter().any(|t| t.private);
            (tab.target_id, was_active, app.tabs.len(), private_left)
        };
        self.cdp.notify(
            None,
            "Target.closeTarget",
            jsonx::obj(vec![("targetId", jsonx::s(&target_id))]),
        );
        if !private_left {
            let ctx = self.app.lock().unwrap().private_context.take();
            if let Some(ctx) = ctx {
                self.cdp.notify(
                    None,
                    "Target.disposeBrowserContext",
                    jsonx::obj(vec![("browserContextId", jsonx::s(&ctx))]),
                );
            }
        }
        if remaining == 0 {
            self.new_tab(None, false)?;
        } else {
            if was_active {
                self.refresh_screencast();
            }
            self.save_session();
            self.push_state();
        }
        Ok(())
    }

    pub fn activate_tab(&self, id: u64) -> Result<(), String> {
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!("[dbg] activate {id} mulai");
        }
        {
            let mut app = self.app.lock().unwrap();
            if !app.tabs.iter().any(|t| t.id == id) {
                return Err("tab tidak ditemukan".into());
            }
            app.active = id;
        }
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!("[dbg] activate refresh");
        }
        self.refresh_screencast();
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!("[dbg] activate push");
        }
        self.push_state();
        Ok(())
    }

    /// Screencast hanya tab aktif non-internal: hemat CPU/RAM.
    pub fn refresh_screencast(&self) {
        let (stop, start, viewport) = {
            let mut app = self.app.lock().unwrap();
            let viewport = app.viewport;
            let mut stop = Vec::new();
            let mut start = None;
            let active = app.active;
            for tab in app.tabs.iter_mut() {
                let should = tab.id == active && !tab.is_internal();
                if tab.screencasting && !should {
                    stop.push(tab.session.clone());
                    tab.screencasting = false;
                } else if should && !tab.screencasting {
                    start = Some(tab.session.clone());
                    tab.screencasting = true;
                }
            }
            (stop, start, viewport)
        };
        for session in stop {
            self.cdp
                .notify(Some(&session), "Page.stopScreencast", jsonx::obj(vec![]));
        }
        if let Some(session) = start {
            let _ = self.cdp.call(
                Some(&session),
                "Emulation.setDeviceMetricsOverride",
                metrics_params(viewport),
                CDP_TIMEOUT,
            );
            self.cdp.notify(
                Some(&session),
                "Page.startScreencast",
                jsonx::obj(vec![
                    ("format", jsonx::s("jpeg")),
                    ("quality", jsonx::u(72)),
                    ("maxWidth", jsonx::u(viewport.0 as u64)),
                    ("maxHeight", jsonx::u(viewport.1 as u64)),
                    ("everyNthFrame", jsonx::u(1)),
                ]),
            );
            // Paksa frame pertama agar UI tidak kosong.
            self.cdp.notify(
                Some(&session),
                "Runtime.evaluate",
                jsonx::obj(vec![(
                    "expression",
                    jsonx::s("void (document.body && document.body.getBoundingClientRect())"),
                )]),
            );
        }
    }

    pub fn set_viewport(&self, w: u32, h: u32) {
        let w = w.clamp(320, 3840);
        let h = h.clamp(240, 2160);
        let sessions: Vec<String> = {
            let mut app = self.app.lock().unwrap();
            if app.viewport == (w, h) {
                return;
            }
            app.viewport = (w, h);
            app.tabs.iter().map(|t| t.session.clone()).collect()
        };
        for session in sessions {
            self.cdp.notify(
                Some(&session),
                "Emulation.setDeviceMetricsOverride",
                metrics_params((w, h)),
            );
        }
        // Restart screencast agar ukuran frame mengikuti.
        {
            let mut app = self.app.lock().unwrap();
            for tab in app.tabs.iter_mut() {
                if tab.screencasting {
                    tab.screencasting = false;
                    self.cdp.notify(
                        Some(&tab.session.clone()),
                        "Page.stopScreencast",
                        jsonx::obj(vec![]),
                    );
                }
            }
        }
        self.refresh_screencast();
    }

    // ---------- navigasi ----------

    pub fn navigate(&self, id: u64, raw: &str) -> Result<String, String> {
        let (session, _, _) = self.tab_session(id).ok_or("tab tidak ditemukan")?;
        let (search_url, https_upgrade) = {
            let app = self.app.lock().unwrap();
            (
                app.store.settings.search_url.clone(),
                app.store.settings.https_upgrade,
            )
        };
        let url = normalize_url(raw, &search_url, https_upgrade);
        if url.starts_with("ompong://") {
            {
                let mut app = self.app.lock().unwrap();
                if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == id) {
                    tab.url = url.clone();
                    tab.title = internal_title(&url).to_string();
                    tab.loading = false;
                }
            }
            self.refresh_screencast();
            self.save_session();
            self.push_state();
            return Ok(url);
        }
        {
            let mut app = self.app.lock().unwrap();
            if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == id) {
                tab.url = url.clone();
                tab.loading = true;
                tab.blocked.clear();
            }
            app.counters.reset_tab(id);
        }
        self.refresh_screencast();
        // Fire-and-forget: situs lambat/tidak terjangkau tidak boleh menahan
        // API shell; URL/judul final datang lewat event frameNavigated/load.
        self.cdp.notify(
            Some(&session),
            "Page.navigate",
            jsonx::obj(vec![("url", jsonx::s(&url))]),
        );
        self.push_state();
        Ok(url)
    }

    pub fn reload(&self, id: u64) -> Result<(), String> {
        let (session, url, _) = self.tab_session(id).ok_or("tab tidak ditemukan")?;
        if url.starts_with("ompong://") {
            self.push_state();
            return Ok(());
        }
        self.cdp.call(
            Some(&session),
            "Page.reload",
            jsonx::obj(vec![("ignoreCache", jsonx::b(false))]),
            CDP_TIMEOUT,
        )?;
        Ok(())
    }

    pub fn stop(&self, id: u64) -> Result<(), String> {
        let (session, _, _) = self.tab_session(id).ok_or("tab tidak ditemukan")?;
        self.cdp
            .notify(Some(&session), "Page.stopLoading", jsonx::obj(vec![]));
        Ok(())
    }

    pub fn history_go(&self, id: u64, delta: i64) -> Result<(), String> {
        let (session, _, _) = self.tab_session(id).ok_or("tab tidak ditemukan")?;
        let hist = self.cdp.call(
            Some(&session),
            "Page.getNavigationHistory",
            jsonx::obj(vec![]),
            CDP_TIMEOUT,
        )?;
        let current = jsonx::get_f64(&hist, "currentIndex").unwrap_or(0.0) as i64;
        let entries = hist
            .get("entries")
            .and_then(Json::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        let target = current + delta;
        if target < 0 || target as usize >= entries.len() {
            return Err("tidak ada riwayat ke arah itu".into());
        }
        let entry_id = jsonx::get_f64(&entries[target as usize], "id").unwrap_or(0.0);
        self.cdp.call(
            Some(&session),
            "Page.navigateToHistoryEntry",
            jsonx::obj(vec![("entryId", jsonx::n(entry_id))]),
            CDP_TIMEOUT,
        )?;
        Ok(())
    }

    /// Evaluate di main world tab (API shell, judul, kosmetik Shield).
    pub fn evaluate(&self, id: u64, expression: &str) -> Result<Json, String> {
        let (session, _, _) = self.tab_session(id).ok_or("tab tidak ditemukan")?;
        self.evaluate_in(&session, None, expression)
    }

    /// Evaluate di sesi tab; `context_id` Some = isolated world ekstensi
    /// konteks itu, None = main world halaman.
    fn evaluate_in(
        &self,
        session: &str,
        context_id: Option<i64>,
        expression: &str,
    ) -> Result<Json, String> {
        let mut params = vec![
            ("expression", jsonx::s(expression)),
            ("returnByValue", jsonx::b(true)),
            ("awaitPromise", jsonx::b(true)),
        ];
        if let Some(context_id) = context_id {
            params.push(("contextId", jsonx::n(context_id as f64)));
        }
        let result = self.cdp.call(
            Some(session),
            "Runtime.evaluate",
            jsonx::obj(params),
            CDP_TIMEOUT,
        )?;
        if let Some(exc) = result.get("exceptionDetails") {
            let text = jsonx::get_str(exc, "text").unwrap_or("exception");
            return Err(format!("evaluate: {text}"));
        }
        Ok(result
            .get("result")
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(Json::Null))
    }

    pub fn input(&self, params: &Json) -> Result<(), String> {
        let id = self.active_id();
        let (session, url, _) = self.tab_session(id).ok_or("tidak ada tab aktif")?;
        if url.starts_with("ompong://") {
            return Ok(());
        }
        let kind = jsonx::get_str(params, "kind").unwrap_or("");
        let sid = Some(session.as_str());
        match kind {
            "mouse" => {
                let ty = jsonx::get_str(params, "type").unwrap_or("mouseMoved");
                let mut p = vec![
                    ("type", jsonx::s(ty)),
                    ("x", jsonx::n(jsonx::get_f64(params, "x").unwrap_or(0.0))),
                    ("y", jsonx::n(jsonx::get_f64(params, "y").unwrap_or(0.0))),
                    (
                        "button",
                        jsonx::s(jsonx::get_str(params, "button").unwrap_or("none")),
                    ),
                    (
                        "clickCount",
                        jsonx::u(jsonx::get_u64(params, "clickCount").unwrap_or(0)),
                    ),
                    (
                        "modifiers",
                        jsonx::u(jsonx::get_u64(params, "modifiers").unwrap_or(0)),
                    ),
                ];
                if ty == "mouseWheel" {
                    p.push((
                        "deltaX",
                        jsonx::n(jsonx::get_f64(params, "deltaX").unwrap_or(0.0)),
                    ));
                    p.push((
                        "deltaY",
                        jsonx::n(jsonx::get_f64(params, "deltaY").unwrap_or(0.0)),
                    ));
                }
                self.cdp
                    .notify(sid, "Input.dispatchMouseEvent", jsonx::obj(p));
            }
            "key" => {
                let ty = jsonx::get_str(params, "type").unwrap_or("keyDown");
                let mut p = vec![
                    ("type", jsonx::s(ty)),
                    ("key", jsonx::s(jsonx::get_str(params, "key").unwrap_or(""))),
                    (
                        "code",
                        jsonx::s(jsonx::get_str(params, "code").unwrap_or("")),
                    ),
                    (
                        "modifiers",
                        jsonx::u(jsonx::get_u64(params, "modifiers").unwrap_or(0)),
                    ),
                    (
                        "windowsVirtualKeyCode",
                        jsonx::u(jsonx::get_u64(params, "keyCode").unwrap_or(0)),
                    ),
                ];
                if let Some(text) = jsonx::get_str(params, "text") {
                    if !text.is_empty() {
                        p.push(("text", jsonx::s(text)));
                    }
                }
                self.cdp
                    .notify(sid, "Input.dispatchKeyEvent", jsonx::obj(p));
            }
            "text" => {
                let text = jsonx::get_str(params, "text").unwrap_or("");
                self.cdp.notify(
                    sid,
                    "Input.insertText",
                    jsonx::obj(vec![("text", jsonx::s(text))]),
                );
            }
            _ => return Err(format!("jenis input tidak dikenal: {kind}")),
        }
        Ok(())
    }

    // ---------- ekstensi ----------

    fn register_bootstraps(&self, session: &str) -> Vec<String> {
        let scripts: Vec<(String, String)> = {
            let app = self.app.lock().unwrap();
            app.store
                .extensions
                .iter()
                .filter(|e| e.enabled)
                .map(|e| {
                    (
                        ext::ext_world(&e.id),
                        ext::bootstrap_js(
                            &app.store.profile_dir,
                            e,
                            &app.api_base,
                            &app.ext_secret,
                        ),
                    )
                })
                .collect()
        };
        // worldName per-ekstensi: bootstrap+shim+content script tiap
        // ekstensi hidup di isolated world-nya sendiri. Token tidak
        // terlihat main world halaman maupun ekstensi lain (re-audit2
        // temuan 1: world bersama bocor lewat bungkus window.fetch).
        let mut ids = Vec::new();
        for (world, script) in scripts {
            if let Ok(result) = self.cdp.call(
                Some(session),
                "Page.addScriptToEvaluateOnNewDocument",
                jsonx::obj(vec![
                    ("source", jsonx::s(&script)),
                    ("worldName", jsonx::s(&world)),
                ]),
                CDP_TIMEOUT,
            ) {
                if let Some(id) = jsonx::get_str(&result, "identifier") {
                    ids.push(id.to_string());
                }
            }
        }
        ids
    }

    /// Pasang ulang bootstrap di semua tab setelah ekstensi berubah.
    pub fn refresh_bootstraps(&self) {
        let tabs: Vec<(u64, String, Vec<String>)> = {
            let app = self.app.lock().unwrap();
            app.tabs
                .iter()
                .map(|t| (t.id, t.session.clone(), t.bootstrap_ids.clone()))
                .collect()
        };
        for (id, session, olds) in tabs {
            for old_id in olds {
                self.cdp.notify(
                    Some(&session),
                    "Page.removeScriptToEvaluateOnNewDocument",
                    jsonx::obj(vec![("identifier", jsonx::s(&old_id))]),
                );
            }
            let new_ids = self.register_bootstraps(&session);
            let mut app = self.app.lock().unwrap();
            if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == id) {
                tab.bootstrap_ids = new_ids;
            }
        }
    }

    pub fn install_extension(&self, source_path: &str) -> Result<Json, String> {
        let profile = self.app.lock().unwrap().store.profile_dir.clone();
        let record = ext::install_unpacked(&profile, std::path::Path::new(source_path))?;
        let summary = crate::store::ext_json(&record);
        {
            let mut app = self.app.lock().unwrap();
            app.store.extensions.retain(|e| e.id != record.id);
            app.store.extensions.push(record);
            app.store.save();
        }
        self.refresh_bootstraps();
        self.push_state();
        Ok(summary)
    }

    pub fn remove_extension(&self, id: &str) -> Result<(), String> {
        let dir = {
            let mut app = self.app.lock().unwrap();
            let pos = app
                .store
                .extensions
                .iter()
                .position(|e| e.id == id)
                .ok_or("ekstensi tidak ditemukan")?;
            let record = app.store.extensions.remove(pos);
            app.store.save();
            app.store.profile_dir.join(&record.dir)
        };
        let _ = std::fs::remove_dir_all(dir);
        self.refresh_bootstraps();
        self.push_state();
        Ok(())
    }

    pub fn toggle_extension(&self, id: &str, enabled: bool) -> Result<(), String> {
        {
            let mut app = self.app.lock().unwrap();
            let record = app
                .store
                .extensions
                .iter_mut()
                .find(|e| e.id == id)
                .ok_or("ekstensi tidak ditemukan")?;
            record.enabled = enabled;
            app.store.save();
        }
        self.refresh_bootstraps();
        self.push_state();
        Ok(())
    }

    /// Panggilan shim chrome.* dari popup/content script.
    pub fn ext_api(&self, ext_id: &str, method: &str, args: &Json) -> Result<Json, String> {
        match method {
            "storage.get" => {
                let app = self.app.lock().unwrap();
                let record = app
                    .store
                    .extensions
                    .iter()
                    .find(|e| e.id == ext_id)
                    .ok_or("ekstensi tidak dikenal")?;
                let keys = args.get("keys").cloned().unwrap_or(Json::Null);
                Ok(storage_get(&record.storage, &keys))
            }
            "storage.set" => {
                let items = args.get("items").cloned().unwrap_or(Json::Null);
                let mut app = self.app.lock().unwrap();
                let record = app
                    .store
                    .extensions
                    .iter_mut()
                    .find(|e| e.id == ext_id)
                    .ok_or("ekstensi tidak dikenal")?;
                if let (Json::Obj(dst), Json::Obj(src)) = (&mut record.storage, &items) {
                    for (k, v) in src {
                        dst.insert(k.clone(), v.clone());
                    }
                }
                app.store.save();
                Ok(Json::Null)
            }
            "storage.remove" => {
                let keys = args.get("keys").cloned().unwrap_or(Json::Null);
                let mut app = self.app.lock().unwrap();
                let record = app
                    .store
                    .extensions
                    .iter_mut()
                    .find(|e| e.id == ext_id)
                    .ok_or("ekstensi tidak dikenal")?;
                if let Json::Obj(dst) = &mut record.storage {
                    for key in key_list(&keys) {
                        dst.remove(&key);
                    }
                }
                app.store.save();
                Ok(Json::Null)
            }
            "action.setBadgeText" => {
                let text = jsonx::get_str(args, "text").unwrap_or("").to_string();
                {
                    let mut app = self.app.lock().unwrap();
                    let record = app
                        .store
                        .extensions
                        .iter_mut()
                        .find(|e| e.id == ext_id)
                        .ok_or("ekstensi tidak dikenal")?;
                    record.badge = text.chars().take(4).collect();
                    app.store.save();
                }
                self.push_state();
                Ok(Json::Null)
            }
            "tabs.query" => {
                let app = self.app.lock().unwrap();
                let tab = app.tabs.iter().find(|t| t.id == app.active);
                Ok(jsonx::arr(vec![jsonx::obj(vec![
                    ("id", jsonx::u(tab.map(|t| t.id).unwrap_or(0))),
                    ("url", jsonx::s(tab.map(|t| t.url.as_str()).unwrap_or(""))),
                    (
                        "title",
                        jsonx::s(tab.map(|t| t.title.as_str()).unwrap_or("")),
                    ),
                    ("active", jsonx::b(true)),
                ])]))
            }
            "runtime.sendMessage" => {
                let message = args.get("message").cloned().unwrap_or(Json::Null);
                // Sampaikan ke content script tab aktif; juga broadcast ke UI
                // agar popup yang terbuka menerima pesan dari content script.
                self.broadcast(jsonx::obj(vec![
                    ("type", jsonx::s("ext-message")),
                    ("extId", jsonx::s(ext_id)),
                    ("message", message.clone()),
                ]));
                let expr = format!(
                    "window.__ompongDeliver ? window.__ompongDeliver({}, {}) : null",
                    jsonx::to_string(&jsonx::s(ext_id)),
                    jsonx::to_string(&message)
                );
                // Deliver HANYA ke isolated world tab sasaran (contextId
                // terlacak). Tanpa konteks terlacak tidak ada fallback
                // main world: halaman bisa memasang __ompongDeliver
                // palsu dan menerima pesan ekstensi.
                match self.deliver_target(ext_id) {
                    Some((session, context_id)) => {
                        match self.evaluate_in(&session, Some(context_id), &expr) {
                            Ok(v) => Ok(v),
                            Err(_) => Ok(Json::Null),
                        }
                    }
                    None => Ok(Json::Null),
                }
            }
            other => Err(format!("metode ekstensi tidak didukung subset: {other}")),
        }
    }

    /// Sasaran deliver runtime.sendMessage: (sesi, contextId isolated
    /// world frame utama) tab aktif. Bila tab aktif adalah halaman
    /// ekstensi sendiri (popup dibuka sebagai tab) atau halaman
    /// internal, sasaran adalah tab web terakhir yang bukan halaman
    /// ekstensi/internal — popup tidak boleh menerima pesannya sendiri;
    /// pada popup iframe UI tab aktif memang tetap tab konten.
    fn deliver_target(&self, ext_id: &str) -> Option<(String, i64)> {
        let app = self.app.lock().unwrap();
        let ext_prefix = format!("{}/ext/", app.api_base);
        let is_web = |t: &Tab| {
            (t.url.starts_with("http://") || t.url.starts_with("https://"))
                && !t.url.starts_with(&ext_prefix)
        };
        let tab = app
            .tabs
            .iter()
            .find(|t| t.id == app.active && is_web(t))
            .or_else(|| app.tabs.iter().rev().find(|t| is_web(t)))?;
        // Frame utama diutamakan; subframe hanya bila frame utama belum
        // diketahui dan hanya ada satu konteks, atau sebagai cadangan
        // terakhir konteks paling baru.
        let mine: Vec<&ExtContext> = tab
            .ext_contexts
            .iter()
            .filter(|c| c.ext_id == ext_id)
            .collect();
        let context = mine
            .iter()
            .find(|c| !tab.main_frame.is_empty() && c.frame_id == tab.main_frame)
            .copied()
            .or_else(|| {
                if mine.len() == 1 {
                    mine.first().copied()
                } else {
                    mine.last().copied()
                }
            })?;
        Some((tab.session.clone(), context.context_id))
    }

    // ---------- sesi & state ----------

    pub fn save_session(&self) {
        let mut app = self.app.lock().unwrap();
        app.store.session_tabs = app
            .tabs
            .iter()
            .filter(|t| !t.private)
            .map(|t| t.url.clone())
            .collect();
        app.store.save();
    }

    pub fn memory_kb(&self) -> (u64, u64) {
        let now = now_secs();
        {
            let app = self.app.lock().unwrap();
            if now.saturating_sub(app.mem_cache.0) < 2 && app.mem_cache.0 > 0 {
                return (app.mem_cache.1, app.mem_cache.2);
            }
        }
        let engine = self.cdp.engine_pid().map(tree_rss_kb).unwrap_or(0);
        let shell = own_rss_kb(std::process::id());
        let mut app = self.app.lock().unwrap();
        app.mem_cache = (now, engine, shell);
        (engine, shell)
    }

    pub fn state_json(&self) -> Json {
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!("[dbg] state_json mulai");
        }
        let (engine_kb, shell_kb) = self.memory_kb();
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!("[dbg] memori {engine_kb} {shell_kb}");
        }
        let app = self.app.lock().unwrap();
        let active_tab = app.tabs.iter().find(|t| t.id == app.active);
        let active_host = active_tab.map(|t| host_of(&t.url)).unwrap_or_default();
        let site_enabled = app
            .store
            .site_shield_enabled(&active_host)
            .unwrap_or(app.store.settings.shield_enabled);
        let stats = app.counters.stats(app.active);
        jsonx::obj(vec![
            (
                "tabs",
                jsonx::arr(
                    app.tabs
                        .iter()
                        .map(|t| {
                            jsonx::obj(vec![
                                ("id", jsonx::u(t.id)),
                                ("url", jsonx::s(&t.url)),
                                ("title", jsonx::s(&t.title)),
                                ("private", jsonx::b(t.private)),
                                ("loading", jsonx::b(t.loading)),
                                ("active", jsonx::b(t.id == app.active)),
                                ("canBack", jsonx::b(t.can_back)),
                                ("canForward", jsonx::b(t.can_forward)),
                                ("blockedCount", jsonx::u(app.counters.stats(t.id).total())),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("activeId", jsonx::u(app.active)),
            (
                "bookmarks",
                jsonx::arr(
                    app.store
                        .bookmarks
                        .iter()
                        .map(|b| {
                            jsonx::obj(vec![
                                ("url", jsonx::s(&b.url)),
                                ("title", jsonx::s(&b.title)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "history",
                jsonx::arr(
                    app.store
                        .history
                        .iter()
                        .take(200)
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
                    app.store
                        .downloads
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
            ("settings", app.store.settings_json()),
            (
                "extensions",
                jsonx::arr(
                    app.store
                        .extensions
                        .iter()
                        .map(|e| {
                            jsonx::obj(vec![
                                ("id", jsonx::s(&e.id)),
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
                                    "hostPermissions",
                                    jsonx::arr(
                                        e.host_permissions.iter().map(|p| jsonx::s(p)).collect(),
                                    ),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "shield",
                jsonx::obj(vec![
                    ("enabled", jsonx::b(app.store.settings.shield_enabled)),
                    ("siteEnabled", jsonx::b(site_enabled)),
                    ("host", jsonx::s(&active_host)),
                    (
                        "stats",
                        jsonx::obj(vec![
                            ("ads", jsonx::u(stats.ads)),
                            ("trackers", jsonx::u(stats.trackers)),
                            ("social", jsonx::u(stats.social)),
                            ("fingerprinting", jsonx::u(stats.fingerprinting)),
                            ("other", jsonx::u(stats.other)),
                            ("total", jsonx::u(stats.total())),
                        ]),
                    ),
                    (
                        "blocked",
                        jsonx::arr(
                            active_tab
                                .map(|t| {
                                    t.blocked
                                        .iter()
                                        .rev()
                                        .take(100)
                                        .map(|b| {
                                            jsonx::obj(vec![
                                                ("url", jsonx::s(&b.url)),
                                                ("rule", jsonx::s(&b.rule)),
                                                ("category", jsonx::s(&b.category)),
                                                ("at", jsonx::u(b.at)),
                                            ])
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "ruleCounts",
                        jsonx::obj(vec![
                            ("network", jsonx::u(app.rule_counts.0 as u64)),
                            ("cosmetic", jsonx::u(app.rule_counts.1 as u64)),
                            ("scriptlet", jsonx::u(app.rule_counts.2 as u64)),
                        ]),
                    ),
                ]),
            ),
            (
                "memory",
                jsonx::obj(vec![
                    ("engineKb", jsonx::u(engine_kb)),
                    ("shellKb", jsonx::u(shell_kb)),
                    ("totalKb", jsonx::u(engine_kb + shell_kb)),
                ]),
            ),
            (
                "engine",
                jsonx::obj(vec![
                    ("path", jsonx::s(&self.cdp.engine_path)),
                    ("product", jsonx::s(&app.engine_product)),
                ]),
            ),
            (
                "viewport",
                jsonx::obj(vec![
                    ("w", jsonx::u(app.viewport.0 as u64)),
                    ("h", jsonx::u(app.viewport.1 as u64)),
                ]),
            ),
            (
                "profileDir",
                jsonx::s(&app.store.profile_dir.to_string_lossy()),
            ),
        ])
    }

    // ---------- event CDP ----------

    pub fn handle_event(&self, msg: &Json) {
        if std::env::var("OMPONG_DEBUG").is_ok() {
            eprintln!(
                "[dbg] event {}",
                jsonx::get_str(msg, "method").unwrap_or("-")
            );
        }
        let method = jsonx::get_str(msg, "method").unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Json::Null);
        let session = jsonx::get_str(msg, "sessionId").unwrap_or("").to_string();
        match method {
            "Runtime.executionContextCreated" => {
                // Hanya isolated world ekstensi kita: nama world cocok
                // dan auxData.isDefault=false (main world isDefault=true).
                if let Some(context) = params.get("context") {
                    let aux = context.get("auxData");
                    let is_default = aux
                        .and_then(|a| jsonx::get_bool(a, "isDefault"))
                        .unwrap_or(true);
                    let world = jsonx::get_str(context, "name").unwrap_or("");
                    if let Some(ext_id) = world
                        .strip_prefix(ext::EXT_WORLD_PREFIX)
                        .filter(|_| !is_default)
                    {
                        if let Some(context_id) = jsonx::get_f64(context, "id") {
                            let frame_id = aux
                                .and_then(|a| jsonx::get_str(a, "frameId"))
                                .unwrap_or("")
                                .to_string();
                            let mut app = self.app.lock().unwrap();
                            if let Some(tab) = app.tabs.iter_mut().find(|t| t.session == session) {
                                // Satu konteks per ekstensi per frame.
                                tab.ext_contexts.retain(|c| {
                                    !(c.ext_id == ext_id && c.frame_id == frame_id)
                                        && c.context_id != context_id as i64
                                });
                                tab.ext_contexts.push(ExtContext {
                                    ext_id: ext_id.to_string(),
                                    frame_id,
                                    context_id: context_id as i64,
                                });
                            }
                        }
                    }
                }
            }
            "Runtime.executionContextDestroyed" => {
                if let Some(context_id) = jsonx::get_f64(&params, "executionContextId") {
                    let mut app = self.app.lock().unwrap();
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.session == session) {
                        tab.ext_contexts
                            .retain(|c| c.context_id != context_id as i64);
                    }
                }
            }
            "Runtime.executionContextsCleared" => {
                // Navigasi dokumen baru: semua konteks lama sesi ini mati.
                let mut app = self.app.lock().unwrap();
                if let Some(tab) = app.tabs.iter_mut().find(|t| t.session == session) {
                    tab.ext_contexts.clear();
                }
            }
            "Fetch.requestPaused" => self.on_fetch_paused(&session, &params),
            "Page.frameNavigated" => {
                if let Some(frame) = params.get("frame") {
                    if frame.get("parentId").is_none() {
                        let url = jsonx::get_str(frame, "url").unwrap_or("").to_string();
                        let frame_id = jsonx::get_str(frame, "id").unwrap_or("").to_string();
                        let mut changed = false;
                        {
                            let mut app = self.app.lock().unwrap();
                            if let Some(tab) = app.tabs.iter_mut().find(|t| t.session == session) {
                                tab.main_frame = frame_id;
                                if !url.is_empty() && url != "about:blank" {
                                    tab.url = url;
                                    tab.loading = true;
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            self.push_state();
                        }
                    }
                }
            }
            "Page.loadEventFired" => self.on_load(&session),
            "Page.screencastFrame" => {
                let data = jsonx::get_str(&params, "data").unwrap_or("");
                let frame_session = jsonx::get_f64(&params, "sessionId").unwrap_or(0.0);
                self.cdp.notify(
                    Some(&session),
                    "Page.screencastFrameAck",
                    jsonx::obj(vec![("sessionId", jsonx::n(frame_session))]),
                );
                let tab_id = {
                    let app = self.app.lock().unwrap();
                    app.tabs
                        .iter()
                        .find(|t| t.session == session && t.id == app.active)
                        .map(|t| t.id)
                };
                if let Some(tab_id) = tab_id {
                    self.broadcast(jsonx::obj(vec![
                        ("type", jsonx::s("frame")),
                        ("tabId", jsonx::u(tab_id)),
                        ("data", jsonx::s(data)),
                    ]));
                }
            }
            "Browser.downloadWillBegin" => {
                let guid = jsonx::get_str(&params, "guid").unwrap_or("").to_string();
                let url = jsonx::get_str(&params, "url").unwrap_or("").to_string();
                let filename = jsonx::get_str(&params, "suggestedFilename")
                    .unwrap_or("unduhan")
                    .to_string();
                {
                    let mut app = self.app.lock().unwrap();
                    let dir = app.store.settings.download_dir.clone();
                    app.store.downloads.retain(|d| d.guid != guid);
                    app.store.downloads.insert(
                        0,
                        Download {
                            guid,
                            url,
                            path: format!("{dir}/{filename}"),
                            filename,
                            state: "inProgress".into(),
                            received: 0,
                            total: 0,
                            started: now_secs(),
                        },
                    );
                    app.store.save();
                }
                self.push_state();
            }
            "Browser.downloadProgress" => {
                let guid = jsonx::get_str(&params, "guid").unwrap_or("").to_string();
                let state = jsonx::get_str(&params, "state").unwrap_or("").to_string();
                let received = jsonx::get_f64(&params, "receivedBytes").unwrap_or(0.0) as u64;
                let total = jsonx::get_f64(&params, "totalBytes").unwrap_or(0.0) as u64;
                {
                    let mut app = self.app.lock().unwrap();
                    let dir = app.store.settings.download_dir.clone();
                    if let Some(d) = app.store.downloads.iter_mut().find(|d| d.guid == guid) {
                        d.received = received;
                        d.total = total;
                        if state == "completed" {
                            // allowAndName menyimpan berkas bernama guid; ganti
                            // ke nama yang disarankan server.
                            let from = format!("{dir}/{guid}");
                            let mut to = format!("{dir}/{}", d.filename);
                            if std::path::Path::new(&to).exists() && from != to {
                                to = format!("{dir}/{}-{}", now_secs(), d.filename);
                            }
                            if std::fs::rename(&from, &to).is_ok() {
                                d.path = to;
                            } else {
                                d.path = from;
                            }
                            d.state = "completed".into();
                        } else if state == "canceled" {
                            d.state = "canceled".into();
                        }
                    }
                    app.store.save();
                }
                self.push_state();
            }
            "Page.javascriptDialogOpening" => {
                self.cdp.notify(
                    Some(&session),
                    "Page.handleJavaScriptDialog",
                    jsonx::obj(vec![("accept", jsonx::b(true))]),
                );
            }
            "Target.targetDestroyed" => {
                let target_id = jsonx::get_str(&params, "targetId").unwrap_or("");
                let tab_id = {
                    let app = self.app.lock().unwrap();
                    app.tabs
                        .iter()
                        .find(|t| t.target_id == target_id)
                        .map(|t| t.id)
                };
                if let Some(tab_id) = tab_id {
                    let _ = self.close_tab(tab_id);
                }
            }
            _ => {}
        }
    }

    fn on_fetch_paused(&self, session: &str, params: &Json) {
        let request_id = jsonx::get_str(params, "requestId")
            .unwrap_or("")
            .to_string();
        let url = params
            .get("request")
            .and_then(|r| jsonx::get_str(r, "url"))
            .unwrap_or("")
            .to_string();
        let resource = jsonx::get_str(params, "resourceType").unwrap_or("Other");
        let frame_id = jsonx::get_str(params, "frameId").unwrap_or("").to_string();
        let decision = {
            let app = self.app.lock().unwrap();
            let tab = app.tabs.iter().find(|t| t.session == session);
            let page_host = tab.map(|t| host_of(&t.url)).unwrap_or_default();
            let settings = site_settings(&app, &page_host);
            let is_main_document = resource == "Document"
                && tab
                    .map(|t| !t.main_frame.is_empty() && t.main_frame == frame_id)
                    .unwrap_or(false);
            if is_main_document || url.starts_with("data:") || url.starts_with("blob:") {
                None
            } else {
                Some(app.shield.check(
                    &Request {
                        url: url.clone(),
                        page_host,
                        resource_type: resource_type(resource),
                    },
                    &settings,
                ))
            }
        };
        match decision {
            Some(d) if d.action == Action::Block => {
                self.cdp.notify(
                    Some(session),
                    "Fetch.failRequest",
                    jsonx::obj(vec![
                        ("requestId", jsonx::s(&request_id)),
                        ("errorReason", jsonx::s("BlockedByClient")),
                    ]),
                );
                {
                    let mut app = self.app.lock().unwrap();
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.session == session) {
                        let tab_id = tab.id;
                        tab.blocked.push(BlockedReq {
                            url: url.clone(),
                            rule: d.rule.clone().unwrap_or_default(),
                            category: category_name(d.category).to_string(),
                            at: now_secs(),
                        });
                        if tab.blocked.len() > 300 {
                            tab.blocked.remove(0);
                        }
                        app.counters.record(tab_id, &d);
                    }
                }
                self.push_state();
            }
            _ => {
                self.cdp.notify(
                    Some(session),
                    "Fetch.continueRequest",
                    jsonx::obj(vec![("requestId", jsonx::s(&request_id))]),
                );
            }
        }
    }

    fn on_load(&self, session: &str) {
        let tab_id = {
            let app = self.app.lock().unwrap();
            app.tabs.iter().find(|t| t.session == session).map(|t| t.id)
        };
        let Some(tab_id) = tab_id else { return };
        // Judul + URL final, riwayat navigasi, kosmetik + scriptlet Shield.
        if let Ok(info) = self.evaluate(
            tab_id,
            "JSON.stringify({title:document.title,url:location.href})",
        ) {
            if let Some(text) = info.as_str() {
                if let Ok(v) = ompong_core::json::parse(text) {
                    let title = jsonx::get_str(&v, "title").unwrap_or("").to_string();
                    let url = jsonx::get_str(&v, "url").unwrap_or("").to_string();
                    let mut app = self.app.lock().unwrap();
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.loading = false;
                        if !title.is_empty() {
                            tab.title = title.clone();
                        }
                        if !url.is_empty() && url != "about:blank" {
                            tab.url = url.clone();
                        }
                        let private = tab.private;
                        if !private && !url.is_empty() {
                            app.store.record_history(&url, &title);
                            app.store.save();
                        }
                    }
                }
            }
        }
        if let Ok(hist) = self.cdp.call(
            Some(session),
            "Page.getNavigationHistory",
            jsonx::obj(vec![]),
            CDP_TIMEOUT,
        ) {
            let current = jsonx::get_f64(&hist, "currentIndex").unwrap_or(0.0) as i64;
            let len = hist
                .get("entries")
                .and_then(Json::as_arr)
                .map(|a| a.len() as i64)
                .unwrap_or(0);
            let mut app = self.app.lock().unwrap();
            if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.can_back = current > 0;
                tab.can_forward = current + 1 < len;
            }
        }
        self.inject_shield_cosmetics(tab_id, session);
        self.save_session();
        self.push_state();
    }

    fn inject_shield_cosmetics(&self, tab_id: u64, session: &str) {
        let script = {
            let app = self.app.lock().unwrap();
            let Some(tab) = app.tabs.iter().find(|t| t.id == tab_id) else {
                return;
            };
            if tab.is_internal() {
                return;
            }
            let host = host_of(&tab.url);
            let settings = site_settings(&app, &host);
            let selectors = app.shield.selectors_for(&host, &settings);
            let scriptlets = app.shield.scriptlets_for(&host, &settings);
            let mut js = String::new();
            if !selectors.is_empty() {
                let css = format!("{}{{display:none!important}}", selectors.join(","));
                js.push_str(&format!(
                    "(function(){{var s=document.createElement('style');s.id='ompong-shield-cosmetic';s.textContent={};(document.head||document.documentElement).appendChild(s);}})();",
                    jsonx::to_string(&jsonx::s(&css))
                ));
            }
            for scriptlet in scriptlets {
                js.push_str(scriptlet_js(&scriptlet.name));
            }
            js
        };
        if !script.is_empty() {
            self.cdp.notify(
                Some(session),
                "Runtime.evaluate",
                jsonx::obj(vec![("expression", jsonx::s(&script))]),
            );
        }
    }
}

fn metrics_params(viewport: (u32, u32)) -> Json {
    jsonx::obj(vec![
        ("width", jsonx::u(viewport.0 as u64)),
        ("height", jsonx::u(viewport.1 as u64)),
        ("deviceScaleFactor", jsonx::n(1.0)),
        ("mobile", jsonx::b(false)),
    ])
}

fn site_settings(app: &App, page_host: &str) -> SiteSettings {
    let s = &app.store.settings;
    let enabled = app
        .store
        .site_shield_enabled(page_host)
        .unwrap_or(s.shield_enabled);
    SiteSettings {
        enabled,
        mode: if s.shield_aggressive {
            AdsMode::Aggressive
        } else {
            AdsMode::Standard
        },
        cookies: if s.block_third_party_cookies {
            CookieMode::BlockThirdParty
        } else {
            CookieMode::AllowAll
        },
        fingerprint: FingerprintMode::Standard,
        https_upgrade: s.https_upgrade,
        block_scripts: false,
        block_social_embeds: true,
    }
}

fn resource_type(name: &str) -> ResourceType {
    match name {
        "Script" => ResourceType::Script,
        "Image" => ResourceType::Image,
        "Stylesheet" => ResourceType::Stylesheet,
        "XHR" | "Fetch" => ResourceType::Xhr,
        "Media" => ResourceType::Media,
        "Document" => ResourceType::Document,
        "Font" => ResourceType::Font,
        "Subframe" => ResourceType::Subframe,
        _ => ResourceType::Other,
    }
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

pub fn internal_title(url: &str) -> &'static str {
    match url {
        "ompong://settings" => "Pengaturan",
        "ompong://bookmarks" => "Bookmark",
        "ompong://history" => "Riwayat",
        "ompong://downloads" => "Unduhan",
        "ompong://extensions" => "Ekstensi",
        "ompong://home" => "Tab baru",
        _ => "Beranda",
    }
}

/// Normalisasi masukan address bar: URL, domain, localhost, atau pencarian.
pub fn normalize_url(raw: &str, search_url: &str, https_upgrade: bool) -> String {
    let text = raw.trim();
    if text.is_empty() {
        return "ompong://home".into();
    }
    if text.starts_with("ompong://") || text == "about:blank" {
        return text.to_string();
    }
    if let Some(rest) = text.strip_prefix("http://") {
        let host = host_of(text);
        if https_upgrade && !is_local_host(&host) {
            return format!("https://{rest}");
        }
        return text.to_string();
    }
    if text.starts_with("https://") || text.starts_with("file://") || text.starts_with("data:") {
        return text.to_string();
    }
    let looks_like_host = !text.contains(char::is_whitespace)
        && (text.contains('.') || text.starts_with("localhost") || text.contains(':'));
    if looks_like_host {
        let host = text.split('/').next().unwrap_or(text);
        let hostname = host.split(':').next().unwrap_or(host);
        if is_local_host(hostname) {
            return format!("http://{text}");
        }
        return format!("https://{text}");
    }
    search_url.replace("%s", &url_encode(text))
}

fn is_local_host(host: &str) -> bool {
    host == "localhost"
        || host.starts_with("127.")
        || host.starts_with("192.168.")
        || host.starts_with("10.")
        || host == "::1"
}

pub fn url_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn key_list(keys: &Json) -> Vec<String> {
    match keys {
        Json::Str(s) => vec![s.clone()],
        Json::Arr(_) => keys.string_list(),
        Json::Obj(map) => map.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

fn storage_get(storage: &Json, keys: &Json) -> Json {
    let Json::Obj(map) = storage else {
        return jsonx::obj(vec![]);
    };
    match keys {
        Json::Null => storage.clone(),
        Json::Obj(defaults) => jsonx::obj(
            defaults
                .iter()
                .map(|(k, d)| (k.as_str(), map.get(k).cloned().unwrap_or_else(|| d.clone())))
                .collect(),
        ),
        _ => jsonx::obj(
            key_list(keys)
                .iter()
                .filter_map(|k| map.get(k).map(|v| (k.as_str(), v.clone())))
                .collect(),
        ),
    }
}

/// Implementasi scriptlet registry (kode Ompong sendiri, subset jujur).
fn scriptlet_js(name: &str) -> &'static str {
    match name {
        "yt-ad-skip-guard" => {
            "(function(){if(window.__ompongYtGuard)return;window.__ompongYtGuard=true;\
             setInterval(function(){var b=document.querySelector('.ytp-skip-ad-button,.ytp-ad-skip-button');\
             if(b){b.click();}var ad=document.querySelector('.ad-showing video');\
             if(ad){ad.muted=true;if(isFinite(ad.duration)&&ad.duration>0)ad.currentTime=ad.duration;}},700);})();"
        }
        "spotify-upsell-hide" => {
            "(function(){var css='[data-testid=\"upgrade-button\"],[aria-label=\"Advertisement\"]{display:none!important}';\
             var s=document.createElement('style');s.textContent=css;(document.head||document.documentElement).appendChild(s);})();"
        }
        "fingerprint-noise" => {
            "(function(){try{Object.defineProperty(navigator,'hardwareConcurrency',{get:function(){return 4;}});}catch(e){}})();"
        }
        "social-embed-placeholder" => {
            "(function(){document.querySelectorAll('iframe[src*=\"facebook.com/plugins\"],iframe[src*=\"platform.twitter.com\"],iframe[src*=\"instagram.com/embed\"]').forEach(function(f){f.style.display='none';});})();"
        }
        _ => "",
    }
}
