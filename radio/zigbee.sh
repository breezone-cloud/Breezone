#!/bin/sh
# Zigbee in its container: one Zigbee2MQTT per network, up to four, each on a coordinator of its own.
# Each starts once it has a configuration, the one already in its data folder, or one written from
# Breezone's request (or, for the first network, ZIGBEE_COORDINATOR: the address of a network
# coordinator). A configuration already there is never rewritten, but for the coordinator's address:
# it holds the key of the Zigbee network. Zigbee2MQTT writes the generated keys into it.
#
# Network 1 keeps the folders it always had; network N (2 to 4) has `network-N` in each of them, its
# web interface on port 8079 + N and its own MQTT topic on the container's broker.
set -eu
root_data=${ZIGBEE_DATA:-/app/data}
# Shared with Breezone, which leaves there which coordinator to use (settings › Zigbee).
root_setup=${ZIGBEE_SETUP:-/app/setup/zigbee}
NETWORKS="1 2 3 4"

folder_of() {
    if [ "$2" = 1 ]; then echo "$1"; else echo "$1/network-$2"; fi
}

for n in $NETWORKS; do
    mkdir -p "$(folder_of "$root_data" "$n")" "$(folder_of "$root_setup" "$n")"
    chown 10001 "$(folder_of "$root_setup" "$n")" 2>/dev/null || true
    rm -f "$(folder_of "$root_setup" "$n")/configured"
done
touch "$root_setup/ready"

# Network $1, from waiting for its coordinator to running Zigbee2MQTT; run in a subshell of its own.
network() {
    n=$1
    data=$(folder_of "$root_data" "$n")
    setup=$(folder_of "$root_setup" "$n")
    config=$data/configuration.yaml
    port=$((8079 + n))
    topic=zigbee2mqtt
    [ "$n" = 1 ] || topic=zigbee2mqtt-$n
    child=
    trap 'if [ -n "$child" ]; then kill -TERM "$child" 2>/dev/null; wait "$child"; fi; exit 0' TERM INT

    coordinator= channel= adapter= token=
    if [ "$n" = 1 ]; then
        coordinator=${ZIGBEE_COORDINATOR:-} channel=${ZIGBEE_CHANNEL:-} adapter=${ZIGBEE_ADAPTER:-} token=${ZIGBEE_TOKEN:-}
    fi
    if [ ! -f "$config" ] && [ -z "$coordinator" ]; then
        [ "$n" = 1 ] && echo "Zigbee: waiting for a coordinator (from Breezone or ZIGBEE_COORDINATOR) or for $config."
        while [ ! -f "$config" ] && [ ! -f "$setup/request" ]; do
            sleep 2 &
            wait $!
        done
        if [ ! -f "$config" ]; then
            # Read line by line, never run: the values are checked below.
            while IFS='=' read -r key value; do
                case $key in
                    COORDINATOR) coordinator=$value ;;
                    CHANNEL) channel=$value ;;
                    ADAPTER) adapter=$value ;;
                    TOKEN) token=$value ;;
                esac
            done < "$setup/request"
        fi
    fi

    if [ ! -f "$config" ] && [ -n "$coordinator" ]; then
        case $coordinator in *:*) ;; *) coordinator=$coordinator:6638 ;; esac
        [ -n "$token" ] || token=$(head -c 18 /dev/urandom | base64 | tr '+/' '-_')
        for value in "$coordinator" "$token" "${adapter:=zstack}" "${channel:=11}"; do
            case $value in *[!A-Za-z0-9._:=-]*)
                # Set aside: the place is free again, and Breezone no longer waits for it.
                [ -f "$setup/request" ] && mv "$setup/request" "$setup/refused"
                echo "Zigbee $n: forbidden character in a setting, request refused" >&2
                exit 1 ;;
            esac
        done
        umask 077
        # Breezone talks to the web interface; the broker is the container's own.
        cat > "$config" <<YAML
mqtt:
  base_topic: $topic
  server: mqtt://127.0.0.1:1883
serial:
  port: tcp://$coordinator
  adapter: $adapter
frontend:
  enabled: true
  port: $port
  auth_token: '$token'
advanced:
  pan_id: GENERATE
  ext_pan_id: GENERATE
  network_key: GENERATE
  channel: $channel
YAML
        # The token is a secret: never in the log. Breezone gave it; set by hand, it is in the configuration.
        echo "Zigbee $n: configuration written (the token of the web interface is frontend.auth_token in $config)."
    fi

    touch "$setup/configured"

    # Settings the container owns, over those of the configuration (which may come from
    # zigbee2mqtt-rs, the stack of the radio container before): its own broker and topic, the web
    # interface Breezone talks to.
    export ZIGBEE2MQTT_DATA="$data"
    export ZIGBEE2MQTT_CONFIG_MQTT_SERVER=mqtt://127.0.0.1:1883
    export ZIGBEE2MQTT_CONFIG_MQTT_BASE_TOPIC="$topic"
    export ZIGBEE2MQTT_CONFIG_FRONTEND_ENABLED=true
    export ZIGBEE2MQTT_CONFIG_FRONTEND_PORT="$port"
    export ZIGBEE2MQTT_CONFIG_FRONTEND_PACKAGE=zigbee2mqtt-windfront

    while :; do
        move
        now=$(current)
        printf 'COORDINATOR=%s\nCHANNEL=%s\n' "$now" "$(channel_now)" > "$setup/coordinator.new" && mv "$setup/coordinator.new" "$setup/coordinator"
        (cd /app/zigbee/node_modules/zigbee2mqtt && exec node index.js) &
        child=$!
        # A new address is watched for while Zigbee2MQTT runs.
        while kill -0 "$child" 2>/dev/null && [ ! -f "$setup/move" ]; do
            sleep 2 &
            wait $!
        done
        if [ -f "$setup/move" ]; then
            kill -TERM "$child" 2>/dev/null
            wait "$child" || true
            child=
            continue
        fi
        # Zigbee2MQTT stops when it cannot reach its coordinator: it starts again after a while,
        # with a new address if Breezone left one meanwhile.
        wait "$child" || echo "Zigbee $n: Zigbee2MQTT stopped ($?), starting again in 10 s" >&2
        child=
        sleep 10 &
        wait $!
    done
}

# The network's channel as configured, for Breezone to start another network elsewhere.
channel_now() {
    sed -n "s|^  channel: ['\"]\{0,1\}\([0-9]*\)['\"]\{0,1\}\$|\1|p" "$config" | head -n 1
}

# The coordinator's address as configured, for Breezone to show (none for a USB stick).
current() {
    # Zigbee2MQTT may quote the value when it writes the file again.
    sed -n "s|^  port: ['\"]\{0,1\}tcp://\([A-Za-z0-9.:-]*\)['\"]\{0,1\}\$|\1|p" "$config" | head -n 1
}

# A new address left by Breezone (settings › Zigbee): only the port line changes, the network and
# its key stay as they are.
move() {
    [ -f "$setup/move" ] || return 0
    to=$(sed -n 's/^COORDINATOR=//p' "$setup/move" | head -n 1)
    rm -f "$setup/move"
    case $to in *:*) ;; *) to=$to:6638 ;; esac
    case $to in
        :* | *[!A-Za-z0-9.:-]*) echo "Zigbee $n: refused coordinator address: $to" >&2; return 0 ;;
    esac
    if [ -z "$(current)" ]; then
        echo "Zigbee $n: the coordinator is not on the network, its address is left as it is." >&2
        return 0
    fi
    umask 077
    sed "s|^  port: ['\"]\{0,1\}tcp://.*\$|  port: tcp://$to|" "$config" > "$config.new" && mv "$config.new" "$config"
    echo "Zigbee $n: coordinator now at $to."
}

mosquitto -c /app/mosquitto.conf &
broker=$!

networks=
for n in $NETWORKS; do
    network "$n" &
    networks="$networks $!"
done
# shellcheck disable=SC2086 # one pid per word
trap 'kill -TERM $networks 2>/dev/null; wait $networks; kill -TERM "$broker" 2>/dev/null; exit 0' TERM INT
wait
