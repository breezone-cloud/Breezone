# OCPP

*Français : [ocpp.fr.md](ocpp.fr.md) · Español: [ocpp.es.md](ocpp.es.md)*

| | |
|---|---|
| Module | `ocpp` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**. There is nothing to fill in. Breezone shows the address of the OCPP server (`ws://<address of Breezone>:8427/link/ocpp`): give it to the station, in its app or the one of the installer. The first station that connects is added.

## Supported

- Any OCPP 1.6 (JSON) station whose server address can be set: ABB Terra AC, Alfen Eve, Autel MaxiCharger, EVBox, EV Expert, Schneider EVlink…
- Start and stop the charge, current, energy to add, accepted badges

## Notes

- Add the module, then give the station, in its app, the address of the OCPP server shown by Breezone. A station has only one OCPP server: it leaves the one before. OCPP 1.6 only.
- Without a password, the station can only connect from the local network.

---

[← All brands](https://breezone.cloud/en/integrations/)
