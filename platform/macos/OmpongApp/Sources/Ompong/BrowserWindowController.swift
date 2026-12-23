import AppKit
import WebKit

@MainActor
final class Tab {
    let id = UUID()
    let webView: WKWebView
    let isPrivate: Bool
    var title = "Tab baru"
    init(webView: WKWebView, isPrivate: Bool) {
        self.webView = webView
        self.isPrivate = isPrivate
    }
}

/// Jendela gelap seperti arah Madify: strip tab di atas, bilah alamat
/// membulat, ikon Shield + bookmark + menu. Satu jendela, banyak tab;
/// tab privat memakai WKWebsiteDataStore non-persisten dan tidak dicatat.
@MainActor
final class BrowserWindowController: NSWindowController, WKNavigationDelegate,
    WKUIDelegate, WKDownloadDelegate, NSWindowDelegate {
    private(set) var tabs: [Tab] = []
    private var activeIndex = 0
    private var tabStrip = NSStackView()
    private var addressField = NSTextField()
    private var shieldButton = NSButton()
    private var bookmarkButton = NSButton()
    private var progress = NSProgressIndicator()
    private var contentHost = NSView()
    private var popover: NSPopover?
    private var observations: [NSKeyValueObservation] = []

    var activeTab: Tab? { tabs.indices.contains(activeIndex) ? tabs[activeIndex] : nil }

    convenience init() {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1280, height: 820),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered, defer: false)
        window.title = "Ompong"
        window.titlebarAppearsTransparent = true
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = NSColor(red: 0.09, green: 0.07, blue: 0.14, alpha: 1)
        window.center()
        self.init(window: window)
        window.delegate = self
        buildChrome()
    }

    private func buildChrome() {
        guard let content = window?.contentView else { return }
        let chrome = NSColor(red: 0.13, green: 0.10, blue: 0.20, alpha: 1)
        content.wantsLayer = true
        content.layer?.backgroundColor = chrome.cgColor

        tabStrip.orientation = .horizontal
        tabStrip.spacing = 6
        let newTab = iconButton("plus", #selector(newTabAction))
        let toolbar = NSStackView(views: [
            iconButton("chevron.left", #selector(backAction)),
            iconButton("chevron.right", #selector(forwardAction)),
            iconButton("arrow.clockwise", #selector(reloadAction)),
            addressField, bookmarkButton, shieldButton,
            iconButton("arrow.down.circle", #selector(downloadsAction)),
            iconButton("puzzlepiece.extension", #selector(extensionsAction)),
            iconButton("ellipsis.circle", #selector(menuAction)),
        ])
        toolbar.orientation = .horizontal
        toolbar.spacing = 8
        addressField.placeholderString = "Cari atau ketik alamat"
        addressField.bezelStyle = .roundedBezel
        addressField.target = self
        addressField.action = #selector(addressSubmitted)
        bookmarkButton = iconButton("star", #selector(bookmarkAction))
        shieldButton = iconButton("shield.lefthalf.filled", #selector(shieldAction))
        // Ganti placeholder di toolbar dengan tombol beraksi.
        toolbar.arrangedSubviews[4].removeFromSuperview()
        toolbar.insertArrangedSubview(bookmarkButton, at: 4)
        toolbar.arrangedSubviews[5].removeFromSuperview()
        toolbar.insertArrangedSubview(shieldButton, at: 5)

        progress.style = .bar
        progress.isIndeterminate = false
        progress.isHidden = true

        for view in [tabStrip, newTab, toolbar, progress, contentHost] {
            view.translatesAutoresizingMaskIntoConstraints = false
            content.addSubview(view)
        }
        NSLayoutConstraint.activate([
            tabStrip.topAnchor.constraint(equalTo: content.topAnchor, constant: 34),
            tabStrip.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 84),
            tabStrip.heightAnchor.constraint(equalToConstant: 34),
            newTab.leadingAnchor.constraint(equalTo: tabStrip.trailingAnchor, constant: 6),
            newTab.centerYAnchor.constraint(equalTo: tabStrip.centerYAnchor),
            toolbar.topAnchor.constraint(equalTo: tabStrip.bottomAnchor, constant: 6),
            toolbar.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 12),
            toolbar.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -12),
            toolbar.heightAnchor.constraint(equalToConstant: 36),
            addressField.widthAnchor.constraint(greaterThanOrEqualToConstant: 320),
            progress.topAnchor.constraint(equalTo: toolbar.bottomAnchor, constant: 2),
            progress.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            progress.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            progress.heightAnchor.constraint(equalToConstant: 3),
            contentHost.topAnchor.constraint(equalTo: toolbar.bottomAnchor, constant: 8),
            contentHost.leadingAnchor.constraint(equalTo: content.leadingAnchor),
            contentHost.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            contentHost.bottomAnchor.constraint(equalTo: content.bottomAnchor),
        ])
    }

    private func iconButton(_ symbol: String, _ action: Selector) -> NSButton {
        let button = NSButton(image: NSImage(systemSymbolName: symbol,
                                             accessibilityDescription: symbol) ?? NSImage(),
                              target: self, action: action)
        button.isBordered = false
        button.contentTintColor = NSColor(white: 0.92, alpha: 1)
        return button
    }

    // MARK: Tab

    @discardableResult
    func openTab(url: URL? = nil, isPrivate: Bool = false) -> Tab {
        let config = WKWebViewConfiguration()
        if isPrivate { config.websiteDataStore = .nonPersistent() }
        config.preferences.isElementFullscreenEnabled = true
        ExtensionManager.shared.inject(into: config.userContentController)
        let webView = WKWebView(frame: .zero, configuration: config)
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.allowsBackForwardNavigationGestures = true
        webView.customUserAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) "
            + "AppleWebKit/605.1.15 (KHTML, like Gecko) Ompong/0.1.0 Safari/605.1.15"
        let tab = Tab(webView: webView, isPrivate: isPrivate)
        if isPrivate { tab.title = "Tab privat" }
        tabs.append(tab)
        activate(tabs.count - 1)
        load(url ?? URL(string: Store.shared.settings.homepage), in: tab)
        return tab
    }

    func activate(_ index: Int) {
        guard tabs.indices.contains(index) else { return }
        activeIndex = index
        contentHost.subviews.forEach { $0.removeFromSuperview() }
        let webView = tabs[index].webView
        webView.translatesAutoresizingMaskIntoConstraints = false
        contentHost.addSubview(webView)
        NSLayoutConstraint.activate([
            webView.topAnchor.constraint(equalTo: contentHost.topAnchor),
            webView.leadingAnchor.constraint(equalTo: contentHost.leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: contentHost.trailingAnchor),
            webView.bottomAnchor.constraint(equalTo: contentHost.bottomAnchor),
        ])
        refreshChrome()
    }

    func closeTab(at index: Int) {
        guard tabs.indices.contains(index) else { return }
        tabs[index].webView.stopLoading()
        tabs.remove(at: index)
        if tabs.isEmpty { openTab(); return }
        activate(min(index, tabs.count - 1))
        saveSession()
    }

    private func saveSession() {
        guard Store.shared.settings.restoreSession else { return }
        Store.shared.settings.sessionURLs = tabs.filter { !$0.isPrivate }
            .compactMap { $0.webView.url?.absoluteString }
            .filter { $0.hasPrefix("http") }
    }

    func load(_ url: URL?, in tab: Tab) {
        guard let url else { return }
        if url.scheme == "ompong" {
            tab.webView.loadHTMLString(Self.homeHTML(private: tab.isPrivate),
                                       baseURL: nil)
            tab.title = tab.isPrivate ? "Tab privat" : "Tab baru"
            refreshChrome()
            return
        }
        tab.webView.load(URLRequest(url: url))
    }

    private func refreshChrome() {
        tabStrip.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for (i, tab) in tabs.enumerated() {
            let label = (tab.isPrivate ? "◐ " : "") + String(tab.title.prefix(28))
            let button = NSButton(title: label, target: self,
                                  action: #selector(tabPicked(_:)))
            button.tag = i
            button.bezelStyle = .rounded
            button.contentTintColor = i == activeIndex
                ? .white : NSColor(white: 0.65, alpha: 1)
            let close = NSButton(title: "×", target: self,
                                 action: #selector(tabClosed(_:)))
            close.tag = i
            close.isBordered = false
            tabStrip.addArrangedSubview(NSStackView(views: [button, close]))
        }
        if let tab = activeTab {
            let url = tab.webView.url?.absoluteString ?? ""
            if window?.firstResponder !== addressField {
                addressField.stringValue = url.hasPrefix("about:") ? "" : url
            }
            bookmarkButton.contentTintColor = Store.shared.isBookmarked(url)
                ? .systemYellow : NSColor(white: 0.92, alpha: 1)
            let active = Shield.shared.isActive(forHost: hostKey(tab.webView.url))
            shieldButton.contentTintColor = active
                ? NSColor(red: 0.5, green: 0.95, blue: 0.85, alpha: 1)
                : NSColor(white: 0.5, alpha: 1)
            window?.title = tab.title + " — Ompong"
        }
    }

    // MARK: Aksi

    @objc func newTabAction() { openTab() }
    @objc func newPrivateTabAction() { openTab(isPrivate: true) }
    @objc private func tabPicked(_ sender: NSButton) { activate(sender.tag) }
    @objc private func tabClosed(_ sender: NSButton) { closeTab(at: sender.tag) }
    @objc func closeActiveTabAction() { closeTab(at: activeIndex) }
    @objc private func backAction() { activeTab?.webView.goBack() }
    @objc private func forwardAction() { activeTab?.webView.goForward() }
    @objc private func reloadAction() { activeTab?.webView.reload() }
    @objc private func addressSubmitted() {
        guard let tab = activeTab,
              let url = resolveAddress(addressField.stringValue,
                                       searchEngine: Store.shared.settings.searchEngine)
        else { return }
        load(url, in: tab)
    }
    @objc private func bookmarkAction() {
        guard let tab = activeTab, let url = tab.webView.url?.absoluteString,
              url.hasPrefix("http") else { return }
        _ = Store.shared.toggleBookmark(title: tab.title, url: url)
        refreshChrome()
    }
    @objc func zoomInAction() { activeTab?.webView.pageZoom *= 1.1 }
    @objc func zoomOutAction() { activeTab?.webView.pageZoom /= 1.1 }
    @objc func findAction() {
        let alert = NSAlert()
        alert.messageText = "Cari di halaman"
        let field = NSTextField(frame: NSRect(x: 0, y: 0, width: 260, height: 24))
        alert.accessoryView = field
        alert.addButton(withTitle: "Cari")
        alert.addButton(withTitle: "Batal")
        guard alert.runModal() == .alertFirstButtonReturn else { return }
        let term = field.stringValue
            .replacingOccurrences(of: "\\", with: "\\\\")
            .replacingOccurrences(of: "'", with: "\\'")
        activeTab?.webView.evaluateJavaScript("window.find('\(term)')")
    }

    private func showPanel(_ panel: ListPanelController, from sender: NSButton) {
        panel.onPick = { [weak self] url in
            self?.popover?.close()
            if let tab = self?.activeTab, let target = URL(string: url) {
                self?.load(target, in: tab)
            }
        }
        let pop = NSPopover()
        pop.behavior = .transient
        pop.contentViewController = panel
        pop.appearance = NSAppearance(named: .darkAqua)
        popover = pop
        pop.show(relativeTo: sender.bounds, of: sender, preferredEdge: .maxY)
    }

    @objc private func shieldAction() {
        guard let tab = activeTab else { return }
        let host = hostKey(tab.webView.url)
        let panel = ListPanelController()
        _ = panel.view
        let settings = Store.shared.settings
        let siteToggle = NSButton(checkboxWithTitle: "Shield aktif di \(host.isEmpty ? "situs ini" : host)",
                                  target: self, action: #selector(shieldSiteToggled(_:)))
        siteToggle.state = Shield.shared.isActive(forHost: host) ? .on : .off
        let httpsToggle = NSButton(checkboxWithTitle: "Naikkan ke HTTPS",
                                   target: self, action: #selector(httpsToggled(_:)))
        httpsToggle.state = settings.upgradeHTTPS ? .on : .off
        let scriptToggle = NSButton(checkboxWithTitle: "Blokir JavaScript",
                                    target: self, action: #selector(scriptsToggled(_:)))
        scriptToggle.state = settings.blockScripts ? .on : .off
        panel.setRows([
            panel.heading("Ompong Shield"),
            panel.note("\(Shield.shared.ruleCount) aturan aktif dari daftar bawaan "
                + "(iklan, pelacak, sosial, fingerprinting). WebKit tidak memberi "
                + "penghitung blokir per tab, jadi angka blokir tidak dikarang. "
                + "Iklan yang menyatu dengan stream video tidak selalu bisa dipisah."
                + (Shield.shared.compileError.map { "\nGalat kompilasi: \($0)" } ?? "")),
            siteToggle, httpsToggle, scriptToggle,
        ])
        showPanel(panel, from: shieldButton)
    }

    @objc private func shieldSiteToggled(_ sender: NSButton) {
        guard let tab = activeTab else { return }
        let host = hostKey(tab.webView.url)
        guard !host.isEmpty else { return }
        if sender.state == .on {
            Store.shared.settings.shieldDisabledHosts.remove(host)
        } else {
            Store.shared.settings.shieldDisabledHosts.insert(host)
        }
        Shield.shared.apply(to: tab.webView, host: host)
        tab.webView.reload()
        refreshChrome()
    }
    @objc private func httpsToggled(_ sender: NSButton) {
        Store.shared.settings.upgradeHTTPS = sender.state == .on
    }
    @objc private func scriptsToggled(_ sender: NSButton) {
        Store.shared.settings.blockScripts = sender.state == .on
        activeTab?.webView.reload()
    }

    @objc private func downloadsAction() {
        let panel = ListPanelController()
        _ = panel.view
        var rows: [NSView] = [panel.heading("Unduhan")]
        if Store.shared.downloads.isEmpty {
            rows.append(panel.note("Belum ada unduhan. Berkas masuk ke folder Unduhan."))
        }
        for item in Store.shared.downloads.prefix(30) {
            rows.append(panel.note("\(item.filename)"
                + (item.failed ? " — gagal" : item.finishedAt == nil ? " — berjalan" : " — selesai")))
        }
        panel.setRows(rows)
        showPanel(panel, from: shieldButton)
    }

    @objc private func extensionsAction() {
        let panel = ListPanelController()
        _ = panel.view
        var rows: [NSView] = [
            panel.heading("Ekstensi (subset jujur)"),
            panel.note("WKWebView tidak menjalankan ekstensi Chrome/CRX. Yang jalan di "
                + "shell ini: content script + popup dari folder unpacked. Background/"
                + "service worker dan chrome.* penuh butuh jalur CEF."),
        ]
        for ext in ExtensionManager.shared.installed {
            rows.append(panel.note("\(ext.name) \(ext.version)"
                + (ext.unsupported.isEmpty ? "" : "\nTidak didukung: "
                    + ext.unsupported.joined(separator: ", "))))
        }
        let load = NSButton(title: "Muat folder unpacked…", target: self,
                            action: #selector(loadExtensionAction))
        rows.append(load)
        panel.setRows(rows)
        showPanel(panel, from: shieldButton)
    }

    @objc private func loadExtensionAction() {
        let picker = NSOpenPanel()
        picker.canChooseDirectories = true
        picker.canChooseFiles = false
        guard picker.runModal() == .OK, let folder = picker.url else { return }
        if let error = ExtensionManager.shared.load(folder: folder) {
            let alert = NSAlert()
            alert.messageText = "Ekstensi gagal dimuat"
            alert.informativeText = error
            alert.runModal()
        } else {
            let alert = NSAlert()
            alert.messageText = "Ekstensi dimuat"
            alert.informativeText = "Content script berlaku di tab baru berikutnya."
            alert.runModal()
        }
    }

    @objc private func menuAction() { showLibrary(kind: "menu") }
    @objc func bookmarksAction() { showLibrary(kind: "bookmarks") }
    @objc func historyAction() { showLibrary(kind: "history") }
    @objc func settingsAction() { showLibrary(kind: "settings") }

    private func showLibrary(kind: String) {
        let panel = ListPanelController()
        _ = panel.view
        var rows: [NSView] = []
        switch kind {
        case "bookmarks":
            rows.append(panel.heading("Bookmark"))
            if Store.shared.bookmarks.isEmpty {
                rows.append(panel.note("Belum ada bookmark. Tekan bintang di bilah alamat."))
            }
            rows += Store.shared.bookmarks.map { panel.linkRow(title: $0.title, url: $0.url) }
        case "history":
            rows.append(panel.heading("Riwayat"))
            rows += Store.shared.history.prefix(60).map {
                panel.linkRow(title: $0.title, url: $0.url)
            }
            rows.append(NSButton(title: "Hapus riwayat", target: self,
                                 action: #selector(clearHistoryAction)))
        case "settings":
            let settings = Store.shared.settings
            let shield = NSButton(checkboxWithTitle: "Ompong Shield",
                                  target: self, action: #selector(shieldGlobalToggled(_:)))
            shield.state = settings.shieldEnabled ? .on : .off
            let restore = NSButton(checkboxWithTitle: "Pulihkan tab saat dibuka",
                                   target: self, action: #selector(restoreToggled(_:)))
            restore.state = settings.restoreSession ? .on : .off
            rows = [panel.heading("Pengaturan"), shield, restore,
                    panel.note("Mesin pencari: \(settings.searchEngine)\n"
                        + "Data tersimpan lokal di Application Support/Ompong. "
                        + "Tab privat tidak dicatat dan datanya non-persisten.")]
        default:
            rows = [panel.heading("Menu"),
                    panel.note("Bookmark, riwayat, dan pengaturan ada di menu "
                        + "Bookmark/Riwayat/Ompong di bilah menu.")]
        }
        panel.setRows(rows)
        showPanel(panel, from: shieldButton)
    }

    @objc private func clearHistoryAction() {
        Store.shared.clearHistory()
        popover?.close()
    }
    @objc private func shieldGlobalToggled(_ sender: NSButton) {
        Store.shared.settings.shieldEnabled = sender.state == .on
        if let tab = activeTab {
            Shield.shared.apply(to: tab.webView, host: hostKey(tab.webView.url))
            tab.webView.reload()
        }
        refreshChrome()
    }
    @objc private func restoreToggled(_ sender: NSButton) {
        Store.shared.settings.restoreSession = sender.state == .on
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

    func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        progress.isHidden = false
        progress.doubleValue = 0.15
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        progress.isHidden = true
        guard let tab = tabs.first(where: { $0.webView === webView }) else { return }
        tab.title = webView.title?.isEmpty == false ? webView.title! : tab.title
        if !tab.isPrivate, let url = webView.url?.absoluteString {
            Store.shared.recordHistory(title: tab.title, url: url)
        }
        refreshChrome()
        saveSession()
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!,
                 withError error: Error) {
        progress.isHidden = true
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!,
                 withError error: Error) {
        progress.isHidden = true
    }

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                 for navigationAction: WKNavigationAction,
                 windowFeatures: WKWindowFeatures) -> WKWebView? {
        let isPrivate = tabs.first { $0.webView === webView }?.isPrivate ?? false
        let tab = openTab(url: navigationAction.request.url, isPrivate: isPrivate)
        return tab.webView
    }

    // MARK: WKDownloadDelegate

    func download(_ download: WKDownload, decideDestinationUsing response: URLResponse,
                  suggestedFilename: String) async -> URL? {
        let folder = FileManager.default.urls(for: .downloadsDirectory,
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
        Store.shared.recordDownload(DownloadRecord(
            filename: destination.lastPathComponent,
            sourceURL: response.url?.absoluteString ?? "", finishedAt: nil))
        return destination
    }

    func downloadDidFinish(_ download: WKDownload) {
        if var last = Store.shared.downloads.first {
            last.finishedAt = Date()
            Store.shared.recordDownload(last)
        }
    }

    func download(_ download: WKDownload, didFailWithError error: Error,
                  resumeData: Data?) {
        if var last = Store.shared.downloads.first {
            last.failed = true
            Store.shared.recordDownload(last)
        }
    }

    func windowWillClose(_ notification: Notification) { saveSession() }

    static func homeHTML(private isPrivate: Bool) -> String {
        """
        <!doctype html><html lang="id"><head><meta charset="utf-8">
        <style>body{background:#171221;color:#f2eefc;font-family:-apple-system;
        display:flex;flex-direction:column;align-items:center;padding-top:12vh}
        h1{font-size:44px;margin:0}.sub{color:#a99fc4;margin:8px 0 36px}
        .grid{display:flex;gap:14px;flex-wrap:wrap;justify-content:center}
        a{color:#f2eefc;text-decoration:none;background:#241b3a;border:1px solid #3a2d5c;
        border-radius:16px;padding:18px 22px;font-size:15px}</style></head><body>
        <h1>Ompong</h1><div class="sub">\(isPrivate
            ? "Tab privat — riwayat dan data situs tidak disimpan."
            : "Ringan, gelap, Shield aktif sejak awal.")</div>
        <div class="grid">
        <a href="https://www.youtube.com">YouTube</a>
        <a href="https://open.spotify.com">Spotify</a>
        <a href="https://duckduckgo.com">DuckDuckGo</a>
        <a href="https://id.wikipedia.org">Wikipedia</a>
        </div></body></html>
        """
    }
}
