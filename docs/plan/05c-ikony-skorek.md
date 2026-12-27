# Etap 5c – kompozycja podmienia każdą ikonę ✅ (zlecenie użytkownika 2026-12-19, od 0.9.22)

Spis etapów: [PLAN.md](../PLAN.md)

Cel: autor kompozycji (skórki) może podmienić **każdą** ikonę widoczną w Hejka IM na własną, kładąc w katalogu
ikon kompozycji plik o tej samej nazwie co ikona w programie albo w dodatku. Przed 0.9.22 (`skin.icon_set`, `skin.icons`
– etap 5) dało się podmienić tylko ikony ze spisu kontraktu (`app/ui/icons/`, PNG/SVG), a nie dało się ikon
stanów sieci z dodatków (słoneczko GG, znak Discorda, „#” IRC, monitor EmLan), ikon własnych wtyczek (polecenia,
znaczki kart i kontaktów, źródła powiadomień) ani grafik spoza spisu.

Układ katalogu (decyzja użytkownika 2026-12-19: podkatalog z nazwą dodatku wprost w katalogu ikon kompozycji):

```
icons/                         ← skin.icon_set (nazwę katalogu wybiera kompozycja, jak dziś)
  settings.svg                 ikona programu: nazwa ze spisu „Ikony” (kontrakt), np. state-away, call, view-contacts
  state-connecting.gif         nowy format: GIF
  gg/                          dodatek: podkatalog nazwany identyfikatorem z jego addon.json (gg, irc, emlan, discord…)
    available.png              ikona stanu sieci: klucz z protocol.icons (available, away, busy, invisible, connecting…)
    cmd-roulette.svg           ikona własna wtyczki: klucz z plugin.icons
  discord/away.gif
  app.png, tray.png            ikona okien i zasobnika (komputer)
```

Kolejność wyboru ikony: `skin.icons` → plik w `icon_set` → ikona dodatku (dla ikon dodatków) → ikona wbudowana.
Polecenia wtyczek, które używają nazw ikon programu (`icon: "search"` – od 0.9.6), zmieniają się razem z ikoną
programu bez osobnego pliku.

- ✅ **A. Spis wszystkich ikon** (jedyne grafiki spoza kontraktu to ikona okna i zasobnika – `app.png`, `tray.png`, kwadratowy PNG 16–512 px)**.** Przegląd `app/ui/` i `app/src/` pod kątem grafik spoza kontraktu (np. `img/`,
  ikona okna i zasobnika, znak nieprzeczytanej, zastępczy awatar, ikony typów plików w transferach) i dopisanie ich
  do spisu „Ikony” w `app/ui/skin-contract.json` (z `tools/skin-contract-doc.py` → `docs/DODATKI.md`). Ikona
  zasobnika i okna to obraz systemowy (Rust, `app/src/platform.rs`) – osobny podpunkt: PNG w rozmiarach systemu,
  na Androidzie bez zmian (ikona aplikacji jest częścią APK).
- ✅ **B. Ikony dodatków w kompozycji** (podmiana adresów w `app/src/skin_icons.rs`; po zmianie skórki zdarzenie `addon-icons-changed`)**.** `hejka-theme`: wczytanie `icon_set/<id>/<klucz>.<rozszerzenie>`
  (identyfikator jak `is_valid_addon_id`, klucz jak w `plugin.icons`/`protocol.icons`; brak `..`, dowiązań
  i podkatalogów głębiej), a w programie podmiana w `protocol_icons` / `plugin_icons` (`app/src/plugins.rs`), na
  pasku stanu, w menu sieci, w liście kontaktów, w oknie rozmów i w „Powiadomieniach”. Ikony dla dodatków, których
  nie ma zainstalowanych, są pomijane bez błędu (kompozycja może przygotować ikony na zapas).
- ✅ **C. Format GIF** (biblioteka `gif`; przy wyłączonych animacjach pierwsza klatka)**.** Obok PNG i SVG także GIF (z animacją – wzór: animowane „Łączenie” w kompozycjach AQQ):
  rozpoznanie po zawartości, limit jak PNG (64 KiB), limit klatek i wymiarów (np. do 64×64 px, do 100 klatek), test
  na uszkodzonym i zbyt dużym pliku. Gdy są dwa pliki o tej samej nazwie – wygrywa SVG, potem PNG, potem GIF.
- ✅ **D. Wygoda autora** (poza podglądem skórki: pokazuje ikony ze spisu, ikon dodatków nie)**.** Polecenie „Zapisz szablon ikon…” na stronie skórki w oknie „Dodatki” (od 2026-12-24 strona w Ustawieniach) – zapisuje do
  wybranego katalogu wszystkie bieżące ikony programu i zainstalowanych dodatków pod właściwymi nazwami (punkt
  wyjścia do rysowania); `tools/icon-sheet.py` pokazuje też ikony dodatków; podgląd skórki pokazuje podmienione
  ikony.
- ✅ **E. Granice i testy.** Wspólny limit obrazków skórki bez zmian, limit liczby plików w podkatalogach dodatków (32 dodatki po 64 ikony), odmowa instalacji przy błędnym pliku (jak dziś),
  testy w `hejka-theme` (nazwy, ścieżki, format, kolejność wyboru) i zrzut z przykładową skórką (np. „Srebrna 7”
  z ikonami GG). Dokumentacja: `docs/DODATKI.md` (sekcja `icon_set`), SDK (`Hejka-IM-SDK/docs/PACZKA.md`),
  `docs/ANALIZA.md`.
- ✅ **F. Decyzje użytkownika:** ✅ układ – podkatalog nazwany identyfikatorem dodatku wprost w katalogu ikon
  (`icons/gg/`; identyfikator, nie nazwa wyświetlana – bez spacji i polskich znaków; 2026-12-19); GIF z animacją, do 64 KiB,
  64×64 px i 100 klatek; skórka podmienia też ikonę zasobnika i okna (2026-12-22).
- ✅ **G. Kolorowe ikony domyślne** (zlecenie użytkownika 2026-12-26, od 0.9.34)**.** Zestaw wbudowany zamiast
  jednobarwnych ikon Phosphor ma kolorowe **Flat Color Icons** (Icons8, MIT; wybór użytkownika), a czego w paczce brakuje –
  rysunki własne w tym samym stylu; ikony stanów bez zmian. Kolorowe pliki rysowane są jako obrazek, jednobarwne (`currentColor`)
  jako maska. Na kolorowym tle (kółka rozmowy, przyciski akcentu, „Zamknij” ramki) zostają jednobarwne znaki
  `icons/glyph/` (`--hk-glyph-<nazwa>`, `data-glyph`). Ikona wyłączonego przycisku jest szara i przygaszona. Skórki
  z własnymi ikonami bez zmian. Skórka „Różana” (2.3) ma na życzenie użytkownika (2026-12-27) poprzedni zestaw programu – Phosphor Duotone
  w `icon_set`; jednobarwny SVG skórki jest od tej wersji maską w kolorze tekstu. Spis źródeł: `app/ui/icons/README.md`.
- ✅ **H. Ostre ikony na telefonie** (zlecenie użytkownika 2026-12-27)**.** Rozmyty był tylko zestaw „Srebrnej 7”: PNG 32×32
  z Fugue Icons, a telefon rysuje ikony na ok. 80–100 pikseli. Skórka 3.2 ma zestaw **Oxygen Icons** (KDE, LGPL-3.0-or-later,
  ten sam szklany styl) wyrysowany z SVG w 96×96, własne kule stanów w SVG i komplet nazw (doszły m.in. `camera`,
  `group-add`, `language`, `typing-*`). Pozostałe skórki i dodatki mają ikony SVG, więc są ostre w każdym rozmiarze;
  w zestawie wbudowanym rozjaśnione ciemne części `search`, `sort` i `timer`, które ginęły na ciemnym tle.
  WebKit przy dużym pomniejszeniu gubi piksele, więc duży PNG skórki ma w `icons::for_window` także wersję 32 px
  (`small`), wybieraną w `common.js` na ekranach do 150% skali.
