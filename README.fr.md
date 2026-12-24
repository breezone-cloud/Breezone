<div align="center">

<img src="site/assets/logo.svg" width="80" alt="">

# Breezone

**Toute la maison dans une seule application, sur votre propre serveur.**

[Site](https://breezone.cloud) · [Android](https://play.google.com/store/apps/details?id=com.breezone.app) · [iOS](https://apps.apple.com/app/id6837482814) · [Appareils pris en charge](docs/brands/README.fr.md) · [English](README.md)

![CI](https://github.com/breezone-cloud/breezone/actions/workflows/ci.yml/badge.svg)
![Licence : Apache 2.0](https://img.shields.io/badge/licence-Apache%202.0-blue)

<img src="docs/images/hero-fr.webp" alt="Une maison en coupe avec son portail, sa piscine, sa serrure, sa sonnette, sa climatisation, ses lumières de couleur, sa télé, ses enceintes, ses volets, ses panneaux solaires, sa batterie, ses caméras, son arrosage, son aspirateur robot, son purificateur et sa borne de recharge, reliés à un tout petit serveur Breezone posé sur un meuble ; à côté, l'application web et l'application mobile">

</div>

## Sommaire

- [Pourquoi Breezone](#pourquoi-breezone)
- [Captures d'écran](#captures-décran)
- [Essayer la démo](#essayer-la-démo)
- [Installer](#installer)
- [Appareils pris en charge](#appareils-pris-en-charge)
- [Ce qu'on peut en faire](#ce-quon-peut-en-faire)
- [Sous le capot](#sous-le-capot)
- [Contribuer](#contribuer)
- [Licence](#licence)

## Pourquoi Breezone

La climatisation dans une application, les lumières dans une autre, les panneaux solaires dans une
troisième. Chacune a son compte et sa façon de dessiner un interrupteur. Breezone les réunit, et **une
lampe reste une lampe, quel que soit son fabricant** : la même page et les mêmes réglages, sur le web et
sur le téléphone.

![Les appareils et le serveur Breezone sont dans la maison ; l'application web, les téléphones, les notifications et vos autres maisons s'y connectent](docs/images/architecture-fr.webp)

| | |
| --- | --- |
| **Une seule interface** | Pas de tableau de bord à construire. Vous ajoutez un appareil, sa page est là, déjà mise en forme. Pas de YAML. |
| **Ce qu'on attend d'un service cloud** | Une application web, des applications Android et iOS, des notifications, plusieurs maisons, un compte pour chaque membre de la famille. |
| **Sur votre machine** | Un NAS, un mini PC ou un Raspberry Pi. Votre historique y reste, et les appareils sont pilotés par le réseau local dès qu'ils le permettent. |
| **Fait pour durer** | Gratuit et open source. Les fonctions que vous utilisez aujourd'hui ne passeront pas derrière un abonnement. |

Ce dernier point est à l'origine du projet. En 2026, des fonctions jusque-là gratuites de l'application
Airzone [sont devenues payantes](https://next.ink/265416/airzone-withings-quand-des-fonctions-connectees-gratuites-deviennent-payantes/),
alors que le matériel a une API locale documentée. Au départ, Breezone remplaçait cette seule
application.

L'objectif est maintenant d'en faire une des références de la domotique à la maison. Sans chercher à tout
prendre en charge : d'abord les appareils qu'on trouve dans la plupart des foyers.

## Captures d'écran

| | |
| :---: | :---: |
| ![Page Énergie](docs/images/web/fr/energy.webp) | ![Page Confort thermique](docs/images/web/fr/climate.webp) |
| **Énergie** : d'où vient le courant, où il part | **Confort thermique** : chaque pièce, sa consigne |
| ![Page Lumières](docs/images/web/fr/lights.webp) | ![Page Ouvertures](docs/images/web/fr/shutters.webp) |
| **Lumières** : intensité, blancs, couleurs, scènes | **Volets** : un par un, par pièce ou tous ensemble |
| ![Page Solaire](docs/images/web/fr/solar.webp) | ![Page Ventilation](docs/images/web/fr/ventilation.webp) |
| **Solaire** : aujourd'hui, les 30 derniers jours, la prévision de demain | **Ventilation** : débit d'air, humidité et CO₂ |

<p align="center">
  <img src="docs/images/mobile/fr/1-home.jpg" width="23%" alt="Application mobile : la maison">
  <img src="docs/images/mobile/fr/2-energy.jpg" width="23%" alt="Application mobile : l'énergie">
  <img src="docs/images/mobile/fr/3-zone.jpg" width="23%" alt="Application mobile : la température d'une pièce">
  <img src="docs/images/mobile/fr/4-lights.jpg" width="23%" alt="Application mobile : les lumières">
</p>

## Essayer la démo

**Sur le téléphone**, installez l'application et touchez « Essayer la démo » sur le premier écran. Une
maison simulée s'ouvre, sans serveur.

**Sur un ordinateur**, avec Git et Docker :

```bash
git clone https://github.com/breezone-cloud/breezone.git
cd breezone
./scripts/run-local.sh --demo
```

La première construction prend plusieurs minutes. Ouvrez ensuite `http://localhost:8427` : une
climatisation Airzone simulée vous attend. Si Breezone tourne déjà sur cet ordinateur, le script le
remplace.

## Installer

Avec Docker, sur un ordinateur qui reste allumé : un NAS, un mini-PC, un Raspberry Pi, un Mac ou un PC
Windows.

Sous Linux ou sur un NAS :

```bash
docker run -d --name breezone --restart unless-stopped --network host \
  -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/breezone-cloud/breezone:latest
```

Sur Mac ou Windows, avec Docker Desktop (remplacez `192.168.1.0/24` par votre réseau) :

```bash
docker run -d --name breezone --restart unless-stopped -p 8427:8427 -e BREEZONE_SCAN_SUBNET=192.168.1.0/24 -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/breezone-cloud/breezone:latest
```

Dans ce cas, quelques appareils ne sont pas trouvés tout seuls et s'ajoutent par leur adresse
([pourquoi](docs/installation/docker.fr.md#4-réseau)).

Ouvrez `http://<votre-serveur>:8427`, créez votre compte et laissez Breezone chercher sur votre réseau.
Donnez ensuite la même adresse à l'application mobile.

Pas à pas : [Docker](docs/installation/docker.fr.md) ·
[Synology](docs/installation/synology.md) ·
[Proxmox](docs/installation/proxmox.fr.md) ·
[Linux sans Docker](docs/installation/linux.fr.md) ·
[accès depuis l'extérieur, mises à jour, sauvegarde, réglages](docs/installation/README.fr.md)

## Appareils pris en charge

<a id="matter-alpha"></a>

Airzone, Philips Hue, Shelly, Sonos, VELUX, Hoymiles, V2C et bien d'autres. La
**[liste par marque](docs/brands/README.fr.md)** dit ce qui a été essayé sur le vrai matériel, ce qui
devrait marcher et ce qui arrive.

Il manque un appareil courant ? [Ouvrez une issue](https://github.com/breezone-cloud/breezone/issues).

## Ce qu'on peut en faire

- **Automatiser** : « quand le dernier part, tout éteindre », « charger la voiture sur le surplus
  solaire ».
- **Préparer des scènes et des minuteries** : le salon s'éteint maintenant, les chambres dans deux heures.
- **Revenir en arrière** : l'historique de chaque appareil, et le journal en direct de ce qui s'est passé
  et pourquoi.
- **Partager** : chacun ne voit que ce que vous lui donnez, à consulter ou à piloter. Un téléphone perdu
  se déconnecte depuis le web.
- **Relier des maisons** : la vôtre, celle de vos parents, la maison de vacances. Chacune garde son
  serveur ([guide](docs/federation.md)).

## Sous le capot

Le serveur est écrit en Rust et range tout dans SQLite. Les appareils sont pris en charge par des modules
WebAssembly, qui se mettent à jour sans toucher au reste.

| Dossier | |
| --- | --- |
| [`server/`](server) | Serveur Rust : API, automatisations, historique, comptes |
| [`modules/`](modules/README.md) | Modules des appareils, et comment en écrire un |
| [`web/`](web) | Application web en React |
| [`mobile/`](mobile) | Application Android et iOS, en Compose Multiplatform |
| [`docs/API.md`](docs/API.md) | Référence de l'API |

## Contribuer

Essayez-le chez vous et dites-nous ce qui coince : un retour sur du vrai matériel est précieux. Pour le
code, commencez par [CONTRIBUTING.md](CONTRIBUTING.md) ; pour un problème de sécurité,
[SECURITY.md](SECURITY.md).

Si Breezone vous plaît, une étoile aide d'autres personnes à le trouver.

## Licence

[Apache 2.0](LICENSE.md). Copyright 2026 The Breezone authors.

Breezone est indépendant : il n'est ni affilié aux fabricants des appareils qu'il pilote, ni approuvé ou
soutenu par eux. Leurs noms et marques leur appartiennent et ne sont cités que pour indiquer la
compatibilité.
