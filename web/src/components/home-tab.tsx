import { lazy, type RefObject, Suspense, useEffect, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2, LocateFixed } from "lucide-react"
import { toast } from "sonner"
import {
  api,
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
  const [city, setCity] = useState<string>()
  const [country, setCountry] = useState<string>()
  const [pin, setPin] = useState<Point | null>()
  const [locating, setLocating] = useState(false)
  const shownPin = pin === undefined ? position.pin : pin
  const moved = city !== undefined || country !== undefined
  const save = useMutation({
    mutationFn: async () => {
      if (moved)
        await api.updateInstallation(home.id, {
          name: home.name,
          host: home.host,
          port: home.port,
          enabled: home.enabled,
          location: (city ?? home.location ?? "").trim(),
          country: country ?? home.country ?? "FR",
        })
      if (pin !== undefined) await api.setPosition(home.id, pin)
    },
    onSuccess: async () => {
      for (const key of ["status", "weather"])
        void qc.invalidateQueries({ queryKey: [key] })
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["installations"] }),
        qc.invalidateQueries({ queryKey: ["position", home.id] }),
      ])
      setCity(undefined)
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
        setPin({ latitude: coords.latitude, longitude: coords.longitude })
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
            <Label htmlFor="home-city">{t("Ville")}</Label>
            <Input
              id="home-city"
              value={city ?? home.location ?? ""}
              maxLength={120}
              placeholder={t("Annecy, Haute-Savoie")}
              onChange={(e) => setCity(e.target.value)}
            />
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
        <Suspense fallback={<Skeleton className="h-80 w-full rounded-2xl" />}>
          <HomeMap city={position.city} pin={shownPin} onChange={setPin} />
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
            "La carte vient d'OpenFreeMap, qui voit la zone affichée. La position choisie reste sur votre serveur."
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
