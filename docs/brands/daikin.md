# Daikin

*Français : [daikin.fr.md](daikin.fr.md) · Español: [daikin.es.md](daikin.es.md)*

| | |
|---|---|
| Modules | `daikin` (local network) and `daikin_onecta` (Onecta app) |
| Connection | local network or cloud account |

## How to add it

Install the module from **Settings › Modules › Add a module**, then use **Search the network**. If it is not found, add it by its IP address.

For the units of the Onecta app, use the `daikin_onecta` module, which goes through Daikin's official API:

1. On [developer.cloud.daikineurope.com](https://developer.cloud.daikineurope.com), sign up with the e-mail and the sign-in method of your Onecta account.
2. Create an application, with the redirect address `https://192.0.2.1/breezone`. This page does not exist, on purpose: only its address is needed.
3. In **Settings › Accounts and services**, type the client id and the client secret, open the authorisation link, agree, then copy the address of the page that does not show in « Code ».

## Supported

- Wi-Fi adapters BRP069A and BRP069B (Daikin Online Controller)
- Wall units with built-in Wi-Fi of the same generation (Emura, Stylish, Perfera before 2021)
- Air conditioners of the Onecta app: on, mode, setpoint, fan speed, room and outdoor temperature
- Altherma heat pumps of the Onecta app: zones, water temperature or offset of the curve, hot water

## Notes

- Units of the Onecta app (2021 and later) only answer through Daikin's cloud.
- Daikin takes 200 requests a day: Breezone reads the units about every 12 minutes and keeps requests for your orders. A change made from Breezone shows at once.
- The vanes, the schedules, the energy history and the air purifiers of Onecta are not handled yet.

---

[← All brands](https://breezone.cloud/en/integrations/)
