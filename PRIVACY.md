# Privacy policy — Breezone app

Last updated: 2026-12-22.

The Breezone mobile app connects **only to the Breezone server(s) you add** (usually your own,
self-hosted). It contains no advertising. The only data the author receives are anonymous crash
reports and, if you accept them, anonymous usage statistics (see below).

- **Data stored on the phone**: the addresses of your servers, your user name and a session token,
  kept in the Android Keystore / iOS Keychain. Your password is not stored. Each server also gets an
  identifier of the phone, different for each server and sent to it only, to recognise the phone when you sign in again.
- **Data exchanged**: with your Breezone server only — the state of your installations and the
  commands you send. Use an `https://` address to reach it from outside your home network.
- **Local network**: the app connects to addresses of your local network (e.g. `192.168.1.10`)
  to reach a server at home. On Android 17 and later this requires the « Nearby devices / local
  network » permission, asked at first launch; it is used for nothing else.
- **Crash reports** (on by default, to fix the app): when the app crashes, the technical details of
  the error (stack trace), the app version, the system version and the phone model are sent to the
  author. You can switch them off in Settings › Privacy.
- **Usage statistics** (only if you accept them, asked at first launch, and changeable in Settings ›
  Privacy): the screens opened, app starts, the app version, the system version and the phone model,
  linked to a random identifier created by the app.
- Neither contains your account, the address of your servers, the names of your devices, rooms or
  installations, or any advertising identifier. They are processed by Google
  ([Firebase Crashlytics and Google Analytics for Firebase](https://firebase.google.com/support/privacy)),
  possibly outside the European Union; your IP address is not kept. Crash reports are kept for
  90 days, usage statistics for 2 months.
- **Notifications** (only if you turn them on in Settings › Notifications, for each server): your server
  sends the messages of its automations to your phone through the relay of the author, then Google
  (Firebase Cloud Messaging) and, on an iPhone, Apple. They only see an address of the app on this phone
  and an encrypted content: the key stays on your server and on your phone. The relay keeps nothing.
  Turning the notifications off deletes that address.
- **Presence** (only if you turn it on in Settings › Presence, for each server): the app tells your
  own server, and nobody else, whether the phone is at home, and its address on the home Wi-Fi. On
  iPhone, if you also turn on « Even when the app is closed », iOS watches a zone around the home;
  your position is neither read nor sent, only « at home » or « away ».
- **Your server** stores your accounts, installations and history in its own database. If you connect
  your Airzone account to it, your Airzone credentials are stored encrypted on your server and used to
  talk to Airzone Cloud, which is subject to Airzone's own privacy policy.

Deleting the app removes all its data from the phone. Questions:
[open an issue](https://github.com/breezone-cloud/breezone/issues).
