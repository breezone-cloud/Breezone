# Zigbee

*Français : [zigbee.fr.md](zigbee.fr.md) · Español: [zigbee.es.md](zigbee.es.md)*

| | |
|---|---|
| Module | `zigbee2mqtt`, `breezone-radio` container |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**. If it is not found, add it by its IP address.

## Supported

- Zigbee sensors through a SONOFF ZBBridge Pro under Tasmota, see [Tasmota](tasmota.md)
- Zigbee devices through Zigbee2MQTT, with a USB or network coordinator (SMLIGHT, SONOFF, ConBee…)

## Installation (alpha)

With the repository's [`docker-compose.yml`](../../docker-compose.yml), on Linux or Docker Desktop (on a
Mac, see also [Install Breezone on a Mac](../installation/mac.md)):

1. A USB stick (Linux only) is given to the `zigbee` service, with `devices` in
   `docker-compose.yml`. A network coordinator (such as a SMLIGHT SLZB) needs nothing.
2. Run `docker compose up -d`: the `zigbee` service starts with Breezone, without a profile.
3. In Breezone, Modules › Add a module, choose Zigbee2MQTT: "Turn Zigbee on" lists the
   coordinators announced on the network, or asks for the address. The module is added once Zigbee
   has started.

Coordinators are only found by themselves when Breezone is on the host network
(`network_mode: host`, then with `BREEZONE_ZIGBEE_HOST=127.0.0.1:8088` in `.env`). If the
coordinator's address changes, give the new one in the module's page (« Zigbee coordinator » card):
the network and its devices are kept.

You can also set `ZIGBEE_COORDINATOR=<address>` in `.env`. The token to give Breezone is then the one
of `ZIGBEE_TOKEN` or, without it, one drawn at the first start:

```bash
docker exec breezone-zigbee sed -n 's/^  auth_token: //p' /app/data/configuration.yaml
```

Zigbee runs [Zigbee2MQTT](https://www.zigbee2mqtt.io) in the `zigbee` service, from the radio image
that also holds Z-Wave and the Matter server. Details in [radio/README.md](../../radio/README.md).

---

[← All brands](https://breezone.cloud/en/integrations/)
