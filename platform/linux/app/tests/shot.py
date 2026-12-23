#!/usr/bin/env python3
"""Tangkap screenshot halaman lewat CDP pipe chrome-headless-shell.

Dipakai untuk bukti UI shell (SSE membuat --screenshot --virtual-time-budget
tidak pernah idle). Pakai: shot.py URL KELUARAN.png [lebar tinggi] [tunggu_detik]
Mesin dari $OMPONG_CHROMIUM atau cache Playwright.
"""
import base64
import glob
import json
import os
import subprocess
import sys
import threading
import time


def find_engine():
    env = os.environ.get("OMPONG_CHROMIUM")
    if env and os.path.exists(env):
        return env
    cands = sorted(glob.glob(os.path.expanduser(
        "~/.cache/ms-playwright/*/chrome-headless-shell-linux64/chrome-headless-shell")))
    if cands:
        return cands[-1]
    for name in ("chromium", "google-chrome", "brave-browser"):
        for d in os.environ.get("PATH", "").split(":"):
            p = os.path.join(d, name)
            if os.path.isfile(p):
                return p
    raise SystemExit("mesin Chromium tidak ditemukan")


def main():
    url, out = sys.argv[1], sys.argv[2]
    width = int(sys.argv[3]) if len(sys.argv) > 3 else 1440
    height = int(sys.argv[4]) if len(sys.argv) > 4 else 900
    wait = float(sys.argv[5]) if len(sys.argv) > 5 else 3.0
    engine = find_engine()
    cmd_r, cmd_w = os.pipe()
    evt_r, evt_w = os.pipe()

    def preexec():
        a = os.dup(cmd_r)
        b = os.dup(evt_w)
        os.dup2(a, 3)
        os.dup2(b, 4)
        os.set_inheritable(3, True)
        os.set_inheritable(4, True)

    proc = subprocess.Popen(
        [engine, "--remote-debugging-pipe", "--no-sandbox", "--disable-gpu",
         "--disable-dev-shm-usage", "--hide-scrollbars",
         f"--window-size={width},{height}",
         "--user-data-dir=/tmp/ompong-shot-profile", "about:blank"],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL, preexec_fn=preexec, close_fds=False)
    os.close(cmd_r)
    os.close(evt_w)
    msgs = []
    lock = threading.Lock()

    def reader():
        buf = b""
        while True:
            data = os.read(evt_r, 65536)
            if not data:
                break
            buf += data
            while b"\0" in buf:
                raw, buf = buf.split(b"\0", 1)
                if raw:
                    with lock:
                        msgs.append(json.loads(raw))

    threading.Thread(target=reader, daemon=True).start()
    counter = [0]

    def send(method, params=None, session=None, timeout=20):
        counter[0] += 1
        mid = counter[0]
        msg = {"id": mid, "method": method, "params": params or {}}
        if session:
            msg["sessionId"] = session
        os.write(cmd_w, json.dumps(msg).encode() + b"\0")
        t0 = time.time()
        while time.time() - t0 < timeout:
            with lock:
                for m in msgs:
                    if m.get("id") == mid:
                        return m
            time.sleep(0.05)
        raise SystemExit(f"timeout CDP {method}")

    target = send("Target.createTarget", {"url": "about:blank"})["result"]["targetId"]
    session = send("Target.attachToTarget",
                   {"targetId": target, "flatten": True})["result"]["sessionId"]
    send("Page.enable", {}, session)
    send("Emulation.setDeviceMetricsOverride",
         {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": False},
         session)
    send("Page.navigate", {"url": url}, session)
    time.sleep(wait)
    eval_js = os.environ.get("SHOT_EVAL")
    if eval_js:
        send("Runtime.evaluate", {"expression": eval_js}, session)
        time.sleep(float(os.environ.get("SHOT_EVAL_WAIT", "1.2")))
    shot = send("Page.captureScreenshot", {"format": "png"}, session)
    data = shot["result"]["data"]
    with open(out, "wb") as f:
        f.write(base64.b64decode(data))
    send("Browser.close")
    time.sleep(0.3)
    proc.poll()
    print(f"screenshot {out} {os.path.getsize(out)} byte")


if __name__ == "__main__":
    main()
