# Sensibo

*English: [sensibo.md](sensibo.md) · Español: [sensibo.es.md](sensibo.es.md)*

| | |
|---|---|
| Module | `sensibo` |
| Connexion | compte cloud |

## Comment l'ajouter

Créer une clé sur [home.sensibo.com/me/api](https://home.sensibo.com/me/api), avec le compte de l'appli Sensibo. Installer ensuite le module **Sensibo** depuis **Réglages › Modules › Ajouter un module**, puis coller la clé dans **Réglages › Comptes et services**.

## Pris en charge

- Climatiseurs pilotés par un Sensibo Sky ou Air : marche, mode, consigne, vitesse de ventilation, température et humidité de la pièce, Climate React
- Capteur de pièce : mouvement, température, humidité ; présence
- Sensibo Elements et AirQ : température, humidité, CO₂, COV, PM2,5
- Purificateur Sensibo Pure : marche, vitesse, indice de qualité de l'air

## Bon à savoir

- Tout passe par le service de Sensibo, lu chaque minute.
- Le boîtier commande le climatiseur en infrarouge, sans retour : si le climatiseur n'a pas reçu l'ordre, ou s'il a été réglé autrement, l'état affiché peut être faux.
- Les modes, les vitesses et les consignes sont ceux de la télécommande choisie dans l'appli Sensibo.
- Quand Climate React est actif, Sensibo règle lui-même le climatiseur et peut changer ce que Breezone a demandé.
- Les volets d'air, la lumière, les minuteries et les programmes de l'appli ne se règlent pas depuis Breezone.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
