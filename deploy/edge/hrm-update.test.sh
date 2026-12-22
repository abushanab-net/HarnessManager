#!/bin/sh
# hrm-update.sh against a stand-in for curl and for hrm-deploy.sh. Run: sh deploy/edge/hrm-update.test.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
cat > "$t/curl" <<'SH'
#!/bin/sh
printf 'https://github.com/abushanab-net/HarnessManager/releases/%s' "$(cat "$T/latest")"
SH
cat > "$t/deploy" <<'SH'
#!/bin/sh
echo "$1 $2" >> "$T/calls"
exit "$(cat "$T/code-$1" 2>/dev/null || echo 0)"
SH
chmod +x "$t/curl" "$t/deploy"
# run <what the latest page redirects to> <expected exit code> <expected deployments>
run() {
  echo "$1" > "$t/latest"; : > "$t/calls"; code=0
  T="$t" PATH="$t:$PATH" HRM_UPDATE_STATE="$t/state" HRM_UPDATE_DEPLOY="$t/deploy" sh "$here/hrm-update.sh" 2>/dev/null || code=$?
  got=$(tr '\n' ',' < "$t/calls")
  [ "$code" = "$2" ] && [ "$got" = "$3" ] || { echo "FAIL $1: exit $code, deployed '$got'; expected exit $2, '$3'" >&2; exit 1; }
}
run tag/v1.9.0 0 'hub 1.9.0,relay 1.9.0,'
run tag/v1.9.0 0 ''
run tag/v1.10.0 0 'hub 1.10.0,relay 1.10.0,'          # 1.10 is newer than 1.9
run tag/v1.9.0 0 ''                                   # never back
echo 1 > "$t/code-hub"
run tag/v1.11.0 1 'hub 1.11.0,relay 1.11.0,'          # one failure does not stop the other service
run tag/v1.11.0 1 'hub 1.11.0,'                       # and is tried again
echo 3 > "$t/code-hub"
run tag/v1.11.0 1 'hub 1.11.0,'
run tag/v1.11.0 0 ''                                  # rolled back: not started again
run '' 1 ''
run 'tag/v1.12.0;id' 1 ''
echo "hrm-update.sh: ok"
