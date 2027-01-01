# EnOcean

*English: [enocean.md](enocean.md) · Español: [enocean.es.md](enocean.es.md)*

| | |
|---|---|
| Module | `enocean` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**. Brancher la clé EnOcean sur un appareil qui met son port série sur le réseau. Avec ser2net : `connection: &enocean`, `accepter: tcp,10001`, `connector: serialdev,/dev/ttyUSB0,57600n81,local`. Un capteur à bouton s'ajoute en pressant ce bouton ; les autres s'écrivent, une ligne chacun : numéro, profil, nom. Pour un récepteur : lui donner un nom, le mettre en apprentissage, puis presser « associer ».

## Pris en charge

- Clés USB 300, TCM 310
- NodOn : interrupteurs, sondes, contacts, modules, fil pilote
- Eltako : interrupteurs, sondes, contacts, récepteurs
- Hoppe SecuSignal, Permundo, Afriso, Thermokon

## À savoir

- La clé EnOcean se branche en USB : il faut un appareil qui mette son port série sur le réseau, comme un Raspberry Pi avec ser2net. Les têtes de radiateur et les messages chiffrés ne sont pas pris en charge.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
