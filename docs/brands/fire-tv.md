# Fire TV

*Français : [fire-tv.fr.md](fire-tv.fr.md) · Español: [fire-tv.es.md](fire-tv.es.md)*

| | |
|---|---|
| Module | `firetv` |
| Connection | local network |

## How to add it

1. Turn the Fire TV on with its remote.
2. Install the module from **Settings › Modules › Add a module**, then **Search the network**. If it is not found, add it by its IP address.
3. Type the 4-digit code shown on the TV.

To go further, turn on **ADB debugging** on the Fire TV: **Settings › My Fire TV › Developer options**. If this menu is missing, press seven times on the name of the device in **About**. The TV then asks whether to allow Breezone: tick “Always allow”.

## Supported

- Fire TV Stick, Stick Lite, Stick 4K, Stick 4K Max, Fire TV Cube, Fire TV sets: wake and standby, apps installed, remote keys
- With ADB debugging: current app, playing or paused, volume keys

## Good to know

- Without ADB debugging, on or standby is not always right: a Fire TV turned on with its remote may stay shown in standby. For an automation started by the TV, turn on ADB debugging.
- The question is asked once. If it was refused, remove the Fire TV from Breezone and add it again.
- ADB debugging opens the Fire TV to the devices of the network you allowed: do not turn it on on a shared network.
- The level of the volume is not known: it is changed by the keys.
- The models with Vega OS (Fire TV Stick 4K Select) have no ADB.

---

[← All brands](https://breezone.cloud/en/integrations/)
