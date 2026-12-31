<div align="center">

<img src="site/assets/logo.svg" width="80" alt="">

# Breezone

**Your whole home in one app, running on your own server.**

[Website](https://breezone.cloud) · [Android](https://play.google.com/store/apps/details?id=com.breezone.app) · [iOS](https://apps.apple.com/app/id6837482814) · [Supported devices](https://breezone.cloud/integrations.html?lang=en) · [Français](README.fr.md)

![CI](https://github.com/breezone-cloud/breezone/actions/workflows/ci.yml/badge.svg)
![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue)

<img src="docs/images/hero-en.webp" alt="A cutaway home with its gate, pool, lock, doorbell, heating, colour lights, TV, speakers, shutters, solar panels, battery, cameras, watering, robot vacuum, air purifier and car charger, all linked to a tiny Breezone server on a sideboard; beside it, the web app and the phone app">

</div>

## Contents

- [Why Breezone](#why-breezone)
- [Screenshots](#screenshots)
- [Try the demo](#try-the-demo)
- [Install](#install)
- [Supported devices](#supported-devices)
- [3D home](#3d-home)
- [Under the hood](#under-the-hood)
- [Contributing](#contributing)
- [License](#license)

## Why Breezone

Air conditioning in one app, lights in another, solar panels in a third. Each has its own account and
its own idea of what a switch looks like. Breezone puts them side by side, and **a lamp is a lamp,
whoever made it**: same page, same controls, on the web and on the phone.

![The devices and the Breezone server are in the home; the web app, the phones, the notifications and your other homes connect to it](docs/images/architecture-en.webp)

| | |
| --- | --- |
| **One interface** | You don't build a dashboard. Add a device and its page is there, already laid out. No YAML. |
| **What you expect from a cloud service** | A web app, Android and iOS apps, notifications, several homes, an account for each member of the family. |
| **On your own machine** | A NAS, a mini PC or a Raspberry Pi. Your history stays there, and devices are driven over the local network whenever they allow it. |
| **Made to last** | Free and open source. The features you use today won't move behind a subscription. |

That last point is how the project began. In 2026, features of the Airzone app that had been free
[became paid](https://next.ink/265416/airzone-withings-quand-des-fonctions-connectees-gratuites-deviennent-payantes/)
(article in French), although the hardware has a documented local API. Breezone started as a
replacement for that one app.

The aim now is for Breezone to become one of the references in home automation. Not by supporting
everything: the devices found in most homes come first.

## Screenshots

| | |
| :---: | :---: |
| ![Energy page](docs/images/web/en/energy.webp) | ![Heating and cooling page](docs/images/web/en/climate.webp) |
| **Energy**: where the power comes from, where it goes | **Heating & cooling**: every room, its setpoint |
| ![Lights page](docs/images/web/en/lights.webp) | ![Shutters page](docs/images/web/en/shutters.webp) |
| **Lights**: brightness, whites, colours, scenes | **Shutters**: one by one, by room or all at once |
| ![Solar page](docs/images/web/en/solar.webp) | ![Ventilation page](docs/images/web/en/ventilation.webp) |
| **Solar**: today, the last 30 days, tomorrow's forecast | **Ventilation**: air flow, humidity and CO₂ |

<p align="center">
  <img src="docs/images/mobile/en/1-home.jpg" width="23%" alt="Mobile app: the home">
  <img src="docs/images/mobile/en/2-energy.jpg" width="23%" alt="Mobile app: energy">
  <img src="docs/images/mobile/en/3-zone.jpg" width="23%" alt="Mobile app: a room's temperature">
  <img src="docs/images/mobile/en/4-lights.jpg" width="23%" alt="Mobile app: lights">
</p>

## Try the demo

**In your browser**, open <https://breezone.cloud/demo/>: a simulated home, with nothing to install. What you
change lasts until the page is reloaded.

**On your phone**, install the app and tap "Try the demo" on the first screen. You get a simulated home,
without a server.

**On your computer**, with Git and Docker:

```bash
git clone https://github.com/breezone-cloud/breezone.git
cd breezone
./scripts/run-local.sh --demo
```

The first build takes several minutes. Then open `http://localhost:8427`: a simulated Airzone system is
waiting. If Breezone already runs on this computer, the script replaces it.

## Install

With Docker, on a computer that stays on: a NAS, a mini PC, a Raspberry Pi, a Mac or a Windows PC.

On Linux or a NAS:

```bash
docker run -d --name breezone --restart unless-stopped --network host \
  -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/breezone-cloud/breezone:latest
```

On a Mac or Windows, with Docker Desktop (replace `192.168.1.0/24` with your own network):

```bash
docker run -d --name breezone --restart unless-stopped -p 8427:8427 -e BREEZONE_SCAN_SUBNET=192.168.1.0/24 -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/breezone-cloud/breezone:latest
```

There, a few devices are not found by themselves and are added by their address
([why](docs/installation/docker.md#4-network)).

Open `http://<your-server>:8427`, create your account, and let Breezone search your network. Then give
the same address to the mobile app.

Step by step: [Docker](docs/installation/docker.md) ·
[Synology](docs/installation/synology.md) (in French) ·
[Proxmox](docs/installation/proxmox.md) ·
[Linux without Docker](docs/installation/linux.md) ·
[Mac](docs/installation/mac.md) ·
[access from outside, updates, backup, settings](docs/installation/README.md)

## Supported devices

<a id="matter-alpha"></a>

Airzone, Philips Hue, Shelly, Sonos, VELUX, Hoymiles, V2C and many others:
**[see all the integrations](https://breezone.cloud/integrations.html?lang=en)** on the website.

## 3D home

See your home in 3D with the state of its devices. Draw the plan, have it traced from a photo, or import a model
made with SketchUp, Blender or other software.

**[What a 3D model needs to import well](docs/3d-home.md)** ([in French](docs/3d-home.fr.md)): groups, floors,
walls, names of the rooms, export formats and common problems.

## Under the hood

The server is written in Rust and stores everything in SQLite. Device support comes as WebAssembly
modules, which can be updated without touching the rest.

| Folder | |
| --- | --- |
| [`server/`](server) | Rust server: API, automations, history, accounts |
| [`modules/`](modules/README.md) | Device modules, and how to write one |
| [`web/`](web) | React web app |
| [`mobile/`](mobile) | Android and iOS app, in Compose Multiplatform |
| [`docs/API.md`](docs/API.md) | API reference (in French) |

## Contributing

Try it at home and tell us what broke: a report from real hardware is worth a lot here.

A device or a feature is missing, something does not work? [Open an issue](https://github.com/breezone-cloud/breezone/issues):
every request, for an addition or a fix, goes through GitHub. The work planned for the next versions is not
tracked there for now, so you will not find it among the issues.

For code, start with [CONTRIBUTING.md](CONTRIBUTING.md); for a security problem, follow
[SECURITY.md](SECURITY.md) instead of opening an issue.

If you like Breezone, a star helps others find it.

## License

[Apache 2.0](LICENSE.md). Copyright 2026 The Breezone authors.

Breezone is independent: it is not affiliated with, endorsed or supported by the manufacturers it works
with. Their names and trademarks belong to them and are used only to describe compatibility.
