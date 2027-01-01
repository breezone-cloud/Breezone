# Airzone

*Français : [airzone.fr.md](airzone.fr.md) · Español: [airzone.es.md](airzone.es.md)*

| | |
|---|---|
| Module | built in (`airzone_local`) |
| Connection | local network and cloud account |

## How to add it

Built in: add the WebServer in **Settings › Modules › Airzone** by its address, or sign in with the Airzone Cloud account.

## Supported

- Airzone WebServer (local API), all zones of the system
- Airzone Cloud account

## Notes

- Avoid the WebServer's air quality endpoint: on firmware 4.27 it makes the WebServer restart. Breezone reads the air quality from the zones instead.

## APIs used

- **Local** (WebServer, port 3000): `POST /api/v1/hvac` to read, `PUT /api/v1/hvac` to write,
`POST /api/v1/webserver`. The mode can only be written on the master zone of a system; Breezone
handles it.
- **Airzone Cloud** (optional, with your account): import of the organisation (read-only) and the
schedules of the Airzone app (the local API has none).

Thanks to [`aioairzone`](https://github.com/Noltari/aioairzone) and
[`aioairzone-cloud`](https://github.com/Noltari/aioairzone-cloud) for documenting these APIs.

---

[← All brands](https://breezone.cloud/en/integrations/)
