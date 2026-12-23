//! Ompong Browser — shell Linux.
//!
//! Arsitektur jujur: biner Rust ini adalah shell-nya. Ia menjalankan mesin
//! Chromium yang tersedia di sistem (chromium/google-chrome/brave atau
//! chrome-headless-shell untuk uji) lewat CDP `--remote-debugging-pipe`,
//! menerapkan Ompong Shield (daftar filter tertanam, intersepsi Fetch),
//! menyimpan profil (bookmark/riwayat/pengaturan/unduhan/ekstensi), dan
//! melayani UI shell gelap gaya v2 di 127.0.0.1 dengan token sesi.
//! Ini BUKAN CEF dan BUKAN WebKitGTK; jendela ditampilkan browser yang
//! membuka URL shell (atau --open). Konten tab adalah frame screencast
//! mesin, input diteruskan lewat CDP Input.

mod app;
mod cdp;
mod ext;
mod jsonx;
mod server;
mod store;

use app::Shared;
use std::io::Write;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

struct Args {
    profile: Option<String>,
    port: u16,
    url: Option<String>,
    open: bool,
    no_sandbox: bool,
}

fn parse_args() -> Args {
    let mut args = Args {
        profile: std::env::var("OMPONG_PROFILE").ok(),
        port: 0,
        url: None,
        open: false,
        no_sandbox: std::env::var("OMPONG_NO_SANDBOX").is_ok(),
    };
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--profile" => {
                i += 1;
                args.profile = argv.get(i).cloned();
            }
            "--port" => {
                i += 1;
                args.port = argv.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            "--url" => {
                i += 1;
                args.url = argv.get(i).cloned();
            }
            "--open" => args.open = true,
            "--no-sandbox" => args.no_sandbox = true,
            "--version" | "-V" => {
                println!("ompong 0.1.0 (shell Linux, mesin Chromium via CDP)");
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "Ompong Browser 0.1.0 — shell Linux\n\n\
                     Pakai: ompong [--profile DIR] [--port N] [--url URL] [--open] [--no-sandbox]\n\
                     Env: OMPONG_CHROMIUM=path-mesin OMPONG_PROFILE=dir OMPONG_NO_SANDBOX=1\n\
                     OMPONG_PROXY=host:port (proxy mesin, tanpa kredensial)\n\n\
                     Mesin: chromium/google-chrome/brave di PATH, engine/ di samping biner,\n\
                     atau chrome-headless-shell (uji). UI shell dilayani di 127.0.0.1\n\
                     dengan token sesi; URL dicetak sebagai OMPONG_URL=..."
                );
                std::process::exit(0);
            }
            other => {
                eprintln!("ompong: argumen tidak dikenal: {other} (lihat --help)");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    args
}

fn default_profile() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("ompong");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/ompong")
}

fn session_token() -> String {
    let mut buf = [0u8; 16];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = f.read_exact(&mut buf);
    } else {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        buf[..16].copy_from_slice(&t.to_le_bytes()[..16]);
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let args = parse_args();
    let profile = args
        .profile
        .map(PathBuf::from)
        .unwrap_or_else(default_profile);
    if let Err(e) = std::fs::create_dir_all(&profile) {
        eprintln!(
            "ompong: tidak bisa membuat profil {}: {e}",
            profile.display()
        );
        std::process::exit(1);
    }
    let store = store::Store::load(profile.clone());
    let _ = std::fs::create_dir_all(&store.settings.download_dir);
    let _ = std::fs::create_dir_all(profile.join("engine"));

    let Some((engine_path, headless_shell)) = cdp::discover_engine() else {
        eprintln!(
            "ompong: mesin Chromium tidak ditemukan.\n\
             Pasang chromium/google-chrome/brave, letakkan mesin di engine/ samping biner,\n\
             atau set OMPONG_CHROMIUM=/path/ke/chromium."
        );
        std::process::exit(1);
    };
    // Sandbox mesin tidak jalan sebagai root / di banyak kontainer.
    let is_root = std::env::var("USER").map(|u| u == "root").unwrap_or(false)
        || unsafe { libc_getuid() } == 0;
    let spec = cdp::EngineSpec {
        path: engine_path.clone(),
        user_data_dir: profile.join("engine").to_string_lossy().into_owned(),
        download_dir: store.settings.download_dir.clone(),
        no_sandbox: args.no_sandbox || is_root,
        headless: !headless_shell,
    };
    let (cdp_client, events) = match cdp::Cdp::launch(&spec) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("ompong: {e}");
            std::process::exit(1);
        }
    };

    let listener = match TcpListener::bind(("127.0.0.1", args.port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("ompong: bind 127.0.0.1:{} gagal: {e}", args.port);
            std::process::exit(1);
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let token = session_token();
    let ext_secret = session_token();
    let api_base = format!("http://127.0.0.1:{port}");
    let shared = Arc::new(Shared::new(
        Arc::clone(&cdp_client),
        store,
        api_base.clone(),
        token.clone(),
        ext_secret.clone(),
    ));

    if std::env::var("OMPONG_DEBUG").is_ok() {
        eprintln!("[dbg] mesin jalan, bind ok");
    }
    // Versi mesin + perilaku unduhan.
    if let Ok(version) = cdp_client.call(
        None,
        "Browser.getVersion",
        jsonx::obj(vec![]),
        Duration::from_secs(10),
    ) {
        let product = jsonx::get_str(&version, "product")
            .unwrap_or("")
            .to_string();
        shared.app.lock().unwrap().engine_product = product;
    }
    let download_dir = shared
        .app
        .lock()
        .unwrap()
        .store
        .settings
        .download_dir
        .clone();
    let _ = cdp_client.call(
        None,
        "Browser.setDownloadBehavior",
        jsonx::obj(vec![
            ("behavior", jsonx::s("allowAndName")),
            ("downloadPath", jsonx::s(&download_dir)),
            ("eventsEnabled", jsonx::b(true)),
        ]),
        Duration::from_secs(10),
    );
    let _ = cdp_client.call(
        None,
        "Target.setDiscoverTargets",
        jsonx::obj(vec![("discover", jsonx::b(true))]),
        Duration::from_secs(5),
    );

    // Pekerja event CDP.
    {
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            while let Ok(msg) = events.recv() {
                shared.handle_event(&msg);
            }
        });
    }

    if std::env::var("OMPONG_DEBUG").is_ok() {
        eprintln!("[dbg] versi/unduhan/discover selesai");
    }
    // Tab awal: URL argumen, sesi tersimpan (bila restore), atau beranda.
    let initial: Vec<String> = if let Some(url) = &args.url {
        vec![url.clone()]
    } else {
        let app = shared.app.lock().unwrap();
        if app.store.settings.restore_tabs && !app.store.session_tabs.is_empty() {
            app.store.session_tabs.clone()
        } else {
            vec![app.store.settings.homepage.clone()]
        }
    };
    for (i, url) in initial.iter().enumerate() {
        if let Err(e) = shared.new_tab(Some(url), false) {
            eprintln!("ompong: tab awal gagal: {e}");
            if i == 0 {
                std::process::exit(1);
            }
        }
    }
    let first = shared.app.lock().unwrap().tabs.first().map(|t| t.id);
    if let Some(first) = first {
        let _ = shared.activate_tab(first);
    }

    if std::env::var("OMPONG_DEBUG").is_ok() {
        eprintln!("[dbg] tab awal selesai");
    }
    let ui_url = format!("{api_base}/?t={token}");
    println!("OMPONG_URL={ui_url}");
    println!("Ompong Browser jalan. Mesin: {engine_path}");
    println!("Profil: {}", profile.display());
    println!("Buka URL di atas di browser untuk jendela shell. Ctrl+C untuk berhenti.");
    let _ = std::io::stdout().flush();
    if args.open {
        let _ = std::process::Command::new("xdg-open").arg(&ui_url).spawn();
    }

    // Server di thread sendiri; thread utama menunggu quit/Ctrl+C.
    {
        let shared = Arc::clone(&shared);
        let token = token.clone();
        let ext_secret = ext_secret.clone();
        std::thread::spawn(move || server::serve(listener, shared, token, ext_secret));
    }
    loop {
        if shared.app.lock().unwrap().quit {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    shared.save_session();
    cdp_client.shutdown();
    println!("Ompong berhenti.");
}

unsafe fn libc_getuid() -> u32 {
    extern "C" {
        fn getuid() -> u32;
    }
    getuid()
}
