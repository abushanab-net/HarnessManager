# The owner's edge server

The hub and the push relay run as two Docker Compose projects on the owner's edge server, beside Pangolin. Pangolin's Traefik serves both: `hub.abushanab.net` and `push.abushanab.net`. This folder keeps what that server runs, so a change goes through review first. The owner's infrastructure notes (Obsidian, `Infrastructure/Home Office Private Cloud/Harness Manager Hub and Push Relay.md`) describe the server, the secrets and how to reach them.

| File | On the server |
| --- | --- |
| `hrm-deploy.sh` | `/root/bin/hrm-deploy.sh`. Runs `hub X.Y.Z` or `relay X.Y.Z`: check the image against the release, pull, start, health check, roll back on failure. |
| `hrm-update.sh` | `/root/bin/hrm-update.sh`. Finds the newest published release and runs `hrm-deploy.sh` for both services. |
| `hrm-update.service`, `hrm-update.timer` | `/etc/systemd/system/`. Run `hrm-update.sh` every 10 minutes. |
| `relay-compose.yml` | `/root/hrm-push-relay/docker-compose.yml`. Its `secrets/` folder holds the three files from Infisical. |
| `traefik-routes.yml` | The relay's part of `/root/config/traefik/dynamic_config.yml`, with the hub's routes beside it. |

The hub's compose file is `/root/hrm-hub/docker-compose.yml`. It is the same as `deploy/hub/docker-compose.yml`, but without Caddy and on the `pangolin` network. Copy its `mem_limit` there too.

## Releases

A release tag builds both images (`release.yml`, jobs `hub` and `push-relay`). The server fetches them itself: within about 10 minutes of a release being published, `hrm-update.timer` brings both services to it. Nothing connects to the server, so its SSH port stays closed to the release runners, which have no fixed IP, and GitHub holds no key to it.

The server runs only the image the release names. After publishing, `release.yml` (job `images`) puts each image's digest on the release as `image-hub.digest` and `image-relay.digest`. `hrm-deploy.sh` reads it, writes the tag to `.env` as `X.Y.Z@sha256:...`, and Docker refuses any other image. Someone who can write only to the image packages cannot change what runs here. Someone who can change the release itself still can. Until the digest is there, nothing changes and the next round tries again.

Each version is tried once per service. One that does not start or fails its health check is rolled back to the last version that passed (`.hrm-good` beside `.env`) and not started again, and a rollback by hand stays until the next release. When the image cannot be pulled, the next round tries again. A failed update shows only in the server's log, not in GitHub.

The relay's image package (`ghcr.io/abushanab-net/hrm-push-relay`) is created private by its first release. The server pulls without a login, so set the package to public once, the way the hub's package already is. It holds no secret.

## Install the updater

Once, as root on the server, and again whenever a script here changes. Install the version that checks digests only after a release that has them is out; before that it changes nothing and says so. The first run also updates both services:

```sh
cd "$(mktemp -d)"
base=https://raw.githubusercontent.com/abushanab-net/HarnessManager/develop/deploy/edge
for f in hrm-deploy.sh hrm-update.sh hrm-update.service hrm-update.timer; do curl -fsSO "$base/$f" || echo "FAILED: $f"; done
[ -f /root/bin/hrm-deploy.sh ] && cp -p /root/bin/hrm-deploy.sh /root/bin/hrm-deploy.sh.bak
install -D -m 755 -t /root/bin hrm-deploy.sh hrm-update.sh
install -m 644 -t /etc/systemd/system hrm-update.service hrm-update.timer
systemctl daemon-reload
systemctl enable --now hrm-update.timer
systemctl start hrm-update.service
journalctl -u hrm-update -n 20 --no-pager
```

## By hand

- Deploy or roll back, on the server: `/root/bin/hrm-deploy.sh hub 1.24.0`.
- A release without a digest (made before this check, or deleted since: only the newest 2 are kept) needs it by hand: `/root/bin/hrm-deploy.sh hub 1.24.0 sha256:...`. The digest of the version that runs is in `.env`. For another, take it from the package page on GitHub.
- Update now: `systemctl start hrm-update.service`. What it did: `journalctl -u hrm-update`.
- Stop updating: `systemctl disable --now hrm-update.timer`.
- See what runs: `docker ps`. Each `.env` names the version (`HUB_TAG`, `RELAY_TAG`).
- After a change to a file here, copy it to the server and keep a backup of the file it replaces.
