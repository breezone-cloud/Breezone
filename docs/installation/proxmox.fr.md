# Installer Breezone sur Proxmox VE

*[English version](proxmox.md) · [Retour au guide d'installation](README.fr.md)*

| | Pour qui |
| --- | --- |
| **Conteneur LXC** (étapes 1 à 5) | Le plus léger, pour la plupart des maisons : Breezone tourne comme un service, sans Docker |
| **Machine virtuelle avec Docker** ([étape 6](#6-dans-une-machine-virtuelle-avec-docker)) | Si vous voulez le Zigbee, le Z-Wave ou Matter, qui tournent dans leurs propres conteneurs |

Les commandes se tapent dans le shell de l'hôte Proxmox (*votre nœud › Shell*), en `root`. `120` est
le numéro du conteneur : prenez-en un libre.

## 1. Créer le conteneur

Téléchargez le modèle Debian 13 :

```bash
pveam update
T=$(pveam available --section system | awk '/debian-13-standard/ {print $2}' | tail -n 1)
echo "$T"                       # debian-13-standard_…_amd64.tar.zst
pveam download local "$T"
```

Créez le conteneur et démarrez-le :

```bash
pct create 120 "local:vztmpl/$T" \
  --hostname breezone --unprivileged 1 --features nesting=1 \
  --cores 1 --memory 512 --swap 512 --rootfs local-lvm:4 \
  --net0 name=eth0,bridge=vmbr0,ip=dhcp \
  --timezone host --onboot 1
pct start 120
```

- `local-lvm` est le stockage du disque : remplacez-le si le vôtre a un autre nom (`pvesm status`).
- `vmbr0` doit être le pont du réseau de la maison, celui où sont vos appareils.
- `nesting=1` est nécessaire au systemd de Debian 13. Le conteneur reste non privilégié.

## 2. Installer Breezone

Entrez dans le conteneur et installez ce qu'utilisent les étapes suivantes :

```bash
pct enter 120
apt update && apt install -y sudo curl openssl xxd ca-certificates tzdata
```

Puis, toujours dans le conteneur, suivez le guide sans Docker :

1. [Télécharger et vérifier l'archive](linux.fr.md#2-télécharger-et-vérifier-larchive), avec le numéro
   de la [dernière version](https://github.com/breezone-cloud/Breezone/releases/latest) dans `V=` ;
2. [Installer](linux.fr.md#3-installer) le service.

`exit` ramène à l'hôte Proxmox.

## 3. Ouvrir Breezone

Trouvez l'adresse du conteneur :

```bash
pct exec 120 -- hostname -I
```

Ouvrez `http://<cette adresse>:8427` : voir [Premier démarrage](README.fr.md#premier-démarrage).
Réservez cette adresse dans votre box, pour que l'application mobile retrouve toujours Breezone.

## 4. Réseau

Sur le pont du réseau de la maison, le conteneur a sa propre adresse, comme n'importe quelle machine :
la recherche réseau et les appareils qui s'annoncent marchent sans aucun réglage.

- **Appareils sur un autre VLAN** : les annonces ne passent pas d'un VLAN à l'autre. Ajoutez les
  appareils par leur adresse, ou donnez au conteneur une deuxième carte réseau sur ce VLAN
  (`--net1 name=eth1,bridge=vmbr0,tag=20,ip=dhcp`).
- **Pare-feu de Proxmox** : s'il est actif pour ce conteneur, ouvrez le port TCP 8427 au réseau de la
  maison, et les ports UDP de vos appareils ([liste](README.fr.md#réseau)).

## 5. Mises à jour et sauvegarde

- **Mises à jour** : depuis Breezone, dans *Réglages › Breezone*, ou
  [à la main](linux.fr.md#4-mises-à-jour). Debian se met à jour à part :
  `pct exec 120 -- bash -c "apt update && apt upgrade -y"`.
- **Sauvegarde** : celle de Proxmox (*Centre de données › Sauvegarde*) garde tout le conteneur, données
  comprises. Pour en faire une tout de suite :

  ```bash
  vzdump 120 --storage local --mode stop --compress zstd
  ```

  `stop` arrête Breezone le temps de la copie. Gardez les sauvegardes en lieu sûr : elles contiennent
  les clés et les mots de passe que Breezone conserve.
- **Désinstaller** : `pct stop 120`, puis `pct destroy 120`. Les données sont effacées.

## 6. Dans une machine virtuelle, avec Docker

1. Créez une machine virtuelle (*Créer une VM*) avec Debian 13 : 2 cœurs, 2 Go de mémoire et 16 Go de
   disque sont un bon départ, sur le pont du réseau de la maison (`vmbr0`).
2. Dans la machine, installez [Docker](https://docs.docker.com/engine/install/debian/), puis suivez le
   [guide Docker](docker.fr.md). Le réseau de l'hôte qu'il utilise est celui de la machine virtuelle :
   les appareils sont donc trouvés tout seuls.
3. Pour une clé USB Zigbee ou Z-Wave, donnez-la à la machine : *Matériel › Ajouter › Périphérique USB*,
   par son identifiant (fabricant et appareil). Voir ensuite
   [MQTT, Zigbee et Z-Wave](README.fr.md#mqtt-zigbee-et-z-wave-alpha). Un adaptateur sur le réseau n'a
   pas besoin de cela.
