# Zigbee

*English: [zigbee.md](zigbee.md)*

| | |
|---|---|
| Module | `zigbee2mqtt`, `breezone-radio` container |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**. S'il n'est pas trouvé, l'ajouter par son adresse IP.

## 🟡 Probablement pris en charge

*Couverts par le module publié, pas encore essayés sur le vrai matériel.*

- Capteurs Zigbee par un SONOFF ZBBridge Pro sous Tasmota, voir [Tasmota](tasmota.fr.md)

## 🔜 À venir

*Développés sur la branche `alpha`, dans les prochaines versions.*

- Appareils Zigbee par Zigbee2MQTT, avec un coordinateur USB ou réseau (SMLIGHT, SONOFF, ConBee…)

## Installation (alpha)

Depuis un clone de la branche `alpha-gde`, avec un coordinateur réseau (un SMLIGHT SLZB, par
exemple) :

1. Lancez `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`.
2. Dans Breezone, Modules › Ajouter un module, choisissez Zigbee2MQTT : « Activer le Zigbee »
   propose les coordinateurs annoncés sur le réseau, ou demande leur adresse. Le module est ajouté
   dès que le Zigbee a démarré.

Les coordinateurs ne sont trouvés seuls que si Breezone est sur le réseau de la machine
(`network_mode: host`, avec alors `BREEZONE_ZIGBEE_HOST=127.0.0.1:8088` dans `.env`). Si le
coordinateur change d'adresse, donnez la nouvelle dans la fiche du module (carte « Coordinateur
Zigbee ») : le réseau et ses appareils sont gardés. Vous pouvez aussi mettre
`ZIGBEE_COORDINATOR=<adresse>` dans `.env` ; le jeton est alors donné par
`docker logs breezone-zigbee`.

Le Zigbee fait tourner [Zigbee2MQTT](https://www.zigbee2mqtt.io) dans le service `zigbee`, de l'image
radio qui porte aussi le Z-Wave et le serveur Matter. Détails (en anglais) dans [radio/README.md](../../radio/README.md).

---

[← Toutes les marques](README.fr.md)
