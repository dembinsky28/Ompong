'use strict';
/* Content script ekstensi contoh: menandai halaman bahwa ekstensi aktif. */
(function () {
  window.__ompongExt = true;
  function addMarker() {
    if (document.getElementById('ompong-ext-marker')) return;
    var marker = document.createElement('div');
    marker.id = 'ompong-ext-marker';
    marker.textContent = 'Ekstensi contoh aktif';
    marker.style.cssText =
      'position:fixed;right:12px;bottom:12px;z-index:2147483647;' +
      'background:#14c8a8;color:#06231c;font:600 13px system-ui,sans-serif;' +
      'padding:8px 14px;border-radius:999px;box-shadow:0 8px 24px rgba(0,0,0,.35)';
    (document.body || document.documentElement).appendChild(marker);
  }
  if (document.body) addMarker();
  else document.addEventListener('DOMContentLoaded', addMarker);
})();
