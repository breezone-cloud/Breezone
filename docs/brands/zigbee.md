# Zigbee

*Français : [zigbee.fr.md](zigbee.fr.md)*

| | |
|---|---|
| Module | `zigbee2mqtt`, `breezone-radio` container |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**. If it is not found, add it by its IP address.

## 🟡 Probably supported

*Covered by the published module, not tested on real hardware yet.*

- Zigbee sensors through a SONOFF ZBBridge Pro under Tasmota, see [Tasmota](tasmota.md)

## 🔜 Coming

*Developed on the `alpha` branch, in the next versions.*

- Zigbee devices through Zigbee2MQTT, with a USB or network coordinator (SMLIGHT, SONOFF, ConBee…)

## Installation (alpha)

From a clone of the `alpha-gde` branch, with a network coordinator (such as a SMLIGHT SLZB):

1. Run `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`.
2. In Breezone, Modules › Add a module, choose Zigbee2MQTT: "Turn Zigbee on" lists the
   coordinators announced on the network, or asks for the address. The module is added once Zigbee
   has started.

Coordinators are only found by themselves when Breezone is on the host network
(`network_mode: host`, then with `BREEZONE_ZIGBEE_HOST=127.0.0.1:8088` in `.env`). If the
coordinator's address changes, give the new one in the module's page (« Zigbee coordinator » card):
the network and its devices are kept. You can also set
`ZIGBEE_COORDINATOR=<address>` in `.env`; the token is then given by `docker logs breezone-zigbee`.

Zigbee runs [Zigbee2MQTT](https://www.zigbee2mqtt.io) in the `zigbee` service, from the radio image
that also holds Z-Wave and the Matter server. Details in [radio/README.md](../../radio/README.md).

---

[← All brands](README.md)
