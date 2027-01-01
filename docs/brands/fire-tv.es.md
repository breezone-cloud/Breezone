# Fire TV

*English: [fire-tv.md](fire-tv.md) · Français : [fire-tv.fr.md](fire-tv.fr.md)*

| | |
|---|---|
| Módulo | `firetv` |
| Conexión | red local |

## Cómo añadirlo

1. Encienda el Fire TV con su mando.
2. Instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y pulse **Buscar en la red**. Si no aparece, añádalo por su dirección IP.
3. Escriba el código de 4 cifras que aparece en el televisor.

Para ir más lejos, active la **depuración ADB** del Fire TV: **Configuración › Mi Fire TV › Opciones para desarrolladores**. Si ese menú no aparece, pulse siete veces el nombre del aparato en **Acerca de**. El televisor pregunta entonces si autoriza a Breezone: marque «Permitir siempre».

## Compatible

- Fire TV Stick, Stick Lite, Stick 4K, Stick 4K Max, Fire TV Cube, televisores Fire TV: encendido y reposo, aplicaciones instaladas, teclas del mando
- Con la depuración ADB: aplicación en curso, reproducción o pausa, teclas de volumen

## Conviene saber

- Sin la depuración ADB, el estado encendido o en reposo no siempre es exacto: un Fire TV encendido con su mando puede seguir apareciendo en reposo. Para una automatización iniciada por el televisor, active la depuración ADB.
- La autorización solo se pide una vez. Si se rechaza, quite el Fire TV de Breezone y añádalo de nuevo.
- La depuración ADB abre el Fire TV a los aparatos de la red que se hayan autorizado: no la active en una red compartida.
- El nivel de volumen no se conoce: se cambia con las teclas.
- Los modelos con Vega OS (Fire TV Stick 4K Select) no tienen ADB.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
