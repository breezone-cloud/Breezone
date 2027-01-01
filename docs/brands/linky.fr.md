# Linky (Enedis)

*English: [linky.md](linky.md) · Español: [linky.es.md](linky.es.md)*

| | |
|---|---|
| Module | `linky` |
| Connexion | service en ligne |

## Comment l'ajouter

1. Sur [conso.boris.sh](https://conso.boris.sh), donner votre accord à Enedis : vous recevez un jeton personnel.
2. Installer le module depuis **Réglages › Modules › Ajouter un module**.
3. Saisir le jeton et le numéro du compteur (PRM, 14 chiffres), écrit sur votre facture ou donné par la touche + du compteur.

## Pris en charge

- Consommation de chaque jour et à la demi-heure, et son coût à votre tarif
- Production injectée, pour un compteur qui la mesure

## À savoir

- Aucun boîtier n'est nécessaire : les relevés viennent d'Enedis, par Conso API. Les journées arrivent le lendemain.
- Pour les demi-heures, activer la collecte de la courbe de charge dans votre espace Enedis.
- Pour la puissance en direct, il faut un lecteur branché sur le compteur : voir [Linky (TIC)](linky_tic.fr.md).
- Les couleurs Tempo ont leur propre fiche : [Tempo et Tarif Bleu d'EDF](tempo.fr.md).

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
