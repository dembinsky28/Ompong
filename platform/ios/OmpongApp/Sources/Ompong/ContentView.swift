import SwiftUI
import WebKit

struct WebViewRepresentable: UIViewRepresentable {
    let webView: WKWebView
    func makeUIView(context: Context) -> WKWebView { webView }
    func updateUIView(_ uiView: WKWebView, context: Context) {}
}

/// Tata letak mobile seperti mockup v2-mobile: halaman penuh, bilah bawah
/// berisi navigasi + alamat membulat + hitungan tab, panel Shield sebagai
/// sheet. Tema gelap ungu Madify-style.
struct ContentView: View {
    @StateObject private var model = BrowserViewModel()
    @ObservedObject private var store = Store.shared
    @ObservedObject private var shield = Shield.shared
    @State private var addressText = ""
    @State private var showTabs = false
    @State private var showShield = false
    @State private var showLibrary = false
    @State private var showSettings = false

    private let chrome = Color(red: 0.13, green: 0.10, blue: 0.20)

    var body: some View {
        VStack(spacing: 0) {
            if let tab = model.activeTab {
                ZStack(alignment: .top) {
                    WebViewRepresentable(webView: tab.webView)
                        .id(tab.id)
                    if tab.isLoading {
                        ProgressView(value: tab.progress)
                            .tint(.teal)
                    }
                }
            }
            bottomBar
        }
        .background(chrome)
        .preferredColorScheme(.dark)
        .onAppear { model.start() }
        .onChange(of: model.activeTab?.urlString) { newValue in
            addressText = newValue ?? ""
        }
        .sheet(isPresented: $showTabs) { tabGrid }
        .sheet(isPresented: $showShield) { shieldPanel }
        .sheet(isPresented: $showLibrary) { library }
        .sheet(isPresented: $showSettings) { settingsPanel }
        .alert("Unduhan", isPresented: Binding(
            get: { model.downloadMessage != nil },
            set: { if !$0 { model.downloadMessage = nil } })) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(model.downloadMessage ?? "")
        }
    }

    private var bottomBar: some View {
        HStack(spacing: 14) {
            Button { model.activeTab?.webView.goBack() } label: {
                Image(systemName: "chevron.left")
            }
            Button { model.activeTab?.webView.goForward() } label: {
                Image(systemName: "chevron.right")
            }
            TextField("Cari atau ketik alamat", text: $addressText)
                .textFieldStyle(.roundedBorder)
                .autocapitalization(.none)
                .autocorrectionDisabled()
                .keyboardType(.webSearch)
                .onSubmit { model.submitAddress(addressText) }
            Button { showShield = true } label: {
                Image(systemName: "shield.lefthalf.filled")
                    .foregroundStyle(shieldActive ? .teal : .gray)
            }
            Button { showTabs = true } label: {
                Text("\(model.tabs.count)")
                    .font(.caption.bold())
                    .frame(width: 26, height: 26)
                    .overlay(RoundedRectangle(cornerRadius: 7)
                        .stroke(Color.white, lineWidth: 2))
            }
            Menu {
                Button("Tab baru", systemImage: "plus") { model.openTab() }
                Button("Tab privat", systemImage: "eye.slash") {
                    model.openTab(isPrivate: true)
                }
                Button(bookmarked ? "Hapus bookmark" : "Bookmark",
                       systemImage: bookmarked ? "star.fill" : "star") {
                    toggleBookmark()
                }
                Button("Bookmark & riwayat", systemImage: "book") { showLibrary = true }
                Button("Muat ulang", systemImage: "arrow.clockwise") {
                    model.activeTab?.webView.reload()
                }
                if let url = model.activeTab?.webView.url {
                    ShareLink(item: url) {
                        Label("Bagikan", systemImage: "square.and.arrow.up")
                    }
                }
                Button("Pengaturan", systemImage: "gearshape") { showSettings = true }
            } label: {
                Image(systemName: "ellipsis.circle")
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(chrome)
        .foregroundStyle(.white)
    }

    private var shieldActive: Bool {
        shield.isActive(forHost: hostKey(model.activeTab?.webView.url))
    }

    private var bookmarked: Bool {
        guard let url = model.activeTab?.webView.url?.absoluteString else { return false }
        return store.isBookmarked(url)
    }

    private func toggleBookmark() {
        guard let tab = model.activeTab,
              let url = tab.webView.url?.absoluteString, url.hasPrefix("http")
        else { return }
        store.toggleBookmark(title: tab.title, url: url)
    }

    private var tabGrid: some View {
        NavigationStack {
            List {
                ForEach(model.tabs) { tab in
                    HStack {
                        Image(systemName: tab.isPrivate ? "eye.slash" : "globe")
                        VStack(alignment: .leading) {
                            Text(tab.title).lineLimit(1)
                            Text(tab.urlString).font(.caption)
                                .foregroundStyle(.secondary).lineLimit(1)
                        }
                        Spacer()
                        Button(role: .destructive) { model.closeTab(tab) } label: {
                            Image(systemName: "xmark.circle.fill")
                        }
                    }
                    .contentShape(Rectangle())
                    .onTapGesture {
                        model.activeID = tab.id
                        showTabs = false
                    }
                }
            }
            .navigationTitle("Tab (\(model.tabs.count))")
            .toolbar {
                Button("Tab baru") { model.openTab(); showTabs = false }
                Button("Privat") { model.openTab(isPrivate: true); showTabs = false }
            }
        }
        .preferredColorScheme(.dark)
    }

    private var shieldPanel: some View {
        let host = hostKey(model.activeTab?.webView.url)
        return NavigationStack {
            Form {
                Section("Ompong Shield") {
                    Toggle("Aktif di \(host.isEmpty ? "situs ini" : host)",
                           isOn: Binding(
                            get: { shield.isActive(forHost: host) },
                            set: { on in
                                if on {
                                    store.settings.shieldDisabledHosts.remove(host)
                                } else if !host.isEmpty {
                                    store.settings.shieldDisabledHosts.insert(host)
                                }
                                if let tab = model.activeTab {
                                    shield.apply(to: tab.webView, host: host)
                                    tab.webView.reload()
                                }
                            }))
                    Text("\(shield.ruleCount) aturan dari daftar bawaan (iklan, "
                        + "pelacak, sosial, fingerprinting). WebKit tidak memberi "
                        + "penghitung blokir per tab, jadi angka blokir tidak "
                        + "dikarang. Iklan yang menyatu dengan stream video "
                        + "tidak selalu bisa dipisah.")
                        .font(.footnote).foregroundStyle(.secondary)
                    if let error = shield.compileError {
                        Text("Galat kompilasi aturan: \(error)")
                            .font(.footnote).foregroundStyle(.red)
                    }
                }
                Section("Per situs") {
                    Toggle("Naikkan ke HTTPS", isOn: Binding(
                        get: { store.settings.upgradeHTTPS },
                        set: { store.settings.upgradeHTTPS = $0 }))
                    Toggle("Blokir JavaScript", isOn: Binding(
                        get: { store.settings.blockScripts },
                        set: {
                            store.settings.blockScripts = $0
                            model.activeTab?.webView.reload()
                        }))
                }
            }
            .navigationTitle("Shield")
        }
        .preferredColorScheme(.dark)
    }

    private var library: some View {
        NavigationStack {
            List {
                Section("Bookmark") {
                    ForEach(store.bookmarks) { item in
                        Button(item.title) { open(item.url) }
                    }
                }
                Section("Riwayat") {
                    ForEach(store.history.prefix(60)) { item in
                        Button(item.title) { open(item.url) }
                    }
                    if !store.history.isEmpty {
                        Button("Hapus riwayat", role: .destructive) {
                            store.clearHistory()
                        }
                    }
                }
            }
            .navigationTitle("Pustaka")
        }
        .preferredColorScheme(.dark)
    }

    private var settingsPanel: some View {
        NavigationStack {
            Form {
                Toggle("Ompong Shield", isOn: Binding(
                    get: { store.settings.shieldEnabled },
                    set: { store.settings.shieldEnabled = $0 }))
                Text("Mesin WKWebView (wajib di iOS). Ekstensi Chrome tidak "
                    + "berjalan apa adanya; subset Safari Web Extension ada di "
                    + "target SafariExtension dan batasnya dinyatakan di "
                    + "README-uji. Tab privat tidak dicatat.")
                    .font(.footnote).foregroundStyle(.secondary)
            }
            .navigationTitle("Pengaturan")
        }
        .preferredColorScheme(.dark)
    }

    private func open(_ urlString: String) {
        showLibrary = false
        if let url = URL(string: urlString) { model.activeTab?.load(url) }
    }
}
