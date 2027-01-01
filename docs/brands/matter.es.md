# Matter · Thread

*English: [matter.md](matter.md) · Français : [matter.fr.md](matter.fr.md)*

| | |
|---|---|
| Módulo | `matter`, contenedor `breezone-radio` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**. Si no aparece, añádalo por su dirección IP.

## Compatible

- Aparatos Matter por Wi-Fi, Ethernet y Thread (emparejamiento con el código Matter)
- Rutas Thread hacia un router de borde existente

## Notas

- Matter y Thread funcionan en el contenedor opcional `breezone-radio`, junto al servidor.

## Instalación (alfa)

Breezone controla los aparatos Matter mediante un [servidor Matter](https://github.com/matter-js/matterjs-server) aparte, que mantiene la red Matter y funciona en la misma imagen que Zigbee y Z-Wave (`breezone-radio`); el módulo Matter se conecta a él. Hace falta un equipo Linux con IPv6 en la red local y unos 300 MB de memoria. No se necesita ninguna certificación ni cuenta de terceros.

1. Ponga `COMPOSE_PROFILES=matter` en `.env`.
2. Ejecute `docker compose up -d`.
3. En Breezone, Módulos › Añadir un módulo, elija Matter: la dirección del servidor se encuentra sola.
4. En la pestaña del módulo, «Añadir un dispositivo» con su código Matter.

El servidor Matter **no tiene contraseña**: por eso solo escucha en la red interna de Docker (`172.17.0.1`). Si esa red tiene otra dirección en su casa, o para abrir la página del servidor desde su navegador, ponga `MATTER_LISTEN=<dirección>` en `.env`; `0.0.0.0` lo abre a toda su red, nunca a Internet. Por ahora solo añade aparatos que ya están en la red, por ejemplo compartidos desde otra aplicación (sin emparejamiento Bluetooth), y los aparatos Thread necesitan un router de borde Thread.

**Los aparatos Thread** pasan por el router de borde ya presente en la casa (un altavoz, un reproductor de TV, un coordinador en modo router de borde): añádalos a su aplicación y compártalos con Breezone con el código que esta da. Algunos núcleos de NAS ignoran la ruta hacia la red Thread que anuncian los routers de borde, lo que deja esos aparatos inalcanzables; el servicio `thread`, iniciado con el mismo perfil, pone esas rutas por sí mismo (la pestaña Red del módulo Matter y `docker logs breezone-thread` las muestran). Funciona en la red del equipo con los permisos `NET_ADMIN` y `NET_RAW` y ocupa pocos MB. Para escuchar solo en ciertas interfaces, ponga `THREAD_INTERFACES=eth0` en `.env`.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
