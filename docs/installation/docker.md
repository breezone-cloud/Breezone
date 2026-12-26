# Installing Breezone with Docker

*[Version française](docker.fr.md) · [Back to the installation guide](README.md)*

The simplest way: one image holds the server, the web UI, the API of the mobile app and the modules
that come with Breezone. It runs on any 64-bit Linux machine of your home network (a NAS, a
Raspberry Pi with a 64-bit system, a mini PC), within 300 MB of memory.

On a Synology NAS, follow the step-by-step guide instead (in French): [synology.md](synology.md).

## 1. Requirements

- Docker 20.10 or later, with Compose (`docker compose`).
- A `linux/amd64` or `linux/arm64` machine. 32-bit systems (old Raspberry Pi OS, ARMv7 NAS) are not
  supported.
- The machine on the same network as your devices.

## 2. Start Breezone

Create a `breezone` folder with this `docker-compose.yml`:

```yaml
services:
  breezone:
    image: ghcr.io/breezone-cloud/breezone:latest
    container_name: breezone
    restart: unless-stopped
    # Host network: Breezone finds the devices of your network by itself.
    network_mode: host
    environment:
      TZ: Europe/Paris
      # BREEZONE_PORT: "8427"   # if port 8427 is already taken
    volumes:
      - breezone_data:/data
    mem_limit: 300m

volumes:
  breezone_data:
```

Then, in that folder:

```bash
docker compose up -d
docker compose logs -f breezone   # Ctrl+C to leave the logs
```

Without Compose, the same in one command:

```bash
docker run -d --name breezone --restart unless-stopped --network host \
  -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/breezone-cloud/breezone:latest
```

Open `http://<your-server>:8427`: see [First start](README.md#first-start).

## 3. Image and tags

The image is published on GitHub Container Registry, for `linux/amd64` and `linux/arm64`:
`ghcr.io/breezone-cloud/breezone`.

| Tag | What it follows |
| --- | --- |
| `latest` | The latest stable version |
| `0.18` | The latest version of a minor line (`0.18.x`) |
| `0.18.2` | One version, never moved |
| `beta` | Every version, betas included (`0.19.0-beta.1`) |

> The image was first published as `ghcr.io/emmanuelvinas/breezone`. That name still receives the
> new versions for a while: replace it with `ghcr.io/breezone-cloud/breezone` in your compose file
> when you can (the data volume stays the same).

## 4. Network

With `network_mode: host`, Breezone sees your network like any program of the machine: the network
search finds the devices, and HomeKit accessories, Sonos speakers and the other mDNS devices answer.

On Docker Desktop (macOS, Windows) the host network is not your home network. Publish the port
instead, and give Breezone the network to search:

```yaml
    # instead of network_mode: host
    ports:
      - "8427:8427"
    environment:
      BREEZONE_SCAN_SUBNET: 192.168.1.0/24
```

The network search then works by address, but the devices found by mDNS (HomeKit, some speakers and
TVs) cannot be reached: add them by their address, or prefer a Linux machine. On a Mac, see
[Installing Breezone on a Mac](mac.md).

## 5. Updates

- **From Breezone itself** (*Settings › Breezone*, administrators): Breezone downloads the new version,
  checks its signature, backs up the database and restarts on it. The container is not recreated.
  See [Updates](README.md#updates).
- **With Docker**: `docker compose pull && docker compose up -d`. Pulling a new image from time to
  time also updates the system of the image (Alpine, certificates). To stay on a version, replace
  `latest` with its number.

## 6. Backup and moving

Everything is in the `breezone_data` volume: the database, the signing secret, `data.key` (the key of
the stored passwords and pairings: keep it with the database), the installed versions and modules.

```bash
# Backup, into breezone.tgz in the current folder
docker run --rm -v breezone_data:/data -v "$PWD":/backup alpine tar czf /backup/breezone.tgz -C /data .

# Restore (Breezone stopped)
docker compose down
docker run --rm -v breezone_data:/data -v "$PWD":/backup alpine sh -c "rm -rf /data/* && tar xzf /backup/breezone.tgz -C /data"
docker compose up -d
```

The container runs as user `10001`. A folder of the machine mounted instead of the volume
(`./data:/data`) must be writable by it: `sudo chown -R 10001:10001 ./data`.

## 7. Optional services

The repository's [full `docker-compose.yml`](../../docker-compose.yml) adds, behind Compose profiles:

- `cloudflared` (profile `tunnel`): remote access without opening a port, see
  [Remote access](README.md#remote-access-without-vpn);
- a fake Airzone WebServer for trying Breezone without hardware (profile `demo`).

### Matter, Thread, Zigbee and Z-Wave (alpha)

The same file also runs the radios, on a Linux machine. In place of the file of step 2, with your own
network instead of `192.168.1.0/24`:

```bash
mkdir breezone && cd breezone
curl -fsSLO https://raw.githubusercontent.com/breezone-cloud/Breezone/main/docker-compose.yml
cat > .env <<'EOF'
COMPOSE_PROFILES=matter
BREEZONE_SCAN_SUBNET=192.168.1.0/24
EOF
docker compose up -d
```

| Service | Container | Starts |
| --- | --- | --- |
| `zigbee` | `breezone-zigbee` | Always, waiting until it is turned on in Breezone |
| `radio` (Z-Wave) | `breezone-radio` | Always, waiting until it is turned on in Breezone |
| `matter` | `breezone-matter` | With the `matter` profile |
| `thread` | `breezone-thread` | With the `matter` profile |

- `.env` belongs to each machine: create it beside `docker-compose.yml`, updates leave it alone. The
  other settings are in [`.env.sample`](../../.env.sample).
- `docker compose --profile matter up -d` turns the same profile on without `.env`, but the option
  has to be repeated with every command (`pull`, `up`, `down`).
- Matter and Thread need IPv6 on the local network. They do not work with Docker Desktop: on a Mac,
  use [the script](mac.md#without-docker-with-the-script).

Then add the modules in Breezone: see [Matter and Thread](../brands/matter.md),
[Zigbee](../brands/zigbee.md) and [Z-Wave](../brands/zwave.md).

## 8. Uninstall

```bash
docker compose down
docker volume rm breezone_data   # deletes the data: back it up first
```
