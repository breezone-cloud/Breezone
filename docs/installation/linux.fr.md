# Installer Breezone sans Docker (Linux)

*[English version](linux.md) · [Retour au guide d'installation](README.fr.md)*

Breezone est aussi publié en archive : un serveur statique (aucune bibliothèque à installer),
l'interface web et les modules livrés avec Breezone. Il tourne sur n'importe quel Linux 64 bits,
comme un service du système, et voit directement le réseau de la maison : la recherche réseau,
HomeKit et les autres appareils mDNS marchent sans aucun réglage réseau.

## 1. Prérequis

- Linux 64 bits, `x86_64` (amd64) ou `aarch64` (arm64) : un mini-PC, un Raspberry Pi 4 ou 5 avec un
  système 64 bits, un NAS sous Linux. Les systèmes 32 bits ne sont pas pris en charge.
- systemd (Debian, Ubuntu, Raspberry Pi OS, Fedora…), pour lancer Breezone avec la machine.
- `curl`, `tar`, `openssl`, et les paquets habituels `ca-certificates` et `tzdata` (déjà là sur la
  plupart des systèmes).

Sur un Mac, suivez [Installer Breezone sur Mac](mac.fr.md). Windows n'a pas d'archive : utilisez
[Docker Desktop](docker.fr.md), ou construisez
Breezone depuis ses sources ([CONTRIBUTING.md](../../CONTRIBUTING.md), en anglais).

## 2. Télécharger et vérifier l'archive

Chaque version a une archive par architecture, signée avec la clé du projet, la même que celle des
mises à jour : `breezone-<version>-linux-<arch>.tar.gz` et sa `.sig`, sur la
[page des versions](https://github.com/breezone-cloud/Breezone/releases).

```bash
V=0.18.2                                    # la version à installer
A=$(uname -m | sed 's/x86_64/amd64/; s/aarch64/arm64/')
base=https://github.com/breezone-cloud/Breezone/releases/download/v$V
curl -fLO "$base/breezone-$V-linux-$A.tar.gz"
curl -fLO "$base/breezone-$V-linux-$A.tar.gz.sig"
```

Vérifiez la signature (conseillé). La clé publique du projet est
`tW6sRrUoLvF0Z6g3J1KgCX38zqNgFoQ2Oee7Q9dtDco=` ; le message signé donne la version,
l'architecture et le SHA-256 de l'archive :

```bash
{ printf '302a300506032b6570032100' | xxd -r -p; echo 'tW6sRrUoLvF0Z6g3J1KgCX38zqNgFoQ2Oee7Q9dtDco=' | base64 -d; } > breezone-key.der
printf 'breezone %s linux-%s\n%s\n' "$V" "$A" "$(sha256sum "breezone-$V-linux-$A.tar.gz" | cut -d' ' -f1)" > message
base64 -d < "breezone-$V-linux-$A.tar.gz.sig" > signature
openssl pkeyutl -verify -pubin -keyform DER -inkey breezone-key.der -rawin -in message -sigfile signature
```

Elle doit afficher `Signature Verified Successfully`. Sinon, n'installez pas l'archive. (`xxd`
vient avec `vim` ; il faut OpenSSL 3 pour Ed25519.)

## 3. Installer

```bash
sudo useradd --system --home-dir /var/lib/breezone --shell /usr/sbin/nologin breezone
sudo mkdir -p /opt/breezone /var/lib/breezone
sudo tar xzf "breezone-$V-linux-$A.tar.gz" -C /opt/breezone
sudo chown -R breezone:breezone /var/lib/breezone
```

`/opt/breezone` contient alors `breezone-server`, `web/` et `modules/` ; les données vont dans
`/var/lib/breezone`.

Créez le service, `/etc/systemd/system/breezone.service` :

```ini
[Unit]
Description=Breezone
Wants=network-online.target
After=network-online.target

[Service]
User=breezone
Group=breezone
ExecStart=/opt/breezone/breezone-server
Environment=BREEZONE_DATA_DIR=/var/lib/breezone
Environment=BREEZONE_WEB_DIR=/opt/breezone/web
Environment=BREEZONE_PORT=8427
Environment=TZ=Europe/Paris
Environment=RUST_LOG=info,tower_http=warn,sqlx=warn
Restart=on-failure
RestartSec=5
# Breezone n'écrit que dans son dossier de données.
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/var/lib/breezone

[Install]
WantedBy=multi-user.target
```

Les autres réglages s'ajoutent de la même façon, une ligne `Environment=` chacun : voir
[Réglages](README.fr.md#réglages).

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now breezone
systemctl status breezone
curl -s http://127.0.0.1:8427/health      # répond une fois Breezone prêt
journalctl -u breezone -f                 # les journaux
```

Ouvrez `http://<votre-serveur>:8427` : voir [Premier démarrage](README.fr.md#premier-démarrage). Si
la machine a un pare-feu, ouvrez le port TCP 8427 au réseau de la maison (par exemple
`sudo ufw allow from 192.168.1.0/24 to any port 8427 proto tcp`).

## 4. Mises à jour

- **Depuis Breezone** (*Réglages › Breezone*, administrateurs) : Breezone télécharge et vérifie la
  nouvelle version comme l'archive ci-dessus, la garde dans `/var/lib/breezone/versions/` et
  redémarre dessus ; `/opt/breezone` n'est pas touché. Voir [Mises à jour](README.fr.md#mises-à-jour).
- **À la main** : téléchargez et vérifiez la nouvelle archive (étape 2), puis

  ```bash
  sudo systemctl stop breezone
  sudo rm -rf /opt/breezone && sudo mkdir /opt/breezone
  sudo tar xzf "breezone-$V-linux-$A.tar.gz" -C /opt/breezone
  sudo systemctl start breezone
  ```

  Une version installée depuis l'interface, plus récente que `/opt/breezone`, continue de tourner :
  Breezone démarre toujours la plus récente des deux.

## 5. Sauvegarde

Tout est dans `/var/lib/breezone` : la base, le secret de signature, `data.key` (la clé des mots de
passe et appairages gardés : à garder avec la base), les versions et les modules installés.

```bash
sudo systemctl stop breezone
sudo tar czf breezone-sauvegarde.tgz -C /var/lib/breezone .
sudo systemctl start breezone
```

Pour restaurer : arrêtez Breezone, videz `/var/lib/breezone`, extrayez-y la sauvegarde,
`sudo chown -R breezone:breezone /var/lib/breezone`, puis relancez-le.

## 6. Venir de Docker

Le dossier de données est le même que le volume Docker. Arrêtez le conteneur, copiez le volume dans
le dossier de données, puis lancez le service :

```bash
docker compose down
docker run --rm -v breezone_data:/data -v "$PWD":/backup alpine tar czf /backup/breezone.tgz -C /data .
sudo tar xzf breezone.tgz -C /var/lib/breezone
sudo chown -R breezone:breezone /var/lib/breezone
sudo systemctl start breezone
```

Comptes, appareils, historique et appairages suivent ; l'application mobile continue de marcher si
l'adresse ne change pas.

## 7. Désinstaller

```bash
sudo systemctl disable --now breezone
sudo rm /etc/systemd/system/breezone.service
sudo rm -rf /opt/breezone
sudo rm -rf /var/lib/breezone          # efface les données : sauvegardez-les d'abord
sudo userdel breezone
```
