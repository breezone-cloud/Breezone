# Frigate

*English: [frigate.md](frigate.md) · Français : [frigate.fr.md](frigate.fr.md)*

| | |
|---|---|
| Módulo | `frigate` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**, o dé la dirección de Frigate. En su puerto `8971`, dé un usuario de Frigate (un administrador, para cortar la detección y la grabación). Su puerto `5000` no lo pide.

Para el vídeo en directo, la cámara debe estar en `go2rtc`, en la configuración de Frigate, y el puerto `8554` abierto.

## Compatible

- Frigate 0.14 y posteriores, sin broker MQTT
- Imagen, vídeo en directo, movimiento y último objeto reconocido de cada cámara
- Una presencia por objeto seguido (persona, coche, perro, paquete…), en cada cámara y en cada zona, para las automatizaciones
- Detección y grabación de cada cámara, para activar o cortar

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
