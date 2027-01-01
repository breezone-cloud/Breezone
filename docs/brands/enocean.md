# EnOcean

*Français : [enocean.fr.md](enocean.fr.md) · Español: [enocean.es.md](enocean.es.md)*

| | |
|---|---|
| Module | `enocean` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**. Plug the EnOcean stick in a device which puts its serial port on the network. With ser2net: `connection: &enocean`, `accepter: tcp,10001`, `connector: serialdev,/dev/ttyUSB0,57600n81,local`. A sensor with a button is added by pressing it; the others are written, a line each: number, profile, name. For a receiver: give it a name, put it in learning mode, then press “associer”.

## Supported

- USB 300, TCM 310 sticks
- NodOn: switches, sensors, contacts, modules, pilot wire
- Eltako: switches, sensors, contacts, receivers
- Hoppe SecuSignal, Permundo, Afriso, Thermokon

## Notes

- The EnOcean stick is plugged in USB: it takes a device that puts its serial port on the network, such as a Raspberry Pi with ser2net. Radiator valves and encrypted messages are not supported.

---

[← All brands](https://breezone.cloud/en/integrations/)
