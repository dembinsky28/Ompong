import AppKit

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private var browser: BrowserWindowController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.appearance = NSAppearance(named: .darkAqua)
        let controller = BrowserWindowController()
        browser = controller
        buildMenus(controller)
        controller.showWindow(nil)
        Task {
            await Shield.shared.prepare()
            let settings = Store.shared.settings
            if settings.restoreSession, !settings.sessionURLs.isEmpty {
                for url in settings.sessionURLs.compactMap(URL.init(string:)) {
                    controller.openTab(url: url)
                }
            } else {
                controller.openTab()
            }
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }

    private func buildMenus(_ target: BrowserWindowController) {
        let main = NSMenu()
        func menu(_ title: String, _ items: [(String, Selector?, String)]) -> NSMenuItem {
            let submenu = NSMenu(title: title)
            for (label, action, key) in items {
                if label == "-" {
                    submenu.addItem(.separator())
                } else {
                    let item = NSMenuItem(title: label, action: action, keyEquivalent: key)
                    // terminate(_:) milik NSApp lewat responder chain.
                    item.target = label.hasPrefix("Keluar") ? nil : target
                    submenu.addItem(item)
                }
            }
            let item = NSMenuItem(title: title, action: nil, keyEquivalent: "")
            item.submenu = submenu
            return item
        }
        main.addItem(menu("Ompong", [
            ("Pengaturan…", #selector(BrowserWindowController.settingsAction), ","),
            ("-", nil, ""),
            ("Keluar dari Ompong", #selector(NSApplication.terminate(_:)), "q"),
        ]))
        main.addItem(menu("Berkas", [
            ("Tab Baru", #selector(BrowserWindowController.newTabAction), "t"),
            ("Tab Privat Baru", #selector(BrowserWindowController.newPrivateTabAction), "n"),
            ("Tutup Tab", #selector(BrowserWindowController.closeActiveTabAction), "w"),
        ]))
        main.addItem(menu("Lihat", [
            ("Perbesar", #selector(BrowserWindowController.zoomInAction), "+"),
            ("Perkecil", #selector(BrowserWindowController.zoomOutAction), "-"),
            ("Cari di Halaman…", #selector(BrowserWindowController.findAction), "f"),
        ]))
        main.addItem(menu("Bookmark", [
            ("Semua Bookmark", #selector(BrowserWindowController.bookmarksAction), "b"),
        ]))
        main.addItem(menu("Riwayat", [
            ("Riwayat", #selector(BrowserWindowController.historyAction), "y"),
        ]))
        NSApp.mainMenu = main
    }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
