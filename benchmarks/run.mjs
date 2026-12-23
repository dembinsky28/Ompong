#!/usr/bin/env node
// Benchmark jujur Ompong Linux vs Chromium polos headless (mesin yang sama).
//
//   node benchmarks/run.mjs [--reps 5] [--out benchmarks/results]
//
// Yang dibandingkan BUKAN Madify/Brave/Edge (tidak ada di VM Linux ini) dan
// bukan Chrome desktop penuh: Ompong Linux adalah shell Rust yang menjalankan
// mesin Chromium sistem lewat CDP, jadi lawannya adalah mesin yang persis sama
// (chrome-headless-shell yang ditemukan Ompong) tanpa shell. Selisihnya =
// biaya shell + Shield + API lokal Ompong di atas mesin yang sama.
// Batas lain dicatat di README.md dan di JSON hasil (field "limits").
//
// Skenario per pengulangan (profil segar tiap run, urutan A/B bergantian):
//   start -> siap, idle (beranda Ompong vs about:blank Chromium),
//   lalu 1/5/10 tab fixture lokal yang sama, RAM pohon proses (RSS+PSS),
//   waktu muat tiap tab, CPU pohon proses, ukuran profil di disk.
import { spawn, spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import {
  existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync,
} from 'node:fs';
import { cpus, homedir, loadavg, totalmem, freemem, release } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const argVal = (name, dflt) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : dflt;
};
const REPS = Number(argVal('--reps', '5'));
const OUT_DIR = join(ROOT, argVal('--out', 'benchmarks/results'));
const OMPONG_BIN = argVal('--ompong', join(ROOT, 'target/release/ompong'));
const ENGINE = process.env.OMPONG_CHROMIUM || argVal('--engine',
  join(homedir(), '.cache/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-linux64/chrome-headless-shell'));
const SETTLE_MS = 2500;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------- fixture lokal deterministik ----------
const FIXTURE_TITLE = 'Fixture Benchmark Ompong';
const para = '<p>Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.</p>\n';
const fixtureHtml = `<!doctype html><html lang="id"><head><meta charset="utf-8">
<title>${FIXTURE_TITLE}</title><link rel="stylesheet" href="/style.css">
<script src="/app.js" defer></script></head><body><h1>${FIXTURE_TITLE}</h1>
${'<img src="/img.svg" alt="" width="320" height="180">\n'.repeat(6)}
${para.repeat(160)}
<script>fetch('/data.json').then(r=>r.json()).then(d=>{document.title='${FIXTURE_TITLE}';window.__fixture=d;});</script>
</body></html>`;
const fixtureCss = 'body{font-family:sans-serif;margin:2rem;line-height:1.6}h1{font-size:2rem}img{display:block;margin:1rem 0}\n'.repeat(40);
const fixtureJs = 'window.__t0=performance.now();let s=0;for(let i=0;i<200000;i++){s+=Math.sqrt(i);}window.__s=s;\n';
const fixtureSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180">${'<rect x="0" y="0" width="320" height="180" fill="#345"/>'}</svg>`;
const fixtureJson = JSON.stringify({ items: Array.from({ length: 500 }, (_, i) => ({ i, v: `item-${i}` })) });

function startFixture() {
  const server = createServer((req, res) => {
    const path = new URL(req.url, 'http://127.0.0.1').pathname;
    const routes = {
      '/page': ['text/html; charset=utf-8', fixtureHtml],
      '/style.css': ['text/css', fixtureCss],
      '/app.js': ['text/javascript', fixtureJs],
      '/img.svg': ['image/svg+xml', fixtureSvg],
      '/data.json': ['application/json', fixtureJson],
    };
    const hit = routes[path];
    if (!hit) { res.writeHead(404); res.end('tidak ada'); return; }
    res.writeHead(200, { 'Content-Type': hit[0], 'Cache-Control': 'no-store' });
    res.end(hit[1]);
  });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => resolve({ server, port: server.address().port }));
  });
}

// ---------- pengukuran pohon proses (/proc) ----------
function treePids(rootPid) {
  const ppid = new Map();
  for (const name of readdirSync('/proc')) {
    if (!/^\d+$/.test(name)) continue;
    try {
      const stat = readFileSync(`/proc/${name}/stat`, 'utf8');
      const rest = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
      ppid.set(Number(name), Number(rest[1]));
    } catch { /* proses hilang */ }
  }
  const out = [];
  const stack = [rootPid];
  while (stack.length) {
    const cur = stack.pop();
    if (out.includes(cur)) continue;
    out.push(cur);
    for (const [pid, parent] of ppid) if (parent === cur) stack.push(pid);
  }
  return out;
}

function measureTree(rootPid) {
  const pids = treePids(rootPid);
  let rssKb = 0; let pssKb = 0; let cpuTicks = 0; let alive = 0;
  for (const pid of pids) {
    try {
      const status = readFileSync(`/proc/${pid}/status`, 'utf8');
      const m = status.match(/^VmRSS:\s+(\d+) kB/m);
      if (m) rssKb += Number(m[1]);
      alive++;
    } catch { continue; }
    try {
      const rollup = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8');
      const m = rollup.match(/^Pss:\s+(\d+) kB/m);
      if (m) pssKb += Number(m[1]);
    } catch { /* smaps tidak terbaca */ }
    try {
      const stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
      const rest = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
      cpuTicks += Number(rest[11]) + Number(rest[12]); // utime+stime
    } catch { /* hilang */ }
  }
  return {
    processes: alive,
    rssMb: +(rssKb / 1024).toFixed(1),
    pssMb: +(pssKb / 1024).toFixed(1),
    cpuSec: +(cpuTicks / 100).toFixed(2), // USER_HZ=100 di Linux x86_64
  };
}

function dirBytes(path) {
  if (!existsSync(path)) return null;
  let total = 0;
  const stack = [path];
  while (stack.length) {
    const cur = stack.pop();
    let st;
    try { st = statSync(cur); } catch { continue; }
    if (st.isDirectory()) {
      for (const name of readdirSync(cur)) stack.push(join(cur, name));
    } else total += st.size;
  }
  return total;
}

async function killTree(proc) {
  if (!proc || proc.exitCode !== null) return;
  const pids = treePids(proc.pid).reverse();
  try { proc.kill('SIGTERM'); } catch { /* sudah mati */ }
  await sleep(1200);
  for (const pid of pids) { try { process.kill(pid, 'SIGKILL'); } catch { /* mati */ } }
  await sleep(400);
}

// ---------- CDP minimal (untuk Chromium polos) ----------
class CDP {
  constructor(ws) {
    this.ws = ws; this.id = 0; this.pending = new Map(); this.handlers = new Map();
    ws.addEventListener('message', (ev) => {
      const m = JSON.parse(ev.data);
      if (m.id && this.pending.has(m.id)) {
        const { resolve, reject } = this.pending.get(m.id);
        this.pending.delete(m.id);
        if (m.error) reject(new Error(JSON.stringify(m.error))); else resolve(m.result);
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
  waitLoad(sessionId, timeoutMs = 30000) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('timeout loadEventFired')), timeoutMs);
      const fn = (_params, sid) => {
        if (sid !== sessionId) return;
        clearTimeout(timer);
        resolve();
      };
      this.on('Page.loadEventFired', fn);
    });
  }
}

// ---------- run Ompong ----------
async function runOmpong(fixtureBase, rep) {
  const profile = `/tmp/ompong-bench-profile-${process.pid}-${rep}`;
  rmSync(profile, { recursive: true, force: true });
  const t0 = Date.now();
  const proc = spawn(OMPONG_BIN, ['--profile', profile, '--port', '0', '--no-sandbox'], {
    env: { ...process.env, OMPONG_CHROMIUM: ENGINE },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let stdout = ''; let stderr = '';
  proc.stdout.on('data', (d) => { stdout += d; });
  proc.stderr.on('data', (d) => { stderr += d; });
  const result = { browser: 'ompong', rep, loadsMs: [], stages: {}, errors: [] };
  try {
    let uiUrl = null;
    for (let i = 0; i < 300 && !uiUrl; i++) {
      const m = stdout.match(/OMPONG_URL=(\S+)/);
      if (m) uiUrl = m[1];
      else if (proc.exitCode !== null) throw new Error(`ompong keluar dini: ${stderr.slice(-400)}`);
      else await sleep(50);
    }
    if (!uiUrl) throw new Error('OMPONG_URL tidak muncul 15 dtk');
    const base = new URL(uiUrl).origin;
    const token = new URL(uiUrl).searchParams.get('t');
    const api = async (method, path, body) => {
      const r = await fetch(base + path, {
        method,
        headers: { 'x-ompong-token': token, 'Content-Type': 'application/json' },
        body: body ? JSON.stringify(body) : undefined,
      });
      const j = await r.json();
      if (!r.ok || j.ok === false) throw new Error(`${path}: ${JSON.stringify(j).slice(0, 200)}`);
      return j.result;
    };
    const state = await api('GET', '/api/state');
    result.startMs = Date.now() - t0;
    result.engineProduct = state.engine?.product ?? null;
    await sleep(SETTLE_MS);
    result.stages.idle = measureTree(proc.pid); // beranda ompong://home, 1 tab

    const waitTab = async (tabParam, timeoutMs = 30000) => {
      const start = Date.now();
      while (Date.now() - start < timeoutMs) {
        const s = await api('GET', '/api/state');
        const tab = s.tabs.find((t) => t.url.includes(`tab=${tabParam}`));
        if (tab && !tab.loading && tab.title === FIXTURE_TITLE) return;
        await sleep(40);
      }
      throw new Error(`tab fixture ${tabParam} tidak selesai dimuat`);
    };

    // Tab 1: navigasikan tab beranda awal ke fixture.
    let loadStart = Date.now();
    await api('POST', '/api/nav', { id: state.activeId, url: `${fixtureBase}/page?tab=1` });
    await waitTab(1);
    result.loadsMs.push(Date.now() - loadStart);
    await sleep(SETTLE_MS);
    result.stages.tabs1 = measureTree(proc.pid);

    for (const target of [5, 10]) {
      const current = target === 5 ? 1 : 5;
      for (let i = current + 1; i <= target; i++) {
        loadStart = Date.now();
        await api('POST', '/api/tab/new', { url: `${fixtureBase}/page?tab=${i}` });
        await waitTab(i);
        result.loadsMs.push(Date.now() - loadStart);
      }
      await sleep(SETTLE_MS);
      result.stages[`tabs${target}`] = measureTree(proc.pid);
    }
    result.profileBytes = dirBytes(profile);
    await api('POST', '/api/quit', {}).catch(() => {});
    await sleep(600);
  } catch (e) {
    result.errors.push(String(e.message || e));
  } finally {
    await killTree(proc);
    rmSync(profile, { recursive: true, force: true });
  }
  return result;
}

// ---------- run Chromium polos ----------
async function runChromium(fixtureBase, rep) {
  const profile = `/tmp/chromium-bench-profile-${process.pid}-${rep}`;
  rmSync(profile, { recursive: true, force: true });
  const cdpPort = 19229 + rep;
  // Flag meniru flag mesin yang dipakai Ompong (lihat ps mesin Ompong /
  // crates/ompong-linux/src/cdp.rs), beda hanya transport CDP port vs pipe.
  const flags = [
    '--no-sandbox', '--disable-dev-shm-usage', '--disable-gpu', '--mute-audio',
    '--no-first-run', '--no-default-browser-check', '--disable-extensions',
    '--disable-background-networking', '--window-size=1280,800',
    `--remote-debugging-port=${cdpPort}`, `--user-data-dir=${profile}`, 'about:blank',
  ];
  const t0 = Date.now();
  const proc = spawn(ENGINE, flags, { stdio: ['ignore', 'pipe', 'pipe'] });
  let stderr = '';
  proc.stderr.on('data', (d) => { stderr += d; });
  const result = { browser: 'chromium-polos', rep, loadsMs: [], stages: {}, errors: [] };
  try {
    let version = null;
    for (let i = 0; i < 300 && !version; i++) {
      try {
        const r = await fetch(`http://127.0.0.1:${cdpPort}/json/version`);
        if (r.ok) version = await r.json();
      } catch { /* belum siap */ }
      if (!version) {
        if (proc.exitCode !== null) throw new Error(`chromium keluar dini: ${stderr.slice(-400)}`);
        await sleep(50);
      }
    }
    if (!version) throw new Error('CDP chromium tidak siap 15 dtk');
    const ws = new WebSocket(version.webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.addEventListener('open', res); ws.addEventListener('error', rej); });
    const cdp = new CDP(ws);
    result.startMs = Date.now() - t0;
    result.engineProduct = version.Browser ?? null;
    await sleep(SETTLE_MS);
    result.stages.idle = measureTree(proc.pid); // about:blank, 1 target

    const { targetInfos } = await cdp.send('Target.getTargets');
    const first = targetInfos.find((t) => t.type === 'page');
    const openTab = async (url, existingTargetId) => {
      let targetId = existingTargetId;
      if (!targetId) {
        ({ targetId } = await cdp.send('Target.createTarget', { url: 'about:blank' }));
      }
      const { sessionId } = await cdp.send('Target.attachToTarget', { targetId, flatten: true });
      await cdp.send('Page.enable', {}, sessionId);
      const loaded = cdp.waitLoad(sessionId);
      const loadStart = Date.now();
      await cdp.send('Page.navigate', { url }, sessionId);
      await loaded;
      return Date.now() - loadStart;
    };

    result.loadsMs.push(await openTab(`${fixtureBase}/page?tab=1`, first.targetId));
    await sleep(SETTLE_MS);
    result.stages.tabs1 = measureTree(proc.pid);
    for (const target of [5, 10]) {
      const current = target === 5 ? 1 : 5;
      for (let i = current + 1; i <= target; i++) {
        result.loadsMs.push(await openTab(`${fixtureBase}/page?tab=${i}`));
      }
      await sleep(SETTLE_MS);
      result.stages[`tabs${target}`] = measureTree(proc.pid);
    }
    result.profileBytes = dirBytes(profile);
    await cdp.send('Browser.close').catch(() => {});
    ws.close();
    await sleep(600);
  } catch (e) {
    result.errors.push(String(e.message || e));
  } finally {
    await killTree(proc);
    rmSync(profile, { recursive: true, force: true });
  }
  return result;
}

// ---------- ringkasan ----------
function medianRange(values) {
  const v = [...values].sort((a, b) => a - b);
  if (!v.length) return null;
  const mid = Math.floor(v.length / 2);
  const median = v.length % 2 ? v[mid] : (v[mid - 1] + v[mid]) / 2;
  return { median: +median.toFixed(1), min: v[0], max: v[v.length - 1], n: v.length };
}

async function main() {
  if (!existsSync(OMPONG_BIN)) throw new Error(`biner ompong tidak ada: ${OMPONG_BIN} (build: cargo build --release -p ompong-linux)`);
  if (!existsSync(ENGINE)) throw new Error(`mesin chromium tidak ada: ${ENGINE}`);
  const engineVersion = spawnSync(ENGINE, ['--version'], { encoding: 'utf8' }).stdout.trim();
  const ompongVersion = spawnSync(OMPONG_BIN, ['--version'], { encoding: 'utf8' }).stdout.trim();
  const { server, port } = await startFixture();
  const fixtureBase = `http://127.0.0.1:${port}`;
  console.log(`fixture ${fixtureBase} html=${fixtureHtml.length}B css=${fixtureCss.length}B js=${fixtureJs.length}B json=${fixtureJson.length}B`);
  console.log(`ompong: ${OMPONG_BIN} (${ompongVersion})`);
  console.log(`mesin : ${ENGINE} (${engineVersion})`);

  const runs = [];
  for (let rep = 1; rep <= REPS; rep++) {
    const order = rep % 2 === 1 ? ['ompong', 'chromium-polos'] : ['chromium-polos', 'ompong'];
    for (const which of order) {
      const before = { loadavg: loadavg().map((x) => +x.toFixed(2)), freememMb: Math.round(freemem() / 1048576) };
      console.log(`rep ${rep} ${which} ... (load ${before.loadavg[0]}, free ${before.freememMb}MB)`);
      const r = which === 'ompong' ? await runOmpong(fixtureBase, rep) : await runChromium(fixtureBase, rep);
      r.hostBefore = before;
      runs.push(r);
      console.log(`  start=${r.startMs ?? '-'}ms idlePSS=${r.stages.idle?.pssMb ?? '-'}MB ` +
        `1tab=${r.stages.tabs1?.pssMb ?? '-'} 5tab=${r.stages.tabs5?.pssMb ?? '-'} 10tab=${r.stages.tabs10?.pssMb ?? '-'} ` +
        `loads=[${r.loadsMs.join(',')}] errors=${JSON.stringify(r.errors)}`);
      await sleep(1000);
    }
  }
  server.close();

  const disk = {
    ompongBinaryBytes: statSync(OMPONG_BIN).size,
    engineBinaryBytes: statSync(ENGINE).size,
    engineDirBytes: dirBytes(dirname(ENGINE)),
    distLinuxTarGzBytes: existsSync(join(ROOT, 'dist/Ompong-0.1.0-linux-x64.tar.gz'))
      ? statSync(join(ROOT, 'dist/Ompong-0.1.0-linux-x64.tar.gz')).size : null,
    distLinuxDirBytes: dirBytes(join(ROOT, 'dist/Ompong-0.1.0-linux-x64')),
    note: 'Paket Linux Ompong TIDAK membundel mesin Chromium; ia memakai mesin sistem. ' +
      'Disk mandiri Ompong = shell + mesin; disk marginal bila Chromium/Chrome sudah terpasang = shell saja.',
  };

  const summary = {};
  for (const browser of ['ompong', 'chromium-polos']) {
    const rs = runs.filter((r) => r.browser === browser && !r.errors.length);
    summary[browser] = {
      runsOk: rs.length,
      startMs: medianRange(rs.map((r) => r.startMs)),
      idlePssMb: medianRange(rs.map((r) => r.stages.idle.pssMb)),
      idleRssMb: medianRange(rs.map((r) => r.stages.idle.rssMb)),
      tabs1PssMb: medianRange(rs.map((r) => r.stages.tabs1.pssMb)),
      tabs5PssMb: medianRange(rs.map((r) => r.stages.tabs5.pssMb)),
      tabs10PssMb: medianRange(rs.map((r) => r.stages.tabs10.pssMb)),
      tabs10RssMb: medianRange(rs.map((r) => r.stages.tabs10.rssMb)),
      tabs10Processes: medianRange(rs.map((r) => r.stages.tabs10.processes)),
      cpuSecTotal: medianRange(rs.map((r) => r.stages.tabs10.cpuSec)),
      loadMsAllTabs: medianRange(rs.flatMap((r) => r.loadsMs)),
      profileBytes: medianRange(rs.map((r) => r.profileBytes)),
    };
  }

  const now = new Date();
  const dateStr = now.toISOString().slice(0, 10);
  const payload = {
    generatedAt: now.toISOString(),
    host: {
      kernel: release(), cpu: cpus()[0]?.model, cpuCount: cpus().length,
      totalMemMb: Math.round(totalmem() / 1048576),
      note: 'VM bersama; beban lain berjalan selama benchmark (lihat hostBefore tiap run). Angka waktu/RAM mengandung derau host.',
    },
    ompong: { binary: OMPONG_BIN.replace(homedir(), '~'), version: ompongVersion },
    engine: { binary: ENGINE.replace(homedir(), '~'), version: engineVersion },
    fixture: {
      url: `${fixtureBase}/page?tab=N`, htmlBytes: fixtureHtml.length, cssBytes: fixtureCss.length,
      jsBytes: fixtureJs.length, svgBytes: fixtureSvg.length, svgCount: 6, jsonBytes: fixtureJson.length,
      cache: 'no-store', note: 'Halaman fixture ringan-sedang buatan sendiri, bukan snapshot situs nyata.',
    },
    method: {
      reps: REPS, settleMs: SETTLE_MS, order: 'A/B bergantian tiap rep, profil segar tiap run',
      startDefinition: 'Ompong: spawn -> OMPONG_URL tercetak + GET /api/state 200 (termasuk pembuatan tab beranda awal). ' +
        'Chromium: spawn -> /json/version menjawab + WebSocket CDP tersambung (target about:blank awal). Definisi tidak identik; Ompong menanggung kerja ekstra tab awal.',
      idleDefinition: 'Ompong: beranda ompong://home 1 tab. Chromium: about:blank 1 target. Konten idle tidak identik.',
      loadDefinition: 'Ompong: POST nav/tab-new -> state tab loading=false dan judul fixture (Page.loadEventFired di sisi shell). ' +
        'Chromium: Page.navigate -> Page.loadEventFired. Tab dibuka berurutan satu per satu.',
      memory: 'Jumlah RSS dan PSS (smaps_rollup) seluruh pohon proses dari /proc setelah settle. PSS adalah angka utama (halaman bersama tidak dihitung ganda).',
      chromiumFlags: 'Meniru flag mesin Ompong; beda hanya --remote-debugging-port vs --remote-debugging-pipe.',
    },
    limits: [
      'Madify (Windows) TIDAK diukur: tidak bisa jalan di VM Linux ini. Tidak ada klaim vs Madify dari data ini.',
      'Chromium polos headless-shell bukan Brave/Edge/Chrome desktop: tanpa UI browser, tanpa ekstensi, tanpa layanan akun/sinkronisasi.',
      'UI shell Ompong tidak dirender jendela host dalam benchmark ini (tidak ada --open), jadi biaya render UI di jendela/browser host tidak terhitung dan RAM Ompong terukur adalah batas bawah untuk pemakaian nyata. Sebaliknya screencast tab aktif Ompong TETAP berjalan (Page.startScreencast jpeg q72 everyNthFrame=1, refresh_screencast di app.rs) walau tidak ada klien UI terhubung, jadi biaya encode frame tab aktif sudah termasuk dalam angka Ompong — dan itu salah satu tersangka overhead muat/CPU per tab.',
      'Shield Ompong aktif (default) dengan intersepsi Fetch per permintaan; Chromium polos tanpa pemblokir. Selisih muat halaman mencakup biaya fitur itu.',
      'Tidak ada tab-sleep/discard di kedua sisi selama pengukuran; 10 tab semuanya hidup. Fixture ringan; halaman nyata (YouTube/berita) jauh lebih berat.',
      'Host VM bersama dan sedang terbebani proses lain; rentang antar-rep menunjukkan deraunya. Jangan kutip median tanpa rentang.',
    ],
    disk,
    summary,
    runs,
  };

  mkdirSync(OUT_DIR, { recursive: true });
  const jsonPath = join(OUT_DIR, `benchmark-${dateStr}.json`);
  writeFileSync(jsonPath, JSON.stringify(payload, null, 2) + '\n');

  const csvRows = [['browser', 'rep', 'metric', 'value']];
  for (const r of runs) {
    csvRows.push([r.browser, r.rep, 'start_ms', r.startMs ?? '']);
    for (const [stage, m] of Object.entries(r.stages)) {
      csvRows.push([r.browser, r.rep, `${stage}_pss_mb`, m.pssMb]);
      csvRows.push([r.browser, r.rep, `${stage}_rss_mb`, m.rssMb]);
      csvRows.push([r.browser, r.rep, `${stage}_processes`, m.processes]);
      csvRows.push([r.browser, r.rep, `${stage}_cpu_sec`, m.cpuSec]);
    }
    r.loadsMs.forEach((v, i) => csvRows.push([r.browser, r.rep, `load_tab${i + 1}_ms`, v]));
    csvRows.push([r.browser, r.rep, 'profile_bytes', r.profileBytes ?? '']);
  }
  const csvPath = join(OUT_DIR, `benchmark-${dateStr}.csv`);
  writeFileSync(csvPath, csvRows.map((r) => r.join(',')).join('\n') + '\n');

  const fmt = (s, unit = '') => (s ? `${s.median}${unit} (${s.min}–${s.max}, n=${s.n})` : '-');
  const o = summary.ompong; const c = summary['chromium-polos'];
  const md = `# Hasil benchmark ${dateStr} — Ompong Linux vs Chromium polos headless (mesin sama)

Dihasilkan \`node benchmarks/run.mjs --reps ${REPS}\`. Data mentah: \`benchmark-${dateStr}.json\` + \`.csv\` di folder ini.
Median (rentang min–maks). PSS = RAM pohon proses, halaman bersama tidak dihitung ganda.

| Metrik | Ompong Linux | Chromium polos |
|---|---|---|
| Start sampai siap | ${fmt(o.startMs, ' ms')} | ${fmt(c.startMs, ' ms')} |
| Idle PSS (beranda vs about:blank) | ${fmt(o.idlePssMb, ' MB')} | ${fmt(c.idlePssMb, ' MB')} |
| Idle RSS | ${fmt(o.idleRssMb, ' MB')} | ${fmt(c.idleRssMb, ' MB')} |
| 1 tab fixture PSS | ${fmt(o.tabs1PssMb, ' MB')} | ${fmt(c.tabs1PssMb, ' MB')} |
| 5 tab fixture PSS | ${fmt(o.tabs5PssMb, ' MB')} | ${fmt(c.tabs5PssMb, ' MB')} |
| 10 tab fixture PSS | ${fmt(o.tabs10PssMb, ' MB')} | ${fmt(c.tabs10PssMb, ' MB')} |
| 10 tab fixture RSS | ${fmt(o.tabs10RssMb, ' MB')} | ${fmt(c.tabs10RssMb, ' MB')} |
| Proses pada 10 tab | ${fmt(o.tabs10Processes)} | ${fmt(c.tabs10Processes)} |
| CPU pohon proses total s.d. 10 tab | ${fmt(o.cpuSecTotal, ' dtk')} | ${fmt(c.cpuSecTotal, ' dtk')} |
| Muat halaman fixture per tab | ${fmt(o.loadMsAllTabs, ' ms')} | ${fmt(c.loadMsAllTabs, ' ms')} |
| Ukuran profil setelah run | ${fmt(o.profileBytes, ' B')} | ${fmt(c.profileBytes, ' B')} |
| Kenaikan PSS idle → 10 tab (dari median) | ${(o.tabs10PssMb.median - o.idlePssMb.median).toFixed(1)} MB | ${(c.tabs10PssMb.median - c.idlePssMb.median).toFixed(1)} MB |

Disk: biner shell Ompong ${disk.ompongBinaryBytes} B; biner mesin ${disk.engineBinaryBytes} B; folder mesin ${disk.engineDirBytes} B; ` +
    `paket dist Linux tar.gz ${disk.distLinuxTarGzBytes} B (tanpa mesin — mesin memakai Chromium sistem).

Batas: lihat field \`limits\` di JSON dan README benchmarks. Madify tidak diukur (Windows, tidak bisa di VM ini); ` +
    `Chromium polos bukan Brave/Edge; UI shell Ompong tidak dirender jendela host sehingga RAM Ompong adalah batas bawah.
`;
  const mdPath = join(OUT_DIR, `benchmark-${dateStr}-summary.md`);
  writeFileSync(mdPath, md);
  console.log(`\n${md}\nTertulis: ${jsonPath}\n          ${csvPath}\n          ${mdPath}`);
}

main().catch((e) => { console.error(e); process.exit(1); });
