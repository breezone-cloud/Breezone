# Modbus TCP

*English: [modbus_registers.md](modbus_registers.md) · Español: [modbus_registers.es.md](modbus_registers.es.md)*

| | |
|---|---|
| Module | `modbus_registers` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis donner l'adresse et le port de l'appareil ou de la passerelle, et choisir un compteur ou écrire la liste des registres.

## Pris en charge

- Tout appareil Modbus TCP : registres, bits, sorties
- Compteurs Eastron SDM120 et SDM630, derrière une passerelle RS-485

## À savoir

- Pour qui connaît la table Modbus de son appareil. Seuls les registres marqués « écriture » peuvent changer. Un appareil RS-485 passe par une passerelle vers Modbus TCP.
- Un registre par valeur, séparés par des points-virgules : nom, adresse, puis type, facteur, unité, limites, `écriture`.
- Exemple : `Ballon, 100, int16, 0.1, °C ; Consigne, 210, uint16, 0.1, °C, 5..30, écriture ; Pompe, c12, écriture`.
- Adresses : `100` ou `h100` (holding), `i100` (input), `c12` (coil), `d7` (entrée), `h40.3` (un bit). Types : `int16`, `uint16`, `int32`, `uint32`, `float32`. `swap` : mot faible en premier.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
