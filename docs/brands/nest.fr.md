# Google Nest

*English: [nest.md](nest.md)*

| | |
|---|---|
| Module | `nest` |
| Connexion | compte cloud |

## Comment l'ajouter

Google demande un projet à votre nom, et un paiement unique de 5 $.

1. Sur [console.nest.google.com/device-access](https://console.nest.google.com/device-access), avec le compte Google des thermostats (un compte personnel, pas Google Workspace), accepter les conditions et régler les 5 $.
2. Sur [console.cloud.google.com](https://console.cloud.google.com), créer un projet et activer l'API **Smart Device Management**.
3. Dans **Google Auth Platform**, remplir l'écran de consentement (type externe), puis le **publier** depuis la page **Audience**. Laissée en test, l'application perd l'accès au bout de 7 jours. La vérification par Google n'est pas nécessaire pour un usage personnel.
4. Y créer un client OAuth de type **Application Web**, avec l'adresse de retour `https://www.google.com`.
5. Revenir sur Device Access, créer un projet avec cet ID client, sans activer les événements, et copier l'ID du projet.
6. Dans Breezone, installer le module **Google Nest** depuis **Réglages › Modules › Ajouter un module**, puis remplir **Réglages › Comptes et services** et ouvrir le lien d'autorisation. Cocher la maison et ses thermostats. À la fin, le navigateur arrive sur Google : copier son adresse dans **Code**.

## 🔜 À venir

*Dans les prochaines versions.*

- Nest Learning Thermostat (3e et 4e génération), Nest Thermostat E, Nest Thermostat : marche, mode, consigne, Eco, ventilateur, température et humidité de la pièce

## Bon à savoir

- Tout passe par le service de Google, lu chaque minute. Google accepte 5 ordres par minute et 100 par heure pour un thermostat.
- Régler une consigne ou choisir un mode quitte le mode Eco, qui sinon garde ses propres températures.
- En mode chaud et froid, la consigne affichée est le milieu des deux ; la régler déplace les deux.
- Google ne donne ni les plannings, ni l'eau chaude, ni le mode absent.
- Les Nest Learning Thermostat de 1re et 2e génération ne sont plus reliés au service de Google depuis octobre 2025.
- Les caméras, les sonnettes et les détecteurs Nest Protect ne sont pas pris en charge.

---

[← Toutes les marques](https://breezone.cloud/integrations.html?lang=fr)
