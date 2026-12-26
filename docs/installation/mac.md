# Installing Breezone on a Mac

*[Version française](mac.fr.md) · [Back to the installation guide](README.md)*

| | With Docker Desktop | Without Docker, with the script |
| --- | --- | --- |
| For | Trying Breezone quickly | Driving the whole home from the Mac |
| Devices added by their address | Yes | Yes |
| HomeKit, Sonos and other mDNS devices | Not found by themselves | Yes |
| Tuya and Sonoff on the local network | No, through their cloud | Yes |
| Matter and Thread | No | Yes |
| Zigbee and Z-Wave, controller on the network | Yes, by its address | Yes, by its address (with Docker Desktop) |
| Zigbee and Z-Wave, USB stick | No | No |
| Starts with the Mac | Yes, if Docker Desktop opens at login | No |
| Updates | By downloading the new image | By fetching the sources |

The Mac must stay on, without going to sleep. For an installation meant to last, prefer a NAS or a
[Linux machine](linux.md).

## With Docker Desktop

Docker Desktop runs the containers in a virtual machine, which has a network of its own: the announces
of the devices of the home do not reach it, even with `network_mode: host`.

Install [Docker Desktop](https://www.docker.com/products/docker-desktop/), then, with your network
instead of `192.168.1.0/24`:

```bash
mkdir breezone && cd breezone
curl -fsSLO https://raw.githubusercontent.com/breezone-cloud/Breezone/main/docker-compose.yml
echo 'BREEZONE_SCAN_SUBNET=192.168.1.0/24' > .env
docker compose up -d
```

Open `http://localhost:8427`: see [First start](README.md#first-start).

Do not turn the `matter` profile on: the Matter server starts, but cannot reach the devices.

To update: `docker compose pull && docker compose up -d`.

## Without Docker, with the script

`scripts/run.sh` builds Breezone from its sources and runs it directly on the Mac, where it sees the
home network.

### 1. Requirements

- Apple's tools: `xcode-select --install`.
- [Rust](https://rustup.rs), installed with `rustup`.
- [Node.js](https://nodejs.org) 24 or later.
- [Docker Desktop](https://www.docker.com/products/docker-desktop/), open: only with `--radio`, for
  Zigbee and Z-Wave.

### 2. Start Breezone

```bash
git clone https://github.com/breezone-cloud/Breezone.git
cd Breezone
rustup target add wasm32-wasip2
(cd web && npm ci)
echo 'BREEZONE_WEATHER=1' > .env
./scripts/run.sh --real --radio
```

- `.env`: the [settings](README.md#settings); the weather is off by default with the script.
- `--real`: your real devices. Without it, the script starts a fake Airzone installation.
- `--radio`: Matter, Thread, Zigbee and Z-Wave. Without it, Docker is not needed.

The first start compiles the server and all the modules: allow several minutes, the next ones are shorter.
If macOS asks for access to the local network or for incoming connections, accept: without it Breezone
finds no device.

Open `http://localhost:5173` once the address is shown. In the mobile app, give
`http://<address-of-the-mac>:8427`.

Breezone runs as long as the Terminal window stays open; `Ctrl+C` stops it. To prevent sleep meanwhile:
`caffeinate -is ./scripts/run.sh --real --radio`.

### 3. Matter and Thread

The Matter server runs directly on the Mac, at the address `127.0.0.1`, to give to the Matter module.
There is nothing to install for Thread: macOS learns the routes to the Thread networks of the home by
itself.

### 4. Data and updates

Everything is in `data/dev`, the keys of the Zigbee, Z-Wave and Matter networks included: copy this
folder, with Breezone stopped, to back it up. The `--reset` option deletes it.

To update, stop Breezone, then:

```bash
git pull
(cd web && npm ci)
./scripts/run.sh --real --radio
```
