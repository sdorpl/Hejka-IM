# Dodatki Hejka IM – format dla autorów

Hejka IM ma cztery rodzaje dodatków: **skórki**, **zestawy emotikon**, **zestawy dźwięków** i **wtyczki**
(skrypt z uprawnieniami – osobny opis w `Hejka-IM-SDK/docs/WTYCZKI.md`, https://github.com/sdorpl/Hejka-IM-SDK). Dodatek to katalog
z plikiem `addon.json` i plikami, do których opis się odwołuje. Do rozpowszechniania pakuje się go w **paczkę
`.hjk`**, czyli zwykłe archiwum ZIP (odpowiednik paczek `.aqq`). Pliki mogą leżeć w korzeniu archiwum albo
w jednym katalogu najwyższego poziomu (spakowany katalog dodatku).

Paczkę instaluje się z menu Program → „Zainstaluj dodatek z pliku…”, w Ustawienia → Dodatki, upuszczając ją na
okno programu albo podając przy uruchomieniu (`hejka-im paczka.hjk`). Ustawienia → Dodatki działają wszędzie,
także w programie z Flatpaka, AppImage i na Androidzie: plik wybiera się w oknie wyboru plików systemu.
Instalator pokazuje opis paczki i instaluje ją dopiero po potwierdzeniu. Paczka o tym samym identyfikatorze
zastępuje poprzednią wersję. Dodatki usuwa się w Ustawienia → Dodatki (tam prowadzi też Program → „Dodatki…”).

Przykłady: `docs/przyklady/nocny-granat/` (skórka – same zmienne), `docs/przyklady/standard-2-6-modern/`
(skórka z pełnym arkuszem: kompozycja Standard „2.6-modern” z AQQ-RS na klasach okien Hejki, od wersji 1.1
zbliżona do kompozycji Standard AQQ 3.0, z wariantem dotykowym w `@media (pointer: coarse)`; to źródło wbudowanej skórki „Standardowy” – własną skórkę najwygodniej
zacząć od kopii tego katalogu ze zmienionym identyfikatorem), `docs/przyklady/linie/` (skórka z szablonami HTML:
szkielety okna głównego i rozmów, grupy jako linie, dymki, menu kompaktowe w wariancie `submenus`) i `docs/przyklady/emotki-kropki/` (emotikony).
Wszystkie skórki z `docs/przyklady/` są wbudowane w program (także `srebrna-7`, `standard-0-3`, `neonowa`,
`rozana`, `grafitowa`); paczka o tym samym identyfikatorze zastępuje wbudowaną w tej samej albo nowszej wersji. Paczkę
z katalogu robi `python3 -I tools/pack-addon.py <katalog> <paczka.hjk>` (albo dowolny program do ZIP).
Plik `.prepend` w katalogu wtyczki JS wskazuje skrypt wstawiany w paczce przed jej skrypt (np. `js/hejka-ui.js` z SDK).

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

Od programu 0.9.29 (starszy program te pola pomija):

- **`languages`** (dodatek każdego rodzaju) – tłumaczenia w paczce: kod języka → plik `.json`, np.
  `{ "en": "lang/en.json" }`. Do 32 języków, plik do 512 KiB; polski nie ma pliku.
- **`group_calls`** (wtyczka sieci API 3 z funkcjami `calls` i `rooms`) – `{ "max": 3 }` albo `{ "max": 4 }`: rozmowy
  grupowe w konferencjach i najwięcej osób.

Opis obu – SDK, `docs/WTYCZKI.md`.

Od programu 0.9.30: **`account`** (wtyczka sieci API 3) – `{ "windows": ["add", "edit"] }`: okna konta, które wtyczka
pokazuje zamiast programu (`add`, `register`, `edit`, `password`, `remove`). Opis – SDK, `docs/WTYCZKI.md`.

## Skórka (`"kind": "skin"`)

```json
"skin": {
  "variables": { "--hk-bg": "#0d1b2a", "--hk-accent": "#4fd1c5" },
  "stylesheet": "skin.css",
  "preview": { "list": "podglad/lista.png", "chat": "podglad/rozmowa.png" },
  "icons": { "state-available": "ikony/dostepny.png", "settings": "ikony/ustawienia.png" },
  "compact_menu": "tabs",
  "recolor": true,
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
  `--hk-xml-in`, `--hk-xml-out` (konsola XML). Układ telefonu (nowy interfejs, od 0.9.7 – etap 12d):
  `--hk-m-bar-bg` (pasek widoku), `--hk-m-row-height` (wiersz listy), `--hk-m-touch` (cel dotyku),
  `--hk-m-primary-bg`/`--hk-m-primary-fg` (akcja główna) – bez nich program bierze wartości z barw skórki.
- **`stylesheet`** – opcjonalny arkusz CSS (do 256 KiB) dokładany do każdego okna. Obrazki tylko z katalogu
  skórki: `background: url(obrazki/tlo.png)` (PNG, GIF, JPEG, WebP, SVG; do 1 MiB, razem do 4 MiB) – program
  wstawia je do arkusza. **Niedozwolone:** `@import`, adresy z sieci i bezwzględne, znak `\` (wpisz sam znak
  zamiast sekwencji ucieczki). Komentarze `/* */` są usuwane.
- **`templates`** – opcjonalne szablony HTML części okien i szkielety okien: nazwa z kontraktu → plik `.html`
  z paczki (opis niżej, „Szablony HTML”).
- **`preview`** – opcjonalne zrzuty ekranu do podglądu na stronie Ustawienia → Skórki (jak „Rodzaj podglądu”
  w kompozycjach AQQ): `list` – okno listy kontaktów, `chat` – okno rozmowy; plik PNG, JPEG albo WebP z paczki,
  do 1 MiB (rodzaj rozpoznawany po zawartości, nie po nazwie). Wygodny rozmiar – zrzut okna w skali 1:1 (np.
  310×640 i 460×340); strona pokazuje go pomniejszonego do 250×290. Inny rodzaj niż `list` / `chat`, brak pliku
  albo plik, który nie jest obrazkiem – odmowa instalacji. Zrzuty w tym samym układzie co skórki wbudowanej robi
  `tools/skin-previews.sh -b <program> <katalog skórki>` (Linux, Xvfb, serwer testowy – zapisuje
  `podglad/lista.png` i `podglad/rozmowa.png` w katalogu skórki).
- **`icon_set`** – **zestaw ikon skórki**: katalog w paczce (np. `"ikony"`) z plikami nazwanymi jak w spisie
  „Ikony” (kontrakt niżej): `<nazwa>.svg`, `<nazwa>.png` albo (od 0.9.22) `<nazwa>.gif` (np. `ikony/state-away.svg`,
  `ikony/view-contacts.png`) – bez wypisywania każdej w manifeście. Gdy jest kilka plików o tej samej nazwie,
  wygrywa SVG, potem PNG, potem GIF; pliki o innych nazwach są pomijane. Ikon, których zestaw nie ma, program
  bierze z zestawu skórki domyślnej („Standardowy” – ikony wbudowane), więc zestaw może być niepełny. Wymagania
  co do plików – jak w `icons` niżej. Ścieżka spoza paczki, katalog bez żadnej ikony albo błędny plik – odmowa
  instalacji. Od 0.9.22 zestaw zmienia też (starszy program te pliki pomija):
  - **ikony dodatków** – podkatalog nazwany identyfikatorem dodatku z jego `addon.json` (`gg`, `irc`, `emlan`,
    `discord`…), a w nim plik o nazwie klucza ikony: stan sieci z `protocol.icons` (np. `ikony/gg/available.png`,
    `ikony/discord/away.gif`) albo ikona własna z `plugin.icons` (np. `ikony/gg/cmd-roulette.svg`). Dodatku nie
    musi być w programie – ikony czekają na jego instalację. SVG ma tu te same reguły co w paczce dodatku (do
    64 KiB, bez skryptów i odwołań na zewnątrz). Najwyżej 32 dodatki po 64 ikony.
  - **ikonę okien i zasobnika** (tylko komputer) – `app.png` i `tray.png`: kwadratowy PNG o boku 16–512 pikseli,
    do 64 KiB. Bez `tray.png` zasobnik ma ikonę z `app.png`. Ikona aplikacji na Androidzie się nie zmienia.

  Punkt wyjścia do rysowania: Ustawienia → Dodatki → strona skórki → **„Zapisz szablon ikon…”** (komputer) zapisuje
  bieżące ikony programu i zainstalowanych dodatków pod nazwami, których szuka zestaw.
- **`icons`** – pojedyncze ikony (także obok `icon_set` – nadpisują zestaw): nazwa ze spisu „Ikony” → plik PNG (do 64 KiB), SVG
  (do 16 KiB) albo – od 0.9.22, starszy program taką skórkę odrzuca – GIF (do 64 KiB, 64×64 pikseli i 100 klatek)
  z paczki, rozpoznawany po zawartości; ruchomy GIF przy wyłączonych animacjach stoi na pierwszej klatce; wspólny limit obrazków skórki. SVG: korzeń `<svg>`
  z kwadratowym `viewBox`, bez `<script>`, `<style>`, `<foreignObject>`, `<image>`, `<use>`, odnośników (`href`)
  i atrybutów `on…`. Ikona skórki zastępuje wbudowaną i jest rysowana
  w swoich kolorach (tak jak kolorowe ikony wbudowane; do 0.9.33 wbudowane akcje były maską w kolorze tekstu); kolorystyka jej nie zmienia. Od 0.9.34 SVG,
  w którym każdy kolor to `currentColor`, jest rysowany jako maska w kolorze tekstu (wzór: skórka „Różana”); starszy program pokaże go na czarno. Najlepiej
  SVG; PNG w 96×96 – telefon rysuje ikony na ok. 80–100 pikseli ekranu, więc plik 16×16 albo 32×32 jest tam rozmyty
  (paleta 256 barw z przezroczystością trzyma rozmiar w kilku KiB). Na ekranach do 150% skali program sam
  zmniejsza PNG większe niż 48 px do 32 px (po wydaniu 0.9.34). Nieznana nazwa, plik spoza paczki, inny
  rodzaj albo SVG z zabronionymi częściami – odmowa instalacji. Wszystkie ikony wbudowane na jednej stronie
  (do porównania) – `python3 -I tools/icon-sheet.py`. W arkuszu ikonę dostaniesz też przez `var(--hk-icon-<nazwa>)`, a element z atrybutem
  `data-icon` ma ją w `::before` (np. `[data-icon="settings"]::before { width: 20px; height: 20px }`).
- **`compact_menu`** – układ menu kompaktowego (styl okna głównego „Kompaktowy”): `tabs` (brak) – zakładki
  „Program”, „Kontakty”, „Pomoc” u góry menu; `submenus` – pozycje „Programu”, a „Kontakty” i „Pomoc” jako
  podmenu. Inna wartość – odmowa instalacji.
- **`frame`** – `true`: skórka rysuje **własną ramkę okien** (tylko komputer; na Androidzie okna nie mają
  ramki). Program wyłącza ramkę systemu i dokłada do okna pasek tytułu `#titlebar` (26 px: ikona
  `#titlebar-icon` – stan kontaktu w oknie głównym i rozmowy, tytuł `#titlebar-title`, miejsce na narzędzia
  `#titlebar-tools`, przyciski `#titlebar-buttons` z `#titlebar-min`, `#titlebar-max`, `#titlebar-close`) i
  krawędzie `.resize-edge[data-dir=…]` do zmiany rozmiaru; okno rośnie o pasek i obramowanie 1 px. Przyciski
  wynikają z rodzaju okna (wzór: style ramek formularzy – okno dialogowe ma tylko ✕). Na `<html>`:
  `data-hk-frame` (styl ramki), `data-hk-active` (okno aktywne), `data-hk-maximized`. Ikony przycisków:
  `frame-minimize`, `frame-maximize`, `frame-restore`, `close`. Brak = ramka systemu. Inna wartość niż
  `true`/`false` – odmowa instalacji. Użytkownik może ramkę wyłączyć („Własna ramka okien” w „Dostosuj wygląd”);
  przy wyglądzie systemowym zawsze jest ramka systemu.
  Rogi ramki program zaokrągla sam (8 px; po zmaksymalizowaniu i bez kompozytora okien – proste). Inny promień:
  `html[data-hk-frame] { --hk-frame-radius: 4px }` w arkuszu skórki, `0px` – proste rogi; starsze programy to pomijają.
- **`frame_transparent`** – `true` (tylko z `frame: true`): ramka **częściowo przezroczysta**. Tło `<html>`
  staje się przezroczyste (`data-hk-transparent`), więc wszystko poza `<body>` – obramowanie, odstępy `<html>`
  (np. `html[data-hk-frame] { padding: 26px 6px 6px }`) i pasek tytułu, jeśli skórka nada mu kolor z
  przezroczystością – pokazuje to, co za oknem. Szkło, cień i zaokrąglone rogi skórka rysuje na `#frame-bg`
  (element na całe okno, pod treścią, np. `#frame-bg { background: rgba(160, 190, 220, .55);
  border-radius: 8px 8px 0 0 }`); okno zmaksymalizowane – `html[data-hk-maximized]`. Na Linuksie przezroczystość
  wymaga kompozytora okien (bez niego przezroczyste miejsca są czarne). W KDE Plasma na Waylandzie program rozmywa
  tło pod szkłem (okno bez marginesu cienia, rogi 8 px; siłę ustawia system) – gdzie indziej widać je ostro, więc
  szkło musi być czytelne i bez rozmycia. Inna wartość niż `true`/`false` albo
  `true` bez `frame` – odmowa instalacji.
- **`frame_shadow`** – cień ramki w px (0–32, tylko z `frame_transparent: true`): okno jest o tyle większe
  z każdej strony, a ramka, pasek tytułu, strefy zmiany rozmiaru i `#frame-bg` leżą o tyle do środka (zmienna
  `--hk-sh`, `data-hk-shadow` na `<html>`). Cień skórka rysuje na `#frame-bg` przez `box-shadow` (domyślny –
  miękki, czarny), np. `#frame-bg { box-shadow: 0 2px 10px rgba(0, 0, 0, .55) }`; nie ustawia `inset`
  ani `margin` tego elementu. Okno zmaksymalizowane – bez cienia (`--hk-sh: 0px`). Kliknięcia w cień trafiają do
  okna (nie przechodzą do okna pod spodem), strefy zmiany rozmiaru sięgają 4 px w cień. Inna wartość albo cień
  bez `frame_transparent` – odmowa instalacji.
- **Zastępczy awatar** – własny rysunek zamiast znaku programu: plik w katalogu skórki i reguła
  `.avatar { background: var(--hk-avatar-bg) url("awatar.svg") center / cover no-repeat; }`. Rysuj na kwadracie, z treścią
  w kole wpisanym (awatary mogą być okrągłe), czytelnie przy 30 px. Wzór: `docs/przyklady/linie/awatar.svg`.
- **`avatar`** – kształt awatarów: `square` (brak) albo `circle` (koło, `data-hk-avatar="circle"`). Awatar ma
  zawsze proporcje **1:1**: rozmiar wyznacza `width`, wysokość program liczy sam (`aspect-ratio`), obrazek
  wypełnia kwadrat (przycięty, wyśrodkowany). Inna wartość – odmowa instalacji.
- **`recolor`** – `false` blokuje suwaki kolorystyki w oknie „Dostosuj wygląd” (np. skórka z grafikami, które
  po przebarwieniu wyglądałyby źle); brak = `true`.
- **`options`** – własne ustawienia skórki (do 32), które użytkownik zmienia w oknie „Dostosuj wygląd” na
  zakładce „Aktywna skórka”. Każde: `id` (małe litery, cyfry i `-`, od litery, do 32 znaków), `label` (napis,
  do 80 znaków), `type` – `bool` (pole „włącz / wyłącz”, `default`: `true` / `false`) albo `choice` (lista,
  `choices`: 2–16 pozycji `{ "id", "label" }`, `default`: identyfikator pozycji; brak = pierwsza). W oknach
  program daje na `<html>` atrybut `data-hk-skin-<id>` o wartości `on` / `off` albo identyfikatora wyboru –
  arkusz skórki go czyta:

  ```json
  "options": [
    { "id": "tlo", "label": "Tło okien", "type": "choice", "default": "plaskie",
      "choices": [ { "id": "plaskie", "label": "Płaskie" }, { "id": "rozjasnione", "label": "Rozjaśnione u góry" } ] },
    { "id": "dymki-z-lewej", "label": "Wszystkie dymki po lewej stronie", "type": "bool", "default": false }
  ]
  ```
  ```css
  [data-hk-skin-tlo="rozjasnione"] #messages { background: radial-gradient(…); }
  [data-hk-skin-dymki-z-lewej="on"] .msg.out { align-self: flex-start; }
  ```

  Wartości są zapamiętywane osobno dla każdej skórki (po aktualizacji skórki zostają; wartość, której nowa
  wersja nie zna, wraca do domyślnej). Powtórzony `id`, nieznany `type`, zły `default` albo pusta lista wyboru –
  odmowa instalacji. Przy wyglądzie systemowym opcje skórki nie działają. Przykład – skórka „Linie”.
- **`sound_set`** – **dźwięki skórki**: katalog w paczce (np. `"dzwieki"`) z plikami nazwanymi jak zdarzenia
  dźwiękowe – `<zdarzenie>.ogg`, `.mp3` albo `.wav` (zdarzenia i limity – „Zestaw dźwięków” niżej), np.
  `dzwieki/message_in.ogg`. Skórka nie musi mieć wszystkich: czego nie ma, gra zestaw domyślny (tony
  wbudowane), a dźwięk zestawu wybranego przez użytkownika ma pierwszeństwo przed dźwiękiem skórki. Użytkownik
  może dźwięki skórki wyłączyć (Ustawienia → Dźwięki → „Dźwięki skórki”). Katalog bez żadnego dźwięku, ścieżka
  spoza paczki albo plik za duży – odmowa instalacji. Przykład – „Srebrna 7”.
- **`suggests`** – polecane zestawy, które pasują do skórki: `{ "emoticons": "<id>", "sounds": "<id>" }`
  (identyfikatory dodatków, oba pola opcjonalne). Gdy użytkownik włącza skórkę (Ustawienia → Skórki albo
  instalator z „Używaj tej skórki”), a polecany zestaw jest zainstalowany i jeszcze nie używany, program pyta,
  czy włączyć go też (emotikony – na początek listy zestawów, dźwięki – jako zestaw). Zestawów, których nie ma,
  program nie pobiera i o nie nie pyta. Zły identyfikator albo inne pole – odmowa instalacji. Przykład – skórka
  „Linie” poleca emotki „Kropki”.
- **`splash`** – ekran powitalny przy starcie programu (jak ekran powitalny kompozycji AQQ), pokazywany, gdy
  użytkownik włączy Ustawienia → Ogólne → „Pokazuj ekran powitalny” (domyślnie wyłączone; tylko komputer):

  ```json
  "splash": { "image": "powitanie/powitanie.png",
              "text": { "x": 154, "y": 198, "color": "#4f5f70", "size": 9, "bold": false } }
  ```

  `image` – obrazek PNG, JPEG albo WebP z paczki (do 1 MiB); okno ma jego rozmiar (większy niż 800×600 –
  pomniejszony). `text` (opcjonalne) – napis „Hejka IM <wersja>”: położenie w pikselach obrazka (`x`, `y`,
  0–2000, domyślnie 12), kolor `#rgb` / `#rrggbb` (domyślnie czarny), rozmiar 8–24 pt (domyślnie 10), `bold`.
  Ekran zamyka się po 2,2 s, kliknięciem albo klawiszem. Zły obrazek, ścieżka spoza paczki, wartość poza
  zakresem albo inne pole – odmowa instalacji. Przykład – skórka „Linie”.
- **`contract`** – wersja kontraktu skórek, według której skórka powstała (brak = 1; opis niżej).

Skórka musi mieć zmienne, arkusz albo szablony. Wbudowana skórka „Standardowy” to wygląd domyślny.

**Wygląd systemowy.** Użytkownik może wyłączyć skórki (Ustawienia → Skórki → „Wygląd systemowy (bez skórki)”
albo Program → Wygląd systemowy). Wtedy ani zmienne, ani arkusz skórki nie trafiają do okien: barwy, czcionka
i kontrolki są systemowe, jasne albo ciemne według systemu. Wybrana skórka zostaje zapamiętana i wraca po
wyłączeniu wyglądu systemowego; zainstalowanie i włączenie skórki z instalatora też go wyłącza.

**Dostosuj wygląd.** Przycisk „Dostosuj…” na stronie Skórki otwiera okno z opcjami, które działają
z każdą skórką (własna ramka – tylko ze skórką, która ją ma):

- **Styl okna głównego** – *Normalny* (pasek menu i pasek widoków) albo *Kompaktowy* (pasek menu znika, na
  początku paska widoków jest przycisk `#compact-btn` z ikoną stanu, który otwiera menu kompaktowe
  `#compact-menu`; na `<html>` – `data-hk-main-style="normal|compact"` i `data-hk-compact-menu="tabs|submenus"`).
  Domyślnie: na komputerze Normalny, na Androidzie Kompaktowy. Skórka stylizuje przycisk, menu i zakładki
  `.compact-tabs` (napis `.compact-label` jest domyślnie ukryty – skórka może go pokazać). Trzeci styl,
  *Hybrydowy* (`hybrid`), działa tylko z własną ramką: pasek widoków `#tabs` przechodzi do paska tytułu
  (`#titlebar-tools`), a pasek menu zostaje; bez własnej ramki program używa stylu Normalnego.
- **Własna ramka okien** – włącza albo wyłącza ramkę skórki (`frame`); bez niej okna mają ramkę systemu.
  Zmiana działa od razu, bez ponownego uruchomienia.
- **Kolorystyka** – barwa (0–359°), nasycenie i jasność (−100…100 %). Program przelicza kolory skórki przed
  wysłaniem do okien: wartości zmiennych, wartości deklaracji arkusza (`#rgb`, `#rrggbb`, z kryciem, `rgb()` /
  `rgba()` z liczbami; selektory bez zmian) i obrazki PNG z arkusza i szablonów. Odcienie szarości (tekst, cienie,
  maski) zostają bez zmian, inne formaty obrazków i kolory nazwane (`red`) też. Skórka może to zablokować
  (`recolor: false`); przy wyglądzie systemowym kolorystyka nie działa.

### Szablony HTML

Skórka może zmienić nie tylko kolory, ale i **budowę** części okien – jak szablony kompozycji AQQ (wzór: kompozycja
Standard „2.6-modern” AQQ-RS – `Contacts/Body.htm`, `Item.htm`, `Group.htm`, `Message/in.htm`…). Szablony podaje
`skin.templates` (nazwa z kontraktu → plik `.html` z paczki):

```json
"skin": {
  "stylesheet": "skin.css",
  "templates": { "group": "szablony/grupa.html", "chat-body": "szablony/rozmowa.html" }
}
```

```html
<!-- szablony/grupa.html – grupa jako linia z nazwą pośrodku -->
<div class="sk-linia">
  <span class="sk-kreska"></span>
  <span class="group-name" data-hk-action="toggle-group">{{name}} {{count}}</span>
  <span class="sk-kreska"></span>
</div>
```

- **Dwa rodzaje.** *Fragmenty* (kontakt, grupa, wiadomość) program powiela dla każdej pozycji; do elementu
  głównego dokłada klasy części i stanów (`contact`, `selected`, `msg`, `in`…), więc arkusz skórki i program
  znajdą je zawsze. *Szkielety* (`list-body`, `chat-body`) zmieniają układ całego okna: każde miejsce
  `<hk-slot name="…">` z kontraktu musi wystąpić – program przenosi w nie swoje elementy (listę, pole wpisywania,
  paski), które działają jak zawsze. Korzeń szkieletu dostaje klasę `skeleton` (kolumna wypełniająca okno),
  a `<html>` – atrybut `data-hk-skeleton`.
- **Znaczniki** `{{nazwa}}` – w tekście i w atrybutach `class`, `title`, `alt`, `aria-label`, `data-*`. Program
  wstawia zawsze **tekst** (znaki `<`, `&`, `{{` z wiadomości nie są HTML ani znacznikiem). Części, które
  program buduje sam (ikona stanu, opis i treść z emotkami i odnośnikami, awatar), mają miejsca `<hk-slot>`.
- **Akcje** zamiast skryptów: `data-hk-action="toggle-group"` itp. (spis przy szablonie). Kliknięcia, dwukliki
  i menu elementu głównego obsługuje program jak w oknie bez szablonu.
- **Szablony wbudowane** (`app/ui/templates/` w źródłach programu) są wzorem i rezerwą: szablon, którego skórka nie
  podała, jest wbudowany. Szkieletów wbudowanych nie ma – układem domyślnym jest okno programu.
- **Dozwolone:** elementy `div`, `span`, `p`, `b`, `i`, `u`, `s`, `strong`, `em`, `small`, `br`, `hr`, `img`, `ul`,
  `ol`, `li`, `header`, `footer`, `section`, `nav`, `aside`, `main`, `article`, `time`, `hk-slot`; atrybuty
  `class`, `id` (tylko `sk-…`), `title`, `alt`, `aria-label`, `aria-hidden`, `data-*`, `data-hk-action`, `src`
  w `img` (plik z paczki, względem katalogu szablonu – program wstawia go jako `data:`). Każdy element zamknięty
  (`<br>`, `<hr>`, `<img>` – bez zamknięcia), wartości atrybutów w cudzysłowie, w tekście `&amp;` i `&lt;`.
  Dokładnie jeden element główny. Komentarze `<!-- -->` i odstępy między znacznikami są pomijane.
- **Niedozwolone** (instalator odrzuca skórkę z nazwą pliku i wierszem): `script`, `style`, `iframe`, `form`,
  `link`, `a` i inne elementy spoza listy, atrybuty `on…`, `style`, `href`, obrazki spoza paczki, nieznane
  znaczniki, miejsca i akcje, brak wymaganego znacznika albo miejsca. Limity: 16 KiB na szablon, 32 szablony,
  zagnieżdżenie 32, 512 węzłów, 64 znaczniki; obrazki szablonów liczą się do 4 MiB skórki.
- **Odporność.** Szablon zainstalowanej skórki, który uszkodzi się na dysku, zastępuje wbudowany (komunikat
  w oknie głównym); błąd przy budowie pojedynczej pozycji – ta pozycja z szablonu wbudowanego.

### Okna wtyczek w skórkach (od programu 0.9.20)

Wtyczka może wystawić **kontrakt swoich okien** (`ui-contract.json`): zmienne, części, stany i hooki – fragmenty, które
skórka może zbudować po swojemu. Zobaczysz go w Ustawienia → Dodatki → strona wtyczki, „Dla twórców skórek”; „Zapisz
kontrakt…” daje plik. Skórka odpowiada sekcją najwyższego poziomu `plugins` – **obok** `skin`, bo starszy program
nieznane sekcje pomija, a nieznane pole w `skin` odrzuca:

```json
"plugins": {
  "panel": {
    "contract": 1,
    "sheet": "wtyczki/panel.css",
    "templates": { "role-row": "wtyczki/rola.html" },
    "variables": { "role-bg": "#13283d", "role-gap": "12px" }
  }
}
```

- Klucz to identyfikator wtyczki, `contract` – wersja jej kontraktu, dla której robiłeś skórkę. Wtyczki, której
  użytkownik nie ma, program nie szuka.
- **Zmienne** podajesz krótką nazwą; w arkuszu to `var(--px-<wtyczka>-<nazwa>)`. Rodzaje: `color`, `length`, `number`,
  `font`, `image` (`url(plik.png)` z paczki skórki). Zła wartość jest pomijana z ostrzeżeniem.
- **Arkusz** celuje w `[data-hk-part="<wtyczka>.<część>"]`, `[data-hk-state~="<stan>"]`, `[data-hk-view="<widok>"]`
  i własne klasy `sk-…` z szablonów. Program sam ogranicza go do okien tej wtyczki, a jego reguły wygrywają
  z jej wyglądem domyślnym – `!important` nie jest potrzebne. Części spoza kontraktu – ostrzeżenie w instalatorze.
- **Szablony** hooków – te same zasady co wyżej („Szablony HTML”); znaczniki, miejsca (`content`, `image`, `toggle`,
  `menu`, `handle`) i akcje (`select`, `menu`, `toggle`, `open`) podaje kontrakt. Bez wymaganego znacznika albo
  z nieznanym – przy tej samej wersji kontraktu instalator odrzuca skórkę, przy innej szablon jest pomijany i widać
  wygląd wtyczki.
- **Animacje**: `@keyframes <wtyczka>-…`, do 10 s i 20 powtórzeń; bez końca (`infinite`) tylko w selektorze
  z `[data-hk-busy]` (czekanie). Przy ograniczeniu ruchu w systemie program je wyłącza.

Przykład: `docs/przyklady/nocny-granat/` ubiera okno przykładowej wtyczki „Panel klubu” z SDK. Podgląd bez
instalowania – ze skórką i bez niej:

```bash
UI=../Hejka-IM-SDK/examples/panel SKIN=moja-skorka tools/view-preview/shot.sh widok.json zrzut.png
hejka-view-check --ui ../Hejka-IM-SDK/examples/panel --skin moja-skorka   # same ostrzeżenia i błędy
```

<!-- kontrakt:początek -->
### Kontrakt skórek (wersja 1)

Kontrakt to spis tego, czego skórka może używać: okna, części (klasy i identyfikatory), stany, zmienne i szablony
HTML. Źródłem jest plik programu `app/ui/skin-contract.json` (te same dane czytają program i testy); ten rozdział
powstaje z niego (`tools/skin-contract-doc.py`). W obrębie wersji kontraktu program tylko dodaje; zmiana nazwy albo
usunięcie oznacza nową wersję, a stara nazwa działa jeszcze co najmniej przez jedno wydanie.

- **Wersja**: `"contract": 1` w części `skin` (brak = 1). Skórka z wyższą wersją jest odrzucana z komunikatem „wymaga
  nowszej wersji programu”.
- **Części spoza kontraktu** – instalator nie odrzuca skórki (CSS i tak pominie nieznane klasy), ale ostrzega, że może
  przestać działać po aktualizacji programu. Własne klasy i identyfikatory skórki (np. w szablonach) zaczynaj od `sk-`
  – nie są ostrzeżeniem i nie zderzą się z programem.
- **Okno** rozpoznasz po atrybucie `<html data-hk-window="…">`, np. `[data-hk-window="chat"] .msg { … }`. Dawne klasy
  `body` (w ostatniej kolumnie) działają do końca wersji 1.

| Okno | `data-hk-window` | Dawna klasa `body` |
|---|---|---|
| okno główne – lista kontaktów i widok „Czaty” | `list` | – |
| okno rozmów z zakładkami (rozmowy i pokoje) | `chat` | `.chat-window` |
| Ustawienia | `settings` | `.settings-window` |
| Archiwum rozmów | `archive` | `.archive-window` |
| konsola XML | `console` | `.console-window` |
| wizytówka | `vcard` | `.vcard-window` |
| instalacja dodatku | `install` | `.install-window`, `.addons-window` |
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
| Dostosuj wygląd | `appearance` | `.appearance-window` |
| Transfery plików | `transfers` | `.transfers-window` |
| forma doręczenia wysyłanych plików | `delivery` | `.delivery-window` |
| edytor własnego awatara | `avatar` | `.avatar-window` |
| własne awatary kont | `profile-avatar` | `.profile-avatar-window` |
| widoki dodatków (ustawienia, listy, kreatory) | `plugin-view` | `.plugin-view-window` |
| zgoda na położenie dla dodatku i odnośnik do mapy w rozmowie | `location` | `.location-window` |

**Części:**

- Wszystkie okna: `.button` (przycisk), `.card` (karta (ramka z tłem)), `.avatar` (awatar albo jego zastępstwo),
  `.status-dot` (ikona stanu; stan w atrybucie data-status), `.popup` (menu podręczne), `.tooltip` (podpowiedź),
  `.menu` (menu z paska menu), `.menu-title` (tytuł menu w pasku), `.menu-items` (lista pozycji menu), `.notice`
  (komunikat w oknie), `#notices` (miejsce komunikatów), `.emoticon` (emotka w tekście), `.link` (odnośnik w tekście),
  `.skeleton` (korzeń szkieletu okna ze skórki (flex w kolumnie, wypełnia okno)), `#titlebar` (pasek tytułu własnej
  ramki (skin.frame; rysuje program, wysokość stała – 26 px)), `#titlebar-icon` (ikona okna w pasku tytułu (ikona
  stanu – okno główne: własny, rozmowa: rozmówcy)), `#titlebar-title` (tytuł okna), `#titlebar-tools` (przyciski
  programu w pasku tytułu (styl Hybrydowy okna głównego: menu kompaktowe, widoki)), `#titlebar-buttons` (przyciski
  ramki), `#titlebar-min` (przycisk „Minimalizuj”), `#titlebar-max` (przycisk „Maksymalizuj” / „Przywróć”),
  `#titlebar-close` (przycisk „Zamknij”), `.resize-edge` (strefa zmiany rozmiaru na krawędzi albo w rogu (data-dir:
  North, SouthEast…)), `#frame-bg` (tło ramki pod treścią okna (skin.frame; przy skin.frame_transparent – miejsce na
  szkło, zaokrąglenia)), `.avatar-img` (element z awatarem jako obrazkiem tła (klasa empty – bez awatara, znak
  zastępczy)), `.swipe-host` (pojemnik wiersza przesuwanego palcem (position: relative)), `.swipe-under` (tło akcji
  spod przesuwanego wiersza (.swipe-right – w prawo, .swipe-left – w lewo, .warn – usuwanie)), `.swipe-label` (ikona
  (data-icon) i napis akcji na .swipe-under), `.sheet-layer` (warstwa arkusza od dołu nad oknem (nowy interfejs
  telefonu): tło i arkusz; klasa closing – zamykanie), `.sheet-scrim` (przyciemnione tło pod arkuszem (dotknięcie
  zamyka)), `.touch-sheet` (arkusz od dołu (menu kompaktowe – .menu-sheet, menu kontekstowe – .action-sheet)),
  `.menu-sheet` (arkusz menu kompaktowego (na .touch-sheet)), `.sheet-handle` (uchwyt arkusza (przeciągnięcie w dół
  zamyka)), `.sheet-body` (przewijana treść arkusza), `.sheet-head` (nagłówek arkusza: awatar ze stanem, nazwa, stan,
  opis (menu – „Ja”, menu kontekstowe – obiekt)), `.sheet-avatar-box` (awatar z ikoną stanu w nagłówku arkusza),
  `.sheet-avatar` (awatar w nagłówku arkusza (też .avatar)), `.sheet-title` (nazwa i opis w nagłówku arkusza),
  `.sheet-name` (nazwa w nagłówku arkusza), `.sheet-sub` (stan i adres w nagłówku arkusza), `.sheet-desc` (opis (albo
  treść wiadomości) w nagłówku arkusza), `.sheet-edit` (przycisk „Zmień opis…” w nagłówku arkusza menu),
  `.sheet-states` (rząd przycisków stanu w arkuszu menu (wybrany – .active; w środku .status-dot)), `.sheet-accounts`
  (wybór konta, którego dotyczy stan (kilka kont; wybrane – .active)), `.sheet-quick` (siatka szybkich poleceń arkusza
  (4 przyciski)), `.quick-icon` (ikona szybkiego polecenia (data-icon)), `.quick-label` (napis szybkiego polecenia),
  `.has-sub` (pozycja menu z podmenu (w arkuszu – sekcja rozwijana w miejscu)), `.action-sheet` (Arkusz akcji na
  telefonie (nowy interfejs): zastępuje menu kontekstowe; razem z .touch-sheet), `.object-head` (Nagłówek obiektu w
  arkuszu akcji (awatar ze stanem, nazwa, stan albo adres, opis albo treść); razem z .sheet-head), `.sheet-chips`
  (Rząd szybkich wyborów w arkuszu akcji (reakcje na wiadomość); wybrany – .active), `.sheet-list` (Lista pozycji
  arkusza akcji (te same co w menu kontekstowym); podmenu – .sheet-list.sub), `.sub-wrap` (Pozycja z podmenu w arkuszu
  akcji; rozwinięta – .open), `.danger` (Pozycja niszcząca w arkuszu akcji (usuń, wycofaj)), `.undo-bar` (Pasek
  „Cofnij” po usunięciu wiersza przesunięciem (nowy interfejs telefonu); napis – .undo-text, przycisk – .undo-button),
  `.undo-text` (Napis paska „Cofnij”), `.undo-button` (Przycisk „Cofnij”), `.row-more` (Przycisk „⋮” w wierszu na
  telefonie (oba interfejsy) – otwiera menu wiersza jak przytrzymanie), `.popup-head` (Nagłówek obiektu w zwykłym menu
  na telefonie (razem z .object-head i .sheet-head)), `.sheet-tip` (Wiersz z podpowiedzi kontaktu w nagłówku menu na
  telefonie (autoryzacja, zasoby, dopiski wtyczek)), `.m-root` (korzeń układu telefonu okna (nowy interfejs, etap 12d;
  mobile.js) – pasek widoku i poziomy; okno ma klasę m-built na <body>), `.m-bar` (pasek widoku układu telefonu: „‹”,
  tytuł, akcje, „⋮”), `.m-bar-back` („‹” paska widoku – Wstecz (cofa poziom, na dnie zamyka okno)), `.m-bar-title`
  (tytuł paska widoku (bieżący poziom)), `.m-bar-tools` (akcje paska widoku (do dwóch ikon i „⋮”)), `.m-bar-action`
  (akcja ikonowa paska widoku (data-icon; „⋮” – też .m-bar-more)), `.m-bar-more` („⋮” paska widoku – pozostałe
  polecenia w arkuszu akcji), `.m-bar-search` (pole szukania w pasku widoku (zamiast tytułu, po dotknięciu lupy)),
  `.m-levels` (pojemnik poziomów widoku), `.m-level` (poziom widoku (przewijany; widoczny tylko bieżący)), `.m-list`
  (lista układu telefonu), `.m-row` (wiersz listy (56–72 px)), `.m-row-icon` (ikona wiersza (data-icon) w kółku),
  `.m-row-avatar` (awatar wiersza (też .avatar)), `.m-row-text` (tytuł i podtytuł wiersza), `.m-row-title` (tytuł
  wiersza), `.m-row-sub` (podtytuł wiersza), `.m-row-end` (koniec wiersza: przełącznik, „⋮”, „›”), `.m-row-more` („⋮”
  wiersza – menu jak przytrzymanie), `.m-row-chevron` („›” wiersza otwierającego poziom), `.m-switch` (przełącznik w
  wierszu), `.m-empty` (pusta lista: napis i przycisk akcji), `.m-empty-action` (przycisk akcji pustej listy),
  `.m-primary-box` (miejsce akcji głównej u dołu poziomu), `.m-primary` (akcja główna (przycisk na całą szerokość)),
  `.m-fab` (pływający przycisk akcji głównej), `.m-ask` (arkusz pytania (na .touch-sheet; formularz jak w oknie
  pytania)), `.ask-choices` (lista gotowych wartości w pytaniu (np. zapamiętane opisy); napis – .ask-choices-label),
  `.ask-choices-label` (napis listy gotowych wartości), `.ask-choice` (gotowa wartość do dotknięcia), `.m-snack`
  (krótki komunikat w oknie z układem telefonu (z .undo-bar i .snackbar)), `.m-row-disabled` (wiersz listy wyłączony
  (wyszarzony, bez działania)), `.m-section` (nagłówek sekcji listy układu telefonu (np. „Ostatnie rozmowy”)),
  `.m-layer` (warstwa na cały ekran z paskiem widoku (formularz, wybór kontaktu; etap 12d R1)), `.m-layer-body`
  (przewijana treść warstwy na cały ekran), `.m-bar-text` (akcja paska z napisem zamiast ikony (np. „Dodaj”; też
  .m-bar-action)), `.m-form` (formularz na cały ekran (warstwa; etykiety nad polami 48 px, wykonanie w pasku)),
  `.m-pick` (wybór kontaktu (warstwa): pole szukania/adresu, ostatnie rozmowy, kontakty), `.m-pick-head` (góra wyboru
  kontaktu: napis, pole, konta, błąd), `.m-pick-note` (napis nad polem wyboru kontaktu (np. co jest udostępniane)),
  `.m-pick-field` (pole „Szukaj albo wpisz adres”), `.m-pick-error` (błąd wpisanego adresu), `.m-pick-typed` (wiersz
  wpisanego adresu (druga droga wyboru)), `.m-chips` (rząd żetonów wyboru (np. konto)), `.m-chip` (żeton wyboru;
  wybrany – aria-checked=true), `.m-wizard` (kreator krokowy na cały ekran (okno dialog; kreator konta, rejestracja na
  serwerze)), `.m-progress` (pasek postępu kreatora), `.m-progress-fill` (wypełnienie paska postępu kreatora),
  `.m-wiz-nav` („Wstecz”/„Anuluj” kreatora – na telefonie ukryte (zastępuje je „‹” paska)), `.m-actions` (przyciski
  okna wtyczki u dołu na całą szerokość (domyślny – w kolorze akcji głównej)), `.m-row-error` (wiersz listy z błędem –
  podtytuł w kolorze błędu (etap 12d R2)), `.m-row-wrap` (wiersz listy z tytułem zawijanym (np. błąd źródła
  powiadomień)), `.m-row-progress` (pasek postępu w wierszu listy (transfery plików)), `.m-reorder` (lista
  przestawiana (też .m-list): uchwyt „≡” i „Wyżej/Niżej” w „⋮”), `.m-reorder-row` (wiersz listy przestawianej (też
  .m-row)), `.m-handle` (uchwyt „≡” wiersza listy przestawianej – przeciąganie palcem), `.m-dragging` (wiersz
  przestawiany w trakcie przeciągania), `.m-install` (instalator dodatku w układzie telefonu: opis paczki,
  uprawnienia, przełącznik), `.m-install-toggle` (przełącznik „Włącz po instalacji” instalatora), `.m-sort`
  (Sortowanie w układzie telefonu (warstwa z listami przestawianymi)).
- Okno `list`: `#top` (góra okna: pasek menu, widoki, karta konta), `#menubar` (pasek menu), `#tabs` (pasek widoków
  (Kontakty, Czaty, Powiadomienia)), `#compact-btn` (przycisk menu kompaktowego (ikona stanu; widoczny w stylu
  Kompaktowym)), `#compact-menu` (menu kompaktowe (Program, Kontakty, Pomoc)), `.compact-tabs` (zakładki menu
  kompaktowego), `#me` (karta konta), `.me-name` (nazwa konta na karcie), `.me-state` (nazwa stanu na karcie),
  `.me-account` (opis na karcie), `.me-resources` (odnośnik „Zasoby”), `.me-unread` (suma nieprzeczytanych na karcie),
  `#list` (lista kontaktów), `#pinned` (grupa „Przypięte” nad grupami listy (też .group, od 0.9.24)), `.pinned-row`
  (przypięta rozmowa (też .contact; klasy off – konto rozłączone, muted – wyciszony kanał, od 0.9.24)), `#groups`
  (grupy listy), `.group` (grupa), `.group-head` (nagłówek grupy), `.group-toggle` (znak zwinięcia grupy),
  `.group-name` (nazwa grupy), `.group-count` (licznik (dostępni/wszyscy)), `.group-vis` (kropka „Pokaż/Ukryj kontakty
  rozłączone” (akcja toggle-offline)), `.online-only` (grupa z samymi dostępnymi kontaktami (na .group-head)),
  `.group-empty` (napis „Brak kontaktów”), `.contact` (kontakt), `.contact-text` (nazwa i opis kontaktu),
  `.contact-name` (nazwa kontaktu), `.contact-status` (opis kontaktu), `.contact-tune` (słuchany utwór w miejscu opisu
  (span.contact-status.contact-tune, XEP-0118)), `#seek` (pole „Znajdź kontakt”), `#rooms-view` (widok „Czaty”),
  `.rv-list` (lista pokoi), `#statusbar` (pasek stanu kont), `.account-state` (stan jednego konta w pasku), `.me-body`
  (treść karty konta ze szablonu account (w programie display: contents)), `.tip-status` (opis w podpowiedzi),
  `.tip-tune` (słuchany utwór w podpowiedzi (tytuł, źródło, czas trwania)), `.register-dialog` (okno „Nowe konto na
  <serwer>” – formularz rejestracji konta z serwera), `img.captcha` (obrazek do przepisania (CAPTCHA) w formularzach z
  serwera (także okno „Transporty”)), `.tip-res` (połączenie (zasób) w podpowiedzi), `.rv-name` (nazwa pokoju w
  „Czatach”), `.rv-mark` (znaczek pokoju (hasło, obecność, stały)), `.rv-count` (liczba osób w pokoju), `.rv-folder`
  (wiersz folderu w „Czatach” (węzeł usługi pokoi, np. serwer Discorda; od 0.9.3)), `.rv-group` (nagłówek kategorii
  pokoi w „Czatach” (od 0.9.3)), `.rv-space` (przestrzeń sieci dodatku w „Czatach” – pigułka z −/+ (drzewo kanałów, od
  0.9.5; klasa folded)), `.rv-space-name` (nazwa przestrzeni), `.rv-fold` (znak −/+ zwijania przestrzeni), `.rv-badge`
  (plakietka nieprzeczytanych kanału (klasa mention – wzmianki „@N”)), `.rv-channel` (kanał w drzewie „Czatów”),
  `.rv-forum` (forum w drzewie „Czatów” (razem z .rv-channel)), `.rv-thread` (wątek w drzewie „Czatów” (wcięty)),
  `.rv-voice` (kanał głosowy w drzewie „Czatów” (bez wejścia)), `.rv-muted` (wyciszony kanał w drzewie „Czatów”),
  `.contact-jid` (JID pod nazwą kontaktu), `.contact-avatar` (awatar kontaktu na liście (też .avatar; klasa empty –
  bez awatara)), `.unread-count` (licznik nieprzeczytanych przy kontakcie), `.unread-mark` (znak nieprzeczytanej
  wiadomości w miejscu ikony stanu (też .status-dot, data-status="unread")), `.group-unread` (suma nieprzeczytanych w
  nagłówku grupy), `#events-view` (widok „Powiadomienia” (ostatnie rozmowy; etap 11)), `.ev-filter` (przełącznik
  „Wszystkie / Nieprzeczytane” (przyciski z klasą active)), `.ev-list` (lista wierszy widoku „Powiadomienia”),
  `.ev-name` (nazwa w wierszu), `.ev-time` (czas w wierszu), `.ev-preview` (początek ostatniej wiadomości),
  `.ev-account` (nazwa konta przy wierszu (kilka kont)), `.ev-icon` (ikona pokoju w wierszu (data-icon)), `.ev-empty`
  (napis „Brak powiadomień”), `.view-badge` (licznik nieodczytanych zdarzeń na przycisku widoku „Powiadomienia”),
  `#touch-nav` (dolny pasek widoków nowego interfejsu telefonu (wariant B): Menu, Kontakty, Czaty, Powiadomienia),
  `.touch-nav-item` (przycisk dolnego paska (data-tab; wybrany – .active)), `.touch-nav-menu` (przycisk „Menu” dolnego
  paska (ikona stanu)), `.touch-nav-pill` (pole ikony przycisku dolnego paska (z .view-badge przy Powiadomieniach)),
  `.touch-nav-label` (napis przycisku dolnego paska), `#touch-search` (lupa „Znajdź na liście” (nowy interfejs
  telefonu: na karcie „Ja” albo na pasku widoków)), `.compact-name` (nazwa konta na przycisku menu u góry (nowy
  interfejs telefonu, wariant A)), `.compact-state` (stan na przycisku menu u góry (wariant A)), `.sub-menu` (pozycja
  z podmenu w menu programu (w arkuszu – sekcja; rozwinięta – .open)), `#select-bar` (pasek trybu zaznaczania
  kontaktów na telefonie (✕, liczba, ⋮)), `#select-count` (liczba zaznaczonych kontaktów na pasku trybu zaznaczania).
- Okno `chat`: `#room-head` (temat pokoju), `#middle` (wiadomości i uczestnicy), `#messages` (wiadomości), `.msg`
  (wiadomość), `.msg-head` (nagłówek wiadomości), `.msg-who` (nadawca), `.msg-time` (czas), `.msg-body` (treść),
  `#occupants` (uczestnicy pokoju), `#occupants-head` (nagłówek uczestników), `#occupants-bar` (pasek nad listą
  uczestników (nagłówek i – na telefonie – „×”)), `#occupants-close` („×” zamykające panel uczestników na telefonie),
  `#occupant-list` (lista uczestników), `.occ-nick` (pseudonim uczestnika), `#bottom` (zakładki, pole wpisywania i
  pasek narzędzi), `#tabs` (pasek zakładek), `#tab-strip` (zakładki), `.tab` (zakładka), `.tab-name` (nazwa zakładki),
  `.tab-close` (zamknięcie zakładki), `#tab-list` (przycisk listy zakładek), `#input` (pole wpisywania), `#toolbar`
  (pasek narzędzi), `#chatbar` (pasek stanu rozmowy), `#typing` (stan pisania rozmówcy), `#last-time` (zegar – bieżąca
  godzina (do 0.9.20: czas ostatniej wiadomości)), `#msg-quick` (szybkie akcje wiadomości pod kursorem (tylko
  komputer)), `#emots` (wybór emotki), `.emots-tabs` (zestawy emotek), `.emots-grid` (emotki zestawu), `#action-list`
  (centrum akcji – lista), `.attachment` (karta pod wiadomością-odnośnikiem do pliku (nazwa, „Pobierz”, podgląd
  obrazka)), `.attachment-image` (podgląd obrazka z odnośnika), `.attachment-voice` (karta wiadomości głosowej
  (odtwarzacz)), `.voice-play` (przycisk odtwórz / wstrzymaj (klasa .playing w trakcie)), `.voice-bar` (słupek falki
  nagrania (wysokość – zmienna --level, odegrany – klasa .played)), `.voice-time` (czas nagrania „bieżący / całość”),
  `.film-stage` (kafelek filmu w wiadomości (karta .attachment.film; klasy: has-poster – jest klatka, loading,
  playing, film-loop – film bez dźwięku jak GIF)), `.film-play` (przycisk ▶ na kafelku filmu), `.film-time` (długość
  filmu (albo „GIF”) w rogu kafelka), `#camera` (zdjęcie z kamery na całe okno (podgląd .camera-stage, przyciski
  .camera-bar)), `.older-messages` (pasek starszych wiadomości z serwera sieci nad najstarszym wierszem (klasy
  loading, end, full, error)), `.new-messages` (kreska „Nowe wiadomości” przed pierwszą nieprzeczytaną wiadomością),
  `#touch-send` (Przycisk „Wyślij” obok pola pisania (nowy interfejs telefonu; poza nim ukryty)), `#conv-head`
  (nagłówek rozmowy (nowy widok rozmowy, [data-hk-conv]): awatar, nazwa, sieć, stan i akcje; klasy room, composing),
  `#conv-back` („‹” nagłówka – Wstecz (tylko telefon)), `#conv-context` („☰” nagłówka – szuflada rozmów i pokoi (tylko
  telefon)), `#conv-context-badge` (liczba nieprzeczytanych z pozostałych rozmów na „☰” (nowy interfejs telefonu;
  klasa fresh – sam znak „nowe”)), `.conv-nav` (przyciski „‹” i „☰” nagłówka), `#conv-avatar` (awatar rozmówcy albo
  znak pokoju z ikoną stanu), `.conv-room` (znak „#” pokoju w miejscu awatara), `#conv-info` (nazwa, sieć i stan w
  nagłówku), `#conv-title` (wiersz nazwy i sieci), `#conv-name` (nazwa rozmówcy albo pokoju), `#conv-net` (sieć
  rozmowy (XMPP, nazwa sieci z dodatku)), `#conv-sub` (stan i opis rozmówcy albo liczba uczestników i pseudonim w
  pokoju), `#conv-actions` (przyciski akcji nagłówka (data-tool: call, call-video, find, history, invite, room, vcard,
  occupants, omemo, lock, more)), `.conv-more` („⋯” – pozostałe polecenia rozmowy), `#context` (szuflada rozmów i
  pokoi na telefonie (z przyciemnionym tłem; klasa with-rail – z szyną kont)), `#context-rail` (szyna w szufladzie:
  konta, a w nowym interfejsie telefonu – „Wszystkie rozmowy” i przestrzenie), `#context-tree` (treść szuflady: pokoje
  i rozmowy konta, wspólna lista rozmów albo drzewo kanałów), `.rail-item` (konto na szynie (klasa active – wybrane)),
  `.rail-badge` (liczba rozmów z nieprzeczytanymi przy koncie, wzmianek przy przestrzeni (klasa fresh – sama kropka
  „nowe”)), `.rail-all` („Wszystkie rozmowy” na szynie szuflady (z .rail-item; nowy interfejs telefonu)), `.rail-line`
  (kreska szyny pod „Wszystkie rozmowy”), `.ctx-title` (nagłówek szuflady (konto; stary interfejs telefonu i kolumna
  drzewa na komputerze)), `.ctx-head` (nagłówek sekcji szuflady (Pokoje, Rozmowy) – pigułka jak nagłówek grupy; stary
  interfejs telefonu i komputer), `.ctx-bar` (nagłówek szuflady nowego interfejsu telefonu: tytuł, lupa i „＋” albo „⋯”
  serwera; przy szukaniu – pole), `.ctx-bar-title` (tytuł w nagłówku szuflady (z .ctx-sub – sieć serwera)), `.ctx-act`
  (przycisk nagłówka szuflady (lupa, „＋”, „⋯”, zamknięcie szukania)), `.ctx-find` (pole szukania w nagłówku szuflady),
  `.ctx-sec` (nagłówek sekcji (Nieprzeczytane, Otwarte, Ostatnie) albo kategorii (klasa fold) w nowym interfejsie
  telefonu), `.ctx-count` (liczba w nagłówku sekcji), `.ctx-row` (wiersz szuflady nowego interfejsu telefonu (klasy
  active, full – z początkiem wiadomości); podświetlenie bieżącej: zmienna --ctx-on), `.ctx-pic` (awatar ze stanem
  albo „#” (klasa room) w wierszu szuflady), `.ctx-av` (obrazek awatara w wierszu szuflady), `.ctx-end` (godzina i
  licznik z prawej strony wiersza), `.ctx-close` („×” zamknięcia otwartej rozmowy), `.ctx-item` (rozmowa albo pokój w
  szufladzie (klasy active, unread)), `.ctx-hash` (znak pokoju albo „＋” w wierszu szuflady), `.ctx-name` (nazwa w
  wierszu szuflady), `.ctx-sub` (drugi wiersz rozmowy w szufladzie: sieć, przestrzeń i ostatnia wiadomość),
  `.ctx-badge` (licznik nieprzeczytanych w wierszu szuflady (klasa fresh – sam znak „nowe”)), `.ctx-join` („Dołącz do
  pokoju…” w szufladzie), `.ctx-muted` (znak wyciszonego kanału (drzewo kanałów sieci z dodatku)), `.mention`
  (plakietka wzmianek „@N” w drzewie kanałów (z .ctx-badge)), `.thread` (wątek w drzewie kanałów (z .ctx-item)),
  `.voice` (kanał głosowy w drzewie kanałów (z .ctx-item; bez wejścia)), `.channel` (kanał w drzewie kanałów (z
  .ctx-item)), `.muted` (wyciszony kanał w drzewie kanałów (z .ctx-item)), `.occ-group` (nagłówek grupy uczestników
  według roli (klasa folded – zwinięta)), `.occ-aff` (znak przynależności uczestnika: ★ właściciel, ◆ administrator),
  `.occ-me` („(Ty)” przy własnym pseudonimie), `.day-sep` (kreska dnia przed pierwszą wiadomością dnia (nowy widok
  rozmowy)), `.msg-action-who` („* nadawca” akcji /me (wiadomość z klasą action)).
- Okno `archive`: `#peers` (rozmówcy), `#days` (dni), `#view-head` (nagłówek dnia), `#messages` (wiadomości dnia),
  `#archive-bar` (pasek wyszukiwania i przycisków), `.msg` (wiadomość), `.msg-head` (nagłówek wiadomości), `.msg-who`
  (nadawca), `.msg-peer` (rozmówca (przy wynikach szukania)), `.msg-time` (czas), `.msg-body` (treść).
- Okno `popup`: `.toast-body` (treść dymku ze szablonu toast (w programie display: contents)), `.toast-head` (nagłówek
  dymku: ikona, tytuł, zamknij), `.toast-title` (tytuł dymku), `.toast-text` (treść dymku), `#popup-close` (przycisk
  zamykania dymku).
- Okno `settings`: `.dashboard` (pulpit Ustawień (strona startowa z kategoriami)), `.category` (kategoria pulpitu:
  nagłówek h2 z ikoną i odnośniki do stron).
- Okno `transfers`: `.transfer` (transfer na liście; atrybut data-state: negotiation, active, finished, aborted,
  failure; klasa picked – zaznaczony), `.transfer-icon` (ikona kierunku albo rodzaju pliku), `.transfer-name` (nazwa
  pliku), `.transfer-state` (stan transferu), `.transfer-info` (rozmówca, rozmiar i prędkość), `#transfer-bar` (pasek
  przycisków pod listą).
- Okno `plugin-view`: `.plugin-view` (treść widoku; szkielet w atrybucie data-layout (sections, settings, form,
  master-detail, wizard)), `.view-header` (nagłówek okna (obrazek, tytuł, podtytuł; od 0.9.29 klasa with-banner i
  view-hooked, część i stan z kontraktu wtyczki)), `.view-banner` (baner nagłówka okna wtyczki (od 0.9.29)),
  `.view-section-nav` (nawigacja działów z boku), `.view-nav-group` (nagłówek grupy działów i uprawnień),
  `.view-section-title` (tytuł działu albo podstrony), `.view-crumbs` (okruszki podstrony), `.view-subtabs` (zakładki
  podstrony), `.view-count` (licznik działu albo elementu), `.view-list` (lista), `.view-item` (element listy),
  `.view-item-header` (nagłówek kategorii na liście), `.view-item-selected` (wyróżniony element listy), `.view-switch`
  (przełącznik), `.view-perm` (wiersz uprawnienia), `.view-tri` (trzy stany uprawnienia), `.view-card` (karta z
  tytułem), `.view-collapse` (zwijana grupa), `.view-notice` (ostrzeżenie), `.view-card-option` (wybór jako karta),
  `.view-savebar` (pasek niezapisanych zmian), `.view-changed` (pole zmienione, niezapisane), `.view-master` (lista
  układu master-detail), `.view-detail` (szczegóły układu master-detail), `.view-steps` (kroki kreatora).

**Stany:** `.selected` (pozycja zaznaczona (kontakt, wiersz)), `.active` (zakładka albo widok wybrany), `.open` (menu
rozwinięte), `.picked` (pozycja wybrana w liście), `.checked` (pozycja menu zaznaczona), `.unread` (zakładka, kontakt
albo nagłówek grupy z nieprzeczytanymi), `.some` („Zasoby” na karcie konta, gdy są inne połączenia (odnośnik)), `.vip`
(kontakt ważny), `.placeholder` (napis zastępczy (np. „Wpisz opis…”)), `.in` (wiadomość przychodząca), `.out`
(wiadomość wychodząca), `.system` (komunikat programu albo pokoju), `.notice-info` (wiersz informacji konferencji
sieci z wtyczki (od 0.9.21; także notice-join, notice-leave, notice-error)), `.kind-sms` (SMS przekazany przez sieć z
wtyczki (od 0.9.21; kind-system – wiadomość od samej sieci)), `.msg-kind` (znaczek „SMS” albo „Sieć” przed treścią
takiej wiadomości), `.history` (wiadomość z historii), `.delivered` (wiadomość wysłana, której doręczenie potwierdził
rozmówca (XEP-0184)), `.displayed` (wiadomość wysłana, którą rozmówca przeczytał (XEP-0333; gdy włączone)),
`.mentioned` (odebrana wiadomość w pokoju z naszym pseudonimem (od 0.9.29; wzmianka – ta sama reguła co licznik na
karcie)), `.edited` (wiadomość poprawiona przez nadawcę (XEP-0308; gdy włączone)), `.retracted` (wiadomość wycofana
przez nadawcę (XEP-0424; zamiast treści span.msg-retracted)), `.msg-quote` (cytat wiadomości, na którą odpowiada
wiadomość (XEP-0461) – na początku miejsca text; kliknięcie przewija do niej), `.failed` (wiadomość własna, której
sieć wtyczki nie wysłała), `.msg-failed` (powód niewysłanej wiadomości – pod treścią), `.msg-poll` (karta ankiety
sieci wtyczki w miejscu treści (.poll-question, przyciski .poll-answer – własny głos z klasą mine, .poll-votes,
.poll-info)), `.quoted` (wiadomość, do której przeszło kliknięcie cytatu (przez 2 s)), `.msg-reactions` (reakcje pod
treścią (XEP-0444; przyciski, własne – klasa mine; „☺+” – klasa react-add, w każdej wiadomości, na którą można
zareagować; bez reakcji pojemnik ma klasę add-only) – na końcu miejsca text), `.next` (kolejna wiadomość tej samej
osoby (do 5 minut)), `.mobile` (ekran dotykowy (na <html>)), `[data-status]` (stan: available, chatty, away,
extended_away, busy, unavailable, connecting), `[data-hk-window]` (okno (na <html>), nazwy z „windows”),
`[data-hk-appearance]` (wygląd systemowy (na <html>) – arkusz skórki wtedy nie działa), `.found` (wiadomość znaleziona
(Archiwum)), `[data-hk-plugin]` (okno widoku wtyczki: identyfikator dodatku (skórka celuje w nie sekcją „plugins”, od
0.9.20)), `[data-hk-view]` (widok wtyczki (razem z data-hk-plugin)), `[data-hk-part]` (część z kontraktu okien wtyczki
(wtyczka.nazwa)), `[data-hk-state]` (stany z kontraktu okien wtyczki (rozdzielone odstępem)), `[data-hk-busy]`
(czekanie na wtyczkę (tylko tu animacje bez końca)), `[data-hk-skeleton]` (okno ma szkielet ze skórki (na <html>)),
`[data-hk-frame]` (okno ma własną ramkę skórki (na <html>)), `[data-hk-active]` (okno aktywne: true, false (na <html>,
przy własnej ramce)), `[data-hk-maximized]` (okno zmaksymalizowane albo przyklejone do krawędzi ekranu (na <html>,
przy własnej ramce)), `[data-hk-transparent]` (ramka przezroczysta: tło <html> przezroczyste (na <html>,
skin.frame_transparent przy własnej ramce)), `[data-hk-rounded]` (program zaokrągla rogi ramki (na <html>): flat,
image; bez skin.frame_transparent, gdy okna mogą być przezroczyste), `[data-hk-shadow]` (okno z cieniem ramki (na
<html>, skin.frame_shadow); --hk-sh – margines cienia w px (0 po maksymalizacji)), `[data-hk-avatar]` (kształt
awatarów (na <html>): square, circle (wybór użytkownika albo skin.avatar); przy circle program ustawia oknom wtyczek
--hk-avatar-radius: 50%), `.nick-N` (kolor pseudonimu w pokoju: .nick-1 … .nick-24), `[data-hk-main-style]` (styl okna
głównego (na <html>): normal, compact), `[data-hk-compact-menu]` (układ menu kompaktowego (na <html>): tabs,
submenus), `[data-icon]` (ikona przed elementem (::before): nazwa z „Ikony”, obrazek w zmiennej --hk-icon-<nazwa>),
`[data-hk-opt-avatars]` (opcja awatarów na liście (na <html>): off, always, selected), `[data-hk-opt-empty-avatars]`
(puste awatary (na <html>): show, hide), `[data-hk-opt-avatar-shape]` (kształt awatarów wybrany w „Dostosuj wygląd”
(na <html>): skin, square, circle), `[data-hk-opt-jid]` (JID na liście (na <html>): off, always, selected),
`[data-hk-opt-header]` (karta konta nad listą (na <html>): on, off), `[data-hk-opt-contacts-button]` (przycisk
„Kontakty” na pasku widoków (na <html>): on, off), `[data-hk-opt-chat-statusbar]` (pasek stanu okna rozmowy (na
<html>): on, off), `[data-hk-opt-chat-tab-list]` (przycisk listy zakładek okna rozmowy (na <html>): on, off),
`[data-hk-conv]` (nowy widok rozmowy włączony (na <html> okna rozmowy i okna listy; Ustawienia → Rozmowa)), `.action`
(wiadomość-akcja /me (szablon message-info z klasami msg action in|out)), `.expanded` (temat pokoju rozwinięty do
wielu wierszy (nowy widok rozmowy)), `.folded` (grupa uczestników zwinięta), `.occupants-hidden` (kolumna uczestników
zwinięta przyciskiem „Uczestnicy” (na <body> okna rozmowy, komputer)), `.context-open` (szuflada rozmów otwarta (na
<body> okna rozmowy, telefon)), `.context-column` (kolumna drzewa kanałów widoczna obok rozmowy (na <body> okna
rozmowy, komputer)), `.context-hidden` (kolumna drzewa kanałów schowana „☰” (na <body> okna rozmowy, komputer)),
`.with-rail` (szuflada z szyną kont (rozmowy z kilku kont)), `.composing` (nagłówek rozmowy, gdy rozmówca pisze),
`.room` (nagłówek rozmowy w pokoju), `[data-hk-opt-effects]` (rozszerzone efekty wizualne – cienie, poświaty (na
<html>): on, off), `[data-hk-opt-glow]` (podświetlanie kontrolek pod kursorem (na <html>): on, off),
`[data-hk-opt-animations]` (animacje i przejścia (na <html>): on, off), `[data-hk-skin-*]` (opcje skórki ze
skin.options (na <html>): data-hk-skin-<id>="on|off|<wybór>"), `.touch-modern` (nowy interfejs telefonu (na <html>,
obok .mobile; tylko telefon z opcją „Nowy interfejs telefonu”) – części dotykowe stylować pod nim),
`[data-hk-touch-bar]` (pasek widoków nowego interfejsu telefonu (na <html>): bottom, top), `[data-hk-swipes]` (gesty
przesuwania nowego interfejsu telefonu (na <html>): on, off), `.touch-press` (element pod palcem (odpowiedź przy
dotknięciu, nowy interfejs telefonu)), `.swiping` (wiersz przesuwany palcem (transform ustawia program)), `.armed`
(przesunięcie za progiem – puszczenie wykona akcję (na wierszu i .swipe-under)), `.flicking` (Części okna idące za
palcem przy przełączaniu widoków (odchodzące i wchodzące), do końca dojazdu), `.view-slide-next` (Nieużywane od 0.9.20
– sąsiedni widok idzie za palcem (.flicking)), `.view-slide-prev` (Nieużywane od 0.9.20 – sąsiedni widok idzie za
palcem (.flicking)), `.view-in` (Widok (ramka albo warstwa widoków) wsuwany z prawej przy otwarciu), `.view-out`
(Widok wysuwany w prawo przy Wstecz), `[data-hk-low]` (niski ekran telefonu (na <html>; < 320 px, np. klawiatura przy
dzielonym ekranie) – program chowa paski), `.occupants-open` (panel uczestników pokoju otwarty na telefonie (na <body>
okna rozmowy)).

**Zmienne:** `--hk-sh` (margines cienia ramki w px (ustawia program, skórka tylko czyta; 0 bez cienia i po
maksymalizacji)), `--hk-frame-shadow` (cień ramki ze skin.frame_shadow (ustawia program, skórka tylko czyta)),
`--hk-frame-radius` (promień rogów nieprzezroczystej ramki okna (8px; 0px – proste rogi)), `--hk-frame-fill` (kolor
tła ramki pod zaokrąglonymi rogami (ustawia program, skórka tylko czyta)), `--hk-avatar-radius` (zaokrąglenie
elementów w kształcie awatara (ustawia program przy awatarach okrągłych: 50%, skórka tylko czyta)), `--hk-fs` (mnożnik
rozmiarów czcionek (ustawia program w wyglądzie systemowym według czcionki systemu, skórka tylko czyta; przy skórce
brak – 1)), `--hk-bg` (tło okien), `--hk-bg-deep` (tło pól i pasków), `--hk-menubar-top` (pasek menu – góra
gradientu), `--hk-menubar-bot` (pasek menu – dół gradientu), `--hk-card` (tło kart), `--hk-card-border` (ramki),
`--hk-group-top` (nagłówek grupy – góra gradientu), `--hk-group-bot` (nagłówek grupy – dół gradientu), `--hk-accent`
(wyróżnienie), `--hk-accent-muted` (wyróżnienie przygaszone), `--hk-unread` (znak i licznik nieprzeczytanych (tło;
napis biały)), `--hk-fg` (tekst), `--hk-muted` (tekst drugorzędny), `--hk-dim` (tekst przygaszony), `--hk-error`
(błąd), `--hk-online` (stan dostępny), `--hk-offline` (stan niedostępny), `--hk-font` (czcionka), `--hk-line` (linie
oddzielające paski), `--hk-hover` (wskazanie w menu), `--hk-row-hover` (wskazanie na liście), `--hk-pick` (pozycja
wybrana), `--hk-shadow` (cień), `--hk-backdrop` (tło pod oknem dialogowym), `--hk-link` (odnośnik), `--hk-notice-bg`
(tło komunikatu), `--hk-avatar-fg` (awatar zastępczy – znak), `--hk-avatar-bg` (awatar zastępczy – tło), `--hk-chatty`
(stan chętny do rozmowy), `--hk-away` (stan zaraz wracam), `--hk-xa` (stan nieosiągalny), `--hk-busy` (stan nie
przeszkadzać), `--hk-scroll-thumb` (pasek przewijania – suwak), `--hk-scroll-track` (pasek przewijania – tło),
`--hk-console-bg` (tło konsoli XML), `--hk-xml-in` (konsola – strofa przychodząca), `--hk-xml-out` (konsola – strofa
wychodząca), `--hk-m-bar-bg` (układ telefonu – tło paska widoku (domyślnie gradient paska menu)), `--hk-m-row-height`
(układ telefonu – najmniejsza wysokość wiersza listy (domyślnie 56px)), `--hk-m-touch` (układ telefonu – najmniejszy
cel dotyku (domyślnie 48px)), `--hk-m-primary-bg` (układ telefonu – tło akcji głównej (domyślnie --hk-accent)),
`--hk-m-primary-fg` (układ telefonu – napis akcji głównej (domyślnie --hk-bg-deep)), `--hk-m-section-fg` (układ
telefonu – nagłówek sekcji listy (domyślnie --hk-accent)).

**Szablony** (opis działania – „Szablony HTML” wyżej):

- `list-body` – szkielet okna `list`: szkielet okna głównego (wzór: Contacts/Body.htm); każde miejsce obowiązkowe poza
  „optional” (bez niego program wstawia element za wskazanym miejscem). Miejsca: `menu` (pasek menu (#menubar)),
  `views` (pasek widoków (#tabs)), `account` (karta konta (#me)), `notices` (komunikaty (#notices)), `auth` (prośby o
  autoryzację (#auth-requests)), `list` (lista kontaktów (#list)), `seek` (pole „Znajdź kontakt” (#seek)), `rooms`
  (widok „Czaty” (#rooms-view)), `events` (widok „Powiadomienia” (#events-view; nieobowiązkowe – brak: program wstawia
  go za widokiem „Czaty”)), `statusbar` (pasek stanu kont (#statusbar)). Nieobowiązkowe: `events`.
- `group` – fragment `list`: nagłówek grupy (wzór: Contacts/Group.htm); program dokłada klasę group-head, a w grupie z
  samymi dostępnymi kontaktami – także online-only, a z nieprzeczytanymi – unread. Znaczniki: `{{name}}` (nazwa
  grupy), `{{online}}` (dostępni), `{{total}}` (wszyscy), `{{count}}` („(dostępni/wszyscy)”), `{{switch}}` („-”
  rozwinięta, „+” zwinięta), `{{unread}}` (suma nieprzeczytanych kontaktów grupy (pusta – brak)). Akcje:
  `toggle-group` (kliknięcie zwija albo rozwija grupę), `toggle-offline` (kliknięcie pokazuje albo ukrywa niedostępne
  kontakty grupy (wzór: CC_GROUPVIS, „Pokaż/Ukryj kontakty rozłączone”)), `menu` (kliknięcie otwiera menu grupy).
  Wymagane: `name`.
- `contact` – fragment `list`: kontakt (wzór: Contacts/Item.htm); program dokłada klasy contact, selected, vip, unread
  i atrybuty data-account, data-jid. Znaczniki: `{{name}}` (nazwa kontaktu), `{{jid}}` (identyfikator), `{{state}}`
  (stan: available, chatty, away, extended_away, busy, unavailable), `{{state-name}}` (nazwa stanu po polsku),
  `{{status-text}}` (opis jako zwykły tekst), `{{unread}}` (liczba nieprzeczytanych wiadomości od kontaktu (pusta –
  brak; etap 11)). Miejsca: `state-icon` (ikona stanu (span.status-dot)), `jid` (JID pod nazwą (span.contact-jid) –
  brak, gdy równy nazwie; widoczność według opcji „Wyświetlaj identyfikator JID”), `status` (opis z emotkami
  (span.contact-status) albo, bez opisu, słuchany utwór (span.contact-status.contact-tune) – brak, gdy pusty albo
  wyłączony), `marks` (znaczki: czeka na autoryzację, „daj znać”), `avatar` (awatar kontaktu
  (span.avatar.contact-avatar; klasa empty – bez awatara)), `unread` (licznik nieprzeczytanych (span.unread-count) –
  brak, gdy nie ma; ikona stanu zamienia się wtedy w znak nieprzeczytanej (span.status-dot.unread-mark,
  data-status="unread")). Akcje: `open` (kliknięcie otwiera rozmowę), `menu` (kliknięcie otwiera menu kontaktu),
  `vcard` (kliknięcie otwiera wizytówkę), `avatar` (kliknięcie w awatar – wizytówka (jak vcard)). Wymagane: `name`.
- `contact-selected` – fragment `list`: kontakt zaznaczony (wzór: Contacts/Selected.htm); brak – szablon contact.
  Znaczniki: `{{name}}` (nazwa kontaktu), `{{jid}}` (identyfikator), `{{state}}` (stan: available, chatty, away,
  extended_away, busy, unavailable), `{{state-name}}` (nazwa stanu po polsku), `{{status-text}}` (opis jako zwykły
  tekst). Miejsca: `state-icon` (ikona stanu (span.status-dot)), `jid` (JID pod nazwą (span.contact-jid) – brak, gdy
  równy nazwie; widoczność według opcji „Wyświetlaj identyfikator JID”), `status` (opis z emotkami
  (span.contact-status) albo, bez opisu, słuchany utwór (span.contact-status.contact-tune) – brak, gdy pusty albo
  wyłączony), `marks` (znaczki: czeka na autoryzację, „daj znać”), `avatar` (awatar kontaktu
  (span.avatar.contact-avatar; klasa empty – bez awatara)). Akcje: `open` (kliknięcie otwiera rozmowę), `menu`
  (kliknięcie otwiera menu kontaktu), `vcard` (kliknięcie otwiera wizytówkę), `avatar` (kliknięcie w awatar –
  wizytówka (jak vcard)). Wymagane: `name`.
- `account` – fragment `list`: karta konta „Ja” nad listą (wzór: nagłówek Contacts/Body.htm); program dokłada klasę
  me-body; elementy karty to miejsca programu. Miejsca: `state-button` (przycisk stanu z ikoną (#me-state, otwiera
  menu stanu)), `name` (nazwa konta (#me-name)), `state-name` (nazwa stanu (#me-state-name)), `status` (opis –
  przycisk zmiany opisu (#me-status)), `resources` (odnośnik „Zasoby” (#me-resources)), `unread` (suma
  nieprzeczytanych wiadomości (#me-unread; kliknięcie – widok „Powiadomienia”) – ukryta, gdy zero). Wymagane:
  `state-button`, `name`, `status`.
- `tooltip` – fragment `list`: podpowiedź kontaktu (wzór: frmTooltip); program dokłada id tip i klasę tooltip.
  Znaczniki: `{{name}}` (nazwa kontaktu), `{{jid}}` (identyfikator), `{{state}}` (stan: available, chatty, away,
  extended_away, busy, unavailable), `{{state-name}}` (nazwa stanu po polsku), `{{status-text}}` (opis jako zwykły
  tekst), `{{subscription}}` (autoryzacja: Brak, Do, Od, Obustronna). Miejsca: `status` (opis (div.tip-status) i
  słuchany utwór (div.tip-tune) – brak, gdy puste), `resources` (napis „Zasoby:” i wiersze div.tip-res – brak, gdy
  kontakt nie ma połączeń). Wymagane: `name`.
- `room` – fragment `list`: pokój w widoku „Czaty”; program dokłada klasę picked i atrybut data-jid; kliknięcie
  zaznacza, dwuklik dołącza. Znaczniki: `{{name}}` (nazwa pokoju), `{{jid}}` (adres pokoju), `{{occupants}}` (liczba
  osób albo „?”). Miejsca: `marks` (znaczki: hasło, „jesteś w pokoju”, stały / tymczasowy (span.rv-mark)). Akcje:
  `join` (kliknięcie dołącza do pokoju). Wymagane: `name`.
- `event` – fragment `list`: wiersz widoku „Powiadomienia” (ponad wzór, etap 11): ostatnia rozmowa z kontaktem albo w
  pokoju albo inne zdarzenie; program dokłada klasy event-row, event-<rodzaj> (rozmowy: chat, room, private;
  zdarzenia: auth, auth-revoked, file-done, invite, online, error), event (inne zdarzenie), unread (nieprzeczytane
  albo nowe w pokoju), out (ostatnia wiadomość nasza), room (pokój, zaproszenie), picked (zaznaczony), muted (rozmowa
  wyciszona, od 0.9.34) i atrybuty data-account, data-jid, data-key; kliknięcie i Enter wykonują (otwierają rozmowę,
  okno dołączania, transfery…), prawy przycisk – menu. Znaczniki: `{{name}}` (nazwa kontaktu albo pokoju (błąd
  połączenia – adres konta)), `{{when}}` (czas ostatniej wiadomości: dziś „gg:mm”, wczoraj „wczoraj”, starsze – data),
  `{{text}}` (początek ostatniej wiadomości („Ja: …” dla wysłanej) albo opis zdarzenia), `{{kind}}` (rodzaj wiersza
  (jak w klasie event-<rodzaj>)), `{{unread}}` (liczba nieprzeczytanych (pusta – brak)). Miejsca: `icon` (ikona: stan
  kontaktu (span.status-dot), pokój albo rodzaj zdarzenia (span.ev-icon z data-icon)), `account` (nazwa konta
  (span.ev-account) – tylko przy kilku kontach), `count` (licznik nieprzeczytanych (span.unread-count) albo znak
  „nowe” pokoju (span.unread-count.fresh); zdarzenia – brak). Akcje: `open` (wykonuje (otwiera rozmowę albo
  zdarzenie)), `menu` (otwiera menu wiersza). Wymagane: `name`.
- `chat-body` – szkielet okna `chat`: szkielet okna rozmów (wzór: Message/body.htm i układ okna rozmowy); każde
  miejsce obowiązkowe poza „optional” (bez niego program wstawia element obok pola wpisywania). Miejsca: `notices`
  (komunikaty (#notices)), `head` (nagłówek rozmowy (#conv-head, nowy widok rozmowy; nieobowiązkowe – brak: program
  wstawia go przed tematem pokoju)), `topic` (temat pokoju (#room-head)), `messages` (wiadomości i uczestnicy
  (#middle)), `tabs` (pasek zakładek (#tabs)), `compose` (pasek odpowiedzi albo poprawki (#compose-note;
  nieobowiązkowe – brak: program wstawia go przed polem wpisywania)), `voice` (podgląd nagranej wiadomości głosowej
  przed wysłaniem (#voice-preview; nieobowiązkowe – brak: program wstawia go przed polem wpisywania)), `input` (pole
  wpisywania (#input)), `send` (przycisk „Wyślij” nowego interfejsu telefonu (#touch-send; nieobowiązkowe – brak:
  program wstawia go za polem wpisywania)), `toolbar` (pasek narzędzi (#toolbar)), `chatbar` (pasek stanu rozmowy
  (#chatbar)). Nieobowiązkowe: `head`, `compose`, `voice`, `send`.
- `message-in` – fragment `chat`: wiadomość przychodząca (wzór: Message/in.htm); program dokłada klasy msg, in,
  history, found, edited, retracted. Znaczniki: `{{name}}` (nadawca (nazwa kontaktu, „Ja”)), `{{jid}}` (identyfikator
  nadawcy), `{{time}}` (czas gg:mm:ss (w wynikach szukania Archiwum – z datą)), `{{date}}` („Dzisiaj”, „Wczoraj” albo
  dd.mm.rrrr). Miejsca: `text` (treść z emotkami i odnośnikami (bez opakowania)), `state-icon` (ikona stanu nadawcy
  (span.status-dot)), `peer` (rozmówca (span.msg-peer) – tylko w wynikach szukania Archiwum), `avatar` (awatar nadawcy
  (span.avatar.msg-avatar; klasa empty – bez awatara)). Wymagane: `text`.
- `message-out` – fragment `chat`: wiadomość wychodząca (wzór: Message/out.htm); program dokłada klasy msg, out,
  history, found, delivered, displayed, edited, retracted. Znaczniki: `{{name}}` (nadawca (nazwa kontaktu, „Ja”)),
  `{{jid}}` (identyfikator nadawcy), `{{time}}` (czas gg:mm:ss (w wynikach szukania Archiwum – z datą)), `{{date}}`
  („Dzisiaj”, „Wczoraj” albo dd.mm.rrrr). Miejsca: `text` (treść z emotkami i odnośnikami (bez opakowania)),
  `state-icon` (ikona stanu nadawcy (span.status-dot)), `peer` (rozmówca (span.msg-peer) – tylko w wynikach szukania
  Archiwum), `avatar` (awatar nadawcy (span.avatar.msg-avatar; klasa empty – bez awatara)). Wymagane: `text`.
- `message-in-next` – fragment `chat`: kolejna przychodząca od tej samej osoby, do 5 minut (wzór:
  Message/groupin.htm); brak – message-in; klasa next. Znaczniki: `{{time}}` (czas gg:mm:ss), `{{date}}` („Dzisiaj”,
  „Wczoraj” albo dd.mm.rrrr). Miejsca: `text` (treść z emotkami i odnośnikami (bez opakowania)). Wymagane: `text`.
- `message-out-next` – fragment `chat`: kolejna wychodząca, do 5 minut (wzór: Message/groupout.htm); brak –
  message-out; klasa next. Znaczniki: `{{time}}` (czas gg:mm:ss), `{{date}}` („Dzisiaj”, „Wczoraj” albo dd.mm.rrrr).
  Miejsca: `text` (treść z emotkami i odnośnikami (bez opakowania)). Wymagane: `text`.
- `room-message` – fragment `chat`: wiadomość w pokoju (wzór: Message/chat.htm); brak – message-in / message-out.
  Znaczniki: `{{name}}` (nadawca (nazwa kontaktu, „Ja”)), `{{jid}}` (identyfikator nadawcy), `{{time}}` (czas gg:mm:ss
  (w wynikach szukania Archiwum – z datą)), `{{date}}` („Dzisiaj”, „Wczoraj” albo dd.mm.rrrr), `{{nick-color}}` (klasa
  koloru pseudonimu: nick-1 … nick-24 (stała dla pseudonimu)), `{{direction}}` (in albo out). Miejsca: `text` (treść z
  emotkami i odnośnikami (bez opakowania)), `state-icon` (ikona stanu nadawcy (span.status-dot)), `peer` (rozmówca
  (span.msg-peer) – tylko w wynikach szukania Archiwum), `avatar` (awatar nadawcy (span.avatar.msg-avatar; klasa empty
  – bez awatara)). Wymagane: `text`.
- `room-message-next` – fragment `chat`: kolejna w pokoju od tego samego pseudonimu, do 5 minut (wzór:
  Message/chatgroup.htm); brak – room-message. Znaczniki: `{{time}}` (czas gg:mm:ss), `{{date}}` („Dzisiaj”, „Wczoraj”
  albo dd.mm.rrrr), `{{nick-color}}` (klasa koloru pseudonimu: nick-1 … nick-24 (stała dla pseudonimu)),
  `{{direction}}` (in albo out). Miejsca: `text` (treść z emotkami i odnośnikami (bez opakowania)). Wymagane: `text`.
- `message-info` – fragment `chat`: komunikat programu albo pokoju (wzór: Message/info.htm); program dokłada klasy
  msg, system. Znaczniki: `{{time}}` (czas gg:mm:ss), `{{date}}` („Dzisiaj”, „Wczoraj” albo dd.mm.rrrr). Miejsca:
  `text` (treść komunikatu). Wymagane: `text`.
- `occupant` – fragment `chat`: uczestnik pokoju; program dokłada klasy roli (moderator, participant, visitor) i me;
  dwuklik – rozmowa prywatna. Znaczniki: `{{nick}}` (pseudonim), `{{jid}}` (identyfikator (gdy pokój go ujawnia)),
  `{{role}}` (rola: moderator, participant, visitor), `{{role-name}}` (nazwa roli po polsku), `{{affiliation-name}}`
  (przynależność po polsku), `{{state}}` (stan: available, chatty, away, extended_away, busy, unavailable),
  `{{status-text}}` (opis jako zwykły tekst). Miejsca: `state-icon` (ikona stanu (span.status-dot)). Akcje: `open`
  (kliknięcie otwiera rozmowę prywatną), `menu` (kliknięcie otwiera menu uczestnika). Wymagane: `nick`.
- `toast` – fragment `popup`: dymek powiadomienia (wzór: frmInfoAlert); program dokłada klasę toast-body; kliknięcie w
  dymek otwiera rozmowę. Znaczniki: `{{title}}` (tytuł (nadawca)), `{{text}}` (treść jako zwykły tekst). Miejsca:
  `state-icon` (ikona (span.status-dot)), `close` (przycisk zamykania (#popup-close)). Wymagane: `title`, `text`,
  `close`.

**Ikony** (zmienna `--hk-icon-<nazwa>` z obrazkiem, atrybut `data-icon="<nazwa>"` – ikona w `::before`; zestaw
wbudowany – `app/ui/icons/`, podmiana – `skin.icons`; na kolorowym tle – kółka rozmowy, przyciski akcentu, „Zamknij”
ramki – jednobarwny znak `--hk-glyph-<nazwa>`, a przy ikonie skórki ona sama):

- Stany: `state-available` (stan „Połączony”), `state-chatty` (stan „Wolny”), `state-away` (stan „Oddalony”),
  `state-extended-away` (stan „Nieobecny”), `state-busy` (stan „Nie przeszkadzać”), `state-unavailable` (stan
  „Rozłączony”), `state-unknown` (stan nieznany (np. kontakt bez autoryzacji)), `state-connecting` (łączenie),
  `state-unread` (znak nieprzeczytanej wiadomości w miejscu ikony stanu kontaktu (etap 11)), `view-contacts` (pasek
  widoków: „Kontakty” (32 px, w swoich kolorach)), `view-rooms` (pasek widoków: „Czaty” – pokoje rozmów (32 px, w
  swoich kolorach)), `view-notifications` (pasek widoków: „Powiadomienia” – ostatnie rozmowy i zdarzenia (32 px, w
  swoich kolorach)).
- Akcje: `emoticons` (Emotki (pasek rozmowy)), `eraser` (Gumka – wyczyść okno rozmowy), `microphone` (Nagraj wiadomość
  głosową (pasek rozmowy)), `call` (Rozmowa głosowa (pasek rozmowy, menu kontaktu)), `call-video` (Rozmowa wideo
  (pasek rozmowy, menu kontaktu)), `call-end` (Zakończ albo odrzuć rozmowę (okno rozmowy audio/video)), `mic-off`
  (Wycisz mikrofon (okno rozmowy audio/video)), `camera` (Zrób zdjęcie i wyślij (okno rozmowy)), `camera-off` (Wyłącz
  kamerę (okno rozmowy audio/video)), `history` (Archiwum rozmów), `attention` (Poproś kontakt o uwagę (pasek
  rozmowy)), `contact-add` (Dodaj do listy kontaktów), `rooms` (Pokoje rozmów, widok „Czaty”), `frame-minimize` (Ramka
  okna: minimalizuj), `frame-maximize` (Ramka okna: maksymalizuj), `frame-restore` (Ramka okna: przywróć (okno
  zmaksymalizowane)), `tab-list` (Lista zakładek okna rozmów), `typing-active` (Rozmówca aktywny w rozmowie),
  `typing-composing` (Rozmówca pisze), `typing-paused` (Rozmówca przestał pisać), `typing-inactive` (Rozmówca
  nieaktywny), `typing-gone` (Rozmówca zamknął rozmowę), `vcard` (Wizytówka), `settings` (Ustawienia), `console`
  (Konsola XML), `services` (Przeglądarka usług), `transport` (Transporty (bramki do innych sieci)), `disconnect`
  (Rozłącz), `quit` (Zakończ program), `close` (Zamknij), `message` (Wiadomość, rozmowa), `favorite` (Ulubione),
  `search` (Szukaj), `block` (Zablokuj), `refresh` (Odśwież), `edit` (Zmień, edytuj), `copy` (Kopiuj), `delete`
  (Usuń), `up` (W górę), `down` (W dół), `open` (Otwórz), `save` (Zapisz), `help` (Pomoc), `about` (O programie),
  `addons` (Dodatki i wtyczki), `privacy` (Prywatność, lista zablokowanych), `notice-info` (Komunikat: informacja),
  `notice-warning` (Komunikat: ostrzeżenie), `notice-error` (Komunikat: błąd), `notice-wait` (Komunikat: trwa
  działanie), `notice-secure` (Komunikat: połączenie szyfrowane, certyfikat), `notice-ok` (Komunikat: gotowe),
  `account-add` (Dodaj konto), `advanced` (Zaawansowane), `command` (Komendy (Ad-Hoc)), `transfers` (Transfery
  plików), `avatar` (Awatar), `system-look` (Wygląd systemowy), `room-add` (Utwórz (nowy pokój)), `room-list` (Lista
  (pokoi)), `sort` (Sortowanie), `group-add` (Dodaj grupę), `collapse` (Zwiń i rozwiń grupy), `import-export` (Import
  i eksport), `mark-read` (Oznacz jako przeczytane), `reopen` (Przywróć zamknięte), `timer` (Ustawienia: automatyka),
  `language` (Ustawienia: język), `notify` (Powiadomienia), `keyboard` (Skróty klawiaturowe), `link` (Powiązania,
  odnośniki), `account` (Konto), `proxy` (Proxy, sieć), `skin` (Skórki), `sound` (Dźwięki), `settings-basic`
  (Ustawienia: podstawowe (32 px)), `settings-accounts` (Ustawienia: obsługa kont (32 px)), `settings-look`
  (Ustawienia: wygląd (32 px)).
<!-- kontrakt:koniec -->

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
`message_in`, `message_out`, `room_in`, `room_out` (pokoje rozmów), `attention` (rozmówca prosi o uwagę), `contact_online`, `auth_request`,
`notification`, `transfer` (nowy transfer pliku), `transfer_end` (zakończony transfer). Zestaw nie musi mieć wszystkich – brakujące gra zestaw wbudowany.

Zamiast spisu można podać **katalog** z plikami nazwanymi jak zdarzenia – `"sounds": "dzwieki"` i np.
`dzwieki/message_in.ogg`, `dzwieki/attention.wav` (pierwszy znaleziony z `.ogg`, `.mp3`, `.wav`; inne pliki
są pomijane). Katalog bez żadnego dźwięku albo plik za duży – odmowa instalacji.

Kolejność odtwarzania: dźwięk wybranego zestawu, gdy go nie ma – dźwięk skórki (`skin.sound_set`, opcja
„Dźwięki skórki” w Ustawienia → Dźwięki, domyślnie włączona; nie przy wyglądzie systemowym), na końcu – zestaw
wbudowany (tony).

## Ograniczenia paczki

Paczka do 32 MiB, do 512 plików, plik po rozpakowaniu do 16 MiB (do programu 0.9.30 – 8 MiB), całość do 64 MiB. Ścieżki tylko względne:
bez `..`, liter dysków, plików ukrytych (z kropką na początku), nazw urządzeń Windows (`con`, `nul`, `com1`…)
i plików różniących się tylko wielkością liter; w nazwach litery, cyfry, `.`, `_`, `-` i spacja. ZIP bez
szyfrowania i bez ZIP64, metody „bez kompresji” albo deflate. Paczka, która nie spełnia tych warunków albo
odwołuje się do brakującego pliku, nie jest instalowana – instalator podaje powód.
