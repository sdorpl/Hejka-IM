#!/bin/sh
# Test okna i zrzuty ekranu: uruchamia Hejka IM na niewidocznym ekranie (Xvfb) z osobnym katalogiem
# danych (nigdy danych użytkownika), klika jak użytkownik (tools/xtest.py) i zapisuje zrzuty
# w target/screenshots/. Kończy się błędem, gdy okno nie wystartuje albo scenariusz się nie uda.
#
# Część druga łączy się z serwerem testowym (hejka-xmpp-testserver z tego samego katalogu co
# program, konta jan/jan i ola/ola) i sprawdza listę kontaktów, okno rozmów i ustawienia.
#
# Użycie: tools/screenshots.sh [ścieżka do hejka-im] [scenariusz…]
#   bez scenariuszy – pełny przebieg (wszystkie po kolei); z nazwami – wspólny początek (serwer testowy,
#   połączone konto), wskazane scenariusze i te, których wymagają; program domyślnie
#   target/release/hejka-im. Testujemy zrzutami tylko to, co właśnie zmieniliśmy (CLAUDE.md).
#   HEJKA_SHOTS_LANG=en – program po angielsku, scenariusze te same (okna szukane po przetłumaczonych tytułach).
# tools/screenshots.sh --list – lista scenariuszy.
# Wymaga: xvfb-run, xwininfo, ImageMagick (import, convert), python3, libXtst.
set -eu

cd "$(dirname "$0")/.."
root="$(pwd)"
# Scenariusze w kolejności przebiegu: klucz i opis (tools/screenshots.sh --list).
scenarios='konto|Pierwsze uruchomienie: lista bez konta, menu Program, dodanie konta (hasło tylko w secrets.json)
polaczenie|Połączenie z serwerem testowym (wspólny początek pozostałych scenariuszy)
rozmowa|Lista, szukajka, rozmowa, ustawienia, archiwum
konsola|Konsola XML
wizytowka|Wizytówka: zapis i pobranie z serwera
zablokowani|Lista zablokowanych
pokoje|Pokoje rozmów: dołączanie, nowy pokój, lista pokoi
dodatki|Dodatki: instalacja paczek .hjk, emotki, ustawienia dodatków
uslugi|Usługi XMPP: przeglądarka usług, transporty, komendy Ad-Hoc, wyszukiwanie kontaktów
drugi-klient|Drugi klient: wersja, podpowiedź, dymek, szukanie w rozmowie, centrum akcji
zasoby|Kontakt z dwoma zasobami: menu zasobów po dwukliku, podmenu „Wiadomość”, rozmowa z zasobem
wiadomosci|Współczesne wiadomości: przeczytane, poprawka, odpowiedź, reakcje, wycofanie
cytat|Cytat wiadomości spoza okna rozmowy: treść z archiwum, kliknięcie przewija do niej
przypiete|Grupa „Przypięte” na liście kontaktów: liczniki, otwarcie kliknięciem, kolejność, zwinięcie, odpięcie; telefon
powiadomienia|Nieprzeczytane po ponownym uruchomieniu, kreska „Nowe wiadomości”, ostatnio zamknięte, widok „Powiadomienia”
profil|Pseudonim i słuchany utwór kontaktu (PEP), prośba o autoryzację z pseudonimem
rejestracja|Rejestracja nowego konta Jabber z obrazkiem do przepisania (CAPTCHA)
ustawienia|Ustawienia: powiadomienia, proxy, bezpieczeństwo; zapamiętane opisy
jezyk|Ustawienia → „Język”: przełączenie na angielski i z powrotem, zapis i ponowne uruchomienie
konta|Wiele kont, zasoby własnego konta, import i eksport kontaktów
pliki|Pliki i awatary
pliki-zbiorczo|Zbiorcze przyjmowanie plików: kilka propozycji naraz – pytanie w oknie głównym, dymek w rozmowie, pasek w „Transferach plików”
omemo|Szyfrowanie OMEMO: zaszyfrowana wiadomość od drugiego klienta, włączenie szyfrowania, odpowiedź, okno „Klucze OMEMO”
omemo-pokoj|Pokój dla członków: reakcje „☺+”, kłódka, zaszyfrowana wiadomość w obie strony, „Klucze OMEMO” z członkami
moderacja|Pokój Jabbera, w którym jesteśmy moderatorem: usunięcie cudzej wiadomości z powodem
formatowanie|Rozmowa Jabbera: style ze znaków w treści (XEP-0393) – z innego klienta i własne
rozmowy-zrodla|Rozmowa audio/video (pasek rozmowy, okno rozmowy) i źródła powiadomień (RSS/Atom, poczta IMAP)
rozmowa-wideo|Rozmowa wideo z drugim klientem (Linux – GStreamer): obraz rozmówcy, podgląd, wyłączenie kamery
rozmowa-przychodzaca|Przychodząca rozmowa: okienko „Odbierz”/„Odrzuć” (dzwoni drugi klient), odrzucenie, rozłączenie przez dzwoniącego
wtyczki|Wtyczki: instalacja, polecenia, autoodpowiedź, menedżer, pętla, tryb awaryjny
wtyczki-api2|Wtyczki API 2: lista kontaktów, karty rozmów, dopisek w podpowiedzi, zmiana polecenia
wtyczki-filtr|Wtyczki API 2: filtry wiadomości przed wysłaniem i przed wyświetleniem (przykład „Skróty”)
wtyczki-debugowanie|Debugowanie wtyczki JS: zapis zdarzeń, akcji, konsoli i błędów, ukryte dane, filtr, uruchomienie od nowa
wtyczki-api3|Wtyczki API 3: konta, prośba o uwagę („Konta i uwaga”), niewysłany tekst, informacja i znaczek karty („Niewysłane”)
wtyczki-polecenia|Wtyczki API 3: ikony i podmenu poleceń, kilka zaznaczonych kontaktów, menu tekstu, znaczek kontaktu („Gwiazdki”)
wtyczki-otwieranie|Wtyczki API 3: okna programu i strona po poleceniu („Otwieranie okien”)
wtyczki-polozenie|Wtyczki API 3: położenie za zgodą i odświeżanie widoku („Gdzie jestem”), odnośnik do mapy w rozmowie
wtyczki-odnosniki|Wtyczki API 3: własne odnośniki w treści rozmowy („Numery zgłoszeń”)
wtyczki-stany|Wtyczki API 3: słuchany utwór, filtr opisu stanu („Słuchany utwór”)
wtyczki-xmpp|Wtyczki API 3: własne rozszerzenie XMPP („Pukanie”)
wtyczki-zaczepy|Wtyczki API 3: wiadomości między wtyczkami („Zaczepy”)
wtyczki-nowosci|Wtyczki API 3: źródło powiadomień w widoku „Powiadomienia” („Nowości”)
wtyczki-pliki|Wtyczki API 3: forma doręczenia plików wtyczki („Gofile” z ../Hejka-IM-Gofile, serwer testowy zamiast gofile.io)
siec-wtyczki|Wtyczka protokołowa API 3: okno wtyczki z polem, obrazkiem i tabelą, zaczepy z wtyczką JS („Przekaźnik”)
multimedia|Multimedia w rozmowie: filmy, GIF jako film, nagranie, podglądy odnośników w tekście, zdjęcie z kamery
stany-rozmow|Stany rozmów wspólne z siecią wtyczki („Przekaźnik”): wyciszenie, ukrycie, „Usuń u mnie”, znikające wiadomości, role, plik w grupie
historia-z-dysku|Kanał sieci wtyczki z wolnym serwerem: wiersze z archiwum od razu, potem brakujące i poprawione z serwera
konto-wtyczki|Własne okna konta wtyczki sieci („Przekaźnik”): dodanie, zmiana hasła, usunięcie
dodatek-zewnetrzny|Dodatek z osobnego repozytorium (--addon <katalog>, opis w jego tests/hejka.json)
wyglad|Wygląd systemowy, skórki, „Dostosuj wygląd”
linie|Skórka z szablonami HTML „Linie”: opcje, menu, uszkodzony szablon, ekran powitalny
ramka|Własna ramka okien
telefon|Telefon na komputerze (HEJKA_TEST_PHONE): nowy interfejs wyłączony i włączony, arkusze, gesty
telefon-okna|Telefon, nowy interfejs: okna komputerowe na telefonie (etap 12d M2) – Dodatki, pytania, stopki, Import/eksport, Dźwięki, Usługi
telefon-widoki|Telefon, nowy interfejs: okna przepisane na układ telefonu (etap 12d R0–R7) – Lista zablokowanych, Zmień opis, wybór kontaktu, Dodaj kontakt, kreator konta, Dodatki, instalator, awatary, transfery, źródła, sortowanie
telefon-narzedzia|Telefon, nowy interfejs: Ustawienia z zapisem od razu, Archiwum, Wizytówka, narzędzia zaawansowane (etap 12d R3–R5)
telefon-rozmowa|Telefon, nowy interfejs: rozmowa głosowa – widok rozmowy na całe okno (awatar, stan, przyciski)
telefon-powiadomienia|Telefon, nowy interfejs: widok Powiadomień – sekcje, pigułki, awatary według ustawień, akcje w wierszu, grupa „dostępny”'
keys="$(echo "$scenarios" | cut -d'|' -f1)"
bin="$root/target/release/hejka-im"
only=""
addon_dir="${HEJKA_SCREENSHOTS_ADDON:-}"
next=""
for a in "$@"; do
    if [ "$next" = addon ]; then
        addon_dir="$(cd "$a" && pwd)" || exit 1
        next=""
        continue
    fi
    case "$a" in
        --addon) next=addon ;;
        --list)
            echo "$scenarios" | awk -F'|' '{ printf "  %-14s %s\n", $1, $2 }'
            exit 0
            ;;
        */* | *hejka-im*) bin="$a" ;;
        *)
            echo "$keys" | grep -qx "$a" || { echo "Nieznany scenariusz: $a (tools/screenshots.sh --list)" >&2; exit 1; }
            only="$only $a"
            ;;
    esac
done
[ -z "$next" ] || { echo "--addon wymaga katalogu dodatku" >&2; exit 1; }
# Sam `--addon` – tylko scenariusz dodatku.
[ -z "$addon_dir" ] || [ -n "$only" ] || only=" dodatek-zewnetrzny"
case "$bin" in /*) ;; *) bin="$root/$bin" ;; esac  # część testu startuje program z innego katalogu
# Osobny katalog wyników (HEJKA_SCREENSHOTS_OUT) – dwa przebiegi naraz nie mieszają zrzutów i danych.
out="${HEJKA_SCREENSHOTS_OUT:-$root/target/screenshots}"
# Przykłady wtyczek – repozytorium SDK obok (albo HEJKA_SDK).
sdk="${HEJKA_SDK:-$root/../Hejka-IM-SDK}"
[ -x "$bin" ] || { echo "Brak $bin – najpierw cargo build --release -p hejka-app" >&2; exit 1; }
server_bin="$(dirname "$bin")/hejka-xmpp-testserver"
[ -x "$server_bin" ] || { echo "Brak $server_bin – cargo build -p hejka-xmpp --features testserver" >&2; exit 1; }
# Dodatek z --addon: pola opisu `tests/hejka.json`; paczkę i serwer testowy buduje polecenie `build` dodatku
# (dostaje katalog wyniku, zostawia w nim `addon.hjk` i program z `server.bin`).
addon_build="$out/addon"
addon_field() {
    python3 -I "$root/tools/addon-test.py" "$addon_dir" "$1"
}
if [ -n "$addon_dir" ]; then
    addon_name="$(addon_field name)" && addon_steps="$(addon_field steps)" && addon_server="$(addon_field server.bin)" &&
        addon_args="$(addon_field server.args)" && addon_port="$(addon_field server.port)" &&
        addon_http="$(addon_field server.http_port)" || exit 1
    addon_pkg="$addon_build/addon.hjk"
fi

if [ -z "${HEJKA_SCREENSHOTS_INNER:-}" ]; then
    tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$root/tools/screenshots.sh" "$@"
    mkdir -p "$out"
    rm -f "$out"/*.png
    if [ -n "$addon_dir" ]; then
        rm -rf "$addon_build"
        mkdir -p "$addon_build"
        CARGO_TARGET_DIR="$root/target" "$addon_dir/$(addon_field build)" "$addon_build" >"$out/addon-build.log" 2>&1 ||
            { echo "Dodatek się nie zbudował:" >&2; tail -20 "$out/addon-build.log" >&2; exit 1; }
        [ -f "$addon_pkg" ] || { echo "Budowa dodatku nie dała $addon_pkg" >&2; exit 1; }
        export HEJKA_SCREENSHOTS_ADDON="$addon_dir"
    fi
    export HEJKA_SCREENSHOTS_INNER=1
    # shellcheck disable=SC2086 # nazwy scenariuszy bez spacji (sprawdzone wyżej)
    exec xvfb-run -a -s "-screen 0 800x700x24" "$0" "$bin" $only
fi

# WebKitGTK 2.54: z WEBKIT_DISABLE_DMABUF_RENDERER albo WEBKIT_DISABLE_COMPOSITING_MODE okno pod Xvfb czernieje
# po pierwszym przerysowaniu (np. otwarcie menu); bez nich – rysuje się poprawnie (w 2.52.6 było odwrotnie).
export GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1
X="python3 -I $root/tools/xtest.py"
export HEJKA_DATA_DIR="$out/data"
# Scenariusze klikają we współrzędne liczone dla rozmiarów okien ze wzoru – bez skali okien programu
# (inna wartość, np. `HEJKA_TEST_WINDOW_SCALE=1.25`, pokazuje okna w rozmiarze domyślnym).
export HEJKA_TEST_WINDOW_SCALE="${HEJKA_TEST_WINDOW_SCALE:-1}"
# Dymki programu zamiast systemowych – inaczej pojawiałyby się na pulpicie użytkownika (szyna D-Bus sesji).
export HEJKA_TEST_OWN_POPUPS=1
# Rozmowy audio (etap 10, Linux – GStreamer): ton zamiast mikrofonu, bez głośnika (Xvfb bez dźwięku).
export HEJKA_TEST_CALL_AUDIO=1
rm -rf "$HEJKA_DATA_DIR"
# Scenariusz klika we współrzędne treści okna – do części „Własna ramka” okna mają ramkę systemu (skórka
# wbudowana ma własną: pasek tytułu przesunąłby treść).
mkdir -p "$HEJKA_DATA_DIR"
printf '{"appearance": {"system_frame": true}}' >"$HEJKA_DATA_DIR/settings.json"

fail() {
    echo "BŁĄD: $*" >&2
    # Stan ekranu w chwili błędu: zrzut całości i lista okien.
    import -window root "$out/zz-blad-ekran.png" 2>/dev/null || true
    xwininfo -root -tree 2>/dev/null | grep '"' | grep -v 'has no name' >&2 || true
    [ -f "$out/app.log" ] && cat "$out/app.log" >&2
    exit 1
}

# Test w innym języku: HEJKA_SHOTS_LANG=en uruchamia program z tym katalogiem (`app/lang/`), a scenariusze dalej
# szukają okien po polskich tytułach – ta funkcja zamienia tytuł $1 (albo jego początek) na tytuł w języku testu.
# Tytuł spoza katalogu (nazwa kontaktu, okno systemu) zostaje bez zmian.
if [ -n "${HEJKA_SHOTS_LANG:-}" ]; then
    export HEJKA_TEST_LANG="$root/app/lang/$HEJKA_SHOTS_LANG.json"
    [ -f "$HEJKA_TEST_LANG" ] || { echo "Nie ma katalogu języka $HEJKA_TEST_LANG" >&2; exit 1; }
fi
window_title() {
    if [ -z "${HEJKA_SHOTS_LANG:-}" ]; then
        printf '%s' "$1"
        return
    fi
    python3 -I - "$HEJKA_TEST_LANG" "$1" <<'PY'
import json, re, sys
texts = {k: v for k, v in json.load(open(sys.argv[1], encoding="utf-8"))["texts"].items() if isinstance(v, str) and v}
title = sys.argv[2]
out = texts.get(title)
# „Archiwum” z „Archiwum {name}”: część tłumaczenia przed pierwszym polem.
if out is None:
    for key, text in texts.items():
        if "{" in key and key.split("{")[0].strip() == title.strip() and text.split("{")[0].strip():
            out = text.split("{")[0].rstrip()
            break
# „Pokój ogolny” z „Pokój {jid}”: jedyne pole na końcu, najdłuższy pasujący początek.
if out is None:
    fits = [k for k in texts if k.count("{") == 1 and k.endswith("}") and len(k.split("{")[0].strip()) > 3
            and title.startswith(k.split("{")[0]) and texts[k].count("{") == 1]
    if fits:
        key = max(fits, key=lambda k: len(k.split("{")[0]))
        out = re.sub(r"\{\w+\}", lambda _: title[len(key.split("{")[0]):], texts[key])
print(title if out is None else out, end="")
PY
}

# Położenie i identyfikator okna o tytule „Hejka IM” (albo zaczynającym się od $1): ustawia WID, WX, WY.
locate() {
    WID="$(xwininfo -root -tree | grep -F "\"$(window_title "${1:-Hejka IM}")" | awk '{print $1}' | head -1)"
    [ -n "$WID" ] || return 1
    info="$(xwininfo -id "$WID")"
    WX="$(echo "$info" | awk '/Absolute upper-left X/ {print $4}')"
    WY="$(echo "$info" | awk '/Absolute upper-left Y/ {print $4}')"
}

# Czy jest okno o tytule zaczynającym się od $1.
has_window() {
    xwininfo -root -tree | grep -qF "\"$(window_title "$1")"
}

# Wolny port 127.0.0.1 – stałe porty zderzały się z testami innych sesji.
free_port() {
    python3 -I -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'
}

# Drugi klient rozmowy: `cargo test` i jego program testowy – tylko własne procesy, nie cudze o tej samej nazwie.
stop_peer() {
    pkill -P "$peer_pid" 2>/dev/null || true
    kill "$peer_pid" 2>/dev/null || true
}

# Klik w punkcie okna (współrzędne względem jego lewego górnego rogu).
click() {
    $X click $((WX + $1)) $((WY + $2))
    sleep 0.5
}

# Ustawienia → Dodatki na komputerze (791×490): n-ty wiersz listy; dodatki z błędem są na górze.
addon_row() { click 300 $((125 + ($1 - 1) * 44)); }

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

# Klika ostatni przycisk paska narzędzi rozmowy (przycisk wtyczki – dokładany na końcu) w wierszu $1
# (y w oknie): szuka w zrzucie najdalszego z prawej piksela innego niż tło paska. Szerokość przycisków
# zależy od skórki (napisy albo same ikony), więc stałe x trafiało w „Wyślij plik”.
click_last_tool() {
    import -window "$WID" "$out/.toolbar.png"
    tx="$(python3 -I -c 'import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB"); y = int(sys.argv[2]); w = im.width
bg = im.getpixel((w - 3, y))
far = lambda p: sum(abs(a - b) for a, b in zip(p, bg)) > 60
xs = [x for x in range(w - 4, 0, -1) if far(im.getpixel((x, y))) or far(im.getpixel((x, y - 3))) or far(im.getpixel((x, y + 3)))]
print(max(xs[0] - 6, 1) if xs else 0)' "$out/.toolbar.png" "$1")"
    rm -f "$out/.toolbar.png"
    [ "${tx:-0}" -gt 0 ] || fail "nie ma przycisku wtyczki na pasku narzędzi"
    click "$tx" "$1"
}

# Czeka do 10 s, aż zniknie okno o tytule zaczynającym się od $1 (okienka w rogu ekranu zamykają się same).
wait_gone() {
    gone=0
    while locate "$1"; do
        gone=$((gone + 1))
        [ "$gone" -lt 20 ] || return 1
        sleep 0.5
    done
}

# Czeka do 20 s na okno o tytule zaczynającym się od $1.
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

# Wybiera plik w oknie wyboru plików systemu (GTK): pierwszy wiersz listy katalogu domowego. Wpisywanie
# ścieżki zawodzi – GTK uzupełnia nazwy w trakcie pisania i potrafi ją zepsuć.
pick_first_file() {
    wait_window "Wybór plik"
    click 300 89                 # pierwszy wiersz listy plików
    $X key Return                # „Otwórz”
    sleep 1
}

start_app() {
    "$bin" "$@" >>"$out/app.log" 2>&1 &
    pid=$!
    wait_window "Hejka IM"
}

# Program z przeglądarką systemu podmienioną na zapis adresu do $out/xdg-open.log (testy otwierania stron –
# bez prawdziwej przeglądarki i sieci).
start_with_fake_browser() {
    mkdir -p "$out/bin"
    rm -f "$out/xdg-open.log"
    printf '#!/bin/sh\necho "$@" >>"%s/xdg-open.log"\n' "$out" >"$out/bin/xdg-open"
    chmod +x "$out/bin/xdg-open"
    old_path="$PATH"
    PATH="$out/bin:$PATH"
    export PATH
    start_app "$@"
    PATH="$old_path"
    export PATH
}

server_pid=""
addon_pid=""
relay_pid=""
# Każdy osobno – kill z pustym numerem (proces niezaczęty) przerywa w dash całe polecenie.
trap 'for p in "${pid:-}" "$server_pid" "$addon_pid" "$relay_pid"; do [ -z "$p" ] || kill "$p" 2>/dev/null || true; done' EXIT


# Pierwsze uruchomienie: lista bez konta, menu Program, dodanie konta (hasło tylko w secrets.json)
sc_konto() {
start_app

echo "Lista bez konta"
shot 01-lista-bez-konta

echo "O programie"
click 145 12                     # menu Pomoc
click 145 37
shot 01a-o-programie
$X key Return                    # „Zamknij” ma fokus
sleep 0.3

echo "Menu Program"
click 30 12
shot 02-menu-program

echo "Dodawanie konta"
click 60 88                      # „Dodaj konto…” w menu Program
sleep 0.5
shot 03a-kreator-wybor
$X key Return                    # „Mam już konto Jabber (XMPP)” (pierwsza karta)
sleep 0.3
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
kill "$pid"
wait "$pid" 2>/dev/null || true
}

# Połączenie z serwerem testowym (wspólny początek pozostałych scenariuszy)
sc_polaczenie() {
echo "Połączenie z serwerem testowym"
port=15299
"$server_bin" --port "$port" >"$out/server.log" 2>&1 &
server_pid=$!
cat >"$HEJKA_DATA_DIR/accounts.json" <<JSON
{"accounts": [{"id": 1, "jid": "jan@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"}]}
JSON
printf '{"passwords": {"1": "jan"}}' >"$HEJKA_DATA_DIR/secrets.json"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
start_app
sleep 2
shot 05-lista-polaczona
}

# Lista, szukajka, rozmowa, ustawienia, archiwum
sc_rozmowa() {
echo "Rozmowa"
click 150 200                    # lista (fokus)
$X type "ola"                    # szukajka: filtr i zaznaczenie
sleep 0.5
shot 06-szukajka
for _ in 1 2 3; do $X key BackSpace; done   # puste pole – szukajka zostaje, cała lista
sleep 0.5
shot 06b-szukajka-pusta
$X type "OLA"                    # bez wielkości liter
sleep 0.5
$X key Return                    # rozmowa z zaznaczonym kontaktem
wait_window "ola@hejka.test"
$X type "Hej, to test"
$X key Return
sleep 1
shot 07-rozmowa

echo "Ustawienia"
$X key ctrl+w                    # zamknięcie jedynej zakładki zamyka okno rozmów
sleep 1
has_window "ola@hejka.test" && fail "okno rozmów nie zamknęło się"
wait_window "Hejka IM"
click 30 12
click 60 65                      # „Ustawienia” w menu Program
wait_window "Ustawienia"
shot 08-ustawienia
click 120 81                     # strona „Rozmowa” – „Widok rozmowy” (etap 12c)
shot 08a-ustawienia-rozmowa

echo "Archiwum"
grep -q 'Hej, to test' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" || fail "wiadomość nie trafiła do archiwum"
$X key Escape                    # zamknięcie ustawień
sleep 1
has_window "Ustawienia" && fail "okno ustawień nie zamknęło się"
wait_window "Hejka IM"
click 104 12                     # menu Kontakty
shot 09-menu-kontakty
click 120 82                     # „Archiwum”
wait_window "Archiwum"
shot 10-archiwum
$X key Escape                    # zamknięcie archiwum
sleep 1
echo "Menu kontaktu z klawiatury (etap 12a): litera „P” – „Przenieś do”, → – podmenu, Esc – poziom wyżej"
wait_window "Hejka IM"
$X rclick $((WX + 80)) $((WY + 166))
sleep 0.5
$X key p
$X key Right
sleep 0.3
shot 10b-menu-klawiatura
$X key Escape                    # podmenu
$X key Escape                    # menu
sleep 0.3
}

# Konsola XML
sc_konsola() {
echo "Konsola XML"
wait_window "Hejka IM"
click 30 12                      # menu Program
click 60 111                     # „Zaawansowane” – podmenu
shot 11-menu-zaawansowane
click 230 137                    # „Konsola XML” (podmenu pod pozycją – wąskie okno)
wait_window "Konsola XML"
$X type "<presence/>"
$X key ctrl+Return
sleep 1
shot 12-konsola
# Wysłana strofa w dzienniku konsoli = zrzut ma żółty tekst „do serwera” – sprawdzamy po kolorach.
[ "$(convert "$out/12-konsola.png" -crop 300x200+0+30 -format %k info:)" -gt 10 ] || fail "pusta konsola"
$X key Escape                    # zamknięcie konsoli
sleep 1
}

# Wizytówka: zapis i pobranie z serwera
sc_wizytowka() {
echo "Wizytówka"
wait_window "Hejka IM"
click 30 12                      # menu Program
click 60 35                      # „Moja wizytówka”
wait_window "Wizytówka"
shot 13-wizytowka
click 170 68                     # pole „Pseudonim”
$X type "Janek"
click 570 407                    # „OK” – zapis na serwerze zamyka okno
sleep 2
has_window "Wizytówka" && fail "wizytówka nie została zapisana"
wait_window "Hejka IM"
click 30 12
click 60 35                      # ponownie „Moja wizytówka” – pobrana z serwera
wait_window "Wizytówka"
sleep 1
shot 14-wizytowka-zapisana
$X key Escape
sleep 1
}

# Lista zablokowanych
sc_zablokowani() {
echo "Zablokowani"
wait_window "Hejka IM"
click 104 12                     # menu Kontakty
shot 15-menu-kontakty
click 130 217                    # „Lista zablokowanych”
wait_window "Lista zablokowanych"
shot 16-zablokowani
click 350 20                     # „Dodaj”
$X type "spam@x.pl"
$X key Return
sleep 0.5
click 287 285
sleep 1
has_window "Lista zablokowanych" && fail "lista zablokowanych nie zapisana"
wait_window "Hejka IM"
click 104 12
click 130 217
wait_window "Lista zablokowanych"
shot 17-zablokowani-zapisani
$X key Escape
sleep 1
}

# Pokoje rozmów: dołączanie, nowy pokój, lista pokoi
sc_pokoje() {
echo "Pokoje rozmów"
wait_window "Hejka IM"
click 104 12                     # menu Kontakty
click 130 111                    # „Pokoje rozmów” – podmenu
shot 18-menu-pokoje
click 200 137                    # „Dołącz do pokoju…”
wait_window "Dołącz do pokoju rozmów"
click 130 50                     # pole „Nazwa pokoju”
$X type "ogolny@muc.hejka.test"
shot 19-dolacz
$X key Return
wait_window "Pokój ogolny"
$X type "Witajcie w pokoju"
$X key Return
sleep 1
shot 20-pokoj
grep -rqs "Witajcie w pokoju" "$HEJKA_DATA_DIR/archive/1/" || fail "wiadomość z pokoju nie trafiła do archiwum"
$X key ctrl+w                    # zamknięcie zakładki – wyjście z pokoju
sleep 1

echo "Nowy pokój"
wait_window "Hejka IM"
click 104 12
click 130 111
click 200 160                    # „Utwórz nowy pokój…”
wait_window "Utwórz nowy pokój rozmów"
click 130 98                     # „Identyfikator nowego pokoju”
$X key ctrl+a
$X type "kawiarnia"
$X key Tab
$X key Tab                       # pole „Serwer”
$X key ctrl+a
$X type "muc.hejka.test"
shot 21-nowy-pokoj
$X key Return
wait_window "Konfiguracja pokoju"
shot 22-konfiguracja
click 140 19                     # zakładka „Osoby i role”
sleep 0.5
shot 23-powiazania
click 326 515                    # „OK” – zapis konfiguracji zamyka okno
sleep 1
has_window "Konfiguracja pokoju" && fail "konfiguracja pokoju nie zapisana"
wait_window "Pokój kawiarnia"
shot 24-nowy-pokoj-otwarty

echo "Czaty – lista pokoi"
locate "Pokój kawiarnia"
click 200 260                    # pole wpisywania okna rozmów
$X key ctrl+w                    # wyjście z pokoju (okno rozmów zasłania listę kontaktów)
sleep 1
wait_window "Hejka IM"
click 73 48                      # „Czaty” – druga ikona na pasku widoków
click 288 78                     # zamknięcie dwóch komunikatów z poprzednich kroków (wizytówka, konfiguracja)
click 288 78
sleep 2                          # odkrywanie usługi pokoi i danych pokoi
shot 24a-czaty
click 55 86                      # „⚙ ▾” – ustawienia listy pokoi
$X move $((WX + 60)) $((WY + 112)) # „Filtr pokoi” – podmenu otwiera się po najechaniu
sleep 0.5
shot 24b-czaty-filtr
$X key Escape
sleep 0.5
click 55 86
click 80 169                     # „Edycja serwerów rozmów…”
shot 24c-serwery-rozmow
click 50 502                     # „Dodaj” – fokus w polu „Serwer (host)”
$X type "muc.hejka.test"
shot 24d-serwer-dodany
$X key Return                    # OK – zapis listy
sleep 1
grep -q '"host": "muc.hejka.test"' "$HEJKA_DATA_DIR/settings.json" || fail "serwer rozmów nie zapisany"
click 18 86                      # „◀” – powrót do listy kontaktów
sleep 0.5
shot 24e-powrot-do-kontaktow
}

# Dodatki: instalacja paczek .hjk, emotki, ustawienia dodatków
sc_dodatki() {
echo "Dodatki: instalacja paczek .hjk z wiersza poleceń"
python3 -I "$root/tools/pack-addon.py" "$root/docs/przyklady/emotki-kropki" "$out/emotki-kropki.hjk" >/dev/null
python3 -I "$root/tools/pack-addon.py" "$root/docs/przyklady/nocny-granat" "$out/nocny-granat.hjk" >/dev/null
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/emotki-kropki.hjk"
wait_window "Instalator dodatków"
shot 25-instalator
click 160 230                    # fokus okna (opis)
$X key Return                    # „Zainstaluj” – zestaw włączany od razu
sleep 1
[ -f "$HEJKA_DATA_DIR/addons/emoticons/emotki-kropki/addon.json" ] || fail "zestaw emotikon nie zainstalowany"
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/nocny-granat.hjk"
wait_window "Instalator dodatków"
click 160 230
$X key Return
sleep 1
[ -f "$HEJKA_DATA_DIR/addons/skins/nocny-granat/addon.json" ] || fail "skórka nie zainstalowana"
grep -q '"skin": "nocny-granat"' "$HEJKA_DATA_DIR/settings.json" || fail "skórka nie włączona"
wait_window "Hejka IM"
shot 26-skorka

echo "Emotki w rozmowie"
click 150 200
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
$X type "Emotki :D xD <3"
$X key Return
sleep 1
shot 27-emotki
click 30 303                     # „Emotki” na pasku narzędzi
sleep 2
shot 28-wybor-emotki
$X key Escape
$X key ctrl+w
sleep 1

echo "Ustawienia dodatków"
wait_window "Hejka IM"
click 30 12
click 60 65                      # „Ustawienia”
wait_window "Ustawienia"
click 465 182                    # „Skórki”
shot 29-ustawienia-skorki
click 40 422                     # „Wszystkie ustawienia” (pulpit)
click 465 206                    # „Emotikony”
shot 30-ustawienia-emotikony
click 40 422
click 465 230                    # „Dźwięki”
shot 31-ustawienia-dzwieki
click 40 422
click 465 254                    # „Dodatki”
shot 31b-ustawienia-dodatki
click 141 91                     # zakładka „Skórki”
addon_row 1
sleep 0.5
shot 31c-ustawienia-dodatki-skorka
$X key Escape                    # do listy
sleep 0.5
wait_window "Ustawienia – Dodatki"
$X key Escape
sleep 1
}

# Usługi XMPP: przeglądarka usług, transporty, komendy Ad-Hoc, wyszukiwanie kontaktów
sc_uslugi() {
echo "Przeglądarka usług"
wait_window "Hejka IM"
click 30 12                      # menu Program
click 60 111                     # „Zaawansowane”
shot 32-menu-zaawansowane
click 230 167                    # „Przeglądarka usług”
wait_window "Przeglądarka usług"
sleep 2
shot 33-przegladarka-uslug
$X key Escape
sleep 1

echo "Transporty"
wait_window "Hejka IM"
click 30 12
click 60 111
click 230 190                    # „Transporty”
wait_window "Transporty"
sleep 2
shot 34-transporty
click 200 330                    # pole adresu bramki
$X type "gg.hejka.test"
$X key Return
sleep 2
shot 35-transport-formularz
$X key Escape
sleep 1

echo "Komendy Ad-Hoc"
wait_window "Hejka IM"
click 30 12
click 60 111
click 230 213                    # „Komendy Ad-Hoc”
wait_window "Komendy Ad-Hoc"
sleep 2
click 100 40                     # pierwsza komenda serwera („Wiadomość dnia”)
click 600 330                    # „Wykonaj” – formularz komendy
sleep 2
shot 35a-adhoc-formularz
click 500 160                    # pole „Treść”
$X type "Witajcie"
click 600 330                    # „Wykonaj” – wynik
sleep 2
shot 35b-adhoc-wynik
$X key Escape
sleep 1

echo "Wyszukiwanie kontaktów"
wait_window "Hejka IM"
click 104 12                     # menu Kontakty
shot 36-menu-kontakty
click 130 324                    # „Wyszukaj kontakty…”
wait_window "Wyszukiwanie kontaktów"
sleep 2
click 120 120                    # pole „Pseudonim”
$X type "ol"
$X key Return
sleep 2
shot 37-wyszukiwanie
$X key Escape
sleep 1
}

# Drugi klient: wersja, podpowiedź, dymek, szukanie w rozmowie, centrum akcji
sc_drugi_klient() {
echo "Drugi klient: wersja programu, podpowiedź, dymek"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --message jan@hejka.test "Czesc, tu ola: https://example.org/hejka." 12 --stay 40 \
    >"$out/peer.log" 2>&1 &
peer_pid=$!
sleep 3
wait_window "Hejka IM"
$X move $((WX + 120)) $((WY + 166))   # najechanie na kontakt „ola” (pierwszy w grupie)
sleep 2
shot 38-podpowiedz
$X rclick $((WX + 80)) $((WY + 166))
sleep 0.5
shot 39-menu-kontaktu
$X move $((WX + 113)) $((WY + 420))   # „Więcej” – podmenu otwiera najechanie (po 120 ms)
sleep 0.5
shot 39b-menu-wiecej
click 140 495                    # „Wersja programu” (drugi klient odpowiada „Peer 1.0”)
sleep 2
shot 39c-wersja-programu
sleep 4                          # dymek po wiadomości od drugiego klienta
locate "Powiadomienie" || fail "brak dymka powiadomienia"
# Prawy dolny róg ekranu 800×700 (dymek 340×130, odstęp 16 i 56) – nie środek.
[ "$WX" -ge 400 ] && [ "$WY" -ge 450 ] || fail "dymek nie w prawym dolnym rogu ($WX,$WY)"
sleep 1
shot 40-dymek
wait "$peer_pid" 2>/dev/null || true

echo "Szukanie w rozmowie i centrum akcji"
wait_window "ola@hejka.test"
click 200 120                    # fokus okna rozmów (wiadomości)
$X key ctrl+f
$X type "Czesc"
$X key Return
sleep 1
shot 41-szukaj-w-rozmowie
$X key Escape
$X key ctrl+t
$X type "ol"
sleep 1
shot 42-centrum-akcji
$X key ctrl+t                    # następny tryb: „Szukaj”
sleep 0.5
shot 42b-centrum-szukaj
$X key F3                        # „Wlepki” (pusto – podpowiedź)
sleep 0.5
shot 42c-centrum-wlepki-puste
$X key Escape
sleep 0.5
click 200 255                    # pole wpisywania
$X type "Dzien dobry"
$X rclick $((WX + 200)) $((WY + 255))
sleep 0.5
shot 42d-menu-pola
click 230 270                    # „Zapisz jako wlepkę”
sleep 1
grep -q '"Dzien dobry"' "$HEJKA_DATA_DIR/notes.json" || fail "wlepka nie trafiła do notes.json"
click 200 255
$X key ctrl+a
$X key BackSpace
$X key ctrl+t
$X key F3
sleep 0.5
shot 42e-centrum-wlepki
$X key Return                    # wkleja wlepkę do pola wpisywania
sleep 0.5
shot 42f-wlepka-wklejona
$X key ctrl+a
$X key BackSpace
$X key ctrl+w
sleep 1
}

# Kontakt z dwoma zasobami (wzór: wybór zasobu rozmowy): dwuklik – menu zasobów przy kursorze (najwyższy
# priorytet pierwszy, pogrubiony), menu kontaktu – podmenu „Wiadomość”, wybór – zakładka „kontakt/zasób”.
sc_zasoby() {
echo "Zasoby kontaktu"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --resource Dom --priority 1 --stay 70 --print-stanzas \
    >"$out/peer-dom.log" 2>&1 &
dom_pid=$!
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --resource Praca --priority 10 --status "w biurze" \
    --message jan@hejka.test "Pisze z pracy" 15 --stay 70 --print-stanzas >"$out/peer-praca.log" 2>&1 &
praca_pid=$!
sleep 3
wait_window "Hejka IM"
$X dclick $((WX + 80)) $((WY + 166))   # dwuklik kontaktu „ola”
sleep 1
shot 43-zasoby-dwuklik
$X key Escape
sleep 0.3
$X rclick $((WX + 80)) $((WY + 166))
sleep 0.7
$X move $((WX + 110)) $((WY + 176))   # „Wiadomość” – podmenu otwiera najechanie
sleep 0.7
shot 43b-zasoby-menu-kontaktu
$X key Escape
sleep 0.3
$X dclick $((WX + 80)) $((WY + 166))
sleep 1
$X click $((WX + 110)) $((WY + 178))  # pierwsza pozycja: „Praca” (najwyższy priorytet)
sleep 2
wait_window "Praca"
sleep 4                               # wiadomość z „Praca” trafia do tej zakładki
shot 43c-zasoby-rozmowa-z-zasobem
$X key ctrl+w
sleep 0.5
wait_window "Hejka IM"
click 150 500                         # fokus listy (puste miejsce)
$X rclick $((WX + 80)) $((WY + 166))
sleep 0.7
$X move $((WX + 110)) $((WY + 200))   # „Rozmowa głosowa” (wiadomość z „Praca” przeczytana) – podmenu urządzeń
sleep 0.7
shot 43d-zasoby-rozmowa-urzadzenie
$X click $((WX + 150)) $((WY + 285))  # „Dom” – zaproszenie do rozmowy tylko na to urządzenie
wait_window "Rozmowa audio/video"
sleep 2
shot 43e-zasoby-rozmowa-dom
grep -q "propose" "$out/peer-dom.log" || fail "zaproszenie do rozmowy nie dotarło do zasobu „Dom”"
grep -q "propose" "$out/peer-praca.log" && fail "zaproszenie do rozmowy trafiło też do zasobu „Praca”"
for _ in 1 2; do
    locate "Rozmowa audio/video" || break
    click 210 450                # „Zakończ”, potem „Zamknij”
    sleep 1
done
has_window "Rozmowa audio/video" && fail "okno rozmowy nie zamknęło się"
wait_window "Hejka IM"
kill "$dom_pid" "$praca_pid" 2>/dev/null || true
wait "$dom_pid" "$praca_pid" 2>/dev/null || true
locate
}

# Współczesne wiadomości (etap 8b D): włączone w ustawieniach, drugi klient wysyła wiadomość z prośbą
# o znacznik, poprawkę, odpowiedź z cytatem i reakcję, a na wiadomość Jana odpowiada „przeczytane”.
sc_wiadomosci() {
echo "Współczesne wiadomości"
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I - "$HEJKA_DATA_DIR/settings.json" <<'PY'
import json, sys
p = sys.argv[1]
s = json.load(open(p))
s.setdefault("chat", {}).update(read_markers=True, corrections=True, replies=True, reactions=True, retraction=True)
json.dump(s, open(p, "w"))
PY
start_app
sleep 2
M="<message to='jan@hejka.test' type='chat'"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --displayed --stay 45 \
    --stanza 3 "$M id='p1'><body>Czesc! Jak leci?</body><markable xmlns='urn:xmpp:chat-markers:0'/></message>" \
    --stanza 4 "$M id='p2'><body>Wysle zdjecie</body></message>" \
    --stanza 5 "$M id='p3'><body>Wysle zdjecie jutro</body><replace xmlns='urn:xmpp:message-correct:0' id='p2'/></message>" \
    --stanza 6 "$M id='p4'><body>&gt; Czesc! Jak leci?
Halo?</body><reply xmlns='urn:xmpp:reply:0' id='p1'/><fallback xmlns='urn:xmpp:fallback:0' for='urn:xmpp:reply:0'><body start='0' end='19'/></fallback></message>" \
    --stanza 7 "$M><reactions xmlns='urn:xmpp:reactions:0' id='p1'><reaction>👍</reaction></reactions></message>" \
    >"$out/peer-wiadomosci.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
sleep 6
shot 43-wiadomosci-przychodzace
click 200 290                    # pole wpisywania
$X type "Dobrze, dzieki"
$X key Return
sleep 2                          # drugi klient odpowiada „przeczytane”
shot 44-przeczytane
$X key Up                        # poprawka ostatniej wysłanej
sleep 0.5
$X type " i tobie"
shot 45-poprawka-pasek
$X key Return
sleep 1
grep -q '"edited":true' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" || fail "poprawka nie trafiła do archiwum"
shot 46-poprawiona
$X move $((WX + 100)) $((WY + 176))     # szybkie akcje przy własnej wiadomości
sleep 1
shot 46-szybkie-akcje
# Ten sam pasek z klawiatury: Alt+R – ostatnia odebrana, „↓” – własna pod nią, strzałki – przyciski.
$X key alt+r
sleep 0.5
shot 46-szybkie-akcje-klawiatura
$X key Down
$X key Left                      # „Wycofaj” (ostatni przycisk)
$X key Left                      # „Popraw”
$X key Return
sleep 0.5
shot 46-szybkie-akcje-popraw
$X key Escape
$X key alt+r
$X key Down
$X key Return                    # 👍 na pasku
sleep 1
shot 46-szybkie-akcje-reakcja
$X key Escape
$X rclick $((WX + 100)) $((WY + 176))   # menu własnej wiadomości
sleep 0.5
shot 47-menu-wiadomosci
click 140 209                    # „Wycofaj…”
sleep 1
shot 48-wycofaj-pytanie
$X key Return
sleep 1
grep -q '"retracted":true' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" || fail "wycofanie nie trafiło do archiwum"
shot 49-wycofana
wait "$peer_pid" 2>/dev/null || true
}

# Cytat wiadomości spoza okna rozmowy: treść z archiwum, kliknięcie dokłada strony i przewija do niej
sc_cytat() {
echo "Cytat wiadomości spoza okna rozmowy"
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I - "$HEJKA_DATA_DIR" <<'PY'
import json, os, sys, time
d, now = sys.argv[1], int(time.time())
p = f"{d}/settings.json"
s = json.load(open(p))
s.setdefault("chat", {}).update(replies=True)
json.dump(s, open(p, "w"))
os.makedirs(f"{d}/archive/1", exist_ok=True)
with open(f"{d}/archive/1/ola@hejka.test.jsonl", "w") as f:
    for i in range(1, 701):
        f.write(json.dumps({"id": i, "time": now - 90000 + 60 * i, "incoming": i % 3 == 0, "mid": f"stara-{i}",
                            "body": f"Dawna wiadomość {i}"}, ensure_ascii=False) + "\n")
PY
start_app
sleep 2
M="<message to='jan@hejka.test' type='chat'"
R="<reply xmlns='urn:xmpp:reply:0'"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --stay 30 \
    --stanza 3 "$M id='c1'><body>Odpowiedz bez archiwum</body>$R id='nieznana'/></message>" \
    --stanza 4 "$M id='c2'><body>Odpowiedz na dawna</body>$R id='stara-60'/></message>" \
    >"$out/peer-cytat.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
sleep 5
shot 48c-cytat-spoza-okna
click 200 260                    # fokus okna – pierwszy klik potrafi przepaść przy rysowaniu rozmowy od nowa
click 100 70                     # cytat, którego nie ma skąd wziąć – komunikat
sleep 1
shot 48d-cytat-nieznany
click 437 14                     # komunikat zamknięty
click 100 152                    # cytat ostatniej wiadomości
sleep 1.2
shot 48e-cytat-przewiniety
stop_peer
grep -q '"reply_to":"stara-60"' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" || fail "odpowiedź bez wskazania w archiwum"
echo "Cytat po ponownym uruchomieniu i w archiwum"
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app
sleep 2
click 150 200                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
sleep 1
shot 48f-cytat-z-archiwum
click 345 20                     # „Archiwum” w nagłówku rozmowy
wait_window "Archiwum"
sleep 1
shot 48g-cytat-w-oknie-archiwum
click 480 142                    # cytat – wiadomość z poprzedniego dnia
sleep 1
shot 48h-cytat-inny-dzien
}

# Przypięte rozmowy (etap 12e): kontakt z nieprzeczytaną, pokój z nową wiadomością i wpis konta, którego nie ma
# (nie pokazuje się). Na końcu lista jest odpięta – inne scenariusze klikają w wiersze po współrzędnych.
pinned_order() {
    python3 -I -c 'import json,sys; print(" ".join(p["jid"].split("@")[0] for p in json.load(open(sys.argv[1]))["pinned"]))' \
        "$HEJKA_DATA_DIR/settings.json"
}
sc_przypiete() {
echo "Przypięte rozmowy"
kill "$pid"
wait "$pid" 2>/dev/null || true
cp "$HEJKA_DATA_DIR/settings.json" "$out/settings-przed.json"
cp "$HEJKA_DATA_DIR/recent.json" "$out/recent-przed.json" 2>/dev/null || true
python3 -I - "$HEJKA_DATA_DIR" "$(date +%s)" <<'PY'
import json, sys
d, now = sys.argv[1], int(sys.argv[2])
p = f"{d}/settings.json"
s = json.load(open(p))
s["pinned"] = [{"account": 1, "jid": "ola@hejka.test", "room": False, "name": "Ola"},
               {"account": 1, "jid": "kawa@conference.hejka.test", "room": True, "name": "Kawa"},
               {"account": 77, "jid": "nikt@hejka.test", "room": False, "name": "Nikt"}]
s["pinned_collapsed"] = False
json.dump(s, open(p, "w"))
json.dump({"accounts": {"1": [
    {"jid": "ola@hejka.test", "time": now - 60, "preview": "Hej", "unread": 1, "unread_first": now - 60, "unread_last": now - 60},
    {"jid": "kawa@conference.hejka.test", "kind": "room", "time": now - 300, "preview": "ewa: hej", "fresh": True}]}},
    open(f"{d}/recent.json", "w"))
PY
start_app
sleep 3
shot 49a-przypiete
$X rclick $((WX + 80)) $((WY + 199))   # pierwszy przypięty – menu
sleep 0.5
shot 49b-przypiete-menu
$X key Escape
sleep 0.3
click 80 199                     # jedno kliknięcie otwiera rozmowę
wait_window "ola@hejka.test"
sleep 1
$X key alt+r
sleep 0.5
shot 49c-przypiete-rozmowa
$X key Escape
$X key ctrl+w
sleep 0.5
locate "Hejka IM" || fail "brak okna listy"
drag 80 199 80 252               # pierwszy na koniec
sleep 0.5
[ "$(pinned_order)" = "kawa nikt ola" ] || [ "$(pinned_order)" = "kawa ola nikt" ] || fail "kolejność przypiętych: $(pinned_order)"
shot 49d-przypiete-kolejnosc
click 80 153                     # nagłówek (wyżej: bez wiersza „nieprzeczytane” na karcie) – zwinięcie
sleep 0.5
grep -q '"pinned_collapsed": *true' "$HEJKA_DATA_DIR/settings.json" || fail "zwinięcie nie zapisane"
shot 49e-przypiete-zwiniete
kill "$pid"
wait "$pid" 2>/dev/null || true
cp "$out/settings-przed.json" "$HEJKA_DATA_DIR/settings.json"
cp "$out/recent-przed.json" "$HEJKA_DATA_DIR/recent.json" 2>/dev/null || rm -f "$HEJKA_DATA_DIR/recent.json"
start_app
sleep 2
}

# Nieprzeczytane (etap 11): licznik z pliku po ponownym uruchomieniu, znak na liście, kreska „Nowe
# wiadomości”, zamknięcie oglądanej zakładki = przeczytane, ostatnio zamknięte zakładki.
sc_powiadomienia() {
echo "Nieprzeczytane i ostatnie rozmowy"
kill "$pid"
wait "$pid" 2>/dev/null || true
# Stan „po ponownym uruchomieniu”: dwie nieprzeczytane od oli w archiwum i na liście ostatnich rozmów.
now="$(date +%s)"
mkdir -p "$HEJKA_DATA_DIR/archive/1"
python3 -I - "$HEJKA_DATA_DIR" "$now" <<'PY'
import json, sys
d, now = sys.argv[1], int(sys.argv[2])
path = f"{d}/archive/1/ola@hejka.test.jsonl"
try:
    last = max(json.loads(l)["id"] for l in open(path) if l.strip())
except (OSError, ValueError):
    last = 0
# Starsza rozmowa (przedwczoraj, 12 wiadomości co minutę) – „Wczytaj ostatnią rozmowę” dokłada jej początek.
rows = [(now - 172800 + 60 * k, k % 2 == 0, f"Przedwczoraj {k + 1}") for k in range(12)]
# Jeszcze starsze (120 wiadomości) – strony archiwum przy przewijaniu w górę.
rows = [(now - 400000 + 60 * k, k % 3 == 0, f"Dawna {k + 1}") for k in range(120)] + rows
rows += [(now - 600, False, "Odezwij się, jak wrócisz"), (now - 120, True, "Jestem! Masz chwilę?"),
         (now - 60, True, "Mam pytanie o jutro")]
with open(path, "a") as f:
    for i, (t, inc, body) in enumerate(rows, last + 1):
        f.write(json.dumps({"id": i, "time": t, "incoming": inc, "body": body}, ensure_ascii=False) + "\n")
recent = {"accounts": {"1": [
    {"jid": "ola@hejka.test", "time": now - 60, "preview": "Mam pytanie o jutro",
     "unread": 2, "unread_first": now - 120, "unread_last": now - 60},
    {"jid": "kawa@conference.hejka.test", "kind": "room", "time": now - 300, "preview": "ewa: kto idzie?",
     "fresh": True},
    {"jid": "ewa@hejka.test", "time": now - 90000, "outgoing": True, "preview": "Do jutra!"}]}}
json.dump(recent, open(f"{d}/recent.json", "w"), ensure_ascii=False)
events = {"items": [
    {"id": 1, "account": 1, "kind": "auth", "jid": "nowy@hejka.test", "text": "Prośba o autoryzację – Nowy",
     "time": now - 30},
    {"id": 2, "account": 1, "kind": "file-done", "jid": "ola@hejka.test", "text": "Odebrano plik zdjecie.jpg",
     "time": now - 7200, "read": True},
    {"id": 3, "account": 1, "kind": "error", "jid": "", "text": "Odrzucono logowanie: złe hasło",
     "time": now - 200000, "read": True},
    {"id": 4, "account": 0, "kind": "notice", "jid": "", "text": "Nie udało się zapisać ustawień",
     "time": now - 250000, "read": True}], "next_id": 4}
json.dump(events, open(f"{d}/events.json", "w"), ensure_ascii=False)
PY
start_app
sleep 3
shot 50-nieprzeczytane-lista
locate "Hejka IM (2)" || fail "tytuł okna listy bez liczby nieprzeczytanych"
click 117 43                     # widok „Powiadomienia”
shot 50-widok-powiadomienia
$X rclick $((WX + 150)) $((WY + 125))   # menu wiersza
sleep 0.5
shot 50-widok-powiadomienia-menu
$X key Escape
click 104 12                     # menu Kontakty – „Ostatnio zamknięte zakładki…” przy pustej liście
click 190 401
sleep 1.5                        # komunikat – wpis w widoku „Powiadomienia”, nie pasek
shot 50a-komunikat-w-powiadomieniach
click 20 43                      # z powrotem Kontakty
click 150 200                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return                    # rozmowa – z nieprzeczytanymi z archiwum i kreską
wait_window "ola@hejka.test"
shot 51-kreska-nowe-wiadomosci
$X rclick $((WX + 200)) $((WY + 120))   # menu wiersza: „Wczytaj ostatnią rozmowę” na końcu
sleep 0.5
shot 51a-menu-wczytaj-rozmowe
click 240 172
sleep 1
shot 51b-wczytana-rozmowa
# Przewijanie w górę – kolejne strony archiwum (do początku).
for i in 1 2 3; do $X wheel $((WX + 200)) $((WY + 120)) -60; sleep 0.8; shot "51b$i-archiwum-w-gore"; done
$X key ctrl+t                    # centrum akcji, tryb Kontakty
sleep 1
$X rclick $((WX + 120)) $((WY + 70))   # menu „Sortowanie:”
sleep 0.5
shot 51c-centrum-sortowanie
$X key Escape
$X key Escape
$X key ctrl+w                    # oglądana zakładka zamknięta – rozmowa przeczytana
sleep 5                          # zapis listy (co 3 s)
python3 -I - "$HEJKA_DATA_DIR/recent.json" <<'PY' || fail "zamknięcie oglądanej zakładki nie oznaczyło rozmowy jako przeczytanej"
import json, sys
e = json.load(open(sys.argv[1]))["accounts"]["1"][0]
sys.exit(0 if e["unread"] == 0 else 1)
PY
wait_window "Hejka IM"
locate "Hejka IM (" && fail "tytuł okna listy nadal z liczbą nieprzeczytanych"
locate "Hejka IM"
shot 52-przeczytane-lista
click 104 12                     # menu Kontakty
shot 53-menu-kontakty-nieprzeczytane
click 190 386                    # „Ostatnio zamknięte zakładki…” – lista przy pozycji menu, nie w rogu okna
sleep 1
shot 53a-ostatnio-zamkniete
$X key Escape
}

# Pseudonim (XEP-0172) i utwór (XEP-0118) kontaktu; prośba o autoryzację z pseudonimem
sc_profil() {
echo "Pseudonim i słuchany utwór"
P="<iq type='set' id='pub1'><pubsub xmlns='http://jabber.org/protocol/pubsub'><publish node='http://jabber.org/protocol"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --stay 25 \
    --stanza 2 "$P/nick'><item id='current'><nick xmlns='http://jabber.org/protocol/nick'>Olka</nick></item></publish></pubsub></iq>" \
    --stanza 3 "$P/tune'><item id='current'><tune xmlns='http://jabber.org/protocol/tune'><artist>Yes</artist><title>Roundabout</title><source>Fragile</source><length>510</length></tune></item></publish></pubsub></iq>" \
    --stanza 3 "<presence to='jan@hejka.test' type='unsubscribe'/>" \
    --stanza 4 "<presence to='jan@hejka.test' type='subscribe'><nick xmlns='http://jabber.org/protocol/nick'>Olka</nick></presence>" \
    --stanza 5 "<message to='jan@hejka.test'><x xmlns='jabber:x:conference' jid='kawiarnia@conference.hejka.test' reason='Wpadnij na kawę'/></message>" \
    >"$out/peer-profil.log" 2>&1 &
peer_pid=$!
wait_window "Hejka IM"
sleep 7
shot 50-profil-lista
$X move $((WX + 80)) $((WY + 182))    # najechanie na kontakt (prośba o autoryzację – osobne okienko)
sleep 2
shot 51-profil-podpowiedz
$X move $((WX + 300)) $((WY + 20))
echo "Okienka próśb w rogu ekranu: autoryzacja i zaproszenie (jedno nad drugim)"
wait_window "Prośba o autoryzację"
shot 52-okienko-autoryzacja
wait_window "Zaproszenie"
shot 53-okienko-zaproszenie
import -window root "$out/54-rog-ekranu.png"   # oba okienka jedno nad drugim, bez zasłaniania
echo "  zrzut: $out/54-rog-ekranu.png"
locate "Prośba o autoryzację"
click 62 72                      # „Autoryzuj” – prośba załatwiona, okienko znika
wait_gone "Prośba o autoryzację" || fail "okienko autoryzacji zostało po odpowiedzi"
locate "Zaproszenie"
click 250 180                    # „Odrzuć” – zaproszenie załatwione, okienko znika
wait_gone "Zaproszenie" || fail "okienko zaproszenia zostało po odpowiedzi"
wait "$peer_pid" 2>/dev/null || true
}

# Rejestracja nowego konta Jabber na drugim serwerze testowym, z obrazkiem do przepisania
sc_rejestracja() {
echo "Rejestracja nowego konta"
port2=15298
"$server_bin" --port "$port2" --captcha >"$out/server2.log" 2>&1 &
server2_pid=$!
sleep 1
wait_window "Hejka IM"
click 30 12
click 60 88                      # „Dodaj konto…” w menu Program
sleep 0.5
shot 60-rejestracja-dodaj-konto
$X key Tab                       # karta „Załóż nowe konto Jabber”
$X key Return
sleep 0.5
shot 60b-rejestracja-serwery
$X type "hejka.test"             # nazwa spoza listy – „Inny serwer”
$X key Tab                       # przełącznik „Inny serwer”
$X key Tab                       # pole nazwy
$X key Tab                       # „Ustawienia połączenia”
$X key space
$X key Tab
$X key Down                      # szyfrowanie: „Bez szyfrowania” (serwer na tym komputerze)
$X key Down
$X key Tab
$X type "127.0.0.1"
$X key Tab
$X type "$port2"
sleep 0.3
shot 61-rejestracja-serwer
$X key Return
sleep 2
shot 62-rejestracja-formularz
$X type "ewa"
$X key Tab
$X type "dlugiehaslo"
$X key Tab
$X type "zle"
$X key Return
sleep 2
shot 63-rejestracja-zla-captcha
$X type "ewa"
$X key Tab
$X type "dlugiehaslo"
$X key Tab
$X type "hejka"
$X key Return
sleep 3
grep -q '"ewa@hejka.test"' "$HEJKA_DATA_DIR/accounts.json" || { shot 63b-rejestracja-blad; fail "nowe konto nie trafiło do accounts.json"; }
grep -q 'dlugiehaslo' "$HEJKA_DATA_DIR/accounts.json" && fail "hasło w accounts.json"
shot 64-rejestracja-konto-dodane
kill "$server2_pid" 2>/dev/null || true
}

# Ustawienia: powiadomienia, proxy, bezpieczeństwo; zapamiętane opisy
sc_ustawienia() {
echo "Ustawienia: powiadomienia, proxy, bezpieczeństwo"
wait_window "Hejka IM"
click 30 12
click 60 65                      # „Ustawienia”
wait_window "Ustawienia"
shot 43-ustawienia-pulpit
click 110 130                    # „Powiadomienia”
shot 44-ustawienia-powiadomienia
click 40 422                     # „Wszystkie ustawienia” (pulpit)
click 130 154                    # „Skróty klawiaturowe”
shot 45-ustawienia-skroty
click 40 422
click 110 178                    # „Powiązania” (bez klikania „Otwieraj…” – zmienia ustawienia systemu)
shot 45b-ustawienia-powiazania
click 40 422
click 465 82                     # „Proxy”
shot 46-ustawienia-proxy
click 40 422
click 490 106                    # „Bezpieczeństwo”
shot 47-ustawienia-bezpieczenstwo
click 40 422
click 130 202                    # „Kamera i mikrofon” (urządzenia próbne – HEJKA_TEST_CALL_AUDIO)
sleep 1
shot 47b-ustawienia-kamera-mikrofon
click 465 140                    # lista mikrofonów: następna pozycja – urządzenie próbne
sleep 0.5
$X key Down
$X key Return
sleep 0.5
shot 47c-ustawienia-wybrany-mikrofon
click 666 422                    # „Zastosuj” – wybór w ustawieniach
sleep 1
grep -q '"microphone": *"Mikrofon próbny"' "$HEJKA_DATA_DIR/settings.json" \
    || fail "wybrany mikrofon nie trafił do ustawień"
click 96 189                     # „Sprawdź mikrofon” – wskaźnik poziomu (ton próbny)
sleep 1.5
shot 47d-ustawienia-poziom-mikrofonu
$X wheel $((WX + 400)) $((WY + 300)) 10   # w dół – kamera
sleep 0.5
click 172 384                    # „Przetestuj…” – podgląd (obraz próbny), mikrofon się zatrzymuje
sleep 2
shot 47e-ustawienia-podglad-kamery
click 40 422
click 100 226                    # „Język”
shot 47f-ustawienia-jezyk
$X key Escape
sleep 1

echo "Zapamiętane opisy"
wait_window "Hejka IM"
click 100 104                    # opis pod nazwą – „Zmień opis”
sleep 0.5
$X key Tab                       # z listy zapamiętanych do pola opisu
$X type "Na obiedzie"
$X key Tab
$X key Tab
$X key Return                    # „OK”
sleep 1
grep -q '"Na obiedzie"' "$HEJKA_DATA_DIR/settings.json" || fail "opis nie trafił na listę zapamiętanych"
click 100 104
sleep 0.5
shot 48-zapamietane-opisy
$X key Escape
sleep 1
}

# Ustawienia → „Język”: przełączenie na angielski i z powrotem, zapis i ponowne uruchomienie
sc_jezyk() {
# choose_language <tytuł okna ustawień> <klawisz listy> <kod> – wybór na stronie „Język”, „OK”, ponowne uruchomienie.
choose_language() {
    wait_window "Hejka IM"
    click 30 12
    click 60 65                  # „Ustawienia”
    wait_window "$1"
    click 100 226                # „Język”
    click 97 85                  # lista języków
    sleep 0.5
    $X key "$2"
    $X key Return
    sleep 0.5
    shot "$4"
    click 535 422                # „OK”
    sleep 1
    grep -q "\"language\": *\"$3\"" "$HEJKA_DATA_DIR/settings.json" || fail "język „$3” nie zapisany"
    kill "$pid"
    wait "$pid" 2>/dev/null || true
    start_app
    sleep 2
}
echo "Język: angielski i z powrotem"
choose_language "Ustawienia" Down en 48a-jezyk-wybor
shot 48b-jezyk-angielski
choose_language "Settings" Up pl 48c-jezyk-powrot
shot 48d-jezyk-polski
click 30 12
click 60 65
wait_window "Ustawienia"
$X key Escape
sleep 1
}

# Wiele kont, zasoby własnego konta, import i eksport kontaktów
sc_konta() {
echo "Wiele kont: stan osobno dla konta"
kill "$pid"
wait "$pid" 2>/dev/null || true
cat >"$HEJKA_DATA_DIR/accounts.json" <<JSON
{"accounts": [{"id": 1, "jid": "jan@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"},
 {"id": 2, "jid": "ola@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"}]}
JSON
printf '{"passwords": {"1": "jan", "2": "ola"}}' >"$HEJKA_DATA_DIR/secrets.json"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
start_app
sleep 3
shot 49-dwa-konta
click 31 627                     # kropka drugiego konta na pasku stanu
sleep 0.5
shot 50-menu-konta
$X move $((WX + 100)) $((WY + 569))   # „Stan tego konta” – podmenu otwiera najechanie
sleep 0.5
shot 51-stan-konta
click 210 589                    # „Nie przeszkadzać”
sleep 1
shot 52-stan-konta-zmieniony
$X move $((WX + 31)) $((WY + 627))
sleep 2
shot 53-podpowiedz-konta

echo "Zasoby własnego konta"
python3 -I "$root/tools/xmpp-peer.py" "$port" jan jan hejka.test --resource Telefon --status "W drodze" \
    --message jan@hejka.test/Hejka "Z telefonu: xmpp:ola@hejka.test?message;body=Hej%20Ola" 8 --stay 30 >"$out/peer2.log" 2>&1 &
peer_pid=$!
sleep 3
shot 54-zasoby
click 100 120                    # „Zasoby: 1 połączenie”
sleep 0.5
shot 55-menu-zasobow
click 100 166                    # „Telefon – Połączony (W drodze)”
wait_window "Telefon (moje"
sleep 7                          # wiadomość z drugiego połączenia
shot 56-rozmowa-z-zasobem
click 150 33                    # odnośnik xmpp: w wiadomości – rozmowa z ola, treść w polu wpisywania
sleep 1
shot 57-odnosnik-xmpp
$X key ctrl+w
$X key ctrl+w

echo "Import i eksport kontaktów"
wait_window "Hejka IM"
click 104 12                     # menu Kontakty
click 130 348                    # „Import i eksport…”
wait_window "Import / Eksport kontaktów"
click 214 300                    # fokus okna (lista możliwości)
shot 58-import-eksport
$X key Down
$X key Down                      # „Z innego mojego konta”
$X key Return
sleep 0.5
shot 59-kopiuj-kontakty
$X key Tab                       # z listy kont do „Dalej”
$X key Return                    # plan w „Liście zadań”
wait_window "Lista zadań"
shot 60-lista-zadan
$X key Escape
wait_window "Import / Eksport kontaktów"
click 214 300
$X key Right                     # zakładka „Eksport”
$X key Down                      # „Do pliku CSV”
sleep 0.5
shot 61-eksport
$X key Return                    # okno „Zapisz jako” systemu – bez zapisu (Esc)
wait_window "Eksport kontaktów"
shot 62-zapisz-jako
$X key Escape
sleep 1
wait "$peer_pid" 2>/dev/null || true
}

# Pliki i awatary
sc_pliki() {
echo "Pliki i awatary: wysyłka obrazka (HTTP File Upload), transfery, własny awatar (PEP i vCard)"
kill "$pid"
wait "$pid" 2>/dev/null || true
# Osobny katalog domowy z jednym obrazkiem: okno wyboru plików zaczyna w nim (i nie pokazuje plików
# użytkownika), pobrane pliki trafiają tam. Tylko do następnego uruchomienia programu.
fake_home="$out/dom"
mkdir -p "$fake_home"
convert -size 320x200 gradient:'#f0a030'-'#6040c0' -fill white -draw "circle 160 100 160 40" "$fake_home/a.png"
# Okno wyboru plików GTK: start w bieżącym katalogu (zamiast pustych „Ostatnio używanych”) i stały rozmiar –
# ustawienia GLib z pliku w tym katalogu domowym, nie z ustawień użytkownika.
mkdir -p "$fake_home/.config/glib-2.0/settings"
cat >"$fake_home/.config/glib-2.0/settings/keyfile" <<'INI'
[org/gtk/settings/file-chooser]
startup-mode='cwd'
window-size=(750, 545)
INI
real_home="$HOME"
cd "$fake_home"
export HOME="$fake_home" GSETTINGS_BACKEND=keyfile
start_app
export HOME="$real_home"
unset GSETTINGS_BACKEND
cd "$root"
sleep 3
click 30 12
click 60 131                     # „Transfery plików”
wait_window "Transfery plików"
shot 62a-transfery-puste
$X key Escape
wait_window "Hejka IM"
click 150 300                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
click 72 303                     # „Wyślij plik” na pasku narzędzi rozmowy (same ikony – pasek z napisami się nie mieści)
pick_first_file                  # okno wyboru plików systemu: a.png
wait_window "Forma doręczenia"
shot 62b-forma-doreczenia
click 124 328                    # „Obrazek”
sleep 4
locate "ola@hejka.test"
shot 62c-obrazek-wyslany         # odnośnik z podglądem; drugie konto (ola) dostaje go w osobnej zakładce
echo "Bezpośrednie przesyłanie (Jingle przez IBB) do drugiego konta"
click 72 303                     # „Wyślij plik” jeszcze raz
pick_first_file
wait_window "Forma doręczenia"
shot 62c1-forma-bezposrednio
click 419 328                    # „Bezpośrednio”
sleep 2
wait_window "Hejka IM"
shot 62c2-zgoda-na-plik          # pytanie „Przyjęcie pliku” w oknie głównym (konto ola)
click 200 260                    # fokus okna rozmów (pole wpisywania)
$X key ctrl+w
sleep 0.5
$X key ctrl+w
sleep 1
wait_window "Hejka IM"
click 30 12
click 60 131                     # „Transfery plików” – wysyłka zakończona
wait_window "Transfery plików"
shot 62d-transfery
$X key Escape
wait_window "Hejka IM"
click 30 12
click 60 154                     # „Moje awatary…”
wait_window "Moje awatary"
shot 62e-awatary
click 375 24                     # „Zmień” – edytor awatara pierwszego konta
wait_window "Edytor awatara"
click 60 20                      # „Wgraj zdjęcie…”
pick_first_file
wait_window "Edytor awatara"
click 182 20                     # „Przybornik”
sleep 1
shot 62f-edytor-awatara
click 60 541                     # „Ustaw jako awatar”
sleep 3
wait_window "Moje awatary"
shot 62g-awatar-ustawiony
click 375 300                    # „Zamknij”
wait_window "Hejka IM"
grep -q '"jan@hejka.test"' "$HEJKA_DATA_DIR/avatars/index.json" || fail "awatar nie zapisany w avatars/index.json"
click 150 300
$X type "jan"                    # kontakt jan na liście konta ola – awatar przez PEP
sleep 1
shot 62h-lista-z-awatarami
$X key Escape
}

# Zbiorcze przyjmowanie plików: drugi klient proponuje kilka plików naraz (SI, XEP-0096, bez przesyłania danych) –
# jedno pytanie w oknie głównym, dymek „N plików od rozmówcy” w oknie rozmowy, pasek w „Transferach plików”.
# Szyfrowanie OMEMO (etap 8b E): drugi klient z OMEMO (przykład omemo-peer z hejka-xmpp) pisze zaszyfrowane,
# program odszyfrowuje (kłódka), włączenie szyfrowania w rozmowie, odpowiedź szyfrowana – drugi klient
# potwierdza odbiór, okno „Klucze OMEMO” z odciskami.
sc_omemo() {
echo "Szyfrowanie OMEMO"
peer_bin="$(dirname "$bin")/examples/omemo-peer"
[ -x "$peer_bin" ] || fail "brak $peer_bin – cargo build --release -p hejka-xmpp --example omemo-peer"
wait_window "Hejka IM"
click 150 300                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
"$peer_bin" "$port" ola ola hejka.test jan@hejka.test "Cześć! Ta wiadomość jest zaszyfrowana." 4 60 \
    >"$out/peer-omemo.log" 2>&1 &
peer_pid=$!
sleep 8
grep -q "WYSŁANO" "$out/peer-omemo.log" || fail "drugi klient nie wysłał wiadomości: $(cat "$out/peer-omemo.log")"
locate "ola@hejka.test"
shot 63a-omemo-odebrana          # wiersz z kłódką
click 180 305                    # kłódka na pasku – szyfrowanie włączone
sleep 1
grep -q '"ola@hejka.test"' "$HEJKA_DATA_DIR/omemo/rozmowy.json" || fail "szyfrowanie rozmowy nie zapisane"
[ "$(stat -c %a "$HEJKA_DATA_DIR/omemo/1.json")" = 600 ] || fail "klucze OMEMO nie w pliku prywatnym"
shot 63b-omemo-wlaczone
click 200 260                    # pole wpisywania
$X type "Odpowiadam szyfrowanie"
$X key Return
sleep 4                          # drugi klient odszyfrowuje i odpowiada „Dostałam: …”
grep -q "ODEBRANO jan@hejka.test: Odpowiadam szyfrowanie \[zaszyfrowana\]" "$out/peer-omemo.log" \
    || fail "drugi klient nie odszyfrował odpowiedzi: $(cat "$out/peer-omemo.log")"
grep -q "Odpowiadam szyfrowanie" "$out/app.log" && fail "treść wiadomości w dzienniku programu"
shot 63c-omemo-odpowiedz
click 437 19                     # „⋯” w nagłówku
sleep 0.5
shot 63d-omemo-menu
click 360 160                    # „Klucze OMEMO…”
wait_window "Klucze OMEMO"
sleep 2                          # urządzenia od sesji (lista i klucze z serwera)
shot 63e-omemo-klucze
click 270 212                    # „Sprawdzone” przy pierwszym urządzeniu – pozostałe przestają dostawać wiadomości
sleep 1
shot 63f-omemo-sprawdzone
grep -q '"trust":"verified"' "$HEJKA_DATA_DIR/omemo/1.json" || fail "zaufanie nie zapisane"
wait "$peer_pid" 2>/dev/null || true
}

# OMEMO i zmiany wiadomości w pokoju Jabbera: pokój nieanonimowy tylko dla członków (`zarzad`), drugi klient
# pisze w nim zaszyfrowane i odpowiada na zaszyfrowane.
sc_omemo_pokoj() {
echo "OMEMO w pokoju"
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I - "$HEJKA_DATA_DIR/settings.json" <<'PY'
import json, sys
p = sys.argv[1]
s = json.load(open(p))
s.setdefault("chat", {}).update(corrections=True, replies=True, reactions=True, retraction=True)
json.dump(s, open(p, "w"))
PY
start_app
peer_bin="$(dirname "$bin")/examples/omemo-peer"
[ -x "$peer_bin" ] || fail "brak $peer_bin – cargo build --release -p hejka-xmpp --example omemo-peer"
wait_window "Hejka IM"
sleep 2
click 104 12                     # menu Kontakty
click 130 111                    # „Pokoje rozmów”
click 200 137                    # „Dołącz do pokoju…”
wait_window "Dołącz do pokoju rozmów"
click 130 50
$X type "zarzad@muc.hejka.test"
$X key Return
wait_window "Pokój zarzad"
"$peer_bin" "$port" ola ola hejka.test jan@hejka.test "Tylko dla członków" 3 60 zarzad@muc.hejka.test \
    >"$out/peer-omemo-pokoj.log" 2>&1 &
peer_pid=$!
for _ in $(seq 20); do grep -q "WYSŁANO" "$out/peer-omemo-pokoj.log" && break; sleep 1; done
sleep 2
grep -q "WYSŁANO" "$out/peer-omemo-pokoj.log" || fail "drugi klient nie wysłał: $(cat "$out/peer-omemo-pokoj.log")"
locate "Pokój zarzad"
shot 64a-omemo-pokoj             # wiersz z kłódką i „☺+”
click 148 307                    # kłódka na pasku
sleep 1
grep -q '"zarzad@muc.hejka.test"' "$HEJKA_DATA_DIR/omemo/rozmowy.json" || fail "szyfrowanie pokoju nie zapisane"
click 200 260
$X type "Odpowiadam w pokoju"
$X key Return
sleep 4
grep -q "Odpowiadam w pokoju \[zaszyfrowana\]" "$out/peer-omemo-pokoj.log" \
    || fail "drugi klient nie odszyfrował: $(cat "$out/peer-omemo-pokoj.log")"
shot 64b-omemo-pokoj-odpowiedz
click 437 19                     # „⋯” – menu pokoju
sleep 0.5
shot 64c-omemo-pokoj-menu
click 340 152                    # „Klucze OMEMO…”
wait_window "Klucze OMEMO"
sleep 2
shot 64d-omemo-pokoj-klucze
wait "$peer_pid" 2>/dev/null || true
}

# Moderator pokoju Jabbera (`redakcja`) usuwa wiadomość drugiego klienta (XEP-0425).
sc_moderacja() {
echo "Usuwanie wiadomości przez moderatora"
wait_window "Hejka IM"
click 104 12                     # menu Kontakty
click 130 111                    # „Pokoje rozmów”
click 200 137                    # „Dołącz do pokoju…”
wait_window "Dołącz do pokoju rozmów"
click 130 50
$X type "redakcja@muc.hejka.test"
$X key Return
wait_window "Pokój redakcja"
say() {
    printf '%s' "<message type='groupchat' to='redakcja@muc.hejka.test' id='$1'><body>$2</body></message>"
}
python3 -I tools/xmpp-peer.py "$port" ola ola hejka.test --stay 40 \
    --stanza 1 "<presence to='redakcja@muc.hejka.test/Ola'><x xmlns='http://jabber.org/protocol/muc'/></presence>" \
    --stanza 2 "$(say m1 'Tekst numeru jest gotowy')" --stanza 2.5 "$(say m2 'Tania reklama, kliknij')" &
peer_pid=$!
sleep 6
locate "Pokój redakcja"
shot 65a-moderacja
$X rclick $((WX + 100)) $((WY + 110))             # menu wiadomości z reklamą
sleep 0.5
shot 65b-moderacja-menu
click 190 186                    # „Usuń wiadomość…”
sleep 1
$X type "Nie na temat"
shot 65c-moderacja-pytanie
$X key Return
sleep 2
shot 65d-moderacja-usunieta
grep -rq '"moderated":"Nie na temat"' "$HEJKA_DATA_DIR/archive/1/" || fail "usunięcie nie trafiło do archiwum"
grep -rq "Tekst numeru jest gotowy" "$HEJKA_DATA_DIR/archive/1/" && fail "treść usuniętej wiadomości została w archiwum"
stop_peer
}

sc_formatowanie() {
echo "Formatowanie znakami w treści"
wait_window "Hejka IM"
click 150 300                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
say() {
    printf '%s' "<message type='chat' to='jan@hejka.test/Hejka' id='$1'><body>$2</body>${3:-}</message>"
}
python3 -I tools/xmpp-peer.py "$port" ola ola hejka.test --stay 30 \
    --stanza 1 "$(say f1 '*Ważne:* _jutro_ ~o 9~ o 10, plik `a_b.txt`')" \
    --stanza 1.5 "$(say f2 '&gt; Kiedy *start*?
O ósmej
```
cargo test *
```
koniec')" \
    --stanza 2 "$(say f3 '*bez stylów*' "<unstyled xmlns='urn:xmpp:styling:0'/>")" &
peer_pid=$!
sleep 5
locate "ola@hejka.test"
$X type "To *moja* odpowiedz"
$X key Return
sleep 1.5
$X resize "$WID" 460 620
sleep 1
shot 66-formatowanie
grep -rqF '*Ważne:* _jutro_' "$HEJKA_DATA_DIR/archive/1/" || fail "archiwum nie ma oryginalnej treści"
stop_peer
}

sc_pliki_zbiorczo() {
echo "Zbiorcze przyjmowanie plików"
wait_window "Hejka IM"
click 150 300                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
si_offer() {
    echo "<iq type='set' to='jan@hejka.test/Hejka' id='si$1'><si xmlns='http://jabber.org/protocol/si' id='s$1'" \
        "profile='http://jabber.org/protocol/si/profile/file-transfer'><file" \
        "xmlns='http://jabber.org/protocol/si/profile/file-transfer' name='$2' size='$3'/><feature" \
        "xmlns='http://jabber.org/protocol/feature-neg'><x xmlns='jabber:x:data' type='form'><field var='stream-method'" \
        "type='list-single'><option><value>http://jabber.org/protocol/ibb</value></option></field></x></feature></si></iq>"
}
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --resource Peer --stay 70 \
    --stanza 2 "$(si_offer 1 zdjecie-1.jpg 245760)" --stanza 2 "$(si_offer 2 zdjecie-2.jpg 312000)" \
    --stanza 2 "$(si_offer 3 notatki.pdf 81920)" \
    --stanza 35 "$(si_offer 4 umowa.pdf 120000)" --stanza 35 "$(si_offer 5 plan.odt 64000)" \
    >"$out/peer-pliki.log" 2>&1 &
peer_pid=$!
sleep 7
locate "Przyjęcie plików" || fail "brak okienka „Przyjęcie plików” w rogu ekranu"
shot 62i-pytanie-pliki-zbiorczo   # okienko w rogu ekranu (prompts.rs); obrazki przyjęte same – czeka notatki.pdf
locate "ola@hejka.test"
shot 62j-rozmowa-pliki-zbiorczo   # ta sama propozycja w dymku rozmowy
click 65 107                     # „Przyjmij” w dymku rozmowy – okienko w rogu znika samo
wait_gone "Przyjęcie plików" || fail "okienko przyjęcia plików zostało po odpowiedzi w rozmowie"
locate "ola@hejka.test"
click 200 260                    # fokus okna rozmów (pole wpisywania)
$X key ctrl+w                    # zamknięcie jedynej zakładki zamyka okno rozmów (zasłania listę)
wait_window "Hejka IM"
click 30 12
click 60 131                     # „Transfery plików”
wait_window "Transfery plików"
sleep 18                         # druga porcja propozycji (dwa pliki) – pasek „Pliki do przyjęcia: 2”
shot 62m-transfery-do-przyjecia
wait_window "Przyjęcie plików"
shot 62n-okienko-dwa-pliki       # dwa pliki z zaznaczeniem: „Przyjmij wszystkie” / „Odrzuć wszystkie”
click 290 240                    # „Przyjmij wszystkie”
wait_gone "Przyjęcie plików" || fail "okienko przyjęcia plików zostało po „Przyjmij wszystkie”: $(xwininfo -root -tree | grep -c "Przyjęcie plików") okien"
kill "$peer_pid" 2>/dev/null || true
wait "$peer_pid" 2>/dev/null || true
}

# Rozmowa audio/video (pasek rozmowy, okno rozmowy) i źródła powiadomień (RSS/Atom, poczta IMAP)
sc_rozmowy_zrodla() {
echo "Rozmowa audio/video"
wait_window "Hejka IM"
click 20 43                      # widok Kontakty
click 150 400                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
shot 90-pasek-rozmowy
click 256 19                     # „Rozmowa głosowa” w nagłówku rozmowy
wait_window "Rozmowa audio/video"
$X raise "$WID"                  # bez menedżera okien okno rozmów (nowa wiadomość) potrafi je zasłonić
sleep 2
shot 90a-okno-rozmowy            # „Dzwonię…” (Ola nie odbiera – serwer testowy bez drugiego klienta)
# „Zakończ”, potem „Zamknij” (WebKitGTK bez WebRTC – okno kończy rozmowę samo i ma już „Zamknij” w tym miejscu).
for _ in 1 2; do
    has_window "Rozmowa audio/video" || break
    locate "Rozmowa audio/video" && $X raise "$WID"
    click 210 450                # „Zakończ”, potem „Zamknij” (to samo miejsce, środek na dole)
    sleep 1
done
has_window "Rozmowa audio/video" && fail "okno rozmowy nie zamknęło się"
wait_window "ola@hejka.test"
click 200 260                    # fokus okna rozmów (pole wpisywania)
$X key ctrl+w
sleep 1
wait_window "Hejka IM"
echo "Źródła powiadomień"
click 117 43                     # widok „Powiadomienia”
sleep 0.5
shot 91-widok-powiadomienia
click 287 83                     # „Źródła powiadomień”
wait_window "Źródła powiadomień"
shot 92-zrodla-puste
click 60 40                      # „RSS lub Atom”
sleep 0.5
$X type "https://kanal.invalid/rss.xml"
$X key Tab
$X type "Kanal testowy"
sleep 0.3
shot 93-kanal-rss
$X key Return
sleep 3
shot 94-zrodla-z-kanalem         # adres nieistniejący – błąd przy źródle
grep -q '"https://kanal.invalid/rss.xml"' "$HEJKA_DATA_DIR/news.json" || fail "kanał nie zapisany w news.json"
}

# Rozmowa wideo z drugim klientem: Ola (test `media::call_answering_peer` – obraz próbny i ton) odbiera,
# okno pokazuje obraz rozmówcy klatkami i własny podgląd w rogu.
sc_rozmowa_wideo() {
echo "Rozmowa wideo z drugim klientem"
HEJKA_CALL_PEER="ola@hejka.test:ola" HEJKA_CALL_PEER_PORT="$port" HEJKA_CALL_PEER_SECS=60 \
    cargo test -q -p hejka-app --lib call_answering_peer -- --ignored --exact media::tests::call_answering_peer \
    >"$out/call-peer.log" 2>&1 &
peer_pid=$!
i=0
until grep -q 'running 1 test' "$out/call-peer.log" 2>/dev/null; do
    i=$((i + 1))
    [ "$i" -lt 600 ] || fail "drugi klient (rozmowa) nie wystartował"
    sleep 1
done
sleep 3                          # logowanie Oli
wait_window "Hejka IM"
click 20 43                      # widok Kontakty
click 150 400                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
click 286 19                     # „Rozmowa wideo” w nagłówku rozmowy
wait_window "Rozmowa audio/video"
# Bez menedżera okien okno rozmów przykrywa okno rozmowy – rozmowa obok, na wolnym miejscu.
$X place "$WID" 380 100
sleep 6                          # odbiór, ICE, pierwsze klatki
locate "Rozmowa audio/video"
$X raise "$WID"
sleep 0.5
shot 95-rozmowa-wideo            # obraz rozmówcy i własny w rogu, czas rozmowy
grep -q 'native-error' "$out/app.log" && fail "błąd obiegu rozmowy"
# Obraz próbny to jasna kulka na jednolitym tle (ok. 130 barw w oknie); bez obrazu jest tam awatar (ponad 800).
remote="$(convert "$out/95-rozmowa-wideo.png" -crop 420x270+0+105 +repage -format '%k %[fx:maxima>0.5]' info:)"
[ "${remote% *}" -lt 300 ] && [ "${remote#* }" = 1 ] || fail "nie widać obrazu rozmówcy ($remote)"
click 310 454                    # „Kamera” – wyłączenie własnego obrazu
sleep 1
shot 95a-rozmowa-wideo-bez-kamery
for _ in 1 2; do
    locate "Rozmowa audio/video" || break
    $X raise "$WID"
    click 210 450                # „Zakończ”, potem „Zamknij” (to samo miejsce, środek na dole)
    sleep 1
done
has_window "Rozmowa audio/video" && fail "okno rozmowy nie zamknęło się"
stop_peer
wait_window "ola@hejka.test"
click 200 260
$X key ctrl+w
sleep 1
}

# Przychodząca rozmowa: Ola (test `media::call_answering_peer` z HEJKA_CALL_PEER_DIAL) dzwoni – osobne okienko
# w rogu ekranu z awatarem, nazwą, „Odrzuć” i „Odbierz”; odrzucenie zamyka okienko, druga rozmowa – okienko
# znika samo, gdy Ola się rozłączy.
sc_rozmowa_przychodzaca() {
echo "Przychodząca rozmowa"
HEJKA_CALL_PEER="ola@hejka.test:ola" HEJKA_CALL_PEER_PORT="$port" HEJKA_CALL_PEER_SECS=60 \
    HEJKA_CALL_PEER_DIAL="jan@hejka.test" \
    cargo test -q -p hejka-app --lib call_answering_peer -- --ignored --exact media::tests::call_answering_peer \
    >"$out/call-peer.log" 2>&1 &
peer_pid=$!
i=0
until grep -q 'running 1 test' "$out/call-peer.log" 2>/dev/null; do
    i=$((i + 1))
    [ "$i" -lt 600 ] || fail "drugi klient (rozmowa) nie wystartował"
    sleep 1
done
wait_window "Przychodząca rozmowa"
sleep 1.5                        # awatar i fale dzwonka
shot 96-przychodzaca-rozmowa
has_window "Rozmowa audio/video" && fail "okno rozmowy otwarte bez odbioru"
click 83 312                     # „Odrzuć”
sleep 1.5
has_window "Przychodząca rozmowa" && fail "okienko nie zniknęło po odrzuceniu"
wait_window "Przychodząca rozmowa" # druga rozmowa – Ola rozłącza się po 6 s
i=0
while has_window "Przychodząca rozmowa"; do
    i=$((i + 1))
    [ "$i" -lt 15 ] || fail "okienko nie zniknęło po rozłączeniu przez dzwoniącego"
    sleep 1
done
stop_peer
wait_window "Hejka IM"
}

# Wtyczki: instalacja, polecenia, autoodpowiedź, menedżer, pętla, tryb awaryjny
sc_wtyczki() {
echo "Wtyczki: instalacja, polecenia, autoodpowiedź, menedżer"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/autoodpowiedz" "$out/autoodpowiedz.hjk" >/dev/null
kill "$pid"
wait "$pid" 2>/dev/null || true
cat >"$HEJKA_DATA_DIR/accounts.json" <<JSON
{"accounts": [{"id": 1, "jid": "jan@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"}]}
JSON
printf '{"passwords": {"1": "jan"}}' >"$HEJKA_DATA_DIR/secrets.json"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
start_app "$out/autoodpowiedz.hjk"
wait_window "Instalator dodatków"
shot 63-instalator-wtyczki
click 160 120                    # fokus okna (opis)
$X key Return                    # „Zainstaluj” – wtyczka od razu włączona
sleep 1
[ -f "$HEJKA_DATA_DIR/addons/plugins/autoodpowiedz/plugin.js" ] || fail "wtyczka nie zainstalowana"
grep -q '"autoodpowiedz"' "$HEJKA_DATA_DIR/plugins.json" || fail "wtyczka nie zapisana w plugins.json"
sleep 2
grep -q 'wtyczka autoodpowiedz: uruchomiona' "$out/app.log" || fail "wtyczka nie uruchomiła się"
wait_window "Hejka IM"
click 30 12                      # menu Program – polecenie wtyczki nad „Dodatki…”
sleep 0.5
shot 64-menu-wtyczki
click 60 180                     # „Autoodpowiedź: licznik” – polecenie wtyczki, akcja „notify”
sleep 3
locate "Powiadomienie" || fail "brak dymka od wtyczki"
shot 65-dymek-wtyczki
wait_window "Hejka IM"
click 25 97                      # menu stanów karty „Ja”
click 60 213                     # „Nieobecny”
sleep 1
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --message jan@hejka.test "Hej, jesteś?" 3 --stay 12 \
    >"$out/peer-plugin.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
# Okno rozmowy bywa już otwarte (poprzednie scenariusze) – odpowiedź czekamy do 12 s.
waited=0
until grep -q 'odpiszę, gdy wrócę' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" 2>/dev/null; do
    waited=$((waited + 1))
    [ "$waited" -lt 12 ] || { shot 65b-autoodpowiedz-blad; fail "brak autoodpowiedzi w archiwum"; }
    sleep 1
done
shot 66-autoodpowiedz
click_last_tool 305              # przycisk wtyczki „Autoodpowiedź” (za ikonami paska) – akcja „insert-text”
sleep 1
shot 67-wstawiony-tekst
$X key ctrl+a
$X key BackSpace
$X key ctrl+w
sleep 1
wait "$peer_pid" 2>/dev/null || true
wait_window "Hejka IM"
$X move $((WX + 120)) $((WY + 178))
sleep 2
shot 67b-przed-menu-kontaktu
$X rclick $((WX + 80)) $((WY + 178))   # menu kontaktu – pozycja wtyczki na końcu
sleep 0.5
shot 68-menu-kontaktu-wtyczka
$X key Escape
click 30 12
click 60 203                     # „Dodatki…” (pod poleceniem wtyczki)
wait_window "Ustawienia – Dodatki"
shot 69a-lista-wtyczek
addon_row 1
sleep 0.5
shot 69-menedzer-wtyczek
$X key Escape
sleep 0.5
$X key Escape
sleep 1

echo "Wtyczki: pętla bez końca zatrzymana, brak sieci w wtyczce, tryb awaryjny"
mkdir -p "$out/petla" "$out/siec"
cat >"$out/petla/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "petla", "name": "Pętla", "plugin": {"api": 1, "script": "plugin.js"}}
JSON
echo 'while (true) { /* zawieszenie */ }' >"$out/petla/plugin.js"
cat >"$out/siec/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "siec", "name": "Sieć", "plugin": {"api": 1, "script": "plugin.js"}}
JSON
# Próba sieci z wtyczki (wszystkie drogi): nie może dotrzeć do serwera na 127.0.0.1.
net_port="$(free_port)"
cat >"$out/siec/plugin.js" <<'JS'
const u = "http://127.0.0.1:15388/";
const tries = [
  () => fetch(u + "fetch"),
  () => { const x = new XMLHttpRequest(); x.open("GET", u + "xhr"); x.send(); },
  () => new WebSocket("ws://127.0.0.1:15388/ws"),
  () => importScripts(u + "import.js"),
  () => import(u + "module.js"),
  () => new Worker(URL.createObjectURL(new Blob(["fetch('" + u + "nested')"]))),
];
for (const t of tries) { try { const r = t(); if (r && r.catch) r.catch(() => {}); } catch (_) { /* zablokowane */ } }
hejka.log("próba sieci zakończona");
JS
sed -i "s/15388/$net_port/g" "$out/siec/plugin.js"
# Wyjątek najwyższego poziomu skryptu – stan „błąd przy starcie” z komunikatem, nie „działa”.
mkdir -p "$out/wyjatek"
cat >"$out/wyjatek/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "wyjatek", "name": "Wyjątek", "plugin": {"api": 1, "script": "plugin.js"}}
JSON
echo 'throw new Error("zepsuta wtyczka");' >"$out/wyjatek/plugin.js"
python3 -I "$root/tools/pack-addon.py" "$out/wyjatek" "$out/wyjatek.hjk" >/dev/null
python3 -I "$root/tools/pack-addon.py" "$out/petla" "$out/petla.hjk" >/dev/null
python3 -I "$root/tools/pack-addon.py" "$out/siec" "$out/siec.hjk" >/dev/null
python3 -I -m http.server "$net_port" --bind 127.0.0.1 --directory "$out/siec" 2>"$out/siec-http.log" >/dev/null &
http_pid=$!
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/siec.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 4
grep -q 'wtyczka siec: próba sieci zakończona' "$out/app.log" || fail "wtyczka próby sieci nie uruchomiła się"
kill "$http_pid" 2>/dev/null || true
if grep -q "GET" "$out/siec-http.log"; then fail "wtyczka dotarła do sieci: $(cat "$out/siec-http.log")"; fi
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/wyjatek.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 4
grep -q 'wtyczka wyjatek: .*zepsuta wtyczka' "$out/app.log" || fail "wyjątek przy starcie wtyczki bez komunikatu"
click 30 12
click 60 203                     # „Dodatki…” – stan wtyczki z wyjątkiem
wait_window "Ustawienia – Dodatki"
addon_row 1                      # wtyczka z błędem na górze listy
sleep 0.5
shot 70a-wyjatek-przy-starcie
$X key Escape
sleep 0.5
$X key Escape
sleep 1
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/petla.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 14                         # start bez odpowiedzi: po 10 s terminate() i wyłączenie
python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1]))["plugins"]; sys.exit(0 if not p["petla"]["enabled"] and p["autoodpowiedz"]["enabled"] else 1)' \
    "$HEJKA_DATA_DIR/plugins.json" || fail "zawieszona wtyczka nie została wyłączona"
wait_window "Hejka IM"
shot 70-petla-wylaczona
click 30 12
click 60 203                     # „Dodatki…” – stan zawieszonej wtyczki
wait_window "Ustawienia – Dodatki"
shot 71a-lista-z-bledami
addon_row 1                      # „Pętla” – wyłączona po zawieszeniu, na górze listy
sleep 0.5
shot 71-menedzer-petla
$X key Escape
sleep 0.5
$X key Escape
sleep 1
kill "$pid"
wait "$pid" 2>/dev/null || true
printf '{"starting": ["autoodpowiedz"]}' >"$HEJKA_DATA_DIR/plugins-start.json"
start_app                        # poprzedni start wtyczek przerwany – okno „Wykryto problem”
sleep 1
shot 72-wykryto-problem
click 95 497                     # „Kontynuuj” z „Wyłącz wtyczkę” (zalecane)
sleep 1
python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1]))["plugins"]; sys.exit(0 if not p["autoodpowiedz"]["enabled"] else 1)' \
    "$HEJKA_DATA_DIR/plugins.json" || fail "wtyczka z trybu awaryjnego nie została wyłączona"
if [ -f "$HEJKA_DATA_DIR/plugins-start.json" ]; then fail "znacznik startu wtyczek nie został usunięty"; fi
}

# Wtyczki API 2 (przykład Hejka-IM-SDK examples/statystyki): lista kontaktów, karty rozmów, dopisek
# w podpowiedzi kontaktu, zmiana napisu polecenia, zaznaczony kontakt
sc_wtyczki_api2() {
echo "Wtyczki API 2: instalacja, zdarzenia kart i wiadomości, dopisek w podpowiedzi, zmiana polecenia"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/statystyki" "$out/statystyki.hjk" >/dev/null
# app.log narasta między przebiegami – sprawdzamy tylko wiersze tego scenariusza.
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka statystyki: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/statystyki.hjk"
wait_window "Instalator dodatków"
shot 74a-instalator-api2
click 160 120                    # fokus okna (opis)
$X key Return                    # „Zainstaluj” – wtyczka od razu włączona
sleep 3
logged 'uruchomiona: .*API [0-9]' || fail "wtyczka API 2 nie uruchomiła się"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --message jan@hejka.test "Hej, liczysz?" 3 --stay 12 \
    >"$out/peer-api2.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
sleep 3
logged 'karta otwarta: ola@hejka.test' || fail "brak zdarzenia tab-opened"
logged 'wiadomości z ola@hejka.test: 1' || fail "brak licznika wiadomości"
shot 74b-api2-rozmowa
click_last_tool 305              # przycisk wtyczki „Zamknij kartę” – akcja „tab-close”
sleep 2
logged 'karta zamknięta: ola@hejka.test' || fail "brak zdarzenia tab-closed"
if locate "ola@hejka.test"; then fail "karta nie została zamknięta przez wtyczkę"; fi
wait "$peer_pid" 2>/dev/null || true
wait_window "Hejka IM"
click 30 12                      # menu Program – napis polecenia zmieniony przez „command-update”
sleep 0.5
shot 74c-api2-menu-zmienione
click 60 180                     # „Statystyki rozmów (1 w tej sesji)” – „notify” i „contacts-list”
sleep 3
logged 'podsumowanie, kontaktów na liście: [1-9]' || fail "contacts-list pusta"
locate "Powiadomienie" || fail "brak dymka podsumowania"
shot 74d-api2-dymek
wait_window "Hejka IM"
$X click $((WX + 120)) $((WY + 178))  # zaznaczenie kontaktu – „contact-selected”
$X move $((WX + 125)) $((WY + 180))
sleep 2
logged 'zaznaczony kontakt: ola@hejka.test' || fail "brak zdarzenia contact-selected"
locate "Hejka IM"
shot 74e-api2-podpowiedz        # podpowiedź kontaktu z dopiskiem wtyczki
$X rclick $((WX + 80)) $((WY + 178))   # menu kontaktu – „Otwórz rozmowę w tle” na końcu
sleep 0.5
shot 74f-api2-menu-kontaktu
click 170 519                    # „Otwórz rozmowę w tle” – akcja „tab-open”
wait_window "ola@hejka.test"
[ "$(tail -n "+$from" "$out/app.log" | grep -c 'wtyczka statystyki: karta otwarta: ola@hejka.test')" -eq 2 ] \
    || fail "tab-open nie otworzył karty"
shot 74g-api2-karta-w-tle
$X key ctrl+w
sleep 1
# Dalsze scenariusze klikają w menu Program bez poleceń wtyczek – wtyczka wyłączona.
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["statystyki"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Filtry wiadomości (API 2, przykład Hejka-IM-SDK examples/skroty): rozwinięcie skrótu w wiadomości
# przychodzącej (archiwum – oryginał), przed wysłaniem (rozmówca dostaje rozwinięcie) i zatrzymanie
# wiadomości zaczętej od „//” (tekst zostaje w polu, nic nie wychodzi).
sc_wtyczki_debugowanie() {
echo "Debugowanie wtyczki: karta na stronie dodatku"
mkdir -p "$out/debug"
cat >"$out/debug/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "debug", "name": "Debug", "plugin": {"api": 3, "script": "plugin.js",
  "permissions": ["storage"], "commands": [{"id": "proba", "label": "Próba", "place": "settings"}]}}
JSON
cat >"$out/debug/plugin.js" <<'JS'
console.log("skrypt wczytany");
hejka.on("command", async () => {
  console.warn("obiekt", { a: 1 });
  await hejka.storage.set("klucz", "TAJNA-WARTOSC");
  await hejka.sendMessage("ola@hejka.test", "bez uprawnienia", 1);
});
JS
python3 -I "$root/tools/pack-addon.py" "$out/debug" "$out/debug.hjk" >/dev/null
kill "$pid"
wait "$pid" 2>/dev/null || true
# Wtyczki poprzednich scenariuszy odłożone na bok – „Debug” ma być pierwszy na liście, a menu bez ich poleceń.
rm -rf "$out/debug-odlozone"
mkdir -p "$out/debug-odlozone" "$HEJKA_DATA_DIR/addons/plugins"
mv "$HEJKA_DATA_DIR/addons/plugins" "$out/debug-odlozone/plugins"
[ ! -f "$HEJKA_DATA_DIR/plugins.json" ] || mv "$HEJKA_DATA_DIR/plugins.json" "$out/debug-odlozone/"
start_app "$out/debug.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 2
wait_window "Hejka IM"
click 30 12
click 60 180                     # „Dodatki…” (wtyczka nie ma poleceń w menu Program)
wait_window "Ustawienia – Dodatki"
addon_row 1
sleep 0.5
shot 75d-debugowanie-strona
click 88 355                     # rozwinięcie karty „Debugowanie”; dalej klawiaturą
$X key Tab
$X key space                     # „Zapisuj zdarzenia i akcje”
sleep 1
$X key Tab
$X key Return                    # „Uruchom od nowa” – konsola także z najwyższego poziomu skryptu
sleep 2
for _ in 1 2 3 4 5; do $X key shift+Tab; done
$X key Return                    # działanie „Próba”: konsola, zapis w magazynie, akcja bez uprawnienia
sleep 2
for _ in 1 2 3 4 5 6; do $X key Tab; done   # pole filtra – strona przewija się do wpisów
sleep 0.5
shot 75e-debugowanie-wpisy
$X type "storage"
sleep 0.5
$X key Tab
$X key Tab                       # lista wpisów
$X key Tab
$X key Return                    # dane pierwszego wpisu
sleep 0.5
for _ in 1 2 3; do $X key Tab; done   # „Wyczyść” pod listą – przewinięcie do końca karty
sleep 0.5
shot 75f-debugowanie-ukryte-dane
for _ in 1 2 3 4 5 6; do $X key shift+Tab; done
$X key ctrl+a
$X key BackSpace
$X key Tab
$X key space                     # „Tylko błędy”
sleep 0.5
shot 75g-debugowanie-bledy
grep -q 'wtyczka debug: .*messages.send.*plugin.js:' "$out/app.log" || fail "błąd wtyczki bez wiersza jej skryptu"
if grep -q "TAJNA-WARTOSC" "$out/app.log"; then fail "wartość z magazynu wtyczki w dzienniku programu"; fi
$X key Escape
sleep 0.5
$X key Escape
sleep 1
kill "$pid"
wait "$pid" 2>/dev/null || true
rm -rf "$HEJKA_DATA_DIR/addons/plugins" "$HEJKA_DATA_DIR/plugins.json"
mv "$out/debug-odlozone/plugins" "$HEJKA_DATA_DIR/addons/plugins"
[ ! -f "$out/debug-odlozone/plugins.json" ] || mv "$out/debug-odlozone/plugins.json" "$HEJKA_DATA_DIR/"
start_app
}

sc_wtyczki_filtr() {
echo "Wtyczki API 2: filtry wiadomości"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/skroty" "$out/skroty.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka skroty: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/skroty.hjk"
wait_window "Instalator dodatków"
shot 75a-instalator-filtr
click 160 120
$X key Return                    # „Zainstaluj” – wtyczka od razu włączona
sleep 3
logged 'uruchomiona, skrótów: 3' || fail "wtyczka z filtrami nie uruchomiła się"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --message jan@hejka.test "zw, pzdr" 2 --stay 30 \
    --print-bodies >"$out/peer-filtr.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
sleep 2
logged 'rozwinięto wiadomość od ola@hejka.test' || fail "filtr przed wyświetleniem nie zadziałał"
shot 75b-filtr-przychodzaca     # „zaraz wracam, pozdrawiam” w oknie
grep -q '"zw, pzdr"' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" || fail "archiwum nie ma oryginału"
click 200 245                    # pole pisania
$X type "nwm"
$X key Return
sleep 2
grep -q 'treść: nie wiem$' "$out/peer-filtr.log" || fail "rozmówca nie dostał rozwiniętej wiadomości"
logged 'rozwinięto przed wysłaniem do ola@hejka.test' || fail "filtr przed wysłaniem nie zadziałał"
$X type "//notatka"
$X key Return
sleep 2
logged 'zatrzymano wiadomość do ola@hejka.test' || fail "filtr nie zatrzymał wiadomości"
locate "ola@hejka.test"
shot 75c-filtr-zatrzymana       # komunikat „Wtyczka „Skróty” zatrzymała wysłanie”, tekst w polu
grep -q 'notatka' "$out/peer-filtr.log" && fail "zatrzymana wiadomość doszła do rozmówcy"
grep -q 'notatka' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" && fail "zatrzymana wiadomość w archiwum"
$X key Escape                    # komunikat
sleep 0.5
$X key ctrl+a
$X key BackSpace
$X key ctrl+w
sleep 1
kill "$peer_pid" 2>/dev/null || true
wait "$peer_pid" 2>/dev/null || true
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["skroty"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczki API 3 (przykład Hejka-IM-SDK examples/konta): konta programu z gotowością listy, prośba o uwagę
# od kontaktu (zdarzenie „attention”) i do kontaktu z menu kontaktu (akcja „attention-send”).
sc_wtyczki_api3() {
echo "Wtyczki API 3: konta, gotowość listy, prośba o uwagę"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/konta" "$out/konta.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka konta: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/konta.hjk"
wait_window "Instalator dodatków"
shot 76a-instalator-api3
click 160 120
$X key Return                    # „Zainstaluj” – wtyczka od razu włączona
sleep 3
logged 'uruchomiona: .*API 3' || fail "wtyczka API 3 nie uruchomiła się"
logged 'konto 1: jan@hejka.test (jabber, online, available, lista gotowa)' || fail "accounts-list bez konta albo gotowości listy"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --stay 20 \
    --stanza 2 "<message to='jan@hejka.test' type='chat'><attention xmlns='urn:xmpp:attention:0'/></message>" \
    >"$out/peer-api3.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
sleep 2
logged 'prośba o uwagę od ola@hejka.test (konto 1)' || fail "brak zdarzenia attention"
shot 76b-api3-uwaga-od-kontaktu
click 200 245                    # fokus okna rozmów (pole pisania)
$X key ctrl+w
sleep 1
wait_window "Hejka IM"
click 30 12                      # menu Program – „Konta programu”
sleep 0.5
shot 76c-api3-menu
click 60 180
sleep 3
logged 'kont: 1' || fail "accounts-list z polecenia pusta"
locate "Powiadomienie" || fail "brak dymka z kontami"
shot 76d-api3-konta
wait_window "Hejka IM"
$X rclick $((WX + 80)) $((WY + 178))   # menu kontaktu – „Poproś o uwagę (wtyczka)” na końcu
sleep 0.5
shot 76e-api3-menu-kontaktu
click 170 519
sleep 2
logged 'poproszono o uwagę: ola@hejka.test' || fail "attention-send nie zadziałał"
wait_window "ola@hejka.test"
shot 76f-api3-uwaga-wyslana     # „Wysłano prośbę o uwagę.” w karcie otwartej w tle
click 200 245
$X key ctrl+w
sleep 1
kill "$peer_pid" 2>/dev/null || true
wait "$peer_pid" 2>/dev/null || true
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["konta"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
# Okno rozmowy (przykład Hejka-IM-SDK examples/niewyslane): „draft” w „tab-closed”, „chat-info”, „tab-badge”
# z ikoną z paczki.
echo "Wtyczki API 3: niewysłany tekst, wiersz informacji, znaczek karty"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/niewyslane" "$out/niewyslane.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka niewyslane: $1"; }
start_app "$out/niewyslane.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 3
logged 'uruchomiona' || fail "wtyczka „Niewysłane” nie uruchomiła się"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --message jan@hejka.test "Odpiszesz?" 2 --stay 40 \
    --stanza 16 "<message to='jan@hejka.test' type='chat'><body>Halo?</body></message>" \
    >"$out/peer-api3b.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
sleep 1
click 200 245                    # pole pisania
$X type "Odpowiem po spotkaniu"
$X key ctrl+w                    # karta zamknięta z tekstem w polu – „draft”
sleep 2
logged 'zapamiętano tekst: ola@hejka.test' || fail "tab-closed bez niewysłanego tekstu"
wait_window "ola@hejka.test"     # druga wiadomość otwiera rozmowę na nowo
sleep 2
logged 'przypomniano: ola@hejka.test' || fail "brak przypomnienia (chat-info, tab-badge)"
shot 76g-api3-informacja-znaczek  # wiersz „Wtyczka „Niewysłane”: …” i ikona przy karcie
click_last_tool 305              # „Przywróć niewysłany tekst” – insert-text, znaczek usunięty
sleep 1
logged 'przywrócono: ola@hejka.test' || fail "nie przywrócono tekstu"
shot 76h-api3-przywrocony
click 200 245
$X key ctrl+a
$X key BackSpace
$X key ctrl+w
sleep 1
kill "$peer_pid" 2>/dev/null || true
wait "$peer_pid" 2>/dev/null || true
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["niewyslane"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczki API 3 – wygląd poleceń i listy (przykład Hejka-IM-SDK examples/gwiazdki): ikony z paczki, podmenu
# („group”), miejsca „contacts” (Ctrl+klik – kilka kontaktów) i „text”, znaczek kontaktu „contact-badge”.
sc_wtyczki_polecenia() {
echo "Wtyczki API 3: ikony i podmenu poleceń, zaznaczone kontakty, menu tekstu, znaczek kontaktu"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/gwiazdki" "$out/gwiazdki.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka gwiazdki: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/gwiazdki.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 3
logged 'uruchomiona' || fail "wtyczka „Gwiazdki” nie uruchomiła się"
wait_window "Hejka IM"
# Drugi kontakt na liście (do zaznaczenia kilku): Kontakty → Dodaj kontakt…
click 100 10
sleep 0.5
click 120 32
sleep 1
$X type "ewa@hejka.test"
$X key Return
sleep 2
shot 77a-polecenia-lista
click 30 10                      # menu Program – polecenie z ikoną
sleep 0.5
shot 77b-polecenia-menu-program
$X key Escape
click 80 232                     # ola, potem Ctrl+klik – ewa (dwa zaznaczone; zaznaczony wiersz jest wyższy)
$X ctrlclick $((WX + 80)) $((WY + 179))
sleep 0.5
$X rclick $((WX + 80)) $((WY + 179))
sleep 0.5
$X move $((WX + 120)) $((WY + 248))
sleep 0.5
shot 77c-polecenia-zaznaczone
click 220 276                    # „Oznacz gwiazdką” – zdarzenie command z dwoma kontaktami, contact-badge
sleep 1
logged 'oznaczono: 2' || fail "polecenie miejsca contacts bez dwóch kontaktów"
shot 77d-polecenia-gwiazdki
click 30 10
sleep 0.5
click 100 177                    # „Kontakty z gwiazdką” (polecenie z ikoną w menu Program)
sleep 1
logged 'z gwiazdką: 2' || fail "polecenie programu nie zadziałało"
wait_window "Hejka IM"
$X key Escape
click 80 248                     # ola – rozmowa, menu pola pisania z poleceniem miejsca „text”
$X key Return
wait_window "ola@hejka.test"
click 200 245
$X type "Ala ma kota"
$X rclick $((WX + 200)) $((WY + 245))
sleep 0.5
shot 77e-polecenia-menu-tekstu
click 260 318                    # „Policz znaki” – tekst pola pisania w zdarzeniu command
sleep 1
logged 'znaków: 11' || fail "polecenie miejsca text bez tekstu"
click 200 245
$X key ctrl+a
$X key BackSpace
$X key ctrl+w
sleep 1
# Dalsze scenariusze liczą na jeden kontakt – ewa usunięta (zaznaczenie, Delete, „Tak”).
wait_window "Hejka IM"
click 80 179
$X key Delete
sleep 0.5
$X key Return
sleep 1
shot 77f-polecenia-po-usunieciu
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["gwiazdki"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczki API 3 (od 0.9.25) – położenie użytkownika i odświeżanie widoku (przykład Hejka-IM-SDK examples/polozenie).
sc_wtyczki_polozenie() {
echo "Wtyczki API 3: położenie za zgodą i odświeżanie widoku"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/polozenie" "$out/polozenie.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -c "wtyczka polozenie: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/polozenie.hjk"
wait_window "Instalator dodatków"
shot 79a-polozenie-instalator
click 160 120
$X key Return
sleep 3
[ "$(logged 'uruchomiona')" = 1 ] || fail "wtyczka „Gdzie jestem” nie uruchomiła się"
[ "$(logged 'położenie: błąd')" = 1 ] || fail "prośba o położenie bez działania użytkownika nie została odrzucona"
wait_window "Hejka IM"
click 30 10
sleep 0.5
shot 79b-polozenie-menu-program
click 100 177                    # „Gdzie jestem…”
wait_window "Gdzie jestem"
sleep 1
shot 79c-polozenie-widok
$X key F5
sleep 1
[ "$(logged 'odświeżenie')" = 1 ] || fail "F5 nie odświeżyło widoku"
click 494 29                     # „Odśwież”
sleep 1
[ "$(logged 'odświeżenie')" = 2 ] || fail "przycisk „Odśwież” nie odświeżył widoku"
click 475 165                    # „Podaj położenie” – okno zgody
wait_window "Położenie"
shot 79d-polozenie-zgoda
click 290 356                    # „Odmów” – zamknięcie okna = odmowa
sleep 1
[ "$(logged 'położenie: odmowa')" = 1 ] || fail "zamknięcie okna zgody nie jest odmową"
wait_window "Gdzie jestem"
click 475 165
wait_window "Położenie"
click 200 175                    # pole współrzędnych
$X type "52.22967, 21.0122"
sleep 1
shot 79e-polozenie-wpisane
click 20 237                     # „Używaj tego położenia przy następnych prośbach…”
click 380 356                    # „Udostępnij”
sleep 1
[ "$(logged 'położenie: 52.23 21.01')" = 1 ] || fail "wtyczka nie dostała przybliżonego położenia"
python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1]))["plugins"]["polozenie"]["location"]; sys.exit(p != {"lat": 52.23, "lon": 21.01, "measured": False})' \
    "$HEJKA_DATA_DIR/plugins.json" || fail "położenie nie zapamiętane dla wtyczki"
wait_window "Gdzie jestem"
shot 79f-polozenie-wynik
click 475 165                    # zapamiętane – bez pytania
sleep 1
[ "$(logged 'położenie: 52.23 21.01')" = 2 ] || fail "zapamiętane położenie nie działa"
locate "Położenie" && fail "okno zgody mimo zapamiętanego położenia"
wait_window "Gdzie jestem"
$X key Escape
sleep 1
wait_window "Hejka IM"
click 30 10
click 60 200                     # „Dodatki…”
wait_window "Ustawienia – Dodatki"
shot 79j0-polozenie-lista
addon_row 1      # „Gdzie jestem”
sleep 0.5
shot 79j-polozenie-strona-dodatku
click 639 332                    # „Cofnij zgodę”
sleep 1
python3 -I -c 'import json,sys; sys.exit("location" in json.load(open(sys.argv[1]))["plugins"]["polozenie"])' \
    "$HEJKA_DATA_DIR/plugins.json" || fail "„Cofnij zgodę” nie usunęło położenia"
$X key Escape
sleep 0.5
$X key Escape
sleep 1
wait_window "Hejka IM"
$X dclick $((WX + 80)) $((WY + 176))
wait_window "ola"
click 437 19                     # „⋯” – „Udostępnij położenie…”
sleep 0.5
shot 79g-polozenie-menu-rozmowy
click 360 188
wait_window "Położenie"
click 200 134                    # pole współrzędnych (bez powodu wtyczki – wyżej)
$X type "geo:52.22967,21.0122"
sleep 1
shot 79h-polozenie-rozmowa
$X key Return                    # „Wstaw do rozmowy”
wait_window "ola"
shot 79i-polozenie-odnosnik
$X key Return
sleep 2
grep -rqa "openstreetmap.org/?mlat=52.22967&mlon=21.0122" "$HEJKA_DATA_DIR" || fail "odnośnik do mapy nie trafił do rozmowy"
}

# Wtyczki API 3 – otwieranie okien i stron (przykład Hejka-IM-SDK examples/otwieranie): „open” ze stałą listą okien,
# „open-url” tylko po kliknięciu polecenia. Przeglądarka systemu podmieniona na zapis adresu (xdg-open w PATH).
sc_wtyczki_otwieranie() {
echo "Wtyczki API 3: okna programu i strona po poleceniu"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/otwieranie" "$out/otwieranie.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka otwieranie: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_with_fake_browser "$out/otwieranie.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 3
logged 'uruchomiona' || fail "wtyczka „Otwieranie okien” nie uruchomiła się"
logged 'strona bez kliknięcia: odmowa' || fail "open-url bez kliknięcia polecenia nie został odrzucony"
[ ! -f "$out/xdg-open.log" ] || fail "strona otwarta bez kliknięcia"
wait_window "Hejka IM"
click 30 10
sleep 0.5
shot 78a-otwieranie-menu-program
click 100 200                    # „Strona pomocy wtyczki” – open-url po kliknięciu
sleep 2
logged 'otwarto: pomoc' || fail "open-url po poleceniu nie zadziałał"
grep -q 'https://hejka.example/pomoc' "$out/xdg-open.log" 2>/dev/null || fail "przeglądarka nie dostała adresu"
click 30 10
sleep 0.5
click 100 177                    # „Ustawienia …” – strona wtyczki w Ustawieniach
wait_window "Ustawienia – Dodatki"
shot 78b-otwieranie-ustawienia
$X key Escape
sleep 0.5
$X key Escape
sleep 1
wait_window "Hejka IM"
$X rclick $((WX + 80)) $((WY + 176))
sleep 0.5
$X move $((WX + 120)) $((WY + 517))
sleep 0.5
shot 78c-otwieranie-menu-kontaktu
click 140 543                    # „Otwórz” → „Historia rozmów” – open archive
wait_window "Archiwum"
logged 'otwarto: historia' || fail "open archive nie zadziałał"
shot 78d-otwieranie-historia
click 280 60                     # bez menedżera okien Esc idzie do okna z fokusem albo pod kursorem
$X key Escape
sleep 1
wait_window "Hejka IM"
$X rclick $((WX + 80)) $((WY + 176))
sleep 0.5
$X move $((WX + 120)) $((WY + 517))
sleep 0.5
click 180 589                    # „Dodaj kontakt z tego serwera…” – okno z wypełnionym adresem
sleep 1
logged 'otwarto: podobny' || fail "open add-contact nie zadziałał"
shot 78e-otwieranie-dodaj-kontakt
$X key Escape
sleep 0.5
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["otwieranie"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczki API 3 – własne odnośniki w treści (przykład Hejka-IM-SDK examples/zgloszenia): wzorce w instalatorze,
# odnośniki w oknie rozmowy, klik otwiera adres (przeglądarka podmieniona).
sc_wtyczki_odnosniki() {
echo "Wtyczki API 3: własne odnośniki w treści rozmowy"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/zgloszenia" "$out/zgloszenia.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka zgloszenia: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_with_fake_browser "$out/zgloszenia.hjk"
wait_window "Instalator dodatków"
shot 79a-odnosniki-instalator
click 160 120
$X key Return
sleep 3
logged 'uruchomiona' || fail "wtyczka „Numery zgłoszeń” nie uruchomiła się"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --message jan@hejka.test "Zobacz #1234 i wiki:Hejka, ale nie #12a." 1 --stay 20 \
    >"$out/peer-odnosniki.log" 2>&1 &
peer_pid=$!
wait_window "ola@hejka.test"
sleep 1
shot 79b-odnosniki-rozmowa
click 200 120                    # fokus okna rozmów
click 82 36                      # „#1234” – adres z opisu wtyczki w przeglądarce
sleep 2
grep -q 'https://zgloszenia.hejka.example/1234' "$out/xdg-open.log" 2>/dev/null || fail "odnośnik wtyczki nie otworzył adresu"
click 200 245
$X key ctrl+w
sleep 1
kill "$peer_pid" 2>/dev/null || true
wait "$peer_pid" 2>/dev/null || true
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["zgloszenia"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczki API 3 – słuchany utwór i filtr opisu (przykład Hejka-IM-SDK examples/utwor): bez zgody w Ustawieniach
# utwór nie trafia do kontaktów; opis z „{utwor}” uzupełnia filtr „status”.
sc_wtyczki_stany() {
echo "Wtyczki API 3: słuchany utwór, filtr opisu stanu"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/utwor" "$out/utwor.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka utwor: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/utwor.hjk"
wait_window "Instalator dodatków"
shot 80a-utwor-instalator
click 160 120
$X key Return
sleep 3
logged 'uruchomiona' || fail "wtyczka „Słuchany utwór” nie uruchomiła się"
logged 'utwór: Kult – Arahja, ukryty' || fail "utwór pokazany kontaktom bez zgody użytkownika"
wait_window "Hejka IM"
click 30 12
click 60 65                      # „Ustawienia”
wait_window "Ustawienia"
sleep 1
click 490 106                    # „Bezpieczeństwo”
sleep 0.5
click 39 347                     # „Pokazuj kontaktom słuchany utwór”
sleep 0.5
shot 80b-utwor-ustawienia
click 535 422                    # „OK”
sleep 1
python3 -I -c 'import json,sys; assert json.load(open(sys.argv[1]))["statuses"]["publish_tune"]' \
    "$HEJKA_DATA_DIR/settings.json" || fail "opcja „Pokazuj kontaktom słuchany utwór” nie zapisana"
wait_window "Hejka IM"
click 30 10
sleep 0.5
click 100 177                    # „Następny utwór” – polecenie wtyczki w menu Program
sleep 2
logged 'utwór: Republika – Biała flaga, widoczny' || fail "utwór niewidoczny mimo zgody"
click 100 104                    # opis pod nazwą – „Zmień opis”
sleep 0.5
$X key Tab
$X type "Slucham {utwor}"
$X key Tab
$X key Tab
$X key Return
sleep 2
logged 'opis: Slucham Republika – Biała flaga' || fail "filtr „status” nie dostał opisu"
shot 80c-utwor-opis
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["utwor"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["statuses"]["publish_tune"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
}

# Wtyczki API 3 – rozszerzenia XMPP (przykład Hejka-IM-SDK examples/pukanie): element wtyczki w wiadomości
# w obie strony i odpowiedź wtyczki na zapytanie IQ; drugi klient wypisuje otrzymane strofy.
sc_wtyczki_xmpp() {
echo "Wtyczki API 3: własne rozszerzenie XMPP"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/pukanie" "$out/pukanie.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka pukanie: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/pukanie.hjk"
wait_window "Instalator dodatków"
shot 81a-pukanie-instalator
click 160 120
$X key Return
sleep 3
logged 'uruchomiona' || fail "wtyczka „Pukanie” nie uruchomiła się"
NS="urn:hejka:przyklad:puk:0"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --print-stanzas --stay 25 \
    --stanza 2 "<message to='jan@hejka.test' type='chat'><puk xmlns='$NS' ile='1'/></message>" \
    --stanza 4 "<iq type='get' id='pyt1' to='jan@hejka.test/Hejka'><ile xmlns='$NS'/></iq>" \
    --stanza 5 "<iq type='get' id='pyt2' to='jan@hejka.test/Hejka'><inne xmlns='$NS'/></iq>" \
    >"$out/peer-pukanie.log" 2>&1 &
peer_pid=$!
sleep 7
logged 'puk od ola@hejka.test (1)' || fail "element wtyczki z wiadomości nie dotarł do wtyczki"
grep -q "id=.pyt1.*<ile xmlns=.$NS.>1</ile>" "$out/peer-pukanie.log" \
    || fail "wtyczka nie odpowiedziała na zapytanie IQ"
grep -q "id=.pyt2.*service-unavailable" "$out/peer-pukanie.log" \
    || fail "zapytanie bez odpowiedzi wtyczki nie dostało błędu service-unavailable"
wait_window "Hejka IM"
shot 81b-pukanie-puk
$X rclick $((WX + 80)) $((WY + 176))
sleep 0.5
shot 81c-pukanie-menu-kontaktu
click 115 517                    # „Puknij” – element wtyczki w wiadomości do ola
sleep 2
logged 'puknięto: ola@hejka.test' || fail "polecenie „Puknij” nie wysłało wiadomości"
grep -q "<message[^>]*from=.jan@hejka.test.*<puk xmlns=.$NS." "$out/peer-pukanie.log" \
    || fail "drugi klient nie dostał elementu wtyczki"
kill "$peer_pid" 2>/dev/null || true
wait "$peer_pid" 2>/dev/null || true
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["pukanie"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczki API 3 – wiadomości między wtyczkami (przykłady Hejka-IM-SDK examples/zaczep-*): polecenie jednej
# wtyczki rozgłasza „przyklad/ping”, druga odpowiada „przyklad/pong”; nadawcę wpisuje program.
sc_wtyczki_zaczepy() {
echo "Wtyczki API 3: wiadomości między wtyczkami"
for p in zaczep-odpowiedz zaczep-pytanie; do
    python3 -I "$root/tools/pack-addon.py" "$sdk/examples/$p" "$out/$p.hjk" >/dev/null
done
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka $1"; }
for p in zaczep-odpowiedz zaczep-pytanie; do
    kill "$pid"
    wait "$pid" 2>/dev/null || true
    start_app "$out/$p.hjk"
    wait_window "Instalator dodatków"
    click 160 120
    $X key Return
    sleep 3
    logged "$p: uruchomiona" || fail "wtyczka $p nie uruchomiła się"
done
wait_window "Hejka IM"
click 30 10
sleep 0.5
shot 82a-zaczepy-menu-program
click 100 177                    # „Zapytaj inne wtyczki”
sleep 2
logged 'zaczep-pytanie: ping 1 do 1 wtyczek' || fail "wiadomość wtyczki nie dotarła do zaczepionej"
logged 'zaczep-odpowiedz: ping 1 od zaczep-pytanie' || fail "zaczep nie dostał nadawcy"
logged 'zaczep-pytanie: pong 1 od zaczep-odpowiedz' || fail "odpowiedź wtyczki nie wróciła"
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f))
for p in ("zaczep-odpowiedz", "zaczep-pytanie"): d["plugins"][p]["enabled"]=False
json.dump(d, open(f,"w"))' "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczki API 3 – źródła powiadomień (przykład Hejka-IM-SDK examples/nowosci): wpisy wtyczki w widoku
# „Powiadomienia”, „Odśwież wpisy wtyczek”, klik otwiera stronę wpisu (przeglądarka podmieniona).
sc_wtyczki_nowosci() {
echo "Wtyczki API 3: źródło powiadomień"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/nowosci" "$out/nowosci.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "wtyczka nowosci: $1"; }
kill "$pid"
wait "$pid" 2>/dev/null || true
start_with_fake_browser "$out/nowosci.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 3
logged 'uruchomiona' || fail "wtyczka „Nowości” nie uruchomiła się"
logged 'wpis 2: dodany' || fail "wpis źródła wtyczki nie dodany"
wait_window "Hejka IM"
click 117 43                     # widok „Powiadomienia”
sleep 1
shot 83a-nowosci-widok
$X rclick $((WX + 150)) $((WY + 125))   # menu wiersza
sleep 0.5
shot 83b-nowosci-menu
click 155 263                    # „Odśwież wpisy wtyczek” – zdarzenie news-fetch
sleep 2
logged 'wpis 3: dodany' || fail "news-fetch nie dotarł do wtyczki"
click 150 125                    # najnowszy wpis – strona w przeglądarce
sleep 2
grep -q 'https://hejka.example/nowosci/3' "$out/xdg-open.log" 2>/dev/null || fail "wpis wtyczki nie otworzył strony"
shot 83c-nowosci-po-odswiezeniu
kill "$pid"
wait "$pid" 2>/dev/null || true
grep -q 'Wpis numer 2' "$HEJKA_DATA_DIR/events.json" || fail "wpisy wtyczki nie zapisane w events.json"
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["nowosci"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Forma doręczenia plików wtyczki (od 0.9.10): wtyczka „Gofile” (repozytorium ../Hejka-IM-Gofile albo
# HEJKA_GOFILE) wysyła plik przez program na serwer testowy (HEJKA_TEST_PLUGIN_HTTP – zamiast gofile.io),
# rozmówca dostaje odnośnik. Bez repozytorium wtyczki scenariusz jest pomijany.
sc_wtyczki_pliki() {
echo "Wtyczki API 3: forma doręczenia plików"
gofile="${HEJKA_GOFILE:-$root/../Hejka-IM-Gofile}"
if [ ! -f "$gofile/gofile/addon.json" ]; then
    echo "Uwaga: brak $gofile – scenariusz „wtyczki-pliki” pominięty" >&2
    return 0
fi
python3 -I "$root/tools/pack-addon.py" "$gofile/gofile" "$out/gofile.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
logged() { tail -n "+$from" "$out/app.log" | grep -q "$1"; }
# Serwer testowy usługi: przyjmuje formularz z plikiem, zapisuje, co dostał, i odpowiada jak gofile.io.
up_port="$(free_port)"
rm -f "$out/gofile-zadanie.txt"
python3 -I - "$up_port" "$out/gofile-zadanie.txt" <<'PY' &
import http.server, json, sys
port, log = int(sys.argv[1]), sys.argv[2]
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        with open(log, "a") as f:
            f.write(f"{self.command} {self.path} {self.headers.get('Host')} {self.headers.get('Content-Type')} token={self.headers.get('Authorization')}\n")
            f.write(f"plik={b'filename=\"a.png\"' in body} png={b'\x89PNG' in body} dlugosc={len(body)}\n")
        # Nowe konto gościa (`http-request` wtyczki od 0.9.28) i wysłany plik.
        uuid = "00000000-0000-4000-8000-00000000000"
        data = {"id": uuid + "1", "rootFolder": uuid + "2", "tier": "guest", "token": "token-testowy"} if self.path == "/accounts" \
            else {"id": uuid + "3", "parentFolder": uuid + "4", "downloadPage": "https://gofile.io/d/Test123", "code": "Test123"}
        self.reply(data)
    def reply(self, data):
        out = json.dumps({"status": "ok", "data": data}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)
    def do_GET(self):
        self.reply({"id": "00000000-0000-4000-8000-000000000001", "tier": "guest", "statsCurrent": {"storage": 1234567, "fileCount": 1, "folderCount": 2}})
    def do_PUT(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        with open(log, "a") as f:
            f.write(f"{self.command} {self.path} {body.decode('utf-8', 'replace')}\n")
        self.reply({})
    def log_message(self, *a):
        pass
http.server.HTTPServer(("127.0.0.1", port), H).serve_forever()
PY
up_pid=$!
kill "$pid"
wait "$pid" 2>/dev/null || true
fake_home="$out/dom"
mkdir -p "$fake_home/.config/glib-2.0/settings"
[ -f "$fake_home/a.png" ] || convert -size 320x200 gradient:'#f0a030'-'#6040c0' "$fake_home/a.png"
cat >"$fake_home/.config/glib-2.0/settings/keyfile" <<'INI'
[org/gtk/settings/file-chooser]
startup-mode='cwd'
window-size=(750, 545)
INI
real_home="$HOME"
cd "$fake_home"
export HOME="$fake_home" GSETTINGS_BACKEND=keyfile HEJKA_TEST_PLUGIN_HTTP="127.0.0.1:$up_port"
start_app "$out/gofile.hjk"
export HOME="$real_home"
unset GSETTINGS_BACKEND
cd "$root"
wait_window "Instalator dodatków"
shot 84a-gofile-instalator
click 160 120
$X key Return
sleep 3
grep -q '"files.upload"' "$HEJKA_DATA_DIR/plugins.json" || fail "wtyczka „Gofile” nie zainstalowana z uprawnieniem files.upload"
wait_window "Hejka IM"
click 150 300                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
click 72 303                     # „Wyślij plik”
pick_first_file
wait_window "Forma doręczenia"
shot 84b-gofile-forma-doreczenia
click 52 357                     # „Gofile” – forma wtyczki (drugi wiersz paska)
sleep 4
grep -q 'POST /uploadfile upload.gofile.io multipart/form-data' "$out/gofile-zadanie.txt" 2>/dev/null \
    || fail "program nie wysłał pliku formularzem na serwer wtyczki"
grep -q 'POST /accounts api.gofile.io application/json' "$out/gofile-zadanie.txt" || fail "wtyczka nie założyła konta gościa (http-request)"
grep -q 'POST /uploadfile .*token=Bearer token-testowy' "$out/gofile-zadanie.txt" || fail "plik wysłany bez tokenu konta gościa"
grep -q 'plik=True png=True' "$out/gofile-zadanie.txt" || fail "formularz bez pliku a.png"
logged 'wtyczka gofile: wysłano a.png' || fail "wtyczka nie dostała odpowiedzi serwera"
locate "ola@hejka.test"
shot 84c-gofile-odnosnik-wyslany
grep -rq 'https://gofile.io/d/Test123' "$HEJKA_DATA_DIR/archive" 2>/dev/null || fail "wiadomość z odnośnikiem nie zapisana w archiwum"
# Trzy okna wtyczki: lista plików, folder (hasło) i konto gościa.
kill "$pid"                      # lista i konto gościa zostają po uruchomieniu od nowa
wait "$pid" 2>/dev/null || true
start_app
sleep 1
click 30 12
sleep 0.5
click 100 177                    # „Pliki na Gofile…” – polecenie wtyczki w menu Program
wait_window "Pliki na Gofile"
sleep 1
shot 84d-gofile-lista
click 60 150                     # plik na liście – szczegóły obok
sleep 1
shot 84e-gofile-szczegoly
click 172 197                    # „Konto Gofile…”
wait_window "Konto Gofile"
sleep 1
shot 84f-gofile-konto
$X key Escape
sleep 0.5
wait_window "Pliki na Gofile"
click 625 226                    # „Hasło i wygaśnięcie…”
wait_window "Folder na Gofile"
sleep 0.5
shot 84g-gofile-folder
click 240 "${FOLDER_Y:-190}"     # „Nowe hasło”
$X type "sekret123"
$X key Tab
$X key Tab
$X key Return                    # „Zastosuj”
sleep 1.5
shot 84h-gofile-folder-zapisany
kill "$up_pid" 2>/dev/null || true
unset HEJKA_TEST_PLUGIN_HTTP
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); d["plugins"]["gofile"]["enabled"]=False; json.dump(d, open(f,"w"))' \
    "$HEJKA_DATA_DIR/plugins.json"
start_app
}

# Wtyczka protokołowa API 3 („Przekaźnik”, crates/hejka-net-demo) z serwerem testowym tools/relay-peer.py
sc_siec_wtyczki() {
echo "Wtyczka protokołowa API 3: okno wtyczki"
wasm_dir="$root/target/wasm-test"
nice -n 19 cargo build -q -p hejka-net-demo --release --target wasm32-unknown-unknown --target-dir "$wasm_dir" \
    || fail "budowa hejka-net-demo do WASM (rustup target add wasm32-unknown-unknown)"
mkdir -p "$out/przekaznik"
cp "$wasm_dir/wasm32-unknown-unknown/release/hejka_net_demo.wasm" "$out/przekaznik/relay.wasm"
cat >"$out/przekaznik/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "przekaznik", "name": "Przekaźnik", "version": "1.0",
 "group_calls": {"max": 4},
 "plugin": {"api": 3, "module": "relay.wasm",
  "protocol": {"name": "Przekaźnik", "domain": "demo", "login": {"label": "Login", "digits": false, "max": 32},
   "limits": {"message": 20, "description": 30}, "features": ["formatting", "rooms", "room-list", "images", "files", "vcard", "typing", "blocking", "calls", "reactions", "channels", "history", "subject"],
   "conversation": ["spaces", "threads", "voice", "mentions", "mute"],
   "uri": "demo", "copy": "login"},
  "commands": [{"id": "przypnij", "label": "Przypnij wiadomość", "place": "message", "icon": "favorite"}]}}
JSON
python3 -I "$root/tools/pack-addon.py" "$out/przekaznik" "$out/przekaznik.hjk" >/dev/null
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/zaczep-odpowiedz" "$out/zaczep-odpowiedz.hjk" >/dev/null
from=$(($(wc -l <"$out/app.log" 2>/dev/null || echo 0) + 1))
# Wolny port – stały bywa zajęty przez inny program użytkownika.
relay_port="$(free_port)"
rm -f "$out/relay.log"
python3 -I "$root/tools/relay-peer.py" "$relay_port" "$out/relay.log" 2>"$out/relay-peer.err" &
relay_pid=$!
kill "$pid"
wait "$pid" 2>/dev/null || true
# Reakcje włączone – menu wiersza konferencji sieci (zrzut 85d6).
python3 -I -c 'import json,sys; f=sys.argv[1]; s=json.load(open(f)); s.setdefault("chat", {})["reactions"]=True; json.dump(s, open(f,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app "$out/przekaznik.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return                    # „Zainstaluj”
sleep 1
[ -f "$HEJKA_DATA_DIR/addons/plugins/przekaznik/relay.wasm" ] || fail "wtyczka „Przekaźnik” nie zainstalowana"
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/zaczep-odpowiedz.hjk"   # wtyczka JS z zaczepem „przyklad/ping”
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 2
kill "$pid"
wait "$pid" 2>/dev/null || true
cp "$HEJKA_DATA_DIR/accounts.json" "$out/accounts-przed-siecia.json"
cp "$HEJKA_DATA_DIR/secrets.json" "$out/secrets-przed-siecia.json"
python3 -I -c 'import json,sys
a,s,port=sys.argv[1],sys.argv[2],int(sys.argv[3])
d=json.load(open(a)); d["accounts"].append({"id": 99, "jid": "ja@demo", "host": "127.0.0.1", "port": port, "auto_connect": True, "protocol": "przekaznik"}); json.dump(d,open(a,"w"))
d=json.load(open(s)); d.setdefault("passwords",{})["99"]="tajne"; json.dump(d,open(s,"w"))' \
    "$HEJKA_DATA_DIR/accounts.json" "$HEJKA_DATA_DIR/secrets.json" "$relay_port"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
# Własny katalog domowy – odebrany plik nie trafi do Pobranych użytkownika.
mkdir -p "$out/dom-siec"
HEJKA_TEST_CALL_AUDIO=1 HOME="$out/dom-siec" start_app   # rozmowa grupowa z obrazem i dźwiękiem próbnym
wait_window "Aktywne sesje"
grep -q '"event": "connect"' "$out/relay.log" || fail "wtyczka nie połączyła się z serwerem testowym"
shot 84a-okno-wtyczki
click 230 246                    # pole „Kod z obrazka”
$X type "abc123"
$X key Return                    # „OK” – odpowiedź do wtyczki
sleep 1
reply="$(grep '"event": "dialog-reply"' "$out/relay.log" || true)"
echo "$reply" | grep -q '"kod": "abc123"' || fail "odpowiedź okna nie dotarła do wtyczki"
echo "$reply" | grep -q '"button": "ok"' || fail "odpowiedź okna bez przycisku „OK”"
locate "Aktywne sesje" && fail "okno wtyczki nie zamknęło się po odpowiedzi"
sleep 2
tail -n "+$from" "$out/app.log" | grep -q 'wtyczka zaczep-odpowiedz: ping 7 od przekaznik' \
    || fail "zaczep wtyczki sieci nie dotarł do wtyczki JS"
grep '"event": "hook"' "$out/relay.log" | grep -q '"from": "zaczep-odpowiedz"' \
    || fail "odpowiedź wtyczki JS nie dotarła do wtyczki sieci"
wait_window "Hejka IM"
shot 84b-lista-z-siecia-wtyczki
$X rclick $((WX + 60)) $((WY + 178))   # menu kontaktu sieci wtyczki
sleep 0.5
shot 84c-menu-kontaktu-sieci
click 115 293                    # „Wizytówka” – vcard-get do wtyczki, odpowiedź „vcard” (pod rozmowami – funkcja `calls`)
wait_window "Wizytówka"
grep -q '"event": "vcard-get"' "$out/relay.log" || fail "prośba o wizytówkę nie dotarła do wtyczki sieci"
shot 84d-wizytowka-sieci
$X key Escape
sleep 1
wait_window "Hejka IM"
$X rclick $((WX + 60)) $((WY + 178))   # menu kontaktu: „Konferencja Przekaźnik…” (API 3, rooms)
sleep 0.5
click 115 317
wait_window "Konferencja Przekaźnik"     # tytuł konferencji sieci z wtyczki (uczestnicy)
grep -q '"event": "room-create"' "$out/relay.log" || fail "prośba o konferencję nie dotarła do wtyczki sieci"
grep '"event": "room-create"' "$out/relay.log" | grep -q '"bot@demo"' \
    && fail "uczestnik konferencji z domeną zamiast loginu"
$X type "Czesc w konferencji"
$X key Return
sleep 1
grep '"event": "room-send"' "$out/relay.log" | grep -q '"body": "Czesc w konferencji"' \
    || fail "wiadomość do konferencji nie dotarła do wtyczki sieci"
shot 84f-konferencja-sieci
$X key ctrl+w                    # zamknięcie karty – wyjście z konferencji
sleep 1
grep -q '"event": "room-leave"' "$out/relay.log" || fail "wyjście z konferencji nie dotarło do wtyczki sieci"
wait_window "Hejka IM"
click 117 43                     # widok „Powiadomienia”: konferencja z nazwą sieci, nie numer
sleep 1
shot 84f2-konferencja-w-powiadomieniach
click 68 43                      # widok „Czaty”: pokoje sieci dodatku (API 3 room-list)
sleep 1
shot 85a-czaty-zrodla
click 190 85                    # „Pokoje rozmów na:” – ostatnia pozycja: sieć dodatku
sleep 0.5
$X key End
$X key Return
sleep 2
grep '"event": "room-list"' "$out/relay.log" | grep -q '"folder": null' || fail "lista pokoi nie dotarła do wtyczki sieci"
shot 85b-czaty-foldery-sieci
click 150 118                    # folder „Serwer testowy”
$X key Return                    # wejście do folderu
sleep 2
grep '"event": "room-list"' "$out/relay.log" | grep -q '"folder": "srv1"' || fail "folder listy pokoi nie dotarł do wtyczki"
shot 85c-czaty-kanaly-folderu
click 150 194                    # „#pomoc” – wejście z listy bez okna dołączania
$X key Return
wait_window "Konferencja Przekaźnik: #c2 – Serwer testowy"
grep '"event": "room-join"' "$out/relay.log" | grep -q '"room": "c2"' || fail "wejście do pokoju z listy nie dotarło do wtyczki"
sleep 1
shot 85d-kanal-z-listy
# Drzewo kanałów (API 3 „channels”, etap 12c C): kolumna obok rozmowy – przestrzenie, kategorie, plakietki,
# wątek i kanał głosowy; „☰” chowa kolumnę.
locate "Konferencja Przekaźnik: #c2 – Serwer testowy"
$X resize "$WID" 760 460
sleep 1
shot 85d2-kanal-drzewo
# Wiele serwerów (relay-peer.py: 30 przestrzeni): szyna przewija się kółkiem, nie wychodzi poza okno.
$X wheel $((WX + 22)) $((WY + 250)) 40
sleep 0.5
shot 85d2b-kanal-szyna-przewinieta
$X wheel $((WX + 22)) $((WY + 250)) -40
sleep 0.3
# Starsze wiadomości z serwera sieci (API 3 „history”, od 0.9.6): kółko w górę na początku rozmowy – pasek
# „Wczytywanie…”, potem strona nad wierszami bez przesunięcia widoku; druga strona – początek rozmowy.
grep '"event": "history-request"' "$out/relay.log" | grep -q '"before": {' && fail "history-request o starsze bez przewinięcia"
$X wheel $((WX + 450)) $((WY + 200)) -1
sleep 0.5
shot 85d3-kanal-historia-wczytywanie
sleep 2
shot 85d4-kanal-historia
$X wheel $((WX + 450)) $((WY + 200)) -40
sleep 3
$X wheel $((WX + 450)) $((WY + 200)) -40
sleep 1
shot 85d5-kanal-poczatek
[ "$(grep '"event": "history-request"' "$out/relay.log" | grep '"room": "c2"' | grep -c '"before": {')" = 2 ] \
    || fail "history-request: dwie starsze strony kanału, nie więcej"
# Menu konferencji sieci z funkcją `subject` (od 0.9.6): „Zmień temat…”.
click 676 19                     # „Pokój ▾”
shot 85d7-kanal-menu-pokoju
$X key Escape
sleep 0.3
# Menu wiersza w konferencji sieci (API 3, od 0.9.6): polecenie wtyczki „Przypnij wiadomość” (miejsce
# `message`); wiersze historii z identyfikatorem – z rzędem reakcji (od 0.9.15).
$X rclick $((WX + 450)) $((WY + 200))
sleep 0.5
shot 85d6-kanal-menu-wiersza
click 540 309                    # „Przypnij wiadomość” – zdarzenie `command` z pokojem i wiadomością
sleep 1
grep '"event": "command"' "$out/relay.log" | grep '"room": "c2"' | grep -q '"message": "h' \
    || fail "polecenie z menu wiadomości bez pokoju albo identyfikatora wiadomości"
# Własne emoji sieci (API 3, od 0.9.23): obrazki w treści własnej (`:kot:`) i odebranej, w reakcjach i w oknie
# wyboru; obrazek przychodzi na prośbę `emoji-get`.
click 450 415                    # pole pisania
$X type "Mam :kot:"
$X key Return
sleep 2
grep '"event": "emoji-get"' "$out/relay.log" | grep -q '"id": "e1"' || fail "program nie poprosił o obrazek emoji"
[ -f "$HEJKA_DATA_DIR/emoji/przekaznik/e1" ] || fail "obrazek emoji nie zapisany"
shot 85d8-kanal-emoji
click 20 431                     # „☺” – okno emotek: zakładki zestawów sieci za zestawami programu
sleep 1
shot 85d9-emotki-zestawy
click 210 172                    # „Serwer testowy”
sleep 1.5
shot 85d9b-emotki-sieci
$X key Escape
# Naklejki: zakładka w oknie emotek, wysłanie kliknięciem, odebrane (Lottie i obrazek), plik na prośbę `sticker-get`.
click 20 431
sleep 0.7
click 89 152                     # „Naklejki”
sleep 1.5
shot 85d9d-naklejki-wybor
click 45 255                     # pierwsza naklejka zestawu ulubionych
sleep 2.5
grep '"event": "room-send"' "$out/relay.log" | grep -q '"sticker": "s1"' || fail "naklejka nie wysłana"
[ -f "$HEJKA_DATA_DIR/naklejki/przekaznik/s1" ] || fail "plik naklejki nie zapisany"
grep '"event": "sticker-get"' "$out/relay.log" | grep -q '"id": "s2"' || fail "program nie poprosił o animację"
shot 85d9e-naklejki-rozmowa
# GIF-y: trzecia zakładka – popularne z podglądami; kliknięcie wysyła adres.
click 20 431
sleep 0.7
click 142 152                    # „GIF-y”
sleep 1.5
shot 85d9f-gify-wybor
click 60 270                     # pierwszy GIF
sleep 1.5
grep '"event": "room-send"' "$out/relay.log" | grep -q 'https://gify.pl/1' || fail "GIF nie wysłany"
shot 85d9g-gify-rozmowa
click 616 19                     # „Archiwum” – emoji sieci jako obrazki także w archiwum
wait_window "Archiwum"
sleep 1.5
shot 85d9c-archiwum-emoji
$X key Escape
locate "Konferencja Przekaźnik: #c2 – Serwer testowy"
$X raise "$WID"
sleep 1
click 450 385                    # pole pisania (fokus)
# Od 0.9.26: ankieta w rozmowie, powód przy niewysłanej wiadomości, „Ola pisze…”, własny stan pisania.
$X type "Ankieta"
$X key Return
sleep 1.5
grep '"event": "chat-state"' "$out/relay.log" | grep -q '"room": "c2"' || fail "stan pisania w konferencji nie dotarł do wtyczki"
shot 85d9d-ankieta
click 410 192                    # głos „Dziś” – cały zestaw odpowiedzi wraca do wtyczki
sleep 0.5
grep '"event": "poll-vote"' "$out/relay.log" | grep -q '"answers": \[1\]' || fail "głos w ankiecie nie dotarł do wtyczki"
# Od 0.9.27: nazwa konferencji w treści jest odnośnikiem – klik otwiera „#gry” i wskazaną wiadomość.
click 450 385                    # pole pisania (fokus)
$X type "Kanaly"
$X key Return
sleep 1.5
shot 85d9e-odnosnik-do-konferencji
click 362 296                    # „#gry” w treści
wait_window "Konferencja Przekaźnik: #c3 – Serwer testowy"
grep '"event": "room-join"' "$out/relay.log" | grep -q '"room": "c3"' || fail "klik nazwy konferencji nie dotarł do wtyczki"
sleep 1
shot 85d9f-konferencja-z-odnosnika
$X key ctrl+w                    # z powrotem w „#pomoc”
wait_window "Konferencja Przekaźnik: #c2 – Serwer testowy"
# Od 0.9.29: rozmowa grupowa – dzwonek, odmowa, pasek z „Dołącz”, kłódka i wzmianka, okno z dwoma łączami.
click 450 385                    # pole pisania (fokus)
$X type "Grupa"
$X key Return
wait_window "Przychodząca rozmowa"
sleep 0.5
shot 85d9h-rozmowa-grupowa-dzwoni
locate "Przychodząca rozmowa"
click 85 318                     # „Odrzuć”
wait_gone "Przychodząca rozmowa" || fail "okienko zaproszenia do rozmowy grupowej zostało po odmowie"
grep -q '"event": "call-hangup"' "$out/relay.log" && fail "odmowa rozmowy grupowej wysłała koniec łącza"
wait_window "Konferencja Przekaźnik: #c2 – Serwer testowy"
$X raise "$WID"
sleep 0.5
shot 85d9i-pokoj-rozmowa-klodka-wzmianka
click 717 78                     # „Dołącz”
wait_window "Rozmowa grupowa"
grep -q '"event": "group-call-join"' "$out/relay.log" || fail "wejście do rozmowy grupowej nie dotarło do wtyczki"
sleep 6
shot 85d9j-rozmowa-grupowa
$X resize "$WID" 340 480
sleep 1
shot 85d9k-rozmowa-grupowa-waska
click 170 440                    # „Rozłącz się”
sleep 1
grep -q '"event": "group-call-leave"' "$out/relay.log" || fail "wyjście z rozmowy grupowej nie dotarło do wtyczki"
shot 85d9l-rozmowa-grupowa-koniec
click 170 440                    # „Zamknij” (to samo miejsce; bez menedżera okien klawiatura zostaje w oknie rozmów)
wait_gone "Rozmowa grupowa" || fail "okno rozmowy grupowej nie zamknęło się"
wait_window "Konferencja Przekaźnik: #c2 – Serwer testowy"
$X raise "$WID"
sleep 0.5
$X move $((WX + 300)) $((WY + 150))   # wskaźnik w oknie także po zmniejszeniu – fokus zostaje
$X resize "$WID" 460 336
sleep 0.5
$X key ctrl+w
sleep 1
wait_window "Hejka IM"
sleep 1                          # drzewo przyszło – „Czaty” pokazują przestrzenie jako grupy (etap 12c B)
shot 85e-czaty-drzewo-kanalow
click 20 43                      # z powrotem Kontakty
click 150 300                    # lista (fokus)
$X type "bot"
sleep 0.5
$X key Return
wait_window "Bot sieci"
$X type "Ta wiadomosc jest dluzsza niz limit sieci"
$X key Return                    # protocol.limits.message = 20 – nie wysłana, tekst zostaje
sleep 1
grep -q '"event": "send-message"' "$out/relay.log" && fail "wiadomość ponad limit sieci została wysłana"
shot 84e-limit-wiadomosci
$X key ctrl+a
$X type "Krotka"
$X key Return
sleep 1
grep -q '"body": "Krotka"' "$out/relay.log" || fail "wiadomość w limicie sieci nie została wysłana"
sleep 1
[ -n "$(ls "$HEJKA_DATA_DIR/obrazki/"*.png 2>/dev/null)" ] || fail "obrazek z wiadomości sieci nie zapisany"
shot 84g-obrazek-sieci
wait_window "Przyjęcie plików"    # pytanie o plik od kontaktu sieci (API 3, files) – okienko w rogu ekranu
shot 84h-plik-sieci-pytanie
click 310 240                    # „Przyjmij”
sleep 2
grep -q '"event": "file-accept"' "$out/relay.log" || fail "zgoda na plik nie dotarła do wtyczki sieci"
received="$(find "$out/dom-siec" "$HEJKA_DATA_DIR" -name 'notatka.txt' 2>/dev/null | head -1)"
[ -n "$received" ] || fail "plik od kontaktu sieci nie zapisany"
grep -q 'Notatka z sieci' "$received" || fail "zła zawartość pliku od kontaktu sieci"
wait_window "Przyjęcie plików"    # drugie pytanie: nagranie „glos.wav”
click 310 240                    # „Przyjmij”
sleep 2
[ -n "$(ls "$HEJKA_DATA_DIR/media/"*.wav 2>/dev/null)" ] || fail "nagranie od kontaktu sieci bez kopii dla rozmowy"
locate "Bot sieci"
sleep 1
shot 84h2-nagranie-w-rozmowie
locate "Bot sieci"
click 200 240                    # pole pisania – fokus z powrotem w oknie rozmowy
$X key ctrl+w
sleep 1
kill "$pid"
wait "$pid" 2>/dev/null || true
kill "$relay_pid" 2>/dev/null || true
relay_pid=""
python3 -I -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f))
for p in ("zaczep-odpowiedz", "przekaznik"): d["plugins"][p]["enabled"]=False
json.dump(d, open(f,"w"))' "$HEJKA_DATA_DIR/plugins.json"
mv "$out/accounts-przed-siecia.json" "$HEJKA_DATA_DIR/accounts.json"
mv "$out/secrets-przed-siecia.json" "$HEJKA_DATA_DIR/secrets.json"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
start_app
}

# Stany rozmów wspólne z siecią wtyczki (API 3 `chat_state`, `command_roles`, `expires`, od 0.9.34): konto „stany”
# serwera testowego tools/relay-peer.py.
sc_stany_rozmow() {
echo "Stany rozmów wspólne z siecią wtyczki"
wasm_dir="$root/target/wasm-test"
nice -n 19 cargo build -q -p hejka-net-demo --release --target wasm32-unknown-unknown --target-dir "$wasm_dir" \
    || fail "budowa hejka-net-demo do WASM (rustup target add wasm32-unknown-unknown)"
mkdir -p "$out/stany-rozmow"
cp "$wasm_dir/wasm32-unknown-unknown/release/hejka_net_demo.wasm" "$out/stany-rozmow/relay.wasm"
cat >"$out/stany-rozmow/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "przekaznik", "name": "Przekaźnik", "version": "1.0",
 "chat_state": ["hide", "mute", "pin", "archive"],
 "command_roles": {"wyrzuc": ["owner", "admin"], "ustawienia": ["owner", "admin"]},
 "plugin": {"api": 3, "module": "relay.wasm",
  "protocol": {"name": "Przekaźnik", "domain": "demo", "login": {"label": "Login", "digits": false, "max": 32},
   "features": ["rooms", "files"]},
  "commands": [{"id": "wyrzuc", "label": "Usuń z grupy", "place": "participant"},
               {"id": "ustawienia", "label": "Ustawienia grupy", "place": "chat"}]}}
JSON
python3 -I "$root/tools/pack-addon.py" "$out/stany-rozmow" "$out/stany-rozmow.hjk" >/dev/null
relay_port="$(free_port)"
rm -f "$out/relay.log"
python3 -I "$root/tools/relay-peer.py" "$relay_port" "$out/relay.log" 2>"$out/relay-peer.err" &
relay_pid=$!
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/stany-rozmow.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return                    # „Zainstaluj”
sleep 1
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys
a,s,port=sys.argv[1],sys.argv[2],int(sys.argv[3])
d=json.load(open(a)); d["accounts"]=[{"id": 99, "jid": "stany@demo", "host": "127.0.0.1", "port": port, "auto_connect": True, "protocol": "przekaznik"}]; json.dump(d,open(a,"w"))
d=json.load(open(s)); d.setdefault("passwords",{})["99"]="tajne"; json.dump(d,open(s,"w"))' \
    "$HEJKA_DATA_DIR/accounts.json" "$HEJKA_DATA_DIR/secrets.json" "$relay_port"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
mkdir -p "$out/dom-stany"
HOME="$out/dom-stany" start_app
sleep 3
wait_window "Hejka IM"
# Zdarzenie w dzienniku wtyczki (kolejność pól jak w json.dumps(sort_keys)).
net_event() {
    tries=0
    until grep -qF "$1" "$out/relay.log"; do
        tries=$((tries + 1))
        [ "$tries" -lt 20 ] || fail "wtyczka nie dostała: $1"
        sleep 0.5
    done
}
locate "Ola - ola"               # okno rozmowy otwarte po wiadomości
click 60 107
$X rclick $((WX + 60)) $((WY + 107))
sleep 0.7
shot 87a-usun-u-mnie-menu
click 130 123                    # „Usuń u mnie…”
sleep 0.5
$X key Return                    # „Tak”
net_event '"data": {"id": "o-1", "sent": false, "to": "ola"}, "event": "message-hide"'
sleep 0.5
click 200 260
$X type "Znikaj"
$X key Return
sleep 2
shot 87b-znikajaca
grep -rqF "Zniknę za chwilę" "$HEJKA_DATA_DIR" --include='*' || fail "znikającej wiadomości nie ma w archiwum"
sleep 9
shot 87c-znikajaca-po-terminie
! grep -rqF "Zniknę za chwilę" "$HEJKA_DATA_DIR" || fail "wiadomość po terminie została w danych"
click 60 212                     # zakładka grupy „Rodzina”
sleep 1
$X rclick $((WX + 335)) $((WY + 120))
sleep 0.7
shot 87d-grupa-administrator     # „Usuń z grupy” i „Ustawienia grupy”
$X key Escape
click 437 20                     # menu „⋯”
click 290 94                     # „Wycisz”
click 170 141                    # „Na stałe”
net_event '"data": {"room": "g1", "until": -1}, "event": "chat-mute"'
click 200 260
$X type "Rola"
$X key Return
sleep 1
$X rclick $((WX + 335)) $((WY + 120))
sleep 0.7
shot 87e-grupa-uczestnik         # bez poleceń administratora
$X key Escape
click 200 260
$X type "Plik"
$X key Return
wait_window "Przyjęcie plik"
shot 87f-plik-w-grupie           # „Ola (Rodzina) chce wysłać ci plik”
locate "Konferencja"
$X key Escape
for _ in 1 2 3; do $X key ctrl+w; sleep 0.3; done
wait_window "Hejka IM"
click 123 43                     # „Powiadomienia”: Adam ukryty przez sieć
sleep 1
shot 87g-powiadomienia-ukryte
grep -q '"archived": true' "$HEJKA_DATA_DIR/chat-state.json" || fail "ukrycie rozmowy nie zapisane"
}

sc_historia_z_dysku() {
echo "Historia kanału z dysku przed odpowiedzią serwera"
wasm_dir="$root/target/wasm-test"
nice -n 19 cargo build -q -p hejka-net-demo --release --target wasm32-unknown-unknown --target-dir "$wasm_dir" \
    || fail "budowa hejka-net-demo do WASM (rustup target add wasm32-unknown-unknown)"
mkdir -p "$out/historia-z-dysku"
cp "$wasm_dir/wasm32-unknown-unknown/release/hejka_net_demo.wasm" "$out/historia-z-dysku/relay.wasm"
cat >"$out/historia-z-dysku/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "przekaznik", "name": "Przekaźnik", "version": "1.0",
 "plugin": {"api": 3, "module": "relay.wasm",
  "protocol": {"name": "Przekaźnik", "domain": "demo", "login": {"label": "Login", "digits": false, "max": 32},
   "features": ["rooms", "history"]}}}
JSON
python3 -I "$root/tools/pack-addon.py" "$out/historia-z-dysku" "$out/historia-z-dysku.hjk" >/dev/null
relay_port="$(free_port)"
rm -f "$out/relay.log"
python3 -I "$root/tools/relay-peer.py" "$relay_port" "$out/relay.log" 2>"$out/relay-peer.err" &
relay_pid=$!
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/historia-z-dysku.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return                    # „Zainstaluj”
sleep 1
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys
a,s,port=sys.argv[1],sys.argv[2],int(sys.argv[3])
d=json.load(open(a)); d["accounts"]=[{"id": 99, "jid": "historia@demo", "host": "127.0.0.1", "port": port, "auto_connect": True, "protocol": "przekaznik"}]; json.dump(d,open(a,"w"))
d=json.load(open(s)); d.setdefault("passwords",{})["99"]="tajne"; json.dump(d,open(s,"w"))' \
    "$HEJKA_DATA_DIR/accounts.json" "$HEJKA_DATA_DIR/secrets.json" "$relay_port"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
mkdir -p "$out/dom-historia"
open_channel() {
    wait_window "Ola - ola"      # wiadomość otwiera okno rozmów; kanał ma w nim zakładkę
    click 40 212
    $X move $((WX + 200)) $((WY + 260))
}
HOME="$out/dom-historia" start_app
open_channel
shot 88a-kanal-pierwszy-raz       # pusty kanał: „Wczytywanie…”
sleep 7
shot 88b-kanal-z-serwera
grep -rqF "Wiadomość 5 z serwera" "$HEJKA_DATA_DIR/archive" || fail "strony z serwera nie ma w archiwum"
kill "$pid"
wait "$pid" 2>/dev/null || true
HOME="$out/dom-historia" start_app
open_channel
shot 88c-kanal-z-dysku            # wiersze od razu, serwer jeszcze nie odpowiedział
sleep 7
shot 88d-kanal-uzupelniony        # „Wiadomość 4 poprawiona” i „Wiadomość 6”
[ "$(grep -roF "Wiadomość 5 z serwera" "$HEJKA_DATA_DIR/archive" | wc -l)" = 1 ] || fail "powtórzenie w archiwum"
grep -rqF "Wiadomość 4 poprawiona" "$HEJKA_DATA_DIR/archive" || fail "poprawki nie ma w archiwum"
}

# Multimedia w rozmowie (od 0.9.34): odebrane filmy (MP4 z dźwiękiem, bez dźwięku – jak GIF, WebM), nagranie, odnośniki do
# obrazka i filmu w tekście, sam odnośnik do filmu, uszkodzony film i zdjęcie prosto z kamery (obraz próbny).
sc_multimedia() {
echo "Multimedia w rozmowie"
kill "$pid"
wait "$pid" 2>/dev/null || true
media_dir="$out/multimedia"
mkdir -p "$media_dir" "$HEJKA_DATA_DIR/media" "$HEJKA_DATA_DIR/archive/1"
ff() { ffmpeg -nostdin -loglevel error -y "$@" || fail "ffmpeg: plik próbny"; }
ff -f lavfi -i testsrc=size=640x360:rate=25:duration=6 -f lavfi -i sine=frequency=440:duration=6 \
    -c:v libx264 -pix_fmt yuv420p -c:a aac "$media_dir/film.mp4"
ff -f lavfi -i testsrc2=size=320x240:rate=15:duration=2 -c:v libx264 -pix_fmt yuv420p "$media_dir/gif.mp4"
ff -f lavfi -i smptebars=size=320x240:rate=15:duration=3 -f lavfi -i sine=duration=3 -c:v libvpx -c:a libopus "$media_dir/film.webm"
ff -f lavfi -i sine=frequency=300:duration=3 -c:a libopus "$media_dir/glos.ogg"
convert -size 320x200 gradient:'#f0a030'-'#6040c0' "$media_dir/obraz.png"
head -c 20000 "$media_dir/film.mp4" >"$media_dir/zepsuty.mp4"
media_port="$(free_port)"
python3 -I -m http.server "$media_port" --bind 127.0.0.1 --directory "$media_dir" 2>"$out/multimedia-http.log" >/dev/null &
media_http=$!
python3 -I - "$HEJKA_DATA_DIR" "$media_dir" "$media_port" <<'PY'
import hashlib, json, shutil, sys, time
d, src, port = sys.argv[1:]
now, http = int(time.time()), f"http://127.0.0.1:{port}"
def mark(name, ext):
    h = hashlib.sha1(open(f"{src}/{name}", "rb").read()).hexdigest()
    shutil.copy(f"{src}/{name}", f"{d}/media/{h}.{ext}")
    return f"{{media:{h}.{ext}}}"
rows = [(True, mark("film.mp4", "mp4")), (False, mark("film.webm", "mkv")), (True, mark("gif.mp4", "mp4")),
        (True, mark("glos.ogg", "ogg")),
        (True, f"Zobacz ({http}/obraz.png), a tu film: {http}/film.mp4."),
        (True, f"{http}/zepsuty.mp4")]
with open(f"{d}/archive/1/ola@hejka.test.jsonl", "a") as f:
    for i, (inc, body) in enumerate(rows, 5000):
        f.write(json.dumps({"id": i, "time": now - 7000 + 600 * (i - 5000), "incoming": inc, "body": body}, ensure_ascii=False) + "\n")
PY
start_app
sleep 2
wait_window "Hejka IM"
click 150 300
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
$X resize "$WID" 560 760
sleep 3
shot 88e-multimedia-dol           # odnośniki w tekście, nagranie, GIF
grep -q 'GET /obraz.png' "$out/multimedia-http.log" || fail "obrazek z tekstu wiadomości nie pobrany"
grep -q 'GET /film.mp4' "$out/multimedia-http.log" && fail "film z odnośnika pobrany bez naciśnięcia ▶"
$X resize "$WID" 560 660
sleep 1
$X wheel $((WX + 200)) $((WY + 300)) 40
sleep 1
click 184 420                    # ▶ uszkodzonego filmu – komunikat i karta pliku
sleep 1.5
click 184 310                    # ▶ filmu z odnośnika
sleep 2.5
shot 88f-film-z-odnosnika
grep -q 'GET /film.mp4' "$out/multimedia-http.log" || fail "film z odnośnika nie pobrany po ▶"
# Przewijanie przez wszystkie filmy: WebKitGTK zakleszczał okno przy wyciszonym filmie poza widokiem.
for _ in 1 2 3 4; do
    $X wheel $((WX + 200)) $((WY + 300)) -4
    sleep 0.4
done
$X wheel $((WX + 200)) $((WY + 300)) -40
sleep 2.5
shot 88g-filmy-odebrane           # pierwsze klatki i czas
click 116 630                    # „Zdjęcie”
sleep 2
shot 88h-aparat
$X key Return                    # „Zrób zdjęcie”
sleep 1
shot 88i-zdjecie-zrobione
$X key Return                    # „Wyślij”
sleep 4
shot 88j-zdjecie-wyslane          # okno odpowiada po filmach, zdjęcie w rozmowie
kill "$media_http" 2>/dev/null || true
grep -q 'zdjecie-.*\.jpg' "$HEJKA_DATA_DIR/archive/1/ola@hejka.test.jsonl" || fail "zdjęcie z kamery nie wysłane"
}

# Okna konta wtyczki sieci (API 3 `account`, od 0.9.30): „Przekaźnik” pokazuje własne okno zamiast okien programu.
sc_konto_wtyczki() {
echo "Własne okna konta wtyczki sieci"
wasm_dir="$root/target/wasm-test"
nice -n 19 cargo build -q -p hejka-net-demo --release --target wasm32-unknown-unknown --target-dir "$wasm_dir" \
    || fail "budowa hejka-net-demo do WASM (rustup target add wasm32-unknown-unknown)"
mkdir -p "$out/konto-wtyczki"
cp "$wasm_dir/wasm32-unknown-unknown/release/hejka_net_demo.wasm" "$out/konto-wtyczki/relay.wasm"
cat >"$out/konto-wtyczki/addon.json" <<'JSON'
{"format": 1, "kind": "plugin", "id": "przekaznik", "name": "Przekaźnik", "version": "1.0",
 "account": {"windows": ["add", "edit", "password", "remove"]},
 "plugin": {"api": 3, "module": "relay.wasm",
  "protocol": {"name": "Przekaźnik", "domain": "demo", "login": {"label": "Login", "digits": false, "max": 32}}}}
JSON
python3 -I "$root/tools/pack-addon.py" "$out/konto-wtyczki" "$out/konto-wtyczki.hjk" >/dev/null
kill "$pid"
wait "$pid" 2>/dev/null || true
start_app "$out/konto-wtyczki.hjk"
wait_window "Instalator dodatków"
click 160 120
$X key Return
sleep 2
wait_window "Hejka IM"
click 30 12
click 60 88                      # „Dodaj konto…”
sleep 0.5
shot 86a-kreator-z-siecia
$X key Tab
$X key Tab
$X key Return                    # „Konto Przekaźnik” – okno wtyczki zamiast formularza programu
wait_window "Konto Przekaźnika"
shot 86b-okno-konta-wtyczki
click 240 "${LOGIN_Y:-70}"       # pole „Login”
$X type "nowy"
$X key Tab
$X type "tajne-haslo"
shot 86c-okno-konta-wypelnione
$X key Tab
$X key Tab
$X key Tab
$X key Return                    # „Zapisz konto”
sleep 2
locate "Konto Przekaźnika" && fail "okno konta wtyczki nie zamknęło się po zapisie"
grep -q '"nowy@demo"' "$HEJKA_DATA_DIR/accounts.json" || fail "konto wtyczki nie zapisane"
grep -q 'tajne-haslo' "$HEJKA_DATA_DIR/secrets.json" || fail "hasło konta wtyczki nie zapisane"
grep -q 'tajne-haslo' "$out/app.log" "$HEJKA_DATA_DIR/accounts.json" && fail "hasło poza secrets.json"
ls "$HEJKA_DATA_DIR/plugin-store" 2>/dev/null | grep -q '^setup-' && fail "został magazyn sesji konfiguracji"
wait_window "Hejka IM"
shot 86d-lista-z-kontem-wtyczki
click 30 12
click 60 65                      # „Ustawienia”
wait_window "Ustawienia"
click 465 58                     # strona „Konta”
sleep 1
click 100 113                    # drugie konto – „Przekaźnik: nowy”
shot 86e-ustawienia-konta
click 145 236                    # „Zmień hasło” – okno wtyczki
wait_window "Zmień hasło Przekaźnika"
click 240 "${LOGIN_Y:-70}"
$X type "drugie-haslo"
$X key Tab
$X type "inne"
$X key Tab
$X key Return                    # różne hasła – błąd wtyczki, nic nie zapisane
sleep 1
shot 86f-zmiana-hasla-blad
grep -q 'drugie-haslo' "$HEJKA_DATA_DIR/secrets.json" && fail "zapisane hasło mimo błędu wtyczki"
click 240 "${LOGIN_Y2:-135}"      # po błędzie pola są niżej (komunikat nad nimi)
$X key ctrl+a
$X type "drugie-haslo"
$X key Tab
$X key ctrl+a
$X type "drugie-haslo"
$X key Tab
$X key Return
sleep 1.5
grep -q 'drugie-haslo' "$HEJKA_DATA_DIR/secrets.json" || fail "nowe hasło nie zapisane"
locate "Zmień hasło Przekaźnika" && fail "okno zmiany hasła nie zamknęło się"
wait_window "Ustawienia"
click 433 236                    # „Usuń” – okno wtyczki, potem pytanie programu
wait_window "Usuń konto Przekaźnika"
shot 86g-usuniecie-okno-wtyczki
$X key Tab
$X key Return
sleep 1
shot 86h-usuniecie-pytanie-programu
grep -q '"nowy@demo"' "$HEJKA_DATA_DIR/accounts.json" || fail "konto usunięte bez zgody użytkownika"
$X key Escape                    # odmowa – okno wtyczki i konto zostają
sleep 0.7
grep -q '"nowy@demo"' "$HEJKA_DATA_DIR/accounts.json" || fail "konto usunięte mimo odmowy"
locate "Usuń konto Przekaźnika" || fail "okno wtyczki zamknęło się po odmowie"
click 404 119                    # „Usuń konto…” jeszcze raz
$X key Return                    # „Usuń” w pytaniu programu
sleep 2
grep -q '"nowy@demo"' "$HEJKA_DATA_DIR/accounts.json" && fail "konto nie usunięte po potwierdzeniu"
locate "Usuń konto Przekaźnika" && fail "okno wtyczki nie zamknęło się po usunięciu"
wait_window "Ustawienia"
shot 86i-konta-po-usunieciu
}

# Dodatek z osobnego repozytorium (`--addon <katalog>`): opis zestawu w jego `tests/hejka.json`, kroki okna
# w pliku `steps` (zwykły skrypt – ma funkcje wyżej oraz $addon_pkg, $addon_port i $addon_log).
sc_dodatek_zewnetrzny() {
[ -n "$addon_dir" ] || { echo "Dodatek zewnętrzny: pominięto (bez --addon)"; return 0; }
echo "Dodatek $addon_name: serwer testowy i kroki z $addon_dir"
kill "$pid"
wait "$pid" 2>/dev/null || true
addon_log="$out/addon-server.log"
if [ -n "$addon_server" ]; then
    # shellcheck disable=SC2086 # argumenty bez spacji (sprawdza addon_field)
    "$addon_build/$addon_server" $addon_args >"$addon_log" 2>&1 &
    addon_pid=$!
fi
# HTTP wtyczki do serwera testowego (HEJKA_TEST_PLUGIN_HTTP działa tylko z osobnym katalogiem danych) – test
# nie łączy się z prawdziwymi usługami sieci.
[ -z "$addon_http" ] || export HEJKA_TEST_PLUGIN_HTTP="127.0.0.1:$addon_http"
# Dalsze części testu korzystają z kont Jabber – kopia, przywracana na końcu tej części.
cp "$HEJKA_DATA_DIR/accounts.json" "$out/accounts-przed-dodatkiem.json"
cp "$HEJKA_DATA_DIR/secrets.json" "$out/secrets-przed-dodatkiem.json"
printf '{"accounts": []}' >"$HEJKA_DATA_DIR/accounts.json"
printf '{"passwords": {}}' >"$HEJKA_DATA_DIR/secrets.json"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
# shellcheck disable=SC1090 # plik z repozytorium dodatku podanego przez użytkownika
. "$addon_dir/$addon_steps"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
[ -z "$addon_pid" ] || kill "$addon_pid" 2>/dev/null || true
addon_pid=""
unset HEJKA_TEST_PLUGIN_HTTP
mv "$out/accounts-przed-dodatkiem.json" "$HEJKA_DATA_DIR/accounts.json"
mv "$out/secrets-przed-dodatkiem.json" "$HEJKA_DATA_DIR/secrets.json"
chmod 600 "$HEJKA_DATA_DIR/secrets.json"
start_app
}

# Wygląd systemowy, skórki, „Dostosuj wygląd”
sc_wyglad() {
echo "Wygląd systemowy (bez skórki): jasny, ciemny, powrót do skórki"
appearance() {
    python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1])); sys.exit(0 if s.get("appearance",{}).get("system")==(sys.argv[2]=="1") else 1)' \
        "$HEJKA_DATA_DIR/settings.json" "$1"
}
kill "$pid"
wait "$pid" 2>/dev/null || true
# Motyw niezależnie od pulpitu, na którym uruchomiono test: bez portalu pulpitu (tao czyta z niego motyw
# przez D-Bus) i z własnym ustawieniem GTK – najpierw jasny, potem ciemny.
export XDG_CONFIG_HOME="$out/xdg-config" DBUS_SESSION_BUS_ADDRESS="unix:path=$out/brak-magistrali"
mkdir -p "$XDG_CONFIG_HOME/gtk-3.0"
printf '[Settings]\ngtk-application-prefer-dark-theme=false\n' >"$XDG_CONFIG_HOME/gtk-3.0/settings.ini"
start_app
click 30 12
shot 80-menu-wyglad-systemowy
click 60 203                     # „Wygląd systemowy” w menu Program
sleep 1
appearance 1 || fail "wygląd systemowy nie zapisany w settings.json"
shot 81-systemowy-jasny
click 30 12
click 60 65                      # „Ustawienia” – okno otwarte już w wyglądzie systemowym
wait_window "Ustawienia"
click 465 195                    # „Skórki” – pierwsza pozycja „Wygląd systemowy (bez skórki)”
shot 82-systemowy-ustawienia-skorki
$X key Escape
sleep 1
kill "$pid"
wait "$pid" 2>/dev/null || true
printf '[Settings]\ngtk-application-prefer-dark-theme=true\n' >"$XDG_CONFIG_HOME/gtk-3.0/settings.ini"
start_app
shot 83-systemowy-ciemny
click 30 12
click 60 212                     # wyłączenie (menu wyższe – czcionka systemu) – wraca poprzednia skórka
sleep 1
appearance 0 || fail "wygląd systemowy nie wyłączony"
shot 84-skorka-po-wylaczeniu
unset XDG_CONFIG_HOME DBUS_SESSION_BUS_ADDRESS

echo "Skórki: podgląd, „Dostosuj wygląd” – styl Kompaktowy i kolorystyka, menu kompaktowe"
look() {
    python3 -I -c 'import json,sys; a=json.load(open(sys.argv[1])).get("appearance",{}); print(a.get("main_style","auto"), a.get("colors",{}).get("hue",0))' \
        "$HEJKA_DATA_DIR/settings.json"
}
wait_window "Hejka IM"
click 30 12
click 60 65                      # „Ustawienia”
wait_window "Ustawienia"
click 465 188                    # pulpit → „Skórki” – włączona „Nocny granat” nie ma zrzutów
sleep 1
shot 88a-skorki-bez-podgladu
click 200 115                    # „Standardowy” (tylko szkic – Esc niżej nie zapisuje) – zrzut listy
sleep 1
shot 88-skorki-podglad-lista
click 584 57                     # „Podgląd: lista” → rozmowa
sleep 1
shot 89-skorki-podglad-rozmowa
click 711 57                     # „Dostosuj…”
wait_window "Dostosuj wygląd"
shot 90-dostosuj-wyglad
click 32 "${COMPACT_Y:-433}"      # „Kompaktowy”
click 597 353                    # suwak „Barwa” – w środku
click 402 141                    # „Wyświetlaj przycisk z listą zakładek” – wyłączone
sleep 1
shot 91-dostosuj-zmiany          # kolorystyka na żywo w oknach pod spodem (bez zapisu)
[ "$(look | cut -d' ' -f2)" = 0 ] || fail "podgląd kolorystyki zapisał ustawienia przed OK: $(look)"
click 497 "${LOOK_OK_Y:-493}"     # „OK” – zapis i zamknięcie
sleep 1
[ "$(look | cut -d' ' -f1)" = compact ] || fail "styl Kompaktowy nie zapisany: $(look)"
[ "$(look | cut -d' ' -f2)" != 0 ] || fail "kolorystyka nie zapisana: $(look)"
grep -q '"chat_tab_list": *false' "$HEJKA_DATA_DIR/settings.json" || fail "opcja okna rozmowy nie zapisana"
wait_window "Ustawienia"
$X key Escape
sleep 1
wait_window "Hejka IM"
shot 92-kompaktowy
$X move $((WX + 150)) $((WY + 300))   # fokus idzie za kursorem (Xvfb bez menedżera okien)
sleep 1
$X move $((WX + 24)) $((WY + 21))
sleep 0.5
click 24 21                      # przycisk menu kompaktowego (ikona stanu)
sleep 1
shot 93-menu-kompaktowe
click 115 53                     # zakładka „Kontakty”
sleep 0.5
shot 94-menu-kompaktowe-kontakty
$X key Escape
sleep 0.5
kill "$pid"
wait "$pid" 2>/dev/null || true
# Powrót do stylu Normalnego i kolorystyki domyślnej przed kolejnymi zrzutami.
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["appearance"].pop("main_style",None); s["appearance"].pop("colors",None); s["appearance"].pop("options",None); json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
}

# Skórka z szablonami HTML „Linie”: opcje, menu, uszkodzony szablon, ekran powitalny
sc_linie() {
echo "Skórka z szablonami HTML (docs/przyklady/linie): szkielety okien, grupy jako linie, dymki"
python3 -I "$root/tools/pack-addon.py" "$root/docs/przyklady/linie" "$out/linie.hjk" >/dev/null
kill "$pid"
wait "$pid" 2>/dev/null || true
# Polecany zestaw skórki (skin.suggests – „Kropki”): zainstalowany, ale nie pierwszy – instalator pyta.
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.setdefault("emoticons",{})["sets"]=["standard"]; json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app "$out/linie.hjk"
wait_window "Instalator dodatków"
shot 85-szablony-instalator
click 160 230
$X key Return
sleep 2
shot 85a-polecane-zestawy
$X key Return                    # „Tak” – pole OK okna pytania ma fokus
waited=0
until [ -f "$HEJKA_DATA_DIR/addons/skins/linie/szablony/lista.html" ] \
    && grep -q '"skin": "linie"' "$HEJKA_DATA_DIR/settings.json"; do
    waited=$((waited + 1))
    [ "$waited" -lt 10 ] || { shot 85b-szablony-blad; fail "skórka z szablonami nie zainstalowana"; }
    sleep 1
done
grep -q '"skin": "linie"' "$HEJKA_DATA_DIR/settings.json" || fail "skórka z szablonami nie włączona"
python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1])); sys.exit(0 if s["emoticons"]["sets"][:1]==["emotki-kropki"] else 1)' \
    "$HEJKA_DATA_DIR/settings.json" || fail "polecany zestaw emotikon nie włączony"
wait_window "Hejka IM"
sleep 2
shot 86-szablony-lista
$X key ctrl+f                    # „Znajdź na liście” – szukajka nad listą (szkielet skórki)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
$X type "Pierwsza"
$X key Return
sleep 0.5
$X type "Kolejna - scalona z poprzednia"
$X key Return
sleep 1
shot 87-szablony-rozmowa

echo "Opcje skórki (skin.options skórki „Linie”): zakładka „Aktywna skórka”, zapis, atrybuty w oknach"
$X key ctrl+w
wait_window "Hejka IM"
click 30 14                      # „Program” (pasek skórki „Linie”)
click 60 65                      # „Ustawienia”
wait_window "Ustawienia"
click 465 182                    # „Skórki”
sleep 1
click 711 57                     # „Dostosuj…”
wait_window "Dostosuj wygląd"
click 127 61                     # zakładka „Aktywna skórka”
sleep 0.5
shot 97b-opcje-skorki
$X key Tab                       # lista „Tło okien” (pierwsze pole zakładki)
$X key Down                      # → „Rozjaśnione u góry”
click 30 150                     # „Wszystkie dymki po lewej stronie”
sleep 0.5
shot 97c-opcje-skorki-zmiany
click 549 518                    # „OK”
sleep 1
python3 -I -c 'import json,sys; v=json.load(open(sys.argv[1])).get("skin_options",{}).get("linie",{}); sys.exit(0 if v=={"tlo":"rozjasnione","dymki-z-lewej":True} else 1)' \
    "$HEJKA_DATA_DIR/settings.json" || fail "opcje skórki nie zapisane: $(grep -A4 skin_options "$HEJKA_DATA_DIR/settings.json")"
wait_window "Ustawienia"
$X move $((WX + 400)) $((WY + 300))   # fokus idzie za kursorem (Xvfb bez menedżera okien)
$X key Escape
sleep 1
wait_window "Hejka IM"
sleep 1
shot 97d-opcje-skorki-lista
# Fokus klawiatury zniknął razem z zamkniętym oknem ustawień (Xvfb bez menedżera okien) – dwuklik.
$X click $((WX + 100)) $((WY + 140)); $X click $((WX + 100)) $((WY + 140))
wait_window "ola@hejka.test"
sleep 1
shot 97e-opcje-skorki-rozmowa
$X key ctrl+w

echo "Menu kompaktowe w wariancie podmenu (skin.compact_menu „submenus” skórki „Linie”)"
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.setdefault("appearance",{})["main_style"]="compact"; json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
sleep 2
click 20 14                      # przycisk menu kompaktowego (ikona stanu)
sleep 0.5
shot 97f-menu-kompaktowe-podmenu
$X move $((WX + 60)) $((WY + 124))   # „Zaawansowane” – podmenu w wąskim oknie
sleep 0.7
shot 97g-menu-kompaktowe-zaawansowane
$X move $((WX + 60)) $((WY + 331))   # „Kontakty”
sleep 0.7
shot 97h-menu-kompaktowe-kontakty
$X key Escape
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["appearance"].pop("main_style",None); json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"

echo "Uszkodzony szablon skórki na dysku: szablon wbudowany i komunikat, okno działa"
kill "$pid"
wait "$pid" 2>/dev/null || true
printf '<div><script>alert(1)</script>{{name}}</div>\n' >"$HEJKA_DATA_DIR/addons/skins/linie/szablony/grupa.html"
start_app
sleep 2
shot 95-szablon-uszkodzony
grep -q '"skin": "linie"' "$HEJKA_DATA_DIR/settings.json" || fail "uszkodzony szablon wyłączył skórkę"
kill -0 "$pid" 2>/dev/null || fail "okno padło po uszkodzeniu szablonu"

echo "Ekran powitalny skórki (skin.splash „Linie”): przy starcie, zamyka się sam"
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["show_splash"]=True; json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
"$bin" >>"$out/app.log" 2>&1 &
pid=$!
# Okno istnieje ukryte do wczytania obrazka i znika po 2,2 s – zrzut zaraz po pokazaniu.
waited=0
until locate "Ekran powitalny – Hejka IM" && xwininfo -id "$WID" | grep -q IsViewable; do
    waited=$((waited + 1))
    [ "$waited" -lt 100 ] || fail "nie ma ekranu powitalnego"
    sleep 0.1
done
sleep 0.5
import -window "$WID" "$out/98-ekran-powitalny.png" || fail "zrzut ekranu powitalnego"
echo "  zrzut: $out/98-ekran-powitalny.png"
sleep 4
locate "Ekran powitalny – Hejka IM" && fail "ekran powitalny nie zamknął się sam"
wait_window "Hejka IM"
}

# Własna ramka okien
sc_ramka() {
echo "Własna ramka okien (skin.frame skórki wbudowanej): pasek tytułu, przyciski według wzoru, powrót do ramki systemu"
kill "$pid"
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["show_splash"]=False; s["skin"]="standard"; s.setdefault("appearance",{})["system_frame"]=False; json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
sleep 2
height() { xwininfo -id "$WID" | awk '/Height:/ {print $2}'; }
framed_h="$(height)"
shot 99a-ramka-lista
# Treść jest niżej o pasek tytułu (26 px) i obramowanie (1 px).
click 150 227                    # lista (fokus)
$X type "ola"
sleep 0.5
$X key Return
wait_window "ola@hejka.test"
shot 99b-ramka-rozmowa
# Maksymalizacji i przeciągania Xvfb bez menedżera okien nie wykona – tylko zrzuty przycisków.
$X key ctrl+w
wait_window "Hejka IM"
click 105 39                     # menu Kontakty (pasek menu pod paskiem tytułu: +27 px, +1 px)
click 131 138                    # „Pokoje rozmów” – podmenu
click 201 164                    # „Dołącz do pokoju…”
wait_window "Dołącz do pokoju rozmów"
shot 99d-ramka-okno-dialogowe
$X key Escape
wait_window "Hejka IM"
# Wygląd systemowy (menu Program) – ramka zawsze systemowa: bez restartu okno traci pasek tytułu i maleje.
click 30 39
click 60 230                     # „Wygląd systemowy”
sleep 2
locate "Hejka IM"
[ "$(height)" -eq $((framed_h - 28)) ] || fail "ramka systemu nie wróciła bez restartu ($framed_h → $(height))"
shot 99e-ramka-systemowa
# Przezroczysta ramka z cieniem (skin.frame_transparent, przykład „srebrna-7”): bez kompozytora okien
# zwykła ramka bez cienia (przezroczyste miejsca byłyby czarne), z kompozytorem (xcompmgr z PATH albo
# HEJKA_XCOMPMGR) – zaokrąglenia i cień na tle ekranu (zrzut z ekranu, nie z okna).
kill "$pid"
wait "$pid" 2>/dev/null || true
mkdir -p "$HEJKA_DATA_DIR/addons/skins"
rm -rf "$HEJKA_DATA_DIR/addons/skins/srebrna-7"
cp -r "$root/docs/przyklady/srebrna-7" "$HEJKA_DATA_DIR/addons/skins/srebrna-7"
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["skin"]="srebrna-7"; a=s.setdefault("appearance",{}); a["system"]=False; a["system_frame"]=False; json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
sleep 2
opaque_w="$(xwininfo -id "$WID" | awk '/Width:/ {print $2}')"
shot 99f-ramka-bez-kompozytora
compmgr="${HEJKA_XCOMPMGR:-$(command -v xcompmgr || true)}"
if [ -n "$compmgr" ] && [ -x "$compmgr" ]; then
    kill "$pid"
    wait "$pid" 2>/dev/null || true
    xsetroot -solid '#6f8f6f' 2>/dev/null || true
    "$compmgr" -n >/dev/null 2>&1 &
    comp_pid=$!
    sleep 1
    start_app
    sleep 2
    w="$(xwininfo -id "$WID" | awk '/Width:/ {print $2}')"
    [ "$w" -gt "$opaque_w" ] || fail "z kompozytorem okno bez marginesu cienia ($opaque_w → $w)"
    h="$(xwininfo -id "$WID" | awk '/Height:/ {print $2}')"
    import -window root -crop "$((w + 20))x$((h + 20))+0+0" "$out/99g-ramka-przezroczysta.png"
    echo "  zrzut: $out/99g-ramka-przezroczysta.png"
    kill "$pid"
    wait "$pid" 2>/dev/null || true
    kill "$comp_pid" 2>/dev/null || true
    start_app
else
    echo "  (bez xcompmgr – zrzut przezroczystej ramki pominięty)"
fi
}

# Pomocnicze trybu telefonu (scenariusze „telefon” i „telefon-okna”).
PHONE_ROW=${PHONE_ROW:-148}      # wiersz kontaktu „ola” w widoku „Kontakty” (y, dolny pasek widoków)
SECTION_Y=${SECTION_Y:-600}      # nagłówek sekcji „Kontakty” w arkuszu menu przewiniętym do końca (wygląd systemowy)
# Ustawienia testu telefonu: bez ramki skórki; $1 – nowy interfejs (true/false), $2 – wygląd systemowy
# (true/false), $3 – pasek widoków na dole (true/false), $4 – skórka (domyślnie „standard”).
phone_settings() {
    python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s["skin"]=sys.argv[5]; s["show_splash"]=False
a=s.setdefault("appearance",{}); a["system"]=sys.argv[3]=="true"; a["system_frame"]=True; a.pop("main_style",None)
t=s.setdefault("touch",{}); t["modern"]=sys.argv[2]=="true"; t["bottom_bar"]=sys.argv[4]=="true"
c=s.setdefault("chat",{}); c["replies"]=True; c["reactions"]=True; c["retraction"]=True
json.dump(s,open(p,"w"))' "$HEJKA_DATA_DIR/settings.json" "$1" "$2" "$3" "${4:-standard}"
}
phone_start() {
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    phone_settings "$@"
    HEJKA_TEST_PHONE=1 start_app
    sleep 2
}
# Gesty we współrzędnych okna (jak click): przytrzymanie, kółko, przeciągnięcie.
hold() { $X hold $((WX + $1)) $((WY + $2)) "${3:-800}"; sleep 0.5; }
wheel() { $X wheel $((WX + $1)) $((WY + $2)) "$3"; sleep 0.3; }
drag() { $X drag $((WX + $1)) $((WY + $2)) $((WX + $3)) $((WY + $4)) "${5:-300}"; sleep 0.5; }
# Dolny pasek (wariant B): Menu, Kontakty, Czaty, Powiadomienia – środki przycisków.
NAV_Y=648
nav() { case "$1" in menu) click 45 $NAV_Y ;; kontakty) click 135 $NAV_Y ;; czaty) click 225 $NAV_Y ;; *) click 315 $NAV_Y ;; esac; }
# Telefon na komputerze (HEJKA_TEST_PHONE – tylko z osobnym katalogiem danych): wąskie okno, klasa „mobile”
sc_telefon() {
echo "Telefon: nowy interfejs wyłączony – jak w 0.6.0 (menu kompaktowe spod przycisku)"
phone_start false false true
shot t01-telefon-stary
click 22 22                      # przycisk menu kompaktowego
shot t02-telefon-stary-menu
echo "Telefon: okno ustawień – pulpit i strona „Skórki” (układ w jednej kolumnie)"
click 60 144                     # „Ustawienia”
wait_window "Ustawienia"
shot t02a-telefon-ustawienia
click 120 547                    # „Bezpieczeństwo” (pozycje pulpitu ≥ 44 px)
sleep 1
shot t02c-telefon-ustawienia-bezpieczenstwo
click 30 651                     # „Wstecz” (sama ikona) – pulpit
sleep 1
click 120 647                    # „Skórki”
sleep 1
shot t02b-telefon-ustawienia-skorki
$X key Escape                    # zamyka ustawienia bez zmian
sleep 1
wait_window "Hejka IM"
echo "Telefon (stary interfejs): przytrzymanie (prawy przycisk) kontaktu – tryb zaznaczania, „⋮” paska – menu z nagłówkiem kontaktu"
click 80 22                      # widok kontaktów
$X rclick $((WX + 150)) $((WY + ${OLD_ROW:-180}))   # systemowe przytrzymanie WebView = contextmenu
sleep 0.5
shot t02d-telefon-stary-zaznaczanie
click 330 "${OLD_SELECT_Y:-620}"
sleep 0.5
shot t02e-telefon-stary-menu-kontaktu
$X key Escape
sleep 0.3

echo "Telefon: nowy interfejs włączony (Ustawienia → Ogólne → Telefon) – dolny pasek widoków, pasek „Ja” z lupą"
phone_start true false true
shot t03-telefon-nowy
nav kontakty
shot t04-telefon-kontakty
echo "Telefon: przytrzymanie kontaktu (własne, 500 ms) – tryb zaznaczania (pasek nad paskiem widoków)"
hold 150 "$PHONE_ROW"
shot t05a-telefon-zaznaczanie
echo "Telefon: menu paska zaznaczania przy jednym kontakcie – arkusz akcji kontaktu"
click "${SELECT_MENU_X:-330}" "${SELECT_MENU_Y:-590}"
shot t05-telefon-przytrzymanie
wheel 180 500 10                 # „Usuń” na końcu arkusza
click 60 647                     # „Usuń” – pytanie zadokowane u dołu
shot t11-telefon-pytanie
$X key Escape                    # „Nie” – kontakt zostaje
sleep 0.5
echo "Telefon: przytrzymanie wiadomości – arkusz z reakcjami w pierwszym rzędzie"
hold 150 "$PHONE_ROW"            # tryb zaznaczania (polecenie „Usuń” go zakończyło)
click "${SELECT_MENU_X:-330}" "${SELECT_MENU_Y:-590}"
click 67 275                     # „Napisz” (szybkie polecenie; kończy tryb zaznaczania)
wait_window "ola@hejka.test"
$X type "Arkusz wiadomosci"
$X key Return
sleep 1
shot t12a-telefon-rozmowa
hold "${MSG_X:-150}" "${MSG_Y:-120}"                # wiadomość (pod nagłówkiem rozmowy i kreską dnia)
shot t12-telefon-arkusz-wiadomosci
$X key Escape
sleep 0.3
echo "Telefon: gest – wiadomość w prawo (odpowiedź z cytatem nad polem pisania)"
drag 60 "${MSG_Y:-120}" 260 "${MSG_Y:-120}"
shot t13-telefon-gest-odpowiedz
$X key Escape                    # bez odpowiedzi
echo "Telefon: nowy widok rozmowy – „⋯” nagłówka (wizytówka, archiwum, szukanie, zamknięcie)"
click "${MORE_X:-333}" "${MORE_Y:-27}"
shot t23-telefon-naglowek-menu
$X key Escape
sleep 0.3
echo "Telefon: szuflada rozmów – przesunięcie w prawo od pasa przy lewej krawędzi (24–60 px), zamknięcie tłem"
drag 40 300 260 300
shot t24-telefon-szuflada
click 345 300
sleep 0.5
echo "Telefon: szuflada rozmów – od samej krawędzi (nawigacja trzema przyciskami), z treścią"
drag 5 300 260 300
shot t24b-telefon-szuflada-krawedz
click 345 300
sleep 0.3
echo "Telefon: bez paska zakładek i stopki z godziną (Znajdź i Zamknij rozmowę w „⋯” nagłówka)"
shot t21-telefon-jedna-rozmowa
echo "Telefon: niski ekran (klawiatura przy dzielonym ekranie) – bez zakładek i narzędzi, pole i „Wyślij” widoczne"
full_h="$(xwininfo -id "$WID" | awk '/Height:/ {print $2}')"
$X resize "$WID" 360 260
sleep 1
shot t22-telefon-niski-ekran
$X resize "$WID" 360 "$full_h"
sleep 1
$X key ctrl+w
wait_window "Hejka IM"
echo "Telefon: gesty wiersza kontaktu – w lewo Wizytówka, w prawo Napisz"
drag 250 "$PHONE_ROW" 50 "$PHONE_ROW"     # od napisu (awatar z myszą – przeciąganie obrazka)
wait_window "Wizytówka"
$X key Escape
sleep 1
wait_window "Hejka IM"
drag 60 "$PHONE_ROW" 260 "$PHONE_ROW"
wait_window "ola@hejka.test"
$X key ctrl+w
wait_window "Hejka IM"
echo "Telefon: okno „Dołącz do pokoju” (pola i przyciski ≥ 44 px)"
nav menu
click 306 275                    # szybkie polecenie „Dołącz do pokoju”
wait_window "Dołącz do pokoju rozmów"
$X type "ogolny@muc.hejka.test"
shot t19a-telefon-dolacz
$X key Escape
wait_window "Hejka IM"
# Panel uczestników pokoju (przycisk „Uczestnicy”, „⋮” uczestnika) sprawdzony zrzutem 2026-12-12; krok wejścia do
# pokoju w trybie telefonu bywa niestabilny w tym teście (okno rozmowy zostaje puste), więc go tu nie ma.
echo "Telefon: przesunięcie w bok po liście – następny widok (Czaty, Powiadomienia)"
drag 300 400 80 400
shot t14-telefon-gest-czaty
drag 300 400 80 400
shot t15-telefon-gest-powiadomienia
echo "Telefon: wiersz Powiadomień w lewo – usunięcie z paskiem „Cofnij”"
drag 300 "${EV_ROW:-190}" 80 "${EV_ROW:-190}"
shot t16-telefon-cofnij
click 310 "${UNDO_Y:-584}"           # „Cofnij” – wiersz wraca
shot t17-telefon-cofniete
drag 80 400 300 400                  # z powrotem: Czaty
drag 80 400 300 400                  # Kontakty

echo "Telefon: menu jako arkusz od dołu – „Ja”, stany, szybkie polecenia, zakładki skórki"
nav menu
shot t06-telefon-arkusz-menu
echo "Telefon: arkusz menu zamknięty dotknięciem tła otwiera się ponownie (bez „Błąd okna” – 0.7.0)"
click 180 30                     # tło nad arkuszem
sleep 0.5
nav menu
shot t06b-telefon-arkusz-ponownie
# Ten sam arkusz co za pierwszym razem: bez menu albo z paskiem błędu nad listą obrazy się różnią.
diff_px="$(compare -metric AE -fuzz 10% "$out/t06-telefon-arkusz-menu.png" "$out/t06b-telefon-arkusz-ponownie.png" null: 2>&1 || true)"
[ "${diff_px%% *}" -lt 3000 ] 2>/dev/null || fail "arkusz menu po zamknięciu tłem nie otwiera się tak samo ($diff_px px różnicy)"
$X key Escape
sleep 0.5
echo "Telefon: wygląd systemowy – menu z sekcjami rozwijanymi w miejscu"
phone_start true true true
nav kontakty
nav menu
wheel 180 500 10                 # na koniec arkusza – sekcje
shot t07-telefon-arkusz-systemowy
click 180 "$SECTION_Y"           # sekcja „Kontakty” – rozwinięcie w miejscu
shot t08-telefon-arkusz-sekcja
$X key Escape
sleep 0.5
echo "Telefon: pasek widoków u góry (wariant A) – przycisk menu z nazwą konta"
phone_start true false false
click 180 28                     # widok „Kontakty” (pasek u góry)
shot t09-telefon-pasek-gorny
click 60 28                      # przycisk menu
shot t10-telefon-pasek-gorny-menu
$X key Escape
sleep 0.5
echo "Telefon: okno rozmowy w każdej skórce wbudowanej (bez pustego pola pod polem pisania)"
for skin_dir in "$root"/docs/przyklady/*/; do
    grep -q '"kind": "skin"' "$skin_dir/addon.json" 2>/dev/null || continue
    skin="$(basename "$skin_dir")"
    phone_start true false true "$skin"
    nav kontakty
    click 180 400                # lista (fokus)
    $X key ctrl+f
    $X type "ola"
    sleep 0.5
    $X key Return                # szukajka: rozmowa z pierwszym wynikiem
    wait_window "ola@hejka.test"
    if [ "$skin" = grafitowa ]; then
        for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do $X type "Linia $i"; $X key Return; done
    fi                           # dłuższa historia: ostatnia wiadomość widoczna bez przewijania ręcznego
    $X type "Skorka $skin"
    $X key Return
    sleep 1
    shot "t18-telefon-rozmowa-$skin"
    $X key ctrl+w
    wait_window "Hejka IM"
done
echo "Telefon: koniec – zwykłe okno"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.pop("touch",None); json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
}

# Nowy interfejs telefonu: okna komputerowe w układzie telefonu (etap 12d M2).
sc_telefon_okna() {
# Pozycja zakładki „Program” arkusza menu przewiniętego do końca (y): okno otwiera dotknięcie pozycji.
prog_item() { nav menu; sleep 0.8; wheel 180 500 10; click 120 "$1"; }
phone_start true false true
echo "Telefon (nowy): Dodatki – strona Ustawień z zakładkami rodzajów"
prog_item 498
wait_window "Ustawienia – Dodatki"
shot w01-dodatki
click 105 185                    # zakładka „Skórki”
sleep 0.5
shot w01b-dodatki-skorki
$X key Escape                    # pulpit ustawień
sleep 0.8
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Transfery plików – stopka zawijana, bez „Zamknij” (Wstecz paska widoku)"
prog_item 402
wait_window "Transfery plików"
shot w02-transfery
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Moje awatary – lista, Zmień/Usuń pod nią"
prog_item 450
wait_window "Moje awatary"
shot w03-awatary
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Ustawienia → Dźwięki – „Graj” w jednej linii, ≥ 44 px"
prog_item 258
wait_window "Ustawienia"
wheel 180 400 10                 # pulpit ustawień przewinięty do końca
click 100 650                    # „Dźwięki”
sleep 1
shot w13-ustawienia-dzwieki
$X key Escape                    # pulpit
sleep 0.8
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Ustawienia → Proxy – pola ≥ 44 px na resztę wiersza"
prog_item 258
wait_window "Ustawienia"
click 100 479                    # „Proxy”
sleep 1
shot w14-ustawienia-proxy
$X key Escape                    # pulpit
sleep 0.8
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Dodaj kontakt – okno pytania jako arkusz"
nav menu
click 137 285                    # szybkie polecenie „Dodaj kontakt”
sleep 1
shot w07-dodaj-kontakt
$X key Escape
sleep 0.5
# Zakładka „Kontakty” arkusza menu przewiniętego do końca: pozycja (y) otwiera okno.
contacts_item() { nav menu; sleep 0.8; click 180 381; wheel 180 500 10; click 120 "$1"; }
echo "Telefon (nowy): Sortowanie – okno pytania z listami, Wyżej/Niżej ≥ 44 px"
contacts_item 195
sleep 1
shot w08-sortowanie
$X key Escape
sleep 0.5
echo "Telefon (nowy): Import i eksport – zakładki z odstępami"
contacts_item 546
wait_window "Import"
shot w09-import-eksport
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Przeglądarka usług – narzędzia w jednym rzędzie, adres na całą szerokość"
prog_item 354                    # rozwinięcie sekcji „Zaawansowane”
sleep 0.8
click 120 455
wait_window "Przeglądarka usług"
shot w10-uslugi
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Transporty – kreator ze stopką ≥ 44 px"
prog_item 302                    # sekcja „Zaawansowane” zostaje rozwinięta – Transporty

wait_window "Transport"
shot w11-transporty
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): Komendy Ad-Hoc"
prog_item 350
wait_window "Komendy"
shot w12-adhoc
$X key Escape
wait_window "Hejka IM"
echo "Telefon (nowy): koniec – zwykłe okno"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.pop("touch",None); json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
}

# Okna przepisane na układ telefonu (etap 12d, mobile.js): po jednym zrzucie na okno i poziom. Kolejne etapy
# (R1–R7) dopisują tu swoje okna.
sc_telefon_widoki() {
# Pozycja w zakładce „Kontakty” arkusza menu przewiniętego do końca (y) – jak `contacts_item` w telefon-okna;
# $2 – położenie zakładki (przy kilku kontach niżej).
widok_kontakty() { nav menu; sleep 0.8; click 180 "${2:-381}"; wheel 180 500 10; click 120 "$1"; }
# Pozycja (y) zakładki „Program” arkusza menu (bez przewijania).
prog_menu_item() { nav menu; sleep 0.8; click 120 "$1"; }
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); st=s.setdefault("statuses",{})
st["recent"]=["Na spotkaniu do 15:00","W podróży – odpiszę wieczorem"]; json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
phone_start true false true
echo "Telefon (układ telefonu): Lista zablokowanych – pusta lista, pasek widoku, akcja główna"
widok_kontakty 297
wait_window "Lista zablokowanych"
shot v01-zablokowani-pusta
echo "Telefon (układ telefonu): Zablokuj… – arkusz pytania"
click 180 640                    # „Zablokuj…” (akcja główna u dołu)
sleep 1
shot v02-zablokuj-arkusz
$X type "spam@hejka.test"
$X key Return
sleep 1.5
shot v03-zablokowani-lista       # od razu na serwerze, komunikat z „Cofnij” nad akcją główną
echo "Telefon (układ telefonu): wiersz – arkusz akcji z „Odblokuj”"
click 150 88
sleep 1
shot v04-zablokowany-menu
click 120 647                    # „Odblokuj”
sleep 1.5
shot v05-odblokowano
$X key Escape                    # Wstecz na dnie – zamyka okno
wait_window "Hejka IM"
echo "Telefon (układ telefonu): Zmień opis – arkusz pytania z zapamiętanymi opisami"
nav menu
sleep 0.8
click 315 154                    # „✎” w nagłówku arkusza menu
sleep 1
shot v06-zmien-opis
$X key Escape                    # Wstecz – Anuluj
sleep 1.5
echo "Telefon (układ telefonu, R1): Nowa rozmowa – wybór kontaktu (ostatnie rozmowy, kontakty, wpisany adres)"
nav menu
sleep 0.8
click 47 285                     # szybkie polecenie „Nowa rozmowa”
sleep 1.5
shot v10-nowa-rozmowa
$X type "nowy"
sleep 0.5
shot v11-nowa-rozmowa-zly-adres  # bez „@” – wiersz z błędem
$X type "@hejka.test"
sleep 0.5
shot v12-nowa-rozmowa-adres
$X key Escape                    # Wstecz – zamyka wybór
sleep 0.8
locate "Hejka IM" || fail "Wstecz z wyboru kontaktu zamknęło program"
echo "Telefon (układ telefonu, R1): Dodaj kontakt – formularz na cały ekran"
nav menu
sleep 0.8
click 137 285                    # szybkie polecenie „Dodaj kontakt”
sleep 1.5
shot v13-dodaj-kontakt
click 330 30                     # „Dodaj” w pasku bez adresu – błąd nad polami
sleep 1
shot v14-dodaj-kontakt-blad
$X key Escape
sleep 0.8
echo "Telefon (układ telefonu, R1): Dodaj konto – kreator krokowy na cały ekran"
prog_menu_item 538               # „Dodaj konto…”
sleep 1.5
shot v15-kreator-wybor
click 180 150                    # „Mam już konto Jabber”
sleep 1
shot v16-kreator-logowanie
$X key Escape                    # Wstecz – poprzedni krok
sleep 0.8
shot v17-kreator-wstecz
$X key Escape                    # Wstecz na pierwszym kroku – Anuluj
sleep 0.8
echo "Telefon (układ telefonu, R2): Dodatki – lista; skórki przez Ustawienia → Skórki → „Szczegóły i usuwanie…”"
r2_prog_item() { nav menu; sleep 0.8; wheel 180 500 10; click 120 "$1"; }
r2_prog_item 498                 # „Dodatki…”
wait_window "Ustawienia – Dodatki"
shot v20-dodatki
$X key Escape                    # pulpit ustawień
sleep 0.8
wheel 180 400 10
click 120 "${SKINS_Y:-478}"      # „Skórki”
sleep 1.5
shot v21-ustawienia-skorki
wheel 180 640 20                 # koniec strony – przyciski instalacji i usuwania
sleep 0.5
click "${MANAGE_X:-250}" "${MANAGE_Y:-640}"   # „Szczegóły i usuwanie…”
wait_window "Ustawienia – Dodatki"
shot v21a-dodatki-skorki
click 150 243                    # pierwsza skórka – strona dodatku
sleep 1
shot v22-dodatki-skorka
$X key Escape                    # Wstecz – lista
sleep 0.8
$X key Escape                    # Wstecz – pulpit
sleep 0.8
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R2): Transfery plików – lista, akcje w pasku"
r2_prog_item 402
wait_window "Transfery plików"
shot v23-transfery
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R2): Moje awatary – konta jako lista, akcja główna"
r2_prog_item 450
wait_window "Moje awatary"
shot v24-awatary
click 150 88                     # „⋮”/dotknięcie wiersza – edytor; tu przytrzymanie zastępuje „⋮”
sleep 1
locate "Edytor awatara" && { $X key Escape; sleep 0.8; }
locate "Moje awatary" && $X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R2): Sortowanie – listy przestawiane, zapis od razu"
widok_kontakty 195
sleep 1
shot v25-sortowanie
click 150 124                    # „Stan kontaktu” – arkusz z „Wyżej/Niżej”
sleep 1
shot v26-sortowanie-menu
$X key Escape
sleep 0.5
$X key Escape                    # Wstecz – zamyka Sortowanie
sleep 0.8
echo "Telefon (układ telefonu, R2): Źródła powiadomień – lista, dodawanie, strona źródła"
nav powiadomienia
sleep 1
click 335 28                     # „⚙” – Źródła powiadomień
wait_window "Źródła powiadomień"
shot v27-zrodla-puste
click 180 640                    # „Dodaj źródło…” – arkusz z rodzajem
sleep 1
shot v28-zrodla-rodzaj
click 120 600                    # „Kanał RSS lub Atom” – formularz na cały ekran
sleep 1.5
$X type "https://kanal.invalid/rss.xml"
$X key Tab
$X type "Kanal testowy"
sleep 0.3
shot v29-zrodla-formularz
click 330 28                     # „OK” w pasku
sleep 3
shot v30-zrodla-lista
click 120 88                     # źródło – strona źródła
sleep 1
shot v31-zrodlo
$X key Escape                    # Wstecz – lista
sleep 0.8
locate "Źródła powiadomień" || fail "Wstecz zamknęło Źródła zamiast cofnąć poziom"
$X key Escape
wait_window "Hejka IM"
nav kontakty
sleep 0.5
echo "Telefon (układ telefonu, R2): Sortowanie – przeciągnięcie uchwytu „≡” przestawia i zapisuje od razu"
widok_kontakty 195
sleep 1
drag 24 124 24 190 600           # „Stan kontaktu” pod „Nazwa kontaktu”
sleep 1
shot v32-sortowanie-przestawione
python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1]))["sort"]; sys.exit(0 if s[:2]==["name","status"] else 1)' \
    "$HEJKA_DATA_DIR/settings.json" || fail "przeciągnięcie w Sortowaniu nie zapisało kolejności"
$X key Escape
sleep 0.8
echo "Telefon (układ telefonu, R2): Instalator dodatku – uprawnienia jako lista, przełącznik, akcja główna"
python3 -I "$root/tools/pack-addon.py" "$sdk/examples/autoodpowiedz" "$out/r2-autoodpowiedz.hjk" >/dev/null
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
HEJKA_TEST_PHONE=1 start_app "$out/r2-autoodpowiedz.hjk"
wait_window "Instalator dodatków"
sleep 1
shot v33-instalator
wheel 180 400 10                 # uprawnienia niżej
shot v33b-instalator-uprawnienia
click 180 640                    # „Zainstaluj”
sleep 2
[ -f "$HEJKA_DATA_DIR/addons/plugins/autoodpowiedz/plugin.js" ] || fail "wtyczka nie zainstalowana z instalatora telefonu"
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R2): Dodatki – Wtyczki z przełącznikiem, wyłączenie, strona wtyczki"
r2_prog_item 498
wait_window "Ustawienia – Dodatki"
shot v34-dodatki-wtyczki
click 236 242                    # przełącznik pierwszej wtyczki – wyłącza
sleep 1.5
python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1]))["plugins"]; sys.exit(0 if not p["autoodpowiedz"]["enabled"] else 1)' \
    "$HEJKA_DATA_DIR/plugins.json" || fail "przełącznik w wierszu nie wyłączył wtyczki"
click 100 243                    # strona wtyczki
sleep 1
shot v35-dodatki-wtyczka
$X key Escape
sleep 0.8
$X key Escape
sleep 0.8
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu): dwa konta – poziomy w widoku, Wstecz cofa poziom"
cat >"$HEJKA_DATA_DIR/accounts.json" <<JSON
{"accounts": [{"id": 1, "jid": "jan@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"},
 {"id": 2, "jid": "ola@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"}]}
JSON
printf '{"passwords": {"1": "jan", "2": "ola"}}' >"$HEJKA_DATA_DIR/secrets.json"
phone_start true false true
sleep 2
widok_kontakty 297 429          # zakładka „Kontakty” niżej – nad nią wybór konta
wait_window "Lista zablokowanych"
shot v07-zablokowani-konta
click 150 88                     # pierwsze konto – poziom niżej
sleep 1
shot v08-zablokowani-konto
$X key Escape                    # Wstecz – z powrotem do kont, okno zostaje
sleep 1
shot v09-zablokowani-wstecz
locate "Lista zablokowanych" || fail "Wstecz zamknęło okno zamiast cofnąć poziom"
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu): koniec – jedno konto, zwykłe okno"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
cat >"$HEJKA_DATA_DIR/accounts.json" <<JSON
{"accounts": [{"id": 1, "jid": "jan@hejka.test", "resource": "Hejka", "priority": 0,
  "host": "127.0.0.1", "port": $port, "auto_connect": true, "tls": "none"}]}
JSON
printf '{"passwords": {"1": "jan"}}' >"$HEJKA_DATA_DIR/secrets.json"
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.pop("touch",None); s.pop("statuses",None); json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
}

sc_telefon_narzedzia() {
item() { nav menu; sleep 0.8; wheel 180 500 10; click 120 "$1"; }
# Wpis w archiwum (rozmowa z ola) – przed startem w trybie telefonu, w zwykłym oknie.
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --message jan@hejka.test "Wpis do archiwum" 2 --stay 6 \
    >"$out/peer-archiwum.log" 2>&1 || true
sleep 1
# Starsze dni tej rozmowy (jedna przewijana historia) – dopisane przy wyłączonym programie.
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
python3 -I - "$HEJKA_DATA_DIR/archive/1" <<'PY'
import glob, json, sys
for path in glob.glob(sys.argv[1] + "/*.jsonl"):
    rows = [json.loads(x) for x in open(path) if x.strip()]
    if not any(r["body"] == "Wpis do archiwum" for r in rows):
        continue
    now = rows[-1]["time"]
    old = [{**rows[-1], "id": 1000 + d * 100 + i, "time": now - d * 86400 + i * 60, "incoming": i % 2 == 0,
            "body": f"Dzień {d} temu, wiadomość {i + 1}", "sid": "", "mid": ""}
           for d in (40, 9, 2, 1) for i in range(14)]
    with open(path, "w") as f:
        f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in old + rows)
PY
phone_start true false true
echo "Telefon (układ telefonu, R3): menu – pozycje okien (zrzut pomocniczy)"
nav menu
sleep 0.8
wheel 180 500 10
shot x00-menu
$X key Escape
sleep 0.8
echo "Telefon (układ telefonu, R3): Ustawienia – pulpit jako lista, strona poziom wyżej, zapis od razu"
item 258
wait_window "Ustawienia"
shot x01-ustawienia
click 120 88                     # „Ogólne”
sleep 1
shot x02-ustawienia-ogolne
click 38 192                     # „Kontakty sieci z dodatków… w osobnej grupie” – bez OK/Zastosuj
sleep 1.5
python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1])); sys.exit(0 if s.get("net_groups") is True else 1)' \
    "$HEJKA_DATA_DIR/settings.json" || fail "zmiana opcji na telefonie nie zapisała się od razu"
click 38 192                     # z powrotem
sleep 1.5
$X key Escape                    # Wstecz – pulpit
sleep 1
shot x03-ustawienia-wstecz
click 120 368                    # „Język”
sleep 1
shot x03a-ustawienia-jezyk
$X key Escape
sleep 1
locate "Ustawienia" || fail "Wstecz ze strony zamknęło Ustawienia"
echo "Telefon: Skórki – wybór z listy zapisuje się bez OK/Zastosuj"
skin_now() { python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1])); print(s.get("skin",""), s.get("appearance",{}).get("system",False))' "$HEJKA_DATA_DIR/settings.json"; }
click 120 591                    # „Skórki”
sleep 1.5
shot x04-ustawienia-skorki
$X move $((WX + 150)) $((WY + 200))   # fokus idzie za kursorem (Xvfb bez menedżera okien)
sleep 0.5
click 150 190                    # „Grafitowa” – bez OK/Zastosuj
sleep 2
[ "$(skin_now)" = "grafitowa False" ] || fail "wybór skórki na telefonie nie zapisał się: $(skin_now)"
shot x04a-ustawienia-skorka-zmieniona
click 120 140                    # z powrotem „Standardowy”
sleep 2
[ "$(skin_now)" = "standard False" ] || fail "powrót skórki na telefonie nie zapisał się: $(skin_now)"
echo "Telefon (układ telefonu, R5): Dostosuj wygląd – pasek widoku, zapis od razu"
click 265 432                    # „Dostosuj…”
wait_window "Dostosuj wygląd"
sleep 1
shot x04b-dostosuj-wyglad
$X key Escape
wait_window "Ustawienia"
$X key Escape
sleep 1
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R4): Moja wizytówka – karta na cały ekran, Zapisz/Pobierz w pasku"
item 205
wait_window "Wizytówka"
sleep 1.5
shot x05-wizytowka
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R5): Przeglądarka usług – pasek widoku i dotychczasowa treść"
item 354                         # rozwinięcie sekcji „Zaawansowane”
sleep 0.5
shot x09-menu-zaawansowane
click 120 455
wait_window "Przeglądarka usług"
sleep 1.5
shot x10-uslugi
echo "Telefon (układ telefonu, R2): Wyszukaj kontakty – formularz katalogu, „Szukaj”, wyniki poziom wyżej"
click 120 378                    # „Katalog użytkowników”
sleep 1
click 236 86                     # „Wyszukaj” („Odśwież” jest tylko w pasku widoku)
wait_window "Wyszukiwanie kontaktów"
sleep 2
shot x13-wyszukaj
click 180 640                    # „Szukaj” (akcja główna)
sleep 2
shot x14-wyszukaj-wyniki
$X key Escape                    # Wstecz – formularz
sleep 1
locate "Wyszukiwanie kontaktów" || fail "Wstecz z wyników zamknęło wyszukiwarkę"
$X key Escape
sleep 1
wait_window "Przeglądarka usług"
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R5): Konsola XML i Komendy Ad-Hoc – pasek widoku nad dotychczasową treścią"
item 202                         # sekcja „Zaawansowane” zostaje rozwinięta (jak w telefon-okna) – Konsola XML
wait_window "Konsola XML"
sleep 1
shot x11-konsola
$X key Escape
wait_window "Hejka IM"
item 350                         # Komendy Ad-Hoc
wait_window "Komendy"
sleep 1.5
shot x12-adhoc
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R5): Transporty, Import/eksport, Ulubione pokoje"
item 302                         # „Transporty”
wait_window "Transport"
sleep 1
shot x15-transporty
$X key Escape
wait_window "Hejka IM"
contacts_menu() { nav menu; sleep 0.8; click 180 381; wheel 180 500 10; }
nav menu
sleep 0.8
click 180 381                    # sekcja „Kontakty”
sleep 0.8
click 120 482                    # „Pokoje rozmów” – rozwinięcie
sleep 0.8
wheel 180 500 2
shot x16a-menu-pokoje
click 120 433                    # „Ulubione pokoje…”
wait_window "Ulubione"
sleep 1
shot x18-ulubione
click 180 640                    # „Dodaj” (akcja główna)
sleep 1
shot x18a-ulubione-formularz
$X type "narada@conference.hejka.test"
click 320 28                     # „Zapisz” – od razu w ustawieniach
sleep 1.5
shot x18b-ulubione-lista
python3 -I -c 'import json,sys; r=json.load(open(sys.argv[1]))["favorite_rooms"]; sys.exit(0 if [x["room"] for x in r]==["narada@conference.hejka.test"] else 1)' \
    "$HEJKA_DATA_DIR/settings.json" || fail "ulubiony pokój nie zapisał się od razu"
$X key Escape
wait_window "Hejka IM"
contacts_menu
shot x16-menu-kontakty
click 120 546
wait_window "Import"
sleep 1
shot x17-import-eksport
$X key Escape
wait_window "Hejka IM"
echo "Telefon (układ telefonu, R3): Archiwum z arkusza kontaktu – od razu rozmowa, Wstecz do rozmówców"
nav kontakty
sleep 0.8
hold 150 "$PHONE_ROW"            # tryb zaznaczania
click 330 590                    # „⋮” paska zaznaczenia – arkusz kontaktu
sleep 1
shot x20-kontakt-arkusz
click 180 230                    # szybkie polecenie „Archiwum”
wait_window "Archiwum"
sleep 1.5
shot x21-archiwum
wheel 180 400 -10                # w górę – starsze dni dochodzą nad czytanymi
sleep 1
wheel 180 400 -10
sleep 1
shot x21a-archiwum-starsze
click 284 28                     # „Wybierz dzień”
sleep 1
shot x21b-archiwum-dni
$X key Escape
sleep 0.8
click 332 28                     # „⋮”
sleep 0.8
shot x21c-archiwum-menu
$X key Escape
sleep 0.8
$X key Escape                    # Wstecz – do listy rozmówców, okno zostaje
sleep 1
shot x22-archiwum-rozmowcy
locate "Archiwum" || fail "Wstecz z rozmowy zamknęło Archiwum"
$X key Escape
wait_window "Hejka IM"
$X key Escape                    # koniec trybu zaznaczania
sleep 0.8
echo "Telefon (układ telefonu, R6): Czaty – „Moje” (pokoje i ostatnie rozmowy) i „Przeglądaj” (pokoje serwera)"
nav czaty
sleep 1.5
shot x30-czaty-moje
click 307 125                    # „⋮” wiersza ola – arkusz akcji
sleep 1
shot x32a-czaty-moje-menu
click 120 647                    # „Usuń z ostatnich”
sleep 1.5
shot x32-czaty-moje-pusta
click 180 200                    # „Przeglądaj pokoje” (akcja pustej listy)
sleep 3
shot x31-czaty-przegladaj
click 335 85                     # filtr – arkusz z „Serwery rozmów”
sleep 1
shot x31a-czaty-filtr
$X key Escape
sleep 0.8
click 160 85                     # wybór serwera – arkusz
sleep 1
shot x31b-czaty-serwer
$X key Escape
sleep 0.8
click 150 141                    # „Szukaj pokoju”
$X type "zzz"
sleep 0.8
shot x31c-czaty-szukaj-nic
$X key BackSpace
$X key BackSpace
$X key BackSpace
sleep 0.8
click 180 "${CREATE_Y:-560}"     # „Utwórz pokój”
wait_window "Utwórz nowy pokój rozmów"
sleep 1
shot x36-czaty-nowy-pokoj
$X key Escape
wait_window "Hejka IM"
click 150 "${ROOM_Y:-200}"       # pierwszy pokój
wait_window "Dołącz do pokoju rozmów"
sleep 1
shot x34-czaty-dolacz
click 180 640                    # „Dołącz” – nazwa pokoju podana z listy
sleep 3
xwininfo -root -tree | grep hejka
has_window "Dołącz do pokoju rozmów" && fail "okno dołączania nie zamknęło się po „Dołącz”"
# Okno główne na wierzch – okno rozmów zostaje otwarte (jego zamknięcie wychodzi ze wszystkich pokoi).
locate "Hejka IM"
$X raise "$WID"
sleep 1
nav czaty
sleep 1.5
click 90 30                      # „Moje” (widok pamięta ostatnią zakładkę – tu „Przeglądaj”)
sleep 1.5
shot x33-czaty-moje-pokoj
click 307 125                    # „⋮” pokoju – „Opuść pokój”
sleep 1
click 120 647                    # „Opuść pokój”
sleep 2
shot x35-czaty-opuszczony
click 270 30                     # „Przeglądaj” – nowy pokój do końca, potem jego konfiguracja
sleep 2
click 180 "${CREATE_Y:-560}"     # „Utwórz pokój”
wait_window "Utwórz nowy pokój rozmów"
click 180 640                    # „Utwórz”
wait_window "Konfiguracja pokoju"
sleep 1
shot x37-pokoj-konfiguracja
click 150 90                     # „Osoby i role”
sleep 1
shot x37a-pokoj-powiazania
click 26 28                      # „‹” – klawisze ma tu okno pokoju (Xvfb bez menedżera okien)
sleep 0.8
click 180 640                    # „Zapisz”
sleep 2
has_window "Konfiguracja pokoju" && fail "konfiguracja pokoju nie zapisana"
echo "Telefon: kształt awatara z „Dostosuj wygląd” – kwadrat i koło"
for shape in square circle; do
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.setdefault("appearance",{}).setdefault("options",{})["avatar_shape"]=sys.argv[2]; json.dump(s,open(p,"w"))' \
        "$HEJKA_DATA_DIR/settings.json" "$shape"
    HEJKA_TEST_PHONE=1 start_app
    sleep 2
    nav kontakty
    sleep 1
    shot "x38-awatar-$shape-kontakty"
    hold 150 "$PHONE_ROW"
    click 330 590                # „⋮” – arkusz kontaktu z awatarem
    sleep 1
    shot "x38-awatar-$shape-arkusz"
    $X key Escape
    sleep 0.8
    $X key Escape
    sleep 0.8
done
nav kontakty
sleep 0.8
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.pop("touch",None); s.get("appearance",{}).get("options",{}).pop("avatar_shape",None); json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
}

# Telefon: rozmowa głosowa z widoku rozmowy – widok rozmowy na całe okno (Ola nie odbiera – serwer testowy).
sc_telefon_rozmowa() {
echo "Telefon (nowy interfejs): rozmowa głosowa – widok rozmowy"
python3 -I "$root/tools/xmpp-peer.py" "$port" ola ola hejka.test --resource Telefon --stay 60 >"$out/peer-tel-rozmowa.log" 2>&1 &
peer_pid=$!
phone_start true false true
nav kontakty
sleep 1
shot x40-telefon-kontakty
click 100 150                    # ola – rozmowa
wait_window "ola@hejka.test"
shot x41-telefon-czat
click 333 26                     # „⋯” – polecenia rozmowy
sleep 1
shot x42-telefon-czat-menu
$X key Escape
sleep 0.5
click 197 26                     # „Rozmowa głosowa” w nagłówku
wait_window "Rozmowa audio/video"
sleep 1
shot x43-telefon-rozmowa         # widok rozmowy: awatar z falami, „Dzwonię…”, Mikrofon / Zakończ
for _ in 1 2; do
    locate "Rozmowa audio/video" || break
    click 180 585                # „Zakończ”, potem „Zamknij” (to samo miejsce)
    sleep 1
done
has_window "Rozmowa audio/video" && fail "widok rozmowy nie zamknął się"
kill "$peer_pid" 2>/dev/null || true
wait "$peer_pid" 2>/dev/null || true
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); s.pop("touch",None); json.dump(s,open(p,"w"))' \
    "$HEJKA_DATA_DIR/settings.json"
start_app
}

# Telefon: widok Powiadomień w nowym interfejsie (2026-12-21) – dane jak w „powiadomienia” plus zaproszenie
# i trzy „Daj mi znać” (grupa); awatary: domyślnie, potem „Pokazuj awatary: wcale” (kropki i ikony).
sc_telefon_powiadomienia() {
echo "Telefon (nowy interfejs): widok Powiadomień"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
now="$(date +%s)"
python3 -I - "$HEJKA_DATA_DIR" "$now" <<'PY'
import json, sys
d, now = sys.argv[1], int(sys.argv[2])
recent = {"accounts": {"1": [
    {"jid": "ola@hejka.test", "time": now - 60, "preview": "Mam pytanie o jutro", "unread": 2,
     "unread_first": now - 120, "unread_last": now - 60},
    {"jid": "kawa@conference.hejka.test", "kind": "room", "time": now - 300, "preview": "ewa: kto idzie?", "fresh": True},
    {"jid": "ewa@hejka.test", "time": now - 3600, "outgoing": True, "preview": "Do jutra!"}]}}
json.dump(recent, open(f"{d}/recent.json", "w"), ensure_ascii=False)
items = [
    {"id": 1, "account": 1, "kind": "auth", "jid": "nowy@hejka.test", "text": "Prośba o autoryzację – Nowy", "time": now - 30},
    {"id": 2, "account": 1, "kind": "invite", "jid": "kawa@conference.hejka.test", "text": "ola zaprasza do pokoju „kawa”",
     "time": now - 900},
    {"id": 3, "account": 1, "kind": "file-done", "jid": "ola@hejka.test", "text": "Odebrano plik zdjecie.jpg",
     "time": now - 7200, "read": True},
    {"id": 4, "account": 1, "kind": "online", "jid": "ola@hejka.test", "text": "Kontakt jest dostępny", "time": now - 90000, "read": True},
    {"id": 5, "account": 1, "kind": "online", "jid": "ewa@hejka.test", "text": "Kontakt jest dostępny", "time": now - 91000, "read": True},
    {"id": 6, "account": 1, "kind": "online", "jid": "jan@hejka.test", "text": "Kontakt jest dostępny", "time": now - 92000, "read": True},
    {"id": 7, "account": 1, "kind": "error", "jid": "", "text": "Odrzucono logowanie: złe hasło", "time": now - 200000, "read": True}]
json.dump({"items": items, "next_id": 7}, open(f"{d}/events.json", "w"), ensure_ascii=False)
PY
avatars() {
    python3 -I -c 'import json,sys; p=sys.argv[1]; s=json.load(open(p)); o=s.setdefault("appearance",{}).setdefault("options",{})
o["avatars"]=sys.argv[2]=="on"; o["avatars_selected_only"]=False; json.dump(s,open(p,"w"))' "$HEJKA_DATA_DIR/settings.json" "$1"
}
phone_settings true false true
avatars on
HEJKA_TEST_PHONE=1 start_app
sleep 2
nav powiadomienia
sleep 1.5
shot t30-telefon-powiadomienia
wheel 180 400 5
shot t31-telefon-powiadomienia-nizej
click 180 "${GROUP_Y:-470}"          # grupa „3 kontakty są dostępne” – rozwinięcie
sleep 0.5
shot t32-telefon-powiadomienia-grupa
wheel 180 300 -10
click 235 "${CHIP_Y:-82}"            # pigułka „Nieprzeczytane”
sleep 0.5
shot t33-telefon-powiadomienia-nieprzeczytane
echo "Telefon: Powiadomienia bez awatarów (Pokazuj awatary: wcale) – kropki stanu i ikony"
kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
phone_settings true false true
avatars off
HEJKA_TEST_PHONE=1 start_app
sleep 2
nav powiadomienia
sleep 1.5
shot t34-telefon-powiadomienia-bez-awatarow
}

# Scenariusze, które muszą przebiec wcześniej (paczki, skórki, stan danych); „polaczenie” – zawsze,
# gdy wybrano coś poza „konto”.
needs() {
    case "$1" in
        wyglad | linie) echo dodatki ;;
    esac
}
plan=""
if [ -z "$only" ]; then
    plan="$keys"
else
    want=" $only "
    for k in $only; do want="$want $(needs "$k") "; done
    for k in $only; do [ "$k" = konto ] || { want="$want polaczenie "; break; }; done
    for k in $keys; do
        case "$want" in *" $k "*) plan="$plan $k" ;; esac
    done
fi
for k in $plan; do
    "sc_$(echo "$k" | tr - _)"
done

echo "OK –$(echo " $plan" | tr -s ' ')"
