# OCPP

*English: [ocpp.md](ocpp.md) · Español: [ocpp.es.md](ocpp.es.md)*

| | |
|---|---|
| Module | `ocpp` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**. Il n'y a rien à remplir. Breezone affiche l'adresse du serveur OCPP (`ws://<adresse de Breezone>:8427/link/ocpp`) : la donner à la borne, dans son application ou celle de l'installateur. La première borne qui se connecte est ajoutée.

## Pris en charge

- Toute borne OCPP 1.6 (JSON) dont l'adresse du serveur se règle : ABB Terra AC, Alfen Eve, Autel MaxiCharger, EVBox, EV Expert, Schneider EVlink…
- Lancer et arrêter la charge, intensité, énergie à ajouter, badges acceptés

## À savoir

- Ajoutez le module, puis donnez à la borne, dans son application, l'adresse du serveur OCPP affichée par Breezone. Une borne n'a qu'un seul serveur OCPP : elle quitte celui d'avant. OCPP 1.6 seulement.
- Sans mot de passe, la borne ne peut se connecter que depuis le réseau local.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
