#!/usr/bin/env bash
# Loads the .asi ($1) in a Windows program under Wine, which Proton is built on, with a save in the prefix.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
export WINEPREFIX="$work/prefix" WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml='
trap 'kill %1 2>/dev/null || true; wineserver -k 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir -p "$work/game"
cp "$1" "$work/game/LeonidaLink.asi"
cat > "$work/loader.c" <<'C'
#include <windows.h>
int main(void) { if (!LoadLibraryA("LeonidaLink.asi")) return 1; Sleep(60000); return 0; }
C
x86_64-w64-mingw32-gcc -o "$work/game/loader.exe" "$work/loader.c"
wineboot -i >/dev/null 2>&1
user="$(ls -d "$WINEPREFIX"/drive_c/users/* | grep -v Public | head -1)"
slot="$user/AppData/Local/VODKA/data/7952987A/saves/1/2/SARC0015~f3ad35e1a05a7da0/v7"
mkdir -p "$slot"
{ printf 'ASAV'; head -c 1000 /dev/zero; } > "$slot/0"
printf 'second' > "$slot/1"
touch -d '1 minute ago' "$slot/0" "$slot/1"
(cd "$work/game" && exec wine loader.exe) &
ask() { curl -s -m 5 -H 'Origin: https://trackleonida.pages.dev' "$@"; }
for _ in $(seq 200); do ask -o /dev/null http://127.0.0.1:47621/v1/status && break; sleep .1; done
ask http://127.0.0.1:47621/v1/status | grep -q '"app":"leonida-link"'
ask 'http://127.0.0.1:47621/v1/save?since=' | grep -aq 'SARC0015~f3ad35e1a05a7da0/v7/0'
echo 'Wine: OK'
