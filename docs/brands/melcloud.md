# MELCloud · Mitsubishi Electric

*Français : [melcloud.fr.md](melcloud.fr.md) · Español: [melcloud.es.md](melcloud.es.md)*

| | |
|---|---|
| Modules | `melcloud_home` (MELCloud Home app) and `melcloud` (MELCloud app) |
| Connection | cloud account |

## How to add it

Install the module of the app your units are in from **Settings › Modules › Add a module**, then link the account in **Settings › Accounts and services** with the e-mail and password of this app. The units then appear. The two apps have separate accounts: a unit moved to MELCloud Home is no longer read by the `melcloud` module.

## Supported

- Air conditioners: on, mode, setpoint, fan speed, room temperature
- Ecodan air-to-water heat pumps: one or two zones, hot water (temperature, setpoint, priority), outdoor temperature

## Good to know

- MELCloud refuses those who ask often: Breezone reads it every 5 minutes. A change made from Breezone shows at once; one made with the remote control, at the next reading. MELCloud Home is read every minute.
- Stopping an Ecodan stops all of it, hot water included. When it has a tank or two zones, a zone therefore cannot be stopped alone: a separate switch stops the heat pump.
- A zone that follows a curve or the water temperature has no room setpoint: Breezone shows none.
- The vanes and the Lossnay ventilation units are not handled yet.

---

[← All brands](https://breezone.cloud/en/integrations/)
