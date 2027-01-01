# Tempo et Tarif Bleu d'EDF

*English: [tempo.md](tempo.md) · Español: [tempo.es.md](tempo.es.md)*

| | |
|---|---|
| Modules | `edf`, `rte` |
| Connexion | service en ligne |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**. Le module `edf` ne demande aucun compte.

Le module `rte`, facultatif, prend la couleur des jours directement chez RTE :

1. Créer un compte gratuit sur [data.rte-france.com](https://data.rte-france.com).
2. Créer une application et l'abonner à l'API « Tempo Like Supply Contract ».
3. Copier l'ID client et l'ID secret de l'application dans **Réglages › Comptes et services**.

## Pris en charge

- Couleur Tempo du jour et du lendemain
- Prix du Tarif Bleu en option Base, Heures creuses et Tempo, pour chaque puissance souscrite
- Avec le module `rte` : jours rouges et blancs restants, comme conditions des automatismes

## À savoir

- Les prix sont ceux que publie la CRE, toutes taxes comprises.
- Sans le module `rte`, les couleurs viennent d'un relais public des données de RTE, api-couleur-tempo.fr.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
