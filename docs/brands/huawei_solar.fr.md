# Huawei Solar

*English: [huawei_solar.md](huawei_solar.md) · Español: [huawei_solar.es.md](huawei_solar.es.md)*

| | |
|---|---|
| Module | `huawei_solar` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**.

## Pris en charge

- Onduleurs SUN2000, par le module SDongleA ou le Wi-Fi de l'onduleur : production, énergies, chaque entrée de panneaux
- Compteurs DTSU666-H et DDSU666-H
- Batteries LUNA2000 et LG RESU : charge, puissance, mode

## À savoir

- Activez Modbus TCP « sans restriction » avec l'application FusionSolar, connectée au Wi-Fi de l'onduleur avec le compte installateur (Paramètres › Paramètres de communication › Modbus TCP).
- L'onduleur n'accepte qu'une connexion à la fois : si un autre logiciel le lit déjà en Modbus TCP, arrêtez-le.
- Pour deux onduleurs derrière le même module, écrire leurs numéros Modbus : « 1, 2 ».

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
