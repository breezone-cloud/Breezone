# Bluetooth

*Français : [bluetooth.fr.md](bluetooth.fr.md)*

| | |
|---|---|
| Module | `bluetooth` |
| Connection | local network, through a relay |

## How to add it

Breezone does not listen to Bluetooth itself: a device of the home, within reach of the sensors, passes on what it hears.

**With an ESP32 running ESPHome**, add to its configuration:

```yaml
esp32_ble_tracker:
bluetooth_proxy:
```

**With a mains-powered Shelly** of the 2nd generation or later (Plus, Pro, Gen3, Gen4), turn Bluetooth on in its settings. Breezone puts a small script on it, `breezone-bluetooth`, and removes it with the module.

Then install the module from **Settings › Modules › Add a module**, and give the address of the relay (several: separated by commas). The sensors show up as soon as they speak; a button, at its first press.

An encrypted sensor shows up with its address, used to give its key in the settings of the module: `54:48:E6:8F:80:A5=231d39c1…`.

## 🔜 Coming

*In the next versions.*

- Shelly BLU Button, BLU Door/Window, BLU Motion, BLU H&T, BLU RC Button 4, BLU Wall Switch 4
- Sensors in the BTHome v2 format: b-parasite, thermometers with the ATC/pvvx firmware, homemade ones

## Good to know

- An ESP32 serves one client at a time, the last to ask: if it already relays Bluetooth to another software, that one receives nothing any more.
- A Shelly protected by a password cannot be a relay.
- The BTHome sensors of the neighbours may show up too: they can be left out in the settings of the module.
- A triple press is not taken in.
- A Bluetooth message that is not encrypted can be imitated by someone within reach: do not use it to open a door.
- Xiaomi, Govee, Inkbird and ThermoPro sensors, which have their own format, are not read yet.

---

[← All brands](https://breezone.cloud/integrations.html?lang=en)
