#!/bin/sh
# Zrzuty podglądu skórek (Ustawienia → Skórki, `skin.preview`): dla każdej skórki z docs/przyklady/
# (albo podanych) uruchamia Hejka IM na niewidocznym ekranie (Xvfb) z osobnym katalogiem danych,
# łączy się z serwerem testowym (konta jan/jan i ola/ola) i zapisuje okno listy oraz okno rozmowy
# do <skórka>/podglad/lista.png i rozmowa.png – ten sam układ co zrzuty skórki wbudowanej.
# Autor własnej skórki może podać katalog swojej skórki: tools/skin-previews.sh -b <program> <katalog>.
#
# Użycie: tools/skin-previews.sh [-b ścieżka do hejka-im] [katalog skórki…]
#   (domyślnie target/release/hejka-im i wszystkie skórki z docs/przyklady/)
# Wymaga: xvfb-run, xwininfo, ImageMagick (import, convert), python3, libXtst.
set -eu

cd "$(dirname "$0")/.."
root="$(pwd)"
bin="$root/target/release/hejka-im"
if [ "${1:-}" = "-b" ]; then
    bin="$2"
    shift 2
fi
[ -x "$bin" ] || { echo "Brak $bin – najpierw cargo build --release -p hejka-app" >&2; exit 1; }
server_bin="$(dirname "$bin")/hejka-xmpp-testserver"
[ -x "$server_bin" ] || { echo "Brak $server_bin – cargo build -p hejka-xmpp --features testserver" >&2; exit 1; }

if [ -z "${HEJKA_PREVIEWS_INNER:-}" ]; then
    tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$root/tools/skin-previews.sh" -b "$bin" "$@"
    if [ "$#" -eq 0 ]; then
        set --
        for d in "$root"/docs/przyklady/*/; do
            grep -q '"kind": "skin"' "$d/addon.json" 2>/dev/null && set -- "$@" "${d%/}"
        done
    fi
    export HEJKA_PREVIEWS_INNER=1
    exec xvfb-run -a -s "-screen 0 800x700x24" "$0" -b "$bin" "$@"
fi

# Bez WEBKIT_DISABLE_COMPOSITING_MODE: z nim okno rozmowy zostaje czarne (rysuje się tylko ikona tytułu).
export GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1
X="python3 -I $root/tools/xtest.py"
work="$(mktemp -d)"
# Okna w rozmiarze ze wzoru (bez skali programu) – podglądy w stałym rozmiarze.
export HEJKA_TEST_WINDOW_SCALE=1
export HEJKA_DATA_DIR="$work/data"
pid=""
server_pid=""
trap 'kill $pid $server_pid 2>/dev/null || true; rm -rf "$work"' EXIT

fail() {
    echo "BŁĄD: $*" >&2
    [ -f "$work/app.log" ] && tail -20 "$work/app.log" >&2
    exit 1
}

locate() {
    WID="$(xwininfo -root -tree | grep "\"$1" | awk '{print $1}' | head -1)"
    [ -n "$WID" ]
}

wait_window() {
    waited=0
    until locate "$1"; do
        waited=$((waited + 1))
        [ "$waited" -lt 20 ] || fail "nie ma okna „$1”"
        kill -0 "$pid" 2>/dev/null || fail "aplikacja się zakończyła"
        sleep 1
    done
    sleep 2
}

# Zrzut okna do pliku; puste (jeszcze nienarysowane) okno – ponów do 15 s.
shot() {
    tries=0
    while :; do
        import -window "$WID" "$1"
        # Cień ramki (skin.frame_shadow): czarny margines (okno przezroczyste bez kompozytora) – podgląd
        # bez niego; bez kompozytora program zwykle rysuje ramkę bez cienia i marginesu – wtedy nic nie ścinamy.
        if [ "$shadow" -gt 0 ] && [ "$(convert "$1" -format '%[fx:p{0,0}.r+p{0,0}.g+p{0,0}.b<0.01]' info:)" = 1 ]; then
            mogrify -shave "${shadow}x${shadow}" "$1"
        fi
        [ "$(convert "$1" -format %k info:)" -gt 20 ] && break
        tries=$((tries + 1))
        [ "$tries" -lt 15 ] || fail "$1 – puste okno"
        sleep 1
    done
    echo "  podgląd: $1"
}

port=15399
"$server_bin" --port "$port" >"$work/server.log" 2>&1 &
server_pid=$!

for dir in "$@"; do
    dir="$(cd "$dir" && pwd)"
    id="$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "$dir/addon.json")"
    shadow="$(python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1])).get("skin",{}); v=s.get("frame_shadow",0); print(v if isinstance(v,int) and 0<=v<=32 and s.get("frame_transparent") is True else 0)' "$dir/addon.json")"
    echo "Skórka $id"
    rm -rf "$HEJKA_DATA_DIR"
    mkdir -p "$HEJKA_DATA_DIR/addons/skins"
    cp -r "$dir" "$HEJKA_DATA_DIR/addons/skins/$id"
    rm -rf "$HEJKA_DATA_DIR/addons/skins/$id/podglad"
    printf '{"skin": "%s"}' "$id" >"$HEJKA_DATA_DIR/settings.json"
    cat >"$HEJKA_DATA_DIR/accounts.json" <<JSON
{"accounts": [{"id": 1, "jid": "jan@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"}]}
JSON
    printf '{"passwords": {"1": "jan"}}' >"$HEJKA_DATA_DIR/secrets.json"
    chmod 600 "$HEJKA_DATA_DIR/secrets.json"

    "$bin" >>"$work/app.log" 2>&1 &
    pid=$!
    wait_window "Hejka IM"
    sleep 2
    mkdir -p "$dir/podglad"
    shot "$dir/podglad/lista.png"
    info="$(xwininfo -id "$WID")"
    wx="$(echo "$info" | awk '/Absolute upper-left X/ {print $4}')"
    wy="$(echo "$info" | awk '/Absolute upper-left Y/ {print $4}')"
    $X click $((wx + 150)) $((wy + 300))   # lista (fokus)
    sleep 0.5
    $X type "ola"                            # szukajka: filtr i zaznaczenie
    sleep 0.5
    $X key Return
    wait_window "ola@hejka.test"
    $X type "Hej, to podglad skorki"
    $X key Return
    sleep 1.5
    shot "$dir/podglad/rozmowa.png"
    kill "$pid"
    wait "$pid" 2>/dev/null || true
    pid=""
done
echo "OK"
