//! Server HTTP loopback untuk UI shell + API. Hanya 127.0.0.1, semua rute
//! butuh token sesi (header X-Ompong-Token atau query t=). UI adalah
//! jendela shell; konten tab datang sebagai frame screencast CDP (SSE).

use crate::app::Shared;
use crate::ext;
use crate::jsonx;
use crate::store::{now_secs, Bookmark};
use ompong_core::json::{parse, Json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

pub const UI_HTML: &str = include_str!("ui.html");
pub const LOGO_SVG: &str = include_str!("../../../assets/brand/ompong-logo-dark.svg");

pub fn serve(listener: TcpListener, shared: Arc<Shared>, token: String, ext_secret: String) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let shared = Arc::clone(&shared);
                let token = token.clone();
                let ext_secret = ext_secret.clone();
                std::thread::spawn(move || {
                    let _ = handle(stream, &shared, &token, &ext_secret);
                });
            }
            Err(_) => break,
        }
        if shared.app.lock().unwrap().quit {
            break;
        }
    }
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
    fn query_param(&self, name: &str) -> Option<String> {
        for pair in self.query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k == name {
                    return Some(url_decode(v));
                }
            }
        }
        None
    }
    fn json_body(&self) -> Json {
        parse(&String::from_utf8_lossy(&self.body)).unwrap_or(Json::Null)
    }
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    if reader.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let method = parts[0].to_string();
    let target = parts[1].to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target, String::new()),
    };
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).ok()? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let len: usize = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; len.min(8 * 1024 * 1024)];
    if !body.is_empty() {
        reader.read_exact(&mut body).ok()?;
    }
    Some(Request {
        method,
        path: url_decode(&path),
        query,
        headers,
        body,
    })
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, X-Ompong-Token\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn respond_json(stream: &mut TcpStream, value: &Json) {
    respond(
        stream,
        "200 OK",
        "application/json; charset=utf-8",
        jsonx::to_string(value).as_bytes(),
    );
}

fn ok(stream: &mut TcpStream, result: Json) {
    respond_json(
        stream,
        &jsonx::obj(vec![("ok", jsonx::b(true)), ("result", result)]),
    );
}

fn err(stream: &mut TcpStream, message: &str) {
    respond_json(
        stream,
        &jsonx::obj(vec![("ok", jsonx::b(false)), ("error", jsonx::s(message))]),
    );
}

/// Perbandingan token waktu-konstan (panjang sama) agar tidak bocor lewat
/// timing; panjang berbeda langsung tidak sama.
fn token_eq(presented: Option<&str>, expected: &str) -> bool {
    let Some(presented) = presented else {
        return false;
    };
    let (a, b) = (presented.as_bytes(), expected.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn handle(
    mut stream: TcpStream,
    shared: &Arc<Shared>,
    token: &str,
    ext_secret: &str,
) -> std::io::Result<()> {
    let Some(req) = read_request(&stream) else {
        return Ok(());
    };
    if req.method == "OPTIONS" {
        respond(&mut stream, "204 No Content", "text/plain", b"");
        return Ok(());
    }
    let presented = req
        .header("x-ompong-token")
        .map(str::to_string)
        .or_else(|| req.query_param("t"));
    let full = token_eq(presented.as_deref(), token);
    // Token ekstensi PER-EKSTENSI ber-scope sempit (re-audit Seno temuan 2):
    // token turunan untuk id X hanya sah untuk berkas /ext/X/... dan
    // /api/ext/api dengan extId X. Token ini masuk konteks halaman (shim),
    // jadi tidak boleh membuka API shell lain (eval, quit, tab, unduhan,
    // pengaturan) maupun impersonasi ekstensi lain. Rahasia master
    // (ext_secret) tidak pernah disuntikkan ke mana pun.
    let scoped_ext: Option<String> = if full {
        None
    } else if req.method == "POST" && req.path == "/api/ext/api" {
        let body = req.json_body();
        let ext_id = jsonx::get_str(&body, "extId").unwrap_or("").to_string();
        if !ext_id.is_empty()
            && token_eq(
                presented.as_deref(),
                &ext::ext_token_for(ext_secret, &ext_id),
            )
        {
            Some(ext_id)
        } else {
            None
        }
    } else if req.method == "GET" && req.path.starts_with("/ext/") {
        let id = req.path["/ext/".len()..]
            .split('/')
            .next()
            .unwrap_or("")
            .to_string();
        if !id.is_empty() && token_eq(presented.as_deref(), &ext::ext_token_for(ext_secret, &id)) {
            Some(id)
        } else {
            None
        }
    } else {
        None
    };
    let authorized = full || scoped_ext.is_some();
    if !authorized {
        respond(
            &mut stream,
            "403 Forbidden",
            "text/plain; charset=utf-8",
            "Ompong: token sesi tidak sah. Buka URL yang dicetak proses ompong.\n".as_bytes(),
        );
        return Ok(());
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => {
            let html = UI_HTML.replace("__OMPONG_TOKEN__", token);
            respond(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
            );
        }
        ("GET", "/logo.svg") => {
            respond(&mut stream, "200 OK", "image/svg+xml", LOGO_SVG.as_bytes());
        }
        ("GET", "/api/state") => ok(&mut stream, shared.state_json()),
        ("GET", "/api/events") => serve_events(&mut stream, shared),
        ("GET", path) if path.starts_with("/ext/") => {
            serve_ext_file(&mut stream, shared, path, ext_secret)
        }
        ("POST", path) if path.starts_with("/api/") => dispatch(
            &mut stream,
            shared,
            path,
            &req.json_body(),
            scoped_ext.as_deref(),
            ext_secret,
        ),
        _ => respond(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"tidak ditemukan",
        ),
    }
    Ok(())
}

fn serve_events(stream: &mut TcpStream, shared: &Arc<Shared>) {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n";
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    let (tx, rx) = mpsc::channel::<String>();
    {
        let mut app = shared.app.lock().unwrap();
        app.subscribers.push(tx);
    }
    let initial = jsonx::to_string(&jsonx::obj(vec![
        ("type", jsonx::s("state")),
        ("state", shared.state_json()),
    ]));
    if stream
        .write_all(format!("data: {initial}\n\n").as_bytes())
        .is_err()
    {
        return;
    }
    let _ = stream.flush();
    loop {
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(text) => {
                if stream
                    .write_all(format!("data: {text}\n\n").as_bytes())
                    .is_err()
                {
                    break;
                }
                let _ = stream.flush();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if stream.write_all(b": ping\n\n").is_err() {
                    break;
                }
                let _ = stream.flush();
                if shared.app.lock().unwrap().quit {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

fn serve_ext_file(stream: &mut TcpStream, shared: &Arc<Shared>, path: &str, ext_secret: &str) {
    // /ext/<id>/<berkas...>
    let rest = &path["/ext/".len()..];
    let Some((id, file)) = rest.split_once('/') else {
        respond(stream, "404 Not Found", "text/plain", b"ekstensi?");
        return;
    };
    let (profile, record) = {
        let app = shared.app.lock().unwrap();
        (
            app.store.profile_dir.clone(),
            app.store.extensions.iter().find(|e| e.id == id).cloned(),
        )
    };
    let Some(record) = record else {
        respond(
            stream,
            "404 Not Found",
            "text/plain",
            b"ekstensi tidak dikenal",
        );
        return;
    };
    // Re-audit Seno temuan 1 (Critical): jangan pernah join path mentah.
    // Folder ekstensi kanonis wajib di dalam profil kanonis, dan berkas
    // kanonis wajib di dalam folder ekstensi (resolve_inside menolak
    // absolut/double-slash/`..`/symlink keluar). Probe auditor
    // /ext/<id>//etc/hostname kini 403, bukan 200.
    let dir = ext::ext_dir(&profile, &record);
    let inside_profile = match (std::fs::canonicalize(&profile), std::fs::canonicalize(&dir)) {
        (Ok(profile_canon), Ok(dir_canon)) => dir_canon.starts_with(&profile_canon),
        _ => false,
    };
    if !inside_profile {
        respond(stream, "403 Forbidden", "text/plain", b"jalur tidak sah");
        return;
    }
    let full = match ext::resolve_inside(&dir, file) {
        Ok(path) => path,
        Err(403) => {
            respond(stream, "403 Forbidden", "text/plain", b"jalur tidak sah");
            return;
        }
        Err(_) => {
            respond(
                stream,
                "404 Not Found",
                "text/plain",
                b"berkas ekstensi tidak ada",
            );
            return;
        }
    };
    match std::fs::read(&full) {
        Ok(bytes) => {
            let content_type = content_type(file);
            if file.ends_with(".html") {
                let api_base = shared.app.lock().unwrap().api_base.clone();
                // Shim popup hanya menerima token ekstensi ini sendiri.
                let shim = ext::shim_js(
                    &record.id,
                    &api_base,
                    &ext::ext_token_for(ext_secret, &record.id),
                    &record.name,
                    &record.version,
                );
                let html = String::from_utf8_lossy(&bytes).into_owned();
                let injected = if let Some(pos) = html.find("</head>") {
                    format!("{}<script>{}</script>{}", &html[..pos], shim, &html[pos..])
                } else {
                    format!("<script>{shim}</script>{html}")
                };
                respond(stream, "200 OK", content_type, injected.as_bytes());
            } else {
                respond(stream, "200 OK", content_type, &bytes);
            }
        }
        Err(_) => respond(
            stream,
            "404 Not Found",
            "text/plain",
            b"berkas ekstensi tidak ada",
        ),
    }
}

fn content_type(file: &str) -> &'static str {
    if file.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if file.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if file.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if file.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if file.ends_with(".png") {
        "image/png"
    } else if file.ends_with(".svg") {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    }
}

fn dispatch(
    stream: &mut TcpStream,
    shared: &Arc<Shared>,
    path: &str,
    body: &Json,
    scoped_ext: Option<&str>,
    ext_secret: &str,
) {
    let result: Result<Json, String> = (|| {
        // Pertahanan berlapis: token per-ekstensi hanya boleh /api/ext/api
        // untuk id-nya sendiri (otorisasi di handle() adalah gerbang utama).
        if let Some(scoped) = scoped_ext {
            if path != "/api/ext/api" {
                return Err("token ekstensi tidak sah untuk rute ini".into());
            }
            if jsonx::get_str(body, "extId").unwrap_or("") != scoped {
                return Err("token ekstensi tidak sah untuk ekstensi lain".into());
            }
        }
        match path {
            "/api/tab/new" => {
                let url = jsonx::get_str(body, "url");
                let private = jsonx::get_bool(body, "private").unwrap_or(false);
                let id = shared.new_tab(url, private)?;
                Ok(jsonx::obj(vec![("tabId", jsonx::u(id))]))
            }
            "/api/tab/close" => {
                shared.close_tab(jsonx::get_u64(body, "id").unwrap_or(0))?;
                Ok(Json::Null)
            }
            "/api/tab/activate" => {
                shared.activate_tab(jsonx::get_u64(body, "id").unwrap_or(0))?;
                Ok(Json::Null)
            }
            "/api/nav" => {
                let id = jsonx::get_u64(body, "id").unwrap_or_else(|| shared.active_id());
                let url = jsonx::get_str(body, "url").unwrap_or("");
                let final_url = shared.navigate(id, url)?;
                Ok(jsonx::obj(vec![("url", jsonx::s(&final_url))]))
            }
            "/api/back" => {
                shared.history_go(
                    jsonx::get_u64(body, "id").unwrap_or_else(|| shared.active_id()),
                    -1,
                )?;
                Ok(Json::Null)
            }
            "/api/forward" => {
                shared.history_go(
                    jsonx::get_u64(body, "id").unwrap_or_else(|| shared.active_id()),
                    1,
                )?;
                Ok(Json::Null)
            }
            "/api/reload" => {
                shared.reload(jsonx::get_u64(body, "id").unwrap_or_else(|| shared.active_id()))?;
                Ok(Json::Null)
            }
            "/api/stop" => {
                shared.stop(jsonx::get_u64(body, "id").unwrap_or_else(|| shared.active_id()))?;
                Ok(Json::Null)
            }
            "/api/input" => {
                shared.input(body)?;
                Ok(Json::Null)
            }
            "/api/viewport" => {
                shared.set_viewport(
                    jsonx::get_u64(body, "w").unwrap_or(1280) as u32,
                    jsonx::get_u64(body, "h").unwrap_or(800) as u32,
                );
                Ok(Json::Null)
            }
            "/api/bookmark/add" => {
                let url = jsonx::get_str(body, "url").unwrap_or("").to_string();
                let title = jsonx::get_str(body, "title").unwrap_or("").to_string();
                if url.is_empty() {
                    return Err("url bookmark kosong".into());
                }
                {
                    let mut app = shared.app.lock().unwrap();
                    if !app.store.bookmarks.iter().any(|b| b.url == url) {
                        app.store.bookmarks.push(Bookmark {
                            url,
                            title,
                            added: now_secs(),
                        });
                    }
                    app.store.save();
                }
                shared.push_state();
                Ok(Json::Null)
            }
            "/api/bookmark/remove" => {
                let url = jsonx::get_str(body, "url").unwrap_or("");
                {
                    let mut app = shared.app.lock().unwrap();
                    app.store.bookmarks.retain(|b| b.url != url);
                    app.store.save();
                }
                shared.push_state();
                Ok(Json::Null)
            }
            "/api/history/clear" => {
                {
                    let mut app = shared.app.lock().unwrap();
                    app.store.history.clear();
                    app.store.save();
                }
                shared.push_state();
                Ok(Json::Null)
            }
            "/api/settings" => {
                {
                    let mut app = shared.app.lock().unwrap();
                    let s = &mut app.store.settings;
                    if let Some(v) = jsonx::get_str(body, "homepage") {
                        s.homepage = v.into();
                    }
                    if let Some(v) = jsonx::get_str(body, "search_url") {
                        if v.contains("%s") {
                            s.search_url = v.into();
                        }
                    }
                    if let Some(v) = jsonx::get_str(body, "download_dir") {
                        if !v.is_empty() {
                            s.download_dir = v.into();
                            let _ = std::fs::create_dir_all(v);
                        }
                    }
                    if let Some(v) = jsonx::get_bool(body, "shield_enabled") {
                        s.shield_enabled = v;
                    }
                    if let Some(v) = jsonx::get_bool(body, "shield_aggressive") {
                        s.shield_aggressive = v;
                    }
                    if let Some(v) = jsonx::get_bool(body, "https_upgrade") {
                        s.https_upgrade = v;
                    }
                    if let Some(v) = jsonx::get_bool(body, "block_third_party_cookies") {
                        s.block_third_party_cookies = v;
                    }
                    if let Some(v) = jsonx::get_bool(body, "show_bookmark_bar") {
                        s.show_bookmark_bar = v;
                    }
                    if let Some(v) = jsonx::get_bool(body, "restore_tabs") {
                        s.restore_tabs = v;
                    }
                    if let Some(v) = jsonx::get_str(body, "wallpaper") {
                        if matches!(v, "senja" | "malam" | "fajar") {
                            s.wallpaper = v.into();
                        }
                    }
                    app.store.save();
                }
                shared.push_state();
                Ok(Json::Null)
            }
            "/api/shield/site" => {
                let host = jsonx::get_str(body, "host").unwrap_or("").to_string();
                let enabled = jsonx::get_bool(body, "enabled").unwrap_or(true);
                if host.is_empty() {
                    return Err("host kosong".into());
                }
                {
                    let mut app = shared.app.lock().unwrap();
                    app.store.set_site_shield(&host, enabled);
                    app.store.save();
                }
                shared.push_state();
                Ok(Json::Null)
            }
            "/api/ext/install" => {
                let path = jsonx::get_str(body, "path").unwrap_or("");
                if path.is_empty() {
                    return Err("path folder ekstensi kosong".into());
                }
                shared.install_extension(path)
            }
            "/api/ext/remove" => {
                shared.remove_extension(jsonx::get_str(body, "id").unwrap_or(""))?;
                Ok(Json::Null)
            }
            "/api/ext/toggle" => {
                shared.toggle_extension(
                    jsonx::get_str(body, "id").unwrap_or(""),
                    jsonx::get_bool(body, "enabled").unwrap_or(true),
                )?;
                Ok(Json::Null)
            }
            "/api/ext/api" => {
                let ext_id = jsonx::get_str(body, "extId").unwrap_or("");
                let method = jsonx::get_str(body, "method").unwrap_or("");
                let args = body.get("args").cloned().unwrap_or(Json::Null);
                shared.ext_api(ext_id, method, &args)
            }
            "/api/ext/popup-token" => {
                // Hanya token sesi penuh (scoped ditolak di atas): UI shell
                // meminta token per-ekstensi untuk URL iframe popup, agar
                // token sesi penuh tidak ikut masuk konteks popup.
                let id = jsonx::get_str(body, "id").unwrap_or("");
                let known = shared
                    .app
                    .lock()
                    .unwrap()
                    .store
                    .extensions
                    .iter()
                    .any(|e| e.id == id);
                if !known {
                    return Err("ekstensi tidak dikenal".into());
                }
                Ok(jsonx::obj(vec![(
                    "token",
                    jsonx::s(&ext::ext_token_for(ext_secret, id)),
                )]))
            }
            "/api/tab/eval" => {
                // API uji/diagnostik lokal (token sesi wajib): evaluasi JS di tab.
                let id = jsonx::get_u64(body, "id").unwrap_or_else(|| shared.active_id());
                let expr = jsonx::get_str(body, "expression").unwrap_or("");
                shared.evaluate(id, expr)
            }
            "/api/download/cancel" => {
                let guid = jsonx::get_str(body, "guid").unwrap_or("");
                shared.cdp.notify(
                    None,
                    "Browser.cancelDownload",
                    jsonx::obj(vec![("guid", jsonx::s(guid))]),
                );
                Ok(Json::Null)
            }
            "/api/quit" => {
                shared.app.lock().unwrap().quit = true;
                Ok(Json::Null)
            }
            other => Err(format!("rute tidak dikenal: {other}")),
        }
    })();
    match result {
        Ok(value) => ok(stream, value),
        Err(message) => err(stream, &message),
    }
}

pub fn url_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
