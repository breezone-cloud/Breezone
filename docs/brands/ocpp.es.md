# OCPP

*English: [ocpp.md](ocpp.md) · Français : [ocpp.fr.md](ocpp.fr.md)*

| | |
|---|---|
| Módulo | `ocpp` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo**. No hay nada que rellenar. Breezone muestra la dirección del servidor OCPP (`ws://<dirección de Breezone>:8427/link/ocpp`): désela al cargador, en su aplicación o en la del instalador. El primer cargador que se conecta queda añadido.

## Compatible

- Cualquier cargador OCPP 1.6 (JSON) cuya dirección de servidor se pueda ajustar: ABB Terra AC, Alfen Eve, Autel MaxiCharger, EVBox, EV Expert, Schneider EVlink…
- Iniciar y detener la carga, intensidad, energía por añadir, tarjetas aceptadas

## Notas

- Añada el módulo y dé al cargador, en su aplicación, la dirección del servidor OCPP que muestra Breezone. Un cargador solo tiene un servidor OCPP: deja el anterior. Solo OCPP 1.6.
- Sin contraseña, el cargador solo puede conectarse desde la red local.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
