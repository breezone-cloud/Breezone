//! What the modules say when their hardware refuses them (a wrong password, a right missing).
//! Modules write it in French or in English: it is translated here. What is not known stays as
//! it is.

use super::Text;

const FIXED: &[(&str, &str, &str)] = &[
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
];

/// Around what the hardware answered, a name: the French words before and after it, then the others.
const AROUND: &[[(&str, &str); 3]] = &[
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
