# Matter · Thread

*Français : [matter.fr.md](matter.fr.md)*

| | |
|---|---|
| Module | `matter`, `breezone-radio` container |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**. If it is not found, add it by its IP address.

## 🔜 Coming

*Developed on the `alpha` branch, in the next versions.*

- Matter devices over Wi-Fi, Ethernet and Thread (pairing with the Matter code)
- Thread routes for an existing border router

## Notes

- Matter and Thread run in the optional `breezone-radio` container, next to the server.

## Installation (alpha)

Breezone controls Matter devices through a separate [Matter server](https://github.com/matter-js/matterjs-server), which holds the Matter network and runs from the same image as Zigbee and Z-Wave (`breezone-radio`); the Matter module connects to it. It needs a Linux host with IPv6 on the local network, and about 300 MB of memory. No certification and no third-party account are needed.

1. Put `COMPOSE_PROFILES=matter` in `.env`.
2. Run `docker compose up -d`.
3. In Breezone, Modules › Add a module, choose Matter with the address `host.docker.internal` (filled in for you).
4. In the module's page, "Add a device" with its Matter code.

It reads and drives lights, plugs and switches, shutters, thermostats, sensors, fans and air purifiers (speed, modes, oscillation) and door locks. In the app, add the Matter server to a page as a device and touch it to see the network.

The Matter server has **no password**, so it only listens on Docker's internal network (`172.17.0.1`). If that network has another address on your host, or to open the server's own page from your browser, set `MATTER_LISTEN=<address>` in `.env`; `0.0.0.0` opens it to your whole network, never expose it to the Internet. For now it only adds devices already on the network, for instance shared from another app (no Bluetooth pairing), and Thread devices need a Thread border router.

**Thread devices** go through the border router already in the home (a smart speaker, a TV box, a coordinator in border router mode): add them to its app, then share them to Breezone with the code it gives. Some NAS kernels ignore the route to the Thread network that border routers announce, which leaves these devices out of reach; the `thread` service, started with the same profile, adds those routes itself (the Network tab of the Matter module and `docker logs breezone-thread` list them). It runs on the host's network with the `NET_ADMIN` and `NET_RAW` rights and uses a few MB. To listen on given interfaces only, set `THREAD_INTERFACES=eth0` in `.env`.

---

[← All brands](README.md)
