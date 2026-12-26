#!/usr/bin/env bash
# Runs the built PengVIn mod folder ($1) in a stand-in for PengVIn, with a made-up save, and asks it as the page does.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mod="$(cd "$1" && pwd)"
work="$(mktemp -d)"
trap 'kill %1 2>/dev/null || true; rm -rf "$work"' EXIT
gcc -std=c11 -Wall -Wextra -Werror -o "$work/host" "$here/host.c" -ldl

chmod -x "$mod/leonida-link-server" # as some archive tools leave it
slot="$work/.local/share/PengVIn/saves/7952987A/saves/1/2/SARC0015~f3ad35e1a05a7da0/v7"
mkdir -p "$slot" "$work/data"
{ printf 'ASAV'; head -c 1000 /dev/zero; } > "$slot/0"
printf 'second' > "$slot/1"
touch -d '1 minute ago' "$slot/0" "$slot/1"

mkfifo "$work/input"
env -i HOME="$work" PATH="$PATH" "$work/host" "$mod" "$work/data" < "$work/input" > "$work/log" &
exec 9> "$work/input"
ask() { curl -s -m 5 -H 'Origin: https://trackleonida.pages.dev' "$@"; }
for _ in $(seq 50); do ask -o /dev/null http://127.0.0.1:47621/v1/status && break; sleep .1; done
ask http://127.0.0.1:47621/v1/status | grep -q '"app":"leonida-link"'
ask http://127.0.0.1:47621/v1/save?since= | grep -aq 'SARC0015~f3ad35e1a05a7da0/v7/0'
test "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:47621/v1/save)" = 403
told() { ask -o /dev/null "http://127.0.0.1:47621/v1/updated?key=00000000000000$1&found=$2&lang=$3"; sleep .3; }
told a1 1 fr
told a2 3 en
printf n >&9; sleep .3 # notifications off
told a3 7 en
exec 9>&- # the game stops
wait %1
cat "$work/log"
grep -q 'ready on 127.0.0.1:47621' "$work/log"
grep -qx 'toast 5000: Leonida Tracker mis à jour : 1 nouvel objet trouvé' "$work/log"
grep -qx 'toast 5000: Leonida Tracker updated: 3 new items found' "$work/log"
if grep -q '7 new\|@updated' "$work/log"; then echo 'a notification while they are off' >&2; exit 1; fi
sleep .5
if ask -o /dev/null http://127.0.0.1:47621/v1/status; then echo 'the program outlived the game' >&2; exit 1; fi
echo 'PengVIn mod: OK'
