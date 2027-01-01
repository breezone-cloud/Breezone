# Daikin

*English: [daikin.md](daikin.md) · Français : [daikin.fr.md](daikin.fr.md)*

| | |
|---|---|
| Módulos | `daikin` (red local) y `daikin_onecta` (aplicación Onecta) |
| Conexión | red local o cuenta en la nube |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**. Si no aparece, añádalo por su dirección IP.

Para los aparatos de la aplicación Onecta, use el módulo `daikin_onecta`, que pasa por la API oficial de Daikin:

1. En [developer.cloud.daikineurope.com](https://developer.cloud.daikineurope.com), regístrese con el correo y el modo de conexión de su cuenta Onecta.
2. Cree una aplicación, con la dirección de retorno `https://192.0.2.1/breezone`. Esa página no existe, a propósito: solo sirve su dirección.
3. En **Ajustes › Cuentas y servicios**, escriba el ID de cliente y el secreto, abra el enlace de autorización, dé su consentimiento y copie en «Código» la dirección de la página que no se muestra.

## Compatible

- Adaptadores Wi-Fi BRP069A y BRP069B (Daikin Online Controller)
- Unidades murales con Wi-Fi integrado de la misma generación (Emura, Stylish, Perfera anteriores a 2021)
- Aires acondicionados de la aplicación Onecta: encendido, modo, consigna, velocidad del ventilador, temperaturas interior y exterior
- Bombas de calor Altherma de la aplicación Onecta: zonas, temperatura del agua o desplazamiento de la curva climática, agua caliente

## Notas

- Las unidades de la aplicación Onecta (2021 y posteriores) solo responden por la nube de Daikin.
- Daikin acepta 200 peticiones al día: Breezone lee los aparatos cada 12 minutos aproximadamente y reserva peticiones para sus órdenes. Un ajuste hecho desde Breezone se ve enseguida.
- Las lamas, los horarios, el historial de energía y los purificadores de aire de Onecta aún no son compatibles.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
