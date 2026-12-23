import Foundation
import WebKit

@MainActor
final class BrowserTab: Identifiable, ObservableObject {
    let id = UUID()
    let webView: WKWebView
    let isPrivate: Bool
    @Published var title: String
    @Published var urlString = ""
    @Published var progress = 0.0
    @Published var isLoading = false
    private var observations: [NSKeyValueObservation] = []

    init(isPrivate: Bool) {
        self.isPrivate = isPrivate
        title = isPrivate ? "Tab privat" : "Tab baru"
        let config = WKWebViewConfiguration()
        if isPrivate { config.websiteDataStore = .nonPersistent() }
        config.allowsInlineMediaPlayback = true
        webView = WKWebView(frame: .zero, configuration: config)
        webView.allowsBackForwardNavigationGestures = true
        webView.customUserAgent = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) "
            + "AppleWebKit/605.1.15 (KHTML, like Gecko) Ompong/0.1.0 Mobile/15E148 Safari/604.1"
        observations = [
            webView.observe(\.title, options: [.new]) { [weak self] view, _ in
                Task { @MainActor in
                    if let title = view.title, !title.isEmpty { self?.title = title }
                }
            },
            webView.observe(\.url, options: [.new]) { [weak self] view, _ in
                Task { @MainActor in
                    self?.urlString = view.url?.absoluteString ?? ""
                }
            },
            webView.observe(\.estimatedProgress, options: [.new]) { [weak self] view, _ in
                Task { @MainActor in self?.progress = view.estimatedProgress }
            },
            webView.observe(\.isLoading, options: [.new]) { [weak self] view, _ in
                Task { @MainActor in self?.isLoading = view.isLoading }
            },
        ]
    }

    func load(_ url: URL) {
        if url.scheme == "ompong" {
            webView.loadHTMLString(Self.homeHTML(private: isPrivate), baseURL: nil)
            title = isPrivate ? "Tab privat" : "Tab baru"
            urlString = ""
            return
        }
        webView.load(URLRequest(url: url))
    }

    static func homeHTML(private isPrivate: Bool) -> String {
        """
        <!doctype html><html lang="id"><head><meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <style>body{background:#171221;color:#f2eefc;font-family:-apple-system;
        text-align:center;padding:14vh 20px 0}h1{font-size:40px;margin:0}
        .sub{color:#a99fc4;margin:8px 0 32px}.grid{display:grid;
        grid-template-columns:1fr 1fr;gap:12px}
        a{color:#f2eefc;text-decoration:none;background:#241b3a;
        border:1px solid #3a2d5c;border-radius:16px;padding:20px 8px}</style>
        </head><body><h1>Ompong</h1><div class="sub">\(isPrivate
            ? "Tab privat — riwayat dan data situs tidak disimpan."
            : "Ringan, gelap, Shield aktif sejak awal.")</div>
        <div class="grid"><a href="https://www.youtube.com">YouTube</a>
        <a href="https://open.spotify.com">Spotify</a>
        <a href="https://duckduckgo.com">DuckDuckGo</a>
        <a href="https://id.wikipedia.org">Wikipedia</a></div></body></html>
        """
    }
}

@MainActor
final class BrowserViewModel: NSObject, ObservableObject, WKNavigationDelegate,
    WKUIDelegate, WKDownloadDelegate {
    @Published var tabs: [BrowserTab] = []
    @Published var activeID: UUID?
    @Published var downloadMessage: String?

    var activeTab: BrowserTab? { tabs.first { $0.id == activeID } ?? tabs.first }

    func start() {
        guard tabs.isEmpty else { return }
        Task { await Shield.shared.prepare() }
        openTab()
    }

    @discardableResult
    func openTab(url: URL? = nil, isPrivate: Bool = false) -> BrowserTab {
        let tab = BrowserTab(isPrivate: isPrivate)
        tab.webView.navigationDelegate = self
        tab.webView.uiDelegate = self
        tabs.append(tab)
        activeID = tab.id
        tab.load(url ?? URL(string: "ompong://home")!)
        return tab
    }

    func closeTab(_ tab: BrowserTab) {
        tab.webView.stopLoading()
        tabs.removeAll { $0.id == tab.id }
        if tabs.isEmpty { openTab() } else if activeID == tab.id {
            activeID = tabs.last?.id
        }
    }

    func submitAddress(_ text: String) {
        guard let tab = activeTab,
              let url = resolveAddress(text,
                                       searchEngine: Store.shared.settings.searchEngine)
        else { return }
        tab.load(url)
    }

    // MARK: WKNavigationDelegate

    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
                 preferences: WKWebpagePreferences,
                 decisionHandler: @escaping (WKNavigationActionPolicy, WKWebpagePreferences) -> Void) {
        preferences.allowsContentJavaScript = !Store.shared.settings.blockScripts
        guard let url = navigationAction.request.url else {
            decisionHandler(.allow, preferences)
            return
        }
        if navigationAction.shouldPerformDownload {
            decisionHandler(.download, preferences)
            return
        }
        if Store.shared.settings.upgradeHTTPS, url.scheme == "http",
           let host = url.host, host != "localhost",
           var parts = URLComponents(url: url, resolvingAgainstBaseURL: false) {
            parts.scheme = "https"
            if let upgraded = parts.url {
                decisionHandler(.cancel, preferences)
                webView.load(URLRequest(url: upgraded))
                return
            }
        }
        Shield.shared.apply(to: webView, host: hostKey(url))
        decisionHandler(.allow, preferences)
    }

    func webView(_ webView: WKWebView, decidePolicyFor navigationResponse: WKNavigationResponse,
                 decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void) {
        decisionHandler(navigationResponse.canShowMIMEType ? .allow : .download)
    }

    func webView(_ webView: WKWebView, navigationAction: WKNavigationAction,
                 didBecome download: WKDownload) {
        download.delegate = self
    }

    func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse,
                 didBecome download: WKDownload) {
        download.delegate = self
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard let tab = tabs.first(where: { $0.webView === webView }),
              !tab.isPrivate, let url = webView.url?.absoluteString else { return }
        Store.shared.recordHistory(title: webView.title ?? tab.title, url: url)
    }

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                 for navigationAction: WKNavigationAction,
                 windowFeatures: WKWindowFeatures) -> WKWebView? {
        let isPrivate = tabs.first { $0.webView === webView }?.isPrivate ?? false
        return openTab(url: navigationAction.request.url, isPrivate: isPrivate).webView
    }

    // MARK: WKDownloadDelegate (ke Documents, terlihat di app Files)

    func download(_ download: WKDownload, decideDestinationUsing response: URLResponse,
                  suggestedFilename: String) async -> URL? {
        let folder = FileManager.default.urls(for: .documentDirectory,
                                              in: .userDomainMask).first!
        var destination = folder.appendingPathComponent(suggestedFilename)
        var counter = 1
        while FileManager.default.fileExists(atPath: destination.path) {
            let base = (suggestedFilename as NSString).deletingPathExtension
            let ext = (suggestedFilename as NSString).pathExtension
            destination = folder.appendingPathComponent(
                ext.isEmpty ? "\(base) (\(counter))" : "\(base) (\(counter)).\(ext)")
            counter += 1
        }
        downloadMessage = "Mengunduh \(destination.lastPathComponent)…"
        return destination
    }

    func downloadDidFinish(_ download: WKDownload) {
        downloadMessage = "Unduhan selesai — lihat app Files > Ompong."
    }

    func download(_ download: WKDownload, didFailWithError error: Error,
                  resumeData: Data?) {
        downloadMessage = "Unduhan gagal: \(error.localizedDescription)"
    }
}
