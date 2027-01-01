# KNX

*English: [knx.md](knx.md) · Français : [knx.fr.md](knx.fr.md)*

| | |
|---|---|
| Módulo | `knx` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**. Pegue la exportación CSV de las direcciones de grupo de ETS, o escriba una línea por aparato: `nombre, tipo, dirección de mando, dirección de estado`. Tipos: luz, regulador, enchufe, persiana, termostato, temperatura, humedad, luminosidad, potencia, movimiento, contacto, humo, fuga, escena, botón.

## Compatible

- Interfaces y routers KNX IP: ABB, Gira, Hager, Jung, MDT, Schneider, Siemens, Weinzierl…

## Notas

- Breezone lee el valor de cada dirección al arrancar y después sigue el bus. La interfaz presta una de sus conexiones: cierre ETS si solo tiene una. KNX IP Secure no es compatible.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
