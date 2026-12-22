# The relay of the notifications

Google and Apple take the notifications of an app from its publisher only. The Breezone servers
therefore give theirs to this Cloudflare Worker, which passes them on to Firebase Cloud Messaging
(and, through it, to Apple). A server without it still tells its messages in the activity feed and
to an ntfy topic.

What it sees: the token of the phone, a random reference, and a text encrypted with a key that only
the server and the phone have (AES-256-GCM). It stores nothing and logs nothing.

## Deploying it

Once, by the publisher of the apps:

1. **Firebase**, project of the apps › *Project settings* › *Service accounts* › *Generate new
   private key*: a JSON file. Give this account the role *Firebase Cloud Messaging API Admin* only.
2. **Apple Developer** › *Keys*: a key with *Apple Push Notifications service (APNs)*, a `.p8` file.
   In Firebase, *Project settings* › *Cloud Messaging* › the iOS app › *APNs authentication key*:
   give this file, its Key ID and the Team ID.
3. **Cloudflare**, with the domain `breezone.cloud` in the account, from this folder:

   ```bash
   npx wrangler login
   npx wrangler deploy
   npx wrangler secret put FIREBASE_SERVICE_ACCOUNT < service-account.json
   ```

Then delete both files or keep them in a password manager: neither belongs in this repository.

`curl -i -X POST https://push.breezone.cloud/v1/send -d '{}'` answers 400 when it runs.

## Another relay

`BREEZONE_PUSH_RELAY` gives a server another address, or `off` to send nothing to the phones. A
relay of one's own only reaches an app built with one's own Firebase project.

## Tests

`npm test` (Node, nothing to install).
