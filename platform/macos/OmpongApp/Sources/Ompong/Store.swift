import Foundation

/// Penyimpanan JSON sederhana di Application Support/Ompong.
/// Tab privat tidak pernah ditulis ke sini.
final class Store {
    static let shared = Store()
    private let dir: URL
    private(set) var bookmarks: [Bookmark] = []
    private(set) var history: [HistoryEntry] = []
    private(set) var downloads: [DownloadRecord] = []
    var settings = Settings() { didSet { save(settings, "settings.json") } }

    private init() {
        let base = FileManager.default.urls(for: .applicationSupportDirectory,
                                            in: .userDomainMask).first!
        dir = base.appendingPathComponent("Ompong", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        bookmarks = load("bookmarks.json") ?? []
        history = load("history.json") ?? []
        downloads = load("downloads.json") ?? []
        settings = load("settings.json") ?? Settings()
    }

    private func load<T: Decodable>(_ name: String) -> T? {
        guard let data = try? Data(contentsOf: dir.appendingPathComponent(name))
        else { return nil }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return try? decoder.decode(T.self, from: data)
    }

    private func save<T: Encodable>(_ value: T, _ name: String) {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        guard let data = try? encoder.encode(value) else { return }
        try? data.write(to: dir.appendingPathComponent(name), options: .atomic)
    }

    func toggleBookmark(title: String, url: String) -> Bool {
        if let i = bookmarks.firstIndex(where: { $0.url == url }) {
            bookmarks.remove(at: i)
            save(bookmarks, "bookmarks.json")
            return false
        }
        bookmarks.insert(Bookmark(title: title.isEmpty ? url : title, url: url), at: 0)
        save(bookmarks, "bookmarks.json")
        return true
    }

    func isBookmarked(_ url: String) -> Bool { bookmarks.contains { $0.url == url } }

    func recordHistory(title: String, url: String) {
        guard url.hasPrefix("http") else { return }
        history.removeAll { $0.url == url }
        history.insert(HistoryEntry(title: title.isEmpty ? url : title, url: url,
                                    visitedAt: Date()), at: 0)
        if history.count > 2000 { history.removeLast(history.count - 2000) }
        save(history, "history.json")
    }

    func clearHistory() {
        history = []
        save(history, "history.json")
    }

    func recordDownload(_ record: DownloadRecord) {
        downloads.insert(record, at: 0)
        if downloads.count > 200 { downloads.removeLast(downloads.count - 200) }
        save(downloads, "downloads.json")
    }
}
