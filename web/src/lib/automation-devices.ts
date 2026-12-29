import type {
  AutomationCondition,
  AutomationInput,
  AutomationMeasure,
  AutomationStep,
  AutomationTrigger,
  RoutineAction,
} from "@/lib/api"
import { isDeviceAction } from "@/lib/api"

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
 * through the scenes it starts. `typeOf` gives the type of a device (none: it no longer exists).
 */
export function drivenTypes(
  rule: Rule,
  typeOf: (device: number) => string | undefined,
  sceneActions: (routine: number) => RoutineAction[]
): Set<string> {
  const ofStep = (s: AutomationStep): (string | undefined)[] => {
    if (s.kind === "group") return [s.device_type]
    if (s.kind === "comfort") return ["climate"]
    if (s.kind === "scene")
      return sceneActions(s.routine_id).map((a) =>
        isDeviceAction(a)
          ? typeOf(a.device_id)
          : // A zone of an installation, or a comfort profile.
            "climate"
      )
    return "device_id" in s ? [typeOf(s.device_id)] : []
  }
  return new Set(
    [...rule.actions, ...(rule.else ?? []), ...(rule.over ?? [])]
      .flatMap(ofStep)
      .filter((x) => x !== undefined)
  )
}

/** The devices a rule names that no longer exist (deleted, or their module removed). */
export function goneDevices(rule: Rule, known: Set<number>): number[] {
  return [...new Set(ruleDevices(rule).filter((id) => !known.has(id)))]
}
