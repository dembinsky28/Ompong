// Kosmetik ringan untuk slot iklan/upsell yang jelas (subset).
// Pemblokiran jaringan dilakukan WKContentRuleList di app utama, bukan di sini.
(() => {
  const selectors = [
    "ytd-ad-slot-renderer",
    "ytd-display-ad-renderer",
    "ytd-banner-promo-renderer",
    "#masthead-ad",
    '[data-testid="ad-slot"]',
  ];
  const style = document.createElement("style");
  style.textContent = selectors.join(",") + "{display:none !important}";
  document.documentElement.appendChild(style);
})();
