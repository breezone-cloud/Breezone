# Installer Breezone sur Mac

*[English version](mac.md) · [Retour au guide d'installation](README.fr.md)*

| | Avec Docker Desktop | Sans Docker, avec le script |
| --- | --- | --- |
| Pour | Essayer Breezone rapidement | Piloter toute la maison depuis le Mac |
| Appareils ajoutés par leur adresse | Oui | Oui |
| HomeKit, Sonos et autres appareils mDNS | Pas trouvés seuls | Oui |
| Tuya et Sonoff en local | Non, par leur cloud | Oui |
| Matter et Thread | Non | Oui |
| Zigbee et Z-Wave, contrôleur sur le réseau | Oui, par son adresse | Oui, par son adresse (avec Docker Desktop) |
| Zigbee et Z-Wave, clé USB | Non | Non |
| Démarrage avec le Mac | Oui, si Docker Desktop s'ouvre à la connexion | Non |
| Mises à jour | En téléchargeant la nouvelle image | En récupérant les sources |

Le Mac doit rester allumé, sans se mettre en veille. Pour une installation qui dure, préférez un NAS
ou une [machine Linux](linux.fr.md).

## Avec Docker Desktop

Docker Desktop fait tourner les conteneurs dans une machine virtuelle, qui a son propre réseau : les
annonces des appareils de la maison ne l'atteignent pas, même avec `network_mode: host`.

Installez [Docker Desktop](https://www.docker.com/products/docker-desktop/), puis, en remplaçant
`192.168.1.0/24` par votre réseau :

```bash
mkdir breezone && cd breezone
curl -fsSLO https://raw.githubusercontent.com/breezone-cloud/Breezone/main/docker-compose.yml
echo 'BREEZONE_SCAN_SUBNET=192.168.1.0/24' > .env
docker compose up -d
```

Ouvrez `http://localhost:8427` : voir [Premier démarrage](README.fr.md#premier-démarrage).

N'activez pas le profil `matter` : le serveur Matter démarre, mais ne peut pas joindre les appareils.

Pour mettre à jour : `docker compose pull && docker compose up -d`.

## Sans Docker, avec le script

`scripts/run.sh` construit Breezone depuis ses sources et le lance directement sur le Mac, où il voit
le réseau de la maison.

### 1. Prérequis

- Les outils d'Apple : `xcode-select --install`.
- [Rust](https://rustup.rs), installé avec `rustup`.
- [Node.js](https://nodejs.org) 24 ou plus récent.
- [Docker Desktop](https://www.docker.com/products/docker-desktop/), ouvert : seulement avec `--radio`,
  pour le Zigbee et le Z-Wave.

### 2. Lancer Breezone

```bash
git clone https://github.com/breezone-cloud/Breezone.git
cd Breezone
rustup target add wasm32-wasip2
(cd web && npm ci)
echo 'BREEZONE_WEATHER=1' > .env
./scripts/run.sh --real --radio
```

- `.env` : les [réglages](README.fr.md#réglages) ; la météo est coupée par défaut avec le script.
- `--real` : vos vrais appareils. Sans cette option, le script lance une fausse installation Airzone.
- `--radio` : Matter, Thread, Zigbee et Z-Wave. Sans elle, Docker n'est pas nécessaire.

Le premier lancement compile le serveur et tous les modules : comptez plusieurs minutes, les suivants
sont plus courts. Si macOS demande l'accès au réseau local ou les connexions entrantes, acceptez : sans cela,
Breezone ne trouve aucun appareil.

Ouvrez `http://localhost:5173` une fois l'adresse affichée. Dans l'application mobile, donnez
`http://<adresse-du-mac>:8427`.

Breezone tourne tant que la fenêtre du Terminal reste ouverte ; `Ctrl+C` l'arrête. Pour empêcher la
veille pendant ce temps : `caffeinate -is ./scripts/run.sh --real --radio`.

### 3. Matter et Thread

Le serveur Matter tourne directement sur le Mac, à l'adresse `127.0.0.1`, à donner au module Matter.
Il n'y a rien à installer pour Thread : macOS apprend lui-même les routes vers les réseaux Thread de
la maison.

### 4. Données et mises à jour

Tout est dans `data/dev`, y compris les clés des réseaux Zigbee, Z-Wave et Matter : copiez ce dossier,
Breezone arrêté, pour le sauvegarder. L'option `--reset` l'efface.

Pour mettre à jour, arrêtez Breezone, puis :

```bash
git pull
(cd web && npm ci)
./scripts/run.sh --real --radio
```
