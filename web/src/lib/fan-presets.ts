import { t } from "@/lib/i18n"

const PRESETS: Record<string, string> = {
  manual: t("Manuel"),
  auto: t("Automatique"),
  auto_plus: t("Automatique +"),
  night: t("Nuit"),
  sleep: t("Sommeil"),
  sleep_allergy: t("Sommeil, allergies"),
  gentle: t("Doux"),
  low: t("Faible"),
  medium: t("Moyen"),
  high: t("Fort"),
  turbo: t("Turbo"),
  allergen: t("Allergènes"),
  bacteria: t("Bactéries"),
  pollution: t("Pollution"),
  gas: t("Gaz"),
  natural: t("Naturel"),
  ventilation: t("Ventilation"),
}

/** The name of a preset of a fan. A module that takes its presets from the device has its own words: shown as they are. */
export function presetLabel(preset: string): string {
  const speed = /^speed_(\d+)$/.exec(preset)
  if (speed) return t("Vitesse {n}", { n: speed[1] })
  return Object.hasOwn(PRESETS, preset) ? PRESETS[preset] : preset
}
