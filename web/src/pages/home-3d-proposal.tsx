import { useMemo, useRef, useState } from "react"
import { Navigate, useNavigate } from "react-router"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  ArrowLeft,
  Building2,
  Layers,
  Loader2,
  MessageCircleQuestion,
  Plus,
  SquareDashed,
} from "lucide-react"
import { toast } from "sonner"
import { api, type Room } from "@/lib/api"
import { deviceType, DeviceTypeIcon } from "@/lib/device-icons"
import { dateTime, errorText, number } from "@/lib/format"
import {
  area,
  levelOf,
  tidy,
  type HomePlanView,
  type HomeProposal,
  type PlanNote,
} from "@/lib/home-plan"
import { t, tn } from "@/lib/i18n"
import { dropDraft, openProposal, useDraft } from "@/lib/plan-draft"
import { linkRooms, linkSameNames, unknownRooms } from "@/lib/plan-proposal"
import { useOwnRooms } from "@/lib/selected-installation"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { Confirm, ConfirmDialog } from "@/components/confirm"
import { HomeView, Tag, TAG } from "@/components/home3d/home-view"
import {
  ChoiceRow,
  Choices,
  Panel,
  PanelTitle,
} from "@/components/home3d/parts"
import type { HomeScene } from "@/components/home3d/scene"
import { storedStyle, styleOf } from "@/components/home3d/styles"
import {
  floorsOf,
  PLAN_KEY,
  placeOf,
  useHomePlan,
  useOwnDevices,
  useRoomName,
} from "@/components/home3d/use-home"
import { PROPOSAL_KEY, useProposal } from "@/components/home3d/use-proposal"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { BrandLoader } from "@/components/brand"
import { Switch } from "@/components/ui/switch"
import { WORK } from "./home-3d"

/** The plan an assistant sent, to accept, correct or refuse. */
export function Home3dProposalPage() {
  const view = useHomePlan().data
  const proposal = useProposal()
  const rooms = useOwnRooms()
  if (view && (!view.can_edit || view.unreadable))
    return <Navigate to="/maison-3d" replace />
  if (proposal.data === null) return <Navigate to="/maison-3d" replace />
  if (!view || !proposal.data || !rooms)
    return (
      <>
        <PageHeader title={t("Proposition de plan")} />
        {proposal.error ? (
          <p className="text-sm text-muted-foreground">
            {errorText(proposal.error)}
          </p>
        ) : (
          <BrandLoader label={t("Chargement")} className="h-[60dvh]" />
        )}
      </>
    )
  return (
    <Check
      // Another one came: nothing confirmed yet.
      key={proposal.data.id}
      view={view}
      proposal={proposal.data}
      rooms={rooms}
    />
  )
}

type Chosen = { room: string } | { device: number } | null

function Check({
  view: current,
  proposal,
  rooms,
}: {
  view: HomePlanView
  proposal: HomeProposal
  rooms: Room[]
}) {
  const navigate = useNavigate()
  const qc = useQueryClient()
  const { list: devices } = useOwnDevices()
  const roomName = useRoomName()
  const editing = useDraft()
  const plan = useMemo(
    () => linkSameNames(proposal.plan, rooms),
    [proposal.plan, rooms]
  )
  const missing = unknownRooms(plan)
  const [left, setLeft] = useState<ReadonlySet<string>>(new Set())
  /** Created by a first try that failed after. */
  const made = useRef(new Map<string, Room>())
  const [confirmed, setConfirmed] = useState<ReadonlySet<number>>(new Set())
  const [chosen, setChosen] = useState<Chosen>(null)
  const [openings, setOpenings] = useState(true)
  const [roofs, setRoofs] = useState(true)
  const [asking, setAsking] = useState<"accept" | "correct" | null>(null)
  const first = plan.buildings[0]
  const [wanted, setView] = useState(first.levels[first.ground].id)
  const building =
    plan.buildings.find((b) => b.id === wanted) ??
    levelOf(plan, wanted)?.building
  const floors = building ? floorsOf(plan, building.id) : []
  // The pictures that take a while to get finer are for the home once it is there.
  const kept = storedStyle()
  const style = styleOf(kept).still ? "real" : kept

  const done = () => qc.setQueryData(PROPOSAL_KEY, null)
  const accept = useMutation({
    mutationFn: async () => {
      for (const [i, r] of missing.entries())
        if (!left.has(r.id) && !made.current.has(r.id))
          made.current.set(
            r.id,
            await api.createRoom({ name: r.name, position: rooms.length + i })
          )
      return api.saveHomePlan(
        tidy(linkRooms(plan, made.current)),
        current.revision,
        proposal.id
      )
    },
    onSuccess: (view) => {
      dropDraft()
      qc.setQueryData(PLAN_KEY, view)
      done()
      navigate("/maison-3d")
      toast.success(t("Maison enregistrée"))
    },
    onError: (e) => {
      toast.error(errorText(e))
      void qc.invalidateQueries({ queryKey: PLAN_KEY })
    },
    onSettled: () => qc.invalidateQueries({ queryKey: ["rooms"] }),
  })
  const refuse = useMutation({
    mutationFn: () => api.refuseHomeProposal(proposal.id),
    onSuccess: () => {
      done()
      navigate("/maison-3d")
    },
    onError: (e) => {
      toast.error(errorText(e))
      void qc.invalidateQueries({ queryKey: PROPOSAL_KEY })
    },
  })
  const correct = () => {
    openProposal(current, plan, proposal.id)
    navigate("/maison-3d/modifier/pieces")
  }
  const unsaved = !!editing && editing.plan !== editing.start

  const deviceOf = (id: number) => devices.find((d) => d.id === id)
  const aboutOf = (n: PlanNote) => {
    const d = n.device_id === undefined ? null : deviceOf(n.device_id)
    const p = plan.devices.find((x) => x.device_id === n.device_id)
    const at = p && placeOf(plan, p.level, [p.x, p.y])
    const level = plan.buildings
      .flatMap((b) => b.levels)
      .find((l) => l.rooms.some((r) => r.id === n.room))
    const room = at?.room ?? level?.rooms.find((r) => r.id === n.room)
    return {
      d,
      name: [d?.name, room && roomName(room)].filter(Boolean).join(", "),
      show: p
        ? () => {
            setView(p.level ?? "site")
            setChosen({ device: p.device_id })
          }
        : level
          ? () => {
              setView(level.id)
              setChosen({ room: n.room! })
            }
          : undefined,
    }
  }

  const labels = (scene: HomeScene) => {
    const level = levelOf(plan, wanted)?.level
    return (
      <>
        {wanted === "site" &&
          plan.buildings.map((b) => (
            <Tag
              key={b.id}
              scene={scene}
              name={`building:${b.id}`}
              onClick={() => setView(b.levels[b.ground].id)}
              className={TAG}
            >
              {b.name}
            </Tag>
          ))}
        {level?.rooms.map((r) => (
          <Tag
            key={r.id}
            scene={scene}
            name={`room:${r.id}`}
            className={cn(
              TAG,
              chosen && "room" in chosen && chosen.room === r.id
                ? "bg-primary text-primary-foreground"
                : undefined
            )}
          >
            {roomName(r)}
            <small className="block font-medium opacity-75">
              {t("{n} m²", { n: number(area(r.poly), 1) })}
            </small>
          </Tag>
        ))}
        {plan.devices.map((p) => {
          const d = deviceOf(p.device_id)
          const here = p.level
            ? p.level === wanted ||
              levelOf(plan, p.level)?.building.id === wanted
            : wanted === "site"
          if (!d || !here) return null
          const on =
            chosen && "device" in chosen && chosen.device === p.device_id
          return (
            <Tag
              key={d.id}
              scene={scene}
              name={`device:${d.id}`}
              title={d.name}
              onClick={() => setChosen({ device: d.id })}
              className={cn(
                TAG,
                "grid size-6 place-items-center rounded-full p-0 text-white/75 sm:size-8",
                on && "bg-primary text-primary-foreground"
              )}
            >
              <DeviceTypeIcon
                of={deviceType(d)}
                className="size-3.5 sm:size-4"
                aria-hidden
              />
            </Tag>
          )
        })}
      </>
    )
  }

  const pending = accept.isPending || refuse.isPending
  return (
    <>
      <PageHeader
        title={
          <span className="inline-flex items-center gap-2">
            <Button
              variant="ghost"
              size="icon"
              aria-label={t("Retour")}
              onClick={() => navigate("/maison-3d")}
            >
              <ArrowLeft />
            </Button>
            {t("Proposition de plan")}
          </span>
        }
        description={[proposal.from, dateTime(proposal.sent_at)]
          .filter(Boolean)
          .join(", ")}
        actions={
          <>
            <Confirm
              title={t("Refuser la proposition ?")}
              description={t("Elle est effacée. Votre plan ne change pas.")}
              onConfirm={() => refuse.mutate()}
            >
              <Button variant="outline" disabled={pending}>
                {t("Refuser")}
              </Button>
            </Confirm>
            <Button
              variant="outline"
              disabled={pending}
              onClick={() => (unsaved ? setAsking("correct") : correct())}
            >
              {t("Corriger")}
            </Button>
            <Button
              disabled={pending}
              onClick={() =>
                current.plan || unsaved ? setAsking("accept") : accept.mutate()
              }
            >
              {accept.isPending && <Loader2 className="animate-spin" />}
              {t("Accepter")}
            </Button>
          </>
        }
      />
      <div
        className={cn(
          WORK,
          // Less the line under the title.
          "lg:h-[calc(100dvh-13.875rem)] lg:grid-cols-[minmax(0,1fr)_22rem]"
        )}
      >
        <HomeView
          plan={plan}
          devices={devices}
          style={style}
          view={wanted}
          night={false}
          openings={openings}
          onOpenings={setOpenings}
          roofs={roofs}
          onRoofs={setRoofs}
          events={{
            onRoom: (id) => setChosen({ room: id }),
            onDevice: (id) => setChosen({ device: id }),
          }}
          labels={labels}
          className="h-[70dvh] lg:h-auto"
        >
          <Choices
            floating
            label={t("Bâtiment")}
            value={building?.id ?? "site"}
            choices={[
              { id: "site", label: t("Terrain") },
              ...plan.buildings.map((b) => ({ id: b.id, label: b.name })),
            ]}
            onChange={(id) => {
              const b = plan.buildings.find((x) => x.id === id)
              setView(b ? b.levels[b.ground].id : "site")
            }}
            className="absolute top-3 left-3 max-w-[calc(100%-1.5rem)]"
          />
          {floors.length > 0 && (
            <Choices
              floating
              vertical
              label={t("Étage")}
              value={wanted}
              choices={floors}
              onChange={setView}
              className="absolute bottom-3 left-3 max-h-[60%]"
            />
          )}
        </HomeView>
        <Panel>
          {proposal.notes.length > 0 && (
            <PanelTitle>{t("À vérifier")}</PanelTitle>
          )}
          {proposal.notes.map((n, i) => {
            const { d, name, show } = aboutOf(n)
            return (
              <div
                key={i}
                className="flex shrink-0 items-start gap-3 rounded-2xl border px-3 py-2.5"
              >
                <span className="grid size-8 shrink-0 place-items-center rounded-xl bg-muted text-muted-foreground [&_svg]:size-4">
                  {d ? (
                    <DeviceTypeIcon of={deviceType(d)} aria-hidden />
                  ) : n.room ? (
                    <SquareDashed />
                  ) : (
                    <MessageCircleQuestion />
                  )}
                </span>
                <div className="grid min-w-0 flex-1 gap-1 text-sm">
                  {name && <b className="truncate font-medium">{name}</b>}
                  <p className="text-xs break-words text-muted-foreground">
                    {n.text}
                  </p>
                  <span className="mt-1 flex items-center gap-2">
                    {confirmed.has(i) ? (
                      <Badge variant="secondary">{t("Confirmé")}</Badge>
                    ) : (
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => setConfirmed(new Set(confirmed).add(i))}
                      >
                        {t("Confirmer")}
                      </Button>
                    )}
                    {show && (
                      <Button size="sm" variant="ghost" onClick={show}>
                        {t("Voir")}
                      </Button>
                    )}
                  </span>
                </div>
              </div>
            )
          })}
          <PanelTitle>{t("Contenu")}</PanelTitle>
          {plan.buildings.map((b) => (
            <div key={b.id} className="grid shrink-0 gap-3">
              {plan.buildings.length > 1 && (
                <h3 className="flex items-center gap-2 text-sm font-medium text-muted-foreground">
                  <Building2 className="size-4" aria-hidden /> {b.name}
                </h3>
              )}
              {[...b.levels].reverse().map((l) => (
                <ChoiceRow
                  key={l.id}
                  icon={<Layers />}
                  title={l.name}
                  detail={`${tn(l.rooms.length, "{n} pièce", "{n} pièces")} · ${tn(
                    plan.devices.filter((p) => p.level === l.id).length,
                    "{n} module",
                    "{n} modules"
                  )}`}
                  on={l.id === wanted}
                  onClick={() => setView(l.id)}
                />
              ))}
            </div>
          ))}
          {missing.map((r) => (
            <ChoiceRow
              key={r.id}
              icon={<Plus />}
              title={r.name}
              detail={t("Pièce à créer dans Breezone")}
              end={
                <Switch
                  aria-label={t("Créer « {name} »", { name: r.name })}
                  checked={!left.has(r.id)}
                  onCheckedChange={(on) => {
                    const next = new Set(left)
                    if (on) next.delete(r.id)
                    else next.add(r.id)
                    setLeft(next)
                  }}
                />
              }
            />
          ))}
        </Panel>
      </div>
      <ConfirmDialog
        open={asking !== null}
        title={
          asking === "correct"
            ? t("Abandonner les modifications ?")
            : t("Remplacer le plan actuel ?")
        }
        description={
          unsaved
            ? t("Vos modifications non enregistrées seront perdues.")
            : proposal.outdated
              ? t(
                  "Il a été modifié depuis l’envoi de la proposition : ces changements seront perdus."
                )
              : t("La proposition prend sa place.")
        }
        onCancel={() => setAsking(null)}
        onConfirm={() => {
          setAsking(null)
          if (asking === "correct") correct()
          else accept.mutate()
        }}
      />
    </>
  )
}
