# Google Nest

*English: [nest.md](nest.md) · Français : [nest.fr.md](nest.fr.md)*

| | |
|---|---|
| Módulo | `nest` |
| Conexión | cuenta en la nube |

## Cómo añadirlo

Google pide un proyecto a su nombre y un pago único de 5 $.

1. En [console.nest.google.com/device-access](https://console.nest.google.com/device-access), con la cuenta de Google de los termostatos (una cuenta personal, no Google Workspace), acepte las condiciones y pague los 5 $.
2. En [console.cloud.google.com](https://console.cloud.google.com), cree un proyecto y active la API **Smart Device Management**.
3. En **Google Auth Platform**, rellene la pantalla de consentimiento (tipo externo) y **publíquela** desde la página **Audiencia**. Si se deja en pruebas, la aplicación pierde el acceso al cabo de 7 días. La verificación de Google no es necesaria para un uso personal.
4. Cree allí un cliente OAuth de tipo **Aplicación web**, con la dirección de retorno `https://www.google.com`.
5. Vuelva a Device Access, cree un proyecto con ese ID de cliente, sin activar los eventos, y copie el ID del proyecto.
6. En Breezone, instale el módulo **Google Nest** desde **Ajustes › Módulos › Añadir un módulo**, rellene **Ajustes › Cuentas y servicios** y abra el enlace de autorización. Marque la casa y sus termostatos. Al final, el navegador llega a Google: copie su dirección en **Código**.

## Compatible

- Nest Learning Thermostat (3.ª y 4.ª generación), Nest Thermostat E, Nest Thermostat: encendido, modo, consigna, Eco, ventilador, temperatura y humedad de la habitación

## Conviene saber

- Todo pasa por el servicio de Google, leído cada minuto. Google acepta 5 órdenes por minuto y 100 por hora para un termostato.
- Ajustar una consigna o elegir un modo sale del modo Eco, que si no conserva sus propias temperaturas.
- En modo calor y frío, la consigna mostrada es el punto medio de las dos; ajustarla desplaza ambas.
- Google no da ni los horarios, ni el agua caliente, ni el modo ausente.
- Los Nest Learning Thermostat de 1.ª y 2.ª generación ya no están unidos al servicio de Google desde octubre de 2025.
- Las cámaras, los timbres y los detectores Nest Protect no son compatibles.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
