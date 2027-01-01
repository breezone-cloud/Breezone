# Z-Wave

*Français : [zwave.fr.md](zwave.fr.md) · Español: [zwave.es.md](zwave.es.md)*

| | |
|---|---|
| Module | `mqtt`, `breezone-radio` container |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**. If it is not found, add it by its IP address.

## Supported

- Z-Wave devices through a USB stick and the bridge of the `breezone-radio` container

## Installation (alpha)

Z-Wave runs in the radio container, through [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (Rust), and reaches Breezone through its own MQTT broker.

1. For a USB stick, give it to the `radio` service (`devices` in `docker-compose.yml`). A controller on the network (ser2net) needs nothing.
2. In Breezone, Modules › Add a module, choose MQTT: "Z-Wave (alpha)" asks for the controller (`/dev/…` or `tcp://address:port`), turns the broker on and adds the MQTT module.
3. Add the devices from the Z-Wave controller in the module's Network tab (plain inclusion, S2 PIN or SmartStart).

Only tried with zwave-bridge's simulator so far.

---

[← All brands](https://breezone.cloud/en/integrations/)
