# Linky (Enedis)

*Français : [linky.fr.md](linky.fr.md) · Español: [linky.es.md](linky.es.md)*

| | |
|---|---|
| Module | `linky` |
| Connection | online service |

## How to add it

1. On [conso.boris.sh](https://conso.boris.sh), give your consent to Enedis: you get a personal token.
2. Install the module from **Settings › Modules › Add a module**.
3. Enter the token and the number of the meter (PRM, 14 digits), written on your bill or shown by the + key of the meter.

## Supported

- Consumption of each day and of each half hour, and its cost at your tariff
- Energy fed into the grid, for a meter that measures it

## Notes

- No hardware is needed: the readings come from Enedis, through Conso API. Each day arrives the day after.
- For the half hours, turn on the collection of the load curve in your Enedis account.
- Live power takes a reader wired to the meter: see [Linky (TIC)](linky_tic.md).
- The Tempo colours have a page of their own: [Tempo and EDF's Tarif Bleu](tempo.md).

---

[← All brands](https://breezone.cloud/en/integrations/)
