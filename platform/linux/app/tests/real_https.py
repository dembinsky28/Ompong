#!/usr/bin/env python3
"""Uji situs HTTPS nyata lewat shell Linux Ompong (butuh jaringan luar).

Terpisah dari e2e.py (fixture lokal tanpa jaringan). Menavigasi shell ke
situs nyata, menunggu judul + selesai memuat, lalu memeriksa lewat API shell:
URL akhir tetap https, judul dokumen, H1, dan statistik Ompong Shield tab
tersebut. Hasil dicetak persis apa adanya; kegagalan jaringan dilaporkan
sebagai GAGAL, bukan disembunyikan. Tidak menguji YouTube/Spotify.

Pakai: real_https.py [path-biner-ompong] [url ...]
Default situs: https://example.com/ dan
https://id.wikipedia.org/wiki/Indonesia
Keluar 0 bila semua situs lulus, 1 bila ada yang gagal.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..", ".."))
BINARY = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target/release/ompong")
SITES = sys.argv[2:] or [
    "https://example.com/",
    "https://id.wikipedia.org/wiki/Indonesia",
]


class Shell:
    def __init__(self, profile):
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
    profile = tempfile.mkdtemp(prefix="ompong-https-")
    print(f"profil {profile} biner {BINARY}")
    shell = Shell(profile)
    failures = 0
    try:
        st = shell.state()
        print(f"mesin: {st['engine']['product']}")
        for url in SITES:
            started = time.time()
            try:
                shell.api("/api/nav", {"url": url})
                deadline = time.time() + 60
                tab = None
                while time.time() < deadline:
                    st = shell.state()
                    tab = active(st)
                    if (tab["url"].startswith("https://") and tab["title"]
                            and not tab["loading"]):
                        break
                    if tab["url"].startswith("chrome-error://") and not tab["loading"]:
                        time.sleep(1)
                        err = shell.api("/api/tab/eval", {"expression":
                            "(document.body?document.body.innerText:'').slice(0,500)"})
                        raise RuntimeError(
                            f"halaman error mesin {tab['url']}: "
                            f"{' '.join(str(err).split())[:300]}")
                    time.sleep(0.5)
                else:
                    raise TimeoutError(
                        f"timeout 60 dtk; tab terakhir url={tab and tab['url']} "
                        f"judul={tab and tab['title']} loading={tab and tab['loading']}")
                # Beri Shield kesempatan mencatat permintaan subresource.
                time.sleep(2)
                st = shell.state()
                tab = active(st)
                detail = shell.api("/api/tab/eval", {"expression":
                    "JSON.stringify({protocol:location.protocol,"
                    "title:document.title,"
                    "h1:(document.querySelector('h1')||{}).textContent||'',"
                    "ready:document.readyState})"})
                info = json.loads(detail)
                ok = (info["protocol"] == "https:" and bool(info["title"])
                      and tab["url"].startswith("https://"))
                print(("LULUS " if ok else "GAGAL ") + url)
                print(f"  url akhir : {tab['url']}")
                print(f"  judul tab : {tab['title']}")
                print(f"  dokumen   : protocol={info['protocol']} "
                      f"title={info['title']!r} h1={info['h1'].strip()!r} "
                      f"readyState={info['ready']}")
                print(f"  shield    : total={st['shield']['stats']['total']} "
                      f"ads={st['shield']['stats']['ads']} "
                      f"trackers={st['shield']['stats']['trackers']} "
                      f"social={st['shield']['stats']['social']} "
                      f"host={st['shield']['host']}")
                print(f"  memori    : total {st['memory']['totalKb'] // 1024} MB "
                      f"(mesin {st['memory']['engineKb'] // 1024} MB + "
                      f"shell {st['memory']['shellKb'] // 1024} MB), "
                      f"waktu {time.time() - started:.1f} dtk")
                if not ok:
                    failures += 1
            except Exception as e:  # jaringan/mesin: laporkan persis
                failures += 1
                print(f"GAGAL {url} — {type(e).__name__}: {e}")
    finally:
        shell.quit()
        shutil.rmtree(profile, ignore_errors=True)
    print(f"\n{len(SITES) - failures}/{len(SITES)} situs HTTPS nyata lulus")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
