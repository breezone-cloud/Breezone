# Airzone

*English: [airzone.md](airzone.md) · Français : [airzone.fr.md](airzone.fr.md)*

| | |
|---|---|
| Módulo | integrado (`airzone_local`) |
| Conexión | red local y cuenta en la nube |

## Cómo añadirlo

Integrado: añada el WebServer en **Ajustes › Módulos › Airzone** por su dirección, o inicie sesión con la cuenta de Airzone Cloud.

## Compatible

- Airzone WebServer (API local), todas las zonas del sistema
- Cuenta de Airzone Cloud

## Notas

- Breezone no llama a la dirección de calidad del aire del WebServer: en la versión 4.27 lo reinicia. La calidad del aire se lee en las zonas.

## API utilizadas

- **Local** (WebServer, puerto 3000): `POST /api/v1/hvac` para leer, `PUT /api/v1/hvac` para escribir,
  `POST /api/v1/webserver`. El modo solo se escribe en la zona maestra de un sistema; Breezone se encarga de ello.
- **Airzone Cloud** (opcional, con su cuenta): importación de la organización (solo lectura) y
  programaciones de la aplicación Airzone (la API local no las tiene).

Gracias a [`aioairzone`](https://github.com/Noltari/aioairzone) y
[`aioairzone-cloud`](https://github.com/Noltari/aioairzone-cloud) por haber documentado estas API.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
