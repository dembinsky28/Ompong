// swift-tools-version:5.9
// Fondasi macOS Ompong Browser (WKWebView). Jalur CEF untuk ekstensi Chrome
// penuh tetap rencana terpisah (lihat ../README.md); shell ini membuktikan
// UI gelap, tab, Shield WKContentRuleList, dan subset ekstensi konten.
import PackageDescription

let package = Package(
    name: "Ompong",
    platforms: [.macOS(.v13)],
    targets: [
        .executableTarget(name: "Ompong", path: "Sources/Ompong")
    ]
)
