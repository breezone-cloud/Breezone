# Sensibo

*Français : [sensibo.fr.md](sensibo.fr.md) · Español: [sensibo.es.md](sensibo.es.md)*

| | |
|---|---|
| Module | `sensibo` |
| Connection | cloud account |

## How to add it

Create a key at [home.sensibo.com/me/api](https://home.sensibo.com/me/api), with the account of the Sensibo app. Then install the **Sensibo** module from **Settings › Modules › Add a module**, and paste the key in **Settings › Accounts and services**.

## Supported

- Air conditioners driven by a Sensibo Sky or Air: on, mode, setpoint, fan speed, temperature and humidity of the room, Climate React
- Room sensor: motion, temperature, humidity; presence
- Sensibo Elements and AirQ: temperature, humidity, CO₂, VOC, PM2.5
- Sensibo Pure purifier: on, speed, air quality index

## Good to know

- Everything goes through Sensibo's service, read every minute.
- The controller drives the air conditioner by infrared, without an answer: if the air conditioner missed the order, or was set another way, the state shown may be wrong.
- The modes, speeds and setpoints are those of the remote control chosen in the Sensibo app.
- When Climate React is on, Sensibo sets the air conditioner by itself and may change what Breezone asked for.
- The vanes, the light, the timers and the schedules of the app are not set from Breezone.

---

[← All brands](https://breezone.cloud/en/integrations/)
