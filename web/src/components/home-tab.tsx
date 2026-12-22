import { lazy, type RefObject, Suspense, useEffect, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2, LocateFixed, Search } from "lucide-react"
import { toast } from "sonner"
import {
  api,
  type FoundPlace,
  type InstallationConfig,
  type Point,
  type PositionView,
} from "@/lib/api"
import { COUNTRIES, countryName } from "@/lib/countries"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { useChosenInstallation } from "@/lib/selected-installation"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"

const HomeMap = lazy(() => import("@/components/home-map"))

/** Saves what is being changed; does nothing when all is saved. */
export type SavePlace = () => Promise<void>

/**
 * Settings › Home › General: where the home is. Also a step of the welcome, which has its own
 * title and saves through [saveRef] when one goes on.
 */
export function HomeTab({
  saveRef,
}: {
  saveRef?: RefObject<SavePlace | null>
}) {
  const id = useChosenInstallation()?.id
  const installations = useQuery({
    queryKey: ["installations"],
    queryFn: api.installations,
  })
  const position = useQuery({
    queryKey: ["position", id],
    queryFn: () => api.position(id!),
    enabled: id !== undefined,
  })
  const home = installations.data?.find((i) => i.id === id)
  if (installations.isLoading || position.isLoading)
    return <Skeleton className="h-96 w-full rounded-3xl" />
  if (position.error)
    return (
      <p className="text-sm text-muted-foreground">
        {errorText(position.error)}
      </p>
    )
  if (!home || !position.data)
    return (
      <p className="text-sm text-muted-foreground">
        {t("Choisissez une installation : chacune a sa position.")}
      </p>
    )
  return (
    <PlaceCard
      key={home.id}
      home={home}
      position={position.data}
      saveRef={saveRef}
    />
  )
}

function PlaceCard({
  home,
  position,
  saveRef,
}: {
  home: InstallationConfig
  position: PositionView
  saveRef?: RefObject<SavePlace | null>
}) {
  const qc = useQueryClient()
  // What is being changed (undefined: as saved; a null pin: the centre of the city).
  const [text, setText] = useState<string>()
  const [found, setFound] = useState<FoundPlace[]>([])
  const [chosen, setChosen] = useState<FoundPlace>()
  const [look, setLook] = useState<{ at: Point; near: boolean }>()
  const [country, setCountry] = useState<string>()
  const [pin, setPin] = useState<Point | null>()
  const [locating, setLocating] = useState(false)
  const shownPin = pin === undefined ? position.pin : pin
  const moved = text !== undefined || country !== undefined
  const query = (text ?? home.location ?? "").trim()
  const lookUp = () =>
    api.searchPlace(home.id, query, country ?? home.country ?? "FR")
  const pinOf = ({ exact, latitude, longitude }: FoundPlace) =>
    exact ? { latitude, longitude } : null
  const choose = (f: FoundPlace) => {
    setText(f.label)
    setChosen(f)
    setPin(pinOf(f))
    setLook({ at: f, near: f.exact })
  }
  const search = useMutation({
    mutationFn: lookUp,
    onSuccess: (list) => {
      setFound(list)
      if (list.length) choose(list[0])
      else
        toast.error(t("Adresse introuvable : placez la maison sur la carte."))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const save = useMutation({
    mutationFn: async () => {
      let place = chosen
      let at = pin
      // Typed but not searched: it is now, else kept as the name of a city.
      if (text !== undefined && !place && query.length > 1) {
        place = (await lookUp().catch(() => []))[0]
        if (place && at === undefined) {
          at = pinOf(place)
          setLook({ at: place, near: place.exact })
        }
      }
      if (moved)
        await api.updateInstallation(home.id, {
          name: home.name,
          host: home.host,
          port: home.port,
          enabled: home.enabled,
          location: place?.city ?? query,
          country: country ?? home.country ?? "FR",
        })
      if (at !== undefined) await api.setPosition(home.id, at)
    },
    onSuccess: async () => {
      for (const key of ["status", "weather"])
        void qc.invalidateQueries({ queryKey: [key] })
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["installations"] }),
        qc.invalidateQueries({ queryKey: ["position", home.id] }),
      ])
      setText(undefined)
      setChosen(undefined)
      setFound([])
      setCountry(undefined)
      setPin(undefined)
      toast.success(t("Position de la maison enregistrée"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const changed = moved || pin !== undefined
  useEffect(() => {
    if (!saveRef) return
    saveRef.current = async () => {
      if (changed) await save.mutateAsync()
    }
    return () => {
      saveRef.current = null
    }
  })
  const locate = () => {
    setLocating(true)
    navigator.geolocation.getCurrentPosition(
      ({ coords }) => {
        setLocating(false)
        const at = { latitude: coords.latitude, longitude: coords.longitude }
        setPin(at)
        setLook({ at, near: true })
      },
      () => {
        setLocating(false)
        toast.error(t("Le navigateur n'a pas donné votre position."))
      },
      { enableHighAccuracy: true, timeout: 15_000 }
    )
  }
  return (
    <Card className="rounded-3xl">
      {!saveRef && (
        <CardHeader>
          <CardTitle>{t("Où est la maison")}</CardTitle>
          <CardDescription>
            {t(
              "Sert à la météo, au lever et au coucher du soleil, à la production solaire et à la présence des iPhone."
            )}
          </CardDescription>
        </CardHeader>
      )}
      <CardContent className="grid gap-4">
        <div className="grid gap-4 sm:grid-cols-[1fr_14rem]">
          <div className="grid gap-2">
            <Label htmlFor="home-city">{t("Adresse ou ville")}</Label>
            <form
              className="flex gap-2"
              onSubmit={(e) => {
                e.preventDefault()
                if (query.length > 1 && !search.isPending) search.mutate()
              }}
            >
              <Input
                id="home-city"
                value={text ?? home.location ?? ""}
                maxLength={200}
                placeholder={t("12 rue de la Gare, 74000 Annecy")}
                onChange={(e) => {
                  setText(e.target.value)
                  setChosen(undefined)
                  setFound([])
                }}
              />
              <Button
                type="submit"
                variant="outline"
                disabled={query.length < 2 || search.isPending}
              >
                {search.isPending ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Search />
                )}
                {t("Chercher")}
              </Button>
            </form>
          </div>
          <div className="grid gap-2">
            <Label htmlFor="home-country">{t("Pays")}</Label>
            <Select
              value={country ?? home.country ?? "FR"}
              onValueChange={setCountry}
            >
              <SelectTrigger id="home-country" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {COUNTRIES.map((c) => (
                  <SelectItem key={c} value={c}>
                    {countryName(c)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        </div>
        {found.length > 1 && (
          <div className="flex flex-wrap gap-2">
            {found.map((f) => (
              <Button
                key={f.label}
                size="sm"
                variant={f === chosen ? "secondary" : "ghost"}
                aria-pressed={f === chosen}
                onClick={() => choose(f)}
              >
                {f.label}
              </Button>
            ))}
          </div>
        )}
        <Suspense fallback={<Skeleton className="h-80 w-full rounded-2xl" />}>
          <HomeMap
            city={position.city}
            pin={shownPin}
            look={look}
            onChange={setPin}
          />
        </Suspense>
        <p className="text-sm text-muted-foreground">
          {shownPin
            ? t(
                "Touchez la carte ou déplacez le repère. Le cercle est la zone où un iPhone est à la maison."
              )
            : t(
                "Touchez la carte à l'endroit de la maison. Sans repère, Breezone se sert du centre de la ville."
              )}{" "}
          {t(
            "La carte vient d'OpenFreeMap, qui voit la zone affichée. L'adresse est cherchée par un service public, puis oubliée : seules la ville et la position restent, sur votre serveur."
          )}
        </p>
      </CardContent>
      <CardFooter className="flex-wrap gap-2">
        <Button
          disabled={!changed || save.isPending}
          onClick={() => save.mutate()}
        >
          {save.isPending && <Loader2 className="animate-spin" />}
          {t("Enregistrer")}
        </Button>
        {/* Browsers only give the position to a page in https. */}
        {window.isSecureContext && "geolocation" in navigator && (
          <Button variant="outline" disabled={locating} onClick={locate}>
            {locating ? <Loader2 className="animate-spin" /> : <LocateFixed />}
            {t("Utiliser ma position")}
          </Button>
        )}
        {shownPin && (
          <Button variant="outline" onClick={() => setPin(null)}>
            {t("Revenir à la ville")}
          </Button>
        )}
      </CardFooter>
    </Card>
  )
}
