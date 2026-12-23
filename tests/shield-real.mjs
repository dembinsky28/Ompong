#!/usr/bin/env node
// Uji Shield ke situs publik nyata (YouTube/Spotify/berita, tanpa login).
// Keputusan blokir dari Rust core (ompong-tools shield-check), eksekusi
// CDP Fetch di Chromium headless. Bukan bagian CI: hasil bergantung jaringan
// dan halaman yang disajikan situs saat itu. Tidak membuktikan iklan
// first-party/SSAI di dalam stream hilang.
//
// Jalankan: node tests/shield-real.mjs [--out hasil.json] [--settle 15000] [url...]
// Default URL: YouTube + Spotify. Tanpa --out hanya mencetak ringkasan.
import { spawn, spawnSync } from 'node:child_process';
import { createServer, request as httpRequest } from 'node:http';
import { connect as netConnect } from 'node:net';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const TOOLS = join(ROOT, 'target', 'debug', 'ompong-tools');
const FILTERS = join(ROOT, 'assets', 'filters', 'ompong-default.txt');
const CDP_PORT = 9224;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const argv = process.argv.slice(2);
let outPath = null;
let settleMs = 15000;
const urls = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--out') outPath = argv[++i];
  else if (argv[i] === '--settle') settleMs = Number(argv[++i]);
  else urls.push(argv[i]);
}
if (!urls.length) urls.push('https://www.youtube.com/', 'https://open.spotify.com/');

// Keputusan Shield dibatch + di-cache per (pageHost,url,resourceType):
// spawn ompong-tools per permintaan terlalu lambat untuk situs berita
// (ratusan permintaan) dan menggeser perilaku halaman yang diukur.
const decideCache = new Map();
function decideBatch(reqs) {
  const fresh = [];
  const freshIdx = [];
  const out = new Array(reqs.length);
  reqs.forEach((req, i) => {
    const key = `${req.pageHost}\n${req.resourceType}\n${req.url}`;
    if (decideCache.has(key)) out[i] = decideCache.get(key);
    else { fresh.push(req); freshIdx.push(i); }
  });
  if (fresh.length) {
    const p = spawnSync(TOOLS, ['shield-check', '--list', FILTERS, '--mode', 'standard'], {
      input: JSON.stringify(fresh), encoding: 'utf8', maxBuffer: 64 * 1024 * 1024,
    });
    if (p.status !== 0) throw new Error(`ompong-tools shield-check gagal: ${p.stderr}`);
    const decisions = JSON.parse(p.stdout);
    fresh.forEach((req, j) => {
      const d = decisions[j] || { action: 'allow' };
      decideCache.set(`${req.pageHost}\n${req.resourceType}\n${req.url}`, d);
      out[freshIdx[j]] = d;
    });
  }
  return out;
}

// Chromium menolak --proxy-server dengan kredensial tertanam
// (ERR_NO_SUPPORTED_PROXIES). Bila env proxy memakai auth, jalankan
// forwarder lokal 127.0.0.1 yang menambahkan Proxy-Authorization ke
// proxy hulu. Kredensial hanya di memori proses ini, tidak dicetak/ditulis.
function startAuthProxy(proxyUrl) {
  const u = new URL(proxyUrl);
  const auth = 'Basic ' + Buffer.from(
    `${decodeURIComponent(u.username)}:${decodeURIComponent(u.password)}`).toString('base64');
  const upstreamHost = u.hostname;
  const upstreamPort = Number(u.port || 3128);
  const server = createServer((req, res) => {
    const up = httpRequest({
      host: upstreamHost, port: upstreamPort, method: req.method, path: req.url,
      headers: { ...req.headers, 'Proxy-Authorization': auth },
    }, (upRes) => { res.writeHead(upRes.statusCode, upRes.headers); upRes.pipe(res); });
    up.on('error', () => { res.writeHead(502); res.end(); });
    req.pipe(up);
  });
  server.on('connect', (req, clientSocket, head) => {
    const upstream = netConnect(upstreamPort, upstreamHost, () => {
      upstream.write(`CONNECT ${req.url} HTTP/1.1\r\nHost: ${req.url}\r\nProxy-Authorization: ${auth}\r\n\r\n`);
    });
    let buf = Buffer.alloc(0);
    const onData = (chunk) => {
      buf = Buffer.concat([buf, chunk]);
      const idx = buf.indexOf('\r\n\r\n');
      if (idx < 0) return;
      upstream.removeListener('data', onData);
      const statusLine = buf.slice(0, buf.indexOf('\r\n')).toString();
      if (/\s200\s/.test(statusLine)) {
        clientSocket.write('HTTP/1.1 200 Connection Established\r\n\r\n');
        const rest = buf.slice(idx + 4);
        if (rest.length) clientSocket.write(rest);
        if (head?.length) upstream.write(head);
        upstream.pipe(clientSocket);
        clientSocket.pipe(upstream);
      } else {
        clientSocket.write(buf);
        clientSocket.destroy();
        upstream.destroy();
      }
    };
    upstream.on('data', onData);
    upstream.on('error', () => clientSocket.destroy());
    clientSocket.on('error', () => upstream.destroy());
  });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => resolve({
      url: `http://127.0.0.1:${server.address().port}`,
      close: () => { server.closeAllConnections?.(); server.close(); },
    }));
  });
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
        for (const fn of this.handlers.get(m.method)) fn(m.params, m.sessionId);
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
  const proxyEnv = process.env.https_proxy || process.env.HTTPS_PROXY || '';
  let authProxy = null;
  let proxyArg = proxyEnv;
  if (proxyEnv) {
    try {
      const u = new URL(proxyEnv);
      if (u.username) { authProxy = await startAuthProxy(proxyEnv); proxyArg = authProxy.url; }
    } catch { proxyArg = ''; }
  }
  // Di VM ini egress lewat proxy MITM ber-CA khusus; tanpa CA itu Chromium
  // menolak semua TLS (ERR_CERT_AUTHORITY_INVALID). Impor CA ke NSS DB
  // profil uji sementara agar verifikasi TLS tetap jalan, bukan dimatikan.
  let chromeHome = null;
  const caPath = process.env.SHIELD_CA_CERT ||
    (existsSync('/usr/local/share/ca-certificates/hatch-egress-ca.crt')
      ? '/usr/local/share/ca-certificates/hatch-egress-ca.crt' : null);
  if (caPath && existsSync(caPath)) {
    chromeHome = `/tmp/ompong-shield-home-${process.pid}`;
    const nssdb = join(chromeHome, '.pki', 'nssdb');
    mkdirSync(nssdb, { recursive: true });
    const mk = spawnSync('certutil', ['-N', '-d', `sql:${nssdb}`, '--empty-password'], { encoding: 'utf8' });
    const add = mk.status === 0 && spawnSync('certutil',
      ['-A', '-d', `sql:${nssdb}`, '-n', 'egress-ca', '-t', 'CT,C,C', '-i', caPath], { encoding: 'utf8' });
    if (!add || add.status !== 0) chromeHome = null;
  }
  const chrome = spawn(chromeBin, ['--no-sandbox', '--disable-gpu', '--mute-audio',
    ...(proxyArg ? [`--proxy-server=${proxyArg}`] : []),
    `--remote-debugging-port=${CDP_PORT}`, `--user-data-dir=/tmp/ompong-shield-real-profile-${process.pid}`,
    '--window-size=1400,900', 'about:blank'],
    { stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, ...(chromeHome ? { HOME: chromeHome } : {}) } });

  const sites = [];
  try {
    let version;
    for (let i = 0; i < 60 && !version; i++) {
      try { const r = await fetch(`http://127.0.0.1:${CDP_PORT}/json/version`); if (r.ok) version = await r.json(); } catch {}
      await sleep(200);
    }
    if (!version) throw new Error('Chromium CDP tidak siap');
    const ws = new WebSocket(version.webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.addEventListener('open', res); ws.addEventListener('error', rej); });
    const cdp = new CDP(ws);

    // Satu dispatcher Fetch untuk semua situs, dirouting per sessionId.
    // (Versi lama memasang handler per situs tanpa routing: handler situs
    // sebelumnya ikut menembak untuk situs berikutnya.)
    const sessions = new Map(); // sessionId -> site record + antrean
    cdp.on('Fetch.requestPaused', (params, sessionId) => {
      const site = sessions.get(sessionId);
      if (!site) {
        cdp.send('Fetch.continueRequest', { requestId: params.requestId }, sessionId).catch(() => {});
        return;
      }
      site.queue.push({ ...params, sessionId });
      if (!site.flushTimer) {
        site.flushTimer = setTimeout(() => flush(site), 25);
      }
    });
    function flush(site) {
      site.flushTimer = null;
      const batch = site.queue.splice(0, site.queue.length);
      if (!batch.length) return;
      let decisions;
      try {
        decisions = decideBatch(batch.map(({ request, resourceType }) => ({
          url: request.url,
          pageHost: site.pageHost,
          resourceType: (resourceType || 'other').toLowerCase(),
        })));
      } catch (e) {
        site.errors.push(`shield-check: ${e.message}`);
        decisions = batch.map(() => ({ action: 'allow' }));
      }
      batch.forEach(({ requestId, request, resourceType, sessionId }, i) => {
        const d = decisions[i];
        site.total++;
        const host = (() => { try { return new URL(request.url).hostname; } catch { return '(url tidak valid)'; } })();
        if (d.action === 'block') {
          site.blocked.push({
            url: request.url, host, resourceType: (resourceType || 'other').toLowerCase(),
            category: d.category || null, rule: d.rule || null,
          });
          cdp.send('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' }, sessionId).catch(() => {});
        } else {
          site.allowedByHost[host] = (site.allowedByHost[host] || 0) + 1;
          cdp.send('Fetch.continueRequest', { requestId }, sessionId).catch(() => {});
        }
      });
    }

    for (const url of urls) {
      const site = {
        url, pageHost: new URL(url).hostname, total: 0, blocked: [],
        allowedByHost: {}, errors: [], queue: [], flushTimer: null,
        title: null, finalUrl: null, settleMs, durationMs: null,
      };
      const t0 = Date.now();
      const { targetId } = await cdp.send('Target.createTarget', { url: 'about:blank' });
      const { sessionId } = await cdp.send('Target.attachToTarget', { targetId, flatten: true });
      sessions.set(sessionId, site);
      const S = (m, p) => cdp.send(m, p, sessionId);
      try {
        await S('Page.enable');
        await S('Fetch.enable', { patterns: [{ urlPattern: '*' }] });
        const nav = await S('Page.navigate', { url });
        if (nav.errorText) site.errors.push(`navigasi: ${nav.errorText}`);
        // Scroll bertahap selama settle agar lazy-load (thumbnail, slot
        // iklan bawah lipatan) ikut terpicu seperti kunjungan manusia.
        const scrollSteps = Math.max(1, Math.floor(settleMs / 2500));
        for (let i = 1; i <= scrollSteps; i++) {
          await sleep(settleMs / scrollSteps);
          await S('Runtime.evaluate', {
            expression: `window.scrollTo(0, document.body ? document.body.scrollHeight * ${i / scrollSteps} : 0)`,
          }).catch(() => {});
        }
        await sleep(1000);
        if (site.queue.length) flush(site);
        await sleep(300);
        const evalRes = await S('Runtime.evaluate', {
          expression: 'JSON.stringify({title:document.title,url:location.href})', returnByValue: true,
        }).catch(() => null);
        if (evalRes?.result?.value) {
          const parsed = JSON.parse(evalRes.result.value);
          site.title = parsed.title;
          site.finalUrl = parsed.url;
        }
      } catch (e) {
        site.errors.push(String(e.message || e));
      }
      site.durationMs = Date.now() - t0;
      sessions.delete(sessionId);
      await cdp.send('Target.closeTarget', { targetId }).catch(() => {});

      const byCategory = {};
      const byHost = {};
      for (const b of site.blocked) {
        byCategory[b.category] = (byCategory[b.category] || 0) + 1;
        byHost[b.host] = (byHost[b.host] || 0) + 1;
      }
      const { queue, flushTimer, ...record } = site;
      record.blockedCount = site.blocked.length;
      record.allowedCount = site.total - site.blocked.length;
      record.blockedByCategory = byCategory;
      record.blockedByHost = byHost;
      sites.push(record);
      console.log(`\n== ${url}\njudul: ${site.title}\nfinal: ${site.finalUrl}\n` +
        `permintaan dicegat: ${site.total}, diblokir Shield: ${site.blocked.length}` +
        (site.errors.length ? `\nerror: ${site.errors.join('; ')}` : ''));
      for (const b of site.blocked.slice(0, 15)) console.log('  BLOKIR', b.url, `[${b.category}: ${b.rule}]`);
    }
    ws.close();
  } finally {
    chrome.kill();
    if (authProxy) authProxy.close();
  }

  if (outPath) {
    const payload = {
      generatedAt: new Date().toISOString(),
      method: 'Chromium headless (mesin sama dengan Ompong Linux), tanpa login, profil segar, ' +
        `Fetch CDP mencegat semua permintaan selama ${settleMs} ms setelah navigasi sambil scroll bertahap ke bawah halaman; keputusan blokir ` +
        'dari Rust core ompong-tools shield-check mode standard dengan assets/filters/ompong-default.txt; ' +
        'permintaan yang diblokir digagalkan BlockedByClient.',
      limits: [
        'Hanya permintaan jaringan yang terpisah sebagai request sendiri yang bisa diblokir cara ini. Iklan first-party/SSAI yang menyatu dengan stream audio/video (mis. iklan sisipan YouTube/Spotify yang disajikan dari domain layanan yang sama) tidak terpisah dan tidak dibuktikan hilang oleh uji ini.',
        'Tanpa login dan tanpa memutar video/lagu: iklan pre-roll/mid-roll saat pemutaran tidak teruji.',
        'Hasil bergantung halaman yang disajikan saat itu (wilayah IP proxy, A/B test, consent wall, rotasi iklan). Angka bukan janji untuk kunjungan lain.',
        'Cosmetic/scriptlet Shield tidak diuji di sini; hanya aturan jaringan.',
        'Permintaan yang muncul setelah jendela settle tidak terhitung.',
      ],
      sites,
    };
    writeFileSync(outPath, JSON.stringify(payload, null, 2) + '\n');
    console.log(`\nTertulis: ${outPath}`);
  }
}
main().then(() => process.exit(0)).catch((e) => { console.error(e); process.exit(1); });
