# Installer Breezone avec Docker

*[English version](docker.md) · [Retour au guide d'installation](README.fr.md)*

La façon la plus simple : une seule image contient le serveur, l'interface web, l'API de
l'application mobile et les modules livrés avec Breezone. Elle tourne sur n'importe quelle machine
Linux 64 bits du réseau de la maison (un NAS, un Raspberry Pi avec un système 64 bits, un mini-PC),
dans 300 Mo de mémoire au plus.

Sur un NAS Synology, suivez plutôt le guide pas à pas : [synology.md](synology.md).

## 1. Prérequis

- Docker 20.10 ou plus récent, avec Compose (`docker compose`).
- Une machine `linux/amd64` ou `linux/arm64`. Les systèmes 32 bits (ancien Raspberry Pi OS, NAS
  ARMv7) ne sont pas pris en charge.
- La machine sur le même réseau que vos appareils.

## 2. Lancer Breezone

Créez un dossier `breezone` contenant ce `docker-compose.yml` :

```yaml
services:
  breezone:
    image: ghcr.io/breezone-cloud/breezone:latest
    container_name: breezone
    restart: unless-stopped
    # Réseau de l'hôte : Breezone trouve tout seul les appareils de votre réseau.
    network_mode: host
    environment:
      TZ: Europe/Paris
      # BREEZONE_PORT: "8427"   # si le port 8427 est déjà pris
    volumes:
      - breezone_data:/data
    mem_limit: 300m

volumes:
  breezone_data:
```

Puis, dans ce dossier :

```bash
docker compose up -d
docker compose logs -f breezone   # Ctrl+C pour quitter les journaux
```

Sans Compose, la même chose en une commande :

```bash
docker run -d --name breezone --restart unless-stopped --network host \
  -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/breezone-cloud/breezone:latest
```

Ouvrez `http://<votre-serveur>:8427` : voir [Premier démarrage](README.fr.md#premier-démarrage).

## 3. Image et tags

L'image est publiée sur GitHub Container Registry, pour `linux/amd64` et `linux/arm64` :
`ghcr.io/breezone-cloud/breezone`.

| Tag | Ce qu'il suit |
| --- | --- |
| `latest` | La dernière version stable |
| `0.18` | La dernière version d'une série (`0.18.x`) |
| `0.18.2` | Une version, jamais déplacée |
| `beta` | Toutes les versions, bêtas comprises (`0.19.0-beta.1`) |

> L'image s'appelait d'abord `ghcr.io/emmanuelvinas/breezone`. Ce nom reçoit encore les nouvelles
> versions pendant un temps : remplacez-le par `ghcr.io/breezone-cloud/breezone` dans votre fichier
> compose dès que possible (le volume de données reste le même).

## 4. Réseau

Avec `network_mode: host`, Breezone voit votre réseau comme n'importe quel programme de la machine :
la recherche réseau trouve les appareils, et les accessoires HomeKit, les enceintes Sonos et les
autres appareils mDNS répondent.

Avec Docker Desktop (macOS, Windows), le réseau de l'hôte n'est pas celui de la maison. Publiez
plutôt le port, et donnez à Breezone le réseau à parcourir :

```yaml
    # à la place de network_mode: host
    ports:
      - "8427:8427"
    environment:
      BREEZONE_SCAN_SUBNET: 192.168.1.0/24
```

La recherche réseau marche alors par adresse, mais les appareils trouvés par mDNS (HomeKit,
certaines enceintes et télévisions) restent hors de portée : ajoutez-les par leur adresse, ou
préférez une machine Linux. Sur un Mac, voir [Installer Breezone sur Mac](mac.fr.md).

## 5. Mises à jour

- **Depuis Breezone** (*Réglages › Breezone*, administrateurs) : Breezone télécharge la nouvelle
  version, vérifie sa signature, sauvegarde la base et redémarre dessus. Le conteneur n'est pas
  recréé. Voir [Mises à jour](README.fr.md#mises-à-jour).
- **Avec Docker** : `docker compose pull && docker compose up -d`. Tirer une nouvelle image de temps
  en temps met aussi à jour le système de l'image (Alpine, certificats). Pour rester sur une version,
  remplacez `latest` par son numéro.

## 6. Sauvegarde et déménagement

Tout est dans le volume `breezone_data` : la base, le secret de signature, `data.key` (la clé des
mots de passe et appairages gardés : à garder avec la base), les versions et les modules installés.

```bash
# Sauvegarde, dans breezone.tgz du dossier courant
docker run --rm -v breezone_data:/data -v "$PWD":/backup alpine tar czf /backup/breezone.tgz -C /data .

# Restauration (Breezone arrêté)
docker compose down
docker run --rm -v breezone_data:/data -v "$PWD":/backup alpine sh -c "rm -rf /data/* && tar xzf /backup/breezone.tgz -C /data"
docker compose up -d
```

Le conteneur tourne sous l'utilisateur `10001`. Un dossier de la machine monté à la place du volume
(`./data:/data`) doit lui être accessible en écriture : `sudo chown -R 10001:10001 ./data`.

## 7. Services facultatifs

Le [`docker-compose.yml` complet](../../docker-compose.yml) du dépôt ajoute, derrière des profils
Compose :

- `cloudflared` (profil `tunnel`) : l'accès à distance sans ouvrir de port, voir
  [Accès à distance](README.fr.md#accès-à-distance-sans-vpn) ;
- un faux WebServer Airzone pour essayer Breezone sans matériel (profil `demo`).

### Matter, Thread, Zigbee et Z-Wave (alpha)

Le même fichier lance aussi les radios, sur une machine Linux. À la place du fichier de l'étape 2, en
remplaçant `192.168.1.0/24` par votre réseau :

```bash
mkdir breezone && cd breezone
curl -fsSLO https://raw.githubusercontent.com/breezone-cloud/Breezone/main/docker-compose.yml
cat > .env <<'EOF'
COMPOSE_PROFILES=matter
BREEZONE_SCAN_SUBNET=192.168.1.0/24
EOF
docker compose up -d
```

| Service | Conteneur | Démarre |
| --- | --- | --- |
| `zigbee` | `breezone-zigbee` | Toujours, en attente jusqu'à son activation dans Breezone |
| `radio` (Z-Wave) | `breezone-radio` | Toujours, en attente jusqu'à son activation dans Breezone |
| `matter` | `breezone-matter` | Avec le profil `matter` |
| `thread` | `breezone-thread` | Avec le profil `matter` |

- `.env` est propre à chaque machine : créez-le à côté de `docker-compose.yml`, les mises à jour n'y
  touchent pas. Les autres réglages sont dans [`.env.sample`](../../.env.sample).
- `docker compose --profile matter up -d` active le même profil sans `.env`, mais l'option est à
  répéter à chaque commande (`pull`, `up`, `down`).
- Matter et Thread demandent IPv6 sur le réseau local. Ils ne marchent pas avec Docker Desktop : sur
  un Mac, utilisez [le script](mac.fr.md#sans-docker-avec-le-script).

Il reste à ajouter les modules dans Breezone : voir [Matter et Thread](../brands/matter.fr.md),
[Zigbee](../brands/zigbee.fr.md) et [Z-Wave](../brands/zwave.fr.md).

## 8. Désinstaller

```bash
docker compose down
docker volume rm breezone_data   # efface les données : sauvegardez-les d'abord
```
