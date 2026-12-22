import "maplibre-gl/dist/maplibre-gl.css"
import { useEffect, useRef, useState } from "react"
import {
  type GeoJSONSource,
  Map as MapView,
  Marker,
  NavigationControl,
  setWorkerUrl,
} from "maplibre-gl"
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?url"
import type { Point } from "@/lib/api"
import { zoneAround } from "@/lib/home-zone"
import { t } from "@/lib/i18n"

// Served by Breezone itself: its pages run no script made on the fly.
setWorkerUrl(workerUrl)

// In both themes: the dark style shows neither the streets nor the buildings one looks for.
const STYLE = "https://tiles.openfreemap.org/styles/bright"
const COLOR = "#0e8f99"
/** A pin with a house in it, its tip on the home. */
const PIN = `<svg width="40" height="50" viewBox="0 0 40 50" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M20 49 9 34a18 18 0 1 1 22 0Z" fill="${COLOR}" stroke="#fff" stroke-width="2"/><g transform="translate(9 8) scale(.92)" stroke="#fff" stroke-width="2"><path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></g></svg>`
/** Before any city is known: France and its neighbours. */
const FAR: Point = { latitude: 46.6, longitude: 2.5 }

/**
 * The map of OpenFreeMap, where the home is chosen by a click or by moving its pin. Loaded with
 * the page that shows it only: its service sees which area is looked at.
 */
export default function HomeMap({
  city,
  pin,
  look,
  onChange,
}: {
  city: Point | null
  pin: Point | null
  /** Where to go, each time it changes: what was just searched. */
  look?: { at: Point; near: boolean }
  onChange: (at: Point) => void
}) {
  const box = useRef<HTMLDivElement>(null)
  const view = useRef<{ map: MapView; marker: Marker } | null>(null)
  const [failed, setFailed] = useState(false)
  const change = useRef(onChange)
  const start = useRef({ city, pin })
  const latest = useRef(pin)
  useEffect(() => {
    change.current = onChange
    latest.current = pin
  })

  useEffect(() => {
    const at = start.current.pin ?? start.current.city
    let map: MapView
    try {
      map = new MapView({
        container: box.current!,
        style: STYLE,
        center: lngLat(at ?? FAR),
        zoom: start.current.pin ? 15.5 : at ? 12 : 4,
        // The page scrolls under the pointer; two fingers move the map on a phone.
        cooperativeGestures: true,
        attributionControl: { compact: false },
        dragRotate: false,
        pitchWithRotate: false,
        locale: {
          "NavigationControl.ZoomIn": t("Zoomer"),
          "NavigationControl.ZoomOut": t("Dézoomer"),
          "CooperativeGesturesHandler.WindowsHelpText": t(
            "Ctrl + molette pour zoomer"
          ),
          "CooperativeGesturesHandler.MacHelpText": t(
            "⌘ + molette pour zoomer"
          ),
          "CooperativeGesturesHandler.MobileHelpText": t(
            "Deux doigts pour déplacer la carte"
          ),
        },
      })
    } catch {
      // No WebGL in this browser.
      queueMicrotask(() => setFailed(true))
      return
    }
    map.addControl(new NavigationControl({ showCompass: false }), "top-right")
    const element = document.createElement("div")
    element.innerHTML = PIN
    element.style.cursor = "grab"
    const marker = new Marker({ element, anchor: "bottom", draggable: true })
    const chosen = (p: { lat: number; lng: number }) =>
      change.current({ latitude: p.lat, longitude: p.lng })
    marker.on("dragend", () => chosen(marker.getLngLat()))
    map.on("click", (e) => chosen(e.lngLat.wrap()))
    map.on("error", () => {
      if (!map.isStyleLoaded()) setFailed(true)
    })
    map.on("load", () => {
      setFailed(false)
      map.addSource("zone", { type: "geojson", data: zoneAround(null) })
      map.addLayer({
        id: "zone",
        type: "fill",
        source: "zone",
        paint: { "fill-color": COLOR, "fill-opacity": 0.18 },
      })
      map.addLayer({
        id: "zone-edge",
        type: "line",
        source: "zone",
        paint: { "line-color": COLOR, "line-width": 2 },
      })
      map.getSource<GeoJSONSource>("zone")?.setData(zoneAround(latest.current))
    })
    view.current = { map, marker }
    return () => {
      view.current = null
      map.remove()
    }
  }, [])

  useEffect(() => {
    if (!view.current) return
    const { map, marker } = view.current
    map.getSource<GeoJSONSource>("zone")?.setData(zoneAround(pin))
    if (pin) {
      marker.setLngLat(lngLat(pin)).addTo(map)
      if (!map.getBounds().contains(lngLat(pin)))
        map.jumpTo({ center: lngLat(pin), zoom: 15.5 })
    } else {
      marker.remove()
    }
  }, [pin])

  // The city changed, or the pin was taken away: the map goes there.
  const { latitude, longitude } = city ?? {}
  const pinned = pin !== null
  useEffect(() => {
    if (pinned || latitude === undefined || longitude === undefined) return
    view.current?.map.jumpTo({ center: [longitude, latitude], zoom: 12 })
  }, [pinned, latitude, longitude])

  // After the others: what was searched wins.
  useEffect(() => {
    if (look)
      view.current?.map.jumpTo({
        center: lngLat(look.at),
        zoom: look.near ? 16.5 : 12,
      })
  }, [look])

  return (
    <div className="relative h-80 overflow-hidden rounded-2xl border">
      <div
        ref={box}
        className="size-full text-neutral-800"
        role="application"
        aria-label={t("Carte de la maison")}
      />
      {failed && (
        <p className="absolute inset-0 grid place-items-center bg-card p-6 text-center text-sm text-muted-foreground">
          {t(
            "La carte ne peut pas s'afficher : OpenFreeMap ne répond pas, ou ce navigateur ne sait pas la dessiner."
          )}
        </p>
      )}
    </div>
  )
}

const lngLat = (p: Point): [number, number] => [p.longitude, p.latitude]
