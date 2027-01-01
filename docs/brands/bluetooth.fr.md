# Bluetooth

*English: [bluetooth.md](bluetooth.md) · Español: [bluetooth.es.md](bluetooth.es.md)*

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

Un capteur chiffré apparaît avec son adresse, qui sert à donner sa clé dans les réglages du module : `54:48:E6:8F:80:A5=231d39c1…`. La clé d'un capteur Xiaomi (sa « bind key ») est créée à son ajout dans l'appli Xiaomi Home, et gardée dans le compte Xiaomi : une fois ce compte relié (**Compte Xiaomi**, sur la page du module), Breezone la trouve tout seul. Après l'ajout d'un nouveau capteur dans l'appli, utiliser **Tester** sur le compte.

## Pris en charge

- Shelly BLU Button, BLU Door/Window, BLU Motion, BLU H&T, BLU RC Button 4, BLU Wall Switch 4
- Capteurs au format BTHome v2 : b-parasite, thermomètres avec le firmware ATC/pvvx, montages maison

- Xiaomi Mijia, et les capteurs de son appli (Qingping, Linptech, Yeelight, Miaomiaoce, HHCC) : thermomètres (LYWSDCGQ, LYWSD02, LYWSD03MMC, MJWSD05MMC, CGG1, CGDK2…), ouverture (MCCGQ02HL, MS1BB, CGH1), mouvement (RTCGQ02LM, HS1BB, XMPIRO2SXS), présence (ES3, ES5BB, XMOSB01XS), fuite, fumée, plantes (Flower Care), boutons, balances
- Govee : thermomètres (H5051, H5052, H5071, H5072, H5074, H5075, H5100 à H5108, H5110, H5112, H5129, H5140, H5174, H5177, H5178, H5179), sondes de cuisson (H5055, H5181 à H5185, H5191, H5198), boutons (H5122, H5125, H5126), ouverture (H5123), mouvement (H5121), vibration (H5124), présence (H5127, H5130)
- Inkbird : IBS-TH, IBS-TH2, IBS-P01B, IBS-P02B, ITH-11-B, ITH-13-B, ITH-21-B, IAM-T2, sondes de cuisson iBBQ
- ThermoPro : TP357, TP358, TP359, TP393 et autres des séries TP35 et TP39, TP59, sondes de cuisson TP96x et TP97x

## Bon à savoir

- Un ESP32 ne sert qu'un client à la fois, le dernier qui demande : s'il relaie déjà le Bluetooth vers un autre logiciel, celui-ci ne reçoit plus rien.
- Un Shelly protégé par un mot de passe ne peut pas servir de relais.
- Les capteurs des voisins peuvent apparaître aussi : ils s'écartent dans les réglages du module.
- Un appui triple et la rotation d'une molette ne sont pas repris.
- Un message Bluetooth non chiffré peut être imité par quelqu'un à portée : ne pas s'en servir pour ouvrir une porte.
- Certains capteurs Govee, Inkbird et ThermoPro ne donnent leur nom ou leurs mesures que si on les leur demande : l'ESP32 doit écouter en mode actif (le réglage par défaut d'`esp32_ble_tracker`).
- Certains capteurs de mouvement n'annoncent pas la fin : elle vient après 2 minutes sans autre mouvement.
- Les serrures et bracelets Xiaomi ne sont pas lus, ni les capteurs auxquels il faut se connecter (Inkbird IAM-T1, IHT-2PB, INT-11P-B, IDT-34c-B).

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
