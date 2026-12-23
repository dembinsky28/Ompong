// Subset Safari Web Extension: hanya status + pesan native.
// Tidak ada declarativeNetRequest/background persisten ala Chrome di sini.
browser.runtime.onInstalled.addListener(() => {
  browser.storage.local.set({ shieldSubset: true });
});

browser.runtime.onMessage.addListener((message) => {
  if (message && message.type === "shield-status") {
    return browser.runtime.sendNativeMessage("id.sangdapa.ompong.extension", {
      type: "shield-status",
    });
  }
  return undefined;
});
