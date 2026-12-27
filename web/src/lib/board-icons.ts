import {
  Baby,
  Heart,
  LayoutDashboard,
  Moon,
  Star,
  Sun,
  TreePine,
  Tv,
  type LucideIcon,
} from "lucide-react"
import { t } from "@/lib/i18n"

/** The icons of the dashboards added to the menu (the app has the same). */
export const BOARD_ICONS: Record<string, { icon: LucideIcon; label: string }> =
  {
    dashboard: { icon: LayoutDashboard, label: t("Tableau de bord") },
    moon: { icon: Moon, label: t("Lune") },
    sun: { icon: Sun, label: t("Soleil") },
    tv: { icon: Tv, label: t("Télévision") },
    heart: { icon: Heart, label: t("Cœur") },
    star: { icon: Star, label: t("Étoile") },
    baby: { icon: Baby, label: t("Bébé") },
    tree: { icon: TreePine, label: t("Arbre") },
  }

export const boardIcon = (name: string): LucideIcon =>
  BOARD_ICONS[name]?.icon ?? LayoutDashboard
