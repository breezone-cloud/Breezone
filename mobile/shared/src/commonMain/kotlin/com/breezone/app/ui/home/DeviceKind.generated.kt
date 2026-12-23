// Generated from server/contracts/traits by `BREEZONE_WRITE_GENERATED=1 cargo test --test generated` (in server/): do not edit.

package com.breezone.app.ui.home

import com.breezone.app.resources.*
import org.jetbrains.compose.resources.StringResource

/**
 * A kind of device, as cards and lists group them (`contracts/ui.json`, the order of the web): its
 * name, the name of its icon ([uiIcon]) and the page that handles it ([AppPage.pageId]).
 */
enum class DeviceKind(val id: String, val label: StringResource, val iconName: String, val pageId: String?) {
    Climate("climate", Res.string.device_kind_climate, "thermometer", "climate"),
    Charger("charger", Res.string.device_kind_charger, "plug-zap", "charging"),
    Light("light", Res.string.device_kind_light, "lightbulb", "lights"),
    Shutter("shutter", Res.string.device_kind_shutter, "blinds", "shutters"),
    Window("window", Res.string.device_kind_window, "app-window", "shutters"),
    Door("door", Res.string.device_kind_door, "door-open", "shutters"),
    Ventilation("ventilation", Res.string.device_kind_ventilation, "fan", "ventilation"),
    RoomAir("room-air", Res.string.device_kind_room_air, "wind", "ventilation"),
    Switch("switch", Res.string.device_kind_switch, "power", "plugs"),
    Solar("solar", Res.string.device_kind_solar, "solar-panel", "solar"),
    Battery("battery", Res.string.device_kind_battery, "battery", "energy"),
    Energy("energy", Res.string.device_kind_energy, "zap", "energy"),
    Sensor("sensor", Res.string.device_kind_sensor, "gauge", null),
    Camera("camera", Res.string.device_kind_camera, "cctv", "cameras"),
    Speaker("speaker", Res.string.device_kind_speaker, "speaker", null),
    Tv("tv", Res.string.device_kind_tv, "tv", "plugs"),
    Remote("remote", Res.string.device_kind_remote, "gamepad", "plugs"),
    Other("other", Res.string.device_kind_other, "box", null),
    ;

    companion object {
        fun byId(id: String?) = entries.firstOrNull { it.id == id }
    }
}
