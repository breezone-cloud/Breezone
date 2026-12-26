# Installing Breezone without Docker (Linux)

*[Version française](linux.fr.md) · [Back to the installation guide](README.md)*

Breezone is also published as an archive: one static server (no library to install), the web UI and
the modules that come with Breezone. It runs on any 64-bit Linux, as a service of the system, and
sees the home network directly: the network search, HomeKit and the other mDNS devices work without
any network setting.

## 1. Requirements

- Linux 64 bits, `x86_64` (amd64) or `aarch64` (arm64): a mini PC, a Raspberry Pi 4 or 5 with a
  64-bit system, a NAS that runs Linux. 32-bit systems are not supported.
- systemd (Debian, Ubuntu, Raspberry Pi OS, Fedora…), to start Breezone with the machine.
- `curl`, `tar`, `openssl`, and the usual `ca-certificates` and `tzdata` packages (already there on
  most systems).

On a Mac, follow [Installing Breezone on a Mac](mac.md). Windows has no archive: use
[Docker Desktop](docker.md), or build Breezone from its sources ([CONTRIBUTING.md](../../CONTRIBUTING.md)).

## 2. Download and check the archive

Each version has one archive per architecture, signed with the key of the project, the same that
signs the updates: `breezone-<version>-linux-<arch>.tar.gz` and its `.sig`, on the
[releases page](https://github.com/breezone-cloud/Breezone/releases).

```bash
V=0.18.2                                    # the version to install
A=$(uname -m | sed 's/x86_64/amd64/; s/aarch64/arm64/')
base=https://github.com/breezone-cloud/Breezone/releases/download/v$V
curl -fLO "$base/breezone-$V-linux-$A.tar.gz"
curl -fLO "$base/breezone-$V-linux-$A.tar.gz.sig"
```

Check the signature (recommended). The public key of the project is
`tW6sRrUoLvF0Z6g3J1KgCX38zqNgFoQ2Oee7Q9dtDco=`; the signed message names the version, the
architecture and the SHA-256 of the archive:

```bash
{ printf '302a300506032b6570032100' | xxd -r -p; echo 'tW6sRrUoLvF0Z6g3J1KgCX38zqNgFoQ2Oee7Q9dtDco=' | base64 -d; } > breezone-key.der
printf 'breezone %s linux-%s\n%s\n' "$V" "$A" "$(sha256sum "breezone-$V-linux-$A.tar.gz" | cut -d' ' -f1)" > message
base64 -d < "breezone-$V-linux-$A.tar.gz.sig" > signature
openssl pkeyutl -verify -pubin -keyform DER -inkey breezone-key.der -rawin -in message -sigfile signature
```

It must print `Signature Verified Successfully`. Otherwise, do not install the archive. (`xxd` comes
with `vim`; OpenSSL 3 is needed for Ed25519.)

## 3. Install

```bash
sudo useradd --system --home-dir /var/lib/breezone --shell /usr/sbin/nologin breezone
sudo mkdir -p /opt/breezone /var/lib/breezone
sudo tar xzf "breezone-$V-linux-$A.tar.gz" -C /opt/breezone
sudo chown -R breezone:breezone /var/lib/breezone
```

`/opt/breezone` then holds `breezone-server`, `web/` and `modules/`; the data go to
`/var/lib/breezone`.

Create the service, `/etc/systemd/system/breezone.service`:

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
# Breezone only writes to its data folder.
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/var/lib/breezone

[Install]
WantedBy=multi-user.target
```

Other settings go the same way, one `Environment=` line each: see [Settings](README.md#settings).

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now breezone
systemctl status breezone
curl -s http://127.0.0.1:8427/health      # answers once Breezone is ready
journalctl -u breezone -f                 # the logs
```

Open `http://<your-server>:8427`: see [First start](README.md#first-start). If the machine has a
firewall, open TCP port 8427 to the home network (`sudo ufw allow from 192.168.1.0/24 to any port
8427 proto tcp`, for instance).

## 4. Updates

- **From Breezone itself** (*Settings › Breezone*, administrators): Breezone downloads and checks the
  new version like the archive above, keeps it in `/var/lib/breezone/versions/` and restarts on it;
  `/opt/breezone` is not touched. See [Updates](README.md#updates).
- **By hand**: download and check the new archive (step 2), then

  ```bash
  sudo systemctl stop breezone
  sudo rm -rf /opt/breezone && sudo mkdir /opt/breezone
  sudo tar xzf "breezone-$V-linux-$A.tar.gz" -C /opt/breezone
  sudo systemctl start breezone
  ```

  A version installed from the web UI that is newer than `/opt/breezone` keeps running: Breezone
  always starts the newest of the two.

## 5. Backup

Everything is in `/var/lib/breezone`: the database, the signing secret, `data.key` (the key of the
stored passwords and pairings: keep it with the database), the installed versions and modules.

```bash
sudo systemctl stop breezone
sudo tar czf breezone-backup.tgz -C /var/lib/breezone .
sudo systemctl start breezone
```

To restore, stop Breezone, empty `/var/lib/breezone`, extract the backup into it,
`sudo chown -R breezone:breezone /var/lib/breezone`, and start it again.

## 6. Moving from Docker

The data folder is the same as the Docker volume. Stop the container, copy the volume into the data
folder, then start the service:

```bash
docker compose down
docker run --rm -v breezone_data:/data -v "$PWD":/backup alpine tar czf /backup/breezone.tgz -C /data .
sudo tar xzf breezone.tgz -C /var/lib/breezone
sudo chown -R breezone:breezone /var/lib/breezone
sudo systemctl start breezone
```

Accounts, devices, history and pairings come along; the mobile app keeps working if the address
stays the same.

## 7. Uninstall

```bash
sudo systemctl disable --now breezone
sudo rm /etc/systemd/system/breezone.service
sudo rm -rf /opt/breezone
sudo rm -rf /var/lib/breezone          # deletes the data: back it up first
sudo userdel breezone
```
