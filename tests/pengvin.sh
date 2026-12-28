#!/usr/bin/env bash
# Runs the built PengVIn mod folder ($1) in a stand-in for PengVIn and the game, with a made-up save, asks it as the page
# does, and plays with its menu.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mod="$(cd "$1" && pwd)"
work="$(mktemp -d)"
trap 'kill %1 2>/dev/null || true; rm -rf "$work"' EXIT
gcc -std=gnu11 -Wall -Wextra -Werror -o "$work/host" "$here/host.c" -ldl

chmod -x "$mod/leonida-link-server" # as some archive tools leave it
slot="$work/.local/share/PengVIn/saves/7952987A/saves/1/2/SARC0015~f3ad35e1a05a7da0/v7"
mkdir -p "$slot" "$work/data" "$work/out" "$work/bin"
{ printf 'ASAV'; head -c 1000 /dev/zero; } > "$slot/0"
printf 'second' > "$slot/1"
touch -d '1 minute ago' "$slot/0" "$slot/1"

printf '#!/bin/sh\necho "$1" >> "%s/opened"\n' "$work" > "$work/bin/xdg-open"
chmod +x "$work/bin/xdg-open"

mkfifo "$work/input"
env -i HOME="$work" PATH="$work/bin:$PATH" LANG=fr_FR.UTF-8 "$work/host" "$mod" "$work/data" "$work/out" < "$work/input" > "$work/log" &
exec 9> "$work/input"
ask() { curl -s -m 5 -H 'Origin: https://trackleonida.pages.dev' "$@"; }
for _ in $(seq 50); do ask -o /dev/null http://127.0.0.1:47621/v1/status && break; sleep .1; done
ask http://127.0.0.1:47621/v1/status | grep -q '"app":"leonida-link"'
ask http://127.0.0.1:47621/v1/save?since= | grep -aq 'SARC0015~f3ad35e1a05a7da0/v7/0'
test "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:47621/v1/save)" = 403
told() { ask -o /dev/null "http://127.0.0.1:47621/v1/updated?key=00000000000000$1&found=$2&lang=$3"; }
do_() { printf '%s\n' "$*" >&9; }
F8=119 TAB=9 ENTER=13 ESCAPE=27 BACK=8 LEFT=37 UP=38 RIGHT=39 DOWN=40 M=77 PAD_A=195 PAD_B=196 PAD_DOWN=204
fail() { echo "$1" >&2; head -60 "$work/out/frame" "$work/out/map" >&2; cat "$work/log" >&2; exit 1; }
# Waits until the test, on the last frame or the markers, is true
until_() { for _ in $(seq 160); do if "$@"; then return; fi; sleep .05; done; fail "never: $*"; }
shows() { grep -qF "$1" "$work/out/frame"; }
hides() { ! grep -qF "$1" "$work/out/frame"; }
ini() { until_ grep -qF "$1" "$work/data/leonida-link.ini"; }
markers() { test "$(wc -l < "$work/out/map")" -eq "$1"; }
on_map() { grep -qP "$1" "$work/out/map"; }
not_on_map() { ! grep -qP "$1" "$work/out/map"; }

until_ shows 'notifications' # frames run
hides text || fail 'something on screen before the player asks'
shows $'kept\t0\t0' || fail 'keys kept from the game before the player asks'
do_ key $ENTER; until_ grep -qx 'key 13 passed' "$work/log"

# The menu, in the language of the computer, with the page that asked above
do_ key $F8
until_ shows 'Connecté à Leonida Tracker'
for words in 'Repères' 'Notifications' 'Affichage' 'Général' 'Afficher les repères' 'Carte du menu' 'Mini-carte' 'F8 : fermer' $'kept\t9\t2'; do until_ shows "$words"; done
do_ key $TAB; until_ shows 'Voir un exemple'
do_ key $DOWN; do_ key $ENTER; until_ shows $'notifications\t0' # PengVIn's own switch follows
ini 'notifications = off'
grep -qx 'key 13 kept' "$work/log"
told a1 1 fr; sleep .3; hides 'nouvel objet' || fail 'a notification while they are off'
do_ notify 1; until_ shows $'notifications\t1'; sleep .1 # and the menu follows PengVIn's
told a2 1 fr; until_ shows '1 nouvel objet trouvé'
told a3 3 en; until_ shows '4 nouveaux objets trouvés' # one notification, in the language of the menu
do_ key $PAD_DOWN; do_ key $RIGHT; ini 'notification_time = long'
# The menu: its size, and moved by hand, then back in its corner
do_ key $TAB; until_ shows 'Position du menu'
do_ key $DOWN; do_ key $DOWN; do_ key $LEFT; ini 'menu_size = 90'; do_ key $RIGHT; ini 'menu_size = 100'
do_ key $UP; do_ key $PAD_A; until_ shows 'Flèches : déplacer'
do_ key $LEFT; do_ key $DOWN; do_ key $ENTER; until_ shows 'Libre'; ini 'menu_position = 9'
do_ key $LEFT; ini 'menu_position = top-right'
do_ key $TAB; until_ shows 'Ouvrir Leonida Tracker'; until_ shows 'Automatique'
do_ key $DOWN; do_ key $RIGHT; until_ shows 'Français'; do_ key $RIGHT
until_ shows 'Connected to Leonida Tracker'
do_ key $DOWN; do_ key $ENTER; until_ grep -sqx 'https://trackleonida.pages.dev' "$work/opened"
do_ key $ESCAPE; until_ hides 'Language'; until_ shows $'kept\t0\t0'
grep -qF $'language = en\r' "$work/data/leonida-link.ini"

# The markers: 60 cards in a line and 3 labs, on the minimap then on the map of the menu
list="leonida-places 1
cards$(for i in $(seq 0 59); do printf ' %d,0' $((10 * i)); done)
labs 1,1 2,2 9000,9000"
post() { ask -o /dev/null -w '%{http_code}' --data-binary "$1" http://127.0.0.1:47621/v1/places; }
test "$(post "$list")" = 204
test "$(post 'not a list')" = 400
do_ player 1 0
sleep 1.2; markers 0 || fail 'markers before the player asks'
if grep -q 'names ready' "$work/log"; then fail 'the game changed before the player asks'; fi
do_ key $F8; until_ shows 'Notifications'; do_ key $TAB
until_ shows 'Show the markers'; until_ shows $'\t63'; until_ shows '‹  50  ›'
for _ in 1 2 3 4; do do_ key $DOWN; done
do_ key $RIGHT; do_ key $ENTER
until_ markers 50
test "$(grep -c 'names ready' "$work/log")" = 1 || fail 'the names of the markers'
on_map '^Collectible cards\t0\t0\tbaa4ffb4\t[0-9a-f]{8}\tboth$' && on_map '^Kitty Litter labs\t2\t2\t0493c56c\t[0-9a-f]{8}\tboth$' || fail 'the nearest markers'
do_ player 590 0; until_ on_map '^Collectible cards\t590\t0\t'; until_ markers 50
post "${list/ 590,0/}" > /dev/null; until_ not_on_map '^Collectible cards\t590\t0\t'
do_ key $LEFT; do_ key $ENTER; until_ markers 62; on_map '^Kitty Litter labs\t9000\t9000\t.*\tmenu$' || fail 'the far lab on the menu'
until_ shows 'Enter: show or hide'
do_ letters 1; until_ hides text; test "$(grep -c ^image "$work/out/frame")" -gt 50 || fail 'the letters of the mod'
do_ letters 0; do_ key $TAB; until_ shows 'Show an example'; for _ in 1 2 3; do do_ key $TAB; done; until_ shows 'Show the markers'
sleep 2.2; do_ drop 0; until_ markers 62 # another save is loaded: they come back
do_ held 4938; until_ markers 0; do_ held 0; until_ markers 62 # a mission takes all that was left for the scripts, then ends
for _ in 1 2 3; do do_ key $TAB; done; until_ shows 'Language'; do_ key $DOWN; do_ key $LEFT; until_ shows 'Langue'
until_ on_map '^Labos de litière\t9000\t'
do_ key $PAD_B; until_ hides 'Langue'

# On the minimap alone, they go away while the map of the game is open
do_ key $F8; until_ shows 'Langue'; do_ key $TAB; until_ shows 'Carte du menu'
for _ in 1 2 3 4; do do_ key $DOWN; done; do_ key $ENTER; until_ markers 50
do_ key $F8; until_ hides 'Mini-carte'; sleep .5
do_ key $ESCAPE; sleep .1; do_ run 0; until_ markers 0
grep -qx 'key 27 passed' "$work/log" || fail 'Escape is the game’s once the menu is closed'
sleep .6; do_ run 1; until_ markers 50

# What the player picks up reaches the page before the game saves
watch() { ask -o /dev/null -w '%{http_code}' --data-binary "$1" http://127.0.0.1:47621/v1/watch; }
found() { ask -m 12 "http://127.0.0.1:47621/v1/found?since=$1"; }
key_of() { sed 's/.*"key":"\([0-9a-f]*\)".*/\1/' <<< "$1"; }
do_ find 0000000a
test "$(watch "leonida-watch 1
$(for i in $(seq 100); do printf '%08x ' "$i"; done)")" = 204
test "$(found '')" = '{"key":"0000000000000000","found":[]}' || fail 'a find before the player finds anything'
sleep 3.5 # in the world for a while, and all the items asked once
found 0000000000000000 > "$work/found" & waiting=$!
sleep .3; test ! -s "$work/found" || fail 'the page did not wait'
do_ find 0000001f; start=$(date +%s%N); wait $waiting
echo "a find took $((($(date +%s%N) - start) / 1000000)) ms to reach the page"
first="$(cat "$work/found")"; [[ "$first" == *'"found":["0000001f"]}' ]] || fail "the first find: $first"
told "$(key_of "$first" | tail -c 3)" 1 fr; until_ shows '1 nouvel objet trouvé'
do_ find 00000020; second="$(found "$(key_of "$first")")"; [[ "$second" == *'"found":["0000001f","00000020"]}' ]] || fail "the second find: $second"
do_ lose 00000020; third="$(found "$(key_of "$second")")"; [[ "$third" == *'"found":[]}' ]] || fail "an older save: $third"
do_ ready 0; do_ find 00000021; found "$(key_of "$third")" > "$work/found" & waiting=$!
sleep 1; test ! -s "$work/found" || fail 'the game was asked while it loads'
do_ ready 1; wait $waiting; grep -q '"found":\["00000021"\]' "$work/found" || fail 'the find after the game was ready again'

# The game stops with the menu open: nothing stays on the screen, and the keys are the game's
do_ key $F8; until_ shows 'Carte du menu'; do_ run 0; until_ hides 'Carte du menu'
do_ key $LEFT; until_ grep -qx 'key 37 passed' "$work/log"
do_ run 1; until_ shows 'Carte du menu'; do_ key $F8; until_ hides 'Carte du menu'
exec 9>&- # the game stops
wait %1
cat "$work/log"
grep -q 'ready on 127.0.0.1:47621' "$work/log"
grep -q 'F8 opens the menu' "$work/log"
if grep -q '^toast\|@updated\|@seen\|@places\|@watch\|no names' "$work/log"; then echo 'a line that should not be there' >&2; exit 1; fi
sleep .5
if ask -o /dev/null http://127.0.0.1:47621/v1/status; then echo 'the program outlived the game' >&2; exit 1; fi
echo 'PengVIn mod: OK'
