# Moving in from another home automation box

*[Version française](migration.fr.md)*

Breezone takes over a home already set up in **Home Assistant**: its rooms, its devices with their
names, the access to its integrations, its scenes and its simple automations. Everything comes from a
backup of Home Assistant that you send to your Breezone server. Gladys, Jeedom and Homey will come
later.

Two things to know first:

- **The former box is neither contacted nor changed.** Both run side by side while you check
  everything. Only the radio networks (Zigbee, Z-Wave) cannot be shared, see
  [below](#zigbee-z-wave-matter).
- **Nothing is replaced in Breezone.** What arrives is added; a device it already drives is not added
  twice. So you can run the import again.

## Contents

- [What is taken over](#what-is-taken-over)
- [Before you start](#before-you-start)
- [1. Download the backup](#1-download-the-backup)
- [2. Send it to Breezone](#2-send-it-to-breezone)
- [3. Read the report](#3-read-the-report)
- [4. Choose what to import](#4-choose-what-to-import)
- [5. Finish what is left to do](#5-finish-what-is-left-to-do)
- [6. Check, then stop the former box](#6-check-then-stop-the-former-box)
- [Zigbee, Z-Wave, Matter](#zigbee-z-wave-matter)
- [Troubleshooting](#troubleshooting)

## What is taken over

| In Home Assistant | In Breezone |
| --- | --- |
| Areas and floors | Rooms; the floor can be put before their name (“Upstairs · Bedroom”). A room of the same name is merged |
| Integrations | Modules, installed if needed, with their address and their access when these can be taken over |
| Devices | The same ones, in their room, with the name you gave them |
| Scenes | [Routines](../README.md#features) |
| Simple automations: an hour, the sun, the state of a device, then actions on devices | Automations, **disabled** until you have checked them |
| Templates (Jinja), blueprints, branches (`choose`, `if`) | Not taken over: listed with the reason |
| History, dashboards, add-ons | Not taken over |

## Before you start

- Breezone is [installed](installation/README.md), on the same network as your devices, and you are an
  administrator.
- You can open Home Assistant with an administrator account.
- Use a computer: a backup is often several hundred MB.
- Open Breezone by its **local address** (`http://192.168.1.20:8427`): a tunnel or a reverse proxy
  often limits the size of the files sent.

## 1. Download the backup

In Home Assistant, open **Settings › System › Backups**.

![Backups page of Home Assistant: the last backup, the encryption key and the “Backup now” button](images/migration/en/box-backups.webp)

1. Click **Backup now**. In a manual backup, keep at least the **Home Assistant settings**; Breezone
   has no use for the history, and leaving it out makes a smaller file.
2. In the **Encryption key** part of the same page, **Show** gives the key: copy it, the next step asks
   for it. It is also in the emergency kit.
3. **Show all backups**, then the **⋮** menu of yours and **Download**.

![Menu of a backup: Download](images/migration/en/box-download.webp)

Keep the `.tar` file as it is, without unpacking it.

> This file holds the passwords and tokens of your home. Send it to nobody, and delete it from your
> computer once the import is over.

## 2. Send it to Breezone

The assistant opens in two ways: at the first start, at the step **Your former box**, or later in
**Settings › Breezone › Import from another home automation box**.

![Import card in Settings › Breezone](images/migration/en/0-settings.webp)

Choose **Home Assistant**.

![Step 1: choose your box](images/migration/en/1-source.webp)

Drop the file, paste the **encryption key** if the backup is encrypted (leave the field empty
otherwise), then **Analyse**. If a key is missing or is not the right one, Breezone says so.

![Step 2: the backup and its key](images/migration/en/2-backup.webp)

The backup is read as it is sent and is not kept. Only the access of the integrations you import stays.

## 3. Read the report

Nothing is imported yet: the report says what Breezone can take over.

![Step 3: the report, integration by integration](images/migration/en/3-report.webp)

| What each integration says | What it means |
| --- | --- |
| **Taken over** | Its address and access are taken over, you have nothing to do |
| **Module to install** | The same; Breezone installs the module during the import |
| **To reconnect** | Its account is to be connected again (Netatmo…), or the device paired again (a TV…) |
| **To add** | Its address cannot be taken over: you will add it from the modules |
| **Not supported** | Breezone has no module for it yet |

**An integration is missing?** “Request these integrations” writes an e-mail with the brands and the
models, the versions of Breezone and its modules, and a few numbers (rooms, devices, automations),
without any room name, address or credentials. You read it and send it yourself. The most
requested come first.

![The message ready to ask for an integration](images/migration/en/3-request.webp)

## 4. Choose what to import

Everything is ticked, except what needs something from you. Untick what you do not want, and choose
whether the floor goes before the name of the room.

![Step 4: rooms, integrations, scenes and automations to tick](images/migration/en/4-choice.webp)

Start the import. It goes on on the server even if you close the page.

## 5. Finish what is left to do

![Step 5: the home has arrived, and the list of what is left to do](images/migration/en/5-left.webp)

Each line has its button. Tick them off as you go: the list stays in **Settings › Breezone › See what is
left to do**.

- **Reconnect, pair, add**: opens the modules. A cloud account or a pairing does not carry over from
  one box to another.
- **Devices that did not answer** (off, on battery): they go to their room as soon as they answer, for
  seven days. The scenes and automations that need them are made at that moment, for thirty days.
- **Automations to review**: read them in **Schedules**, then enable them one by one. **Disable the one
  of the former box first**, or both will act at the same time.

![The imported automations, disabled, in Schedules](images/migration/en/6-automations.webp)

“See which ones, and why” gives the reason of what could not be translated, to make it again by hand if
needed.

## 6. Check, then stop the former box

![The home in Breezone, room by room](images/migration/en/6-home.webp)

1. In the **overview**, each device is in its room and its value is up to date.
2. Switch a light on, move a shutter: the device obeys.
3. Run a routine that comes from a scene.
4. Let both boxes run for a few days, with the automations enabled on one side only.
5. When everything suits you, stop the former box. Keep a backup of it for a while.

## Zigbee, Z-Wave, Matter

A radio stick serves one box at a time: these networks cannot be copied. The report also says whether
Breezone lacks a radio container, and what to add
([the radio containers](installation/README.md#mqtt-zigbee-and-z-wave-alpha)).

| Network | What to do |
| --- | --- |
| **Zigbee2MQTT** | Breezone cannot move this network yet. Keep it on the former box meanwhile, or pair its devices again with the Zigbee of Breezone |
| **ZHA** | Cannot be taken over: its devices are to be paired again with the Zigbee of Breezone |
| **Z-Wave JS** | The network is in the USB stick: plug it into the machine of Breezone when you stop the former box. The security keys are not taken over |
| **Matter** | Breezone joins as one more box, and takes nothing from the former one. Each device needs a pairing code |

## Troubleshooting

| What you see | What to do |
| --- | --- |
| “The key does not decrypt this backup” | Use the encryption key of the backups, not your password. If you changed it, an older backup keeps the older key: make a new one |
| The upload stops before the end | Open Breezone by its local address, or make a backup without the history |
| A device arrived without a room | Breezone did not recognise it for sure and does not guess: place it in **Settings › Home › Rooms** |
| A module has not answered yet | Is the device on, and on the same network as Breezone? Its address may have changed since the backup |
| A light turns on or off twice | The same automation is enabled on both boxes: keep only one |

A question? [Open an issue](https://github.com/breezone-cloud/Breezone/issues), and never attach your
backup to it.
