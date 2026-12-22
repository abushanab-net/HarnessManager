#!/bin/sh
# Puts one release of the hub or the push relay on the owner's edge server, where both run beside Pangolin.
# Installed as /root/bin/hrm-deploy.sh; hrm-update.sh beside it runs this for every new release.
# By hand: /root/bin/hrm-deploy.sh hub 1.24.0 [sha256:...]
# Only the image the release names is run: its digest is an asset of the GitHub release (release.yml, job images), so
# an image pushed later under the same version is refused. A release without that asset (one made before it existed,
# or already deleted) needs its digest as the third argument.
# A version that does not start, or does not answer its health check within a minute, is rolled back to the last one
# that did (exit 3). The same happens when this script is stopped half way.
set -euf
[ $# -eq 2 ] || [ $# -eq 3 ] || { echo "usage: hub|relay X.Y.Z [sha256:...]" >&2; exit 2; }
root=${HRM_DEPLOY_ROOT:-/root}
case "$1" in
  hub)   dir=$root/hrm-hub;         image=ghcr.io/abushanab-net/hrm-hub;        var=HUB_TAG;   host=hub.abushanab.net ;;
  relay) dir=$root/hrm-push-relay;  image=ghcr.io/abushanab-net/hrm-push-relay; var=RELAY_TAG; host=push.abushanab.net ;;
  *) echo "unknown service: $1" >&2; exit 2 ;;
esac
v=$2
# the whole value, not one line of it
is() { [ "$(printf '%s' "$1" | wc -l)" -eq 0 ] && printf '%s' "$1" | grep -Eq "$2"; }
is "$v" '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "not a version: $v" >&2; exit 2; }
digest=${3:-$(curl -fsSL -m 20 "https://github.com/abushanab-net/HarnessManager/releases/download/v$v/image-$1.digest" || true)}
is "$digest" '^sha256:[0-9a-f]{64}$' || { echo "release $v names no $1 image (yet); nothing changed" >&2; exit 1; }
exec 9>"${HRM_DEPLOY_LOCK:-/run/lock}/hrm-deploy-$1.lock"
flock -w 600 9
cd "$dir"
set_tag() { if grep -q "^$var=" .env; then sed -i "s/^$var=.*/$var=$1/" .env; else echo "$var=$1" >> .env; fi; }
answers() { [ "$(curl -s -m 5 --resolve "$host:443:127.0.0.1" "https://$host/health")" = ok ]; }
healthy() {
  for _ in $(seq 30); do
    answers && return 0
    sleep 2
  done
  return 1
}
# compose reads the tag as version and digest together, so docker itself refuses any other image
want=$v@$digest
# the last tag that passed its check; .env may name one that never did, when a run was cut off
good=$(cat .hrm-good 2>/dev/null || sed -n "s/^$var=//p" .env)
good=${good:-latest}
docker pull -q "$image:$want" >/dev/null
running=$(docker inspect --format '{{.Image}}' "$(docker compose ps -q | head -n1)" 2>/dev/null || true)
if [ "$running" = "$(docker image inspect --format '{{.Id}}' "$image@$digest")" ] && answers; then
  set_tag "$want"; echo "$want" > .hrm-good
  echo "$1 $v already runs"; exit 0
fi
back() {
  trap - EXIT; trap '' HUP INT TERM
  echo "$1 $v did not start or failed its health check; back to $good" >&2
  set_tag "$good"
  # not even the old one starts: not an answer about this version, so the next round tries again
  docker compose up -d || { echo "$1: $good does not start either" >&2; exit 1; }
  exit 3
}
trap 'back "$1"' EXIT
trap 'exit 1' HUP INT TERM
set_tag "$want"
if docker compose up -d --quiet-pull && healthy; then
  echo "$want" > .hrm-good
  trap - EXIT
  echo "$1 $v runs (was $good)"
  docker image prune -f >/dev/null || true
  exit 0
fi
back "$1"
