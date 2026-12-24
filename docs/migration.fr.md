# Venir d'une autre box domotique

*[English version](migration.md)*

Breezone reprend une maison déjà installée dans **Home Assistant** : ses pièces, ses appareils avec
leurs noms, l'accès à ses intégrations, ses scènes et ses automatisations simples. Tout part d'une
sauvegarde de Home Assistant, que vous envoyez à votre serveur Breezone. Gladys, Jeedom et Homey
viendront plus tard.

Deux choses à savoir avant de commencer :

- **L'ancienne box n'est ni contactée ni modifiée.** Les deux tournent en parallèle, le temps que vous
  vérifiiez tout. Seuls les réseaux radio (Zigbee, Z-Wave) ne se partagent pas, voir
  [plus bas](#zigbee-z-wave-matter).
- **Rien n'est remplacé dans Breezone.** Ce qui arrive s'ajoute ; un appareil déjà piloté n'est pas
  ajouté une seconde fois. Vous pouvez donc relancer l'import.

## Sommaire

- [Ce qui est repris](#ce-qui-est-repris)
- [Avant de commencer](#avant-de-commencer)
- [1. Télécharger la sauvegarde](#1-télécharger-la-sauvegarde)
- [2. L'envoyer à Breezone](#2-lenvoyer-à-breezone)
- [3. Lire le rapport](#3-lire-le-rapport)
- [4. Choisir quoi importer](#4-choisir-quoi-importer)
- [5. Finir ce qui reste à faire](#5-finir-ce-qui-reste-à-faire)
- [6. Vérifier, puis arrêter l'ancienne box](#6-vérifier-puis-arrêter-lancienne-box)
- [Zigbee, Z-Wave, Matter](#zigbee-z-wave-matter)
- [Problèmes fréquents](#problèmes-fréquents)

## Ce qui est repris

| Dans Home Assistant | Dans Breezone |
| --- | --- |
| Pièces et étages | Des pièces ; l'étage peut être mis devant leur nom (« Étage · Chambre »). Une pièce du même nom est fusionnée |
| Intégrations | Des modules, installés au besoin, avec leur adresse et leurs accès quand ils peuvent être repris |
| Appareils | Les mêmes, dans leur pièce, avec le nom que vous leur aviez donné |
| Scènes | Des [routines](../README.fr.md#fonctions) |
| Automatisations simples : une heure, le soleil, l'état d'un appareil, puis des actions sur des appareils | Des automatismes, **désactivés** tant que vous ne les avez pas relus |
| Modèles (Jinja), blueprints, branches (`choose`, `if`) | Pas repris : listés avec la raison |
| Historique, tableaux de bord, modules complémentaires | Pas repris |

## Avant de commencer

- Breezone est [installé](installation/README.fr.md), sur le même réseau que vos appareils, et vous
  êtes administrateur.
- Vous pouvez ouvrir Home Assistant avec un compte administrateur.
- Faites-le depuis un ordinateur : une sauvegarde pèse souvent plusieurs centaines de Mo.
- Ouvrez Breezone par son **adresse locale** (`http://192.168.1.20:8427`) : un tunnel ou un proxy
  inversé limite souvent la taille des fichiers envoyés.

## 1. Télécharger la sauvegarde

Dans Home Assistant, ouvrez **Paramètres › Système › Sauvegardes**.

![Page Sauvegardes de Home Assistant : la dernière sauvegarde, la clé de chiffrement et le bouton « Sauvegarder maintenant »](images/migration/fr/box-backups.webp)

1. Cliquez sur **Sauvegarder maintenant**. Dans une sauvegarde manuelle, gardez au moins les
   **paramètres de Home Assistant** ; l'historique ne sert pas à Breezone, le retirer allège le fichier.
2. Dans la partie **Clé de chiffrement** de la même page, **Afficher** donne la clé : copiez-la, elle
   servira à l'étape suivante. Elle est aussi dans le kit de secours.
3. **Afficher toutes les sauvegardes**, puis le menu **⋮** de la vôtre et **Télécharger**.

![Menu d'une sauvegarde : Télécharger](images/migration/fr/box-download.webp)

Gardez le fichier `.tar` tel quel, sans le décompresser.

> Ce fichier contient les mots de passe et les jetons de votre maison. Ne l'envoyez à personne, et
> effacez-le de votre ordinateur une fois l'import terminé.

## 2. L'envoyer à Breezone

L'assistant s'ouvre de deux façons : à la première installation, à l'étape **Votre ancienne box**, ou
plus tard dans **Réglages › Breezone › Importer depuis une autre box domotique**.

![Carte d'import dans Réglages › Breezone](images/migration/fr/0-settings.webp)

Choisissez **Home Assistant**.

![Étape 1 : choisir sa box](images/migration/fr/1-source.webp)

Déposez le fichier, collez la **clé de chiffrement** si la sauvegarde est chiffrée (sinon laissez le
champ vide), puis **Analyser**. Si une clé manque ou n'est pas la bonne, Breezone le dit.

![Étape 2 : la sauvegarde et sa clé](images/migration/fr/2-backup.webp)

La sauvegarde est lue au fil de l'envoi et n'est pas conservée. Seuls restent les accès des
intégrations que vous importez.

## 3. Lire le rapport

Rien n'est encore importé : le rapport dit ce que Breezone peut reprendre.

![Étape 3 : le rapport, intégration par intégration](images/migration/fr/3-report.webp)

| Ce que dit chaque intégration | Ce que ça veut dire |
| --- | --- |
| **Repris** | Son adresse et ses accès sont repris, vous n'avez rien à faire |
| **Module à installer** | Pareil ; Breezone installe le module pendant l'import |
| **À reconnecter** | Son compte est à reconnecter (Netatmo…), ou l'appareil à associer de nouveau (un téléviseur…) |
| **À ajouter** | Son adresse ne peut pas être reprise : vous l'ajouterez depuis les modules |
| **Non géré** | Breezone n'a pas encore de module pour elle |

**Il manque une intégration ?** « Demander ces intégrations » prépare un e-mail avec les marques et les
modèles, les versions de Breezone et de ses modules, et quelques nombres (pièces, appareils,
automatisations), sans nom de pièce, adresse ni identifiant. Vous le relisez et vous l'envoyez vous-même. Les
plus demandées passent en premier.

![Le message préparé pour demander une intégration](images/migration/fr/3-request.webp)

## 4. Choisir quoi importer

Tout est coché, sauf ce qui demande une action de votre part. Décochez ce que vous ne voulez pas, et
choisissez si l'étage est mis devant le nom de la pièce.

![Étape 4 : pièces, intégrations, scènes et automatisations à cocher](images/migration/fr/4-choice.webp)

Lancez l'import. Il continue sur le serveur même si vous fermez la page.

## 5. Finir ce qui reste à faire

![Étape 5 : la maison est arrivée, et la liste de ce qui reste à faire](images/migration/fr/5-left.webp)

Chaque ligne a son bouton. Cochez-les au fur et à mesure : la liste reste dans **Réglages › Breezone ›
Revoir ce qu'il reste à faire**.

- **Reconnecter, associer, ajouter** : ouvre les modules. Un compte dans le cloud ou un appariement ne
  se transfère pas d'une box à l'autre.
- **Appareils qui n'ont pas répondu** (éteints, sur batterie) : ils iront dans leur pièce dès qu'ils
  répondent, pendant sept jours. Les scènes et les automatisations qui en dépendent sont créées à ce
  moment-là, pendant trente jours.
- **Automatisations à revoir** : relisez-les dans **Programmations**, puis activez-les une à une.
  **Désactivez d'abord celle de l'ancienne box**, sinon les deux agiront en même temps.

![Les automatisations importées, désactivées, dans Programmations](images/migration/fr/6-automations.webp)

« Voir lesquelles, et pourquoi » donne la raison de ce qui n'a pas pu être traduit, pour le refaire à
la main si besoin.

## 6. Vérifier, puis arrêter l'ancienne box

![La maison dans Breezone, pièce par pièce](images/migration/fr/6-home.webp)

1. Dans la **vue d'ensemble**, chaque appareil est dans sa pièce et sa valeur est à jour.
2. Allumez une lumière, bougez un volet : l'appareil obéit.
3. Lancez une routine reprise d'une scène.
4. Laissez les deux box tourner quelques jours, automatisations actives d'un seul côté.
5. Quand tout vous convient, arrêtez l'ancienne box. Gardez une sauvegarde de côté quelque temps.

## Zigbee, Z-Wave, Matter

Une clé radio ne sert qu'à une box à la fois : ces réseaux ne se copient pas. Le rapport dit aussi s'il
manque un conteneur radio à Breezone, et quoi ajouter
([les conteneurs radio](installation/README.fr.md#mqtt-zigbee-et-z-wave-alpha)).

| Réseau | Que faire |
| --- | --- |
| **Zigbee2MQTT** | Breezone ne sait pas encore déplacer ce réseau. Gardez-le sur l'ancienne box en attendant, ou réappairez ses appareils avec le Zigbee de Breezone |
| **ZHA** | Ne peut pas être repris : ses appareils sont à réappairer avec le Zigbee de Breezone |
| **Z-Wave JS** | Le réseau est dans la clé USB : branchez-la sur la machine de Breezone quand vous arrêtez l'ancienne box. Les clés de sécurité ne sont pas reprises |
| **Matter** | Breezone s'ajoute comme box supplémentaire, sans rien retirer à l'ancienne. Il faut un code d'appairage par appareil |

## Problèmes fréquents

| Ce que vous voyez | Que faire |
| --- | --- |
| « La clé ne déchiffre pas cette sauvegarde » | Prenez la clé de chiffrement des sauvegardes, pas votre mot de passe. Si vous l'avez changée, une ancienne sauvegarde garde l'ancienne clé : faites-en une nouvelle |
| L'envoi s'arrête avant la fin | Ouvrez Breezone par son adresse locale, ou refaites une sauvegarde sans l'historique |
| Un appareil est arrivé sans pièce | Breezone ne l'a pas reconnu avec certitude et ne devine pas : rangez-le dans **Réglages › Maison › Pièces** |
| Un module n'a pas encore répondu | L'appareil est-il allumé, sur le même réseau que Breezone ? Son adresse a peut-être changé depuis la sauvegarde |
| Une lumière s'allume ou s'éteint deux fois | La même automatisation est active sur les deux box : gardez-en une seule |

Une question ? [Ouvrez une issue](https://github.com/breezone-cloud/Breezone/issues), sans jamais y
joindre votre sauvegarde.
