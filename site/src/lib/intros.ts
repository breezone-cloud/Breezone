import type { Lang } from "./i18n"

/** What a brand brings, for those whose manifest has no description or whose page covers several modules. */
export const INTROS: Partial<Record<string, Record<Lang, string>>> = {
  airzone: {
    fr: "Les zones d'un système Airzone : consigne, mode, ventilation, température, humidité et qualité de l'air, lus et réglés sur le réseau local par le WebServer, ou par le compte Airzone Cloud",
    en: "The zones of an Airzone system: setpoint, mode, fan, temperature, humidity and air quality, read and set on the local network through the WebServer, or through the Airzone Cloud account",
    es: "Las zonas de un sistema Airzone: consigna, modo, ventilación, temperatura, humedad y calidad del aire, leídas y ajustadas en la red local por el WebServer, o por la cuenta de Airzone Cloud",
  },
  anker: {
    fr: "Les batteries Solarbank, les compteurs et les prises Anker SOLIX, en local quand l'appareil le permet, sinon par le compte Anker",
    en: "Anker SOLIX Solarbank batteries, meters and plugs, locally when the device allows it, otherwise through the Anker account",
    es: "Las baterías Solarbank, los contadores y los enchufes Anker SOLIX, en local cuando el aparato lo permite, si no por la cuenta Anker",
  },
  camera: {
    fr: "L'image d'une caméra de n'importe quelle marque, par une URL ou un flux RTSP",
    en: "The picture of a camera of any brand, through a URL or an RTSP stream",
    es: "La imagen de una cámara de cualquier marca, por una URL o un flujo RTSP",
  },
  daikin: {
    fr: "Les climatiseurs Daikin sur le réseau local avec un adaptateur BRP069, et les climatiseurs et pompes à chaleur Altherma de l'appli Onecta par le cloud Daikin",
    en: "Daikin air conditioners on the local network with a BRP069 adapter, and the air conditioners and Altherma heat pumps of the Onecta app through the Daikin cloud",
    es: "Los aires acondicionados Daikin en la red local con un adaptador BRP069, y los aires acondicionados y bombas de calor Altherma de la aplicación Onecta por la nube de Daikin",
  },
  deltadore: {
    fr: "Les volets, l'éclairage, le chauffage et l'alarme d'une box Tydom, pilotés sur le réseau local",
    en: "The shutters, lighting, heating and alarm of a Tydom box, driven on the local network",
    es: "Las persianas, la iluminación, la calefacción y la alarma de una caja Tydom, controladas en la red local",
  },
  denon: {
    fr: "Les amplis Denon et Marantz et les enceintes HEOS, pilotés sur le réseau local",
    en: "Denon and Marantz receivers and HEOS speakers, driven on the local network",
    es: "Los receptores Denon y Marantz y los altavoces HEOS, controlados en la red local",
  },
  deye: {
    fr: "La production des micro-onduleurs Deye avec Wi-Fi intégré, lue sur le réseau local",
    en: "The production of Deye microinverters with built-in Wi-Fi, read on the local network",
    es: "La producción de los microinversores Deye con Wi-Fi integrado, leída en la red local",
  },
  "energy-prices": {
    fr: "Les prix de l'électricité heure par heure en Europe (ENTSO-E, Nord Pool, Octopus, PVPC, Tibber) et l'intensité carbone du réseau",
    en: "Hourly electricity prices in Europe (ENTSO-E, Nord Pool, Octopus, PVPC, Tibber) and the carbon intensity of the grid",
    es: "Los precios de la electricidad hora a hora en Europa (ENTSO-E, Nord Pool, Octopus, PVPC, Tibber) y la intensidad de carbono de la red",
  },
  esphome: {
    fr: "Les appareils ESPHome, lus et pilotés sur le réseau local par leur API native",
    en: "ESPHome devices, read and driven on the local network through their native API",
    es: "Los aparatos ESPHome, leídos y controlados en la red local por su API nativa",
  },
  ezviz: {
    fr: "Les sonnettes et les caméras EZVIZ dans la même application que le reste de la maison",
    en: "EZVIZ doorbells and cameras in the same app as the rest of the home",
    es: "Los timbres y las cámaras EZVIZ en la misma aplicación que el resto de la casa",
  },
  homekit: {
    fr: "Les accessoires HomeKit en Wi-Fi ou Ethernet, pilotés sur le réseau local sans appareil Apple",
    en: "HomeKit accessories over Wi-Fi or Ethernet, driven on the local network without an Apple device",
    es: "Los accesorios HomeKit por Wi-Fi o Ethernet, controlados en la red local sin ningún aparato de Apple",
  },
  hoymiles: {
    fr: "La production de chaque micro-onduleur Hoymiles, lue sur le réseau local par la passerelle DTU, sans passer par le cloud S-Miles",
    en: "The production of each Hoymiles microinverter, read on the local network through the DTU gateway, without the S-Miles cloud",
    es: "La producción de cada microinversor Hoymiles, leída en la red local por la pasarela DTU, sin pasar por la nube S-Miles",
  },
  hue: {
    fr: "Les lampes, les groupes, les scènes et les capteurs d'un pont Philips Hue, pilotés sur le réseau local, et des lumières qui suivent la musique",
    en: "The lamps, groups, scenes and sensors of a Philips Hue bridge, driven on the local network, and lights that follow the music",
    es: "Las lámparas, los grupos, las escenas y los sensores de un puente Philips Hue, controlados en la red local, y luces que siguen la música",
  },
  lg: {
    fr: "Les téléviseurs LG webOS sur le réseau local, et les climatiseurs et l'électroménager LG par le compte ThinQ",
    en: "LG webOS TVs on the local network, and LG air conditioners and appliances through the ThinQ account",
    es: "Los televisores LG webOS en la red local, y los aires acondicionados y electrodomésticos LG por la cuenta ThinQ",
  },
  linky: {
    fr: "La consommation relevée par Enedis sur votre compteur Linky, jour par jour et à la demi-heure, avec son coût et sans boîtier",
    en: "The consumption Enedis reads on your Linky meter, day by day and every half hour, with its cost and without extra hardware",
    es: "El consumo que Enedis lee en su contador Linky, día a día y cada media hora, con su coste y sin ningún aparato añadido",
  },
  matter: {
    fr: "Les appareils Matter de toutes les marques, en Wi-Fi, Ethernet ou Thread, pilotés sur le réseau local",
    en: "Matter devices of every brand, over Wi-Fi, Ethernet or Thread, driven on the local network",
    es: "Los aparatos Matter de todas las marcas, por Wi-Fi, Ethernet o Thread, controlados en la red local",
  },
  melcloud: {
    fr: "Les climatiseurs et les pompes à chaleur Ecodan de Mitsubishi Electric, par le compte MELCloud ou MELCloud Home",
    en: "Mitsubishi Electric air conditioners and Ecodan heat pumps, through the MELCloud or MELCloud Home account",
    es: "Los aires acondicionados y las bombas de calor Ecodan de Mitsubishi Electric, por la cuenta MELCloud o MELCloud Home",
  },
  mqtt: {
    fr: "Les appareils qui publient sur un broker MQTT, celui de Breezone ou le vôtre",
    en: "Devices that publish to an MQTT broker, Breezone's or your own",
    es: "Los aparatos que publican en un broker MQTT, el de Breezone o el suyo",
  },
  netatmo: {
    fr: "Les appareils Netatmo et Legrand Home + Control de votre compte : chauffage, météo, caméras, volets, prises et mesures",
    en: "The Netatmo and Legrand Home + Control devices of your account: heating, weather, cameras, shutters, plugs and measurements",
    es: "Los aparatos Netatmo y Legrand Home + Control de su cuenta: calefacción, tiempo, cámaras, persianas, enchufes y medidas",
  },
  renson: {
    fr: "La ventilation Renson Healthbox 3.0, pièce par pièce, sur le réseau local",
    en: "Renson Healthbox 3.0 ventilation, room by room, on the local network",
    es: "La ventilación Renson Healthbox 3.0, estancia por estancia, en la red local",
  },
  reolink: {
    fr: "Les caméras, sonnettes et enregistreurs Reolink sur le réseau local : image, direct vidéo, projecteur et sirène",
    en: "Reolink cameras, doorbells and recorders on the local network: picture, live video, floodlight and siren",
    es: "Las cámaras, timbres y grabadores Reolink en la red local: imagen, vídeo en directo, foco y sirena",
  },
  shelly: {
    fr: "Les relais, prises, variateurs, volets et compteurs d'énergie Shelly, lus et pilotés sur le réseau local, sans le cloud Shelly",
    en: "Shelly relays, plugs, dimmers, shutters and energy meters, read and driven on the local network, without the Shelly cloud",
    es: "Los relés, enchufes, reguladores, persianas y contadores de energía Shelly, leídos y controlados en la red local, sin la nube de Shelly",
  },
  somfy: {
    fr: "Les volets, stores, portails et autres appareils d'une box Somfy TaHoma ou Rexel Energeasy Connect, pilotés sur le réseau local",
    en: "The shutters, blinds, gates and other devices of a Somfy TaHoma or Rexel Energeasy Connect box, driven on the local network",
    es: "Las persianas, toldos, puertas y otros aparatos de una caja Somfy TaHoma o Rexel Energeasy Connect, controlados en la red local",
  },
  tasmota: {
    fr: "Les appareils passés sous Tasmota, lus et pilotés sur le réseau local",
    en: "Devices running Tasmota, read and driven on the local network",
    es: "Los aparatos con Tasmota, leídos y controlados en la red local",
  },
  tplink: {
    fr: "Les prises et les ampoules TP-Link Kasa et Tapo, pilotées sur le réseau local",
    en: "TP-Link Kasa and Tapo plugs and bulbs, driven on the local network",
    es: "Los enchufes y las bombillas TP-Link Kasa y Tapo, controlados en la red local",
  },
  v2c: {
    fr: "La borne de recharge V2C Trydan, pilotée sur le réseau local : charge, puissance et surplus solaire",
    en: "The V2C Trydan charger, driven on the local network: charging, power and solar surplus",
    es: "El cargador V2C Trydan, controlado en la red local: carga, potencia y excedente solar",
  },
  velux: {
    fr: "Les fenêtres, volets et stores VELUX d'une passerelle KIG 300, pilotés sur le réseau local par HomeKit",
    en: "The VELUX windows, shutters and blinds of a KIG 300 gateway, driven on the local network through HomeKit",
    es: "Las ventanas, persianas y estores VELUX de una pasarela KIG 300, controlados en la red local por HomeKit",
  },
  weather: {
    fr: "La météo, les alertes et la prévision de production solaire, de plusieurs services au choix",
    en: "The weather, the warnings and the solar production forecast, from the services you choose",
    es: "El tiempo, los avisos y la previsión de producción solar, de los servicios que usted elija",
  },
  zigbee: {
    fr: "Les appareils Zigbee de toutes les marques reconnus par Zigbee2MQTT, sans la passerelle de chaque fabricant",
    en: "Zigbee devices of every brand recognised by Zigbee2MQTT, without the gateway of each maker",
    es: "Los aparatos Zigbee de todas las marcas reconocidos por Zigbee2MQTT, sin la pasarela de cada fabricante",
  },
  zwave: {
    fr: "Les appareils Z-Wave, par une clé USB ou un contrôleur sur le réseau",
    en: "Z-Wave devices, through a USB stick or a controller on the network",
    es: "Los aparatos Z-Wave, por una llave USB o un controlador en la red",
  },
}
