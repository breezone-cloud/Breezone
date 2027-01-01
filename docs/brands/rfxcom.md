# RFXCOM

*Français : [rfxcom.fr.md](rfxcom.fr.md) · Español: [rfxcom.es.md](rfxcom.es.md)*

| | |
|---|---|
| Module | `rfxcom` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**. Plug the RFXtrx in a device which puts its serial port on the network. With ser2net: `connection: &rfx`, `accepter: tcp,10001`, `connector: serialdev,/dev/ttyUSB0,38400n81,local`. Give the address of this device, and the names of the shutters and plugs to drive. For a Somfy shutter: put it in programming mode with the PROG button of its remote, then press “associer”.

## Supported

- RFXtrx433E, RFXtrx433XL
- Somfy RTS shutters and blinds
- Chacon DiO: plugs, modules, remotes, detectors
- Oregon Scientific, La Crosse, Alecto, TFA sensors
- OWL meters, X10 and Visonic detectors

## Notes

- The RFXtrx is a USB stick: it takes a device that puts its serial port on the network, such as a Raspberry Pi with ser2net. A sensor appears from its second message. A Somfy RTS shutter does not tell its position: Breezone shows the last command.

---

[← All brands](https://breezone.cloud/en/integrations/)
