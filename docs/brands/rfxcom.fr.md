# RFXCOM

*English: [rfxcom.md](rfxcom.md) · Español: [rfxcom.es.md](rfxcom.es.md)*

| | |
|---|---|
| Module | `rfxcom` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**. Brancher le RFXtrx sur un appareil qui met son port série sur le réseau. Avec ser2net : `connection: &rfx`, `accepter: tcp,10001`, `connector: serialdev,/dev/ttyUSB0,38400n81,local`. Donner l'adresse de cet appareil, et les noms des volets et des prises à piloter. Pour un volet Somfy : le mettre en programmation avec le bouton PROG de sa télécommande, puis presser « associer ».

## Pris en charge

- RFXtrx433E, RFXtrx433XL
- Volets et stores Somfy RTS
- Chacon DiO : prises, modules, télécommandes, détecteurs
- Sondes Oregon Scientific, La Crosse, Alecto, TFA
- Compteurs OWL, détecteurs X10 et Visonic

## À savoir

- Le RFXtrx est une clé USB : il faut un appareil qui mette son port série sur le réseau, comme un Raspberry Pi avec ser2net. Une sonde apparaît dès son deuxième message. Un volet Somfy RTS ne dit pas sa position : Breezone montre la dernière commande.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
