# tado°

*English: [tado.md](tado.md) · Español: [tado.es.md](tado.es.md)*

| | |
|---|---|
| Module | `tado` |
| Connexion | compte cloud |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis relier le compte dans **Réglages › Comptes et services** : Breezone affiche un code à confirmer sur le site de tado°. Les pièces apparaissent ensuite.

## Pris en charge

- Thermostats et têtes de radiateur tado° V2, V3, V3+ et X
- Climatiseurs pilotés par un contrôle de climatisation tado°
- Eau chaude, mode absent (V3+) et retour aux plannings

## À savoir

- Sans abonnement, tado° accepte 100 requêtes par jour. Breezone lit donc les pièces environ toutes les 25 minutes (moins souvent avec plusieurs logements) et garde des requêtes pour vos ordres. Avec un abonnement tado°, il les lit toutes les minutes.
- Pour un suivi en local, sans cette limite : ajouter le pont tado° V3+ par HomeKit, ou un tado° X par Matter.
- Un réglage fait depuis Breezone dure ce que vous avez choisi dans l'appli tado° pour la pièce.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
