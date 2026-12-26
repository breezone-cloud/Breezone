//! What the modules say of a product found on the network ("identifiant et mot de passe de la
//! caméra"). Modules write it in French: it is translated here, piece by piece (they are joined by
//! " · "). What is not known (a name, a range) stays as it is.

use super::Text;

const FIXED: &[(&str, &str, &str)] = &[
    ("acceptez Breezone sur le téléviseur pour l'ajouter", "accept Breezone on the TV to add it", "acepte Breezone en el televisor para añadirlo"),
    ("activez d'abord HTTPS dans l'application Reolink", "turn on HTTPS in the Reolink app first", "active primero HTTPS en la aplicación Reolink"),
    ("API locale", "local API", "API local"),
    (
        "API locale à activer dans l'application HomeWizard Energy",
        "local API to turn on in the HomeWizard Energy app",
        "API local que hay que activar en la aplicación HomeWizard Energy",
    ),
    (
        "appairage : maintenir le bouton marche du contrôleur 5 à 7 s",
        "pairing: hold the power button of the controller for 5 to 7 s",
        "vinculación: mantenga pulsado el botón de encendido del controlador de 5 a 7 s",
    ),
    ("appuyez sur son bouton pour l'ajouter", "press its button to add it", "pulse su botón para añadirlo"),
    (
        "cette Apple TV ne propose pas d'appairage par code (tvOS 15 ou plus récent requis)",
        "this Apple TV does not offer pairing with a code (tvOS 15 or later needed)",
        "este Apple TV no ofrece vinculación por código (requiere tvOS 15 o posterior)",
    ),
    ("chiffré", "encrypted", "cifrado"),
    ("chiffré : clé de l'API requise", "encrypted: API key needed", "cifrado: se necesita la clave de la API"),
    (
        "compte administrateur du NAS, sans double authentification",
        "administrator account of the NAS, without two-step sign-in",
        "cuenta de administrador del NAS, sin verificación en dos pasos",
    ),
    (
        "créez une clé d'API dans UniFi OS › Paramètres › Control Plane › Intégrations",
        "create an API key in UniFi OS › Settings › Control Plane › Integrations",
        "cree una clave de API en UniFi OS › Ajustes › Control Plane › Integraciones",
    ),
    ("déjà appairé à un autre contrôleur", "already paired with another controller", "ya vinculado a otro controlador"),
    (
        "donnez l'utilisateur et le mot de passe de son interface web",
        "give the user and the password of its web interface",
        "indique el usuario y la contraseña de su interfaz web",
    ),
    ("à appairer avec son code", "to pair with its code", "se vincula con su código"),
    ("e-mail et mot de passe du compte TP-Link à donner", "asks for the e-mail and the password of the TP-Link account", "pide el correo y la contraseña de la cuenta TP-Link"),
    ("identifiant et mot de passe d'un utilisateur DoorBird", "user and password of a DoorBird user", "usuario y contraseña de un usuario DoorBird"),
    ("identifiant et mot de passe de la caméra", "user and password of the camera", "usuario y contraseña de la cámara"),
    ("identifiant et mot de passe d'un utilisateur de la FRITZ!Box", "user and password of a user of the FRITZ!Box", "usuario y contraseña de un usuario de la FRITZ!Box"),
    (
        "la clé vient du compte Meross relié dans Réglages › Comptes et services",
        "the key comes from the Meross account linked in Settings › Accounts and services",
        "la clave viene de la cuenta Meross vinculada en Ajustes › Cuentas y servicios",
    ),
    (
        "l'accès est limité : dans ses Réglages (AirPlay et HomeKit), autorisez l'accès à tout le monde sur le réseau",
        "its access is limited: in its Settings (AirPlay and HomeKit), allow everyone on the network",
        "el acceso está limitado: en sus Ajustes (AirPlay y HomeKit), permita el acceso a todos en la red",
    ),
    (
        "le jeton vient du compte Xiaomi relié dans Réglages › Comptes et services",
        "the token comes from the Xiaomi account linked in Settings › Accounts and services",
        "el token viene de la cuenta Xiaomi vinculada en Ajustes › Cuentas y servicios",
    ),
    ("monophasé", "single-phase", "monofásico"),
    ("monophasé : 3 voies indépendantes", "single-phase: 3 independent channels", "monofásico: 3 canales independientes"),
    (
        "mot de passe : laissez-le vide si le compte Delta Dore est connecté",
        "password: leave it empty if the Delta Dore account is connected",
        "contraseña: déjela vacía si la cuenta Delta Dore está conectada",
    ),
    ("pas encore pris en charge", "not supported yet", "aún no compatible"),
    ("première génération", "first generation", "primera generación"),
    ("protégé par mot de passe", "protected by a password", "protegido con contraseña"),
    ("saisissez le code affiché par l'Apple TV pour l'ajouter", "enter the code shown by the Apple TV to add it", "introduzca el código que muestra el Apple TV para añadirlo"),
    ("saisissez le code affiché par le téléviseur pour l'ajouter", "enter the code shown by the TV to add it", "introduzca el código que muestra el televisor para añadirlo"),
    (
        "ses mesures ne passent pas par HomeKit : elles viennent du compte Netatmo",
        "its measures do not go through HomeKit: they come from the Netatmo account",
        "sus medidas no pasan por HomeKit: vienen de la cuenta Netatmo",
    ),
    ("sur pile : pas encore pris en charge", "on battery: not supported yet", "con pila: aún no compatible"),
    (
        "TaHoma : compte Somfy (mode développeur activé sur somfy.com) ; Energeasy Connect : jeton de l'API locale (Réglages › Ma maison › Maintenance › la box › API locale)",
        "TaHoma: Somfy account (developer mode turned on at somfy.com); Energeasy Connect: token of the local API (Settings › My home › Maintenance › the box › Local API)",
        "TaHoma: cuenta Somfy (modo desarrollador activado en somfy.com); Energeasy Connect: token de la API local (Ajustes › Mi casa › Mantenimiento › la central › API local)",
    ),
    ("toutes les enceintes de son réseau Sonos", "all the speakers of its Sonos network", "todos los altavoces de su red Sonos"),
    ("triphasé", "three-phase", "trifásico"),
    (
        "un utilisateur du serveur NUT est utile pour le bip, le test de la batterie et les prises pilotables",
        "a user of the NUT server is useful for the beeper, the battery test and the outlets that can be driven",
        "un usuario del servidor NUT es útil para el pitido, la prueba de la batería y las tomas controlables",
    ),
    (
        "verrouillé : désactivez « Verrouiller l'appareil » dans l'application Broadlink",
        "locked: turn off “Lock device” in the Broadlink app",
        "bloqueado: desactive «Bloquear dispositivo» en la aplicación Broadlink",
    ),
    (
        "acceptez Breezone sur l'écran de la Freebox pour l'ajouter",
        "accept Breezone on the screen of the Freebox to add it",
        "acepte Breezone en la pantalla de la Freebox para añadirla",
    ),
    ("mot de passe administrateur de la Livebox", "administrator password of the Livebox", "contraseña de administrador de la Livebox"),
    ("utilisateur et mot de passe de UniFi Network", "user and password of UniFi Network", "usuario y contraseña de UniFi Network"),
    ("mot de passe de la page web de l'onduleur", "password of the web page of the inverter", "contraseña de la página web del inversor"),
    ("mot de passe administrateur de la Bbox", "administrator password of the Bbox", "contraseña de administrador de la Bbox"),
    ("mot de passe administrateur de la SFR Box", "administrator password of the SFR Box", "contraseña de administrador de la SFR Box"),
    ("mot de passe du Gateway", "password of the Gateway", "contraseña del Gateway"),
    ("appairage : appuyer sur le bouton sous le hub", "pairing: press the button under the hub", "asociación: pulsar el botón bajo el hub"),
    ("mot de passe : celui de son Wi-Fi, écrit sous le boîtier", "password: the one of its Wi-Fi, written under the box", "contraseña: la de su Wi-Fi, escrita bajo la caja"),
    (
        "maintenez son bouton jusqu'à ce que son voyant clignote pour l'ajouter",
        "hold its button until its light flashes to add it",
        "mantenga pulsado su botón hasta que parpadee su luz para añadirlo",
    ),
    ("utilisateur et mot de passe de Frigate", "user and password of Frigate", "usuario y contraseña de Frigate"),
];

/// Around a number, a name: the French words before and after it, then the others.
const AROUND: &[[(&str, &str); 3]] = &[
    [("", " bouches"), ("", " vents"), ("", " bocas")],
    [("", " enceintes HEOS, ajoutées ensemble"), ("", " HEOS speakers, added together"), ("", " altavoces HEOS, añadidos juntos")],
    [("", " micro-onduleur"), ("", " micro-inverter"), ("", " microinversor")],
    [("", " micro-onduleurs"), ("", " micro-inverters"), ("", " microinversores")],
    [("", " panneau"), ("", " panel"), ("", " panel")],
    [("", " panneaux"), ("", " panels"), ("", " paneles")],
    [("", " zones"), ("", " zones"), ("", " zonas")],
    [("boîtier Wi-Fi ", ""), ("Wi-Fi logger ", ""), ("módulo Wi-Fi ", "")],
    [("accessoire « ", " »"), ("accessory “", "”"), ("accesorio «", "»")],
    [("capteur « ", " »"), ("sensor “", "”"), ("sensor «", "»")],
    [("fenêtre « ", " »"), ("window “", "”"), ("ventana «", "»")],
    [("lumière « ", " »"), ("light “", "”"), ("luz «", "»")],
    [("pont « ", " »"), ("bridge “", "”"), ("puente «", "»")],
    [("prise « ", " »"), ("outlet “", "”"), ("enchufe «", "»")],
    [("volet « ", " »"), ("shutter “", "”"), ("persiana «", "»")],
    [("« ", " »"), ("“", "”"), ("«", "»")],
];

fn piece(s: &str) -> Text {
    if let Some((fr, en, es)) = FIXED.iter().find(|(fr, ..)| *fr == s) {
        return Text { fr: (*fr).into(), en: (*en).into(), es: (*es).into() };
    }
    let around = AROUND.iter().find_map(|[(before, after), en, es]| {
        let kept = s.strip_prefix(before)?.strip_suffix(after)?;
        let put = |(b, a): &(&str, &str)| format!("{b}{kept}{a}");
        Some(Text { fr: s.into(), en: put(en), es: put(es) })
    });
    around.unwrap_or_else(|| Text::plain(s))
}

/// A note of a module, in every language.
pub fn note(s: &str) -> Text {
    let pieces: Vec<Text> = s.split(" · ").map(piece).collect();
    let join = |of: fn(&Text) -> &str| pieces.iter().map(of).collect::<Vec<_>>().join(" · ");
    Text { fr: s.into(), en: join(|t| &t.en), es: join(|t| &t.es) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_is_translated_and_names_are_kept() {
        assert_eq!(note("« Cave » · toutes les enceintes de son réseau Sonos").en, "“Cave” · all the speakers of its Sonos network");
        assert_eq!(note("2 micro-onduleurs · 8 panneaux · chiffré").es, "2 microinversores · 8 paneles · cifrado");
        assert_eq!(note("HomeKit · pont « Entrée » · à appairer avec son code").en, "HomeKit · bridge “Entrée” · to pair with its code");
        assert_eq!(note("ws_az · 10 zones").es, "ws_az · 10 zonas");
        assert_eq!(note("« Garage » · activez d'abord HTTPS dans l'application Reolink").en, "“Garage” · turn on HTTPS in the Reolink app first");
        assert_eq!(note("made up").en, "made up");
    }

    /// A module that says something new must be translated here.
    #[test]
    fn the_fixed_notes_of_the_modules_are_known() {
        let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../modules");
        let mut seen = 0;
        for dir in std::fs::read_dir(modules).unwrap().flatten() {
            let Ok(code) = std::fs::read_to_string(dir.path().join("src/lib.rs")) else { continue };
            for part in code.split("note: Some(\"").skip(1) {
                let said = part.split("\".into()").next().unwrap();
                seen += 1;
                assert!(FIXED.iter().any(|(fr, ..)| *fr == said), "{}: « {said} » is not in i18n/notes.rs", dir.path().display());
            }
        }
        assert!(seen > 10, "{seen}");
    }
}
