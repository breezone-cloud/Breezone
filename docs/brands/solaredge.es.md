# SolarEdge

*English: [solaredge.md](solaredge.md) · Français : [solaredge.fr.md](solaredge.fr.md)*

| | |
|---|---|
| Módulo | `solaredge` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**.

## Compatible

- Inversores monofásicos y trifásicos, con SetApp o una pantalla: producción, energías, temperatura
- Contadores Modbus: red, producción, consumo
- Baterías SolarEdge Home y LG RESU: carga, potencia, reserva ajustable

## Notas

- Modbus TCP viene desactivado. Su instalador lo activa con SetApp (Communication › Modbus TCP); en un inversor con pantalla, en su menú Communication › LAN.
- El inversor solo acepta una conexión a la vez: si otro programa ya lo lee por Modbus TCP, deténgalo.
- Para dos inversores en serie, escriba «1, 2» en el número Modbus.
- La energía del día es la que sale del inversor: lo que toma la batería cuenta cuando lo devuelve.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
