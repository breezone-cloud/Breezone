import CryptoKit
import Foundation

/// A server that sends its notifications to this phone, as the app keeps it
/// (`PushLink` in shared/src/commonMain/kotlin/com/breezone/app/data/Push.kt).
struct PushLink: Decodable {
    let ref: String
    let key: String
    /// The server's name, only when the phone has several.
    let label: String?
}

/// What a notification says, once decrypted.
struct PushMessage: Decodable {
    let title: String
    let body: String

    /// `data`: base64 of a 12-byte nonce then AES-256-GCM, bound to the reference of the link.
    init(data: String, link: PushLink) throws {
        guard let raw = Data(base64Encoded: data), let key = Data(base64Encoded: link.key) else {
            throw CocoaError(.coderInvalidValue)
        }
        let clear = try AES.GCM.open(AES.GCM.SealedBox(combined: raw), using: SymmetricKey(data: key), authenticating: Data(link.ref.utf8))
        self = try JSONDecoder().decode(PushMessage.self, from: clear)
    }

    func title(from link: PushLink) -> String {
        link.label.map { "\(title) · \($0)" } ?? title
    }
}
