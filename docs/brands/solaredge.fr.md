# SolarEdge

*English: [solaredge.md](solaredge.md) · Español: [solaredge.es.md](solaredge.es.md)*

| | |
|---|---|
| Module | `solaredge` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**.

## Pris en charge

- Onduleurs monophasés et triphasés, avec SetApp ou un écran : production, énergies, température
- Compteurs Modbus : réseau, production, consommation
- Batteries SolarEdge Home et LG RESU : charge, puissance, réserve réglable

## À savoir

- Modbus TCP est désactivé d'origine. Votre installateur l'active avec SetApp (Communication › Modbus TCP) ; sur un onduleur à écran, dans son menu Communication › LAN.
- L'onduleur n'accepte qu'une connexion à la fois : si un autre logiciel le lit déjà en Modbus TCP, arrêtez-le.
- Pour deux onduleurs en série, écrire « 1, 2 » dans le numéro Modbus.
- L'énergie du jour est celle qui sort de l'onduleur : ce que la batterie prend y compte quand elle le rend.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
