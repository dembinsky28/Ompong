'use strict';
/* Ompong Browser — prototype shell fungsional.
   State tab, iframe per tab live, governor tidur/buang, Shield panel,
   ekstensi contoh, bookmark/riwayat/settings di localStorage.
   API publik: window.Ompong (tombol UI memanggil API yang sama). */

const $ = (id) => document.getElementById(id);
const now = () => Date.now();

if (!window.__shieldCounts) window.__shieldCounts = { ads: 0, trackers: 0, total: 0 };
if (typeof window.__governorMs !== 'number') window.__governorMs = 30000;

/* ---------- penyimpanan ---------- */
const LS = { bookmarks: 'ompong.bookmarks', history: 'ompong.history', settings: 'ompong.settings' };
function lsGet(key, fallback) {
  try { const v = localStorage.getItem(key); return v == null ? fallback : JSON.parse(v); }
  catch { return fallback; }
}
function lsSet(key, value) { try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* abaikan */ } }

const state = {
  tabs: [],            // {id,title,url,history[],hIndex,state,private,lastUsed,iframe}
  activeId: null,
  nextId: 1,
  bookmarks: lsGet(LS.bookmarks, []),
  history: lsGet(LS.history, []),
  settings: Object.assign({ theme: 'dark', shieldEnabled: true }, lsGet(LS.settings, {})),
  shield: { perSite: {} },
  extension: { installed: false, badge: '', name: '', permissions: [] },
};

/* ---------- util URL ---------- */
function normalizeInput(raw) {
  const input = String(raw == null ? '' : raw).trim();
  if (!input) return 'about:blank';
  if (/^[a-z][a-z0-9+.-]*:/i.test(input)) return input;                    // https:, about:, ompong:
  if (input.startsWith('/') || input.startsWith('./') || input.startsWith('../') ||
      input.startsWith('#') || input.startsWith('?')) return input;        // relatif
  if (!/\s/.test(input) && /^localhost(:\d+)?([/?#]|$)/i.test(input)) return 'http://' + input;
  if (!/\s/.test(input) && input.includes('.')) return 'https://' + input; // domain
  return 'https://duckduckgo.com/?q=' + encodeURIComponent(input);        // kata kunci
}
function hostOf(url) {
  try {
    const u = new URL(url, location.href);
    if (u.pathname === '/video') return 'youtube.com';        // fixture mirip YouTube
    if (u.pathname === '/music') return 'open.spotify.com';   // fixture mirip Spotify
    return u.hostname || 'tab-baru';
  } catch { return 'tab-baru'; }
}
function titleOf(url) {
  if (!url || url === 'about:blank') return 'Tab baru';
  return hostOf(url);
}
const activeTab = () => state.tabs.find((t) => t.id === state.activeId) || null;
const tabById = (id) => state.tabs.find((t) => t.id === id) || null;

const HOME_SRCDOC = '<!doctype html><html lang="id"><head><meta charset="utf-8"><title>Tab baru</title>' +
  '<style>body{margin:0;height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px;' +
  'background:linear-gradient(180deg,#0d1030,#23205c 38%,#4b2a72 62%,#a03d63 82%,#e0683c);color:#f4f2fa;' +
  'font-family:"Segoe UI","Noto Sans",system-ui,sans-serif}h1{font-size:56px;margin:0;font-weight:600}' +
  'p{margin:0;color:rgba(244,242,250,.85);font-size:16px}</style></head>' +
  '<body><h1>Ompong</h1><p>Cari di web atau ketik alamat di bilah alamat.</p></body></html>';

/* ---------- iframe per tab ---------- */
function loadIntoIframe(tab) {
  const f = tab.iframe;
  if (!f) return;
  tab.expectLoad = tab.url;
  if (tab.url === 'about:blank') { f.removeAttribute('src'); f.srcdoc = HOME_SRCDOC; }
  else { f.removeAttribute('srcdoc'); f.src = tab.url; }
}
function createIframe(tab) {
  const f = document.createElement('iframe');
  f.className = 'tab-frame';
  f.dataset.tabId = String(tab.id);
  f.title = tab.title;
  f.setAttribute('allow', 'autoplay; fullscreen; encrypted-media; picture-in-picture');
  f.addEventListener('load', () => onIframeLoad(tab));
  tab.iframe = f;
  $('viewport').appendChild(f);
  loadIntoIframe(tab);
  syncIframeVisibility();
  return f;
}
function onIframeLoad(tab) {
  // Judul + navigasi di dalam iframe (klik tautan) untuk halaman same-origin.
  try {
    const doc = tab.iframe.contentDocument;
    const loc = tab.iframe.contentWindow.location;
    if (doc && doc.title) tab.title = doc.title;
    const here = loc.pathname + loc.search + loc.hash;
    const expected = new URL(tab.url, location.href);
    const expectedHere = expected.pathname + expected.search + expected.hash;
    if (loc.protocol.startsWith('http') && here !== expectedHere && loc.href !== tab.url) {
      // Pengguna mengeklik tautan di dalam halaman: catat sebagai navigasi baru,
      // kecuali ini muatan yang memang kita minta (expectLoad).
      const asked = tab.expectLoad ? new URL(tab.expectLoad, location.href) : null;
      if (!asked || (asked.pathname + asked.search + asked.hash) !== here) {
        tab.url = here;
        tab.history = tab.history.slice(0, tab.hIndex + 1);
        tab.history.push(here);
        tab.hIndex = tab.history.length - 1;
        recordHistory(tab);
      }
    }
  } catch { /* cross-origin: judul dari host saja */ }
  tab.expectLoad = null;
  if (!tab.private) {
    const entry = [...state.history].reverse().find((h) => h.url === tab.url);
    if (entry && entry.title !== tab.title) { entry.title = tab.title; lsSet(LS.history, state.history); }
  }
  if (state.extension.installed) injectExtension(tab);
  renderTabs(); renderToolbar();
}
function syncIframeVisibility() {
  for (const t of state.tabs) {
    if (t.iframe) t.iframe.classList.toggle('hidden', t.id !== state.activeId || t.state !== 'live');
  }
}

/* ---------- riwayat & bookmark ---------- */
function recordHistory(tab) {
  if (tab.private || !tab.url || tab.url === 'about:blank') return;
  const last = state.history[state.history.length - 1];
  if (last && last.url === tab.url) { last.title = tab.title; }
  else state.history.push({ title: tab.title, url: tab.url, time: now() });
  state.history = state.history.slice(-200);
  lsSet(LS.history, state.history);
}
function addBookmark() {
  const tab = activeTab();
  if (!tab || tab.url === 'about:blank') return state.bookmarks;
  if (!state.bookmarks.some((b) => b.url === tab.url)) {
    state.bookmarks.push({ title: tab.title || titleOf(tab.url), url: tab.url });
    lsSet(LS.bookmarks, state.bookmarks);
  }
  renderBookmarks(); renderToolbar();
  return state.bookmarks;
}

/* ---------- tab ---------- */
function newTab(url, opts) {
  const target = normalizeInput(url == null ? 'about:blank' : url);
  const tab = {
    id: state.nextId++, title: titleOf(target), url: target,
    history: [target], hIndex: 0, state: 'live',
    private: !!(opts && opts.private), lastUsed: now(), iframe: null, expectLoad: null,
  };
  state.tabs.push(tab);
  createIframe(tab);
  activateTab(tab.id);
  recordHistory(tab);
  renderAll();
  return tab.id;
}
function closeTab(id) {
  const idx = state.tabs.findIndex((t) => t.id === id);
  if (idx < 0) return false;
  const [tab] = state.tabs.splice(idx, 1);
  if (tab.iframe) tab.iframe.remove();
  if (state.activeId === id) {
    state.activeId = null;
    const next = state.tabs[Math.min(idx, state.tabs.length - 1)];
    if (next) activateTab(next.id);
    else newTab('about:blank');
  }
  renderAll();
  return true;
}
function activateTab(id) {
  const tab = tabById(id);
  if (!tab) return null;
  const prev = activeTab();
  if (prev && prev.id !== id) prev.lastUsed = now();   // mulai hitung idle sejak ditinggal
  state.activeId = id;
  tab.lastUsed = now();
  tab.state = 'live';                                   // bangun dari tidur/dibuang
  if (!tab.iframe) createIframe(tab);                   // tab dibuang: muat ulang
  syncIframeVisibility();
  renderAll();
  return tab.id;
}
function navigate(url) {
  const tab = activeTab();
  if (!tab) return null;
  const target = normalizeInput(url);
  tab.url = target;
  tab.title = titleOf(target);
  tab.history = tab.history.slice(0, tab.hIndex + 1);
  if (tab.history[tab.history.length - 1] !== target) tab.history.push(target);
  tab.hIndex = tab.history.length - 1;
  tab.state = 'live';
  tab.lastUsed = now();
  if (!tab.iframe) createIframe(tab); else loadIntoIframe(tab);
  recordHistory(tab);
  renderAll();
  return target;
}
function goHistory(delta) {
  const tab = activeTab();
  if (!tab) return null;
  const idx = tab.hIndex + delta;
  if (idx < 0 || idx >= tab.history.length) return tab.url;
  tab.hIndex = idx;
  tab.url = tab.history[idx];
  tab.title = titleOf(tab.url);
  tab.state = 'live';
  tab.lastUsed = now();
  if (!tab.iframe) createIframe(tab); else loadIntoIframe(tab);
  renderAll();
  return tab.url;
}
const back = () => goHistory(-1);
const forward = () => goHistory(1);
function reload() {
  const tab = activeTab();
  if (!tab) return null;
  tab.state = 'live';
  tab.lastUsed = now();
  if (!tab.iframe) createIframe(tab);
  else {
    try { tab.expectLoad = tab.url; tab.iframe.contentWindow.location.reload(); }
    catch { loadIntoIframe(tab); }
  }
  renderAll();
  return tab.url;
}
function togglePrivate(value) {
  const tab = activeTab();
  if (!tab) return false;
  tab.private = typeof value === 'boolean' ? value : !tab.private;
  renderAll();
  return tab.private;
}
function newPrivateTab(url) { return newTab(url == null ? 'about:blank' : url, { private: true }); }

/* ---------- Shield ---------- */
function shieldCounts() {
  const c = window.__shieldCounts || {};
  const ads = Number(c.ads) || 0, trackers = Number(c.trackers) || 0;
  const total = Number(c.total) || (ads + trackers);
  return { ads, trackers, total };
}
function setShieldEnabled(host, enabled) {
  state.shield.perSite[String(host)] = !!enabled;
  renderShield();
  return state.shield.perSite[String(host)];
}
function shieldEnabledFor(host) { return state.shield.perSite[host] !== false; }
function renderShield() {
  const counts = shieldCounts();
  $('shield-badge').textContent = String(counts.total);
  $('shield-total').textContent = String(counts.total);
  $('shield-ads').textContent = 'Iklan ' + counts.ads;
  $('shield-trackers').textContent = 'Pelacak ' + counts.trackers;
  const tab = activeTab();
  const host = tab ? hostOf(tab.url) : '—';
  const on = shieldEnabledFor(host);
  $('shield-site').textContent = host + ' · ' + (on ? 'aktif di situs ini' : 'nonaktif di situs ini');
  $('shield-toggle-site').textContent = host;
  $('shield-toggle').checked = on;
}
function openShieldPanel() {
  $('extension-popup').classList.add('hidden');
  $('shield-panel').classList.remove('hidden');
  renderShield();
  return shieldCounts();
}

/* ---------- ekstensi contoh ---------- */
let contentScriptText = null;
async function injectExtension(tab) {
  if (!tab || !tab.iframe) return;
  try {
    if (contentScriptText == null) {
      const r = await fetch('/extension-example/content.js');
      contentScriptText = r.ok ? await r.text() : '';
    }
    if (!contentScriptText) return;
    const doc = tab.iframe.contentDocument;
    if (!doc || doc.getElementById('ompong-ext-marker')) return;
    const s = doc.createElement('script');
    s.textContent = contentScriptText;
    (doc.body || doc.documentElement).appendChild(s);
  } catch { /* cross-origin: content script asli disuntik core, bukan shell web */ }
}
async function installExtension() {
  const status = $('extension-status');
  const btn = $('install-extension-btn');
  status.className = 'status';
  status.textContent = 'Memvalidasi manifest…';
  btn.disabled = true;
  try {
    const manifestRes = await fetch('/extension-example/manifest.json');
    const manifestText = await manifestRes.text();
    let manifest = {};
    try { manifest = JSON.parse(manifestText); } catch { /* validator yang menilai */ }
    const res = await fetch('/api/validate-extension', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ manifestText }),
    });
    const data = await res.json().catch(() => ({}));
    const ok = res.ok && data && data.ok !== false && data.valid !== false && !data.error;
    if (!ok) {
      const msg = (data && (data.error || (Array.isArray(data.errors) && data.errors.join('; ')))) ||
        ('Validasi gagal (HTTP ' + res.status + ')');
      status.className = 'status err';
      status.textContent = msg;
      $('extension-popup').classList.remove('hidden');
      return { ok: false, status: res.status, error: msg, result: data };
    }
    const permissions = [].concat(manifest.permissions || [], manifest.host_permissions || []);
    state.extension = {
      installed: true, badge: '1',
      name: manifest.name || data.name || 'Ompong Contoh',
      permissions,
    };
    $('extension-badge').textContent = '1';
    $('extension-badge').classList.remove('hidden');
    $('extension-name').textContent = state.extension.name;
    $('extension-sub').textContent = 'Terpasang · Manifest V' + (manifest.manifest_version || 3);
    $('extension-permissions').innerHTML =
      '<b>Izin:</b> ' + permissions.map((p) => String(p).replace(/</g, '&lt;')).join(', ');
    status.textContent = 'Ekstensi terpasang.';
    btn.textContent = 'Terpasang';
    $('shield-panel').classList.add('hidden');
    $('extension-popup').classList.remove('hidden');
    const tab = activeTab();
    if (tab && tab.iframe && tab.iframe.contentWindow) {
      tab.iframe.contentWindow.postMessage(
        { type: 'ompong-extension-installed', name: state.extension.name }, '*');
    }
    await injectExtension(tab);
    return { ok: true, name: state.extension.name, permissions, result: data };
  } catch (err) {
    status.className = 'status err';
    status.textContent = 'Gagal memasang: ' + err.message;
    $('extension-popup').classList.remove('hidden');
    return { ok: false, error: String(err && err.message || err) };
  } finally {
    btn.disabled = state.extension.installed;
  }
}

/* ---------- settings ---------- */
function setSetting(key, value) {
  state.settings[key] = value;
  lsSet(LS.settings, state.settings);
  return value;
}

/* ---------- governor: tidur lalu buang tab nonaktif ---------- */
function governorTick() {
  const threshold = typeof window.__governorMs === 'number' && window.__governorMs > 0
    ? window.__governorMs : 30000;
  const t = now();
  let changed = false;
  for (const tab of state.tabs) {
    if (tab.id === state.activeId) { tab.lastUsed = t; continue; }
    const idle = t - tab.lastUsed;
    if (idle > threshold * 3 && tab.state !== 'discarded') {
      tab.state = 'discarded';
      if (tab.iframe) { tab.iframe.remove(); tab.iframe = null; }
      changed = true;
    } else if (idle > threshold && tab.state === 'live') {
      tab.state = 'suspended';
      if (tab.iframe) tab.iframe.classList.add('hidden');
      changed = true;
    }
  }
  if (changed) { syncIframeVisibility(); renderTabs(); }
  renderShieldBadgeAndMemory();
}
function memoryEstimateMb() {
  let mb = 84;
  for (const t of state.tabs) mb += t.state === 'live' ? 48 : t.state === 'suspended' ? 6 : 0;
  return mb;
}
function renderShieldBadgeAndMemory() {
  $('shield-badge').textContent = String(shieldCounts().total);
  $('memory-text').textContent = memoryEstimateMb() + ' MB';
}

/* ---------- render UI ---------- */
function renderTabs() {
  const wrap = $('tabs');
  wrap.innerHTML = '';
  for (const tab of state.tabs) {
    const el = document.createElement('button');
    el.className = 'tab' + (tab.id === state.activeId ? ' active' : '') +
      (tab.private ? ' private' : '') + (tab.state !== 'live' ? ' sleep' : '');
    el.dataset.tabId = String(tab.id);
    el.dataset.state = tab.state;
    el.setAttribute('role', 'tab');
    el.title = tab.url;
    const title = document.createElement('span');
    title.className = 'tab-title';
    title.textContent = tab.title || titleOf(tab.url);
    el.appendChild(title);
    if (tab.state === 'suspended' || tab.state === 'discarded') {
      const label = document.createElement('span');
      label.className = 'tab-state';
      label.textContent = tab.state === 'suspended' ? 'Tidur' : 'Dibuang';
      el.appendChild(label);
    }
    const close = document.createElement('span');
    close.className = 'tab-close';
    close.textContent = '×';
    close.title = 'Tutup tab';
    close.addEventListener('click', (e) => { e.stopPropagation(); closeTab(tab.id); });
    el.appendChild(close);
    el.addEventListener('click', () => activateTab(tab.id));
    wrap.appendChild(el);
  }
}
function renderToolbar() {
  const tab = activeTab();
  const input = $('address-bar');
  if (tab && document.activeElement !== input) {
    input.value = tab.url === 'about:blank' ? '' : tab.url;
  }
  $('back-btn').classList.toggle('dim', !tab || tab.hIndex <= 0);
  $('forward-btn').classList.toggle('dim', !tab || tab.hIndex >= tab.history.length - 1);
  $('private-btn').classList.toggle('on', !!(tab && tab.private));
  $('bookmark-btn').classList.toggle('on',
    !!(tab && state.bookmarks.some((b) => b.url === tab.url)));
  $('bookmark-btn').textContent =
    tab && state.bookmarks.some((b) => b.url === tab.url) ? '★' : '☆';
  renderShieldBadgeAndMemory();
}
function renderBookmarks() {
  const bar = $('bookmark-bar');
  bar.innerHTML = '';
  if (!state.bookmarks.length) {
    const span = document.createElement('span');
    span.className = 'empty';
    span.textContent = 'Belum ada bookmark — klik ☆ di bilah alamat';
    bar.appendChild(span);
    return;
  }
  for (const b of state.bookmarks) {
    const el = document.createElement('button');
    el.className = 'bookmark';
    el.title = b.url;
    const fav = document.createElement('i');
    fav.className = 'fav';
    fav.textContent = (b.title || b.url || '?').trim().charAt(0).toUpperCase();
    const label = document.createElement('span');
    label.textContent = b.title || b.url;
    el.append(fav, label);
    el.addEventListener('click', () => navigate(b.url));
    bar.appendChild(el);
  }
}
function renderAll() { renderTabs(); renderToolbar(); renderBookmarks(); renderShield(); }

/* ---------- state untuk harness ---------- */
function getState() {
  return {
    tabs: state.tabs.map((t) => ({
      id: t.id, title: t.title, url: t.url, state: t.state, private: t.private,
    })),
    activeId: state.activeId,
    bookmarks: state.bookmarks.map((b) => ({ title: b.title, url: b.url })),
    history: state.history.map((h) => ({ title: h.title, url: h.url, time: h.time })),
    settings: Object.assign({}, state.settings),
    shield: { counts: shieldCounts(), perSite: Object.assign({}, state.shield.perSite) },
    extension: { installed: state.extension.installed, badge: state.extension.badge },
  };
}

/* ---------- wiring UI -> API yang sama ---------- */
$('new-tab-btn').addEventListener('click', () => newTab('about:blank'));
$('back-btn').addEventListener('click', () => back());
$('forward-btn').addEventListener('click', () => forward());
$('reload-btn').addEventListener('click', () => reload());
$('home-btn').addEventListener('click', () => navigate('about:blank'));
$('bookmark-btn').addEventListener('click', () => addBookmark());
$('private-btn').addEventListener('click', () => togglePrivate());
$('address-bar').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') { e.preventDefault(); navigate(e.target.value); e.target.blur(); }
});
$('shield-btn').addEventListener('click', () => {
  if ($('shield-panel').classList.contains('hidden')) openShieldPanel();
  else $('shield-panel').classList.add('hidden');
});
$('shield-toggle').addEventListener('change', (e) => {
  const tab = activeTab();
  setShieldEnabled(tab ? hostOf(tab.url) : 'tab-baru', e.target.checked);
});
$('extension-btn').addEventListener('click', () => {
  $('shield-panel').classList.add('hidden');
  $('extension-popup').classList.toggle('hidden');
});
$('install-extension-btn').addEventListener('click', () => installExtension());
document.addEventListener('click', (e) => {
  const inPanel = e.target.closest('#shield-panel, #extension-popup, #shield-btn, #extension-btn');
  if (!inPanel) {
    $('shield-panel').classList.add('hidden');
    $('extension-popup').classList.add('hidden');
  }
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    $('shield-panel').classList.add('hidden');
    $('extension-popup').classList.add('hidden');
  }
});

window.Ompong = {
  newTab, closeTab, activateTab, navigate, back, forward, reload,
  addBookmark, togglePrivate, newPrivateTab, setShieldEnabled,
  installExtension, openShieldPanel, setSetting, getState,
};

newTab('about:blank');
setInterval(governorTick, 500);
