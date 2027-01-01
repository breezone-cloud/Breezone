# MELCloud · Mitsubishi Electric

*English: [melcloud.md](melcloud.md) · Español: [melcloud.es.md](melcloud.es.md)*

| | |
|---|---|
| Modules | `melcloud_home` (appli MELCloud Home) et `melcloud` (appli MELCloud) |
| Connexion | compte cloud |

## Comment l'ajouter

Installer le module de l'appli où sont vos appareils depuis **Réglages › Modules › Ajouter un module**, puis relier le compte dans **Réglages › Comptes et services** avec l'e-mail et le mot de passe de cette appli. Les appareils apparaissent ensuite. Les deux applis ont des comptes séparés : un appareil passé à MELCloud Home n'est plus lu par le module `melcloud`.

## Pris en charge

- Climatiseurs : marche, mode, consigne, vitesse de ventilation, température de la pièce
- Pompes à chaleur air/eau Ecodan : une ou deux zones, eau chaude (température, consigne, priorité), température extérieure

## Bon à savoir

- MELCloud refuse ceux qui l'interrogent souvent : Breezone le lit toutes les 5 minutes. Un réglage fait depuis Breezone se voit tout de suite ; un réglage fait à la télécommande, à la lecture suivante. MELCloud Home est lu toutes les minutes.
- Arrêter une Ecodan l'arrête entièrement, eau chaude comprise. Quand elle a un ballon ou deux zones, une zone ne s'arrête donc pas seule : un interrupteur à part arrête la pompe à chaleur.
- Une zone qui suit une loi d'eau ou la température de l'eau n'a pas de consigne de pièce : Breezone n'en montre pas.
- Les volets d'air et les ventilations Lossnay ne sont pas encore pris en charge.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
