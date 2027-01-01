# KNX

*Français : [knx.fr.md](knx.fr.md) · Español: [knx.es.md](knx.es.md)*

| | |
|---|---|
| Module | `knx` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**. Paste the CSV export of the group addresses of ETS, or write a line for each device: `name, kind, command address, state address`. Kinds: light, dimmer, plug, shutter, thermostat, temperature, humidity, illuminance, power, motion, contact, smoke, leak, scene, button.

## Supported

- KNX IP interfaces and routers: ABB, Gira, Hager, Jung, MDT, Schneider, Siemens, Weinzierl…

## Notes

- Breezone reads the value of each address when it starts, then follows the bus. The interface lends one of its connections: close ETS if it only has one. KNX IP Secure is not supported.

---

[← All brands](https://breezone.cloud/en/integrations/)
