# Bluetooth

*English: [bluetooth.md](bluetooth.md)*

| | |
|---|---|
| Module | `bluetooth` |
| Connexion | réseau local, par un relais |

## Comment l'ajouter

Breezone n'écoute pas lui-même le Bluetooth : un appareil de la maison, à portée des capteurs, lui transmet ce qu'il entend.

**Avec un ESP32 sous ESPHome**, ajouter à sa configuration :

```yaml
esp32_ble_tracker:
bluetooth_proxy:
```

**Avec un Shelly** de 2e génération ou plus (Plus, Pro, Gen3, Gen4) branché sur le secteur, activer le Bluetooth dans ses réglages. Breezone y met un petit script, `breezone-bluetooth`, et le retire avec le module.

Installer ensuite le module depuis **Réglages › Modules › Ajouter un module**, et donner l'adresse du relais (plusieurs : séparées par des virgules). Les capteurs apparaissent dès qu'ils parlent ; un bouton, à son premier appui.

Un capteur chiffré apparaît avec son adresse, qui sert à donner sa clé dans les réglages du module : `54:48:E6:8F:80:A5=231d39c1…`.

## 🔜 À venir

*Dans les prochaines versions.*

- Shelly BLU Button, BLU Door/Window, BLU Motion, BLU H&T, BLU RC Button 4, BLU Wall Switch 4
- Capteurs au format BTHome v2 : b-parasite, thermomètres avec le firmware ATC/pvvx, montages maison

## Bon à savoir

- Un ESP32 ne sert qu'un client à la fois, le dernier qui demande : s'il relaie déjà le Bluetooth vers un autre logiciel, celui-ci ne reçoit plus rien.
- Un Shelly protégé par un mot de passe ne peut pas servir de relais.
- Les capteurs BTHome des voisins peuvent apparaître aussi : ils s'écartent dans les réglages du module.
- Un appui triple n'est pas repris.
- Un message Bluetooth non chiffré peut être imité par quelqu'un à portée : ne pas s'en servir pour ouvrir une porte.
- Les capteurs Xiaomi, Govee, Inkbird et ThermoPro, qui ont leur propre format, ne sont pas encore lus.

---

[← Toutes les marques](https://breezone.cloud/integrations.html?lang=fr)
