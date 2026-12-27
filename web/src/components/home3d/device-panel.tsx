import { useMutation, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { api, type DeviceView } from "@/lib/api"
import { isCover } from "@/lib/covers"
import { hasTrait } from "@/lib/device-icons"
import { errorText } from "@/lib/format"
import { heaterAlone, isHeater } from "@/lib/heaters"
import { ClimateDeviceCard } from "@/components/climate-device-card"
import { HeaterRoomCard } from "@/components/heaters"
import { useOverview } from "@/components/overview/context"
import { DeviceLine } from "@/components/overview/device-line"
import { isModuleClimate, zoneOf } from "@/components/overview/model"
import { Switch } from "@/components/ui/switch"
import { ZoneCard } from "@/components/zone-card"
import { LightPanel } from "@/pages/lights"
import { useSwitchOne } from "@/pages/plugs"
import { ShutterCard } from "@/pages/shutters"
import { isLight } from "./looks"

/** Switches lights together: each by its own trait, or the relay of the plug that feeds it. */
export function useLights() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: ({ lights, on }: { lights: DeviceView[]; on: boolean }) =>
      Promise.all(
        lights.map((d) =>
          api.act(
            d.id,
            hasTrait(d, "light") ? "light" : "switch.relay",
            "set",
            {
              on,
            }
          )
        )
      ),
    onSettled: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
}

const isOn = (d: DeviceView) =>
  d.available && (d.state as { on?: unknown } | null)?.on === true

/** The lights that can be switched off now; not a lamp on a plug said to stay on. */
export const litOf = (devices: DeviceView[]) =>
  devices.filter((d) => isLight(d) && isOn(d))
export const offable = (devices: DeviceView[]) =>
  litOf(devices).filter((d) => d.can_control && !d.keep_on)

/** On or off from its line, without opening it. */
export function DeviceSwitch({ d }: { d: DeviceView }) {
  const plug = useSwitchOne(d)
  const lights = useLights()
  const light = hasTrait(d, "light")
  if (!d.can_control || (!light && !hasTrait(d, "switch.relay"))) return null
  return (
    <>
      <Switch
        checked={isOn(d)}
        disabled={!d.available || plug.pending || lights.isPending}
        onCheckedChange={(on) =>
          light ? lights.mutate({ lights: [d], on }) : plug.set(on)
        }
        aria-label={d.name}
      />
      {plug.dialog}
    </>
  )
}

/** The commands of a device, as on its own page. */
export function DevicePanel({ d }: { d: DeviceView }) {
  const { devices, rooms, installation } = useOverview()
  const ref = zoneOf(d)
  const zone =
    ref &&
    installation?.zones.find(
      (z) =>
        z.installation_id === ref.installation_id &&
        z.system_id === ref.system_id &&
        z.zone_id === ref.zone_id
    )
  if (zone) return <ZoneCard zone={zone} readOnly={!d.can_control} />
  if (hasTrait(d, "light"))
    return <LightPanel lights={[d]} title={d.name} compact />
  if (isCover(d))
    return (
      <ShutterCard
        device={d}
        selected={false}
        onSelect={() => {}}
        canDrive={d.can_control}
      />
    )
  if (isHeater(d))
    return <HeaterRoomCard room={heaterAlone(d, rooms)} devices={devices} />
  if (isModuleClimate(d))
    return (
      <ClimateDeviceCard
        device={d}
        sensors={devices.filter(
          (x) => x.source_id === d.source_id && x.kind === "generic.sensor"
        )}
      />
    )
  return (
    <div className="flex items-center gap-3">
      <div className="min-w-0 flex-1">
        <DeviceLine d={d} />
      </div>
      <DeviceSwitch d={d} />
    </div>
  )
}
