#!/usr/bin/env python3
"""E2E shell Linux Ompong: fixture lokal + API shell, tanpa jaringan luar.

Menjalankan biner ompong dengan profil sementara, server fixture 127.0.0.1,
lalu memeriksa: beranda/state, navigasi, back/forward/reload, klik+ketik
input CDP, Shield (blokir iklan/pelacak, kosmetik, toggle per situs),
bookmark, riwayat, pengaturan, tab privat (tidak tercatat), unduhan,
ekstensi unpacked (content script, badge, storage, popup, pesan, toggle,
hapus), keamanan ekstensi (traversal /ext/ + token per-ekstensi, regresi
re-audit Seno temuan 1-2; isolated world: script halaman mencoba membaca
token/__ompongBootstrap/__ompongDeliver/chrome.storage dari main world
dan harus tidak menemukannya sementara content script tetap bekerja),
normalisasi alamat/pencarian/HTTPS,
persistensi restart, dan penolakan tanpa token. Keluar 0 bila semua lulus.

Pakai: e2e.py [path-biner-ompong]   (default target/release/ompong)
"""
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..", ".."))
BINARY = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target/release/ompong")
FIXTURE_EXT = os.path.join(os.path.dirname(__file__), "fixture-ext")

RESULTS = []


def raw_request(base, method, path, token=None, body=None):
    """HTTP mentah agar path uji (mis. double-slash) tidak dinormalisasi klien."""
    host, port = base.split("://")[1].split(":")
    payload = json.dumps(body).encode() if body is not None else b""
    lines = [f"{method} {path} HTTP/1.1", f"Host: {host}:{port}",
             "Connection: close"]
    if token:
        lines.append(f"X-Ompong-Token: {token}")
    if body is not None:
        lines += ["Content-Type: application/json",
                  f"Content-Length: {len(payload)}"]
    with socket.create_connection((host, int(port)), timeout=10) as sock:
        sock.sendall(("\r\n".join(lines) + "\r\n\r\n").encode() + payload)
        data = b""
        while True:
            chunk = sock.recv(65536)
            if not chunk:
                break
            data += chunk
    head, _, resp_body = data.partition(b"\r\n\r\n")
    return int(head.split()[1]), resp_body.decode("utf-8", "replace")


def check(name, cond, detail=""):
    RESULTS.append((name, bool(cond), detail))
    print(("LULUS " if cond else "GAGAL ") + name + (f" — {detail}" if detail and not cond else ""))


PAGE1 = """<!doctype html><html lang="id"><head><title>Halaman Satu</title></head>
<body style="font-family:sans-serif;background:#f4f2fa;color:#171423;padding:40px">
<h1>Halaman Satu</h1>
<p>Fixture uji Ompong Shield dan navigasi.</p>
<a id="ke-dua" href="/halaman2" style="font-size:20px">Ke halaman dua</a>
<p><input id="kotak" placeholder="ketik di sini"></p>
<p><a id="unduh" href="/berkas.txt" download>Unduh berkas.txt</a></p>
<div class="mgid" id="kosmetik">IKLAN KOSMETIK</div>
<div id="probe-isolated"></div>
<script>
// Halaman jahat mencoba mencuri milik ekstensi dari main world-nya
// sendiri; hasil ditulis ke DOM agar E2E bisa membacanya. Di isolated
// world yang benar semua ini harus undefined/false/null.
window.__probeCoba = function () {
  var r = {
    bootstrap: typeof window.__ompongBootstrap,
    deliver: typeof window.__ompongDeliver,
    shim: typeof window.__ompongShim,
    listeners: typeof window.__ompongExtListeners,
    uji: typeof window.__ompongUji,
    chromeStorage: !!(window.chrome && window.chrome.storage),
    runtimeId: (window.chrome && window.chrome.runtime &&
                window.chrome.runtime.id) || null
  };
  var el = document.getElementById('probe-isolated');
  if (el) el.textContent = JSON.stringify(r);
  return r;
};
window.addEventListener('load', function () {
  setTimeout(window.__probeCoba, 600);
});
</script>
<img src="/ok.png" id="okimg" alt="ok">
<script src="https://doubleclick.net/iklan.js"></script>
<script src="https://www.google-analytics.com/analytics.js"></script>
<img src="https://connect.facebook.net/pixel.gif" alt="">
</body></html>"""

PAGE2 = """<!doctype html><html lang="id"><head><title>Halaman Dua</title></head>
<body style="font-family:sans-serif;padding:40px"><h1>Halaman Dua</h1>
<a href="/halaman1">Kembali ke satu</a></body></html>"""

PNG_1PX = bytes.fromhex(
    "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c489"
    "0000000a49444154789c63000100000500010d0a2db40000000049454e44ae426082")


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        routes = {
            "/halaman1": (PAGE1.encode(), "text/html; charset=utf-8"),
            "/halaman2": (PAGE2.encode(), "text/html; charset=utf-8"),
            "/privat-rahasia": (b"<!doctype html><title>Privat</title><h1>Privat</h1>",
                                 "text/html; charset=utf-8"),
            "/ok.png": (PNG_1PX, "image/png"),
            "/berkas.txt": (b"isi berkas unduhan ompong\n", "text/plain"),
        }
        body, ctype = routes.get(self.path, (b"tidak ada", "text/plain"))
        self.send_response(200 if self.path in routes else 404)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        if self.path == "/berkas.txt":
            self.send_header("Content-Disposition", 'attachment; filename="berkas.txt"')
        self.end_headers()
        self.wfile.write(body)


class Shell:
    def __init__(self, profile):
        self.profile = profile
        self.proc = subprocess.Popen(
            [BINARY, "--profile", profile, "--no-sandbox"],
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        self.base = None
        self.token = None
        deadline = time.time() + 30
        while time.time() < deadline:
            line = self.proc.stdout.readline()
            if not line:
                break
            if line.startswith("OMPONG_URL="):
                url = line.strip().split("=", 1)[1]
                self.base, _, query = url.partition("/?t=")
                self.token = query
                break
        if not self.base:
            raise SystemExit("shell tidak mencetak OMPONG_URL")
        threading.Thread(target=self._drain, daemon=True).start()

    def _drain(self):
        for _ in self.proc.stdout:
            pass

    def api(self, path, body=None):
        req = urllib.request.Request(
            self.base + path,
            data=json.dumps(body or {}).encode(),
            headers={"Content-Type": "application/json",
                     "X-Ompong-Token": self.token},
            method="POST")
        with urllib.request.urlopen(req, timeout=30) as r:
            j = json.load(r)
        if not j.get("ok"):
            raise RuntimeError(f"{path}: {j.get('error')}")
        return j["result"]

    def state(self):
        req = urllib.request.Request(
            self.base + "/api/state", headers={"X-Ompong-Token": self.token})
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.load(r)["result"]

    def wait_state(self, pred, timeout=20, what="state"):
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            last = self.state()
            if pred(last):
                return last
            time.sleep(0.3)
        raise TimeoutError(f"timeout menunggu {what}; state terakhir: {json.dumps(last)[:600]}")

    def evaluate(self, expr):
        return self.api("/api/tab/eval", {"expression": expr})

    def quit(self):
        try:
            self.api("/api/quit", {})
        except Exception:
            pass
        try:
            self.proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            self.proc.kill()


def active(state):
    return next(t for t in state["tabs"] if t["id"] == state["activeId"])


def main():
    fixture = ThreadingHTTPServer(("127.0.0.1", 0), Fixture)
    threading.Thread(target=fixture.serve_forever, daemon=True).start()
    fbase = f"http://127.0.0.1:{fixture.server_address[1]}"
    profile = tempfile.mkdtemp(prefix="ompong-e2e-")
    print(f"fixture {fbase} profil {profile} biner {BINARY}")
    shell = Shell(profile)
    try:
        run(shell, fbase, profile)
    finally:
        shell.quit()
    # Restart: persistensi profil.
    shell2 = Shell(profile)
    try:
        st = shell2.state()
        check("restart: bookmark persisten",
              any(b["url"] == fbase + "/halaman1" for b in st["bookmarks"]))
        check("restart: riwayat persisten",
              any(h["url"] == fbase + "/halaman2" for h in st["history"]))
        check("restart: pengaturan persisten (mode agresif)",
              st["settings"]["shield_aggressive"] is True)
        check("restart: ekstensi persisten",
              any(e["name"] == "Ompong Uji" for e in st["extensions"]),
              json.dumps(st["extensions"])[:300])
        check("restart: wallpaper persisten",
              st["settings"].get("wallpaper") == "fajar",
              json.dumps(st["settings"]))
        check("restart: unduhan tercatat",
              any(d["filename"] == "berkas.txt" and d["state"] == "completed"
                  for d in st["downloads"]))
    finally:
        shell2.quit()
        fixture.shutdown()
        shutil.rmtree(profile, ignore_errors=True)
    failed = [r for r in RESULTS if not r[1]]
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} lulus")
    if failed:
        for name, _, detail in failed:
            print("GAGAL:", name, detail)
        return 1
    return 0


def run(shell, fbase, profile):
    st = shell.state()
    check("state awal: tab beranda", active(st)["url"] == "ompong://home", json.dumps(st["tabs"]))
    check("mesin terdeteksi", "Chrome" in st["engine"]["product"], st["engine"]["product"])
    check("aturan Shield tertanam", st["shield"]["ruleCounts"]["network"] > 100
          and st["shield"]["ruleCounts"]["cosmetic"] > 0
          and st["shield"]["ruleCounts"]["scriptlet"] > 0,
          json.dumps(st["shield"]["ruleCounts"]))
    check("memori terukur > 0", st["memory"]["totalKb"] > 0, json.dumps(st["memory"]))

    # Beranda mockup v2 + bookmark awal profil baru.
    check("bookmark awal mockup v2",
          [b["title"] for b in st["bookmarks"]] ==
          ["YouTube", "Google", "Wikipedia", "Drive", "GitHub"],
          json.dumps(st["bookmarks"]))
    with urllib.request.urlopen(shell.base + "/?t=" + shell.token, timeout=10) as r:
        ui = r.read().decode("utf-8", "replace")
    check("UI beranda: wallpaper + pill privat/wallpaper + placeholder cari",
          'id="wallpaper"' in ui and "Tab privat" in ui and ">Wallpaper<" in ui
          and 'placeholder="Cari di web atau ketik alamat"' in ui
          and 'toLocaleDateString("id-ID"' in ui)
    check("UI beranda: tanpa teks debug/label chrome non-mockup",
          'id="homenote"' not in ui and 'id="tabcount"' not in ui
          and 'class="brand"' not in ui)
    shell.api("/api/settings", {"wallpaper": "malam"})
    check("wallpaper diubah", shell.state()["settings"].get("wallpaper") == "malam")
    shell.api("/api/settings", {"wallpaper": "tidak-valid"})
    check("wallpaper tidak valid ditolak",
          shell.state()["settings"].get("wallpaper") == "malam")
    shell.api("/api/settings", {"wallpaper": "fajar"})

    # Tanpa token ditolak.
    try:
        urllib.request.urlopen(shell.base + "/api/state", timeout=5)
        check("tanpa token ditolak 403", False)
    except urllib.error.HTTPError as e:
        check("tanpa token ditolak 403", e.code == 403, str(e.code))

    # Navigasi + Shield.
    shell.api("/api/nav", {"url": fbase + "/halaman1"})
    st = shell.wait_state(lambda s: active(s)["title"] == "Halaman Satu"
                          and s["shield"]["stats"]["total"] >= 3,
                          what="halaman1 + blokir shield")
    check("navigasi halaman1 judul+url", active(st)["url"] == fbase + "/halaman1")
    blocked_urls = [b["url"] for b in st["shield"]["blocked"]]
    check("Shield blokir doubleclick (ads)",
          any("doubleclick.net" in u for u in blocked_urls), str(blocked_urls))
    check("Shield blokir google-analytics (trackers)",
          any("google-analytics.com" in u for u in blocked_urls), str(blocked_urls))
    check("Shield blokir facebook pixel (social)",
          any("connect.facebook.net" in u for u in blocked_urls), str(blocked_urls))
    cats = {b["category"] for b in st["shield"]["blocked"]}
    check("kategori Shield tercatat", {"ads", "trackers", "social"} <= cats, str(cats))
    check("riwayat tercatat", any(h["url"] == fbase + "/halaman1" for h in st["history"]))
    ok_img = shell.evaluate(
        "(()=>{const i=document.getElementById('okimg');return i.complete&&i.naturalWidth>0})()")
    check("sumber daya sah dimuat (ok.png)", ok_img is True, str(ok_img))
    cosmetic = shell.evaluate(
        "getComputedStyle(document.getElementById('kosmetik')).display")
    check("kosmetik Shield menyembunyikan .mgid", cosmetic == "none", str(cosmetic))

    # Ketik ke input halaman lewat input CDP.
    shell.evaluate("document.getElementById('kotak').focus()")
    shell.api("/api/input", {"kind": "text", "text": "halo ompong"})
    time.sleep(0.4)
    val = shell.evaluate("document.getElementById('kotak').value")
    check("input teks diteruskan ke halaman", val == "halo ompong", str(val))

    # Klik tautan lewat input mouse CDP.
    rect = shell.evaluate(
        "(()=>{const r=document.getElementById('ke-dua').getBoundingClientRect();"
        "return JSON.stringify({x:r.left+r.width/2,y:r.top+r.height/2})})()")
    pos = json.loads(rect)
    for typ in ("mousePressed", "mouseReleased"):
        shell.api("/api/input", {"kind": "mouse", "type": typ, "x": pos["x"],
                                 "y": pos["y"], "button": "left", "clickCount": 1})
    st = shell.wait_state(lambda s: active(s)["url"] == fbase + "/halaman2"
                          and active(s)["title"] == "Halaman Dua", what="klik ke halaman2")
    check("klik tautan navigasi", True)
    check("canBack setelah navigasi", active(st)["canBack"] is True)

    shell.api("/api/back", {})
    shell.wait_state(lambda s: active(s)["url"] == fbase + "/halaman1", what="back")
    check("back bekerja", True)
    shell.api("/api/forward", {})
    shell.wait_state(lambda s: active(s)["url"] == fbase + "/halaman2", what="forward")
    check("forward bekerja", True)
    shell.api("/api/reload", {})
    shell.wait_state(lambda s: active(s)["title"] == "Halaman Dua" and not active(s)["loading"],
                     what="reload")
    check("reload bekerja", True)

    # Bookmark + pengaturan.
    shell.api("/api/bookmark/add", {"url": fbase + "/halaman1", "title": "Halaman Satu"})
    st = shell.state()
    check("bookmark ditambah", any(b["url"] == fbase + "/halaman1" for b in st["bookmarks"]))
    shell.api("/api/settings", {"shield_aggressive": True})
    check("pengaturan diubah", shell.state()["settings"]["shield_aggressive"] is True)

    # Tab baru + tutup.
    before = len(shell.state()["tabs"])
    new = shell.api("/api/tab/new", {"url": fbase + "/halaman2"})
    st = shell.wait_state(lambda s: len(s["tabs"]) == before + 1
                          and active(s)["url"] == fbase + "/halaman2", what="tab baru")
    check("tab baru aktif", active(st)["id"] == new["tabId"])
    shell.api("/api/tab/close", {"id": new["tabId"]})
    st = shell.state()
    check("tab ditutup", len(st["tabs"]) == before)

    # Tab privat tidak masuk riwayat.
    priv = shell.api("/api/tab/new", {"url": fbase + "/privat-rahasia", "private": True})
    st = shell.wait_state(lambda s: active(s)["url"] == fbase + "/privat-rahasia"
                          and active(s)["title"] == "Privat", what="tab privat")
    check("tab privat terbuka", active(st)["private"] is True)
    check("tab privat tidak masuk riwayat",
          not any("privat-rahasia" in h["url"] for h in st["history"]))
    shell.api("/api/tab/close", {"id": priv["tabId"]})

    # Unduhan.
    shell.api("/api/nav", {"url": fbase + "/halaman1"})
    shell.wait_state(lambda s: active(s)["title"] == "Halaman Satu", what="kembali halaman1")
    shell.evaluate("document.getElementById('unduh').click()")
    st = shell.wait_state(
        lambda s: any(d["filename"] == "berkas.txt" and d["state"] == "completed"
                      for d in s["downloads"]), timeout=25, what="unduhan selesai")
    dl = next(d for d in st["downloads"] if d["filename"] == "berkas.txt")
    content = open(dl["path"]).read() if os.path.exists(dl["path"]) else ""
    check("unduhan selesai + isi benar", content == "isi berkas unduhan ompong\n",
          f"{dl['path']} isi={content!r}")

    # Ekstensi unpacked.
    ext = shell.api("/api/ext/install", {"path": FIXTURE_EXT})
    check("ekstensi terpasang", ext["name"] == "Ompong Uji" and ext["version"] == "1.2.3",
          json.dumps(ext)[:300])
    check("izin ekstensi terbaca", "storage" in ext["permissions"])
    shell.api("/api/nav", {"url": fbase + "/halaman1"})
    shell.wait_state(lambda s: active(s)["title"] == "Halaman Satu", what="halaman1 ekstensi")
    deadline = time.time() + 15
    marker = None
    while time.time() < deadline:
        marker = shell.evaluate(
            "(()=>{const m=document.getElementById('ompong-uji-marker');"
            "return m?m.textContent:null})()")
        if marker:
            break
        time.sleep(0.4)
    check("content script jalan (penanda DOM)", marker == "Ekstensi Ompong Uji aktif",
          str(marker))
    # Isolated world (regresi audit Seno: token tercuri main world).
    # Probe ditulis script halaman sendiri ke DOM; poll sampai terisi.
    deadline = time.time() + 15
    probe = None
    while time.time() < deadline:
        probe_text = shell.evaluate(
            "document.getElementById('probe-isolated').textContent")
        if probe_text:
            probe = json.loads(probe_text)
            break
        time.sleep(0.4)
    check("isolated world: halaman tidak melihat bootstrap/deliver/shim",
          probe is not None
          and probe["bootstrap"] == "undefined"
          and probe["deliver"] == "undefined"
          and probe["shim"] == "undefined"
          and probe["listeners"] == "undefined"
          and probe["uji"] == "undefined",
          json.dumps(probe))
    check("isolated world: halaman tidak melihat chrome.storage/runtime.id",
          probe is not None and probe["chromeStorage"] is False
          and probe["runtimeId"] is None,
          json.dumps(probe))
    # Probe langsung dari main world (evaluate shell = main world),
    # termasuk mencari nilai token ekstensi di DOM/global halaman.
    token_ext = shell.api("/api/ext/popup-token", {"id": ext["id"]})["token"]
    main_probe = json.loads(shell.evaluate(
        "JSON.stringify({bootstrap:typeof window.__ompongBootstrap,"
        "deliver:typeof window.__ompongDeliver,"
        "chromeStorage:!!(window.chrome&&window.chrome.storage),"
        f"tokenDiDom:document.documentElement.outerHTML.includes({json.dumps(token_ext)}),"
        "headerDiDom:document.documentElement.outerHTML.includes('X-Ompong-Token')})"))
    check("isolated world: main world bersih dari token/shim ekstensi",
          main_probe["bootstrap"] == "undefined"
          and main_probe["deliver"] == "undefined"
          and main_probe["chromeStorage"] is False
          and main_probe["tokenDiDom"] is False
          and main_probe["headerDiDom"] is False,
          json.dumps(main_probe))
    st = shell.wait_state(
        lambda s: any(e["badge"] == "7" for e in s["extensions"]), what="badge content")
    check("badge dari content script", True)
    stored = shell.api("/api/ext/api", {"extId": ext["id"], "method": "storage.get",
                                        "args": {"keys": "dariContent"}})
    check("storage.local dari content script", stored.get("dariContent") == "halo-storage",
          json.dumps(stored))
    reply = shell.api("/api/ext/api", {"extId": ext["id"], "method": "runtime.sendMessage",
                                       "args": {"message": {"jenis": "ping"}}})
    check("sendMessage dibalas content script",
          reply and reply.get("jenis") == "pong", json.dumps(reply))
    tabs_q = shell.api("/api/ext/api", {"extId": ext["id"], "method": "tabs.query",
                                        "args": {"query": {"active": True}}})
    check("tabs.query tab aktif", tabs_q and tabs_q[0]["url"] == fbase + "/halaman1",
          json.dumps(tabs_q))

    # Popup ekstensi sebagai halaman di tab baru di atas tab konten
    # (meniru popup iframe UI: tab konten halaman1 tetap ada, pesan
    # popup harus sampai ke content script-nya di isolated world).
    popup_url = f"{shell.base}/ext/{ext['id']}/popup.html?t={shell.token}"
    popup_tab = shell.api("/api/tab/new", {"url": popup_url})
    shell.wait_state(lambda s: active(s)["title"] == "Ompong Uji", what="popup")
    deadline = time.time() + 15
    popup_text = ""
    while time.time() < deadline:
        popup_text = shell.evaluate("document.body.innerText") or ""
        if "halo-storage" in popup_text and "pong" in popup_text:
            break
        time.sleep(0.4)
    check("popup: storage terbaca", "halo-storage" in popup_text, popup_text[:200])
    check("popup: balasan content script tampil", "pong" in popup_text, popup_text[:200])
    st = shell.wait_state(lambda s: any(e["badge"] == "9" for e in s["extensions"]),
                          what="badge popup")
    check("badge dari popup", True)
    shell.api("/api/tab/close", {"id": popup_tab["tabId"]})

    # Keamanan ekstensi (regresi re-audit Seno temuan 1-2): token
    # per-ekstensi A tidak boleh membaca berkas di luar folder A,
    # berkas/storage ekstensi B, atau API shell.
    ext_b_src = tempfile.mkdtemp(prefix="ompong-e2e-extb-")
    shutil.copytree(FIXTURE_EXT, ext_b_src, dirs_exist_ok=True)
    with open(os.path.join(ext_b_src, "manifest.json")) as fh:
        manifest_b = json.load(fh)
    manifest_b["name"] = "Ompong Uji B"
    with open(os.path.join(ext_b_src, "manifest.json"), "w") as fh:
        json.dump(manifest_b, fh)
    ext_b = shell.api("/api/ext/install", {"path": ext_b_src})
    shell.api("/api/ext/api", {"extId": ext_b["id"], "method": "storage.set",
                               "args": {"items": {"rahasiaB": "milik-B"}}})
    token_a = shell.api("/api/ext/popup-token", {"id": ext["id"]})["token"]
    status, _ = raw_request(shell.base, "GET", f"/ext/{ext['id']}/popup.html", token_a)
    check("keamanan: berkas sah ekstensi sendiri 200", status == 200, str(status))
    status, _ = raw_request(shell.base, "GET", f"/ext/{ext['id']}//etc/hostname", token_a)
    check("keamanan: /ext/<id>//etc/hostname ditolak 403", status == 403, str(status))
    status, _ = raw_request(shell.base, "GET",
                            f"/ext/{ext['id']}/a/../../etc/hostname", token_a)
    check("keamanan: traversal a/../../ ditolak 403", status == 403, str(status))
    tautan = os.path.join(profile, "extensions", ext["id"], "tautan-keluar")
    os.symlink("/etc/hostname", tautan)
    status, _ = raw_request(shell.base, "GET", f"/ext/{ext['id']}/tautan-keluar", token_a)
    check("keamanan: symlink keluar folder ditolak 403", status == 403, str(status))
    os.unlink(tautan)
    status, _ = raw_request(shell.base, "GET", f"/ext/{ext_b['id']}/popup.html", token_a)
    check("keamanan: berkas ekstensi lain dgn token A ditolak 403",
          status == 403, str(status))
    status, body = raw_request(
        shell.base, "POST", "/api/ext/api", token_a,
        {"extId": ext_b["id"], "method": "storage.get", "args": {"keys": None}})
    check("keamanan: impersonasi storage ekstensi lain ditolak 403",
          status == 403 and "milik-B" not in body, f"{status} {body[:120]}")
    status, body = raw_request(
        shell.base, "POST", "/api/ext/api", token_a,
        {"extId": ext["id"], "method": "storage.get", "args": {"keys": None}})
    check("keamanan: storage ekstensi sendiri tetap jalan",
          status == 200 and "halo-storage" in body, f"{status} {body[:120]}")
    status, _ = raw_request(shell.base, "POST", "/api/quit", token_a, {})
    check("keamanan: token ekstensi tidak membuka API shell (quit 403)",
          status == 403, str(status))
    status, _ = raw_request(shell.base, "POST", "/api/ext/popup-token", token_a,
                            {"id": ext_b["id"]})
    check("keamanan: token ekstensi tidak bisa mencetak token lain (403)",
          status == 403, str(status))
    shell.api("/api/ext/remove", {"id": ext_b["id"]})
    shutil.rmtree(ext_b_src, ignore_errors=True)

    # Toggle ekstensi mati -> content script tidak jalan.
    shell.api("/api/ext/toggle", {"id": ext["id"], "enabled": False})
    shell.api("/api/nav", {"url": fbase + "/halaman2"})
    shell.wait_state(lambda s: active(s)["title"] == "Halaman Dua", what="halaman2 toggle")
    shell.api("/api/nav", {"url": fbase + "/halaman1"})
    shell.wait_state(lambda s: active(s)["title"] == "Halaman Satu", what="halaman1 toggle")
    time.sleep(1.0)
    marker = shell.evaluate("!!document.getElementById('ompong-uji-marker')")
    check("ekstensi nonaktif: content script tidak jalan", marker is False, str(marker))
    shell.api("/api/ext/toggle", {"id": ext["id"], "enabled": True})

    # Shield per situs mati -> tidak ada blokir; hidup -> blokir lagi.
    shell.api("/api/shield/site", {"host": "127.0.0.1", "enabled": False})
    shell.api("/api/nav", {"url": fbase + "/halaman1"})
    st = shell.wait_state(lambda s: active(s)["title"] == "Halaman Satu"
                          and not active(s)["loading"], what="shield mati")
    time.sleep(1.5)
    st = shell.state()
    check("Shield mati per situs: 0 blokir", st["shield"]["stats"]["total"] == 0,
          json.dumps(st["shield"]["stats"]))
    shell.api("/api/shield/site", {"host": "127.0.0.1", "enabled": True})
    shell.api("/api/nav", {"url": fbase + "/halaman1"})
    shell.wait_state(lambda s: s["shield"]["stats"]["total"] >= 3, what="shield hidup lagi")
    check("Shield hidup lagi: blokir kembali", True)

    # Normalisasi alamat: pencarian, HTTPS upgrade, localhost tetap http.
    res = shell.api("/api/nav", {"url": "kata kunci uji ompong"})
    check("address bar: kata kunci jadi pencarian",
          res["url"].startswith("https://duckduckgo.com/?q=kata%20kunci"),
          res["url"])
    res = shell.api("/api/nav", {"url": "http://example.com/halaman"})
    check("address bar: HTTPS upgrade", res["url"] == "https://example.com/halaman",
          res["url"])
    res = shell.api("/api/nav", {"url": fbase.replace("http://", "") + "/halaman2"})
    check("address bar: localhost tetap http", res["url"] == fbase + "/halaman2", res["url"])
    shell.wait_state(lambda s: active(s)["title"] == "Halaman Dua", what="localhost nav")

    # Halaman internal.
    for page in ("settings", "bookmarks", "history", "downloads", "extensions"):
        shell.api("/api/nav", {"url": f"ompong://{page}"})
        st = shell.state()
        check(f"halaman internal ompong://{page}", active(st)["url"] == f"ompong://{page}")
    shell.api("/api/nav", {"url": "ompong://home"})
    st = shell.state()
    check("kembali beranda", active(st)["url"] == "ompong://home")
    check("judul tab beranda: Tab baru", active(st)["title"] == "Tab baru",
          active(st)["title"])

    # Memori dengan beberapa tab.
    for _ in range(4):
        shell.api("/api/tab/new", {"url": fbase + "/halaman1"})
    shell.wait_state(lambda s: len(s["tabs"]) >= 5, what="5 tab")
    time.sleep(2)
    st = shell.state()
    print(f"memori 5 tab: mesin {st['memory']['engineKb']//1024} MB, "
          f"shell {st['memory']['shellKb']//1024} MB, total {st['memory']['totalKb']//1024} MB")
    check("memori 5 tab terukur", st["memory"]["engineKb"] > 0)


if __name__ == "__main__":
    sys.exit(main())
