# Zigbee

*English: [zigbee.md](zigbee.md) · Français : [zigbee.fr.md](zigbee.fr.md)*

| | |
|---|---|
| Módulo | `zigbee2mqtt`, contenedor `breezone-radio` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**. Si no aparece, añádalo por su dirección IP.

## Compatible

- Sensores Zigbee por un SONOFF ZBBridge Pro con Tasmota, vea [Tasmota](tasmota.es.md)
- Aparatos Zigbee por Zigbee2MQTT, con un coordinador USB o de red (SMLIGHT, SONOFF, ConBee…)

## Instalación (alfa)

Con el [`docker-compose.yml`](../../docker-compose.yml) del repositorio, en Linux o Docker Desktop (en un
Mac, vea también [Instalar Breezone en un Mac](../installation/mac.md)):

1. Una llave USB (solo Linux) se da al servicio `zigbee`, con `devices` en
   `docker-compose.yml`. Un coordinador de red (un SMLIGHT SLZB, por ejemplo) no necesita nada.
2. Ejecute `docker compose up -d`: el servicio `zigbee` arranca con Breezone, sin perfil.
3. En Breezone, Módulos › Añadir un módulo, elija Zigbee2MQTT: «Activar Zigbee»
   propone los coordinadores anunciados en la red, o pide su dirección. El módulo se añade
   en cuanto Zigbee ha arrancado.

Los coordinadores solo se encuentran solos si Breezone está en la red del equipo
(`network_mode: host`, y entonces `BREEZONE_ZIGBEE_HOST=127.0.0.1:8088` en `.env`). Si el
coordinador cambia de dirección, dé la nueva en la ficha del módulo (tarjeta «Coordinador
Zigbee»): la red y sus aparatos se conservan.

También puede poner `ZIGBEE_COORDINATOR=<dirección>` en `.env`. El token que dar a Breezone es
entonces el de `ZIGBEE_TOKEN` o, si falta, uno generado en el primer arranque:

```bash
docker exec breezone-zigbee sed -n 's/^  auth_token: //p' /app/data/configuration.yaml
```

Zigbee ejecuta [Zigbee2MQTT](https://www.zigbee2mqtt.io) en el servicio `zigbee`, de la imagen
de radio que lleva también Z-Wave y el servidor Matter. Detalles (en inglés) en [radio/README.md](../../radio/README.md).

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
