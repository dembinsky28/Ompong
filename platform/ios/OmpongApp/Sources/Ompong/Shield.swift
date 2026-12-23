import Foundation
import WebKit

/// Ompong Shield iOS: WKContentRuleList dari daftar filter yang sama dengan
/// macOS (dikonversi luring, lihat platform/apple-shared/ShieldRules).
/// Batas jujur: tidak ada penghitung blokir per tab dari WebKit dan
/// scriptlet tidak jalan; panel menampilkan status + jumlah aturan.
@MainActor
final class Shield: ObservableObject {
    static let shared = Shield()
    private(set) var ruleList: WKContentRuleList?
    @Published private(set) var ruleCount = 0
    @Published private(set) var compileError: String?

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
