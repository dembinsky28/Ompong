// Ompong Browser — server prototype (Node, tanpa dependensi npm).
// Jalan: node prototype/server.mjs [port]   (default 8931, bind 127.0.0.1)
// Menyajikan shell prototype, halaman uji, fixture iklan, dan meneruskan
// validasi ekstensi / governor / selektor Shield ke biner Rust
// target/debug/ompong-tools (subcommand + stdin JSON -> stdout JSON).
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(here, '..');
const toolsBin = process.env.OMPONG_TOOLS_BIN ||
  path.join(projectRoot, 'target', 'debug', 'ompong-tools');
const port = Number(process.argv[2]) || 8931;

const stats = Object.create(null); // hitungan hit per path

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
};

function send(res, status, body, type = 'text/html; charset=utf-8', extra = {}) {
  const buf = Buffer.isBuffer(body) ? body : Buffer.from(String(body));
  res.writeHead(status, {
    'content-type': type,
    'content-length': buf.length,
    'cache-control': 'no-store',
    ...extra,
  });
  res.end(buf);
}
const sendJson = (res, status, obj) =>
  send(res, status, JSON.stringify(obj), 'application/json; charset=utf-8');

function serveFile(res, filePath) {
  fs.readFile(filePath, (err, data) => {
    if (err) return sendJson(res, 404, { ok: false, error: 'tidak ditemukan: ' + path.basename(filePath) });
    send(res, 200, data, TYPES[path.extname(filePath)] || 'application/octet-stream');
  });
}

function readBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let size = 0;
    req.on('data', (c) => {
      size += c.length;
      if (size > 1024 * 1024) { reject(new Error('body terlalu besar')); req.destroy(); return; }
      chunks.push(c);
    });
    req.on('end', () => resolve(Buffer.concat(chunks).toString('utf8')));
    req.on('error', reject);
  });
}

// Teruskan payload JSON ke ompong-tools <subcommand> lewat stdin; stdout JSON
// diteruskan apa adanya. Biner belum dibangun -> 503 JSON.
function callTools(res, subcommand, payload, extraArgs = []) {
  if (!fs.existsSync(toolsBin)) {
    return sendJson(res, 503, {
      ok: false,
      error: 'ompong-tools belum dibangun (target/debug/ompong-tools tidak ada)',
    });
  }
  const child = spawn(toolsBin, [subcommand, ...extraArgs], { stdio: ['pipe', 'pipe', 'pipe'] });
  let out = '', err = '';
  const timer = setTimeout(() => child.kill('SIGKILL'), 5000);
  child.stdout.on('data', (d) => { out += d; });
  child.stderr.on('data', (d) => { err += d; });
  child.on('error', (e) => {
    clearTimeout(timer);
    if (e.code === 'ENOENT' || e.code === 'EACCES') {
      return sendJson(res, 503, { ok: false, error: 'ompong-tools tidak dapat dijalankan: ' + e.code });
    }
    sendJson(res, 502, { ok: false, error: String(e.message || e) });
  });
  child.on('close', (code) => {
    clearTimeout(timer);
    if (res.writableEnded) return;
    const text = out.trim();
    if (text) {
      try { return sendJson(res, 200, JSON.parse(text)); }
      catch { return send(res, 200, text, 'application/json; charset=utf-8'); }
    }
    sendJson(res, 502, {
      ok: false,
      error: 'ompong-tools ' + subcommand + ' keluar dengan kode ' + code,
      stderr: err.trim().slice(0, 500),
    });
  });
  child.stdin.end(JSON.stringify(payload));
}

async function handlePostApi(req, res, subcommand) {
  let payload;
  try {
    const raw = await readBody(req);
    payload = raw ? JSON.parse(raw) : {};
  } catch (e) {
    return sendJson(res, 400, { ok: false, error: 'JSON tidak valid: ' + e.message });
  }
  callTools(res, subcommand, payload);
}

/* ---------- halaman uji & fixture ---------- */
const page = (title, body) => '<!doctype html><html lang="id"><head><meta charset="utf-8">' +
  '<title>' + title + '</title><style>body{font-family:system-ui,sans-serif;margin:40px;line-height:1.6}' +
  '</style></head><body>' + body + '</body></html>';

const SITE_HOME = page('Situs Uji',
  '<h1>Situs Uji</h1><p>Halaman uji prototype Ompong.</p>' +
  '<p><a href="/site/page2">Ke halaman dua</a></p>' +
  '<p><a href="/files/ompong-test.txt" download>Unduh berkas uji</a></p>');

const SITE_PAGE2 = page('Halaman Dua',
  '<h1>Halaman Dua</h1><p>Tujuan tautan dari Situs Uji.</p>' +
  '<p><a href="/site/home">Kembali ke Situs Uji</a></p>');

// Fixture mirip YouTube: slot iklan, overlay, script iklan/pelacak,
// fetch pagead/ptracking, gambar iklan. window.__adLoaded terisi bila
// script iklan benar-benar berhasil jalan (tidak diblokir).
const VIDEO = page('Video Uji — YouTube',
  '<h1>Video Uji</h1>' +
  '<div id="movie_player"><video id="player" controls width="640" height="360"></video></div>' +
  '<ytd-ad-slot-renderer><div>Iklan slot</div></ytd-ad-slot-renderer>' +
  '<div id="player-ads"><div>Iklan pemutar</div></div>' +
  '<div class="ytp-ad-overlay-container"><div>Overlay iklan</div></div>' +
  '<img src="https://googlesyndication.com/ad.png" alt="Iklan" width="120" height="60">' +
  '<script src="https://doubleclick.net/ad.js" onload="window.__adLoaded=true"></script>' +
  '<script src="https://www.google-analytics.com/analytics.js" onload="window.__trackerLoaded=true"></script>' +
  '<script>' +
  'fetch("https://youtube.com/pagead/ads").catch(function(){});' +
  'fetch("https://youtube.com/ptracking").catch(function(){});' +
  '</script>');

// Fixture mirip Spotify: slot iklan berlabel Advertisement, fetch banner
// iklan, script iklan pihak ketiga.
const MUSIC = page('Musik Uji — Spotify',
  '<h1>Musik Uji</h1>' +
  '<div data-testid="ad-slot"><div>Iklan</div></div>' +
  '<div aria-label="Advertisement"><div>Advertisement</div></div>' +
  '<script src="https://doubleclick.net/ad.js" onload="window.__adLoaded=true"></script>' +
  '<script>fetch("https://open.spotify.com/ads/banner").catch(function(){});</script>');

const TEST_FILE = 'Berkas uji unduhan Ompong Browser.\n' +
  'Jika berkas ini terunduh, jalur unduhan prototype bekerja.\n';

/* ---------- router ---------- */
const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, 'http://127.0.0.1');
  const pathname = decodeURIComponent(url.pathname);
  stats[pathname] = (stats[pathname] || 0) + 1;

  try {
    if (req.method === 'GET' || req.method === 'HEAD') {
      if (pathname === '/' || pathname === '/index.html') {
        return serveFile(res, path.join(here, 'index.html'));
      }
      if (pathname === '/app.js') return serveFile(res, path.join(here, 'app.js'));
      if (pathname.startsWith('/extension-example/')) {
        const name = path.basename(pathname);
        return serveFile(res, path.join(here, 'extension-example', name));
      }
      if (pathname === '/site/home') return send(res, 200, SITE_HOME);
      if (pathname === '/site/page2') return send(res, 200, SITE_PAGE2);
      if (pathname === '/video') return send(res, 200, VIDEO);
      if (pathname === '/music') return send(res, 200, MUSIC);
      if (pathname === '/files/ompong-test.txt') {
        return send(res, 200, TEST_FILE, 'text/plain; charset=utf-8', {
          'content-disposition': 'attachment; filename="ompong-test.txt"',
        });
      }
      if (pathname === '/api/stats') return sendJson(res, 200, stats);
      if (pathname === '/api/shield-selectors') {
        const host = url.searchParams.get('host');
        if (!host) return sendJson(res, 400, { ok: false, error: 'parameter host wajib diisi' });
        // Antarmuka biner: selectors --list <berkas filter> --host <host>
        const listFile = path.join(projectRoot, 'assets', 'filters', 'ompong-default.txt');
        return callTools(res, 'selectors', { host }, ['--list', listFile, '--host', host]);
      }
      if (pathname === '/favicon.ico') return send(res, 204, '');
    }
    if (req.method === 'POST') {
      if (pathname === '/api/validate-extension') return handlePostApi(req, res, 'validate-extension');
      if (pathname === '/api/governor') return handlePostApi(req, res, 'governor');
    }
    if (pathname.startsWith('/api/')) {
      return sendJson(res, 405, { ok: false, error: 'metode tidak didukung: ' + req.method + ' ' + pathname });
    }
    sendJson(res, 404, { ok: false, error: 'tidak ditemukan: ' + pathname });
  } catch (e) {
    if (!res.writableEnded) sendJson(res, 500, { ok: false, error: String(e.message || e) });
  }
});

server.listen(port, '127.0.0.1', () => {
  console.log('Ompong prototype: http://127.0.0.1:' + port + '/');
});
