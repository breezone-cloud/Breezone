// The boxes a home can be moved from: the file each one gives, and how to get it.
import { t } from "@/lib/i18n"

export type ImportSource =
  "homeassistant" | "gladys" | "jeedom" | "domoticz" | "openhab"

export type SourceInfo = {
  id: ImportSource
  name: string
  /** What its file is: an archive, or its database. */
  kind: "archive" | "database"
  text: string
  /** What the file chooser offers. */
  accept: string
  drop: string
  /** Its backups can be encrypted with a key. */
  key: boolean
  steps: string[]
  /** What to type on the machine of the box, when it has no button for it. */
  command?: string
}

export const IMPORT_SOURCES: SourceInfo[] = [
  {
    id: "homeassistant",
    name: "Home Assistant",
    kind: "archive",
    text: t("À partir d'une sauvegarde complète (.tar)"),
    accept: ".tar,application/x-tar",
    drop: t("ou déposez ici le fichier .tar téléchargé"),
    key: true,
    steps: [
      t("Dans Home Assistant : Paramètres › Système › Sauvegardes."),
      t("« Sauvegarder maintenant », puis « Sauvegarde complète »."),
      t("Ouvrez la sauvegarde et choisissez « Télécharger »."),
    ],
  },
  {
    id: "gladys",
    name: "Gladys",
    kind: "database",
    text: t("À partir de sa base de données"),
    accept: ".db,.gz,.tgz,.tar",
    drop: t("ou déposez ici le fichier .tar.gz ou .db"),
    key: false,
    steps: [
      t(
        "Sur la machine de Gladys, ouvrez un terminal et tapez la commande ci-dessous."
      ),
      t(
        "Récupérez le fichier gladys.tar.gz, créé dans votre dossier personnel."
      ),
    ],
    command:
      'sudo sh -c "cd /var/lib/gladysassistant && tar cz gladys-production.db*" > ~/gladys.tar.gz',
  },
  {
    id: "jeedom",
    name: "Jeedom",
    kind: "archive",
    text: t("À partir d'une sauvegarde (.tar.gz)"),
    accept: ".gz,.tgz,application/gzip",
    drop: t("ou déposez ici le fichier .tar.gz téléchargé"),
    key: false,
    steps: [
      t("Dans Jeedom : Réglages › Système › Sauvegardes."),
      t("« Lancer une sauvegarde », puis attendez la fin."),
      t(
        "Choisissez-la dans les sauvegardes disponibles, puis « Télécharger la sauvegarde »."
      ),
    ],
  },
  {
    id: "domoticz",
    name: "Domoticz",
    kind: "database",
    text: t("À partir de sa base de données (.db)"),
    accept: ".db,.gz",
    drop: t("ou déposez ici le fichier .db téléchargé"),
    key: false,
    steps: [
      t(
        "Dans Domoticz : Configuration › Paramètres › Sauvegarde/restauration."
      ),
      t("« Sauvegarder la base de données »."),
    ],
  },
  {
    id: "openhab",
    name: "openHAB",
    kind: "archive",
    text: t("À partir d'une sauvegarde (.zip)"),
    accept: ".zip,application/zip",
    drop: t("ou déposez ici le fichier .zip"),
    key: false,
    steps: [
      t(
        "Sur la machine d'openHAB, ouvrez un terminal et tapez la commande ci-dessous."
      ),
      t("Récupérez le fichier openhab.zip, créé dans votre dossier personnel."),
    ],
    command: "sudo openhab-cli backup ~/openhab.zip",
  },
]

/** The box of an address or of a report; the first one otherwise. */
export const sourceInfo = (id: string | null | undefined): SourceInfo =>
  IMPORT_SOURCES.find((s) => s.id === id) ?? IMPORT_SOURCES[0]
