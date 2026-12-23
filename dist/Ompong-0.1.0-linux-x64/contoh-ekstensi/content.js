'use strict';
/* Content script fixture: penanda DOM, badge, storage, balas pesan popup. */
(function () {
  window.__ompongUji = true;
  function addMarker() {
    if (document.getElementById('ompong-uji-marker')) return;
    var marker = document.createElement('div');
    marker.id = 'ompong-uji-marker';
    marker.textContent = 'Ekstensi Ompong Uji aktif';
    marker.style.cssText =
      'position:fixed;right:12px;bottom:12px;z-index:2147483647;' +
      'background:#14c8a8;color:#06231c;font:600 13px system-ui,sans-serif;' +
      'padding:8px 14px;border-radius:999px;box-shadow:0 8px 24px rgba(0,0,0,.35)';
    (document.body || document.documentElement).appendChild(marker);
  }
  if (document.body) addMarker();
  else document.addEventListener('DOMContentLoaded', addMarker);

  chrome.action.setBadgeText({ text: '7' });
  chrome.storage.local.set({ dariContent: 'halo-storage' });
  chrome.runtime.onMessage.addListener(function (msg, sender, sendResponse) {
    if (msg && msg.jenis === 'ping') {
      sendResponse({ jenis: 'pong', url: location.href });
      return true;
    }
  });
})();
