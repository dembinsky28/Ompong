import Foundation
import SafariServices
import os.log

/// Penangan pesan native untuk subset Safari Web Extension Ompong.
/// Ekstensi ini hanya membuktikan jalur Safari (content script + popup +
/// pesan native); ia bukan mesin ekstensi Chrome dan tidak memblokir
/// jaringan — pemblokiran di iOS dilakukan WKContentRuleList di app utama.
final class SafariWebExtensionHandler: NSObject, NSExtensionRequestHandling {
    func beginRequest(with context: NSExtensionContext) {
        let request = context.inputItems.first as? NSExtensionItem
        let message = request?.userInfo?[SFExtensionMessageKey] as? [String: Any]
        os_log(.default, "Ompong Shield extension message: %@",
               String(describing: message))

        let response = NSExtensionItem()
        response.userInfo = [SFExtensionMessageKey: [
            "shield": "subset",
            "note": "Pemblokiran utama: WKContentRuleList di app Ompong.",
        ]]
        context.completeRequest(returningItems: [response], completionHandler: nil)
    }
}
