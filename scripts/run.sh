#!/usr/bin/env bash
# Breezone without Docker, from the sources (development, and Macs: docs/installation/mac.md): fake Airzone + Breezone server (cargo) + web UI (Vite, hot reload).
#
#   ./scripts/run.sh            # http://localhost:5173 (Vite) → proxies /api to :8427
#   ./scripts/run.sh --reset    # start from an empty database (data/dev)
#   ./scripts/run.sh --real     # no fake Airzone: use BREEZONE_* from .env (real WebServers)
#   ./scripts/run.sh --modules  # also one fake module of each kind (lights, shutters, energy…), added
#                               # for the admin (BREEZONE_ADMIN_USER / _PASSWORD, admin / motdepasse1)
#   ./scripts/run.sh --radio    # also the radio containers (Docker): Zigbee2MQTT on :8088-8091 (one per network) and Z-Wave,
#                               # turned on from Breezone as in production, and the Matter server on
#                               # :5580 (natively with Node on macOS, where Docker has no network of the host)
#   (the modules shipped with Breezone, which drive the hardware, are always built and packed into
#   data/dev-modules, as in the image; `--shipped` is still accepted)
#   BREEZONE_DEV_PORT=8091 ./scripts/run.sh   # server on another port (e.g. for the mobile E2E test)
#   BREEZONE_DEV_DATA=data/screenshots ./scripts/run.sh --reset --modules   # a fresh demonstration home

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="${SCRIPT_DIR}/.."
cd "${PROJECT_DIR}"

FAKE=true
RESET=false
MODULES=false
RADIO=false
for arg in "$@"; do
  case $arg in
    --reset) RESET=true ;;
    --real) FAKE=false ;;
    --modules) MODULES=true ;;
    --radio) RADIO=true ;;
    --shipped) ;;
    -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
    *) echo "Unknown option: $arg" >&2; exit 1 ;;
  esac
done

if [ -f .env ]; then
  set -a
  # shellcheck source=../.env
  source .env
  set +a
fi

# BREEZONE_DEV_DATA: another database (screenshots on a fresh one, without your own data).
DATA_DIR="${BREEZONE_DEV_DATA:-${PROJECT_DIR}/data/dev}"
# Absolute: the server runs from server/.
case "${DATA_DIR}" in /*) ;; *) DATA_DIR="$(pwd)/${DATA_DIR}" ;; esac
if [ "${RESET}" = "true" ]; then
  rm -rf "${DATA_DIR}"
  echo "▸ Database reset"
fi
mkdir -p "${DATA_DIR}"

PIDS=()
CONTAINERS=()
cleanup() {
  kill "${PIDS[@]}" 2>/dev/null || true
  [ "${#CONTAINERS[@]}" -gt 0 ] && docker stop "${CONTAINERS[@]}" > /dev/null 2>&1 || true
}
trap cleanup EXIT INT TERM

DEV_PORT="${BREEZONE_DEV_PORT:-8427}"
export BREEZONE_PORT="${DEV_PORT}" BREEZONE_DATA_DIR="${DATA_DIR}" BREEZONE_WEB_DIR="${PROJECT_DIR}/web/dist"
export BREEZONE_DEV_SERVER="http://localhost:${DEV_PORT}"
if [ "${FAKE}" = "true" ]; then
  echo "▸ Fake Airzone WebServer :3000 + fake Airzone Cloud :3900 (demo@breezone.local / demo-password)"
  MOCK_DEVICES=""
  # With the modules, the weather too (Open-Meteo is asked for the city of the installation).
  [ "${MODULES}" = "true" ] && export BREEZONE_WEATHER="${BREEZONE_WEATHER:-1}" BREEZONE_FORECAST_SOLAR_URL="http://127.0.0.1:3106"
  [ "${MODULES}" = "true" ] && MOCK_DEVICES=3100 && echo "▸ Fake modules :3100-3110 (Shelly, Hue, Trydan, Renson, Tasmota, ESPHome, Forecast.Solar, Zigbee bridge, Fronius, Shelly on pilot wires, Plex) and a Sonos speaker :1400"
  (cd server && MOCK_PORT=3000 MOCK_CLOUD_PORT=3900 MOCK_DEVICES_PORT="${MOCK_DEVICES}" cargo run -q --bin mock-airzone) &
  PIDS+=($!)
  export BREEZONE_AIRZONE_CLOUD_URL="http://127.0.0.1:3900" BREEZONE_SCAN_SUBNET="127.0.0.0/30" BREEZONE_POLL_INTERVAL_SECS=5
fi

if [ "${RADIO}" = "true" ]; then
  command -v docker > /dev/null || { echo "--radio needs Docker" >&2; exit 1; }
  # The image of the radio containers: the published one of radio/VERSION, or a local build
  # (RADIO_IMAGE=breezone-radio RADIO_VERSION=local after `docker build -t breezone-radio:local radio`).
  RADIO_REF="${RADIO_IMAGE:-ghcr.io/breezone-cloud/breezone-radio}:${RADIO_VERSION:-$(cat radio/VERSION)}"
  # radio/VERSION raised: the image is published once pushed.
  if ! docker image inspect "${RADIO_REF}" > /dev/null 2>&1 && ! docker pull -q "${RADIO_REF}" > /dev/null 2>&1; then
    echo "No image ${RADIO_REF} (not published yet?): RADIO_VERSION=<a published one>, or" >&2
    echo "  docker build -t breezone-radio:local radio && RADIO_IMAGE=breezone-radio RADIO_VERSION=local" >&2
    exit 1
  fi
  # The folder Breezone and the containers share (/radio-setup in production), and their data:
  # the keys of the Zigbee and Z-Wave networks and the Matter fabric (--reset deletes them too).
  RADIO_DIR="${DATA_DIR}/radio"
  mkdir -p "${RADIO_DIR}/setup/zigbee" "${RADIO_DIR}/setup/zwave" "${RADIO_DIR}/setup/thread" "${RADIO_DIR}/zigbee" "${RADIO_DIR}/zwave" "${RADIO_DIR}/matter"
  ZIGBEE_PORT="${ZIGBEE_HTTP_PORT:-8088}"
  echo "▸ Radio containers (${RADIO_REF}): Zigbee :${ZIGBEE_PORT}-$((ZIGBEE_PORT + 3)), Z-Wave"
  # host.docker.internal: Breezone's MQTT broker, on this machine, for Z-Wave.
  radio() {
    local name="breezone-dev-$1"; shift
    docker rm -f "${name}" > /dev/null 2>&1 || true
    docker run -d --rm --name "${name}" --add-host=host.docker.internal:host-gateway -e TZ="${TZ:-Europe/Paris}" \
      -v "${RADIO_DIR}/setup:/app/setup" "$@" > /dev/null
    CONTAINERS+=("${name}")
  }
  # One port per Zigbee network (up to four), the first on ZIGBEE_PORT.
  radio zigbee -p "127.0.0.1:${ZIGBEE_PORT}-$((ZIGBEE_PORT + 3)):8080-8083" -v "${RADIO_DIR}/zigbee:/app/data" "${RADIO_REF}" zigbee
  radio zwave -v "${RADIO_DIR}/zwave:/app/zwave" "${RADIO_REF}" zwave
  export BREEZONE_ZIGBEE_SETUP="${RADIO_DIR}/setup/zigbee" BREEZONE_ZIGBEE_HOST="127.0.0.1:${ZIGBEE_PORT}"
  export BREEZONE_ZWAVE_SETUP="${RADIO_DIR}/setup/zwave" BREEZONE_ZWAVE_MQTT_HOST="host.docker.internal"
  export BREEZONE_THREAD_SETUP="${RADIO_DIR}/setup/thread"
  # Matter needs the network of the host (IPv6, mDNS). It listens on this machine only, without
  # a password: the Matter source of Breezone is given 127.0.0.1:5580.
  if [ "$(uname)" = "Linux" ]; then
    echo "▸ Matter server :5580 and Thread routes (containers, network of the host)"
    radio matter --network host -e LISTEN_ADDRESS=127.0.0.1 -v "${RADIO_DIR}/matter:/data" "${RADIO_REF}" matter
    radio thread --network host --cap-add NET_ADMIN --cap-add NET_RAW "${RADIO_REF}" thread
  else
    command -v npm > /dev/null || { echo "--radio needs Node.js for the Matter server" >&2; exit 1; }
    # The version of the image (radio/Dockerfile); macOS adds the routes to Thread networks itself.
    MATTER_VERSION="$(sed -n 's/^ARG MATTER_SERVER_VERSION=//p' radio/Dockerfile)"
    MATTER_DIR="${PROJECT_DIR}/data/matter-server-${MATTER_VERSION}"
    if [ ! -f "${MATTER_DIR}/node_modules/matter-server/dist/esm/MatterServer.js" ]; then
      echo "▸ Installing matter-server ${MATTER_VERSION} → ${MATTER_DIR}"
      mkdir -p "${MATTER_DIR}"
      (cd "${MATTER_DIR}" && npm install --omit=dev --no-audit --no-fund --silent "matter-server@${MATTER_VERSION}")
    fi
    echo "▸ Matter server :5580 (Node, log in ${RADIO_DIR}/matter.log)"
    STORAGE_PATH="${RADIO_DIR}/matter" LISTEN_ADDRESS=127.0.0.1 \
      node --enable-source-maps "${MATTER_DIR}/node_modules/matter-server/dist/esm/MatterServer.js" > "${RADIO_DIR}/matter.log" 2>&1 &
    PIDS+=($!)
    # In place of the thread service: the routes macOS learnt from the border routers (a /64 of
    # unique local addresses through a link-local router), as thread-routes leaves them for Breezone.
    THREAD_SETUP="${RADIO_DIR}/setup/thread"
    (
      while :; do
        netstat -rn -f inet6 | awk '$1 ~ /^f[cd][0-9a-f]*:.*\/64$/ && $2 ~ /^fe80::/ && $3 ~ /G/ { sub(/%.*/, "", $2); print $1, $2, $4, "-" }' > "${THREAD_SETUP}/routes.new"
        mv "${THREAD_SETUP}/routes.new" "${THREAD_SETUP}/routes"
        touch "${THREAD_SETUP}/ready"
        sleep 30
      done
    ) &
    PIDS+=($!)
  fi
  # The Matter server and the Zigbee container answer on this machine (development builds only).
  export BREEZONE_MODULES_LOOPBACK=1
fi

{
  # The same list as the image (Dockerfile, SHIPPED_MODULES).
  SHIPPED_MODULES="$(sed -n 's/^ARG SHIPPED_MODULES="\(.*\)"/\1/p' Dockerfile)"
  SHIPPED_DIR="${PROJECT_DIR}/data/dev-modules"
  echo "▸ Shipped modules (${SHIPPED_MODULES}) → ${SHIPPED_DIR}"
  rm -rf "${SHIPPED_DIR}" && mkdir -p "${SHIPPED_DIR}"
  # shellcheck disable=SC2046
  (cd modules && cargo build -q --release --target wasm32-wasip2 $(for m in ${SHIPPED_MODULES}; do printf -- '-p breezone-module-%s ' "$m"; done))
  for m in ${SHIPPED_MODULES}; do
    (cd server && cargo run -q --bin module-publish -- pack "../modules/$m/manifest.json" "../modules/target/wasm32-wasip2/release/breezone_module_$m.wasm" "${SHIPPED_DIR}") > /dev/null
  done
  rm -f "${SHIPPED_DIR}"/*.message
  export BREEZONE_MODULES_DEV="${SHIPPED_DIR}"
  # The fake devices answer on this machine: the modules may reach it (development builds only).
  [ "${FAKE}" = "true" ] && export BREEZONE_MODULES_LOOPBACK=1
}

echo "▸ Breezone server :${DEV_PORT}"
(cd server && cargo run -q --bin breezone-server) &
PIDS+=($!)

until curl -sf "http://localhost:${DEV_PORT}/health" > /dev/null 2>&1; do sleep 1; done
if [ "${MODULES}" = "true" ] && [ "${FAKE}" = "true" ]; then
  ADMIN_USER="${BREEZONE_ADMIN_USER:-admin}" ADMIN_PASSWORD="${BREEZONE_ADMIN_PASSWORD:-motdepasse1}"
  # A new database: the admin first, as the first-run page would.
  curl -sf -X POST "http://localhost:${DEV_PORT}/api/setup" -H 'Content-Type: application/json' \
    -d "{\"username\":\"${ADMIN_USER}\",\"password\":\"${ADMIN_PASSWORD}\"}" > /dev/null 2>&1 || true
  python3 scripts/demo-modules.py "http://localhost:${DEV_PORT}" "${ADMIN_USER}" "${ADMIN_PASSWORD}" 3100 "${DATA_DIR}/breezone.db" || true
fi
echo "▸ Web UI (Vite) → http://localhost:5173"
(cd web && npm run dev -- --host) &
PIDS+=($!)
wait
