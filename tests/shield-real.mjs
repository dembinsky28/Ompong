#!/usr/bin/env node
// Uji Shield ke situs publik nyata (YouTube/Spotify, tanpa login).
// Keputusan blokir dari Rust core (ompong-tools shield-check), eksekusi
// CDP Fetch di Chromium headless. Bukan bagian CI: hasil bergantung jaringan
// dan halaman yang disajikan situs saat itu. Tidak membuktikan iklan
// first-party/SSAI di dalam stream hilang.
// Jalankan: node tests/shield-real.mjs [url...]
import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const TOOLS = join(ROOT, 'target', 'debug', 'ompong-tools');
const FILTERS = join(ROOT, 'assets', 'filters', 'ompong-default.txt');
const CDP_PORT = 9224;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function decide(req) {
  const p = spawnSync(TOOLS, ['shield-check', '--list', FILTERS, '--mode', 'standard'], {
    input: JSON.stringify([req]), encoding: 'utf8',
  });
  if (p.status !== 0) return { action: 'allow' };
  return JSON.parse(p.stdout)[0];
}

class CDP {
  constructor(ws) {
    this.ws = ws; this.id = 0; this.pending = new Map(); this.handlers = new Map();
    ws.addEventListener('message', (ev) => {
      const m = JSON.parse(ev.data);
      if (m.id && this.pending.has(m.id)) {
        const { resolve, reject } = this.pending.get(m.id);
        this.pending.delete(m.id);
        m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m.result);
      } else if (m.method && this.handlers.has(m.method)) {
        for (const fn of this.handlers.get(m.method)) fn(m.params);
      }
    });
  }
  send(method, params = {}, sessionId) {
    const id = ++this.id;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }));
    });
  }
  on(method, fn) {
    if (!this.handlers.has(method)) this.handlers.set(method, []);
    this.handlers.get(method).push(fn);
  }
}

async function main() {
  if (!existsSync(TOOLS)) {
    const b = spawnSync(join(homedir(), '.cargo', 'bin', 'cargo'),
      ['build', '-q', '--bin', 'ompong-tools'], { cwd: ROOT, stdio: 'inherit' });
    if (b.status !== 0) throw new Error('cargo build gagal');
  }
  const chromeBin = process.env.CHROME ||
    join(homedir(), '.cache/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-linux64/chrome-headless-shell');
  const proxy = process.env.https_proxy || process.env.HTTPS_PROXY || '';
  const chrome = spawn(chromeBin, ['--no-sandbox', '--disable-gpu', ...(proxy ? [`--proxy-server=${proxy}`] : []),
    `--remote-debugging-port=${CDP_PORT}`, '--user-data-dir=/tmp/ompong-shield-real-profile',
    '--window-size=1400,900', 'about:blank'], { stdio: ['ignore', 'pipe', 'pipe'] });
  const urls = process.argv.slice(2).length ? process.argv.slice(2)
    : ['https://www.youtube.com/', 'https://open.spotify.com/'];
  try {
    let version;
    for (let i = 0; i < 60 && !version; i++) {
      try { const r = await fetch(`http://127.0.0.1:${CDP_PORT}/json/version`); if (r.ok) version = await r.json(); } catch {}
      await sleep(200);
    }
    const ws = new WebSocket(version.webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.addEventListener('open', res); ws.addEventListener('error', rej); });
    const cdp = new CDP(ws);
    for (const url of urls) {
      const pageHost = new URL(url).hostname;
      const blocked = [];
      let total = 0;
      const { targetId } = await cdp.send('Target.createTarget', { url: 'about:blank' });
      const { sessionId } = await cdp.send('Target.attachToTarget', { targetId, flatten: true });
      const S = (m, p) => cdp.send(m, p, sessionId);
      cdp.on('Fetch.requestPaused', async ({ requestId, request, resourceType }) => {
        total++;
        try {
          const d = decide({ url: request.url, pageHost, resourceType: (resourceType || 'other').toLowerCase() });
          if (d.action === 'block') {
            blocked.push(`${request.url} [${d.category}: ${d.rule}]`);
            await S('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' });
          } else {
            await S('Fetch.continueRequest', { requestId });
          }
        } catch { await S('Fetch.continueRequest', { requestId }).catch(() => {}); }
      });
      await S('Page.enable');
      await S('Fetch.enable', { patterns: [{ urlPattern: '*' }] });
      await S('Page.navigate', { url });
      await sleep(12000);
      const title = await S('Runtime.evaluate', { expression: 'document.title', returnByValue: true })
        .then((r) => r.result.value).catch(() => '(gagal baca judul)');
      console.log(`\n== ${url}\njudul: ${title}\npermintaan dicegat: ${total}, diblokir Shield: ${blocked.length}`);
      for (const b of blocked.slice(0, 30)) console.log('  BLOKIR', b);
      await cdp.send('Target.closeTarget', { targetId }).catch(() => {});
    }
  } finally {
    chrome.kill();
  }
}
main().catch((e) => { console.error(e); process.exit(1); });
