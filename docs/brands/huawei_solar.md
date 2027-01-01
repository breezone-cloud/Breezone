# Huawei Solar

*Français : [huawei_solar.fr.md](huawei_solar.fr.md) · Español: [huawei_solar.es.md](huawei_solar.es.md)*

| | |
|---|---|
| Module | `huawei_solar` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**.

## Supported

- SUN2000 inverters, through the SDongleA or the Wi-Fi of the inverter: production, energies, each panel input
- DTSU666-H and DDSU666-H meters
- LUNA2000 and LG RESU batteries: charge, power, mode

## Notes

- Turn on Modbus TCP “without restriction” with the FusionSolar app, connected to the Wi-Fi of the inverter with the installer account (Settings › Communication configuration › Dongle parameter settings › Modbus TCP).
- The inverter accepts one connection at a time: if another program already reads it over Modbus TCP, stop it.
- For two inverters behind the same SDongle, write their Modbus numbers: “1, 2”.

---

[← All brands](https://breezone.cloud/en/integrations/)
