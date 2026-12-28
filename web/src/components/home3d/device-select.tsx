import type { DeviceView } from "@/lib/api"
import { hasTrait } from "@/lib/device-icons"
import { t } from "@/lib/i18n"
import { useAllRooms } from "@/lib/selected-installation"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Field } from "./parts"

const NONE = "none"

/** The device whose state a piece of furniture shows. */
export function DeviceSelect({
  devices,
  car,
  value,
  onChange,
}: {
  devices: DeviceView[]
  /** The chargers come first. */
  car: boolean
  value: number | undefined
  onChange: (id: number | undefined) => void
}) {
  const rooms = useAllRooms().data
  const chargers = car ? devices.filter((d) => hasTrait(d, "ev.charger")) : []
  const others = devices
    .filter((d) => !chargers.includes(d))
    .sort((a, b) => a.name.localeCompare(b.name))
  const group = (label: string, list: DeviceView[]) =>
    list.length > 0 && (
      <SelectGroup>
        <SelectLabel>{label}</SelectLabel>
        {list.map((d) => {
          const room = rooms?.find((r) => r.id === d.room_id)?.name
          return (
            <SelectItem key={d.id} value={String(d.id)}>
              {room ? `${d.name} · ${room}` : d.name}
            </SelectItem>
          )
        })}
      </SelectGroup>
    )
  const known = devices.some((d) => d.id === value)
  return (
    <Field label={car ? t("Borne de recharge") : t("Module associé")}>
      <Select
        value={known ? String(value) : NONE}
        onValueChange={(v) => onChange(v === NONE ? undefined : Number(v))}
      >
        <SelectTrigger className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={NONE}>{t("Aucun")}</SelectItem>
          {group(t("Bornes de recharge"), chargers)}
          {group(chargers.length ? t("Autres modules") : t("Modules"), others)}
        </SelectContent>
      </Select>
    </Field>
  )
}
