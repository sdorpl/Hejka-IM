# Dodatki Hejka IM – format dla autorów

Hejka IM ma cztery rodzaje dodatków: **skórki**, **zestawy emotikon**, **zestawy dźwięków** i **wtyczki**
(skrypt z uprawnieniami – osobny opis w `docs/WTYCZKI.md`). Dodatek to katalog
z plikiem `addon.json` i plikami, do których opis się odwołuje. Do rozpowszechniania pakuje się go w **paczkę
`.hjk`**, czyli zwykłe archiwum ZIP (odpowiednik paczek `.aqq`). Pliki mogą leżeć w korzeniu archiwum albo
w jednym katalogu najwyższego poziomu (spakowany katalog dodatku).

Paczkę instaluje się z menu Program → „Zainstaluj dodatek z pliku…”, w Ustawienia → Dodatki, upuszczając ją na
okno programu albo podając przy uruchomieniu (`hejka-im paczka.hjk`). Ustawienia → Dodatki działają wszędzie,
także w programie z Flatpaka, AppImage i na Androidzie: plik wybiera się w oknie wyboru plików systemu.
Instalator pokazuje opis paczki i instaluje ją dopiero po potwierdzeniu. Paczka o tym samym identyfikatorze
zastępuje poprzednią wersję. Dodatki usuwa się w Ustawienia → Dodatki albo w oknie Program → „Dodatki…”.

Przykłady: `docs/przyklady/nocny-granat/` (skórka – same zmienne), `docs/przyklady/standard-2-6-modern/`
(skórka z pełnym arkuszem: kompozycja Standard „2.6-modern” z AQQ-RS na klasach okien Hejki, z wariantem
dotykowym w `@media (pointer: coarse)`; to źródło wbudowanej skórki „Standardowy” – własną skórkę najwygodniej
zacząć od kopii tego katalogu ze zmienionym identyfikatorem) i `docs/przyklady/emotki-kropki/` (emotikony). Paczkę
z katalogu robi `python3 -I tools/pack-addon.py <katalog> <paczka.hjk>` (albo dowolny program do ZIP).

## Opis `addon.json`

```json
{
  "format": 1,
  "kind": "skin",
  "id": "nocny-granat",
  "name": "Nocny granat",
  "version": "1.0",
  "author": "Imię Nazwisko",
  "description": "Krótki opis widoczny w instalatorze.",
  "license": "CC-BY-4.0"
}
```

| Pole | Wymagane | Znaczenie |
|---|---|---|
| `format` | tak | wersja formatu – dziś `1` |
| `kind` | tak | `skin`, `emoticons`, `sounds` albo `plugin` |
| `id` | tak | identyfikator i nazwa katalogu: małe litery a–z, cyfry, `-`, `_`, do 64 znaków; `standard` jest zarezerwowany |
| `name` | tak | nazwa, do 64 znaków |
| `version`, `author`, `description`, `license` | nie | do 32, 128, 1024 i 64 znaków |

Do tego część zależna od rodzaju (niżej). Plik w UTF-8, do 256 KiB.

## Skórka (`"kind": "skin"`)

```json
"skin": {
  "variables": { "--hk-bg": "#0d1b2a", "--hk-accent": "#4fd1c5" },
  "stylesheet": "skin.css",
  "contract": 1
}
```

- **`variables`** – wartości zmiennych CSS programu. Nazwy tylko `--hk-…`. Najważniejsze: `--hk-bg` (tło okien),
  `--hk-bg-deep` (tło pól i pasków), `--hk-menubar-top`/`--hk-menubar-bot` (pasek menu), `--hk-card`,
  `--hk-card-border` (ramki), `--hk-group-top`/`--hk-group-bot` (nagłówki grup), `--hk-accent`,
  `--hk-accent-muted` (wyróżnienia), `--hk-fg`, `--hk-muted`, `--hk-dim` (tekst), `--hk-error`, `--hk-online`,
  `--hk-offline`, `--hk-font` (czcionka). Wartość bez `;`, `{`, `}`, `<`, `>`, `\`, `@` i bez `url(`, do 200 znaków.
  Barwy części okien (od 0.2.1 – dawniej wpisane w reguły programu): `--hk-line` (linie oddzielające paski),
  `--hk-hover`, `--hk-row-hover` (wskazanie w menu i na liście), `--hk-pick` (pozycja wybrana), `--hk-shadow`,
  `--hk-backdrop` (cień, tło pod oknem dialogowym), `--hk-link`, `--hk-notice-bg` (tło komunikatu),
  `--hk-avatar-fg`/`--hk-avatar-bg` (awatar zastępczy), `--hk-chatty`, `--hk-away`, `--hk-xa`, `--hk-busy`
  (kropki stanów), `--hk-scroll-thumb`/`--hk-scroll-track` (paski przewijania), `--hk-console-bg`,
  `--hk-xml-in`, `--hk-xml-out` (konsola XML).
- **`stylesheet`** – opcjonalny arkusz CSS (do 256 KiB) dokładany do każdego okna. Obrazki tylko z katalogu
  skórki: `background: url(obrazki/tlo.png)` (PNG, GIF, JPEG, WebP, SVG; do 1 MiB, razem do 4 MiB) – program
  wstawia je do arkusza. **Niedozwolone:** `@import`, adresy z sieci i bezwzględne, znak `\` (wpisz sam znak
  zamiast sekwencji ucieczki). Komentarze `/* */` są usuwane.

Skórka musi mieć zmienne albo arkusz. Wbudowana skórka „Standardowy” to wygląd domyślny.

**Wygląd systemowy.** Użytkownik może wyłączyć skórki (Ustawienia → Skórki → „Wygląd systemowy (bez skórki)”
albo Program → Wygląd systemowy). Wtedy ani zmienne, ani arkusz skórki nie trafiają do okien: barwy, czcionka
i kontrolki są systemowe, jasne albo ciemne według systemu. Wybrana skórka zostaje zapamiętana i wraca po
wyłączeniu wyglądu systemowego; zainstalowanie i włączenie skórki z instalatora też go wyłącza.

### Kontrakt skórek (wersja 1)

Kontrakt to spis tego, czego skórka może używać: okna, części (klasy i identyfikatory), stany i zmienne.
Źródłem jest plik programu `app/ui/skin-contract.json` (te same dane czyta program i testy); ten rozdział go
streszcza. W obrębie wersji kontraktu program tylko dodaje części; zmiana nazwy albo usunięcie części oznacza
nową wersję, a stara nazwa działa jeszcze co najmniej przez jedno wydanie.

- **Wersja**: `"contract": 1` w części `skin` (brak = 1). Skórka z wyższą wersją jest odrzucana z komunikatem
  „wymaga nowszej wersji programu”.
- **Części spoza kontraktu** – instalator nie odrzuca skórki (CSS i tak pominie nieznane klasy), ale ostrzega, że
  może przestać działać po aktualizacji programu. Własne klasy i identyfikatory skórki (np. w szablonach) zaczynaj
  od `sk-` – nie są ostrzeżeniem i nie zderzą się z programem.
- **Okno** rozpoznasz po atrybucie `<html data-hk-window="…">`, np. `[data-hk-window="chat"] .msg { … }`. Dawne
  klasy `body` (w nawiasie) działają do końca wersji 1.

| Okno | `data-hk-window` | Dawna klasa `body` |
|---|---|---|
| okno główne – lista kontaktów i widok „Czaty” | `list` | – |
| okno rozmów z zakładkami (rozmowy i pokoje) | `chat` | `.chat-window` |
| Ustawienia | `settings` | `.settings-window` |
| Historia (archiwum rozmów) | `archive` | `.archive-window` |
| konsola XML | `console` | `.console-window` |
| wizytówka | `vcard` | `.vcard-window` |
| Dodatki | `addons` | `.addons-window` |
| instalacja dodatku | `install` | `.install-window` |
| dymek powiadomienia | `popup` | `.toast` |
| lista zablokowanych | `blocked` | `.blocked-window` |
| przeglądarka usług | `disco` | `.room-window` |
| wyszukiwanie kontaktów | `search` | `.room-window` |
| certyfikat serwera | `cert` | `.room-window` |
| rejestracja w usłudze | `register` | `.room-window` |
| zadania (import, eksport) | `tasks` | `.room-window` |
| import i eksport kontaktów | `impexp` | `.room-window` |
| ulubione pokoje | `favorites` | `.room-window` |
| dołącz do pokoju | `room-join` | `.room-window` |
| utwórz pokój | `room-create` | `.room-window` |
| konfiguracja pokoju | `room-config` | `.room-window` |

**Części:**

- Wszystkie okna: `.button` (przycisk), `.card` (karta (ramka z tłem)), `.avatar` (awatar albo jego zastępstwo),
  `.status-dot` (ikona stanu; stan w atrybucie data-status), `.popup` (menu podręczne), `.tooltip` (podpowiedź),
  `.menu` (menu z paska menu), `.menu-title` (tytuł menu w pasku), `.menu-items` (lista pozycji menu), `.notice`
  (komunikat w oknie), `#notices` (miejsce komunikatów), `.emoticon` (emotka w tekście), `.link` (odnośnik w tekście).
- Okno główne (`list`): `#top` (góra okna: pasek menu, widoki, karta konta), `#menubar` (pasek menu), `#tabs` (pasek
  widoków (Kontakty, Czaty)), `#me` (karta konta), `.me-name` (nazwa konta na karcie), `.me-state` (nazwa stanu na
  karcie), `.me-account` (opis na karcie), `.me-resources` (odnośnik „Zasoby”), `#list` (lista kontaktów), `#groups`
  (grupy listy), `.group` (grupa), `.group-head` (nagłówek grupy), `.group-toggle` (znak zwinięcia grupy),
  `.group-name` (nazwa grupy), `.group-count` (licznik (dostępni/wszyscy)), `.group-empty` (napis „Brak kontaktów”),
  `.contact` (kontakt), `.contact-text` (nazwa i opis kontaktu), `.contact-name` (nazwa kontaktu), `.contact-status`
  (opis kontaktu), `#seek` (pole „Znajdź kontakt”), `#rooms-view` (widok „Czaty”), `.rv-list` (lista pokoi),
  `#statusbar` (pasek stanu kont), `.account-state` (stan jednego konta w pasku).
- Okno rozmów (`chat`): `#room-head` (temat pokoju), `#middle` (wiadomości i uczestnicy), `#messages` (wiadomości),
  `.msg` (wiadomość), `.msg-head` (nagłówek wiadomości), `.msg-who` (nadawca), `.msg-time` (czas), `.msg-body`
  (treść), `#occupants` (uczestnicy pokoju), `#occupants-head` (nagłówek uczestników), `#occupant-list` (lista
  uczestników), `.occ-nick` (pseudonim uczestnika), `#bottom` (zakładki, pole wpisywania i pasek narzędzi), `#tabs`
  (pasek zakładek), `#tab-strip` (zakładki), `.tab` (zakładka), `.tab-name` (nazwa zakładki), `.tab-close` (zamknięcie
  zakładki), `#tab-list` (przycisk listy zakładek), `#input` (pole wpisywania), `#toolbar` (pasek narzędzi),
  `#chatbar` (pasek stanu rozmowy), `#typing` (stan pisania rozmówcy), `#last-time` (czas ostatniej wiadomości),
  `#emots` (wybór emotki), `.emots-tabs` (zestawy emotek), `.emots-grid` (emotki zestawu), `#action-list` (centrum
  akcji – lista).
- Historia (`archive`): `#peers` (rozmówcy), `#days` (dni), `#view-head` (nagłówek dnia), `#messages` (wiadomości
  dnia), `#archive-bar` (pasek wyszukiwania i przycisków), `.msg` (wiadomość), `.msg-head` (nagłówek wiadomości),
  `.msg-who` (nadawca), `.msg-peer` (rozmówca (przy wynikach szukania)), `.msg-time` (czas), `.msg-body` (treść).

**Stany:** `.selected` (pozycja zaznaczona (kontakt, wiersz)), `.active` (zakładka albo widok wybrany), `.open` (menu
rozwinięte), `.picked` (pozycja wybrana w liście), `.checked` (pozycja menu zaznaczona), `.unread` (zakładka z
nieprzeczytanymi), `.vip` (kontakt ważny), `.placeholder` (napis zastępczy (np. „Wpisz opis…”)), `.in` (wiadomość
przychodząca), `.out` (wiadomość wychodząca), `.system` (komunikat programu albo pokoju), `.history` (wiadomość z
historii), `.next` (kolejna wiadomość tej samej osoby (do 5 minut)), `.mobile` (ekran dotykowy (na <html>)),
`[data-status]` (stan: available, chatty, away, extended_away, busy, unavailable, connecting), `[data-hk-window]`
(okno (na <html>), nazwy z „windows”), `[data-hk-appearance]` (wygląd systemowy (na <html>) – arkusz skórki wtedy nie
działa), `.found` (wiadomość znaleziona (Historia)).


## Zestaw emotikon (`"kind": "emoticons"`)

```json
"emoticons": [
  { "codes": [":)", ":-)"], "image": "usmiech.png" },
  { "codes": ["<3"], "text": "❤️" }
]
```

Każda emotka ma od 1 do 10 wyzwalaczy (1–16 znaków, bez odstępów) i **albo** obrazek `image` (PNG, GIF,
JPEG, WebP, SVG; do 256 KiB, razem do 8 MiB), **albo** tekst `text` (do 16 znaków, np. znak Unicode). Do 1000
emotek. W oknie wyboru wstawiany jest pierwszy wyzwalacz. Zestawów może być włączonych kilka – kolejność
(priorytet) ustala się w Ustawienia → Emotikony.

## Zestaw dźwięków (`"kind": "sounds"`)

```json
"sounds": { "message_in": "wiadomosc.ogg", "contact_online": "dostepny.ogg" }
```

Pliki OGG, MP3 albo WAV, do 2 MiB każdy. Zdarzenia: `message_first` (pierwsza wiadomość w rozmowie),
`message_in`, `message_out`, `room_in`, `room_out` (pokoje rozmów), `contact_online`, `auth_request`,
`notification`. Zestaw nie musi mieć wszystkich – brakujące gra zestaw wbudowany.

## Ograniczenia paczki

Paczka do 32 MiB, do 512 plików, plik po rozpakowaniu do 8 MiB, całość do 64 MiB. Ścieżki tylko względne:
bez `..`, liter dysków, plików ukrytych (z kropką na początku), nazw urządzeń Windows (`con`, `nul`, `com1`…)
i plików różniących się tylko wielkością liter; w nazwach litery, cyfry, `.`, `_`, `-` i spacja. ZIP bez
szyfrowania i bez ZIP64, metody „bez kompresji” albo deflate. Paczka, która nie spełnia tych warunków albo
odwołuje się do brakującego pliku, nie jest instalowana – instalator podaje powód.
