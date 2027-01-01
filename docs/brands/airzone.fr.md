# Airzone

*English: [airzone.md](airzone.md) · Español: [airzone.es.md](airzone.es.md)*

| | |
|---|---|
| Module | intégré (`airzone_local`) |
| Connexion | réseau local et compte cloud |

## Comment l'ajouter

Intégré : ajouter le WebServer dans **Réglages › Modules › Airzone** par son adresse, ou se connecter avec le compte Airzone Cloud.

## Pris en charge

- Airzone WebServer (API locale), toutes les zones du système
- Compte Airzone Cloud

## À savoir

- Breezone n'appelle pas l'adresse de qualité d'air du WebServer : en version 4.27 elle le fait redémarrer. La qualité d'air est lue sur les zones.

## API utilisées

- **Locale** (WebServer, port 3000) : `POST /api/v1/hvac` pour lire, `PUT /api/v1/hvac` pour écrire,
  `POST /api/v1/webserver`. Le mode ne s'écrit que sur la zone maître d'un système ; Breezone s'en charge.
- **Airzone Cloud** (facultatif, avec votre compte) : import de l'organisation (en lecture seule) et
  programmations de l'application Airzone (l'API locale n'en a pas).

Merci à [`aioairzone`](https://github.com/Noltari/aioairzone) et
[`aioairzone-cloud`](https://github.com/Noltari/aioairzone-cloud) d'avoir documenté ces API.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
