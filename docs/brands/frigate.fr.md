# Frigate

*English: [frigate.md](frigate.md) · Español: [frigate.es.md](frigate.es.md)*

| | |
|---|---|
| Module | `frigate` |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**, ou donner l'adresse de Frigate. Sur son port `8971`, donner un utilisateur de Frigate (un administrateur, pour couper la détection et l'enregistrement). Son port `5000` n'en demande pas.

Pour le direct vidéo, la caméra doit être dans `go2rtc`, dans la configuration de Frigate, et le port `8554` ouvert.

## Pris en charge

- Frigate 0.14 et plus récents, sans broker MQTT
- Image, direct vidéo, mouvement et dernier objet reconnu de chaque caméra
- Une présence par objet suivi (personne, voiture, chien, colis…), sur chaque caméra et dans chaque zone, pour les automatismes
- Détection et enregistrement de chaque caméra, à activer ou couper

---

[← Toutes les marques](https://breezone.cloud/fr/integrations/)
