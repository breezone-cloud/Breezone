import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2 } from "lucide-react"
import { toast } from "sonner"
import type { AutomationInput, AutomationTrigger } from "@/lib/api"
import { api } from "@/lib/api"
import { COMFORT_WORD, ECO_WORD, profileLike } from "@/lib/comfort"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import type { Home, Option } from "./fields"
import { Pick } from "./fields"

const WEEK = [1, 2, 3, 4, 5]
const WEEKEND = [6, 7]

/** What the recipe asks: the two profiles, and the hours of the first one. */
export type ComfortWeek = {
  comfort: number
  eco: number
  /** The first profile from … to …, twice a day in the week, once at the weekend. */
  morning: [string, string]
  evening: [string, string]
  weekend: [string, string]
  /** Only while someone is home. */
  presence: boolean
}

/** The two rules of the recipe: when the first profile starts, and when the other takes over. */
export function comfortWeekRules(s: ComfortWeek): AutomationInput[] {
  const at = (time: string, days: number[]): AutomationTrigger => ({
    kind: "time",
    time,
    days,
  })
  const rule = (
    name: string,
    profile_id: number,
    i: 0 | 1
  ): AutomationInput => ({
    name,
    enabled: true,
    triggers: [
      at(s.morning[i], WEEK),
      at(s.evening[i], WEEK),
      at(s.weekend[i], WEEKEND),
    ],
    match: "all",
    conditions: s.presence ? [{ kind: "presence", home: true }] : [],
    actions: [{ kind: "comfort", profile_id, room_id: null }],
    else: [],
    mode: "single",
    over: [],
  })
  return [
    rule(t("Confort matin et soir"), s.comfort, 0),
    rule(t("Éco nuit et journée"), s.eco, 1),
  ]
}

function Hours({
  label,
  value,
  onChange,
}: {
  label: string
  value: [string, string]
  onChange: (v: [string, string]) => void
}) {
  return (
    <div className="grid gap-1.5">
      <Label>{label}</Label>
      <div className="flex items-center gap-2">
        <Input
          type="time"
          className="w-32"
          aria-label={t("{label} : début", { label })}
          value={value[0]}
          onChange={(e) =>
            e.target.value && onChange([e.target.value, value[1]])
          }
        />
        <span className="text-sm text-muted-foreground">→</span>
        <Input
          type="time"
          className="w-32"
          aria-label={t("{label} : fin", { label })}
          value={value[1]}
          onChange={(e) =>
            e.target.value && onChange([value[0], e.target.value])
          }
        />
      </div>
    </div>
  )
}

/** The form of the recipe, then its two rules made at once. */
export function ComfortWeekSetup({
  home,
  onDone,
  onBack,
}: {
  home: Home
  onDone: () => void
  onBack: () => void
}) {
  const qc = useQueryClient()
  const profiles = home.comfortProfiles ?? []
  // Nobody told where they are: such a condition would never hold.
  const told =
    useQuery({ queryKey: ["presence"], queryFn: api.presence }).data
      ?.someone_home != null
  const [presence, setPresence] = useState<boolean | null>(null)
  const [draft, setDraft] = useState<Omit<ComfortWeek, "presence">>({
    comfort: profileLike(profiles, COMFORT_WORD, 0)?.id ?? 0,
    eco: profileLike(profiles, ECO_WORD, 1)?.id ?? 0,
    morning: ["06:30", "08:30"],
    evening: ["17:30", "22:30"],
    weekend: ["08:00", "23:00"],
  })
  const s: ComfortWeek = { ...draft, presence: presence ?? told }
  const set = (patch: Partial<typeof draft>) => setDraft({ ...draft, ...patch })
  const create = useMutation({
    mutationFn: async () => {
      for (const r of comfortWeekRules(s)) await api.createAutomation(r)
    },
    onSuccess: () => {
      toast.success(t("{n} automatismes créés", { n: 2 }))
      onDone()
    },
    onError: (e) => toast.error(errorText(e)),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: ["automations"] })
      qc.invalidateQueries({ queryKey: ["comfort-plan"] })
      qc.invalidateQueries({ queryKey: ["comfort-profiles"] })
      qc.invalidateQueries({ queryKey: ["device-comfort"] })
    },
  })
  const options = profiles.map((p): Option => [String(p.id), p.name])
  return (
    <div className="grid gap-5">
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="grid gap-1.5">
          <Label>{t("Pendant ces heures")}</Label>
          <Pick
            value={String(s.comfort)}
            onChange={(v) => set({ comfort: Number(v) })}
            options={options}
          />
        </div>
        <div className="grid gap-1.5">
          <Label>{t("Le reste du temps")}</Label>
          <Pick
            value={String(s.eco)}
            onChange={(v) => set({ eco: Number(v) })}
            options={options}
          />
        </div>
        <Hours
          label={t("Matin, en semaine")}
          value={s.morning}
          onChange={(morning) => set({ morning })}
        />
        <Hours
          label={t("Soir, en semaine")}
          value={s.evening}
          onChange={(evening) => set({ evening })}
        />
        <Hours
          label={t("Samedi et dimanche")}
          value={s.weekend}
          onChange={(weekend) => set({ weekend })}
        />
      </div>
      <label className="flex items-start gap-2 text-sm">
        <Checkbox
          checked={s.presence}
          onCheckedChange={(v) => setPresence(v === true)}
        />
        <span>
          {t("Seulement si quelqu'un est à la maison")}
          {!told && (
            <span className="block text-xs text-muted-foreground">
              {t(
                "Personne n'a encore dit s'il est à la maison : avec cette condition, rien ne se déclencherait."
              )}
            </span>
          )}
        </span>
      </label>
      <p className="text-xs text-muted-foreground">
        {t(
          "Crée deux automatismes ordinaires, que vous pourrez modifier ensuite."
        )}
      </p>
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onBack}>
          {t("Retour")}
        </Button>
        <Button
          onClick={() => create.mutate()}
          disabled={create.isPending || profiles.length === 0}
        >
          {create.isPending && <Loader2 className="animate-spin" />}
          {t("Créer les automatismes")}
        </Button>
      </div>
    </div>
  )
}
