# Linky (TIC)

*English: [linky_tic.md](linky_tic.md) · Español: [linky_tic.es.md](linky_tic.es.md)*

| | |
|---|---|
| Module | `linky_tic` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis donner l'adresse et le port du lecteur.

## Pris en charge

- Compteurs Linky en mode historique ou standard, base, heures creuses, Tempo, EJP
- Lecteurs TIC qui envoient la trame telle quelle en TCP : ser2net sur un Raspberry Pi, ESP8266 ou ESP32 en pont série

## À savoir

- Il faut un lecteur branché sur les bornes I1 et I2 du compteur, qui envoie ses trames en TCP. Le mode du compteur, historique ou standard, est reconnu tout seul. Le mode standard, plus complet (tension, injection solaire), se demande gratuitement à votre fournisseur.
- Le module [Linky](linky.fr.md) donne, lui, l'historique de votre consommation, avec un jour de retard : les deux se complètent.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
