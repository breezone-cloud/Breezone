# Tempo and EDF's Tarif Bleu

*Français : [tempo.fr.md](tempo.fr.md) · Español: [tempo.es.md](tempo.es.md)*

| | |
|---|---|
| Modules | `edf`, `rte` |
| Connection | online service |

## How to add it

Install the module from **Settings › Modules › Add a module**. The `edf` module asks for no account.

The optional `rte` module takes the colour of the days straight from RTE:

1. Create a free account on [data.rte-france.com](https://data.rte-france.com).
2. Create an application and subscribe it to the “Tempo Like Supply Contract” API.
3. Copy the client ID and the client secret of the application in **Settings › Accounts and services**.

## Supported

- Tempo colour of today and tomorrow
- Prices of the Tarif Bleu with the Base, Off-peak and Tempo options, for each subscribed power
- With the `rte` module: red and white days left, as conditions of the automations

## Notes

- The prices are those the CRE publishes, taxes included.
- Without the `rte` module, the colours come from a public relay of RTE's data, api-couleur-tempo.fr.

---

[← All brands](https://breezone.cloud/en/integrations/)
