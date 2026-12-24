# Installing Breezone on Proxmox VE

*[Version française](proxmox.fr.md) · [Back to the installation guide](README.md)*

| | For whom |
| --- | --- |
| **LXC container** (steps 1 to 5) | The lightest, for most homes: Breezone runs as a service, without Docker |
| **Virtual machine with Docker** ([step 6](#6-in-a-virtual-machine-with-docker)) | If you want Zigbee, Z-Wave or Matter, which run in containers of their own |

The commands are typed in the shell of the Proxmox host (*your node › Shell*), as `root`. `120` is
the number of the container: take a free one.

## 1. Create the container

Download the Debian 13 template:

```bash
pveam update
T=$(pveam available --section system | awk '/debian-13-standard/ {print $2}' | tail -n 1)
echo "$T"                       # debian-13-standard_…_amd64.tar.zst
pveam download local "$T"
```

Create the container and start it:

```bash
pct create 120 "local:vztmpl/$T" \
  --hostname breezone --unprivileged 1 --features nesting=1 \
  --cores 1 --memory 512 --swap 512 --rootfs local-lvm:4 \
  --net0 name=eth0,bridge=vmbr0,ip=dhcp \
  --timezone host --onboot 1
pct start 120
```

- `local-lvm` is the storage of the disk: replace it if yours has another name (`pvesm status`).
- `vmbr0` must be the bridge of your home network, the one your devices are on.
- `nesting=1` is needed by the systemd of Debian 13. The container stays unprivileged.

## 2. Install Breezone

Enter the container and install what the next steps use:

```bash
pct enter 120
apt update && apt install -y sudo curl openssl xxd ca-certificates tzdata
```

Then, still in the container, follow the guide without Docker:

1. [Download and check the archive](linux.md#2-download-and-check-the-archive), with the number of
   the [latest version](https://github.com/breezone-cloud/Breezone/releases/latest) in `V=`;
2. [Install](linux.md#3-install) the service.

`exit` goes back to the Proxmox host.

## 3. Open Breezone

Find the address of the container:

```bash
pct exec 120 -- hostname -I
```

Open `http://<that address>:8427`: see [First start](README.md#first-start). Reserve this address in
your router, so that the mobile app always finds Breezone.

## 4. Network

On the bridge of your home network, the container has its own address, like any machine of the home:
the network search and the devices that announce themselves work without any setting.

- **Devices on another VLAN**: announces do not cross VLANs. Add the devices by their address, or give
  the container a second network card on that VLAN (`--net1 name=eth1,bridge=vmbr0,tag=20,ip=dhcp`).
- **Proxmox firewall**: if it is on for this container, allow TCP port 8427 from the home network, and
  the UDP ports of your devices ([list](README.md#network)).

## 5. Updates and backup

- **Updates**: from Breezone, in *Settings › Breezone*, or [by hand](linux.md#4-updates). Debian is
  updated apart: `pct exec 120 -- bash -c "apt update && apt upgrade -y"`.
- **Backup**: the backup of Proxmox (*Datacenter › Backup*) keeps the whole container, data included.
  To make one now:

  ```bash
  vzdump 120 --storage local --mode stop --compress zstd
  ```

  `stop` stops Breezone while the copy is made. Keep the backups in a safe place: they hold the keys
  and the passwords Breezone stores.
- **Uninstall**: `pct stop 120`, then `pct destroy 120`. This deletes the data.

## 6. In a virtual machine, with Docker

1. Create a virtual machine (*Create VM*) with Debian 13: 2 cores, 2 GB of memory and 16 GB of disk
   are a good start, on the bridge of your home network (`vmbr0`).
2. In the machine, install [Docker](https://docs.docker.com/engine/install/debian/), then follow the
   [Docker guide](docker.md). The host network it uses is the one of the virtual machine, so the
   devices are found by themselves.
3. For a Zigbee or Z-Wave USB stick, give it to the machine: *Hardware › Add › USB Device › Use USB
   Vendor/Device ID*. Then see [MQTT, Zigbee and Z-Wave](README.md#mqtt-zigbee-and-z-wave-alpha).
   An adapter on the network needs none of this.
