package com.breezone.app.ui.home3d

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.colorspace.ColorSpaces
import androidx.compose.ui.layout.onSizeChanged
import com.breezone.app.data.shadowsWork
import com.breezone.app.resources.Res
import androidx.compose.material3.MaterialTheme
import io.github.erkko68.filament.BlendMode
import io.github.erkko68.filament.Renderer
import io.github.erkko68.filament.Material
import io.github.erkko68.filament.MaterialInstance
import io.github.erkko68.filament.Texture
import io.github.erkko68.filament.TextureSampler
import io.github.erkko68.filament.compose.FilamentSceneScope
import io.github.erkko68.filament.compose.FilamentSceneView
import io.github.erkko68.filament.compose.FilamentViewState
import io.github.erkko68.filament.compose.rememberFilamentViewState
import io.github.erkko68.filament.compose.scene.AntiAliasing
import io.github.erkko68.filament.compose.scene.ColorGrade
import io.github.erkko68.filament.compose.scene.Direction
import io.github.erkko68.filament.compose.scene.DirectionalLight
import io.github.erkko68.filament.compose.scene.Group
import io.github.erkko68.filament.compose.scene.IndirectLight
import io.github.erkko68.filament.compose.scene.LightIntensity
import io.github.erkko68.filament.compose.scene.LinearColor
import io.github.erkko68.filament.compose.scene.primitives.Mesh
import io.github.erkko68.filament.compose.scene.Position
import io.github.erkko68.filament.compose.scene.PostProcessing
import io.github.erkko68.filament.compose.scene.Rotation
import io.github.erkko68.filament.compose.scene.Scale
import io.github.erkko68.filament.compose.scene.ShadowConfig
import io.github.erkko68.filament.compose.scene.Shadows
import io.github.erkko68.filament.compose.scene.SphericalHarmonics
import io.github.erkko68.filament.compose.scene.ToneMapping
import io.github.erkko68.filament.compose.scene.rememberMaterial
import io.github.erkko68.filament.compose.scene.rememberMaterialInstance
import io.github.erkko68.filament.compose.scene.rememberTexture
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.math.hypot

/** A device in the home, as it is now. */
internal data class StagedDevice(val id: Long, val frame: String, val room: String?, val at: Stand, val live: LiveLook)

/** What the home shows: its plan in a view, with its devices and the furniture that is one. */
internal data class StageState(
    val layout: HomeLayout,
    val night: Boolean,
    val devices: List<StagedDevice>,
    val items: Map<String, LiveLook>,
)

/** The lights of the "Réaliste" style (`styles.ts`), their force times its exposure. */
private class StageLight(
    val sun: Float,
    val sunColor: Color,
    sky: Float,
    skyColor: Color,
    groundColor: Color,
    reflections: Float,
    val exposure: Float,
    /** How much the lamps light the surfaces, and their halo the walls. */
    warm: Float,
    halo: Float,
) {
    val warm = warm * exposure
    val halo = halo * exposure

    /** The sky over the ground, and what the smooth surfaces reflect, as the web works them out. */
    val around = SphericalHarmonics(
        bands = 2,
        coefficients = run {
            val (s, g) = skyColor.linear() to groundColor.linear()
            val k = sky / kotlin.math.PI.toFloat()
            FloatArray(12).also { c ->
                for (i in 0..2) {
                    c[i] = (s[i] + g[i]) / 2 * k + ROOM[0][i] * reflections
                    c[3 + i] = (s[i] - g[i]) / 2 * k + ROOM[1][i] * reflections
                    c[6 + i] = ROOM[2][i] * reflections
                    c[9 + i] = ROOM[3][i] * reflections
                }
            }
        },
    )

    companion object {
        /** The room the web reflects (`reflect()` in `scene.ts`): even, then from the top, the front and the right. */
        private val ROOM = listOf(
            floatArrayOf(0.789f, 0.822f, 0.894f), floatArrayOf(0.583f, 0.571f, 0.55f), floatArrayOf(0.023f, 0.023f, 0.021f), floatArrayOf(-0.12f, -0.116f, -0.108f),
        )

        val Day = StageLight(
            3.1f, Color(0xFFFFE6C2), 0.75f, Color(0xFFDFEAFF), Color(0xFFB9A98F), 0.55f, 0.82f, 0.3f, 0.12f,
        )
        val Night = StageLight(
            0.4f, Color(0xFF9DB4FF), 0.3f, Color(0xFF8093C8), Color(0xFF3A3A4C), 0.1f, 1.1f, 1.7f, 0.34f,
        )
    }
}

private fun Color.linear(): FloatArray = convert(ColorSpaces.LinearSrgb).let { floatArrayOf(it.red, it.green, it.blue) }

private val SECTION = Color(0xFF4A5166).linear()

private class Matters(
    val matter: Material?, val cut: Material?, val picture: Material?, val glass: Material?, val halo: Material?, val spot: Material?,
    val pictures: List<Texture?>,
) {
    val read = listOf(matter, cut, picture, glass, halo, spot).all { it != null } && pictures.all { it != null }
}

@Composable
private fun rememberMatter(name: String) = rememberMaterial(key = name) { Res.readBytes("files/home3d/$name.filamat") }

/** The home in 3D. Draws only while something changes; [onShown] once its first image is there. */
@Composable
internal fun HomeStage(home: SceneFile, models: SceneFile, state: StageState, camera: HomeCamera, modifier: Modifier = Modifier, onShown: () -> Unit = {}) {
    val view = rememberFilamentViewState()
    var awake by remember { mutableStateOf(true) }
    var ready by remember { mutableStateOf(false) }
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(ready) {
        if (!ready) return@LaunchedEffect
        // The graphics processor prepares the materials at the first image, for seconds on a slow phone. It
        // answers a question on an image once it is drawn: the second answer comes after a whole one.
        repeat(2) { while (withTimeoutOrNull(2_000) { view.answers() } == null) delay(100) }
        shown = true
        onShown()
    }
    val background = MaterialTheme.colorScheme.background
    LaunchedEffect(home, state, shown, background) {
        awake = true
        if (!shown) return@LaunchedEffect
        // The floors slide, the shutters move.
        delay(1_500)
        awake = false
    }
    var turning by remember { mutableStateOf(false) }
    LaunchedEffect(camera) {
        snapshotFlow { camera.state.eye to camera.state.target }.collectLatest {
            turning = true
            delay(400)
            turning = false
        }
    }
    LaunchedEffect(home, state.layout.view) { camera.show(state.layout.framing) }

    val light = if (state.night) StageLight.Night else StageLight.Day
    FilamentSceneView(
        modifier = modifier.onSizeChanged(camera::resized),
        cameraState = camera.state,
        viewState = view,
        postProcessing = LOOK,
        shadows = if (shadowsWork) Shadows.Pcf else null,
        renderingEnabled = awake || turning,
    ) {
        val matters = Matters(
            rememberMatter("matter"), rememberMatter("cut"), rememberMatter("picture"), rememberMatter("glass"), rememberMatter("halo"), rememberMatter("spot"),
            home.pictures.mapIndexed { i, bytes -> rememberTexture(key = home to i) { bytes } },
        )
        SideEffect { ready = matters.read }
        IndirectLight(irradiance = light.around, intensity = light.exposure)
        DirectionalLight(
            direction = SUN,
            color = light.sunColor.linear().let { LinearColor(it[0], it[1], it[2]) },
            intensity = LightIntensity.LuminousPower(light.sun * light.exposure),
            shadow = if (shadowsWork) SHADOW else null,
        )
        Home(home, models, state, camera, light, matters)
    }
    // Laid over the background of the app. Not `transparent`: on iOS that view covers its labels.
    SideEffect {
        view.view?.blendMode = BlendMode.TRANSLUCENT
        view.renderer?.clearOptions = Renderer.ClearOptions().apply {
            clearColor = doubleArrayOf(background.red.toDouble(), background.green.toDouble(), background.blue.toDouble(), 1.0)
            clear = true
        }
    }
}

private suspend fun FilamentViewState.answers() {
    val answer = CompletableDeferred<Unit>()
    pick(1, 1) { answer.complete(Unit) }
    answer.await()
}

private val SUN = Direction(9f, -18f, -12f)
private val SHADOW = ShadowConfig(mapSize = 2048, shadowFar = 120f)
private val LOOK = PostProcessing(colorGrade = ColorGrade(toneMapping = ToneMapping.ACESLegacy), antiAliasing = AntiAliasing(msaaEnabled = true, fxaaEnabled = true))

@Composable
private fun FilamentSceneScope.Home(home: SceneFile, models: SceneFile, state: StageState, camera: HomeCamera, light: StageLight, matters: Matters) {
    val layout = state.layout
    val rooms = remember(home) { home.places.rooms.associateBy { it.id } }
    val byFrame = remember(home) { home.parts.groupBy { it.role.frame } }
    val byLook = remember(models) { models.parts.groupBy { it.role.frame } }
    val devices = remember(state.devices) { state.devices.groupBy { it.frame } }
    val lamps = remember(home, state.devices, state.items) {
        val own = state.devices.mapNotNull { d -> d.room?.let { r -> lampOf(d.live, d.at)?.let { r to it } } }
        val furniture = home.places.items.mapNotNull { i -> i.room?.let { r -> state.items[i.id]?.let { lampOf(it, i) }?.let { r to it } } }
        (own + furniture).groupBy({ it.first }, { it.second })
    }

    @Composable
    fun FilamentSceneScope.Frame(id: String, cut: Float = 1e6f, lawn: Float = 1f) {
        byFrame[id].orEmpty().forEachIndexed { i, p ->
            androidx.compose.runtime.key(i) {
                val room = p.role.room?.let(rooms::get)
                val live = p.role.item?.let(state.items::get)
                val shine = live?.takeIf { it.light && it.on }?.let { it.color to 0.3f + it.bright / 2 }
                when (p.role.part) {
                    "lawn" -> Part(p, matters, light, room, visible = lawn == 1f)
                    // Spread out, one sees under the slopes; the doors and the windows always show.
                    "gable" -> Part(p, matters, light, room, visible = layout.site)
                    "plain" -> {}
                    else -> {
                        val hidden by remember(p, layout) { derivedStateOf { p.role.wall?.let { w -> layout.hides(w, camera) != w.foot } == true } }
                        Part(p, matters, light, room, lamps[p.role.room].orEmpty(), cut = cut, shine = shine, visible = !hidden)
                    }
                }
            }
        }
        devices[id].orEmpty().forEach { d ->
            androidx.compose.runtime.key(d.id) { Device(d, byLook[d.live.look].orEmpty(), matters, light) }
        }
    }

    val land = layout.land
    Group(position = Position(land.x, 0f, land.z), visible = layout.site) { Frame(SITE) }
    home.places.buildings.forEach { b ->
        androidx.compose.runtime.key(b.id) {
            val spot = layout.spotOf(b)
            Group(position = Position(spot.x, 0f, spot.z), rotation = Rotation.axisAngle(Direction.Up, spot.rot), visible = layout.shows(b)) {
                Frame(b.id, lawn = layout.lawnOf(b))
                b.levels.forEach { l ->
                    androidx.compose.runtime.key(l.id) {
                        val y by animateFloatAsState(layout.heightOf(l), tween(if (layout.site) 0 else 500))
                        Group(position = Position(0f, y, 0f), visible = layout.shows(b, l)) { Frame(l.id, cut = layout.cutOf(l)) }
                    }
                }
            }
        }
    }
}

/** An outside wall between the eye and the rooms goes down. */
private fun HomeLayout.hides(w: PartWall, camera: HomeCamera): Boolean {
    if (site) return false
    val (eye, target) = camera.state.eye to camera.state.target
    val (x, z) = eye.x - target.x to eye.z - target.z
    val far = hypot(x, z).coerceAtLeast(1e-4f)
    return (w.out[0] * x + w.out[1] * z) / far > 0.12f
}

@Composable
private fun FilamentSceneScope.Device(d: StagedDevice, parts: List<ScenePart>, matters: Matters, light: StageLight) {
    val at = d.at
    val open by animateFloatAsState(d.live.open, tween(1_200))
    Group(position = Position(at.x, at.y, at.z), rotation = Rotation.axisAngle(Direction.Up, -at.rot)) {
        parts.forEachIndexed { i, p ->
            androidx.compose.runtime.key(i) {
                val shine = d.live.shineOf(p.role.part)
                when (p.role.part) {
                    "rise" -> Part(p, matters, light, position = Position(0f, p.role.from, 0f), scale = Scale(1f, (at.rise - p.role.from).coerceAtLeast(0.1f), 1f))
                    "slats" -> at.open?.let { o ->
                        val h = (o.top - o.bottom) * (1 - open).coerceAtLeast(0.03f)
                        Part(p, matters, light, position = Position(0f, o.top - h, 0f), scale = Scale(o.w, h, 1f))
                    }
                    "fire" -> Part(p, matters, light, shine = shine, visible = d.live.on)
                    else -> Part(p, matters, light, shine = shine)
                }
            }
        }
    }
}

private const val LAMPS = 6

@Composable
private fun FilamentSceneScope.Part(
    p: ScenePart,
    matters: Matters,
    light: StageLight,
    room: SceneRoom? = null,
    lamps: List<Lamp> = emptyList(),
    cut: Float = 1e6f,
    shine: Pair<Color, Float>? = null,
    visible: Boolean = true,
    position: Position = Position(0f),
    scale: Scale = Scale(1f),
) {
    val role = p.role
    fun MaterialInstance.lampsOf(force: Float) {
        val at = FloatArray(4 * LAMPS) { if (it % 4 == 1) -99f else 0f }
        val color = FloatArray(4 * LAMPS)
        lamps.take(LAMPS).forEachIndexed { i, l ->
            at[4 * i] = l.x
            at[4 * i + 1] = l.y
            at[4 * i + 2] = l.z
            val c = l.color.linear()
            for (k in 0..2) color[4 * i + k] = c[k] * l.force * force
        }
        setParameter("lampAt", MaterialInstance.FloatElement.FLOAT4, at, 0, LAMPS)
        setParameter("lampColor", MaterialInstance.FloatElement.FLOAT4, color, 0, LAMPS)
        setParameter("reach", room?.reach ?: 1e6f)
    }
    val picture = role.image?.let(matters.pictures::getOrNull)
    val material = when (role.kind) {
        "halo" -> rememberMaterialInstance(matters.halo, lamps, light) {
            lampsOf(1f)
            setParameter("gain", light.halo)
        }
        "spot" -> rememberMaterialInstance(matters.spot) { setParameter("color", 0.006f, 0.004f, 0.002f, 0.55f) }
        else -> {
            val own = when {
                role.kind == "glass" -> matters.glass
                role.image != null -> matters.picture
                role.cut || role.both -> matters.cut
                else -> matters.matter
            }
            // A picture must be there before the surface is drawn with it.
            rememberMaterialInstance(own.takeIf { role.image == null || picture != null }, lamps, light, cut, shine, picture) {
                val c = role.color
                setParameter("color", c[0], c[1], c[2], role.alpha)
                val g = shine?.let { (color, force) -> color.linear().map { it * force * light.exposure } } ?: DARK
                setParameter("glow", g[0], g[1], g[2], 0f)
                setParameter("roughness", role.rough)
                setParameter("grain", role.grain)
                lampsOf(1f)
                setParameter("warm", light.warm)
                val b = room?.takeIf { it.corners }?.box ?: NO_BOX
                setParameter("box", b[0], b[1], b[2], b[3])
                setParameter("cut", if (role.cut) cut else 1e6f)
                setParameter("section", SECTION[0] * light.exposure, SECTION[1] * light.exposure, SECTION[2] * light.exposure, if (role.solid) 1f else 0f)
                if (picture != null) setParameter("picture", picture, TextureSampler(TextureSampler.MinFilter.LINEAR_MIPMAP_LINEAR, TextureSampler.MagFilter.LINEAR, TextureSampler.WrapMode.REPEAT))
            }
        }
    }
    val solid = role.kind == "matter"
    Mesh(
        material, p.positions, p.normals, p.uvs, p.indices,
        position = position, scale = scale,
        visible = visible && (role.kind != "halo" || lamps.isNotEmpty()),
        castShadows = solid && role.shadow, receiveShadows = solid,
    )
}

private val DARK = listOf(0f, 0f, 0f)
private val NO_BOX = listOf(0f, 0f, 0f, 0f)
