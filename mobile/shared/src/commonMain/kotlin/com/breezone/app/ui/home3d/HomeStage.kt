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
import androidx.compose.ui.graphics.lerp
import com.breezone.app.data.PlanRoom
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
import kotlin.math.atan2
import kotlin.math.hypot
import kotlin.math.sqrt

/** A device in the home, as it is now. */
internal data class StagedDevice(val id: Long, val frame: String, val room: String?, val at: Stand, val live: LiveLook)

/** What the home shows: its plan in a view, with its devices and the furniture that is one. */
internal data class StageState(
    val layout: HomeLayout,
    val night: Boolean,
    val devices: List<StagedDevice>,
    val items: Map<String, LiveLook>,
    /** How the furniture is turned, in degrees. */
    val turned: Map<String, Double> = emptyMap(),
    val sky: SkyState? = null,
    val energy: StagedEnergy? = null,
    /** The charger, on the land, when no car stands for it. */
    val charger: List<Float>? = null,
)

/** The lights of the "Réaliste" style (`styles.ts`), their force times its exposure. */
private class StageLight(
    sun: Float,
    sunColor: Color,
    private val sky: Float,
    private val skyColor: Color,
    private val groundColor: Color,
    private val reflections: Float,
    val exposure: Float,
    /** How much the lamps light the surfaces, and their halo the walls. */
    warm: Float,
    halo: Float,
    /** The fog of this light. */
    val haze: Color,
) {
    val sun = sun * exposure
    val sunColor = sunColor.linear()
    val warm = warm * exposure
    val halo = halo * exposure

    /** The sky over the ground, and what the smooth surfaces reflect, as the web works them out. */
    fun around(force: Float) = SphericalHarmonics(
        bands = 2,
        coefficients = run {
            val (s, g) = skyColor.linear() to groundColor.linear()
            val k = sky * force / kotlin.math.PI.toFloat()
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
            2.8f, Color(0xFFFFE6C2), 1.4f, Color(0xFFDFEAFF), Color(0xFFB9A98F), 0.55f, 0.82f, 0.3f, 0.12f, Color(0xFFAAB3BF),
        )
        val Night = StageLight(
            0.4f, Color(0xFF9DB4FF), 0.3f, Color(0xFF8093C8), Color(0xFF3A3A4C), 0.1f, 1.1f, 1.7f, 0.34f, Color(0xFF1D2430),
        )
    }
}

/** The light of a view under its weather. */
private class StageAir(val light: StageLight, val sky: SkyState?, north: Double, night: Boolean) {
    val kind = sky?.kind ?: SkyKind.Clear
    private val from = if (night) null else sky?.let { sunFrom(it, north) }
    val around = light.around(kind.sky)
    val sun = light.sun * kind.sun
    /** Where the weather puts the sun; null: it follows the eye. */
    val towards = from?.let { Direction(-it[0], -it[1], -it[2]) }
    /** Low, the sun turns orange. */
    val sunColor = light.sunColor.let { c ->
        val k = from?.let { (0.55f - it[1]).coerceAtLeast(0f) } ?: 0f
        LinearColor(c[0] + (EVENING[0] - c[0]) * k, c[1] + (EVENING[1] - c[1]) * k, c[2] + (EVENING[2] - c[2]) * k)
    }
}

private fun Color.linear(): FloatArray = convert(ColorSpaces.LinearSrgb).let { floatArrayOf(it.red, it.green, it.blue) }

private val EVENING = Color(0xFFFF9A4D).linear()
private val SECTION = Color(0xFF4A5166).linear()

private class Matters(
    val matter: Material?, val cut: Material?, val picture: Material?, val glass: Material?, val halo: Material?, val spot: Material?, val air: Material?, val drop: Material?,
    val pictures: List<Texture?>,
) {
    val read = listOf(matter, cut, picture, glass, halo, spot, air, drop).all { it != null } && pictures.all { it != null }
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

    val north = state.layout.north
    val air = remember(state.night, state.sky, north) { StageAir(if (state.night) StageLight.Night else StageLight.Day, state.sky, north, state.night) }
    FilamentSceneView(
        modifier = modifier.onSizeChanged(camera::resized),
        cameraState = camera.state,
        viewState = view,
        postProcessing = LOOK,
        shadows = if (shadowsWork) Shadows.Pcf else null,
        renderingEnabled = awake || turning,
    ) {
        val matters = Matters(
            rememberMatter("matter"), rememberMatter("cut"), rememberMatter("picture"), rememberMatter("glass"), rememberMatter("halo"), rememberMatter("spot"), rememberMatter("air"), rememberMatter("drop"),
            home.pictures.mapIndexed { i, bytes -> rememberTexture(key = home to i) { bytes } },
        )
        SideEffect { ready = matters.read }
        IndirectLight(irradiance = air.around, intensity = air.light.exposure)
        Sun(air, camera)
        Home(home, models, state, camera, air, matters)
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

/** Apart: it reads the camera, which moves at each image. */
@Composable
private fun FilamentSceneScope.Sun(air: StageAir, camera: HomeCamera) {
    val towards = air.towards ?: run {
        val (eye, target) = camera.state.eye to camera.state.target
        val at = sunBeside(atan2(eye.x - target.x, eye.z - target.z))
        Direction(-at[0], -at[1], -at[2])
    }
    DirectionalLight(
        direction = towards,
        color = air.sunColor,
        intensity = LightIntensity.LuminousPower(air.sun),
        shadow = if (shadowsWork) SHADOW else null,
    )
}

private suspend fun FilamentViewState.answers() {
    val answer = CompletableDeferred<Unit>()
    pick(1, 1) { answer.complete(Unit) }
    answer.await()
}

private val SHADOW = ShadowConfig(mapSize = 2048, shadowFar = 120f)
private val LOOK = PostProcessing(colorGrade = ColorGrade(toneMapping = ToneMapping.ACESLegacy), antiAliasing = AntiAliasing(msaaEnabled = true, fxaaEnabled = true))

@Composable
private fun FilamentSceneScope.Home(home: SceneFile, models: SceneFile, state: StageState, camera: HomeCamera, air: StageAir, matters: Matters) {
    val layout = state.layout
    val rooms = remember(home) { home.places.rooms.associateBy { it.id } }
    val byFrame = remember(home) { home.parts.groupBy { it.role.frame } }
    val byLook = remember(models) { models.parts.groupBy { it.role.frame } }
    val charges = remember(home, state.items, state.turned) {
        val cars = state.items.mapNotNull { (id, live) -> live.charge?.tint?.let { id to it } }.toMap()
        if (cars.isEmpty()) return@remember emptyMap()
        home.parts.filter { it.role.item in cars && it.role.kind == "matter" }.groupBy { it.role.frame to it.role.item!! }
            .mapNotNull { (at, parts) -> chargeSpot(parts, state.turned[at.second] ?: 0.0)?.let { Triple(at.first, it, cars.getValue(at.second)) } }
            .groupBy { it.first }
    }
    val devices = remember(state.devices) { state.devices.groupBy { it.frame } }
    val lamps = remember(home, state.devices, state.items) {
        val own = state.devices.mapNotNull { d -> d.room?.let { r -> lampOf(d.live, d.at)?.let { r to it } } }
        val furniture = home.places.items.mapNotNull { i -> i.room?.let { r -> state.items[i.id]?.let { lampOf(it, i) }?.let { r to it } } }
        (own + furniture).groupBy({ it.first }, { it.second })
    }

    @Composable
    fun FilamentSceneScope.Frame(id: String, cut: Float = UNCUT, lawn: Float = 1f, ground: Boolean = false) {
        byFrame[id].orEmpty().forEachIndexed { i, p ->
            androidx.compose.runtime.key(i) {
                val room = p.role.room?.let(rooms::get)
                val live = p.role.item?.let(state.items::get)
                val shine = live?.takeIf { it.light && it.on }?.let { it.color to 0.3f + it.bright / 2 }
                val opens = p.role.cutaway
                if (p.role.land != null) {
                    Part(p, matters, air, visible = ground && (p.role.land != "patch" || !layout.site))
                } else if (opens != null) {
                    val shown by remember(p, layout, cut) { derivedStateOf { opens.shows(cut < UNCUT, opens.out?.let { !hides(it, camera.state.eye, camera.state.target) } == true) } }
                    Part(p, matters, air, room, lamps[p.role.room].orEmpty(), shine = shine, visible = shown)
                } else when (p.role.part) {
                    "lawn" -> Part(p, matters, air, room, visible = lawn == 1f)
                    // Spread out, one sees under the slopes; the doors and the windows always show.
                    "gable" -> Part(p, matters, air, room, visible = layout.site)
                    "plain" -> {}
                    else -> {
                        val hidden by remember(p, layout) { derivedStateOf { p.role.wall?.let { w -> layout.hides(w, camera) != w.foot } == true } }
                        Part(p, matters, air, room, lamps[p.role.room].orEmpty(), cut = cut, shine = shine, visible = !hidden)
                    }
                }
            }
        }
        charges[id].orEmpty().forEachIndexed { i, (_, spot, color) ->
            androidx.compose.runtime.key("charge", i) {
                Glow(rememberMaterialInstance(matters.spot, color) { color.linear().let { setParameter("color", it[0], it[1], it[2], 1f) } }, spot)
            }
        }
        devices[id].orEmpty().forEach { d ->
            androidx.compose.runtime.key(d.id) { Device(d, byLook[d.live.look].orEmpty(), matters, air) }
        }
    }

    val land = layout.land
    Group(position = Position(land.x, 0f, land.z), visible = layout.site) {
        Frame(SITE)
        home.places.energy?.takeIf { layout.site }?.let { places -> state.energy?.let { Energy(it, places, state.charger, byFrame["energy"].orEmpty(), matters, air) } }
    }
    Fall(layout, air.kind, matters)
    home.places.buildings.forEach { b ->
        androidx.compose.runtime.key(b.id) {
            val spot = layout.spotOf(b)
            Group(position = Position(spot.x, 0f, spot.z), rotation = Rotation.axisAngle(Direction.Up, spot.rot), visible = layout.shows(b)) {
                val ground = layout.groundOf(b)
                val drawn = remember(home, b) { byFrame[b.id].orEmpty().any { it.role.land != null } }
                Frame(b.id, lawn = if (drawn && ground) 0f else layout.lawnOf(b), ground = ground)
                b.levels.forEach { l ->
                    androidx.compose.runtime.key(l.id) {
                        val y by animateFloatAsState(layout.heightOf(l), tween(if (layout.site) 0 else 500))
                        Group(position = Position(0f, y, 0f), visible = layout.shows(b, l)) {
                            Frame(l.id, cut = layout.cutOf(l))
                            if (!layout.site) state.energy?.let { Heat(layout.roomsOf(l), it.heat, matters) }
                        }
                    }
                }
            }
        }
    }
}

/** What stands on the land for the energy, and its lines. */
@Composable
private fun FilamentSceneScope.Energy(now: StagedEnergy, places: SceneEnergy, charger: List<Float>?, parts: List<ScenePart>, matters: Matters, air: StageAir) {
    parts.forEachIndexed { i, p ->
        androidx.compose.runtime.key(i) {
            when (p.role.part) {
                "charge" -> if (now.soc != null && Flow.Battery in now.ways) {
                    val k = (now.soc / 20f).coerceAtLeast(0.03f)
                    val low = remember(p) { (1 until p.positions.size step 3).minOf { p.positions[it] } }
                    Part(p, matters, air, shine = Flow.Battery.tint to 0.7f, position = Position(0f, low * (1 - k), 0f), scale = Scale(1f, k, 1f))
                }
                "battery" -> if (Flow.Battery in now.ways) Part(p, matters, air)
                "panels" -> if (Flow.Solar in now.ways) Part(p, matters, air)
                else -> Part(p, matters, air)
            }
        }
    }
    now.ways.forEach { (flow, way) ->
        androidx.compose.runtime.key(flow) {
            val path = remember(places, charger, flow) { places.pathOf(flow, charger?.toFloatArray()) }
            if (path != null) {
                Tint(flow.tint, if (way == 0) 0.25f else 0.6f, remember(path) { tube(path) }, matters)
                if (way != 0) Tint(flow.tint, 1f, remember(path, way) { arrows(path, way < 0) }, matters)
            }
        }
    }
}

private val LITTLE = Color(0xFFFFC94D)
private val MUCH = Color(0xFFFF5A2E)

/** The floors of the rooms, warmer where more is used. */
@Composable
private fun FilamentSceneScope.Heat(rooms: List<PlanRoom>, heat: Map<String, Int>, matters: Matters) {
    rooms.forEach { r ->
        val step = heat[r.id] ?: return@forEach
        androidx.compose.runtime.key(r.id) {
            val floor = remember(r.poly) { floorOf(r.poly, if (r.out) -0.14f else 0.03f) }
            if (floor != null) Tint(lerp(LITTLE, MUCH, step / 8f), 0.18f + 0.42f * sqrt(step / 8f), floor, matters)
        }
    }
}

@Composable
private fun FilamentSceneScope.Tint(color: Color, alpha: Float, shape: Dots, matters: Matters) =
    Glow(rememberMaterialInstance(matters.spot, color, alpha) { color.linear().let { setParameter("color", it[0], it[1], it[2], alpha) } }, shape)

/** The rain or the snow over what is seen. */
@Composable
private fun FilamentSceneScope.Fall(layout: HomeLayout, kind: SkyKind, matters: Matters) {
    val room = layout.sky
    val drops = remember(kind, room) { fall(kind, room) } ?: return
    val rain = kind == SkyKind.Rain
    val color = if (rain) RAIN else SNOW
    Glow(
        rememberMaterialInstance(matters.drop, kind, layout.site) {
            setParameter("color", color[0], color[1], color[2], if (rain) 0.5f else 0.95f)
            val flake = if (layout.site) 0.2f else 0.12f
            if (rain) setParameter("size", 0.03f, 0.45f) else setParameter("size", flake, flake)
            setParameter("tall", if (rain) 1f else 0f)
        },
        drops,
    )
}

private val RAIN = Color(0xFFA9C4EA).linear()
private val SNOW = floatArrayOf(1f, 1f, 1f)

/** An outside wall between the eye and the rooms goes down. */
private fun HomeLayout.hides(w: PartWall, camera: HomeCamera) = !site && hides(w.out, camera.state.eye, camera.state.target)

private fun hides(out: List<Float>, eye: Position, target: Position): Boolean {
    val (x, z) = eye.x - target.x to eye.z - target.z
    val far = hypot(x, z).coerceAtLeast(1e-4f)
    return (out[0] * x + out[1] * z) / far > 0.12f
}

@Composable
private fun FilamentSceneScope.Device(d: StagedDevice, parts: List<ScenePart>, matters: Matters, air: StageAir) {
    val at = d.at
    val open by animateFloatAsState(d.live.open, tween(1_200))
    Group(position = Position(at.x, at.y, at.z), rotation = Rotation.axisAngle(Direction.Up, -at.rot)) {
        parts.forEachIndexed { i, p ->
            androidx.compose.runtime.key(i) {
                val shine = d.live.shineOf(p.role.part)
                when (p.role.part) {
                    "rise" -> Part(p, matters, air, position = Position(0f, p.role.from, 0f), scale = Scale(1f, (at.rise - p.role.from).coerceAtLeast(0.1f), 1f))
                    "slats" -> at.open?.let { o ->
                        val h = (o.top - o.bottom) * (1 - open).coerceAtLeast(0.03f)
                        Part(p, matters, air, position = Position(0f, o.top - h, 0f), scale = Scale(o.w, h, 1f))
                    }
                    "fire" -> Part(p, matters, air, shine = shine, visible = d.live.on)
                    else -> Part(p, matters, air, shine = shine)
                }
            }
        }
        if (d.live.blows) {
            val wind = rememberMaterialInstance(matters.air, d.live.tone) { d.live.tone.linear().let { setParameter("color", it[0], it[1], it[2]) } }
            val dots = if (d.live.look == "ac") AIR else VENT_AIR
            for (way in d.live.draughts) Group(rotation = Rotation.axisAngle(Direction.Up, way.around)) {
                if (!way.falls) Glow(wind, dots)
                else Group(scale = Scale(1f, 1f, way.flat)) {
                    Group(rotation = Rotation.axisAngle(Direction(1f, 0f, 0f), 90f)) { Glow(wind, dots) }
                }
            }
        }
    }
}

@Composable
private fun FilamentSceneScope.Glow(material: MaterialInstance?, dots: Dots) =
    Mesh(material, dots.positions, dots.normals, dots.uvs, dots.indices, castShadows = false, receiveShadows = false)

private const val LAMPS = 6

@Composable
private fun FilamentSceneScope.Part(
    p: ScenePart,
    matters: Matters,
    air: StageAir,
    room: SceneRoom? = null,
    lamps: List<Lamp> = emptyList(),
    cut: Float = UNCUT,
    shine: Pair<Color, Float>? = null,
    visible: Boolean = true,
    position: Position = Position(0f),
    scale: Scale = Scale(1f),
) {
    val role = p.role
    fun MaterialInstance.lampsOf(force: Float) {
        val at = FloatArray(4 * LAMPS) { if (it % 4 == 1) -99f else 0f }
        val color = FloatArray(4 * LAMPS)
        val dir = FloatArray(4 * LAMPS)
        lamps.take(LAMPS).forEachIndexed { i, l ->
            at[4 * i] = l.x
            at[4 * i + 1] = l.y
            at[4 * i + 2] = l.z
            val c = l.color.linear()
            for (k in 0..2) color[4 * i + k] = c[k] * l.force * force
            l.dir?.forEachIndexed { k, v -> dir[4 * i + k] = v }
        }
        setParameter("lampAt", MaterialInstance.FloatElement.FLOAT4, at, 0, LAMPS)
        setParameter("lampColor", MaterialInstance.FloatElement.FLOAT4, color, 0, LAMPS)
        setParameter("lampDir", MaterialInstance.FloatElement.FLOAT4, dir, 0, LAMPS)
        setParameter("reach", room?.reach ?: 1e6f)
    }
    val picture = role.image?.let(matters.pictures::getOrNull)
    val material = when (role.kind) {
        "halo" -> rememberMaterialInstance(matters.halo, lamps, air) {
            lampsOf(1f)
            setParameter("gain", air.light.halo)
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
            rememberMaterialInstance(own.takeIf { role.image == null || picture != null }, lamps, air, cut, shine, picture) {
                val c = role.color
                val dry = if (role.weather && air.kind == SkyKind.Rain && role.kind == "matter") 0.72f else 1f
                setParameter("color", c[0] * dry, c[1] * dry, c[2] * dry, role.alpha)
                setParameter("snow", if (role.weather && air.kind == SkyKind.Snow) 1f else 0f)
                val haze = air.light.haze.linear()
                setParameter("haze", haze[0], haze[1], haze[2], if (air.kind == SkyKind.Fog) 1f else 0f)
                val g = shine?.let { (color, force) -> color.linear().map { it * force * air.light.exposure } } ?: DARK
                setParameter("glow", g[0], g[1], g[2], 0f)
                setParameter("roughness", role.rough)
                setParameter("grain", role.grain)
                lampsOf(1f)
                setParameter("warm", air.light.warm)
                val b = room?.takeIf { it.corners }?.box ?: NO_BOX
                setParameter("box", b[0], b[1], b[2], b[3])
                setParameter("cut", if (role.cut) cut else UNCUT)
                setParameter("section", SECTION[0] * air.light.exposure, SECTION[1] * air.light.exposure, SECTION[2] * air.light.exposure, if (role.solid) 1f else 0f)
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
