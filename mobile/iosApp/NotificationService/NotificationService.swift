import Security
import UserNotifications

/// Decrypts a notification before iOS shows it: neither Google, Apple nor the relay can read it.
/// When it cannot, the generic text it came with is shown.
class NotificationService: UNNotificationServiceExtension {
    private var deliver: ((UNNotificationContent) -> Void)?
    private var received: UNNotificationContent?

    override func didReceive(_ request: UNNotificationRequest, withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void) {
        deliver = contentHandler
        received = request.content
        contentHandler(decrypted(request.content) ?? request.content)
    }

    override func serviceExtensionTimeWillExpire() {
        if let received { deliver?(received) }
    }

    private func decrypted(_ content: UNNotificationContent) -> UNNotificationContent? {
        guard let ref = content.userInfo["ref"] as? String,
              let data = content.userInfo["data"] as? String,
              let link = links().first(where: { $0.ref == ref }),
              let message = try? PushMessage(data: data, link: link),
              let shown = content.mutableCopy() as? UNMutableNotificationContent
        else { return nil }
        shown.title = message.title(from: link)
        shown.body = message.body
        // The notifications of a server are grouped together.
        shown.threadIdentifier = ref
        return shown
    }

    /// Written by the app (shared/src/iosMain/kotlin/com/breezone/app/data/Push.ios.kt).
    private func links() -> [PushLink] {
        guard let group = Bundle.main.object(forInfoDictionaryKey: "BreezonePushKeychainGroup") as? String else { return [] }
        let query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: "com.breezone.app.push",
            kSecAttrAccount: "links",
            kSecAttrAccessGroup: group,
            kSecReturnData: true,
        ]
        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess, let stored = item as? Data else { return [] }
        return (try? JSONDecoder().decode([PushLink].self, from: stored)) ?? []
    }
}
