# Google Nest

*Français : [nest.fr.md](nest.fr.md) · Español: [nest.es.md](nest.es.md)*

| | |
|---|---|
| Module | `nest` |
| Connection | cloud account |

## How to add it

Google asks for a project in your name, and a one-time payment of $5.

1. At [console.nest.google.com/device-access](https://console.nest.google.com/device-access), with the Google account of the thermostats (a personal account, not Google Workspace), accept the terms and pay the $5.
2. At [console.cloud.google.com](https://console.cloud.google.com), create a project and enable the **Smart Device Management** API.
3. In **Google Auth Platform**, fill in the consent screen (external type), then **publish** it from the **Audience** page. Left in testing, the application loses its access after 7 days. Google's verification is not needed for a personal use.
4. Create an OAuth client there, of the **Web application** type, with the redirect address `https://www.google.com`.
5. Back on Device Access, create a project with that client ID, without enabling events, and copy the project ID.
6. In Breezone, install the **Google Nest** module from **Settings › Modules › Add a module**, then fill in **Settings › Accounts and services** and open the authorisation link. Tick the home and its thermostats. At the end, the browser reaches Google: copy its address in **Code**.

## Supported

- Nest Learning Thermostat (3rd and 4th generation), Nest Thermostat E, Nest Thermostat: on, mode, setpoint, Eco, fan, temperature and humidity of the room

## Good to know

- Everything goes through Google's service, read every minute. Google takes 5 orders a minute and 100 an hour for a thermostat.
- Setting a temperature or choosing a mode leaves the Eco mode, which otherwise keeps its own temperatures.
- In the heat and cool mode, the setpoint shown is the middle of the two; setting it moves both.
- Google gives neither the schedules, nor the hot water, nor the away mode.
- The 1st and 2nd generation Nest Learning Thermostats are no longer linked to Google's service since October 2025.
- Cameras, doorbells and Nest Protect alarms are not supported.

---

[← All brands](https://breezone.cloud/en/integrations/)
