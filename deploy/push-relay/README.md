# Phone push relay

Run one relay beside the hub on the owner's Docker server. The hub's Caddy handles HTTPS. The relay has no published host port and writes no request or provider access logs.

## Start it

From the repository root on the server, with the hub already running and DNS for `push.example.com` pointing to it:

```sh
sudo install -d -m 0750 -o root -g 65532 /etc/hrm-push
sudo install -m 0640 -o root -g 65532 deploy/push-relay/config.example.json /etc/hrm-push/config.json
# Create the signing key once. Preserve it across restarts and restores.
sudo sh -c 'set -C; umask 077; openssl rand -hex 32 > /etc/hrm-push/relay.key'
sudo chgrp 65532 /etc/hrm-push/relay.key
sudo chmod 0640 /etc/hrm-push/relay.key
docker compose -f deploy/push-relay/docker-compose.yml up -d --build
```

The compose file joins the existing `hub_default` network. If the hub uses a custom project name, set `HUB_NETWORK` to the name shown by `docker network ls`. Set `PUSH_CONFIG_DIR` to override the host configuration directory. Inside the image, `PUSH_CONFIG` defaults to `/etc/hrm-push/config.json`.

The hub's stock Caddy image needs the rate-limit module for this site. Build a local replacement with this Dockerfile, tag it (for example `caddy-push:local`), and set the hub Compose service's `caddy.image` to that tag. Recreate the Caddy container with its existing volumes. Verify that `caddy list-modules` inside it includes `http.handlers.rate_limit` before reloading. [Rate-limit module](https://github.com/mholt/caddy-ratelimit)

```dockerfile
FROM caddy:2-builder AS build
RUN xcaddy build --with github.com/mholt/caddy-ratelimit
FROM caddy:2
COPY --from=build /usr/bin/caddy /usr/bin/caddy
```

Append this site to the hub's mounted Caddyfile, substituting the real hostname. Caddy faces the internet directly and allows five registrations per remote IP per minute. Keep request and debug logging disabled here and at upstream proxies.

```caddyfile
push.example.com {
    route {
        rate_limit {
            zone push_registration {
                match {
                    method POST
                    path /v1/register
                }
                key {remote_host}
                events 5
                window 1m
            }
        }
        reverse_proxy hrm-push-relay:8788
    }
    handle_errors {
        @limited expression {err.status_code} == 429
        respond @limited "Too many registrations" 429
        respond "Push relay unavailable" 503
    }
}
```

```sh
docker compose -f deploy/hub/docker-compose.yml exec caddy caddy reload --config /etc/caddy/Caddyfile --adapter caddyfile
curl --fail https://push.example.com/health
```

Set **Settings → Connections → Phone push relay** on each desktop to the HTTPS origin. Clear the field to disable wakes. A signed phone enrollment takes effect on the next request. A provider outage or a slow relay leaves the hook free to take a local answer.

The phone needs no setting of its own. It reads the relay's address from its computer when it connects, registers its device token there and hands the computer the handle and secret. This happens once the owner has allowed notifications on the phone, and again whenever the token or the relay changes.

## The published image, and the home cluster

A release tag `vX.Y.Z` publishes `ghcr.io/abushanab-net/hrm-push-relay:X.Y.Z` from the release workflow (`latest` moves once the release is published), built from this Dockerfile on the home office runners. Nothing in the image is secret. To build it by hand from the repository root: `docker build -f deploy/push-relay/Dockerfile -t ghcr.io/abushanab-net/hrm-push-relay:dev .`

On Kubernetes the relay is one Deployment with exactly one replica (`strategy: Recreate`), because the replay window and the rate limits live in that one process and its SQLite file:

- Image `ghcr.io/abushanab-net/hrm-push-relay:X.Y.Z`, container port 8788, a read-only root filesystem, all capabilities dropped.
- It runs as user 65532. Set `fsGroup: 65532` so that user can write the volume.
- A 1 Gi volume at `/data` for `push.db`.
- A Secret mounted read-only at `/etc/hrm-push` with `config.json` (from `config.example.json`), `relay.key` (`openssl rand -hex 32`, made once and kept) and `firebase.json` (the service-account key below).
- Liveness and readiness: `GET /health` answers `ok`.
- An Ingress with a public certificate for the relay's host name. Limit `POST /v1/register` to five a minute per address at the ingress, as the Caddy site above does, and keep request logging off for this host.

The relay must be reachable from the phones wherever they are and from each desktop. It calls out to `oauth2.googleapis.com` and `fcm.googleapis.com` (and `api.push.apple.com` once Apple is set up).

## Credentials

The relay reads three files from `/etc/hrm-push`: `config.json`, `relay.key` and `firebase.json`. The Android builds read the app's `google-services.json` from the GitHub secret `ANDROID_GOOGLE_SERVICES_JSON`. `setup-firebase.ps1` makes all four. Keep copies in a secret manager, never in a repository, and store them again after a new key or project.

The example starts without provider accounts. Health, registration and removal work in this configuration. A wake for an unconfigured provider returns HTTP 503 and keeps the registration.

- **Firebase**. Create a Firebase project and add an Android app with the package name `net.abushanab.harnessmanager`. Its `google-services.json` goes into the phone app's build (the app repository's README says where). Enable Firebase Cloud Messaging HTTP v1 for the project. Supply a service-account JSON with permission `cloudmessaging.messages.create`. Set `fcm_service_account_file` to its mounted path, e.g. `"/etc/hrm-push/firebase.json"`. [Firebase authorization](https://firebase.google.com/docs/cloud-messaging/send/v1-api)
- **Apple**. Supply an APNs token-signing .p8 key, its key ID and team ID from an Apple Developer membership with push enabled for `net.abushanab.harnessmanager`. Set `apns` to `{"key_file":"/etc/hrm-push/AuthKey.p8","key_id":"YOUR_KEY_ID","team_id":"YOUR_TEAM_ID","sandbox":true}`. Choose the environment matching the device's entitlement. Alerts use the bundle ID as the topic. Live updates use the activity's push token, the `.push-type.liveactivity` topic suffix and an empty ActivityKit content state. Register the activity token separately and send only live wakes to its handle. [APNs token authentication](https://developer.apple.com/documentation/usernotifications/establishing-a-token-based-connection-to-apns) · [ActivityKit push updates](https://developer.apple.com/videos/play/wwdc2023/10185/)

Keep keys outside the repository and readable by the container's UID/GID 65532. Restart the relay after changing configuration. Back up the signing key with the SQLite volume. Replacing the key requires phones to register again.

## Wire contract

1. The phone posts `{"platform":"android","token":"..."}` or `{"platform":"ios","token":"..."}` to `/v1/register`. HTTP 201 returns a random `relay_handle` and a 32-byte hex `secret`. Transfer both fields to the enrolled computer over mutual TLS using `PUT /c1/push` (`Client::push_register_signed`). A legacy handle alone cannot sign a wake.
2. Post `{"relay_handle":"...","kind":"needs","collapse_id":"..."}` to `/v1/wake`. Use an opaque collapse ID of 1–64 ASCII letters, digits, underscores or hyphens. The kinds are `needs` (a request opened), `low` (a limit window went under 20%), `reset` (a window that was low has reset) and `live` (an ActivityKit update). A wake carries its kind and nothing else: no account, session or text of the computer's. An Android phone receives a data message with the kind and words the alert itself, under the rules kept on that phone. An iPhone receives the alert text from the relay: “A session needs you”, “An account is running low” or “An account has room again”.
3. Sign wakes and `DELETE /v1/register/{handle}` using `X-HRM-Timestamp` (Unix milliseconds) and `X-HRM-Signature` (hex HMAC-SHA256). Decode the secret from hex. The exact signed bytes are the uppercase HTTP method, a newline, the absolute request path, a newline, the decimal timestamp, a newline and the raw UTF-8 body (empty on DELETE). Send the same serialized bytes that were signed.
4. Synchronize sender and relay clocks. Timestamps must be less than 60 seconds old and at most five seconds ahead. After a restart with stored handles, sign after the relay's startup time plus five seconds. This excludes every signature the previous instance could have accepted. The relay remembers accepted signatures in memory, including failed delivery attempts. A repeated wake gets 409. Each handle has ten accepted attempts per rolling minute. Excess wakes get 429. A fresh signed deletion still works.
5. HTTP 204 means the provider accepted the wake or the registration was removed. A permanent token rejection removes that handle and returns 410. Unavailable providers return 503. The desktop sends best effort with a two-second timeout and no application retries. To turn off an enrollment, remove it from the computer with `DELETE /c1/push`. To retire a relay handle entirely, send the signed relay DELETE.

SQLite persists only the random handle, platform and device token. The relay derives each handle's secret with HMAC-SHA256 under the signing key. Run one instance per database so one replay and rate-limit window covers every wake.

Registering the same device token rotates its handle and secret. The device's wake limit survives rotation. New registrations are limited to 10 a minute from one address and 600 a minute in all (429 past that), the address being the last one the proxy in front adds to X-Forwarded-For. An Android token is first checked with Firebase (a dry run that reaches no phone): one Firebase does not know gets 400 and takes no place in the minute's 600; one that cannot be checked at that moment is let in. At 10,000 registrations the relay drops the oldest one that no push ever reached, a token registered again counting from its latest registration. If a push reached every one, it returns 429 for a new token and still allows rotation and removal. An upgrade retains the newest handle for each token. An older database already over capacity can shrink or rotate its existing registrations. Failed signatures are limited to 30 per minute per in-memory bucket, shared by signed wakes and deletions. A right signature is accepted whatever the bucket holds.
