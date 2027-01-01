# Linky (TIC)

*English: [linky_tic.md](linky_tic.md) · Français : [linky_tic.fr.md](linky_tic.fr.md)*

| | |
|---|---|
| Módulo | `linky_tic` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y dé la dirección y el puerto del lector.

## Compatible

- Contadores Linky en modo histórico o estándar, base, horas valle, Tempo, EJP
- Lectores TIC que envían la trama tal cual por TCP: ser2net en una Raspberry Pi, ESP8266 o ESP32 como puente serie

## Notas

- Hace falta un lector conectado a los bornes I1 e I2 del contador, que envíe sus tramas por TCP. El modo del contador, histórico o estándar, se reconoce solo. El modo estándar, más completo (tensión, inyección solar), se pide gratis a su comercializadora.
- El módulo [Linky](linky.es.md) da el historial de su consumo, con un día de retraso: los dos se complementan.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
