# Z-Wave

*English: [zwave.md](zwave.md) · Español: [zwave.es.md](zwave.es.md)*

| | |
|---|---|
| Module | `mqtt`, conteneur `breezone-radio` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**. S'il n'est pas trouvé, l'ajouter par son adresse IP.

## Pris en charge

- Appareils Z-Wave par une clé USB et le pont du conteneur `breezone-radio`

## Installation (alpha)

Le Z-Wave tourne dans le conteneur radio, avec [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (Rust), et passe par le broker MQTT de Breezone.

1. Pour une clé USB, confiez-la au service `radio` (`devices` dans `docker-compose.yml`). Un contrôleur sur le réseau (ser2net) n'a besoin de rien.
2. Dans Breezone, Modules › Ajouter un module, choisissez MQTT : « Z-Wave (alpha) » demande le contrôleur (`/dev/…` ou `tcp://adresse:port`), allume le broker et ajoute le module MQTT.
3. Ajoutez les appareils depuis le contrôleur Z-Wave, dans l'onglet Réseau du module (inclusion simple, PIN S2 ou SmartStart).

Essayé pour l'instant avec le simulateur de zwave-bridge seulement.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
