# RFXCOM

*English: [rfxcom.md](rfxcom.md) · Français : [rfxcom.fr.md](rfxcom.fr.md)*

| | |
|---|---|
| Módulo | `rfxcom` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo**. Conecte el RFXtrx a un equipo que ponga su puerto serie en la red. Con ser2net: `connection: &rfx`, `accepter: tcp,10001`, `connector: serialdev,/dev/ttyUSB0,38400n81,local`. Dé la dirección de ese equipo y los nombres de las persianas y enchufes que controlar. Para una persiana Somfy: póngala en programación con el botón PROG de su mando y pulse «asociar».

## Compatible

- RFXtrx433E, RFXtrx433XL
- Persianas y toldos Somfy RTS
- Chacon DiO: enchufes, módulos, mandos, detectores
- Sondas Oregon Scientific, La Crosse, Alecto, TFA
- Contadores OWL, detectores X10 y Visonic

## Notas

- El RFXtrx es una llave USB: hace falta un equipo que ponga su puerto serie en la red, como una Raspberry Pi con ser2net. Una sonda aparece con su segundo mensaje. Una persiana Somfy RTS no dice su posición: Breezone muestra la última orden.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
