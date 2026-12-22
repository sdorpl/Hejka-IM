#!/bin/bash
# Zrzuty okien na witrynę (docs/ZRZUTY-WITRYNY.md): Hejka IM na niewidocznym ekranie (Xvfb, skala 200%)
# z danymi pokazowymi z tools/demo-data.py. Zapisuje PNG: lista, rozmowa, pokoj, powiadomienia.
# Użycie: tools/site-shots.sh <hejka-im> <katalog wyniku> [ustawienia JSON, np. '{"skin": "grafitowa"}']
#   Obok programu musi leżeć hejka-xmpp-testserver; z HEJKA_SITE_SKIN=<katalog skórki> – sama lista w tej skórce.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
bin="$(realpath "$1")"; out="$(realpath -m "$2")"; settings="${3:-{\}}"
if [ -z "${HEJKA_SITE_INNER:-}" ]; then
    "$root/tools/heavy-lock.sh" --held || exec "$root/tools/heavy-lock.sh" "$root/tools/site-shots.sh" "$@"
    mkdir -p "$out"
    HEJKA_SITE_INNER=1 exec xvfb-run -a -s "-screen 0 3000x2000x24" "$0" "$bin" "$out" "$settings"
fi
export HEJKA_TEST_WINDOW_SCALE=1 GDK_BACKEND=x11 GDK_SCALE="${HEJKA_SITE_SCALE:-2}" LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1 HEJKA_TEST_OWN_POPUPS=1
X="python3 -I $root/tools/xtest.py"
work="$(mktemp -d)"
export HEJKA_DATA_DIR="$work/data"
# Godziny rozmów w środku dnia niezależnie od pory uruchomienia: strefa przesunięta tak, by była 17.
h=$((17 - 10#$(date -u +%H))); [ "$h" -le 14 ] || h=$((h - 24))
export TZ="Etc/GMT$(printf %+d $((-h)))"
pid=""
trap 'kill $pid 2>/dev/null || true; echo koniec >&"${demo[1]}" 2>/dev/null || true; sleep 1; rm -rf "$out/dane"; [ -z "${HEJKA_SITE_KEEP:-}" ] || cp -r "$work/data" "$out/dane"; rm -rf "$work"' EXIT
fail() { echo "BŁĄD: $*" >&2; import -window root "$out/zz-blad.png" || true; tail -5 "$work/app.log" >&2 || true; exit 1; }
mkdir -p "$HEJKA_DATA_DIR/addons/skins"
printf '%s' "$settings" >"$HEJKA_DATA_DIR/settings.json"
[ -z "${HEJKA_SITE_SKIN:-}" ] || cp -r "$HEJKA_SITE_SKIN" "$HEJKA_DATA_DIR/addons/skins/"

coproc demo { python3 "$root/tools/demo-data.py" "$HEJKA_DATA_DIR" --server "$(dirname "$bin")/hejka-xmpp-testserver" --file-host pliki.hejka.test; }
demo_in="${demo[1]}" demo_out="${demo[0]}"
reply() { IFS= read -r -t 60 line <&"$demo_out" || fail "dane pokazowe: brak „$1”"; [ "$line" = "OK $1" ] || fail "dane pokazowe: $line"; }
say() { echo "$1" >&"$demo_in"; reply "$1"; }
reply start

find_window() { WID="$(xwininfo -root -tree | grep "\"$1" | awk '{print $1}' | head -1)"; [ -n "$WID" ]; }
wait_window() { for _ in $(seq 40); do find_window "$1" && { sleep 1.5; return; }; sleep 0.5; done; fail "nie ma okna „$1”"; }
# Klik w punkcie okna podanym w pikselach skali 100%.
click() {
    local i x y; i="$(xwininfo -id "$WID")"
    x="$(awk '/Absolute upper-left X/{print $4}' <<<"$i")"; y="$(awk '/Absolute upper-left Y/{print $4}' <<<"$i")"
    $X click $((x + $1 * GDK_SCALE)) $((y + $2 * GDK_SCALE)); sleep 0.4
}
shot() { $X raise "$WID"; sleep 0.8; import -window "$WID" "$out/$1.png"; identify -format "  $1 %wx%h\n" "$out/$1.png"; }

# Odnośnik do obrazka z nazwą serwera zamiast 127.0.0.1 – własny plik hosts tylko dla programu.
{ cat /etc/hosts; echo "127.0.0.1 pliki.hejka.test"; } >"$work/hosts"
bwrap --dev-bind / / --ro-bind "$work/hosts" /etc/hosts --die-with-parent "$bin" >"$work/app.log" 2>&1 &
pid=$!
wait_window "Hejka IM"
sleep 4
main="$WID"
if [ -n "${HEJKA_SITE_SKIN:-}" ]; then   # skórka: sama lista
    say marta; sleep 2; WID="$main"; shot lista
    # Cień ramki skórki – czarny margines bez kompozytora.
    [ "$(convert "$out/lista.png" -format '%[fx:p{0,0}.r+p{0,0}.g+p{0,0}.b<0.01]' info:)" = 0 ] || mogrify -bordercolor black -fuzz 1% -trim "$out/lista.png"
    exit 0
fi
click 90 131; sleep 0.5; click 150 345; $X type "Kawa i do roboty"; click 185 457   # opis konta
click 150 460                    # lista (fokus)
$X type "ola"; sleep 0.5; $X key Return
wait_window "Ola - "
chat="$WID"
$X place "$chat" 700 0; $X resize "$chat" $((760 * GDK_SCALE)) $((720 * GDK_SCALE))
say rozmowa
sleep 3
click 300 640                    # pole pisania – lista bez ramki fokusu
shot rozmowa
WID="$main"
click 150 460; for _ in 1 2 3; do $X key BackSpace; done; $X key Escape
click 200 648                    # pasek stanu – lista bez ramki fokusu
say marta
sleep 2
shot lista
click 125 71; click 200 648; sleep 1   # widok „Powiadomienia”
shot powiadomienia
click 28 71
click 104 38; click 130 137; click 200 163   # Kontakty → Pokoje rozmów → Dołącz do pokoju…
wait_window "Dołącz do pokoju"
i=0; click 130 76; $X type "gory@muc.hejka.test"; $X key Return
sleep 3
say pokoj
sleep 2
WID="$chat"; click 300 640
shot pokoj
import -window root "$out/ekran.png"
