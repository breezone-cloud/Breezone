import { useEffect, useRef, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  BatteryMedium,
  Blinds,
  CalendarDays,
  Cctv,
  CloudSun,
  Waves,
  Sprout,
  Car,
  ExternalLink,
  FileUp,
  Flame,
  Gauge,
  House,
  Loader2,
  Music,
  Fan,
  Plug,
  Puzzle,
  RefreshCw,
  Snowflake,
  Thermometer,
  Speaker,
  Sun,
  WashingMachine,
  Trash2,
  type LucideIcon,
} from "lucide-react"
import { toast } from "sonner"
import type { AccountKind, AccountView, ModuleView } from "@/lib/api"
import { api } from "@/lib/api"
import { errorText, relativeTime } from "@/lib/format"
import { lang, t } from "@/lib/i18n"
import { DAIKIN_REDIRECT, daikinAuthorizeUrl } from "@/lib/daikin-onecta"
import { nestAuthorizeUrl } from "@/lib/nest"
import { cn } from "@/lib/utils"
import { ConfirmDialog } from "@/components/confirm"
import { ChoiceField } from "@/components/module-config"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"

/** Ondilo knows one client for all, and the address the module gives back with the code. */
const ONDILO_AUTHORIZE =
  "https://interop.ondilo.com/oauth2/authorize?client_id=customer_api&response_type=code&redirect_uri=https%3A%2F%2F192.0.2.1%2Fbreezone&scope=api&state=breezone"

/** A field to fill to connect an account. */
type Field = {
  name: string
  label: string
  secret?: boolean
  placeholder?: string
  /** Not needed to connect (a code asked only sometimes). */
  optional?: boolean
  /** Where to find what it asks. */
  help?: string
  /** The values offered; the first when none is chosen. */
  choices?: { value: string | number; label: string }[]
}

/** What each kind of account is for, and how to get what it asks. */
type Kind = {
  title: string
  icon: LucideIcon
  description: string
  steps: string[]
  /** Where to get what it asks (none for a module's own account). */
  link?: { url: string; label: string }
  /** Empty: those of the manifest of its module. */
  fields: Field[]
  /** Where to give Breezone the right to reach it, once enough is typed. */
  authorize?: (values: Record<string, string>) => string | null
  /** What switching it off does. */
  off: string
}

const KINDS: Partial<Record<AccountKind, Kind>> = {
  rte: {
    title: "RTE",
    icon: CalendarDays,
    description: t(
      "La couleur officielle des jours Tempo, publiée par RTE, pour les prix et les automatismes. Sans compte, Breezone lit un relais public."
    ),
    steps: [
      t("Créez un compte gratuit sur data.rte-france.com."),
      t(
        "Créez une application, puis abonnez-la à l'API « Tempo Like Supply Contract »."
      ),
      t("Copiez l'ID client et l'ID secret de l'application ici."),
    ],
    link: {
      url: "https://data.rte-france.com/catalog/-/api/consumption/Tempo-Like-Supply-Contract/v1.1",
      label: "data.rte-france.com",
    },
    fields: [
      { name: "client_id", label: t("ID client") },
      { name: "client_secret", label: t("ID secret"), secret: true },
    ],
    off: t("Désactivé : les couleurs Tempo viennent du relais public."),
  },
  linky: {
    title: "Linky",
    icon: Gauge,
    description: t(
      "Votre consommation relevée par Enedis, jour par jour et à la demi-heure, et ce qu'elle a coûté à votre tarif, sans boîtier. Les journées arrivent le lendemain."
    ),
    steps: [
      t(
        "Sur conso.boris.sh, donnez votre accord à Enedis : vous recevez un jeton personnel."
      ),
      t(
        "Le numéro du compteur (PRM, 14 chiffres) est sur votre facture, ou sur le compteur (touche +)."
      ),
      t(
        "Pour les demi-heures, activez la collecte de la courbe de charge dans votre espace Enedis."
      ),
    ],
    link: { url: "https://conso.boris.sh", label: "conso.boris.sh" },
    fields: [
      { name: "token", label: t("Jeton Conso API"), secret: true },
      {
        name: "prm",
        label: t("Numéro du compteur (PRM)"),
        placeholder: "12345678901234",
      },
    ],
    off: t("Désactivé : plus de relevés Enedis ; ceux déjà lus restent."),
  },
  netatmo: {
    title: "Netatmo · Legrand",
    icon: House,
    description: t(
      "Les thermostats et vannes, la station météo, le Home Coach, les caméras, la sonnette et les détecteurs de fumée et de CO Netatmo, les radiateurs à fil pilote Legrand, et ce que la passerelle Legrand ne donne qu'à son cloud : l'Ecometer, l'arrêt des volets en cours de route, les noms et les pièces. Les volets Legrand restent pilotés en local (HomeKit)."
    ),
    steps: [
      t("Sur dev.netatmo.com, créez une application (« Create »)."),
      t(
        "Dans son « Token generator », cochez les droits de vos appareils, puis « Generate Token » : read_magellan et write_magellan (Legrand), read_thermostat et write_thermostat (thermostat, vannes), read_station et read_homecoach (station météo, Home Coach), read_camera, access_camera, read_presence, access_presence, read_doorbell et access_doorbell (caméras, sonnette), read_smokedetector et read_carbonmonoxidedetector (détecteurs de fumée et de CO)."
      ),
      t(
        "Copiez ici l'ID client, le secret et le refresh token : Breezone renouvelle l'accès lui-même."
      ),
    ],
    link: { url: "https://dev.netatmo.com/apps", label: "dev.netatmo.com" },
    fields: [
      { name: "client_id", label: t("ID client") },
      { name: "client_secret", label: t("Secret client"), secret: true },
      { name: "refresh_token", label: t("Refresh token"), secret: true },
    ],
    off: t(
      "Désactivé : le module Netatmo s'arrête, les appareils locaux continuent."
    ),
  },
  switchbot: {
    title: "SwitchBot",
    icon: Plug,
    description: t(
      "Vos appareils SwitchBot par l'API officielle : prises, Bot, rideaux, thermomètres, détecteurs, lumières et serrures, reliés à un hub SwitchBot ou en Wi-Fi."
    ),
    steps: [
      t(
        "Dans l'appli SwitchBot : Profil › Préférences › À propos, touchez dix fois la version de l'appli pour afficher « Options pour les développeurs »."
      ),
      t("Copiez ici le jeton (token) et la clé secrète qu'elles donnent."),
      t(
        "Activez le « service cloud » de chaque appareil dans l'appli : sans lui, l'appareil ne répond pas à l'API."
      ),
    ],
    link: { url: "https://www.switch-bot.com", label: "switch-bot.com" },
    fields: [
      { name: "token", label: t("Jeton (token)"), secret: true },
      { name: "secret", label: t("Clé secrète"), secret: true },
    ],
    off: t(
      "Désactivé : le module SwitchBot s'arrête, les appareils gardent leur dernier état."
    ),
  },
  roborock: {
    title: "Roborock",
    icon: Plug,
    description: t(
      "Le compte de l'application Roborock, pour la clé locale de vos aspirateurs robots et le nom que vous leur avez donné. Breezone les pilote ensuite sur le réseau local, sans le cloud."
    ),
    steps: [
      t(
        "Saisissez l'e-mail du compte Roborock et connectez : Roborock envoie un code par e-mail."
      ),
      t("Saisissez ce code dans « Code », puis connectez à nouveau."),
      t(
        "Les aspirateurs apparaissent dans Prises et télécommandes dès qu'ils s'annoncent sur le réseau local. Les laveurs de sols et les modèles Q7 et Q10 ne sont pas encore pris en charge."
      ),
    ],
    link: { url: "https://www.roborock.com", label: "roborock.com" },
    fields: [
      { name: "email", label: t("E-mail du compte Roborock") },
      {
        name: "code",
        label: t("Code reçu par e-mail (laissez vide la première fois)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Roborock s'arrête, les aspirateurs gardent leur dernier état."
    ),
  },
  ecovacs: {
    title: "Ecovacs",
    icon: Plug,
    description: t(
      "Le compte de l'application Ecovacs Home, pour piloter vos aspirateurs robots Deebot. Ils ne répondent que par le cloud d'Ecovacs ; Breezone garde le jeton du compte, pas le mot de passe."
    ),
    steps: [
      t(
        "Saisissez l'e-mail et le mot de passe du compte Ecovacs Home, et le pays du compte s'il n'est pas en France."
      ),
      t(
        "Si Ecovacs demande de confirmer ce nouvel appareil, saisissez le code reçu par e-mail dans « Code », puis connectez à nouveau."
      ),
      t(
        "Les aspirateurs apparaissent dans Prises et télécommandes. Les tondeuses et les plus anciens Deebot ne sont pas encore pris en charge."
      ),
    ],
    link: { url: "https://www.ecovacs.com", label: "ecovacs.com" },
    fields: [
      { name: "email", label: t("E-mail du compte Ecovacs") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "country",
        label: t("Pays du compte (code à deux lettres, FR par défaut)"),
        optional: true,
      },
      {
        name: "code",
        label: t("Code reçu par e-mail (s'il est demandé)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Ecovacs s'arrête, les aspirateurs gardent leur dernier état."
    ),
  },
  homeconnect: {
    title: "Home Connect",
    icon: WashingMachine,
    description: t(
      "L'électroménager Bosch, Siemens, Neff, Gaggenau et Constructa relié à l'application Home Connect : état et temps restant, porte, programmes à lancer, et la fin d'un programme pour les automatismes."
    ),
    steps: [
      t(
        "Sur developer.home-connect.com, créez un compte développeur avec l'e-mail du compte Home Connect, puis une application (« Register Application ») : type « Authorization Code Grant Flow », adresse de retour https://localhost/breezone."
      ),
      t(
        "Copiez ici son ID client et son secret, puis connectez : Breezone donne l'adresse d'autorisation à ouvrir."
      ),
      t(
        "Après l'autorisation, le navigateur va sur une page qui ne s'affiche pas : copiez son adresse dans « Code » et connectez à nouveau. Breezone renouvelle ensuite l'accès lui-même."
      ),
    ],
    link: {
      url: "https://developer.home-connect.com",
      label: "developer.home-connect.com",
    },
    fields: [
      { name: "client_id", label: t("ID client") },
      { name: "client_secret", label: t("Secret client"), secret: true },
      {
        name: "code",
        label: t("Code (l'adresse obtenue après l'autorisation)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Home Connect s'arrête, les appareils gardent leur dernier état."
    ),
  },
  miele: {
    title: "Miele",
    icon: WashingMachine,
    description: t(
      "L'électroménager Miele relié à l'appli Miele : état et temps restant, porte, énergie et eau d'un programme, et sa fin pour les automatismes."
    ),
    steps: [
      t(
        "Sur developer.miele.com, demandez un accès (« Get involved ») avec l'e-mail du compte Miele : Miele envoie un ID client et un secret."
      ),
      t(
        "Copiez ici son ID client et son secret, puis connectez : Breezone donne l'adresse d'autorisation à ouvrir."
      ),
      t(
        "Après l'autorisation, le navigateur va sur une page qui ne s'affiche pas : copiez son adresse dans « Code » et connectez à nouveau. Breezone renouvelle ensuite l'accès lui-même."
      ),
    ],
    link: { url: "https://developer.miele.com", label: "developer.miele.com" },
    fields: [
      { name: "client_id", label: t("ID client") },
      { name: "client_secret", label: t("Secret client"), secret: true },
      {
        name: "code",
        label: t("Code (l'adresse obtenue après l'autorisation)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Miele s'arrête, les appareils gardent leur dernier état."
    ),
  },
  vesync: {
    title: "VeSync",
    icon: Fan,
    description: t(
      "Le compte de l'appli VeSync, pour vos purificateurs, humidificateurs et ventilateurs Levoit et vos prises Etekcity. Breezone garde le mot de passe sous la forme que l'appli envoie, jamais en clair."
    ),
    steps: [
      t(
        "Saisissez l'e-mail et le mot de passe du compte VeSync, et le pays du compte s'il n'est pas en France."
      ),
    ],
    link: { url: "https://www.vesync.com", label: "www.vesync.com" },
    fields: [
      { name: "email", label: t("E-mail du compte VeSync") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "country",
        label: t("Pays du compte (code à deux lettres, FR par défaut)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module VeSync s'arrête, les appareils gardent leur dernier état."
    ),
  },
  roomba: {
    title: "iRobot Roomba",
    icon: Plug,
    description: t(
      "Le compte de l'appli iRobot, qui donne une fois le mot de passe de chaque robot. Breezone les pilote ensuite sur le réseau local, et ne garde pas le mot de passe du compte."
    ),
    steps: [
      t(
        "Saisissez l'e-mail et le mot de passe du compte iRobot, et le pays du compte s'il n'est pas en France."
      ),
      t(
        "Breezone trouve les robots sur le réseau : ils doivent être allumés et sur le même réseau. Ils apparaissent dans Prises et télécommandes."
      ),
      t(
        "Après l'ajout d'un robot dans l'appli iRobot, connectez à nouveau le compte ici."
      ),
    ],
    link: { url: "https://www.irobot.com", label: "www.irobot.com" },
    fields: [
      { name: "email", label: t("E-mail du compte iRobot") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "country",
        label: t("Pays du compte (code à deux lettres, FR par défaut)"),
        optional: true,
      },
      {
        name: "address",
        label: t("Adresse IP du robot, seulement s'il n'est pas trouvé"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module iRobot Roomba s'arrête, les robots gardent leur dernier état."
    ),
  },
  dreame: {
    title: "Dreame",
    icon: Plug,
    description: t(
      "Le compte de l'appli Dreamehome, pour piloter vos aspirateurs robots Dreame. Breezone garde le mot de passe sous la forme que l'appli envoie, jamais en clair."
    ),
    steps: [
      t(
        "Saisissez l'e-mail et le mot de passe du compte Dreame, et le pays du compte s'il n'est pas en France."
      ),
      t(
        "Un compte ouvert avec Google, Apple ou Facebook n'a pas de mot de passe : donnez-lui-en un dans l'appli. Les aspirateurs apparaissent dans Prises et télécommandes."
      ),
    ],
    link: { url: "https://www.dreametech.com", label: "www.dreametech.com" },
    fields: [
      { name: "email", label: t("E-mail du compte Dreame") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "country",
        label: t("Pays du compte (code à deux lettres, FR par défaut)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Dreame s'arrête, les aspirateurs gardent leur dernier état."
    ),
  },
  ezviz: {
    title: "EZVIZ",
    icon: Cctv,
    description: t(
      "Vos caméras et sonnettes EZVIZ : leur dernier événement et son image, et les coups de sonnette pour les automatismes. Le même compte que l'application EZVIZ, sans clé développeur."
    ),
    steps: [
      t(
        "Conseil : créez un second compte EZVIZ et partagez-lui vos appareils depuis l'application ; Breezone n'a pas le mot de passe de votre compte principal."
      ),
      t(
        "Si le compte a la double authentification, une première connexion fait envoyer un code par EZVIZ : saisissez-le dans « Code reçu », puis connectez à nouveau."
      ),
      t(
        "Si EZVIZ chiffre les images, donnez le code de vérification des caméras (6 lettres, sur leur étiquette)."
      ),
    ],
    link: { url: "https://www.ezviz.com", label: "ezviz.com" },
    fields: [
      { name: "account", label: t("Identifiant (e-mail ou téléphone)") },
      { name: "password", label: t("Mot de passe"), secret: true },
      { name: "code", label: t("Code reçu"), optional: true },
      {
        name: "image_code",
        label: t("Code de vérification des caméras"),
        secret: true,
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module EZVIZ s'arrête, plus d'images ni de coups de sonnette."
    ),
  },
  anker_cloud: {
    title: "Anker SOLIX",
    icon: BatteryMedium,
    description: t(
      "Votre SolarBank : sa charge, ce qu'elle charge ou restitue, ce que donnent ses panneaux et ce qu'elle envoie à la maison, toutes les minutes. Anker ne lui donne pas d'accès local : elle passe par le cloud d'Anker, avec le compte de l'application. Les prises et le compteur Anker se lisent en local (module Anker SOLIX Modbus TCP)."
    ),
    steps: [
      t(
        "Conseil : créez un second compte Anker et partagez-lui le système depuis l'application (Membres) ; une connexion à votre compte principal pourrait déconnecter l'application."
      ),
      t(
        "Si Anker demande un code de vérification, connectez-vous une fois à ce compte dans l'application Anker, puis réessayez ici."
      ),
    ],
    link: { url: "https://www.ankersolix.com", label: "ankersolix.com" },
    fields: [
      { name: "email", label: t("E-mail du compte Anker") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "country",
        label: t("Pays du compte (FR par défaut)"),
        placeholder: "FR",
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Anker SOLIX (cloud) s'arrête, la SolarBank n'est plus lue."
    ),
  },
  deltadore: {
    title: "Delta Dore",
    icon: Blinds,
    description: t(
      "Le compte de l'application Tydom, seulement pour le mot de passe de vos passerelles Tydom : Delta Dore le garde, il n'est sur aucune étiquette. Breezone le reçoit une fois, le garde chiffré, puis pilote les passerelles en local, sans le cloud."
    ),
    steps: [
      t(
        "Connectez ici le compte de l'application Tydom (e-mail et mot de passe)."
      ),
      t(
        "Ajoutez ensuite la passerelle dans Modules (Delta Dore Tydom) avec son adresse IP et son adresse MAC, en laissant son mot de passe vide."
      ),
      t(
        "Une passerelle ajoutée au compte plus tard : utilisez « Tester » pour que Breezone apprenne son mot de passe."
      ),
    ],
    link: { url: "https://www.deltadore.fr", label: "deltadore.fr" },
    fields: [
      { name: "email", label: t("E-mail du compte Delta Dore") },
      { name: "password", label: t("Mot de passe"), secret: true },
    ],
    off: t(
      "Désactivé : les passerelles déjà ajoutées gardent leur connexion locale tant que Breezone tourne ; au prochain démarrage, celles sans mot de passe saisi ne se connectent plus."
    ),
  },
  meross_cloud: {
    title: "Meross",
    icon: Plug,
    description: t(
      "Le compte de l'application Meross, seulement pour la clé de vos prises, lumières, volets et portes de garage Meross, et le nom que vous leur avez donné. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud."
    ),
    steps: [
      t(
        "Connectez ici le compte de l'application Meross (e-mail et mot de passe)."
      ),
      t(
        "Si Meross demande un code de validation en deux étapes, saisissez celui de votre application d'authentification puis connectez à nouveau."
      ),
      t(
        "Ajoutez ensuite les appareils dans Modules (Meross) : la recherche sur le réseau les trouve."
      ),
    ],
    link: { url: "https://www.meross.com", label: "meross.com" },
    fields: [
      { name: "email", label: t("E-mail du compte Meross") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "code",
        label: t("Code de validation (s'il est demandé)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : les appareils gardent la clé déjà apprise ; un appareil ajouté ensuite demande la sienne."
    ),
  },
  alexa: {
    title: "Amazon Echo",
    icon: Speaker,
    description: t(
      "Le compte Amazon des enceintes Echo. Breezone ne garde pas le mot de passe."
    ),
    steps: [
      t(
        "Dans le compte Amazon, activez la validation en deux étapes avec une application d'authentification."
      ),
      t(
        "Saisissez l'e-mail, le mot de passe et le code de l'application. Si Amazon demande un code ensuite, saisissez-le puis connectez à nouveau."
      ),
    ],
    link: {
      url: "https://www.amazon.com/a/settings/approval",
      label: "amazon.com",
    },
    fields: [
      { name: "email", label: t("E-mail du compte Amazon") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "code",
        label: t("Code de la validation en deux étapes"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Amazon Echo s'arrête, les appareils gardent leur dernier état."
    ),
  },
  blink: {
    title: "Blink",
    icon: Cctv,
    description: t(
      "Le compte de l'appli Blink : caméras et sonnettes. Breezone ne garde pas le mot de passe."
    ),
    steps: [
      t(
        "Saisissez l'e-mail et le mot de passe du compte Blink et connectez : Blink envoie un code par SMS ou par e-mail."
      ),
      t("Saisissez ce code dans « Code », puis connectez à nouveau."),
    ],
    link: { url: "https://blinkforhome.com", label: "blinkforhome.com" },
    fields: [
      { name: "email", label: t("E-mail du compte Blink") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "code",
        label: t("Code reçu (laissez vide la première fois)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Blink s'arrête, les appareils gardent leur dernier état."
    ),
  },
  ring: {
    title: "Ring",
    icon: Cctv,
    description: t(
      "Le compte de l'appli Ring : sonnettes, caméras, carillons, interphones et alarme. Breezone ne garde pas le mot de passe."
    ),
    steps: [
      t(
        "Saisissez l'e-mail et le mot de passe du compte Ring et connectez : Ring envoie un code par SMS ou par e-mail."
      ),
      t("Saisissez ce code dans « Code », puis connectez à nouveau."),
    ],
    link: { url: "https://ring.com", label: "ring.com" },
    fields: [
      { name: "email", label: t("E-mail du compte Ring") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "code",
        label: t("Code reçu (laissez vide la première fois)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : le module Ring s'arrête, les appareils gardent leur dernier état."
    ),
  },
  dyson_cloud: {
    title: "Dyson",
    icon: Fan,
    description: t(
      "Le compte de l'appli MyDyson, une seule fois, pour la clé et le nom de vos appareils. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud."
    ),
    steps: [
      t(
        "Saisissez l'e-mail et le mot de passe du compte Dyson et connectez : Dyson envoie un code par e-mail."
      ),
      t("Saisissez ce code dans « Code », puis connectez à nouveau."),
      t(
        "Ajoutez ensuite les appareils dans Modules (Dyson) : la recherche sur le réseau les trouve."
      ),
    ],
    link: { url: "https://www.dyson.fr", label: "dyson.fr" },
    fields: [
      { name: "email", label: t("E-mail du compte Dyson") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "country",
        label: t("Pays du compte (FR, ES, GB… ; vide : FR)"),
        optional: true,
      },
      {
        name: "code",
        label: t("Code reçu par e-mail (laissez vide la première fois)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : les appareils gardent la clé déjà apprise ; un appareil ajouté ensuite demande la sienne."
    ),
  },
  tado: {
    title: "tado°",
    icon: Flame,
    description: t(
      "Le compte tado°, relié par un code sur le site de tado° : Breezone ne voit pas votre mot de passe."
    ),
    steps: [
      t(
        "Connectez : Breezone affiche un code, à confirmer sur le site de tado° dans les 5 minutes."
      ),
      t("Les pièces apparaissent ensuite toutes seules."),
    ],
    link: { url: "https://www.tado.com", label: "tado.com" },
    fields: [],
    off: t(
      "Désactivé : Breezone ne lit plus les pièces tado°, qui suivent leurs plannings."
    ),
  },
  daikin_onecta: {
    title: "Daikin Onecta",
    icon: Snowflake,
    description: t(
      "Le compte Daikin Onecta, par l'API officielle de Daikin, pour vos climatiseurs et pompes à chaleur Altherma."
    ),
    steps: [
      t(
        "Sur developer.cloud.daikineurope.com, créez un compte développeur avec l'e-mail et le mode de connexion de votre compte Onecta."
      ),
      t(
        "Créez-y une application avec l'adresse de retour https://192.0.2.1/breezone, puis copiez ici son ID client et son secret."
      ),
      t(
        "Ouvrez le lien d'autorisation qui apparaît et donnez votre accord. Le navigateur va sur une page qui ne s'affiche pas : copiez son adresse dans « Code », puis connectez."
      ),
    ],
    link: {
      url: "https://developer.cloud.daikineurope.com",
      label: "developer.cloud.daikineurope.com",
    },
    fields: [
      { name: "client_id", label: t("ID client") },
      { name: "client_secret", label: t("Secret client"), secret: true },
      {
        name: "code",
        label: t("Code (l'adresse obtenue après l'autorisation)"),
      },
      {
        name: "redirect_uri",
        label: t("Adresse de retour"),
        placeholder: DAIKIN_REDIRECT,
        optional: true,
        help: t(
          "Adresse de retour : à remplir seulement si vous en avez donné une autre à l'application."
        ),
      },
    ],
    authorize: daikinAuthorizeUrl,
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  melcloud: {
    title: "MELCloud",
    icon: Snowflake,
    description: t(
      "Le compte de l'appli MELCloud, pour vos climatiseurs et pompes à chaleur Mitsubishi Electric. Le mot de passe est gardé chiffré : MELCloud le redemande quand la session expire."
    ),
    steps: [
      t(
        "Connectez le compte de l'appli MELCloud. Si vos appareils sont passés à MELCloud Home, utilisez le module MELCloud Home."
      ),
      t("Les climatiseurs et pompes à chaleur du compte apparaissent ensuite."),
    ],
    link: { url: "https://app.melcloud.com", label: "app.melcloud.com" },
    fields: [
      { name: "email", label: t("E-mail du compte MELCloud") },
      { name: "password", label: t("Mot de passe"), secret: true },
    ],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  melcloud_home: {
    title: "MELCloud Home",
    icon: Snowflake,
    description: t(
      "Le compte de l'appli MELCloud Home, pour vos climatiseurs et pompes à chaleur Mitsubishi Electric. Breezone ne garde pas le mot de passe."
    ),
    steps: [
      t(
        "Connectez le compte de l'appli MELCloud Home. Si vos appareils sont encore dans l'ancienne appli MELCloud, utilisez le module MELCloud."
      ),
      t("Les climatiseurs et pompes à chaleur du compte apparaissent ensuite."),
    ],
    link: { url: "https://melcloudhome.com", label: "melcloudhome.com" },
    fields: [
      { name: "email", label: t("E-mail du compte MELCloud Home") },
      { name: "password", label: t("Mot de passe"), secret: true },
    ],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  panasonic: {
    title: "Panasonic Comfort Cloud",
    icon: Snowflake,
    description: t(
      "Le compte de l'appli Comfort Cloud, pour vos climatiseurs Panasonic. Breezone ne garde pas le mot de passe."
    ),
    steps: [
      t(
        "Connectez le compte de l'appli Comfort Cloud (Panasonic ID). S'il a la validation en deux étapes, saisissez ensuite le code et connectez à nouveau."
      ),
      t("Les climatiseurs du compte apparaissent ensuite."),
    ],
    fields: [
      { name: "email", label: t("E-mail du compte Panasonic ID") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "code",
        label: t("Code de la validation en deux étapes"),
        optional: true,
      },
    ],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  sensibo: {
    title: "Sensibo",
    icon: Snowflake,
    description: t(
      "Vos climatiseurs pilotés par un boîtier Sensibo, par l'API officielle."
    ),
    steps: [
      t(
        "Créez une clé sur home.sensibo.com/me/api, avec le compte de l'appli Sensibo, puis copiez-la ici."
      ),
      t("Les climatiseurs et les capteurs du compte apparaissent ensuite."),
    ],
    link: {
      url: "https://home.sensibo.com/me/api",
      label: "home.sensibo.com",
    },
    fields: [{ name: "api_key", label: t("Clé API"), secret: true }],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  nest: {
    title: "Google Nest",
    icon: Thermometer,
    description: t(
      "Vos thermostats Nest, par l'API officielle de Google. Google demande un projet à votre nom et un paiement unique de 5 $."
    ),
    steps: [
      t(
        "Sur console.nest.google.com/device-access, avec le compte Google des thermostats, acceptez les conditions et réglez les 5 $."
      ),
      t(
        "Sur console.cloud.google.com, créez un projet, activez l'API « Smart Device Management », puis publiez l'application (page « Audience ») : laissée en test, elle perd l'accès au bout de 7 jours."
      ),
      t(
        "Créez-y un client OAuth « Application Web » avec l'adresse de retour https://www.google.com, puis un projet Device Access avec cet ID client. Copiez ici l'ID du projet Device Access, l'ID client et le secret."
      ),
      t(
        "Ouvrez le lien d'autorisation qui apparaît, cochez la maison et ses thermostats, et donnez votre accord. Le navigateur arrive sur Google : copiez son adresse dans « Code », puis connectez."
      ),
    ],
    link: {
      url: "https://console.nest.google.com/device-access",
      label: "console.nest.google.com/device-access",
    },
    fields: [
      { name: "project_id", label: t("ID du projet Device Access") },
      { name: "client_id", label: t("ID client") },
      { name: "client_secret", label: t("Secret client"), secret: true },
      {
        name: "code",
        label: t("Code (l'adresse obtenue après l'autorisation)"),
      },
    ],
    authorize: nestAuthorizeUrl,
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  renault: {
    title: "Renault, Dacia, Alpine",
    icon: Car,
    description: t(
      "Le compte My Renault, MyDacia ou Alpine, pour la batterie, l'autonomie et la charge de votre voiture."
    ),
    steps: [
      t("Saisissez l'e-mail et le mot de passe du compte, puis connectez."),
      t(
        "Si Renault envoie un code par e-mail, saisissez-le dans « Code », puis connectez à nouveau."
      ),
    ],
    fields: [],
    off: t(
      "Désactivé : le module Renault s'arrête, la voiture garde son dernier état."
    ),
  },
  hyundai_kia: {
    title: "Hyundai, Kia",
    icon: Car,
    description: t(
      "Le compte Bluelink ou Kia Connect (Europe), pour la batterie, la charge et les commandes de votre voiture."
    ),
    steps: [
      t(
        "Choisissez la marque, puis saisissez l'e-mail et le mot de passe de son application."
      ),
    ],
    fields: [],
    off: t(
      "Désactivé : le module Hyundai, Kia s'arrête, la voiture garde son dernier état."
    ),
  },
  tesla: {
    title: "Tesla",
    icon: Car,
    description: t(
      "Votre Tesla et votre Powerwall par Teslemetry ou Tessie. Tesla n'ouvre ses voitures qu'à des serveurs publics : ces services payants font le lien."
    ),
    steps: [
      t(
        "Créez un compte chez l'un des deux services et reliez-y votre compte Tesla."
      ),
      t(
        "Créez-y un jeton d'accès, avec les droits sur la voiture et sur l'énergie, puis copiez-le ici."
      ),
    ],
    link: { url: "https://teslemetry.com/console", label: "teslemetry.com" },
    fields: [],
    off: t(
      "Désactivé : le module Tesla s'arrête, la voiture garde son dernier état."
    ),
  },
  ecoflow: {
    title: "EcoFlow",
    icon: BatteryMedium,
    description: t(
      "L'API officielle d'EcoFlow, pour vos stations, batteries et prises."
    ),
    steps: [
      t(
        "Sur le site développeur d'EcoFlow, demandez un accès avec le compte de l'application. EcoFlow répond par e-mail en quelques jours."
      ),
      t("Créez-y une clé, puis copiez ici ses deux parties."),
    ],
    link: {
      url: "https://developer-eu.ecoflow.com",
      label: "developer-eu.ecoflow.com",
    },
    fields: [],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  viessmann: {
    title: "Viessmann ViCare",
    icon: Flame,
    description: t(
      "L'API officielle de Viessmann, pour les chaudières et pompes à chaleur de l'appli ViCare."
    ),
    steps: [
      t(
        "Sur le portail développeur de Viessmann, avec le compte ViCare, créez un client gratuit (« My Dashboard » › « Add ») : adresse de redirection https://192.0.2.1/breezone, Google reCAPTCHA désactivé."
      ),
      t(
        "Copiez ici son ID client et connectez : Breezone donne le lien d'autorisation à ouvrir."
      ),
      t(
        "Donnez votre accord : le navigateur va ensuite sur une page qui ne s'affiche pas. Copiez son adresse dans « Code » et connectez à nouveau."
      ),
    ],
    link: {
      url: "https://app.developer.viessmann-climatesolutions.com",
      label: "app.developer.viessmann-climatesolutions.com",
    },
    fields: [],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  gardena: {
    title: "Gardena smart system",
    icon: Sprout,
    description: t(
      "L'API officielle de Gardena, pour l'arrosage, la tondeuse, les prises et les sondes du jardin."
    ),
    steps: [
      t(
        "Sur developer.husqvarnagroup.cloud, avec le compte de l'appli Gardena, créez une application gratuite."
      ),
      t(
        "Reliez-lui « Authentication API » et « GARDENA smart system API », puis copiez ici sa clé et son secret."
      ),
    ],
    link: {
      url: "https://developer.husqvarnagroup.cloud",
      label: "developer.husqvarnagroup.cloud",
    },
    fields: [],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  ondilo: {
    title: "Ondilo ICO",
    icon: Waves,
    description: t(
      "Le compte Ondilo, par l'API officielle, pour l'analyseur de votre piscine ou de votre spa."
    ),
    steps: [
      t(
        "Ouvrez le lien d'autorisation ci-dessous et connectez-vous avec le compte de l'appli ICO."
      ),
      t(
        "Le navigateur va ensuite sur une page qui ne s'affiche pas : copiez son adresse dans « Code », puis connectez."
      ),
    ],
    authorize: () => ONDILO_AUTHORIZE,
    fields: [],
    off: t("Désactivé : Breezone ne lit et ne pilote plus ces appareils."),
  },
  xiaomi_cloud: {
    title: "Xiaomi",
    icon: Plug,
    description: t(
      "Le compte de l'application Mi Home (Xiaomi Home), seulement pour le jeton de vos prises, lumières, ventilateurs, purificateurs et rideaux Xiaomi en Wi-Fi, leur adresse et le nom que vous leur avez donné. Il donne aussi la clé des capteurs Bluetooth. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud."
    ),
    steps: [
      t(
        "Connectez ici le compte de l'application Mi Home (e-mail, téléphone ou identifiant Xiaomi, et mot de passe)."
      ),
      t(
        "Si Xiaomi envoie un code par e-mail, saisissez-le puis connectez à nouveau."
      ),
      t(
        "Ajoutez ensuite les appareils dans Modules (Xiaomi) : la recherche sur le réseau les trouve. Les capteurs Bluetooth passent par le module Bluetooth, qui trouve leur clé dans ce compte ; après l'ajout d'un nouveau capteur dans Mi Home, testez à nouveau le compte."
      ),
    ],
    link: { url: "https://home.mi.com", label: "home.mi.com" },
    fields: [
      { name: "email", label: t("E-mail, téléphone ou identifiant Xiaomi") },
      { name: "password", label: t("Mot de passe"), secret: true },
      {
        name: "server",
        label: t(
          "Serveur de l'appli (de, i2, us, ru, sg, cn, tw, in) : vide pour tous les essayer"
        ),
        optional: true,
      },
      {
        name: "code",
        label: t("Code reçu par e-mail (s'il est demandé)"),
        optional: true,
      },
    ],
    off: t(
      "Désactivé : les appareils gardent le jeton déjà appris ; un appareil ajouté ensuite demande le sien."
    ),
  },

  weather: {
    title: t("Météo (Open-Meteo)"),
    icon: CloudSun,
    description: t(
      "Prévisions et vigilances de chaque installation, par Open-Meteo (données Météo-France) et MeteoAlarm. Sans compte : seules les coordonnées de la ville sont envoyées."
    ),
    steps: [],
    link: { url: "https://open-meteo.com", label: "open-meteo.com" },
    fields: [],
    off: t(
      "Désactivé : plus de météo ni de température extérieure ; les automatismes qui en dépendent attendent."
    ),
  },
  openweathermap: {
    title: "OpenWeather",
    icon: CloudSun,
    description: t(
      "Les prévisions d'OpenWeather pour le monde entier, comme source principale ou en relève. Seules les coordonnées de la ville sont envoyées."
    ),
    steps: [
      t("Créez un compte gratuit sur openweathermap.org."),
      t(
        "Dans « My API keys », copiez la clé ici. Une clé neuve peut mettre jusqu'à deux heures à s'activer."
      ),
      t(
        "Sans abonnement à One Call 3.0, Breezone lit les API gratuites (prévisions par tranches de 3 heures)."
      ),
    ],
    link: {
      url: "https://home.openweathermap.org/api_keys",
      label: "openweathermap.org",
    },
    fields: [{ name: "api_key", label: t("Clé d'API"), secret: true }],
    off: t("Désactivé : la météo vient des autres sources."),
  },
  forecast_solar: {
    title: "Forecast.Solar",
    icon: Sun,
    description: t(
      "La production solaire prévue selon la météo : maintenant, aujourd'hui, ce qui reste à produire et demain. Sans compte : seules la position de la ville et la description des panneaux sont envoyées."
    ),
    steps: [
      t(
        "Donnez la puissance crête des panneaux (en kWc, sur la facture de l'installateur), leur inclinaison et leur orientation."
      ),
      t(
        "La prévision est faite pour la ville de l'installation. Une clé d'API Forecast.Solar, facultative, donne des prévisions plus fines."
      ),
    ],
    link: { url: "https://forecast.solar", label: "forecast.solar" },
    fields: [
      {
        name: "kwp",
        label: t("Puissance crête (kWc)"),
        placeholder: "4,5",
      },
      {
        name: "declination",
        label: t("Inclinaison (°, 0 = à plat)"),
        placeholder: "30",
        optional: true,
      },
      {
        name: "azimuth",
        label: t("Orientation (°, 0 = sud, -90 = est, 90 = ouest)"),
        placeholder: "0",
        optional: true,
      },
      {
        name: "api_key",
        label: t("Clé d'API (facultative)"),
        secret: true,
        optional: true,
      },
    ],
    off: t(
      "Désactivé : plus de prévision de production ; les automatismes qui en dépendent attendent."
    ),
  },
}

/**
 * What an account is: the words written for those Breezone knows, else what the manifest of its
 * module says (a module installed from a library brings its own account and its form).
 */
export function kindOf(
  a: AccountView,
  modules: ModuleView[] | undefined
): Kind {
  const known = KINDS[a.kind]
  if (known?.fields.length) return known
  const m = modules?.find((x) => x.id === a.kind)?.manifest
  const fields = (m?.config ?? []).map((f) => ({
    name: f.name,
    label: f.label[lang()],
    secret: f.type === "password",
    optional: f.optional,
    help: f.help?.[lang()],
    choices: f.choices?.map((c) => ({
      value: c.value,
      label: c.label[lang()],
    })),
  }))
  if (known) return { ...known, fields }
  const title = m?.name[lang()] ?? a.kind
  return {
    title,
    icon: a.services?.some((x) => x.contract.startsWith("weather."))
      ? CloudSun
      : m?.provides?.traits?.some((x) => x.startsWith("media.catalog@"))
        ? Music
        : Puzzle,
    description:
      m?.description?.[lang()] ??
      t("Le compte que demande le module {name}.", { name: title }),
    steps: [],
    fields,
    off: t("Désactivé : le module ne s'en sert plus."),
  }
}

/** The page a module asks to open, in what it says. */
function linkIn(text: string): string | null {
  return /https:\/\/\S+/.exec(text)?.[0] ?? null
}

/** The modules of this server (for the accounts their manifests describe). */
function useKind(a: AccountView): Kind {
  const modules = useQuery({ queryKey: ["modules"], queryFn: api.modules })
  return kindOf(a, modules.data)
}

export function AccountBadge({ a }: { a: AccountView }) {
  const [label, tone] = !a.enabled
    ? [t("Désactivé"), "bg-muted-foreground"]
    : a.service
      ? a.state === "error"
        ? [t("En erreur"), "bg-destructive"]
        : [t("Actif"), "bg-success"]
      : !a.connected
        ? [t("Non connecté"), "bg-muted-foreground"]
        : a.state === "pending"
          ? [t("Code à saisir"), "bg-warning"]
          : a.state === "error" || a.state === "expired"
            ? [t("En erreur"), "bg-destructive"]
            : [t("Connecté"), "bg-success"]
  return (
    <Badge variant="outline" className="gap-1.5">
      <span className={cn("size-2 rounded-full", tone)} />
      {label}
    </Badge>
  )
}

/** What the account reaches, in a few words. */
function summary(a: AccountView): string | null {
  const c = a.config
  if (a.state === "pending" && c.link)
    return t("Saisissez le code {code} sur {site}", {
      code: c.link.code,
      site: c.link.url.replace(/^https?:\/\//, ""),
    })
  if (a.kind === "linky")
    return c.prm ? t("Compteur {prm}", { prm: c.prm }) : null
  if (a.kind === "ezviz" && c.email)
    return t("{email} : {n} appareil(s)", {
      email: c.email,
      n: c.devices?.length ?? 0,
    })
  if (a.kind === "deltadore" && c.email)
    return c.gateways?.length
      ? t("{email} : {n} passerelle(s)", {
          email: c.email,
          n: c.gateways.length,
        })
      : // Delta Dore does not always list them: each gateway asks for its own when added.
        t(
          "{email} : ajoutez la passerelle dans Modules par son adresse, mot de passe vide",
          { email: c.email }
        )
  if (
    (a.kind === "homeconnect" ||
      a.kind === "miele" ||
      a.kind === "vesync" ||
      a.kind === "ondilo" ||
      a.kind === "gardena" ||
      a.kind === "viessmann" ||
      a.kind === "ecoflow" ||
      a.kind === "tesla" ||
      a.kind === "hyundai_kia" ||
      a.kind === "renault" ||
      a.kind === "roomba" ||
      a.kind === "dreame" ||
      a.kind === "daikin_onecta" ||
      a.kind === "nest" ||
      a.kind === "switchbot" ||
      a.kind === "roborock" ||
      a.kind === "ecovacs") &&
    c.devices
  )
    return t("{n} appareil(s)", { n: c.devices.length })
  if (
    (a.kind === "meross_cloud" ||
      a.kind === "xiaomi_cloud" ||
      a.kind === "melcloud" ||
      a.kind === "melcloud_home" ||
      a.kind === "panasonic" ||
      a.kind === "sensibo" ||
      a.kind === "ring" ||
      a.kind === "blink" ||
      a.kind === "alexa" ||
      a.kind === "dyson_cloud") &&
    c.email
  )
    return t("{email} : {n} appareil(s)", {
      email: c.email,
      n: c.devices?.length ?? 0,
    })
  if (a.kind === "anker_cloud" && c.email)
    return t("{email} : {n} SolarBank", {
      email: c.email,
      n: c.solarbanks ?? 0,
    })
  if (a.kind === "netatmo" && c.homes)
    return c.homes
      .map((h) =>
        t("{name} : {rooms} pièces, {modules} modules", {
          name: h.name,
          rooms: h.rooms,
          modules: h.modules,
        })
      )
      .join(" · ")
  if (a.kind === "forecast_solar" && typeof c.kwp === "number")
    return t("{kwp} kWc · inclinaison {dec}° · orientation {az}°", {
      kwp: c.kwp,
      dec: c.declination ?? 30,
      az: c.azimuth ?? 0,
    })
  // An account a module describes by its manifest.
  if (c.devices) return t("{n} appareil(s)", { n: c.devices.length })
  if (c.name) return c.name
  return c.client_id ? t("Application {id}", { id: c.client_id }) : null
}

/**
 * An account linked as a TV is (Plex): the code to type on the service's site, big, and the
 * account checked every few seconds until it was typed.
 */
function LinkCode({
  a,
  link,
  name,
  onLinked,
}: {
  a: AccountView
  link: { url: string; code: string }
  name: string
  onLinked?: () => void
}) {
  const done = useDone()
  useEffect(() => {
    const timer = window.setInterval(() => {
      api
        .testAccount(a.kind)
        .then((v) => {
          done(v)
          if (v.state !== "ok") return
          toast.success(t("Compte {name} relié", { name }))
          onLinked?.()
        })
        .catch(() => {})
    }, 4000)
    return () => window.clearInterval(timer)
    // One check at a time, as long as the code is shown.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [a.kind, link.code])
  return (
    <div className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-4 text-sm">
      <ol className="grid list-decimal gap-1 pl-5 text-muted-foreground">
        <li>
          {t("Connectez-vous à votre compte sur")}{" "}
          <a
            href={link.url}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1 font-medium text-primary hover:underline"
          >
            {link.url.replace(/^https?:\/\//, "")}{" "}
            <ExternalLink className="size-3.5" />
          </a>
        </li>
        <li>{t("Saisissez ce code :")}</li>
      </ol>
      <div className="text-center font-mono text-3xl font-semibold tracking-[0.3em]">
        {link.code}
      </div>
      <p className="flex items-center gap-2 text-muted-foreground">
        <Loader2 className="size-4 animate-spin" />
        {t("Breezone attend la saisie du code…")}
      </p>
    </div>
  )
}

function useDone() {
  const qc = useQueryClient()
  return (v?: AccountView) => {
    // Its source comes and goes with it: its devices too.
    for (const key of ["accounts", "linky", "sources", "devices", "ui-pages"])
      qc.invalidateQueries({ queryKey: [key] })
    if (v)
      qc.setQueryData<AccountView[]>(["accounts"], (list) =>
        list?.map((x) => (x.kind === v.kind ? v : x))
      )
  }
}

/** Switching an account or a service on and off, from its card or its page. */
export function useEnable(a: AccountView) {
  const qc = useQueryClient()
  const done = useDone()
  const enable = useMutation({
    mutationFn: (on: boolean) => api.setAccountEnabled(a.kind, on),
    onSuccess: (v) => {
      done(v)
      qc.invalidateQueries({ queryKey: ["weather"] })
      qc.invalidateQueries({ queryKey: ["cloud"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return { enable, enabled: enable.isPending ? enable.variables : a.enabled }
}

/** Connecting an account or a service, then its state and its settings. */
export function AccountDetail({
  a,
  enabled,
  removable = true,
  onConnected,
}: {
  a: AccountView
  enabled: boolean
  /** False where the module that holds it is removed as a whole. */
  removable?: boolean
  /** It has just been connected. */
  onConnected?: () => void
}) {
  const kind = useKind(a)
  const [editing, setEditing] = useState(!a.connected)
  const [values, setValues] = useState<Record<string, string>>({})
  const [removing, setRemoving] = useState(false)
  const done = useDone()
  const connect = useMutation({
    mutationFn: () => {
      const first = kind.fields.flatMap((f) =>
        f.choices?.length ? [[f.name, String(f.choices[0].value)]] : []
      )
      return api.connectAccount(a.kind, {
        ...Object.fromEntries(first),
        ...values,
      })
    },
    onSuccess: (v) => {
      // Still to link on the service's site: its code is shown instead.
      const linked = v.state !== "pending"
      if (linked)
        toast.success(t("Compte {name} connecté", { name: kind.title }))
      setEditing(false)
      setValues({})
      done(v)
      if (linked) onConnected?.()
    },
    onError: (e) => {
      // A link to open stays in the form: a message that goes away cannot be followed.
      if (!linkIn(errorText(e))) toast.error(errorText(e))
    },
  })
  const asked = connect.error ? errorText(connect.error) : null
  const toOpen = asked ? linkIn(asked) : null
  const test = useMutation({
    mutationFn: () => api.testAccount(a.kind),
    onSuccess: (v) => {
      if (v.state === "ok") toast.success(t("Le compte répond"))
      else toast.error(v.last_error ?? t("Le compte ne répond pas"))
      done(v)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const remove = useMutation({
    mutationFn: () => api.deleteAccount(a.kind),
    onSuccess: () => {
      toast.success(t("Compte {name} retiré", { name: kind.title }))
      setEditing(true)
      done()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const filled = kind.fields.every(
    (f) => f.optional || f.choices?.length || values[f.name]?.trim()
  )
  const what = summary(a)
  const authorize = kind.authorize?.(values)
  const link = a.state === "pending" ? a.config.link : null
  return (
    <div className="grid gap-4">
      {!enabled && <p className="text-sm text-muted-foreground">{kind.off}</p>}
      {link && enabled && !editing && (
        <LinkCode a={a} link={link} name={kind.title} onLinked={onConnected} />
      )}
      {a.connected && enabled && !link && (
        <div className="grid gap-1 text-sm">
          {what && <span>{what}</span>}
          <span className="text-muted-foreground">
            {a.last_ok
              ? t("A fonctionné {when}", { when: relativeTime(a.last_ok) })
              : t("Pas encore utilisé")}
          </span>
          {a.state === "error" && a.last_error && (
            <span className="text-destructive">{a.last_error}</span>
          )}
        </div>
      )}
      {a.service ? (
        enabled && (
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="outline"
              onClick={() => test.mutate()}
              disabled={test.isPending}
            >
              <RefreshCw className={test.isPending ? "animate-spin" : ""} />
              {t("Tester")}
            </Button>
            {kind.link && (
              <a
                href={kind.link.url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-1 text-sm font-medium text-primary hover:underline"
              >
                {kind.link.label} <ExternalLink className="size-3.5" />
              </a>
            )}
          </div>
        )
      ) : editing ? (
        <form
          className="grid gap-3"
          onSubmit={(e) => {
            e.preventDefault()
            if (filled) connect.mutate()
          }}
        >
          <ol className="grid list-decimal gap-1 pl-5 text-sm text-muted-foreground">
            {kind.steps.map((s) => (
              <li key={s}>{s}</li>
            ))}
          </ol>
          {kind.link && (
            <a
              href={kind.link.url}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex items-center gap-1 text-sm font-medium text-primary hover:underline"
            >
              {kind.link.label} <ExternalLink className="size-3.5" />
            </a>
          )}
          <div className="grid gap-3 sm:grid-cols-2">
            {kind.fields.map((f) => (
              <div key={f.name} className="grid gap-1.5">
                <Label htmlFor={`${a.kind}-${f.name}`}>{f.label}</Label>
                {f.choices?.length ? (
                  <ChoiceField
                    id={`${a.kind}-${f.name}`}
                    choices={f.choices}
                    value={values[f.name] ?? ""}
                    onChange={(v) => setValues({ ...values, [f.name]: v })}
                  />
                ) : (
                  <Input
                    id={`${a.kind}-${f.name}`}
                    type={f.secret ? "password" : "text"}
                    autoComplete="off"
                    placeholder={f.placeholder}
                    value={values[f.name] ?? ""}
                    onChange={(e) =>
                      setValues({ ...values, [f.name]: e.target.value })
                    }
                  />
                )}
              </div>
            ))}
          </div>
          {kind.fields
            .filter((f) => f.help)
            .map((f) => (
              <p key={f.name} className="text-xs text-muted-foreground">
                {f.help}
              </p>
            ))}
          {asked && toOpen && (
            <p className="text-sm">
              {asked.slice(0, asked.indexOf(toOpen))}
              <a
                href={toOpen}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-1 font-medium text-primary hover:underline"
              >
                {t("ce lien")} <ExternalLink className="size-3.5" />
              </a>
              {asked.slice(asked.indexOf(toOpen) + toOpen.length)}
            </p>
          )}
          {authorize && (
            <a
              href={authorize}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex items-center gap-1 text-sm font-medium text-primary hover:underline"
            >
              {t("Autoriser Breezone auprès de {name}", { name: kind.title })}{" "}
              <ExternalLink className="size-3.5" />
            </a>
          )}
          <div className="flex flex-wrap gap-2">
            <Button type="submit" disabled={!filled || connect.isPending}>
              {connect.isPending && <Loader2 className="animate-spin" />}
              {t("Connecter")}
            </Button>
            {a.connected && (
              <Button
                type="button"
                variant="ghost"
                onClick={() => setEditing(false)}
              >
                {t("Annuler")}
              </Button>
            )}
          </div>
        </form>
      ) : (
        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            onClick={() => test.mutate()}
            disabled={test.isPending}
          >
            <RefreshCw className={test.isPending ? "animate-spin" : ""} />
            {t("Tester")}
          </Button>
          <Button variant="outline" onClick={() => setEditing(true)}>
            {t("Changer les identifiants")}
          </Button>
          {removable && (
            <Button
              variant="ghost"
              className="text-destructive"
              onClick={() => setRemoving(true)}
            >
              <Trash2 /> {t("Retirer")}
            </Button>
          )}
        </div>
      )}
      {a.kind === "linky" && a.connected && enabled && <LinkyTools />}
      {enabled &&
        a.services?.map((x) => (
          <ServiceRank key={x.contract} a={a} service={x} />
        ))}
      <ConfirmDialog
        open={removing}
        title={t("Retirer le compte {name} ?", { name: kind.title })}
        description={t(
          "Breezone oublie ses identifiants. Ce qu'il a déjà lu reste ; ce qui en dépend s'arrête."
        )}
        onConfirm={() => {
          setRemoving(false)
          remove.mutate()
        }}
        onCancel={() => setRemoving(false)}
      />
    </div>
  )
}

const day = (d: string) =>
  new Date(`${d}T12:00:00`).toLocaleDateString(lang(), {
    day: "numeric",
    month: "short",
    year: "numeric",
  })

/** For a contract other modules answer too (the forecast): the main source, or in relief. */
function ServiceRank({
  a,
  service,
}: {
  a: AccountView
  service: NonNullable<AccountView["services"]>[number]
}) {
  const done = useDone()
  const qc = useQueryClient()
  const rank = useMutation({
    mutationFn: (primary: boolean) =>
      api.setAccountPrimary(a.kind, service.contract, primary),
    onSuccess: () => {
      // Another service changed rank too.
      qc.invalidateQueries({ queryKey: ["accounts"] })
      qc.invalidateQueries({ queryKey: ["weather"] })
      done()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const primary = rank.isPending ? rank.variables : service.primary
  const id = `${a.kind}-${service.contract}-rank`
  return (
    <div className="grid gap-1.5 border-t pt-4">
      <Label htmlFor={id}>{service.label[lang()]}</Label>
      <Select
        value={primary ? "primary" : "backup"}
        onValueChange={(v) => rank.mutate(v === "primary")}
      >
        <SelectTrigger id={id} className="w-full sm:w-96">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="primary">{t("Source principale")}</SelectItem>
          <SelectItem value="backup">
            {t("En relève (quand la principale ne répond pas)")}
          </SelectItem>
        </SelectContent>
      </Select>
      <p className="text-xs text-muted-foreground">
        {t(
          "Une seule source principale : en choisir une autre fait passer celle-ci en relève. Les sources en relève ne sont interrogées que si la principale ne répond pas."
        )}
      </p>
    </div>
  )
}

/** An account in the page of the module it goes with: its state, its switch, its credentials. */
export function AccountCard({
  a,
  title,
  description,
  removable,
}: {
  a: AccountView
  title: string
  description?: string
  removable?: boolean
}) {
  const { enable, enabled } = useEnable(a)
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3">
        <CardTitle>{title}</CardTitle>
        <div className="flex items-center gap-3">
          <AccountBadge a={a} />
          {/* A service that asks nothing is removed, not switched off. */}
          {a.connected && !a.service && (
            <Switch
              checked={enabled}
              disabled={enable.isPending}
              onCheckedChange={(on) => enable.mutate(on)}
              aria-label={t("Activer {name}", { name: title })}
            />
          )}
        </div>
      </CardHeader>
      <CardContent className="grid gap-4">
        {description && (
          <p className="text-sm text-muted-foreground">{description}</p>
        )}
        <AccountDetail
          key={`${a.kind}-${a.connected}`}
          a={a}
          enabled={enabled}
          removable={removable}
        />
      </CardContent>
    </Card>
  )
}

/** Reading Enedis again now, and adding the past from a file of the Enedis customer area. */
const LINKY_ROLE = {
  grid: t("Réseau (général)"),
  grid_backup: t("Réseau, en relève (comble les jours manquants)"),
  none: t("Non compté (seulement le bloc Linky)"),
}

function LinkyTools() {
  const done = useDone()
  const qc = useQueryClient()
  const file = useRef<HTMLInputElement>(null)
  const view = useQuery({
    queryKey: ["linky", 30],
    queryFn: () => api.linky(30),
  })
  const role = useMutation({
    mutationFn: (r: keyof typeof LINKY_ROLE) => api.setLinkyRole(r),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["linky"] })
      qc.invalidateQueries({ queryKey: ["energy-live"] })
      qc.invalidateQueries({ queryKey: ["energy-days"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const [forgetting, setForgetting] = useState(false)
  const read = useMutation({
    mutationFn: (all: boolean) => api.linkyRead(all),
    onSuccess: (v) => {
      toast.success(t("{n} jours relus chez Enedis", { n: v.days }))
      done()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const upload = useMutation({
    mutationFn: (f: File) => api.linkyImport(f),
    onSuccess: (v) => {
      toast.success(
        v.from && v.until
          ? t("Fichier importé : {n} demi-heures du {from} au {until}", {
              n: v.half_hours,
              from: day(v.from),
              until: day(v.until),
            })
          : t("Fichier importé : rien de nouveau")
      )
      done()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const current = role.isPending ? role.variables : view.data?.role
  return (
    <div className="grid gap-2 border-t pt-4">
      <div className="grid gap-1.5">
        <Label htmlFor="linky-role">{t("Sur la page Énergie")}</Label>
        <Select
          value={current ?? ""}
          onValueChange={(v) => role.mutate(v as keyof typeof LINKY_ROLE)}
        >
          <SelectTrigger id="linky-role" className="w-full sm:w-96">
            <SelectValue placeholder="…" />
          </SelectTrigger>
          <SelectContent>
            {(Object.keys(LINKY_ROLE) as (keyof typeof LINKY_ROLE)[]).map(
              (r) => (
                <SelectItem key={r} value={r}>
                  {LINKY_ROLE[r]}
                </SelectItem>
              )
            )}
          </SelectContent>
        </Select>
        <p className="text-xs text-muted-foreground">
          {t(
            "« Réseau (général) » : Linky fait foi pour la maison, sans direct ; un compteur local mis en « Réseau (général) » le fait passer en relève. « En relève » : il comble les jours où le compteur local n'a rien."
          )}
        </p>
      </div>
      <p className="text-sm text-muted-foreground">
        {t(
          "Enedis publie la veille chaque matin : Breezone la lit vers 6 h 30, puis de nouveau si elle tarde. Pour remonter plus loin qu'un an, importez l'export CSV de votre espace client Enedis (courbe de charge ou consommation par jour)."
        )}
      </p>
      <div className="flex flex-wrap gap-2">
        <Button
          variant="outline"
          onClick={() => read.mutate(false)}
          disabled={read.isPending}
        >
          <RefreshCw
            className={
              read.isPending && read.variables === false ? "animate-spin" : ""
            }
          />
          {t("Relire les derniers jours")}
        </Button>
        <Button
          variant="outline"
          onClick={() => setForgetting(true)}
          disabled={read.isPending}
        >
          {read.isPending && read.variables && (
            <Loader2 className="animate-spin" />
          )}
          {t("Tout relire")}
        </Button>
        <Button
          variant="outline"
          onClick={() => file.current?.click()}
          disabled={upload.isPending}
        >
          {upload.isPending ? <Loader2 className="animate-spin" /> : <FileUp />}
          {t("Importer un fichier Enedis")}
        </Button>
        <input
          ref={file}
          type="file"
          accept=".csv,text/csv"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0]
            e.target.value = ""
            if (f) upload.mutate(f)
          }}
        />
      </div>
      <ConfirmDialog
        open={forgetting}
        title={t("Tout relire chez Enedis ?")}
        description={t(
          "Breezone oublie les relevés Linky qu'il a gardés, y compris ceux des fichiers importés, puis relit la dernière année. Ils restent tant qu'Enedis n'a pas répondu."
        )}
        onConfirm={() => {
          setForgetting(false)
          read.mutate(true)
        }}
        onCancel={() => setForgetting(false)}
      />
    </div>
  )
}
