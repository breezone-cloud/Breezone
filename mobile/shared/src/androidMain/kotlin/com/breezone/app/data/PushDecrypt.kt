package com.breezone.app.data

import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** Opens the content of a notification: base64 of a 12-byte nonce then AES-256-GCM, bound to [reference]. */
internal fun decryptPush(data: String, key: String, reference: String): PushMessage {
    val raw = Base64.getDecoder().decode(data)
    val cipher = Cipher.getInstance("AES/GCM/NoPadding")
    cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(Base64.getDecoder().decode(key), "AES"), GCMParameterSpec(128, raw, 0, 12))
    cipher.updateAAD(reference.toByteArray())
    return FzJson.decodeFromString(PushMessage.serializer(), cipher.doFinal(raw, 12, raw.size - 12).decodeToString())
}
