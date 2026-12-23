import AppKit

/// Panel sederhana berbasis tumpukan baris (bookmark/riwayat/unduhan/
/// pengaturan/ekstensi/Shield) dalam NSPopover gelap.
@MainActor
final class ListPanelController: NSViewController {
    private let stack = NSStackView()
    var onPick: ((String) -> Void)?

    override func loadView() {
        let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 380, height: 460))
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 6
        stack.edgeInsets = NSEdgeInsets(top: 14, left: 14, bottom: 14, right: 14)
        stack.translatesAutoresizingMaskIntoConstraints = false
        let clip = NSView()
        clip.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: clip.topAnchor),
            stack.leadingAnchor.constraint(equalTo: clip.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: clip.trailingAnchor),
            stack.widthAnchor.constraint(equalToConstant: 380),
        ])
        scroll.documentView = clip
        view = scroll
    }

    func setRows(_ rows: [NSView]) {
        stack.arrangedSubviews.forEach { $0.removeFromSuperview() }
        rows.forEach { stack.addArrangedSubview($0) }
    }

    func heading(_ text: String) -> NSTextField {
        let label = NSTextField(labelWithString: text)
        label.font = .boldSystemFont(ofSize: 15)
        label.textColor = .white
        return label
    }

    func note(_ text: String) -> NSTextField {
        let label = NSTextField(wrappingLabelWithString: text)
        label.font = .systemFont(ofSize: 12)
        label.textColor = NSColor(white: 0.75, alpha: 1)
        label.preferredMaxLayoutWidth = 340
        return label
    }

    func linkRow(title: String, url: String) -> NSButton {
        let button = NSButton(title: title.isEmpty ? url : title, target: self,
                              action: #selector(picked(_:)))
        button.isBordered = false
        button.alignment = .left
        button.contentTintColor = NSColor(red: 0.62, green: 0.85, blue: 1, alpha: 1)
        button.toolTip = url
        button.identifier = NSUserInterfaceItemIdentifier(url)
        return button
    }

    @objc private func picked(_ sender: NSButton) {
        onPick?(sender.identifier?.rawValue ?? "")
    }
}
