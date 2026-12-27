# Widoki dodatków 2 – okno ustawień serwera, własne okna, szkielety układu i skórki okien wtyczek ◐ (zlecenie użytkownika 2026-12-21; A–D i E1–E8 ✅ w 0.9.20, zostało E9 – dodatek Discord)

Spis etapów: [PLAN.md](../PLAN.md)

Źródło: makieta nr 1 „Ustawienia serwera” dodatku Discord (`../Hejka-Discord/docs/makiety/ustawienia-serwera/`,
README – „Potrzeby programu”; wdrożenie po stronie dodatku – `../Hejka-Discord/docs/PLAN.md`, etap 18 „Wdrożenie
makiety nr 1”). Dziś (0.9.18) widok ma bloki `section`, `text`, `list`, `table`, `images`, `fields`, `buttons`;
pola `options`/`check`/`send`/`multiline`/`description`; 64 bloki, 32 pola, 8 pól i 8 przycisków w bloku, 16 obrazków,
4 widoki na konto; widoki ma tylko wtyczka sieci (WASM, `hejka-wasm/src/session/views.rs`). Makieta nr 2
(`../Hejka-Discord/docs/makiety/ustawienia-serwera-0.9.18/`) pokazuje, co da się zrobić bez zmian – z obejściami
(„✅/⬜” w etykietach list zamiast przełączników, `server-edit` zamiast podstron, adres https zamiast pliku).

**Dodatek Discord (2026-12-21):** okno serwera przeniesione na te widoki – dodatek 1.22.0 w
`../Hejka-Discord` (5a5ab30); program przed 0.9.20 dostaje okno z 1.21.0. Niesprawdzone: prawdziwe konto, telefon,
Windows. Działy pobierają dane po otwarciu (`section`). Własny układ nagłówka
okna dla skórek – punkt E9.

**Zasady wspólne dla całego podrozdziału.** Decyzja z API 3 zostaje: **treść deklaratywna, bez HTML i skryptów
wtyczki** – program składa okno z bloków sprawdzonych w rdzeniu, Lit wstawia dane jako tekst. Każde nowe pole jest
opcjonalne, nowy blok – tylko dla programu, który go zna (wtyczka sprawdza `host.version`); starszy program pomija
nieznane pola, a nieznany blok odrzuca (jak `section` przed 0.9.15). Każde nowe wejście ma walidację i test w rdzeniu
(`api3_views…`), opis w SDK (`../Hejka-IM-SDK/docs/WTYCZKI.md`, `tools/sync-sdk.py`), zrzut komputera i telefonu
(`touch-modern`). Wszystko w `app/ui/plugin-view.js` na Lit, style `view-*` w `services.css`/`mobile.css`, kolory
tylko ze zmiennych `--hk-*`.

#### A. Poprawki API widoków dla makiety nr 1 (P1–P12 z makiety)

- ✅ **A0 – błąd przełącznika:** pole `check` w widoku stoi wyśrodkowane nad etykietą – `.room-window label.field`
  (`flex-direction: column`) jest silniejsza niż `.plugin-view .field-check`. Poprawka w CSS: etykieta po lewej,
  przełącznik po prawej, opis pod spodem; na telefonie wiersz co najmniej 48 px. Wyłapała to makieta nr 2
  (prawdziwy `plugin-view.js` i CSS 0.9.18).
- ✅ **A1 – grupy i znaczniki sekcji (P1):** `section` dostaje `group` (nagłówek grupy w nawigacji, do 40 znaków),
  `icon` (1 znak / emoji), `badge` (do 8 znaków, np. „5”, „18/50”) i `danger` (czerwona pozycja, np. „Usuń serwer”).
  Komputer: nagłówki grup w pasku z boku. Telefon (`touch-modern`): zamiast rzędu „chipów” – poziom 0 z listą działów
  w grupach (wiersze K2 z ikoną, licznikiem i „›”), dział jako poziom K1, „‹” w pasku K0 wraca (własna
  `mobileLayout()` okna przez `Hejka.m.whenActive`, wzór `addons.js`; od 2026-12-24 strona
  w Ustawieniach, `settings-addons.js`).
- ✅ **A2 – podstrony z zakładkami (P2):** widok może mieć `back` (tytuł powrotu, do 40 znaków) i `tabs`
  (`[{title, blocks}]`, do 8 zakładek; bloki wszystkich zakładek liczą się do limitu bloków widoku). Komputer:
  okruszki „‹ Role / Redakcja” i zakładki; telefon: poziom K1 z rzędem zakładek przyklejonym u góry. „‹” wysyła
  `view-event` z `action: "back"`, zmiana zakładki – `tab` (numer). Podmiana treści tym samym `view` jak dziś.
  Od 2026-12-21 (zgoda użytkownika) także zmiana działu strony głównej – `section` (numer od 0; pierwszy dział jest
  otwarty od początku, więc bez zdarzenia), żeby wtyczka pobierała dane działu dopiero po jego otwarciu.
  Zastępuje drugi widok typu `server-edit` (mniej zakładek okna, limit 4 widoków przestaje przeszkadzać).
- ✅ **A3 – pasek niezapisanych zmian (P3):** blok `fields` z `commit: "bar"` – zmiany pól bez `send` zbierane w oknie
  (stan `typed` już jest w `stateOf()`), pływający pasek „Masz niezapisane zmiany (N) – Cofnij / Zapisz zmiany”
  (telefon: „Zmiany: N – Cofnij / Zapisz” nad paskiem systemu), zmienione pole z żółtą kreską. „Zapisz” wysyła
  `view-event` z `action: "save"` i `values` zmienionych pól; „Cofnij” – tylko w oknie. Zamknięcie z niezapisanymi
  zmianami – pytanie (`Hejka.confirm`).
- ✅ **A4 – pole koloru (P4):** `color: true`, wartość `#rrggbb` (rdzeń sprawdza), opcjonalnie `palette` (do 20
  kolorów). Okno: próbka + `<input type=color>` + paleta.
- ✅ **A5 – pole liczby (P5):** `number: {min, max, step}` (całkowite w zakresie ±1 000 000, rdzeń sprawdza wartość
  i granice); okno `<input type=number>`, na telefonie klawiatura numeryczna.
- ✅ **A6 – obrazek z pliku (P6):** pole `image: "round" | "banner" | "square"` (podgląd + „Wybierz plik…” / „Usuń”)
  i przycisk z `file: "image" | "audio"`. Program otwiera okno wyboru pliku (Android – selektor systemu,
  `app/src/platform.rs`), sprawdza typ po zawartości (PNG/JPEG/GIF/WebP; dźwięk OGG/MP3) i rozmiar (do 4 MiB – wiadomość do wtyczki ma limit 6 MiB, decyzja 2026-12-21;
  wtyczka może podać mniejszy `max_bytes`), wysyła `view-event` z `field`/`action` i `file: {name, type, data}`
  (base64). Wartość pola w widoku – obrazek podglądu od wtyczki (jak w `images`). Uprawnienie: brak nowego –
  plik wybiera użytkownik.
- ✅ **A7 – wybór jako karty (P7):** `options` z `choice: "cards"` i `description` przy możliwości (do 120 znaków) –
  karty radiowe (np. poziom weryfikacji).
- ✅ **A8 – bogatsze elementy listy (P8):** element: `color` (`#rrggbb` – kropka), `icon` (1 znak), `badge`,
  `indent` (0–3), `header` (nagłówek kategorii, bez wyboru), `toggle` (`"1"`/`""` – przełącznik w wierszu, zmiana od
  razu: `view-event` z `block`, `item`, `value`), `selected`, `menu` (do 8 pozycji: menu „⋮” – na komputerze
  rozwijane, na telefonie arkusz `Hejka.sheet()`; `view-event` z `block`, `item`, `action` = numer pozycji),
  `open` (strzałka „›”). Blok: `filter` (podpowiedź pola szukania; filtrowanie w oknie, bez wtyczki), `reorder`
  (przeciąganie, `@use-gesture` jest w programie; po upuszczeniu `view-event` z `block` i `order: [id…]`;
  rdzeń sprawdza, że to permutacja elementów bloku), `empty` (tekst pustej listy).
- ✅ **A9 – menu wiersza tabeli i obrazek w komórce (P9):** `rowMenu` (wspólne pozycje dla wierszy, zdarzenie jak
  w A8), `image` w wierszu (pierwsza kolumna, liczy się do obrazków widoku).
- ✅ **A10 – blok uprawnień (P10):** `perms` – `groups: [{title, items: [{id, label, description, value}]}]`,
  `mode: "toggle"` (wartość `"1"`/`""`) albo `"tri"` (`allow`/`inherit`/`deny` – trzy przyciski ✕ / ／ / ✓),
  `filter`. Zmiana od razu (`view-event` z `block`, `item`, `value`). Osobny limit: do 100 pozycji w widoku, poza
  limitem 32 pól (Discord ma ~50 uprawnień; nadpisania kanałów). Wystarczy też na listy zgód w innych dodatkach.
- ✅ **A11 – blok ostrzeżenia (P11):** `notice` – `tone: "info" | "warn" | "error"`, `text`, do 2 przycisków
  (`view-event` z `action`). Np. „nagły napływ nowych członków – Wstrzymaj zaproszenia”.
- ✅ **A12 – przycisk główny (P12):** `buttons[].primary` – wyróżniony (kolor akcentu), na telefonie na całą szerokość.
- ✅ **A13 – suwaki i symbole w polach widoku** (z oceny okna losowania GG, 2026-12-21): pole `range` (dwa suwaki,
  `min`, `max`, wartość „od,do” – ta sama walidacja `range_value` co w `dialog`) i `options` ze `style: "symbols"`
  (duże przyciski z symbolem do 4 znaków, do 6 możliwości; na telefonie cele 48 px). Dziś są tylko w `dialog`.
- ✅ **A14 – blok `person`** (karta osoby, przeniesiona z `card` w `dialog`): obrazek albo sylwetka programu, nazwa,
  do 12 par „etykieta – wartość”, opcjonalnie `part`/`hook` (E3/E4), żeby dodatek i skórka mogły zmienić układ.

#### B. Własne okna i widoki dodatków (dla twórców wtyczek)

- ✅ **B1 – widoki i `dialog` dla każdej wtyczki:** dziś tylko wtyczki sieci (WASM, sesja konta). Walidator widoku
  wydzielony z `hejka-wasm/src/session/views.rs` do wspólnego modułu (bez stanu sesji), używany też przez wtyczki JS
  (Web Worker, `app/src/plugins.rs`) i WASM bez sieci. Nowe uprawnienie `ui.windows` (instalator je pokazuje).
  Widok wtyczki bez konta – właścicielem jest wtyczka; limit 4 widoki na wtyczkę.
  Zrobione: `ViewSet` w `hejka-wasm` (sesja i `plugins.rs`), `Owner` w `protocols.rs`, `hejka.dialog`/`hejka.views`
  w skrypcie, akcja okna do 4 MiB. WASM bez sieci nie istnieje – każda wtyczka WASM opisuje sieć, więc dotyczy to JS.
- ✅ **B2 – osobne okno zamiast zakładki:** `view-open` z `window: {mode: "tab" | "own", width, height}` (rozmiar
  tylko jako podpowiedź, w granicach 320–1600 × 240–1200). `own` – na komputerze osobne okno (pozycja i rozmiar
  zapamiętane przez program jak inne okna), na Androidzie zawsze widok w stosie. Tytuł okna i ikona z dodatku.
  Zrobione: etykieta `plugin-view-<skrót>` stała między uruchomieniami, `window.icon` – PNG z `plugin.icons`; okno
  ustala się przy otwarciu widoku (zmiana `window` później nie przenosi go).
- ✅ **B3 – podmiana części widoku:** akcja `view-patch` (`view`, `blocks` z `id` – podmienia tylko bloki o tych
  identyfikatorach). Okno nie traci przewinięcia, wpisanego tekstu ani wybranej sekcji; wtyczka nie wysyła 64 bloków
  po każdym przełączniku. Blok bez `id` – tylko w `view-open`.
- ✅ **B4 – stany oczekiwania:** `busy` przy bloku albo przycisku (koło z puli programu zamiast treści, do odpowiedzi
  wtyczki) – np. pobieranie listy członków; `view-event` z przycisku z `busy` blokuje go do następnego `view-patch`.
  Rodzaj z puli programu (`busy: "wait"`); własną animację (np. losowanie GG) daje dodatek przez E4/E5 –
  `busy: "<hook>"` wskazuje hook wtyczki z jej szablonem i CSS.
- ✅ **B5 – otwieranie z programu:** polecenie z manifestu może wskazać widok (`opens: "<view>"`) – program od razu
  pokazuje okno ze szkieletem (B6) i `busy`, wtyczka dostaje `command` i wypełnia treść. Strona dodatku w oknie
  „Dodatki” (od 2026-12-24 strona w Ustawieniach) może mieć przycisk „Otwórz…” do widoku (zamiast samych pól ustawień).
  Zrobione: `opens` jest sekcją najwyższego poziomu `addon.json` (polecenie → widok albo `{view, window}`), nie polem
  polecenia – starszy program odrzuciłby dodatek z nieznanym polem w `plugin.commands`, a nieznane sekcje pomija.
- ✅ **B6 – komunikat przy przekroczeniu `MAX_VIEWS`** (z listy błędów wyżej) – zamiast cichego odrzucenia: zamknięcie
  najstarszego widoku tej wtyczki z `view-closed` i wpis w dzienniku wtyczki.

#### C. Szkielety i układ okien („formowanie UI”)

- ✅ **C1 – szkielety (`layout` w `view-open`):** program ma gotowe układy, wtyczka podaje tylko bloki do miejsc:
  - `sections` – dziś (nawigacja z boku / rząd na telefonie);
  - `settings` – układ makiety nr 1: karta nagłówka (`header`: obrazek, tytuł, podtytuł), grupy działów (A1),
    podstrony (A2), pasek zapisu (A3); telefon: lista działów → dział → podstrona;
  - `master-detail` – lista po lewej, szczegóły wybranego elementu po prawej (np. kanały, zapisane wiadomości);
    telefon: dwa poziomy;
  - `form` – jedna kolumna z polami i paskiem zapisu (ustawienia dodatku, profil);
  - `wizard` – kroki z „Wstecz / Dalej / Zakończ” (`step`, `steps`), np. logowanie i konfiguracja konta sieci.
  Nieznany `layout` – `sections`. Szkielety rysuje program (Lit, `app/ui/views.js`), wtyczka nie wpływa na HTML.
- ✅ **C2 – bloki układu:** `row` (2–3 bloki obok siebie, na telefonie pod sobą), `card` (ramka z tytułem i
  opcjonalnym przyciskiem w nagłówku), `collapse` (zwijana grupa z tytułem; stan pamięta okno), `divider`.
  Zagnieżdżenie najwyżej 2 poziomy; bloki wewnątrz liczą się do limitu bloków.
- ✅ **C3 – pola w układzie:** `inline` (pola obok siebie w jednym rzędzie – filtry), `width: "s" | "m" | "l"`,
  `placeholder`, `required` (okno nie wyśle „Zapisz” z pustym polem; wtyczka i tak sprawdza).
- ✅ **C4 – skórki:** klasy `view-*` szkieletów i bloków jako część kontraktu skórek (`app/ui/skin-contract.json`,
  okno `plugin-view`) – skórka może stylować okna dodatków tak jak okna programu; zmienne `--hk-*` w każdej regule.
  Własne zmienne i miejsca konkretnej wtyczki – część E.

#### D. Narzędzia w SDK (`../Hejka-IM-SDK`)

- ✅ **D1 – podgląd widoku w przeglądarce:** `tools/view-preview/` – prawdziwy `plugin-view.js` i CSS programu
  (kopiowane przez `tools/sync-sdk.py`), widok z pliku JSON obok siebie na komputerze i telefonie, dziennik
  `view-event`, liczniki granic (bloki, pola, obrazki) – na wzór makiety nr 2 (`shim.js` + udawany rdzeń). Twórca
  widzi okno bez budowania programu i bez telefonu.
  Zrobione: podgląd w programie i w SDK (`PREVIEW_UI` w `tools/sync-sdk.py`; starsza kopia w SDK to tylko ostrzeżenie bramki).
- ✅ **D2 – sprawdzanie widoku:** `hejka-view-check plik.json` (mała binarka z tego samego walidatora co B1) – te same
  komunikaty błędów co program; w SDK test przykładów.
  Zrobione: SDK instaluje go z repozytorium programu (`cargo install --git`), bez kopii walidatora; `tools/check-views.mjs` sprawdza przykłady.
- ✅ **D3 – budowniczowie widoków:** moduł JS `hejka-ui.js` (dla wtyczek JS: `ui.section()`, `ui.fields()`,
  `ui.list()`…, sprawdza granice przed wysłaniem) i skrzynka Rust `hejka-ui` (typy `serde` bloków i zdarzeń,
  budowniczy z granicami w typach) dla wtyczek WASM – Discord, GG i IRC przechodzą z ręcznego `json!` na nią.
  Zrobione: `js/hejka-ui.js` (wstawiany przez `.prepend` i `pack-addon.py`) i `rust/hejka-ui`. Dodatki sieci: IRC 1.4.0 i EmLan 1.3.0 składają widoki przez `rust/hejka-ui`, wtyczki Gofile 1.1.0 i Makra 2.0.0 przez `js/hejka-ui.js`.
- ✅ **D4 – przykłady i przewodnik:** w SDK przykłady „Ustawienia dodatku” (`form`), „Lista ze szczegółami”
  (`master-detail`), „Kreator konta” (`wizard`), „Panel administracji” (`settings`); w `docs/WTYCZKI.md` rozdział
  „Widoki – przewodnik” (kiedy `dialog`, kiedy widok, który szkielet, wzorce zapisu od razu i paskiem).
  Zrobione: `examples/notatnik` (`master-detail`, `form`), `panel` (`settings`), `kreator` (`wizard`) i rozdział „Widoki – przewodnik”.

#### E. Skórkowanie okien wtyczek – zmienne i hooki twórcy wtyczki dla kompozycji

Cel: twórca skórki (kompozycji) może ubrać okna dodatku tak samo jak okna programu, a twórca wtyczki decyduje, **co**
da się zmienić – deklaruje zmienne i hooki (miejsca na szablony), czyli własny kontrakt okien. Wzór: kontrakt skórek
programu (etap 5b: zmienne `--hk-*`, części, stany, szablony `{{znacznik}}`, `<hk-slot>`, `data-hk-action`) –
te same zasady bezpieczeństwa: bez skryptów, ścisły podzbiór HTML i CSS sprawdzany w `hejka-theme`.

- ✅ **E1 – kontrakt okien wtyczki:** w manifeście sekcja najwyższego poziomu `ui` (zgodność wstecz – starszy program
  ją pomija) z plikiem `ui-contract.json` w paczce: `version` (liczba, podnoszona przy zmianach niezgodnych),
  `variables`, `parts`, `states`, `hooks`. Nazwy w przestrzeni wtyczki: zmienna `--px-<wtyczka>-<nazwa>`, część
  i hook `<wtyczka>.<nazwa>` – nie kolidują z programem ani z inną wtyczką. Rdzeń sprawdza przy instalacji (limity:
  64 zmienne, 64 części, 32 hooki; nazwy `[a-z0-9-]`); błąd – odmowa instalacji z nazwą pola.
- ✅ **E2 – zmienne:** każda z typem (`color`, `length`, `number`, `font`, `image` – obrazek z paczki skórki),
  wartością domyślną i opisem dla twórcy skórki; domyślne mogą odwoływać się do zmiennych programu
  (`var(--hk-accent)`), więc bez skórki okno wtyczki pasuje do bieżącej kompozycji. Wtyczka może ustawić **wartość
  w czasie działania** tylko dla zmiennych oznaczonych `runtime: true` – pole `vars` w bloku albo elemencie
  (`view-open`/`view-patch`, np. kolor roli w wierszu); rdzeń sprawdza typ (kolor `#rrggbb`, długość w `px`/`em`
  w granicach), nic poza wartością zmiennej.
- ✅ **E3 – części i stany:** blok albo element widoku może mieć `part` (nazwa z kontraktu wtyczki) i `state`
  (np. `active`, `muted`, `danger`); okno dodaje `data-hk-part` i `data-hk-state`, a całe okno widoku –
  `data-hk-plugin="<wtyczka>"` i `data-hk-view="<view>"`. Skórka celuje tylko w części z kontraktu – reguły spoza
  niego instalator zgłasza (jak dziś `AddonInfo.warnings`).
- ✅ **E4 – hooki (miejsca na szablony):** hook to nazwany fragment okna, który kompozycja może zastąpić własnym
  szablonem – np. `discord.role-row` (wiersz roli), `discord.server-header` (karta serwera), `discord.channel-row`.
  Wtyczka deklaruje dla hooka **znaczniki** (`{{label}}`, `{{badge}}`, `{{color}}`… – zawsze tekst ze znakami
  ucieczki), **wymagane** znaczniki, dozwolone **akcje** (`data-hk-action`: `select`, `menu`, `toggle`, `open` –
  obsługuje je program i zamienia na `view-event`) i **miejsca** `<hk-slot name="…">` na części rysowane przez
  program (przełącznik, menu „⋮”, obrazek). W widoku element listy/bloku wskazuje hook polem `hook`. Bez szablonu
  w skórce – wbudowany wygląd programu (ten sam co bez hooka). Budowa przez `Hejka.fragment()` z drzewa
  sprawdzonego w rdzeniu – bez `innerHTML`; limity jak szablonów skórek (16 KiB, głębokość 32, 512 węzłów).
- ✅ **E5 – domyślny wygląd od twórcy wtyczki (opcjonalnie):** paczka wtyczki może mieć `ui/default.css` i szablony
  domyślne hooków. CSS sprawdzany tym samym walidatorem co arkusze skórek (bez `@import`, `url()` tylko do plików
  paczki, selektory tylko z częściami i stanami wtyczki, zawsze w zasięgu `[data-hk-plugin="<wtyczka>"]`).
  Kolejność: CSS programu → domyślny wtyczki → skórka; skórka zawsze wygrywa.
  Animacje: dozwolone `@keyframes`, `animation`, `transition` (także w arkuszach skórek dla okien wtyczek); czas
  pojedynczej animacji do 10 s, nieskończone (`infinite`) tylko w części z `busy`; `prefers-reduced-motion` –
  program wyłącza animacje wtyczek.
- ✅ **E6 – po stronie skórki:** w `addon.json` skórki sekcja najwyższego poziomu `plugins` (nie `skin.plugins`: starszy
  program odrzuca nieznane pola `skin`) – `"<wtyczka>": {contract: <wersja>,
  sheet: "plik.css", templates: {"<hook>": "plik.html"}, variables: {…}}`. Brak wtyczki na komputerze – część
  pomijana bez błędu; wyższa wersja kontraktu wtyczki niż w skórce – ostrzeżenie w „Dodatkach” i wygląd domyślny
  dla hooków, których skórka nie zna; usunięty hook – jego szablon pomijany. Zmiana skórki przełącza też okna wtyczek
  na żywo (jak podgląd kolorystyki od 0.9.9).
- ✅ **E7 – dla twórców skórek:** w „Dodatkach” na stronie wtyczki zakładka „Dla skórek” – lista zmiennych z typem,
  wartością domyślną i opisem, części, stany i hooki ze znacznikami; „Zapisz kontrakt…” do pliku. W `DODATKI.md`
  rozdział „Okna wtyczek w skórkach”; skórka wzorcowa dostaje przykład dla wtyczki przykładowej z SDK. Podgląd
  w SDK (D1) wczytuje skórkę i pokazuje okno wtyczki ze skórką i bez niej.
- ✅ **E8 – dla twórców wtyczek:** w SDK `ui-contract.json` w przykładach (D4), `hejka-view-check` (D2) sprawdza też
  kontrakt i to, że widok używa tylko zadeklarowanych części, stanów, hooków i zmiennych; `hejka-ui` (D3) daje typy
  z nazwami z kontraktu. Przewodnik: co wystawiać (kolory i odstępy – zawsze; hooki – dla powtarzalnych wierszy
  i nagłówków), jak zmieniać wersję kontraktu bez psucia skórek.
- ✅ **E9 – własny układ nagłówka okna** (program i SDK od 0.9.29: `views.rs`, `plugin-view.js`, także obraz tła
  `banner`; dodatek Discord od 1.37.0, 2026-12-27 – hook `server-header`, część `server-card`) (wpis na polecenie użytkownika 2026-12-21, na później; żadna obecna skórka
  tego nie potrzebuje): `header` widoku przyjmuje opcjonalne `hook`, `markers`, `part`, `state` i `vars` z kontraktu,
  jak element listy. Skórka może wtedy ułożyć górę okna po swojemu, np. w oknie serwera Discorda baner w tle, na nim
  ikona, pod spodem nazwa i liczba osób online. Znaczniki `title` i `subtitle` oraz miejsce `image` wypełnia program;
  bez szablonu nagłówek wygląda jak dziś. Zakres: `hejka-wasm/src/session/views.rs` (walidacja i test),
  `plugin-view.js` (`header()` – komputer i telefon), `WTYCZKI.md` i `hejka-ui` w SDK, w dodatku Discord hook
  `server-header` i część `server-card`. Bardzo szeroki obrazek (baner) to osobne pole – liczy się do limitu obrazków.
- **Testy:** walidacja kontraktu (każde pole, przestrzeń nazw, limity), skórka z częścią dla wtyczki (CSS spoza
  części – ostrzeżenie, szablon bez wymaganego znacznika – odmowa, wartości ze znakami ucieczki – także `{{`
  w danych sieci), `vars` z niedozwoloną wartością – odrzucone, okno bez skórki i ze skórką (zrzuty komputer
  i telefon), zmiana skórki na żywo, starszy program z nowym dodatkiem i odwrotnie.

- **Zrobione (2026-12-21):** `hejka-core::plugin_ui` (kontrakt, wartości), `hejka-theme::{plugin_css, plugin_ui}` (CSS
  przez `cssparser`, zasięg, szablony, sekcje `ui` i `plugins`), `View::parse_ui`, `plugin_view_style`, karta „Dla twórców
  skórek”, osobna skrzynka `hejka-view-check` (`--ui`, `--skin`, `--style`), podgląd ze skórką i bez, przykład „Panel
  klubu” z SDK ubrany w skórce „Nocny granat”. W CSS wtyczki `position` tylko `static`, `relative`, `absolute`.

#### Kolejność i zgodność

A0 (poprawka, od razu) → **A1 + A3 + A8 + A12** (sam program: szablony i CSS) → **A2** (podstrony; bez nich role
i kanały Discorda nie mieszczą się w 64 blokach) → **A10** → A4, A5, A7, A9, A11 → **A6** (pliki, z Androidem) →
A13, A14 → B3, B4 → C1 (`settings`, `form`, `master-detail`) i C2 → B1, B2, B5 → C3, C4, `wizard` → E1–E3 (kontrakt,
zmienne, części) → E4 (hooki) → E5, E6 → E7, E8 → D1–D4 (D1 można zacząć od razu – makieta nr 2 jest prototypem;
E7/E8 razem z D). Każda zmiana API – przed wdrożeniem dokładny opis i zgoda użytkownika;
sprawdzenie zgodności z poprzednim wydaniem programu (nowy dodatek na starym programie i odwrotnie).
