import { Suspense, lazy, useSyncExternalStore } from "react"
import {
  BrowserRouter,
  Navigate,
  Route,
  Routes,
  useLocation,
} from "react-router"
import { useQuery } from "@tanstack/react-query"
import { api, isSignedIn, onAuthChange } from "@/lib/api"
import { basePath } from "@/lib/base"
import { useLive } from "@/hooks/use-live"
import { AppShell } from "@/components/app-shell"
import { LoginPage, SetupPage } from "@/pages/auth"
import { DashboardPage } from "@/pages/dashboard"
import { BoardPage } from "@/pages/board"
import { OverviewPage } from "@/pages/overview"

// Secondary pages are loaded on demand (the charts library is heavy).
const ZonePage = lazy(() =>
  import("@/pages/zone").then((m) => ({ default: m.ZonePage }))
)
const HeaterRoomPage = lazy(() =>
  import("@/pages/heater-room").then((m) => ({ default: m.HeaterRoomPage }))
)
const ModulePage = lazy(() =>
  import("@/pages/module-page").then((m) => ({ default: m.ModulePage }))
)
const RoutinesPage = lazy(() =>
  import("@/pages/routines").then((m) => ({ default: m.RoutinesPage }))
)
const SchedulesPage = lazy(() =>
  import("@/pages/routines").then((m) => ({ default: m.SchedulesPage }))
)
const ActivityPage = lazy(() =>
  import("@/pages/activity").then((m) => ({ default: m.ActivityPage }))
)
const EnergyPage = lazy(() =>
  import("@/pages/energy").then((m) => ({ default: m.EnergyPage }))
)
const ChargingPage = lazy(() =>
  import("@/pages/charging").then((m) => ({ default: m.ChargingPage }))
)
const ComfortProfilesPage = lazy(() =>
  import("@/pages/comfort-profiles").then((m) => ({
    default: m.ComfortProfilesPage,
  }))
)
const ChargeProfilesPage = lazy(() =>
  import("@/pages/charge-profiles").then((m) => ({
    default: m.ChargeProfilesPage,
  }))
)
const SolarPage = lazy(() =>
  import("@/pages/solar").then((m) => ({ default: m.SolarPage }))
)
const LightsPage = lazy(() =>
  import("@/pages/lights").then((m) => ({ default: m.LightsPage }))
)
const PlugsPage = lazy(() =>
  import("@/pages/plugs").then((m) => ({ default: m.PlugsPage }))
)
const VentilationPage = lazy(() =>
  import("@/pages/ventilation").then((m) => ({ default: m.VentilationPage }))
)
const ShuttersPage = lazy(() =>
  import("@/pages/shutters").then((m) => ({ default: m.ShuttersPage }))
)
const CamerasPage = lazy(() =>
  import("@/pages/cameras").then((m) => ({ default: m.CamerasPage }))
)
const WelcomePage = lazy(() =>
  import("@/pages/welcome").then((m) => ({ default: m.WelcomePage }))
)
const RoomPage = lazy(() =>
  import("@/pages/room").then((m) => ({ default: m.RoomPage }))
)
const Home3dPage = lazy(() =>
  import("@/pages/home-3d").then((m) => ({ default: m.Home3dPage }))
)
const Home3dStylePage = lazy(() =>
  import("@/pages/home-3d-style").then((m) => ({ default: m.Home3dStylePage }))
)
const Home3dImportPage = lazy(() =>
  import("@/pages/home-3d-import").then((m) => ({
    default: m.Home3dImportPage,
  }))
)
const Home3dImagePage = lazy(() =>
  import("@/pages/home-3d-image").then((m) => ({ default: m.Home3dImagePage }))
)
const Home3dAssistantPage = lazy(() =>
  import("@/pages/home-3d-assistant").then((m) => ({
    default: m.Home3dAssistantPage,
  }))
)
const Home3dProposalPage = lazy(() =>
  import("@/pages/home-3d-proposal").then((m) => ({
    default: m.Home3dProposalPage,
  }))
)
const Home3dEditPage = lazy(() =>
  import("@/pages/home-3d-edit").then((m) => ({ default: m.Home3dEditPage }))
)
const ImportPage = lazy(() =>
  import("@/pages/import").then((m) => ({ default: m.ImportPage }))
)
const SettingsPage = lazy(() =>
  import("@/pages/settings").then((m) => ({ default: m.SettingsPage }))
)

function useSignedIn() {
  return useSyncExternalStore((cb) => {
    const off = onAuthChange(cb)
    return () => {
      off()
    }
  }, isSignedIn)
}

function Protected() {
  const signedIn = useSignedIn()
  const live = useLive(signedIn)
  const location = useLocation()
  if (!signedIn)
    return <Navigate to="/login" replace state={{ from: location.pathname }} />
  return (
    <AppShell live={live}>
      <Suspense fallback={null}>
        <Routes>
          <Route path="/" element={<DashboardPage />} />
          <Route path="/installations/:id" element={<DashboardPage />} />
          <Route path="/maison" element={<OverviewPage />} />
          <Route path="/maison/pieces/:id" element={<RoomPage />} />
          <Route path="/maison-3d" element={<Home3dPage />} />
          <Route path="/maison-3d/style" element={<Home3dStylePage />} />
          <Route path="/maison-3d/importer" element={<Home3dImportPage />} />
          <Route path="/maison-3d/caler" element={<Home3dImagePage />} />
          <Route
            path="/maison-3d/assistant"
            element={<Home3dAssistantPage />}
          />
          <Route
            path="/maison-3d/proposition"
            element={<Home3dProposalPage />}
          />
          <Route
            path="/maison-3d/modifier/:tab?"
            element={<Home3dEditPage />}
          />
          <Route
            path="/climatisation"
            element={<DashboardPage view="climate" />}
          />
          <Route
            path="/climatisation/profils"
            element={<ComfortProfilesPage />}
          />
          <Route path="/zones/:inst/:sys/:zone" element={<ZonePage />} />
          <Route
            path="/climatisation/radiateurs/:key"
            element={<HeaterRoomPage />}
          />
          <Route path="/energie" element={<EnergyPage />} />
          <Route path="/recharge" element={<ChargingPage />} />
          <Route path="/recharge/profils" element={<ChargeProfilesPage />} />
          <Route path="/solaire" element={<SolarPage />} />
          <Route path="/lumieres" element={<LightsPage />} />
          <Route path="/volets" element={<ShuttersPage />} />
          <Route path="/prises" element={<PlugsPage />} />
          <Route path="/cameras" element={<CamerasPage />} />
          <Route path="/ventilation" element={<VentilationPage />} />
          <Route path="/tableaux/:id" element={<BoardPage />} />
          <Route path="/m/:module/:page" element={<ModulePage />} />
          <Route path="/programmations" element={<SchedulesPage />} />
          <Route path="/routines" element={<RoutinesPage />} />
          <Route path="/activity" element={<ActivityPage />} />
          <Route path="/settings" element={<SettingsPage />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </Suspense>
    </AppShell>
  )
}

function Gate() {
  const setup = useQuery({
    queryKey: ["setup"],
    queryFn: api.setupStatus,
    staleTime: Infinity,
  })
  const signedIn = useSignedIn()
  // Someone signed in does not wait for it: the server was set up, unless it was emptied since.
  if (setup.isLoading && !signedIn) return null
  if (setup.data?.needs_setup) {
    return (
      <Routes>
        <Route path="*" element={<SetupPage />} />
      </Routes>
    )
  }
  return (
    <Routes>
      <Route
        path="/login"
        element={signedIn ? <Navigate to="/" replace /> : <LoginPage />}
      />
      <Route
        path="/bienvenue"
        element={
          signedIn ? (
            <Suspense fallback={null}>
              <WelcomePage />
            </Suspense>
          ) : (
            <Navigate to="/login" replace />
          )
        }
      />
      <Route
        path="/import"
        element={
          signedIn ? (
            <Suspense fallback={null}>
              <ImportPage />
            </Suspense>
          ) : (
            <Navigate to="/login" replace state={{ from: "/import" }} />
          )
        }
      />
      <Route path="/*" element={<Protected />} />
    </Routes>
  )
}

export default function App() {
  return (
    <BrowserRouter basename={basePath || undefined}>
      <Gate />
    </BrowserRouter>
  )
}
