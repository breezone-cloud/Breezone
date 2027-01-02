// English texts of the web UI, keyed by the French text (src/lib/i18n.ts).
const en: Record<string, string> = {
  "API locale des lumières Elgato : sans compte":
    "Local API of Elgato lights: no account",
  "marche et arrêt, intensité, blanc des Key Light, couleur du Light Strip":
    "on and off, brightness, white of the Key Lights, colour of the Light Strip",
  "marche et arrêt, intensité, blanc, couleur":
    "on and off, brightness, white, colour",
  "Key Light, Key Light Air, Key Light Mini, Ring Light et Light Strip déjà connectés au Wi-Fi avec l'appli Control Center.":
    "Key Light, Key Light Air, Key Light Mini, Ring Light and Light Strip already on the Wi-Fi with the Control Center app.",
  "Module Wi-Fi Midea sur le réseau local ; un compte n'est demandé qu'une fois, pour la clé des appareils récents":
    "Midea Wi-Fi module on the local network; an account is asked only once, for the key of recent units",
  "marche, vitesse, mode, oscillation, chauffage, qualité de l'air, température et humidité, selon le modèle":
    "on, speed, mode, oscillation, heating, air quality, temperature and humidity, depending on the model",
  "marche, vitesse, mode, oscillation, chauffage et réglages du modèle":
    "on, speed, mode, oscillation, heating and settings of the model",
  "Module Wi-Fi WF-RAC sur le réseau local, sans cloud":
    "WF-RAC Wi-Fi module on the local network, without the cloud",
  "marche, mode, consigne, températures de la pièce et de l'extérieur, ventilation":
    "on, mode, setpoint, room and outdoor temperatures, fan",
  "Climatiseurs déjà connectés au Wi-Fi avec l'appli Smart M-Air. L'appareil retient quatre clients au plus : Breezone en prend un. Donnez une adresse fixe à l'unité dans la box.":
    "Air conditioners already connected to the Wi-Fi with the Smart M-Air app. The unit remembers four clients at most: Breezone takes one. Give the unit a fixed address in your router.",
  "Connexion directe à l'appareil (MQTT) sur le réseau local, avec la clé de son étiquette ou du compte Dyson":
    "Direct connection to the machine (MQTT) on the local network, with the key of its label or of the Dyson account",
  "Le compte de l'appli Comfort Cloud, pour vos climatiseurs Panasonic. Breezone ne garde pas le mot de passe.":
    "The account of the Comfort Cloud app, for your Panasonic air conditioners. Breezone does not keep the password.",
  "Connectez le compte de l'appli Comfort Cloud (Panasonic ID). S'il a la validation en deux étapes, saisissez ensuite le code et connectez à nouveau.":
    "Connect the account of the Comfort Cloud app (Panasonic ID). If it has the two-step verification, then enter the code and connect again.",
  "Les climatiseurs du compte apparaissent ensuite.":
    "The air conditioners of the account then appear.",
  "E-mail du compte Panasonic ID": "Panasonic ID account e-mail",
  "Compte de l'appli Comfort Cloud (cloud)":
    "Account of the Comfort Cloud app (cloud)",
  "toutes les 3 min": "every 3 min",
  "marche, mode, consigne, vitesse de ventilation, températures de la pièce et de l'extérieur":
    "on, mode, setpoint, fan speed, room and outdoor temperatures",
  "marche, mode, consigne, vitesse de ventilation":
    "on, mode, setpoint, fan speed",
  "Quand Panasonic change ses conditions d'utilisation, acceptez-les dans l'appli Comfort Cloud. Les pompes à chaleur Aquarea ne sont pas prises en charge.":
    "When Panasonic changes its terms of use, accept them in the Comfort Cloud app. The Aquarea heat pumps are not handled.",
  "Vos climatiseurs pilotés par un boîtier Sensibo, par l'API officielle.":
    "Your air conditioners driven by a Sensibo controller, through the official API.",
  "Créez une clé sur home.sensibo.com/me/api, avec le compte de l'appli Sensibo, puis copiez-la ici.":
    "Create a key at home.sensibo.com/me/api, with the account of the Sensibo app, then copy it here.",
  "Les climatiseurs et les capteurs du compte apparaissent ensuite.":
    "The air conditioners and sensors of the account then appear.",
  "Clé API": "API key",
  "API officielle de Sensibo, avec la clé du compte":
    "Official Sensibo API, with the key of the account",
  "marche, mode, consigne, vitesse de ventilation, température, humidité, mouvement, qualité de l'air":
    "on, mode, setpoint, fan speed, temperature, humidity, motion, air quality",
  "marche, mode, consigne, vitesse de ventilation, Climate React":
    "on, mode, setpoint, fan speed, Climate React",
  "Sensibo commande le climatiseur en infrarouge, sans retour : si le climatiseur a été réglé autrement, l'état affiché peut être faux.":
    "Sensibo drives the air conditioner by infrared, without an answer: if it was set another way, the state shown may be wrong.",
  "Vos thermostats Nest, par l'API officielle de Google. Google demande un projet à votre nom et un paiement unique de 5 $.":
    "Your Nest thermostats, through Google's official API. Google asks for a project in your name and a one-time payment of $5.",
  "Sur console.nest.google.com/device-access, avec le compte Google des thermostats, acceptez les conditions et réglez les 5 $.":
    "At console.nest.google.com/device-access, with the Google account of the thermostats, accept the terms and pay the $5.",
  "Sur console.cloud.google.com, créez un projet, activez l'API « Smart Device Management », puis publiez l'application (page « Audience ») : laissée en test, elle perd l'accès au bout de 7 jours.":
    "At console.cloud.google.com, create a project, enable the “Smart Device Management” API, then publish the application (“Audience” page): left in testing, it loses its access after 7 days.",
  "Créez-y un client OAuth « Application Web » avec l'adresse de retour https://www.google.com, puis un projet Device Access avec cet ID client. Copiez ici l'ID du projet Device Access, l'ID client et le secret.":
    "Create a “Web application” OAuth client there with the redirect address https://www.google.com, then a Device Access project with that client ID. Copy here the ID of the Device Access project, the client ID and the secret.",
  "Ouvrez le lien d'autorisation qui apparaît, cochez la maison et ses thermostats, et donnez votre accord. Le navigateur arrive sur Google : copiez son adresse dans « Code », puis connectez.":
    "Open the authorisation link that appears, tick the home and its thermostats, and agree. The browser reaches Google: copy its address in “Code”, then connect.",
  "ID du projet Device Access": "Device Access project ID",
  "API officielle de Google (cloud), avec un projet à votre nom":
    "Google's official API (cloud), with a project in your name",
  "marche, mode, consigne, Eco, ventilateur, température et humidité de la pièce":
    "on, mode, setpoint, Eco, fan, temperature and humidity of the room",
  "marche et arrêt, mode, consigne, Eco, ventilateur":
    "on and off, mode, setpoint, Eco, fan",
  "Régler une consigne ou choisir un mode quitte le mode Eco. Les caméras et les sonnettes Nest ne sont pas prises en charge.":
    "Setting a temperature or choosing a mode leaves the Eco mode. Nest cameras and doorbells are not supported.",
  "chauffage par pièce, station météo, caméras, détecteurs, lignes de l'Écocompteur, et ce que le local n'a pas : volets, prises, lumières absents de HomeKit":
    "heating by room, weather station, cameras, detectors, lines of the Ecometer, and what the local does not have: shutters, plugs, lights missing from HomeKit",
  "consigne par pièce, mode du chauffage (planning, absent, hors-gel) et planning de la maison, radiateurs à fil pilote, position et arrêt des volets, marche et arrêt, intensité":
    "setpoint by room, heating mode (schedule, away, frost protection) and schedule of the home, pilot-wire radiators, position and stop of the shutters, on and off, brightness",
  "capteurs Bluetooth (Shelly BLU, Xiaomi Mijia, Govee, Inkbird, ThermoPro, format BTHome), entendus par un relais du réseau local : un ESP32 sous ESPHome ou un Shelly":
    "Bluetooth sensors (Shelly BLU, Xiaomi Mijia, Govee, Inkbird, ThermoPro, BTHome format), heard by a relay on the local network: an ESP32 running ESPHome or a Shelly",
  "température, humidité, ouverture, mouvement, présence, fuite, fumée, boutons, puissance, humidité du sol, sondes de cuisson, poids et autres mesures":
    "temperature, humidity, opening, motion, presence, leak, smoke, buttons, power, soil moisture, meat probes, weight and other measures",
  "rien : ces capteurs ne se commandent pas":
    "nothing: these sensors take no command",
  "ESPHome : ajoutez « bluetooth_proxy: » à la configuration de l'ESP32. Shelly (2e génération ou plus) : activez son Bluetooth, Breezone y met un petit script. Un capteur chiffré s'affiche avec son adresse, pour donner sa clé ici. Celle d'un capteur Xiaomi vient du compte Xiaomi, une fois relié.":
    "ESPHome: add “bluetooth_proxy:” to the configuration of the ESP32. Shelly (2nd generation or later): turn its Bluetooth on, Breezone puts a small script on it. An encrypted sensor shows up with its address, to give its key here. That of a Xiaomi sensor comes from the Xiaomi account, once linked.",
  "Le compte Amazon des enceintes Echo. Breezone ne garde pas le mot de passe.":
    "The Amazon account of the Echo speakers. Breezone does not keep the password.",
  "Dans le compte Amazon, activez la validation en deux étapes avec une application d'authentification.":
    "In the Amazon account, turn on the two-step verification with an authenticator app.",
  "Saisissez l'e-mail, le mot de passe et le code de l'application. Si Amazon demande un code ensuite, saisissez-le puis connectez à nouveau.":
    "Enter the e-mail, the password and the code of the app. If Amazon asks for a code afterwards, enter it and connect again.",
  "E-mail du compte Amazon": "E-mail of the Amazon account",
  "Code de la validation en deux étapes": "Two-step verification code",
  "Désactivé : le module Amazon Echo s'arrête, les appareils gardent leur dernier état.":
    "Off: the Amazon Echo module stops, the devices keep their last state.",
  "Cloud d'Amazon, par le compte lié, comme l'appli Alexa":
    "Amazon's cloud, through the linked account, as the Alexa app",
  "chaque minute": "every minute",
  "lecture en cours, volume, Ne pas déranger ; température, luminosité et mouvement selon le modèle":
    "what plays, volume, Do Not Disturb; temperature, light and motion depending on the model",
  "annonces vocales, demandes à Alexa, lecture, volume, Ne pas déranger":
    "spoken announcements, requests to Alexa, playback, volume, Do Not Disturb",
  "Une annonce se choisit pour chaque enceinte, dans un automatisme, une scène ou sur sa carte. « Demander à l'assistant » fait ce que feraient les mêmes mots dits à voix haute.":
    "An announcement is chosen for each speaker, in an automation, a scene or on its card. “Ask the assistant” does what the same words said aloud would.",
  "Le compte de l'appli Blink : caméras et sonnettes. Breezone ne garde pas le mot de passe.":
    "The account of the Blink app: cameras and doorbells. Breezone does not keep the password.",
  "Saisissez l'e-mail et le mot de passe du compte Blink et connectez : Blink envoie un code par SMS ou par e-mail.":
    "Enter the e-mail and the password of the Blink account and connect: Blink sends a code by text message or e-mail.",
  "E-mail du compte Blink": "E-mail of the Blink account",
  "Désactivé : le module Blink s'arrête, les appareils gardent leur dernier état.":
    "Off: the Blink module stops, the devices keep their last state.",
  "Cloud de Blink, par le compte lié, comme l'appli Blink":
    "Blink's cloud, through the linked account, as the Blink app",
  "caméras et sonnettes : sonnerie, mouvement, dernière image, batterie faible, température ; armement des systèmes":
    "cameras and doorbells: ring, motion, last picture, low battery, temperature; arming of the systems",
  "armement, détection de mouvement, photo à la demande, projecteur, sirène (30 s)":
    "arming, motion detection, photo on demand, floodlight, siren (30 s)",
  "Blink ne surveille les mouvements que si le système est armé. Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Pas de vidéo en direct.":
    "Blink only watches for motion while the system is armed. A ring is a button press: it can start an automation. No live video.",
  "Le compte de l'appli Ring : sonnettes, caméras, carillons, interphones et alarme. Breezone ne garde pas le mot de passe.":
    "The account of the Ring app: doorbells, cameras, chimes, intercoms and alarm. Breezone does not keep the password.",
  "Saisissez l'e-mail et le mot de passe du compte Ring et connectez : Ring envoie un code par SMS ou par e-mail.":
    "Enter the e-mail and the password of the Ring account and connect: Ring sends a code by text message or e-mail.",
  "E-mail du compte Ring": "E-mail of the Ring account",
  "Code reçu (laissez vide la première fois)":
    "Code received (leave empty the first time)",
  "Désactivé : le module Ring s'arrête, les appareils gardent leur dernier état.":
    "Off: the Ring module stops, the devices keep their last state.",
  "Cloud de Ring, par le compte lié, comme l'appli Ring":
    "Ring's cloud, through the linked account, as the Ring app",
  "sonnerie et mouvement en temps réel, le reste chaque minute":
    "rings and motion in real time, the rest every minute",
  "sonnettes, caméras et interphones : sonnerie, mouvement, image, vidéo en direct, batterie, projecteur, sirène ; alarme Ring et ses détecteurs, éclairage extérieur":
    "doorbells, cameras and intercoms: rings, motion, picture, live video, battery, floodlight, siren; Ring Alarm and its sensors, outdoor lights",
  "projecteur, sirène, détection de mouvement, volume du carillon, ouverture de la porte (interphone) ; mode de l'alarme, serrures, lampes et prises":
    "floodlight, siren, motion detection, chime volume, door opening (intercom); alarm mode, locks, lights and plugs",
  "Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Pas de vidéo en direct quand le chiffrement de bout en bout est activé dans l'appli Ring. L'image d'une caméra sur batterie est celle de son dernier événement. L'alarme ne s'active pas quand une porte est ouverte, et Breezone n'appelle jamais les secours.":
    "A ring is a button press: it can start an automation. No live video when end-to-end encryption is on in the Ring app. The picture of a camera on battery is that of its last event. The alarm does not arm while a door is open, and Breezone never calls the emergency services.",
  "Appareils déjà connectés au Wi-Fi avec l'appli MyDyson. Reliez le compte Dyson dans Comptes et services, ou recopiez le nom et le mot de passe Wi-Fi de l'étiquette. Les aspirateurs ne sont pas pris en charge.":
    "Machines already connected to the Wi-Fi with the MyDyson app. Link the Dyson account in Accounts and services, or copy the Wi-Fi name and password of the label. Vacuum cleaners are not supported.",
  "Protocole local de l'appli Air+ (CoAP, UDP 5683), sans compte":
    "Local protocol of the Air+ app (CoAP, UDP 5683), without an account",
  "Appareils déjà connectés au Wi-Fi avec l'appli Air+. Donnez une adresse fixe à l'appareil dans la box.":
    "Appliances already connected to the Wi-Fi with the Air+ app. Give the appliance a fixed address in your router.",
  "Le compte de l'appli MyDyson, une seule fois, pour la clé et le nom de vos appareils. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud.":
    "The account of the MyDyson app, once, for the key and the name of your machines. Breezone does not keep the password, then drives the machines locally, without the cloud.",
  "Saisissez l'e-mail et le mot de passe du compte Dyson et connectez : Dyson envoie un code par e-mail.":
    "Enter the e-mail and password of the Dyson account and connect: Dyson sends a code by e-mail.",
  "Ajoutez ensuite les appareils dans Modules (Dyson) : la recherche sur le réseau les trouve.":
    "Then add the machines in Modules (Dyson): the network search finds them.",
  "E-mail du compte Dyson": "E-mail of the Dyson account",
  "Pays du compte (FR, ES, GB… ; vide : FR)":
    "Country of the account (FR, ES, GB…; empty: FR)",
  "Automatique +": "Automatic +",
  Nuit: "Night",
  Sommeil: "Sleep",
  "Sommeil, allergies": "Sleep, allergies",
  Doux: "Gentle",
  Faible: "Low",
  Fort: "High",
  Turbo: "Turbo",
  Allergènes: "Allergens",
  Bactéries: "Bacteria",
  Pollution: "Pollution",
  Gaz: "Gas",
  Naturel: "Natural",
  "Vitesse {n}": "Speed {n}",
  "Les climatiseurs et pompes à chaleur du compte apparaissent ensuite.":
    "The air conditioners and heat pumps of the account then appear.",
  "Désactivé : Breezone ne lit et ne pilote plus ces appareils.":
    "Off: Breezone no longer reads or controls these units.",
  "Le compte de l'appli MELCloud Home, pour vos climatiseurs et pompes à chaleur Mitsubishi Electric. Breezone ne garde pas le mot de passe.":
    "The account of the MELCloud Home app, for your Mitsubishi Electric air conditioners and heat pumps. Breezone does not keep the password.",
  "Connectez le compte de l'appli MELCloud Home. Si vos appareils sont encore dans l'ancienne appli MELCloud, utilisez le module MELCloud.":
    "Connect the account of the MELCloud Home app. If your units are still in the older MELCloud app, use the MELCloud module.",
  "E-mail du compte MELCloud Home": "MELCloud Home account e-mail",
  "Le compte de l'appli MELCloud, pour vos climatiseurs et pompes à chaleur Mitsubishi Electric. Le mot de passe est gardé chiffré : MELCloud le redemande quand la session expire.":
    "The account of the MELCloud app, for your Mitsubishi Electric air conditioners and heat pumps. The password is kept encrypted: MELCloud asks for it again when the session expires.",
  "Connectez le compte de l'appli MELCloud. Si vos appareils sont passés à MELCloud Home, utilisez le module MELCloud Home.":
    "Connect the account of the MELCloud app. If your units have moved to MELCloud Home, use the MELCloud Home module.",
  "E-mail du compte MELCloud": "MELCloud account e-mail",
  "marche, mode, consigne, température des pièces et vitesse de ventilation ; pompes à chaleur : zones, eau chaude, température extérieure":
    "on, mode, setpoint, room temperature and fan speed; heat pumps: zones, hot water, outdoor temperature",
  "marche, mode, consigne, vitesse de ventilation, eau chaude":
    "on, mode, setpoint, fan speed, hot water",
  "Compte de l'appli MELCloud (cloud)": "Account of the MELCloud app (cloud)",
  "Pour les appareils restés dans l'appli MELCloud, qui refuse des lectures plus fréquentes. Arrêter une pompe à chaleur l'arrête entièrement, eau chaude comprise : avec un ballon ou deux zones, un interrupteur à part s'en charge.":
    "For the units still in the MELCloud app, which refuses more frequent readings. Stopping a heat pump stops all of it, hot water included: with a tank or two zones, a separate switch does it.",
  "Compte de l'appli MELCloud Home (cloud)":
    "Account of the MELCloud Home app (cloud)",
  "Pour les appareils de l'appli MELCloud Home. Arrêter une pompe à chaleur l'arrête entièrement, eau chaude comprise : avec un ballon ou deux zones, un interrupteur à part s'en charge.":
    "For the units of the MELCloud Home app. Stopping a heat pump stops all of it, hot water included: with a tank or two zones, a separate switch does it.",
  "toutes les 5 min": "every 5 min",
  "Le compte Daikin Onecta, par l'API officielle de Daikin, pour vos climatiseurs et pompes à chaleur Altherma.":
    "The Daikin Onecta account, through Daikin's official API, for your air conditioners and Altherma heat pumps.",
  "Sur developer.cloud.daikineurope.com, créez un compte développeur avec l'e-mail et le mode de connexion de votre compte Onecta.":
    "On developer.cloud.daikineurope.com, create a developer account with the e-mail and the sign-in method of your Onecta account.",
  "Créez-y une application avec l'adresse de retour https://192.0.2.1/breezone, puis copiez ici son ID client et son secret.":
    "Create an application there with the redirect address https://192.0.2.1/breezone, then copy its client id and secret here.",
  "Ouvrez le lien d'autorisation qui apparaît et donnez votre accord. Le navigateur va sur une page qui ne s'affiche pas : copiez son adresse dans « Code », puis connectez.":
    "Open the authorisation link that appears and agree. The browser goes to a page that does not show: copy its address in « Code », then connect.",
  "Adresse de retour": "Redirect address",
  "Adresse de retour : à remplir seulement si vous en avez donné une autre à l'application.":
    "Redirect address: only if you gave another one to the application.",
  "Autoriser Breezone auprès de {name}": "Authorise Breezone with {name}",
  "API officielle de Daikin (cloud), avec une application gratuite de son portail développeur":
    "Daikin's official API (cloud), with a free application of its developer portal",
  "environ toutes les 12 min": "about every 12 min",
  "marche, mode, consigne, température et humidité de la pièce, ventilation, température extérieure ; Altherma : température d'eau, eau chaude":
    "on, mode, setpoint, room temperature and humidity, fan, outdoor temperature; Altherma: water temperature, hot water",
  "marche et arrêt, mode, consigne, ventilation ; Altherma : température d'eau ou décalage de la loi d'eau, eau chaude":
    "on and off, mode, setpoint, fan; Altherma: water temperature or offset of the curve, hot water",
  "Daikin accepte 200 requêtes par jour : Breezone répartit ses lectures et en garde pour vos ordres. Un réglage fait ici se voit tout de suite ; un réglage fait à la télécommande, à la lecture suivante.":
    "Daikin takes 200 requests a day: Breezone spreads its readings and keeps some for your orders. A change made here shows at once; one made with the remote control, at the next reading.",
  "Compte tado° (cloud), relié par un code":
    "tado° account (cloud), linked with a code",
  "environ toutes les 25 min ; toutes les minutes avec un abonnement tado°":
    "about every 25 min; every minute with a tado° subscription",
  "marche, mode, consigne, température et humidité des pièces, demande de chauffage, eau chaude, présence":
    "on, mode, setpoint, temperature and humidity of the rooms, heating demand, hot water, presence",
  "marche, mode, consigne, ventilation des climatiseurs, eau chaude, mode absent, retour aux plannings":
    "on, mode, setpoint, fan of the air conditioners, hot water, away mode, back to the schedules",
  "Sans abonnement, tado° accepte 100 requêtes par jour : Breezone répartit ses lectures et en garde pour vos ordres. Un réglage fait ici dure ce que vous avez choisi dans l'appli tado° pour chaque pièce. En local, un tado° V3+ s'ajoute aussi par HomeKit et un tado° X par Matter.":
    "Without a subscription, tado° takes 100 requests a day: Breezone spreads its readings and keeps some for your orders. A change made here lasts as chosen in the tado° app for each room. Locally, a tado° V3+ can also be added through HomeKit and a tado° X through Matter.",
  "Le compte tado°, relié par un code sur le site de tado° : Breezone ne voit pas votre mot de passe.":
    "The tado° account, linked with a code on the site of tado°: Breezone does not see your password.",
  "Connectez : Breezone affiche un code, à confirmer sur le site de tado° dans les 5 minutes.":
    "Connect: Breezone shows a code, to confirm on the site of tado° within 5 minutes.",
  "Les pièces apparaissent ensuite toutes seules.":
    "The rooms then appear by themselves.",
  "Désactivé : Breezone ne lit plus les pièces tado°, qui suivent leurs plannings.":
    "Off: Breezone no longer reads the tado° rooms, which follow their schedules.",
  "Climatiseurs déjà connectés au Wi-Fi avec l'appli MSmartHome ou NetHome Plus. Pour un appareil récent, donnez l'e-mail et le mot de passe de cette appli : Breezone demande la clé de l'appareil à Midea, la garde, puis le pilote sans cloud. Donnez une adresse fixe à l'unité dans la box.":
    "Air conditioners already connected to the Wi-Fi with the MSmartHome or NetHome Plus app. For a recent unit, give the e-mail and password of that app: Breezone asks Midea for the key of the unit, keeps it, then drives it without the cloud. Give the unit a fixed address in your router.",
  "API locale du module Wi-Fi Gree (UDP chiffré) : sans compte":
    "Local API of the Gree Wi-Fi module (encrypted UDP): no account",
  "marche, mode, consigne, température de la pièce, ventilation":
    "on, mode, setpoint, room temperature, fan",
  "marche, mode, consigne, ventilation": "on, mode, setpoint, fan",
  "Climatiseurs Gree et marques au même module Wi-Fi (Cooper & Hunter, Sinclair, Tosot, Ekokai…), déjà connectés au Wi-Fi avec l'appli Gree+ ou EWPE Smart. Donnez une adresse fixe à l'unité dans la box.":
    "Gree air conditioners and brands with the same Wi-Fi module (Cooper & Hunter, Sinclair, Tosot, Ekokai…), already on the Wi-Fi with the Gree+ or EWPE Smart app. Give the unit a fixed address in the router.",
  "API locale du Bond Bridge, appairé après l'avoir rebranché":
    "Local API of the Bond Bridge, paired after plugging it back in",
  "marche, vitesse et sens des ventilateurs, lumières et leur intensité, ouverture des stores, marche des cheminées":
    "on, speed and direction of fans, lights and their brightness, opening of shades, on of fireplaces",
  "marche, vitesse et sens des ventilateurs, lumières, ouverture et arrêt des stores, cheminées":
    "on, speed and direction of fans, lights, opening and stop of shades, fireplaces",
  "Les appareils doivent déjà être ajoutés dans l'appli Bond. Le Bridge suit les ordres qu'il envoie et ceux de la télécommande qu'il entend : un appareil commandé autrement peut être affiché à tort.":
    "The devices must already be added in the Bond app. The Bridge follows the orders it sends and those of the remote it hears: a device controlled another way may be shown wrongly.",
  "API locale des appareils WeMo (UPnP) : sans compte":
    "Local API of WeMo devices (UPnP): no account",
  "marche et arrêt, intensité des variateurs, puissance et énergie de l'Insight":
    "on and off, brightness of dimmers, power and energy of the Insight",
  "marche et arrêt, intensité des variateurs":
    "on and off, brightness of dimmers",
  "Prises, interrupteurs et variateurs Belkin WeMo déjà installés avec l'appli WeMo. Les cafetières, humidificateurs, détecteurs et le pont de lampes ne sont pas pris en charge.":
    "Belkin WeMo plugs, light switches and dimmers already set up with the WeMo app. Coffee makers, humidifiers, motion sensors and the light bridge are not handled.",
  "API locale des appareils Magic Home (TCP) : sans compte":
    "Local API of Magic Home devices (TCP): no account",
  "marche et arrêt, intensité, couleur, blancs chaud et froid, effet en cours, état des prises":
    "on and off, brightness, colour, warm and cool whites, current effect, state of plugs",
  "marche et arrêt, intensité, couleur, température de blanc, effets intégrés":
    "on and off, brightness, colour, white temperature, built-in effects",
  "Contrôleurs de rubans, ampoules et prises vendus avec l'appli Magic Home (LEDENET, Zengge, et beaucoup d'autres marques). Les rubans adressables et les ampoules les plus récentes ne sont pas encore pris en charge. Donnez une adresse fixe à l'appareil dans la box.":
    "Strip controllers, bulbs and plugs sold with the Magic Home app (LEDENET, Zengge, and many other brands). Addressable strips and the newest bulbs are not handled yet. Give the device a fixed address in the router.",
  "API locale de l'adaptateur Wi-Fi BRP069 : sans compte":
    "Local API of the BRP069 Wi-Fi adapter: no account",
  "marche, mode, consigne, température et humidité de la pièce, ventilation, compresseur en marche":
    "on, mode, setpoint, room temperature and humidity, fan, compressor running",
  "marche et arrêt, mode, consigne, ventilation":
    "on and off, mode, setpoint, fan",
  "Les climatiseurs reliés à l'application Daikin Onecta (adaptateurs depuis 2021) n'ont plus d'API locale : ajoutez-les par le module Daikin Onecta.":
    "Air conditioners linked to the Daikin Onecta app (adapters since 2021) no longer have a local API. Add them with the Daikin Onecta module.",
  "API locale Yamaha Extended Control : sans compte":
    "Yamaha Extended Control local API: no account",
  "marche et veille, volume, sourdine, entrée et morceau en cours, zone par zone":
    "on and standby, volume, mute, input and track playing, zone by zone",
  "marche et veille, volume, sourdine, entrée, lecture et pause, morceau suivant ou précédent":
    "on and standby, volume, mute, input, play and pause, next or previous track",
  "Les noms d'entrées donnés dans l'application MusicCast sont repris.":
    "The input names given in the MusicCast app are used.",
  "API locale du Wall Connector (Wi-Fi) : sans compte Tesla":
    "Local API of the Wall Connector (Wi-Fi): no Tesla account",
  "puissance par phase, énergie totale, état de la charge, véhicule branché, énergie de la session":
    "power per phase, total energy, state of the charge, vehicle plugged in, energy of the session",
  "La charge se pilote depuis la voiture ou l'application Tesla : le Wall Connector ne la laisse pas piloter sur le réseau local.":
    "The charge is driven from the car or the Tesla app: the Wall Connector does not let it be driven on the local network.",
  "API locale du contrôleur (port 16021) : appairage par le bouton marche, sans compte":
    "Local API of the controller (port 16021): paired with the power button, no account",
  "marche et arrêt, intensité, blanc, couleur, effet en cours parmi ceux enregistrés":
    "on and off, brightness, white, colour, effect playing among those saved",
  "marche et arrêt, intensité avec fondu, blanc, couleur, effet enregistré":
    "on and off, brightness with a fade, white, colour, saved effect",
  "Pour l'ajouter : maintenir le bouton marche du contrôleur 5 à 7 secondes, puis cliquer sur « Ajouter » dans les 30 secondes.":
    "To add it: hold the controller's power button for 5 to 7 seconds, then click « Add » within 30 seconds.",
  "API locale des lumières Twinkly : sans compte":
    "Local API of Twinkly lights: no account",
  "toutes les 15 s": "every 15 s",
  "marche et arrêt, intensité, couleur, effet en cours parmi ceux enregistrés":
    "on and off, brightness, colour, effect playing among those saved",
  "marche et arrêt, intensité, une couleur pour toute la guirlande, effet enregistré":
    "on and off, brightness, one colour for the whole string, saved effect",
  "Les effets se créent et s'enregistrent dans l'application Twinkly ; Breezone les rejoue.":
    "Effects are made and saved in the Twinkly app; Breezone plays them.",
  "Protocole local LIFX (UDP 56700) : sans compte LIFX":
    "LIFX local protocol (UDP 56700): no LIFX account",
  "marche et arrêt, intensité, blanc et couleur des lumières, état des relais des interrupteurs":
    "on and off, brightness, white and colour of the lights, state of the switches' relays",
  "marche et arrêt, intensité, blanc et couleur avec fondu, relais des interrupteurs":
    "on and off, brightness, white and colour with a fade, switches' relays",
  "Rubans, Beam et Tile prennent une seule couleur pour toute leur longueur.":
    "Strips, Beam and Tile take one colour along their whole length.",
  "Solar API locale de l'onduleur ou du Datamanager : aucun compte Solar.web nécessaire":
    "Local Solar API of the inverter or Datamanager: no Solar.web account needed",
  "puissance et production de chaque onduleur, puissance échangée avec le réseau, charge et puissance de la batterie":
    "power and production of each inverter, power exchanged with the grid, charge and power of the battery",
  "Sur un GEN24 ou un Tauro, la Solar API doit être activée dans l'interface web de l'onduleur (Communication › Solar API).":
    "On a GEN24 or a Tauro, the Solar API must be switched on in the inverter's web interface (Communication › Solar API).",
  "API locale Yeelight (« Contrôle LAN » à activer dans l'application) : sans compte":
    "Yeelight local API (« LAN Control » to switch on in the app): no account",
  "marche et arrêt, intensité, blanc et couleur, lumière d'ambiance des plafonniers":
    "on and off, brightness, white and colour, ambient light of ceiling lights",
  "marche et arrêt, intensité, blanc et couleur":
    "on and off, brightness, white and colour",
  "Dans l'application Yeelight : l'appareil › Réglages › Contrôle LAN. Donnez-lui une adresse fixe dans la box.":
    "In the Yeelight app: the device › Settings › LAN Control. Give it a fixed address in the router.",
  "API locale du Roku (ECP, port 8060) : sans compte":
    "Local API of the Roku (ECP, port 8060): no account",
  "allumé ou en veille (téléviseurs), chaîne ou entrée en cours, listes des chaînes et des entrées":
    "on or standby (TVs), current channel or input, lists of channels and inputs",
  "allumage et extinction des téléviseurs, chaîne à lancer, entrée, touches de la télécommande":
    "power of TVs, channel to launch, input, remote keys",
  "Si le Roku refuse : Paramètres › Système › Paramètres système avancés › Contrôle par les applications mobiles › Accès réseau : Par défaut. Le volume se règle par les touches.":
    "If the Roku refuses: Settings › System › Advanced system settings › Control by mobile apps › Network access: Default. The volume changes by its keys.",
  "API locale de l'ampli-tuner : sans compte":
    "Local API of the receiver: no account",
  "marche ou veille, volume, son coupé, entrée en cours et entrées utilisées (avec leurs noms)":
    "on or standby, volume, mute, current input and inputs in use (with their names)",
  "marche et veille, volume, son coupé, entrée":
    "on and standby, volume, mute, input",
  "Zone principale seulement. L'ampli apparaît avec les téléviseurs, avec sa télécommande.":
    "Main zone only. The receiver shows with the TVs, with its remote.",
  "API locale de HomeWizard Energy : à activer dans l'application, sans compte":
    "Local API of HomeWizard Energy: to switch on in the app, no account",
  "puissance par phase, énergie importée et exportée, gaz et eau du compteur communicant, consommation d'eau, état de l'Energy Socket":
    "power per phase, energy imported and exported, gas and water of the smart meter, water use, state of the Energy Socket",
  "marche et arrêt de l'Energy Socket": "on and off of the Energy Socket",
  "Dans l'application HomeWizard Energy : Réglages › Compteurs › le compteur › API locale.":
    "In the HomeWizard Energy app: Settings › Meters › the meter › Local API.",
  "API locale des appareils WiZ (UDP) : sans compte":
    "Local API of WiZ devices (UDP): no account",
  "marche et arrêt, intensité, blanc et couleur des ampoules, scène en cours, puissance des prises, vitesse et sens des ventilateurs":
    "on and off, brightness, white and colour of bulbs, current scene, power of plugs, speed and direction of fans",
  "marche et arrêt, intensité, blanc, couleur et scène, vitesse et sens des ventilateurs":
    "on and off, brightness, white, colour and scene, speed and direction of fans",
  "Les ampoules Philips Smart Wi-Fi et les autres marques équipées de WiZ fonctionnent aussi. Donnez une adresse fixe à l'appareil dans la box.":
    "Philips Smart Wi-Fi bulbs and the other brands with WiZ inside work too. Give the device a fixed address in the router.",
  "API ThinQ Connect de LG, avec un jeton d'accès personnel du compte ThinQ":
    "LG's ThinQ Connect API, with a personal access token of the ThinQ account",
  "climatiseurs, purificateurs, ventilateurs et déshumidificateurs ; programme et temps restant des lave-linge, sèche-linge, lave-vaisselle, fours et robots ; températures et portes des réfrigérateurs":
    "air conditioners, purifiers, fans and dehumidifiers; cycle and time left of washers, dryers, dishwashers, ovens and robots; temperatures and doors of refrigerators",
  "marche et arrêt, mode et consigne des climatiseurs, vitesse et mode des purificateurs, ventilateurs et déshumidificateurs":
    "on and off, mode and setpoint of air conditioners, speed and mode of purifiers, fans and dehumidifiers",
  "Sur connect-pat.lgthinq.com, connectez-vous avec le compte de l'application LG ThinQ, créez un jeton avec toutes les autorisations et collez-le ici. Les appareils que Breezone ne sait pas encore piloter sont listés dans le diagnostic du module.":
    "On connect-pat.lgthinq.com, sign in with the account of the LG ThinQ app, create a token with every permission and paste it here. The appliances Breezone cannot drive yet are listed in the module's diagnostic.",
  "Réseau Thread": "Thread network",
  "Les appareils Thread passent par le routeur de bordure de la maison.":
    "Thread devices go through the home's border router.",
  Joignable: "Reachable",
  "Aucune route": "No route",
  "Service arrêté": "Service stopped",
  "Sans fin": "No end",
  "Votre adaptateur": "Your adapter",
  "Réseau que seul le téléphone connaît : les nouveaux appareils s'ajoutent depuis l'appli Android, avec le réseau Thread du téléphone.":
    "A network only the phone knows: new devices are added from the Android app, with the phone's Thread network.",
  "Réseau Thread des nouveaux appareils": "Thread network of new devices",
  "{n} routeurs de bordure": "{n} border routers",
  "réseau que le téléphone connaît": "network the phone knows",
  "Réseau {id}": "Network {id}",
  "Choisissez le réseau que rejoignent les nouveaux appareils Matter. Breezone donne ce réseau à l'appli au moment d'ajouter un appareil ; il ne le garde nulle part.":
    "Choose the network new Matter devices join. Breezone gives this network to the app when a device is added; it keeps it nowhere.",
  "pas de route en ce moment": "no route right now",
  "pas entendu en ce moment": "not heard right now",
  Aucun: "None",
  "Le réseau Thread du téléphone qui ajoute l'appareil":
    "The Thread network of the phone that adds the device",
  "Autre routeur de bordure…": "Another border router…",
  "Son adresse et le port de son API OpenThread":
    "Its address and the port of its OpenThread API",
  "Adresse du routeur de bordure": "Address of the border router",
  "L'API OpenThread (REST) du routeur de bordure, souvent sur le port 8081.":
    "The OpenThread API (REST) of the border router, often on port 8081.",
  "Réseau Thread {n}": "Thread network {n}",
  "Valable encore {n} s": "Valid for {n} more s",
  "Valable encore {n} min": "Valid for {n} more min",
  "Par le routeur de bordure {router} · interface {name}":
    "Through the border router {router} · interface {name}",
  "Plusieurs réseaux Thread distincts : Breezone pilote les appareils de chacun, mais ceux d'un réseau ne relaient pas ceux d'un autre. Les nouveaux appareils rejoignent celui utilisé par Matter.":
    "Several separate Thread networks: Breezone drives the devices of each, but those of one network do not relay those of another. New devices join the one used by Matter.",
  "Aucun routeur de bordure Thread ne s'est annoncé sur le réseau local. Vérifiez qu'une enceinte, un boîtier TV ou un coordinateur faisant routeur de bordure est allumé sur le même réseau que Breezone, et que l'IPv6 est activé sur la box.":
    "No Thread border router has announced itself on the local network. Check that a smart speaker, a TV box or a coordinator acting as a border router is on, on the same network as Breezone, and that IPv6 is enabled on the router.",
  "Le service Thread n'est pas lancé. Sur certains serveurs, les appareils Thread restent injoignables sans lui : il pose les routes que les routeurs de bordure annoncent. Il démarre avec le profil Matter du fichier docker-compose.":
    "The Thread service is not running. On some servers, Thread devices stay out of reach without it: it sets the routes that border routers announce. It starts with the Matter profile of the docker-compose file.",
  "Ouvrir le guide": "Open the guide",
  "Coordinateur Zigbee": "Zigbee coordinator",
  "Si le coordinateur a changé d'adresse, donnez la nouvelle : le réseau Zigbee et ses appareils sont gardés.":
    "If the coordinator's address changed, give the new one: the Zigbee network and its devices are kept.",
  "Zigbee2MQTT ne répond pas : son coordinateur ({coordinator}) est sans doute injoignable. Vérifiez qu'il est allumé et sur le réseau ; Zigbee2MQTT réessaie de lui-même.":
    "Zigbee2MQTT does not answer: its coordinator ({coordinator}) is probably out of reach. Check that it is on and on the network; Zigbee2MQTT tries again by itself.",
  "Le réseau Zigbee démarre : Zigbee2MQTT rejoint son coordinateur et, la première fois, crée le réseau. Cela prend environ une minute.":
    "The Zigbee network is starting: Zigbee2MQTT reaches its coordinator and, the first time, forms the network. It takes about a minute.",
  "Utilisé par Matter": "Used by Matter",
  "Réseau « {name} »": "Network « {name} »",
  "Réseau « {name} » · {n} routeurs de bordure":
    "Network « {name} » · {n} border routers",
  "Changer l'adresse": "Change the address",
  "Le Zigbee redémarre avec la nouvelle adresse.":
    "Zigbee is starting again with the new address.",
  "Activer le Zigbee": "Turn Zigbee on",
  "Démarrage du Zigbee… cela peut prendre une minute.":
    "Starting Zigbee… this may take a minute.",
  "Le coordinateur ne répond pas. Vérifiez son adresse et qu'aucun autre logiciel ne l'utilise.":
    "The coordinator does not answer. Check its address and that no other software is using it.",
  "Arrivé, en cours de présentation…": "Joined, introducing itself…",
  "En cours de configuration…": "Being set up…",
  Ajouté: "Added",
  "Pas encore pris en charge": "Not supported yet",
  "La configuration a échoué : rapprochez-le et recommencez":
    "Setting it up failed: bring it closer and try again",
  "Ajout…": "Adding…",
  "Ajouter des appareils Zigbee": "Add Zigbee devices",
  "Mettez l'appareil en mode appairage (souvent un appui long, ou l'allumer et l'éteindre cinq fois).":
    "Put the device in pairing mode (often a long press, or switching it on and off five times).",
  "Le réseau Zigbee s'ouvre une minute : les appareils mis en mode appairage le rejoignent et apparaissent ici.":
    "The Zigbee network opens for a minute: devices in pairing mode join it and show up here.",
  "Ajouter des appareils": "Add devices",
  "Recherche en cours · {s} s": "Searching · {s} s",
  "Recherche en cours": "Searching",
  "Aucun appareil pour l'instant.": "No device yet.",
  "Utiliser pour le Zigbee": "Use for Zigbee",
  Conseillée: "Recommended",
  "Coordinateur (la radio Zigbee)": "Coordinator (the Zigbee radio)",
  "Adresse du coordinateur": "Address of the coordinator",
  "Appareil ajouté": "Device added",
  "Ajouter un appareil": "Add a device",
  "Ajouter un appareil Matter": "Add a Matter device",
  "Ajout en cours… cela peut prendre jusqu'à trois minutes. Laissez l'appareil allumé.":
    "Adding… this may take up to three minutes. Leave the device on.",
  "L'appareil doit déjà être sur votre réseau. Ajoutez-le d'abord avec l'application de sa marque, puis choisissez « Partager » ou « Lier à un autre service ».":
    "The device must already be on your network. Add it first with its maker's app, then choose “Share” or “Link another service”.",
  "L'appareil n'a pas été ajouté. Vérifiez qu'il est sur le même réseau et que le partage est encore ouvert.":
    "The device was not added. Check that it is on the same network and that sharing is still open.",
  "Code d'appairage": "Pairing code",
  "Les 11 chiffres donnés par l'application, ou le texte du QR code (MT:…).":
    "The 11 digits given by the app, or the text of the QR code (MT:…).",
  "Bon signal": "Good signal",
  "Signal moyen": "Fair signal",
  "Signal faible": "Weak signal",
  "Signal inconnu": "Unknown signal",
  Coordinateur: "Coordinator",
  "Routeur de bordure Thread": "Thread border router",
  "Point d'accès Wi-Fi": "Wi-Fi access point",
  "Autres appareils": "Other modules",
  "Autre appareil": "Other device",
  relais: "relay",
  injoignable: "unreachable",
  Maillage: "Mesh",
  "Interrogation du réseau… cela peut prendre une minute.":
    "Surveying the network… this may take a minute.",
  "Relevé {when}": "Surveyed {when}",
  "Pas encore de relevé.": "Not surveyed yet.",
  "Trait plein : bon signal. Tirets : moyen. Pointillés : faible. Cercle coloré : relaie le réseau.":
    "Solid line: good signal. Dashes: fair. Dots: weak. Coloured circle: relays the network.",
  "passe par {name}": "through {name}",
  "Tester la connexion": "Test the connection",
  "Retirer « {name} » de Matter ?": "Remove “{name}” from Matter?",
  "L'appareil quitte le réseau Matter de Breezone. Pour le retrouver, il faudra l'ajouter de nouveau avec un code.":
    "The device leaves Breezone's Matter network. To get it back, add it again with a code.",
  "Retirer de Matter": "Remove from Matter",
  "Application Android sur Google Play": "Android app on Google Play",
  "Application Android": "Android app",
  " · dont certaines différées": " · some of them delayed",
  " depuis {address}": " from {address}",
  "« {name} » : {failed} action(s) en échec":
    "“{name}”: {failed} action(s) failed",
  "« {name} » est pilotée par ce serveur ({local})":
    "“{name}” is driven by this server ({local})",
  "« {name} » est reliée": "“{name}” is linked",
  "« {name} » exécutée": "“{name}” run",
  "« {name} » ne partage pas ses installations en retour. Pour les voir ici : sur ce serveur-là, Réglages › Serveurs › Nouveau partage, puis ajoutez le jeton dans Réglages › Serveurs.":
    "“{name}” does not share its installations back. To see them here: on that server, Settings › Servers › New share, then add the token in Settings › Servers.",
  "« {name} » vous partage aussi ses installations : choisissez celles à afficher dans Réglages › Serveurs.":
    "“{name}” also shares its installations with you: choose which ones to show in Settings › Servers.",
  "(vous)": "(you)",
  "{days} à {time}": "{days} at {time}",
  "{h} h": "{h} h",
  "{h} h {m}": "{h} h {m}",
  "{label} : ": "{label}: ",
  "{n} action": "{n} action",
  "{n} actions": "{n} actions",
  "{n} installation": "{n} installation",
  "{n} installations": "{n} installations",
  "{n} jours": "{n} days",
  "{n} min": "{n} min",
  "{n} WebServer(s) trouvé(s) sur {subnet}.":
    "{n} WebServer(s) found on {subnet}.",
  "{n} zone": "{n} zone",
  "{n} zone allumée": "{n} zone switched on",
  "{n} zone éteinte": "{n} zone switched off",
  "{n} zone(s) : {names}": "{n} zone(s): {names}",
  "{n} zones": "{n} zones",
  "{n} zones allumées": "{n} zones switched on",
  "{n} zones éteintes": "{n} zones switched off",
  "{n}/{total} allumée": "{n}/{total} on",
  "{n}/{total} allumées": "{n}/{total} on",
  "{n}/{total} zone allumée": "{n}/{total} zone on",
  "{n}/{total} zones allumées": "{n}/{total} zones on",
  "{name} (toute l'installation)": "{name} (whole installation)",
  "{name} actualisée": "{name} refreshed",
  "{ok} zone(s) allumée(s), {failed} sans réponse":
    "{ok} zone(s) switched on, {failed} without answer",
  "{ok} zone(s) éteinte(s), {failed} sans réponse":
    "{ok} zone(s) switched off, {failed} without answer",
  "{subnet} · détecté": "{subnet} · detected",
  "{zone} : {actions}": "{zone}: {actions}",
  "1 an": "1 year",
  "1 jour": "1 day",
  "24 h": "24 h",
  "30 j": "30 d",
  "7 j": "7 d",
  "8 caractères minimum": "8 characters minimum",
  "à {time}": "at {time}",
  "À faire quand l'autre serveur a un certificat valide. S'il n'en a pas, la connexion sera de nouveau refusée.":
    "To do once the other server has a valid certificate. If it has none, the connection will be refused again.",
  "à l'instant": "just now",
  "À quelle installation de votre compte Airzone correspond-elle ?":
    "Which installation of your Airzone account is it?",
  "À qui ce serveur est partagé": "Who this server is shared with",
  "Absente du compte Airzone": "Not in the Airzone account",
  Accepter: "Accept",
  Accès: "Access",
  "Accès · {name}": "Access · {name}",
  "Accès accordé au serveur « {name} »": "Access granted to server “{name}”",
  "Accès de {name}": "Access of {name}",
  "Accès et droits": "Access and rights",
  Action: "Action",
  Actions: "Actions",
  "Activée (interrogée régulièrement)": "Enabled (polled regularly)",
  Activer: "Enable",
  Activité: "Activity",
  Actualiser: "Refresh",
  Administrateur: "Administrator",
  Adresse: "Address",
  "Adresse (facultatif)": "Address (optional)",
  "Adresse {address}": "Address {address}",
  "Adresse de ce serveur pour l'autre":
    "Address of this server for the other one",
  "Adresse du WebServer": "WebServer address",
  "Adresse du WebServer Airzone sur le réseau local (API locale, port 3000).":
    "Address of the Airzone WebServer on the local network (local API, port 3000).",
  "Adresse enregistrée": "Address saved",
  "Adresse IP": "IP address",
  "Adresse IP ou nom": "IP address or name",
  "Adresse publique": "Public address",
  Ajouter: "Add",
  "Ajouter un serveur": "Add a server",
  "Ajouter un serveur Breezone": "Add a Breezone server",
  "Ajouter un utilisateur": "Add a user",
  "Ajouter un WebServer": "Add a WebServer",
  "Ajouter une installation": "Add an installation",
  "Ajoutez au moins une zone ou un appareil à piloter.":
    "Add at least one zone or device to drive.",
  "Alertes Airzone": "Airzone alerts",
  "Allumage inchangé": "On/off unchanged",
  Allumée: "On",
  Allumer: "Switch on",
  allumer: "switch on",
  "Ambiante {temp}": "Room {temp}",
  "{action} « {entry} » ?": "{action} “{entry}”?",
  Annuler: "Cancel",
  "Appareil déconnecté": "Device signed out",
  Appareil: "Device",
  Appareils: "Devices",
  "Appareils connectés": "Connected devices",
  Appliqué: "Applied",
  Appoint: "Auxiliary",
  "Après {h} h": "After {h} h",
  "après {n} min": "after {n} min",
  "Après {n} min": "After {n} min",
  Arrêt: "Stop",
  "au {date}": "to {date}",
  "Aucun accès": "No access",
  "Aucun autre serveur pour l'instant.": "No other server yet.",
  "Aucune installation": "No installation",
  "Aucune installation dans ce compte.": "No installation in this account.",
  "Aucune installation libre sur ce serveur : choisissez une autre façon.":
    "No free installation on this server: choose another way.",
  "Aucune installation locale à partager.": "No local installation to share.",
  "Aucune installation partagée": "No shared installation",
  "Aucune programmation dans l'application Airzone.":
    "No schedule in the Airzone app.",
  "Aucune scène. Exemple : « Je pars » — tout éteindre sauf la chambre, qui s'éteint après 1 h.":
    "No scene. Example: “Leaving” — switch everything off except the bedroom, which goes off after 1 h.",
  Auto: "Auto",
  "Automatique ({name})": "Automatic ({name})",
  Baisser: "Lower",
  Bureau: "Office",
  "C'est une installation déjà présente ici":
    "It is an installation already here",
  "C'est une installation déjà présente sur ce serveur":
    "It is an installation already on this server",
  "Ce serveur": "This server",
  "Ce serveur n'est partagé avec aucun autre.":
    "This server is not shared with any other.",
  "Ce serveur propose un partage réciproque. Il verra les installations cochées dès qu'il aura accepté votre demande ; vous pourrez révoquer ce partage dans Réglages › Serveurs.":
    "This server offers a reciprocal share. It will see the checked installations once it has accepted your request; you can revoke this share in Settings › Servers.",
  "Celle de l'interface web et des messages du serveur. L'application mobile suit la langue du téléphone.":
    "The one of the web UI and of the server messages. The mobile app follows the phone's language.",
  "Celle du jeton, sinon par ex. http://192.168.1.20:8427":
    "The token's, otherwise e.g. http://192.168.1.20:8427",
  "Celles de votre compte Airzone. Leur import en scènes Breezone arrive bientôt.":
    "Those of your Airzone account. Importing them as Breezone scenes is coming soon.",
  "Certificat accepté": "Certificate accepted",
  "Certificat de « {name} » accepté": "Certificate of “{name}” accepted",
  "Certificat HTTPS accepté manuellement":
    "HTTPS certificate accepted manually",
  "Certificat HTTPS non valide": "Invalid HTTPS certificate",
  "Certificat refusé": "Certificate refused",
  "Ces automatismes viennent d'une version plus récente de Breezone : ils ne s'exécutent pas sur ce serveur. Mettez-le à jour pour les retrouver, ou supprimez-les.":
    "These automations come from a newer version of Breezone: they do not run on this server. Update it to get them back, or delete them.",
  "Ces réglages sont propres à Breezone. Nom Airzone d'origine : « {name} ».":
    "These settings belong to Breezone. Original Airzone name: “{name}”.",
  "Cet appareil": "This device",
  "Breezone prépare cet appareil…": "Breezone is getting this device ready…",
  "Cet appareil n'est pas relié à Breezone.":
    "This device is not linked to Breezone.",
  "La lecture est passée dans un autre onglet": "Playback moved to another tab",
  "Jouer ici": "Play here",
  "Touchez la page pour laisser jouer cet appareil":
    "Touch the page to let this device play",
  "Muette : poussez le crossfader vers {deck} ou montez son volume":
    "Silent: move the crossfader towards {deck} or raise its volume",
  "Ce serveur Breezone ne joint pas le WebServer de cette installation à l'adresse indiquée ({address}). Vérifiez qu'il est allumé et sur le même réseau, ou corrigez son adresse.":
    "This Breezone server does not reach the WebServer of this installation at the address entered ({address}). Check that it is on and on the same network, or correct its address.",
  "Cette scène ne pourra plus être lancée.": "This scene can no longer be run.",
  "Changer de compte": "Change account",
  "Changer de thème": "Change theme",
  "Chaque appareil reste connecté sans redemander le mot de passe. Déconnectez ici un téléphone perdu : il est coupé immédiatement.":
    "Each device stays signed in without asking for the password again. Sign out a lost phone here: it is cut off at once.",
  "Charger plus": "Load more",
  Chaud: "Heating",
  "Chercher et relier": "Search and link",
  "Cherchez le WebServer sur le réseau du serveur (port 3000), ou saisissez son adresse.":
    "Search for the WebServer on the server's network (port 3000), or enter its address.",
  Choisir: "Choose",
  "Choisir l'installation correspondante": "Choose the matching installation",
  "Choisir les installations ({n}/{total})":
    "Choose the installations ({n}/{total})",
  "Clé révoquée": "Key revoked",
  "Commande refusée": "Command refused",
  Commandes: "Commands",
  "Comment ce serveur joint le WebServer Airzone de cette installation (MAC {mac}).":
    "How this server reaches the Airzone WebServer of this installation (MAC {mac}).",
  "Comment ce serveur joint le WebServer Airzone de cette installation.":
    "How this server reaches the Airzone WebServer of this installation.",
  "Comment ce serveur joint-il cette installation de votre compte Airzone ?":
    "How does this server reach this installation of your Airzone account?",
  "Comment ce serveur joint-il cette installation de votre compte Airzone (WebServer {mac}) ?":
    "How does this server reach this installation of your Airzone account (WebServer {mac})?",
  "Comment les autres serveurs Breezone le voient et le joignent. L'adresse publique est celle de votre tunnel Cloudflare (https://…), ou son adresse locale si les deux serveurs sont sur le même réseau.":
    "How other Breezone servers see and reach it. The public address is the one of your Cloudflare tunnel (https://…), or its local address if both servers are on the same network.",
  "Compte :": "Account:",
  "Compte Airzone": "Airzone account",
  "Configurer l'accès local": "Set up local access",
  Confirmation: "Confirmation",
  Confirmer: "Confirm",
  Connecté: "Connected",
  "Connecté le {date} · actif {when}": "Signed in on {date} · active {when}",
  "Connecté maintenant": "Connected now",
  Connectée: "Connected",
  "Connecter et importer": "Connect and import",
  "Connectez votre compte Airzone pour tout importer automatiquement, ou recherchez les WebServers Airzone sur votre réseau.":
    "Connect your Airzone account to import everything automatically, or search for the Airzone WebServers on your network.",
  Connexion: "Connection",
  "Connexion…": "Connecting…",
  Consigne: "Setpoint",
  "Consigne °": "Setpoint °",
  Copier: "Copy",
  "aucun téléphone": "no phone",
  "{n} téléphone": "{n} phone",
  "{n} téléphones": "{n} phones",
  "reçoit les notifications": "gets the notifications",
  "ne reçoit pas les notifications": "does not get the notifications",
  "À activer depuis l'appareil": "To be turned on on the device",
  Coupées: "Off",
  "Le dernier envoi a échoué : {error}":
    "The last one could not be sent: {error}",
  "Reçues sur cet appareil": "Received on this device",
  "Téléphones de {name}": "Phones of {name}",
  "Un téléphone s'ajoute seul quand on s'y connecte avec l'application.":
    "A phone adds itself when someone signs in on it with the app.",
  "Envoyer les notifications à ce compte":
    "Send the notifications to this account",
  "Les messages de l'action « Prévenir ».":
    "The messages of the “Notify” action.",
  "Les messages de l'action « Prévenir », seulement pour les automatismes dont ce compte voit tous les appareils.":
    "The messages of the “Notify” action, only for the automations where this account can see every device.",
  "actif {when}": "active {when}",
  "Téléphones et notifications": "Phones and notifications",
  "à la maison": "at home",
  absent: "away",
  "Dit si {name} est à la maison": "Tells whether {name} is home",
  "pas encore de réponse": "no answer yet",
  "sur le réseau de la maison": "on the home network",
  "pas sur le réseau de la maison": "not on the home network",
  "Chacun peut changer ces réglages sur son téléphone.":
    "Everyone can change these settings on their phone.",
  "Présence avec {name}": "Presence with {name}",
  "Breezone regarde si ce téléphone répond sur le réseau de la maison. Aucune position GPS n'est demandée.":
    "Breezone checks whether this phone answers on the home network. No GPS position is asked for.",
  "Adresse du téléphone": "Address of the phone",
  "Trouvée à sa dernière connexion depuis la maison. Réservez-la dans votre box pour qu'elle ne change pas.":
    "Found when it last connected from home. Reserve it in your router so that it does not change.",
  "Son adresse IP sur le Wi-Fi de la maison. Réservez-la dans votre box pour qu'elle ne change pas.":
    "Its IP address on the home Wi-Fi. Reserve it in your router so that it does not change.",
  "Absent après": "Away after",
  "{n} minutes sans réponse": "{n} minutes without an answer",
  "{name} est à la maison dès qu'un de ses téléphones choisis répond. Le bouton « Je suis à la maison » reste possible.":
    "{name} is home as soon as one of their chosen phones answers. The “I am home” button still works.",
  "Téléphone retiré": "Phone removed",
  "Ce téléphone est déconnecté de Breezone et ne reçoit plus de notifications. Il revient dans la liste si l'on s'y connecte à nouveau.":
    "This phone is signed out of Breezone and no longer gets notifications. It comes back to the list when someone signs in on it again.",
  "Masquer les anciennes connexions": "Hide the old sign-ins",
  "{n} connexion inactive depuis plus de 30 jours":
    "{n} sign-in unused for more than 30 days",
  "{n} connexions inactives depuis plus de 30 jours":
    "{n} sign-ins unused for more than 30 days",
  "créé le {date}": "created on {date}",
  "Créée(s) automatiquement : {list}": "Created automatically: {list}",
  Créer: "Create",
  "Créer le compte": "Create the account",
  "Créer le jeton": "Create the token",
  Dans: "In",
  "dans {h} h {m}": "in {h} h {m}",
  "dans {m} min": "in {m} min",
  "dans un instant": "in a moment",
  Déconnecter: "Sign out",
  "Déduit de l'adresse du serveur ; enregistrez-le pour le fixer.":
    "Deduced from the server address; save it to fix it.",
  "Déjà ajouté": "Already added",
  "Déjà pilotée ici": "Already driven here",
  Délier: "Unlink",
  "Délivré à": "Issued to",
  "Demande d'accès": "Access request",
  "Dernière : {when}": "Last: {when}",
  "Dernière connexion {when}": "Last connection {when}",
  "Dernière réponse {when}": "Last answer {when}",
  "Dernière synchro : {when}": "Last sync: {when}",
  "Dernière synchronisation en échec": "Last synchronisation failed",
  Désactivée: "Disabled",
  Déshumidification: "Dry",
  Dimanche: "Sunday",
  Droit: "Permission",
  "du {date}": "from {date}",
  "E-mail Airzone": "Airzone e-mail",
  Échec: "Failed",
  "Émis par": "Issued by",
  "Empreinte SHA-256": "SHA-256 fingerprint",
  "En attente": "Waiting",
  "En attente d'acceptation": "Waiting for approval",
  "En attente de votre réponse": "Waiting for your answer",
  "En attente des données du WebServer…": "Waiting for WebServer data…",
  "En demande": "Demanding",
  "En retour de l'invitation de « {name} ».":
    "In return for the invitation of “{name}”.",
  "En semaine": "Weekdays",
  "Enregistré dans les réglages.": "Saved in the settings.",
  Enregistrer: "Save",
  "Enregistrer et tester": "Save and test",
  "Enregistrer l'adresse": "Save the address",
  "Envoi en cours": "Sending",
  Erreur: "Error",
  "et {n} autre": "and {n} other",
  "et {n} autres": "and {n} others",
  "État des centrales Airzone et journal en temps réel.":
    "State of the Airzone units and live log.",
  Éteindre: "Switch off",
  éteindre: "switch off",
  Éteinte: "Off",
  "ex. 192.168.1.0/24": "e.g. 192.168.1.0/24",
  "ex. Étage": "e.g. Upstairs",
  "ex. Je pars": "e.g. Leaving",
  "ex. Réveil": "e.g. Wake-up",
  "Examiner le certificat": "Review the certificate",
  Expiré: "Expired",
  "expire le {date}": "expires on {date}",
  "Facultatif. Le pilotage n'utilise jamais le cloud : Breezone y lit seulement vos installations (nom, ville), vos groupes de zones et leur ordre, crée automatiquement les installations trouvées sur ce réseau, puis resynchronise chaque jour sans écraser vos personnalisations.":
    "Optional. Driving never uses the cloud: Breezone only reads your installations there (name, city), your zone groups and their order, creates the installations found on this network automatically, then synchronises again every day without overwriting your customisations.",
  "Faire confiance à ce certificat": "Trust this certificate",
  "Faites confiance à ce certificat seulement si vous savez pourquoi il n'est pas valide (par exemple un certificat du NAS qui ne couvre pas ce nom). Pour en être sûr, comparez l'empreinte avec celle affichée par votre navigateur sur cette adresse. Breezone n'acceptera ensuite que ce certificat précis et vous redemandera votre accord s'il change.":
    "Only trust this certificate if you know why it is not valid (for example a NAS certificate that does not cover this name). To be sure, compare the fingerprint with the one your browser shows for this address. Breezone will then accept only this exact certificate and will ask you again if it changes.",
  Fermer: "Close",
  "firmware {v}": "firmware {v}",
  Froid: "Cooling",
  "Groupe (étage, pièce…)": "Group (floor, room…)",
  "Groupe {name}": "Group {name}",
  Heure: "Time",
  Historique: "History",
  "Hors ligne": "Offline",
  "https://breezone.mondomaine.fr ou http://192.168.1.20:8427":
    "https://breezone.mydomain.com or http://192.168.1.20:8427",
  Humidité: "Humidity",
  Identifiant: "User name",
  "Identifiant ou mot de passe incorrect": "Wrong user name or password",
  "Identifiants non mémorisés": "Credentials not remembered",
  "Il n'a pas accepté le partage réciproque.":
    "It did not accept the reciprocal share.",
  "Il vous partage aussi ses installations : elles apparaîtront dans « Quels serveurs partagent avec celui-ci » dès que vous accepterez.":
    "It also shares its installations with you: they will show under “Which servers share with this one” as soon as you accept.",
  "Importées de votre compte Airzone, avec la façon dont ce serveur joint leur WebServer.":
    "Imported from your Airzone account, with the way this server reaches their WebServer.",
  "Importer depuis Airzone": "Import from Airzone",
  "Inchangée ({date})": "Unchanged ({date})",
  "Indiquez-le (ex. 192.168.1.0/24).": "Enter it (e.g. 192.168.1.0/24).",
  Injoignable: "Unreachable",
  Installation: "Installation",
  "Installation ajoutée": "Installation added",
  "Installation de ce serveur": "Installation of this server",
  "Installation jointe": "Installation joined",
  "Installation modifiée": "Installation changed",
  "Installation non jointe": "Installation not joined",
  "Installation supprimée": "Installation deleted",
  Installations: "Installations",
  "Installations affichées mises à jour": "Shown installations updated",
  "Installations que « {name} » partage avec ce serveur : cochez celles à afficher ici. Celles qu'il partagera plus tard seront affichées jusqu'à ce que vous les décochiez.":
    "Installations “{name}” shares with this server: check the ones to show here. Those it shares later will be shown until you uncheck them.",
  "Invitation expirée : supprimez-la et créez-en une nouvelle":
    "Invitation expired: delete it and create a new one",
  "Invitation non utilisée": "Unused invitation",
  "Invitation valable jusqu'à {date}": "Invitation valid until {date}",
  jamais: "never",
  "Jamais connecté": "Never connected",
  "Jamais joint": "Never reached",
  "Jeton copié": "Token copied",
  "Jeton d'invitation": "Invitation token",
  "Jeton d'invitation · {label}": "Invitation token · {label}",
  Jeudi: "Thursday",
  "Joint par ce serveur": "Reached by this server",
  "Jointe via le serveur {name}": "Joined through server {name}",
  Jours: "Days",
  "Jusqu'à révocation": "Until revoked",
  "L'autre serveur perd l'accès à ces installations immédiatement.":
    "The other server loses access to these installations at once.",
  "L'autre serveur pourra aussi vous partager ses installations : elles apparaîtront dans « Quels serveurs partagent avec celui-ci » une fois la demande acceptée.":
    "The other server may also share its installations with you: they will show under “Which servers share with this one” once the request is accepted.",
  "L'installation est sur un autre site, pilotée par le serveur Breezone installé là-bas. Sur ce serveur : Réglages › Serveurs › Nouveau partage, puis ajoutez son jeton ici. Les installations partagées sont reconnues automatiquement (même WebServer).":
    "The installation is on another site, driven by the Breezone server installed there. On that server: Settings › Servers › New share, then add its token here. Shared installations are recognised automatically (same WebServer).",
  "La synchronisation s'arrête. Vos installations et groupes restent dans Breezone.":
    "Synchronisation stops. Your installations and groups stay in Breezone.",
  "Lancée à la demande et exécutée par le serveur Breezone. Chaque action peut attendre (« après 2 h »). Pour une heure fixe, créez une programmation.":
    "Started on demand and run by the Breezone server. Each action can wait (“after 2 h”). For a fixed time, create a schedule.",
  Lancer: "Run",
  Langue: "Language",
  "Le mode s'applique à toutes les zones du système (réglé sur la zone maître).":
    "The mode applies to every zone of the system (set on the master zone).",
  "Le mode s'applique à toutes les zones du système.":
    "The mode applies to every zone of the system.",
  "Le mot de passe n'est pas mémorisé : saisissez-le pour synchroniser.":
    "The password is not remembered: enter it to synchronise.",
  "le réseau": "the network",
  "Le réseau du serveur n'est pas défini : indiquez l'adresse du WebServer, ou définissez le réseau en haut de la page.":
    "The server's network is not set: enter the WebServer address, or set the network at the top of the page.",
  "Le serveur « {name} » demande l'accès{from}{when}. Acceptez seulement si c'est bien vous qui venez d'utiliser l'invitation.":
    "Server “{name}” asks for access{from}{when}. Only accept if you just used the invitation yourself.",
  "Le serveur {node} ne transmet pas cette installation : {error}":
    "Server {node} does not relay this installation: {error}",
  "Le serveur tourne dans un conteneur et ne peut pas le deviner : indiquez-le (ex. 192.168.1.0/24).":
    "The server runs in a container and cannot guess it: enter it (e.g. 192.168.1.0/24).",
  "Le WebServer {address} ne répond pas : {error}":
    "WebServer {address} does not answer: {error}",
  "Le WebServer est sur le même réseau que ce serveur. Breezone vérifie qu'il s'agit bien de celui de cette installation (adresse MAC).":
    "The WebServer is on the same network as this server. Breezone checks that it is the one of this installation (MAC address).",
  "Le week-end": "Weekends",
  "Lecture et pilotage": "Read and control",
  "Lecture seule": "Read-only",
  "Lecture seule : vous pouvez consulter cette installation, pas la piloter.":
    "Read-only: you can view this installation, not drive it.",
  "Les mots de passe ne correspondent pas": "The passwords do not match",
  "Les serveurs d'autres sites qui partagent une partie d'eux-mêmes avec celui-ci : vous la pilotez d'ici, sans VPN. Les serveurs se parlent entre eux ; la clé n'arrive jamais sur les téléphones.":
    "The servers of other sites that share part of themselves with this one: you drive it from here, without a VPN. The servers talk to each other; the key never reaches the phones.",
  "Les WebServers Airzone que ce serveur Breezone joint directement (un WebServer = une installation).":
    "The Airzone WebServers this Breezone server reaches directly (one WebServer = one installation).",
  "Lien retiré": "Link removed",
  "lui-même (auto-signé)": "itself (self-signed)",
  Lundi: "Monday",
  Maison: "Home",
  "Maison de Camille": "Camille's house",
  Mardi: "Tuesday",
  "Mémoriser (chiffré) pour la synchro quotidienne":
    "Remember (encrypted) for the daily sync",
  Mercredi: "Wednesday",
  "Mes installations": "My installations",
  "Minuterie : {label}": "Timer: {label}",
  "Minuterie annulée": "Timer cancelled",
  Minuteries: "Timers",
  "Mise(s) à jour : {list}": "Updated: {list}",
  Mode: "Mode",
  "Mode {mode} appliqué": "{mode} mode applied",
  "Mode {mode} appliqué à tout le système":
    "{mode} mode applied to the whole system",
  "Mode {mode} appliqué au système {id}": "{mode} mode applied to system {id}",
  "Mode inchangé": "Mode unchanged",
  Modifier: "Edit",
  "Modifier l'installation": "Edit the installation",
  "Modifier la programmation": "Edit the schedule",
  "Modifier la scène": "Edit the scene",
  "Modifier le partage": "Edit the share",
  "Mon compte": "My account",
  Monter: "Raise",
  "Mot de passe": "Password",
  "Mot de passe (8 caractères min.)": "Password (8 characters min.)",
  "Mot de passe actuel": "Current password",
  "Mot de passe Airzone": "Airzone password",
  "Mot de passe modifié — vos autres appareils ont été déconnectés":
    "Password changed — your other devices were signed out",
  Nom: "Name",
  "Nom affiché": "Displayed name",
  Non: "No",
  "Non défini": "Not set",
  "Non jointe": "Not joined",
  "Non jointe(s) depuis ce serveur : {list}":
    "Not joined from this server: {list}",
  "Nouveau mot de passe": "New password",
  "Nouveau mot de passe pour {name}": "New password for {name}",
  "Nouveau partage": "New share",
  "Nouvel utilisateur": "New user",
  Nouvelle: "New",
  "Nouvelle programmation": "New schedule",
  "Nouvelle scène": "New scene",
  "Ordre dans le groupe": "Order in the group",
  Oublier: "Forget",
  "Oublier le compte Airzone ?": "Forget the Airzone account?",
  "Par dates": "By dates",
  "Partage expiré": "Share expired",
  "Partage modifié": "Share changed",
  "Partage réciproque": "Reciprocal share",
  "Partage révoqué": "Share revoked",
  "Partager aussi mes installations avec « {name} »":
    "Also share my installations with “{name}”",
  "Pas de réponse": "No answer",
  "Pas encore assez de relevés : ils s'accumulent toutes les 5 minutes.":
    "Not enough readings yet: they accumulate every 5 minutes.",
  "Passer en mode {mode} ?": "Switch to {mode} mode?",
  Personnaliser: "Customise",
  "Modes de {name}": "Modes of {name}",
  "Pièce mise à jour": "Room updated",
  "Personnaliser la pièce": "Customise the room",
  "Nom du radiateur": "Heater name",
  "Nom du radiateur {n}": "Name of heater {n}",
  "Le nom de la pièce change partout où elle apparaît. L'ordre et l'icône des pièces se règlent dans Réglages › Pièces.":
    "The name of the room changes everywhere it appears. The order and the icons of the rooms are set in Settings › Rooms.",
  "Personnaliser la zone": "Customise the zone",
  Pilotage: "Control",
  "Pilotée ici": "Driven here",
  "Plusieurs actions lancées d'un geste ; chacune peut attendre (ex. éteindre le salon tout de suite, l'étage après 2 h).":
    "Several actions started at once; each one can wait (e.g. switch the living room off right away, upstairs after 2 h).",
  Port: "Port",
  "Pour qui": "For whom",
  Programmations: "Schedules",
  Programmer: "Schedule",
  "Proposer à l'autre serveur de partager aussi ses installations avec celui-ci. Il choisira lesquelles en ajoutant le jeton ; elles apparaîtront ici quand vous accepterez sa demande.":
    "Offer the other server to share its installations with this one too. It will choose which ones when adding the token; they will show here when you accept its request.",
  Quand: "When",
  "Recherche sur {subnet}": "Searching {subnet}",
  Rechercher: "Search",
  "Rechercher sur le réseau": "Search the network",
  Réciproque: "Reciprocal",
  "Reconnexion…": "Reconnecting…",
  Refusé: "Refused",
  "Refusé si son WebServer (adresse MAC) n'est pas celui de cette installation.":
    "Refused if its WebServer (MAC address) is not the one of this installation.",
  Refuser: "Refuse",
  "Refuser la demande de « {name} » ?": "Refuse the request of “{name}”?",
  Réglages: "Settings",
  Serveurs: "Servers",
  "Quels serveurs partagent avec celui-ci": "Which servers share with this one",
  "Réglages de l'installation": "Installation settings",
  Relier: "Link",
  "Relier « {name} »": "Link “{name}”",
  "Relier « {name} » à Airzone": "Link “{name}” to Airzone",
  "Renseignez d'abord l'adresse publique de ce serveur (Réglages › Serveurs › Ce serveur) : l'autre serveur en a besoin pour le joindre.":
    "First set the public address of this server (Settings › Servers › This server): the other server needs it to reach it.",
  "Réseau de ce serveur": "This server's network",
  "Réseau du serveur : {subnet}": "Server network: {subnet}",
  "Réseau du serveur : automatique": "Server network: automatic",
  "Réseau local à renseigner": "Local network to set",
  "Rétablir la vérification habituelle": "Restore the usual check",
  "Rétablir la vérification HTTPS habituelle ?":
    "Restore the usual HTTPS check?",
  Retirer: "Remove",
  "Retirer « {name} » ?": "Remove “{name}”?",
  Retour: "Back",
  Révoquer: "Revoke",
  "Révoquer « {name} » ?": "Revoke “{name}”?",
  "Rien pour le moment.": "Nothing yet.",
  Rôle: "Role",
  Routines: "Routines",
  "Routines Airzone": "Airzone routines",
  "Saisir l'adresse": "Enter the address",
  Samedi: "Saturday",
  "Scène créée": "Scene created",
  "Scène modifiée": "Scene changed",
  Scènes: "Scenes",
  "Se connecter": "Sign in",
  "Se déconnecter": "Sign out",
  Session: "Session",
  "Ce navigateur ne pourra plus piloter la maison tant que vous ne vous reconnectez pas.":
    "This browser will no longer drive the home until you sign in again.",
  Sécurité: "Security",
  "serveur « {name} »": "server “{name}”",
  "Serveur « {name} » ajouté : acceptez la demande sur ce serveur pour voir ses installations":
    "Server “{name}” added: accept the request on that server to see its installations",
  "Serveur Breezone {version}": "Breezone server {version}",
  "Serveur enregistré": "Server saved",
  "Ses installations apparaîtront quand « {name} » aura accepté la demande (Réglages › Serveurs sur ce serveur)":
    "Its installations will show when “{name}” has accepted the request (Settings › Servers on that server)",
  "Ses installations disparaîtront de ce serveur (historique local compris). Pensez à révoquer le partage sur l'autre serveur.":
    "Its installations will disappear from this server (local history included). Remember to revoke the share on the other server.",
  "Son historique et ses réglages Breezone seront supprimés.":
    "Its history and Breezone settings will be deleted.",
  "Son historique et ses réglages Breezone seront supprimés. Le WebServer n'est pas modifié.":
    "Its history and Breezone settings will be deleted. The WebServer is not changed.",
  "Son WebServer est sur le même réseau":
    "Its WebServer is on the same network",
  Supprimer: "Delete",
  "Supprimer « {name} » ?": "Delete “{name}”?",
  "Supprimer {name} ?": "Delete {name}?",
  Sur: "On",
  "Sur l'autre serveur Breezone : Réglages › Serveurs › Ajouter, puis collez ce jeton (ou scannez le QR code avec l'application). Il est utilisable une seule fois, pendant 15 minutes, et ne contient aucune clé d'accès. Vous devrez ensuite accepter la demande ici, dans « À qui ce serveur est partagé ».":
    "On the other Breezone server: Settings › Servers › Add, then paste this token (or scan the QR code with the app). It can be used only once, for 15 minutes, and holds no access key. You will then have to accept the request here, in “Who this server is shared with”.",
  "Sur le serveur de l'autre site : Réglages › Serveurs › Nouveau partage. Collez ici le jeton obtenu (valable 15 minutes, une seule fois), puis acceptez la demande sur ce serveur-là. Ses installations apparaîtront alors ici. Les deux serveurs se reconnaissent ensuite par une signature : aucune clé ne circule.":
    "On the server of the other site: Settings › Servers › New share. Paste the token here (valid 15 minutes, once), then accept the request on that server. Its installations will then show here. Both servers then recognise each other by a signature: no key travels.",
  "Synchro quotidienne": "Daily sync",
  "Synchronisation terminée": "Synchronisation done",
  "Synchroniser maintenant": "Synchronise now",
  Système: "System",
  "Système {id}": "System {id}",
  Température: "Temperature",
  "Temps réel": "Live",
  Terminé: "Done",
  Tester: "Test",
  "Tous les jours": "Every day",
  "Tous ses appareils seront déconnectés.":
    "All their devices will be signed out.",
  Tout: "All",
  "Tout allumer": "Switch all on",
  "Tout de suite": "Right away",
  "Tout éteindre": "Switch all off",
  "Toutes les installations": "All installations",
  "Toutes les installations du compte Airzone sont déjà reliées.":
    "All the installations of the Airzone account are already linked.",
  "Toutes les zones": "All zones",
  "Un administrateur doit d'abord ajouter une installation.":
    "An administrator must first add an installation.",
  "Un administrateur voit et pilote toutes les installations.":
    "An administrator sees and drives every installation.",
  Utilisateur: "User",
  "Utilisateur créé": "User created",
  "Utilisateur modifié": "User changed",
  Utilisateurs: "Users",
  Valable: "Valid",
  "Valable pour": "Valid for",
  Validité: "Validity",
  Veille: "Sleep",
  Vendredi: "Friday",
  Ventilation: "Fan",
  "Vérification HTTPS habituelle rétablie": "Usual HTTPS check restored",
  "via {name}": "via {name}",
  "Via {name}": "Via {name}",
  "Via un autre serveur": "Through another server",
  "Vide = l'adresse publique de ce serveur. HTTP n'est accepté que vers une adresse locale.":
    "Empty = the public address of this server. HTTP is only accepted towards a local address.",
  "vide = recherche": "empty = search",
  "vide = recherche sur {subnet}": "empty = search {subnet}",
  "Vos installations": "Your installations",
  "Vos installations Airzone": "Your Airzone installations",
  "Vos installations et groupes restent dans Breezone.":
    "Your installations and groups stay in Breezone.",
  "vue {when}": "seen {when}",
  "WebServer joignable": "WebServer reachable",
  "WebServers sur le réseau de ce serveur":
    "WebServers on this server's network",
  Zone: "Zone",
  "Zone {id}": "Zone {id}",
  "Zone introuvable.": "Zone not found.",
  "Zone mise à jour": "Zone updated",
  Zones: "Zones",
  "Min – max": "Min – max",
  Confort: "Comfort",
  "Confort jour par jour": "Comfort day by day",
  "Part du temps allumée où la température est à ±0,5° de la consigne":
    "Share of the time on with the temperature within ±0.5° of the setpoint",
  "Allumée, par jour": "On, per day",
  "En demande, par jour": "In demand, per day",
  "Enregistrer le temps de demande des zones":
    "Record the demand time of the zones",
  "Durée pendant laquelle chaque zone demande du chaud ou du froid, gardée avec l'historique. Les serveurs à qui l'installation est partagée suivent ce réglage.":
    "How long each zone asks for heat or cold, kept with the history. The servers the installation is shared with follow this setting.",
  "Température sur 24 h : de {min} à {max}":
    "Temperature over 24 h: {min} to {max}",
  Moyenne: "Moderate",
  "Température moyenne": "Mean temperature",
  "Qualité de l'air": "Air quality",
  "Purification arrêtée": "Purification off",
  "Purification en marche": "Purification on",
  "Purification automatique": "Automatic purification",
  Maintenant: "Now",
  "Pas de mesure": "No measure",
  "Air de bonne qualité": "Good air quality",
  "du temps mesuré sur la période": "of the measured time over the period",
  "Qualité de l'air : {level}": "Air quality: {level}",
  Bonne: "Good",
  Mauvaise: "Poor",
  "Humidité moyenne": "Mean humidity",
  "Mesurée par le thermostat de la zone ; heure par heure dans l'historique":
    "Measured by the zone's thermostat; hour by hour in the history",
  "Glissez les poignées sous le graphique pour zoomer, touchez la légende pour masquer une courbe":
    "Drag the handles under the chart to zoom, tap the legend to hide a curve",
  Périodes: "Periods",
  Période: "Period",
  Chauffage: "Heating",
  Refroidissement: "Cooling",
  "Chauffage et refroidissement estimés d'après l'écart à la consigne : enregistrez le temps de demande de l'installation pour les mesurer.":
    "Heating and cooling estimated from the gap to the setpoint: record the demand time of the installation to measure them.",
  "Breezone {version} disponible": "Breezone {version} available",
  "Les mises à jour depuis l'interface sont désactivées sur ce serveur (BREEZONE_SELF_UPDATE=false).":
    "Updates from the web UI are turned off on this server (BREEZONE_SELF_UPDATE=false).",
  "Breezone ne publie pas de version pour ce système : mettez à jour l'image Docker.":
    "Breezone publishes no build for this system: update the Docker image.",
  "Ce serveur est une version de développement : mettez-le à jour depuis les sources.":
    "This server is a development build: update it from the sources.",
  "Les fichiers de cette version ne sont pas encore publiés : réessayez dans quelques minutes.":
    "The files of this version are not published yet: try again in a few minutes.",
  "Cette version n'a pas démarré sur ce serveur : elle n'est plus proposée. Mettez à jour l'image Docker, ou attendez la suivante.":
    "This version did not start on this server: it is no longer offered. Update the Docker image, or wait for the next one.",
  "Breezone {version} est installé": "Breezone {version} is installed",
  "Breezone est à jour": "Breezone is up to date",
  bêta: "beta",
  "confort thermique": "heating & cooling",
  volets: "shutters",
  "orientation des lames": "slat tilt",
  lumières: "lights",
  énergie: "energy",
  recharge: "charging",
  piscine: "pool",
  "suivi en direct": "live updates",
  pilotage: "control",
  "programmations Airzone": "Airzone schedules",
  "échange des versions": "version exchange",
  "Fonctions limitées": "Limited features",
  "À mettre à jour": "Needs an update",
  "Les deux serveurs ne se comprennent plus : mettez à jour le plus ancien.":
    "The two servers no longer understand each other: update the older one.",
  "Pas encore sur « {name} » : {list}. Mettez-le à jour.":
    "Not on “{name}” yet: {list}. Update it.",
  "« {name} » sait aussi : {list}. Mettez à jour ce serveur pour en profiter.":
    "“{name}” can also do: {list}. Update this server to use it.",
  "Réseau (général)": "Grid (whole home)",
  "Production solaire": "Solar production",
  Batterie: "Battery",
  Désactivé: "Disabled",
  allumé: "on",
  éteint: "off",
  "{value} consommés": "{value} consumed",
  "{value} injectés": "{value} returned",
  Indisponible: "Unavailable",
  Mesure: "Measures",
  "Autres usages": "Other uses",
  "Libellé dans Énergie": "Name on the Energy page",
  "« {name} » retiré": "“{name}” removed",
  "Ses appareils disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié.":
    "Its devices leave Breezone, with their settings. The hardware is not changed.",
  "Aucun appareil lu pour l'instant.": "No device read yet.",
  "« {name} » ajouté": "“{name}” added",
  "« {name} » ajouté, mais ne répond pas pour l'instant":
    "“{name}” added, but it does not answer for now",
  "Non pris en charge": "Not supported",
  "Ajouter un module": "Add a module",
  Réseau: "Network",
  "Recherche sur le réseau… (une demi-minute environ)":
    "Searching the network… (about half a minute)",
  "Aucun produit trouvé sur {subnet}.": "No product found on {subnet}.",
  Modules: "Modules",
  "Mettre à jour automatiquement": "Update automatically",
  "Breezone cherche une nouvelle version toutes les heures et l'installe seul, avec une sauvegarde de la base. Les modules incompatibles sont remplacés ou désactivés.":
    "Breezone looks for a new version every hour and installs it on its own, after backing up the database. Incompatible modules are replaced or disabled.",
  "Breezone cherche une nouvelle version toutes les heures, sur son dépôt officiel.":
    "Breezone looks for a new version every hour, on its official repository.",
  "Recevoir les versions bêta": "Receive beta versions",
  "Les nouveautés avant tout le monde, avec un risque de défauts. Si une bêta ne démarre pas, Breezone revient seul à la version d'avant.":
    "New features before everyone else, with a risk of bugs. If a beta does not start, Breezone goes back to the previous version on its own.",
  "Ce serveur reste sur cette bêta jusqu'à la prochaine version stable : revenir en arrière n'est pas possible, la base de données a pu évoluer.":
    "This server stays on this beta until the next stable version: going back is not possible, the database may have changed.",
  "C'est une version bêta : une fois installée, ce serveur ne pourra revenir qu'à une version plus récente.":
    "This is a beta version: once installed, this server can only move to a newer version.",
  "La mise à jour vers Breezone {version} a été annulée":
    "The update to Breezone {version} was undone",
  "Cette version n'a pas démarré : Breezone est revenu à la version {to}, avec la base de données d'avant la mise à jour.":
    "This version did not start: Breezone went back to version {to}, with the database from before the update.",
  "Version de Breezone": "Breezone version",
  "Dernière recherche de mise à jour : {when}":
    "Last check for updates: {when}",
  "Breezone cherche une nouvelle version une fois par jour, sur son dépôt officiel.":
    "Breezone looks for a new version once a day, on its official repository.",
  "Version installée": "Installed version",
  "Dernière version publiée": "Latest release",
  "Rechercher une mise à jour": "Check for updates",
  "Breezone {version} est disponible": "Breezone {version} is available",
  "Le serveur et l'interface web sont mis à jour ensemble. Les applications mobiles se mettent à jour par leur magasin.":
    "The server and the web UI are updated together. The mobile apps update through their store.",
  "Téléchargement…": "Downloading…",
  "Vérification de la signature, installation et sauvegarde de la base…":
    "Checking the signature, installing and backing up the database…",
  "Le serveur ne répond pas encore. S'il ne revient pas, redémarrez le conteneur : la version précédente reprendra automatiquement.":
    "The server does not answer yet. If it does not come back, restart the container: the previous version will resume on its own.",
  "Redémarrage sur la nouvelle version : la page se rechargera d'elle-même.":
    "Restarting on the new version: the page will reload by itself.",
  "La mise à jour a échoué": "The update failed",
  "Breezone n'a pas changé de version.": "Breezone did not change version.",
  "Avec Docker, vous pouvez aussi mettre à jour l'image : « docker compose pull && docker compose up -d », ou depuis votre gestionnaire de conteneurs.":
    "With Docker, you can also update the image: “docker compose pull && docker compose up -d”, or from your container manager.",
  "Mettre à jour vers {version}": "Update to {version}",
  "Notes de version": "Release notes",
  "Mettre à jour vers Breezone {version} ?": "Update to Breezone {version}?",
  "Breezone télécharge cette version depuis son dépôt officiel, vérifie sa signature, sauvegarde la base de données puis redémarre : quelques secondes d'interruption. Si la nouvelle version ne démarre pas, Breezone revient seul à la version actuelle.":
    "Breezone downloads this version from its official repository, checks its signature, backs up the database, then restarts: a few seconds of interruption. If the new version does not start, Breezone goes back to the current one by itself.",
  Énergie: "Energy",
  "Réseau (toute la maison)": "Grid (whole home)",
  Consommation: "Consumption",
  Production: "Production",
  "dont {kwh} solaires": "of which {kwh} solar",
  "{kwh} injectés": "{kwh} returned",
  "tirés du réseau": "drawn from the grid",
  Autoconsommation: "Self-consumption",
  "de la production utilisée sur place": "of the production used on site",
  Autonomie: "Self-sufficiency",
  "de la consommation couverte": "of the consumption covered",
  "restitués · {kwh} chargés": "released · {kwh} charged",
  Solaire: "Solar",
  "au repos": "idle",
  "en charge": "charging",
  restitue: "discharging",
  injectés: "returned",
  "En ce moment": "Right now",
  "Mis à jour toutes les 5 s · les points vont dans le sens de l'énergie":
    "Updated every 5 s · the dots move the way the energy goes",
  "Surplus {power}": "Surplus {power}",
  "{share} couverts": "{share} covered",
  "Réseau (+ tiré / − injecté)": "Grid (+ drawn / − returned)",
  "Batterie (+ charge / − restitue)": "Battery (+ charging / − discharging)",
  "Aujourd'hui": "Today",
  "Puissance toutes les 15 minutes": "Power every 15 minutes",
  "Jour précédent": "Previous day",
  "Jour suivant": "Next day",
  "Pas encore de relevés ce jour-là : ils s'accumulent toutes les 5 minutes.":
    "No readings that day yet: they build up every 5 minutes.",
  Injecté: "Returned",
  "Par jour": "Per day",
  "Où va l'énergie": "Where the energy goes",
  "Consommation du jour par usage": "Today's consumption by use",
  "Consommation de la période par usage": "Consumption over the period by use",
  "Rien de mesuré sur la période.": "Nothing measured over the period.",
  "Non affectée": "Not assigned",
  "Consommation de {name}": "Consumption of {name}",
  "Appareils mesurés": "Measured devices",
  "Affecter les voies": "Assign the channels",
  "Phase {p}": "Phase {p}",
  Usage: "Use",
  Puissance: "Power",
  Relais: "Relay",
  "Relais de {name}": "Relay of {name}",
  "Aucune mesure d'énergie": "No energy measure",
  "Ajoutez un compteur (Shelly Pro 3EM, Pro EM, prise…) dans Réglages › Modules, puis dites ce que mesure chaque voie : le réseau, la production solaire, ou la consommation d'un appareil.":
    "Add a meter (Shelly Pro 3EM, Pro EM, plug…) in Settings › Modules, then say what each channel measures: the grid, the solar production, or the consumption of a device.",
  "Ouvrir Réglages › Modules": "Open Settings › Modules",
  Jour: "Day",
  "7 jours": "7 days",
  "30 jours": "30 days",
  "{n} mesure": "{n} measure",
  "{n} mesures": "{n} measures",
  "Réseau électrique": "Grid",
  Recharge: "Charging",
  "{value} cette session": "{value} this session",
  Disponible: "Available",
  "Câble branché": "Cable plugged in",
  "En charge": "Charging",
  Défaut: "Fault",
  "En pause": "Paused",
  Intensité: "Current",
  "Intensité maximale": "Maximum current",
  "La borne adapte l'intensité selon sa propre pince (mode dynamique).":
    "The charger adapts the current from its own clamp (dynamic mode).",
  "Énergie à ajouter": "Energy to add",
  "Puissance de charge": "Charging power",
  "Dernières 24 heures": "Last 24 hours",
  "Session : {duration}": "Session: {duration}",
  "Aucune session en cours": "No session in progress",
  Verrouillée: "Locked",
  Déverrouillée: "Unlocked",
  Arrêter: "Stop",
  "Énergie ajoutée": "Energy added",
  "arrêt à {kwh}": "stops at {kwh}",
  "réglée par la borne": "set by the charger",
  "maximum fixé par Breezone": "maximum set by Breezone",
  "Aucune borne": "No charger",
  "Ajoutez votre borne (V2C Trydan) dans Réglages › Modules : Breezone la trouve sur le réseau.":
    "Add your charger (V2C Trydan) in Settings › Modules: Breezone finds it on the network.",
  "Véhicule branché": "Vehicle plugged in",
  "Aucun véhicule branché": "No vehicle plugged in",
  "{value} aujourd'hui": "{value} today",
  "{kwh} aujourd'hui": "{kwh} today",
  "{n} panneau": "{n} panel",
  "{n} panneaux": "{n} panels",
  "Aucune installation : connectez votre compte Airzone (onglet « Compte Airzone » ci-dessus), ou ajoutez-en une.":
    "No installation: connect your Airzone account (“Airzone account” tab above), or add one.",
  "1 appareil": "1 device",
  "{n} appareils": "{n} devices",
  "1 installation": "1 installation",
  "« {name} » répond": "“{name}” answers",
  "API HTTP locale de la borne : aucun compte ni réglage dans V2C Cloud":
    "Local HTTP API of the charger: no account or setting in V2C Cloud",
  "API RPC locale du Shelly : aucun compte Shelly Cloud nécessaire":
    "Local RPC API of the Shelly: no Shelly Cloud account needed",
  "Breezone désactive le mode dynamique de la borne et règle lui-même l'intensité.":
    "Breezone turns the charger's dynamic mode off and sets the current itself.",
  "Breezone ne fait que lire : utile si la borne a déjà sa pince de mesure et que ses réglages vous conviennent.":
    "Breezone only reads: useful if the charger already has its clamp and its settings suit you.",
  "Ce que fait le module": "What the module does",
  "Confort thermique · intégré à Breezone":
    "Heating & cooling · built into Breezone",
  "Dernier relevé": "Last reading",
  Écrit: "Writes",
  "état, véhicule branché, puissance, énergie et durée de la session, intensité, pause, verrou":
    "state, vehicle plugged in, power, session energy and duration, current, pause, lock",
  État: "State",
  Firmware: "Firmware",
  "intensité (6 à 32 A), lancement et arrêt de la charge, verrou, mode dynamique":
    "current (6 to 32 A), start and stop of the charge, lock, dynamic mode",
  "L'API locale de la Trydan n'a pas de mot de passe : tout appareil du réseau local peut la piloter. Réservez-lui une adresse IP fixe (bail DHCP) ; si elle change, « Rechercher » retrouve la borne.":
    "The Trydan's local API has no password: any device on the local network can drive it. Reserve it a fixed IP address (DHCP lease); if it changes, “Search” finds the charger again.",
  "La borne (mode dynamique V2C)": "The charger (V2C dynamic mode)",
  "La Trydan a son propre mode solaire (« dynamique ») : un seul des deux doit piloter.":
    "The Trydan has its own solar mode (“dynamic”): only one of the two must drive it.",
  Lu: "Reads",
  "marche et arrêt des relais": "relays on and off",
  "Nommez chaque appareil et dites ce que mesure chaque voie : la page Énergie s'en sert.":
    "Name each device and say what each channel measures: the energy page uses it.",
  "Protocole local de la clé Wi-Fi (port 10081) : aucun compte S-Miles Cloud nécessaire":
    "Local protocol of the Wi-Fi stick (port 10081): no S-Miles Cloud account needed",
  "puissance, tension, fréquence, température et production de chaque micro-onduleur ; puissance et production de chaque panneau":
    "power, voltage, frequency, temperature and production of each micro-inverter; power and production of each panel",
  "puissance, tension, intensité, énergie consommée et injectée de chaque voie ; état des relais":
    "power, voltage, current, energy consumed and returned on each channel; relay state",
  "Qui règle l'intensité ?": "Who sets the current?",
  Relevé: "Reading",
  "rien : lecture seule": "nothing: read only",
  "toutes les 30 s (la clé supporte mal les relevés fréquents)":
    "every 30 s (the stick copes badly with frequent readings)",
  "toutes les 5 s": "every 5 s",
  "Service de télécommande d'Android TV (ports 6466 et 6467, comme l'application Google TV) : appairé avec le code affiché sur le téléviseur, sans compte Google":
    "Android TV's remote service (ports 6466 and 6467, as the Google TV app): paired with the code the TV shows, without a Google account",
  "allumé ou en veille, volume, son coupé, application en cours":
    "on or in standby, volume, muted, current app",
  "marche et arrêt, volume, son coupé, application à lancer, touches de la télécommande":
    "on and off, volume, mute, app to launch, remote keys",
  "Le téléviseur ne dit pas quelle entrée il affiche, ni la liste de ses applications : Breezone propose les plus courantes. En veille profonde il n'est plus joignable : pour le rallumer depuis Breezone, gardez son service réseau actif en veille (TCL : Réglages › Système › Alimentation › « Service sans écran »).":
    "The TV tells neither the input it shows nor the list of its apps: Breezone offers the most common ones. In deep standby it can no longer be reached: to turn it on from Breezone, keep its network service on in standby (TCL: Settings › System › Power › « Screenless service »).",
  "Surplus solaire": "Solar surplus",
  "Puissance de charge et surplus solaire disponible":
    "Charging power and available solar surplus",
  "Réglages de la borne": "Charger settings",
  "Intensité maximale demandée par Breezone pendant la charge":
    "Maximum current Breezone asks for while charging",
  "Plage de la borne : {min}–{max} A": "Charger range: {min}–{max} A",
  "Réglages du module ›": "Module settings ›",
  "États de la borne": "Charger states",
  "Vocabulaire commun à toutes les bornes, quel que soit le protocole":
    "Shared by every charger, whatever its protocol",
  Objectif: "Goal",
  restants: "left",
  aucun: "none",
  "Fin estimée": "Estimated end",
  "au rythme actuel": "at the current rate",
  "{kw} kW max": "{kw} kW max",
  "relevé {when}": "read {when}",
  Autoconsommée: "Self-consumed",
  "Par mois": "Per month",
  "Production : autoconsommée et injectée":
    "Production: self-consumed and returned",
  "Énergie consommée": "Energy used",
  Année: "Year",
  "Exporter CSV": "Export CSV",
  Automatismes: "Automations",
  Serveur: "Server",
  "comptée par « {name} »": "counted by “{name}”",
  "comptée d'office": "counted by default",
  "Production de {name}": "Production of {name}",
  "Production solaire, comptée par « {name} »":
    "Solar production, counted by “{name}”",
  "Production et consommation toutes les 15 minutes":
    "Production and consumption every 15 minutes",
  Injectée: "Returned",
  "30 derniers jours": "Last 30 days",
  "{kwh} produits · autoconsommés ou injectés":
    "{kwh} produced · self-consumed or returned",
  "{kwh} au total": "{kwh} in total",
  "Aucun onduleur solaire": "No solar inverter",
  "Ajoutez la clé Wi-Fi de vos micro-onduleurs (Hoymiles) dans Réglages › Modules : Breezone la trouve sur le réseau.":
    "Add the Wi-Fi stick of your micro-inverters (Hoymiles) in Settings › Modules: Breezone finds it on the network.",
  "rendue au réseau aujourd'hui": "given back to the grid today",
  "{n} micro-onduleur": "{n} micro-inverter",
  "{n} micro-onduleurs": "{n} micro-inverters",
  "toujours comptée": "always counted",
  "non comptée : « {name} » mesure déjà la production":
    "not counted: “{name}” already measures the production",
  Automatique: "Automatic",
  "Toujours compter": "Always count",
  "Non comptée : « {name} » mesure déjà la production":
    "Not counted: “{name}” already measures the production",
  "Total des panneaux": "All panels",
  "Production par panneau": "Production per panel",
  "Puissance de chaque panneau toutes les 15 minutes":
    "Power of each panel every 15 minutes",
  maintenant: "now",
  "« {name} » retrouvé à {host}": "“{name}” found again at {host}",
  "« {name} » répond à la même adresse": "“{name}” answers at the same address",
  "« {name} » introuvable sur le réseau": "“{name}” not found on the network",
  "« {name} » s'annonce comme non appairé : il a été réinitialisé. Retirez ce module, puis appairez-le de nouveau avec son code.":
    "“{name}” announces it is not paired: it was reset. Remove this module, then pair it again with its code.",
  "« {name} » s'annonce bien à {host} mais refuse les connexions : redémarrez-le (coupure de courant), puis réessayez.":
    "“{name}” announces itself at {host} but refuses connections: restart it (unplug it), then try again.",
  "HomeKit en local : appairé avec le code de l'accessoire, sans Apple Maison ni compte":
    "Local HomeKit: paired with the accessory's code, without Apple Home or an account",
  "toutes les 10 s": "every 10 s",
  "position et mouvement des volets et fenêtres, état des prises, interrupteurs et lumières, appuis sur les boutons des télécommandes":
    "position and movement of shutters and windows, state of plugs, switches and lights, presses on the buttons of remotes",
  "ouverture et arrêt des volets, marche et arrêt des prises et lumières":
    "opening and stopping shutters, outlets and lights on and off",
  "Ce que font les boutons des télécommandes se règle dans l'application du fabricant (Legrand…) : Breezone montre les appuis, sans rien déclencher de son côté. Retirer ce module supprime l'appairage de Breezone sur l'accessoire, et rien d'autre : ce que l'application du fabricant a configuré ne change pas.":
    "What the buttons of remotes do is set in the maker's app (Legrand…): Breezone shows the presses, without triggering anything itself. Removing this module removes Breezone's pairing on the accessory, and nothing else: what the maker's app set up does not change.",
  "« {name} » appairé": "“{name}” paired",
  "Module Airzone": "Airzone module",
  "Appairé ailleurs": "Paired elsewhere",
  Appairer: "Pair",
  "Saisissez le code HomeKit à 8 chiffres : celui qui vient de s'afficher sur l'écran de l'appareil s'il en a un, sinon celui imprimé sur l'appareil ou sa notice. Rien ne change dans l'application du fabricant : vos équipements restent configurés comme aujourd'hui.":
    "Type the 8-digit HomeKit code: the one just shown on the device's screen if it has one, else the one printed on the device or its manual. Nothing changes in the manufacturer's app: your equipment stays set up as it is.",
  "Démarrage de l'appairage…": "Starting the pairing…",
  Lumières: "Lights",
  "ne répond pas": "not answering",
  éteinte: "off",
  "allumée · {n} %": "on · {n}%",
  allumée: "on",
  "API locale du pont Hue : ajouté avec son bouton, sans compte Philips Hue":
    "Local API of the Hue bridge: added with its button, without a Philips Hue account",
  "état, intensité, température de blanc et couleur de chaque lumière, et si elle répond":
    "state, brightness, white temperature and color of each light, and whether it answers",
  "marche et arrêt, intensité, température de blanc et couleur":
    "on and off, brightness, white temperature and color",
  "Les lampes, pièces et scènes restent gérées par l'application Hue : Breezone les lit et les pilote, sans rien y changer.":
    "Lamps, rooms and scenes stay managed by the Hue app: Breezone reads and drives them without changing anything there.",
  "Ajouter « {name} »": "Add “{name}”",
  "Appuyez sur le bouton rond, au centre du pont Hue, puis cliquez sur « Ajouter » dans les 30 secondes. Vos lampes, pièces et scènes restent comme dans l'application Hue.":
    "Press the round button in the middle of the Hue bridge, then click “Add” within 30 seconds. Your lamps, rooms and scenes stay as in the Hue app.",
  "Ne répond pas": "Not answering",
  Couleur: "Color",
  "Blanc chaud": "Warm white",
  "Blanc neutre": "Neutral white",
  "Blanc froid": "Cool white",
  "Intensité de {name}": "Brightness of {name}",
  "Température de blanc": "White temperature",
  Couleurs: "Colors",
  "Couleur {c}": "Color {c}",
  "{lit} allumée(s) sur {total}": "{lit} on out of {total}",
  "Aucune lumière": "No light",
  "Ajoutez votre pont Philips Hue dans Réglages › Modules : Breezone le trouve sur le réseau.":
    "Add your Philips Hue bridge in Settings › Modules: Breezone finds it on the network.",
  "Sans pièce": "No room",
  "{n} allumée": "{n} on",
  "{n} allumées": "{n} on",
  Configuration: "Configuration",
  "Configuration importée": "Configuration imported",
  "Ce fichier n'est pas une configuration Breezone.":
    "This file is not a Breezone configuration.",
  "Saisissez à nouveau le mot de passe du compte Airzone (Réglages › Modules › Airzone).":
    "Type the password of the Airzone account again (Settings › Modules › Airzone).",
  "Appairez à nouveau « {name} » (Réglages › Modules).":
    "Pair “{name}” again (Settings › Modules).",
  "Donnez un mot de passe à « {name} » (Réglages › Utilisateurs).":
    "Give “{name}” a password (Settings › Users).",
  "Un fichier avec tout ce qui a été réglé : installations, modules, appareils et pièces, automatismes, utilisateurs et leurs droits. Pour restaurer ce serveur ou passer sur une autre machine.":
    "A file with everything set up: installations, modules, devices and rooms, automations, users and their rights. To restore this server or move to another machine.",
  "Il ne contient aucun secret ni historique : ni mots de passe, ni clés des modules, ni partages entre serveurs, ni relevés. Importé sur ce même serveur, ce qu'il a déjà est gardé ; ailleurs, il faudra les ressaisir.":
    "It holds no secret and no history: no passwords, no module keys, no sharing between servers, no readings. Imported on this same server, what it already has is kept; elsewhere, they will have to be typed again.",
  "Configuration importée : reste à faire":
    "Configuration imported: still to do",
  "Configuration importée : rien d'autre à faire":
    "Configuration imported: nothing else to do",
  Exporter: "Export",
  "Importer…": "Import…",
  "Remplacer la configuration de ce serveur ?":
    "Replace the configuration of this server?",
  "Les installations, modules, appareils, pièces, automatismes et droits de ce serveur sont remplacés par ceux de « {name} ». Les utilisateurs du fichier sont ajoutés ou mis à jour, aucun n'est supprimé. Les partages entre serveurs ne changent pas.":
    "The installations, modules, devices, rooms, automations and rights of this server are replaced with those of “{name}”. The users of the file are added or updated, none is deleted. Sharing between servers does not change.",
  "Appairez votre passerelle Legrand ou VELUX dans Réglages › Modules, avec son code HomeKit.":
    "Pair your Legrand or VELUX gateway in Settings › Modules, with its HomeKit code.",
  "Fenêtre de toit": "Roof window",
  Fermé: "Closed",
  "Ouvert à {n} %": "Open {n} %",
  Ouvert: "Open",
  "Ouverture de {name}": "Opening of {name}",
  Ouvrir: "Open",
  Pièce: "Room",
  Porte: "Door",
  Position: "Position",
  "S'ouvre… {n} %": "Opening… {n} %",
  "S'ouvre…": "Opening…",
  "Se ferme… {n} %": "Closing… {n} %",
  "Se ferme…": "Closing…",
  Stop: "Stop",
  "Volet roulant": "Roller shutter",
  Volets: "Shutters",
  "Toutes les lumières ont déjà une pièce": "Every light already has a room",
  "{placed} lumière(s) rangée(s), {created} pièce(s) créée(s)":
    "{placed} light(s) placed, {created} room(s) created",
  "Nommez chaque appareil et choisissez sa pièce.":
    "Name each device and choose its room.",
  "Reprendre les pièces Hue": "Take the Hue rooms",
  "Scène « {name} » activée": "Scene “{name}” on",
  "Nouvelle pièce…": "New room…",
  "Nouvelle pièce": "New room",
  "L'appareil y est rangé dès sa création.":
    "The device goes in it as soon as it is created.",
  "Salon, Chambre parents…": "Living room, Main bedroom…",
  "Nom de la pièce": "Room name",
  "Airzone · {name}": "Airzone · {name}",
  Pièces: "Rooms",
  "Monter dans la liste": "Move up the list",
  "Descendre dans la liste": "Move down the list",
  "Température de blanc · {k} K": "White temperature · {k} K",
  "Installation choisie": "Chosen installation",
  "Pièces de « {name} »": "Rooms of “{name}”",
  "Cette installation est reliée par un autre serveur Breezone : ses pièces et leurs objets se règlent sur ce serveur-là. Choisissez une installation de ce serveur dans « Mes installations » pour régler les siennes.":
    "This installation is reached through another Breezone server: its rooms and their objects are set on that server. Choose an installation of this server in “My installations” to set its own.",
  "Confort thermique": "Heating & cooling",
  "Masquer les détails": "Hide the details",
  Détails: "Details",
  Erreurs: "Errors",
  "Aucune erreur récente.": "No recent errors.",
  "Erreur du serveur : {message}": "Server error: {message}",
  "{n} m³/h": "{n} m³/h",
  boost: "boost",
  "Clé acceptée : les mesures des pièces arrivent":
    "Key accepted: the room measures are coming",
  "La Healthbox refuse cette clé (expirée ou fausse ?)":
    "The Healthbox refuses this key (expired or wrong?)",
  "Mesures des pièces": "Room measures",
  "La clé API est active : l'humidité, le CO₂, les COV et la température de chaque pièce sont lus.":
    "The API key is active: the humidity, CO₂, VOC and temperature of each room are read.",
  "Sans clé, la Healthbox donne les débits et la qualité de l'air globale. Renson fournit gratuitement, sur demande à son support, une clé API qui ajoute l'humidité, le CO₂, les COV et la température de chaque pièce.":
    "Without a key, the Healthbox gives the air flows and the overall air quality. Renson gives a free API key on request to its support, which adds the humidity, CO₂, VOC and temperature of each room.",
  "Clé active": "Key active",
  "Clé API Renson": "Renson API key",
  "La clé est donnée à la Healthbox, qui la garde : Breezone ne l'enregistre pas.":
    "The key is given to the Healthbox, which keeps it: Breezone does not store it.",
  "API locale de la Healthbox : aucun compte Renson nécessaire":
    "Local API of the Healthbox: no Renson account needed",
  "toutes les 20 s": "every 20 s",
  "toutes les 30 s": "every 30 s",
  "débit d'air de la maison et de chaque bouche, profil, boost en cours, qualité de l'air et pièce la plus en demande ; avec la clé API : humidité, CO₂, COV et température de chaque pièce":
    "air flow of the house and of each valve, profile, current boost, air quality and the room most in demand; with the API key: humidity, CO₂, VOC and temperature of each room",
  "boost d'une pièce ou de toute la maison, profil de chaque pièce":
    "boost of a room or of the whole house, profile of each room",
  "Les bouches, pièces et profils restent réglés dans l'application Renson : Breezone les lit et lance les boosts, sans rien changer d'autre.":
    "Valves, rooms and profiles stay set in the Renson app: Breezone reads them and starts boosts, without changing anything else.",
  "Tous les objets ont déjà une pièce": "Every object already has a room",
  "{placed} objet(s) rangé(s), {created} pièce(s) créée(s)":
    "{placed} object(s) placed, {created} room(s) created",
  Eco: "Eco",
  Health: "Health",
  Intense: "Intense",
  "l'humidité": "humidity",
  "le CO₂": "CO₂",
  "les COV": "VOC",
  "la qualité de l'air": "the air quality",
  "Air bon": "Good air",
  "Air moyen": "Fair air",
  "Air mauvais": "Bad air",
  "CO₂": "CO₂",
  COV: "VOC",
  "Demande de l'air": "Asks for air",
  "Débit d'air": "Air flow",
  "Débit des dernières 24 h": "Air flow over the last 24 h",
  "Profil {p}": "{p} profile",
  "Boost · {n} min": "Boost · {n} min",
  Boost: "Boost",
  "Boost 30 min": "Boost 30 min",
  "Boost en cours, encore {n} min.": "Boosting, {n} min left.",
  "La qualité de l'air est mauvaise. La ventilation est active.":
    "The air quality is bad. The ventilation is active.",
  "C'est la pièce qui demande le plus d'air, à cause de {cause}.":
    "This room asks for the most air, because of {cause}.",
  "La ventilation est active.": "The ventilation is active.",
  "La ventilation est au repos.": "The ventilation is at rest.",
  "Pièce Breezone : {name}": "Breezone room: {name}",
  "{flow} m³/h sur {nominal} m³/h nominaux":
    "{flow} m³/h of {nominal} m³/h nominal",
  "Niveau de ventilation": "Ventilation level",
  "Arrêter le boost": "Stop the boost",
  "1 h": "1 h",
  "2 h": "2 h",
  Profil: "Profile",
  "{room} demande le plus d'air, à cause de {cause}":
    "{room} asks for the most air, because of {cause}",
  "boost en cours": "boosting",
  "mode automatique": "automatic mode",
  "Arrêter les boosts": "Stop the boosts",
  "Boost maison 1 h": "Boost the house 1 h",
  "API locale": "local API",
  "Aucune VMC": "No ventilation unit",
  "Ajoutez votre Renson Healthbox dans Réglages › Modules : Breezone la trouve sur le réseau.":
    "Add your Renson Healthbox in Settings › Modules: Breezone finds it on the network.",
  "{n} bouche": "{n} valve",
  "{n} bouches": "{n} valves",
  "{n} en boost": "{n} boosting",
  "{n} boutons": "{n} buttons",
  "dernier appui : bouton {n}": "last press: button {n}",
  "Sans la clé API Renson, la Healthbox ne donne que les débits : l'humidité, le CO₂ et la température de chaque pièce viennent avec la clé.":
    "Without the Renson API key, the Healthbox only gives the air flows: the humidity, CO₂ and temperature of each room come with the key.",
  "Ajouter la clé": "Add the key",
  "Consommation, comptée d'office": "Consumption, counted by default",
  "5 ans": "5 years",
  "Courbe sur {period}": "Curve over {period}",
  "Par mois, sur {period}": "By month, over {period}",
  "max {max} · min {min}": "max {max} · min {min}",
  "{n} km/h": "{n} km/h",
  "ressenti {t}": "feels like {t}",
  Extérieur: "Outdoor",
  Ensoleillé: "Sunny",
  Éclaircies: "Sunny spells",
  Couvert: "Overcast",
  Brouillard: "Fog",
  Bruine: "Drizzle",
  Pluie: "Rain",
  Neige: "Snow",
  Orage: "Storm",
  "Ce que le matériel dit de lui-même, pour comprendre un comportement : sans aucun secret":
    "What the hardware says about itself, to understand a behaviour: without any secret",
  Diagnostic: "Diagnostic",
  Ville: "City",
  "Annecy, Haute-Savoie": "Annecy, Haute-Savoie",
  Pays: "Country",
  "Pour la météo et le soleil. Ajoutez le département ou la région s'il y a plusieurs villes du même nom. Vide : celle du compte Airzone.":
    "For the weather and the sun. Add the county or region if several cities have the same name. Empty: the one of the Airzone account.",
  "Deviner d'après le nom": "Guess from the name",
  "Injection au réseau": "Grid export",
  "Soutirage du réseau": "Grid import",
  "Consommation de la maison": "Home consumption",
  "Température extérieure": "Outdoor temperature",
  "Mesure indisponible": "Measure unavailable",
  "au-dessus de": "above",
  "en dessous de": "below",
  "Une mesure passe un seuil": "A measure crosses a threshold",
  "À heure fixe": "At a fixed time",
  "pendant {n} min": "for {n} min",
  "tout de suite": "at once",
  "Lever du soleil": "Sunrise",
  "Coucher du soleil": "Sunset",
  "à ce moment": "at that time",
  "{n} min avant": "{n} min before",
  "{n} min après": "{n} min after",
  "Aucun jour choisi : tous les jours.": "No day chosen: every day.",
  Oui: "Yes",
  de: "from",
  à: "to",
  entre: "between",
  et: "and",
  "Il fait jour": "It is daytime",
  "Il fait nuit": "It is night",
  "{label} : inchangé": "{label}: unchanged",
  "{label} : oui": "{label}: yes",
  "{label} : non": "{label}: no",
  "Appareil indisponible": "Device unavailable",
  "Automatisme modifié": "Automation changed",
  "Automatisme créé": "Automation created",
  "Une mesure": "A measure",
  "L'état d'un appareil": "The state of a device",
  "Une période de l'année": "A period of the year",
  "Une plage horaire": "A time range",
  "Des jours de la semaine": "Days of the week",
  "Le jour ou la nuit": "Day or night",
  "Modifier l'automatisme": "Edit the automation",
  "Nouvel automatisme": "New automation",
  "Une règle se lit comme une phrase : quand quelque chose se produit, si certaines choses sont vraies, alors Breezone agit. Tout se passe sur votre serveur.":
    "A rule reads like a sentence: when something happens, if some things are true, then Breezone acts. Everything runs on your server.",
  "ex. Surplus solaire : chauffer le salon":
    "e.g. Solar surplus: heat the living room",
  Si: "If",
  "Ajouter une condition…": "Add a condition…",
  Alors: "Then",
  "Ce que Breezone fait, dans l'ordre.": "What Breezone does, in order.",
  "Cette règle vise un appareil supprimé (« Appareil indisponible ») : retirez ce qui le concerne pour l'enregistrer.":
    "This rule names a deleted device (“Device unavailable”): remove what concerns it to save it.",
  "Cette règle pilote une zone de climatisation : vérifiez qu'une programmation Airzone ne fait pas le contraire au même moment.":
    "This rule drives an air conditioning zone: check that no Airzone schedule does the opposite at the same time.",
  "Activer « {name} »": "Switch “{name}” on",
  "maintenant : {value}": "now: {value}",
  "pas maintenant": "not now",
  inconnu: "unknown",
  "Dernier : {when}": "Last: {when}",
  "Jamais déclenché": "Never run",
  "Prochain : {when}": "Next: {when}",
  Essayer: "Try",
  "Cet automatisme ne se déclenchera plus.":
    "This automation will no longer run.",
  Fenêtres: "Windows",
  Portes: "Doors",
  "Ventilation des pièces": "Room ventilation",
  "Prises et télécommandes": "Plugs and remotes",
  Télécommandes: "Remotes",
  Autres: "Others",
  Nord: "North",
  "Nord-est": "North-east",
  Est: "East",
  "Sud-est": "South-east",
  Sud: "South",
  "Sud-ouest": "South-west",
  Ouest: "West",
  "Nord-ouest": "North-west",
  Aube: "Dawn",
  Crépuscule: "Dusk",
  "Risque de pluie dans l'heure": "Chance of rain within the hour",
  Vent: "Wind",
  "Minimale de demain": "Tomorrow's low",
  "Maximale de demain": "Tomorrow's high",
  "Un appareil change d'état": "A device changes state",
  "Le soleil (lever, coucher…)": "The sun (sunrise, sunset…)",
  "Le soleil arrive sur une façade": "The sun reaches a façade",
  "façade {name}": "{name} façade",
  "Le soleil sur une façade": "The sun on a façade",
  "le soleil est sur la": "the sun is on the",
  "Toutes (et)": "All (and)",
  "Au moins une (ou)": "At least one (or)",
  ou: "or",
  "Un groupe « {word} » (2 conditions ou plus)":
    "A group “{word}” (2 conditions or more)",
  "Groupe : ": "Group: ",
  "Ajouter au groupe…": "Add to the group…",
  Attendre: "Wait",
  "Attendre que": "Wait until",
  "au plus {d}": "{d} at most",
  "puis continuer": "then go on",
  "sinon s'arrêter": "else stop",
  "Remettre comme avant les appareils pilotés plus haut dans cette liste":
    "Put back the devices driven above in this list as they were",
  "Agir sur un appareil": "Act on a device",
  "Lancer une scène": "Start a scene",
  "Attendre que…": "Wait until…",
  "Remettre comme avant": "Put back as before",
  "Ajouter une action…": "Add an action…",
  "Ce qui déclenche la règle ; un seul suffit.":
    "What starts the rule; any one is enough.",
  "Ajouter un déclencheur (ou)": "Add a trigger (or)",
  "Une mesure, un état ou le soleil sur une façade déclenche une fois, puis attend que ce ne soit plus vrai avant de pouvoir déclencher de nouveau.":
    "A measure, a state or the sun on a façade starts the rule once, then waits until it is no longer true before it can start it again.",
  "Facultatif : ce qui doit être vrai à ce moment.":
    "Optional: what must be true at that time.",
  Sinon: "Else",
  "Ce que Breezone fait quand les conditions sont fausses.":
    "What Breezone does when the conditions are false.",
  Ensuite: "Afterwards",
  "{max} actions au plus : pour en faire davantage, regroupez-les dans une routine ou une scène et lancez-la d'ici.":
    "{max} actions at most: to do more, group them in a routine or a scene and start it from here.",
  "Pas d'« Ensuite » ici : une heure, un lever ou un coucher du soleil est un instant, il ne cesse pas d'être vrai. Pour revenir en arrière, créez une autre règle au moment voulu.":
    "No “Afterwards” here: a time, a sunrise or a sunset is a moment, it does not stop being true. To undo it, create another rule at the time you want.",
  "Le compte que demande le module {name}.":
    "The account the {name} module asks for.",
  "Désactivé : le module ne s'en sert plus.":
    "Switched off: the module no longer uses it.",
  oui: "yes",
  non: "no",
  "Programmation enregistrée dans l'appareil": "Schedule saved in the device",
  "Enregistrée dans l'appareil, qui l'exécute lui-même, même sans Breezone.":
    "Saved in the device, which runs it itself, even without Breezone.",
  "Choisir une action": "Choose an action",
  "Choisissez d'abord les appareils": "Choose the devices first",
  "Et à une heure de fin": "And at an end time",
  "Heure de fin": "End time",
  "Envoi à l'appareil…": "Sending to the device…",
  "Programmation supprimée de l'appareil": "Schedule deleted from the device",
  "La programmation est supprimée de l'appareil.":
    "The schedule is deleted from the device.",
  "Programmations de l'appareil": "Schedules of the device",
  "Gardées et exécutées par l'appareil lui-même : elles continuent même quand Breezone est arrêté.":
    "Kept and run by the device itself: they go on even when Breezone is stopped.",
  "Aucune programmation dans l'appareil.": "No schedule in the device.",
  "{label} : {value}": "{label}: {value}",
  Moins: "Less",
  Plus: "More",
  "version {version} · livré avec Breezone":
    "version {version} · shipped with Breezone",
  "Rechercher un module ou un appareil": "Search for a module or a device",
  "Aucun module ne correspond à « {query} ».": "No module matches « {query} ».",
  "Ne rien faire": "Do nothing",
  "Faire…": "Do…",
  "quand ce n'est plus vrai :": "when it is no longer true:",
  "Quand ce n'est plus vrai : le déclencheur ne tient plus (repassé de l'autre côté du seuil avec une marge, aussi longtemps qu'il a fallu pour démarrer). Les étapes de « Alors » encore en cours s'arrêtent.":
    "When it is no longer true: the trigger no longer holds (back past the threshold with a margin, for as long as it took to start). The “Then” steps still under way stop.",
  "Chaque appareil reprend son réglage d'avant, sauf si quelqu'un l'a changé entre-temps.":
    "Each device gets its previous setting back, unless someone changed it in the meantime.",
  facultatif: "optional",
  "Retirer « Sinon »": "Remove “Else”",
  "Ajouter « Sinon »": "Add “Else”",
  "Si la règle se redéclenche pendant qu'elle attend":
    "If the rule starts again while it waits",
  "Ignorer le nouveau déclenchement": "Ignore the new start",
  "Tout recommencer": "Start over",
  "Surplus solaire : charger la voiture": "Solar surplus: charge the car",
  "Surplus solaire : chauffer une pièce": "Solar surplus: heat a room",
  "Surplus solaire : rafraîchir une pièce": "Solar surplus: cool a room",
  "Surplus solaire : rafraîchir le salon":
    "Solar surplus: cool the living room",
  "Surplus solaire : chauffer le salon": "Solar surplus: heat the living room",
  "Fermer les volets au coucher du soleil": "Close the shutters at sunset",
  "Chaque soir, au coucher du soleil, fermer les volets (à ajuster).":
    "Every evening at sunset, close the shutters (to adjust).",
  "Fermer les volets le soir": "Close the shutters in the evening",
  "Ouvrir les volets le matin, pas avant 7 h":
    "Open the shutters in the morning, not before 7",
  "Au lever du soleil ou à 7 h, au plus tard des deux : ouvrir les volets.":
    "At sunrise or at 7, whichever is later: open the shutters.",
  "Ouvrir les volets le matin": "Open the shutters in the morning",
  "Protéger de la chaleur": "Keep the heat out",
  "Quand le soleil arrive sur la façade sud et qu'il fait plus de 26 °C dehors, fermer les volets à 20 %.":
    "When the sun reaches the south façade and it is above 26 °C outside, close the shutters to 20 %.",
  "Fenêtre ouverte : couper la clim, puis la remettre":
    "Window open: switch the air conditioning off, then back",
  "Quand la fenêtre est ouverte depuis 2 min, éteindre la zone ; quand elle se referme, la remettre comme avant.":
    "When the window has been open for 2 min, switch the zone off; when it closes, put it back as before.",
  "Fenêtre ouverte : couper la clim":
    "Window open: switch the air conditioning off",
  "Pluie annoncée : fermer les fenêtres de toit":
    "Rain coming: close the roof windows",
  "Quand le risque de pluie dans l'heure dépasse 70 %, fermer les fenêtres.":
    "When the chance of rain within the hour is above 70 %, close the windows.",
  "Pluie annoncée : fermer les fenêtres": "Rain coming: close the windows",
  "Allumer une lumière au crépuscule": "Switch a light on at dusk",
  "Chaque soir au crépuscule, allumer la lumière choisie.":
    "Every evening at dusk, switch the chosen light on.",
  "Lumière au crépuscule": "Light at dusk",
  "Salle de bains humide : boost de la VMC":
    "Humid bathroom: ventilation boost",
  "Quand l'humidité de la pièce dépasse 75 % pendant 2 min, lancer un boost de 30 min.":
    "When the room's humidity is above 75 % for 2 min, start a 30 min boost.",
  "Boost VMC à la douche": "Ventilation boost at shower time",
  "Gel annoncé : garder la maison hors gel":
    "Frost coming: keep the home frost-free",
  "À 22 h, si la minimale de demain est sous 0 °C, chauffer les zones à 16°.":
    "At 10 pm, if tomorrow's low is below 0 °C, heat the zones to 16°.",
  "Gel annoncé": "Frost coming",
  Recettes: "Recipes",
  "Des règles toutes prêtes, faites avec vos appareils : choisissez-en une, ajustez 2 ou 3 valeurs, enregistrez.":
    "Ready-made rules, built with your devices: pick one, adjust 2 or 3 values, save.",
  "Aucune recette ne correspond encore à vos appareils (borne, volets, lumières, VMC, mesure d'énergie).":
    "No recipe fits your devices yet (charger, shutters, lights, ventilation, energy meter).",
  Exécuté: "Ran",
  "Pas déclenché": "Did not run",
  "Déjà en cours": "Already running",
  "arrêté : attente écoulée": "stopped: the wait ran out",
  recommencé: "started over",
  "interrompu par un arrêt du serveur": "cut short by a server stop",
  "Rien encore : l'historique garde les 20 derniers passages.":
    "Nothing yet: the history keeps the last 20 runs.",
  "En cours": "Running",
  "« {name} » a démarré ; elle continue en attendant.":
    "“{name}” started; it goes on while it waits.",
  Dupliquer: "Duplicate",
  "{name} (copie)": "{name} (copy)",
  "Aucun automatisme. Partez d'une recette, ou par exemple : quand l'injection au réseau dépasse 500 W pendant 5 min, si le salon est sous 18 °C de novembre à mars, alors allumer le salon à 21°.":
    "No automation. Start from a recipe, or for example: when the grid export is above 500 W for 5 min, if the living room is below 18 °C from November to March, then switch the living room on at 21°.",
  Météo: "Weather",
  verte: "green",
  jaune: "yellow",
  orange: "orange",
  rouge: "red",
  "tout appui": "any press",
  appui: "press",
  "double appui": "double press",
  "appui long": "long press",
  "Vigilance météo": "Weather warning",
  "Quelqu'un arrive ou part": "Someone arrives or leaves",
  "Un bouton de télécommande": "A button of a remote",
  "Le premier arrive à la maison": "The first one gets home",
  "Le dernier part de la maison": "The last one leaves home",
  "n'importe quel bouton": "any button",
  "bouton {n}": "button {n}",
  "Quelqu'un à la maison, ou personne": "Someone home, or nobody",
  Avancé: "Advanced",
  "Carte de la maison": "Map of the home",
  Zoomer: "Zoom in",
  Dézoomer: "Zoom out",
  "Ctrl + molette pour zoomer": "Ctrl + scroll to zoom",
  "⌘ + molette pour zoomer": "⌘ + scroll to zoom",
  "Deux doigts pour déplacer la carte": "Two fingers to move the map",
  "La carte ne peut pas s'afficher : OpenFreeMap ne répond pas, ou ce navigateur ne sait pas la dessiner.":
    "The map cannot be shown: OpenFreeMap does not answer, or this browser cannot draw it.",
  "Choisissez une installation : chacune a sa position.":
    "Choose an installation: each has its own position.",
  "Position de la maison enregistrée": "Position of the home saved",
  "Le navigateur n'a pas donné votre position.":
    "The browser did not give your position.",
  "Où est la maison": "Where the home is",
  "Utiliser ma position": "Use my position",
  "Revenir à la ville": "Back to the city",
  "N'importe qui": "Anyone",
  "Arrive à la maison": "Gets home",
  "Part de la maison": "Leaves home",
  "Est à la maison": "Is home",
  "N'est pas à la maison": "Is not home",
  "L'application dit elle-même quand le téléphone arrive ou part. Entre-temps, Breezone vérifie qu'il répond sur le réseau de la maison.":
    "The app itself tells when the phone arrives or leaves. Meanwhile, Breezone checks that it answers on the home network.",
  "L'application la donne et la met à jour quand le téléphone est à la maison. À indiquer seulement si elle est vide ou fausse.":
    "The app gives it and keeps it up to date when the phone is home. Only fill it in if it is empty or wrong.",
  "Cet iPhone prévient quand il quitte la maison : son silence ne suffit pas à le dire absent.":
    "This iPhone tells when it leaves the home: its silence is not enough to call it away.",
  "{name} est à la maison dès qu'un de ses téléphones choisis y est. Le bouton « Je suis à la maison » reste possible.":
    "{name} is home as soon as one of their chosen phones is. The “I am home” button remains possible.",
  "Quelqu'un est à la maison": "Someone is home",
  "Personne n'est à la maison": "Nobody is home",
  Prévenir: "Notify",
  "ex. Le surplus solaire charge la voiture":
    "e.g. The solar surplus is charging the car",
  "Tout le monde est parti : éteindre la climatisation":
    "Everyone left: switch the air conditioning off",
  "Quand le dernier quitte la maison, éteindre les zones et prévenir.":
    "When the last one leaves home, switch the zones off and notify.",
  "Maison vide": "Empty home",
  "Tout le monde est parti : la climatisation est éteinte.":
    "Everyone left: the air conditioning is off.",
  "Vigilance orange ou rouge : prévenir": "Orange or red warning: notify",
  "Quand Météo-France passe le département en vigilance orange ou rouge, prévenir.":
    "When Météo-France puts the area on orange or red warning, notify.",
  "Vigilance météo orange ou rouge dans le département.":
    "Orange or red weather warning in the area.",
  Enregistré: "Saved",
  "Notification de test envoyée": "Test notification sent",
  Notifications: "Notifications",
  "L'action « Prévenir » écrit dans Activité, s'affiche dans Breezone ouvert et arrive sur les téléphones qui l'ont demandé.":
    "The “Notify” action writes to Activity, shows in Breezone when it is open and reaches the phones that asked for it.",
  "Application Breezone": "Breezone app",
  "Sur le téléphone : Réglages › Notifications.":
    "On the phone: Settings › Notifications.",
  "Les messages partent aussi vers {topic}": "The messages also go to {topic}",
  "Envoyer un essai": "Send a test",
  "Envoyer un test": "Send a test",
  "Je suis à la maison": "I am home",
  "{name} : à la maison": "{name}: at home",
  "{name} : absent": "{name}: away",
  "Pause vacances": "Holiday pause",
  "Type d'appareil piloté": "Type of device driven",
  "Tous les types d'appareils": "All types of devices",
  "Aucun automatisme ne se déclenche": "No automation starts",
  Présence: "Presence",
  "« {name} »": "“{name}”",
  "Humidité extérieure": "Outdoor humidity",
  "Pour « et », ajoutez une condition dans Si : la règle part quand le déclencheur et ses conditions sont vrais ensemble.":
    "For “and”, add a condition under If: the rule starts when the trigger and its conditions are true together.",
  "{n} min au moins": "{n} min at least",
  "Il faut un compteur au tableau (une voie « réseau ») pour connaître le surplus.":
    "A meter at the panel (a “grid” channel) is needed to know the surplus.",
  "Par ordre de priorité · {kw} repartent au réseau en ce moment":
    "In order of priority · {kw} going back to the grid right now",
  Descendre: "Move down",
  Manuel: "Manual",
  "Vue d'ensemble": "Overview",
  indisponible: "unavailable",
  "{temp} moy.": "{temp} avg.",
  "Aucun appareil.": "No device.",
  "{n} % solaire": "{n} % solar",
  "en décharge": "discharging",
  injecte: "returning",
  soutire: "drawing",
  "Surplus solaire de {kw}": "Solar surplus of {kw}",
  "Pas de surplus solaire": "No solar surplus",
  "Voir l'énergie": "See the energy",
  "7 derniers jours": "Last 7 days",
  "24 dernières heures": "Last 24 hours",
  "Aucune scène.": "No scene.",
  "{n} appareil": "{n} device",
  "Mesure d'énergie": "Energy figure",
  Graphique: "Chart",
  "Pleine largeur": "Full width",
  "Ce que la carte rassemble": "What the card gathers",
  "24 heures": "24 hours",
  "Scènes montrées (aucune cochée : toutes)": "Scenes shown (none ticked: all)",
  "Ce bloc n'a pas de réglage.": "This block has no settings.",
  "Réglages du bloc": "Block settings",
  "Ajouter un bloc": "Add a block",
  Appliquer: "Apply",
  Déplacer: "Move",
  "Vue enregistrée pour vous": "Overview saved for you",
  "Vue enregistrée pour tous": "Overview saved for everyone",
  "Vue par défaut rétablie": "Default overview restored",
  "Votre vue": "Your overview",
  "Vue de l'installation": "The installation's overview",
  "Vue proposée": "Suggested overview",
  "Enregistrer pour tous": "Save for everyone",
  "Enregistrer pour moi": "Save for me",
  "Par pièce": "By room",
  "Par type": "By type",
  "Revenir à la vue de l'installation": "Back to the installation's overview",
  "Ajoutez un bloc pour composer la vue.":
    "Add a block to compose the overview.",
  "{n} pièce": "{n} room",
  "{n} pièces": "{n} rooms",
  "Météo (pas encore de données)": "Weather (no data yet)",
  "Pas encore d'historique.": "No history yet.",
  "Pièce ou type d'appareils (affichage)": "Room or type of devices (display)",
  "Appareil, avec ses commandes": "Device, with its controls",
  "Types d'appareils": "Types of devices",
  "Appareils montrés, et leur courbe": "Devices shown, and their curve",
  "Sans courbe": "No curve",
  "Aucun appareil n'a encore d'historique.": "No device has a history yet.",
  Affichage: "Display",
  "Une mesure, avec sa courbe du jour": "One figure, with its curve of the day",
  "Plusieurs mesures côte à côte": "Several figures side by side",
  Mesures: "Figures",
  "Confort · {name}": "Comfort · {name}",
  "Courbes des mesures": "Curves of the measures",
  Courbes: "Curves",
  "Retirer {name}": "Remove {name}",
  "Ajouter une courbe": "Add a curve",
  Hauteur: "Height",
  Compacte: "Compact",
  "Grande, comme sur la page de la zone": "Tall, as on the zone's page",
  Grande: "Tall",
  France: "France",
  Belgique: "Belgium",
  Suisse: "Switzerland",
  Espagne: "Spain",
  Luxembourg: "Luxembourg",
  Bleu: "Blue",
  Blanc: "White",
  Rouge: "Red",
  "Prix maintenant": "Price now",
  "{slot} à {time} ({price})": "{slot} at {time} ({price})",
  changement: "change",
  "Les 24 prochaines heures": "The next 24 hours",
  Calendrier: "Calendar",
  "Quel profil suit chaque jour": "Which profile each day follows",
  "Le jour du tarif commence à": "The tariff day starts at",
  "06:00 pour Tempo : la nuit garde le profil de la veille.":
    "06:00 for Tempo: the night keeps the profile of the day before.",
  "Par jour de la semaine": "By day of the week",
  "Selon la couleur annoncée (Tempo)": "By the announced colour (Tempo)",
  "La couleur du jour l'emporte sur le jour de la semaine, dès qu'elle est connue.":
    "The colour of the day prevails over the day of the week, as soon as it is known.",
  "Jour {color}": "{color} day",
  "Prix de l'électricité enregistrés": "Electricity prices saved",
  Contrat: "Contract",
  Fournisseur: "Supplier",
  "Puissance souscrite": "Subscribed power",
  Offre: "Offer",
  "Aucun prix pour l'instant. Choisissez votre offre ci-dessus pour partir de sa grille, ou une grille personnalisée.":
    "No prices yet. Choose your offer above to start from its grid, or a custom grid.",
  Prix: "Prices",
  "À partir du {day}": "From {day}",
  "nouveaux prix": "new prices",
  "Abonnement ({currency} par mois)": "Subscription ({currency} per month)",
  "Rachat du surplus ({currency} / kWh, facultatif)":
    "Surplus buy-back ({currency} / kWh, optional)",
  "Profils de jour": "Day profiles",
  "Nouveau profil": "New profile",
  "Ajouter un profil": "Add a profile",
  "Historique des prix": "Price history",
  "Chaque changement de prix commence un jour : les coûts passés gardent leurs prix.":
    "Each price change starts on a day: past costs keep their prices.",
  "Du {from} au {until}": "From {from} to {until}",
  "Depuis le {from}": "Since {from}",
  "abonnement {price} par mois": "subscription {price} per month",
  "en cours": "current",
  Affichés: "Shown",
  "Voir et modifier": "View and edit",
  "Supprimer ces prix ?": "Delete these prices?",
  "Les jours qu'ils couvraient prendront les prix d'avant.":
    "The days they covered will take the prices before them.",
  "Supprimer ces prix": "Delete these prices",
  "Nouveaux prix à partir du": "New prices from",
  "Partir des prix affichés": "Start from the prices shown",
  Base: "Base",
  "Heures creuses": "Off-peak hours",
  Personnalisée: "Custom",
  Normal: "Normal",
  "Ajoutez au moins un profil.": "Add at least one profile.",
  "Chaque profil a besoin d'un nom.": "Each profile needs a name.",
  "« {name} » : un prix au-delà de 10 par kWh.":
    "“{name}”: a price above 10 per kWh.",
  "{name}, de {from} à {to}, {price}": "{name}, from {from} to {to}, {price}",
  Plage: "Slot",
  "Début de « {name} »": "Start of “{name}”",
  "Nom du profil": "Profile name",
  "1 plage": "1 slot",
  "{n} plages": "{n} slots",
  "Supprimer le profil": "Delete the profile",
  "Nom de la plage": "Slot name",
  "HP, HC…": "Peak, off-peak…",
  De: "From",
  À: "To",
  "Prix ({currency} / kWh)": "Price ({currency} / kWh)",
  Couper: "Split",
  Fusionner: "Merge",
  "Touchez une plage pour son nom et son prix, glissez une limite pour la déplacer (par demi-heure).":
    "Tap a slot for its name and price, drag a limit to move it (by half hour).",
  Électricité: "Electricity",
  Coût: "Cost",
  "sur {n} jour": "over {n} day",
  "sur {n} jours": "over {n} days",
  "dont {price} d'abonnement": "of which {price} of subscription",
  "Gagné grâce au solaire": "Earned thanks to solar",
  "{saved} économisés · {earned} de revente":
    "{saved} saved · {earned} from resale",
  "électricité non achetée": "electricity not bought",
  Demain: "Tomorrow",
  "pas encore annoncé": "not announced yet",
  "annoncé dans la matinée": "announced in the morning",
  "Jours rouges restants": "Red days left",
  "sur 22": "out of 22",
  "Jours blancs restants": "White days left",
  "sur 43": "out of 43",
  "est rouge": "is red",
  "est blanc ou rouge": "is white or red",
  "est bleu": "is blue",
  "est bleu ou blanc": "is blue or white",
  "Prix de l'électricité": "Electricity price",
  "Couleur Tempo du jour": "Today's Tempo colour",
  "Couleur Tempo de demain": "Tomorrow's Tempo colour",
  "Demain jour rouge : prévenir": "Tomorrow a red day: notify",
  "Dès que demain est annoncé rouge (Tempo), prévenir pour décaler ce qui peut l'être.":
    "As soon as tomorrow is announced red (Tempo), notify to shift what can be.",
  "Demain jour rouge": "Tomorrow a red day",
  "Demain est un jour rouge Tempo : l'électricité sera chère de 6 h à 22 h.":
    "Tomorrow is a Tempo red day: electricity will be expensive from 6 am to 10 pm.",
  "Choisissez la puissance souscrite.": "Choose the subscribed power.",
  "Prix du tarif réglementé d'EDF publiés par la CRE (TTC), pour votre puissance, relus chaque semaine : une nouvelle grille s'ajoute à sa date.":
    "Prices of EDF's regulated tariff published by the CRE (taxes included), for your power, read again every week: a new grid is added on its date.",
  "Des prix à vous, réglés ci-dessous. « Personnalisée » part des prix affichés.":
    "Prices of your own, set below. “Custom” starts from the prices shown.",
  "Fixées par le gestionnaire du réseau pour chaque logement : elles sont sur votre facture.":
    "Set by the grid operator for each home: they are on your bill.",
  Début: "Start",
  Fin: "End",
  "Retirer cette plage": "Remove this stretch",
  "Ajouter une plage": "Add a stretch",
  "Lecture des prix de la CRE…": "Reading the prices of the CRE…",
  "Afficher les plus récents": "Show the latest",
  "Tout afficher ({n})": "Show all ({n})",
  "vaut {price}": "worth {price}",
  "achetés {price}": "bought {price}",
  "Chiffres de la période": "Figures of the period",
  "Flux en direct": "Live flows",
  "Courbe de la journée": "Curve of the day",
  "Énergie jour par jour": "Energy day by day",
  "Répartition par usage": "Breakdown by use",
  "Pilotage sur le surplus": "Surplus steering",
  "Celle choisie sur la page": "The one chosen on the page",
  "Courbe dans les tuiles": "Curve in the tiles",
  "La production, la consommation, le réseau et le coût le long de la période.":
    "Production, consumption, grid and cost along the period.",
  "Montants en euros": "Amounts in euros",
  "Le coût, les gains du solaire et ce que vaut chaque énergie, avec un tarif (Réglages › Maison › Électricité).":
    "The cost, the solar gains and what each energy is worth, with a tariff (Settings › Home › Electricity).",
  "Choisissez une installation : chacune a son contrat d'électricité.":
    "Choose an installation: each has its own electricity contract.",
  "Contrat de {name}": "Contract of {name}",
  "Chaque installation a le sien : changez d'installation pour régler celui d'un autre lieu. Prix TTC, comme sur la facture.":
    "Each installation has its own: switch installation to set that of another place. Prices including taxes, as on the bill.",
  "Appareil par appareil": "Device by device",
  Afficher: "Show",
  "À gauche, votre compte Airzone ; à droite, le WebServer par lequel ce serveur joint chaque installation, sur son réseau.":
    "On the left, your Airzone account; on the right, the WebServer through which this server reaches each installation on its network.",
  "Ouvrir à {n} %": "Open to {n} %",
  "Ajoutez au moins un appareil à piloter.":
    "Add at least one device to drive.",
  "{type} · toutes les zones ({n})": "{type} · all the zones ({n})",
  "{type} · toute la maison ({n})": "{type} · whole home ({n})",
  "{type} · {room} ({n})": "{type} · {room} ({n})",
  "Groupe sans appareil": "Group with no device",
  "Historique d'une zone": "A zone's history",
  "Qualité de l'air d'une zone": "A zone's air quality",
  "Scènes des lumières": "Light scenes",
  "Borne, avec ses commandes": "Charger, with its controls",
  "Puissance de la borne": "Charger power",
  "Production de la journée": "Today's production",
  "Production jour par jour": "Production day by day",
  "Micro-onduleurs et panneaux": "Micro-inverters and panels",
  "Ventilation de la maison": "Home ventilation",
  Borne: "Charger",
  "Chiffres montrés, dans l'ordre": "Figures shown, in their order",
  Graphiques: "Charts",
  "Retour aux composants": "Back to the components",
  "Rien à ajouter pour l'instant.": "Nothing to add yet.",
  "Espace vide": "Empty space",
  "Coût réseau / gain solaire": "Grid cost / solar gain",
  "achetés au réseau / économisés ou revendus":
    "bought from the grid / saved or sold",
  "Avec son port HomeKit : l'adresse IP, deux-points, puis le port (souvent dans l'application du fabricant, ou trouvé par la recherche).":
    "With its HomeKit port: the IP address, a colon, then the port (often in the maker's app, or found by the search).",
  "Autoconsommation / autonomie": "Self-consumption / autonomy",
  "de la production utilisée sur place / de la consommation couverte":
    "of the production used on site / of the consumption covered",
  "La couleur officielle des jours Tempo, publiée par RTE, pour les prix et les automatismes. Sans compte, Breezone lit un relais public.":
    "The official colour of the Tempo days, published by RTE, for the prices and automations. Without an account, Breezone reads a public relay.",
  "Créez un compte gratuit sur data.rte-france.com.":
    "Create a free account on data.rte-france.com.",
  "Créez une application, puis abonnez-la à l'API « Tempo Like Supply Contract ».":
    "Create an application, then subscribe it to the “Tempo Like Supply Contract” API.",
  "Copiez l'ID client et l'ID secret de l'application ici.":
    "Copy the application's client ID and secret ID here.",
  "ID client": "Client ID",
  "ID secret": "Secret ID",
  "Votre consommation relevée par Enedis, jour par jour et à la demi-heure, et ce qu'elle a coûté à votre tarif, sans boîtier. Les journées arrivent le lendemain.":
    "Your consumption as Enedis measured it, day by day and per half hour, and what it cost at your tariff, without any box. The days arrive the next day.",
  "Sur conso.boris.sh, donnez votre accord à Enedis : vous recevez un jeton personnel.":
    "On conso.boris.sh, give your consent to Enedis: you get a personal token.",
  "Le numéro du compteur (PRM, 14 chiffres) est sur votre facture, ou sur le compteur (touche +).":
    "The meter number (PRM, 14 digits) is on your bill, or on the meter (+ key).",
  "Pour les demi-heures, activez la collecte de la courbe de charge dans votre espace Enedis.":
    "For the half hours, turn on the load curve collection in your Enedis account.",
  "Jeton Conso API": "Conso API token",
  "Numéro du compteur (PRM)": "Meter number (PRM)",
  "Sur dev.netatmo.com, créez une application (« Create »).":
    "On dev.netatmo.com, create an application (“Create”).",
  "Copiez ici l'ID client, le secret et le refresh token : Breezone renouvelle l'accès lui-même.":
    "Copy the client ID, the secret and the refresh token here: Breezone renews the access itself.",
  "Secret client": "Client secret",
  "Refresh token": "Refresh token",
  "Non connecté": "Not connected",
  "En erreur": "Failing",
  "Compteur {prm}": "Meter {prm}",
  "{name} : {rooms} pièces, {modules} modules":
    "{name}: {rooms} rooms, {modules} modules",
  "Application {id}": "Application {id}",
  "Code à saisir": "Code to type",
  "Saisissez le code {code} sur {site}": "Type the code {code} at {site}",
  "Compte {name} relié": "{name} account linked",
  "Connectez-vous à votre compte sur": "Sign in to your account at",
  "Saisissez ce code :": "Type this code:",
  "Breezone attend la saisie du code…":
    "Breezone waits for the code to be typed…",
  "Relier Spotify, Deezer ou Plex": "Link Spotify, Deezer or Plex",
  "Compte {name} connecté": "{name} account connected",
  "Le compte répond": "The account answers",
  "Le compte ne répond pas": "The account does not answer",
  "Compte {name} retiré": "{name} account removed",
  "A fonctionné {when}": "Worked {when}",
  "Pas encore utilisé": "Not used yet",
  Connecter: "Connect",
  "{n} jours relus chez Enedis": "{n} days read again from Enedis",
  "Fichier importé : {n} demi-heures du {from} au {until}":
    "File imported: {n} half hours from {from} to {until}",
  "Fichier importé : rien de nouveau": "File imported: nothing new",
  "Enedis publie la veille chaque matin : Breezone la lit vers 6 h 30, puis de nouveau si elle tarde. Pour remonter plus loin qu'un an, importez l'export CSV de votre espace client Enedis (courbe de charge ou consommation par jour).":
    "Enedis publishes the day before each morning: Breezone reads it around 6:30, then again if it is late. To go back further than a year, import the CSV export of your Enedis customer area (load curve or daily consumption).",
  "Relire les derniers jours": "Read the last days again",
  "Tout relire": "Read everything again",
  "Importer un fichier Enedis": "Import an Enedis file",
  "Tout relire chez Enedis ?": "Read everything again from Enedis?",
  "Breezone oublie les relevés Linky qu'il a gardés, y compris ceux des fichiers importés, puis relit la dernière année. Ils restent tant qu'Enedis n'a pas répondu.":
    "Breezone forgets the Linky readings it kept, those of imported files too, then reads the last year again. They stay until Enedis has answered.",
  "L'URL du flux RTSP et/ou de l'image fixe de la caméra, sur le réseau local, avec son identifiant (Basic ou Digest, selon ce que la caméra demande)":
    "The URL of the camera's RTSP stream and/or still image, on the local network, with its user (Basic or Digest, as the camera asks)",
  "l'image de la caméra, si elle répond, et le direct quand un flux est donné (ouvert seulement pendant qu'on le regarde)":
    "the picture of the camera, whether it answers, and the live view when a stream is given (open only while someone watches)",
  "Une source par caméra, avec au moins une des deux URL. Hikvision : rtsp://…:554/Streaming/Channels/101 et /ISAPI/Streaming/channels/101/picture ; Dahua : /cgi-bin/snapshot.cgi ; Axis : /axis-cgi/jpg/image.cgi. Créez de préférence un utilisateur en lecture seule sur la caméra.":
    "One source per camera, with at least one of the two URLs. Hikvision: rtsp://…:554/Streaming/Channels/101 and /ISAPI/Streaming/channels/101/picture; Dahua: /cgi-bin/snapshot.cgi; Axis: /axis-cgi/jpg/image.cgi. Preferably create a read-only user on the camera.",
  "La vidéo s'est interrompue.": "The video stopped.",
  "Direct de « {name} »": "Live view of “{name}”",
  DIRECT: "LIVE",
  "Connexion à la caméra…": "Connecting to the camera…",
  "Ce flux est en H.265 : ce navigateur ne sait pas le lire. Réglez la caméra en H.264.":
    "This stream is in H.265: this browser cannot play it. Set the camera to H.264.",
  Réessayer: "Try again",
  "Image fixe": "Still image",
  "Pas d'image fixe : ouvrez le direct.": "No still image: open the live view.",
  Direct: "Live",
  "L'image de chaque caméra et sonnette, et leur dernier événement ; le direct pour celles qui ont un flux.":
    "The picture of each camera and doorbell, and their last event; the live view for those with a stream.",
  "Aucune caméra : ajoutez-en une dans Réglages › Modules.":
    "No camera: add one in Settings › Modules.",
  "Caméras génériques": "Generic cameras",
  caméra: "camera",
  Flux: "Stream",
  Image: "Image",
  Replier: "Fold",
  Déplier: "Unfold",
  "Retirer cette caméra": "Remove this camera",
  "Ses {n} {item}(s) disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié.":
    "Its {n} {item}(s) leave Breezone, with their settings. The hardware is not changed.",
  "Une caméra par ligne : son flux pour le direct, son image fixe pour les cartes. Chacune garde son identifiant et son mot de passe (chiffré).":
    "One camera per line: its stream for the live view, its still image for the cards. Each keeps its user and its password (encrypted).",
  "Ajouter une caméra": "Add a camera",
  Caméra: "Camera",
  "Nom du module": "Name of the module",
  "Renommer « {name} »": "Rename “{name}”",
  "{n} {item}(s)": "{n} {item}(s)",
  "Réseau, en relève (comble les jours manquants)":
    "Grid, as backup (fills the missing days)",
  "Non compté (seulement le bloc Linky)": "Not counted (only the Linky block)",
  "Sur la page Énergie": "On the Energy page",
  "« Réseau (général) » : Linky fait foi pour la maison, sans direct ; un compteur local mis en « Réseau (général) » le fait passer en relève. « En relève » : il comble les jours où le compteur local n'a rien.":
    "“Grid (main)”: Linky is the reference for the home, without a live view; a local meter set as “Grid (main)” makes it the backup. “As backup”: it fills the days the local meter has nothing.",
  "écart avec Linky {gap}": "gap with Linky {gap}",
  "Linky (Enedis)": "Linky (Enedis)",
  "Linky donne la veille : cette journée arrive demain matin, relevée par Enedis.":
    "Linky gives the day before: this day arrives tomorrow morning, read by Enedis.",
  "Pas de mesure du compteur ce jour-là : les demi-heures viennent de Linky (pointillés).":
    "No reading of the meter that day: the half hours come from Linky (dashed).",
  "Puissance moyenne de chaque semaine, et sa pointe":
    "Mean power of each week, and its peak",
  "Puissance moyenne toutes les 6 heures": "Mean power every 6 hours",
  "Puissance moyenne toutes les 2 heures": "Mean power every 2 hours",
  "Relevé par Linky (heures sans mesure du compteur)":
    "Read by Linky (hours without the meter)",
  Pointe: "Peak",
  "{series} (Linky)": "{series} (Linky)",
  "Relevé par Linky (jours sans mesure du compteur)":
    "Read by Linky (days without the meter)",
  "dont {n} jour relevé par Linky": "of which {n} day read by Linky",
  "dont {n} jours relevés par Linky": "of which {n} days read by Linky",
  "« {name} » passe en relève du réseau": "“{name}” becomes the grid's backup",
  "Pas encore de données": "No data yet",
  "Les mesures d'énergie apparaîtront ici dès le premier jour relevé.":
    "Energy readings will show here from the first day measured.",
  "Pas de mesure en direct.": "No live reading.",
  "Linky donne la veille, relevée par Enedis chaque matin : la page montre les jours passés et leurs demi-heures. Ajoutez un compteur sur le tableau électrique (Shelly 3EM…) pour le direct.":
    "Linky gives the day before, read by Enedis each morning: the page shows the past days and their half hours. Add a meter on the electrical panel (Shelly 3EM…) for the live view.",
  "12 derniers mois": "Last 12 months",
  "Les jours relevés par Linky n'ont que le total de la maison : leur consommation compte dans « Autres usages ».":
    "The days read by Linky only have the whole home: their consumption counts in “Other uses”.",
  "Réseau, en relève": "Grid, as backup",
  "Changer les identifiants": "Change the credentials",
  "Retirer le compte {name} ?": "Remove the {name} account?",
  "Breezone oublie ses identifiants. Ce qu'il a déjà lu reste ; ce qui en dépend s'arrête.":
    "Breezone forgets its credentials. What it already read stays; what depends on it stops.",
  "Pas encore de relevé Linky.": "No Linky reading yet.",
  "Linky · Enedis": "Linky · Enedis",
  "Consommation jour par jour": "Consumption day by day",
  "Consommation mois par mois": "Consumption month by month",
  "Relevé par Enedis, le lendemain. Vos modules en mesurent {n} %.":
    "Read by Enedis, the next day. Your modules measure {n} % of it.",
  "Relevé par Enedis, le lendemain.": "Read by Enedis, the next day.",
  "Consommation Linky": "Linky consumption",
  "90 jours": "90 days",
  "Surplus solaire : chauffer ou rafraîchir la maison":
    "Solar surplus: heat or cool the home",
  "Plutôt que de rendre le surplus au réseau, chauffer les pièces choisies quand il fait froid dehors, ou les rafraîchir quand il fait chaud, jusqu'à la température voulue ; tout remettre comme avant quand le surplus s'arrête.":
    "Rather than give the surplus back to the grid, heat the chosen rooms when it is cold outside, or cool them when it is warm, up to the temperature wanted; put everything back as it was when the surplus stops.",
  "Surplus solaire : chauffer la maison": "Solar surplus: heat the home",
  "Surplus solaire : rafraîchir la maison": "Solar surplus: cool the home",
  "{n} automatismes créés": "{n} automations created",
  "Pièces à chauffer ou rafraîchir": "Rooms to heat or cool",
  "Chauffer quand il fait froid dehors": "Heat when it is cold outside",
  "Jusqu'à": "Up to",
  "Si la température extérieure est sous":
    "If the outdoor temperature is below",
  "Rafraîchir quand il fait chaud dehors": "Cool when it is warm outside",
  "Si la température extérieure dépasse": "If the outdoor temperature is above",
  "Créer les {n} automatismes": "Create the {n} automations",
  "Créer l'automatisme": "Create the automation",
  "Retour aux recettes": "Back to the recipes",
  "Cloud de Netatmo, par le compte lié : en complément du local":
    "Netatmo's cloud, through the linked account: on top of the local",
  "toutes les minutes (le cloud limite les appels)":
    "every minute (the cloud limits the calls)",
  "Un appareil déjà présent en local (même nom et même type, par HomeKit) n'est pas ajouté une seconde fois : il reste piloté en local, et passe par le cloud seulement pour ce que le local ne sait pas faire (arrêter un volet Legrand en cours de route) ou quand le local ne répond plus.":
    "A device already there locally (same name and type, through HomeKit) is not added a second time: it stays driven locally, and goes through the cloud only for what the local cannot do (stopping a Legrand shutter midway) or when the local does not answer.",
  Compte: "Account",
  "Rapprochement avec vos appareils": "Matching with your devices",
  "Un appareil déjà présent en local n'est pas ajouté une seconde fois : reliez-le à son appareil local (il reste piloté en local, le cloud ne sert qu'à ce que le local ne sait pas faire), ou ignorez-le. {n} relié(s) sur {total}.":
    "A device already there locally is not added a second time: link it to its local device (it stays driven locally, the cloud only does what the local cannot), or ignore it. {n} linked out of {total}.",
  "Même appareil que « {name} » ({source}){how}":
    "Same device as “{name}” ({source}){how}",
  ", trouvé par son nom": ", found by its name",
  Ignoré: "Ignored",
  "Appareil à part": "A device of its own",
  "Automatique (par le nom)": "Automatic (by the name)",
  "Même que « {name} »": "Same as “{name}”",
  Ignorer: "Ignore",
  "Ignorer « {name} » ?": "Ignore “{name}”?",
  "Il perd son historique et ses réglages et reste grisé dans cette liste : vous pourrez le rétablir.":
    "It loses its history and settings and stays greyed out in this list: you can bring it back.",
  "Rétabli, il revient sans son ancien historique.":
    "Brought back, it returns without its former history.",
  "Ignorer cet appareil": "Ignore this device",
  "Appareils ignorés": "Ignored devices",
  "Le module les voit toujours, Breezone les laisse de côté. Rétablis, ils reviennent sans leur ancien historique.":
    "The module still sees them, Breezone leaves them out. Brought back, they return without their former history.",
  Rétablir: "Bring back",
  "Désactivé : les couleurs Tempo viennent du relais public.":
    "Off: the Tempo colours come from the public relay.",
  "Désactivé : plus de relevés Enedis ; ceux déjà lus restent.":
    "Off: no more Enedis readings; those already read stay.",
  "Désactivé : le module Netatmo s'arrête, les appareils locaux continuent.":
    "Off: the Netatmo module stops, the local devices go on.",
  "Prévisions et vigilances de chaque installation, par Open-Meteo (données Météo-France) et MeteoAlarm. Sans compte : seules les coordonnées de la ville sont envoyées.":
    "Forecasts and warnings of each installation, from Open-Meteo (Météo-France data) and MeteoAlarm. No account: only the city's coordinates are sent.",
  "Désactivé : plus de météo ni de température extérieure ; les automatismes qui en dépendent attendent.":
    "Off: no more weather nor outdoor temperature; the automations that depend on them wait.",
  Actif: "On",
  "Activer {name}": "Turn on {name}",
  "Vos caméras et sonnettes EZVIZ : leur dernier événement et son image, et les coups de sonnette pour les automatismes. Le même compte que l'application EZVIZ, sans clé développeur.":
    "Your EZVIZ cameras and doorbells: their last event and its picture, and the rings for the automations. The same account as the EZVIZ app, no developer key.",
  "Conseil : créez un second compte EZVIZ et partagez-lui vos appareils depuis l'application ; Breezone n'a pas le mot de passe de votre compte principal.":
    "Tip: create a second EZVIZ account and share your devices with it from the app; Breezone does not get the password of your main account.",
  "Si le compte a la double authentification, une première connexion fait envoyer un code par EZVIZ : saisissez-le dans « Code reçu », puis connectez à nouveau.":
    "If the account has two-step verification, a first connection has EZVIZ send a code: type it in “Code received”, then connect again.",
  "Si EZVIZ chiffre les images, donnez le code de vérification des caméras (6 lettres, sur leur étiquette).":
    "If EZVIZ encrypts the pictures, give the verification code of the cameras (6 letters, on their label).",
  "Identifiant (e-mail ou téléphone)": "User name (e-mail or phone)",
  "Code reçu": "Code received",
  "Code de vérification des caméras": "Verification code of the cameras",
  "Désactivé : le module EZVIZ s'arrête, plus d'images ni de coups de sonnette.":
    "Off: the EZVIZ module stops, no more pictures nor rings.",
  "{email} : {n} appareil(s)": "{email}: {n} device(s)",
  Caméras: "Cameras",
  "Fichiers audio seulement : MP3, M4A, AAC, FLAC, WAV ou OGG":
    "Audio files only: MP3, M4A, AAC, FLAC, WAV or OGG",
  "Ajouter des fichiers": "Add files",
  "Sans titre": "Untitled",
  "Choisissez d'abord où joue la platine (bouton Pièces).":
    "First choose where the deck plays (Rooms button).",
  "Envoi de « {name} »…": "Sending « {name} »…",
  "Déposez pour jouer sur la platine {deck}": "Drop to play on deck {deck}",
  "{n} titre": "{n} track",
  "{n} titres": "{n} tracks",
  "{n} vidéo": "{n} video",
  "{n} vidéos": "{n} videos",
  Vidéo: "Video",
  "Afficher la vidéo": "Show the video",
  "Masquer la vidéo": "Hide the video",
  "Une vidéo se joue sur l'enceinte du navigateur : son son passe dans la table, son image s'affiche derrière l'histogramme. Une enceinte Sonos ne la joue pas.":
    "A video plays on the browser speaker: its sound goes through the table, its picture shows behind the spectrum. A Sonos speaker does not play it.",
  Libre: "Free",
  "Aucune enceinte.": "No speaker.",
  "Éteindre « {name} »": "Switch off « {name} »",
  "Allumer « {name} »": "Switch on « {name} »",
  "Glisser vers le haut ou le bas pour régler l'intensité":
    "Drag up or down to set the brightness",
  Crossfader: "Crossfader",
  "Pas de position sur ce que joue la platine":
    "No position in what the deck plays",
  "Rien en lecture": "Nothing playing",
  "Aucune enceinte": "No speaker",
  Précédent: "Previous",
  Pause: "Pause",
  Lecture: "Play",
  Suivant: "Next",
  Graves: "Bass",
  Aigus: "Treble",
  Loudness: "Loudness",
  "Ton fixe": "Keep pitch",
  "Aller à": "Go to",
  Table: "Table",
  "Couper tout": "Stop all",
  "Volume de la platine A": "Volume of deck A",
  Général: "Main",
  Fondu: "Fade",
  "Volume de la platine B": "Volume of deck B",
  "← Fondu vers A": "← Fade to A",
  "Fondu vers B →": "Fade to B →",
  "charger sur la platine A ou B": "load on deck A or B",
  Favoris: "Favourites",
  "Lecture impossible : « {title} »": "Cannot play « {title} »",
  "Chercher un favori…": "Search a favourite…",
  "Choisissez d'abord où joue une platine (bouton Pièces) : ses favoris s'affichent ici.":
    "First choose where a deck plays (Rooms button): its favourites show here.",
  Albums: "Albums",
  "Rien ne correspond.": "Nothing matches.",
  "Ni dossier ni fichier audio ici.": "No folder nor audio file here.",
  "Dossier trop grand : seules les 2 000 premières entrées sont affichées.":
    "Folder too large: only its first 2,000 entries are shown.",
  "Chercher dans ce dossier…": "Search this folder…",
  "Choisissez d'abord où joue une platine (bouton Pièces) pour y jouer les albums.":
    "First choose where a deck plays (Rooms button) to play the albums there.",
  "Pour jouer les fichiers et les albums, les enceintes doivent joindre Breezone sur le réseau local.":
    "To play the files and the albums, the speakers must reach Breezone on the local network.",
  "Indiquer son adresse dans Réglages › Serveurs":
    "Give its address in Settings › Servers",
  "Un administrateur doit indiquer son adresse dans Réglages › Serveurs.":
    "An administrator must give its address in Settings › Servers.",
  "Adresse sur le réseau local": "Address on the local network",
  "Trouvée par Breezone. Les enceintes y prennent les fichiers et les albums qu'elles jouent.":
    "Found by Breezone. The speakers take the files and albums they play there.",
  "Les enceintes y prennent les fichiers et les albums qu'elles jouent. Dans un conteneur, Breezone ne peut pas la trouver seul : l'adresse du serveur et le port publié.":
    "The speakers take the files and albums they play there. Inside a container, Breezone cannot find it itself: the address of the server and the published port.",
  "Les enceintes y prennent les fichiers et les albums qu'elles jouent. Vide : trouvée par Breezone.":
    "The speakers take the files and albums they play there. Empty: found by Breezone.",
  "Plein écran": "Full screen",
  "Quitter le plein écran": "Leave full screen",
  Son: "Sound",
  Musique: "Music",
  Playlist: "Playlist",
  "Replier la playlist": "Fold the playlist",
  "Aucun favori.": "No favourite.",
  "Aucun matériel nécessaire : la table joue sur cet appareil (le navigateur) ou sur les enceintes des autres modules (Sonos…)":
    "No hardware needed: the table plays on this device (the browser) or on the speakers of the other modules (Sonos…)",
  "toutes les 3 s": "every 3 s",
  "ce que joue chaque platine (par la première de ses enceintes), ses enceintes, le crossfader et le volume général":
    "what each deck plays (through the first of its speakers), its speakers, the crossfader and the main volume",
  "lecture, volume et favori de chaque platine, regroupement de ses enceintes, crossfader avec ou sans fondu, noms et couleurs des pads":
    "play, volume and favourite of each deck, grouping of its speakers, crossfader with or without a fade, names and colours of the pads",
  "Ajoutez la table : la page « Ambiance » apparaît dans le menu, même sans enceinte. Chaque platine y reçoit ses enceintes, ou joue sur cet appareil. Les pads sont des boutons que les automatisations écoutent.":
    "Add the table: the « Ambience » page shows in the menu, even without a speaker. Each deck gets its speakers there, or plays on this device. The pads are buttons the automations listen to.",
  "Pad {n}": "Pad {n}",
  "Cette partie de la page demande une version plus récente de Breezone.":
    "This part of the page needs a newer version of Breezone.",
  "Cette page n'existe plus : son module a été retiré ou désactivé.":
    "This page no longer exists: its module was removed or switched off.",
  Enceintes: "Speakers",
  "en lecture": "playing",
  "en pause": "paused",
  télévision: "TV",
  "API locale des enceintes (port 1400), par l'une d'elles : sans compte Sonos":
    "Local API of the speakers (port 1400), through one of them: no Sonos account",
  "lecture en cours (titre, artiste, radio, télévision), volume, son coupé, favoris, groupes et enceintes de chaque pièce":
    "what plays (title, artist, radio, TV), volume, mute, favourites, groups and speakers of each room",
  "lecture et pause, morceau suivant ou précédent, volume, son coupé, favori à jouer, regroupement des enceintes, nom des pièces, enceintes séparées ou rattachées":
    "play and pause, next or previous track, volume, mute, a favourite to play, grouping of the speakers, name of the rooms, speakers separated or attached",
  "Une seule source pour tout le réseau Sonos : les enceintes arrière, le caisson et la seconde enceinte d'une paire stéréo font partie de leur pièce. Séparez-les ou rattachez-les depuis les appareils ci-dessus ; le nom donné à un appareil devient celui de sa pièce Sonos. Les favoris se gèrent dans l'application Sonos.":
    "One source for the whole Sonos household: the surrounds, the sub and the second speaker of a stereo pair belong to their room. Separate or attach them from the devices above; the name given to a device becomes that of its Sonos room. Favourites are managed in the Sonos app.",
  "en ligne": "online",
  "hors ligne": "offline",
  "Cloud d'EZVIZ, par le compte lié, comme l'application EZVIZ":
    "EZVIZ's cloud, through the linked account, as the EZVIZ app does",
  "toutes les 8 s (pour les coups de sonnette)": "every 8 s (for the rings)",
  "caméras et sonnettes : en ligne, dernier événement (mouvement, personne, appel) et son image":
    "cameras and doorbells: online, last event (motion, person, call) and its picture",
  "rien pour l'instant": "nothing for now",
  "Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Les images chiffrées par EZVIZ se lisent avec le code de vérification des caméras (sur leur étiquette), donné dans le compte.":
    "A ring is a button press: it can start an automation. The pictures EZVIZ encrypts are read with the verification code of the cameras (on their label), given in the account.",
  "L'image n'a pas pu être lue.": "The picture could not be read.",
  "Pas encore d'image aujourd'hui.": "No picture yet today.",
  "Dernière image de « {name} »": "Last picture of “{name}”",
  Mouvement: "Motion",
  "En ligne": "Online",
  "{event}, {when}": "{event}, {when}",
  "Aucun événement aujourd'hui": "No event today",
  "Dernier coup de sonnette {when}": "Last ring {when}",
  "Pas de coup de sonnette depuis le démarrage du serveur":
    "No ring since the server started",
  "Bouton {n} appuyé": "Button {n} pressed",
  "Aucun automatisme sur ce bouton": "No automation on this button",
  "Bouton {n}": "Button {n}",
  "Aucun automatisme": "No automation",
  "Dernières 24 h": "Last 24 h",
  "La courbe vient avec l'historique.": "The curve comes with the history.",
  "Courbe des dernières 24 h": "Curve of the last 24 h",
  "Sans courbe : ses commandes": "No curve: its controls",
  "Dans Netatmo : {name}": "In Netatmo: {name}",
  "Prix et couleur Tempo (petit)": "Price and Tempo colour (small)",
  "Lumière indisponible": "Light unavailable",
  "{n} lumière(s)": "{n} light(s)",
  "Lumière ou pièce, intensité et couleurs":
    "Light or room, brightness and colours",
  "Lumière ou pièce": "Light or room",
  Montrer: "Show",
  "Pièce · {name}": "Room · {name}",
  "Ventilation · {measure}": "Ventilation · {measure}",
  "Graphique des pièces ventilées": "Chart of the ventilated rooms",
  "Pièces ventilées · {measure}": "Ventilated rooms · {measure}",
  inchangé: "unchanged",
  "Réglages enregistrés": "Settings saved",
  "Les mots de passe et clés restent chiffrés sur le serveur : laissés vides, ils ne changent pas.":
    "Passwords and keys stay encrypted on the server: left blank, they do not change.",
  "API native d'ESPHome (port 6053), chiffrée avec la clé de l'appareil : une connexion gardée ouverte, l'appareil envoie chaque changement":
    "ESPHome native API (port 6053), encrypted with the device's key: a connection kept open, the device sends every change",
  "en direct": "live",
  "interrupteurs, lumières, volets, puissances, et température, humidité, pression, CO₂ et luminosité":
    "switches, lights, shutters, power, and temperature, humidity, pressure, CO₂ and illuminance",
  "marche et arrêt, intensité, température de blanc et couleur des lumières, position et arrêt des volets":
    "on and off, brightness, white temperature and colour of the lights, position and stop of the shutters",
  "La clé est celle de la section « api: encryption: key » de la configuration ESPHome de l'appareil. Un appareil sans chiffrement s'ajoute sans clé.":
    "The key is the one in the “api: encryption: key” section of the device's ESPHome configuration. A device without encryption is added without a key.",
  "API HTTP locale de Tasmota : aucun compte nécessaire":
    "Tasmota's local HTTP API: no account needed",
  "état des relais et des lumières, puissance, tension, intensité et énergie, capteurs de température, humidité, pression, CO₂ et luminosité":
    "state of the relays and lights, power, voltage, current and energy, temperature, humidity, pressure, CO₂ and illuminance sensors",
  "marche et arrêt des relais, intensité, température de blanc et couleur des lumières":
    "on and off of the relays, brightness, white temperature and colour of the lights",
  "Protocole local des prises et ampoules TP-Link (Kasa, Tapo) : le compte TP-Link sert seulement à ouvrir la session locale, rien ne passe par le cloud":
    "Local protocol of TP-Link plugs and bulbs (Kasa, Tapo): the TP-Link account only opens the local session, nothing goes through the cloud",
  "état des prises et des multiprises voie par voie, intensité et couleur des ampoules, puissance et énergie du jour":
    "state of the plugs and of each outlet of the power strips, brightness and colour of the bulbs, power and today's energy",
  "Les Tapo et les Kasa récentes demandent l'adresse e-mail et le mot de passe du compte TP-Link (celui de l'application) : ils restent chiffrés sur le serveur.":
    "Tapo and recent Kasa devices ask for the e-mail address and password of the TP-Link account (the app's): they stay encrypted on the server.",
  "API locale de la caméra ou du NVR Reolink, avec son identifiant : aucun compte Reolink nécessaire":
    "Local API of the Reolink camera or NVR, with its login: no Reolink account needed",
  "chaque caméra : mouvement et ce qui l'a causé (personne, véhicule, animal), coups de sonnette, image, direct vidéo, état du projecteur":
    "each camera: motion and what caused it (person, vehicle, animal), doorbell rings, picture, live video, state of the floodlight",
  "Un coup de sonnette Reolink est un appui de bouton : il peut déclencher un automatisme. Pour le direct, activez RTSP dans l'application Reolink (Réglages › Réseau › Avancé › Ports) ; les caméras sur batterie n'en ont pas. Un flux principal en H.265 est remplacé par le sous-flux, lisible partout.":
    "A Reolink doorbell ring is a button press: it can trigger an automation. For the live view, switch RTSP on in the Reolink app (Settings › Network › Advanced › Ports); battery cameras do not have it. A main stream in H.265 gives way to the sub-stream, which plays everywhere.",
  "allumer et régler le projecteur, déclencher la sirène (arrêtée seule après 3 minutes)":
    "switch and dim the floodlight, set off the siren (stopped by itself after 3 minutes)",
  "API locale de la caméra ou de l'enregistreur Hikvision (ISAPI), avec un utilisateur de la caméra : aucun compte Hik-Connect nécessaire ; événements reçus aussitôt":
    "Local API of the Hikvision camera or recorder (ISAPI), with a user of the camera: no Hik-Connect account needed; events received at once",
  "chaque caméra : image, direct vidéo, mouvement et ce qui l'a causé (personne, véhicule, franchissement de ligne, intrusion)":
    "each camera: picture, live video, motion and what caused it (person, vehicle, line crossing, intrusion)",
  "Un utilisateur en lecture seule suffit, avec le droit de voir les événements. Les détections se règlent dans l'interface de la caméra. Après un mot de passe refusé, Breezone attend une demi-heure avant de réessayer, pour ne pas bloquer le compte.":
    "A read-only user is enough, with the right to see the events. What is detected is set in the camera's own pages. After a refused password, Breezone waits half an hour before trying again, so as not to lock the account.",
  "Protocole ONVIF de la caméra, avec un utilisateur de la caméra : aucun compte du fabricant nécessaire ; événements reçus aussitôt":
    "ONVIF protocol of the camera, with a user of the camera: no account of the maker needed; events received at once",
  "chaque caméra : image, direct vidéo, mouvement et ce qui l'a causé selon le modèle (personne, véhicule, animal, franchissement de ligne, intrusion), coups de sonnette, positions enregistrées":
    "each camera: picture, live video, motion and what caused it depending on the model (person, vehicle, animal, line crossing, intrusion), doorbell rings, saved positions",
  "aller à une position enregistrée dans la caméra":
    "go to a position saved in the camera",
  "Activez ONVIF dans l'application de la caméra ; plusieurs marques demandent d'y créer un compte à part (Tapo : Paramètres avancés › Compte de la caméra). Une caméra Hikvision ou Reolink a son propre module, plus complet. Après un mot de passe refusé, Breezone attend une demi-heure avant de réessayer, pour ne pas bloquer le compte.":
    "Switch ONVIF on in the app of the camera; several brands ask for an account of its own there (Tapo: Advanced settings › Camera account). A Hikvision or Reolink camera has its own module, which does more. After a refused password, Breezone waits half an hour before trying again, so as not to lock the account.",
  "API locale de l'enceinte (port 8090), sans compte et sans le cloud de Bose":
    "Local API of the speaker (port 8090), without an account or the Bose cloud",
  "lecture ou pause, volume, son coupé, titre, artiste, album ou station, pochette, position, présélections et entrées":
    "playing or paused, volume, mute, title, artist, album or station, cover, position, presets and inputs",
  "lecture et pause, volume, son coupé, morceau suivant et précédent, aléatoire et répétition, jouer une présélection ou une entrée, jouer un fichier":
    "play and pause, volume, mute, next and previous track, shuffle and repeat, play a preset or an input, play a file",
  "Les six présélections et les entrées (AUX, Bluetooth) sont les favoris de l'enceinte. Une présélection qui dépendait du cloud de Bose peut ne plus jouer depuis son arrêt. Les groupes d'enceintes SoundTouch ne sont pas repris.":
    "The six presets and the inputs (AUX, Bluetooth) are the favourites of the speaker. A preset that relied on the Bose cloud may no longer play since it closed. Groups of SoundTouch speakers are not taken over.",
  "API locale du Nuki Bridge (port 8080), associée par son bouton, sans compte":
    "Local API of the Nuki Bridge (port 8080), paired with its button, without an account",
  "état de chaque serrure et de chaque Opener, batterie, porte ouverte ou fermée, coups de sonnette":
    "state of each lock and each Opener, battery, door open or closed, doorbell rings",
  "verrouiller, déverrouiller, ouvrir la porte ; sur un Opener, l'ouverture à la sonnerie":
    "lock, unlock, open the door; on an Opener, ring to open",
  "Il faut un Nuki Bridge : une serrure connectée seulement en Wi-Fi ou en Thread n'a pas cette API (elle s'ajoute par Matter). Activez l'API HTTP dans l'application Nuki, gestion du bridge, puis appuyez sur le bouton du bridge pendant l'ajout. Un coup de sonnette de l'Opener est un appui de bouton : il peut déclencher un automatisme.":
    "A Nuki Bridge is needed: a lock connected only by Wi-Fi or Thread does not have this API (it is added through Matter). Switch the HTTP API on in the Nuki app, bridge management, then press the button of the bridge while adding it. A ring at the Opener is a button press: it can trigger an automation.",
  "Module LNK WiFi du programmateur, avec son mot de passe, sans compte":
    "LNK WiFi module of the controller, with its password, without an account",
  "zones en cours d'arrosage, capteur de pluie, pause pluie":
    "zones being watered, rain sensor, rain delay",
  "arroser une zone, arrêter l'arrosage, régler la pause pluie (0 à 14 jours)":
    "water a zone, stop watering, set the rain delay (0 to 14 days)",
  "Une zone allumée s'arrête seule après la durée choisie (6 minutes sinon). Le programmateur n'arrose qu'une zone à la fois et garde ses programmes. « Allumer toutes les prises » n'arrose jamais. Fermez l'application Rain Bird pendant l'ajout : le programmateur ne répond qu'à un appareil à la fois.":
    "A zone switched on stops by itself after the time chosen (6 minutes otherwise). The controller waters one zone at a time and keeps its programmes. « Switch all the plugs on » never waters. Close the Rain Bird app while adding it: the controller answers one device at a time.",
  "Protocole local UPnP / DLNA, sans compte : une source par lecteur":
    "Local UPnP / DLNA protocol, without an account: one source per player",
  "lecture ou pause, volume, son coupé, titre, artiste, album, pochette, position":
    "playing or paused, volume, mute, title, artist, album, cover, position",
  "lecture et pause, volume, son coupé, morceau suivant et précédent, position, aléatoire et répétition, jouer un fichier":
    "play and pause, volume, mute, next and previous track, position, shuffle and repeat, play a file",
  "Pour les enceintes, amplis et lecteurs réseau sans module à eux. Une marque qui a son module (Sonos, Bose, HEOS, MusicCast…) n'est pas proposée ici. Si l'adresse IP seule ne suffit pas, donnez l'adresse complète de la description du lecteur. Beaucoup de lecteurs ne répondent pas quand ils sont en veille.":
    "For the speakers, amplifiers and network players without a module of their own. A brand that has its module (Sonos, Bose, HEOS, MusicCast…) is not offered here. If the IP address alone is not enough, give the whole address of the description of the player. Many players do not answer while on standby.",
  "API web de DSM sur le réseau local, avec un compte administrateur du NAS":
    "Web API of DSM on the local network, with an administrator account of the NAS",
  "toutes les minutes ; volumes et disques tous les quarts d'heure":
    "every minute; volumes and disks every quarter of an hour",
  "processeur, mémoire, débit réseau, température, occupation et état des volumes, température et état des disques":
    "processor, memory, network rate, temperature, use and state of the volumes, temperature and state of the disks",
  "Créez pour Breezone un compte administrateur sans double authentification : DSM ne donne ces mesures qu'aux administrateurs. Breezone ne redémarre ni n'éteint le NAS. Après un refus, il attend une demi-heure avant de réessayer, pour que le NAS ne bloque pas son adresse.":
    "Create an administrator account without two-step sign-in for Breezone: DSM gives these measures to administrators only. Breezone neither restarts nor shuts down the NAS. After a refusal, it waits half an hour before trying again, so that the NAS does not block its address.",
  "toutes les 30 min": "every 30 min",
  "puissance prévue maintenant, production prévue aujourd'hui, restant à produire et demain":
    "power expected now, production expected today, still to come and tomorrow",
  Capteurs: "Sensors",
  "Personne détectée": "Person detected",
  "Véhicule détecté": "Vehicle detected",
  "Animal détecté": "Animal detected",
  "Mouvement détecté": "Motion detected",
  "Ligne franchie": "Line crossed",
  "Intrusion détectée": "Intrusion detected",
  "Coup de sonnette": "Doorbell ring",
  "Aucune présence": "No presence",
  "Aucun mouvement": "No motion",
  "Fuite d'eau": "Water leak",
  Fumée: "Smoke",
  "Pas de fumée": "No smoke",
  Vibration: "Vibration",
  "Aucune vibration": "No vibration",
  Sec: "Dry",
  "batterie {n} %": "battery {n} %",
  "{value} prévus aujourd'hui": "{value} expected today",
  "{value} restants": "{value} to come",
  "{value} demain": "{value} tomorrow",
  Licences: "Licenses",
  "La production solaire prévue selon la météo : maintenant, aujourd'hui, ce qui reste à produire et demain. Sans compte : seules la position de la ville et la description des panneaux sont envoyées.":
    "The solar production expected from the weather: now, today, what is still to come and tomorrow. No account: only the position of the city and the description of the panels are sent.",
  "Donnez la puissance crête des panneaux (en kWc, sur la facture de l'installateur), leur inclinaison et leur orientation.":
    "Give the peak power of the panels (in kWp, on the installer's invoice), their tilt and their orientation.",
  "La prévision est faite pour la ville de l'installation. Une clé d'API Forecast.Solar, facultative, donne des prévisions plus fines.":
    "The forecast is made for the city of the installation. A Forecast.Solar API key, optional, gives finer forecasts.",
  "Puissance crête (kWc)": "Peak power (kWp)",
  "Inclinaison (°, 0 = à plat)": "Tilt (°, 0 = flat)",
  "Orientation (°, 0 = sud, -90 = est, 90 = ouest)":
    "Orientation (°, 0 = south, -90 = east, 90 = west)",
  "Clé d'API (facultative)": "API key (optional)",
  "Clé d'API": "API key",
  "Désactivé : plus de prévision de production ; les automatismes qui en dépendent attendent.":
    "Off: no production forecast; the automations that depend on it wait.",
  "{kwp} kWc · inclinaison {dec}° · orientation {az}°":
    "{kwp} kWp · tilt {dec}° · orientation {az}°",
  "Service en ligne Forecast.Solar : la prévision de production selon la météo":
    "Forecast.Solar online service: the production forecast from the weather",
  "Ses panneaux (puissance, inclinaison, orientation) se règlent ici ; la prévision est faite pour la ville de l'installation.":
    "Its panels (power, tilt, orientation) are set here; the forecast is made for the city of the installation.",
  "À 20 h, si la production prévue demain dépasse 10 kWh, prévenir pour y décaler lessives et recharges.":
    "At 8 pm, if tomorrow's expected production is above 10 kWh, notify to move laundry and charging to it.",
  "aujourd'hui": "today",
  "Beaucoup de soleil prévu demain : c'est le jour pour les lessives et la recharge.":
    "Plenty of sun expected tomorrow: the day for laundry and charging.",
  "Belle journée solaire demain : prévenir": "Sunny day tomorrow: notify",
  demain: "tomorrow",
  "Prévision solaire": "Solar forecast",
  Prévue: "Expected",
  "Production, prévision et consommation toutes les 15 minutes":
    "Production, forecast and consumption every 15 minutes",
  "Ajoutez Forecast.Solar dans Réglages › Modules pour voir la production attendue.":
    "Add Forecast.Solar in Settings › Modules to see the expected production.",
  "Reste à produire": "Still to produce",
  "Selon la météo, l'orientation et la puissance des panneaux":
    "From the weather, the orientation and the power of the panels",
  "Soleil demain": "Sun tomorrow",
  "sur {kwh} prévus": "of {kwh} expected",
  "Reprendre les pièces de son application": "Take the rooms of its app",
  "demande une autre version de l'interface des modules":
    "needs another version of the module interface",
  "demande Breezone {version}": "needs Breezone {version}",
  "demande {name} (version plus récente)": "needs {name} (a newer version)",
  "demande le compte {name}": "needs the {name} account",
  "{name} {version} installé": "{name} {version} installed",
  "Bibliothèque de modules": "Library of modules",
  "Les modules publiés par Breezone, signés comme ses mises à jour. Seuls ceux qui fonctionnent avec ce serveur s'installent ; ils ne se chargent que lorsqu'un appareil ou un compte s'en sert.":
    "The modules published by Breezone, signed like its updates. Only those that work with this server can be installed; they load only when a device or an account uses them.",
  "Aucun module publié pour l'instant.": "No module published yet.",
  "version {version}": "version {version}",
  "Installé ({version})": "Installed ({version})",
  "Mettre à jour ({version})": "Update ({version})",
  Installer: "Install",
  Incompatible: "Incompatible",
  "Modules installés": "Installed modules",
  "Ceux qui viennent de la bibliothèque, de Breezone ou d'un fichier. Ceux qui font partie de Breezone n'y figurent pas.":
    "Those from the library, from Breezone or from a file. Those that are part of Breezone are not listed.",
  "Aucun pour l'instant.": "None yet.",
  "Ne fonctionne pas avec cette version de Breezone":
    "Does not work with this version of Breezone",
  "En service": "In use",
  "Chargé seulement quand il sert": "Loaded only when used",
  "Version précédente": "Previous version",
  "Le module est supprimé de ce serveur. Retirez d'abord ses appareils et son compte.":
    "The module is deleted from this server. Remove its devices and its account first.",
  "Installer depuis un fichier": "Install from a file",
  "Le paquet (.bzm) et sa signature (.bzm.sig) : un module que Breezone n'a pas signé est refusé.":
    "The package (.bzm) and its signature (.bzm.sig): a module Breezone did not sign is refused.",
  Paquet: "Package",
  Signature: "Signature",
  Radio: "Radio",
  Autre: "Other",
  "Glisser sur une platine": "Drag onto a deck",
  Bibliothèque: "Library",
  "Des modules installés sont concernés": "Some installed modules are affected",
  "{id} {version} sera remplacé par la version {replacement}, compatible.":
    "{id} {version} will be replaced by version {replacement}, which works with it.",
  "{id} {version} ne fonctionnera plus : il sera désactivé, sans être supprimé.":
    "{id} {version} will no longer work: it will be switched off, not deleted.",
  "non officiel · {name}": "unofficial · {name}",
  "Source « {name} » illisible : {error}":
    "Source « {name} » unreadable: {error}",
  "en développement, non signé": "in development, not signed",
  "Sources de modules": "Sources of modules",
  "La bibliothèque de Breezone, et celles que vous ajoutez : chacune signe ses modules avec sa propre clé. Un module venu d'une autre source ne remplace jamais un module de Breezone.":
    "Breezone's library, and those you add: each signs its modules with its own key. A module from another source never replaces a module of Breezone.",
  officielle: "official",
  Activée: "On",
  "Retirer la source « {name} » ?": "Remove the source « {name} »?",
  "Ses modules ne sont plus proposés. Une source dont des modules sont installés ne se retire pas.":
    "Its modules are no longer offered. A source with installed modules cannot be removed.",
  "Ajouter une source": "Add a source",
  "L'adresse du dossier de son index.json (HTTPS, ou HTTP sur le réseau local) et sa clé publique Ed25519, en base64.":
    "The address of the folder of its index.json (HTTPS, or HTTP on the local network) and its Ed25519 public key, in base64.",
  "Clé publique": "Public key",
  "Module {name} installé": "Module {name} installed",
  "Installer le module": "Install the module",
  "Installer (non officiel · {name})": "Install (unofficial · {name})",
  "demain {time}": "tomorrow {time}",
  "surplus solaire": "solar surplus",
  "pas de charge": "no charging",
  "jusqu'à {kw} kW": "up to {kw} kW",
  "≈ {kwh} possibles": "≈ {kwh} possible",
  "Prochaine charge : {start} → {end}": "Next charge: {start} → {end}",
  "Charger maintenant": "Charge now",
  "{kw} kW (maximum)": "{kw} kW (maximum)",
  Maximum: "Maximum",
  Débranchement: "Unplugged",
  kWh: "kWh",
  "La borne garde son délestage : elle baisse seule si la maison consomme trop.":
    "The charger keeps its load shedding: it lowers by itself if the home uses too much.",
  "Lancer à {kw} kW": "Start at {kw} kW",
  "jusqu'à {time}": "until {time}",
  "encore {kwh}": "{kwh} to go",
  "jusqu'au débranchement": "until unplugged",
  "Charge immédiate à {kw} kW, {end}": "Charging now at {kw} kW, {end}",
  "Arrêter la charge immédiate": "Stop the charge now",
  "La borne règle seule son courant": "The charger sets its own current",
  "Délestage selon sa pince de mesure (mode dynamique)":
    "Load shedding by its current clamp (dynamic mode)",
  "Breezone peut couper ce délestage":
    "Breezone may switch this load shedding off",
  "Pour régler lui-même le courant (charge solaire, profils de puissance). Éteint : la borne garde son délestage, Breezone ne fait que démarrer et arrêter la charge.":
    "To set the current itself (solar charging, power profiles). Off: the charger keeps its load shedding, Breezone only starts and stops the charge.",
  Suspendre: "Pause",
  "Branchez d'abord la voiture": "Plug the car in first",
  "Ne pas charger": "Do not charge",
  "au maximum": "at the maximum",
  "Nuit bleue (Tempo)": "Blue night (Tempo)",
  "Nuit bleue": "Blue night",
  "« {name} » : une puissance de 0 à 50 kW.":
    "“{name}”: a power from 0 to 50 kW.",
  Profils: "Profiles",
  "Profils de recharge": "Charging profiles",
  actif: "in use",
  "charge maintenant jusqu'à": "charges now up to",
  "son maximum": "its maximum",
  "jusqu'à une heure": "until a time",
  "jusqu'à une énergie": "until some energy",
  "Profils de puissance de la borne": "Power profiles of the charger",
  "Les profils de charge de l'appli de la borne baissent sa puissance selon l'heure, jusqu'à ne plus charger. Breezone les coupe dès qu'il pilote la borne ; les allumer ici laisse la borne à son appli.":
    "The charging profiles of the charger's app lower its power by the hour, down to no charge. Breezone switches them off as soon as it drives the charger; switching them on here leaves the charger to its app.",
  "Les profils de puissance de son appli sont actifs":
    "The power profiles of its app are on",
  "Ils baissent sa puissance selon l'heure, jusqu'à ne plus charger : Breezone les coupe le temps de cette charge, puis les rallume.":
    "They lower its power by the hour, down to no charge: Breezone switches them off for this charge, then on again.",
  "La minuterie de la borne est active": "The charger timer is on",
  "Elle empêche la borne de charger en dehors de ses créneaux : Breezone la coupe le temps de cette charge, puis la rallume.":
    "It keeps the charger from charging outside its hours: Breezone switches it off for this charge, then on again.",
  "Minuterie de la borne": "Charger timer",
  "Une plage du tarif d'électricité": "A stretch of the electricity tariff",
  "Le tarif est en": "The tariff is in",
  "Le tarif de demain est en": "Tomorrow's tariff is in",
  "suit le surplus solaire": "follows the solar surplus",
  "tout jour": "any day",
  "Type de jour": "Kind of day",
  "toute la journée": "all day",
  "Le tarif change de plage": "The tariff changes stretch",
  "passe en": "comes into",
  "Une condition d'un module": "A condition of a module",
  "Condition indisponible": "Condition unavailable",
  "Un module change d'état": "A module changes state",
  "Scannez ce QR code avec l'appareil photo du téléphone pour ouvrir Breezone sur le serveur {server} avec l'identifiant {name}.":
    "Scan this QR code with the phone's camera to open Breezone on the server {server} with the username {name}.",
  "Partage impossible": "Sharing failed",
  "Connecter un téléphone pour {name}": "Connect a phone for {name}",
  "Adresse du serveur": "Server address",
  "Cette adresse ne marche que sur cet ordinateur : mettez celle que le téléphone joint (par exemple http://192.168.1.20:8427).":
    "This address only works on this computer: put the one the phone reaches (for example http://192.168.1.20:8427).",
  "QR code de connexion": "Sign-in QR code",
  "Adresse attendue : http://… ou https://…":
    "Expected address: http://… or https://…",
  "Lien copié": "Link copied",
  "Copier le lien": "Copy the link",
  "Télécharger l'image": "Download the image",
  Partager: "Share",
  "Connecter un téléphone": "Connect a phone",
  Copié: "Copied",
  "Jeton révoqué": "Token revoked",
  "Jetons d'accès (MCP)": "Access tokens (MCP)",
  "Un assistant (Claude, ChatGPT…) ou un script se connecte avec un jeton au lieu de votre mot de passe, avec vos droits : il lit l'état de la maison, pilote les appareils, écrit des routines, des automatismes et des programmations, et installe des modules si vous êtes administrateur. Révoquez un jeton pour le couper aussitôt.":
    "An assistant (Claude, ChatGPT…) or a script signs in with a token instead of your password, with your rights: it reads the state of the home, drives the devices, writes routines, automations and schedules, and installs modules if you are an administrator. Revoke a token to cut it off at once.",
  "Aucun jeton pour l'instant.": "No token yet.",
  "utilisé {when}": "used {when}",
  "jamais utilisé": "never used",
  "L'outil qui s'en sert est coupé aussitôt et ne pourra plus se connecter avec.":
    "The tool using it is cut off at once and can no longer sign in with it.",
  "Créer un jeton": "Create a token",
  "Jeton créé": "Token created",
  "Nouveau jeton d'accès": "New access token",
  "Copiez-le maintenant : il ne sera plus affiché. Il donne vos droits à qui le possède.":
    "Copy it now: it will not be shown again. Whoever holds it gets your rights.",
  "Donnez-lui le nom de l'outil qui s'en servira, pour le reconnaître et le révoquer plus tard.":
    "Name it after the tool that will use it, to recognise it and revoke it later.",
  Jeton: "Token",
  "Adresse du serveur MCP": "MCP server address",
  "Claude Code": "Claude Code",
  "Autres clients MCP (configuration JSON)":
    "Other MCP clients (JSON configuration)",
  "L'assistant doit joindre cette adresse : depuis l'extérieur de la maison, mettez l'adresse publique du serveur (Réglages › Serveurs).":
    "The assistant must reach this address: from outside the home, set the public address of the server (Settings › Servers).",
  "Claude sur mon ordinateur": "Claude on my computer",
  "Recharge : charger en heures creuses": "Charging: charge in off-peak hours",
  "Recharge : nuit bleue (Tempo)": "Charging: blue night (Tempo)",
  "Au lever du soleil, la borne charge sur le surplus (son intensité suit le soleil) ; au coucher, elle ne charge plus.":
    "At sunrise, the charger charges on the surplus (its current follows the sun); at sunset, it stops charging.",
  "Solaire en journée": "Solar by day",
  "ne charge pas": "does not charge",
  "charge sur le surplus solaire": "charges on the solar surplus",
  "laisse la borne faire": "leaves it to the charger",
  "en suivant le surplus, au plus": "following the surplus, at most",
  "à puissance fixe": "at a fixed power",
  "dès un surplus de": "from a surplus of",
  "son minimum (6 A)": "its minimum (6 A)",
  "Recharge de la borne": "Charging of the charger",
  "la borne décide": "the charger decides",
  "En charge selon les automatismes jusqu'à {end}":
    "Charging by the automations until {end}",
  "Ce que prévoient les automatismes": "What the automations plan",
  "Profils ›": "Profiles ›",
  "Maintenant : « {what} », choisi par {rule}":
    "Now: “{what}”, chosen by {rule}",
  "Maintenant : « {what} »": "Now: “{what}”",
  "Aucun automatisme n'a encore dit quoi faire à la borne.":
    "No automation has told the charger what to do yet.",
  "Aucun automatisme ne pilote la borne : elle charge quand la voiture est branchée.":
    "No automation drives the charger: it charges when the car is plugged in.",
  "L'appli de la borne décide des heures de charge":
    "The app of the charger decides when it charges",
  "{rules} la couperont dès qu'ils piloteront la borne : Breezone décidera alors.":
    "{rules} will switch it off as soon as they drive the charger: Breezone then decides.",
  "Un automatisme ou une charge immédiate la coupe : Breezone décide alors.":
    "An automation or a charge now switches it off: Breezone then decides.",
  "Sans interruption : passe avant les automatismes et le surplus solaire.":
    "Without a break: comes before the automations and the solar surplus.",
  "Revenir aux automatismes": "Back to the automations",
  "profil supprimé": "deleted profile",
  "La borne décide": "The charger decides",
  "Ouvrir l'automatisme": "Open the automation",
  "Quand {when}, si {conditions} : {then}":
    "When {when}, if {conditions}: {then}",
  "Quand {when} : {then}": "When {when}: {then}",
  "sinon {else}": "else {else}",
  "ensuite {over}": "then {over}",
  "Autres jours": "Other days",
  "Rappel : ils se règlent dans Automatismes. Touchez une plage pour ouvrir le sien.":
    "A reminder: they are set in Automations. Tap a stretch to open its own.",
  "Aucun automatisme ne pilote encore la borne : partez d'une recette ci-dessus.":
    "No automation drives the charger yet: start from a recipe above.",
  "en pause : l'appli de la borne décide":
    "paused: the app of the charger decides",
  désactivé: "off",
  "Certaines conditions ne se savent qu'au moment venu (présence, mesure, appareil) : la frise les suppose vraies.":
    "Some conditions are only known when the time comes (presence, a measure, a device): the frieze takes them as true.",
  "Sans heure fixe": "Without a set time",
  "Sur la même heure, le dernier automatisme déclenché l'emporte. Si la programmation de l'appli d'une borne est allumée, ses automatismes sont en pause.":
    "At the same time, the last automation started wins. When the schedule of the app of a charger is on, its automations are paused.",
  "Profils enregistrés": "Profiles saved",
  "Profil {n}": "Profile {n}",
  "Aucun profil pour l'instant : ajoutez-en un, par exemple « Nuit 7 kW ».":
    "No profile yet: add one, for instance “Night 7 kW”.",
  "Puissance de {name}": "Power of {name}",
  "de la borne": "of the charger",
  "Supprimer {name}": "Delete {name}",
  "La couleur sert aux frises. Une borne qui ne peut pas tant tire son maximum ; une borne en mode dynamique garde son délestage.":
    "The colour is for the friezes. A charger that cannot give that much draws its maximum; a charger in dynamic mode keeps its load shedding.",
  "Ce que la borne peut tirer au plus. Quand elle charge, ce sont les automatismes qui le disent.":
    "What the charger may draw at most. When it charges is up to the automations.",
  "Nouvel automatisme :": "New automation:",
  "Les charges programmées dans l'appli de la borne. Breezone la coupe dès qu'il pilote la borne ; l'allumer ici laisse la borne à son appli. Un mode éco de son appli peut aussi retenir la charge : il ne se coupe que dans l'appli.":
    "The charges scheduled in the app of the charger. Breezone switches it off as soon as it drives the charger; switching it on here leaves the charger to its app. An eco mode of its app may hold the charge back too: it is switched off in the app only.",
  "Automatisme supprimé": "Automation deleted",
  "Pendant les heures creuses du tarif, la borne charge (jusqu'à la puissance d'un profil, ou à son maximum) ; en heures pleines, elle ne charge pas.":
    "During the off-peak hours of the tariff, the charger charges (up to the power of a profile, or at its maximum); during the peak hours, it does not.",
  "Les jours bleus, la borne charge pendant les heures creuses (jusqu'à la puissance d'un profil, ou à son maximum). Les jours blancs et rouges, et en heures pleines, elle ne charge pas.":
    "On blue days, the charger charges during the off-peak hours (up to the power of a profile, or at its maximum). On white and red days, and during the peak hours, it does not.",
  "charge, jusqu'à": "charges, up to",
  "Maximum de la borne": "Charger's maximum",
  "Modbus TCP en local (port 502), à activer dans l'application Anker : appareil › réglages › « Three-Party Control Settings »":
    "Local Modbus TCP (port 502), to turn on in the Anker app: device › settings › “Three-Party Control Settings”",
  "prise : état, puissance, tension, intensité et énergie ; compteur : puissance (par phase en triphasé), énergie soutirée et injectée, second jeu de pinces s'il est utilisé":
    "plug: state, power, voltage, current and energy; meter: power (per phase in three phase), energy drawn and returned, second set of clamps if used",
  "marche et arrêt de la prise": "on and off of the plug",
  "Smart Plug Gen 2 et Smart Meter Gen 2 seulement. La SolarBank n'a pas d'accès local : elle passe par le cloud d'Anker.":
    "Smart Plug Gen 2 and Smart Meter Gen 2 only. The SolarBank has no local access: it goes through Anker's cloud.",
  "Protocole local du boîtier Wi-Fi intégré (Solarman, port 8899) : aucun compte Solarman ou Deye Cloud nécessaire":
    "Local protocol of the built-in Wi-Fi logger (Solarman, port 8899): no Solarman or Deye Cloud account needed",
  "puissance, tension, intensité, fréquence, température et production du micro-onduleur ; puissance et production de chaque entrée":
    "power, voltage, current, frequency, temperature and production of the micro-inverter; power and production of each input",
  "Le numéro de série du boîtier Wi-Fi est lu sur sa page web (identifiant admin). Si le boîtier ferme le port 8899, Breezone lit sa page web : puissance et production seulement, sans les panneaux. Le boîtier s'éteint la nuit avec les panneaux.":
    "The serial number of the Wi-Fi logger is read from its web page (user admin). If the logger closes port 8899, Breezone reads its web page: power and production only, without the panels. The logger turns off at night with the panels.",
  "Votre SolarBank : sa charge, ce qu'elle charge ou restitue, ce que donnent ses panneaux et ce qu'elle envoie à la maison, toutes les minutes. Anker ne lui donne pas d'accès local : elle passe par le cloud d'Anker, avec le compte de l'application. Les prises et le compteur Anker se lisent en local (module Anker SOLIX Modbus TCP).":
    "Your SolarBank: its charge, what it charges or gives back, what its panels give and what it sends to the home, every minute. Anker gives it no local access: it goes through Anker's cloud, with the account of the app. The Anker plugs and meter are read locally (Anker SOLIX Modbus TCP module).",
  "Conseil : créez un second compte Anker et partagez-lui le système depuis l'application (Membres) ; une connexion à votre compte principal pourrait déconnecter l'application.":
    "Tip: create a second Anker account and share the system with it from the app (Members); a login to your main account could log the app out.",
  "Si Anker demande un code de vérification, connectez-vous une fois à ce compte dans l'application Anker, puis réessayez ici.":
    "If Anker asks for a verification code, log in to this account once in the Anker app, then try again here.",
  "E-mail du compte Anker": "E-mail of the Anker account",
  "Pays du compte (FR par défaut)": "Country of the account (FR by default)",
  "Désactivé : le module Anker SOLIX (cloud) s'arrête, la SolarBank n'est plus lue.":
    "Off: the Anker SOLIX (cloud) module stops, the SolarBank is no longer read.",
  "{email} : {n} SolarBank": "{email}: {n} SolarBank",
  "Cloud d'Anker, par le compte lié : la SolarBank n'a pas d'accès local":
    "Anker's cloud, through the linked account: the SolarBank has no local access",
  "toutes les minutes": "every minute",
  "Service MyHoben, par l'identifiant du poêle (menu Wi-Fi) : le poêle n'a pas d'accès local":
    "MyHoben service, with the stove's identifier (Wi-Fi menu): the stove has no local access",
  "température de la pièce, consigne, état, puissance, température des fumées, défaut, mode et ventilation":
    "room temperature, setpoint, state, power, flue gas temperature, fault, mode and fan",
  "consigne, pour la durée réglée (comme la dérogation de l'application)":
    "setpoint, for the duration set (as the app's override)",
  "Poêles Hoben et Fondis Modbox Granulés. La marche et l'arrêt restent dans l'application MyHoben pour l'instant. Si MyHoben demande un code d'autorisation, saisissez-le dans les réglages du poêle.":
    "Hoben and Fondis Modbox Granulés stoves. Switching on and off stays in the MyHoben app for now. If MyHoben asks for an authorisation code, enter it in the stove's settings.",
  "charge de la batterie, puissance de charge ou de décharge, puissance des panneaux reliés et puissance envoyée à la maison":
    "battery charge, charging or discharging power, power of the panels connected and power sent to the home",
  "L'API est celle de l'application Anker, sans documentation d'Anker : elle peut changer sans prévenir. Le cloud met à jour une SolarBank 2 toutes les quelques minutes.":
    "The API is the one of the Anker app, not documented by Anker: it may change without notice. The cloud updates a SolarBank 2 every few minutes.",
  "toutes les 30 s, et dès que la passerelle signale un changement":
    "every 30 s, and as soon as the gateway tells of a change",
  "position des volets et stores, état et intensité des lumières":
    "position of the shutters and blinds, state and brightness of the lights",
  "ouverture, fermeture et arrêt des volets, marche, arrêt et intensité des lumières":
    "opening, closing and stopping of the shutters, on, off and brightness of the lights",
  "WebSocket local de la passerelle Tydom (adresse MAC et mot de passe de la passerelle) : le cloud Delta Dore ne sert qu'à donner ce mot de passe, s'il n'est pas saisi":
    "Local WebSocket of the Tydom gateway (MAC address and password of the gateway): the Delta Dore cloud only gives that password, when it is not typed",
  "Le mot de passe est celui de la passerelle, pas celui du compte Delta Dore. Il n'est souvent sur aucune étiquette : laissez-le vide et connectez le compte Delta Dore, qui le donne. Les autres appareils (alarme, chauffage, capteurs…) apparaissent dans le diagnostic du module, pour être pris en charge ensuite.":
    "The password is the gateway's, not the Delta Dore account's. It is often on no label: leave it empty and connect the Delta Dore account, which gives it. The other devices (alarm, heating, sensors…) show in the diagnostic of the module, to be supported next.",
  "Le compte de l'application Tydom, seulement pour le mot de passe de vos passerelles Tydom : Delta Dore le garde, il n'est sur aucune étiquette. Breezone le reçoit une fois, le garde chiffré, puis pilote les passerelles en local, sans le cloud.":
    "The account of the Tydom app, only for the password of your Tydom gateways: Delta Dore keeps it, it is on no label. Breezone gets it once, keeps it encrypted, then drives the gateways locally, without the cloud.",
  "Connectez ici le compte de l'application Tydom (e-mail et mot de passe).":
    "Connect here the account of the Tydom app (e-mail and password).",
  "Ajoutez ensuite la passerelle dans Modules (Delta Dore Tydom) avec son adresse IP et son adresse MAC, en laissant son mot de passe vide.":
    "Then add the gateway in Modules (Delta Dore Tydom) with its IP address and its MAC address, leaving its password empty.",
  "Une passerelle ajoutée au compte plus tard : utilisez « Tester » pour que Breezone apprenne son mot de passe.":
    "A gateway added to the account later: use « Test » so that Breezone learns its password.",
  "E-mail du compte Delta Dore": "E-mail of the Delta Dore account",
  "Désactivé : les passerelles déjà ajoutées gardent leur connexion locale tant que Breezone tourne ; au prochain démarrage, celles sans mot de passe saisi ne se connectent plus.":
    "Switched off: the gateways already added keep their local connection while Breezone runs; at the next start, those without a typed password no longer connect.",
  "{email} : {n} passerelle(s)": "{email}: {n} gateway(s)",
  "{email} : ajoutez la passerelle dans Modules par son adresse, mot de passe vide":
    "{email}: add the gateway in Modules by its address, password empty",
  Priorités: "Priorities",
  "Par ordre de priorité : le surplus solaire va d'abord au premier ; deux automatismes qui pilotent le même appareil en même temps, le plus haut l'emporte.":
    "In order of priority: the solar surplus goes to the first one first; when two automations drive the same device at the same time, the higher one wins.",
  Priorité: "Priority",
  "Peut piloter les mêmes appareils que {names} au même moment ({what}) : celui de plus haute priorité l'emporte.":
    "May drive the same devices as {names} at the same time ({what}): the one of higher priority wins.",
  "Laissé à un automatisme de plus haute priorité tant qu'il le tient sur le surplus solaire : {names}.":
    "Left to an automation of higher priority while it keeps it on the solar surplus: {names}.",
  "Déplacer « {name} »": "Move “{name}”",
  "Faites glisser pour ranger. Le surplus solaire va d'abord au premier ; quand deux automatismes pilotent le même appareil en même temps, le plus haut l'emporte.":
    "Drag to sort. The solar surplus goes to the first one first; when two automations drive the same device at the same time, the higher one wins.",
  "Tant qu'il fait moins de 15 °C dehors, la pièce chauffe à 21 °C quand le surplus suffit (si sa climatisation est en mode chaud), puis revient comme avant.":
    "While it is below 15 °C outside, the room heats to 21 °C when the surplus is enough (if its air conditioning is in heating), then goes back as it was.",
  "Tant qu'il fait plus de 25 °C dehors, la pièce se rafraîchit à 25 °C quand le surplus suffit (si sa climatisation est en mode froid), puis revient comme avant.":
    "While it is above 25 °C outside, the room cools to 25 °C when the surplus is enough (if its air conditioning is in cooling), then goes back as it was.",
  "Surplus solaire : chauffe-eau": "Solar surplus: water heater",
  "Tant qu'il fait jour, le chauffe-eau (ou une autre prise pilotée) se met en marche quand le surplus suffit à sa puissance, au moins 30 min ; la nuit, il est remis comme avant.":
    "While it is daytime, the water heater (or another relay) switches on when the surplus covers its power, for 30 min at least; at night, it is put back as it was.",
  "Chauffe-eau sur le surplus": "Water heater on the surplus",
  "ne suit plus le surplus (remis comme avant)":
    "no longer follows the surplus (put back as it was)",
  chauffer: "heat",
  rafraîchir: "cool",
  "Puissance estimée": "Estimated power",
  "En marche au moins": "On for at least",
  "Tolérance réseau": "Grid tolerance",
  "Suivre le surplus solaire": "Follow the solar surplus",
  "Puissance estimée d'une pièce": "Estimated power of a room",
  "Chaque pièce démarre quand le surplus suffit depuis 1 min et s'arrête quand il manque depuis 3 min, dans l'ordre des priorités des automatismes. Le mode de la climatisation (chaud ou froid) reste celui que vous avez choisi : une pièce ne chauffe que si son système est en mode chaud. Ensuite, elle revient comme avant, sauf si quelqu'un l'a changée entre-temps.":
    "Each room starts once the surplus has been enough for 1 min and stops once it has been short for 3 min, in the order of the priorities of the automations. The mode of the air conditioning (heating or cooling) stays the one you chose: a room heats only if its system heats. Then it goes back as it was, unless someone changed it in the meantime.",
  "Tant qu'il fait jour (ou nuit)": "While it is daytime (or night)",
  "Du lever au coucher du soleil": "From sunrise to sunset",
  "Du coucher au lever du soleil": "From sunset to sunrise",
  "jusqu'à {kw}": "up to {kw}",
  "dès {kw} de surplus": "from {kw} of surplus",
  "chauffe à {sp} °C": "heats to {sp} °C",
  "rafraîchit à {sp} °C": "cools to {sp} °C",
  "Sur le surplus solaire": "On the solar surplus",
  "Par ordre de priorité : le surplus va d'abord au premier.":
    "In order of priority: the surplus goes to the first one first.",
  "Chaque ligne ouvre son automatisme ; l'ordre se change avec « Priorités » dans Automatismes.":
    "Each line opens its automation; the order is changed with “Priorities” in Automations.",
  "Lumières d'une pièce": "Lights of a room",
  "Bouches de ventilation": "Ventilation valves",
  "Chiffres du solaire": "Solar figures",
  "Zones de climatisation": "Air conditioning zones",
  "Groupe de zones": "Group of zones",
  "Aucune scène sur plusieurs pièces.": "No scene over several rooms.",
  "WebServer Airzone (facultatif)": "Airzone WebServer (optional)",
  "Pas de climatisation Airzone": "No Airzone climate",
  "Airzone est une intégration parmi d'autres : connectez votre compte Airzone, ou recherchez son WebServer sur votre réseau, pour l'ajouter à votre maison.":
    "Airzone is one integration among others: connect your Airzone account, or look for its WebServer on your network, to add it to your home.",
  "Un administrateur doit d'abord ajouter le WebServer Airzone.":
    "An administrator must first add the Airzone WebServer.",
  "Le WebServer est retiré de cette maison : ses zones et leur historique sont supprimés. La maison, ses pièces et ses appareils restent. Le WebServer n'est pas modifié.":
    "The WebServer is removed from this home: its zones and their history are deleted. The home, its rooms and its devices stay. The WebServer is not changed.",
  "Réglages de « {name} »": "Settings of “{name}”",
  "sans WebServer Airzone": "without an Airzone WebServer",
  "API locale de la box (port 8443) : jeton créé dans l'application Energeasy Connect, ou une seule fois depuis le compte Somfy pour une TaHoma ; ensuite sans cloud":
    "Local API of the box (port 8443): token made in the Energeasy Connect app, or once from the Somfy account for a TaHoma; then no cloud",
  "toutes les 3 s, par les changements que la box signale":
    "every 3 s, through the changes the box reports",
  "position des volets, stores bannes, portails et portes de garage, marche et arrêt des lumières (et leur intensité) et des prises, appareils injoignables":
    "position of shutters, awnings, gates and garage doors, on and off of lights (and their brightness) and plugs, unreachable devices",
  "position et arrêt des volets, stores bannes, portails et portes de garage, marche, arrêt et intensité des lumières, marche et arrêt des prises":
    "position and stop of shutters, awnings, gates and garage doors, on, off and brightness of lights, on and off of plugs",
  "TaHoma, TaHoma Switch, Connexoon : activez le mode développeur de la box sur somfy.com, puis donnez l'e-mail et le mot de passe du compte Somfy ; Breezone crée le jeton local une fois. Energeasy Connect : le jeton se crée dans l'application, Réglages › Ma maison › Maintenance › la box › API locale (box V2, V3 et Rail DIN ; la première box n'en a pas). Les appareils RTS, qui ne disent pas leur position, et les scénarios restent dans l'application.":
    "TaHoma, TaHoma Switch, Connexoon: turn on the box's developer mode at somfy.com, then give the e-mail and password of the Somfy account; Breezone makes the local token once. Energeasy Connect: the token is made in the app, Settings › My home › Maintenance › the box › Local API (V2, V3 and DIN rail boxes; the first box has none). RTS devices, which do not tell their position, and scenarios stay in the app.",
  "partage des lumières, volets, énergie…":
    "sharing of lights, shutters, energy…",
  "Un autre serveur Breezone affichera les parties choisies, comme si elles étaient chez lui, et pourra les piloter si vous le permettez. Ce que ce serveur reçoit d'autres serveurs n'est pas partagé.":
    "Another Breezone server will show the chosen parts as if they were its own, and may drive them if you allow it. What this server receives from other servers is not shared.",
  "Parties partagées": "Shared parts",
  "Les autres serveurs Breezone qui voient une partie de celui-ci. Révoquer un partage coupe l'accès immédiatement.":
    "The other Breezone servers that see part of this one. Revoking a share cuts access immediately.",
  "Choisir ce qui s'affiche ici ({n}/{total} parties)":
    "Choose what shows here ({n}/{total} parts)",
  "Serveur « {name} »": "Server “{name}”",
  "Prises et autres appareils": "Plugs and other devices",
  "Linky et électricité": "Linky and electricity",
  "Relevés Linky": "Linky readings",
  "Prix de l'électricité des maisons partagées":
    "Price of the electricity of the homes shared",
  "Relevés et prix, sans appareil": "Readings and prices, no device",
  "Rien à partager sur ce serveur pour l'instant.":
    "Nothing to share on this server yet.",
  "Toutes les pièces": "All rooms",
  "Seulement certaines": "Only some",
  "Les parties choisies, limitées à ces pièces. Une pièce ajoutée plus tard n'est pas partagée tant que vous ne l'ajoutez pas ici.":
    "The chosen parts, limited to these rooms. A room added later is not shared until you add it here.",
  "Une partie partagée suit ce serveur : un appareil ajouté ici apparaît aussi là-bas.":
    "A shared part follows this server: a device added here also shows there.",
  "{parts} en pilotage": "{parts} with control",
  "{parts} en lecture seule": "{parts} read-only",
  rien: "nothing",
  "Affichage mis à jour": "Display updated",
  "Ce qui s'affiche ici · {name}": "What shows here · {name}",
  "Les parties que « {name} » partage avec ce serveur. Elles apparaissent dans le menu, les routines, les automatismes et l'application, comme celles de ce serveur.":
    "The parts “{name}” shares with this server. They show in the menu, the routines, the automations and the app, like this server's own.",
  "Parties reçues": "Parts received",
  "lecture seule": "read-only",
  "Pièces reçues": "Rooms received",
  "{node} · {room} (nouvelle)": "{node} · {room} (new)",
  "Ne pas afficher": "Do not show",
  "Ce que « {name} » ne partage pas n'apparaît pas ici ; ce serveur ne le partage pas non plus à d'autres.":
    "What “{name}” does not share does not show here; this server does not share it with others either.",
  PADS: "PADS",
  "Régler les pads": "Set the pads",
  Régler: "Set",
  "clic droit ou appui long pour le régler":
    "right-click or long press to set it",
  "Pad {n} de la platine {letter} : {routine}":
    "Pad {n} of deck {letter}: {routine}",
  "Un pad est un bouton : ce qu'il fait se règle ici, ou dans une automatisation qui l'écoute.":
    "A pad is a button: what it does is set here, or in an automation that listens to it.",
  "Couleur de la platine": "Colour of the deck",
  Aucune: "None",
  "+ Nouvelle routine": "+ New routine",
  "Aussi déclenché par ce pad :": "Also started by this pad:",
  "Autre chose : une automatisation « quand ce pad est appuyé »":
    "Something else: an automation “when this pad is pressed”",
  "Vider le pad": "Empty the pad",
  "Vider la playlist de la platine {letter} ?":
    "Empty the playlist of deck {letter}?",
  "Tous ses titres sont retirés, celui qui joue aussi. Les fichiers restent dans la bibliothèque.":
    "All its titles are removed, the one playing too. The files stay in the library.",
  "Lecture aléatoire": "Shuffle",
  "Lecture aléatoire sur {letter}": "Shuffle on {letter}",
  "Vider la playlist": "Empty the playlist",
  "Glissez des titres de la bibliothèque ici, ou déposez des fichiers audio ou vidéo sur la platine.":
    "Drag titles of the library here, or drop audio or video files on the deck.",
  "Retirer de la playlist": "Remove from the playlist",
  "Retirer « {title} » de la playlist": "Remove “{title}” from the playlist",
  "Ajouter à la playlist de {letter}": "Add to the playlist of {letter}",
  "Plus de choix": "More choices",
  "Jouer maintenant sur {letter}": "Play now on {letter}",
  "Jouer après le titre en cours sur {letter}":
    "Play after the current title on {letter}",
  "Tout ajouter": "Add all",
  Synchro: "Sync",
  "Synchro des lumières": "Lights in sync",
  "Un clic la donne à cette platine": "A click gives it to this deck",
  "Aucune lumière.": "No light.",
  "Lumières de « {title} »": "Lights of “{title}”",
  "Lumières de ce titre": "Lights of this track",
  Fixe: "Fixed",
  Respiration: "Breathing",
  Nuances: "Shades",
  "Au rythme": "With the music",
  Lent: "Slow",
  Moyen: "Medium",
  Rapide: "Fast",
  Vitesse: "Speed",
  "Au rythme : seulement la musique que Breezone sert (albums, fichiers déposés) ; une radio ou un favori respire.":
    "With the music: only the music Breezone serves (albums, dropped files); a radio or a favourite breathes.",
  "suite après {time}": "next after {time}",
  "suite à la fin du titre": "next at the end of the track",
  "suite à la main": "next by hand",
  Scénarios: "Scenarios",
  "Scénario · étape {n}/{total}": "Scenario · step {n}/{total}",
  "suite dans {time}": "next in {time}",
  "Étape précédente": "Previous step",
  "Étape suivante": "Next step",
  "Recommencer le scénario": "Start the scenario over",
  "Reprendre le scénario": "Resume the scenario",
  "Mettre le scénario en pause": "Pause the scenario",
  "Garder « {name} » sur ce pad": "Keep “{name}” on this pad",
  "Retirer « {name} » de ce pad": "Take “{name}” off this pad",
  Garder: "Keep",
  "Retirer de ce pad": "Take off this pad",
  "Volume des platines pendant l'étape (%)":
    "Volume of the decks during the step (%)",
  Inchangé: "Unchanged",
  Volume: "Volume",
  "Arrêter le scénario": "Stop the scenario",
  "Lancer « {name} »": "Run “{name}”",
  "Modifier « {name} »": "Edit “{name}”",
  "Enchaînez musiques, platines et lumières, et lancez le tout d'un geste ou d'un pad.":
    "Chain music, decks and lights, and start it all in one gesture or from a pad.",
  "Nouveau scénario": "New scenario",
  "Scénario enregistré": "Scenario saved",
  "Modifier le scénario": "Edit the scenario",
  "Chaque étape dit où et quoi jouer, avec quelles lumières, le fondu depuis l'étape d'avant et quand passer à la suite. Breezone le joue tout seul, page fermée.":
    "Each step tells where and what to play, with which lights, the fade from the step before and when to move on. Breezone plays it by itself, page closed.",
  "Soirée basque": "Basque evening",
  "Un autre scénario porte déjà ce nom.":
    "Another scenario already has this name.",
  "Rien à jouer": "Nothing to play",
  "Retirer l'étape": "Remove the step",
  "Ajouter une étape": "Add a step",
  "Les pads et automatisations qui le lancent ne feront plus rien.":
    "The pads and automations that run it will do nothing any more.",
  Platine: "Deck",
  "Platine A": "Deck A",
  "Platine B": "Deck B",
  "A + B · même musique": "A + B · same music",
  Favori: "Favourite",
  "Choisir un favori": "Choose a favourite",
  "Lumières de la platine": "Lights of the deck",
  "Fondu au départ": "Fade at the start",
  "Fondu depuis l'étape d'avant": "Fade from the step before",
  "Par défaut": "Default",
  "Les deux platines à plein volume": "Both decks at full volume",
  "Tout le son sur la platine de l'étape": "All the sound on the step's deck",
  Puis: "Then",
  "Passer à la suite": "Move on",
  "À la fin du titre": "At the end of the track",
  "Après une durée": "After a time",
  "À la main": "By hand",
  Minutes: "Minutes",
  Secondes: "Seconds",
  "Retirer « {title} »": "Remove “{title}”",
  "Tout l'album": "The whole album",
  "{n} étape": "{n} step",
  "{n} étapes": "{n} steps",
  "Quand on l'appuie : lancer une routine ou un scénario":
    "When pressed: run a routine or a scenario",
  "Chercher un scénario…": "Search a scenario…",
  Décalage: "Offset",
  "Décalage : si les lumières arrivent avant le son, poussez vers la droite.":
    "Offset: if the lights come before the sound, push to the right.",
  "Relier le pont pour le temps réel ›": "Link the bridge for real time ›",
  "Temps réel sur « {name} »": "Real time on « {name} »",
  "TEMPS RÉEL": "REAL TIME",
  "{n} lampe · temps réel": "{n} lamp · real time",
  "{n} lampes · temps réel": "{n} lamps · real time",
  "Zones de divertissement du pont (créées dans l'app Hue) :":
    "Entertainment areas of the bridge (made in the Hue app):",
  "Le temps réel (effet « Au rythme » de la page Ambiance) passe par le flux de divertissement : 25 changements par seconde. Il demande une clé que le pont ne donne qu'avec un appui sur son bouton.":
    "Real time (the « With the music » effect of the Ambience page) goes through the entertainment stream: 25 changes a second. It needs a key the bridge gives only when its button is pressed.",
  RELIÉ: "LINKED",
  "pas relié": "not linked",
  "PLATINE B": "DECK B",
  "PLATINE A": "DECK A",
  libre: "free",
  "Pendant le flux, les lampes d'une zone ne répondent plus aux autres ordres : elles reprennent quand la platine s'arrête.":
    "While streaming, the lamps of an area take no other command: they come back when the deck stops.",
  "Relier pour le temps réel": "Link for real time",
  "Le bouton du pont n'a pas été pressé à temps.":
    "The button of the bridge was not pressed in time.",
  "Pont relié pour le temps réel": "Bridge linked for real time",
  "Relier le pont pour le temps réel": "Link the bridge for real time",
  "Appuyez sur le gros bouton rond du pont Hue. Breezone attend {n} secondes.":
    "Press the big round button of the Hue bridge. Breezone waits {n} seconds.",
  "suite à {time} du titre": "next at {time} of the track",
  "Mêlée avec": "Mixed with",
  "Départ à": "Starts at",
  "Départ dans le titre (s)": "Start in the track (s)",
  "Vitesse du titre (%)": "Speed of the track (%)",
  "À un point du titre": "At a point of the track",
  "Point du titre (s)": "Point of the track (s)",
  déclenché: "triggered",
  "Rien de prévu.": "Nothing planned.",
  Semaine: "Week",
  "Ce qui est prévu et ce qui s'est déclenché, par type d'appareil":
    "What is planned and what was triggered, by device type",
  "à une heure ou au soleil": "at a time or with the sun",
  "prévu (soleil sur une façade)": "planned (sun on a façade)",
  "déclenché (événement)": "triggered (event)",
  minuterie: "timer",
  "programmation Airzone": "Airzone schedule",
  "Quand quelque chose se produit, Breezone agit tout seul : heure, soleil, surplus solaire, température… Une action peut lancer une scène.":
    "When something happens, Breezone acts on its own: time, sun, solar surplus, temperature… An action can start a scene.",
  "{days} au lever du soleil": "{days} at sunrise",
  "{days} au coucher du soleil": "{days} at sunset",
  "Lancer « {name} » plus tard": "Start “{name}” later",
  "Une seule fois. La scène est lue au moment où elle part : si vous la modifiez d'ici là, c'est la nouvelle version qui s'exécute.":
    "Once. The scene is read when it starts: if you change it in the meantime, the new version runs.",
  "ou à": "or at",
  "Automatisme « {name} » créé": "Automation “{name}” created",
  "Lancer à heure fixe": "Start at a set time",
  "« {name} » partira tout seul, chaque semaine.":
    "“{name}” will start on its own, every week.",
  "Heure fixe": "Set time",
  "Breezone crée un automatisme « {name} », rangé dans Programmations. Vous pourrez y ajouter une condition (ex. seulement s'il fait jour).":
    "Breezone creates an automation “{name}”, kept in Schedules. You can add a condition to it (e.g. only in daylight).",
  "Une scène ou une action, une seule fois, plus tard : sur n'importe quel appareil, pas seulement la climatisation.":
    "A scene or an action, once, later: on any device, not only the climate.",
  Programmées: "Planned",
  "Lancer plus tard": "Start later",
  "Une scène regroupe plusieurs actions. Lancez-la tout de suite, plus tard une seule fois (minuterie) ou à heure fixe (programmation).":
    "A scene groups several actions. Start it now, later just once (timer) or at a set time (schedule).",
  Poêles: "Stoves",
  Allumé: "On",
  Éteint: "Off",
  "La marche et l'arrêt se font dans l'application du fabricant.":
    "Switching it on and off is done in the maker's app.",
  "Chauffages d'un module": "Heaters of a module",
  Module: "Module",
  "{n} ans": "{n} years",
  "{n} mois": "{n} months",
  "{n} Mo": "{n} MB",
  "{period} (par défaut)": "{period} (default)",
  "Durée de conservation enregistrée": "Retention saved",
  "Combien de temps Breezone garde le détail des relevés et le journal. Au-delà, les courbes restent disponibles en moyennes par heure, puis par jour sans limite.":
    "How long Breezone keeps the detailed readings and the log. Beyond that, curves stay available as hourly averages, then daily ones with no limit.",
  "Détail des relevés": "Detailed readings",
  "Un point toutes les quelques minutes par appareil et par zone. Moyennes par heure gardées {period}.":
    "A point every few minutes per device and zone. Hourly averages kept {period}.",
  "Journal d'activité": "Activity log",
  "Base de données : {size}": "Database: {size}",
  " · dont {free} libérés, réutilisés par les prochains relevés":
    " · of which {free} freed, reused by the next readings",
  "Raccourcir l'historique ?": "Shorten the history?",
  "Ce qui est plus ancien sera supprimé dans l'heure. Les moyennes par jour sont gardées.":
    "Anything older will be deleted within the hour. Daily averages are kept.",
  vert: "green",
  cyan: "cyan",
  bleu: "blue",
  violet: "purple",
  rose: "pink",
  "{n} ms": "{n} ms",
  "{n} s": "{n} s",
  "{n} h": "{n} h",
  "blanc {k} K": "white {k} K",
  "puis s'éteindre": "then off",
  "puis comme avant": "then as before",
  "Autre couleur": "Other colour",
  inchangée: "unchanged",
  Durée: "Length",
  "Un moment": "A moment",
  "Autre…": "Other…",
  "Durée en secondes": "Length in seconds",
  s: "s",
  "Cette lumière met environ {d} à réagir : elle ne sait pas faire plus court. Les lumières Hue, elles, descendent à 50 ms.":
    "This light takes about {d} to react: it cannot do shorter. Hue lights go down to 50 ms.",
  "Revenir comme avant": "Back as before",
  "Ce certificat est valide : il n'y a rien à autoriser.":
    "This certificate is valid: there is nothing to allow.",
  "Certificat autorisé : ces commandes passent par un relais (sh et curl, sur macOS ou Linux) qui n'accepte que lui. S'il est renouvelé avec une autre clé, autorisez-le de nouveau.":
    "Certificate allowed: these commands go through a relay (sh and curl, on macOS or Linux) that accepts only this one. If it is renewed with another key, allow it again.",
  "Autorisez ce certificat seulement si vous savez pourquoi il n'est pas valide. Pour en être sûr, comparez l'empreinte avec celle affichée par votre navigateur sur cette adresse. L'assistant n'acceptera que sa clé ; rien d'autre ne change sur votre ordinateur.":
    "Allow this certificate only if you know why it is not valid. To be sure, compare the fingerprint with the one your browser shows at this address. The assistant will accept only its key; nothing else changes on your computer.",
  "Certificat refusé ? L'autoriser quand même":
    "Certificate refused? Allow it anyway",
  "« {name} » a changé de certificat": "“{name}” changed its certificate",
  "Le certificat de « {name} » n'est pas valide":
    "The certificate of “{name}” is not valid",
  "« {name} » ne répond pas": "“{name}” does not answer",
  "« {name} » a révoqué son partage": "“{name}” revoked its share",
  "Le partage de « {name} » a expiré": "The share of “{name}” expired",
  "Ses appareils ne sont plus mis à jour (dernière réponse {when}).":
    "Its devices are no longer updated (last answer {when}).",
  Examiner: "Review",
  "Prévenez un administrateur de ce serveur.":
    "Tell an administrator of this server.",
  "Réglages › Serveurs": "Settings › Servers",
  "Valable jusqu'au": "Valid until",
  "Ses appareils ne sont plus mis à jour. Ce serveur refuse de lui parler tant que vous n'avez pas examiné son certificat.":
    "Its devices are no longer updated. This server refuses to talk to it until you have reviewed its certificate.",
  "Le certificat de « {name} » n'est pas signé par une autorité reconnue : ce serveur n'accepte donc que celui que vous avez approuvé. Un renouvellement par une autorité (Let's Encrypt…) est accepté tout seul.":
    "The certificate of “{name}” is not signed by a recognised authority: this server only accepts the one you approved. A renewal by an authority (Let's Encrypt…) is accepted on its own.",
  "Accepté jusqu'ici": "Accepted so far",
  "aucun (vérification HTTPS habituelle)": "none (usual HTTPS checks)",
  "Présenté maintenant": "Presented now",
  "Si vous venez de régénérer le certificat de « {name} » (mise à jour du NAS, nouvelle installation), faites confiance au nouveau. Sinon, ne le faites pas : quelqu'un pourrait se faire passer pour « {name} ». Comparez l'empreinte avec celle que votre navigateur affiche sur l'adresse de « {name} ».":
    "If you have just regenerated the certificate of “{name}” (NAS update, new installation), trust the new one. Otherwise, do not: someone could pretend to be “{name}”. Compare the fingerprint with the one your browser shows on the address of “{name}”.",
  "Plus tard": "Later",
  "Faire confiance au nouveau": "Trust the new one",
  "Puissance moyenne de chaque ligne chaque semaine":
    "Mean power of each line every week",
  "Puissance moyenne de chaque ligne chaque jour":
    "Mean power of each line every day",
  "Puissance moyenne de chaque ligne toutes les 2 heures":
    "Mean power of each line every 2 hours",
  "Puissance de chaque ligne toutes les 15 minutes":
    "Power of each line every 15 minutes",
  "Semaine du {day}": "Week of {day}",
  "Consommation par ligne": "Consumption by line",
  "Ce jour a été relevé par Linky : il n'a que le total de la maison.":
    "This day was read by Linky: it only has the total of the home.",
  "Pas de mesure de consommation : donnez le rôle « Consommation » à une prise ou une pince qui mesure.":
    "No consumption measure: give the “Consumption” role to a plug or a clamp that measures.",
  Actuel: "Original",
  Classique: "Classic",
  Aurore: "Aurora",
  Graphite: "Graphite",
  "Le thème d'origine : Geist, accent cyan.":
    "The original theme: Geist, cyan accent.",
  "Bleu nuit et accent turquoise, titres très gras.":
    "Night blue and a teal accent, very bold headings.",
  "Le thème d'origine retouché : clair plus net, cyan plus lisible.":
    "The original theme refined: a crisper light mode, a more readable cyan.",
  "Chaleureux : sable, brun et terracotta.":
    "Warm: sand, brown and terracotta.",
  "Sobre : gris neutres et un seul accent bleu.":
    "Plain: neutral greys and a single blue accent.",
  Laiton: "Brass",
  Encre: "Ink",
  Marine: "Navy",
  Azur: "Azure",
  "Habillé : anthracite, pierre et laiton doré.":
    "Dressed up: charcoal, stone and golden brass.",
  "Papier ivoire et encre bleu nuit, titres à empattements.":
    "Ivory paper and night-blue ink, serif headings.",
  "Bleus marine francs et un azur vif.": "Frank navy blues and a bright azure.",
  "Méditerranée : sable et outremer, cobalt la nuit.":
    "Mediterranean: sand and ultramarine, cobalt at night.",
  Thème: "Theme",
  "Celui de l'interface web, gardé dans votre profil. L'application mobile a son propre réglage, sur le téléphone.":
    "The one of the web interface, kept in your profile. The mobile app has its own setting, on the phone.",
  Sombre: "Dark",
  Clair: "Light",
  "Le mode reste propre à ce navigateur.":
    "The mode stays specific to this browser.",
  "Quoi de neuf": "What's new",
  "Ajouter un premier appareil": "Add a first device",
  "Breezone cherche ce qui est branché sur votre réseau":
    "Breezone looks for what is plugged into your network",
  "Ranger les appareils par pièce": "Put the devices in rooms",
  "Chaque appareil dans sa pièce, pour les retrouver d'un coup d'œil":
    "Each device in its room, to find them at a glance",
  Ranger: "Arrange",
  "Créer une routine": "Create a routine",
  "Par exemple « Je pars » : tout éteindre et baisser le chauffage":
    "For example “I'm leaving”: switch everything off and lower the heating",
  "Créer une automatisation": "Create an automation",
  "Par exemple : allumer l'entrée au coucher du soleil":
    "For example: switch the hall on at sunset",
  "Installer l'appli sur votre téléphone": "Install the app on your phone",
  "Scannez le code pour vous connecter sans rien taper":
    "Scan the code to sign in without typing anything",
  "Afficher le code": "Show the code",
  "Inviter quelqu'un de la maison": "Invite someone of the home",
  "Chacun son compte et ses droits": "Each their own account and rights",
  Inviter: "Invite",
  "Premiers pas": "First steps",
  Masquer: "Hide",
  "{done} sur {total} · encore {n} étape": "{done} of {total} · {n} step left",
  "{done} sur {total} · encore {n} étapes":
    "{done} of {total} · {n} steps left",
  Voir: "See",
  "Breezone {version}": "Breezone {version}",
  "Les nouveautés depuis la version {version}.":
    "What is new since version {version}.",
  "Voici ce qui change avec cette version.":
    "Here is what changes with this version.",
  "Toutes les notes de version": "All the release notes",
  "C'est noté": "Got it",
  "Et {n} autre nouveauté": "And {n} more",
  "Et {n} autres nouveautés": "And {n} more",
  "Votre maison": "Your home",
  "Où est la maison ?": "Where is the home?",
  "Dire où est la maison": "Say where the home is",
  "Pour la météo, le soleil et la présence":
    "For the weather, the sun and presence",
  Placer: "Place it",
  "Adresse ou ville": "Address or city",
  "12 rue de la Gare, 74000 Annecy": "12 rue de la Gare, 74000 Annecy",
  "Adresse introuvable : placez la maison sur la carte.":
    "Address not found: place the home on the map.",
  Chercher: "Search",
  "Votre compte": "Your account",
  "Vous avez déjà une box domotique ?": "Do you already have a smart home hub?",
  "Breezone reprend ses pièces et ses appareils, sans rien y changer.":
    "Breezone copies its rooms and devices, and changes nothing on it.",
  "L'appli sur votre téléphone": "The app on your phone",
  "Les étapes passées restent dans « Premiers pas », sur la Vue d'ensemble.":
    "The steps you skipped stay in “First steps”, on the Overview.",
  "Ouvrir Breezone": "Open Breezone",
  "Passer cette étape": "Skip this step",
  "Aucun appareil trouvé sur ce réseau.": "No device found on this network.",
  "Ajouter un autre appareil": "Add another device",
  "À partir d'une sauvegarde complète (.tar)": "From a full backup (.tar)",
  "À partir de sa base de données": "From its database",
  "À partir d'une sauvegarde (.tar.gz)": "From a backup (.tar.gz)",
  "À partir de sa base de données (.db)": "From its database (.db)",
  "ou déposez ici le fichier .tar.gz ou .db":
    "or drop the .tar.gz or .db file here",
  "ou déposez ici le fichier .tar.gz téléchargé":
    "or drop the downloaded .tar.gz file here",
  "ou déposez ici le fichier .db téléchargé":
    "or drop the downloaded .db file here",
  "Sur la machine de Gladys, ouvrez un terminal et tapez la commande ci-dessous.":
    "On the machine that runs Gladys, open a terminal and type the command below.",
  "Récupérez le fichier gladys.tar.gz, créé dans votre dossier personnel.":
    "Get the file gladys.tar.gz, made in your home folder.",
  "Dans Jeedom : Réglages › Système › Sauvegardes.":
    "In Jeedom: Settings › System › Backups.",
  "« Lancer une sauvegarde », puis attendez la fin.":
    "“Start a backup”, then wait for it to end.",
  "Choisissez-la dans les sauvegardes disponibles, puis « Télécharger la sauvegarde ».":
    "Choose it among the available backups, then “Download backup”.",
  "À partir d'une sauvegarde (.zip)": "From a backup (.zip)",
  "ou déposez ici le fichier .zip": "or drop the .zip file here",
  "Sur la machine d'openHAB, ouvrez un terminal et tapez la commande ci-dessous.":
    "On the machine of openHAB, open a terminal and type the command below.",
  "Récupérez le fichier openhab.zip, créé dans votre dossier personnel.":
    "Get the openhab.zip file, made in your home folder.",
  "Une partie de cette maison est décrite dans des fichiers texte. Ce qu'ils contiennent n'est pas repris :":
    "Part of this home is described in text files. What they hold is not taken over:",
  "Dans Domoticz : Configuration › Paramètres › Sauvegarde/restauration.":
    "In Domoticz: Setup › Settings › Backup/Restore.",
  "« Sauvegarder la base de données ».": "“Backup Database”.",
  "Ses appareils sont gardés, sans pièce.":
    "Its devices are kept, without a room.",
  "Tous les appareils ont une pièce.": "Every device has a room.",
  "Créer le compte administrateur": "Create the administrator account",
  "À ranger · {n}": "To place · {n}",
  "Rangés · {n}": "Placed · {n}",
  "Accepter la pièce proposée": "Accept the suggested room",
  "Accepter les {n} pièces proposées": "Accept the {n} suggested rooms",
  "Tout sélectionner : {name}": "Select all: {name}",
  "Mettre « {name} » dans « {room} »": "Put “{name}” in “{room}”",
  "Mettre dans…": "Put in…",
  Renommer: "Rename",
  "Changer l'icône": "Change the icon",
  "Adresse publique (facultatif)": "Public address (optional)",
  "Sans elle, l'appli ne marche qu'à la maison.":
    "Without it, the app only works at home.",
  "Installez l'appli, puis scannez le code avec l'appareil photo du téléphone.":
    "Install the app, then scan the code with the phone's camera.",
  "Vos appareils": "Your devices",
  "Vos pièces": "Your rooms",
  "Votre téléphone": "Your phone",
  "C'est prêt": "All set",
  "Recherche sur votre réseau…": "Searching your network…",
  "Chercher à nouveau": "Search again",
  "Étape {n} sur {total}": "Step {n} of {total}",
  "Terminer plus tard": "Finish later",
  Continuer: "Continue",
  "Recherche terminée · {n} trouvé": "Search done · {n} found",
  "Recherche terminée · {n} trouvés": "Search done · {n} found",
  "rien par la famille ni la pièce": "nothing from the family or the room",
  "Lecture seule par la famille ou la pièce":
    "Read only from the family or the room",
  "Pilotage par la famille ou la pièce": "Control from the family or the room",
  "reçue d'un autre serveur": "received from another server",
  "ce serveur": "this server",
  "Toute l'installation {name}": "The whole {name} installation",
  "Sur mesure": "Custom",
  "Aucun appareil dans cette installation.": "No device in this installation.",
  "Par famille": "By family",
  "ce que {name} partage avec ce serveur":
    "what {name} shares with this server",
  "{n} · avec le pilotage : programmations Airzone, noms et groupes des zones":
    "{n} · with control: Airzone schedules, zone names and groups",
  "non partagé par {name}": "not shared by {name}",
  "le plus large l'emporte sur la famille": "the broadest wins over the family",
  "{n}, zones comprises": "{n}, zones included",
  "Comme la famille": "Like the family",
  Masqué: "Hidden",
  "Peut aussi": "Can also",
  "Créer et modifier les routines et les automatisations":
    "Create and change routines and automations",
  "Seulement avec les appareils de {name} que ce compte pilote.":
    "Only with the devices of {name} this account controls.",
  "Le plus large l'emporte : « Lumières en pilotage » et « Salon en lecture seule » laissent piloter les lumières du salon. Un réglage appareil par appareil décide pour cet appareil, et peut le masquer. Les noms, les pièces et les réglages des appareils restent aux administrateurs.":
    "The broadest wins: “Lights with control” and “Living room read only” let the living room lights be controlled. A device-by-device setting decides for that device, and can hide it. Device names, rooms and settings stay with administrators.",
  "rien d'ouvert": "nothing open",
  "tout en {level}": "everything {level}",
  "{names} en administration": "{names} as administrator",
  "{names} en pilotage": "{names} with control",
  "{names} en lecture": "{names} read only",
  "Rien d'ouvert": "Nothing open",
  "{n} masqué": "{n} hidden",
  "{n} masqués": "{n} hidden",
  "Les administrateurs voient et pilotent tout, et configurent le serveur. Un utilisateur ne voit, dans le web et l'application, que ce que vous lui ouvrez, installation par installation : tout, par famille, par pièce ou appareil par appareil (zones de climatisation comprises), en lecture seule ou avec le pilotage.":
    "Administrators see and control everything, and configure the server. A user sees, on the web and in the app, only what you open to them, installation by installation: everything, by family, by room or device by device (climate zones included), read only or with control.",
  "Ce que {name} voit dans le web et l'application, et ce qu'il ou elle peut piloter, installation par installation. Le plus large l'emporte. Le changement s'applique aussitôt sur ses appareils.":
    "What {name} sees on the web and in the app, and what they can control, installation by installation. The broadest wins. The change applies at once on their devices.",
  "Broker MQTT de Breezone": "Breezone's MQTT broker",
  "Donnez à vos appareils cette adresse, cet utilisateur et ce mot de passe :":
    "Give your devices this address, user and password:",
  "Le broker ne tourne pas : le port est peut-être déjà pris.":
    "The broker isn't running: the port may already be taken.",
  "Arrêter le broker": "Stop the broker",
  "Pas de broker MQTT chez vous ? Breezone peut en faire tourner un, protégé par un mot de passe.":
    "No MQTT broker at home? Breezone can run one, protected by a password.",
  "Activer le broker de Breezone": "Turn on Breezone's broker",
  "Broker MQTT du réseau local, ou celui de Breezone : les appareils s'annoncent eux-mêmes (découverte MQTT standard)":
    "MQTT broker of the local network, or Breezone's own: the devices announce themselves (standard MQTT discovery)",
  "prises, lumières, volets, thermostats, ventilateurs, serrures, capteurs et télécommandes annoncés sur le broker":
    "plugs, lights, shutters, thermostats, fans, locks, sensors and remotes announced on the broker",
  "marche et arrêt, intensité et couleur, position des volets, consigne et mode, vitesse des ventilateurs, verrouillage":
    "on and off, brightness and colour, shutter position, setpoint and mode, fan speed, locking",
  "Les appareils Zigbee2MQTT, ESPHome, Tasmota et Shelly sont laissés à leur propre module, sauf si la case du module MQTT est cochée.":
    "Zigbee2MQTT, ESPHome, Tasmota and Shelly devices are left to their own module, unless the MQTT module's box is ticked.",
  "Cloud de Tuya pour la liste et les clés (projet gratuit de platform.tuya.com lié au compte Smart Life ou Tuya), puis le réseau local pour chaque appareil qui s'y annonce":
    "Tuya's cloud for the list and the keys (a free project of platform.tuya.com linked to the Smart Life or Tuya account), then the local network for each device that announces itself there",
  "en direct sur le réseau local, toutes les minutes par le cloud":
    "live on the local network, every minute through the cloud",
  "Service en ligne Electricity Maps, avec votre clé d'API personnelle (gratuite)":
    "Electricity Maps online service, with your personal API key (free)",
  "toutes les 15 min": "every 15 min",
  "intensité carbone de l'électricité du réseau, part bas carbone et part renouvelable":
    "carbon intensity of the grid's electricity, low-carbon share and renewable share",
  "Sur electricitymaps.com, créez un compte gratuit et copiez votre clé d'API. Laissez la zone vide pour celle de la maison, ou donnez-la (FR, BE, DE…). Les mesures servent dans les automatismes : lancer un appareil quand le réseau est peu carboné.":
    "On electricitymaps.com, create a free account and copy your API key. Leave the zone empty for the home's, or give it (FR, BE, DE…). The measures serve in the automations: start an appliance when the grid is low-carbon.",
  "Interface locale de la FRITZ!Box, avec un utilisateur de la box qui a le droit Smart Home":
    "Local interface of the FRITZ!Box, with a user of the box that has the Smart Home right",
  "prises FRITZ!DECT avec leur puissance et leur consommation, têtes thermostatiques, volets, ampoules, contacts de porte et de fenêtre, température et humidité":
    "FRITZ!DECT plugs with their power and consumption, radiator thermostats, blinds, bulbs, door and window contacts, temperature and humidity",
  "marche et arrêt des prises, consigne et arrêt des thermostats, position des volets, ampoules (intensité, blanc, couleur)":
    "on and off of the plugs, setpoint and off of the thermostats, position of the blinds, bulbs (brightness, white, colour)",
  "Dans la FRITZ!Box (Système › Utilisateurs FRITZ!Box), donnez à un utilisateur le droit « Smart Home » et utilisez son nom et son mot de passe. Les groupes et les modèles de la box ne sont pas repris : chaque appareil apparaît seul.":
    "In the FRITZ!Box (System › FRITZ!Box Users), give a user the « Smart Home » right and use its name and password. The groups and templates of the box are not taken: each device shows on its own.",
  "Réseau local : ping de l'adresse de l'appareil, sans compte et sans rien y installer":
    "Local network: a ping of the device's address, no account and nothing to install on it",
  "présence sur le réseau, temps de réponse si demandé":
    "presence on the network, response time if asked",
  "Réservez l'adresse de l'appareil dans la box, sinon elle peut changer. Sur un iPhone, réglez « Adresse Wi-Fi privée » sur « Fixe » pour votre réseau. Un téléphone en veille ne répond pas toujours : il n'est dit absent qu'après quelques minutes de silence. La présence sert dans les automatismes : partir, rentrer, prévenir si un NAS ne répond plus.":
    "Reserve the device's address in the router, or it may change. On an iPhone, set “Private Wi-Fi Address” to “Fixed” for your network. A phone asleep does not always answer: it is said to be away only after a few minutes of silence. Presence is used in the automations: leaving, coming home, telling when a NAS no longer answers.",
  "Internet, sans compte : ping de Cloudflare et de Google, débit mesuré avec les serveurs de Cloudflare":
    "Internet, no account: a ping of Cloudflare and Google, speed measured with Cloudflare's servers",
  "toutes les 30 s ; le débit à la demande ou toutes les heures choisies":
    "every 30 s; the speed on demand or every few hours, as chosen",
  "connexion disponible ou coupée, temps de réponse, débit descendant et montant":
    "connection up or down, response time, download and upload speed",
  "mesurer le débit maintenant": "measure the speed now",
  "Une mesure de débit occupe la connexion une dizaine de secondes et transfère jusqu'à 250 Mo dans chaque sens : évitez de la répéter sur un forfait 4G ou 5G limité. Ces services voient l'adresse internet de la maison, comme tout site visité.":
    "Measuring the speed keeps the connection busy for about ten seconds and moves up to 250 MB each way: do not repeat it on a limited 4G or 5G plan. These services see the Internet address of the home, as any site visited does.",
  "Serveur NUT du réseau local (un NAS, un Raspberry Pi), sans compte ; un utilisateur du serveur pour les commandes":
    "NUT server of the local network (a NAS, a Raspberry Pi), no account; a user of the server for the commands",
  "charge de la batterie, autonomie, charge de sortie, puissance fournie, coupure de courant (sur batterie) et batterie à remplacer":
    "battery charge, runtime, output load, power supplied, power cut (on battery) and battery to replace",
  "couper le bip, tester la batterie, prises pilotables de l'onduleur (avec un utilisateur)":
    "mute the beeper, test the battery, switchable outlets of the UPS (with a user)",
  "Activez le serveur réseau NUT de l'appareil où l'onduleur est branché et autorisez l'adresse de Breezone. La lecture ne demande pas d'utilisateur ; pour les commandes, donnez un utilisateur qui a le droit instcmds. La coupure de courant sert dans les automatismes : prévenir, éteindre des appareils.":
    "Switch on the network NUT server of the device the UPS is plugged into and allow Breezone's address. Reading needs no user; for the commands, give a user with the instcmds right. The power cut serves in the automations: warn, switch devices off.",
  "Lien « Companion » de l'Apple TV (celui de la télécommande de l'iPhone), sur le réseau local : appairée avec le code à 4 chiffres qu'elle affiche, sans compte Apple":
    "The Apple TV's « Companion » link (the one of the iPhone's remote), on the local network: paired with the 4-digit code it shows, no Apple account",
  "allumée ou en veille, volume (téléviseur ou ampli en HDMI-CEC), applications installées":
    "awake or asleep, volume (TV or receiver over HDMI-CEC), installed apps",
  "allumage et mise en veille, volume, application à ouvrir, touches de la télécommande":
    "wake and sleep, volume, app to open, keys of the remote",
  "Lancez la recherche réseau : l'Apple TV affiche un code à saisir. Si elle n'est pas proposée, autorisez l'accès à tout le monde sur le réseau (Réglages › AirPlay et HomeKit). Ce qui est en cours de lecture n'est pas encore lu.":
    "Run the network search: the Apple TV shows a code to type. If it is not offered, allow access to everyone on the network (Settings › AirPlay and HomeKit). What is playing is not read yet.",
  "Votre compte eWeLink pour la liste et les clés (application gratuite de dev.ewelink.cc), puis le réseau local pour chaque appareil qui s'y annonce":
    "Your eWeLink account for the list and the keys (a free application of dev.ewelink.cc), then the local network for each device that announces itself there",
  "relais, prises et interrupteurs (chaque voie) avec leur puissance, variateur D1, capteur d'ouverture DW2, température et humidité des TH":
    "relays, plugs and switches (each channel) with their power, D1 dimmer, DW2 door sensor, temperature and humidity of the TH",
  "marche et arrêt de chaque voie, intensité du variateur":
    "on and off of each channel, brightness of the dimmer",
  "Sur dev.ewelink.cc : connectez-vous avec votre compte eWeLink, créez une application (gratuite) et notez son App ID et son App Secret. Breezone se connecte avec l'e-mail et le mot de passe du compte pour connaître les appareils et leurs clés, puis pilote directement ceux qu'il entend sur le réseau local : le conteneur doit être sur le réseau de l'hôte.":
    "On dev.ewelink.cc: log in with your eWeLink account, create an application (free) and note its App ID and App Secret. Breezone logs in with the account's e-mail address and password to know the devices and their keys, then drives directly those it hears on the local network: the container must be on the host's network.",
  "prises et multiprises avec leur puissance, lumières, volets, thermostats, climatiseurs, ventilateurs et capteurs":
    "plugs and power strips with their power, lights, shutters, thermostats, air conditioners, fans and sensors",
  "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, consigne et mode, vitesse des ventilateurs":
    "on and off, brightness, white and colour, shutter position and stop, setpoint and mode, fan speed",
  "Sur platform.tuya.com : créez un projet cloud (Smart Home, même centre de données que votre compte), notez l'Access ID et l'Access Secret, puis liez le compte de l'application (Devices › Link App Account) et copiez son UID. Les codes qu'un appareil envoie sans correspondance dans Breezone apparaissent dans le diagnostic du module.":
    "On platform.tuya.com: create a cloud project (Smart Home, same data center as your account), note the Access ID and Access Secret, then link the app account (Devices › Link App Account) and copy its UID. The codes a device sends that Breezone has no match for show in the module's diagnostic.",
  "Z-Wave (alpha)": "Z-Wave (alpha)",
  "Z-Wave est actif. Ajoutez vos appareils depuis la passerelle Z-Wave du module MQTT (onglet Réseau).":
    "Z-Wave is on. Add your devices from the Z-Wave gateway of the MQTT module (Network tab).",
  "Démarrage du contrôleur Z-Wave…": "Starting the Z-Wave controller…",
  "Breezone pilote une clé ou un contrôleur Z-Wave par son broker MQTT. Donnez son adresse sur le réseau (tcp://adresse:port) ou, pour une clé USB confiée au conteneur radio, son chemin (/dev/…).":
    "Breezone drives a Z-Wave stick or controller through its MQTT broker. Give its address on the network (tcp://address:port) or, for a USB stick given to the radio container, its path (/dev/…).",
  "Contrôleur Z-Wave": "Z-Wave controller",
  "Activer Z-Wave": "Turn Z-Wave on",
  "Ajouter un appareil Z-Wave": "Add a Z-Wave device",
  "En attente de l'appareil : appuyez sur son bouton d'inclusion (souvent trois appuis rapides, voir sa notice). Breezone écoute pendant une minute.":
    "Waiting for the device: press its inclusion button (often three quick presses, see its manual). Breezone listens for a minute.",
  "Pour un appareil sécurisé (S2), donnez son code PIN : les 5 chiffres soulignés sur son étiquette. Pour SmartStart, le texte de son QR code (90…) : il s'ajoutera seul une fois branché. Sinon, laissez vide.":
    "For a secure device (S2), give its PIN: the 5 underlined digits on its label. For SmartStart, the text of its QR code (90…): it will add itself once powered. Otherwise, leave empty.",
  "Cet appareil demande son code PIN (5 chiffres sur son étiquette) : réessayez avec.":
    "This device asks for its PIN (5 digits on its label): try again with it.",
  "L'appareil n'a pas été ajouté. Rapprochez-le du contrôleur et réessayez ; un appareil qui appartenait à un autre réseau doit d'abord en être retiré.":
    "The device was not added. Bring it closer to the controller and try again; a device that belonged to another network must first be removed from it.",
  "Retirer « {name} » de Z-Wave ?": "Remove “{name}” from Z-Wave?",
  "Breezone lance le retrait : appuyez sur le bouton d'inclusion de l'appareil dans la minute.":
    "Breezone starts the removal: press the device's inclusion button within a minute.",
  "L'appareil ne répond plus : le contrôleur l'oublie directement.":
    "The device no longer answers: the controller forgets it straight away.",
  "Retirer de Z-Wave": "Remove from Z-Wave",
  Téléviseurs: "TVs",
  Télécommande: "Remote",
  "en veille": "in standby",
  Vol: "Vol",
  Ch: "Ch",
  "API locale du téléviseur (port 3001) : ajouté en l'acceptant sur son écran, sans compte LG":
    "Local API of the TV (port 3001): added by accepting it on its screen, no LG account",
  "allumé ou en veille, volume, son coupé, entrée, application, chaîne, listes des entrées et des applications":
    "on or in standby, volume, mute, input, app, channel, lists of inputs and apps",
  "extinction, volume, son coupé, entrée, application à lancer, touches de la télécommande":
    "power off, volume, mute, input, app to launch, remote keys",
  "Le téléviseur éteint ne répond plus : il apparaît en veille, et Breezone le rallume par le réseau (Wake-on-LAN). Activez « LG Connect Apps » et « Allumer via le Wi-Fi » (ou « Mobile TV On ») dans les réglages réseau du téléviseur.":
    "A TV switched off no longer answers: it shows in standby, and Breezone turns it back on over the network (Wake-on-LAN). Turn on “LG Connect Apps” and “Turn on via Wi-Fi” (or “Mobile TV On”) in the TV's network settings.",
  "API locale du téléviseur (ports 8001, 8002 et 9197) : ajouté en l'autorisant sur son écran, sans compte Samsung":
    "Local API of the TV (ports 8001, 8002 and 9197): added by allowing it on its screen, no Samsung account",
  "allumé ou en veille, volume, son coupé, application en cours, liste des applications":
    "on or in standby, volume, mute, running app, list of apps",
  "extinction, volume, son coupé, entrée HDMI, application à lancer, touches de la télécommande":
    "power off, volume, mute, HDMI input, app to launch, remote keys",
  "Le téléviseur ne dit pas quelle entrée il affiche. Breezone le rallume par le réseau (Wake-on-LAN) : activez « Allumer avec le mobile » dans ses réglages réseau. Si la demande d'autorisation n'apparaît pas ou revient à chaque fois : Réglages › Général › Gestionnaire de périphériques externes › Gestionnaire de connexion des périphériques, « Notification d'accès » sur « Première fois seulement ».":
    "The TV does not say which input it shows. Breezone turns it back on over the network (Wake-on-LAN): turn on “Power On with Mobile” in its network settings. If the permission prompt does not show or comes back each time: Settings › General › External Device Manager › Device Connection Manager, “Access Notification” on “First Time Only”.",
  "Cliquez sur « Ajouter », puis acceptez Breezone sur l'écran du téléviseur avec sa télécommande, dans les 30 secondes.":
    "Click “Add”, then accept Breezone on the TV screen with its remote, within 30 seconds.",
  "API JSON locale du contrôleur WLED : sans compte ni mot de passe":
    "Local JSON API of the WLED controller: no account, no password",
  "marche et arrêt, intensité, couleur et blanc du ruban et de chaque segment, effet, palette et préréglage en cours":
    "on and off, brightness, color and white of the strip and of each segment, current effect, palette and preset",
  "marche et arrêt, intensité, couleur, blanc, effet, palette et préréglage":
    "on and off, brightness, color, white, effect, palette and preset",
  "Avec plusieurs segments, chacun devient une lumière. Les effets, palettes et préréglages se créent dans l'interface de WLED.":
    "With several segments, each becomes a light. Effects, palettes and presets are made in WLED's own interface.",
  "UDP local chiffré, sans compte Broadlink : trouvé par la recherche réseau":
    "Local encrypted UDP, no Broadlink account: found by the network search",
  "marche et arrêt des prises et multiprises, puissance (SP2, SP3S, SP4), température et humidité (A1, RM pro, RM4 avec son câble)":
    "on and off of plugs and power strips, power (SP2, SP3S, SP4), temperature and humidity (A1, RM pro, RM4 with its cable)",
  "marche et arrêt, codes infrarouges et radio des télécommandes RM":
    "on and off, infrared and radio codes of the RM remotes",
  "Les codes s'apprennent ici, rangés par appareil (téléviseur, ventilateur…) : infrarouge sur tous les RM, radio aussi sur les RM pro et RM4 pro. Ceux appris ailleurs s'importent (fichier JSON, codes en base64). Un appareil verrouillé dans l'application Broadlink refuse Breezone : désactivez « Verrouiller l'appareil ».":
    "Codes are learned here, sorted by device (TV, fan…): infrared on every RM, radio too on the RM pro and RM4 pro. Those learned elsewhere can be imported (JSON file, base64 codes). A device locked in the Broadlink app refuses Breezone: turn off “Lock device”.",
  "Prises : chiffres du jour": "Plugs: the day's figures",
  "Prises d'une pièce": "Plugs of a room",
  "Boutons sans fil": "Wireless buttons",
  "Télécommandes à codes": "Code remotes",
  "Ne mesure pas la consommation": "Does not measure its consumption",
  "Voir dans Énergie": "See in Energy",
  "{n} allumée sur {total} · {power}": "{n} on out of {total} · {power}",
  "{n} allumées sur {total} · {power}": "{n} on out of {total} · {power}",
  "{n} allumée sur {total}": "{n} on out of {total}",
  "{n} allumées sur {total}": "{n} on out of {total}",
  "Pas encore de mesure aujourd'hui": "No reading yet today",
  "Allumer {name}": "Switch on {name}",
  "Éteindre {name}": "Switch off {name}",
  "S'allume à {time}": "Switches on at {time}",
  "S'éteint à {time}": "Switches off at {time}",
  Minuterie: "Timer",
  "Allumer {time}": "On for {time}",
  "Éteindre dans…": "Switch off in…",
  "Réglages de la prise": "Plug settings",
  "Ce qui est branché et comment la prise se comporte":
    "What is plugged in and how the plug behaves",
  "Ce qui est branché": "What is plugged in",
  "L'icône suit ce choix. Une prise « Lampe » apparaît aussi dans Lumières.":
    "The icon follows this choice. A “Lamp” plug also shows in Lights.",
  "Nom de sa consommation dans « En ce moment » et « Où va l'énergie » ; vide : le nom de la prise":
    "Name of its consumption in “Right now” and “Where the energy goes”; empty: the plug's name",
  "Rangement sur cette page et dans la vue d'ensemble":
    "Where it sits on this page and in the overview",
  "Arrêt de sécurité": "Safety stop",
  "Éteinte après ce temps allumée sans interruption":
    "Switched off after being on this long without a break",
  Jamais: "Never",
  "Ne pas éteindre": "Keep on",
  "Ignorée par « Tout éteindre », les scènes et les automatismes ; l'éteindre à la main demande une confirmation":
    "Skipped by “Turn all off”, scenes and automations; switching it off by hand asks first",
  "Favori sur l'accueil": "Favourite on the home",
  "Un bouton marche / arrêt sur la vue d'ensemble et dans l'app":
    "An on / off switch on the overview and in the app",
  "Programmations et automatismes": "Schedules and automations",
  "Ceux qui touchent une prise se gèrent dans Programmations et Routines":
    "Those that touch a plug are managed in Schedules and Routines",
  Lampe: "Lamp",
  Ventilateur: "Fan",
  Électroménager: "Appliance",
  "Box, TV": "Router, TV",
  Pompe: "Pump",
  "Éteindre « {name} » ?": "Switch off “{name}”?",
  "Cette prise est réglée pour ne pas être éteinte (une box, un congélateur…).":
    "This plug is set to stay on (a router, a freezer…).",
  "Aussi dans Lumières": "Also in Lights",
  "Arrêt après {time}": "Off after {time}",
  "Aucune prise ne mesure sa consommation": "No plug measures its consumption",
  "Plus gros poste": "Biggest consumer",
  "Tout éteindre dans la pièce": "Turn all off in the room",
  "appui simple": "single press",
  Boutons: "Buttons",
  "Télécommandes et interrupteurs sans fil · un appui déclenche un automatisme":
    "Wireless remotes and switches · a press runs an automation",
  "Nouvel automatisme sur un bouton": "New automation on a button",
  "Pile {n} %": "Battery {n} %",
  "Dernier appui : {what} · {when}": "Last press: {what} · {when}",
  "Pas encore d'appui": "No press yet",
  "État inconnu": "State unknown",
  "Codes infrarouges et radio envoyés par Breezone · un appui envoie le code ; les codes se gèrent dans Réglages › Modules":
    "Infrared and radio codes sent by Breezone · a press sends the code; codes are managed in Settings › Modules",
  "Aucune prise ni télécommande": "No plug or remote",
  "Ajoutez vos prises, boutons et télécommandes dans Réglages › Modules : la recherche réseau trouve la plupart d'entre eux.":
    "Add your plugs, buttons and remotes in Settings › Modules: the network search finds most of them.",
  Prises: "Plugs",
  Type: "Type",
  "mesurés par {n} prise": "measured by {n} plug",
  "mesurés par {n} prises": "measured by {n} plugs",
  "{n} bouton": "{n} button",
  "{n} prise ou relais": "{n} plug or relay",
  "{n} prises et relais": "{n} plugs and relays",
  "{n} télécommande": "{n} remote",
  "{n} télécommandes": "{n} remotes",
  "Météo (Open-Meteo)": "Weather (Open-Meteo)",
  "Données météo : {source}": "Weather data: {source}",
  "Source principale": "Main source",
  "En relève (quand la principale ne répond pas)":
    "Backup (when the main one does not answer)",
  "Une seule source principale : en choisir une autre fait passer celle-ci en relève. Les sources en relève ne sont interrogées que si la principale ne répond pas.":
    "One main source: choosing another one makes this one a backup. The backups are only asked when the main one does not answer.",
  "Les prévisions d'OpenWeather pour le monde entier, comme source principale ou en relève. Seules les coordonnées de la ville sont envoyées.":
    "The forecast of OpenWeather, worldwide, as the main source or a backup. Only the coordinates of the city are sent.",
  "Créez un compte gratuit sur openweathermap.org.":
    "Create a free account on openweathermap.org.",
  "Dans « My API keys », copiez la clé ici. Une clé neuve peut mettre jusqu'à deux heures à s'activer.":
    "In “My API keys”, copy the key here. A new key may take up to two hours to work.",
  "Sans abonnement à One Call 3.0, Breezone lit les API gratuites (prévisions par tranches de 3 heures).":
    "Without a One Call 3.0 subscription, Breezone reads the free APIs (forecast in 3-hour steps).",
  "Désactivé : la météo vient des autres sources.":
    "Off: the weather comes from the other sources.",
  "Le compte de l'application Meross, seulement pour la clé de vos prises, lumières, volets et portes de garage Meross, et le nom que vous leur avez donné. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud.":
    "The account of the Meross app, only for the key of your Meross plugs, lights, shutters and garage doors, and the names you gave them. Breezone does not keep the password, then drives the devices locally, without the cloud.",
  "Connectez ici le compte de l'application Meross (e-mail et mot de passe).":
    "Connect the account of the Meross app here (e-mail and password).",
  "Si Meross demande un code de validation en deux étapes, saisissez celui de votre application d'authentification puis connectez à nouveau.":
    "If Meross asks for a two-step verification code, enter the one from your authenticator app and connect again.",
  "Ajoutez ensuite les appareils dans Modules (Meross) : la recherche sur le réseau les trouve.":
    "Then add the devices in Modules (Meross): the network search finds them.",
  "E-mail du compte Meross": "E-mail of the Meross account",
  "Code de validation (s'il est demandé)": "Verification code (if asked)",
  "Désactivé : les appareils gardent la clé déjà apprise ; un appareil ajouté ensuite demande la sienne.":
    "Off: the devices keep the key already learnt; a device added later asks for its own.",
  "HTTP local des appareils Meross, avec la clé du compte Meross ou saisie ici : le cloud ne sert qu'à donner cette clé":
    "Local HTTP of the Meross devices, with the key of the Meross account or entered here: the cloud only gives this key",
  "marche et arrêt de chaque prise, puissance, tension et intensité des prises qui les mesurent, état, intensité, blanc et couleur des lumières, position des volets, porte de garage ouverte ou fermée":
    "on and off of each outlet, power, voltage and current of the plugs that measure them, state, brightness, white and colour of the lights, position of the shutters, garage door open or closed",
  "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, ouverture et fermeture de la porte de garage":
    "on and off, brightness, white and colour, position and stop of the shutters, opening and closing of the garage door",
  "Prises, multiprises, interrupteurs, ampoules, volets roulants et portes de garage Meross en Wi-Fi. Les thermostats et les appareils reliés au hub Meross viendront ensuite.":
    "Meross Wi-Fi plugs, power strips, switches, bulbs, roller shutters and garage doors. Thermostats and the devices linked to the Meross hub will come later.",
  "API locale de l'adaptateur (Ethernet ou Wi-Fi), sans compte ; l'utilisateur et le mot de passe de son interface web s'il en demande":
    "Local API of the adapter (Ethernet or Wi-Fi), no account; the user and password of its web interface if it asks them",
  "température de chaque radio et du processeur, rôle de chaque radio (coordinateur Zigbee, routeur, Thread, Z-Wave), pile Zigbee ou Thread connectée, réseau Thread de son routeur de bordure (nom, canal, état), Ethernet ou Wi-Fi, micrologiciels":
    "temperature of each radio and of the processor, role of each radio (Zigbee coordinator, router, Thread, Z-Wave), Zigbee or Thread stack connected, Thread network of its border router (name, channel, state), Ethernet or Wi-Fi, firmware",
  "redémarrer l'adaptateur ou une radio, éteindre les voyants, mode nuit des voyants":
    "restart the adapter or a radio, turn the LEDs off, night mode of the LEDs",
  "Le module ne remplace pas Zigbee2MQTT ni le serveur Matter : il surveille l'adaptateur qu'ils utilisent. Un micrologiciel antérieur à 2.0 est à mettre à jour depuis l'interface web de l'adaptateur.":
    "The module does not replace Zigbee2MQTT or the Matter server: it watches the adapter they use. A firmware older than 2.0 has to be updated from the adapter's web interface.",
  "Protocole local Google Cast (port 8009), sans compte : une source par appareil ou par groupe d'enceintes":
    "Local Google Cast protocol (port 8009), no account: one source per device or per group of speakers",
  "dès qu'un état change, au plus tard toutes les 10 s":
    "as soon as a state changes, every 10 s at the latest",
  "lecture ou pause, volume, son coupé, titre, artiste, album, pochette, application, position":
    "playing or paused, volume, mute, title, artist, album, cover, app, position",
  "lecture et pause, volume, son coupé, morceau suivant et précédent, position, jouer un fichier":
    "play and pause, volume, mute, next and previous track, position, playing a file",
  "Un Chromecast branché en HDMI laisse souvent le volume au téléviseur : il ne se règle alors pas d'ici. Suivant et précédent dépendent de l'application qui joue.":
    "A Chromecast plugged in over HDMI often leaves the volume to the TV: it is then not set from here. Next and previous depend on the app that plays.",
  "Protocole local HEOS (port 1255), sans compte : un seul appareil donne toutes les enceintes HEOS de la maison":
    "Local HEOS protocol (port 1255), no account: one device gives all the HEOS speakers of the home",
  "lecture ou pause, volume, son coupé, titre, artiste, album ou station, source, enceintes qui jouent ensemble, favoris HEOS":
    "playing or paused, volume, mute, title, artist, album or station, source, speakers playing together, HEOS favourites",
  "lecture et pause, volume, son coupé, morceau suivant et précédent, jouer un favori, jouer avec une autre enceinte ou seule":
    "play and pause, volume, mute, next and previous track, play a favourite, play with another speaker or alone",
  "Les favoris viennent du compte HEOS connecté dans l'application HEOS. Un ampli Denon ou Marantz avec HEOS apparaît aussi dans le module Denon · Marantz, pour sa marche, son entrée et sa télécommande.":
    "The favourites come from the HEOS account signed in in the HEOS app. A Denon or Marantz receiver with HEOS also appears in the Denon · Marantz module, for its power, input and remote.",
  "API locale de Govee (UDP), sans compte : la lumière répond sur le port 4002 du serveur":
    "Govee's local API (UDP), no account: the light answers on port 4002 of the server",
  "marche et arrêt, intensité, blanc ou couleur":
    "on and off, brightness, white or colour",
  "Activez « Contrôle LAN » dans les réglages de la lumière (application Govee Home) et donnez son adresse IP, affichée dans les infos de l'appareil. La recherche sur le réseau ne la trouve pas encore. Breezone doit pouvoir recevoir sur le port UDP 4002.":
    "Turn on « LAN Control » in the light's settings (Govee Home app) and give its IP address, shown in the device info. The network search does not find it yet. Breezone must be able to receive on UDP port 4002.",
  "API locale de la passerelle ou de la console (HTTP), sans compte":
    "Local API of the gateway or console (HTTP), no account",
  "température, humidité et pression extérieures et intérieures, point de rosée, ressenti, vent et rafales, direction du vent, pluie, rayonnement solaire, indice UV ; capteurs de pièce, humidité du sol, particules fines, CO₂, fuites et foudre reçus par la passerelle":
    "outdoor and indoor temperature, humidity and pressure, dew point, feels like, wind and gusts, wind direction, rain, solar radiation, UV index; room sensors, soil moisture, fine particles, CO₂, leaks and lightning received by the gateway",
  "Passerelles GW1100, GW1200, GW2000, GW3000 et consoles récentes. Les valeurs sont converties en °C, hPa, km/h et mm, quelles que soient les unités choisies sur la passerelle. L'ancienne GW1000 n'a pas cette API.":
    "GW1100, GW1200, GW2000, GW3000 gateways and recent consoles. Values are turned into °C, hPa, km/h and mm, whatever units the gateway uses. The old GW1000 has no such API.",
  "API d'intégration de la console UniFi sur le réseau local, avec une clé d'API ; événements reçus aussitôt":
    "Integration API of the UniFi console on the local network, with an API key; events received at once",
  "toutes les 10 s, et dès qu'un événement arrive":
    "every 10 s, and as soon as an event comes",
  "image de chaque caméra, en ligne ou non, mouvement et ce qui a été vu (personne, véhicule, animal, colis), coups de sonnette ; détecteur des projecteurs ; portes et fenêtres, mouvement, température, humidité, luminosité et fuites des capteurs":
    "picture of each camera, online or not, motion and what was seen (person, vehicle, animal, package), doorbell rings; floodlight detectors; doors and windows, motion, temperature, humidity, light and leaks of the sensors",
  "Créez la clé dans UniFi OS › Paramètres › Control Plane › Intégrations (Protect 5.3 ou plus). Le direct vidéo viendra plus tard ; un coup de sonnette sert dans les automatismes comme l'appui d'un bouton.":
    "Make the key in UniFi OS › Settings › Control Plane › Integrations (Protect 5.3 or later). Live video will come later; a doorbell ring works in automations like a button press.",
  "Le compte de l'application Mi Home (Xiaomi Home), seulement pour le jeton de vos prises, lumières, ventilateurs, purificateurs et rideaux Xiaomi en Wi-Fi, leur adresse et le nom que vous leur avez donné. Il donne aussi la clé des capteurs Bluetooth. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud.":
    "The account of the Mi Home (Xiaomi Home) app, only for the token of your Xiaomi Wi-Fi plugs, lights, fans, purifiers and curtains, their address and the names you gave them. It also gives the key of the Bluetooth sensors. Breezone does not keep the password, then drives the devices locally, without the cloud.",
  "Connectez ici le compte de l'application Mi Home (e-mail, téléphone ou identifiant Xiaomi, et mot de passe).":
    "Connect the account of the Mi Home app here (e-mail, phone or Xiaomi ID, and password).",
  "Si Xiaomi envoie un code par e-mail, saisissez-le puis connectez à nouveau.":
    "If Xiaomi sends a code by e-mail, enter it and connect again.",
  "Ajoutez ensuite les appareils dans Modules (Xiaomi) : la recherche sur le réseau les trouve. Les capteurs Bluetooth passent par le module Bluetooth, qui trouve leur clé dans ce compte ; après l'ajout d'un nouveau capteur dans Mi Home, testez à nouveau le compte.":
    "Then add the devices in Modules (Xiaomi): the network search finds them. Bluetooth sensors go through the Bluetooth module, which finds their key in this account; after adding a new sensor in Mi Home, test the account again.",
  "E-mail, téléphone ou identifiant Xiaomi": "E-mail, phone or Xiaomi ID",
  "Serveur de l'appli (de, i2, us, ru, sg, cn, tw, in) : vide pour tous les essayer":
    "Server of the app (de, i2, us, ru, sg, cn, tw, in): empty to try them all",
  "Code reçu par e-mail (s'il est demandé)":
    "Code received by e-mail (when asked)",
  "Désactivé : les appareils gardent le jeton déjà appris ; un appareil ajouté ensuite demande le sien.":
    "Off: the devices keep the token already learnt; a device added later asks for its own.",
  "Protocole local miIO (UDP 54321), chiffré avec le jeton du compte Xiaomi ou saisi ici ; la description de chaque modèle vient de miot-spec.org, une fois":
    "Local miIO protocol (UDP 54321), encrypted with the token of the Xiaomi account or entered here; the description of each model comes from miot-spec.org, once",
  "marche et arrêt, puissance des prises qui la mesurent, intensité, blanc et couleur des lumières, vitesse, mode et oscillation des ventilateurs et purificateurs, position des rideaux, température, humidité, CO₂ et PM2,5":
    "on and off, power of the plugs that measure it, brightness, white and colour of the lights, speed, mode and oscillation of the fans and purifiers, position of the curtains, temperature, humidity, CO₂ and PM2.5",
  "marche et arrêt, intensité, blanc et couleur, vitesse, mode et oscillation, position et arrêt des rideaux":
    "on and off, brightness, white and colour, speed, mode and oscillation, position and stop of the curtains",
  "Appareils Xiaomi en Wi-Fi qui suivent la spécification MIoT (la plupart depuis 2019). Les capteurs Bluetooth passent par le module Bluetooth ; les lumières Yeelight ont aussi leur propre module.":
    "Xiaomi Wi-Fi devices that follow the MIoT specification (most since 2019). Bluetooth sensors go through the Bluetooth module; Yeelight lights also have their own module.",
  "L'électroménager Bosch, Siemens, Neff, Gaggenau et Constructa relié à l'application Home Connect : état et temps restant, porte, programmes à lancer, et la fin d'un programme pour les automatismes.":
    "The Bosch, Siemens, Neff, Gaggenau and Constructa appliances linked to the Home Connect app: state and time left, door, programs to start, and the end of a program for automations.",
  "Sur developer.home-connect.com, créez un compte développeur avec l'e-mail du compte Home Connect, puis une application (« Register Application ») : type « Authorization Code Grant Flow », adresse de retour https://localhost/breezone.":
    "On developer.home-connect.com, create a developer account with the e-mail of the Home Connect account, then an application (« Register Application »): type « Authorization Code Grant Flow », redirect address https://localhost/breezone.",
  "Copiez ici son ID client et son secret, puis connectez : Breezone donne l'adresse d'autorisation à ouvrir.":
    "Copy its client id and secret here, then connect: Breezone gives the authorisation address to open.",
  "Après l'autorisation, le navigateur va sur une page qui ne s'affiche pas : copiez son adresse dans « Code » et connectez à nouveau. Breezone renouvelle ensuite l'accès lui-même.":
    "After the authorisation, the browser goes to a page that does not show: copy its address into « Code » and connect again. Breezone then renews the access itself.",
  "Code (l'adresse obtenue après l'autorisation)":
    "Code (the address reached after the authorisation)",
  "Désactivé : le module Home Connect s'arrête, les appareils gardent leur dernier état.":
    "Off: the Home Connect module stops, the devices keep their last state.",
  "{n} appareil(s)": "{n} device(s)",
  "API officielle de Home Connect, avec l'application du compte ; les changements arrivent en direct par son flux d'événements":
    "Official API of Home Connect, with the application of the account; changes come live through its stream of events",
  "état et temps restant du programme, porte, marche et arrêt, température du four, programme en cours, fin de programme":
    "state and time left of the program, door, on and off, oven temperature, running program, end of program",
  "marche et arrêt, programme à lancer, arrêt du programme":
    "on and off, program to start, stopping the program",
  "Lave-linge, sèche-linge, lave-vaisselle, fours, hottes, réfrigérateurs et machines à café Bosch, Siemens, Neff, Gaggenau et Constructa. Pour lancer un programme, activez le démarrage à distance sur l'appareil. Home Connect limite à 1000 appels par jour : Breezone suit les appareils par leurs événements.":
    "Bosch, Siemens, Neff, Gaggenau and Constructa washing machines, dryers, dishwashers, ovens, hoods, fridges and coffee machines. To start a program, turn on remote start on the appliance. Home Connect allows 1000 calls a day: Breezone follows the appliances through their events.",
  "Vos appareils SwitchBot par l'API officielle : prises, Bot, rideaux, thermomètres, détecteurs, lumières et serrures, reliés à un hub SwitchBot ou en Wi-Fi.":
    "Your SwitchBot devices through the official API: plugs, Bots, curtains, thermometers, sensors, lights and locks, behind a SwitchBot hub or on Wi-Fi.",
  "Dans l'appli SwitchBot : Profil › Préférences › À propos, touchez dix fois la version de l'appli pour afficher « Options pour les développeurs ».":
    "In the SwitchBot app: Profile › Preferences › About, tap the app version ten times to show « Developer options ».",
  "Copiez ici le jeton (token) et la clé secrète qu'elles donnent.":
    "Copy here the token and the secret key they give.",
  "Activez le « service cloud » de chaque appareil dans l'appli : sans lui, l'appareil ne répond pas à l'API.":
    "Turn on the « cloud service » of each device in the app: without it, the device does not answer the API.",
  "Jeton (token)": "Token",
  "Clé secrète": "Secret key",
  "Désactivé : le module SwitchBot s'arrête, les appareils gardent leur dernier état.":
    "Off: the SwitchBot module stops, the devices keep their last state.",
  "API officielle de SwitchBot, avec le jeton et la clé secrète du compte":
    "Official SwitchBot API, with the token and secret key of the account",
  "toutes les minutes, moins souvent au-delà de 5 appareils":
    "every minute, less often beyond 5 devices",
  "marche et arrêt et puissance des prises, position des rideaux et stores, température, humidité et CO₂, ouverture, mouvement, fuite d'eau, lumières, serrures":
    "on and off and power of the plugs, position of the curtains and shades, temperature, humidity and CO₂, opening, motion, water leak, lights, locks",
  "marche et arrêt, position et arrêt des rideaux, intensité, blanc et couleur, verrouillage et déverrouillage":
    "on and off, position and stop of the curtains, brightness, white and colour, locking and unlocking",
  "SwitchBot limite à 10 000 appels par jour : chaque appareil est lu au rythme que cela permet. Les appareils doivent avoir leur service cloud activé dans l'appli ; la commande en Bluetooth direct viendra plus tard.":
    "SwitchBot allows 10,000 calls a day: each device is read as often as that allows. The devices need their cloud service turned on in the app; direct Bluetooth control will come later.",
  "Le compte de l'application Roborock, pour la clé locale de vos aspirateurs robots et le nom que vous leur avez donné. Breezone les pilote ensuite sur le réseau local, sans le cloud.":
    "The account of the Roborock app, for the local key of your robot vacuums and the name you gave them. Breezone then drives them on the local network, without the cloud.",
  "Saisissez l'e-mail du compte Roborock et connectez : Roborock envoie un code par e-mail.":
    "Enter the e-mail of the Roborock account and connect: Roborock sends a code by e-mail.",
  "Saisissez ce code dans « Code », puis connectez à nouveau.":
    "Enter this code in “Code”, then connect again.",
  "Les aspirateurs apparaissent dans Prises et télécommandes dès qu'ils s'annoncent sur le réseau local. Les laveurs de sols et les modèles Q7 et Q10 ne sont pas encore pris en charge.":
    "The vacuums show in Plugs and remotes as soon as they announce themselves on the local network. Floor washers and the Q7 and Q10 models are not handled yet.",
  "E-mail du compte Roborock": "Roborock account e-mail",
  "Code reçu par e-mail (laissez vide la première fois)":
    "Code received by e-mail (leave empty the first time)",
  "Désactivé : le module Roborock s'arrête, les aspirateurs gardent leur dernier état.":
    "Off: the Roborock module stops, the vacuums keep their last state.",
  "Réseau local (TCP 58867), avec la clé que le compte Roborock donne une fois ; les robots s'annoncent sur le port UDP 58866":
    "Local network (TCP 58867), with the key the Roborock account gives once; the robots announce themselves on UDP port 58866",
  "état, batterie, puissance d'aspiration, erreur, surface et durée du dernier nettoyage":
    "state, battery, suction power, error, area and time of the last cleaning",
  "lancer, mettre en pause, arrêter, renvoyer à la base, localiser, puissance d'aspiration":
    "start, pause, stop, send back to the dock, locate, suction power",
  "Aspirateurs de l'appli Roborock (S5 à S8, Q5 à Q8, Qrevo, Saros). Les laveurs de sols, les Q7 et Q10, les robots de l'appli Mi Home et le nettoyage pièce par pièce viendront plus tard.":
    "Vacuums of the Roborock app (S5 to S8, Q5 to Q8, Qrevo, Saros). Floor washers, the Q7 and Q10, the robots of the Mi Home app and room-by-room cleaning will come later.",
  "Aspirateurs robots": "Robot vacuums",
  "Dernier nettoyage : {what}": "Last cleaning: {what}",
  Aspirateurs: "Vacuums",
  "Aspirateurs robots · lancer, mettre en pause, renvoyer à la base":
    "Robot vacuums · start, pause, send back to the dock",
  "{n} aspirateur": "{n} vacuum",
  "{n} aspirateurs": "{n} vacuums",
  "Le compte de l'application Ecovacs Home, pour piloter vos aspirateurs robots Deebot. Ils ne répondent que par le cloud d'Ecovacs ; Breezone garde le jeton du compte, pas le mot de passe.":
    "The account of the Ecovacs Home app, to drive your Deebot robot vacuums. They only answer through the Ecovacs cloud; Breezone keeps the account's token, not the password.",
  "Saisissez l'e-mail et le mot de passe du compte Ecovacs Home, et le pays du compte s'il n'est pas en France.":
    "Enter the e-mail and password of the Ecovacs Home account, and the account's country if it is not France.",
  "Si Ecovacs demande de confirmer ce nouvel appareil, saisissez le code reçu par e-mail dans « Code », puis connectez à nouveau.":
    "If Ecovacs asks to confirm this new device, enter the code received by e-mail in “Code”, then connect again.",
  "Les aspirateurs apparaissent dans Prises et télécommandes. Les tondeuses et les plus anciens Deebot ne sont pas encore pris en charge.":
    "The vacuums appear in Plugs and remotes. Mowers and the oldest Deebot are not supported yet.",
  "E-mail du compte Ecovacs": "Ecovacs account e-mail",
  "Pays du compte (code à deux lettres, FR par défaut)":
    "Country of the account (two-letter code, FR by default)",
  "Désactivé : le module Ecovacs s'arrête, les aspirateurs gardent leur dernier état.":
    "Disabled: the Ecovacs module stops, the vacuums keep their last state.",
  "Cloud d'Ecovacs, avec le compte de l'appli Ecovacs Home":
    "Ecovacs cloud, with the account of the Ecovacs Home app",
  "état, batterie, puissance d'aspiration, erreur, surface et durée du nettoyage":
    "state, battery, suction power, error, area and time of the cleaning",
  "Aspirateurs Deebot de l'appli Ecovacs Home (T8 à T30, X1 à X8, N8 à N30, OZMO, Ultra…). Les tondeuses GOAT, les plus anciens Deebot et le nettoyage pièce par pièce viendront plus tard.":
    "Deebot vacuums of the Ecovacs Home app (T8 to T30, X1 to X8, N8 to N30, OZMO, Ultra…). GOAT mowers, the oldest Deebot and room-by-room cleaning will come later.",
  Ouvertures: "Openings",
  "Ouvertures d'une pièce": "Openings of a room",
  Store: "Blind",
  Rideau: "Curtain",
  "Store banne": "Awning",
  Pergola: "Pergola",
  Portail: "Gate",
  "Porte de garage": "Garage door",
  "Ouvrir tous les stores": "Open all the blinds",
  "Fermer tous les stores": "Close all the blinds",
  "Ouvrir tous les rideaux": "Open all the curtains",
  "Fermer tous les rideaux": "Close all the curtains",
  "Ouvrir tous les stores bannes": "Open all the awnings",
  "Fermer tous les stores bannes": "Close all the awnings",
  "Ouvrir toutes les fenêtres": "Open all the windows",
  "Fermer toutes les fenêtres": "Close all the windows",
  "Ouvrir toutes les portes": "Open all the doors",
  "Fermer toutes les portes": "Close all the doors",
  "Ouvrir tous les portails": "Open all the gates",
  "Fermer tous les portails": "Close all the gates",
  "Ouvrir tous les volets": "Open all the shutters",
  "Fermer tous les volets": "Close all the shutters",
  "Ouvrir…": "Open…",
  "Fermer…": "Close…",
  "À part": "Apart",
  "Hors des boutons « Ouvrir tous les… » et des groupes des automatismes : piloté seul, ou quand un automatisme le nomme":
    "Left out of the “Open all the…” buttons and of the groups of the automations: driven alone, or when an automation names it",
  "Aucune ouverture": "No opening",
  "{open} ouverte(s) sur {total}": "{open} open of {total}",
  "{n} ouverture": "{n} opening",
  "{n} ouvertures": "{n} openings",
  "{n} ouverte": "{n} open",
  "{n} ouvertes": "{n} open",
  "Les thermostats et vannes, la station météo, le Home Coach, les caméras, la sonnette et les détecteurs de fumée et de CO Netatmo, les radiateurs à fil pilote Legrand, et ce que la passerelle Legrand ne donne qu'à son cloud : l'Ecometer, l'arrêt des volets en cours de route, les noms et les pièces. Les volets Legrand restent pilotés en local (HomeKit).":
    "Netatmo's thermostats and valves, weather station, Home Coach, cameras, doorbell and smoke and CO alarms, Legrand's pilot-wire radiators, and what the Legrand gateway only gives its cloud: the Ecometer, stopping the shutters midway, the names and the rooms. The Legrand shutters stay driven locally (HomeKit).",
  "Dans son « Token generator », cochez les droits de vos appareils, puis « Generate Token » : read_magellan et write_magellan (Legrand), read_thermostat et write_thermostat (thermostat, vannes), read_station et read_homecoach (station météo, Home Coach), read_camera, access_camera, read_presence, access_presence, read_doorbell et access_doorbell (caméras, sonnette), read_smokedetector et read_carbonmonoxidedetector (détecteurs de fumée et de CO).":
    "In its “Token generator”, tick the rights of your devices, then “Generate Token”: read_magellan and write_magellan (Legrand), read_thermostat and write_thermostat (thermostat, valves), read_station and read_homecoach (weather station, Home Coach), read_camera, access_camera, read_presence, access_presence, read_doorbell and access_doorbell (cameras, doorbell), read_smokedetector and read_carbonmonoxidedetector (smoke and CO alarms).",
  "Les clés au micrologiciel récent chiffrent leurs messages : Breezone lit la clé de chiffrement qu'elles donnent et déchiffre, sans réglage.":
    "DTUs on recent firmware encrypt their messages: Breezone reads the key the DTU gives and decrypts, with nothing to set.",
  "Passerelle IQ Gateway (Envoy) sur le réseau local ; à partir du micrologiciel 7, avec le jeton que le compte Enlighten donne une fois":
    "IQ Gateway (Envoy) on the local network; from firmware 7, with the token the Enlighten account gives once",
  "production, puissance de chaque micro-onduleur, puissance et énergie échangées avec le réseau, consommation, charge et puissance des batteries IQ":
    "production, power of each micro-inverter, power and energy exchanged with the grid, consumption, charge and power of the IQ Batteries",
  "réserve de secours des batteries": "backup reserve of the batteries",
  "Un compte avec double authentification ne peut pas donner de jeton à Breezone : collez un jeton obtenu sur entrez.enphaseenergy.com. Le réseau et la consommation demandent les pinces de mesure de la passerelle Metered.":
    "An account with two-factor authentication cannot give Breezone a token: paste a token obtained on entrez.enphaseenergy.com. The grid and the consumption need the measuring clamps of the Metered gateway.",
  "Modbus TCP sur le réseau local (port 502), registres SunSpec : aucun compte":
    "Modbus TCP on the local network (port 502), SunSpec registers: no account",
  "production et énergie de l'onduleur, chaque entrée de panneaux, puissance et énergies du compteur, charge et puissance de la batterie":
    "production and energy of the inverter, each panel input, power and energies of the meter, charge and power of the battery",
  "réserve de la batterie": "battery reserve",
  "Activez Modbus TCP (SunSpec) dans l'onduleur : Fronius › Communication › Modbus, SolarEdge par SetApp, SMA par son interface (numéro d'esclave 126). Le compteur Fronius répond sur le numéro 200.":
    "Turn on Modbus TCP (SunSpec) in the inverter: Fronius › Communication › Modbus, SolarEdge through SetApp, SMA through its interface (unit id 126). The Fronius meter answers on unit 200.",
  Ventilateurs: "Fans",
  "Ventilateurs et purificateurs · marche, vitesse, modes":
    "Fans and purifiers · on, speed, modes",
  "En marche": "On",
  Arrêté: "Off",
  "Vitesse de {name}": "Speed of {name}",
  Oscillation: "Oscillation",
  Sens: "Direction",
  "{n} ventilateur": "{n} fan",
  "{n} ventilateurs": "{n} fans",
  "marche et arrêt des relais ; mode des radiateurs à fil pilote":
    "on and off of the relays; mode of the pilot-wire heaters",
  "Des relais câblés sur le fil pilote de radiateurs avec des diodes deviennent des radiateurs (case « fil pilote » de la source) : les relais 1 et 2 pilotent un radiateur, le premier pour l'alternance négative (Hors-gel), le second pour la positive (Arrêt). Un relais seul donne Confort et Hors-gel.":
    "Relays wired to the pilot wire of heaters through diodes become heaters (« pilot wire » box of the source): relays 1 and 2 drive one heater, the first for the negative half-wave (Frost guard), the second for the positive one (Off). A lone relay gives Comfort and Frost guard.",
  "Cloud de Heatzy, avec le compte de l'appli Heatzy":
    "Heatzy cloud, with the account of the Heatzy app",
  "mode de chaque radiateur, planning, température de la pièce":
    "mode of each heater, schedule, room temperature",
  "mode (Confort, Éco, Hors-gel, Arrêt…) et retour au planning":
    "mode (Comfort, Eco, Frost guard, Off…) and back to the schedule",
  "Boîtiers Heatzy Pilote et radiateurs Glow, Onyx, Shine, Bloom déjà installés avec l'appli Heatzy. Heatzy n'a pas d'interface locale : ses boîtiers passent par son cloud.":
    "Heatzy Pilote boxes and Glow, Onyx, Shine, Bloom heaters already set up with the Heatzy app. Heatzy has no local interface: its boxes go through its cloud.",
  Italie: "Italy",
  "Royaume-Uni": "United Kingdom",
  Allemagne: "Germany",
  "Pays-Bas": "Netherlands",
  Autriche: "Austria",
  Portugal: "Portugal",
  Facultatif: "Optional",
  "Le module de cette offre est arrêté : choisissez-en une autre.":
    "The module of this offer is stopped: choose another one.",
  "Complétez les réglages de l'offre.": "Complete the settings of the offer.",
  "Le prix de chaque jour, publié la veille par {supplier} et relu chaque heure. L'abonnement et le rachat du surplus restent les vôtres.":
    "The price of each day, published the day before by {supplier} and read again every hour. The subscription and the surplus buy-back stay yours.",
  "Les grilles publiées pour votre puissance, relues chaque semaine : une nouvelle grille s'ajoute à sa date.":
    "The price lists published for your power, read again every week: a new list is added at its date.",
  "Aucun module ne donne d'offre pour ce pays : réglez vos prix ci-dessous, ou ajoutez le module de votre fournisseur dans Réglages › Modules.":
    "No module gives an offer for this country: set your prices below, or add your supplier's module in Settings › Modules.",
  "Lecture des prix de l'offre…": "Reading the prices of the offer…",
  Programme: "Schedule",
  "Confort -1": "Comfort -1",
  "Confort -2": "Comfort -2",
  Éco: "Eco",
  "Hors-gel": "Frost guard",
  "Modes différents": "Different modes",
  "Mode de {name}": "Mode of {name}",
  Radiateurs: "Heaters",
  Tous: "All",
  "Mode de tous les radiateurs": "Mode of every heater",
  "Le mode s'applique à tous les radiateurs de la pièce.":
    "The mode applies to every heater of the room.",
  "Confort -1 et -2 : un et deux degrés sous Confort.":
    "Comfort -1 and -2: one and two degrees below Comfort.",
  "Chacun peut garder son propre mode jusqu'au prochain changement de la pièce.":
    "Each one can keep its own mode until the room changes next.",
  Ambiante: "Room",
  "Pièce introuvable.": "Room not found.",
  "{n} radiateur": "{n} heater",
  "{n} radiateurs": "{n} heaters",
  "Voir le délestage": "See load shedding",
  "Un radiateur cède en Éco, Hors-gel ou Arrêt ; un relais s'arrête. Une pièce compte pour un seul appareil.":
    "A heater gives way to Eco, Frost guard or Off; a relay switches off. A room counts as one device.",
  Seuil: "Threshold",
  "seuil {kw}": "threshold {kw}",
  "Sans compteur de la maison, Breezone ne voit pas la puissance tirée : rien ne sera délesté.":
    "Without a meter of the home, Breezone cannot see the power drawn: nothing will be shed.",
  "Rien n'a été délesté aujourd'hui.": "Nothing was shed today.",
  "Reprend {mode} à la fin du délestage":
    "Back to {mode} when load shedding ends",
  "Reprend {mode} à la fermeture": "Back to {mode} once closed",
  "Régler le délestage": "Set load shedding",
  "Quand la maison approche de la puissance souscrite, Breezone baisse des radiateurs et coupe des relais, dans l'ordre choisi, pour éviter que le compteur ne disjoncte.":
    "When the home nears its subscribed power, Breezone turns heaters down and switches relays off, in the chosen order, so the meter does not trip.",
  "Puissance tirée": "Power drawn",
  "Puissance tirée maintenant": "Power drawn now",
  "Pas de mesure du réseau pour l'instant": "No grid reading yet",
  Ouverte: "Open",
  "Ordre de délestage": "Shedding order",
  "Ne chauffe pas": "Not heating",
  "Marge revenue : {name} reprend": "Margin back: {name} is back",
  "Marge revenue : {name} reprend {mode}": "Margin back: {name} back to {mode}",
  "Le premier cède en premier, il reprend en dernier":
    "The first gives way first and comes back last",
  "La maison tire {kw} pour {kva} kVA souscrits.":
    "The home draws {kw} for {kva} kVA subscribed.",
  "La borne de recharge garde son propre délestage (sa pince) ; Breezone ne la compte pas ici.":
    "The charger keeps its own load shedding (its clamp); Breezone leaves it out here.",
  "Indiquez la puissance souscrite du contrat pour pouvoir activer le délestage.":
    "Set the subscribed power of the contract to switch load shedding on.",
  "Hors-gel tant qu'une fenêtre de la pièce reste ouverte.":
    "Frost guard while a window of the room stays open.",
  Fermée: "Closed",
  "Fenêtre ouverte": "Window open",
  "Fenêtre ouverte depuis {n} min": "Window open for {n} min",
  "Fenêtre ouverte : hors-gel": "Open window: frost guard",
  "Entre 70 et 100 %. Le compteur coupe vers 100 % : garder une marge.":
    "Between 70 and 100 %. The meter trips near 100 %: keep a margin.",
  "En cours depuis {time}": "Under way since {time}",
  "Désactivé : Breezone ne touche à rien et le délestage n'apparaît nulle part.":
    "Off: Breezone touches nothing and load shedding shows nowhere.",
  "Déplacer {name}": "Move {name}",
  "Délester au-delà de": "Shed above",
  "Délester au-delà de {n} %": "Shed above {n} %",
  Délesté: "Shed",
  Délestage: "Load shedding",
  "Délestage enregistré": "Load shedding saved",
  "Délestage en cours": "Load shedding under way",
  "Délai avant le hors-gel": "Delay before frost guard",
  "Choisi : {mode}. Appliqué de nouveau quand la fenêtre se ferme.":
    "Chosen: {mode}. Set again when the window closes.",
  "Choisi : {mode}. Appliqué de nouveau à la fin du délestage.":
    "Chosen: {mode}. Set again when load shedding ends.",
  "Aucun appareil dans la liste.": "No device in the list.",
  Après: "After",
  "Appareils, dans l'ordre": "Devices, in order",
  "Action de {name}": "Action of {name}",
  "Abonnement {kva} kVA": "Subscription {kva} kVA",
  "Abonnement {kva} kVA, lu dans le contrat d'électricité.":
    "Subscription {kva} kVA, read from the electricity contract.",
  "{room} : fenêtre ouverte, Hors-gel": "{room}: window open, Frost guard",
  "{room} : fenêtre fermée": "{room}: window closed",
  "{names} cèdent depuis {time} et reprennent leur mode dès que la marge revient.":
    "{names} have given way since {time} and take back their mode once the margin is back.",
  "{name} en {mode}": "{name} to {mode}",
  "{name} coupé": "{name} off",
  "{n} appareils délestés": "{n} devices shed",
  "{n} appareil délesté": "{n} device shed",
  "{kw} tirés, seuil {limit}": "{kw} drawn, threshold {limit}",
  "{kva} kVA": "{kva} kVA",
  "Zigbee · {name}": "Zigbee · {name}",
  "Zigbee {chip} · {n}": "Zigbee {chip} · {n}",
  "Ajouter un réseau Zigbee": "Add a Zigbee network",
  "Chaque coordinateur porte un réseau Zigbee à lui, avec ses propres appareils.":
    "Each coordinator carries a Zigbee network of its own, with its own devices.",
  "Créer le réseau": "Create the network",
  "Zigbee · {n}": "Zigbee · {n}",
  "Thread · {n}": "Thread · {n}",
  "Appareils Zigbee": "Zigbee devices",
  "Appareils Thread": "Thread devices",
  "Aucun appareil Matter en Thread pour l'instant : ajoutez-en avec son code Matter.":
    "No Matter device on Thread yet: add one with its Matter code.",
  Thread: "Thread",
  Adaptateur: "Adapter",
  "Température du processeur": "Processor temperature",
  Voyants: "Lights",
  "Éteindre les voyants la nuit": "Lights off at night",
  "Redémarrer l'adaptateur": "Restart the adapter",
  Redémarrer: "Restart",
  "Routeur Zigbee": "Zigbee router",
  "Hub Zigbee": "Zigbee hub",
  "Z-Wave": "Z-Wave",
  "Mode inconnu": "Unknown mode",
  "Chef du réseau": "Leader of the network",
  Routeur: "Router",
  Enfant: "Child",
  Détaché: "Detached",
  "Ajoutez d'abord le module Matter.": "Add the Matter module first.",
  "Redémarrer la radio": "Restart the radio",
  "Ouvrir l'interface de l'adaptateur": "Open the adapter's interface",
  Radios: "Radios",
  "Le mode de chaque radio se règle dans l'interface de l'adaptateur.":
    "The mode of each radio is set in the adapter's interface.",
  "Thread · routeur de bordure de l'adaptateur (bêta)":
    "Thread · the adapter's border router (beta)",
  "Réseau de Breezone": "Breezone's network",
  "Pas utilisé": "Not used",
  "{network} · canal {channel}": "{network} · channel {channel}",
  "{state} · {n} routeur(s)": "{state} · {n} router(s)",
  "Ne plus l'utiliser pour Matter": "Stop using it for Matter",
  "Utiliser pour Matter": "Use for Matter",
  "Ajoutez d'abord le module Matter (Ajouter un module) : ses nouveaux appareils en Thread rejoindront ce réseau.":
    "Add the Matter module first (Add a module): its new Thread devices will join this network.",
  "Les nouveaux appareils Matter en Thread rejoindront ce réseau. Ceux ajoutés depuis l'appli d'une marque (Google Home, Apple Maison…) vont sur le réseau de cette marque.":
    "New Matter devices on Thread will join this network. Those added from a brand's app (Google Home, Apple Home…) go on that brand's network.",
  "Coordinateur Zigbee · Zigbee de Breezone":
    "Zigbee coordinator · Breezone's Zigbee",
  "Coordinateur Zigbee · libre": "Zigbee coordinator · free",
  "Le conteneur radio de Breezone n'est pas lancé : sans lui, cette radio ne peut pas servir au Zigbee.":
    "Breezone's radio container is not running: without it, this radio cannot be used for Zigbee.",
  "Pour un réseau Thread, choisissez « Thread+OTBR running on device » pour cette radio dans la page Mode de l'adaptateur.":
    "For a Thread network, choose “Thread+OTBR running on device” for this radio on the adapter's Mode page.",
  "Ce mode est en bêta chez SMLIGHT : il active l'IPv6 de l'adaptateur et coupe son pont Ethernet-Wi-Fi et son hub Zigbee interne.":
    "This mode is in beta at SMLIGHT: it turns on the adapter's IPv6 and turns off its Ethernet-to-Wi-Fi bridge and its built-in Zigbee hub.",
  "Breezone ne se sert pas de ce mode : il se change dans la page Mode de l'adaptateur.":
    "Breezone does not use this mode: it is changed on the adapter's Mode page.",
  "Radio {n} · {chip}": "Radio {n} · {chip}",
  "Son interface web": "Its web interface",
  "Aucun appareil Zigbee pour l'instant.": "No Zigbee device yet.",
  Principale: "Main",
  Gauche: "Left",
  Droite: "Right",
  "Arrière gauche": "Left rear",
  "Arrière droite": "Right rear",
  "Caisson de basses": "Subwoofer",
  "Enceinte séparée : elle apparaît comme un appareil à part":
    "Speaker separated: it shows as a device of its own",
  "Enceinte rattachée": "Speaker attached",
  Enceinte: "Speaker",
  "Enceintes de cette pièce": "Speakers of this room",
  "Une seule enceinte": "A single speaker",
  Séparer: "Separate",
  "Rattacher à une autre pièce": "Attach to another room",
  "Séparer « {speaker} » de « {room} » ?":
    "Separate “{speaker}” from “{room}”?",
  "Elle devient une pièce à part dans l'application de la marque, et un appareil de Breezone que vous placez dans la pièce de votre choix. « {room} » joue aussitôt sans elle.":
    "It becomes a room of its own in the brand's app, and a Breezone device you place in the room of your choice. “{room}” plays without it at once.",
  "Nom de sa pièce": "Name of its room",
  "Bureau, Chambre…": "Office, Bedroom…",
  "Rattacher « {name} »": "Attach “{name}”",
  "Elle joue alors avec cette pièce, comme une de ses enceintes arrière, son caisson ou la droite d'une paire stéréo, et n'est plus un appareil à part.":
    "It then plays with that room, as one of its rear speakers, its subwoofer or the right of a stereo pair, and is no longer a device of its own.",
  "Pièce à rejoindre": "Room to join",
  Rattacher: "Attach",
  "Une enceinte seule": "A single speaker",
  "Aucune pièce n'a d'enceinte : rangez les enceintes dans leurs pièces depuis leur fiche.":
    "No room has a speaker: put the speakers in their rooms from their card.",
  "joue sur {deck}": "plays on {deck}",
  "Joue dans": "Plays in",
  "Volume de la platine {deck}": "Volume of deck {deck}",
  "Table et lumières": "Table and lights",
  "Rien à jouer ici.": "Nothing to play here.",
  "Résultats pour « {q} »": "Results for “{q}”",
  "Rien trouvé.": "Nothing found.",
  "Rien ici.": "Nothing here.",
  "Afficher plus": "Show more",
  "Chercher dans {name}…": "Search {name}…",
  "1 ligne de compteur n'est pas affichée ici ({names})":
    "1 meter line is not shown here ({names})",
  "{n} lignes de compteur ne sont pas affichées ici ({names})":
    "{n} meter lines are not shown here ({names})",
  "Dans Énergie, par la ligne « {name} »":
    "In Energy, through the line “{name}”",
  "Dans Énergie, case « {name} »": "In Energy, as “{name}”",
  "Que mesure cette ligne ?": "What does this line measure?",
  "Suggestion : même nom": "Suggested: same name",
  "Un appareil : {name}": "An appliance: {name}",
  "Ce que la maison consomme": "What the home uses",
  "Autre chose (sous son nom)": "Something else (under its own name)",
  "Une pièce : {name}": "A room: {name}",
  "D'où vient l'électricité": "Where the electricity comes from",
  "L'arrivée du réseau": "The grid supply",
  "L'arrivée du réseau, en relève": "The grid supply, as a backup",
  "La production solaire": "The solar production",
  "La production de {name}": "The production of {name}",
  "Une batterie": "A battery",
  "Ne pas l'afficher dans Énergie": "Don't show it in Energy",
  "Dans Énergie : l'électricité du réseau":
    "In Energy: the electricity from the grid",
  "Dans Énergie : comble les jours où le réseau manque":
    "In Energy: fills the days the grid is missing",
  "Dans Énergie : la production de {name}":
    "In Energy: the production of {name}",
  "Dans Énergie : la production solaire": "In Energy: the solar production",
  "Dans Énergie : la batterie": "In Energy: the battery",
  "« {name} » est compté une seule fois, par cette ligne.":
    "“{name}” is counted once, through this line.",
  "Pas affichée dans Énergie": "Not shown in Energy",
  "{n} programmation(s) recopiée(s) et désactivée(s) chez Airzone":
    "{n} schedule(s) copied and switched off in Airzone",
  "Rendue à Airzone": "Given back to Airzone",
  "Programmations de l'application Airzone": "Schedules of the Airzone app",
  "L'interrupteur active ou désactive une programmation chez Airzone. Cochez celles à recopier en automatismes : elles sont alors désactivées chez Airzone, pour ne pas s'exécuter deux fois.":
    "The switch turns a schedule on or off in Airzone. Tick those to copy into automations: they are then switched off in Airzone, so that they do not run twice.",
  "Connectez votre compte Airzone (onglet « Compte Airzone ») pour lire ses programmations.":
    "Connect your Airzone account (“Airzone account” tab) to read its schedules.",
  désactivée: "off",
  "À recopier à la main : {why}": "To copy by hand: {why}",
  "Lues chez Airzone {when}": "Read from Airzone {when}",
  "Recopier et désactiver chez Airzone ?": "Copy, and switch off in Airzone?",
  "Breezone crée les automatismes, puis désactive ces programmations dans votre compte Airzone. Elles n'y sont pas supprimées : vous pourrez les rendre à Airzone d'ici.":
    "Breezone creates the automations, then switches these schedules off in your Airzone account. They are not deleted there: you can give them back to Airzone from here.",
  "Recopier en automatismes ({n})": "Copy into automations ({n})",
  "Déjà recopiées": "Already copied",
  "encore active chez Airzone": "still on in Airzone",
  "Rendre « {name} » à Airzone ?": "Give “{name}” back to Airzone?",
  "Ses automatismes sont désactivés, et la programmation est réactivée dans votre compte Airzone.":
    "Its automations are switched off, and the schedule is switched on again in your Airzone account.",
  "Rendre à Airzone": "Give back to Airzone",
  "Confort matin et soir": "Comfort morning and evening",
  "Éco nuit et journée": "Eco night and day",
  "{label} : début": "{label}: start",
  "{label} : fin": "{label}: end",
  "Pendant ces heures": "During these hours",
  "Le reste du temps": "The rest of the time",
  "Matin, en semaine": "Morning, on weekdays",
  "Soir, en semaine": "Evening, on weekdays",
  "Samedi et dimanche": "Saturday and Sunday",
  "Seulement si quelqu'un est à la maison": "Only if someone is home",
  "Personne n'a encore dit s'il est à la maison : avec cette condition, rien ne se déclencherait.":
    "Nobody has said yet whether they are home: with this condition, nothing would start.",
  "Crée deux automatismes ordinaires, que vous pourrez modifier ensuite.":
    "Creates two ordinary automations, which you can change afterwards.",
  "Créer les automatismes": "Create the automations",
  "Un appareil répond, ou non": "A device answers, or not",
  répond: "answers",
  "Dans un message de « Prévenir », {word} est remplacé par le nom de l'appareil. Plusieurs appareils perdus ensemble sont réunis en un seul message.":
    "In a “Notify” message, {word} is replaced by the name of the device. Several devices lost together are told in a single message.",
  appareil: "device",
  "Un profil de confort au réveil et en soirée, un autre le reste du temps, avec d'autres heures le week-end. Crée deux automatismes, à ajuster.":
    "One comfort profile when you wake up and in the evening, another the rest of the time, with other hours at the weekend. Creates two automations, to adjust.",
  "Maison vide : profil Absent": "Empty home: Away profile",
  "Quand le dernier quitte la maison, suivre le profil d'absence ; quand quelqu'un rentre, celui prévu à cette heure.":
    "When the last one leaves, follow the away profile; when someone comes back, the one planned at that hour.",
  "Être prévenu quand un appareil ne répond plus":
    "Be told when a device stops answering",
  "Une notification quand un appareil de la maison reste muet 30 min, et une autre à son retour.":
    "A notification when a device of the home stays silent for 30 min, and another when it is back.",
  "Appareils muets": "Silent devices",
  "{word} ne répond plus": "{word} no longer answers",
  "{word} répond de nouveau": "{word} answers again",
  "Celui prévu à cette heure": "The one planned at this hour",
  "Toute la maison": "The whole home",
  "Ce profil change aussi le mode : dans une installation Airzone, il vaut pour tout le système, donc pour les autres pièces aussi.":
    "This profile also changes the mode: in an Airzone installation it applies to the whole system, so to the other rooms too.",
  "Suivre un profil de confort": "Follow a comfort profile",
  "Un appareil ne répond plus": "A device no longer answers",
  "N'importe quel appareil": "Any device",
  "pendant {d}": "for {d}",
  "Les enceintes et les téléviseurs, qu'on éteint, ne comptent que choisis par leur nom.":
    "Speakers and TVs, which one switches off, only count when chosen by name.",
  "Prévu maintenant : « {what} », par {rule}":
    "Planned now: “{what}”, by {rule}",
  "Prévu maintenant : « {what} »": "Planned now: “{what}”",
  "Rien de prévu à cette heure.": "Nothing planned at this hour.",
  "Aucun automatisme ne pilote ce radiateur.":
    "No automation drives this heater.",
  "Aucun automatisme ne pilote cette zone.": "No automation drives this zone.",
  "Le planning du radiateur décide des heures de chauffe":
    "The heater's own schedule decides when it heats",
  "Il est réglé dans l'application du fabricant. Les profils de confort laissent ce radiateur tranquille tant qu'il est en mode Programme.":
    "It is set in the maker's app. The comfort profiles leave this heater alone while it is in Schedule mode.",
  "Un réglage fait à la main tient jusqu'au prochain automatisme. Ce qui est éteint le reste.":
    "A setting made by hand holds until the next automation. What is off stays off.",
  "{n} appareil(s) en échec": "{n} device(s) failed",
  "Rien à régler : ce qui est éteint le reste.":
    "Nothing to set: what is off stays off.",
  "Profil appliqué": "Profile applied",
  "Profils de confort": "Comfort profiles",
  "Gérer les profils": "Manage the profiles",
  Absent: "Away",
  "Ne rien changer": "Change nothing",
  "Comme le profil": "As the profile",
  "{name} : exceptions par pièce": "{name}: exceptions by room",
  "Les autres pièces suivent le profil.": "The other rooms follow the profile.",
  "Pièce supprimée": "Deleted room",
  "Dans cette pièce": "In this room",
  "Un autre réglage": "Another setting",
  Climatisation: "Cooling",
  "Radiateurs à fil pilote": "Pilot-wire heaters",
  "Ajouter une pièce…": "Add a room…",
  "Ne pas changer": "Do not change",
  "« {name} » ne règle rien : choisissez au moins un réglage.":
    "“{name}” sets nothing: choose at least one setting.",
  "Trois profils pour commencer : ajustez-les, puis enregistrez.":
    "Three profiles to start with: adjust them, then save.",
  "Aucun profil pour l'instant.": "No profile yet.",
  "Mode des zones et clims": "Mode of the zones and air conditioners",
  "Utilisé par {names}": "Used by {names}",
  "+ Exception par pièce": "+ Exception by room",
  "Mode « Ne pas changer » : chaque zone prend la température du mode en cours, chaud ou froid. Avec « Chaud » ou « Froid », le profil change aussi le mode ; dans une installation Airzone, il vaut pour tout le système.":
    "“Do not change” mode: each zone takes the temperature of its current mode, heat or cool. With “Heat” or “Cool”, the profile also changes the mode; in an Airzone installation it applies to the whole system.",
  "Un profil n'allume pas ce qui est éteint, sauf si un profil l'avait éteint.":
    "A profile does not switch on what is off, unless a profile had switched it off.",
  "Pour toute la maison. Ils se règlent dans Automatismes.":
    "For the whole home. They are set in Automations.",
  "Aucun automatisme ne suit encore un profil : partez d'une recette ci-dessus.":
    "No automation follows a profile yet: start from a recipe above.",
  "Sans heure fixe, donc hors des barres.":
    "At no fixed time, so not on the bars.",
  "Les conditions qui ne se savent qu'au moment venu (présence, mesure, appareil) sont supposées vraies.":
    "The conditions only known when the time comes (presence, measure, device) are taken as true.",
  "Ce que chaque appareil doit tenir. Quand les suivre, ce sont les automatismes qui le disent.":
    "What each device has to hold. When to follow them is up to the automations.",
  "Matin et soir": "Morning and evening",
  "Ni chauffage ni climatisation dans cette maison.":
    "No heating nor air conditioning in this home.",
  "le profil de confort prévu à cette heure":
    "the comfort profile planned at this hour",
  "profil « {name} »": "profile “{name}”",
  "Profil de confort": "Comfort profile",
  "Ce qui se déclenche tout seul, pour tous les appareils et les scènes : à une heure, au soleil ou quand quelque chose se produit.":
    "What starts by itself, for every device and scene: at a time, with the sun or when something happens.",
  "Adresse ICS ou webcal de l'agenda, ou compte CalDAV (iCloud, Nextcloud) ; l'adresse et le mot de passe sont gardés chiffrés":
    "ICS or webcal address of the calendar, or CalDAV account (iCloud, Nextcloud); the address and the password are kept encrypted",
  "tous les quarts d'heure ; le début et la fin d'un événement sont vus en 30 s":
    "every quarter of an hour; the beginning and the end of an event are seen within 30 s",
  "événement en cours et temps avant sa fin, prochain événement et temps avant son début, sur deux mois ; un agenda par mot suivi":
    "event in progress and time before its end, next event and time before its start, two months ahead; one calendar per word followed",
  "Pour partir avant un événement, prenez « Temps avant le prochain » sous 15 min. Deux événements qui se suivent sans pause comptent comme un seul. Le titre des événements est visible des comptes qui voient cet appareil : ne le partagez pas s'il est privé.":
    "To start before an event, take “Time before the next one” below 15 min. Two events that follow without a pause count as one. The title of the events is seen by the accounts that see this device: do not share it if it is private.",
  "Adresse envoyée au service public des adresses et à la collectivité, sans compte ; ou jours de collecte indiqués dans le module":
    "Address sent to the French address service and to the operator, no account; or days of collection typed in the module",
  "une fois par jour": "once a day",
  "prochaine collecte de chaque bac et temps avant elle, jour de collecte en cours ; un agenda pour toutes les collectes et un par bac":
    "next collection of each bin and time before it, collection day in progress; one calendar for every collection and one per bin",
  "Pour un rappel la veille à 19 h, prenez « Temps avant le prochain » sous 300 min : une collecte commence à minuit, ou à son heure quand elle a lieu l'après-midi ou le soir. Les reports des jours fériés sont suivis quand la collectivité les publie. Un calendrier ICS de votre collectivité s'ajoute avec le module Agendas.":
    "For a reminder at 7 pm the evening before, take “Time before the next one” below 300 min: a collection starts at midnight, or at its hour when it is in the afternoon or the evening. The shifts of public holidays are followed when the operator publishes them. An ICS calendar of your town is added with the Calendars module.",
  "API de Frigate sur le réseau local, avec un utilisateur (port 8971) ou sans (port 5000) ; ce qu'il voit arrive aussitôt, sans broker MQTT":
    "Frigate's API on the local network, with a user (port 8971) or without (port 5000); what it sees comes at once, without an MQTT broker",
  "en direct ; l'état des caméras toutes les 30 s":
    "live; the state of the cameras every 30 s",
  "chaque caméra : image, direct vidéo, mouvement et dernier objet reconnu ; une présence par objet suivi (personne, voiture, chien, colis…), sur la caméra et dans chacune de ses zones":
    "each camera: picture, live video, motion and last object recognized; one presence per object tracked (person, car, dog, package…), on the camera and in each of its zones",
  "détection et enregistrement de chaque caméra, avec un utilisateur administrateur":
    "detection and recording of each camera, with an administrator user",
  "Le direct vidéo demande que la caméra soit dans go2rtc, dans la configuration de Frigate, et que son port 8554 soit ouvert. Une voiture garée compte comme présente. Après une caméra, un objet ou une zone ajoutés dans Frigate, touchez « Tester ».":
    "The live video needs the camera in go2rtc, in the configuration of Frigate, and its port 8554 open. A parked car counts as present. After a camera, an object or a zone added in Frigate, press “Test”.",
  "Colis détecté": "Package detected",
  "Données ouvertes d'OpenHolidays, sans compte":
    "Open data of OpenHolidays, no account",
  "tous les trois jours ; le jour change à minuit":
    "every three days; the day changes at midnight",
  "jour férié, week-end et vacances scolaires, aujourd'hui et demain, et le nombre de jours avant les prochaines vacances":
    "public holiday, weekend and school holidays, today and tomorrow, and the number of days before the next school holidays",
  "Pour suivre une deuxième zone scolaire, ajoutez le module une deuxième fois. Les vacances scolaires manquent pour la Corse, une partie de l'outre-mer et l'Espagne ; leurs jours fériés y sont.":
    "To follow a second school zone, add the module a second time. The school holidays are missing for Corsica, some overseas territories and Spain; their public holidays are there.",
  "rien à faire": "nothing to do",
  "Suivre l'import": "Follow the import",
  "Lancer l'assistant": "Start the assistant",
  "Revoir ce qu'il reste à faire": "See what is left to do",
  "{n} chose à faire": "{n} thing to do",
  "{n} choses à faire": "{n} things to do",
  Bientôt: "Soon",
  Source: "Source",
  Sauvegarde: "Backup",
  Rapport: "Report",
  Choix: "Choice",
  Import: "Import",
  o: "B",
  Ko: "kB",
  Mo: "MB",
  Go: "GB",
  To: "TB",
  "Choisir la sauvegarde": "Choose the backup",
  "ou déposez ici le fichier .tar téléchargé":
    "or drop the downloaded .tar file here",
  "Clé de chiffrement": "Encryption key",
  "Les sauvegardes récentes sont chiffrées. La clé est dans le kit de secours que Home Assistant vous a fait enregistrer, ou dans Paramètres › Système › Sauvegardes › Paramètres. Laissez vide si la vôtre ne l'est pas.":
    "Recent backups are encrypted. The key is in the emergency kit Home Assistant had you save, or in Settings › System › Backups › Settings. Leave it empty if yours is not.",
  "La clé ne déchiffre pas cette sauvegarde. Vérifiez-la dans le kit de secours : c'est celle de la sauvegarde, pas votre mot de passe Home Assistant.":
    "The key does not decrypt this backup. Check it in the emergency kit: it is the key of the backup, not your Home Assistant password.",
  "Obtenir la sauvegarde": "Get the backup",
  "Dans Home Assistant : Paramètres › Système › Sauvegardes.":
    "In Home Assistant: Settings › System › Backups.",
  "« Sauvegarder maintenant », puis « Sauvegarde complète ».":
    "“Back up now”, then a full backup.",
  "Ouvrez la sauvegarde et choisissez « Télécharger ».":
    "Open the backup and choose “Download”.",
  "Envoyée, lecture en cours…": "Sent, being read…",
  "{sent} sur {total}": "{sent} of {total}",
  "Envoi de la sauvegarde": "Sending the backup",
  "L'historique des mesures, souvent la plus grosse partie, passe sans être lu.":
    "The history of measures, often the largest part, goes by unread.",
  Repris: "Taken over",
  "Module à installer": "Module to install",
  "À ajouter": "To add",
  "À reconnecter": "To reconnect",
  "Non géré": "Not supported",
  "Son adresse et ses accès sont repris":
    "Its address and access are taken over",
  "Le module est installé pendant l'import, avec ses accès":
    "The module is installed during the import, with its access",
  "Son compte est à reconnecter": "Its account is to be connected again",
  "À associer de nouveau avec Breezone": "To pair again with Breezone",
  "Son adresse ne peut pas être reprise": "Its address cannot be taken over",
  "Pas encore géré par Breezone": "Not supported by Breezone yet",
  "Breezone ne sait pas encore déplacer ce réseau. Gardez-le sur l'ancienne box en attendant, ou réappairez ses appareils avec le Zigbee de Breezone.":
    "Breezone cannot move this network yet. Keep it on the former box meanwhile, or pair its devices again with the Zigbee of Breezone.",
  "Pas encore": "Not yet",
  "Le réseau est dans la clé USB : il suffit de la brancher sur la machine de Breezone. Les clés de sécurité ne sont pas reprises, recopiez-les dans Z-Wave JS UI.":
    "The network is in the USB stick: just plug it into the machine of Breezone. The security keys are not taken over, copy them into Z-Wave JS UI.",
  "Déplacer la clé": "Move the stick",
  "Breezone s'ajoute comme box supplémentaire sur chaque appareil, sans rien retirer à l'ancienne. Il faut un code d'appairage par appareil.":
    "Breezone is added to each device as one more hub, taking nothing from the former one. It takes one pairing code per device.",
  "En parallèle": "Side by side",
  "Ce réseau ne peut pas être repris : ces appareils seront à réappairer avec le Zigbee de Breezone. La liste vous attendra à la fin.":
    "This network cannot be taken over: these devices are to be paired again with the Zigbee of Breezone. The list will be waiting at the end.",
  "À réappairer": "To pair again",
  "Le service « thread » n'a pas été trouvé : sans lui, les appareils Matter en Thread peuvent rester injoignables.":
    "The “thread” service was not found: without it, the Matter devices on Thread may stay out of reach.",
  "Il manque le conteneur Zigbee de Breezone : ajoutez le service « zigbee » et le volume « radio_setup » à votre docker-compose.yml.":
    "The Zigbee container of Breezone is missing: add the “zigbee” service and the “radio_setup” volume to your docker-compose.yml.",
  "Le conteneur Zigbee est là : reste à activer le Zigbee depuis le module Zigbee2MQTT.":
    "The Zigbee container is there: Zigbee is still to be turned on from the Zigbee2MQTT module.",
  "Il manque le conteneur Z-Wave de Breezone : ajoutez le service « radio » et le volume « radio_setup » à votre docker-compose.yml.":
    "The Z-Wave container of Breezone is missing: add the “radio” service and the “radio_setup” volume to your docker-compose.yml.",
  "Le conteneur Z-Wave est là : reste à activer le Z-Wave depuis le module MQTT.":
    "The Z-Wave container is there: Z-Wave is still to be turned on from the MQTT module.",
  "Les conteneurs « matter » et « thread » n'ont pas été trouvés : mettez COMPOSE_PROFILES=matter dans le fichier .env, puis ajoutez le module Matter. Il faut une machine Linux.":
    "The “matter” and “thread” containers were not found: set COMPOSE_PROFILES=matter in the .env file, then add the Matter module. It takes a Linux machine.",
  "Les conteneurs Matter sont là : reste à ajouter le module Matter.":
    "The Matter containers are there: the Matter module is still to be added.",
  "Breezone est prêt pour ce réseau.": "Breezone is ready for this network.",
  "l'historique des mesures": "the history of the measures",
  "les tableaux de bord": "the dashboards",
  "les modules complémentaires": "the add-ons",
  "appareils gérés sur {total}": "devices supported out of {total}",
  "intégrations gérées sur {total}": "integrations supported out of {total}",
  Intégrations: "Integrations",
  "Chacune devient un module Breezone.": "Each becomes a Breezone module.",
  "Réseaux radio": "Radio networks",
  "Une clé radio ne sert qu'à une box à la fois : ces réseaux ne se copient pas.":
    "A radio stick serves one box at a time: these networks cannot be copied.",
  "Pas repris": "Not taken over",
  "Mettre l'étage devant le nom de la pièce":
    "Put the floor before the name of the room",
  "existe déjà, fusionnée": "already exists, merged",
  "Intégrations et leurs appareils": "Integrations and their devices",
  "module installé": "module installed",
  "compte à reconnecter": "account to reconnect",
  "à associer": "to pair",
  "adresse à donner": "address to give",
  "Tout s'ajoute à cette maison, sans rien remplacer : un appareil que Breezone pilote déjà n'est pas ajouté une seconde fois.":
    "Everything is added to this home, replacing nothing: a device Breezone already drives is not added twice.",
  "Intégrations ajoutées avec leurs accès":
    "Integrations added with their access",
  "{n} sur {total}": "{n} of {total}",
  "Appareils rangés dans leurs pièces": "Devices put in their rooms",
  "en attente des appareils qui répondent": "waiting for the devices to answer",
  "Reconnecter {name}": "Reconnect {name}",
  "son accès ne se transfère pas : connectez-vous une fois":
    "its access does not carry over: sign in once",
  "Associer {name}": "Pair {name}",
  "à associer une fois avec Breezone": "to pair once with Breezone",
  Associer: "Pair",
  "Ajouter {name}": "Add {name}",
  "son adresse ne peut pas être reprise : cherchez-le sur le réseau":
    "its address cannot be taken over: search for it on the network",
  "Installer le module de {name}": "Install the module of {name}",
  "Ajouter {name} à la main": "Add {name} by hand",
  "Réseau Zigbee2MQTT": "Zigbee2MQTT network",
  "gardez-le sur l'ancienne box en attendant, ou réappairez ses appareils avec le Zigbee de Breezone":
    "keep it on the former box meanwhile, or pair its devices again with the Zigbee of Breezone",
  "Avec le Zigbee de Breezone": "With the Zigbee of Breezone",
  "Brancher la clé Z-Wave sur la machine de Breezone":
    "Plug the Z-Wave stick into the machine of Breezone",
  "quand vous arrêtez l'ancienne box": "when you stop the former box",
  "Breezone devient une box de plus sur chacun, l'ancienne les garde":
    "Breezone becomes one more hub on each, the former one keeps them",
  "Fait : {task}": "Done: {task}",
  "Voir la liste": "See the list",
  "L'import s'est arrêté avant la fin. Ce qui est ajouté reste : relancez-le avec la même sauvegarde pour prendre la suite.":
    "The import stopped before the end. What was added stays: start it again with the same backup to go on.",
  "Ce qu'il reste à faire": "What is left to do",
  "leurs appareils iront dans leur pièce dès qu'ils répondent, pendant sept jours":
    "their devices go to their rooms as soon as they answer, for seven days",
  automatique: "automatic",
  "Cette liste reste dans Réglages › Breezone.":
    "This list stays in Settings › Breezone.",
  "Aucun import": "No import",
  "Aucune maison n'a encore été importée ici.":
    "No home was imported here yet.",
  "Un administrateur peut importer une maison.":
    "An administrator can import a home.",
  "Import en cours…": "Import running…",
  "Vous pouvez quitter cette page : l'import continue, et le résultat vous attendra dans Réglages › Breezone.":
    "You can leave this page: the import goes on, and the result will be waiting in Settings › Breezone.",
  "Continuer en arrière-plan": "Go on in the background",
  "Import interrompu": "Import interrupted",
  "Votre maison est arrivée": "Your home has arrived",
  "L'ancienne box continue de fonctionner : arrêtez-la quand tout vous convient ici.":
    "The former box keeps working: stop it once everything suits you here.",
  "D'où venez-vous ?": "Where do you come from?",
  "Choisissez la box dont vous reprenez la maison.":
    "Choose the box whose home you are moving.",
  "Lecture de la sauvegarde…": "Reading the backup…",
  "Gardez cette page ouverte le temps de l'envoi.":
    "Keep this page open while the file is sent.",
  "Envoyez votre sauvegarde {box}": "Send the {box} backup",
  Analyser: "Analyse",
  "Voici ce que Breezone peut reprendre": "Here is what Breezone can take over",
  "Maison « {name} » de {box} {version}.": "Home “{name}” of {box} {version}.",
  "Rien n'est encore importé.": "Nothing is imported yet.",
  "Choisir quoi importer": "Choose what to import",
  "Que voulez-vous importer ?": "What do you want to import?",
  "Tout est coché, sauf ce qui demande une action de votre part.":
    "Everything is ticked, except what needs something from you.",
  Importer: "Import",
  "étape {n} sur {total}": "step {n} of {total}",
  "Voir lesquelles, et pourquoi": "See which ones, and why",
  "scènes et automatisations reprises sur {total}":
    "scenes and automations taken over out of {total}",
  "Ce qui n'est pas repris vous sera rappelé à la fin, pour le refaire si besoin.":
    "What is not taken over will be listed at the end, to make it again if needed.",
  "chacune devient une routine": "each becomes a routine",
  "{n} actions sur {total}": "{n} actions out of {total}",
  "importées désactivées, à vérifier avant de les activer":
    "imported disabled, to check before you enable them",
  "Routines et automatisations": "Routines and automations",
  "Revoir {n} scène": "Review {n} scene",
  "Revoir {n} scènes": "Review {n} scenes",
  "Ce qui n'a pas pu en être repris est à refaire si besoin":
    "What could not be taken over is to be made again if needed",
  "Revoir {n} automatisation, puis l'activer":
    "Review {n} automation, then enable it",
  "Revoir {n} automatisations, puis les activer":
    "Review {n} automations, then enable them",
  "Et {n} qui n'a pas pu être traduite, à refaire si besoin":
    "And {n} that could not be translated, to make again if needed",
  "Et {n} qui n'ont pas pu être traduites, à refaire si besoin":
    "And {n} that could not be translated, to make again if needed",
  "Elles sont arrivées désactivées": "They arrived disabled",
  "Pas de traduction possible, à refaire si besoin":
    "No translation possible, to make again if needed",
  "automatisation désactivée": "disabled automation",
  "automatisations désactivées": "disabled automations",
  "{n} scène ou automatisation attend ses appareils":
    "{n} scene or automation waits for its devices",
  "{n} scènes ou automatisations attendent leurs appareils":
    "{n} scenes or automations wait for their devices",
  "création dès que les appareils sont là, pendant trente jours":
    "made as soon as their devices are here, for thirty days",
  Automatisations: "Automations",
  routine: "routine",
  routines: "routines",
  "Demande d'intégrations : {names}": "Integration request: {names}",
  "Bonjour,": "Hello,",
  "Ces intégrations manquent dans Breezone :":
    "These integrations are missing in Breezone:",
  "Informations techniques, pour nous aider :":
    "Technical information, to help us:",
  "Scènes reprises": "Scenes taken over",
  "Automatisations reprises": "Automations taken over",
  "Intégrations gérées (module et version, appareils) :":
    "Supported integrations (module and version, devices):",
  "réseau radio": "radio network",
  "à reconnecter": "to reconnect",
  "Cette page n'a pas pu s'afficher": "This page could not be shown",
  "Breezone vient peut-être d'être mis à jour. Votre maison continue de fonctionner.":
    "Breezone may just have been updated. Your home keeps working.",
  "Recharger la page": "Reload the page",
  "Autres modules installés": "Other modules installed",
  Objet: "Subject",
  Message: "Message",
  "Message copié": "Message copied",
  "Demander des intégrations": "Request integrations",
  "Votre messagerie s'ouvre avec ce message. Rien ne part sans vous, et vous pouvez le modifier avant.":
    "Your mail app opens with this message. Nothing is sent without you, and you can change it first.",
  "Seulement des marques, des modèles, des versions et des nombres : ni nom de pièce ou d'appareil, ni adresse, ni identifiant.":
    "Only brands, models, versions and numbers: no room or device name, no address, no credentials.",
  "Ce message est long : votre messagerie en ouvre une version raccourcie. Pour tout envoyer, copiez-le.":
    "This message is long: your mail program opens a shortened version. To send it all, copy it.",
  "Copier le message": "Copy the message",
  "Ouvrir ma messagerie": "Open my mail app",
  "{n} intégration n'est pas encore gérée":
    "{n} integration is not supported yet",
  "{n} intégrations ne sont pas encore gérées":
    "{n} integrations are not supported yet",
  "Dites-le-nous : les plus demandées passent en premier.":
    "Tell us: the most requested come first.",
  "Demander cette intégration": "Request this integration",
  "Demander ces intégrations": "Request these integrations",
  "{n} intégration pas encore gérée": "{n} integration not supported yet",
  "{n} intégrations pas encore gérées": "{n} integrations not supported yet",
  "les plus demandées passent en premier": "the most requested come first",
  Demander: "Request",
  "{n} scène": "{n} scene",
  "{n} scènes": "{n} scenes",
  "{n} automatisation": "{n} automation",
  "{n} automatisations": "{n} automations",
  "pièce sur {floors} étages": "room on {floors} floors",
  "pièces sur {floors} étages": "rooms on {floors} floors",
  pièce: "room",
  pièces: "rooms",
  "Voir la dernière": "See the last one",
  "Voir les {n} autres": "See the {n} others",
  "{n} intégration": "{n} integration",
  "{n} intégrations": "{n} integrations",
  "{n} créée": "{n} created",
  "{n} créées": "{n} created",
  "{n} fusionnée": "{n} merged",
  "{n} fusionnées": "{n} merged",
  "Réappairer {n} appareil Zigbee": "Pair {n} Zigbee device again",
  "Réappairer {n} appareils Zigbee": "Pair {n} Zigbee devices again",
  "Ajouter {n} appareil Matter": "Add {n} Matter device",
  "Ajouter {n} appareils Matter": "Add {n} Matter devices",
  "Refaire {n} automatisation": "Make {n} automation again",
  "Refaire {n} automatisations": "Make {n} automations again",
  "appareil ajouté": "device added",
  "appareils ajoutés": "devices added",
  "rangé dans sa pièce": "put in its room",
  "rangés dans leur pièce": "put in their rooms",
  "{n} intégration était déjà dans cette maison : elle n'a pas été ajoutée une seconde fois.":
    "{n} integration was already in this home: it was not added twice.",
  "{n} intégrations étaient déjà dans cette maison : elles n'ont pas été ajoutées une seconde fois.":
    "{n} integrations were already in this home: they were not added twice.",
  "{n} module n'a pas encore répondu": "{n} module has not answered yet",
  "{n} modules n'ont pas encore répondu": "{n} modules have not answered yet",
  "Importer {n} appareil": "Import {n} device",
  "Importer {n} appareils": "Import {n} devices",
  "Votre ancienne box": "Your former box",
  "Importer depuis une autre box domotique":
    "Import from another home automation box",
  "S'ajoute à cette maison, sans rien remplacer.":
    "Added to this home, without replacing anything.",
  "{n} téléviseur": "{n} TV",
  "{n} téléviseurs": "{n} TVs",
  "Importer depuis une autre box": "Import from another box",
  "Dernier import le {date}": "Last import on {date}",
  "Mesures en {unit}": "Measures in {unit}",
  "Autres mesures": "Other measures",
  "Ne répond plus. Dernier relevé : {date}.":
    "No longer answers. Last reading: {date}.",
  "Ne répond plus.": "No longer answers.",
  "Dernier relevé {when}": "Last reading {when}",
  "Ouvrir ses commandes": "Open its controls",
  "Réglages de l'appareil": "Device settings",
  "Cette pièce n'est pas dans cette maison.": "This room is not in this home.",
  "Aucun appareil de cette pièce ne donne de mesure à tracer.":
    "No device in this room gives a measure to draw.",
  "Afficher aussi": "Also show",
  "Connecter le compte {name}": "Connect the {name} account",
  "Modèles compatibles": "Compatible models",
  "Les appareils trouvés sur votre réseau, ou par leur marque.":
    "The devices found on your network, or by their brand.",
  "Rechercher une marque ou un appareil": "Search for a brand or a device",
  Catégories: "Categories",
  "Trouvés sur votre réseau": "Found on your network",
  "Masquer les appareils déjà ajoutés": "Hide the devices already added",
  "Afficher les appareils déjà ajoutés ({n})":
    "Show the devices already added ({n})",
  "Tous les modules": "All modules",
  "Aucun module.": "No module.",
  "Ses appareils disparaissent de Breezone, avec leurs réglages, et son compte est oublié. Le matériel n'est pas modifié.":
    "Its devices disappear from Breezone, with their settings, and its account is forgotten. The hardware is not changed.",
  "Compte {name}": "{name} account",
  Service: "Service",
  Services: "Services",
  Climat: "Climate",
  "Son et TV": "Sound and TV",
  "Choisir l'offre du contrat": "Choose the contract's offer",
  "Débit, temps de réponse et coupures":
    "Download and upload speed, response time and outages",
  "Rechercher un bloc": "Search for a block",
  Coupure: "Outage",
  "Internet accessible": "Internet reachable",
  "Temps de réponse": "Response time",
  "Débit descendant": "Download",
  "Débit montant": "Upload",
  "Mesurer le débit": "Measure the speed",
  "Connexion internet": "Internet connection",
  "Télécommande du Fire TV (port 8080, comme l'application Fire TV d'Amazon) : appairé avec le code à 4 chiffres affiché sur le téléviseur, sans compte Amazon":
    "Remote of the Fire TV (port 8080, as Amazon's Fire TV app): paired with the 4-digit code the TV shows, without an Amazon account",
  "allumé ou en veille, applications installées ; avec le débogage ADB : application en cours et lecture":
    "on or in standby, apps installed; with ADB debugging: current app and playback",
  "allumage et mise en veille, application à lancer, touches de la télécommande":
    "wake and standby, app to open, remote keys",
  "Pour un état sûr, l'application en cours et les touches de volume, activez le débogage ADB (Paramètres › Ma Fire TV › Options pour les développeurs), puis répondez « Toujours autoriser » à la question affichée une seule fois sur le téléviseur. Sans lui, un Fire TV allumé avec sa télécommande peut rester affiché en veille.":
    "For a sure state, the current app and the volume keys, turn on ADB debugging (Settings › My Fire TV › Developer options), then answer “Always allow” to the question shown once on the TV. Without it, a Fire TV turned on with its remote may stay shown in standby.",
  "API locale de Kodi (HTTP) : sans compte":
    "Local API of Kodi (HTTP): no account",
  "Dans Kodi, autorisez d'abord le contrôle à distance via HTTP (Paramètres › Services › Contrôle). Breezone n'allume ni n'éteint la machine de Kodi.":
    "In Kodi, first allow remote control via HTTP (Settings › Services › Control). Breezone turns the machine of Kodi neither on nor off.",
  "API de votre serveur Jellyfin ou Emby, avec une clé API":
    "API of your Jellyfin or Emby server, with an API key",
  "Un lecteur n'est commandé que si son application est ouverte et accepte le contrôle à distance.":
    "A player can only be controlled while its app is open and accepts remote control.",
  "API locale de BluOS : sans compte": "Local API of BluOS: no account",
  "API locale du lecteur (HTTP) : sans compte":
    "Local API of the player (HTTP): no account",
  "API locale des enceintes Devialet (IP Control) : sans compte":
    "Local API of the Devialet speakers (IP Control): no account",
  "lecture et pause, volume, son coupé, morceau suivant et précédent, source":
    "play and pause, volume, mute, next and previous track, source",
  "Protocole local eISCP de l'ampli : sans compte":
    "Local eISCP protocol of the receiver: no account",
  "marche, volume, son coupé et entrée de chaque zone":
    "power, volume, mute and input of each zone",
  "allumer et mettre en veille, volume, son coupé, entrée, zone par zone":
    "turn on and put on standby, volume, mute, input, zone by zone",
  "Pour l'allumer depuis Breezone, activez la veille réseau dans les réglages de l'ampli.":
    "To turn it on from Breezone, turn on network standby in the settings of the receiver.",
  "API locale du boîtier, appairé avec son bouton":
    "Local API of the box, paired with its button",
  "marche, synchronisation, mode, intensité, luminosité, entrée HDMI":
    "power, sync, mode, intensity, brightness, HDMI input",
  "synchroniser les lumières ou non, mode, intensité, luminosité, entrée":
    "sync the lights or not, mode, intensity, brightness, input",
  "API HTTP locale de la borne go-e : sans compte":
    "Local HTTP API of the go-e charger: no account",
  "branché, en charge, puissance, énergie de la session et totale, intensité":
    "plugged in, charging, power, energy of the session and in total, current",
  "démarrer et arrêter la charge, intensité maximale":
    "start and stop charging, maximum current",
  "Activez d'abord « HTTP API v2 locale » dans l'application go-e (Internet, Paramètres avancés).":
    "First turn on “Local HTTP API v2” in the go-e app (Internet, Advanced settings).",
  "Protocole local UDP de la borne : sans compte":
    "Local UDP protocol of the charger: no account",
  "L'interrupteur DSW1.3 de la borne doit être sur ON : il active ses fonctions UDP. Une borne à badge attend encore son badge.":
    "Switch DSW1.3 of the charger must be on ON: it turns on its UDP functions. A charger with a card still waits for its card.",
  "API locale de votre serveur evcc": "Local API of your evcc server",
  "Ne connectez pas aussi à Breezone les compteurs et les bornes qu'evcc mesure déjà : ils compteraient deux fois.":
    "Do not also connect to Breezone the meters and chargers evcc already measures: they would count twice.",
  "Protocole local de l'onduleur (UDP 8899) : sans compte":
    "Local protocol of the inverter (UDP 8899): no account",
  "production solaire, réseau, batterie et son niveau, énergies":
    "solar production, grid, battery and its level, energies",
  "Lecteur réseau du port P1 du compteur (SlimmeLezer, ser2net), en TCP":
    "Network reader of the P1 port of the meter (SlimmeLezer, ser2net), over TCP",
  "Pour les compteurs néerlandais, belges et luxembourgeois. Le port P1 doit parfois être ouvert auprès du gestionnaire du réseau.":
    "For Dutch, Belgian and Luxembourg meters. The P1 port sometimes has to be opened by the network operator.",
  "Service en ligne Solcast, avec la clé de votre compte":
    "Solcast online service, with the key of your account",
  "selon la limite de demandes par jour du compte (10 pour un compte gratuit)":
    "according to the limit of requests a day of the account (10 for a free one)",
  "API de Tibber, avec le jeton de votre compte":
    "API of Tibber, with the token of your account",
  "en direct pour la puissance ; les prix, chaque jour":
    "live for the power; the prices, every day",
  "API locale du boîtier ESPSomfy RTS : sans compte":
    "Local API of the ESPSomfy RTS controller: no account",
  "position des volets, stores et portails, inclinaison des lames, groupes":
    "position of the shutters, blinds and gates, tilt of the slats, groups",
  "ouvrir, fermer, arrêter, position, inclinaison":
    "open, close, stop, position, tilt",
  "Les moteurs RTS ne répondent pas : la position est calculée par le boîtier, d'après les durées réglées dans son interface.":
    "RTS motors do not answer: the position is worked out by the controller, from the durations set in its own interface.",
  "API locale de la Connectivity Board 2 de la VMC : sans compte":
    "Local API of the Connectivity Board 2 of the unit: no account",
  "mode de ventilation, débit, CO₂, humidité et température des pièces":
    "ventilation mode, flow, CO₂, humidity and temperature of the rooms",
  "mode de ventilation": "ventilation mode",
  "API locale du pont Tedee, avec son jeton":
    "Local API of the Tedee bridge, with its token",
  "verrouillée ou non, porte ouverte ou fermée, batterie":
    "locked or not, door open or closed, battery",
  "verrouiller, déverrouiller, ouvrir la porte": "lock, unlock, open the door",
  "Il faut un pont Tedee Bridge : une serrure seule ne parle qu'en Bluetooth.":
    "A Tedee Bridge is needed: a lock alone only speaks Bluetooth.",
  "API locale du visiophone, avec un utilisateur créé dans son application":
    "Local API of the door station, with a user made in its app",
  "sonnerie et mouvement en temps réel, le reste toutes les 30 s":
    "ring and motion in real time, the rest every 30 s",
  "sonnerie, mouvement, image, direct vidéo":
    "ring, motion, picture, live video",
  "ouvrir la porte, allumer l'éclairage de nuit":
    "open the door, turn on the night light",
  "Protocole local du spa (Wi-Fi) : sans compte":
    "Local protocol of the spa (Wi-Fi): no account",
  "température de l'eau, consigne, chauffage, filtration, bulles, jets, désinfection, code d'erreur":
    "water temperature, setpoint, heating, filter, bubbles, jets, sanitizer, error code",
  "marche, consigne, chauffage, filtration, bulles, jets, désinfection":
    "power, setpoint, heating, filter, bubbles, jets, sanitizer",
  "API officielle d'Airthings, avec un client API de votre compte":
    "Official API of Airthings, with an API client of your account",
  "radon, CO₂, COV, particules, température, humidité, pression, bruit, batterie":
    "radon, CO₂, VOC, particles, temperature, humidity, pressure, noise, battery",
  "API officielle d'Hydrawise, avec la clé du compte":
    "Official API of Hydrawise, with the key of the account",
  "zones et arrosage en cours": "zones and watering in progress",
  "arroser une zone, arrêter l'arrosage": "water a zone, stop the watering",
  "Une zone allumée s'arrête seule après la durée réglée (15 minutes sinon). « Allumer toutes les prises » n'arrose jamais.":
    "A zone turned on stops by itself after the duration set (15 minutes otherwise). “Turn on all the plugs” never waters.",
  "Cloud de Flipr, avec le compte de son application":
    "Flipr cloud, with the account of its app",
  "température de l'eau, pH, chlore, redox, batterie ; état et mode de la prise Hub":
    "water temperature, pH, chlorine, redox, battery; state and mode of the Hub socket",
  "allumer et éteindre la prise Hub, son mode":
    "turn the Hub socket on and off, its mode",
  "L'analyseur ne mesure l'eau que quelques fois par jour.":
    "The analyser only measures the water a few times a day.",
  "API officielle d'iopool, avec la clé de son application":
    "Official API of iopool, with the key of its app",
  "température de l'eau, pH, redox, durée de filtration conseillée, action à faire":
    "water temperature, pH, redox, advised filtration time, action needed",
  "Service en ligne de Météo-France, sans compte":
    "Météo-France online service, no account",
  "pluie dans l'heure, vigilance du département":
    "rain within the hour, weather warnings of the department",
  "En France seulement. La pluie dans l'heure ne couvre pas tout le territoire.":
    "In France only. The rain within the hour does not cover the whole territory.",
  "ce qui est lu, lecture ou pause, volume, son coupé":
    "what plays, playing or paused, volume, mute",
  "volume, son coupé, lecture et pause, touches de la télécommande":
    "volume, mute, play and pause, keys of the remote control",
  "les lecteurs connectés au serveur : ce qui est lu, lecture ou pause, volume":
    "the players connected to the server: what plays, playing or paused, volume",
  "lecture ou pause, volume, son coupé, titre, artiste, album, position":
    "playing or paused, volume, mute, title, artist, album, position",
  "lecture ou pause, volume, son coupé, titre, artiste, album, pochette":
    "playing or paused, volume, mute, title, artist, album, cover",
  "lecture et pause, volume, son coupé, morceau suivant et précédent, position, préréglages et entrées":
    "play and pause, volume, mute, next and previous track, position, presets and inputs",
  "ses bornes et leur mode de charge, la production solaire, le réseau et la batterie":
    "its chargers and their charge mode, the solar production, the grid and the battery",
  "démarrer et arrêter la charge, mode, intensité maximale, limite de charge du véhicule":
    "start and stop charging, mode, maximum current, charge limit of the vehicle",
  "puissance consommée et injectée, énergie prise et rendue, phases, gaz et eau":
    "power drawn and fed in, energy taken and given back, phases, gas and water",
  "prix de votre contrat ; avec un Tibber Pulse, puissance de la maison":
    "prices of your contract; with a Tibber Pulse, power of the home",
  "Recherche du serveur Matter…": "Looking for the Matter server…",
  "Le serveur Matter n'a pas été trouvé sur la machine de Breezone. Pour l'y installer : mettez COMPOSE_PROFILES=matter dans le fichier .env, puis relancez Breezone. S'il tourne ailleurs, indiquez son adresse.":
    "The Matter server was not found on Breezone's machine. To install it there: set COMPOSE_PROFILES=matter in the .env file, then restart Breezone. If it runs elsewhere, enter its address.",
  "API locale de Freebox OS, acceptée une fois sur l'écran de la box, sans compte":
    "Local API of Freebox OS, accepted once on the screen of the box, without an account",
  "téléphones présents, connexion Internet et débits en cours, Wi-Fi ; sur une Freebox Delta, contacts de porte, détecteurs de mouvement, volets et alarme":
    "phones present, Internet connection and current rates, Wi-Fi; on a Freebox Delta, door contacts, motion detectors, shutters and alarm",
  "Wi-Fi ; volets et alarme d'une Freebox Delta":
    "Wi-Fi; shutters and alarm of a Freebox Delta",
  "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone. Pour couper le Wi-Fi et commander la maison, cochez « Modification des réglages de la Freebox » et « Gestion de l'alarme et maison connectée » pour Breezone dans Freebox OS › Paramètres › Gestion des accès › Applications.":
    "One presence per phone followed. Unless you choose, they are the phones connected when it is added; you can give other devices by their name in the box. A phone asleep leaves the Wi-Fi at times: it is away only after 5 minutes, which can be set. Keep a fixed Wi-Fi address (not a “rotating private” one) for this network on the phone. To switch the Wi-Fi and drive the home, tick “Modification des réglages de la Freebox” and “Gestion de l'alarme et maison connectée” for Breezone in Freebox OS › Paramètres › Gestion des accès › Applications.",
  "Interface locale de la Livebox, avec le mot de passe administrateur de sa page web":
    "Local interface of the Livebox, with the administrator password of its web page",
  "téléphones présents, connexion Internet, Wi-Fi et Wi-Fi des invités":
    "phones present, Internet connection, Wi-Fi and guest Wi-Fi",
  "Wi-Fi et Wi-Fi des invités": "Wi-Fi and guest Wi-Fi",
  "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone.":
    "One presence per phone followed. Unless you choose, they are the phones connected when it is added; you can give other devices by their name in the box. A phone asleep leaves the Wi-Fi at times: it is away only after 5 minutes, which can be set. Keep a fixed Wi-Fi address (not a “rotating private” one) for this network on the phone.",
  "API locale de UniFi Network, avec une clé d'API de la console ou un utilisateur local":
    "Local API of UniFi Network, with an API key of the console or a local user",
  "appareils présents, connexion Internet et débits en cours (avec une passerelle UniFi), état de chaque réseau Wi-Fi":
    "devices present, Internet connection and current rates (with a UniFi gateway), state of each Wi-Fi network",
  "chaque réseau Wi-Fi, à activer ou couper":
    "each Wi-Fi network, switched on and off",
  "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone. L'utilisateur local doit être administrateur de Network, sans double authentification.":
    "One presence per phone followed. Unless you choose, they are the phones connected when it is added; you can give other devices by their name in the box. A phone asleep leaves the Wi-Fi at times: it is away only after 5 minutes, which can be set. Keep a fixed Wi-Fi address (not a “rotating private” one) for this network on the phone. The local user must be an administrator of Network, without two-factor sign-in.",
  "Interfaces locales de la FRITZ!Box, avec un utilisateur de la box":
    "Local interfaces of the FRITZ!Box, with a user of the box",
  "téléphones présents, connexion Internet et débits en cours, Wi-Fi invité ; prises FRITZ!DECT avec leur puissance et leur consommation, têtes thermostatiques, volets, ampoules, contacts de porte et de fenêtre, température et humidité":
    "phones present, Internet connection and current rates, guest Wi-Fi; FRITZ!DECT plugs with their power and consumption, radiator valves, shutters, bulbs, door and window contacts, temperature and humidity",
  "Wi-Fi invité, marche et arrêt des prises, consigne et arrêt des thermostats, position des volets, ampoules (intensité, blanc, couleur)":
    "guest Wi-Fi, plugs on and off, setpoint and stop of the thermostats, position of the shutters, bulbs (brightness, white, colour)",
  "Dans la FRITZ!Box (Système › Utilisateurs FRITZ!Box), donnez à l'utilisateur le droit « Paramètres FRITZ!Box » pour le réseau, et le droit « Smart Home » pour les appareils FRITZ!DECT : avec un seul des deux, vous n'aurez que cette partie. Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone.":
    "In the FRITZ!Box (System › FRITZ!Box Users), give the user the right “FRITZ!Box Settings” for the network, and the right “Smart Home” for the FRITZ!DECT devices: with only one, you get only that part. One presence per phone followed. Unless you choose, they are the phones connected when it is added; you can give other devices by their name in the box. A phone asleep leaves the Wi-Fi at times: it is away only after 5 minutes, which can be set. Keep a fixed Wi-Fi address (not a “rotating private” one) for this network on the phone.",
  "Cliquez sur « Ajouter », puis appuyez sur le bouton du bridge Nuki dans les 30 secondes.":
    "Click “Add”, then press the button of the Nuki bridge within 30 seconds.",
  "Maintenez le bouton marche du contrôleur Nanoleaf 5 à 7 secondes, jusqu'à ce que ses voyants clignotent, puis cliquez sur « Ajouter » dans les 30 secondes.":
    "Hold the power button of the Nanoleaf controller for 5 to 7 seconds, until its lights flash, then click “Add” within 30 seconds.",
  "Débranchez le Bond Bridge, rebranchez-le, puis cliquez sur « Ajouter » dans les 10 minutes.":
    "Unplug the Bond Bridge, plug it back in, then click “Add” within 10 minutes.",
  "Maintenez le bouton de la Sync Box environ 3 secondes, jusqu'à ce que son voyant clignote en vert, puis cliquez sur « Ajouter ».":
    "Hold the button of the Sync Box for about 3 seconds, until its light blinks green, then click “Add”.",
  "Cliquez sur « Ajouter », puis acceptez Breezone sur l'écran de la Freebox dans les 40 secondes, avec la flèche ou ✓.":
    "Click “Add”, then accept Breezone on the screen of the Freebox within 40 seconds, with the arrow or ✓.",
  "API officielle de Miele, avec le compte de l'appli Miele":
    "Official API of Miele, with the account of the Miele app",
  "état et temps restant du programme, porte, énergie et eau du programme, températures des réfrigérateurs et des fours, fin de programme":
    "state and time left of the program, door, energy and water of the program, temperatures of the fridges and ovens, end of program",
  "départ, pause et arrêt des lave-linge, sèche-linge et lave-vaisselle, consigne des réfrigérateurs, lumière, aspirateurs robots":
    "start, pause and stop of the washing machines, dryers and dishwashers, setpoint of the fridges, light, robot vacuums",
  "Pour lancer un appareil, activez le démarrage à distance sur l'appareil et préparez-y le programme. Ce qui chauffe (four, table de cuisson) n'est jamais mis en marche par Breezone.":
    "To start an appliance, turn on the remote start on it and prepare the program there. What heats (oven, hob) is never switched on by Breezone.",
  "Cloud de VeSync, avec le compte de l'appli":
    "Cloud of VeSync, with the account of the app",
  "marche et arrêt, vitesse, mode, particules fines, filtre, humidité, réservoir d'eau, puissance et consommation des prises":
    "on and off, speed, mode, fine particles, filter, humidity, water tank, power and consumption of the plugs",
  "marche et arrêt, vitesse, mode, humidité voulue, écran, sécurité enfants":
    "on and off, speed, mode, humidity wanted, display, child lock",
  "Purificateurs, humidificateurs et ventilateur colonne Levoit, prises Etekcity. VeSync limite le nombre d'appels par jour : un changement fait dans l'appli arrive en une minute.":
    "Levoit purifiers, humidifiers and tower fan, Etekcity plugs. VeSync limits the calls per day: a change made in the app comes within a minute.",
  "Réseau local, avec le mot de passe de chaque robot que le compte iRobot donne une fois":
    "Local network, with the password of each robot the iRobot account gives once",
  "état, batterie, erreur, surface et durée du nettoyage":
    "state, battery, error, area and duration of the cleaning",
  "lancer, mettre en pause, arrêter, renvoyer à la base, localiser":
    "start, pause, stop, send back to the dock, locate",
  "Un robot n'accepte qu'une connexion locale : fermez les autres applications domotiques qui l'utilisent. L'appli iRobot continue de fonctionner. Les Roomba sans Wi-Fi ne sont pas pris en charge.":
    "A robot accepts a single local connection: close the other home automation apps that use it. The iRobot app keeps working. Roombas without Wi-Fi are not supported.",
  "Cloud de Dreame, avec le compte de l'appli Dreamehome":
    "Cloud of Dreame, with the account of the Dreamehome app",
  "Un robot relié à l'appli Mi Home n'est pas dans le compte Dreame : reliez-le d'abord à l'appli Dreamehome. Le lavage du sol et le nettoyage pièce par pièce se règlent dans l'appli.":
    "A robot linked to the Mi Home app is not in the Dreame account: link it to the Dreamehome app first. Mopping and room by room cleaning are set in the app.",
  "L'électroménager Miele relié à l'appli Miele : état et temps restant, porte, énergie et eau d'un programme, et sa fin pour les automatismes.":
    "The Miele appliances linked to the Miele app: state and time left, door, energy and water of a program, and its end for the automations.",
  "Sur developer.miele.com, demandez un accès (« Get involved ») avec l'e-mail du compte Miele : Miele envoie un ID client et un secret.":
    "On developer.miele.com, ask for an access (“Get involved”) with the e-mail of the Miele account: Miele sends a client ID and a secret.",
  "Désactivé : le module Miele s'arrête, les appareils gardent leur dernier état.":
    "Off: the Miele module stops, the devices keep their last state.",
  "Le compte de l'appli VeSync, pour vos purificateurs, humidificateurs et ventilateurs Levoit et vos prises Etekcity. Breezone garde le mot de passe sous la forme que l'appli envoie, jamais en clair.":
    "The account of the VeSync app, for your Levoit purifiers, humidifiers and fans and your Etekcity plugs. Breezone keeps the password in the form the app sends, never in clear.",
  "Saisissez l'e-mail et le mot de passe du compte VeSync, et le pays du compte s'il n'est pas en France.":
    "Type the e-mail and the password of the VeSync account, and the country of the account if it is not in France.",
  "Désactivé : le module VeSync s'arrête, les appareils gardent leur dernier état.":
    "Off: the VeSync module stops, the devices keep their last state.",
  "E-mail du compte VeSync": "E-mail of the VeSync account",
  "Le compte de l'appli iRobot, qui donne une fois le mot de passe de chaque robot. Breezone les pilote ensuite sur le réseau local, et ne garde pas le mot de passe du compte.":
    "The account of the iRobot app, which gives once the password of each robot. Breezone then drives them on the local network, and does not keep the password of the account.",
  "Saisissez l'e-mail et le mot de passe du compte iRobot, et le pays du compte s'il n'est pas en France.":
    "Type the e-mail and the password of the iRobot account, and the country of the account if it is not in France.",
  "Breezone trouve les robots sur le réseau : ils doivent être allumés et sur le même réseau. Ils apparaissent dans Prises et télécommandes.":
    "Breezone finds the robots on the network: they must be on and on the same network. They appear in Plugs and remotes.",
  "Après l'ajout d'un robot dans l'appli iRobot, connectez à nouveau le compte ici.":
    "After adding a robot in the iRobot app, connect the account here again.",
  "Désactivé : le module iRobot Roomba s'arrête, les robots gardent leur dernier état.":
    "Off: the iRobot Roomba module stops, the robots keep their last state.",
  "E-mail du compte iRobot": "E-mail of the iRobot account",
  "Adresse IP du robot, seulement s'il n'est pas trouvé":
    "IP address of the robot, only when it is not found",
  "Le compte de l'appli Dreamehome, pour piloter vos aspirateurs robots Dreame. Breezone garde le mot de passe sous la forme que l'appli envoie, jamais en clair.":
    "The account of the Dreamehome app, to drive your Dreame robot vacuums. Breezone keeps the password in the form the app sends, never in clear.",
  "Saisissez l'e-mail et le mot de passe du compte Dreame, et le pays du compte s'il n'est pas en France.":
    "Type the e-mail and the password of the Dreame account, and the country of the account if it is not in France.",
  "Un compte ouvert avec Google, Apple ou Facebook n'a pas de mot de passe : donnez-lui-en un dans l'appli. Les aspirateurs apparaissent dans Prises et télécommandes.":
    "An account opened with Google, Apple or Facebook has no password: give it one in the app. The vacuums appear in Plugs and remotes.",
  "Désactivé : le module Dreame s'arrête, les aspirateurs gardent leur dernier état.":
    "Off: the Dreame module stops, the vacuums keep their last state.",
  "E-mail du compte Dreame": "E-mail of the Dreame account",
  "Modbus TCP sur le réseau local (port 1502 ou 502) : sans compte":
    "Modbus TCP on the local network (port 1502 or 502): no account",
  "production et énergie de l'onduleur, puissance et énergies du compteur, charge et puissance de la batterie":
    "production and energy of the inverter, power and energies of the meter, charge and power of the battery",
  "Modbus TCP est désactivé d'origine. Votre installateur l'active avec SetApp (Communication › Modbus TCP) ; sur un onduleur à écran, dans son menu Communication › LAN. L'onduleur n'accepte qu'une connexion à la fois : si un autre logiciel le lit déjà en Modbus TCP, arrêtez-le.":
    "Modbus TCP is off at first. Your installer turns it on with SetApp (Commissioning › Site Communication › Modbus TCP); on an inverter with a screen, in its menu Communication › LAN Conf. The inverter accepts one connection at a time: if another program already reads it over Modbus TCP, stop it.",
  "Modbus TCP sur le réseau local, par le module SDongle ou le Wi-Fi de l'onduleur : sans compte":
    "Modbus TCP on the local network, through the SDongle or the Wi-Fi of the inverter: no account",
  "mode de la batterie : autoconsommation, heures creuses, tout au réseau":
    "battery mode: self-consumption, off-peak hours, all to the grid",
  "Activez Modbus TCP « sans restriction » avec l'application FusionSolar, connectée au Wi-Fi de l'onduleur avec le compte installateur (Paramètres › Paramètres de communication › Modbus TCP). L'onduleur n'accepte qu'une connexion à la fois : si un autre logiciel le lit déjà en Modbus TCP, arrêtez-le.":
    "Turn on Modbus TCP “without restriction” with the FusionSolar app, connected to the Wi-Fi of the inverter with the installer account (Settings › Communication configuration › Dongle parameter settings › Modbus TCP). The inverter accepts one connection at a time: if another program already reads it over Modbus TCP, stop it.",
  "Protocole local du boîtier Solarman (port 8899) : sans compte":
    "Local protocol of the Solarman logger (port 8899): no account",
  "production et énergie de l'onduleur, chaque entrée de panneaux, réseau, charge et puissance de la batterie":
    "production and energy of the inverter, each panel input, grid, charge and power of the battery",
  "L'onduleur et son boîtier sont trouvés et reconnus tout seuls. S'il ne l'est pas, choisissez-le dans la liste. Sans batterie, le boîtier s'éteint la nuit avec l'onduleur. Pour un micro-onduleur Deye, prenez le module Deye.":
    "The inverter and its logger are found and recognized by themselves. If yours is not, choose it in the list. Without a battery, the logger goes off at night with the inverter. For a Deye micro-inverter, take the Deye module.",
  "API locale de l'EZ1, ou protocole local de la passerelle ECU : sans compte":
    "Local API of the EZ1, or local protocol of the ECU gateway: no account",
  "production et énergie de l'onduleur, chaque panneau":
    "production and energy of the inverter, each panel",
  "marche et puissance maximale d'un EZ1":
    "on and off, and maximum power of an EZ1",
  "EZ1 : activez le « mode local » en continu dans l'application AP EasyPower. ECU : aucune préparation. L'onduleur s'éteint la nuit. Une passerelle ECU se lit toutes les 5 minutes : elle ne se met pas à jour plus souvent.":
    "EZ1: turn on the continuous “local mode” in the AP EasyPower app. ECU: nothing to prepare. The inverter goes off at night. An ECU gateway is read every 5 minutes: it does not update more often.",
  "API locale de la batterie (UDP, port 30000) : sans compte":
    "Local API of the battery (UDP, port 30000): no account",
  "toutes les 60 s": "every 60 s",
  "charge et puissance de la batterie, compteur du réseau":
    "charge and power of the battery, grid meter",
  "mode de la batterie, puissance de charge ou de décharge imposée":
    "battery mode, imposed charge or discharge power",
  "Activez d'abord l'API locale (« Open API ») dans l'application Marstek, port 30000. Le mode « Puissance imposée » dure tant que Breezone tourne : s'il s'arrête, la batterie revient à l'arrêt au bout de quelques minutes. Le mode manuel à horaires se règle dans l'application Marstek.":
    "First turn on the local API (“Open API”) in the Marstek app, port 30000. The mode “Imposed power” lasts as long as Breezone runs: if it stops, the battery stops after some minutes. The manual mode with hours is set in the Marstek app.",
  "API locale de la batterie : sans compte":
    "Local API of the battery: no account",
  "charge et puissance de la batterie, panneaux, sortie vers la maison":
    "charge and power of the battery, panels, output to the home",
  "sens (charge ou décharge), puissances, charge minimale et maximale":
    "direction (charge or discharge), powers, minimum and maximum charge",
  "Si la batterie ne répond pas : dans l'application Zendure, ajoutez-lui un gestionnaire d'énergie (HEMS), puis quittez-le ; son accès local s'active. Les anciens Hub, Hyper et Ace n'ont pas d'accès local.":
    "If the battery does not answer: in the Zendure app, add it to an energy manager (HEMS), then leave it; its local access turns on. The older Hub, Hyper and Ace have no local access.",
  "Sortie client (TIC) du compteur, par un lecteur du réseau local : sans compte":
    "Customer output (TIC) of the meter, through a reader on the local network: no account",
  "en direct, à chaque trame du compteur": "live, at each frame of the meter",
  "puissance, énergie par tarif, tarif en cours, couleurs Tempo du jour et du lendemain":
    "power, energy by tariff, current tariff, Tempo colors of today and tomorrow",
  "Il faut un lecteur branché sur les bornes I1 et I2 du compteur, qui envoie ses trames en TCP. Le mode du compteur, historique ou standard, est reconnu tout seul. Le mode standard, plus complet (tension, injection solaire), se demande gratuitement à votre fournisseur.":
    "It takes a reader wired to the terminals I1 and I2 of the meter, which sends its frames over TCP. The mode of the meter, historical or standard, is recognized by itself. The standard mode, which tells more (voltage, solar feed-in), is free to ask your supplier.",
  "Page web de l'onduleur avec son mot de passe, ou Modbus TCP, sur le réseau local":
    "Web page of the inverter with its password, or Modbus TCP, on the local network",
  "production et énergie de l'onduleur, puissance et énergies du réseau, charge et puissance de la batterie":
    "production and energy of the inverter, power and energies of the grid, charge and power of the battery",
  "Avec le mot de passe « Utilisateur » de la page web de l'onduleur, il n'y a rien à activer. Sans lui, l'installateur doit activer Modbus TCP. Le Sunny Home Manager et l'Energy Meter sont lus à travers l'onduleur.":
    "With the “User” password of the web page of the inverter, there is nothing to turn on. Without it, the installer has to turn on Modbus TCP. The Sunny Home Manager and the Energy Meter are read through the inverter.",
  "Modbus TCP sur le réseau local": "Modbus TCP on the local network",
  "les registres de votre liste ; puissance et énergies d'un compteur Eastron":
    "the registers of your list; power and energies of an Eastron meter",
  "les registres marqués « écriture »": "the registers marked “write”",
  "Pour qui connaît la table Modbus de son appareil. Seuls les registres marqués « écriture » peuvent changer. Un appareil RS-485 passe par une passerelle vers Modbus TCP.":
    "For those who know the Modbus table of their device. Only the registers marked “write” can change. An RS-485 device goes through a gateway to Modbus TCP.",
  "API locale de la Bbox, avec le mot de passe administrateur de sa page web":
    "Local API of the Bbox, with the administrator password of its web page",
  "API locale de la SFR Box, avec le mot de passe administrateur de sa page web":
    "Local API of the SFR Box, with the administrator password of its web page",
  "téléphones présents, connexion Internet et débits de la ligne":
    "phones present, Internet connection and rates of the line",
  "Le compte My Renault, MyDacia ou Alpine, pour la batterie, l'autonomie et la charge de votre voiture.":
    "The My Renault, MyDacia or Alpine account, for the battery, the range and the charge of your car.",
  "Saisissez l'e-mail et le mot de passe du compte, puis connectez.":
    "Type the e-mail and the password of the account, then connect.",
  "Si Renault envoie un code par e-mail, saisissez-le dans « Code », puis connectez à nouveau.":
    "If Renault sends a code by e-mail, type it in “Code”, then connect again.",
  "Désactivé : le module Renault s'arrête, la voiture garde son dernier état.":
    "Off: the Renault module stops, the car keeps its last state.",
  "Le compte Bluelink ou Kia Connect (Europe), pour la batterie, la charge et les commandes de votre voiture.":
    "The Bluelink or Kia Connect account (Europe), for the battery, the charge and the commands of your car.",
  "Choisissez la marque, puis saisissez l'e-mail et le mot de passe de son application.":
    "Choose the brand, then type the e-mail and the password of its app.",
  "Désactivé : le module Hyundai, Kia s'arrête, la voiture garde son dernier état.":
    "Off: the Hyundai, Kia module stops, the car keeps its last state.",
  "Votre Tesla et votre Powerwall par Teslemetry ou Tessie. Tesla n'ouvre ses voitures qu'à des serveurs publics : ces services payants font le lien.":
    "Your Tesla and your Powerwall through Teslemetry or Tessie. Tesla only opens its cars to public servers: these paid services make the link.",
  "Créez un compte chez l'un des deux services et reliez-y votre compte Tesla.":
    "Create an account with one of the two services and link your Tesla account to it.",
  "Créez-y un jeton d'accès, avec les droits sur la voiture et sur l'énergie, puis copiez-le ici.":
    "Create an access token there, with the rights on the car and on the energy, then copy it here.",
  "Désactivé : le module Tesla s'arrête, la voiture garde son dernier état.":
    "Off: the Tesla module stops, the car keeps its last state.",
  "L'API officielle d'EcoFlow, pour vos stations, batteries et prises.":
    "The official API of EcoFlow, for your power stations, batteries and plugs.",
  "Sur le site développeur d'EcoFlow, demandez un accès avec le compte de l'application. EcoFlow répond par e-mail en quelques jours.":
    "On the developer site of EcoFlow, ask for an access with the account of the app. EcoFlow answers by e-mail within a few days.",
  "Créez-y une clé, puis copiez ici ses deux parties.":
    "Create a key there, then copy its two parts here.",
  "L'API officielle de Viessmann, pour les chaudières et pompes à chaleur de l'appli ViCare.":
    "The official API of Viessmann, for the boilers and heat pumps of the ViCare app.",
  "Sur le portail développeur de Viessmann, avec le compte ViCare, créez un client gratuit (« My Dashboard » › « Add ») : adresse de redirection https://192.0.2.1/breezone, Google reCAPTCHA désactivé.":
    "On the developer portal of Viessmann, with the ViCare account, create a free client (“My Dashboard” › “Add”): redirect address https://192.0.2.1/breezone, Google reCAPTCHA off.",
  "Copiez ici son ID client et connectez : Breezone donne le lien d'autorisation à ouvrir.":
    "Copy its client id here and connect: Breezone gives the authorisation link to open.",
  "Donnez votre accord : le navigateur va ensuite sur une page qui ne s'affiche pas. Copiez son adresse dans « Code » et connectez à nouveau.":
    "Give your agreement: the browser then goes to a page that does not show. Copy its address in “Code” and connect again.",
  "L'API officielle de Gardena, pour l'arrosage, la tondeuse, les prises et les sondes du jardin.":
    "The official API of Gardena, for the watering, the mower, the sockets and the sensors of the garden.",
  "Sur developer.husqvarnagroup.cloud, avec le compte de l'appli Gardena, créez une application gratuite.":
    "On developer.husqvarnagroup.cloud, with the account of the Gardena app, create a free application.",
  "Reliez-lui « Authentication API » et « GARDENA smart system API », puis copiez ici sa clé et son secret.":
    "Connect “Authentication API” and “GARDENA smart system API” to it, then copy its key and its secret here.",
  "Le compte Ondilo, par l'API officielle, pour l'analyseur de votre piscine ou de votre spa.":
    "The Ondilo account, through the official API, for the analyser of your pool or spa.",
  "Ouvrez le lien d'autorisation ci-dessous et connectez-vous avec le compte de l'appli ICO.":
    "Open the authorisation link below and sign in with the account of the ICO app.",
  "Le navigateur va ensuite sur une page qui ne s'affiche pas : copiez son adresse dans « Code », puis connectez.":
    "The browser then goes to a page that does not show: copy its address in “Code”, then connect.",
  "ce lien": "this link",
  "Compte My Renault, MyDacia ou Alpine (cloud)":
    "My Renault, MyDacia or Alpine account (cloud)",
  "toutes les 10 min, plus souvent après une commande":
    "every 10 min, more often after a command",
  "batterie, autonomie, branchement, puissance de charge, kilométrage, portes":
    "battery, range, plug, charge power, mileage, doors",
  "lancer la charge et la climatisation ; limite de charge des modèles récents":
    "start the charge and the climate control; charge limit of the recent models",
  "Europe seulement. La plupart des modèles acceptent de lancer la charge, pas de l'arrêter : Breezone n'affiche que ce que la voiture accepte. Une voiture donne ses valeurs quand elle veut : elles peuvent dater de quelques minutes.":
    "Europe only. Most models accept to start the charge, not to stop it: Breezone only shows what the car accepts. A car gives its values when it wants: they can be some minutes old.",
  "Compte Bluelink ou Kia Connect (cloud)":
    "Bluelink or Kia Connect account (cloud)",
  "toutes les 15 min, plus souvent après une commande":
    "every 15 min, more often after a command",
  "batterie, autonomie, charge, climatisation, portes et vitres, kilométrage":
    "battery, range, charge, climate control, doors and windows, mileage",
  "verrouillage, charge et sa limite, climatisation":
    "lock, charge and its limit, climate control",
  "Europe seulement. Breezone lit le dernier état envoyé par la voiture et ne la réveille pas, pour ménager sa batterie. Les commandes demandent souvent le code PIN de l'application.":
    "Europe only. Breezone reads the last state the car sent and does not wake it up, to spare its battery. The commands often ask for the PIN of the app.",
  "API officielle de Viessmann, avec le compte ViCare":
    "Official API of Viessmann, with the ViCare account",
  "toutes les 2 min": "every 2 min",
  "circuits de chauffage, eau chaude, températures, compresseur et brûleur, énergies, batterie et panneaux":
    "heating circuits, hot water, temperatures, compressor and burner, energies, battery and panels",
  "mode et consigne de chaque circuit, eau chaude, ventilation":
    "mode and setpoint of each circuit, hot water, ventilation",
  "Viessmann accepte 1 450 lectures par jour : Breezone lit toutes les 2 minutes, plus rarement avec plusieurs passerelles. Certaines mesures ne sont données qu'avec une offre payante de Viessmann.":
    "Viessmann accepts 1,450 readings a day: Breezone reads every 2 minutes, less often with several gateways. Some measures are only given with a paid plan of Viessmann.",
  "API officielle d'Ondilo, avec le compte de l'appli ICO":
    "Official API of Ondilo, with the account of the ICO app",
  "température, pH, redox, sel, batterie, conseil en cours":
    "temperature, pH, redox, salt, battery, current advice",
  "L'analyseur mesure une fois par heure environ. Breezone ne règle rien : il montre les mesures et les conseils.":
    "The analyser measures about once an hour. Breezone sets nothing: it shows the measures and the advice.",
  "API officielle de Gardena, avec le compte de l'appli":
    "Official API of Gardena, with the account of the app",
  "vannes, tondeuse, prises, humidité et température du sol, batteries":
    "valves, mower, sockets, humidity and temperature of the soil, batteries",
  "arrosage et sa durée, tondeuse, prises":
    "watering and its duration, mower, sockets",
  "Gardena accepte 700 appels par semaine : les changements arrivent en direct, sans être redemandés. L'arrosage lancé d'ici dure ce que vous avez réglé, 30 minutes au départ, puis s'arrête seul.":
    "Gardena accepts 700 calls a week: the changes come live, without being asked again. A watering started from here lasts what you have set, 30 minutes at first, then stops by itself.",
  "API officielle d'EcoFlow, avec une clé gratuite":
    "Official API of EcoFlow, with a free key",
  "charge et puissance de la batterie, panneaux, réseau, consommation":
    "charge and power of the battery, panels, grid, consumption",
  "sorties, limites de charge et de décharge, puissance envoyée à la maison":
    "outputs, charge and discharge limits, power sent to the home",
  "EcoFlow n'ouvre pas ses appareils sur le réseau local. Seuls les appareils allumés et connectés apparaissent. Chaque famille donne ce qu'elle sait : certaines ne se lisent qu'en partie.":
    "EcoFlow does not open its devices on the local network. Only the devices that are on and connected appear. Each family gives what it knows: some are read only in part.",
  "Compte Teslemetry ou Tessie (cloud, payant)":
    "Teslemetry or Tessie account (cloud, paid)",
  "voiture : 15 min, 5 min en charge ; maison : 2 min":
    "car: 15 min, 5 min while charging; home: 2 min",
  "batterie, autonomie, charge, températures, portes ; Powerwall, panneaux, réseau":
    "battery, range, charge, temperatures, doors; Powerwall, panels, grid",
  "charge et sa limite, climatisation, verrouillage, klaxon, phares ; mode et réserve du Powerwall":
    "charge and its limit, climate control, lock, horn, lights; mode and reserve of the Powerwall",
  "Breezone ne réveille jamais la voiture pour la lire : endormie, elle garde son dernier état. Une commande, elle, la réveille. Teslemetry et Tessie sont payants et comptent les lectures. Un Powerwall 2 se lit sans abonnement avec le module Tesla Powerwall.":
    "Breezone never wakes the car up to read it: asleep, it keeps its last state. A command does wake it up. Teslemetry and Tessie are paid and count the readings. A Powerwall 2 is read without a subscription with the Tesla Powerwall module.",
  "Page web locale du Gateway, avec son mot de passe":
    "Local web page of the Gateway, with its password",
  "charge et puissance de la batterie, réseau, panneaux, maison, présence du réseau électrique":
    "charge and power of the battery, grid, panels, home, whether the grid is there",
  "Powerwall 2 et Powerwall+ seulement : le Powerwall 3 n'a pas d'accès local, il passe par le module Tesla. Donnez une adresse fixe au Gateway dans la box.":
    "Powerwall 2 and Powerwall+ only: the Powerwall 3 has no local access, it goes through the Tesla module. Give the Gateway a fixed address in the router.",
  "toutes les 20 min": "every 20 min",
  "Réseau local, avec le bouton du hub":
    "Local network, with the button of the hub",
  "lumières, prises et leur consommation, stores, purificateurs, capteurs, télécommandes":
    "lights, plugs and their consumption, blinds, purifiers, sensors, remotes",
  "lumières, prises, stores, purificateurs, scènes du hub":
    "lights, plugs, blinds, purifiers, scenes of the hub",
  "L'ancienne passerelle TRÅDFRI (blanche, ronde) n'est pas prise en charge : ses appareils s'associent à une DIRIGERA, ou directement en Zigbee.":
    "The old TRÅDFRI gateway (white, round) is not supported: its devices are paired with a DIRIGERA, or directly in Zigbee.",
  "Réseau local": "Local network",
  "image, vidéo en direct, mouvement, personne, véhicule, sonnette":
    "picture, live video, motion, person, vehicle, doorbell",
  "détection de mouvement, projecteur et sirène selon le modèle, ouverture de la porte d'un visiophone":
    "motion detection, spotlight and siren depending on the model, door opening of an intercom",
  "Une caméra Dahua bloque le compte un moment après plusieurs mots de passe refusés. Une Imou doit avoir l'accès local activé dans son application ; les modèles sur batterie n'en ont pas.":
    "A Dahua camera locks the account for a while after several refused passwords. An Imou must have its local access turned on in its app; the battery models have none.",
  "position des fenêtres, volets et stores, lames, pluie":
    "position of the windows, shutters and blinds, slats, rain",
  "ouverture, fermeture, position, lames, lumières et prises io, programmes de la passerelle":
    "opening, closing, position, slats, io lights and sockets, programs of the gateway",
  "La passerelle doit être reliée à la box par un câble réseau et ne garde que deux connexions. Il lui arrive de ne plus répondre : la débrancher un instant suffit. L'autre passerelle VELUX (KIX 300) s'ajoute avec le module HomeKit.":
    "The gateway must be linked to the router by a network cable and only keeps two connections. It stops answering at times: unplugging it for a moment is enough. The other VELUX gateway (KIX 300) is added with the HomeKit module.",
  "Réseau local, par une passerelle série":
    "Local network, through a serial bridge",
  "sondes de température, d'humidité, de pluie et de vent, compteurs, détecteurs, télécommandes":
    "temperature, humidity, rain and wind sensors, meters, detectors, remotes",
  "volets Somfy RTS, prises et lumières Chacon DiO":
    "Somfy RTS shutters, Chacon DiO plugs and lights",
  "Le RFXtrx est une clé USB : il faut un appareil qui mette son port série sur le réseau, comme un Raspberry Pi avec ser2net. Une sonde apparaît dès son deuxième message. Un volet Somfy RTS ne dit pas sa position : Breezone montre la dernière commande.":
    "The RFXtrx is a USB stick: it takes a device that puts its serial port on the network, such as a Raspberry Pi with ser2net. A sensor appears from its second message. A Somfy RTS shutter does not tell its position: Breezone shows the last command.",
  "lumières, prises, volets, thermostats, sondes, détecteurs, boutons muraux":
    "lights, sockets, shutters, thermostats, sensors, detectors, wall buttons",
  "lumières, prises, volets, consignes, scènes":
    "lights, sockets, shutters, setpoints, scenes",
  "Breezone lit la valeur de chaque adresse au démarrage, puis suit le bus. L'interface prête l'une de ses connexions : fermez ETS si elle n'en a qu'une. KNX IP Secure n'est pas pris en charge.":
    "Breezone reads the value of each address when it starts, then follows the bus. The interface lends one of its connections: close ETS if it only has one. KNX IP Secure is not supported.",
  "Réseau local : la borne se connecte à Breezone":
    "Local network: the station connects to Breezone",
  "état, puissance, intensité, énergie de la charge et du compteur":
    "status, power, current, energy of the charge and of the meter",
  "lancer et arrêter la charge, intensité, énergie à ajouter":
    "start and stop the charge, current, energy to add",
  "Ajoutez le module, puis donnez à la borne, dans son application, l'adresse du serveur OCPP affichée par Breezone. Une borne n'a qu'un seul serveur OCPP : elle quitte celui d'avant. OCPP 1.6 seulement.":
    "Add the module, then give the station, in its app, the address of the OCPP server shown by Breezone. A station has only one OCPP server: it leaves the one before. OCPP 1.6 only.",
  "Compte Cozytouch (cloud)": "Cozytouch account (cloud)",
  "températures, modes, eau chaude, consommation":
    "temperatures, modes, hot water, consumption",
  "marche, mode et consigne des radiateurs, pompes à chaleur, climatiseurs et chauffe-eau":
    "on and off, mode and setpoint of the radiators, heat pumps, air conditioners and water heaters",
  "Les absences, les programmes de la semaine et l'oscillation des climatiseurs se règlent dans l'application Cozytouch.":
    "The absences, the weekly programs and the swing of the air conditioners are set in the Cozytouch app.",
  "Compte myVAILLANT, MiGo Link (cloud)":
    "myVAILLANT, MiGo Link account (cloud)",
  "zones, thermostats, têtes de radiateurs, eau chaude, pression, défauts":
    "zones, thermostats, radiator valves, hot water, pressure, faults",
  "mode et consigne de chaque zone, eau chaude":
    "mode and setpoint of each zone, hot water",
  "Une consigne changée depuis Breezone tient trois heures, puis le programme reprend. Le refroidissement, les vacances et la ventilation ne sont pas pris en charge.":
    "A setpoint changed from Breezone holds for three hours, then the program resumes. Cooling, holidays and ventilation are not supported.",
  "Compte ShinePhone (cloud)": "ShinePhone account (cloud)",
  "production, batterie, réseau, énergie du jour":
    "production, battery, grid, energy of the day",
  "Growatt met ses valeurs à jour toutes les 5 minutes environ et bloque un compte qui les demande trop souvent.":
    "Growatt updates its values about every 5 minutes and locks an account that asks for them too often.",
  "Compte Easee (cloud)": "Easee account (cloud)",
  "état, intensité, puissance, énergie de la charge et du compteur":
    "status, current, power, energy of the charge and of the meter",
  "lancer et arrêter la charge, intensité, verrouillage":
    "start and stop the charge, current, lock",
  "Une borne Easee n'a pas d'accès local. Pour piloter sa charge sans le cloud, il faut une borne OCPP.":
    "An Easee station has no local access. To drive a charge without the cloud, it takes an OCPP station.",
  "Compte myWallbox (cloud)": "myWallbox account (cloud)",
  "état, intensité, puissance, énergie de la charge, batterie de la voiture sur Quasar":
    "status, current, power, energy of the charge, battery of the car on Quasar",
  "lancer et arrêter la charge, intensité, verrouillage, charge solaire":
    "start and stop the charge, current, lock, solar charge",
  "Le compte doit être administrateur de la borne pour la commander. La plupart des bornes Wallbox acceptent aussi OCPP, sans cloud.":
    "The account must be an administrator of the station to command it. Most Wallbox stations also accept OCPP, without a cloud.",
  "Compte MyPeugeot, MyCitroën, MyDS ou MyOpel (cloud)":
    "MyPeugeot, MyCitroën, MyDS, MyOpel or MyVauxhall account (cloud)",
  "batterie, autonomie, charge, carburant, kilométrage, portes, verrouillage":
    "battery, range, charge, fuel, mileage, doors, lock",
  "Lecture seule. La première connexion se fait sur un ordinateur, en copiant une adresse du navigateur. Les Fiat, Jeep et Alfa Romeo ont un autre service, non pris en charge.":
    "Read only. The first sign-in is done on a computer, by copying an address of the browser. Fiat, Jeep and Alfa Romeo have another service, not supported.",
  "Compte hOn (cloud)": "hOn account (cloud)",
  "état, temps restant, températures, portes, énergie et eau":
    "status, time left, temperatures, doors, energy and water",
  "climatiseurs, réfrigérateurs, hottes ; lancer, suspendre et arrêter un lave-linge":
    "air conditioners, fridges, hoods; start, pause and stop a washing machine",
  "Par sécurité, Breezone ne lance ni four, ni plaque, ni sèche-linge. Pour lancer un lave-linge, activez d'abord la commande à distance sur l'appareil.":
    "For safety, Breezone starts no oven, no hob and no dryer. To start a washing machine, first turn on the remote control on the appliance.",
  "interrupteurs, contacts, détecteurs, sondes, compteurs":
    "switches, contacts, detectors, sensors, meters",
  "lumières, prises, volets, fil pilote": "lights, plugs, shutters, pilot wire",
  "La clé EnOcean se branche en USB : il faut un appareil qui mette son port série sur le réseau, comme un Raspberry Pi avec ser2net. Les têtes de radiateur et les messages chiffrés ne sont pas pris en charge.":
    "The EnOcean stick is plugged in USB: it takes a device that puts its serial port on the network, such as a Raspberry Pi with ser2net. Radiator valves and encrypted messages are not supported.",
  "Compte eufy (cloud) ; mode de la base par le réseau local":
    "eufy account (cloud); mode of the base through the local network",
  "mouvement, sonnerie, dernière image, ouvertures, batteries, serrures":
    "motion, ring, last picture, openings, batteries, locks",
  "mode de la base : absent, maison, désarmé, programmation":
    "mode of the base: away, home, disarmed, schedule",
  "eufy n'admet qu'une connexion par compte : créez-en un pour Breezone et invitez-le dans votre maison comme administrateur. Pas de vidéo en direct, ni de commande des serrures. Les images des bases HomeBase 3 sont chiffrées pour l'application seule.":
    "eufy allows one connection per account: create one for Breezone and invite it to your home as an administrator. No live video, and the locks are not commanded. The pictures of the HomeBase 3 are encrypted for the app only.",
  "Compte Frisquet Connect (cloud)": "Frisquet Connect account (cloud)",
  "zones, températures, eau chaude, consommation de gaz, alarmes":
    "zones, temperatures, hot water, gas consumption, alarms",
  "mode et consigne de chaque zone, eau chaude, dérogation et boost":
    "mode and setpoint of each zone, hot water, override and boost",
  "Il faut le boîtier Frisquet Connect, relié à la chaudière. Un changement met une minute ou deux à l'atteindre.":
    "It takes the Frisquet Connect box, linked to the boiler. A change takes a minute or two to reach it.",
  "API officielle de Withings, avec une application gratuite":
    "Official API of Withings, with a free application",
  "poids, masse grasse, tension, température, pas, sommeil":
    "weight, fat mass, blood pressure, temperature, steps, sleep",
  "Ce sont des données de santé : elles restent sur votre Breezone, et toute personne qui voit ses appareils peut les lire.":
    "These are health data: they stay on your Breezone, and anyone who sees its devices can read them.",
  "Espace client GRDF": "GRDF customer area (France)",
  "consommation de gaz de chaque jour, du mois et de l'année":
    "gas consumption of each day, of the month and of the year",
  "GRDF publie ses relevés avec un à trois jours de retard.":
    "GRDF publishes its readings one to three days late.",
  "Compte Enki (cloud)": "Enki account (cloud)",
  "lampes, prises et leur puissance, volets, radiateurs, détecteurs":
    "lights, plugs and their power, shutters, radiators, detectors",
  "lampes, ventilateurs, prises, volets, radiateurs, climatiseurs, scénarios":
    "lights, fans, plugs, shutters, radiators, air conditioners, scenarios",
  "Un compte ouvert avec Google ou Apple n'a pas de mot de passe : ajoutez-en un dans l'application Enki. Les caméras, sirènes, portails et chauffe-eau ne sont pas pris en charge.":
    "An account opened with Google or Apple has no password: add one in the Enki app. Cameras, sirens, gates and water heaters are not supported.",
  "vitesse, débits, températures et humidité de l'air, bypass, filtres, consommation":
    "speed, airflows, temperature and humidity of the air, bypass, filters, consumption",
  "vitesse, mode automatique, boost, bypass, profil de température":
    "speed, automatic mode, boost, bypass, temperature profile",
  "La passerelle ComfoConnect n'accepte qu'une application à la fois : fermez celle de Zehnder. Le module ComfoClime n'est pas pris en charge.":
    "The ComfoConnect gateway accepts one application at a time: close the Zehnder one. The ComfoClime module is not supported.",
  "API officielle de Husqvarna, avec une application gratuite":
    "Official API of Husqvarna, with a free application",
  "activité, batterie, prochain départ, problème, heures de coupe":
    "activity, battery, next start, problem, cutting hours",
  "tonte, pause, retour à la station, hauteur de coupe":
    "mowing, pause, return to the station, cutting height",
  "Husqvarna limite le nombre d'appels : les changements arrivent en direct, sans être redemandés.":
    "Husqvarna limits the number of calls: the changes come live, without being asked again.",
  "Compte Ariston NET (cloud)": "Ariston NET account (cloud)",
  "zones, températures, eau chaude, état":
    "zones, temperatures, hot water, status",
  "mode et consigne de chaque zone, eau chaude, chauffe-eau":
    "mode and setpoint of each zone, hot water, water heaters",
  "Ariston limite le nombre de lectures : fermez l'application si Breezone n'obtient plus de réponse.":
    "Ariston limits the number of readings: close the app if Breezone no longer gets an answer.",
  "API officielle d'Electrolux, avec une clé gratuite":
    "Official API of Electrolux, with a free key",
  "état, temps restant, portes, températures, qualité de l'air":
    "status, time left, doors, temperatures, air quality",
  "climatiseurs, purificateurs, aspirateurs, réfrigérateurs ; suspendre et arrêter un programme":
    "air conditioners, purifiers, vacuums, fridges; pause and stop a program",
  "Par sécurité, Breezone ne lance rien qui chauffe. Electrolux accepte 5 000 appels par jour : avec beaucoup d'appareils, les lectures s'espacent.":
    "For safety, Breezone starts nothing that heats. Electrolux accepts 5,000 calls a day: with many appliances, the readings are less frequent.",
  "Atmo Data, avec un compte gratuit": "Atmo Data, with a free account",
  "quelques fois par jour": "a few times a day",
  "indice de l'air, pollens et épisodes de pollution, aujourd'hui et demain":
    "air quality index, pollen and pollution episodes, today and tomorrow",
  "Des prévisions par commune, publiées une fois par jour : ce n'est pas une mesure chez vous.":
    "Forecasts for each commune, published once a day: it is not a measure at your home.",
  "températures, ouvertures, mouvement, fumée, fuites, consommation, alarme":
    "temperatures, openings, motion, smoke, leaks, consumption, alarm",
  "chauffage par pièce, volets, prises, lumières, alarme, scénarios":
    "heating by room, shutters, plugs, lights, alarm, scenarios",
  "L'image des caméras Eyes et 360° ne sort pas de l'application Bosch : seuls leur éclairage et leur mode privé se commandent d'ici.":
    "The picture of the Eyes and 360° cameras does not leave the Bosch app: only their light and their privacy mode are commanded from here.",
  "Modbus TCP sur le réseau local, sans compte": "Modbus TCP on the local network, without an account",
  "production, panneaux, réseau, charge et puissance de la batterie": "production, panels, grid, charge and power of the battery",
  "mode et charge minimale de la batterie": "mode and minimum charge of the battery",
  "Activez Modbus TCP sur le boîtier GX : Paramètres › Intégrations (ou Services) › Modbus TCP. Un régulateur seul, sans boîtier GX, n'est pas pris en charge.": "Turn on Modbus TCP on the GX device: Settings › Integrations (or Services) › Modbus TCP. A charge controller alone, without a GX device, is not supported.",
  "charge minimale de la batterie": "minimum charge of the battery",
  "La prise LAN de l'onduleur répond mieux que le module WiNet-S en Wi-Fi. L'onduleur accepte peu de connexions à la fois : si un autre logiciel le lit déjà, arrêtez-le.": "The LAN port of the inverter answers better than the WiNet-S module over Wi-Fi. The inverter accepts few connections at a time: if another program already reads it, stop it.",
  "Le serveur Modbus TCP est désactivé d'origine : votre installateur l'active dans l'application mySigen.": "The Modbus TCP server is off by default: your installer turns it on in the mySigen app.",
  "Activez Modbus dans la page web de l'onduleur : Paramètres › Modbus/SunSpec (TCP). Le réseau n'est lu qu'avec un compteur Kostal ; ses énergies ne sont pas données.": "Turn on Modbus in the web page of the inverter: Settings › Modbus/SunSpec (TCP). The grid is read with a Kostal meter only; its energies are not given.",
  "Sur l'écran de la centrale, activez Modbus (Smart Functions › Smart Home) et choisissez le protocole E3/DC, pas SunSpec.": "On the screen of the station, turn on Modbus (Smart Functions › Smart Home) and choose the E3/DC protocol, not SunSpec.",
  "Réseau local, sans compte": "Local network, without an account",
  "Donnez le numéro de série du module Wi-Fi ou LAN, inscrit sur son étiquette (« Registration No »). Certains modules ne répondent qu'une fois sur leur propre Wi-Fi.": "Give the serial number of the Wi-Fi or LAN dongle, on its label (“Registration No”). Some dongles only answer on their own Wi-Fi.",
  "production de chaque micro-onduleur et de chaque panneau, limite de puissance": "production of each micro-inverter and of each panel, power limit",
  "limite de puissance de chaque micro-onduleur": "power limit of each micro-inverter",
  "La limite de puissance demande le mot de passe d'administration d'OpenDTU. AhoyDTU n'est pas pris en charge.": "The power limit takes the administration password of OpenDTU. AhoyDTU is not supported.",
  "API officielle de FoxCloud (cloud), avec une clé gratuite": "Official API of FoxCloud (cloud), with a free key",
  "Créez la clé sur foxesscloud.com : profil › API Management › Generate API key. FoxESS limite le nombre d'appels par jour.": "Create the key on foxesscloud.com: profile › API Management › Generate API key. FoxESS limits the number of calls a day.",
  "production, réseau, charge et puissance de la batterie, mode": "production, grid, charge and power of the battery, mode",
  "mode de la batterie, charge gardée pour une coupure": "mode of the battery, charge kept for an outage",
  "Le jeton se trouve dans la page web de la batterie : Software-Integration › JSON API. Pour régler la batterie, autorisez aussi l'écriture.": "The token is in the web page of the battery: Software-Integration › JSON API. To set the battery, also allow writing.",
  "production, réseau, charge et puissance de la batterie": "production, grid, charge and power of the battery",
  "L'application « REST/JSON Api » du gestionnaire d'énergie doit être activée. Elle est gratuite en lecture seule.": "The “REST/JSON Api” application of the energy manager must be on. It is free for reading only.",
  "production, chaque onduleur, réseau, consommation, batterie": "production, each inverter, grid, consumption, battery",
  "Dans la configuration du Solar-Log, autorisez l'interface JSON ouverte (Données › Interface JSON ouverte).": "In the configuration of the Solar-Log, allow the open JSON interface (Data › Open JSON interface).",
  "API officielle d'AlphaESS (cloud), avec un compte gratuit": "Official API of AlphaESS (cloud), with a free account",
  "Ouvrez un compte de développeur sur open.alphaess.com et ajoutez-y le numéro de série de votre installation : il donne l'AppID et l'AppSecret.": "Open a developer account on open.alphaess.com and add the serial number of your system there: it gives the AppID and the AppSecret.",
  "Compte Beem (cloud)": "Beem account (cloud)",
  "L'e-mail et le mot de passe sont ceux de l'application Beem. La charge minimale ne sert que dans le mode avancé.": "The e-mail and the password are those of the Beem app. The minimum charge only serves in the advanced mode.",
  "production, réseau, charge et puissance des batteries, prises": "production, grid, charge and power of the batteries, plugs",
  "prises, et leur mode : automatique, marche ou arrêt forcé": "plugs, and their mode: automatic, forced on or off",
  "Il faut le boîtier STREAM Connect. Un Linky lu par Sunology donne une puissance apparente, en VA.": "It takes the STREAM Connect box. A Linky read by Sunology gives an apparent power, in VA.",
  "production, réseau, ouverture du ballon et du radiateur, températures": "production, grid, opening of the water heater and of the radiator, temperatures",
  "marche forcée, automatique ou arrêt du ballon et du radiateur": "forced on, automatic or off for the water heater and the radiator",
  "Le routeur garde le mode choisi jusqu'au prochain changement.": "The router keeps the chosen mode until the next change.",
  "réseau, surplus routé, ouverture de chaque action, températures": "grid, routed surplus, opening of each action, temperatures",
  "marche ou arrêt forcé de chaque action": "forced on or off for each action",
  "Une marche ou un arrêt forcé dure 12 heures, puis le routeur redevient automatique.": "A forced on or off lasts 12 hours, then the router is automatic again.",
  "état, intensité, couleur, position": "state, brightness, colour, position",
  "lampes, rubans et leurs effets, relais, volets": "lamps, strips and their effects, relays, shutters",
  "Les sondes et les portails BleBox ne sont pas pris en charge.": "The BleBox sensors and gates are not supported.",
  "état, puissance, énergie, couleur, mouvement, luminosité, température": "state, power, energy, colour, motion, light level, temperature",
  "prises, ampoules, rubans": "plugs, bulbs, strips",
  "Les boutons myStrom ne sont pas pris en charge.": "The myStrom buttons are not supported.",
  "état, intensité et couleur de chaque lampe": "state, brightness and colour of each lamp",
  "chaque lampe et chaque zone DALI, avec un fondu": "each DALI lamp and zone, with a fade",
  "Les lampes doivent d'abord être adressées dans la page web de la passerelle.": "The lamps must first be addressed in the web page of the gateway.",
  "marche, intensité, couleur, effet": "on or off, brightness, colour, effect",
  "Seule la première instance est pilotée. Si Hyperion demande une authentification, créez un jeton dans Services réseau.": "Only the first instance is driven. If Hyperion asks for an authentication, create a token in Network Services.",
  "lampes, prises, stores, batteries": "lamps, plugs, blinds, batteries",
  "lampes, prises, stores et pièces": "lamps, plugs, blinds and rooms",
  "Pour l'ancienne passerelle ronde ; la DIRIGERA a son propre module. Le code de sécurité est sous la passerelle. Les télécommandes et le purificateur ne sont pas pris en charge.": "For the former round gateway; the DIRIGERA has its own module. The security code is under the gateway. The remotes and the air purifier are not supported.",
  "lampes, volets, températures": "lamps, shutters, temperatures",
  "lampes, variateurs, volets, scènes": "lamps, dimmers, shutters, scenes",
  "Première génération seulement : Niko Home Control II n'est pas pris en charge. Un volet s'ouvre ou se ferme en entier. Les thermostats donnent leur température, sans réglage.": "First generation only: Niko Home Control II is not supported. A shutter opens or closes entirely. The thermostats give their temperature, without a setting.",
  "couleur, intensité et effet de chaque élément": "colour, brightness and effect of each part",
  "Dans OpenRGB, ouvrez l'onglet SDK Server et cliquez sur Start Server. Les lumières disparaissent quand l'ordinateur est éteint.": "In OpenRGB, open the SDK Server tab and click on Start Server. The lights go away when the computer is off.",
  "aucune lecture": "no reading",
  "rien : une lampe DMX ne donne pas son état": "nothing: a DMX lamp does not tell its state",
  "marche, intensité, blanc et couleur": "on or off, brightness, white and colour",
  "Déclarez vos lampes, une par ligne : nom ; premier canal ; type. Breezone affiche le dernier état demandé.": "Declare your lamps, one per line: name ; first channel ; kind. Breezone shows the last state asked for.",
  "rien : une lampe Mi-Light ne donne pas son état": "nothing: a Mi-Light lamp does not tell its state",
  "marche, intensité, blanc et couleur de chaque zone": "on or off, brightness, white and colour of each zone",
  "Associez d'abord les ampoules à leur zone avec l'application Mi-Light. Breezone affiche le dernier état demandé : un changement fait avec la télécommande n'est pas vu.": "First link the bulbs to their zone with the Mi-Light app. Breezone shows the last state asked for: a change made with the remote is not seen.",
  "Réseau local, avec un jeton de Music Assistant": "Local network, with a token of Music Assistant",
  "enceintes, titre en cours, file d'attente, groupes, favoris, bibliothèque": "speakers, track playing, queue, groups, favourites, library",
  "lecture, volume, file d'attente, groupes ; toute la musique de Music Assistant sur ses enceintes": "playback, volume, queue, groups; all the music of Music Assistant on its speakers",
  "Music Assistant s'installe à part : Breezone s'y connecte, il ne l'installe pas. Le jeton se crée dans Music Assistant, dans votre profil. Une enceinte déjà ajoutée à Breezone par son propre module (Sonos…) apparaît alors deux fois : gardez celle que vous préférez.": "Music Assistant is installed apart: Breezone connects to it, it does not install it. The token is created in Music Assistant, in your profile. A speaker already added to Breezone by its own module (Sonos…) then shows twice: keep the one you prefer.",
  "Maison 3D": "3D home",
  "Sol": "Floor",
  "Prise": "Socket",
  "Interrupteur": "Switch",
  "Haut du mur": "Top of the wall",
  "Plafond": "Ceiling",
  "Terrain": "Land",
  "{n} m": "{n} m",
  "Orientation": "Orientation",
  "Représentation": "Appearance",
  "Depuis la gauche (m)": "From the left (m)",
  "Depuis le fond (m)": "From the back (m)",
  "Retirer du plan": "Remove from the plan",
  "À placer": "To place",
  "Glissez un module dans la maison.": "Drag a module into the home.",
  "Tous les modules sont placés.": "Every module is placed.",
  "Aucun module pour l’instant.": "No module yet.",
  "Placés ici": "Placed here",
  "Aucun module ici.": "No module here.",
  "Étage": "Upper floor",
  "Vue": "View",
  "3D": "3D",
  "Dessus": "Top",
  "Choisissez un module pour régler sa hauteur et son aspect.": "Choose a module to set its height and appearance.",
  "Toit": "Roof",
  "Terrasse": "Terrace",
  "Vide": "Open",
  "Ajouter au-dessus": "Add above",
  "Insérer un étage ici": "Insert a floor here",
  "Ajouter en dessous": "Add below",
  "Hauteur (m)": "Height (m)",
  "Épaisseur du sol (m)": "Floor thickness (m)",
  "Dessiner les pièces": "Draw the rooms",
  "Non couvert par « {name} »": "Not covered by “{name}”",
  "Au-dessus des pièces": "Above the rooms",
  "{n} m²": "{n} m²",
  "Ses pièces et ses meubles sont effacés du plan, et ses modules en sont retirés.": "Its rooms and furniture are erased from the plan, and its modules are removed from it.",
  "Combles": "Attic",
  "Cave": "Cellar",
  "Sous-sol": "Basement",
  "Entresol": "Mezzanine",
  "Pièce {n}": "Room {n}",
  "Ajouter un étage": "Add a floor",
  "Entre « {under} » et « {over} »": "Between “{under}” and “{over}”",
  "Au-dessus de « {name} »": "Above “{name}”",
  "En dessous de « {name} »": "Below “{name}”",
  "Comme « {name} »": "Same as “{name}”",
  "Largeur": "Width",
  "Profondeur": "Depth",
  "Dimensions en mètres.": "Dimensions in metres.",
  "Voir les meubles placés": "See the furniture placed",
  "Chercher un meuble": "Search for furniture",
  "Aucun meuble trouvé.": "No furniture found.",
  "Glissez un meuble depuis le catalogue.": "Drag furniture from the catalogue.",
  "Façade au nord": "Front facing north",
  "Façade au nord-est": "Front facing north-east",
  "Façade à l’est": "Front facing east",
  "Façade au sud-est": "Front facing south-east",
  "Façade au sud": "Front facing south",
  "Façade au sud-ouest": "Front facing south-west",
  "Façade à l’ouest": "Front facing west",
  "Façade au nord-ouest": "Front facing north-west",
  "{w} × {d} m": "{w} × {d} m",
  "Nouveau bâtiment": "New building",
  "Rez-de-chaussée": "Ground floor",
  "Largeur (m)": "Width (m)",
  "Profondeur (m)": "Depth (m)",
  "Bâtiments": "Buildings",
  "Hors du terrain": "Off the land",
  "Ajouter un bâtiment": "Add a building",
  "Plat": "Flat",
  "Deux pentes": "Two slopes",
  "Étages": "Floors",
  "{n} niveau": "{n} level",
  "{n} niveaux": "{n} levels",
  "Parquet": "Wood",
  "Carrelage": "Tiles",
  "Béton": "Concrete",
  "Bois extérieur": "Decking",
  "Pelouse": "Lawn",
  "Pièce de Breezone": "Breezone room",
  "Créer « {name} »": "Create “{name}”",
  "Extérieure, sans murs": "Outdoor, without walls",
  "Salon": "Living room",
  "Cuisine": "Kitchen",
  "Chambre": "Bedroom",
  "Bain": "Bathroom",
  "Canapé": "Sofa",
  "Fauteuil": "Armchair",
  "Table basse": "Coffee table",
  "Meuble TV": "TV stand",
  "Tapis": "Rug",
  "Plante": "Plant",
  "Caisson": "Low cabinet",
  "Table et chaises": "Table and chairs",
  "Plan de travail": "Worktop",
  "Plan et colonne": "Worktop and tall unit",
  "Réfrigérateur": "Fridge",
  "Cuisinière": "Cooker",
  "Évier": "Kitchen sink",
  "Lit double": "Double bed",
  "Lit simple": "Single bed",
  "Armoire": "Wardrobe",
  "Commode": "Chest of drawers",
  "Table de chevet": "Bedside table",
  "Baignoire": "Bathtub",
  "Douche": "Shower",
  "Lavabo": "Washbasin",
  "Toilettes": "Toilet",
  "Étagère": "Shelves",
  "Arbre": "Tree",
  "Sapin": "Fir tree",
  "Buisson": "Bush",
  "Haie": "Hedge",
  "Fleurs": "Flowers",
  "Transat": "Deckchair",
  "Parasol": "Parasol",
  "Piscine": "Pool",
  "Barbecue": "Barbecue",
  "Allée": "Path",
  "Escalier": "Stairs",
  "Banc": "Bench",
  "Lave-linge": "Washing machine",
  "Chauffe-eau": "Water heater",
  "Voiture": "Car",
  "Ce navigateur ne peut pas afficher la 3D. Vérifiez que l’accélération graphique est activée.": "This browser cannot show 3D. Check that graphics acceleration is turned on.",
  "Portes et fenêtres": "Doors and windows",
  "Plafonnier": "Ceiling light",
  "Suspension": "Pendant light",
  "Lampadaire": "Floor lamp",
  "Lampe à poser": "Table lamp",
  "Ruban": "Light strip",
  "Applique": "Wall light",
  "Borne de jardin": "Garden light",
  "Unité murale": "Wall unit",
  Devant: "Front",
  Bas: "Down",
  Haut: "Up",
  "Deux côtés": "Both sides",
  "Un côté": "One side",
  Partout: "All around",
  "Sens de la lumière": "Direction of the light",
  "Sens de l’air": "Direction of the air",
  "Bouche de climatisation, au mur": "Air conditioning vent, on the wall",
  "Bouche de climatisation, au plafond":
    "Air conditioning vent, in the ceiling",
  "Déplacer vers le fond": "Move to the back",
  "Déplacer vers l’avant": "Move to the front",
  "Déplacer à gauche": "Move left",
  "Déplacer à droite": "Move right",
  "Radiateur": "Radiator",
  "Sèche-serviettes": "Towel rail",
  "Poêle à granulés": "Pellet stove",
  "Poêle encastrable, conduit au plafond": "Built-in stove, flue to the ceiling",
  "Thermostat": "Thermostat",
  "Volet": "Shutter",
  "Téléviseur": "Television",
  "Robot": "Robot",
  "Borne de recharge": "Charging station",
  "Détecteur de fuite": "Leak sensor",
  "Détecteur de fumée": "Smoke detector",
  "Capteur": "Sensor",
  "Bouche de ventilation": "Air vent",
  "Coffret": "Cabinet",
  "Arroseur": "Sprinkler",
  "{name} : tourner à gauche": "{name}: turn left",
  "{name} : tourner à droite": "{name}: turn right",
  "Glissez un mur, un point de séparation, une porte ou une fenêtre pour les déplacer.": "Drag a wall, a split point, a door or a window to move it.",
  "Cliquez chaque angle, puis revenez au premier point.": "Click each corner, then come back to the first point.",
  "Mur": "Wall",
  "Diviser": "Divide",
  "Sans mur": "No wall",
  "Les pièces gardent leur limite, rien n’est construit.": "The rooms keep their limit, nothing is built.",
  "Cliquez où le mur commence, puis où il finit. Il s’arrête au premier mur ; pour l’arrêter avant, cliquez deux fois au même endroit.":
    "Click where the wall starts, then where it ends. It stops at the first wall; to stop it before, click twice at the same place.",
  "Cliquez sur un mur, puis sur celui à rejoindre : la pièce est divisée sans mur. Un clic entre les deux fait un angle.":
    "Click on a wall, then on the one to reach: the room is divided without a wall. A click in between makes a corner.",
  "La limite doit aller d’un mur à un autre mur de la pièce.":
    "The limit must go from one wall of the room to another.",
  "Le mur doit toucher un autre mur, au début ou à la fin.":
    "The wall must touch another wall, at its start or at its end.",
  "Le mur ne peut pas partir d’ici. Commencez un peu plus loin.":
    "The wall cannot start here. Begin a little further along.",
  "Cliquez sur un mur : chaque partie se déplace ensuite seule. Glissez un point pour le déplacer, cliquez dessus pour l’enlever.": "Click a wall: each part then moves on its own. Drag a point to move it, click it to remove it.",
  "Cliquez sur un mur pour poser une porte.": "Click a wall to add a door.",
  "Fenêtre": "Window",
  "Cliquez sur un mur pour poser une fenêtre.": "Click a wall to add a window.",
  "Plan de {name}": "Plan of {name}",
  "Effacer le tracé": "Erase the outline",
  "Porte-fenêtre": "French window",
  "Jusqu’au sol": "Down to the floor",
  "Porte coulissante": "Sliding door",
  "Charnières": "Hinges",
  "Ouverture": "Opening side",
  "Réaliste": "Realistic",
  "Photo": "Photo",
  "Maquette": "Model",
  "Dessin": "Drawing",
  "Filaire": "Wireframe",
  "Tous les étages": "All floors",
  "Meubles": "Furniture",
  "Modifier la maison": "Edit the home",
  "Maison enregistrée": "Home saved",
  "Bâtiment": "Building",
  "Partie de la maison": "Part of the home",
  "Annuler la dernière modification": "Undo the last change",
  "Ajoutez d’abord un bâtiment sur le terrain.": "First add a building to the land.",
  "Abandonner les modifications ?": "Discard the changes?",
  "Elles n’ont pas été enregistrées.": "They have not been saved.",
  "Le plan a été modifié entre-temps": "The plan was changed in the meantime",
  "Confirmer le remplace par votre version. Annuler laisse vos modifications ici, sans les enregistrer.": "Confirm replaces it with your version. Cancel keeps your changes here, without saving them.",
  "Style de la maison": "Style of the home",
  "Lumière du jour": "Daylight",
  "Dessinez les pièces, puis placez vos modules : la maison montre leur état en direct.": "Draw the rooms, then place your modules: the home shows their state live.",
  "La maison n’a pas encore été dessinée.": "The home has not been drawn yet.",
  "Dessiner la maison": "Draw the home",
  "Éteindre les lumières": "Switch off the lights",
  "Aucun module dans cette pièce.": "No module in this room.",
  "Mesures de la pièce": "Room measures",
  "Aucun module n’est placé dans la maison.": "No module is placed in the home.",
  "Aucune lumière allumée": "No light on",
  "Style": "Style",
  "Écarter les étages": "Spread the floors",
  "Rassembler les étages": "Bring the floors together",
  "Éteindre toutes les lumières ?": "Switch off all the lights?",
  "{n} lumière": "{n} light",
  "{n} lumières": "{n} lights",
  "{n} lumière allumée": "{n} light on",
  "{n} lumières allumées": "{n} lights on",
  "{n} lumière allumée sera éteinte.": "{n} light that is on will be switched off.",
  "{n} lumières allumées seront éteintes.": "{n} lights that are on will be switched off.",
  "Meuble": "Piece of furniture",
  "Ce plan a été dessiné par une version plus récente de Breezone. Mettez Breezone à jour pour le voir.": "This plan was drawn by a newer version of Breezone. Update Breezone to see it.",
  "Supprimer ce mur réunit {a} et {b}.": "Removing this wall joins {a} and {b}.",
  "Point de séparation": "Split point",
  "Rétablir la dernière modification": "Redo the last change",
  "Tableau de bord": "Dashboard",
  "Ses blocs sont supprimés pour tout le monde.": "Its blocks are deleted for everyone.",
  "Ses blocs sont supprimés.": "Its blocks are deleted.",
  "Mes tableaux de bord": "My dashboards",
  "Dans {name}. Personne d’autre ne les voit.": "In {name}. No one else sees them.",
  "Supprimer « {name} »": "Delete “{name}”",
  "Afficher « {name} »": "Show “{name}”",
  "Modifier le tableau de bord": "Edit the dashboard",
  "Ajouter un tableau de bord": "Add a dashboard",
  "Icône": "Icon",
  "Ajoutez d’abord une installation.": "Add an installation first.",
  "Seuls ses administrateurs modifient le menu de cette installation.": "Only its administrators change the menu of this installation.",
  "Ce tableau de bord est vide.": "This dashboard is empty.",
  "Menu": "Menu",
  "Lune": "Moon",
  "Soleil": "Sun",
  "Télévision": "Television",
  "Cœur": "Heart",
  "Étoile": "Star",
  "Bébé": "Baby",
  "Modèle 3D": "3D model",
  "Introuvable : importez-le de nouveau": "Not found: import it again",
  "Affiché à la place des murs dessinés": "Shown instead of the drawn walls",
  "Retirer le modèle 3D": "Remove the 3D model",
  "Préparation du modèle…": "Preparing the model…",
  "Chargement": "Loading",
  "Ce fichier ne contient pas de modèle 3D.": "This file holds no 3D model.",
  "Lecture du fichier…": "Reading the file…",
  "Parcourir": "Browse",
  "Toute la maison ou un seul étage. Depuis SketchUp, exportez en KMZ.": "The whole home or a single floor. From SketchUp, export as KMZ.",
  "Importer un modèle 3D": "Import a 3D model",
  "Canapé d’angle": "Corner sofa",
  "Canapé méridienne": "Chaise longue sofa",
  "Pouf": "Pouffe",
  "Fauteuil inclinable": "Recliner",
  "Table basse en verre": "Glass coffee table",
  "Table basse carrée": "Square coffee table",
  "Console": "Console table",
  "Meuble TV à portes": "TV unit with doors",
  "Bibliothèque ouverte": "Open bookcase",
  "Grande bibliothèque": "Large bookcase",
  "Bibliothèque basse": "Low bookcase",
  "Tapis rond": "Round rug",
  "Grande plante": "Large plant",
  "Portemanteau": "Coat stand",
  "Table ronde": "Round table",
  "Table et nappe": "Table with a cloth",
  "Chaise": "Chair",
  "Chaise rembourrée": "Padded chair",
  "Tabouret de bar": "Bar stool",
  "Bar": "Bar",
  "Meuble bas": "Base unit",
  "Meuble haut": "Wall unit",
  "Meuble d’angle": "Corner unit",
  "Four et plaque": "Oven and hob",
  "Réfrigérateur encastré": "Built-in fridge",
  "Petit réfrigérateur": "Small fridge",
  "Poubelle": "Bin",
  "Lits superposés": "Bunk beds",
  "Chevet à tiroir": "Bedside table with a drawer",
  "Banquette": "Upholstered bench",
  "Armoire de toilette": "Bathroom cabinet",
  "Lavabo sur pied": "Pedestal washbasin",
  "Fauteuil de bureau": "Office chair",
  "Bureau d’angle": "Corner desk",
  "Sèche-linge": "Tumble dryer",
  "Lave-linge et sèche-linge": "Washer and dryer",
  "Carton": "Cardboard box",
  "Arbre rond": "Round tree",
  "Chêne": "Oak",
  "Arbre touffu": "Bushy tree",
  "Arbre élancé": "Slender tree",
  "Petit arbre": "Small tree",
  "Cyprès": "Cypress",
  "Pin": "Pine",
  "Grand sapin": "Tall fir",
  "Palmier": "Palm tree",
  "Grand palmier": "Tall palm tree",
  "Buisson touffu": "Bushy shrub",
  "Plante à grandes feuilles": "Large-leaved plant",
  "Herbes hautes": "Tall grass",
  "Fleur rouge": "Red flower",
  "Fleur violette": "Purple flower",
  "Fleur jaune": "Yellow flower",
  "Cactus": "Cactus",
  "Rocher herbeux": "Grassy rock",
  "Rocher": "Rock",
  "Souche": "Tree stump",
  "Tas de bois": "Log pile",
  "Foyer": "Fire pit",
  "Clôture": "Fence",
  "Palissade": "Paling fence",
  "Portillon": "Garden gate",
  "Jardinière": "Planter",
  "Pas japonais": "Stepping stones",
  "Dalles rondes": "Round slabs",
  "Allée en bois": "Wooden path",
  "Citrouille": "Pumpkin",
  "Plant du potager": "Vegetable plant",
  "Tente": "Tent",
  "Canoë": "Canoe",
  "Passerelle": "Footbridge",
  "Fichier trop lourd.": "The file is too large.",
  "Format non pris en charge. Formats lus : {formats}.": "Format not supported. Formats read: {formats}.",
  "Ce fichier n’a pas pu être lu. Essayez un export en GLB ou en KMZ.": "This file could not be read. Try an export as GLB or KMZ.",
  "Étage {n}": "Floor {n}",
  "Sous-sol {n}": "Basement {n}",
  "Modèle importé. Enregistrez la maison pour le garder.": "Model imported. Save the home to keep it.",
  "Remplacer « {name} »": "Replace “{name}”",
  "Nouvel étage": "New floor",
  "Aucun étage trouvé. Choisissez les groupes qui en sont un.": "No floor found. Choose the groups that are one.",
  "Par groupes": "By groups",
  "Par hauteur": "By height",
  "Sol à {n} m": "Ground at {n} m",
  "Sol (m)": "Ground (m)",
  "Plafond (m)": "Ceiling (m)",
  "Taille et position": "Size and position",
  "Vers la droite (m)": "To the right (m)",
  "Vers l’avant (m)": "To the front (m)",
  "En vue de dessus, le modèle se déplace aussi à la souris.": "Seen from above, the model can also be moved with the mouse.",
  "Redresser un modèle couché": "Stand a lying model up",
  "Groupes du fichier": "Groups of the file",
  "Sans nom": "Unnamed",
  "Rôle de {name}": "Role of {name}",
  "Pièces trouvées": "Rooms found",
  "{n} étage trouvé": "{n} floor found",
  "{n} étages trouvés": "{n} floors found",
  "Cette image est introuvable : ajoutez-la de nouveau.": "This image cannot be found: add it again.",
  "Image du plan": "Plan image",
  "Caler": "Adjust",
  "Retirer l’image du plan": "Remove the plan image",
  "Ajouter une image du plan": "Add a plan image",
  "Déposer une image ou un PDF": "Drop an image or a PDF",
  "Déposer un modèle 3D, une image ou un PDF": "Drop a 3D model, an image or a PDF",
  "Fichier": "File",
  "Ce navigateur ne lit pas cette image. Convertissez-la en JPG ou en PNG.": "This browser cannot read this image. Convert it to JPG or PNG.",
  "Ce PDF est protégé par un mot de passe.": "This PDF is protected by a password.",
  "Ce PDF n’est pas lisible.": "This PDF cannot be read.",
  "L’image n’a pas pu être préparée.": "The image could not be prepared.",
  "Plan importé": "Imported plan",
  "Page {n} sur {total}": "Page {n} of {total}",
  "Page précédente": "Previous page",
  "Page suivante": "Next page",
  "Caler le plan": "Adjust the plan",
  "Étape": "Step",
  "Cadre": "Crop",
  "Échelle": "Scale",
  "Alignement": "Alignment",
  "Gardez seulement l’étage voulu : déplacez les coins du cadre.": "Keep only the floor you want: move the corners of the frame.",
  "Toute l’image": "Whole image",
  "Placez la ligne sur une longueur connue, puis indiquez sa mesure.": "Place the line on a known length, then enter its measurement.",
  "Longueur de la ligne (m)": "Length of the line (m)",
  "Taille du plan": "Plan size",
  "Cliquez sur un angle de mur de l’image.": "Click a wall corner in the image.",
  "Cliquez sur le même angle de « {name} ».": "Click the same corner of “{name}”.",
  "Cliquez sur un second angle de l’image, loin du premier.": "Click a second corner in the image, far from the first.",
  "Déplacez l’image pour la poser sur « {name} ».": "Move the image to place it over “{name}”.",
  "Redressez l’image si ses murs penchent.": "Straighten the image if its walls lean.",
  "Quart de tour": "Quarter turn",
  "Miroir": "Mirror",
  "Aligner sur deux points communs": "Align on two common points",
  "L’écart entre les deux points diffère de {n} % : vérifiez l’échelle.": "The distance between the two points differs by {n}%: check the scale.",
  "Tracer les pièces": "Trace the rooms",
  "Claude ou ChatGPT": "Claude or ChatGPT",
  "Le plan est tracé d’après une photo": "The plan is traced from a photo",
  "Proposition de plan": "Proposed plan",
  "Vérifier": "Check",
  "Voici le plan de ma maison. Trace les murs et les pièces, propose une place pour mes modules, puis envoie le plan à Breezone.": "Here is the plan of my home. Trace the walls and the rooms, suggest a place for my modules, then send the plan to Breezone.",
  "1. Connecter Breezone": "1. Connect Breezone",
  "Ajoutez cette adresse aux connecteurs de Claude ou de ChatGPT, avec un jeton d’accès.": "Add this address to the connectors of Claude or ChatGPT, with an access token.",
  "Créer un jeton d’accès": "Create an access token",
  "2. Envoyer la photo du plan": "2. Send the photo of the plan",
  "Joignez une photo par étage, avec ce message et une longueur connue.": "Attach one photo for each floor, with this message and a known length.",
  "3. Vérifier la proposition": "3. Check the proposal",
  "Proposition reçue": "Proposal received",
  "En attente de la proposition": "Waiting for the proposal",
  "Rien n’est enregistré avant votre accord.": "Nothing is saved without your agreement.",
  "Exemple de conversation": "Example of a conversation",
  "Exemple": "Example",
  "La façade fait 10 m.": "The front is 10 m wide.",
  "Breezone : lire les pièces et les appareils": "Breezone: read the rooms and the devices",
  "Le plan montre 5 pièces. Elles portent les mêmes noms que dans Breezone, sauf « Buanderie », qui n’existe pas encore. La télé est-elle sur le mur du fond du salon ?": "The plan shows 5 rooms. They have the same names as in Breezone, except “Laundry”, which does not exist yet. Is the TV on the back wall of the living room?",
  "Oui.": "Yes.",
  "Breezone : proposer un plan": "Breezone: propose a plan",
  "La proposition est dans Breezone. J’ai signalé la hauteur de l’applique de la salle de bain, dont je ne suis pas sûr.": "The proposal is in Breezone. I pointed out the height of the bathroom wall light, which I am not sure of.",
  "{n} étage": "{n} floor",
  "{n} étages": "{n} floors",
  "{n} module": "{n} module",
  "{n} modules": "{n} modules",
  "Refuser la proposition ?": "Refuse the proposal?",
  "Elle est effacée. Votre plan ne change pas.": "It is deleted. Your plan does not change.",
  "Corriger": "Correct",
  "À vérifier": "To check",
  "Confirmé": "Confirmed",
  "Contenu": "Contents",
  "Pièce à créer dans Breezone": "Room to create in Breezone",
  "Remplacer le plan actuel ?": "Replace the current plan?",
  "Vos modifications non enregistrées seront perdues.": "Your unsaved changes will be lost.",
  "Il a été modifié depuis l’envoi de la proposition : ces changements seront perdus.": "It was changed after the proposal was sent: these changes will be lost.",
  "La proposition prend sa place.": "The proposal takes its place.",
  "Toitures": "Roofs",
  "Plafonds": "Ceilings",
  "Déposez-le dans la maison, ou choisissez « Terrain ».": "Drop it in the home, or choose “Land”.",
  "Déposez-le sur le terrain.": "Drop it on the land.",
  "Meuble importé": "Imported furniture",
  "Séparer les meubles importés": "Separate the imported furniture",
  "Cliquez sur une fenêtre en couleur pour l’ajouter au plan telle quelle, ou ailleurs sur un mur pour en percer une.": "Click a coloured window to add it to the plan as it is, or elsewhere on a wall to open one.",
  "Aucune autre fenêtre trouvée.": "No other window found.",
  "Détecter les fenêtres": "Detect the windows",
  "Aucune fenêtre trouvée. Ajoutez-les avec l’outil « Fenêtre ».": "No window found. Add them with the “Window” tool.",
  "{n} fenêtre trouvée.": "{n} window found.",
  "{n} fenêtres trouvées.": "{n} windows found.",
  "Module associé": "Linked module",
  "Associé à un meuble": "Linked to a piece of furniture",
  "Bornes de recharge": "Chargers",
  "Autres modules": "Other modules",
  Gomme: "Eraser",
  "Tracez un rectangle sur un mur du plan importé pour l’effacer.":
    "Draw a rectangle over a wall of the imported plan to erase it.",
  "Rétablir ce qui a été effacé": "Bring back what was erased",
  "Le nombre maximal de parties effacées est atteint sur cet étage.": "The maximum number of erased parts is reached on this floor.",
  "Affiner le mur": "Make the wall thinner",
  "Il devient une cloison fine, au milieu de son épaisseur.": "It becomes a thin partition, in the middle of its thickness.",
  "Vers le réseau": "To the grid",
  "Du réseau": "From the grid",
  "branchée": "plugged in",
  "Compteur électrique": "Electricity meter",
  "Ce qui consomme": "What uses it",
  "Aucune consommation n’est mesurée appareil par appareil.": "No consumption is measured device by device.",
  "Panneaux solaires": "Solar panels",
  "Ce que montre la maison": "What the home shows",
  "Modules à replacer": "Modules to place again",
  "Module indisponible": "Unavailable module",
  "Son meuble n’est pas dans ce fichier": "Its piece of furniture is not in this file",
  "Hors de la maison": "Out of the home",
}

export default en
