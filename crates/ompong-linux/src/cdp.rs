//! Klien CDP (Chrome DevTools Protocol) lewat `--remote-debugging-pipe`:
//! pesan JSON dipisah byte NUL, perintah ditulis ke fd 3 mesin, balasan dan
//! event dibaca dari fd 4 mesin. Tanpa websocket, tanpa dependensi luar.
//!
//! Catatan jujur mesin: ini shell berbasis Chromium yang tersedia di sistem
//! (chromium/google-chrome/brave/chrome-headless-shell), bukan CEF dan bukan
//! WebKitGTK. Ekstensi Chrome asli tidak dimuat mesin headless-shell; subset
//! ekstensi dijalankan runtime Ompong sendiri (lihat ext.rs).

use crate::jsonx;
use ompong_core::json::{parse, Json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::io::FromRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

extern "C" {
    fn dup2(oldfd: i32, newfd: i32) -> i32;
    fn pipe(fds: *mut i32) -> i32;
    fn fcntl(fd: i32, cmd: i32, arg: i32) -> i32;
}
const F_SETFD: i32 = 2;

pub struct Cdp {
    writer: Mutex<std::fs::File>,
    next_id: AtomicU64,
    pending: Arc<Mutex<HashMap<u64, mpsc::Sender<Json>>>>,
    pub child: Mutex<Option<Child>>,
    pub engine_path: String,
}

pub struct EngineSpec {
    pub path: String,
    pub user_data_dir: String,
    pub download_dir: String,
    pub no_sandbox: bool,
    pub headless: bool,
}

impl Cdp {
    /// Jalankan mesin dan kembalikan klien + penerima event CDP.
    pub fn launch(spec: &EngineSpec) -> Result<(Arc<Cdp>, mpsc::Receiver<Json>), String> {
        // cmd: shell -> mesin (fd 3 mesin); evt: mesin (fd 4) -> shell.
        let (cmd_r, cmd_w) = make_pipe()?;
        let (evt_r, evt_w) = make_pipe()?;
        let mut cmd = Command::new(&spec.path);
        cmd.arg("--remote-debugging-pipe")
            .arg("--disable-dev-shm-usage")
            .arg("--disable-gpu")
            .arg("--mute-audio")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-extensions")
            .arg("--disable-background-networking")
            .arg("--window-size=1280,800")
            .arg(format!("--user-data-dir={}", spec.user_data_dir))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if spec.no_sandbox {
            cmd.arg("--no-sandbox");
        }
        // Proxy opsional dari $OMPONG_PROXY (mis. 127.0.0.1:3128 atau
        // http://proxy.kantor:8080). Kredensial TIDAK diterima di sini agar
        // tidak bocor lewat cmdline mesin; proxy terautentikasi ditangani
        // forwarder lokal di depan Ompong.
        if let Ok(proxy) = std::env::var("OMPONG_PROXY") {
            let proxy = proxy.trim();
            if !proxy.is_empty() {
                if !valid_proxy(proxy) {
                    return Err(
                        "OMPONG_PROXY tidak valid (pakai host:port atau skema://host:port, tanpa kredensial)"
                            .to_string(),
                    );
                }
                cmd.arg(format!("--proxy-server={proxy}"));
                if let Ok(no_proxy) =
                    std::env::var("NO_PROXY").or_else(|_| std::env::var("no_proxy"))
                {
                    let bypass = no_proxy.replace(',', ";");
                    if !bypass.trim().is_empty() {
                        cmd.arg(format!("--proxy-bypass-list={bypass}"));
                    }
                }
            }
        }
        if spec.headless {
            // chrome-headless-shell sudah headless; chromium biasa butuh flag.
            cmd.arg("--headless=new");
        }
        // URL awal terakhir: switch sesudah argumen posisional bisa diabaikan
        // mesin (terbukti pada --proxy-server).
        cmd.arg("about:blank");
        let _ = &spec.download_dir;
        unsafe {
            cmd.pre_exec(move || {
                // Pindah dulu ke fd tinggi: fd pipa bisa saja sudah 3/4 dan
                // dup2(x,x) tidak membersihkan CLOEXEC, serta dup2 ke 4 bisa
                // menimpa ujung pipa perintah sebelum dipakai.
                let hi_r = fcntl(cmd_r, 0 /* F_DUPFD */, 16);
                let hi_w = fcntl(evt_w, 0 /* F_DUPFD */, 17);
                if hi_r < 0 || hi_w < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // dup2 membersihkan CLOEXEC pada fd tujuan (3 dan 4).
                if dup2(hi_r, 3) < 0 || dup2(hi_w, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("gagal menjalankan mesin {}: {e}", spec.path))?;
        unsafe {
            libc_close(cmd_r);
            libc_close(evt_w);
        }
        let writer = unsafe { std::fs::File::from_raw_fd(cmd_w) };
        let mut reader = unsafe { std::fs::File::from_raw_fd(evt_r) };
        let pending: Arc<Mutex<HashMap<u64, mpsc::Sender<Json>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let (event_tx, event_rx) = mpsc::channel::<Json>();
        let pending_reader = Arc::clone(&pending);
        std::thread::spawn(move || {
            let mut buf: Vec<u8> = Vec::with_capacity(64 * 1024);
            let mut chunk = [0u8; 64 * 1024];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        buf.extend_from_slice(&chunk[..read]);
                        while let Some(pos) = buf.iter().position(|&x| x == 0) {
                            let raw: Vec<u8> = buf.drain(..=pos).collect();
                            let text = String::from_utf8_lossy(&raw[..raw.len() - 1]);
                            if text.trim().is_empty() {
                                continue;
                            }
                            if let Ok(msg) = parse(&text) {
                                if let Some(id) = msg.get("id").and_then(Json::as_u64) {
                                    let tx = pending_reader.lock().unwrap().remove(&id);
                                    if let Some(tx) = tx {
                                        let _ = tx.send(msg);
                                        continue;
                                    }
                                }
                                let _ = event_tx.send(msg);
                            }
                        }
                    }
                }
            }
        });
        Ok((
            Arc::new(Cdp {
                writer: Mutex::new(writer),
                next_id: AtomicU64::new(1),
                pending,
                child: Mutex::new(Some(child)),
                engine_path: spec.path.clone(),
            }),
            event_rx,
        ))
    }

    fn send_raw(&self, msg: &Json) -> Result<(), String> {
        let mut text = jsonx::to_string(msg);
        text.push('\0');
        let mut w = self.writer.lock().unwrap();
        w.write_all(text.as_bytes())
            .and_then(|_| w.flush())
            .map_err(|e| format!("tulis CDP gagal: {e}"))
    }

    /// Kirim perintah tanpa menunggu balasan (untuk Fetch.failRequest dsb).
    pub fn notify(&self, session: Option<&str>, method: &str, params: Json) {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let mut pairs = vec![
            ("id", jsonx::u(id)),
            ("method", jsonx::s(method)),
            ("params", params),
        ];
        if let Some(sid) = session {
            pairs.push(("sessionId", jsonx::s(sid)));
        }
        let _ = self.send_raw(&jsonx::obj(pairs));
    }

    /// Kirim perintah dan tunggu balasan (maks `timeout`).
    pub fn call(
        &self,
        session: Option<&str>,
        method: &str,
        params: Json,
        timeout: Duration,
    ) -> Result<Json, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().unwrap().insert(id, tx);
        let mut pairs = vec![
            ("id", jsonx::u(id)),
            ("method", jsonx::s(method)),
            ("params", params),
        ];
        if let Some(sid) = session {
            pairs.push(("sessionId", jsonx::s(sid)));
        }
        if let Err(e) = self.send_raw(&jsonx::obj(pairs)) {
            self.pending.lock().unwrap().remove(&id);
            return Err(e);
        }
        match rx.recv_timeout(timeout) {
            Ok(msg) => {
                if let Some(err) = msg.get("error") {
                    let message = jsonx::get_str(err, "message").unwrap_or("error CDP");
                    Err(format!("{method}: {message}"))
                } else {
                    Ok(msg.get("result").cloned().unwrap_or(Json::Null))
                }
            }
            Err(_) => {
                self.pending.lock().unwrap().remove(&id);
                Err(format!("{method}: timeout"))
            }
        }
    }

    pub fn engine_pid(&self) -> Option<u32> {
        self.child.lock().unwrap().as_ref().map(|c| c.id())
    }

    pub fn shutdown(&self) {
        let _ = self.call(
            None,
            "Browser.close",
            jsonx::obj(vec![]),
            Duration::from_secs(3),
        );
        if let Some(mut child) = self.child.lock().unwrap().take() {
            for _ in 0..30 {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn make_pipe() -> Result<(i32, i32), String> {
    let mut fds = [0i32; 2];
    let rc = unsafe { pipe(fds.as_mut_ptr()) };
    if rc != 0 {
        return Err(format!("pipe gagal: {}", std::io::Error::last_os_error()));
    }
    // CLOEXEC di sisi shell; dup2 di pre_exec membersihkannya untuk fd 3/4.
    unsafe {
        fcntl(fds[0], F_SETFD, 1);
        fcntl(fds[1], F_SETFD, 1);
    }
    Ok((fds[0], fds[1]))
}

unsafe fn libc_close(fd: i32) {
    extern "C" {
        fn close(fd: i32) -> i32;
    }
    close(fd);
}

/// Cari mesin Chromium: $OMPONG_CHROMIUM, engine/ di samping biner, PATH,
/// lalu cache Playwright (lingkungan uji). Kembalikan (path, headless_shell).
pub fn discover_engine() -> Option<(String, bool)> {
    if let Ok(p) = std::env::var("OMPONG_CHROMIUM") {
        if std::path::Path::new(&p).exists() {
            let shell = p.contains("headless");
            return Some((p, shell));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in [
                "engine/chrome",
                "engine/chromium",
                "engine/chrome-headless-shell",
            ] {
                let cand = dir.join(name);
                if cand.exists() {
                    return Some((
                        cand.to_string_lossy().into_owned(),
                        name.contains("headless"),
                    ));
                }
            }
        }
    }
    for name in [
        "chromium",
        "chromium-browser",
        "google-chrome",
        "google-chrome-stable",
        "brave-browser",
        "brave",
    ] {
        if let Some(p) = which(name) {
            return Some((p, false));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let cache = std::path::Path::new(&home).join(".cache/ms-playwright");
        if let Ok(entries) = std::fs::read_dir(&cache) {
            let mut cands: Vec<String> = entries
                .flatten()
                .filter_map(|e| {
                    let p = e
                        .path()
                        .join("chrome-headless-shell-linux64/chrome-headless-shell");
                    if p.exists() {
                        Some(p.to_string_lossy().into_owned())
                    } else {
                        None
                    }
                })
                .collect();
            cands.sort();
            if let Some(p) = cands.pop() {
                return Some((p, true));
            }
        }
    }
    None
}

fn which(name: &str) -> Option<String> {
    let path = std::env::var("PATH").ok()?;
    for dir in path.split(':') {
        let cand = std::path::Path::new(dir).join(name);
        if cand.is_file() {
            return Some(cand.to_string_lossy().into_owned());
        }
    }
    None
}

/// RSS (KB) satu proses dari /proc/<pid>/status.
pub fn own_rss_kb(pid: u32) -> u64 {
    if let Ok(status) = std::fs::read_to_string(format!("/proc/{pid}/status")) {
        for line in status.lines() {
            if let Some(v) = line.strip_prefix("VmRSS:") {
                return v.trim().trim_end_matches("kB").trim().parse().unwrap_or(0);
            }
        }
    }
    0
}

/// Memori (KB) seluruh pohon proses dari pid akar: PSS dari smaps_rollup
/// (halaman bersama dibagi rata, tidak dihitung ganda seperti jumlah RSS);
/// fallback RSS bila smaps tidak terbaca.
pub fn tree_rss_kb(root: u32) -> u64 {
    let mut ppid: HashMap<u32, u32> = HashMap::new();
    let mut rss: HashMap<u32, u64> = HashMap::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(pid) = name.parse::<u32>() else {
                continue;
            };
            if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
                // field ppid setelah comm dalam kurung
                if let Some(close) = stat.rfind(')') {
                    let rest: Vec<&str> = stat[close + 2..].split_whitespace().collect();
                    if rest.len() > 1 {
                        if let Ok(pp) = rest[1].parse::<u32>() {
                            ppid.insert(pid, pp);
                        }
                    }
                }
            }
            let mut pss = None;
            if let Ok(rollup) = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) {
                for line in rollup.lines() {
                    if let Some(v) = line.strip_prefix("Pss:") {
                        pss = v.trim().trim_end_matches("kB").trim().parse::<u64>().ok();
                    }
                }
            }
            if let Some(kb) = pss {
                rss.insert(pid, kb);
            } else if let Ok(status) = std::fs::read_to_string(format!("/proc/{pid}/status")) {
                for line in status.lines() {
                    if let Some(v) = line.strip_prefix("VmRSS:") {
                        let kb: u64 = v.trim().trim_end_matches("kB").trim().parse().unwrap_or(0);
                        rss.insert(pid, kb);
                    }
                }
            }
        }
    }
    let mut total = 0u64;
    let mut stack = vec![root];
    let mut seen = std::collections::HashSet::new();
    while let Some(pid) = stack.pop() {
        if !seen.insert(pid) {
            continue;
        }
        total += rss.get(&pid).copied().unwrap_or(0);
        for (child, parent) in &ppid {
            if *parent == pid {
                stack.push(*child);
            }
        }
    }
    total
}

/// Validasi nilai OMPONG_PROXY: [skema://]host:port, tanpa kredensial/spasi.
fn valid_proxy(value: &str) -> bool {
    if value.chars().any(char::is_whitespace) || value.contains('@') {
        return false;
    }
    let host_port = match value.split_once("://") {
        Some((scheme, rest)) => {
            if !matches!(scheme, "http" | "https" | "socks5" | "socks4") {
                return false;
            }
            rest
        }
        None => value,
    };
    let Some((host, port)) = host_port.rsplit_once(':') else {
        return false;
    };
    !host.is_empty() && !host.contains('/') && port.parse::<u16>().map(|p| p > 0).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::valid_proxy;

    #[test]
    fn proxy_valid_tanpa_kredensial() {
        assert!(valid_proxy("127.0.0.1:3128"));
        assert!(valid_proxy("http://proxy.kantor:8080"));
        assert!(valid_proxy("socks5://127.0.0.1:1080"));
        assert!(!valid_proxy("http://user:rahasia@proxy:8080"));
        assert!(!valid_proxy("proxy-tanpa-port"));
        assert!(!valid_proxy("127.0.0.1:0"));
        assert!(!valid_proxy("127.0.0.1:99999"));
        assert!(!valid_proxy("ftp://127.0.0.1:21"));
        assert!(!valid_proxy("127.0.0.1:3128 --no-sandbox"));
    }
}
