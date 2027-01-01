# KNX

*English: [knx.md](knx.md) · Español: [knx.es.md](knx.es.md)*

| | |
|---|---|
| Module | `knx` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**. Coller l'export CSV des adresses de groupe d'ETS, ou écrire une ligne par appareil : `nom, sorte, adresse de commande, adresse d'état`. Sortes : lumière, variateur, prise, volet, thermostat, température, humidité, luminosité, puissance, mouvement, contact, fumée, fuite, scène, bouton.

## Pris en charge

- Interfaces et routeurs KNX IP : ABB, Gira, Hager, Jung, MDT, Schneider, Siemens, Weinzierl…

## À savoir

- Breezone lit la valeur de chaque adresse au démarrage, puis suit le bus. L'interface prête l'une de ses connexions : fermez ETS si elle n'en a qu'une. KNX IP Secure n'est pas pris en charge.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
