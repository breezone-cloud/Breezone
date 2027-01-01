# Zigbee

*English: [zigbee.md](zigbee.md) · Español: [zigbee.es.md](zigbee.es.md)*

| | |
|---|---|
| Module | `zigbee2mqtt`, conteneur `breezone-radio` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**. S'il n'est pas trouvé, l'ajouter par son adresse IP.

## Pris en charge

- Capteurs Zigbee par un SONOFF ZBBridge Pro sous Tasmota, voir [Tasmota](tasmota.fr.md)
- Appareils Zigbee par Zigbee2MQTT, avec un coordinateur USB ou réseau (SMLIGHT, SONOFF, ConBee…)

## Installation (alpha)

Avec le [`docker-compose.yml`](../../docker-compose.yml) du dépôt, sur Linux ou Docker Desktop (sur un
Mac, voir aussi [Installer Breezone sur Mac](../installation/mac.fr.md)) :

1. Une clé USB (Linux seulement) se donne au service `zigbee`, par `devices` dans
   `docker-compose.yml`. Un coordinateur réseau (un SMLIGHT SLZB, par exemple) ne demande rien.
2. Lancez `docker compose up -d` : le service `zigbee` démarre avec Breezone, sans profil.
3. Dans Breezone, Modules › Ajouter un module, choisissez Zigbee2MQTT : « Activer le Zigbee »
   propose les coordinateurs annoncés sur le réseau, ou demande leur adresse. Le module est ajouté
   dès que le Zigbee a démarré.

Les coordinateurs ne sont trouvés seuls que si Breezone est sur le réseau de la machine
(`network_mode: host`, avec alors `BREEZONE_ZIGBEE_HOST=127.0.0.1:8088` dans `.env`). Si le
coordinateur change d'adresse, donnez la nouvelle dans la fiche du module (carte « Coordinateur
Zigbee ») : le réseau et ses appareils sont gardés.

Vous pouvez aussi mettre `ZIGBEE_COORDINATOR=<adresse>` dans `.env`. Le jeton à donner à Breezone est
alors celui de `ZIGBEE_TOKEN` ou, à défaut, un jeton tiré au premier démarrage :

```bash
docker exec breezone-zigbee sed -n 's/^  auth_token: //p' /app/data/configuration.yaml
```

Le Zigbee fait tourner [Zigbee2MQTT](https://www.zigbee2mqtt.io) dans le service `zigbee`, de l'image
radio qui porte aussi le Z-Wave et le serveur Matter. Détails (en anglais) dans [radio/README.md](../../radio/README.md).

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
