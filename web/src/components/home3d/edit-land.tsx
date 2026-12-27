import { useState } from "react"
import {
  Building2,
  DoorOpen,
  Layers,
  Lightbulb,
  Plus,
  Trash2,
} from "lucide-react"
import { number } from "@/lib/format"
import {
  buildingBox,
  buildingCentre,
  facing,
  newBuilding,
  openingHolds,
  rectangle,
  round,
  spills,
  stand,
  tidy,
  withBuilding,
  type PlanBuilding,
} from "@/lib/home-plan"
import { t, tn } from "@/lib/i18n"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Confirm } from "@/components/confirm"
import { useEditing } from "./edit-context"
import { HomeView, Tag, TAG } from "./home-view"
import {
  ChoiceRow,
  Choices,
  Field,
  MetresInput,
  NameInput,
  Panel,
  PanelTitle,
  Turn,
} from "./parts"
import { ProposalRow } from "./proposal-row"

const FACADE = [
  t("Façade au nord"),
  t("Façade au nord-est"),
  t("Façade à l’est"),
  t("Façade au sud-est"),
  t("Façade au sud"),
  t("Façade au sud-ouest"),
  t("Façade à l’ouest"),
  t("Façade au nord-ouest"),
]

/** A building of one rectangular room: its size may be typed. */
function plainSize(b: PlanBuilding) {
  if (b.levels.length > 1 || b.levels[0].rooms.length !== 1) return null
  const { poly } = b.levels[0].rooms[0]
  const { x0, y0, x1, y1 } = buildingBox(b)
  return poly.length === 4 &&
    poly.every(([x, y]) => (x === x0 || x === x1) && (y === y0 || y === y1))
    ? { w: x1 - x0, d: y1 - y0 }
    : null
}

/** The building with its only room of this size: its doors follow the walls. */
function resized(b: PlanBuilding, w: number, d: number): PlanBuilding {
  const box = buildingBox(b)
  const [l] = b.levels
  const [x1, y1] = [round(box.x0 + w), round(box.y0 + d)]
  const rooms = [{ ...l.rooms[0], poly: rectangle(box.x0, box.y0, x1, y1) }]
  const openings = l.openings
    .map((o) =>
      o.axis === "x" && o.at === box.y1
        ? { ...o, at: y1 }
        : o.axis === "y" && o.at === box.x1
          ? { ...o, at: x1 }
          : o
    )
    .filter((o) => openingHolds(rooms, o))
  return stand({ ...b, levels: [{ ...l, rooms, openings }] }, buildingCentre(b))
}

export function EditLand() {
  const { plan, change, building, choose, go, devices, style } = useEditing()
  const [top, setTop] = useState(false)
  const [openings, setOpenings] = useState(true)
  const [roofs, setRoofs] = useState(true)
  const { site } = plan
  const setSite = (s: Partial<typeof site>, key?: string) =>
    change((p) => ({ ...p, site: { ...p.site, ...s } }), key)
  const set = (c: (b: PlanBuilding) => PlanBuilding, key?: string) =>
    building && change((p) => withBuilding(p, building.id, c), key)
  const sizeOf = (b: PlanBuilding) => {
    const { x0, y0, x1, y1 } = buildingBox(b)
    return t("{w} × {d} m", { w: number(x1 - x0, 1), d: number(y1 - y0, 1) })
  }
  const add = () => {
    const b = newBuilding(
      t("Nouveau bâtiment"),
      { level: t("Rez-de-chaussée"), room: t("Pièce") },
      [site.w / 2, Math.max(2, site.d - 4)]
    )
    change((p) => ({ ...p, buildings: [...p.buildings, b] }))
    choose(b.id)
  }
  const size = building && plainSize(building)
  const centre = building && buildingCentre(building)
  return (
    <>
      <HomeView
        plan={plan}
        devices={devices}
        style={style}
        view="site"
        night={false}
        top={top}
        edit="buildings"
        selected={building?.id ?? null}
        openings={openings}
        onOpenings={setOpenings}
        roofs={roofs}
        onRoofs={setRoofs}
        events={{
          onBuilding: (id) => id && choose(id),
          onBuildingMoved: (b) => change((p) => withBuilding(p, b.id, () => b)),
        }}
        labels={(scene) => (
          <>
            {plan.buildings.map((b) => (
              <Tag
                key={b.id}
                scene={scene}
                name={`building:${b.id}`}
                onClick={() => choose(b.id)}
                className={
                  b.id === building?.id
                    ? `${TAG} bg-primary text-primary-foreground`
                    : TAG
                }
              >
                {b.name}
              </Tag>
            ))}
            {(["w", "d"] as const).map((k) => (
              <Tag
                key={k}
                scene={scene}
                name={`site:${k}`}
                className="text-xs font-medium text-[#26335c]"
              >
                {t("{n} m", { n: number(site[k], 1) })}
              </Tag>
            ))}
          </>
        )}
        className="h-[70dvh] lg:h-auto"
      >
        <Choices
          floating
          label={t("Vue")}
          value={top ? "top" : "3d"}
          choices={[
            { id: "3d", label: t("3D") },
            { id: "top", label: t("Dessus") },
          ]}
          onChange={(v) => setTop(v === "top")}
          className="absolute top-3 right-3"
        />
      </HomeView>
      <Panel>
        <ProposalRow />
        <PanelTitle
          end={
            <span className="text-xs text-muted-foreground">
              {t("{n} m²", { n: number(site.w * site.d, 0) })}
            </span>
          }
        >
          {t("Terrain")}
        </PanelTitle>
        <div className="grid grid-cols-2 gap-2">
          <Field label={t("Largeur (m)")}>
            <MetresInput
              value={site.w}
              min={5}
              max={300}
              onChange={(w) => setSite({ w })}
            />
          </Field>
          <Field label={t("Profondeur (m)")}>
            <MetresInput
              value={site.d}
              min={5}
              max={300}
              onChange={(d) => setSite({ d })}
            />
          </Field>
        </div>
        <Turn
          label={t("Nord")}
          value={site.north}
          step={5}
          onChange={(north) => setSite({ north }, "north")}
        />
        <PanelTitle>{t("Bâtiments")}</PanelTitle>
        {plan.buildings.map((b) => (
          <ChoiceRow
            key={b.id}
            icon={<Building2 />}
            title={b.name}
            detail={`${sizeOf(b)} · ${tn(b.levels.length, "{n} niveau", "{n} niveaux")}`}
            on={b.id === building?.id}
            onClick={() => choose(b.id)}
            end={
              spills(b, site) && (
                <Badge variant="outline" className="text-warning">
                  {t("Hors du terrain")}
                </Badge>
              )
            }
          />
        ))}
        <Button variant="outline" className="border-dashed" onClick={add}>
          <Plus /> {t("Ajouter un bâtiment")}
        </Button>
        {building && centre && (
          <>
            <PanelTitle>{building.name}</PanelTitle>
            <Turn
              label={t("Orientation")}
              value={building.rot}
              step={5}
              onChange={(rot) =>
                set(
                  (b) => stand(b, buildingCentre(b), rot),
                  `turn:${building.id}`
                )
              }
            />
            <p className="text-xs text-muted-foreground">
              {FACADE[facing(building.rot, site.north)]}
            </p>
            <div className="grid grid-cols-2 gap-2">
              <Field label={t("Depuis la gauche (m)")}>
                <MetresInput
                  value={centre[0]}
                  min={0}
                  max={site.w}
                  onChange={(x) =>
                    set((b) => stand(b, [x, buildingCentre(b)[1]]))
                  }
                />
              </Field>
              <Field label={t("Depuis le fond (m)")}>
                <MetresInput
                  value={centre[1]}
                  min={0}
                  max={site.d}
                  onChange={(y) =>
                    set((b) => stand(b, [buildingCentre(b)[0], y]))
                  }
                />
              </Field>
              {size && (
                <>
                  <Field label={t("Largeur (m)")}>
                    <MetresInput
                      value={size.w}
                      min={1.5}
                      max={60}
                      onChange={(w) => set((b) => resized(b, w, size.d))}
                    />
                  </Field>
                  <Field label={t("Profondeur (m)")}>
                    <MetresInput
                      value={size.d}
                      min={1.5}
                      max={60}
                      onChange={(d) => set((b) => resized(b, size.w, d))}
                    />
                  </Field>
                </>
              )}
            </div>
            <Field label={t("Nom")}>
              <NameInput
                key={building.id}
                value={building.name}
                onChange={(name) => set((b) => ({ ...b, name }))}
              />
            </Field>
            {!building.levels.at(-1)!.model && (
              <div className="grid gap-1.5 text-sm font-medium">
                {t("Toit")}
                <Choices
                  label={t("Toit")}
                  value={building.roof}
                  choices={[
                    { id: "flat", label: t("Plat") },
                    { id: "gable", label: t("Deux pentes") },
                  ]}
                  onChange={(roof) => set((b) => ({ ...b, roof }))}
                />
              </div>
            )}
            <div className="grid grid-cols-3 gap-2">
              <Button variant="outline" onClick={() => go("floors")}>
                <Layers /> {t("Étages")}
              </Button>
              <Button variant="outline" onClick={() => go("rooms")}>
                <DoorOpen /> {t("Pièces")}
              </Button>
              <Button variant="outline" onClick={() => go("devices")}>
                <Lightbulb /> {t("Modules")}
              </Button>
            </div>
            <Confirm
              title={t("Supprimer « {name} » ?", { name: building.name })}
              description={t(
                "Ses pièces et ses meubles sont effacés du plan, et ses modules en sont retirés."
              )}
              onConfirm={() =>
                change((p) =>
                  tidy({
                    ...p,
                    buildings: p.buildings.filter((b) => b.id !== building.id),
                  })
                )
              }
            >
              <Button variant="outline">
                <Trash2 /> {t("Supprimer")}
              </Button>
            </Confirm>
          </>
        )}
      </Panel>
    </>
  )
}
