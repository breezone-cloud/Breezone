import { type ReactNode, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronDown,
  House,
  Loader2,
  Pencil,
  Plus,
  Shapes,
  Trash2,
} from "lucide-react"
import { toast } from "sonner"
import type { DeviceView, Room } from "@/lib/api"
import { api } from "@/lib/api"
import {
  roomsOf,
  useAllRooms,
  useSelectedInstallationId,
} from "@/lib/selected-installation"
import { deviceType, typeOrder } from "@/lib/device-icons"
import { errorText } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { ROOM_ICONS, roomIconName } from "@/lib/room-icons"
import { guessRoom, sortByRoom } from "@/lib/room-sorting"
import { cn } from "@/lib/utils"
import { ConfirmDialog } from "@/components/confirm"
import { RoomSelect } from "@/components/room-select"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"

function useRefresh() {
  const qc = useQueryClient()
  return () =>
    Promise.all([
      qc.invalidateQueries({ queryKey: ["rooms"] }),
      qc.invalidateQueries({ queryKey: ["devices"] }),
    ])
}

/** Asks for the name of a room, to make it or to change it. */
function NameDialog({
  title,
  action,
  initial = "",
  onSave,
  onClose,
}: {
  title: string
  action: string
  initial?: string
  onSave: (name: string) => Promise<unknown>
  onClose: () => void
}) {
  const [name, setName] = useState(initial)
  const save = useMutation({
    mutationFn: () => onSave(name.trim()),
    onSuccess: onClose,
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent aria-describedby={undefined}>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault()
            if (name.trim() && !save.isPending) save.mutate()
          }}
        >
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
          </DialogHeader>
          <Input
            autoFocus
            value={name}
            maxLength={60}
            placeholder={t("Salon, Chambre parents…")}
            aria-label={t("Nom de la pièce")}
            onChange={(e) => setName(e.target.value)}
          />
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={onClose}>
              {t("Annuler")}
            </Button>
            <Button type="submit" disabled={!name.trim() || save.isPending}>
              {save.isPending && <Loader2 className="animate-spin" />}
              {action}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** A room of the house; its menu renames it, moves it, changes its icon or deletes it. */
function RoomChip({
  room,
  index,
  rooms,
  count,
}: {
  room: Room
  index: number
  rooms: Room[]
  count: number
}) {
  const refresh = useRefresh()
  const [asking, setAsking] = useState<"name" | "delete" | null>(null)
  const act = useMutation({
    mutationFn: (run: () => Promise<unknown>) => run(),
    onSuccess: refresh,
    onError: (e) => toast.error(errorText(e)),
  })
  // Positions follow the order shown, both rooms swapped.
  const move = (to: number) =>
    act.mutate(() => {
      const order = [...rooms]
      ;[order[index], order[to]] = [order[to], order[index]]
      return Promise.all(
        order.map((r, i) => api.updateRoom(r.id, { name: r.name, position: i }))
      )
    })
  const setIcon = (icon: string) =>
    act.mutate(() =>
      api.updateRoom(room.id, { name: room.name, position: index, icon })
    )
  const shownIcon = roomIconName(room) || "house"
  const Icon = ROOM_ICONS[shownIcon] ?? ROOM_ICONS.house
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="outline" disabled={act.isPending}>
            {act.isPending ? (
              <Loader2 className="animate-spin" />
            ) : (
              <Icon className="text-muted-foreground" />
            )}
            {room.name}
            <span
              className="font-normal text-muted-foreground"
              aria-label={tn(count, "{n} appareil", "{n} appareils")}
            >
              {count}
            </span>
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-52">
          <DropdownMenuItem onSelect={() => setAsking("name")}>
            <Pencil /> {t("Renommer")}
          </DropdownMenuItem>
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <Shapes /> {t("Changer l'icône")}
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent className="grid w-64 grid-cols-6 gap-1 p-2">
              {Object.entries(ROOM_ICONS).map(([name, I]) => (
                <DropdownMenuItem
                  key={name}
                  className={cn(
                    "justify-center p-2",
                    name === shownIcon && "bg-primary/15 text-primary"
                  )}
                  aria-label={name}
                  onSelect={() => setIcon(name)}
                >
                  <I className="size-5" />
                </DropdownMenuItem>
              ))}
              {room.icon && (
                <DropdownMenuItem
                  className="col-span-6 justify-center text-xs text-muted-foreground"
                  onSelect={() => setIcon("")}
                >
                  {t("Deviner d'après le nom")}
                </DropdownMenuItem>
              )}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuItem
            disabled={index === 0}
            onSelect={() => move(index - 1)}
          >
            <ArrowUp /> {t("Monter dans la liste")}
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={index === rooms.length - 1}
            onSelect={() => move(index + 1)}
          >
            <ArrowDown /> {t("Descendre dans la liste")}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem
            variant="destructive"
            onSelect={() => setAsking("delete")}
          >
            <Trash2 /> {t("Supprimer")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {asking === "name" && (
        <NameDialog
          title={t("Renommer « {name} »", { name: room.name })}
          action={t("Enregistrer")}
          initial={room.name}
          onSave={async (name) => {
            await api.updateRoom(room.id, { name, position: index })
            await refresh()
          }}
          onClose={() => setAsking(null)}
        />
      )}
      <ConfirmDialog
        open={asking === "delete"}
        title={t("Supprimer « {name} » ?", { name: room.name })}
        description={t("Ses appareils sont gardés, sans pièce.")}
        onConfirm={() => {
          setAsking(null)
          act.mutate(() => api.deleteRoom(room.id))
        }}
        onCancel={() => setAsking(null)}
      />
    </>
  )
}

function Group({
  title,
  count,
  lead,
  children,
}: {
  title: string
  count: number
  lead?: ReactNode
  children: ReactNode
}) {
  return (
    <section className="overflow-hidden rounded-2xl border">
      <h3 className="flex items-center gap-3 bg-muted/45 px-3.5 py-2.5 text-sm font-medium">
        {lead}
        {title}
        <span className="font-normal text-muted-foreground">{count}</span>
      </h3>
      {children}
    </section>
  )
}

function Row({
  device,
  detail,
  lead,
  selected,
  children,
}: {
  device: DeviceView
  detail?: string
  lead?: ReactNode
  selected?: boolean
  children: ReactNode
}) {
  return (
    <div
      className={cn(
        "flex items-center gap-3 border-t px-3.5 py-2",
        selected && "bg-primary/10"
      )}
    >
      {lead}
      <div className="min-w-0 flex-1 truncate text-sm">
        {device.name}
        {detail && (
          <span className="ml-2 text-xs text-muted-foreground">{detail}</span>
        )}
      </div>
      {children}
    </div>
  )
}

const SELECT = "w-32 shrink-0 sm:w-40"

const byType = (devices: DeviceView[]) => {
  const groups = new Map<string, DeviceView[]>()
  for (const d of devices) {
    const { id } = deviceType(d)
    groups.set(id, [...(groups.get(id) ?? []), d])
  }
  return [...groups.values()]
    .map((list) => ({ type: deviceType(list[0]), list }))
    .sort((a, b) => typeOrder(a.type) - typeOrder(b.type))
}

/** The devices without a room, by type: placed one by one, several at once, or as their names tell. */
function ToPlace({
  tabs,
  devices,
  others,
  rooms,
  position,
}: {
  /** Shown on the line of what applies to all. */
  tabs: ReactNode
  devices: DeviceView[]
  others: DeviceView[]
  rooms: Room[]
  /** Where a new room goes. */
  position: number
}) {
  const refresh = useRefresh()
  const [picked, setPicked] = useState<ReadonlySet<number>>(new Set())
  const [naming, setNaming] = useState(false)
  // One placed meanwhile is no longer listed, thus no longer selected.
  const selected = devices.filter((d) => picked.has(d.id))
  const guesses = new Map(
    devices.flatMap((d) => {
      const room = guessRoom(d.name, rooms)
      return room ? [[d.id, room] as const] : []
    })
  )
  const place = useMutation({
    mutationFn: async (list: { id: number; room: number }[]) => {
      const done = await Promise.allSettled(
        list.map((x) => api.updateDevice(x.id, { room_id: x.room }))
      )
      await refresh()
      const failed = done.find((r) => r.status === "rejected")
      if (failed) throw failed.reason
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const pending = new Set(
    place.isPending ? place.variables.map((x) => x.id) : []
  )
  const placeSelected = (room: number) =>
    place.mutateAsync(selected.map((d) => ({ id: d.id, room })))
  const toggle = (list: DeviceView[], on: boolean) =>
    setPicked((before) => {
      const next = new Set(before)
      for (const d of list) {
        if (on) next.add(d.id)
        else next.delete(d.id)
      }
      return next
    })
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        {tabs}
        {guesses.size > 0 && (
          <Button
            variant="outline"
            disabled={place.isPending}
            onClick={() =>
              place.mutate([...guesses].map(([id, r]) => ({ id, room: r.id })))
            }
          >
            {place.isPending ? <Loader2 className="animate-spin" /> : <Check />}
            {tn(
              guesses.size,
              "Accepter la pièce proposée",
              "Accepter les {n} pièces proposées"
            )}
          </Button>
        )}
      </div>
      {devices.length === 0 && (
        <p className="text-sm text-muted-foreground">
          {t("Tous les appareils ont une pièce.")}
        </p>
      )}
      {byType(devices).map(({ type, list }) => {
        const on = list.filter((d) => picked.has(d.id)).length
        return (
          <Group
            key={type.id}
            title={type.label}
            count={list.length}
            lead={
              <Checkbox
                aria-label={t("Tout sélectionner : {name}", {
                  name: type.label,
                })}
                checked={on === list.length ? true : on > 0 && "indeterminate"}
                onCheckedChange={(v) => toggle(list, v === true)}
              />
            }
          >
            {list.map((d) => {
              const guess = guesses.get(d.id)
              return (
                <Row
                  key={d.id}
                  device={d}
                  selected={picked.has(d.id)}
                  lead={
                    <Checkbox
                      aria-label={d.name}
                      checked={picked.has(d.id)}
                      onCheckedChange={(v) => toggle([d], v === true)}
                    />
                  }
                >
                  <RoomSelect
                    deviceId={d.id}
                    roomId={d.room_id}
                    suggested={guess?.name}
                    emptyLabel={t("Choisir")}
                    className={SELECT}
                  />
                  {guess && (
                    <Button
                      size="icon"
                      className="size-8 shrink-0"
                      disabled={place.isPending}
                      aria-label={t("Mettre « {name} » dans « {room} »", {
                        name: d.name,
                        room: guess.name,
                      })}
                      onClick={() =>
                        place.mutate([{ id: d.id, room: guess.id }])
                      }
                    >
                      {pending.has(d.id) ? (
                        <Loader2 className="animate-spin" />
                      ) : (
                        <Check />
                      )}
                    </Button>
                  )}
                </Row>
              )
            })}
          </Group>
        )
      })}
      {others.length > 0 && (
        <details className="group overflow-hidden rounded-2xl border">
          <summary className="flex cursor-pointer list-none items-center gap-3 bg-muted/45 px-3.5 py-2.5 text-sm font-medium [&::-webkit-details-marker]:hidden">
            {t("Autres")}
            <span className="font-normal text-muted-foreground">
              {others.length}
            </span>
            <ChevronDown className="ml-auto size-4 text-muted-foreground transition-transform group-open:rotate-180" />
          </summary>
          {others.map((d) => (
            <Row key={d.id} device={d}>
              <RoomSelect
                deviceId={d.id}
                roomId={d.room_id}
                emptyLabel={t("Choisir")}
                className={SELECT}
              />
            </Row>
          ))}
        </details>
      )}
      {selected.length > 0 && (
        <div className="sticky bottom-24 z-10 flex flex-wrap items-center gap-2 rounded-2xl border border-primary bg-popover p-2 pl-4 shadow-xl md:bottom-4">
          <span className="mr-auto font-medium">
            {tn(selected.length, "{n} appareil", "{n} appareils")}
          </span>
          <Button variant="ghost" onClick={() => setPicked(new Set())}>
            {t("Annuler")}
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button disabled={place.isPending}>
                {place.isPending && <Loader2 className="animate-spin" />}
                {t("Mettre dans…")} <ChevronDown />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-52">
              {rooms.map((r) => (
                <DropdownMenuItem
                  key={r.id}
                  onSelect={() => void placeSelected(r.id).catch(() => {})}
                >
                  {r.name}
                </DropdownMenuItem>
              ))}
              {rooms.length > 0 && <DropdownMenuSeparator />}
              <DropdownMenuItem onSelect={() => setNaming(true)}>
                <Plus /> {t("Nouvelle pièce…")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      )}
      {naming && (
        <NameDialog
          title={t("Nouvelle pièce")}
          action={t("Créer")}
          onSave={async (name) => {
            const room = await api.createRoom({ name, position })
            // The room is made: what fails next says so itself.
            await placeSelected(room.id).catch(() => {})
          }}
          onClose={() => setNaming(false)}
        />
      )}
    </>
  )
}

function Placed({ devices, rooms }: { devices: DeviceView[]; rooms: Room[] }) {
  if (devices.length === 0)
    return (
      <p className="text-sm text-muted-foreground">{t("Aucun appareil.")}</p>
    )
  return rooms.map((r) => {
    const list = devices.filter((d) => d.room_id === r.id)
    return (
      list.length > 0 && (
        <Group key={r.id} title={r.name} count={list.length}>
          {list.map((d) => (
            <Row key={d.id} device={d} detail={deviceType(d).label}>
              <RoomSelect
                deviceId={d.id}
                roomId={d.room_id}
                className={SELECT}
              />
            </Row>
          ))}
        </Group>
      )
    )
  })
}

/** Takes the rooms of a Hue bridge for its lights that have none here. */
function TakeHueRooms({ source }: { source: number }) {
  const refresh = useRefresh()
  const take = useMutation({
    mutationFn: () => api.takeRooms(source),
    onSuccess: (r) => {
      void refresh()
      toast.success(
        r.placed === 0 && r.created.length === 0
          ? t("Toutes les lumières ont déjà une pièce")
          : t("{placed} lumière(s) rangée(s), {created} pièce(s) créée(s)", {
              placed: r.placed,
              created: r.created.length,
            })
      )
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Button
      variant="outline"
      disabled={take.isPending}
      onClick={() => take.mutate()}
    >
      {take.isPending ? <Loader2 className="animate-spin" /> : <House />}
      {t("Reprendre les pièces Hue")}
    </Button>
  )
}

/** Settings › Rooms and a step of the welcome: the rooms of the house, and the room of each device. */
export function RoomsTab() {
  const rooms = useAllRooms()
  const refresh = useRefresh()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  const chosenId = useSelectedInstallationId()
  const chosen =
    status.data?.find((x) => x.id === chosenId) ?? status.data?.[0] ?? null
  const [tab, setTab] = useState("todo")
  const [naming, setNaming] = useState(false)
  if (rooms.isLoading || devices.isLoading || status.isLoading)
    return <Skeleton className="h-72 w-full rounded-3xl" />

  if (chosen?.access === "node")
    return (
      <Card className="rounded-3xl">
        <CardHeader>
          <CardTitle>
            {t("Pièces de « {name} »", { name: chosen.name })}
          </CardTitle>
          <CardDescription>
            {t(
              "Cette installation est reliée par un autre serveur Breezone : ses pièces et leurs objets se règlent sur ce serveur-là. Choisissez une installation de ce serveur dans « Mes installations » pour régler les siennes."
            )}
          </CardDescription>
        </CardHeader>
      </Card>
    )

  // The rooms of the installation chosen only: not those made for another server's devices.
  const list = roomsOf(
    rooms.data ?? [],
    devices.data ?? [],
    chosen,
    status.data ?? []
  )
  const { placed, toPlace, others } = sortByRoom(
    devices.data ?? [],
    chosen,
    status.data ?? []
  )
  const hue = (sources.data ?? []).filter(
    (s) => s.driver === "hue" && toPlace.some((d) => d.source_id === s.id)
  )
  const position = rooms.data?.length ?? 0
  const tabs = (
    <Tabs value={tab} onValueChange={setTab}>
      <TabsList>
        <TabsTrigger value="todo">
          {t("À ranger · {n}", { n: toPlace.length })}
        </TabsTrigger>
        <TabsTrigger value="placed">
          {t("Rangés · {n}", { n: placed.length })}
        </TabsTrigger>
      </TabsList>
    </Tabs>
  )
  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap gap-2">
        {list.map((r, i) => (
          <RoomChip
            key={r.id}
            room={r}
            index={i}
            rooms={list}
            count={placed.filter((d) => d.room_id === r.id).length}
          />
        ))}
        <Button
          variant="outline"
          className="border-dashed text-primary"
          onClick={() => setNaming(true)}
        >
          <Plus /> {t("Pièce")}
        </Button>
        {hue.map((s) => (
          <TakeHueRooms key={s.id} source={s.id} />
        ))}
      </div>
      {tab === "todo" ? (
        <ToPlace
          tabs={tabs}
          devices={toPlace}
          others={others}
          rooms={list}
          position={position}
        />
      ) : (
        <>
          {tabs}
          <Placed devices={placed} rooms={list} />
        </>
      )}
      {naming && (
        <NameDialog
          title={t("Nouvelle pièce")}
          action={t("Créer")}
          onSave={async (name) => {
            await api.createRoom({ name, position })
            await refresh()
          }}
          onClose={() => setNaming(false)}
        />
      )}
    </div>
  )
}

/** Settings › Rooms. */
export function RoomsCard() {
  return (
    // Clipped, not hidden: the bar of the devices selected sticks to the window.
    <Card className="overflow-clip rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Pièces")}</CardTitle>
      </CardHeader>
      <CardContent>
        <RoomsTab />
      </CardContent>
    </Card>
  )
}
