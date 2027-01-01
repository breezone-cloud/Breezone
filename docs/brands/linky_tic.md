# Linky (TIC)

*Français : [linky_tic.fr.md](linky_tic.fr.md) · Español: [linky_tic.es.md](linky_tic.es.md)*

| | |
|---|---|
| Module | `linky_tic` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then give the address and the port of the reader.

## Supported

- Linky meters in historical or standard mode, base, off-peak, Tempo, EJP
- TIC readers that send the raw frame over TCP: ser2net on a Raspberry Pi, ESP8266 or ESP32 as a serial bridge

## Notes

- It takes a reader wired to the terminals I1 and I2 of the meter, which sends its frames over TCP. The mode of the meter, historical or standard, is recognized by itself. The standard mode, which tells more (voltage, solar feed-in), is free to ask your supplier.
- The [Linky](linky.md) module gives the history of your consumption, one day late: the two complete each other.

---

[← All brands](https://breezone.cloud/en/integrations/)
