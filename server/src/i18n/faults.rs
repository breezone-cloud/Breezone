//! What the modules say when their hardware refuses them (a wrong password, a right missing).
//! Modules write it in French or in English: it is translated here. What is not known stays as
//! it is.

use super::Text;

const FIXED: &[(&str, &str, &str)] = &[
    ("Frigate : utilisateur ou mot de passe refusé", "Frigate: user or password refused", "Frigate: usuario o contraseña rechazados"),
    ("Frigate : l'adresse est requise", "Frigate: the address is required", "Frigate: se necesita la dirección"),
    ("Frigate : cette adresse n'est pas comprise", "Frigate: this address is not understood", "Frigate: esta dirección no se entiende"),
    ("Frigate demande un utilisateur et un mot de passe sur ce port (le port 5000 n'en demande pas)", "Frigate asks for a user and a password on this port (port 5000 does not)", "Frigate pide un usuario y una contraseña en este puerto (el puerto 5000 no los pide)"),
    ("aucun Frigate ne répond à cette adresse", "no Frigate answers at this address", "ningún Frigate responde en esta dirección"),
    ("Frigate n'a pas appliqué la commande : l'utilisateur doit y être administrateur", "Frigate did not apply the command: the user must be an administrator there", "Frigate no aplicó la orden: el usuario debe ser administrador"),
    ("Frigate ne rediffuse pas cette caméra : ajoutez-la à go2rtc dans sa configuration", "Frigate does not stream this camera again: add it to go2rtc in its configuration", "Frigate no retransmite esta cámara: añádala a go2rtc en su configuración"),
    (
        "collecte des déchets : adresse introuvable ; indiquez le numéro, la rue et la commune",
        "waste collection: address not found; give the number, the street and the town",
        "recogida de residuos: dirección no encontrada; indique el número, la calle y el municipio",
    ),
    (
        "collecte des déchets : indiquez votre adresse, ou les jours d'au moins un bac",
        "waste collection: give your address, or the days of one bin at least",
        "recogida de residuos: indique su dirección, o los días de al menos un cubo",
    ),
    (
        "Hikvision : la caméra refuse l'utilisateur ou le mot de passe (après plusieurs essais, elle bloque le compte une demi-heure)",
        "Hikvision: the camera refuses the user or the password (after several attempts, it locks the account for half an hour)",
        "Hikvision: la cámara rechaza el usuario o la contraseña (tras varios intentos, bloquea la cuenta media hora)",
    ),
    (
        "Hikvision : ce compte n'a pas le droit de lire les paramètres de la caméra. Donnez-lui ce droit dans les réglages de la caméra (Utilisateurs), ou utilisez son compte administrateur.",
        "Hikvision: this account may not read the settings of the camera. Give it this right in the settings of the camera (Users), or use its administrator account.",
        "Hikvision: esta cuenta no puede leer los parámetros de la cámara. Dele este permiso en los ajustes de la cámara (Usuarios) o use su cuenta de administrador.",
    ),
    ("Hikvision : activez l'authentification Digest de la caméra", "Hikvision: turn on the Digest authentication of the camera", "Hikvision: active la autenticación Digest de la cámara"),
    ("Hikvision : le mot de passe de la caméra est requis", "Hikvision: the password of the camera is required", "Hikvision: se necesita la contraseña de la cámara"),
    (
        "Reolink : l'accès web de l'appareil est désactivé, activez HTTPS dans ses réglages réseau avancés de l'application Reolink",
        "Reolink: the web access of the device is off, turn on HTTPS in its advanced network settings in the Reolink app",
        "Reolink: el acceso web del dispositivo está desactivado, active HTTPS en sus ajustes de red avanzados en la aplicación Reolink",
    ),
    (
        "Reolink : trop de connexions ouvertes sur l'appareil, nouvel essai dans quelques minutes",
        "Reolink: too many connections open on the device, trying again in a few minutes",
        "Reolink: demasiadas conexiones abiertas en el dispositivo, nuevo intento en unos minutos",
    ),
    ("Reolink : le mot de passe de la caméra est requis", "Reolink: the password of the camera is required", "Reolink: se necesita la contraseña de la cámara"),
    ("la caméra demande un nom d'utilisateur et un mot de passe", "the camera asks for a user name and a password", "la cámara pide un nombre de usuario y una contraseña"),
    ("la caméra refuse le nom d'utilisateur ou le mot de passe", "the camera refuses the user name or the password", "la cámara rechaza el nombre de usuario o la contraseña"),
    (
        "ONVIF : la caméra refuse l'utilisateur ou le mot de passe (certaines demandent un compte ONVIF à part, à créer dans leurs réglages)",
        "ONVIF: the camera refuses the user or the password (some want an ONVIF account of its own, to create in their settings)",
        "ONVIF: la cámara rechaza el usuario o la contraseña (algunas piden una cuenta ONVIF aparte, que se crea en sus ajustes)",
    ),
    ("Synology : utilisateur ou mot de passe refusé", "Synology: user or password refused", "Synology: usuario o contraseña rechazados"),
    ("Synology : ce compte n'a pas le droit de se connecter", "Synology: this account may not sign in", "Synology: esta cuenta no puede iniciar sesión"),
    (
        "Midea : le compte ne donne pas la clé de cet appareil (e-mail ou mot de passe faux, ou appareil absent de ce compte)",
        "Midea: the account gives no key for this unit (wrong e-mail or password, or unit not in this account)",
        "Midea: la cuenta no da la clave de esta unidad (correo o contraseña incorrectos, o unidad ausente de esta cuenta)",
    ),
    (
        "Midea : cet appareil récent demande une seule fois l'e-mail et le mot de passe du compte MSmartHome ou NetHome Plus, pour obtenir sa clé",
        "Midea: this recent unit needs the e-mail and password of the MSmartHome or NetHome Plus account, once, to get its key",
        "Midea: esta unidad reciente pide una sola vez el correo y la contraseña de la cuenta MSmartHome o NetHome Plus, para obtener su clave",
    ),
    ("Mitsubishi Heavy : l'appareil connaît déjà quatre clients : retirez-en un dans l'appli Smart M-Air", "Mitsubishi Heavy: the unit already knows four clients: remove one in the Smart M-Air app", "Mitsubishi Heavy: la unidad ya conoce cuatro clientes: quite uno en la aplicación Smart M-Air"),
    ("Mitsubishi Heavy : une autre application vient de piloter cet appareil : réessayez dans une minute", "Mitsubishi Heavy: another application has just driven this unit: try again in a minute", "Mitsubishi Heavy: otra aplicación acaba de controlar esta unidad: vuelva a intentarlo en un minuto"),
    ("Mitsubishi Heavy : aucun module WF-RAC ne répond à cette adresse", "Mitsubishi Heavy: no WF-RAC module answers at this address", "Mitsubishi Heavy: ningún módulo WF-RAC responde en esta dirección"),
    ("Dyson : l'appareil refuse la clé (nom et mot de passe Wi-Fi de l'étiquette, ou appareil absent du compte relié)", "Dyson: the machine refuses the key (Wi-Fi name and password of the label, or the machine is not in the linked account)", "Dyson: el aparato rechaza la clave (nombre y contraseña Wi-Fi de la etiqueta, o aparato ausente de la cuenta vinculada)"),
    ("Dyson : donnez le nom et le mot de passe Wi-Fi de l'étiquette, ou reliez le compte Dyson dans Réglages › Comptes et services", "Dyson: give the Wi-Fi name and password of the label, or link the Dyson account in Settings › Accounts and services", "Dyson: indique el nombre y la contraseña Wi-Fi de la etiqueta, o vincule la cuenta Dyson en Ajustes › Cuentas y servicios"),
    ("Dyson : le nom Wi-Fi de l'étiquette ressemble à DYSON-ABC-EU-XXX0000A-475", "Dyson: the Wi-Fi name of the label looks like DYSON-ABC-EU-XXX0000A-475", "Dyson: el nombre Wi-Fi de la etiqueta se parece a DYSON-ABC-EU-XXX0000A-475"),
    ("Amazon demande le code de la validation en deux étapes : saisissez-le dans « Code », puis connectez à nouveau", "Amazon asks for the code of the two-step verification: enter it in « Code », then connect again", "Amazon pide el código de la verificación en dos pasos: introdúzcalo en « Código » y vuelva a conectar"),
    ("Amazon refuse ce code : saisissez-en un nouveau dans « Code », puis connectez à nouveau", "Amazon refuses this code: enter a new one in « Code », then connect again", "Amazon rechaza este código: introduzca otro en « Código » y vuelva a conectar"),
    ("Fire TV : l'appareil ne connaît plus Breezone : retirez-le puis ajoutez-le à nouveau", "Fire TV: the device no longer knows Breezone: remove it, then add it again", "Fire TV: el aparato ya no conoce Breezone: quítelo y añádalo de nuevo"),
    ("Fire TV : l'appareil ne répond pas : vérifiez qu'il est branché et sur le même réseau", "Fire TV: the device does not answer: check it is plugged in and on the same network", "Fire TV: el aparato no responde: compruebe que está enchufado y en la misma red"),
    ("Fire TV : cette commande demande le débogage ADB, à activer dans les options pour les développeurs du Fire TV", "Fire TV: this command needs ADB debugging, to turn on in the developer options of the Fire TV", "Fire TV: esta orden necesita la depuración ADB, que se activa en las opciones de desarrollador del Fire TV"),
    ("Fire TV : cette application n'est pas installée", "Fire TV: this app is not installed", "Fire TV: esta aplicación no está instalada"),
    ("Fire TV : le volume se change par ses touches seulement", "Fire TV: the volume is changed by its keys only", "Fire TV: el volumen solo se cambia con sus teclas"),
    ("Amazon refuse l'e-mail ou le mot de passe", "Amazon refuses the e-mail or the password", "Amazon rechaza el correo o la contraseña"),
    ("Amazon demande de recopier les caractères d'une image, ce que Breezone ne sait pas faire : connectez-vous une fois sur amazon.com depuis la même connexion Internet, puis réessayez plus tard", "Amazon asks to copy the characters of a picture, which Breezone cannot do: sign in once at amazon.com from the same Internet connection, then try again later", "Amazon pide copiar los caracteres de una imagen, algo que Breezone no puede hacer: inicie sesión una vez en amazon.com desde la misma conexión a Internet y vuelva a intentarlo más tarde"),
    ("Amazon demande une autre vérification : activez la validation en deux étapes du compte Amazon, avec une application d'authentification, puis connectez à nouveau", "Amazon asks for another verification: turn on the two-step verification of the Amazon account, with an authenticator app, then connect again", "Amazon pide otra verificación: active la verificación en dos pasos de la cuenta de Amazon, con una aplicación de autenticación, y vuelva a conectar"),
    ("Amazon refuse ce compte : reliez-le de nouveau dans Réglages › Comptes et services", "Amazon refuses this account: link it again in Settings › Accounts and services", "Amazon rechaza esta cuenta: vincúlela de nuevo en Ajustes › Cuentas y servicios"),
    ("Amazon refuse d'autres requêtes pour l'instant : réessayez plus tard", "Amazon refuses more requests for now: try again later", "Amazon rechaza más solicitudes por ahora: vuelva a intentarlo más tarde"),
    ("Amazon : l'e-mail et le mot de passe du compte sont requis", "Amazon: the e-mail and the password of the account are required", "Amazon: el correo y la contraseña de la cuenta son obligatorios"),
    ("Amazon : reliez le compte dans Réglages › Comptes et services", "Amazon: link the account in Settings › Accounts and services", "Amazon: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("Rien à reprendre sur cette enceinte : demandez de la musique à Alexa", "Nothing to resume on this speaker: ask Alexa for some music", "Nada que reanudar en este altavoz: pida música a Alexa"),
    ("ce groupe n'a aucune enceinte de ce compte", "this group has no speaker of this account", "este grupo no tiene ningún altavoz de esta cuenta"),
    ("Blink a envoyé un code par SMS ou par e-mail : saisissez-le dans « Code », puis connectez à nouveau", "Blink has sent a code by text message or e-mail: enter it in « Code », then connect again", "Blink ha enviado un código por SMS o correo: introdúzcalo en « Código » y vuelva a conectar"),
    ("Blink refuse ce code : vérifiez-le, ou videz « Code » et connectez à nouveau pour en recevoir un autre", "Blink refuses this code: check it, or empty « Code » and connect again to receive another", "Blink rechaza este código: compruébelo, o vacíe « Código » y vuelva a conectar para recibir otro"),
    ("Blink refuse l'e-mail ou le mot de passe", "Blink refuses the e-mail or the password", "Blink rechaza el correo o la contraseña"),
    ("Blink refuse ce compte : reliez-le de nouveau dans Réglages › Comptes et services", "Blink refuses this account: link it again in Settings › Accounts and services", "Blink rechaza esta cuenta: vincúlela de nuevo en Ajustes › Cuentas y servicios"),
    ("Blink refuse d'autres requêtes pour l'instant : réessayez plus tard", "Blink refuses more requests for now: try again later", "Blink rechaza más solicitudes por ahora: vuelva a intentarlo más tarde"),
    ("Blink n'accepte plus cette version du module : mettez-le à jour", "Blink no longer accepts this version of the module: update it", "Blink ya no acepta esta versión del módulo: actualícelo"),
    ("Blink est occupé par une autre commande : réessayez dans un instant", "Blink is busy with another order: try again in a moment", "Blink está ocupado con otra orden: vuelva a intentarlo en un momento"),
    ("Blink : l'e-mail et le mot de passe du compte sont requis", "Blink: the e-mail and the password of the account are required", "Blink: el correo y la contraseña de la cuenta son obligatorios"),
    ("Blink : reliez le compte dans Réglages › Comptes et services", "Blink: link the account in Settings › Accounts and services", "Blink: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("Ring a envoyé un code par SMS ou par e-mail : saisissez-le dans « Code », puis connectez à nouveau", "Ring has sent a code by text message or e-mail: enter it in « Code », then connect again", "Ring ha enviado un código por SMS o correo: introdúzcalo en « Código » y vuelva a conectar"),
    ("Ring demande le code de votre appli d'authentification : saisissez-le dans « Code », puis connectez à nouveau", "Ring asks for the code of your authenticator app: enter it in « Code », then connect again", "Ring pide el código de su aplicación de autenticación: introdúzcalo en « Código » y vuelva a conectar"),
    ("Ring refuse ce code : videz « Code » et connectez à nouveau pour en recevoir un autre", "Ring refuses this code: empty « Code » and connect again to receive another", "Ring rechaza este código: vacíe « Código » y vuelva a conectar para recibir otro"),
    ("Ring refuse l'e-mail ou le mot de passe", "Ring refuses the e-mail or the password", "Ring rechaza el correo o la contraseña"),
    ("Ring refuse ce compte : reliez-le de nouveau dans Réglages › Comptes et services", "Ring refuses this account: link it again in Settings › Accounts and services", "Ring rechaza esta cuenta: vincúlela de nuevo en Ajustes › Cuentas y servicios"),
    ("Ring refuse d'autres essais pour l'instant : réessayez plus tard", "Ring refuses more attempts for now: try again later", "Ring rechaza más intentos por ahora: vuelva a intentarlo más tarde"),
    ("Ring : l'e-mail et le mot de passe du compte sont requis", "Ring: the e-mail and the password of the account are required", "Ring: el correo y la contraseña de la cuenta son obligatorios"),
    ("Ring : reliez le compte dans Réglages › Comptes et services", "Ring: link the account in Settings › Accounts and services", "Ring: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("Ring : trop de requêtes, réessayez plus tard", "Ring: too many requests, try again later", "Ring: demasiadas solicitudes, vuelva a intentarlo más tarde"),
    ("Dyson a envoyé un code par e-mail : saisissez-le dans « Code », puis connectez à nouveau", "Dyson has sent a code by e-mail: enter it in « Code », then connect again", "Dyson ha enviado un código por correo: introdúzcalo en « Código » y vuelva a conectar"),
    ("Dyson refuse le mot de passe ou le code : videz « Code » et connectez à nouveau pour en recevoir un autre", "Dyson refuses the password or the code: empty « Code » and connect again to receive another", "Dyson rechaza la contraseña o el código: vacíe « Código » y vuelva a conectar para recibir otro"),
    ("Dyson ne connaît aucun compte actif avec cet e-mail dans ce pays", "Dyson knows no active account with this e-mail in this country", "Dyson no conoce ninguna cuenta activa con este correo en este país"),
    ("Dyson n'envoie plus de code pour l'instant : réessayez plus tard", "Dyson sends no more codes for now: try again later", "Dyson no envía más códigos por ahora: vuelva a intentarlo más tarde"),
    ("le mot de passe du compte Dyson est requis", "the password of the Dyson account is required", "la contraseña de la cuenta Dyson es obligatoria"),
    ("l'e-mail du compte Dyson est requis", "the e-mail of the Dyson account is required", "el correo de la cuenta Dyson es obligatorio"),
    ("Philips : aucun appareil ne répond à cette adresse", "Philips: no air appliance answers at this address", "Philips: ningún aparato responde en esta dirección"),
    ("Philips : l'appareil refuse l'ordre", "Philips: the appliance refuses the order", "Philips: el aparato rechaza la orden"),
    ("Google Nest : connectez le compte dans Réglages › Comptes et services", "Google Nest: connect the account in Settings › Accounts and services", "Google Nest: conecte la cuenta en Ajustes › Cuentas y servicios"),
    ("Google refuse ce compte : connectez-le à nouveau dans Réglages › Comptes et services (si cela arrive chaque semaine, publiez l'application dans Google Cloud, page « Audience »)", "Google refuses this account: connect it again in Settings › Accounts and services (if it happens every week, publish the application in Google Cloud, « Audience » page)", "Google rechaza esta cuenta: vuelva a conectarla en Ajustes › Cuentas y servicios (si ocurre cada semana, publique la aplicación en Google Cloud, página «Público»)"),
    ("Google Nest reçoit trop de requêtes : réessayez dans une minute", "Google Nest receives too many requests: try again in a minute", "Google Nest recibe demasiadas solicitudes: vuelva a intentarlo en un minuto"),
    ("Google Nest : ce projet n'est pas connu : copiez l'ID du projet de console.nest.google.com/device-access, pas celui de Google Cloud", "Google Nest: this project is not known: copy the project id of console.nest.google.com/device-access, not the one of Google Cloud", "Google Nest: este proyecto no se conoce: copie el ID del proyecto de console.nest.google.com/device-access, no el de Google Cloud"),
    ("Google Nest : l'accès au thermostat n'a pas été donné : connectez à nouveau le compte et cochez la maison et ses thermostats", "Google Nest: the access to the thermostat was not granted: connect the account again and tick the home and its thermostats", "Google Nest: no se ha dado acceso al termostato: vuelva a conectar la cuenta y marque la casa y sus termostatos"),
    ("Google Nest : ce thermostat ne change pas son mode Eco quand il est éteint", "Google Nest: this thermostat does not change its Eco mode while it is off", "Google Nest: este termostato no cambia su modo Eco cuando está apagado"),
    ("Google Nest : l'ID client et le secret client de l'application sont requis", "Google Nest: the client id and the client secret of the application are required", "Google Nest: se requieren el ID de cliente y el secreto de cliente de la aplicación"),
    ("Google Nest : ce thermostat n'a pas ce mode", "Google Nest: this thermostat does not have that mode", "Google Nest: este termostato no tiene ese modo"),
    ("Google Nest : ce mode demande sa propre consigne : chaud, froid ou les deux", "Google Nest: this mode needs its own setpoint: heating, cooling or both", "Google Nest: este modo necesita su propia consigna: calor, frío o ambas"),
    ("Google Nest : le thermostat est éteint, allumez-le pour régler sa température", "Google Nest: the thermostat is off, turn it on to set its temperature", "Google Nest: el termostato está apagado, enciéndalo para ajustar su temperatura"),
    ("Netatmo : la maison est en mode froid, son mode se choisit dans l'appli Netatmo", "Netatmo: the home is cooling, its mode is chosen in the Netatmo app", "Netatmo: la casa está en modo frío, su modo se elige en la app Netatmo"),
    ("Netatmo : le chaud ou le froid se choisit pour toute la maison, dans l'appli Netatmo", "Netatmo: heating or cooling is chosen for the whole home, in the Netatmo app", "Netatmo: el calor o el frío se elige para toda la casa, en la app Netatmo"),
    ("Daikin Onecta : connectez le compte dans Réglages › Comptes et services", "Daikin Onecta: connect the account in Settings › Accounts and services", "Daikin Onecta: conecte la cuenta en Ajustes › Cuentas y servicios"),
    ("Daikin Onecta refuse ce compte : connectez-le à nouveau dans Réglages › Comptes et services", "Daikin Onecta refuses this account: connect it again in Settings › Accounts and services", "Daikin Onecta rechaza esta cuenta: vuelva a conectarla en Ajustes › Cuentas y servicios"),
    ("Daikin Onecta : les requêtes du jour sont épuisées (200) : réessayez plus tard", "Daikin Onecta: the requests of the day are used up (200): try again later", "Daikin Onecta: las solicitudes del día se han agotado (200): vuelva a intentarlo más tarde"),
    ("Daikin Onecta : l'ID client et le secret client de l'application sont requis", "Daikin Onecta: the client id and the client secret of the application are required", "Daikin Onecta: se requieren el ID de cliente y el secreto de cliente de la aplicación"),
    ("Daikin Onecta : ce mode n'a pas de consigne à régler", "Daikin Onecta: this mode has no setpoint to set", "Daikin Onecta: este modo no tiene consigna que ajustar"),
    ("Daikin Onecta : ce mode n'a pas cette vitesse de ventilation", "Daikin Onecta: this mode does not have that fan speed", "Daikin Onecta: este modo no tiene esa velocidad de ventilación"),
    ("Daikin Onecta : cette zone ne peut pas être allumée ou éteinte", "Daikin Onecta: this zone cannot be turned on or off", "Daikin Onecta: esta zona no se puede encender ni apagar"),
    ("Daikin Onecta n'a pas répondu depuis un moment", "Daikin Onecta has not answered for a while", "Daikin Onecta no responde desde hace un rato"),
    ("MELCloud refuse l'e-mail ou le mot de passe", "MELCloud refuses the e-mail or the password", "MELCloud rechaza el correo o la contraseña"),
    ("MELCloud : reliez le compte dans Réglages › Comptes et services", "MELCloud: link the account in Settings › Accounts and services", "MELCloud: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("MELCloud reçoit trop de requêtes : plus rien n'est demandé pendant une heure", "MELCloud receives too many requests: nothing is asked for an hour", "MELCloud recibe demasiadas solicitudes: no se pide nada durante una hora"),
    ("MELCloud : l'e-mail et le mot de passe du compte sont requis", "MELCloud: the e-mail and the password of the account are required", "MELCloud: se requieren el correo y la contraseña de la cuenta"),
    ("MELCloud : une zone ne s'arrête pas seule : utilisez l'interrupteur de la pompe à chaleur, qui coupe aussi l'eau chaude", "MELCloud: a zone cannot stop alone: use the switch of the heat pump, which also stops the hot water", "MELCloud: una zona no se detiene sola: use el interruptor de la bomba de calor, que también corta el agua caliente"),
    ("MELCloud : cette zone suit la température de l'eau : elle n'a pas de consigne de pièce", "MELCloud: this zone follows the water temperature: it has no room setpoint", "MELCloud: esta zona sigue la temperatura del agua: no tiene consigna de habitación"),
    ("MELCloud : cet appareil n'a pas cette vitesse de ventilation", "MELCloud: this unit does not have that fan speed", "MELCloud: este aparato no tiene esa velocidad de ventilación"),
    ("MELCloud Home refuse l'e-mail ou le mot de passe", "MELCloud Home refuses the e-mail or the password", "MELCloud Home rechaza el correo o la contraseña"),
    ("MELCloud Home : reliez le compte dans Réglages › Comptes et services", "MELCloud Home: link the account in Settings › Accounts and services", "MELCloud Home: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("MELCloud Home refuse ce compte : reliez-le à nouveau dans Réglages › Comptes et services", "MELCloud Home refuses this account: link it again in Settings › Accounts and services", "MELCloud Home rechaza esta cuenta: vuelva a vincularla en Ajustes › Cuentas y servicios"),
    ("MELCloud Home : l'e-mail et le mot de passe du compte sont requis", "MELCloud Home: the e-mail and the password of the account are required", "MELCloud Home: se requieren el correo y la contraseña de la cuenta"),
    ("Panasonic refuse l'e-mail ou le mot de passe", "Panasonic refuses the e-mail or the password", "Panasonic rechaza el correo o la contraseña"),
    ("Panasonic a verrouillé ce compte après trop d'essais : changez son mot de passe dans l'appli Comfort Cloud, ou réessayez plus tard", "Panasonic has locked this account after too many tries: reset its password in the Comfort Cloud app, or try again later", "Panasonic ha bloqueado esta cuenta tras demasiados intentos: cambie su contraseña en la app Comfort Cloud o vuelva a intentarlo más tarde"),
    ("Panasonic demande le code de la validation en deux étapes : saisissez-le dans « Code », puis connectez à nouveau", "Panasonic asks for the code of the two-step verification: enter it in « Code », then connect again", "Panasonic pide el código de la verificación en dos pasos: introdúzcalo en « Código » y vuelva a conectar"),
    ("Panasonic refuse ce code : saisissez-en un nouveau dans « Code », puis connectez à nouveau", "Panasonic refuses this code: enter a new one in « Code », then connect again", "Panasonic rechaza este código: introduzca otro en « Código » y vuelva a conectar"),
    ("Panasonic demande autre chose avant la connexion : ouvrez l'appli Comfort Cloud, connectez-vous-y, puis connectez à nouveau", "Panasonic asks for something else before signing in: open the Comfort Cloud app, sign in there, then connect again", "Panasonic pide otra cosa antes de iniciar sesión: abra la app Comfort Cloud, inicie sesión en ella y vuelva a conectar"),
    ("Panasonic : reliez le compte dans Réglages › Comptes et services", "Panasonic: link the account in Settings › Accounts and services", "Panasonic: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("Panasonic refuse ce compte : reliez-le à nouveau dans Réglages › Comptes et services", "Panasonic refuses this account: link it again in Settings › Accounts and services", "Panasonic rechaza esta cuenta: vuelva a vincularla en Ajustes › Cuentas y servicios"),
    ("Panasonic a de nouvelles conditions d'utilisation : acceptez-les dans l'appli Comfort Cloud", "Panasonic has new terms of use: accept them in the Comfort Cloud app", "Panasonic tiene nuevas condiciones de uso: acéptelas en la app Comfort Cloud"),
    ("Panasonic reçoit trop de requêtes : plus rien n'est demandé pendant une heure", "Panasonic receives too many requests: nothing is asked for an hour", "Panasonic recibe demasiadas solicitudes: no se pide nada durante una hora"),
    ("Panasonic : l'e-mail et le mot de passe du compte sont requis", "Panasonic: the e-mail and the password of the account are required", "Panasonic: se requieren el correo y la contraseña de la cuenta"),
    ("Panasonic : cet appareil n'a pas cette vitesse de ventilation", "Panasonic: this unit does not have that fan speed", "Panasonic: este aparato no tiene esa velocidad de ventilación"),
    ("Sensibo : reliez le compte dans Réglages › Comptes et services", "Sensibo: link the account in Settings › Accounts and services", "Sensibo: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("Sensibo : la clé API du compte est requise", "Sensibo: the API key of the account is required", "Sensibo: se requiere la clave API de la cuenta"),
    ("Sensibo refuse cette clé API : créez-en une autre sur home.sensibo.com/me/api, puis reliez à nouveau le compte", "Sensibo refuses this API key: create another one at home.sensibo.com/me/api, then link the account again", "Sensibo rechaza esta clave API: cree otra en home.sensibo.com/me/api y vuelva a vincular la cuenta"),
    ("Sensibo reçoit trop de requêtes : plus rien n'est demandé pendant 10 minutes", "Sensibo receives too many requests: nothing is asked for 10 minutes", "Sensibo recibe demasiadas solicitudes: no se pide nada durante 10 minutos"),
    ("Sensibo n'a pas pu envoyer cet ordre au climatiseur", "Sensibo could not send this order to the air conditioner", "Sensibo no ha podido enviar esta orden al aire acondicionado"),
    ("Sensibo : le climatiseur n'a pas cette vitesse de ventilation dans ce mode", "Sensibo: the air conditioner does not have that fan speed in this mode", "Sensibo: el aire acondicionado no tiene esa velocidad de ventilación en este modo"),
    ("Sensibo : ce mode n'a pas de consigne à régler", "Sensibo: this mode has no setpoint to set", "Sensibo: este modo no tiene consigna que ajustar"),
    ("Sensibo : aucune télécommande n'est choisie pour cet appareil : terminez son installation dans l'appli Sensibo", "Sensibo: no remote control is chosen for this device: finish its setup in the Sensibo app", "Sensibo: no hay ningún mando elegido para este aparato: termine su instalación en la app Sensibo"),
    ("MELCloud Home : trop de requêtes, réessayez plus tard", "MELCloud Home: too many requests, try again later", "MELCloud Home: demasiadas solicitudes, vuelva a intentarlo más tarde"),
    ("tado° : reliez le compte dans Réglages › Comptes et services", "tado°: link the account in Settings › Accounts and services", "tado°: vincule la cuenta en Ajustes › Cuentas y servicios"),
    ("tado° refuse ce compte : reliez-le à nouveau dans Réglages › Comptes et services", "tado° refuses this account: link it again in Settings › Accounts and services", "tado° rechaza esta cuenta: vuelva a vincularla en Ajustes › Cuentas y servicios"),
    ("tado° : les requêtes du jour sont épuisées (100 sans abonnement) : réessayez plus tard", "tado°: the requests of the day are used up (100 without a subscription): try again later", "tado°: las solicitudes del día se han agotado (100 sin suscripción): vuelva a intentarlo más tarde"),
    ("tado° n'a pas répondu depuis un moment", "tado° has not answered for a while", "tado° no responde desde hace un rato"),
    ("Midea : cet appareil n'est pas un climatiseur", "Midea: this device is not an air conditioner", "Midea: este dispositivo no es un aire acondicionado"),
    ("Tasmota : mot de passe refusé", "Tasmota: password refused", "Tasmota: contraseña rechazada"),
    ("Bluetooth : ce Shelly de première génération n'a pas de Bluetooth", "Bluetooth: this first-generation Shelly has no Bluetooth", "Bluetooth: este Shelly de primera generación no tiene Bluetooth"),
    ("Bluetooth : cet appareil ESPHome ne relaie pas le Bluetooth : ajoutez « bluetooth_proxy: » à sa configuration", "Bluetooth: this ESPHome device does not relay Bluetooth: add “bluetooth_proxy:” to its configuration", "Bluetooth: este dispositivo ESPHome no retransmite el Bluetooth: añada «bluetooth_proxy:» a su configuración"),
    ("Bluetooth : ce Shelly est protégé par un mot de passe : retirez-le pour qu'il serve de relais", "Bluetooth: this Shelly is protected by a password: remove it to use it as a relay", "Bluetooth: este Shelly está protegido por una contraseña: quítela para usarlo como relé"),
    ("Bluetooth : ce Shelly ne peut pas servir de relais (pas de scripts)", "Bluetooth: this Shelly cannot be a relay (no scripts)", "Bluetooth: este Shelly no puede servir de relé (sin scripts)"),
    ("Bluetooth : le Bluetooth de ce Shelly est éteint : activez-le dans ses réglages", "Bluetooth: the Bluetooth of this Shelly is off: turn it on in its settings", "Bluetooth: el Bluetooth de este Shelly está apagado: actívelo en sus ajustes"),
    ("Bluetooth : clé de capteur non valable (adresse=clé, la clé a 32 caractères de 0 à 9 et de A à F, ou 24 pour les premiers Xiaomi)", "Bluetooth: invalid sensor key (address=key, the key has 32 characters from 0 to 9 and A to F, or 24 for the first Xiaomi ones)", "Bluetooth: clave de sensor no válida (dirección=clave, la clave tiene 32 caracteres de 0 a 9 y de A a F, o 24 en los primeros Xiaomi)"),
    ("ESPHome : mot de passe de l'API refusé", "ESPHome: password of the API refused", "ESPHome: contraseña de la API rechazada"),
    ("ESPHome : la clé de chiffrement est refusée", "ESPHome: the encryption key is refused", "ESPHome: la clave de cifrado es rechazada"),
    ("ESPHome : l'appareil demande le chiffrement : donnez sa clé d'API", "ESPHome: the device wants encryption: give its API key", "ESPHome: el dispositivo pide cifrado: indique su clave de API"),
    ("ESPHome : l'appareil n'est pas chiffré : retirez la clé", "ESPHome: the device is not encrypted: remove the key", "ESPHome: el dispositivo no está cifrado: quite la clave"),
    (
        "l'adaptateur SMLIGHT refuse l'utilisateur ou le mot de passe : ce sont ceux de son interface web",
        "the SMLIGHT adapter refuses the user or the password: they are those of its web interface",
        "el adaptador SMLIGHT rechaza el usuario o la contraseña: son los de su interfaz web",
    ),
    (
        "Rain Bird : le programmateur refuse le mot de passe (après plusieurs essais, il se bloque 15 minutes)",
        "Rain Bird: the controller refuses the password (after several attempts, it locks for 15 minutes)",
        "Rain Bird: el programador rechaza la contraseña (tras varios intentos, se bloquea 15 minutos)",
    ),
    (
        "la console UniFi refuse la clé d'API : créez-en une dans UniFi OS › Paramètres › Control Plane › Intégrations",
        "the UniFi console refuses the API key: create one in UniFi OS › Settings › Control Plane › Integrations",
        "la consola UniFi rechaza la clave de API: cree una en UniFi OS › Ajustes › Control Plane › Integraciones",
    ),
    (
        "TP-Link : l'e-mail et le mot de passe du compte TP-Link ne correspondent pas à l'appareil",
        "TP-Link: the e-mail and the password of the TP-Link account do not match the device",
        "TP-Link: el correo y la contraseña de la cuenta TP-Link no corresponden al dispositivo",
    ),
    (
        "la passerelle refuse l'adresse MAC ou le mot de passe",
        "the gateway refuses the MAC address or the password",
        "la pasarela rechaza la dirección MAC o la contraseña",
    ),
    ("le compte Somfy refuse l'e-mail ou le mot de passe", "the Somfy account refuses the e-mail or the password", "la cuenta Somfy rechaza el correo o la contraseña"),
    (
        "la box refuse le jeton de l'API locale : générez-en un autre dans l'app de la box",
        "the box refuses the token of the local API: make another one in the app of the box",
        "la caja rechaza el token de la API local: genere otro en la aplicación de la caja",
    ),
    ("aucune box sur ce compte Somfy (vérifiez la région)", "no box on this Somfy account (check the region)", "ninguna caja en esta cuenta Somfy (compruebe la región)"),
    (
        "la box n'accepte pas de jeton local : activez le mode développeur de la TaHoma sur somfy.com",
        "the box takes no local token: turn on the developer mode of the TaHoma on somfy.com",
        "la caja no acepta un token local: active el modo desarrollador de la TaHoma en somfy.com",
    ),
    ("le logger refuse son mot de passe (page web)", "the logger refuses its password (web page)", "el registrador rechaza su contraseña (página web)"),
    (
        "cette passerelle demande un jeton : donnez l'e-mail et le mot de passe du compte Enlighten, ou collez un jeton",
        "this gateway wants a token: give the e-mail and password of the Enlighten account, or paste a token",
        "esta pasarela pide un token: indique el correo y la contraseña de la cuenta Enlighten, o pegue un token",
    ),
    (
        "Enlighten n'ouvre pas de session : désactivez la double authentification, ou collez un jeton",
        "Enlighten gives no session: turn off two-factor authentication, or paste a token",
        "Enlighten no abre sesión: desactive la verificación en dos pasos, o pegue un token",
    ),
    ("la passerelle refuse le jeton collé : collez-en un autre", "the gateway refuses the pasted token: paste a new one", "la pasarela rechaza el token pegado: pegue otro"),
    ("le mot de passe de la FRITZ!Box est requis", "the password of the FRITZ!Box is required", "se necesita la contraseña de la FRITZ!Box"),
    ("le broker refuse l'utilisateur ou le mot de passe", "the broker refused the user or the password", "el broker rechaza el usuario o la contraseña"),
    ("le serveur NUT demande un utilisateur et un mot de passe", "the NUT server wants a user and a password", "el servidor NUT pide un usuario y una contraseña"),
    ("le serveur NUT refuse cet utilisateur ou ce mot de passe", "the NUT server refuses this user or password", "el servidor NUT rechaza este usuario o esta contraseña"),
    ("Kodi refuse l'utilisateur ou le mot de passe de son contrôle à distance", "Kodi refuses the user or the password of its remote control", "Kodi rechaza el usuario o la contraseña de su control remoto"),
    ("Kodi ne lit rien pour l'instant", "Kodi is playing nothing right now", "Kodi no reproduce nada por ahora"),
    ("Kodi ne peut être ni allumé ni éteint depuis Breezone", "Kodi cannot be turned on or off from Breezone", "Kodi no se puede encender ni apagar desde Breezone"),
    ("cette adresse ne répond pas comme un serveur Jellyfin ou Emby", "this address does not answer like a Jellyfin or Emby server", "esta dirección no responde como un servidor Jellyfin o Emby"),
    ("le serveur refuse cette clé API : créez-en une autre dans son tableau de bord", "the server refuses this API key: create another one in its dashboard", "el servidor rechaza esta clave API: cree otra en su panel de control"),
    ("ce lecteur n'est pas connecté au serveur : ouvrez son application", "this player is not connected to the server: open its app", "este reproductor no está conectado al servidor: abra su aplicación"),
    ("ce lecteur ne peut être ni allumé ni éteint depuis Breezone", "this player cannot be turned on or off from Breezone", "este reproductor no se puede encender ni apagar desde Breezone"),
    ("activez « HTTP API v2 locale » dans l'application go-e (Internet, Paramètres avancés)", "turn on “Local HTTP API v2” in the go-e app (Internet, Advanced settings)", "active «API HTTP v2 local» en la aplicación go-e (Internet, Ajustes avanzados)"),
    ("la borne go-e refuse ce réglage", "the go-e charger refuses this setting", "el cargador go-e rechaza este ajuste"),
    ("la borne KEBA refuse cette commande", "the KEBA charger refuses this command", "el cargador KEBA rechaza esta orden"),
    ("evcc demande son mot de passe d'administration, ou refuse celui qui est donné", "evcc asks for its administration password, or refuses the one given", "evcc pide su contraseña de administración, o rechaza la que se ha dado"),
    ("cette adresse ne répond pas comme un serveur evcc", "this address does not answer like an evcc server", "esta dirección no responde como un servidor evcc"),
    ("le lecteur P1 n'envoie aucun relevé : vérifiez son port et le câble du compteur", "the P1 reader sends no reading: check its port and the cable of the meter", "el lector P1 no envía ninguna lectura: compruebe su puerto y el cable del contador"),
    ("la clé de déchiffrement a 32 caractères (0 à 9, A à F)", "the decryption key has 32 characters (0 to 9, A to F)", "la clave de descifrado tiene 32 caracteres (0 a 9, A a F)"),
    ("les relevés de ce compteur sont chiffrés : donnez la clé de déchiffrement", "the readings of this meter are encrypted: give the decryption key", "las lecturas de este contador están cifradas: dé la clave de descifrado"),
    ("la clé de déchiffrement ne correspond pas à ce compteur", "the decryption key is not that of this meter", "la clave de descifrado no es la de este contador"),
    ("donnez la clé API de Solcast", "give the API key of Solcast", "dé la clave API de Solcast"),
    ("Solcast refuse cette clé API", "Solcast refuses this API key", "Solcast rechaza esta clave API"),
    ("Solcast : la limite de demandes de la journée est atteinte", "Solcast: the limit of requests of the day is reached", "Solcast: se ha alcanzado el límite de peticiones del día"),
    ("ce compte Solcast ne déclare aucun panneau : ajoutez un « Home PV System » sur son site", "this Solcast account declares no panel: add a “Home PV System” on its site", "esta cuenta Solcast no declara ningún panel: añada un «Home PV System» en su sitio"),
    ("Solcast : pas de prévision pour l'instant, redemandée dans l'heure", "Solcast: no forecast for now, asked again within the hour", "Solcast: sin previsión por ahora, se volverá a pedir en una hora"),
    ("connectez votre compte Tibber", "connect your Tibber account", "conecte su cuenta Tibber"),
    ("Tibber refuse ce jeton : créez-en un autre sur developer.tibber.com", "Tibber refuses this token: create another one on developer.tibber.com", "Tibber rechaza este token: cree otro en developer.tibber.com"),
    ("aucun logement de ce compte n'a de Tibber Pulse : ses prix se choisissent dans les réglages de l'électricité", "no home of this account has a Tibber Pulse: its prices are chosen in the electricity settings", "ninguna vivienda de esta cuenta tiene un Tibber Pulse: sus precios se eligen en los ajustes de electricidad"),
    ("Tibber n'envoie aucune mesure : vérifiez que le Pulse est en ligne dans l'application Tibber", "Tibber sends no measure: check that the Pulse is online in the Tibber app", "Tibber no envía ninguna medida: compruebe que el Pulse está en línea en la aplicación Tibber"),
    ("ce compte Tibber n'a pas de contrat en cours", "this Tibber account has no contract in progress", "esta cuenta Tibber no tiene ningún contrato en curso"),
    ("cette adresse ne répond pas comme un boîtier ESPSomfy RTS", "this address does not answer like an ESPSomfy RTS controller", "esta dirección no responde como un ESPSomfy RTS"),
    ("cette adresse ne répond pas comme un boîtier Duco : il lui faut une Connectivity Board 2 à jour", "this address does not answer like a Duco box: it needs an up-to-date Connectivity Board 2", "esta dirección no responde como un equipo Duco: necesita una Connectivity Board 2 actualizada"),
    ("le pont Tedee refuse ce jeton : copiez celui de son API locale dans l'application Tedee", "the Tedee bridge refuses this token: copy the one of its local API in the Tedee app", "el puente Tedee rechaza este token: copie el de su API local en la aplicación Tedee"),
    ("la serrure Tedee n'est pas à portée de son pont", "the Tedee lock is out of the reach of its bridge", "la cerradura Tedee no está al alcance de su puente"),
    ("DoorBird refuse cet utilisateur ou ce mot de passe : prenez ceux d'un utilisateur créé dans son application", "DoorBird refuses this user or this password: take those of a user made in its app", "DoorBird rechaza este usuario o esta contraseña: use los de un usuario creado en su aplicación"),
    ("cet utilisateur DoorBird n'a pas le droit nécessaire : donnez-lui « Regarder en permanence » et « API » dans son application", "this DoorBird user lacks the permission needed: give it “Watch always” and “API operator” in its app", "este usuario DoorBird no tiene el permiso necesario: dele «Ver siempre» y «API» en su aplicación"),
    ("le spa Intex ne répond pas : vérifiez son Wi-Fi et son adresse", "the Intex spa does not answer: check its Wi-Fi and its address", "el spa Intex no responde: compruebe su Wi-Fi y su dirección"),
    ("Airthings refuse ce client API : vérifiez son identifiant et son secret", "Airthings refuses this API client: check its id and its secret", "Airthings rechaza este cliente API: compruebe su identificador y su secreto"),
    ("Airthings : trop de demandes, réessayez plus tard", "Airthings: too many requests, try again later", "Airthings: demasiadas peticiones, vuelva a intentarlo más tarde"),
    ("donnez l'identifiant et le secret du client API Airthings", "give the id and the secret of the Airthings API client", "dé el identificador y el secreto del cliente API de Airthings"),
    ("aucun capteur Airthings dans ce compte", "no Airthings monitor in this account", "ningún sensor Airthings en esta cuenta"),
    ("Hydrawise refuse cette clé API : copiez celle de votre compte", "Hydrawise refuses this API key: copy the one of your account", "Hydrawise rechaza esta clave API: copie la de su cuenta"),
    ("Hydrawise : trop de demandes, réessayez dans quelques minutes", "Hydrawise: too many requests, try again in a few minutes", "Hydrawise: demasiadas peticiones, vuelva a intentarlo en unos minutos"),
    ("aucune zone d'arrosage dans ce compte Hydrawise", "no watering zone in this Hydrawise account", "ninguna zona de riego en esta cuenta Hydrawise"),
    ("Flipr refuse cet e-mail ou ce mot de passe", "Flipr refuses this e-mail or this password", "Flipr rechaza este correo o esta contraseña"),
    ("aucun appareil Flipr dans ce compte", "no Flipr device in this account", "ningún aparato Flipr en esta cuenta"),
    ("iopool refuse cette clé API : copiez celle de son application", "iopool refuses this API key: copy the one of its app", "iopool rechaza esta clave API: copie la de su aplicación"),
    ("aucun bassin dans ce compte iopool", "no pool in this iopool account", "ninguna piscina en esta cuenta iopool"),
    ("Météo-France ne couvre pas cet endroit : vérifiez l'emplacement de la maison", "Météo-France does not cover this place: check the location of the home", "Météo-France no cubre este lugar: compruebe la ubicación de la casa"),
    ("placez d'abord la maison sur la carte, ou donnez sa latitude et sa longitude", "first place the home on the map, or give its latitude and longitude", "sitúe primero la casa en el mapa, o dé su latitud y su longitud"),
    ("l'identifiant Free Mobile a 8 chiffres", "the Free Mobile identifier has 8 digits", "el identificador Free Mobile tiene 8 cifras"),
    ("Free Mobile : trop de SMS en peu de temps, réessayez plus tard", "Free Mobile: too many SMS in a short time, try again later", "Free Mobile: demasiados SMS en poco tiempo, vuelva a intentarlo más tarde"),
    ("Free Mobile refuse : vérifiez l'identifiant et la clé, et que l'option « Notifications par SMS » est activée", "Free Mobile refuses: check the identifier and the key, and that the option “Notifications par SMS” is on", "Free Mobile rechaza: compruebe el identificador y la clave, y que la opción «Notifications par SMS» está activada"),
    ("l'adresse du serveur ntfy commence par https:// ou http://", "the address of the ntfy server begins with https:// or http://", "la dirección del servidor ntfy empieza por https:// o http://"),
    ("un sujet ntfy n'a que des lettres sans accent, des chiffres, - et _ (64 au plus)", "an ntfy topic only has letters without accents, digits, - and _ (64 at most)", "un tema ntfy solo tiene letras sin acento, cifras, - y _ (64 como máximo)"),
    ("cette adresse ne répond pas comme un serveur ntfy", "this address does not answer like an ntfy server", "esta dirección no responde como un servidor ntfy"),
    ("ntfy refuse ce sujet : il lui faut un jeton d'accès qui a le droit d'y écrire", "ntfy refuses this topic: it needs an access token allowed to write there", "ntfy rechaza este tema: necesita un token de acceso con permiso para escribir en él"),
    ("ntfy : trop de messages, réessayez plus tard", "ntfy: too many messages, try again later", "ntfy: demasiados mensajes, vuelva a intentarlo más tarde"),
    ("la clé et le jeton de Pushover ont 30 caractères", "the key and the token of Pushover have 30 characters", "la clave y el token de Pushover tienen 30 caracteres"),
    ("Pushover : la limite de messages du mois est atteinte", "Pushover: the limit of messages of the month is reached", "Pushover: se ha alcanzado el límite de mensajes del mes"),
    ("Pushover refuse ce jeton d'application", "Pushover refuses this application token", "Pushover rechaza este token de aplicación"),
    ("Pushover refuse cette clé, ou aucun appareil n'est actif sur ce compte", "Pushover refuses this key, or no device is active on this account", "Pushover rechaza esta clave, o ningún dispositivo está activo en esta cuenta"),
    ("ce n'est pas l'URL d'un webhook Discord (https://discord.com/api/webhooks/…)", "this is not the URL of a Discord webhook (https://discord.com/api/webhooks/…)", "esto no es la URL de un webhook de Discord (https://discord.com/api/webhooks/…)"),
    ("ce webhook Discord n'existe plus : créez-en un autre dans les paramètres du salon", "this Discord webhook no longer exists: create another one in the settings of the channel", "este webhook de Discord ya no existe: cree otro en los ajustes del canal"),
    ("Discord : trop de messages, réessayez plus tard", "Discord: too many messages, try again later", "Discord: demasiados mensajes, vuelva a intentarlo más tarde"),
];

/// Around what the hardware answered, a name: the French words before and after it, then the others.
const AROUND: &[[(&str, &str); 3]] = &[
    [
        ("collecte des déchets : aucun calendrier public pour ", " ; indiquez les jours de chaque bac"),
        ("waste collection: no public calendar for ", "; give the days of each bin"),
        ("recogida de residuos: ningún calendario público para ", "; indique los días de cada cubo"),
    ],
    [
        ("collecte des déchets : « ", " » n'est pas compris. Exemples : lundi, jeudi ; mercredi semaines paires ; 1er mardi du mois ; 05/11/2026"),
        ("waste collection: “", "” is not understood. Examples: Monday, Thursday; Wednesday even weeks; first Tuesday of the month; 05/11/2026"),
        ("recogida de residuos: «", "» no se entiende. Ejemplos: lunes, jueves; miércoles semanas pares; primer martes del mes; 05/11/2026"),
    ],
    [("Reolink : identifiants refusés (", ")"), ("Reolink: user or password refused (", ")"), ("Reolink: usuario o contraseña rechazados (", ")")],
    [("Enlighten refuse l'e-mail ou le mot de passe (", ")"), ("Enlighten refuses the e-mail or the password (", ")"), ("Enlighten rechaza el correo o la contraseña (", ")")],
    [
        ("la FRITZ!Box refuse l'utilisateur `", "` ou son mot de passe"),
        ("the FRITZ!Box refuses the user `", "` or its password"),
        ("la FRITZ!Box rechaza el usuario `", "` o su contraseña"),
    ],
    [
        ("l'utilisateur `", "` n'a pas le droit Smart Home sur la FRITZ!Box"),
        ("the user `", "` does not have the Smart Home right on the FRITZ!Box"),
        ("el usuario `", "` no tiene el permiso Smart Home en la FRITZ!Box"),
    ],
    [("Delta Dore refuse l'e-mail ou le mot de passe (", ")"), ("Delta Dore refuses the e-mail or the password (", ")"), ("Delta Dore rechaza el correo o la contraseña (", ")")],
    [
        ("Google Nest : ouvrez ", " , donnez votre accord avec le compte Google des thermostats, puis copiez l'adresse obtenue dans « Code »"),
        ("Google Nest: open ", " , agree with the Google account of the thermostats, then copy the address reached in « Code »"),
        ("Google Nest: abra ", " , acepte con la cuenta de Google de los termostatos y copie la dirección obtenida en « Código »"),
    ],
    [
        ("Google refuse le code (", ") : videz « Code » et connectez à nouveau, un code ne sert qu'une fois et quelques minutes"),
        ("Google refuses the code (", "): empty « Code » and connect again, a code serves once and for a few minutes"),
        ("Google rechaza el código (", "): vacíe « Código » y vuelva a conectar, un código sirve una vez y unos minutos"),
    ],
    [
        ("Daikin Onecta : ouvrez ", " , donnez votre accord avec le compte Onecta, puis copiez l'adresse obtenue (même si la page ne s'affiche pas) dans « Code »"),
        ("Daikin Onecta: open ", " , agree with the Onecta account, then copy the address reached (even if the page does not show) in « Code »"),
        ("Daikin Onecta: abra ", " , acepte con la cuenta Onecta y copie la dirección obtenida (aunque la página no se muestre) en « Código »"),
    ],
    [
        ("Daikin Onecta refuse le code (", ") : videz « Code » et connectez à nouveau, un code ne sert qu'une fois et quelques minutes"),
        ("Daikin Onecta refuses the code (", "): empty « Code » and connect again, a code serves once and for a few minutes"),
        ("Daikin Onecta rechaza el código (", "): vacíe « Código » y vuelva a conectar, un código sirve una vez y unos minutos"),
    ],
    [
        ("la borne KEBA ", " ne répond pas : activez ses fonctions UDP (interrupteur DSW1.3 sur ON) et vérifiez son adresse"),
        ("the KEBA charger ", " does not answer: turn on its UDP functions (switch DSW1.3 on ON) and check its address"),
        ("el cargador KEBA ", " no responde: active sus funciones UDP (interruptor DSW1.3 en ON) y compruebe su dirección"),
    ],
    [("Pushover refuse : ", ""), ("Pushover refuses: ", ""), ("Pushover rechaza: ", "")],
    [("Discord refuse : ", ""), ("Discord refuses: ", ""), ("Discord rechaza: ", "")],
];

/// An error of a module, in every language.
pub fn fault(s: &str) -> Text {
    if let Some((fr, en, es)) = FIXED.iter().find(|(fr, en, _)| *fr == s || *en == s) {
        return Text { fr: (*fr).into(), en: (*en).into(), es: (*es).into() };
    }
    let around = AROUND.iter().find_map(|words| {
        let kept = words[..2].iter().find_map(|(before, after)| s.strip_prefix(before)?.strip_suffix(after))?;
        let [fr, en, es] = words.map(|(before, after)| format!("{before}{kept}{after}"));
        Some(Text { fr, en, es })
    });
    around.unwrap_or_else(|| Text::plain(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_told_in_every_language_whatever_the_module_wrote() {
        assert_eq!(fault("Tasmota : mot de passe refusé").en, "Tasmota: password refused");
        assert_eq!(fault("the broker refused the user or the password").fr, "le broker refuse l'utilisateur ou le mot de passe");
        assert_eq!(fault("Reolink : identifiants refusés (login failed)").es, "Reolink: usuario o contraseña rechazados (login failed)");
        assert_eq!(fault("the FRITZ!Box refuses the user `camille` or its password").fr, "la FRITZ!Box refuse l'utilisateur `camille` ou son mot de passe");
        assert_eq!(fault("made up"), Text::plain("made up"));
    }

    /// A module whose words changed must be translated again here.
    #[test]
    fn each_message_is_one_a_module_says() {
        let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../modules");
        let mut code = String::new();
        for dir in std::fs::read_dir(modules).unwrap().flatten() {
            for file in std::fs::read_dir(dir.path().join("src")).into_iter().flatten().flatten() {
                code.push_str(&std::fs::read_to_string(file.path()).unwrap_or_default());
            }
        }
        for (fr, en, _) in FIXED {
            assert!(code.contains(&format!("\"{fr}\"")) || code.contains(&format!("\"{en}\"")), "no module says « {fr} »");
        }
        for [fr, en, _] in AROUND {
            assert!([fr, en].iter().any(|(before, _)| code.contains(&format!("\"{before}{{"))), "no module says « {}… »", fr.0);
        }
    }
}
