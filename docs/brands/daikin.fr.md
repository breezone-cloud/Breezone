# Daikin

*English: [daikin.md](daikin.md) · Español: [daikin.es.md](daikin.es.md)*

| | |
|---|---|
| Modules | `daikin` (réseau local) et `daikin_onecta` (appli Onecta) |
| Connexion | réseau local ou compte cloud |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**. S'il n'est pas trouvé, l'ajouter par son adresse IP.

Pour les appareils de l'appli Onecta, utiliser le module `daikin_onecta`, qui passe par l'API officielle de Daikin :

1. Sur [developer.cloud.daikineurope.com](https://developer.cloud.daikineurope.com), s'inscrire avec l'e-mail et le mode de connexion de votre compte Onecta.
2. Créer une application, avec l'adresse de retour `https://192.0.2.1/breezone`. Cette page n'existe pas, exprès : seule son adresse est utile.
3. Dans **Réglages › Comptes et services**, saisir l'ID client et le secret, ouvrir le lien d'autorisation, donner son accord, puis copier l'adresse de la page qui ne s'affiche pas dans « Code ».

## Pris en charge

- Adaptateurs Wi-Fi BRP069A et BRP069B (Daikin Online Controller)
- Unités murales avec Wi-Fi intégré de la même génération (Emura, Stylish, Perfera avant 2021)
- Climatiseurs de l'appli Onecta : marche, mode, consigne, vitesse de ventilation, températures de la pièce et extérieure
- Pompes à chaleur Altherma de l'appli Onecta : zones, température d'eau ou décalage de la loi d'eau, eau chaude

## À savoir

- Les unités de l'appli Onecta (2021 et après) ne répondent que par le cloud Daikin.
- Daikin accepte 200 requêtes par jour : Breezone lit les appareils environ toutes les 12 minutes et garde des requêtes pour vos ordres. Un réglage fait depuis Breezone se voit tout de suite.
- Les volets d'air, les plannings, l'historique d'énergie et les purificateurs d'air d'Onecta ne sont pas encore pris en charge.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
