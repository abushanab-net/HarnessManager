#!/bin/sh
# Puts one release of the hub or the push relay on the owner's edge server, where both run beside Pangolin.
# Installed as /root/bin/hrm-deploy.sh and bound to the release's deploy key in /root/.ssh/authorized_keys:
#   command="/root/bin/hrm-deploy.sh",no-port-forwarding,no-X11-forwarding,no-agent-forwarding,no-pty ssh-ed25519 ...
# so that key can run this and nothing else. The release sends "hub 1.24.0" or "relay 1.24.0".
# By hand: /root/bin/hrm-deploy.sh hub 1.24.0
# A version that does not answer its health check within a minute is rolled back to the one that ran before.
set -euf
# shellcheck disable=SC2086 # the words are checked one by one below; -f keeps them from expanding
set -- ${SSH_ORIGINAL_COMMAND:-$*}
[ $# -eq 2 ] || { echo "usage: hub|relay X.Y.Z" >&2; exit 2; }
case "$1" in
  hub)   dir=/root/hrm-hub;         image=ghcr.io/abushanab-net/hrm-hub;        var=HUB_TAG;   host=hub.abushanab.net ;;
  relay) dir=/root/hrm-push-relay;  image=ghcr.io/abushanab-net/hrm-push-relay; var=RELAY_TAG; host=push.abushanab.net ;;
  *) echo "unknown service: $1" >&2; exit 2 ;;
esac
v=$2
printf '%s' "$v" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "not a version: $v" >&2; exit 2; }
exec 9>"/run/lock/hrm-deploy-$1.lock"
flock -w 600 9
cd "$dir"
prev=$(sed -n "s/^$var=//p" .env)
docker pull -q "$image:$v" >/dev/null
running=$(docker inspect --format '{{.Image}}' "$(docker compose ps -q | head -n1)" 2>/dev/null || true)
if [ "$running" = "$(docker image inspect --format '{{.Id}}' "$image:$v")" ]; then echo "$1 $v already runs"; exit 0; fi
set_tag() { grep -q "^$var=" .env && sed -i "s/^$var=.*/$var=$1/" .env || echo "$var=$1" >> .env; }
healthy() {
  for _ in $(seq 30); do
    [ "$(curl -s -m 5 --resolve "$host:443:127.0.0.1" "https://$host/health")" = ok ] && return 0
    sleep 2
  done
  return 1
}
set_tag "$v"
docker compose up -d --quiet-pull
if healthy; then
  echo "$1 $v runs (was ${prev:-latest})"
  docker image prune -f >/dev/null
  exit 0
fi
echo "$1 $v failed its health check; back to ${prev:-latest}" >&2
set_tag "${prev:-latest}"
docker compose up -d
exit 1
