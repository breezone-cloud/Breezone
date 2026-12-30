package com.breezone.app.ui.home3d

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * The home in one file, made by the web (`web/src/components/home3d/scene-file.ts`): a binary glTF whose
 * nodes say what they are, already in the frame of their floor. Also reads the models of the devices.
 */
class SceneFile(val parts: List<ScenePart>, val pictures: List<ByteArray>, val places: ScenePlaces)

/** A mesh: one matter, at one place. */
class ScenePart(
    val role: PartRole,
    val positions: FloatArray,
    val normals: FloatArray,
    val uvs: FloatArray,
    val indices: IntArray,
)

@Serializable
data class PartRole(
    /** "site", a building, a floor, `roof-<building>`, or "energy" on the land; the look of a device. */
    val frame: String = "",
    val kind: String = "matter",
    val color: List<Float> = listOf(1f, 1f, 1f),
    val alpha: Float = 1f,
    val rough: Float = 0.92f,
    val grain: Int = 0,
    val room: String? = null,
    val item: String? = null,
    val part: String? = null,
    val wall: PartWall? = null,
    val cut: Boolean = false,
    val solid: Boolean = false,
    val cutaway: PartCutaway? = null,
    /** "ground": the land of an imported home, "patch": what fills it where the house next door is hidden. */
    val land: String? = null,
    val both: Boolean = false,
    val shadow: Boolean = false,
    val image: Int? = null,
    val repeat: List<Float>? = null,
    val flip: Boolean = false,
    val from: Float = 0f,
    /** The snow and the rain fall on it. */
    val weather: Boolean = false,
)

/** An outside wall: where it looks, and whether it is what stays of it once hidden. */
@Serializable
data class PartWall(val out: List<Float>, val foot: Boolean = false)

/**
 * A part of an imported floor that comes or goes when it is cut: "up" and "down" show then, while the outside wall
 * that looks [out] stands or not; "whole" shows when the floor is not cut, or while that wall stands.
 */
@Serializable
data class PartCutaway(@SerialName("as") val way: String, val out: List<Float>? = null)

@Serializable
data class ScenePlaces(
    val buildings: List<SceneBuilding> = emptyList(),
    val rooms: List<SceneRoom> = emptyList(),
    val items: List<SceneItem> = emptyList(),
    val energy: SceneEnergy? = null,
)

/**
 * The energy on the land, worked out by the web (`web/src/lib/home-energy.ts`): the lines of "solar", "grid",
 * "battery" and "car", and where the figures go, those of "home" and "meter" too. [building]: where the meter is.
 */
@Serializable
data class SceneEnergy(val building: String, val paths: Map<String, List<List<Float>>> = emptyMap(), val labels: Map<String, List<Float>> = emptyMap())

/** [box]: x0, z0, x1, z1 in its frame. */
@Serializable
data class SceneBuilding(val id: String, val box: List<Float>, val high: Float = 0f, val low: Int = 0, val levels: List<SceneLevel> = emptyList())

/** [rank]: 0 on the ground; [h] none for the roof. */
@Serializable
data class SceneLevel(val id: String, val rank: Int = 0, val z: Float = 0f, val h: Float? = null, val box: List<Float>? = null)

@Serializable
data class SceneRoom(
    val id: String,
    val frame: String,
    val at: List<Float>,
    val box: List<Float>,
    val corners: Boolean = false,
    /** How far its lamps shine, squared. */
    val reach: Float = 1e6f,
)

@Serializable
data class SceneItem(val id: String, val frame: String, val room: String? = null, val lo: List<Float>, val hi: List<Float>)

// The names of glTF are not those of our API.
private val GltfJson = Json { ignoreUnknownKeys = true }

@Serializable private class Gltf(
    val asset: GltfAsset = GltfAsset(),
    val nodes: List<GltfNode> = emptyList(),
    val meshes: List<GltfMesh> = emptyList(),
    val accessors: List<GltfAccessor> = emptyList(),
    val bufferViews: List<GltfView> = emptyList(),
    val images: List<GltfImage> = emptyList(),
)
@Serializable private class GltfAsset(val extras: ScenePlaces = ScenePlaces())
@Serializable private class GltfNode(
    val mesh: Int,
    val translation: List<Float> = listOf(0f, 0f, 0f),
    val scale: List<Float> = listOf(1f, 1f, 1f),
    val extras: PartRole = PartRole(),
)
@Serializable private class GltfMesh(val primitives: List<GltfPrimitive>)
@Serializable private class GltfPrimitive(val attributes: Map<String, Int>, val indices: Int)
@Serializable private class GltfAccessor(val bufferView: Int, val componentType: Int, val count: Int)
@Serializable private class GltfView(val byteOffset: Int = 0, val byteLength: Int, val byteStride: Int? = null)
@Serializable private class GltfImage(val bufferView: Int)

private const val MAGIC = 0x46546c67
private const val SHORT = 5123

/** Throws when the file is not one of ours, or is cut short. */
fun readSceneFile(bytes: ByteArray): SceneFile {
    fun byte(at: Int) = bytes[at].toInt() and 0xff
    fun short(at: Int) = byte(at) or (byte(at + 1) shl 8)
    fun int(at: Int) = short(at) or (short(at + 2) shl 16)
    require(bytes.size >= 20 && int(0) == MAGIC) { "not a 3D home" }
    val length = int(12)
    require(length in 0..bytes.size - 28) { "3D home cut short" }
    val gltf = GltfJson.decodeFromString<Gltf>(bytes.decodeToString(20, 20 + length))
    val data = 28 + length

    fun view(i: Int): GltfView = gltf.bufferViews[i].also {
        require(it.byteOffset >= 0 && it.byteLength >= 0 && it.byteOffset <= bytes.size - data - it.byteLength) { "3D home cut short" }
    }

    val parts = gltf.nodes.map { node ->
        val primitive = gltf.meshes[node.mesh].primitives.single()
        fun accessor(name: String) = primitive.attributes[name]?.let { gltf.accessors[it] }
        val at = requireNotNull(accessor("POSITION")) { "a part without points" }
        val count = at.count
        val positions = FloatArray(count * 3)
        val place = view(at.bufferView)
        for (i in 0 until count) for (k in 0..2) {
            val v = short(data + place.byteOffset + i * (place.byteStride ?: 6) + k * 2).toShort()
            positions[3 * i + k] = v * node.scale[k] + node.translation[k]
        }
        val normals = FloatArray(count * 3)
        val out = view(requireNotNull(accessor("NORMAL")) { "a part without normals" }.bufferView)
        for (i in 0 until count) for (k in 0..2) normals[3 * i + k] = bytes[data + out.byteOffset + i * (out.byteStride ?: 3) + k] / 127f

        val uvs = FloatArray(count * 2)
        val uv = accessor("TEXCOORD_0")?.let { view(it.bufferView) }
        val (rx, ry, ox, oy) = node.extras.repeat?.takeIf { it.size == 4 } ?: listOf(1f, 1f, 0f, 0f)
        for (i in 0 until count) {
            if (uv == null) {
                // Never looked at, but the renderer works out a tangent from them.
                uvs[2 * i] = positions[3 * i] + positions[3 * i + 1] * 0.37f
                uvs[2 * i + 1] = positions[3 * i + 2] + positions[3 * i + 1] * 0.61f
                continue
            }
            uvs[2 * i] = Float.fromBits(int(data + uv.byteOffset + 8 * i)) * rx + ox
            val v = Float.fromBits(int(data + uv.byteOffset + 8 * i + 4)) * ry + oy
            uvs[2 * i + 1] = if (node.extras.flip) 1 - v else v
        }

        val order = gltf.accessors[primitive.indices]
        val own = view(order.bufferView)
        val indices = IntArray(order.count) { i ->
            if (order.componentType == SHORT) short(data + own.byteOffset + 2 * i) else int(data + own.byteOffset + 4 * i)
        }
        require(indices.all { it in 0 until count }) { "a part that points outside" }
        ScenePart(node.extras, positions, normals, uvs, indices)
    }
    val pictures = gltf.images.map { image -> view(image.bufferView).let { bytes.copyOfRange(data + it.byteOffset, data + it.byteOffset + it.byteLength) } }
    return SceneFile(parts, pictures, gltf.asset.extras)
}
