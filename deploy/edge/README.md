# The owner's edge server

The hub and the push relay run as two Docker Compose projects on the owner's edge server, beside Pangolin. Pangolin's Traefik serves both: `hub.abushanab.net` and `push.abushanab.net`. This folder keeps what that server runs, so a change goes through review first. The owner's infrastructure notes (Obsidian, `Infrastructure/Home Office Private Cloud/Harness Manager Hub and Push Relay.md`) describe the server, the secrets and how to reach them.

| File | On the server |
| --- | --- |
| `hrm-deploy.sh` | `/root/bin/hrm-deploy.sh`. It is bound to the release's deploy key, and runs `hub X.Y.Z` or `relay X.Y.Z`: pull, start, health check, roll back on failure. |
| `relay-compose.yml` | `/root/hrm-push-relay/docker-compose.yml`. Its `secrets/` folder holds the three files from Infisical. |
| `traefik-routes.yml` | The relay's part of `/root/config/traefik/dynamic_config.yml`, with the hub's routes beside it. |

The hub's compose file is `/root/hrm-hub/docker-compose.yml`. It is the same as `deploy/hub/docker-compose.yml`, but without Caddy and on the `pangolin` network.

## Releases

A release tag builds both images (`release.yml`, jobs `hub` and `push-relay`). The `edge` job then deploys each one, but only when its sources changed since the previous release:

- hub: `crates/hub`, `deploy/hub/Dockerfile`, `Cargo.toml`, `Cargo.lock`
- relay: `crates/push-relay`, `crates/companion-proto`, `deploy/push-relay/Dockerfile`, `Cargo.toml`, `Cargo.lock`

The job needs the secret `EDGE_DEPLOY_KEY` and the variables `EDGE_HOST` and `EDGE_KNOWN_HOSTS`. It skips itself where `EDGE_HOST` is not set.

The relay's image package (`ghcr.io/abushanab-net/hrm-push-relay`) is created private by its first release. The server pulls without a login, so set the package to public once, the way the hub's package already is. It holds no secret.

## By hand

- Deploy or roll back: `ssh root@<edge> /root/bin/hrm-deploy.sh hub 1.24.0`.
- See what runs: `docker ps`. Each `.env` names the version (`HUB_TAG`, `RELAY_TAG`).
- After a change to a file here, copy it to the server and keep a backup of the file it replaces.
