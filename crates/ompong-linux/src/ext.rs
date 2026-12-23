//! Runtime ekstensi subset Ompong Linux.
//!
//! SUBSET PERSIS yang didukung (jujur, bukan Chrome penuh):
//! - Pasang unpacked MV3/MV2 dari folder lokal (manifest.json dibaca dan
//!   divalidasi ompong-core; izin ditampilkan ke pengguna).
//! - content_scripts: matches (pola skema/host/path dengan `*`), js, run_at
//!   document_start/document_end/document_idle (didekati: bootstrap di awal
//!   dokumen, eksekusi menunggu DOMContentLoaded kecuali document_start).
//!   Script berjalan di main world halaman, BUKAN isolated world Chrome.
//! - action.default_popup / browser_action.default_popup: popup.html
//!   ditampilkan di panel shell dengan shim chrome.*.
//! - chrome.storage.local get/set/remove (tersimpan di profil), callback
//!   dan Promise.
//! - chrome.action.setBadgeText / browserAction.setBadgeText -> badge
//!   tombol ekstensi di toolbar shell.
//! - chrome.runtime.sendMessage popup<->content script tab aktif +
//!   chrome.runtime.onMessage.addListener (balasan sinkron/Promise).
//! - chrome.tabs.query({active:true}) -> tab aktif shell.
//! - chrome.runtime.id, chrome.runtime.getManifest() (name/version).
//!
//! TIDAK didukung: service worker/background, declarativeNetRequest,
//! webRequest, scripting API, side panel, options page runtime, Chrome Web
//! Store langsung, isolated world, host permission enforcement penuh.
//! Mesin chrome-headless-shell tidak memuat ekstensi Chrome; subset ini
//! dijalankan shell sendiri agar perilaku di atas benar-benar terbukti.

use crate::jsonx;
use crate::store::ExtRecord;
use ompong_core::extension::parse_manifest;
use ompong_core::json::{parse, Json};
use ompong_core::sha256::sha256;
use std::path::{Path, PathBuf};

/// ID gaya Chrome: 32 huruf a-p dari hash.
pub fn extension_id(name: &str, source_path: &str) -> String {
    let digest = sha256(format!("{name}\n{source_path}").as_bytes());
    digest
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .take(32)
        .map(|nibble| char::from(b'a' + nibble))
        .collect()
}

/// Cocokkan match pattern Chrome subset: `<scheme>://<host><path>`,
/// scheme `*` = http/https, host `*`, `*.domain`, atau persis; path glob `*`.
/// Cerminan Rust dari matcher JS di bootstrap; dipakai unit test dan
/// validasi sisi shell berikutnya.
#[allow(dead_code)]
pub fn match_pattern(pattern: &str, url: &str) -> bool {
    if pattern == "<all_urls>" {
        return url.starts_with("http://") || url.starts_with("https://");
    }
    let Some((scheme, rest)) = pattern.split_once("://") else {
        return false;
    };
    let Some((uscheme, urest)) = url.split_once("://") else {
        return false;
    };
    let scheme_ok = scheme == "*" && (uscheme == "http" || uscheme == "https") || scheme == uscheme;
    if !scheme_ok {
        return false;
    }
    let (phost, ppath) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/*"),
    };
    let (uhostport, upath) = match urest.find('/') {
        Some(i) => (&urest[..i], &urest[i..]),
        None => (urest, "/"),
    };
    let uhost = uhostport.split(':').next().unwrap_or(uhostport);
    let phost = phost.split(':').next().unwrap_or(phost);
    let host_ok = if phost == "*" {
        true
    } else if let Some(suffix) = phost.strip_prefix("*.") {
        uhost == suffix || uhost.ends_with(&format!(".{suffix}"))
    } else {
        uhost.eq_ignore_ascii_case(phost)
    };
    if !host_ok {
        return false;
    }
    let upath_only = upath.split(['?', '#']).next().unwrap_or(upath);
    glob_match(ppath, upath_only)
}

fn glob_match(pattern: &str, text: &str) -> bool {
    // Glob sederhana hanya '*', rekursi dibatasi panjang pola.
    fn inner(p: &[u8], t: &[u8]) -> bool {
        if p.is_empty() {
            return t.is_empty();
        }
        if p[0] == b'*' {
            for i in 0..=t.len() {
                if inner(&p[1..], &t[i..]) {
                    return true;
                }
            }
            return false;
        }
        !t.is_empty() && p[0] == t[0] && inner(&p[1..], &t[1..])
    }
    inner(pattern.as_bytes(), text.as_bytes())
}

/// Pasang unpacked dari folder sumber ke profil; kembalikan record.
pub fn install_unpacked(profile_dir: &Path, source: &Path) -> Result<ExtRecord, String> {
    let manifest_path = source.join("manifest.json");
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("manifest.json tidak terbaca di {}: {e}", source.display()))?;
    let manifest = parse_manifest(&text)?;
    let raw = parse(&text)?;
    let id = extension_id(&manifest.name, &source.to_string_lossy());
    let rel = format!("extensions/{id}");
    let dest = profile_dir.join(&rel);
    if dest.exists() {
        std::fs::remove_dir_all(&dest).map_err(|e| format!("bersihkan ekstensi lama: {e}"))?;
    }
    copy_dir(source, &dest)?;
    let popup = raw
        .get("action")
        .and_then(|a| jsonx::get_str(a, "default_popup"))
        .or_else(|| {
            raw.get("browser_action")
                .and_then(|a| jsonx::get_str(a, "default_popup"))
        })
        .map(str::to_string);
    Ok(ExtRecord {
        id,
        dir: rel,
        name: manifest.name,
        version: manifest.version,
        description: manifest.description,
        enabled: true,
        badge: String::new(),
        popup,
        permissions: manifest.permissions,
        host_permissions: manifest.host_permissions,
        content_scripts: raw
            .get("content_scripts")
            .and_then(Json::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default(),
        storage: jsonx::obj(vec![]),
    })
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if name == ".git" || name == "node_modules" {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else if from.is_file() {
            std::fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn ext_dir(profile_dir: &Path, record: &ExtRecord) -> PathBuf {
    profile_dir.join(&record.dir)
}

/// Shim chrome.* yang disuntikkan ke popup dan content script.
/// `api_base` = http://127.0.0.1:PORT, token untuk otorisasi shell.
pub fn shim_js(ext_id: &str, api_base: &str, token: &str, name: &str, version: &str) -> String {
    format!(
        r#"(function(){{
  if (window.__ompongShim && window.__ompongShim['{ext_id}']) return;
  window.__ompongShim = window.__ompongShim || {{}};
  window.__ompongShim['{ext_id}'] = true;
  var listeners = [];
  window.__ompongExtListeners = window.__ompongExtListeners || {{}};
  window.__ompongExtListeners['{ext_id}'] = listeners;
  function call(method, args) {{
    return fetch('{api_base}/api/ext/api', {{method:'POST',
      headers:{{'Content-Type':'application/json','X-Ompong-Token':'{token}'}},
      body: JSON.stringify({{extId:'{ext_id}', method:method, args:args||{{}}}})}})
      .then(function(r){{ return r.json(); }})
      .then(function(j){{ if (j && j.error) throw new Error(j.error); return j ? j.result : undefined; }});
  }}
  function dual(promise, cb) {{
    if (typeof cb === 'function') {{ promise.then(function(v){{cb(v);}}, function(){{cb(undefined);}}); return undefined; }}
    return promise;
  }}
  var api = {{
    runtime: {{
      id: '{ext_id}',
      getManifest: function(){{ return {{name:{name_json}, version:{version_json}, manifest_version:3}}; }},
      sendMessage: function(msg, cb) {{ return dual(call('runtime.sendMessage', {{message: msg}}), cb); }},
      onMessage: {{ addListener: function(fn){{ listeners.push(fn); }} }}
    }},
    storage: {{ local: {{
      get: function(keys, cb) {{ return dual(call('storage.get', {{keys: keys === undefined ? null : keys}}), cb); }},
      set: function(items, cb) {{ return dual(call('storage.set', {{items: items}}), cb); }},
      remove: function(keys, cb) {{ return dual(call('storage.remove', {{keys: keys}}), cb); }}
    }} }},
    action: {{
      setBadgeText: function(details, cb) {{ return dual(call('action.setBadgeText', {{text: (details&&details.text)||''}}), cb); }},
      setBadgeBackgroundColor: function(details, cb) {{ return dual(Promise.resolve(), cb); }}
    }},
    tabs: {{
      query: function(queryInfo, cb) {{ return dual(call('tabs.query', {{query: queryInfo||{{}}}}), cb); }}
    }}
  }};
  api.browserAction = api.action;
  // Gabung dengan chrome yang mungkin sudah ada di halaman (jangan timpa total).
  try {{
    var existing = window.chrome || {{}};
    existing.runtime = api.runtime; existing.storage = api.storage;
    existing.action = api.action; existing.browserAction = api.browserAction;
    existing.tabs = api.tabs;
    window.chrome = existing;
  }} catch (e) {{ window.chrome = api; }}
  // Terima pesan dari popup lewat shell (postMessage dari UI induk).
  window.addEventListener('message', function(ev) {{
    var d = ev.data;
    if (!d || d.__ompongExtMessage !== '{ext_id}') return;
    listeners.forEach(function(fn){{ try {{ fn(d.message, {{id:'{ext_id}'}}, function(){{}}); }} catch(e){{}} }});
  }});
  // Dipanggil shell (Runtime.evaluate) untuk popup -> content script.
  window.__ompongDeliver = window.__ompongDeliver || function(extId, message) {{
    var fns = (window.__ompongExtListeners || {{}})[extId] || [];
    return new Promise(function(resolve) {{
      var done = false;
      function reply(v) {{ if (!done) {{ done = true; resolve(v === undefined ? null : v); }} }}
      var async = false;
      fns.forEach(function(fn) {{
        try {{ if (fn(message, {{id: extId}}, reply) === true) async = true; }} catch (e) {{}}
      }});
      if (!async) setTimeout(function(){{ reply(null); }}, 50);
      setTimeout(function(){{ reply(null); }}, 3000);
    }});
  }};
}})();"#,
        name_json = jsonx::to_string(&jsonx::s(name)),
        version_json = jsonx::to_string(&jsonx::s(version)),
    )
}

/// Bootstrap content script untuk satu tab: berisi semua ekstensi aktif,
/// memeriksa match pattern di sisi JS terhadap location.href saat dokumen
/// mulai, lalu menjalankan script sesuai run_at.
pub fn bootstrap_js(
    profile_dir: &Path,
    extensions: &[ExtRecord],
    api_base: &str,
    token: &str,
) -> String {
    let mut out = format!(
        "(function(){{ if(window.__ompongBootstrap) return; window.__ompongBootstrap=true;\n\
         if(location.href.indexOf({})===0) return;\n",
        jsonx::to_string(&jsonx::s(&format!("{api_base}/ext/")))
    );
    out.push_str(
        "\
         function matchPat(pat,url){ if(pat==='<all_urls>') return /^https?:/.test(url);\
         var m=pat.match(/^(\\*|https?|file|ftp):\\/\\/([^\\/]*)(\\/.*)?$/); if(!m) return false;\
         var u; try{u=new URL(url);}catch(e){return false;}\
         if(m[1]==='*'){ if(u.protocol!=='http:'&&u.protocol!=='https:') return false; }\
         else if(u.protocol!==m[1]+':') return false;\
         var ph=m[2].split(':')[0]; var uh=u.hostname;\
         if(ph!=='*'){ if(ph.indexOf('*.')===0){ var suf=ph.slice(2); if(uh!==suf && !uh.endsWith('.'+suf)) return false; }\
         else if(uh.toLowerCase()!==ph.toLowerCase()) return false; }\
         var pp=m[3]||'/*'; var re=new RegExp('^'+pp.split('*').map(function(s){return s.replace(/[.*+?^${}()|[\\]\\\\]/g,'\\\\$&');}).join('.*')+'$');\
         return re.test(u.pathname); }\n",
    );
    for ext in extensions.iter().filter(|e| e.enabled) {
        for script in &ext.content_scripts {
            let matches = script
                .get("matches")
                .map(Json::string_list)
                .unwrap_or_default();
            let files = script.get("js").map(Json::string_list).unwrap_or_default();
            let run_at = jsonx::get_str(script, "run_at").unwrap_or("document_idle");
            let mut code = String::new();
            code.push_str(&shim_js(&ext.id, api_base, token, &ext.name, &ext.version));
            code.push('\n');
            for file in &files {
                let path = ext_dir(profile_dir, ext).join(file);
                if let Ok(text) = std::fs::read_to_string(&path) {
                    code.push_str(&format!(
                        "try{{\n{text}\n}}catch(e){{console.error('[ompong-ext {}]',e);}}\n",
                        ext.name
                    ));
                }
            }
            let matches_json =
                jsonx::to_string(&jsonx::arr(matches.iter().map(|m| jsonx::s(m)).collect()));
            let code_json = jsonx::to_string(&jsonx::s(&code));
            out.push_str(&format!(
                "(function(){{ var pats={matches_json}; var ok=pats.some(function(p){{return matchPat(p,location.href);}}); if(!ok) return;\n\
                 var run=function(){{ (0,eval)({code_json}); }};\n"
            ));
            if run_at == "document_start" {
                out.push_str("run(); })();\n");
            } else {
                out.push_str(
                    "if(document.readyState==='loading') document.addEventListener('DOMContentLoaded',run); else run(); })();\n",
                );
            }
        }
    }
    out.push_str("})();");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_patterns() {
        assert!(match_pattern(
            "https://youtube.com/*",
            "https://youtube.com/watch?v=1"
        ));
        assert!(match_pattern(
            "*://*.example.com/*",
            "http://a.example.com/x"
        ));
        assert!(match_pattern("*://*.example.com/*", "https://example.com/"));
        assert!(!match_pattern(
            "https://youtube.com/*",
            "https://evil-youtube.com/"
        ));
        assert!(!match_pattern(
            "https://youtube.com/*",
            "http://youtube.com/"
        ));
        assert!(match_pattern("<all_urls>", "https://a.b/c"));
        assert!(!match_pattern("<all_urls>", "file:///etc/passwd"));
    }
}
