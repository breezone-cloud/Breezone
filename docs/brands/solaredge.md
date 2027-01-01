# SolarEdge

*Français : [solaredge.fr.md](solaredge.fr.md) · Español: [solaredge.es.md](solaredge.es.md)*

| | |
|---|---|
| Module | `solaredge` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**.

## Supported

- Single-phase and three-phase inverters, with SetApp or a screen: production, energies, temperature
- Modbus meters: grid, production, consumption
- SolarEdge Home and LG RESU batteries: charge, power, adjustable reserve

## Notes

- Modbus TCP is off at first. Your installer turns it on with SetApp (Commissioning › Site Communication › Modbus TCP); on an inverter with a screen, in its menu Communication › LAN Conf.
- The inverter accepts one connection at a time: if another program already reads it over Modbus TCP, stop it.
- For two chained inverters, write “1, 2” as the Modbus number.
- Today's energy is what leaves the inverter: what the battery takes counts when it gives it back.

---

[← All brands](https://breezone.cloud/en/integrations/)
