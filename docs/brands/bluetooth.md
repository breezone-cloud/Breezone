# Bluetooth

*Français : [bluetooth.fr.md](bluetooth.fr.md) · Español: [bluetooth.es.md](bluetooth.es.md)*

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

An encrypted sensor shows up with its address, used to give its key in the settings of the module: `54:48:E6:8F:80:A5=231d39c1…`. The key of a Xiaomi sensor (its « bind key ») is made when it is added to the Xiaomi Home app, and kept in the Xiaomi account: once this account is linked (**Xiaomi account**, on the page of the module), Breezone finds it by itself. After adding a new sensor in the app, use **Test** on the account.

## Supported

- Shelly BLU Button, BLU Door/Window, BLU Motion, BLU H&T, BLU RC Button 4, BLU Wall Switch 4
- Sensors in the BTHome v2 format: b-parasite, thermometers with the ATC/pvvx firmware, homemade ones

- Xiaomi Mijia, and the sensors of its app (Qingping, Linptech, Yeelight, Miaomiaoce, HHCC): thermometers (LYWSDCGQ, LYWSD02, LYWSD03MMC, MJWSD05MMC, CGG1, CGDK2…), doors (MCCGQ02HL, MS1BB, CGH1), motion (RTCGQ02LM, HS1BB, XMPIRO2SXS), presence (ES3, ES5BB, XMOSB01XS), leak, smoke, plants (Flower Care), buttons, scales
- Govee: thermometers (H5051, H5052, H5071, H5072, H5074, H5075, H5100 to H5108, H5110, H5112, H5129, H5140, H5174, H5177, H5178, H5179), meat probes (H5055, H5181 to H5185, H5191, H5198), buttons (H5122, H5125, H5126), door (H5123), motion (H5121), vibration (H5124), presence (H5127, H5130)
- Inkbird: IBS-TH, IBS-TH2, IBS-P01B, IBS-P02B, ITH-11-B, ITH-13-B, ITH-21-B, IAM-T2, meat probes iBBQ
- ThermoPro: TP357, TP358, TP359, TP393 and others of the TP35 and TP39 series, TP59, meat probes TP96x and TP97x

## Good to know

- An ESP32 serves one client at a time, the last to ask: if it already relays Bluetooth to another software, that one receives nothing any more.
- A Shelly protected by a password cannot be a relay.
- The sensors of the neighbours may show up too: they can be left out in the settings of the module.
- A triple press and the turning of a knob are not taken in.
- A Bluetooth message that is not encrypted can be imitated by someone within reach: do not use it to open a door.
- Some Govee, Inkbird and ThermoPro sensors give their name or their measures only when asked: the ESP32 must scan actively (the default of `esp32_ble_tracker`).
- Some motion sensors do not tell when it is over: it ends after 2 minutes without another.
- Xiaomi locks and wristbands are not read, nor the sensors that must be connected to (Inkbird IAM-T1, IHT-2PB, INT-11P-B, IDT-34c-B).

---

[← All brands](https://breezone.cloud/en/integrations/)
