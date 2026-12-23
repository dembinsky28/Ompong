//! Lapisan WebView2: environment lazy, satu controller per tab hidup,
//! event navigasi/unduhan/Shield, suspend/discard dari governor.
//!
//! Callback WebView2 berjalan di thread UI; semuanya diteruskan ke jendela
//! utama sebagai `Box<EngineEvent>` lewat WM_ENGINE agar tidak ada pinjaman
//! `App` bersarang. `unsafe` hanya di sini + `mod`/`paint`, tiap blok
//! didahului komentar SAFETY.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ompong_core::shield::{Request, ResourceType, Shield, SiteSettings};
use ompong_core::tabs::TabState;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::{handle_shortcut, wide, App, Engine, Shared, WM_ENGINE};
use crate::extensions::{self, InstalledExtension};
use crate::model::{self, Download, DownloadState, PageNavigation, View};

pub(crate) enum EngineEvent {
    EnvReady(std::result::Result<ICoreWebView2Environment, String>),
    ControllerReady(u64, std::result::Result<ICoreWebView2Controller, String>),
    Title(u64, String),
    Source(u64, String, bool, bool),
    NavCompleted(u64, bool),
    /// Navigasi http publik/downgrade dibatalkan handler; navigasikan versi
    /// https ini sebagai gantinya.
    NavUpgrade(u64, String),
    /// Navigasi/skema eksternal diblokir kebijakan; tampilkan sebagai status.
    NavNotice(String),
    NewWindow(String, bool),
    Audio(u64, bool),
    ShieldBlocked,
    DownloadStarted {
        tab: u64,
        op: ICoreWebView2DownloadOperation,
        id_cell: Rc<Cell<u64>>,
        file_name: String,
        path: String,
        url: String,
    },
    DownloadProgress(u64, i64, i64, DownloadState),
    SuspendResult(u64, bool),
    Accelerator(u32, bool, bool, bool),
    /// Controller tersembunyi pemilik profil default untuk host ekstensi.
    ExtHostReady(std::result::Result<ICoreWebView2Controller, String>),
    /// Daftar ekstensi profil + handle COM-nya (untuk Enable/Remove).
    ExtensionsListed(
        std::result::Result<Vec<(InstalledExtension, ICoreWebView2BrowserExtension)>, String>,
    ),
    ExtensionAdded(
        std::result::Result<(InstalledExtension, ICoreWebView2BrowserExtension), String>,
    ),
    ExtensionRemoved(String, std::result::Result<(), String>),
    ExtensionToggled(String, bool, std::result::Result<(), String>),
}

fn post(hwnd: HWND, event: EngineEvent) {
    let boxed = Box::into_raw(Box::new(event));
    // SAFETY: boxed kepemilikannya berpindah ke wndproc (WM_ENGINE) yang
    // merekonstruksi Box tepat sekali. Bila PostMessage gagal, bebaskan di
    // sini agar tidak bocor.
    unsafe {
        if PostMessageW(Some(hwnd), WM_ENGINE, WPARAM(0), LPARAM(boxed as isize)).is_err() {
            drop(Box::from_raw(boxed));
        }
    }
}

/// Buat environment WebView2 (dipanggil hanya saat navigasi web pertama).
pub(crate) fn create_environment(hwnd: HWND, data_dir: &Path) {
    let user_data = data_dir.join("WebView2");
    let _ = std::fs::create_dir_all(&user_data);
    let user_data_w = wide(&user_data.to_string_lossy());
    let options = CoreWebView2EnvironmentOptions::default();
    // Batas cache disk dari kebijakan core (256 MB); tanpa flag lain yang
    // mengorbankan kompatibilitas.
    // SAFETY: options baru dibuat, belum dibagikan ke thread lain.
    unsafe {
        options.set_additional_browser_arguments("--disk-cache-size=268435456".into());
        // Syarat host ekstensi WebView2 (ICoreWebView2EnvironmentOptions6):
        // harus true sebelum environment dibuat. Hanya ekstensi yang
        // dipasang pengguna lewat dialog izin yang berjalan.
        options.set_are_browser_extensions_enabled(true);
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let handler =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error, env| {
            let result = match (error, env) {
                (Ok(()), Some(env)) => Ok(env),
                (Err(e), _) => Err(format!(
                    "WebView2 Runtime tidak tersedia/gagal dimulai: {e}. \
                     Pasang Microsoft Edge WebView2 Evergreen Runtime."
                )),
                _ => Err("WebView2 environment kosong".into()),
            };
            post(hwnd, EngineEvent::EnvReady(result));
            Ok(())
        }));
    // SAFETY: string user-data UTF-16 NUL-terminated hidup selama panggilan;
    // options/handler COM dirujuk (AddRef) oleh loader. browserExecutableFolder
    // null = Evergreen Runtime terpasang.
    let result = unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR(user_data_w.as_ptr()),
            &options,
            &handler,
        )
    };
    if let Err(e) = result {
        post(
            hwnd,
            EngineEvent::EnvReady(Err(format!("CreateCoreWebView2Environment gagal: {e}"))),
        );
    }
}

/// Buat controller untuk satu tab. Tab privat memakai InPrivate sungguhan;
/// bila runtime terlalu tua untuk controller options, error jujur (tidak
/// diam-diam jadi tab biasa).
pub(crate) fn create_controller(
    hwnd: HWND,
    env: &ICoreWebView2Environment,
    tab_id: u64,
    private: bool,
) -> std::result::Result<(), String> {
    let handler =
        CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |error, controller| {
            let result = match (error, controller) {
                (Ok(()), Some(c)) => Ok(c),
                (Err(e), _) => Err(format!("Controller WebView2 gagal: {e}")),
                _ => Err("Controller WebView2 kosong".into()),
            };
            post(hwnd, EngineEvent::ControllerReady(tab_id, result));
            Ok(())
        }));
    if private {
        let env10: ICoreWebView2Environment10 = env.cast().map_err(|_| {
            "Runtime WebView2 terlalu tua untuk mode privat (InPrivate)".to_string()
        })?;
        // SAFETY: env10 hasil cast valid; options baru dari environment.
        unsafe {
            let options = env10
                .CreateCoreWebView2ControllerOptions()
                .map_err(|e| format!("Controller options gagal: {e}"))?;
            options
                .SetIsInPrivateModeEnabled(true)
                .map_err(|e| format!("InPrivate gagal diaktifkan: {e}"))?;
            env10
                .CreateCoreWebView2ControllerWithOptions(hwnd, &options, &handler)
                .map_err(|e| format!("Controller privat gagal: {e}"))?;
        }
    } else {
        // SAFETY: env valid, hwnd jendela utama hidup, handler dirujuk COM.
        unsafe {
            env.CreateCoreWebView2Controller(hwnd, &handler)
                .map_err(|e| format!("Controller gagal: {e}"))?;
        }
    }
    Ok(())
}

/// Profil default sebagai Profile7 (API ekstensi), bila runtime mendukung.
/// `None` berarti runtime terlalu tua — pemanggil melaporkan apa adanya.
pub(crate) fn profile7(webview: &ICoreWebView2) -> Option<ICoreWebView2Profile7> {
    let w13 = webview.cast::<ICoreWebView2_13>().ok()?;
    // SAFETY: cast valid; Profile mengembalikan antarmuka COM baru.
    let profile = unsafe { w13.Profile().ok()? };
    profile.cast::<ICoreWebView2Profile7>().ok()
}

fn read_extension(
    ext: &ICoreWebView2BrowserExtension,
) -> (InstalledExtension, ICoreWebView2BrowserExtension) {
    let mut id = PWSTR::null();
    let mut name = PWSTR::null();
    let mut enabled = windows::core::BOOL(0);
    // SAFETY: pointer out valid; string CoTaskMem diambil alih take_pwstr.
    unsafe {
        let _ = ext.Id(&mut id);
        let _ = ext.Name(&mut name);
        let _ = ext.IsEnabled(&mut enabled);
    }
    (
        InstalledExtension {
            id: pwstr_string(id),
            name: pwstr_string(name),
            enabled: enabled.as_bool(),
        },
        ext.clone(),
    )
}

/// Buat controller tersembunyi pemilik profil default. Hanya dipanggil atas
/// permintaan UI ekstensi bila belum ada tab web biasa; tidak menavigasi ke
/// mana pun dan tidak pernah ditampilkan.
pub(crate) fn create_ext_host(
    hwnd: HWND,
    env: &ICoreWebView2Environment,
) -> std::result::Result<(), String> {
    let handler =
        CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |error, controller| {
            let result = match (error, controller) {
                (Ok(()), Some(c)) => Ok(c),
                (Err(e), _) => Err(format!("Host ekstensi WebView2 gagal: {e}")),
                _ => Err("Host ekstensi WebView2 kosong".into()),
            };
            post(hwnd, EngineEvent::ExtHostReady(result));
            Ok(())
        }));
    // SAFETY: env valid, hwnd jendela utama hidup, handler dirujuk COM.
    unsafe {
        env.CreateCoreWebView2Controller(hwnd, &handler)
            .map_err(|e| format!("Host ekstensi gagal dibuat: {e}"))?;
    }
    Ok(())
}

/// Muat daftar ekstensi profil (`GetBrowserExtensions`).
pub(crate) fn list_extensions(hwnd: HWND, profile: &ICoreWebView2Profile7) {
    let handler =
        ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |error, list| {
            let result = match (error, list) {
                (Ok(()), Some(list)) => {
                    let mut count: u32 = 0;
                    let mut out = Vec::new();
                    // SAFETY: list valid selama callback; Count/GetValueAtIndex
                    // mengembalikan handle COM baru per ekstensi.
                    unsafe {
                        let _ = list.Count(&mut count);
                        for i in 0..count {
                            if let Ok(ext) = list.GetValueAtIndex(i) {
                                out.push(read_extension(&ext));
                            }
                        }
                    }
                    Ok(out)
                }
                (Err(e), _) => Err(format!(
                    "Daftar ekstensi gagal dimuat (runtime mungkin terlalu tua): {e}"
                )),
                _ => Err("Daftar ekstensi kosong dari WebView2".into()),
            };
            post(hwnd, EngineEvent::ExtensionsListed(result));
            Ok(())
        }));
    // SAFETY: profile valid; handler dirujuk COM sampai callback.
    unsafe {
        if let Err(e) = profile.GetBrowserExtensions(&handler) {
            post(
                hwnd,
                EngineEvent::ExtensionsListed(Err(format!("GetBrowserExtensions gagal: {e}"))),
            );
        }
    }
}

/// Pasang ekstensi dari folder unpacked (`AddBrowserExtension`). Folder
/// sudah lolos validator core + dialog izin sebelum sampai sini.
pub(crate) fn add_extension(hwnd: HWND, profile: &ICoreWebView2Profile7, folder: &Path) {
    let folder_w = wide(&folder.to_string_lossy());
    let handler =
        ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |error, ext| {
            let result = match (error, ext) {
                (Ok(()), Some(ext)) => Ok(read_extension(&ext)),
                (Err(e), _) => Err(format!("WebView2 menolak ekstensi: {e}")),
                _ => Err("WebView2 tidak mengembalikan ekstensi terpasang".into()),
            };
            post(hwnd, EngineEvent::ExtensionAdded(result));
            Ok(())
        }));
    // SAFETY: string path UTF-16 NUL-terminated hidup selama panggilan;
    // handler dirujuk COM sampai callback.
    unsafe {
        if let Err(e) =
            profile.AddBrowserExtension(windows::core::PCWSTR(folder_w.as_ptr()), &handler)
        {
            post(
                hwnd,
                EngineEvent::ExtensionAdded(Err(format!("AddBrowserExtension gagal: {e}"))),
            );
        }
    }
}

pub(crate) fn remove_extension(hwnd: HWND, ext: &ICoreWebView2BrowserExtension, id: &str) {
    let id = id.to_string();
    let handler_id = id.clone();
    let handler = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |error| {
        post(
            hwnd,
            EngineEvent::ExtensionRemoved(
                handler_id.clone(),
                error.map_err(|e| format!("Hapus ekstensi gagal: {e}")),
            ),
        );
        Ok(())
    }));
    // SAFETY: handle ekstensi hidup di map App; handler dirujuk COM.
    unsafe {
        if let Err(e) = ext.Remove(&handler) {
            post(
                hwnd,
                EngineEvent::ExtensionRemoved(id, Err(format!("Remove gagal: {e}"))),
            );
        }
    }
}

pub(crate) fn set_extension_enabled(
    hwnd: HWND,
    ext: &ICoreWebView2BrowserExtension,
    id: &str,
    enabled: bool,
) {
    let id = id.to_string();
    let handler_id = id.clone();
    let handler = BrowserExtensionEnableCompletedHandler::create(Box::new(move |error| {
        post(
            hwnd,
            EngineEvent::ExtensionToggled(
                handler_id.clone(),
                enabled,
                error.map_err(|e| format!("Ubah status ekstensi gagal: {e}")),
            ),
        );
        Ok(())
    }));
    // SAFETY: seperti remove_extension.
    unsafe {
        if let Err(e) = ext.Enable(enabled, &handler) {
            post(
                hwnd,
                EngineEvent::ExtensionToggled(id, enabled, Err(format!("Enable gagal: {e}"))),
            );
        }
    }
}

/// Navigasi yang dimulai aplikasi dari URL yang sudah lolos resolusi model
/// (ketikan pengguna/bookmark/sesi). Handler `NavigationStarting` mengizinkan
/// URL persis ini sekali; penjaga putaran upgrade direset.
pub(crate) fn navigate(engine: &Engine, url: &str) {
    *engine.upgrade_guard.borrow_mut() = None;
    navigate_allowed(engine, url);
}

/// Navigasi pengganti hasil upgrade https dari handler: penjaga putaran
/// TIDAK direset, agar redirect https->http berulang akhirnya diblokir.
pub(crate) fn navigate_upgrade(engine: &Engine, url: &str) {
    navigate_allowed(engine, url);
}

fn navigate_allowed(engine: &Engine, url: &str) {
    *engine.allowed_nav.borrow_mut() = Some(url.to_string());
    let w = wide(url);
    // SAFETY: string UTF-16 NUL-terminated hidup selama panggilan.
    unsafe {
        let _ = engine.webview.Navigate(windows::core::PCWSTR(w.as_ptr()));
    }
}
pub(crate) fn go_back(engine: &Engine) {
    // SAFETY: webview hidup di map engine.
    unsafe {
        let _ = engine.webview.GoBack();
    }
}
pub(crate) fn go_forward(engine: &Engine) {
    // SAFETY: webview hidup di map engine.
    unsafe {
        let _ = engine.webview.GoForward();
    }
}
pub(crate) fn reload(engine: &Engine) {
    // SAFETY: webview hidup di map engine.
    unsafe {
        let _ = engine.webview.Reload();
    }
}
pub(crate) fn stop(engine: &Engine) {
    // SAFETY: webview hidup di map engine.
    unsafe {
        let _ = engine.webview.Stop();
    }
}
pub(crate) fn resume(engine: &Engine) {
    if let Ok(w3) = engine.webview.cast::<ICoreWebView2_3>() {
        // SAFETY: cast valid; Resume pada webview yang mungkin tersuspend.
        unsafe {
            let _ = w3.Resume();
        }
    }
}
pub(crate) fn try_suspend(hwnd: HWND, engine: &Engine, tab_id: u64) {
    let Ok(w3) = engine.webview.cast::<ICoreWebView2_3>() else {
        post(hwnd, EngineEvent::SuspendResult(tab_id, false));
        return;
    };
    let handler = TrySuspendCompletedHandler::create(Box::new(move |error, success| {
        post(
            hwnd,
            EngineEvent::SuspendResult(tab_id, error.is_ok() && success),
        );
        Ok(())
    }));
    // SAFETY: handler dirujuk COM sampai callback; webview hidup.
    unsafe {
        if w3.TrySuspend(&handler).is_err() {
            post(hwnd, EngineEvent::SuspendResult(tab_id, false));
        }
    }
}
pub(crate) fn close(engine: Engine) {
    // SAFETY: controller ditutup sekali; Engine dibuang setelah ini.
    unsafe {
        let _ = engine.controller.SetIsVisible(false);
        let _ = engine.controller.Close();
    }
}
pub(crate) fn cancel_download(op: &ICoreWebView2DownloadOperation) {
    // SAFETY: operasi unduhan hidup di map App.
    unsafe {
        let _ = op.Cancel();
    }
}

fn pwstr_string(p: PWSTR) -> String {
    take_pwstr(p)
}

fn read_source(webview: &ICoreWebView2) -> (String, bool, bool) {
    let mut uri = PWSTR::null();
    let mut back = windows::core::BOOL(0);
    let mut fwd = windows::core::BOOL(0);
    // SAFETY: pointer out valid; string hasil milik CoTaskMem, diambil alih
    // oleh take_pwstr.
    unsafe {
        let _ = webview.Source(&mut uri);
        let _ = webview.CanGoBack(&mut back);
        let _ = webview.CanGoForward(&mut fwd);
    }
    (pwstr_string(uri), back.as_bool(), fwd.as_bool())
}

fn resource_type(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> ResourceType {
    match ctx {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => ResourceType::Script,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => ResourceType::Image,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => ResourceType::Stylesheet,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => ResourceType::Media,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => ResourceType::Font,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => ResourceType::Document,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => ResourceType::Xhr,
        _ => ResourceType::Other,
    }
}

pub(crate) struct WireReport {
    pub filters_registered: usize,
    pub shield_wired: bool,
    /// Pengaturan privasi yang tidak bisa dipasang di runtime ini (cast
    /// antarmuka gagal); dilaporkan ke pengguna, tidak diklaim terpasang.
    pub privacy_missing: Vec<&'static str>,
}

/// Profil WebView2 tab ini bila runtime mendukung (`ICoreWebView2_13`).
fn profile(engine: &Engine) -> Option<ICoreWebView2Profile> {
    let w13 = engine.webview.cast::<ICoreWebView2_13>().ok()?;
    // SAFETY: cast valid; Profile mengembalikan antarmuka COM baru.
    unsafe { w13.Profile().ok() }
}

/// Kebijakan privasi core ke pengaturan WebView2: simpan kata sandi dan
/// autofill umum mati, DevTools mati di release, web message dan host object
/// mati (shell tidak memakai keduanya), pencegahan pelacakan Strict.
/// Semua API ini ada di webview2-com 0.39; yang bisa gagal hanyalah cast ke
/// antarmuka berversi pada runtime Evergreen yang terlalu tua.
fn apply_privacy_settings(engine: &Engine) -> Vec<&'static str> {
    let mut missing: Vec<&'static str> = Vec::new();
    // SAFETY (blok ini): webview hidup; semua panggilan setter pengaturan
    // pada antarmuka hasil cast yang valid.
    unsafe {
        match engine.webview.Settings() {
            Ok(settings) => {
                if settings
                    .SetAreDevToolsEnabled(cfg!(debug_assertions))
                    .is_err()
                {
                    missing.push("DevTools");
                }
                if settings.SetIsWebMessageEnabled(false).is_err() {
                    missing.push("web message");
                }
                if settings.SetAreHostObjectsAllowed(false).is_err() {
                    missing.push("host objects");
                }
                // Kata sandi/autofill: Settings4, cadangan Profile6.
                let via_settings = settings.cast::<ICoreWebView2Settings4>().is_ok_and(|s4| {
                    s4.SetIsPasswordAutosaveEnabled(false).is_ok()
                        && s4.SetIsGeneralAutofillEnabled(false).is_ok()
                });
                if !via_settings {
                    let via_profile = profile(engine)
                        .and_then(|p| p.cast::<ICoreWebView2Profile6>().ok())
                        .is_some_and(|p6| {
                            p6.SetIsPasswordAutosaveEnabled(false).is_ok()
                                && p6.SetIsGeneralAutofillEnabled(false).is_ok()
                        });
                    if !via_profile {
                        missing.push("password autosave/autofill");
                    }
                }
            }
            Err(_) => missing.push("settings"),
        }
        // Pencegahan pelacakan Strict per profil (Profile3).
        let tracking = profile(engine)
            .and_then(|p| p.cast::<ICoreWebView2Profile3>().ok())
            .is_some_and(|p3| {
                p3.SetPreferredTrackingPreventionLevel(
                    COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
                )
                .is_ok()
            });
        if !tracking {
            missing.push("tracking prevention Strict");
        }
    }
    missing
}

/// Pasang semua handler + filter Shield pada controller yang baru jadi.
fn wire_engine(app: &App, tab_id: u64, engine: &Engine) -> WireReport {
    let hwnd = app.hwnd;
    let webview = &engine.webview;
    let mut token: i64 = 0;
    let privacy_missing = apply_privacy_settings(engine);
    // SAFETY (blok ini): webview/controller hidup; handler closure dirujuk
    // COM oleh WebView2 dan hanya mem-posting event ke jendela utama atau
    // membaca sel bersama thread-UI. Token sengaja tidak disimpan: handler
    // hidup selama controller, dibersihkan saat Close.
    unsafe {
        if let Ok(settings) = webview.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetAreDefaultContextMenusEnabled(true);
            let _ = settings.SetIsZoomControlEnabled(true);
        }
        // Kebijakan navigasi tingkat atas dari halaman (typed=false): http
        // publik/downgrade dinaikkan ke https, file:/chrome-extension:/
        // javascript:/data: diblokir, skema eksternal tidak dibuka diam-diam.
        // Navigasi yang dimulai aplikasi sendiri dari URL yang sudah lolos
        // resolusi model diizinkan sekali lewat allowed_nav.
        let allowed_nav = engine.allowed_nav.clone();
        let upgrade_guard = engine.upgrade_guard.clone();
        let _ = webview.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |sender, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    // SAFETY: pointer out valid; string CoTaskMem.
                    {
                        let _ = args.Uri(&mut uri);
                    }
                    let url = pwstr_string(uri);
                    if allowed_nav.borrow().as_deref() == Some(url.as_str()) {
                        *allowed_nav.borrow_mut() = None;
                        return Ok(());
                    }
                    // Muat ulang halaman yang sedang tampil (mis. file: yang
                    // diketik pengguna) bukan navigasi baru dari halaman.
                    if let Some(wv) = &sender {
                        let (source, _, _) = read_source(wv);
                        if !url.is_empty() && source == url {
                            return Ok(());
                        }
                    }
                    // SAFETY: args valid selama callback.
                    let cancel = |args: &ICoreWebView2NavigationStartingEventArgs| {
                        let _ = args.SetCancel(true);
                    };
                    match model::page_navigation(&url) {
                        PageNavigation::Allow => {}
                        PageNavigation::UpgradeHttps(target) => {
                            cancel(&args);
                            if upgrade_guard.borrow().as_deref() == Some(target.as_str()) {
                                post(
                                    hwnd,
                                    EngineEvent::NavNotice(format!(
                                        "Downgrade ke http diblokir (situs berputar): {url}"
                                    )),
                                );
                            } else {
                                *upgrade_guard.borrow_mut() = Some(target.clone());
                                post(hwnd, EngineEvent::NavUpgrade(tab_id, target));
                            }
                        }
                        PageNavigation::Blocked(u) => {
                            cancel(&args);
                            post(
                                hwnd,
                                EngineEvent::NavNotice(format!(
                                    "Navigasi dari halaman diblokir kebijakan: {u}"
                                )),
                            );
                        }
                        PageNavigation::AskExternal(u) => {
                            cancel(&args);
                            post(
                                hwnd,
                                EngineEvent::NavNotice(format!(
                                    "Skema eksternal tidak dibuka otomatis: {u}"
                                )),
                            );
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        );
        // Skema aplikasi eksternal (mailto:, tel:, ms-...): batalkan selalu.
        // Shell belum punya dialog konfirmasi, jadi tidak ada yang dibuka
        // diam-diam; runtime tanpa ICoreWebView2_18 tetap tertahan handler
        // NavigationStarting di atas untuk navigasi tingkat atas.
        if let Ok(w18) = webview.cast::<ICoreWebView2_18>() {
            let _ = w18.add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_sender, args| {
                    if let Some(args) = args {
                        let mut uri = PWSTR::null();
                        // SAFETY: pointer out valid; SetCancel membatalkan
                        // peluncuran aplikasi eksternal.
                        {
                            let _ = args.Uri(&mut uri);
                            let _ = args.SetCancel(true);
                        }
                        post(
                            hwnd,
                            EngineEvent::NavNotice(format!(
                                "Skema eksternal tidak dibuka otomatis: {}",
                                pwstr_string(uri)
                            )),
                        );
                    }
                    Ok(())
                })),
                &mut token,
            );
        }
        // Izin situs (kamera/mikrofon/lokasi/notifikasi/dll.) ditolak dulu,
        // sesuai Policy::default_site_permission di core.
        let _ = webview.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
                if let Some(args) = args {
                    // SAFETY: args valid selama callback.
                    {
                        let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                    }
                }
                Ok(())
            })),
            &mut token,
        );
        let _ = webview.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _args| {
                if let Some(wv) = sender {
                    let mut title = PWSTR::null();
                    // SAFETY: pointer out valid, string CoTaskMem.
                    {
                        let _ = wv.DocumentTitle(&mut title);
                    }
                    post(hwnd, EngineEvent::Title(tab_id, pwstr_string(title)));
                }
                Ok(())
            })),
            &mut token,
        );
        let _ = webview.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |sender, _args| {
                if let Some(wv) = sender {
                    let (url, back, fwd) = read_source(&wv);
                    post(hwnd, EngineEvent::Source(tab_id, url, back, fwd));
                }
                Ok(())
            })),
            &mut token,
        );
        let completed_guard = engine.upgrade_guard.clone();
        let _ = webview.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let ok = args
                    .and_then(|a| {
                        let mut success = windows::core::BOOL(0);
                        // SAFETY: pointer out valid.
                        a.IsSuccess(&mut success).ok()?;
                        Some(success.as_bool())
                    })
                    .unwrap_or(false);
                if ok {
                    // Halaman https hasil upgrade benar-benar termuat:
                    // penjaga putaran tidak diperlukan lagi.
                    *completed_guard.borrow_mut() = None;
                }
                if let Some(wv) = sender {
                    let (url, back, fwd) = read_source(&wv);
                    post(hwnd, EngineEvent::Source(tab_id, url, back, fwd));
                }
                post(hwnd, EngineEvent::NavCompleted(tab_id, ok));
                Ok(())
            })),
            &mut token,
        );
        let private = app
            .browser
            .tabs
            .iter()
            .find(|t| t.id() == tab_id)
            .is_some_and(|t| t.private);
        let _ = webview.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_sender, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    // SAFETY: pointer out valid; SetHandled mencegah jendela
                    // popup bawaan, Ompong membuka tab sendiri.
                    {
                        let _ = args.Uri(&mut uri);
                        let _ = args.SetHandled(true);
                    }
                    post(hwnd, EngineEvent::NewWindow(pwstr_string(uri), private));
                }
                Ok(())
            })),
            &mut token,
        );
        // Accelerator dari dalam halaman (Ctrl+T dll. saat fokus di web).
        let _ = engine.controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
                if let Some(args) = args {
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND(0);
                    let mut vk: u32 = 0;
                    // SAFETY: pointer out valid.
                    {
                        let _ = args.KeyEventKind(&mut kind);
                        let _ = args.VirtualKey(&mut vk);
                    }
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                        // SAFETY: GetKeyState thread UI.
                        let (ctrl, shift, alt) = {
                            (
                                GetKeyState(VK_CONTROL.0 as i32) < 0,
                                GetKeyState(VK_SHIFT.0 as i32) < 0,
                                GetKeyState(VK_MENU.0 as i32) < 0,
                            )
                        };
                        // Klaim hanya kombinasi pintasan Ompong yang dikenal.
                        let ours = (ctrl
                            && matches!(vk, 0x54 | 0x57 | 0x4E | 0x4C | 0x52 | 0x4A | 0x09))
                            || (alt && matches!(vk, 0x25 | 0x27))
                            || vk == 0x74;
                        if ours {
                            // SAFETY: args valid selama callback.
                            {
                                let _ = args.SetHandled(true);
                            }
                            post(hwnd, EngineEvent::Accelerator(vk, ctrl, shift, alt));
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        );
        // Audio: tab bersuara dilindungi governor.
        if let Ok(w8) = webview.cast::<ICoreWebView2_8>() {
            let _ = w8.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(
                    move |sender, _args| {
                        if let Some(wv) = sender {
                            if let Ok(w8) = wv.cast::<ICoreWebView2_8>() {
                                let mut playing = windows::core::BOOL(0);
                                // SAFETY: pointer out valid.
                                {
                                    let _ = w8.IsDocumentPlayingAudio(&mut playing);
                                }
                                post(hwnd, EngineEvent::Audio(tab_id, playing.as_bool()));
                            }
                        }
                        Ok(())
                    },
                )),
                &mut token,
            );
        }
        // Unduhan: tangani sendiri (folder + nama aman + daftar unduhan).
        if let Ok(w4) = webview.cast::<ICoreWebView2_4>() {
            let shared = app.shared.clone();
            let _ = w4.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
                    if let Some(args) = args {
                        // SAFETY: args valid selama callback; semua string
                        // CoTaskMem diambil alih take_pwstr.
                        {
                            if let Ok(op) = args.DownloadOperation() {
                                let mut uri = PWSTR::null();
                                let _ = op.Uri(&mut uri);
                                let url = pwstr_string(uri);
                                let mut proposed = PWSTR::null();
                                let _ = args.ResultFilePath(&mut proposed);
                                let proposed = pwstr_string(proposed);
                                let dir = download_dir(&shared.download_dir.borrow());
                                let _ = std::fs::create_dir_all(&dir);
                                let name = model::dedupe_file_name(
                                    &model::safe_file_name(&proposed, &url),
                                    |n| dir.join(n).exists(),
                                );
                                let path = dir.join(&name);
                                let path_w = wide(&path.to_string_lossy());
                                let _ =
                                    args.SetResultFilePath(windows::core::PCWSTR(path_w.as_ptr()));
                                let _ = args.SetHandled(true);
                                let id_cell = Rc::new(Cell::new(0u64));
                                wire_download(hwnd, &op, id_cell.clone());
                                post(
                                    hwnd,
                                    EngineEvent::DownloadStarted {
                                        tab: tab_id,
                                        op,
                                        id_cell,
                                        file_name: name,
                                        path: path.to_string_lossy().into_owned(),
                                        url,
                                    },
                                );
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            );
        }
    }
    // Shield hanya didaftarkan bila menyala saat controller dibuat; bila
    // dinyalakan belakangan, App mendaftarkannya ke controller hidup lewat
    // register_shield yang sama.
    let (filters_registered, shield_wired) = if app.browser.settings.shield_enabled {
        match &app.env {
            Some(env) => (
                register_shield(
                    hwnd,
                    env,
                    app.shield.clone(),
                    app.shared.clone(),
                    &app.shield_domains,
                    tab_id,
                    engine,
                ),
                true,
            ),
            None => (0, false),
        }
    } else {
        (0, false)
    };
    WireReport {
        filters_registered,
        shield_wired,
        privacy_missing,
    }
}

/// Pasang handler + filter Shield per domain aturan (bukan `*`) ke satu
/// controller; keputusan akhir tetap mesin filter core (pengecualian @@,
/// third-party, kategori). Handler menghormati saklar bersama, jadi mematikan
/// Shield tidak perlu melepas filter. Mengembalikan jumlah filter terdaftar.
pub(crate) fn register_shield(
    hwnd: HWND,
    env: &ICoreWebView2Environment,
    shield: Rc<Shield>,
    shared: Rc<Shared>,
    domains: &[String],
    tab_id: u64,
    engine: &Engine,
) -> usize {
    let page_host = engine.page_host.clone();
    let env = env.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
        if !shared.shield_enabled.get() {
            return Ok(());
        }
        if let Some(args) = args {
            // SAFETY: args/request valid selama callback.
            unsafe {
                if let Ok(request) = args.Request() {
                    let mut uri = PWSTR::null();
                    let _ = request.Uri(&mut uri);
                    let url = pwstr_string(uri);
                    let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT(0);
                    let _ = args.ResourceContext(&mut ctx);
                    let decision = shield.check(
                        &Request {
                            url,
                            page_host: page_host.borrow().clone(),
                            resource_type: resource_type(ctx),
                        },
                        &SiteSettings::default(),
                    );
                    if decision.action == ompong_core::shield::Action::Block {
                        let reason = wide("Blocked by Ompong Shield");
                        let headers = wide("Content-Length: 0");
                        if let Ok(response) = env.CreateWebResourceResponse(
                            None,
                            403,
                            windows::core::PCWSTR(reason.as_ptr()),
                            windows::core::PCWSTR(headers.as_ptr()),
                        ) {
                            let _ = args.SetResponse(&response);
                        }
                        shared.counters.borrow_mut().record(tab_id, &decision);
                        post(hwnd, EngineEvent::ShieldBlocked);
                    }
                }
            }
        }
        Ok(())
    }));
    let mut registered = 0usize;
    let mut token: i64 = 0;
    // SAFETY: webview hidup di map engine; handler dirujuk COM oleh WebView2.
    unsafe {
        let _ = engine
            .webview
            .add_WebResourceRequested(&handler, &mut token);
        for domain in domains {
            for pattern in [
                format!("https://*.{domain}/*"),
                format!("https://{domain}/*"),
                format!("http://*.{domain}/*"),
                format!("http://{domain}/*"),
            ] {
                let w = wide(&pattern);
                if engine
                    .webview
                    .AddWebResourceRequestedFilter(
                        windows::core::PCWSTR(w.as_ptr()),
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    )
                    .is_ok()
                {
                    registered += 1;
                }
            }
        }
    }
    registered
}

fn download_dir(configured: &str) -> PathBuf {
    if !configured.is_empty() {
        return PathBuf::from(configured);
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.is_empty() {
            return PathBuf::from(profile).join("Downloads");
        }
    }
    std::env::temp_dir()
}

fn wire_download(hwnd: HWND, op: &ICoreWebView2DownloadOperation, id_cell: Rc<Cell<u64>>) {
    let mut token: i64 = 0;
    // SAFETY: op hidup (disimpan App setelah event); handler hanya membaca
    // progres dan mem-posting event.
    unsafe {
        let cell = id_cell.clone();
        let _ = op.add_BytesReceivedChanged(
            &BytesReceivedChangedEventHandler::create(Box::new(move |sender, _args| {
                if let Some(op) = sender {
                    post_progress(hwnd, &op, cell.get());
                }
                Ok(())
            })),
            &mut token,
        );
        let _ = op.add_StateChanged(
            &StateChangedEventHandler::create(Box::new(move |sender, _args| {
                if let Some(op) = sender {
                    post_progress(hwnd, &op, id_cell.get());
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

fn post_progress(hwnd: HWND, op: &ICoreWebView2DownloadOperation, id: u64) {
    if id == 0 {
        return; // App belum menetapkan id; update berikutnya menyusul.
    }
    let mut received: i64 = 0;
    let mut total: i64 = 0;
    let mut state = COREWEBVIEW2_DOWNLOAD_STATE(0);
    // SAFETY: pointer out valid.
    unsafe {
        let _ = op.BytesReceived(&mut received);
        let _ = op.TotalBytesToReceive(&mut total);
        let _ = op.State(&mut state);
    }
    let state = match state {
        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => DownloadState::Completed,
        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => DownloadState::Interrupted,
        _ => DownloadState::Running,
    };
    post(
        hwnd,
        EngineEvent::DownloadProgress(id, received, total, state),
    );
}

/// Terapkan event mesin ke App (thread UI, dari WM_ENGINE).
pub(crate) fn on_event(app: &mut App, event: EngineEvent) {
    match event {
        EngineEvent::EnvReady(Ok(env)) => {
            app.env = Some(env);
            app.env_pending = false;
            app.browser.engine_started = true;
            app.log_line("WebView2 environment siap");
            app.create_pending_controllers();
            if app.ext_wanted {
                app.ensure_extension_host();
            }
        }
        EngineEvent::EnvReady(Err(e)) => {
            app.log_line(&format!("WebView2 environment GAGAL: {e}"));
            if app.ext_wanted {
                app.ext_status = e.clone();
            }
            app.env_pending = false;
            app.pending_tabs.clear();
            app.browser.status = Some(e);
            for tab in &mut app.browser.tabs {
                if tab.view == View::Web && tab.core.state != TabState::Live {
                    tab.view = View::Resume;
                    tab.loading = false;
                }
            }
        }
        EngineEvent::ControllerReady(tab_id, Ok(controller)) => {
            // Tab sudah ditutup/dibuang/pindah view saat controller dibuat,
            // atau engine tab ini sudah ada: tutup controller ini langsung,
            // jangan sisipkan engine yatim ke map.
            if !app.browser.controller_wanted(tab_id) || app.engines.contains_key(&tab_id) {
                // SAFETY: controller baru dari callback, ditutup sekali dan
                // tidak dipakai lagi setelah ini.
                unsafe {
                    let _ = controller.SetIsVisible(false);
                    let _ = controller.Close();
                }
                return;
            }
            // SAFETY: controller baru dari callback, valid.
            let webview = unsafe { controller.CoreWebView2() };
            match webview {
                Ok(webview) => {
                    let mut engine = Engine {
                        controller,
                        webview,
                        page_host: Rc::new(RefCell::new(String::new())),
                        filters_registered: 0,
                        shield_wired: false,
                        allowed_nav: Rc::new(RefCell::new(None)),
                        upgrade_guard: Rc::new(RefCell::new(None)),
                    };
                    let report = wire_engine(app, tab_id, &engine);
                    engine.filters_registered = report.filters_registered;
                    engine.shield_wired = report.shield_wired;
                    if !report.privacy_missing.is_empty() {
                        app.browser.status = Some(format!(
                            "Runtime WebView2 ini tidak mendukung sebagian pengaturan \
                             privasi: {}",
                            report.privacy_missing.join(", ")
                        ));
                    }
                    // Folder unduhan profil (bila runtime mendukung).
                    if let Ok(w13) = engine.webview.cast::<ICoreWebView2_13>() {
                        // SAFETY: cast valid; string hidup selama panggilan.
                        unsafe {
                            if let Ok(profile) = w13.Profile() {
                                let dir = download_dir(&app.shared.download_dir.borrow());
                                let w = wide(&dir.to_string_lossy());
                                let _ = profile.SetDefaultDownloadFolderPath(
                                    windows::core::PCWSTR(w.as_ptr()),
                                );
                            }
                        }
                    }
                    app.engines.insert(tab_id, engine);
                    let now = app.now();
                    app.browser.mark_live(tab_id, now);
                    if let Some(tab) = app.browser.tabs.iter().find(|t| t.id() == tab_id) {
                        let url = tab.url.clone();
                        if !url.is_empty() {
                            if let Some(engine) = app.engines.get(&tab_id) {
                                navigate(engine, &url);
                            }
                        }
                    }
                    app.sync_children(false);
                }
                Err(e) => {
                    app.browser.status = Some(format!("CoreWebView2 gagal: {e}"));
                }
            }
        }
        EngineEvent::ControllerReady(tab_id, Err(e)) => {
            if let Some(tab) = app.browser.tab_mut(tab_id) {
                tab.view = View::Resume;
                tab.loading = false;
                app.browser.status = Some(e);
            }
            app.sync_children(false);
        }
        EngineEvent::Title(tab_id, title) => {
            if !title.is_empty() {
                if let Some(tab) = app.browser.tab_mut(tab_id) {
                    tab.title = title;
                }
                app.invalidate();
                app.save_session();
            }
        }
        EngineEvent::Source(tab_id, url, back, fwd) => {
            if let Some(engine) = app.engines.get(&tab_id) {
                *engine.page_host.borrow_mut() = ompong_core::shield::host_of(&url);
            }
            if let Some(tab) = app.browser.tab_mut(tab_id) {
                if tab.view == View::Web && !url.is_empty() && url != "about:blank" {
                    tab.url = url;
                }
                tab.can_go_back = back;
                tab.can_go_forward = fwd;
            }
            app.sync_children(false);
            app.save_session();
        }
        EngineEvent::NavCompleted(tab_id, ok) => {
            if let Some(tab) = app.browser.tab_mut(tab_id) {
                tab.loading = false;
                if !ok && tab.view == View::Web {
                    app.browser.status = Some(format!("Halaman gagal dimuat: {}", tab.url));
                }
            }
            app.sync_children(false);
        }
        EngineEvent::NavUpgrade(tab_id, url) => {
            // Tab sudah ditutup/dibuang/pindah view: jangan hidupkan lagi
            // navigasinya di latar.
            if app.browser.controller_wanted(tab_id) {
                if let Some(tab) = app.browser.tab_mut(tab_id) {
                    tab.url = url.clone();
                    tab.loading = true;
                }
                if let Some(engine) = app.engines.get(&tab_id) {
                    navigate_upgrade(engine, &url);
                }
            }
            app.sync_children(false);
        }
        EngineEvent::NavNotice(message) => {
            app.browser.status = Some(message);
            app.invalidate();
        }
        EngineEvent::NewWindow(url, private) => {
            if !url.is_empty() {
                // URL dari halaman: typed=false, file:/chrome-extension:
                // ditolak model dan tidak membuka tab.
                app.open_page_window(&url, private);
            }
        }
        EngineEvent::Audio(tab_id, playing) => {
            if let Some(tab) = app.browser.tab_mut(tab_id) {
                tab.core.audible = playing;
            }
        }
        EngineEvent::ShieldBlocked => app.invalidate(),
        EngineEvent::DownloadStarted {
            tab,
            op,
            id_cell,
            file_name,
            path,
            url,
        } => {
            let id = app.browser.add_download(Download {
                id: 0,
                file_name,
                path,
                url,
                received: 0,
                total: 0,
                state: DownloadState::Running,
            });
            id_cell.set(id);
            app.download_ops.insert(id, op);
            if let Some(t) = app.browser.tab_mut(tab) {
                t.core.downloading = true;
            }
            app.browser.status = Some("Unduhan dimulai — Ctrl+J untuk daftar".into());
            app.invalidate();
        }
        EngineEvent::DownloadProgress(id, received, total, state) => {
            if let Some(d) = app.browser.downloads.iter_mut().find(|d| d.id == id) {
                d.received = received;
                d.total = total;
                // Cancel dari pengguna tiba sebagai Interrupted; hormati
                // status Canceled yang sudah ditetapkan UI.
                if d.state != DownloadState::Canceled {
                    d.state = state;
                }
            }
            if state != DownloadState::Running {
                app.download_ops.remove(&id);
                let still = app.browser.any_downloading();
                if !still {
                    for tab in &mut app.browser.tabs {
                        tab.core.downloading = false;
                    }
                }
            }
            app.invalidate();
        }
        EngineEvent::SuspendResult(tab_id, success) => {
            if !success {
                // TrySuspend gagal (mis. audio/devtools): tab tetap Live di
                // mata governor agar dicoba lagi / di-discard sesuai anggaran.
                if let Some(tab) = app.browser.tab_mut(tab_id) {
                    if tab.core.state == TabState::Suspended {
                        tab.core.state = TabState::Live;
                    }
                }
            }
            app.invalidate();
        }
        EngineEvent::ExtHostReady(Ok(controller)) => {
            app.ext_host_pending = false;
            // SAFETY: controller baru dari callback, valid; disembunyikan
            // permanen (bounds nol, tidak visible, tanpa navigasi).
            let webview = unsafe {
                let _ = controller.SetBounds(windows::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                });
                let _ = controller.SetIsVisible(false);
                controller.CoreWebView2()
            };
            match webview {
                Ok(webview) => {
                    app.ext_host = Some((controller, webview));
                    app.log_line("Host ekstensi WebView2 siap (profil default)");
                    if app.ext_wanted {
                        app.ensure_extension_host();
                    }
                }
                Err(e) => {
                    app.ext_status = format!("Host ekstensi gagal: {e}");
                    app.log_line(&app.ext_status.clone());
                }
            }
            app.invalidate();
        }
        EngineEvent::ExtHostReady(Err(e)) => {
            app.ext_host_pending = false;
            app.ext_status = e;
            app.log_line(&app.ext_status.clone());
            app.invalidate();
        }
        EngineEvent::ExtensionsListed(Ok(list)) => {
            app.extensions = list.iter().map(|(ext, _)| ext.clone()).collect();
            extensions::sort_extensions(&mut app.extensions);
            app.ext_handles = list
                .into_iter()
                .map(|(ext, handle)| (ext.id, handle))
                .collect();
            app.ext_status = extensions::summary_text(&app.extensions);
            app.log_line(&format!("Ekstensi profil dimuat: {}", app.ext_status));
            app.invalidate();
        }
        EngineEvent::ExtensionsListed(Err(e)) => {
            app.ext_status = e;
            app.log_line(&app.ext_status.clone());
            app.invalidate();
        }
        EngineEvent::ExtensionAdded(Ok((ext, handle))) => {
            app.log_line(&format!(
                "Ekstensi terpasang: {} ({}) aktif={}",
                ext.name, ext.id, ext.enabled
            ));
            app.ext_handles.insert(ext.id.clone(), handle);
            extensions::upsert(&mut app.extensions, ext);
            app.ext_status = extensions::summary_text(&app.extensions);
            app.browser.status = Some("Ekstensi terpasang".into());
            app.invalidate();
        }
        EngineEvent::ExtensionAdded(Err(e)) => {
            app.ext_status = e;
            app.browser.status = Some(app.ext_status.clone());
            app.log_line(&app.ext_status.clone());
            app.invalidate();
        }
        EngineEvent::ExtensionRemoved(id, Ok(())) => {
            extensions::remove_by_id(&mut app.extensions, &id);
            app.ext_handles.remove(&id);
            app.ext_status = extensions::summary_text(&app.extensions);
            app.log_line(&format!("Ekstensi dihapus: {id}"));
            app.invalidate();
        }
        EngineEvent::ExtensionRemoved(_, Err(e)) => {
            app.ext_status = e;
            app.log_line(&app.ext_status.clone());
            app.invalidate();
        }
        EngineEvent::ExtensionToggled(id, enabled, Ok(())) => {
            extensions::set_enabled(&mut app.extensions, &id, enabled);
            extensions::sort_extensions(&mut app.extensions);
            app.ext_status = extensions::summary_text(&app.extensions);
            app.log_line(&format!("Ekstensi {id} aktif={enabled}"));
            app.invalidate();
        }
        EngineEvent::ExtensionToggled(_, _, Err(e)) => {
            app.ext_status = e;
            app.log_line(&app.ext_status.clone());
            app.invalidate();
        }
        EngineEvent::Accelerator(vk, ctrl, shift, alt) => {
            let _ = handle_shortcut(app, vk, ctrl, shift, alt);
        }
    }
}
