import type {
  AutomationCondition,
  AutomationInput,
  AutomationMeasure,
  AutomationStep,
  AutomationTrigger,
  DeviceView,
  RoutineAction,
} from "@/lib/api"
import { isComfortAction, isDeviceAction } from "@/lib/api"
import { deviceType } from "@/lib/device-icons"

const ofMeasure = (m: AutomationMeasure): number[] =>
  m.kind === "device" ? [m.device_id] : []

export const conditionDevices = (c: AutomationCondition): number[] =>
  c.kind === "group"
    ? c.conditions.flatMap(conditionDevices)
    : c.kind === "state" || c.kind === "reachable"
      ? [c.device_id]
      : c.kind === "measure"
        ? ofMeasure(c.measure)
        : []

const triggerDevices = (w: AutomationTrigger): number[] =>
  w.kind === "state" || w.kind === "button"
    ? [w.device_id]
    : w.kind === "measure"
      ? ofMeasure(w.measure)
      : w.kind === "unreachable" && w.device_id != null
        ? [w.device_id]
        : []

const stepDevices = (s: AutomationStep): number[] =>
  s.kind === "wait_until"
    ? conditionDevices(s.condition)
    : "device_id" in s
      ? [s.device_id]
      : []

type Rule = Pick<AutomationInput, "triggers" | "conditions" | "actions"> & {
  else?: AutomationStep[] | null
  over?: AutomationStep[] | null
}

/** Every device a rule reads or drives. */
export function ruleDevices(rule: Rule): number[] {
  return [
    ...rule.triggers.flatMap(triggerDevices),
    ...rule.conditions.flatMap(conditionDevices),
    ...[...rule.actions, ...(rule.else ?? []), ...(rule.over ?? [])].flatMap(
      stepDevices
    ),
  ]
}

/**
 * The types of device a rule drives (not those it only reads), in its three lists of steps and
 * through the scenes it starts, among `devices`: those of the installation shown. What it drives
 * elsewhere, or no longer exists, does not count.
 */
export function drivenTypes(
  rule: Rule,
  devices: Pick<
    DeviceView,
    "id" | "kind" | "traits" | "installation_id" | "room_id"
  >[],
  sceneActions: (routine: number) => RoutineAction[]
): Set<string> {
  const typesOf = (some: (d: (typeof devices)[number]) => boolean) =>
    devices.filter(some).map((d) => deviceType(d).id)
  const ofComfort = (room: number | null) =>
    typesOf((d) => room === null || d.room_id === room).filter(
      (x) => x === "climate"
    )
  const ofStep = (s: AutomationStep): string[] => {
    if (s.kind === "group")
      return typesOf(
        (d) =>
          d.installation_id === null &&
          (s.room_id == null || d.room_id === s.room_id)
      ).filter((x) => x === s.device_type)
    if (s.kind === "comfort") return ofComfort(s.room_id)
    if (s.kind === "scene")
      return sceneActions(s.routine_id).flatMap((a) =>
        isDeviceAction(a)
          ? typesOf((d) => d.id === a.device_id)
          : isComfortAction(a)
            ? ofComfort(a.comfort.room_id)
            : typesOf((d) => d.installation_id === a.installation_id)
      )
    return "device_id" in s ? typesOf((d) => d.id === s.device_id) : []
  }
  return new Set(
    [...rule.actions, ...(rule.else ?? []), ...(rule.over ?? [])].flatMap(
      ofStep
    )
  )
}

/** The devices a rule names that no longer exist (deleted, or their module removed). */
export function goneDevices(rule: Rule, known: Set<number>): number[] {
  return [...new Set(ruleDevices(rule).filter((id) => !known.has(id)))]
}
