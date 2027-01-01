# EnOcean

*English: [enocean.md](enocean.md) · Français : [enocean.fr.md](enocean.fr.md)*

| | |
|---|---|
| Módulo | `enocean` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo**. Conecte la llave EnOcean a un equipo que ponga su puerto serie en la red. Con ser2net: `connection: &enocean`, `accepter: tcp,10001`, `connector: serialdev,/dev/ttyUSB0,57600n81,local`. Un sensor con botón se añade pulsando ese botón; los demás se escriben, una línea cada uno: número, perfil, nombre. Para un receptor: dele un nombre, póngalo en aprendizaje y pulse «asociar».

## Compatible

- Llaves USB 300, TCM 310
- NodOn: interruptores, sondas, contactos, módulos, hilo piloto
- Eltako: interruptores, sondas, contactos, receptores
- Hoppe SecuSignal, Permundo, Afriso, Thermokon

## Notas

- La llave EnOcean se conecta por USB: hace falta un equipo que ponga su puerto serie en la red, como una Raspberry Pi con ser2net. Los cabezales de radiador y los mensajes cifrados no son compatibles.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
