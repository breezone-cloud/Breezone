# Huawei Solar

*English: [huawei_solar.md](huawei_solar.md) · Français : [huawei_solar.fr.md](huawei_solar.fr.md)*

| | |
|---|---|
| Módulo | `huawei_solar` |
| Conexión | red local |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**.

## Compatible

- Inversores SUN2000, por el módulo SDongleA o el Wi-Fi del inversor: producción, energías, cada entrada de paneles
- Contadores DTSU666-H y DDSU666-H
- Baterías LUNA2000 y LG RESU: carga, potencia, modo

## Notas

- Active Modbus TCP «sin restricción» con la aplicación FusionSolar, conectada al Wi-Fi del inversor con la cuenta de instalador (Ajustes › Ajustes de comunicación › Modbus TCP).
- El inversor solo acepta una conexión a la vez: si otro programa ya lo lee por Modbus TCP, deténgalo.
- Para dos inversores detrás del mismo módulo, escriba sus números Modbus: «1, 2».

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
