# Modbus TCP

*English: [modbus_registers.md](modbus_registers.md) · Français : [modbus_registers.fr.md](modbus_registers.fr.md)*

| | |
|---|---|
| Módulo | `modbus_registers` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo**, dé la dirección y el puerto del aparato o de la pasarela y elija un contador o escriba la lista de registros.

## Compatible

- Cualquier aparato Modbus TCP: registros, bits, salidas
- Contadores Eastron SDM120 y SDM630, detrás de una pasarela RS-485

## Notas

- Para quien conoce la tabla Modbus de su aparato. Solo pueden cambiar los registros marcados «escritura». Un aparato RS-485 pasa por una pasarela a Modbus TCP.
- Un registro por valor, separados por punto y coma: nombre, dirección, después tipo, factor, unidad, límites, `écriture` (escritura).
- Ejemplo: `Depósito, 100, int16, 0.1, °C ; Consigna, 210, uint16, 0.1, °C, 5..30, écriture ; Bomba, c12, écriture`.
- Direcciones: `100` o `h100` (holding), `i100` (input), `c12` (coil), `d7` (entrada), `h40.3` (un bit). Tipos: `int16`, `uint16`, `int32`, `uint32`, `float32`. `swap`: palabra baja primero.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
