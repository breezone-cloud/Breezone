# Bluetooth

*English: [bluetooth.md](bluetooth.md) · Français : [bluetooth.fr.md](bluetooth.fr.md)*

| | |
|---|---|
| Módulo | `bluetooth` |
| Conexión | red local, por un relé |

## Cómo añadirlo

Breezone no escucha el Bluetooth por sí mismo: un aparato de la casa, al alcance de los sensores, le transmite lo que oye.

**Con un ESP32 con ESPHome**, añada a su configuración:

```yaml
esp32_ble_tracker:
bluetooth_proxy:
```

**Con un Shelly** de 2.ª generación o posterior (Plus, Pro, Gen3, Gen4) conectado a la corriente, active el Bluetooth en sus ajustes. Breezone pone en él un pequeño script, `breezone-bluetooth`, y lo retira con el módulo.

Después, instale el módulo desde **Ajustes › Módulos › Añadir un módulo** y dé la dirección del relé (varios: separados por comas). Los sensores aparecen en cuanto hablan; un botón, con su primera pulsación.

Un sensor cifrado aparece con su dirección, que sirve para dar su clave en los ajustes del módulo: `54:48:E6:8F:80:A5=231d39c1…`. La clave de un sensor Xiaomi (su «bind key») se crea al añadirlo en la aplicación Xiaomi Home y se guarda en la cuenta de Xiaomi: una vez vinculada esa cuenta (**Cuenta Xiaomi**, en la página del módulo), Breezone la encuentra solo. Después de añadir un sensor nuevo en la aplicación, use **Probar** en la cuenta.

## Compatible

- Shelly BLU Button, BLU Door/Window, BLU Motion, BLU H&T, BLU RC Button 4, BLU Wall Switch 4
- Sensores en formato BTHome v2: b-parasite, termómetros con el firmware ATC/pvvx, montajes caseros

- Xiaomi Mijia y los sensores de su aplicación (Qingping, Linptech, Yeelight, Miaomiaoce, HHCC): termómetros (LYWSDCGQ, LYWSD02, LYWSD03MMC, MJWSD05MMC, CGG1, CGDK2…), apertura (MCCGQ02HL, MS1BB, CGH1), movimiento (RTCGQ02LM, HS1BB, XMPIRO2SXS), presencia (ES3, ES5BB, XMOSB01XS), fuga, humo, plantas (Flower Care), botones, básculas
- Govee: termómetros (H5051, H5052, H5071, H5072, H5074, H5075, H5100 a H5108, H5110, H5112, H5129, H5140, H5174, H5177, H5178, H5179), sondas de cocina (H5055, H5181 a H5185, H5191, H5198), botones (H5122, H5125, H5126), apertura (H5123), movimiento (H5121), vibración (H5124), presencia (H5127, H5130)
- Inkbird: IBS-TH, IBS-TH2, IBS-P01B, IBS-P02B, ITH-11-B, ITH-13-B, ITH-21-B, IAM-T2, sondas de cocina iBBQ
- ThermoPro: TP357, TP358, TP359, TP393 y otros de las series TP35 y TP39, TP59, sondas de cocina TP96x y TP97x

## Conviene saber

- Un ESP32 solo atiende a un cliente a la vez, el último que lo pide: si ya transmite el Bluetooth a otro programa, este deja de recibir.
- Un Shelly protegido con contraseña no puede servir de relé.
- Los sensores de los vecinos también pueden aparecer: se descartan en los ajustes del módulo.
- La pulsación triple y el giro de una rueda no se recogen.
- Un mensaje Bluetooth sin cifrar puede ser imitado por alguien al alcance: no lo use para abrir una puerta.
- Algunos sensores Govee, Inkbird y ThermoPro solo dan su nombre o sus medidas si se les piden: el ESP32 debe escuchar en modo activo (el ajuste por defecto de `esp32_ble_tracker`).
- Algunos sensores de movimiento no anuncian el final: llega tras 2 minutos sin otro movimiento.
- Las cerraduras y pulseras Xiaomi no se leen, ni los sensores a los que hay que conectarse (Inkbird IAM-T1, IHT-2PB, INT-11P-B, IDT-34c-B).

---

[← Todas las marcas](https://breezone.cloud/es/integrations/)
