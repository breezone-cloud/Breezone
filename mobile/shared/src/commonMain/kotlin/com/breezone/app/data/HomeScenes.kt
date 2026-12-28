package com.breezone.app.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.io.buffered
import kotlinx.io.files.Path
import kotlinx.io.files.SystemFileSystem
import kotlinx.io.readByteArray

/** The 3D file of the home of each server, kept in the cache directory: read again only when it changed. */
object HomeScenes {
    private fun folder() = cacheDirectory()?.let { Path(it, "home-scenes") }

    suspend fun load(serverId: String, scene: HomeSceneRef, read: suspend (String) -> ByteArray): ByteArray {
        val file = folder()?.let { Path(it, "$serverId-${scene.model}.glb") }
        val kept = withContext(Dispatchers.Default) {
            runCatching { file?.takeIf { SystemFileSystem.exists(it) }?.let { SystemFileSystem.source(it).buffered().use { s -> s.readByteArray() } } }.getOrNull()
        }
        if (kept != null) return kept
        val bytes = read(scene.model)
        withContext(Dispatchers.Default) {
            runCatching {
                val dir = folder() ?: return@runCatching
                forget(serverId)
                SystemFileSystem.createDirectories(dir)
                // Under its name once whole.
                val part = Path(dir, "$serverId.part")
                SystemFileSystem.sink(part).buffered().use { it.write(bytes) }
                SystemFileSystem.atomicMove(part, file!!)
            }.onFailure { logError("3D home not kept", it) }
        }
        return bytes
    }

    fun forget(serverId: String) {
        val _ = runCatching {
            val dir = folder()?.takeIf { SystemFileSystem.exists(it) } ?: return
            SystemFileSystem.list(dir).filter { it.name.startsWith("$serverId-") }.forEach { SystemFileSystem.delete(it) }
        }
    }
}
