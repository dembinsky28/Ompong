import Foundation
import WebKit

/// Ompong Shield di Apple: daftar filter dikonversi luring menjadi
/// WKContentRuleList JSON (platform/apple-shared/ShieldRules), lalu
/// dikompilasi WKContentRuleListStore. Batas jujur: WebKit tidak memberi
/// penghitung blokir per tab dan tidak menjalankan scriptlet, jadi panel
/// menampilkan status + jumlah aturan, bukan angka blokir karangan.
@MainActor
final class Shield {
    static let shared = Shield()
    private(set) var ruleList: WKContentRuleList?
    private(set) var ruleCount = 0
    private(set) var compileError: String?

    func prepare() async {
        guard ruleList == nil,
              let url = Bundle.main.url(forResource: "shield-content-rules",
                                        withExtension: "json"),
              let json = try? String(contentsOf: url, encoding: .utf8) else {
            compileError = "shield-content-rules.json tidak ada di bundle"
            return
        }
        if let data = json.data(using: .utf8),
           let rules = try? JSONSerialization.jsonObject(with: data) as? [Any] {
            ruleCount = rules.count
        }
        do {
            ruleList = try await WKContentRuleListStore.default()
                .compileContentRuleList(forIdentifier: "ompong-shield-v1",
                                        encodedContentRuleList: json)
        } catch {
            compileError = error.localizedDescription
        }
    }

    /// Terapkan status Shield untuk host saat ini ke satu web view.
    /// Perubahan berlaku penuh setelah halaman dimuat ulang.
    func apply(to webView: WKWebView, host: String) {
        let controller = webView.configuration.userContentController
        controller.removeAllContentRuleLists()
        let settings = Store.shared.settings
        guard settings.shieldEnabled,
              !settings.shieldDisabledHosts.contains(host),
              let ruleList else { return }
        controller.add(ruleList)
    }

    func isActive(forHost host: String) -> Bool {
        let settings = Store.shared.settings
        return settings.shieldEnabled && !settings.shieldDisabledHosts.contains(host)
    }
}
