import type { DeviceView, Mode, TraitInfo } from "@/lib/api"
import { CHARGER_STATUS, chargerStatus } from "@/lib/charger"
import { coverState, coverText } from "@/lib/covers"
import { deviceType } from "@/lib/device-icons"
import {
  formatTemp,
  kwh,
  MODE_LABEL,
  number,
  relativeTime,
  watts,
} from "@/lib/format"
import { primaryText } from "@/lib/generic-device"
import { heaterMode, isHeater } from "@/lib/heaters"
import { t } from "@/lib/i18n"
import { cameraEvent, sensorText } from "@/lib/sensors"
import { HEATER_MODE_LABEL, HEATER_MODE_TONE } from "@/components/heaters"
import { zoneOf } from "./model"

const state = (d: DeviceView) => (d.state ?? {}) as Record<string, unknown>
const num = (v: unknown) => (typeof v === "number" ? v : null)

/** What a device shows on a line: its state in words, its value, how its icon looks. */
export function look(
  d: DeviceView,
  catalog?: TraitInfo[]
): {
  text: string | null
  value: string | null
  tone: string | null
  shutter: number | null | undefined
} {
  const s = state(d)
  const none = { text: null, value: null, tone: null, shutter: undefined }
  if (!d.available) return { ...none, text: t("indisponible") }
  switch (deviceType(d).id) {
    case "climate": {
      // An electric heater has a mode, not an on and off nor a setpoint.
      if (isHeater(d)) {
        const mode = heaterMode(d)
        const temp = num(s.room_temp)
        const p = num(s.power)
        return {
          ...none,
          text: mode && HEATER_MODE_LABEL[mode],
          value:
            temp !== null ? formatTemp(temp) : p !== null ? watts(p) : null,
          tone: mode && mode !== "off" ? HEATER_MODE_TONE[mode].text : null,
        }
      }
      const on = s.on === true
      const temp = num(s.room_temp)
      const mode =
        typeof s.mode === "string" ? MODE_LABEL[s.mode as Mode] : null
      return {
        ...none,
        text: on ? mode : t("Éteinte"),
        value:
          on && num(s.setpoint) !== null
            ? `${formatTemp(temp)} → ${formatTemp(num(s.setpoint))}`
            : formatTemp(temp),
        tone: !on ? null : s.mode === "cooling" ? "text-cool" : "text-heat",
      }
    }
    case "light": {
      const on = s.on === true
      const b = num(s.brightness)
      return {
        ...none,
        text: on
          ? b !== null
            ? `${Math.round(b)} %`
            : t("allumée")
          : t("éteinte"),
        tone: on ? "text-warning" : null,
      }
    }
    case "switch": {
      const on = s.on === true
      const p = num(s.power)
      return {
        ...none,
        text: on ? t("allumé") : t("éteint"),
        value: on && p !== null ? watts(p) : null,
        tone: on ? "text-warning" : null,
      }
    }
    case "shutter":
    case "window":
    case "door": {
      const c = coverState(d)
      return {
        ...none,
        value: coverText(c),
        shutter: typeof c.position === "number" ? c.position : null,
      }
    }
    case "charger": {
      const status = chargerStatus(s as Parameters<typeof chargerStatus>[0])
      const p = num(s.power)
      return {
        ...none,
        text: CHARGER_STATUS[status] ?? null,
        value:
          [
            p !== null && p > 0 ? watts(p) : null,
            num(s.session_energy) ? kwh(num(s.session_energy)) : null,
          ]
            .filter(Boolean)
            .join(" · ") || null,
        tone: status === "charging" ? "text-primary" : null,
      }
    }
    case "ventilation":
    case "room-air": {
      const level = num(s.level)
      const flow = num(s.flow)
      return {
        ...none,
        value:
          level !== null
            ? `${level} %`
            : flow !== null
              ? `${number(flow, 0)} m³/h`
              : null,
      }
    }
    case "sensor":
      return { ...none, value: sensorText(s) }
    case "camera": {
      const at = num(s.last_event_at)
      return {
        ...none,
        text: s.online === true ? t("en ligne") : t("hors ligne"),
        value:
          typeof s.last_event === "string" && at
            ? t("{event}, {when}", {
                event: cameraEvent(s.last_event),
                when: relativeTime(at),
              })
            : null,
        tone: s.motion === true ? "text-warning" : null,
      }
    }
    case "speaker": {
      const playing = s.playing === true
      const words = (v: unknown) => (typeof v === "string" && v ? v : null)
      const what =
        [words(s.artist), words(s.title)].filter(Boolean).join(" – ") ||
        words(s.station) ||
        (s.source === "tv" ? t("télévision") : null)
      return {
        ...none,
        text: playing ? t("en lecture") : t("en pause"),
        value: playing ? what : null,
        tone: playing ? "text-primary" : null,
      }
    }
    case "tv": {
      const on = s.on === true
      const words = (v: unknown) => (typeof v === "string" && v ? v : null)
      return {
        ...none,
        text: on ? t("allumé") : t("en veille"),
        value: on ? (words(s.app) ?? words(s.input)) : null,
        tone: on ? "text-primary" : null,
      }
    }
    default: {
      // A kind this version does not know: what its traits' descriptors say sums it up.
      const p = num(s.power)
      return {
        ...none,
        value: primaryText(d, catalog) ?? (p !== null ? watts(p) : null),
      }
    }
  }
}

/** Where the devices of a type are handled in the menu. */
export const TYPE_PAGE: Record<string, string> = {
  climate: "/climatisation",
  light: "/lumieres",
  shutter: "/volets",
  window: "/volets",
  door: "/volets",
  ventilation: "/ventilation",
  "room-air": "/ventilation",
  charger: "/recharge",
  solar: "/solaire",
  energy: "/energie",
  switch: "/prises",
  remote: "/prises",
}

/** The page a device already has of its own: a zone, a camera. */
export function ownPage(d: DeviceView): string | null {
  const zone = zoneOf(d)
  if (zone)
    return `/zones/${zone.installation_id}/${zone.system_id}/${zone.zone_id}`
  return deviceType(d).id === "camera" ? "/cameras" : null
}
