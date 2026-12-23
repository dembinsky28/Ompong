import Foundation

/// Penyimpanan JSON di Documents/Ompong. Tab privat tidak ditulis ke sini.
@MainActor
final class Store: ObservableObject {
    static let shared = Store()
    private let dir: URL
    @Published private(set) var bookmarks: [Bookmark] = []
    @Published private(set) var history: [HistoryEntry] = []
    @Published var settings = BrowserSettings() {
        didSet { save(settings, "settings.json") }
    }

    private init() {
        let base = FileManager.default.urls(for: .documentDirectory,
                                            in: .userDomainMask).first!
        dir = base.appendingPathComponent("Ompong", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        bookmarks = load("bookmarks.json") ?? []
        history = load("history.json") ?? []
        settings = load("settings.json") ?? BrowserSettings()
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

    func toggleBookmark(title: String, url: String) {
        if let i = bookmarks.firstIndex(where: { $0.url == url }) {
            bookmarks.remove(at: i)
        } else {
            bookmarks.insert(Bookmark(title: title.isEmpty ? url : title, url: url), at: 0)
        }
        save(bookmarks, "bookmarks.json")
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
}
