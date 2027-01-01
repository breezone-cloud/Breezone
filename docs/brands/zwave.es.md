# Z-Wave

*English: [zwave.md](zwave.md) · Français : [zwave.fr.md](zwave.fr.md)*

| | |
|---|---|
| Módulo | `mqtt`, contenedor `breezone-radio` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**. Si no aparece, añádalo por su dirección IP.

## Compatible

- Aparatos Z-Wave por una llave USB y el puente del contenedor `breezone-radio`

## Instalación (alfa)

Z-Wave funciona en el contenedor de radio, con [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (Rust), y pasa por el broker MQTT de Breezone.

1. Para una llave USB, désela al servicio `radio` (`devices` en `docker-compose.yml`). Un controlador en la red (ser2net) no necesita nada.
2. En Breezone, Módulos › Añadir un módulo, elija MQTT: «Z-Wave (alpha)» pide el controlador (`/dev/…` o `tcp://dirección:puerto`), enciende el broker y añade el módulo MQTT.
3. Añada los aparatos desde el controlador Z-Wave, en la pestaña Red del módulo (inclusión simple, PIN S2 o SmartStart).

Probado por ahora solo con el simulador de zwave-bridge.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
