#!/bin/sh
# Test okna i zrzuty ekranu: uruchamia Hejka IM na niewidocznym ekranie (Xvfb) z osobnym katalogiem
# danych (nigdy danych użytkownika), klika jak użytkownik (tools/xtest.py) i zapisuje zrzuty
# w target/screenshots/. Kończy się błędem, gdy okno nie wystartuje albo scenariusz się nie uda.
#
# Użycie: tools/screenshots.sh [ścieżka do hejka-im]   (domyślnie target/release/hejka-im)
# Wymaga: xvfb-run, xwininfo, ImageMagick (import, convert), python3, libXtst.
set -eu

cd "$(dirname "$0")/.."
root="$(pwd)"
bin="${1:-$root/target/release/hejka-im}"
out="$root/target/screenshots"
[ -x "$bin" ] || { echo "Brak $bin – najpierw cargo build --release -p hejka-app" >&2; exit 1; }

if [ -z "${HEJKA_SCREENSHOTS_INNER:-}" ]; then
    mkdir -p "$out"
    rm -f "$out"/*.png
    export HEJKA_SCREENSHOTS_INNER=1
    exec xvfb-run -a -s "-screen 0 800x700x24" "$0" "$bin"
fi

export GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1
X="python3 -I $root/tools/xtest.py"
export HEJKA_DATA_DIR="$out/data"
rm -rf "$HEJKA_DATA_DIR"

fail() {
    echo "BŁĄD: $*" >&2
    [ -f "$out/app.log" ] && cat "$out/app.log" >&2
    exit 1
}

# Położenie i identyfikator okna o tytule „Hejka IM”: ustawia WID, WX, WY.
locate() {
    WID="$(xwininfo -root -tree | grep '"Hejka IM"' | awk '{print $1}' | head -1)"
    [ -n "$WID" ] || return 1
    info="$(xwininfo -id "$WID")"
    WX="$(echo "$info" | awk '/Absolute upper-left X/ {print $4}')"
    WY="$(echo "$info" | awk '/Absolute upper-left Y/ {print $4}')"
}

# Klik w punkcie okna (współrzędne względem jego lewego górnego rogu).
click() {
    $X click $((WX + $1)) $((WY + $2))
    sleep 0.5
}

# Zrzut okna; puste (jeszcze nienarysowane) okno – ponów do 15 s.
shot() {
    tries=0
    while :; do
        import -window "$WID" "$out/$1.png"
        colors="$(convert "$out/$1.png" -format %k info:)"
        [ "$colors" -gt 20 ] && break
        tries=$((tries + 1))
        [ "$tries" -lt 15 ] || fail "$1 – puste okno ($colors kolorów)"
        sleep 1
    done
    echo "  zrzut: $out/$1.png"
}

"$bin" >"$out/app.log" 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
waited=0
until locate; do
    waited=$((waited + 1))
    [ "$waited" -lt 20 ] || fail "okno nie wystartowało"
    kill -0 "$pid" 2>/dev/null || fail "aplikacja się zakończyła"
    sleep 1
done
sleep 2

echo "Lista bez konta"
shot 01-lista-bez-konta

echo "Menu Program"
click 30 12
shot 02-menu-program

echo "Dodawanie konta"
click 60 34                      # „Dodaj konto…” w menu Program
$X type "jan@example.org"
$X key Tab
$X type "haslo-testowe"
sleep 0.3
shot 03-nowe-konto
$X key Return
sleep 1
shot 04-lista-z-kontem

grep -q '"jan@example.org"' "$HEJKA_DATA_DIR/accounts.json" || fail "konto nie zapisane w accounts.json"
grep -q 'haslo-testowe' "$HEJKA_DATA_DIR/accounts.json" && fail "hasło w accounts.json"
grep -q 'haslo-testowe' "$HEJKA_DATA_DIR/secrets.json" || fail "hasło nie zapisane w secrets.json"
echo "OK"
