# Modbus TCP

*Français : [modbus_registers.fr.md](modbus_registers.fr.md) · Español: [modbus_registers.es.md](modbus_registers.es.md)*

| | |
|---|---|
| Module | `modbus_registers` |
| Connection | local network |

## How to add it

Install the module from **Settings › Modules › Add a module**, then give the address and the port of the device or of the gateway, and choose a meter or write the list of registers.

## Supported

- Any Modbus TCP device: registers, bits, coils
- Eastron SDM120 and SDM630 meters, behind an RS-485 gateway

## Notes

- For those who know the Modbus table of their device. Only the registers marked “write” can change. An RS-485 device goes through a gateway to Modbus TCP.
- One register for each value, separated by semicolons: name, address, then type, factor, unit, limits, `write`.
- Example: `Tank, 100, int16, 0.1, °C; Setpoint, 210, uint16, 0.1, °C, 5..30, write; Pump, c12, write`.
- Addresses: `100` or `h100` (holding), `i100` (input), `c12` (coil), `d7` (discrete input), `h40.3` (one bit). Types: `int16`, `uint16`, `int32`, `uint32`, `float32`. `swap`: low word first.

---

[← All brands](https://breezone.cloud/en/integrations/)
