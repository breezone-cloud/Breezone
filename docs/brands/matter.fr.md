# Matter · Thread

*English: [matter.md](matter.md)*

| | |
|---|---|
| Module | `matter`, `breezone-radio` container |
| Connexion | réseau local |

## Comment l'ajouter

Installer le module depuis **Réglages › Modules › Ajouter un module**, puis **Rechercher sur le réseau**. S'il n'est pas trouvé, l'ajouter par son adresse IP.

## 🔜 À venir

*Développés sur la branche `alpha`, dans les prochaines versions.*

- Appareils Matter en Wi-Fi, Ethernet et Thread (appairage avec le code Matter)
- Routes Thread vers un routeur de bordure existant

## À savoir

- Matter et Thread tournent dans le conteneur optionnel `breezone-radio`, à côté du serveur.

## Installation (alpha)

Breezone pilote les appareils Matter par un [serveur Matter](https://github.com/matter-js/matterjs-server) à part, qui tient le réseau Matter et tourne dans la même image que le Zigbee et le Z-Wave (`breezone-radio`) ; le module Matter s'y connecte. Il faut un hôte Linux avec IPv6 sur le réseau local, et environ 300 Mo de mémoire. Aucune certification ni compte tiers n'est nécessaire.

1. Mettre `COMPOSE_PROFILES=matter` dans `.env`.
2. Lancer `docker compose up -d`.
3. Dans Breezone, Modules › Ajouter un module, choisir Matter avec l'adresse `host.docker.internal` (proposée d'office).
4. Dans l'onglet du module, « Ajouter un appareil » avec son code Matter.

Le serveur Matter n'a **pas de mot de passe** : il n'écoute donc que sur le réseau interne de Docker (`172.17.0.1`). Si ce réseau a une autre adresse chez vous, ou pour ouvrir la page du serveur depuis votre navigateur, mettez `MATTER_LISTEN=<adresse>` dans `.env` ; `0.0.0.0` l'ouvre à tout votre réseau, jamais à Internet. Pour l'instant il n'ajoute que des appareils déjà sur le réseau, par exemple partagés depuis une autre application (pas d'appairage Bluetooth), et les appareils Thread demandent un routeur de bordure Thread.

**Les appareils Thread** passent par le routeur de bordure déjà présent dans la maison (une enceinte, un boîtier TV, un coordinateur en mode routeur de bordure) : ajoutez-les à son application, puis partagez-les avec Breezone grâce au code qu'elle donne. Certains noyaux de NAS ignorent la route vers le réseau Thread que les routeurs de bordure annoncent, ce qui laisse ces appareils injoignables ; le service `thread`, lancé avec le même profil, pose lui-même ces routes (l'onglet Réseau du module Matter et `docker logs breezone-thread` les listent). Il tourne sur le réseau de l'hôte avec les droits `NET_ADMIN` et `NET_RAW` et prend quelques Mo. Pour n'écouter que certaines interfaces, mettez `THREAD_INTERFACES=eth0` dans `.env`.

---

[← Toutes les marques](README.fr.md)
