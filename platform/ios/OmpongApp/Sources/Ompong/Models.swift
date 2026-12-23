import Foundation

struct Bookmark: Codable, Identifiable {
    var id = UUID()
    var title: String
    var url: String
}

struct HistoryEntry: Codable, Identifiable {
    var id = UUID()
    var title: String
    var url: String
    var visitedAt: Date
}

struct BrowserSettings: Codable {
    var shieldEnabled = true
    var shieldDisabledHosts: Set<String> = []
    var upgradeHTTPS = true
    var blockScripts = false
    var searchEngine = "https://duckduckgo.com/?q="
}

/// Ubah teks bilah alamat menjadi URL: URL utuh, domain, atau pencarian.
func resolveAddress(_ raw: String, searchEngine: String) -> URL? {
    let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !text.isEmpty else { return nil }
    if text.hasPrefix("ompong://") { return URL(string: text) }
    if let url = URL(string: text), let scheme = url.scheme,
       ["http", "https"].contains(scheme), url.host != nil {
        return url
    }
    if !text.contains(" "), text.contains("."),
       let url = URL(string: "https://" + text), url.host != nil {
        return url
    }
    let query = text.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? text
    return URL(string: searchEngine + query)
}

func hostKey(_ url: URL?) -> String {
    guard let host = url?.host?.lowercased() else { return "" }
    return host.hasPrefix("www.") ? String(host.dropFirst(4)) : host
}
