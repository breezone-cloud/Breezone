import { Component, type ReactNode } from "react"
import { RefreshCw } from "lucide-react"
import { t } from "@/lib/i18n"
import { isMissingFile, reloadOnce } from "@/lib/stale-page"
import { Button } from "@/components/ui/button"

/** What shows instead of an empty page when a screen breaks. */
export class CrashScreen extends Component<
  { children: ReactNode },
  { failed: boolean; reloading: boolean }
> {
  state = { failed: false, reloading: false }

  static getDerivedStateFromError() {
    return { failed: true }
  }

  componentDidCatch(e: unknown) {
    if (isMissingFile(e) && reloadOnce()) this.setState({ reloading: true })
  }

  render() {
    if (!this.state.failed) return this.props.children
    if (this.state.reloading) return null
    return (
      <div className="flex min-h-svh flex-col items-center justify-center gap-4 p-6 text-center">
        <h1 className="text-xl font-semibold">
          {t("Cette page n'a pas pu s'afficher")}
        </h1>
        <p className="max-w-sm text-sm text-muted-foreground">
          {t(
            "Breezone vient peut-être d'être mis à jour. Votre maison continue de fonctionner."
          )}
        </p>
        <Button onClick={() => window.location.reload()}>
          <RefreshCw /> {t("Recharger la page")}
        </Button>
      </div>
    )
  }
}
