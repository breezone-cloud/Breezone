# Tempo y Tarif Bleu de EDF

*English: [tempo.md](tempo.md) · Français : [tempo.fr.md](tempo.fr.md)*

| | |
|---|---|
| Módulos | `edf`, `rte` |
| Conexión | servicio en línea |

## Cómo añadirlo

Instale el módulo desde **Ajustes › Módulos › Añadir un módulo**. El módulo `edf` no pide ninguna cuenta.

El módulo `rte`, opcional, toma el color de los días directamente de RTE:

1. Cree una cuenta gratuita en [data.rte-france.com](https://data.rte-france.com).
2. Cree una aplicación y suscríbala a la API «Tempo Like Supply Contract».
3. Copie el ID de cliente y el secreto de la aplicación en **Ajustes › Cuentas y servicios**.

## Compatible

- Color Tempo de hoy y de mañana
- Precios del Tarif Bleu con las opciones Base, Horas valle y Tempo, para cada potencia contratada
- Con el módulo `rte`: días rojos y blancos restantes, como condiciones de las automatizaciones

## Notas

- Los precios son los que publica la CRE, impuestos incluidos.
- Sin el módulo `rte`, los colores vienen de un relé público de los datos de RTE, api-couleur-tempo.fr.

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
