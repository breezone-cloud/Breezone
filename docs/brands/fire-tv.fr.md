# Fire TV

*English: [fire-tv.md](fire-tv.md) · Español: [fire-tv.es.md](fire-tv.es.md)*

| | |
|---|---|
| Module | `firetv` |
| Connexion | réseau local |

## Comment l'ajouter

1. Allumer le Fire TV avec sa télécommande.
2. Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**. S'il n'est pas trouvé, l'ajouter par son adresse IP.
3. Saisir le code à 4 chiffres affiché sur le téléviseur.

Pour aller plus loin, activer le **débogage ADB** du Fire TV : **Paramètres › Ma Fire TV › Options pour les développeurs**. Si ce menu n'apparaît pas, appuyer sept fois sur le nom de l'appareil dans **À propos**. Le téléviseur demande alors s'il autorise Breezone : cocher « Toujours autoriser ».

## Pris en charge

- Fire TV Stick, Stick Lite, Stick 4K, Stick 4K Max, Fire TV Cube, téléviseurs Fire TV : allumage et mise en veille, applications installées, touches de la télécommande
- Avec le débogage ADB : application en cours, lecture ou pause, touches de volume

## Bon à savoir

- Sans le débogage ADB, l'état allumé ou en veille n'est pas toujours juste : un Fire TV allumé avec sa télécommande peut rester affiché en veille. Pour un automatisme déclenché par le téléviseur, activer le débogage ADB.
- La question d'autorisation n'est posée qu'une fois. En cas de refus, retirer le Fire TV de Breezone et l'ajouter à nouveau.
- Le débogage ADB ouvre le Fire TV aux appareils du réseau que l'on a autorisés : ne pas l'activer sur un réseau partagé.
- Le niveau du volume n'est pas connu : il se change par les touches.
- Les modèles sous Vega OS (Fire TV Stick 4K Select) n'ont pas ADB.

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
