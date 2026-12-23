import Foundation
import WebKit

/// Subset ekstensi yang JUJUR di WKWebView (macOS/iOS):
/// - content_scripts (js/css) dari folder unpacked manifest.json, disuntik
///   sebagai WKUserScript dengan penjaga pola match sederhana;
/// - popup (action.default_popup / browser_action.default_popup) dibuka
///   sebagai halaman lokal di popover.
/// TIDAK didukung dan dinyatakan ke pengguna: background/service worker,
/// chrome.* API penuh, declarativeNetRequest, pemasangan CRX/Chrome Web
/// Store. Itu jalur CEF (macOS) / Safari Web Extension (iOS), bukan ini.
struct ExtensionInfo: Identifiable {
    var id = UUID()
    var name: String
    var version: String
    var folder: URL
    var popupPath: String?
    var unsupported: [String]
    var contentScripts: [(matches: [String], js: [String], css: [String])]
}

@MainActor
final class ExtensionManager {
    static let shared = ExtensionManager()
    private(set) var installed: [ExtensionInfo] = []
    private let supportedPermissions: Set<String> = [
        "activeTab", "storage", "scripting", "tabs", "contextMenus",
    ]

    /// Muat folder unpacked; kembalikan pesan kesalahan bila manifest rusak.
    func load(folder: URL) -> String? {
        let manifestURL = folder.appendingPathComponent("manifest.json")
        guard let data = try? Data(contentsOf: manifestURL),
              let manifest = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
        else { return "manifest.json tidak terbaca" }
        var unsupported: [String] = []
        if manifest["background"] != nil {
            unsupported.append("background/service worker")
        }
        for perm in (manifest["permissions"] as? [String] ?? [])
        where !supportedPermissions.contains(perm) && !perm.contains("://") {
            unsupported.append("izin \(perm)")
        }
        var scripts: [(matches: [String], js: [String], css: [String])] = []
        for entry in manifest["content_scripts"] as? [[String: Any]] ?? [] {
            scripts.append((entry["matches"] as? [String] ?? ["<all_urls>"],
                            entry["js"] as? [String] ?? [],
                            entry["css"] as? [String] ?? []))
        }
        let action = (manifest["action"] as? [String: Any])
            ?? (manifest["browser_action"] as? [String: Any])
        let info = ExtensionInfo(
            name: manifest["name"] as? String ?? folder.lastPathComponent,
            version: manifest["version"] as? String ?? "?",
            folder: folder,
            popupPath: action?["default_popup"] as? String,
            unsupported: unsupported,
            contentScripts: scripts)
        installed.removeAll { $0.folder == folder }
        installed.append(info)
        return nil
    }

    /// Suntikkan content script semua ekstensi ke konfigurasi web view baru.
    /// Pola match diterjemahkan longgar ke penjaga hostname di JS; pola di
    /// luar bentuk *://*.domain/* dan <all_urls> dilewati dengan catatan.
    func inject(into controller: WKUserContentController) {
        for ext in installed {
            for script in ext.contentScripts {
                let hosts = script.matches.compactMap { pattern -> String? in
                    if pattern == "<all_urls>" { return "" }
                    guard let host = pattern.split(separator: "/").dropFirst(1).first
                    else { return nil }
                    return String(host).replacingOccurrences(of: "*.", with: "")
                }
                guard hosts.count == script.matches.count else { continue }
                let guardJS = hosts.contains("")
                    ? "true"
                    : hosts.map { "location.hostname.endsWith(\"\($0)\")" }
                        .joined(separator: " || ")
                for jsPath in script.js {
                    guard let code = try? String(
                        contentsOf: ext.folder.appendingPathComponent(jsPath),
                        encoding: .utf8) else { continue }
                    controller.addUserScript(WKUserScript(
                        source: "if (\(guardJS)) {\n\(code)\n}",
                        injectionTime: .atDocumentEnd, forMainFrameOnly: false))
                }
                for cssPath in script.css {
                    guard let css = try? String(
                        contentsOf: ext.folder.appendingPathComponent(cssPath),
                        encoding: .utf8) else { continue }
                    let escaped = css.replacingOccurrences(of: "\\", with: "\\\\")
                        .replacingOccurrences(of: "`", with: "\\`")
                    controller.addUserScript(WKUserScript(
                        source: "if (\(guardJS)) { const s=document.createElement('style');"
                            + "s.textContent=`\(escaped)`;document.documentElement.appendChild(s); }",
                        injectionTime: .atDocumentStart, forMainFrameOnly: false))
                }
            }
        }
    }
}
