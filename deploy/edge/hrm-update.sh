#!/bin/sh
# Brings the hub and the push relay to the newest published release. hrm-update.timer runs it on the edge server, so
# nothing has to connect to that server: the runners have no fixed IP that its firewall could allow.
# Each version is tried once per service: one that failed its health check is not started again every few minutes,
# and a rollback by hand stays until the next release. Forget what was tried: rm /var/lib/hrm-update/*
set -eu
state=${HRM_UPDATE_STATE:-/var/lib/hrm-update}
deploy=${HRM_UPDATE_DEPLOY:-/root/bin/hrm-deploy.sh}
# the page redirects to .../releases/tag/vX.Y.Z; unlike the API it has no hourly limit per address
url=$(curl -fsS -m 20 -o /dev/null -w '%{redirect_url}' https://github.com/abushanab-net/HarnessManager/releases/latest)
v=${url##*/tag/v}
printf '%s' "$v" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "no version in '$url'" >&2; exit 1; }
mkdir -p "$state"
failed=0
for s in hub relay; do
  tried=$(cat "$state/$s" 2>/dev/null || echo 0.0.0)
  # only forward: when a release is deleted, the one before it is the latest again
  [ "$tried" != "$v" ] && [ "$(printf '%s\n%s\n' "$tried" "$v" | sort -V | tail -n1)" = "$v" ] || continue
  code=0
  "$deploy" "$s" "$v" || code=$?
  # 3: started, unhealthy, rolled back. Anything else (the image is not pushed yet, no network) is tried again
  case $code in 0|3) echo "$v" > "$state/$s" ;; esac
  [ $code -eq 0 ] || failed=1
done
exit $failed
