#!/bin/sh
# hrm-deploy.sh against stand-ins for docker, curl, flock and sleep. Run: sh deploy/edge/hrm-deploy.test.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir "$t/bin" "$t/hrm-hub"
# the digest a release names is in digest-<version>; an image's id is its digest; "up" runs what .env names, or fails
# for a version listed in broken; the health check answers unless that version is listed in sick
cat > "$t/bin/docker" <<'SH'
#!/bin/sh
echo "docker $*" >> "$T/calls"
tag=$(sed -n 's/^HUB_TAG=//p' "$T/hrm-hub/.env")
case "$1 ${2:-}" in
  "pull -q") [ ! -e "$T/no-pull" ] ;;
  "inspect --format") cat "$T/running" ;;
  "compose ps") echo container ;;
  "image inspect") echo "${5#*@}" ;;
  "image prune") : ;;
  "compose up")
    if [ -e "$T/stop" ]; then kill -TERM "$PPID"; rm "$T/stop"; exit 0; fi
    grep -qx "${tag%%@*}" "$T/broken" && exit 1
    echo "${tag#*@}" > "$T/running" ;;
esac
SH
cat > "$t/bin/curl" <<'SH'
#!/bin/sh
for a; do url=$a; done
case "$url" in
  */health) tag=$(sed -n 's/^HUB_TAG=//p' "$T/hrm-hub/.env"); grep -qx "${tag%%@*}" "$T/sick" || printf ok ;;
  */image-hub.digest) v=${url%/*}; cat "$T/digest-${v##*/v}" 2>/dev/null || exit 22 ;;
esac
SH
printf '#!/bin/sh\n' > "$t/bin/flock"; cp "$t/bin/flock" "$t/bin/sleep"
chmod +x "$t/bin/"*
d() { printf 'sha256:%064d' "$1"; }
for n in 1 2 3; do d $n > "$t/digest-1.$n.0"; done
: > "$t/broken"; : > "$t/sick"; echo old > "$t/running"
echo 'HUB_ADMIN_TOKEN=keep' > "$t/hrm-hub/.env"; echo 'HUB_TAG=1.0.0' >> "$t/hrm-hub/.env"
# run <expected exit code> <expected HUB_TAG> <arguments>
run() {
  want=$1 tag=$2; shift 2; code=0; : > "$t/calls"
  T="$t" PATH="$t/bin:$PATH" HRM_DEPLOY_ROOT="$t" HRM_DEPLOY_LOCK="$t" sh "$here/hrm-deploy.sh" "$@" > "$t/out" 2>&1 || code=$?
  got=$(sed -n 's/^HUB_TAG=//p' "$t/hrm-hub/.env")
  [ "$code" = "$want" ] && [ "$got" = "$tag" ] && grep -qx 'HUB_ADMIN_TOKEN=keep' "$t/hrm-hub/.env" ||
    { echo "FAIL $*: exit $code, HUB_TAG=$got; expected exit $want, $tag" >&2; cat "$t/out" >&2; exit 1; }
}
never() { ! grep -q "$1" "$t/calls" || { echo "FAIL: ran '$1'" >&2; exit 1; }; }
echo 1.1.0 > "$t/broken"
run 3 1.0.0 hub 1.1.0                                 # a container that does not start is rolled back
run 3 1.0.0 hub 1.1.0                                 # and again: the good version is not forgotten
: > "$t/broken"; echo 1.1.0 > "$t/sick"
run 3 1.0.0 hub 1.1.0                                 # starts, but never healthy
: > "$t/sick"; touch "$t/stop"
run 3 1.0.0 hub 1.1.0                                 # stopped half way (a timeout, a shutdown)
run 0 "1.1.0@$(d 1)" hub 1.1.0
run 0 "1.1.0@$(d 1)" hub 1.1.0; never 'compose up'    # already runs
echo 1.2.0 > "$t/broken"; sed -i "s/^HUB_TAG=.*/HUB_TAG=1.2.0/" "$t/hrm-hub/.env"
run 3 "1.1.0@$(d 1)" hub 1.2.0                        # a power cut left .env at a version that never ran
: > "$t/broken"
run 1 "1.1.0@$(d 1)" hub 1.4.0; never docker          # the release names no image
echo 'sha256:x' > "$t/digest-1.4.0"
run 1 "1.1.0@$(d 1)" hub 1.4.0; never docker
touch "$t/no-pull"
run 1 "1.1.0@$(d 1)" hub 1.2.0; never 'compose up'    # the registry does not hold the image named
rm "$t/no-pull"
run 0 "1.2.0@$(d 2)" hub 1.2.0
grep -q "pull -q ghcr.io/abushanab-net/hrm-hub:1.2.0@$(d 2)" "$t/calls" || { echo "FAIL: not pulled by digest" >&2; exit 1; }
run 0 "1.0.0@$(d 9)" hub 1.0.0 "$(d 9)"               # by hand, a release from before the digests
run 2 "1.0.0@$(d 9)" hub '1.2.0
x'
run 2 "1.0.0@$(d 9)" web 1.2.0
echo "hrm-deploy.sh: ok"
