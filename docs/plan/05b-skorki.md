# Etap 5b – skórki: kontrakt i funkcje kompozycji AQQ 3.0 ✅

Spis etapów: [PLAN.md](../PLAN.md)

Zamknięty 2026-12-08. Zostało tylko sprawdzenie na komputerze użytkownika z Windows (◐ niżej: Mica Alt,
cień i maksymalizacja własnej ramki; Windows 10 sprawdzony 2026-12-09, poprawka Acrylic do obejrzenia) – tu nie ma Windows ani menedżera okien pod Xvfb.

Porównanie z kompozycjami 3.0 i projekt – `docs/ANALIZA.md` § „Skórki a kompozycje AQQ 3.0” (2026-12-07). Format
skórki: zmienne, CSS i – od decyzji 2026-12-07 – szablony HTML (bez skryptów). Kod AQQ-RS – tylko własny (bez części
z dekompilacji), przeniesiony według zasad repo. Kolejność według zależności; każdy punkt = walidacja nowego pola
w `hejka-theme`, test, opis w `docs/DODATKI.md`, zrzut okna.

- ✅ **Kontrakt skórek**: `<html data-hk-window>` we wszystkich oknach (klasy `body` – aliasy do końca wersji 1),
  spis części, stanów i zmiennych `app/ui/skin-contract.json` → rozdział `DODATKI.md`, `skin.contract`
  w `addon.json` (brak = 1, wyższa – odmowa), test „skórka wbudowana używa tylko kontraktu”, test okna „części
  kontraktu istnieją”, ostrzeżenie instalatora o częściach spoza kontraktu. Pierwszy, bo reszta dokłada do
  kontraktu.
  - Stan (2026-12-07): ✅ `app/ui/skin-contract.json` (wersja 1: 20 okien, części, stany, 36 zmiennych) czytany
    przez `hejka-theme::contract`; ✅ `<html data-hk-window>` wprost w plikach okien (bez mignięcia; test – każde
    okno z kontraktu ma atrybut i dawną klasę); ✅ `skin.contract` (brak = 1, wyższa – odmowa, 0 – błąd; test);
    ✅ test „skórki przykładowe używają tylko kontraktu” (selektory arkusza bez deklaracji, `@`-warunków
    i `[…]`; martwa reguła `.msg-info` usunięta ze skórki wbudowanej), test „każda zmienna arkuszy programu jest
    w kontrakcie” i „`DODATKI.md` wymienia cały kontrakt”; ✅ ostrzeżenie instalatora o częściach spoza kontraktu
    (`AddonInfo.warnings`; przestrzeń skórki `sk-…` bez ostrzeżenia). ✅ Test „części kontraktu istnieją”
    (`contract_parts_exist_in_window_sources`): każda część okna jest w jego HTML, wczytywanych skryptach albo
    szablonach wbudowanych. Odstępstwo od projektu – w źródłach, nie z DOM w `tools/screenshots.sh`: wiele
    części powstaje dopiero z danymi (menu, dymki, pusta grupa), DOM dawałby fałszywe braki.
- ✅ **Szablony HTML** (decyzja użytkownika 2026-12-07 – zmienia ✖ z 2026-12-06; wzór: szablony kompozycji AQQ 3.0
  – lista 8 plików, rozmowa 17 – ze znacznikami podstawianymi przez program; ANALIZA AQQ-RS § „Kompozycje:
  podstawianie znaczników”; kod: AQQ-RS `crates/aqq-theme/src/template.rs` – podstawianie, `messages.rs` – wybór
  szablonu dla rodzaju wiadomości i scalanie kolejnych). Projekt – `docs/ANALIZA.md` § „Szablony HTML w skórkach”.
  - Skórka może podać szablony części okien: `skin.templates` w `addon.json` (nazwa → plik `.html` z paczki).
    Brak szablonu – szablon wbudowany (te same pliki w programie są wzorem i częścią kontraktu).
  - **Bez skryptów**: zdarzenia, które wzór przekazywał przez `onclick` (`window.status='CC_…'`), opisuje atrybut
    `data-hk-action` (np. `select`, `open`, `menu`, `toggle-group`, `avatar`), obsługuje je program. CSP okien
    (`script-src 'self'`, `style-src 'self'`) zostaje bez zmian – drugi bezpiecznik.
  - **Własne znaczniki** `{{nazwa}}` (bez `CC_*` – nazwy wzoru nie wchodzą do formatu), wartości zawsze jako tekst
    ze znakami ucieczki; części HTML (ikona stanu, awatar, treść z odnośnikami i emotkami) tworzy tylko program.
  - **Walidacja w `hejka-theme`** przy instalacji i wczytaniu: dobrze zbudowany HTML z listy dozwolonych elementów
    i atrybutów (bez `script`, `style`, `iframe`, `form`, `link`, `on*`, `style=`, `href`; `src` tylko z paczki
    albo ze znacznika), znane znaczniki i akcje, wymagane znaczniki szablonu (np. `{{text}}` w wiadomości), limity
    (16 KiB na szablon, głębokość 32, 512 węzłów). Błąd – odmowa instalacji z nazwą pliku i wiersza; uszkodzony
    na dysku – szablon wbudowany i komunikat w „Dodatkach”, nie awaria okna.
  - **Budowa DOM**: rdzeń przekazuje oknu sprawdzone drzewo szablonu (nie surowy HTML), okno tworzy węzły przez
    `createElement` / `textContent` – bez `innerHTML` z obcych danych.
  - Kolejność: (1) fragmenty – wiadomości rozmowy i pokoju (przychodząca, wychodząca, kolejna, stan, informacja,
    błąd; plik – z etapem 6), archiwum, grupa i kontakt listy (zwykły i zaznaczony), karta konta, dymek,
    podpowiedź; (2) szkielety okna listy i rozmowy z obowiązkowymi miejscami `<hk-slot name="…">` (lista,
    pasek stanu, pole wpisywania…) – skórka zmienia układ okna, a elementy sterowane przez program zostają.
  - Wersja kontraktu: szablony, znaczniki, akcje i miejsca w `app/ui/skin-contract.json`; skórka wzorcowa
    dostaje przykład przebudowanej listy (np. grupy jako linie jak w AQQ7).
  - Gotowe: testy walidacji (każdy zabroniony element i atrybut, limity, brak wymaganego znacznika, znaki
    ucieczki w wartościach – także `{{` w treści wiadomości), test okna z szablonami skórki przykładowej i po
    uszkodzeniu pliku, zrzuty, opis w `DODATKI.md` i `docs/ANALIZA.md`; Android – ten sam kod.
  - Stan (2026-12-07, wzór i kod: AQQ-RS `template.rs`, `messages.rs`, `system.rs`, kompozycja Standard
    „2.6-modern” `Contacts/` i `Message/`): ✅ `hejka-theme::template` – własny parser ścisłego podzbioru HTML,
    drzewo `{e,a,c}` / `{t}` / `{s}` zamiast napisu, znaczniki, miejsca i akcje z kontraktu, wymagane znaczniki
    i miejsca (szkielet – wszystkie), `id` tylko `sk-…`, obrazki z paczki jako `data:` (wspólny limit z arkuszem),
    limity 16 KiB / 32 szablony / 32 / 512 / 64; błąd z plikiem i wierszem; testy każdego zabronionego elementu
    i atrybutu, limitów i wymagań. ✅ `skin.templates`: instalacja – błąd = odmowa; skórka na dysku – szablon
    uszkodzony zastępuje wbudowany i komunikat w oknie głównym (`Style.template_errors`). ✅ Szablony wbudowane
    `app/ui/templates/` (grupa, kontakt, wiadomość przychodząca / wychodząca / w pokoju, komunikat) – ten sam DOM
    co wcześniej, wygląd domyślny bez zmian. ✅ Okna: `Hejka.fragment` (rezerwy kolejno, np. `contact-selected`
    → `contact`; błąd budowy – szablon wbudowany), `data-hk-action` (toggle-group, menu, open, vcard, avatar),
    lista kontaktów, okno rozmów i Historia z szablonów; scalanie kolejnych wiadomości (< 300 s, ten sam nadawca –
    reguła AQQ-RS) tylko ze szablonem „-next” skórki; kolory pseudonimów `nick-1…24` (FNV-1a jak
    `nick_color_index`); „Dzisiaj / Wczoraj” (`{{date}}`). ✅ Szkielety `list-body` i `chat-body`: elementy
    programu przenoszone w miejsca (znacznik-komentarz w miejscu wyjścia – powrót przy zmianie skórki, puste
    pojemniki `#top` / `#bottom` ukryte), `.skeleton`, `[data-hk-skeleton]`; błąd – układ programu i komunikat.
    (2026-12-10) `chat-body` – nieobowiązkowe miejsca `compose` (pasek odpowiedzi, przed polem) i `send`
    („Wyślij” telefonu, za polem): zostawały w `#bottom`, który przez to nie znikał – wolne 120 px pod paskiem
    stanu okna rozmowy we wszystkich skórkach ze szkieletem. (2026-12-14) To samo wróciło z podglądem nagrania
    (`#voice-preview`) – nowe nieobowiązkowe miejsce `voice` (przed polem), wpisane w `rozmowa.html` skórek
    wbudowanych (wersje +0.1); `#compact-menu` przeniesione poza `#top`. Test
    `skeleton_containers_hold_only_slots` (hejka-theme): pojemnik szkieletu ma tylko miejsca.
    ✅ Skórka przykładowa `docs/przyklady/linie/` (11 szablonów) w `tests/examples.rs` i w `tools/screenshots.sh`
    (zrzuty 85–87). ✅ Rozdział kontraktu w `DODATKI.md` generowany z JSON (`tools/skin-contract-doc.py`).
    ✅ Fragmenty (2026-12-07): karta konta `account` (elementy karty to miejsca programu – przenoszone, nie
    kopiowane), podpowiedź `tooltip`, wiersz pokoju w „Czatach” `room`, uczestnik pokoju `occupant`, dymek
    powiadomienia `toast` (okno `popup`); skórka `linie` dostała kartę konta w dwóch liniach. ✅ Test okna po
    uszkodzeniu szablonu na dysku (zrzut 95: szablon wbudowany, skórka zostaje, komunikat w oknie listy –
    błędy skórki idą teraz w odpowiedzi `skin_style`, bo zdarzenie przy starcie okna przepadało).
    ✅ Android – emulator (2026-12-08, APK release 0.2.1, Android 16 x86_64): karta konta, lista, rozmowa
    w dymkach i menu kontaktu z szablonów; zrzuty w `target/screenshots/android/`.
- ✅ **Podgląd** w Ustawienia → Skórki: `skin.preview` (lista / rozmowa) z przełącznikiem. Wzór: AQQ-RS
  `app/src/settings.rs`, `app/ui/settings.js` (`th-preview`).
  - Stan (2026-12-07, prośba użytkownika „widok zrzutów ekranu kompozycji jak w AQQ”): ✅ `skin.preview`
    (`list` / `chat` → PNG, JPEG, WebP do 1 MiB, rodzaj po sygnaturze; instalacja – błąd = odmowa, skórka na
    dysku – sprawdzenie przy odczycie; testy), `Library::skin_preview` i komenda `skin_preview` (test granicy),
    strona Skórki: lista z lewej, zrzut z prawej, „Podgląd: lista / rozmowa”, „Dostosuj…”; skórka wbudowana ma
    własne zrzuty okien Hejki. Zrzuty 88–89. ✖ Podgląd na żywo dla skórki bez zrzutów – napis „Skórka nie ma
    podglądu.” jak w AQQ-RS (prościej, a autorzy dostają zrzuty z `tools/skin-previews.sh`). ✅ Zrzuty dla skórek
    przykładowych (`linie`, `nocny-granat`, `srebrna-7`, `standard-0-3`) z `tools/skin-previews.sh` (Xvfb, serwer
    testowy, ten sam układ co skórka wbudowana; test w `tests/examples.rs`).
- ✅ **Ikony**: `skin.icons` (najpierw stany, potem pasek rozmowy i menu) jako zmienne `--hk-icon-*` tworzone przez
  rdzeń; bez ikony – kropka jak dziś. Analiza zasobu AQQ-RS i projekt zestawu – `docs/ANALIZA.md` § „Ikony: zasób
  AQQ-RS i własny zestaw SVG” (2026-12-07).
  - Zasób AQQ-RS: ok. 1260 plików graficznych w 5 kompozycjach (Standard: 215 ikon 16 px, 61 HD, 93 grafiki) – to
    grafiki AQQ bez licencji, do Hejki nie trafiają. Własne (MIT) są tylko wektory 16×16 wyglądu systemowego
    (`aqq-theme/src/system.rs` `icon_svg`, 30 kształtów) – punkt wyjścia, nie gotowy zestaw.
  - Potrzeby Hejki: ok. 65 ikon 16 px (stany 8, stan pisania 5, pasek rozmowy 6, menu i okna ok. 25, komunikaty 6,
    ramka ok. 6) i ok. 10 w 32 px (pulpit Ustawień); logo sieci, serwisy, odznaki i martwe usługi ✖.
  - ✅ Zestaw wbudowany `app/ui/icons/` jako domyślne `--hk-icon-*`; `skin.icons` nadpisuje nazwy (decyzja
    2026-12-07, „Otwarte decyzje”):
    - **akcje i pulpit Ustawień** – Phosphor Duotone (MIT): wybrane pliki SVG skopiowane do `app/ui/icons/`
      pod nazwami z kontraktu, `app/ui/icons/LICENSE-phosphor` (tekst MIT) i spis „nazwa Hejki → nazwa Phosphor”
      w `app/ui/icons/README.md`; wstawiane jako maska (`mask-image`) w kolorze `--hk-*` skórki – warstwa tła
      Duotone (20% krycia) zostaje półprzezroczystym odcieniem tego samego koloru; 32 px – ten sam plik, większy;
    - **stany** – własne SVG (GPL-3.0) na wzór ikon stanów kompozycji Standard AQQ 3.0 (AQQ-RS
      `System/Shared/Themes/Standard/Icons/` `1_Online`, `7_FreeForChat`, `3_Away`, `4_XA`, `5_DND`, `2_Offline`,
      `34_Connected`, `35_Disconnected` i zrzuty `screenshots/aqq-orig/Standard/`): kolor i kształt jako wzór,
      rysunek własny, bez kopiowania i obrysowywania pikseli; kolorowe, nie zmieniają się z kolorystyką;
      siatka 16×16, ostre przy 1× i 2×.
    Kolejność: stany → pasek rozmowy i stan pisania → menu i komunikaty → pulpit Ustawień; ramka – z punktem
    „Własna ramka”. Dobór ikon Phosphor według tabeli w ANALIZIE może zrobić Gemini, stany – rysunek z przeglądem
    na zrzucie obok wzoru.
  - ✅ `skin.icons`: najpierw tylko PNG; SVG skórek – po walidacji w `hejka-theme` (bez skryptów i odnośników).
  - Gotowe: test nazw i plików (każda nazwa kontraktu ma poprawny SVG, limity), strona wszystkich ikon w zrzutach
    (1× / 2×, jasna i ciemna skórka), opis w `DODATKI.md`.
  - Stan (2026-12-08): ✅ zestaw wbudowany `app/ui/icons/` – 52 ikony z kontraktu (`icons`: 8 stanów własnych,
    44 akcje Phosphor Duotone 2.1.1 bez zmian, `LICENSE-phosphor`, spis w `README.md`); `hejka-theme::icons`
    (sprawdzenie SVG: korzeń, kwadratowy `viewBox`, bez skryptów, stylów, obcych treści, odnośników i `on*`,
    4 KiB; testy), `WindowStyle.icons` → `--hk-icon-<nazwa>` i reguły z `common.js`: `[data-icon]::before`
    (akcje – maska w kolorze tekstu, stany i ikony skórki – obrazek), kropki stanu → ikony stanów (także przy
    wyglądzie systemowym); kolorystyka ikon nie zmienia. ✅ Użycie: stany wszędzie (lista, karta, menu
    kompaktowe, zakładki, uczestnicy, dymek), pasek narzędzi rozmowy, stan pisania w pasku rozmowy, menu
    Program / Kontakty / Pomoc (kolumna ikon), komunikaty, pulpit Ustawień (32 px w lewej kolumnie).
    ✅ `skin.icons`: PNG do 64 KiB i – od razu, bo walidacja jest – SVG do 16 KiB (te same zakazy); nieznana
    nazwa, inny rodzaj, zły SVG – odmowa (test). ✅ Arkusz wszystkich ikon `tools/icon-sheet.py` (1× / 2×, jasne
    i ciemne tło; zrzut 96), opis w `DODATKI.md`, rozdział kontraktu z ikonami. ✅ Ikony ramki (`frame-minimize`,
    `frame-maximize`, `frame-restore`, zamknięcie – `close`; 2026-12-08); ✅ ikony w menu podręcznych (kontakt, grupa, konto,
    uczestnik i pokój, wlepki, pole wpisywania – pole `icon` pozycji `Hejka.popup`, ta sama kolumna co w menu;
    zrzuty 39–39b).
- ✅ **Standard 2.6-modern bliżej AQQ 3.0** – aktualizacja skórki wbudowanej (`docs/przyklady/standard-2-6-modern/`)
  według zrzutów kompozycji Standard AQQ 3.0.2.82 (AQQ-RS `screenshots/aqq-orig/Standard/`: `01`/`01b` lista,
  `07`/`08` menu, `10` ustawienia, `40` rozmowa, `80` czaty, `84` pokój) zestawionych z `target/screenshots/`.
  Tylko arkusz i własne grafiki – bez grafik i znaku wodnego AQQ; po kontrakcie, ikony – z punktem „Ikony”.
  Różnice (2026-12-07):
  - **tło okien**: płaski granat → granat z promienistym rozjaśnieniem od środka (gradient CSS); dolny pasek okna
    ciemniejszy, z ikonami po bokach;
  - **menu i pasek widoków**: tekst menu jasnoszary zamiast złotego; ikony widoków większe, wybrany widok –
    ciemne wklęsłe pole z jasną ramką;
  - **karta konta**: ciemny zaokrąglony pas z gradientem, nazwa pogrubiona biała, „Zasoby:” szare z podkreślonym
    odnośnikiem;
  - **nagłówki grup**: zaokrąglona „pigułka” z gradientem, przycisk −/+ w kwadracie po lewej, nazwa biała (nie
    złota), licznik szary, kółko po prawej;
  - **kontakty**: ikona stanu zamiast kropki, nazwa pogrubiona, opis pod nią mniejszy szary; zaznaczenie –
    niebieski pas z gradientem na całą szerokość (awatar po prawej – z awatarami etapu 6);
  - **menu podręczne**: ciemne, lekko przezroczyste, jasna ramka, ikony po lewej, cieńsze separatory;
  - **rozmowa**: nagłówek wiadomości – awatar, pogrubiona biała nazwa, data „Dzisiaj, gg:mm:ss” niebieska po
    prawej, treść w jaśniejszym pasie; w pokoju kolorowy pasek z lewej i nick w kolorze uczestnika, wzmianka
    w przerywanej ramce;
  - **zakładki i paski rozmowy**: karta aktywna jaśniejsza z ikoną stanu; pasek narzędzi – ikony z separatorami
    zamiast napisów „Emotki / Gumka / Historia”; pasek stanu z ikoną po lewej i polami rozdzielonymi kreskami;
  - **Ustawienia**: strona główna w dwóch kolumnach, sekcje z dużą ikoną, białym nagłówkiem z kreską pod nim
    i szarymi odnośnikami (zamiast ramek ze złotymi tytułami); OK / Anuluj / Zastosuj większe, z ramką
    i gradientem – tak wszystkie przyciski;
  - **Czaty**: wiersz pokoju z ikoną, pogrubioną nazwą, liczbą osób i zieloną kropką.

  Poza skórką (zachowanie – do etapów 2 i 4, nie tutaj): uczestnicy pokoju w grupach ról (Moderatorzy,
  Uczestnicy, Goście) z ikonami, gwiazdka ulubionych przy pokoju w „Czatach”.
  Gotowe: zrzuty `tools/screenshots.sh` obok wzoru bez różnic z listy, wariant dotykowy bez zmian,
  `tests/examples.rs` zielony, opis w `DODATKI.md`.
  Stan (2026-12-08, wersja 1.1 – skórka wbudowana): ✅ tło z promienistym rozjaśnieniem, jasnoszare menu, pasek
  widoków z wklęsłym polem wybranego widoku, ciemna karta konta (nazwa biała pogrubiona, „Zasoby” szare
  z podkreśleniem), grupy jako „pigułki” (−/+ w kwadracie, kółko z prawej), kontakty pogrubione z szarym opisem
  i niebieskim zaznaczeniem na całą szerokość, ciemne półprzezroczyste menu z cienkimi separatorami, przyciski
  z ramką i gradientem, wiadomości – nazwa biała pogrubiona, data niebieska z prawej, treść w jaśniejszym pasie,
  w pokoju pasek i pseudonim w kolorze uczestnika (własna paleta 24 barw), jaśniejsza aktywna karta, pasek
  narzędzi z samymi ikonami i kreskami, pasek stanu z polami rozdzielonymi kreskami, pulpit Ustawień w dwóch
  kolumnach (części kontraktu `.dashboard`, `.category`; stan `.some`), wiersz pokoju w „Czatach” z ikoną, liczbą
  osób i zieloną kropką; przycisk i menu kompaktowe jak belka Standard. Zrzuty podglądu odświeżone. Bez zmian:
  data „Dzisiaj, gg:mm:ss” (tekst programu – arkusz nie zmienia formatu), awatar w nagłówku wiadomości (etap 6),
  wzmianka w przerywanej ramce (skórka jej nie ma; ✅ od 0.9.29 odebrana wiadomość w pokoju z naszym pseudonimem ma
  klasę `mentioned` – `chat.js`, `chat.css`, kontrakt skórek; reguła jak przy liczniku wzmianek).
- ✅ **„Dostosuj wygląd”** (wzór `frmThemeOptions` 771×478; AQQ-RS `app/src/theme_options.rs`,
  `app/ui/theme_options.*`): przycisk „Dostosuj…” na stronie Skórki, zakładki „Ogólne” / „Aktywna skórka”, opcje
  programu `settings.appearance` (nagłówek konta, pasek stanu i lista zakładek rozmowy, efekty, animacje; awatary
  i JID na liście – wartości domyślne z AQQ-RS `ContactsOptions`, działanie po awatarach z etapu 6), w oknach jako
  `data-hk-opt-*`.
  - Stan (2026-12-07): ✅ okno `appearance.html` (część kontraktu `appearance`): zakładki „Ogólne” (styl okna
    głównego) i „Aktywna skórka” (napis – czeka na „Opcje skórki”), kolorystyka z suwakami i „Przywróć domyślne
    wartości”, OK / Anuluj / Zastosuj; przycisk „Dostosuj…” na stronie Skórki; zrzuty 90–91. ✅ (2026-12-08)
    `settings.appearance.options` (odczyt tolerancyjny, domyślne jak wzór; test): „Lista kontaktów” – awatary
    (zawsze / zaznaczony, bez pustych), JID (zawsze / zaznaczony; `span.contact-jid` w szablonie kontaktu, gdy
    różny od nazwy), nagłówek z kontami, przycisk „Kontakty”; „Okno rozmowy” – pasek statusu, przycisk listy
    zakładek; „Efekty wizualne” – rozszerzone efekty (cienie), podświetlanie kontrolek, animacja okien;
    w oknach `data-hk-opt-*` (w kontrakcie), okno 771×540. Awatary – tylko zapis i atrybut do etapu 6.
- ✅ **Opcje skórki**: `skin.options` (`bool` / `choice`, do 32, jak pola ustawień wtyczek), wartości
  w `settings.skin_options` (komenda `skin_options_set` z walidacją), w oknach `data-hk-skin-*`; zakładka
  „Aktywna skórka”. Przykład – skórka „Linie” (tło okien, dymki po lewej); zrzuty 97b–97e.
- ✅ **Kolorystyka** (barwa, nasycenie, jasność; „Przywróć domyślne wartości”). ✅ Przeliczanie w rdzeniu:
  `hejka-theme::recolor` (`Recolor::rgb` – na podstawie AQQ-RS `shift_color_rgb`, `Recolor::png` – obrazki PNG
  skórki przez `png` 0.18; odcienie szarości, piksele przezroczyste, PNG szare i animowane bez zmian; do
  4096 px na bok i 4 Mpx, dekoder do 24 MiB; obcy albo uszkodzony plik – błąd, nie awaria). ✅ `Recolor::style`
  (2026-12-07): wartości zmiennych, wartości deklaracji arkusza (`#rgb[a]`, `#rrggbb[aa]`, `rgb()`/`rgba()`;
  selektory bez zmian), obrazki PNG `data:` w arkuszu i szablonach, inne formaty bez zmian; przeliczane przy
  `skin_style`; `settings.appearance.colors` (odczyt tolerancyjny, test), suwaki w „Dostosuj wygląd”,
  `skin.recolor: false` i wygląd systemowy blokują suwaki (test). Zrzut 92. ✅ Pamięć podręczna skórki dla okien
  (2026-12-08): klucz skórka + wygląd systemowy + kolorystyka, czyszczona przy instalacji i usunięciu dodatku
  (test) – okna otwierane później nie przeliczają obrazków od nowa.
- ✅ **Styl okna głównego i menu kompaktowe** (wzór: AQQ 3.0 `frmThemeOptions` „Styl okna głównego”, przycisk
  menu kompaktowego w belce kompozycji Standard / ProStandard / AQQ7 – ANALIZA AQQ-RS § okno główne i § „Menu
  kompaktowe i rozszerzony pasek tytułu”; kod: AQQ-RS `app/ui/app.js` `showCompactMenu`, `syncCompactIcon`).
  - Opcja „Styl okna głównego” Normalny / Kompaktowy w „Dostosuj wygląd” → Ogólne (`settings.appearance`,
    wartość spoza listy – domyślna; test). Na komputerze domyślnie Normalny, na Androidzie – Kompaktowy.
  - **Kompaktowy**: pasek menu znika, jego miejsce zajmuje jeden rząd – po lewej przycisk menu z ikoną stanu
    bieżącego konta (zmienia się razem ze stanem; napis „Menu” tylko przy szerokim przycisku), dalej przyciski
    widoków (Kontakty, Czaty). Okno zyskuje wysokość jednego paska.
  - **Menu kompaktowe**: łączy „Program”, „Kontakty” i „Pomoc” – zakładki u góry menu (jak Standard) albo
    pozycje „Program” i podmenu „Kontakty” / „Pomoc” (jak ProStandard, AQQ7); wariant wybiera skórka
    (`skin.compact_menu`: `tabs` | `submenus`, brak = `tabs`, inna wartość – odmowa instalacji). Pozycje z tych
    samych list co pasek menu (jedno źródło, bez kopii); skróty klawiszowe działają dalej, `Alt` / `F10` na
    komputerze otwiera menu kompaktowe.
    Poprawka 2026-12-13: na komputerze menu kompaktowe nie przewija się (pole przewijania przycinało podmenu
    „Zaawansowane” i „Kontakty” w wąskim oknie listy); podmenu mieści się w oknie także w pionie (zrzuty
    `97g`/`97h` scenariusza `linie`).
  - **Android**: Kompaktowy usuwa odstępstwo z etapu 5 („pasek menu zostaje na Androidzie”) – menu zostaje
    dostępne jednym przyciskiem, a lista dostaje więcej miejsca. Menu na całą szerokość ekranu, większe pola
    i zakładki pod palec, podmenu rozwijane w miejscu (nie obok), systemowe Wstecz zamyka podmenu, potem menu.
  - ✅ **Telefon bez paska menu** (prośba użytkownika 2026-12-07 – zmienia „Normalny na telefonie zostaje do
    wyboru”): w oknie listy kontaktów na Androidzie nie ma górnego paska menu „Program Kontakty Pomoc” – zawsze
    styl Kompaktowy (także przy zapisanym „Normalny”, np. z importu ustawień; test), pasek ukryty arkuszem od
    pierwszego wyświetlenia (bez mignięcia przed odczytem skórki), pozycji „Normalny” w „Dostosuj wygląd” na
    telefonie nie ma.
  - Części kontraktu skórek: przycisk menu, menu kompaktowe, zakładki menu; skórka wzorcowa wystylowana według
    belki Standard AQQ 3.0 (zrzuty AQQ-RS `screenshots/aqq-orig/Standard/01b`, `07`).
  - Gotowe: test okna na komputerze i na emulatorze (oba warianty, przełączenie stylu bez restartu, zmiana stanu
    zmienia ikonę przycisku), zrzuty, opis w `docs/ANALIZA.md` i `DODATKI.md`.
  - Stan (2026-12-07): ✅ `settings.appearance.main_style` (`auto` / `normal` / `compact`, nieznana – `auto`,
    test; `auto` = Normalny na komputerze, Kompaktowy na Androidzie), `skin.compact_menu` (`tabs` / `submenus`,
    inna wartość – odmowa, test), `<html data-hk-main-style>` / `data-hk-compact-menu`, przycisk `#compact-btn`
    z ikoną stanu w pasku widoków, `#compact-menu` z zakładkami albo podmenu – te same listy co pasek menu
    (przenoszone na czas otwarcia), Alt / F10, Esc i systemowe Wstecz, przełączenie bez restartu; części
    w kontrakcie. Zrzuty 92–94 (komputer). ✅ Test na emulatorze Androida (2026-12-08: bez paska menu,
    menu kompaktowe z zakładkami i ikonami, „Normalny” ukryty w „Dostosuj wygląd”; tam na wąskim ekranie
    przyciski OK / Anuluj / Zastosuj zasłaniały suwaki – kolumny w naturalnej wysokości, pasek przycisków
    przyklejony do dołu z tłem), ✅ skórka wzorcowa wystylowana według belki Standard AQQ 3.0 (2026-12-08,
    przycisk menu i menu kompaktowe w „Standard 2.6-modern” 1.1), ✅ zrzut wariantu `submenus` – skórka „Linie”
    (`compact_menu: submenus`, zrzut 97f).
  - ✅ **Hybrydowy** (po punkcie „Własna ramka okna”): pasek menu zostaje, a przycisk menu kompaktowego i przyciski
    widoków są też w pasku tytułu ramki; bez własnej ramki (wyłączona, Android) Hybrydowy działa jak Normalny.
    `HideAppIcon` wzoru – skórka chowa ikonę okna w pasku tytułu okna głównego arkuszem. Stan (2026-12-08):
    `MainStyle::Hybrid`, `addons::effective_main_style` (test: bez ramki – Normalny), `#tabs` z przyciskiem
    menu przenoszony do `#titlebar-tools`, zrzut 99b.
- ◐ **Własna ramka okna** (decyzja użytkownika 2026-12-07 – zmienia ✖ z 2026-12-06; wzór: ramka AlphaSkins
  w AQQ 3.0 – ANALIZA AQQ-RS § skórka okien, `EXBORDER`, przyciski ramki według `BorderStyle` / `BorderIcons`
  z DFM; kod: AQQ-RS `app/ui/skin.js` – pasek tytułu, przeciąganie, strefy zmiany rozmiaru – oraz
  `app/src/skin.rs` `skinned_frame`, `sync_shadow`, `platform::set_decorations`; AQQ-RS PLAN „Ramka okna ze
  skórki”). Ramkę rysuje program w HTML/CSS – skórka ją tylko stylizuje (bez obrazów AlphaSkins i obcego HTML).
  Stan (przegląd 2026-12-07): wszystkie okna na komputerze mają ramkę systemu (`platform::open`); bez ramki tylko
  dymek powiadomienia (`services.rs`, jak `bsNone` wzoru). Brak części ramki w kontrakcie, opcji i uprawnień okna.
  Kolejność: krok 1 (niżej) przy ramce systemu, potem własna ramka, na końcu przezroczystość i cień – kroki 2–3
  dotykają `skin-contract.json`, `settings.*` i `appearance.*`, więc po zamknięciu bieżących zmian w skórkach.
  - ✅ **Krok 1 – styl ramki jak w DFM przy ramce systemu** (wzór: ANALIZA AQQ-RS § „Przyciski i ikona na pasku
    tytułu”). Dziś każde okno ma zmienny rozmiar i przyciski min / max – rozbieżność z AQQ niezależna od własnej
    ramki. `Win` w `platform.rs` dostaje styl ramki (zmienny rozmiar / stały / okno dialogowe) i przyciski,
    `platform::open` ustawia `resizable`, `minimizable`, `maximizable`: okno główne – ✕, rozmiar zmienny;
    ustawienia i przeglądarka usług (`bsSingle`) – minimalizuj i ✕, rozmiar stały; Dostosuj wygląd (wzór
    `frmThemeOptions`) – ✕, rozmiar stały; okna `bsDialog` – ✕, rozmiar stały, bez ikony: wizytówka
    (`vcard`), zablokowani (`blocked`), pokoje (`room-join`, `room-create`, `room-config`), certyfikat (`cert`),
    transport (`register`); rozmowa, historia, konsola, szukanie (`chat`, `archive`, `console`, `search`) – trzy
    przyciski, rozmiar zmienny. `favorites`, `impexp`, `tasks` – styl z ich DFM (sprawdzić przed zmianą); okna
    bez wzoru w AQQ (Dodatki, instalator dodatków) – według podobieństwa, z powodem w ANALIZIE.
    Rozmiar stały = rozmiar z DFM (sprawdzić, czy treść się mieści, zrzuty). Ten sam opis stylu posłuży
    krokowi 2 (przyciski paska tytułu). Test: tabela okien → flagi; tabela w `docs/ANALIZA.md`.
    Stan (2026-12-08): ✅ `platform::frame_of` (test tabeli), `resizable` / `minimizable` / `maximizable`
    w `platform::open`, okno główne w `tauri.conf.json`; Dodatki – `frmAddons` (domyślne), instalator –
    `frmInstallAddon` (`bsSingle`, ✕), ulubione – `frmChatEditor` (`bsDialog`); zrzuty – treść mieści się
    (poprawione zawijanie zakładek wizytówki).
  - ✅ **Krok 2** – okna na komputerze bez ramki systemu (`decorations: false`); pasek tytułu z ikoną (okno główne
    i okna z ikoną – ikona własnego stanu, rozmowa – stanu rozmówcy), tytułem i przyciskami według rodzaju okna jak w DFM
    (okno główne – ✕; rozmowa, archiwum, konsola, szukanie – trzy przyciski; okna dialogowe – ✕ bez ikony;
    dymki i podpowiedzi – bez ramki). Przeciąganie za pasek, dwuklik maksymalizuje, strefy zmiany rozmiaru na
    krawędziach i w rogach (tylko okna o zmiennym rozmiarze), stan aktywny / nieaktywny.
    Stan (2026-12-08): ✅ `skin.frame`, opcja „Własna ramka okien” (`appearance.system_frame`, domyślnie ramka
    skórki), `platform::sync_frames` (dekoracje i rozmiar okna +2×28 px bez restartu), pasek w `common.js`
    (`data-tauri-drag-region`, `startResizeDragging`), `app/capabilities/frame.json` (test: bez dymka, ekranu
    startowego i okien wtyczek), błąd budowy paska → `frame_failed` → ramka systemu; części i stany
    w kontrakcie; skórka wzorcowa – belka Standard AQQ 3.0. Zrzuty 99a–99e (lista, rozmowa, okno dialogowe,
    powrót do ramki systemu z kontrolą wysokości okna). Maksymalizacji nie da się sprawdzić pod Xvfb (bez
    menedżera okien) – do sprawdzenia ręcznie na Windows i w KDE / GNOME.
  - ◐ **Krok 3** – przezroczystość i cień ramki (wzór: półprzezroczysta ramka AQQ7) – okno przezroczyste, cień w CSS, bez cienia
    po maksymalizacji; ✖ przepuszczanie kliknięć przez cień (Tauri nie ma kształtu okna – jak w AQQ-RS).
    Stan (2026-12-08): ✅ Windows – cień i zaokrąglenia systemu 11 przy własnej ramce (`set_shadow`; do
    sprawdzenia na komputerze użytkownika, także Windows 10); ✖ przezroczyste okno z cieniem w CSS na Linuksie –
    przezroczystość WebKitGTK trzeba włączyć przy tworzeniu okna i wymaga kompozytora, a bez niego okno ma
    czarne tło; ramka bez przezroczystości wygląda tak samo, więc zostaje nieprzezroczysta.
  - Skórka: `skin.frame` (`true` – skórka ma wystylowaną ramkę; brak – ramka systemowa), części kontraktu
    (ramka, pasek tytułu, ikona, tytuł, przyciski min / max / zamknij, strefy rozmiaru) i stany
    `data-hk-active`, `data-hk-maximized`; opcja „Własna ramka okien” w „Dostosuj wygląd” → Ogólne
    (`settings.appearance`, domyślnie włączona, gdy skórka ją ma). Skórka wzorcowa – ramka wzorowana na belce
    Standard AQQ 3.0 (ciemny gradient, przyciski w kwadratach, zrzuty AQQ-RS `screenshots/aqq-orig/Standard/`).
  - Uprawnienia okna w `app/capabilities/` (przeciąganie, zmiana rozmiaru, minimalizacja, maksymalizacja,
    ramka) – tylko dla okien programu; test, że okna wtyczek i podglądu ich nie dostają.
  - Odporność: błąd ramki albo brak kompozytora (Linux bez przezroczystości; ✅ 2026-12-13 – sprawdzenie
    kompozytora, `platform::composited`, test pod Xvfb z `xcompmgr` i bez, zrzuty `99f`/`99g`) – ramka bez
    przezroczystości i cienia, a gdy pasek tytułu się nie zbuduje – powrót do ramki systemu (okno zawsze da się przesunąć
    i zamknąć). Przełączenie skórki lub opcji – bez restartu (`set_decorations` w działających oknach).
  - Platformy: Linux (X11 i Wayland – przeciąganie przez `start_dragging`), Windows (zaokrąglenia i cień
    systemu 11 – sprawdzić z przezroczystością); Android – bez zmian (okna to widoki, ramki nie ma).
  - Gotowe: test okna – przeciąganie, zmiana rozmiaru, min / max / zamknij, przełączenie bez restartu, powrót do
    ramki systemu; zrzuty z ramką i bez; opis w `docs/ANALIZA.md` i `DODATKI.md`.
- ◐ **Wygląd systemowy – wyłączenie skórkowania** (wzór: AQQ-RS „Surowy wygląd systemowy” `__system` –
  ANALIZA AQQ-RS § „Surowy wygląd systemowy i przezroczystość Fluent”; kod: AQQ-RS `crates/aqq-theme` `system`,
  `app/src/platform.rs` `apply_fluent`, `app/tauri.windows.conf.json`). Odstępstwo od AQQ (tam bez kompozycji
  nie było wyglądu) – dla osób, które wolą natywne okna, czytniki ekranu i duży kontrast.
  - Opcja „Wygląd systemowy (bez skórki)” na stronie Ustawienia → Skórki (pierwsza pozycja listy) i w menu
    Program; `settings.appearance` (osobno od wybranej skórki – po wyłączeniu wraca poprzednia). Zmiana od razu we
    wszystkich oknach, bez restartu.
  - Działanie: żadnego arkusza skórki ani palety `--hk-*` programu; zostaje tylko arkusz układu (położenie części
    okien) i minimalny arkusz systemowy – barwy i czcionka systemu (`color-scheme: light dark`, kolory systemowe
    CSS `Canvas`, `ButtonFace`, `Highlight`…), natywne kontrolki, jasny / ciemny motyw według systemu,
    `forced-colors` (duży kontrast Windows) bez poprawek. Ramka okna zawsze systemowa (własna ramka, styl
    Hybrydowy, kolorystyka, opcje skórki – nieczynne i wyszarzone). Ikony stanów – wbudowany zestaw SVG zamiast
    ikon skórki. Warunek: arkusze okien rozdzielone na układ i wygląd (część kontraktu skórek).
  - **Windows – Fluent**: wybór „Przezroczystość okien” Brak / Mica / Acrylic / Mica Alt (`settings.appearance`,
    wartość spoza listy – Brak; test), tylko przy wyglądzie systemowym. Okna z przezroczystym tłem WebView2
    i efektem systemu (`set_effects`), panele półprzezroczyste w CSS (`data-hk-fluent`). Mica i Mica Alt wymagają
    Windows 11 – na Windows 10 pozycje wyłączone, a zapisana wartość działa jak Acrylic albo Brak; efekt, który
    się nie ustawi – okno bez przezroczystości, bez błędu dla użytkownika. Na innych systemach opcji nie ma.
  - Android: wygląd systemowy według jasnego / ciemnego motywu telefonu (kolory systemowe CSS), bez Fluent.
  - Gotowe: testy ustawień (wartości spoza listy), test okna – przełączanie skórka ↔ systemowy we wszystkich
    oknach, zrzuty jasny i ciemny na Linuksie; Fluent sprawdzony na Windows 11 (Mica, Acrylic, Mica Alt)
    i Windows 10 (Acrylic); opis w `docs/ANALIZA.md`, `DODATKI.md` (co skórka traci przy wyglądzie systemowym)
    i README (platformy).
  - Stan (2026-12-07, wydanie 0.2.1): ✅ `settings.appearance` (`system`, `fluent`; nieznana wartość – Brak,
    test w `hejka-core`), pozycja „Wygląd systemowy (bez skórki)” na stronie Skórki i w menu Program, zmiana bez
    restartu we wszystkich oknach (`skin-changed`); włączenie skórki z instalatora kończy wygląd systemowy.
    ✅ Arkusze okien: kolory wpisane w reguły przeniesione do zmiennych `--hk-*` (wygląd skórki wbudowanej bez
    zmian); `app/ui/system.css` podmienia je na kolory systemowe CSS przy `<html data-hk-appearance="system">`,
    kontrolki natywne, `forced-colors`. ✅ Fluent w kodzie: wersja Windows z `ver` (Mica od 22000, Mica Alt od
    22621, Acrylic od 17763), zapisany efekt, którego system nie ma – najbliższy słabszy (test), okna
    z przezroczystym tłem tylko na Windows (`tauri.windows.conf.json`, `transparent` w `platform::open`);
    kompilacja na Windows sprawdzona (`cargo xwin clippy`). ✅ Test okna – `tools/screenshots.sh` (zrzuty 80–84:
    menu, jasny, Ustawienia → Skórki, ciemny – motyw z ustawień GTK, bez portalu pulpitu; powrót do skórki).
    ◐ Fluent na prawdziwym Windows 11 – Mica i Acrylic, jasny i ciemny, przełączanie bez restartu działa (zrzuty
    użytkownika 2026-12-07); ☐ Mica Alt – do sprawdzenia przez użytkownika (tu nie ma Windows).
    ◐ Windows 10 (zrzuty użytkownika 2026-12-09, wydanie 0.5.1): Acrylic działa (rozmycie za listą kontaktów
    i rozmową), Brak – poprawnie, skórka Standard z własną ramką – poprawnie (okno główne tylko ✕, rozmowa – trzy
    przyciski, jak w kroku 1). Usterka przy Acrylic: ciemny obiekt za oknem rozmowy przebijał w pełni – pasek
    kart i pasek narzędzi czarne, napisy nieczytelne (Windows 10 nie zabarwia starego Acrylic). ✅ Poprawione:
    zabarwienie według motywu systemu (`platform::acrylic_tint`, test), ponownie przy zmianie motywu; opis –
    `docs/ANALIZA.md` § wyglądu systemowego. ☐ Obejrzeć na Windows 10 przy następnym wydaniu.
    ✖ Pas Acrylic poza oknem (niewidzialne pola zmiany rozmiaru ramki systemu na Windows 10) – ograniczenie
    systemu, Acrylic zostaje (decyzja użytkownika 2026-12-10); opis – `docs/ANALIZA.md`.
    ✅ Ikony stanów z wbudowanego zestawu SVG (punkt „Ikony”, 2026-12-08). ✅ Wyszarzenie opcji skórki:
    kolorystyka (wcześniej), zakładka „Aktywna skórka” z napisem (2026-12-08); własna ramka – z jej punktem.
- ◐ **Wygląd systemowy bliżej systemu** (zlecenie użytkownika 2026-12-27; opis w `docs/ANALIZA.md`):
  - ✅ Etap 1: akcent z systemu (Linux, Windows, Android 12+), tła i ramki z motywu na Linuksie i Androidzie,
    ikony jednobarwne, podgląd w Ustawieniach. Sprawdzone: Breeze ciemny, Adwaita jasna i ciemna, zmiana akcentu
    w trakcie pracy, emulator Androida 16. ☐ Windows w prawdziwym systemie, telefon użytkownika.
  - ✅ Etap 2: styl kontrolek według systemu (Breeze, Adwaita, Fluent, Material) i rozmiar czcionki systemu na
    komputerze; makiety – zrzuty z programu, użytkownik polecił robić etapy do końca bez przerwy na akceptację.
    Fluent obejrzany tylko na Linuksie (`HEJKA_TEST_SYSTEM_STYLE`). ☐ Windows 11 w prawdziwym systemie.
  - ✅ Etap 3: rozmycie tła w KDE (Ustawienia → Skórki, domyślnie wyłączone). Sprawdzone przy starcie programu na
    osobnym KWin 6.7. ☐ Przełączenie w działającym programie na prawdziwym pulpicie.
- ✅ **Poprawki po teście na Windows 11** (2026-12-08; zrzuty użytkownika 2026-12-07, wydanie 0.2.1, wygląd systemowy; usterki
  widoczne niezależnie od wyglądu – etap w nawiasie):
  - ✅ Fluent, jasny Acrylic: licznik grupy „(0/1)” w nagłówku „Kontakty” nieczytelny (`.group-count` w kolorze
    `--hk-accent-muted` na szarym pasku `--hk-group-*`) – w `system.css` kolor licznika z `CanvasText`/`GrayText`;
    przejrzeć zrzutem pozostałe barwy „przygaszone” na tle półprzezroczystym (jasny Acrylic i Mica).
    Zrobione: przy `data-hk-fluent` `--hk-accent-muted` = `CanvasText`, `--hk-muted` / `--hk-dim` – przygaszenie
    przezroczystością zamiast mieszania z `Canvas`; do obejrzenia na Windows przy następnym teście.
  - Bez poprawki (zachowanie systemu): okno nieaktywne traci Acrylic i dostaje jednolite tło, Mica przygasa –
    tak robi Windows 11; opisane w `docs/ANALIZA.md` § wyglądu systemowego.
  - ✅ (etap 1) Pasek kart okna rozmowy przy wielu kartach: ostatnia karta ucięta („n…”), karta aktywna może być
    poza widokiem, a pasek przewija się tylko niewidocznym suwakiem (`#tab-strip` `scrollbar-width: none`). Karty
    zwężają się do najmniejszej szerokości (`min-width: 0` na `.tab` i `.tab-name`, nazwa z wielokropkiem), aktywna
    przewijana do widoku, kółko myszy przewija pasek; lista kart (`#tab-list`) zostaje. Zachowanie paska – sprawdzić
    z § okna rozmowy w ANALIZIE AQQ-RS (wzór `frmSend`) przed zmianą.
  - ✅ (etap 1) Własny JID na liście kontaktów („JA”) zawsze niedostępny, licznik grupy 0/1: obecność własnego
    konta idzie tylko do `Event::OwnResource` (`hejka-xmpp` `session.rs`, gałąź `own`), `Event::Presence` dla
    własnego JID nie powstaje. Kontakt z własnym JID pokazuje stan najlepszego połączenia konta (z bieżącym);
    test na serwerze testowym.
  - ✅ (etap 7) Rozmowa z „Hejka-Win (moje połączenie)”: każda wysłana wiadomość wraca jako przychodząca w tej
    samej sekundzie (okno rozmowy i Historia: „Ja – elo” i „…/Hejka-Win – elo”), a „Zasoby: 1 połączenie”
    wskazuje, że to może być bieżące połączenie, choć sesja pomija zasób równy związanemu (`self.resource`).
    Sprawdzić konsolą XML na Windows (związany zasób a zasób z obecności, czy nie działała druga kopia programu
    albo „duch” poprzedniej sesji); jeśli to własne połączenie – poprawić porównanie i nie pokazywać go w Zasobach.
    Zrobione bez konsoli z Windows: drugi bezpiecznik w modelu – zasób równy bieżącemu (z `Online`) nie trafia do
    Zasobów, a wiadomość od własnego pełnego JID (wysłana do samego siebie) nie wraca jako przychodząca (test).
  - ✅ (etap 2) Historia: rozmówca w spisie i w nagłówkach wiadomości jako surowy JID z zasobem
    („sdorpl@jix.im/Hejka-Win”), a w oknie rozmowy jako „Hejka-Win (moje połączenie)” – ta sama nazwa w obu
    miejscach (nazwa z listy kontaktów albo opis połączenia, JID w podpowiedzi).
  - ✅ (etap 2) Pokój z hasłem: dołączenie z listy pokoi kończy się paskiem błędu „Pokój wymaga hasła albo hasło jest
    nieprawidłowe: A password is required to enter this room”. Przy `not-authorized` (osobny rodzaj błędu
    w `Event::RoomError`, nie tekst) otworzyć okno „Dołącz do pokoju” z pokojem i pseudonimem, kursor w polu
    hasła – w AQQ hasło wpisuje się w oknie dołączania (`TfrmChatJoin`: „Wpisz hasło, jeżeli jest wymagane”);
    tekst serwera tylko w podpowiedzi. Test: serwer testowy (`testserver/muc.rs` zwraca już `NotAuthorized`).
- ✅ **Polecane zestawy**: `skin.suggests` (emotki, dźwięki) – pytanie przy włączeniu skórki (strona Skórki –
  w szkicu ustawień; instalator – komendy `skin_suggests` / `skin_suggests_apply`, rdzeń sprawdza, że zestaw jest
  zainstalowany, sprawny i nie włączony; test). Przykład – „Linie” poleca „Kropki”; zrzut 85a.
- ✅ **Ekran powitalny** (opcjonalnie): `skin.splash` i opcja „Pokazuj ekran powitalny”. Wzór: AQQ-RS
  `app/src/theme_options.rs` (`SplashView`, `open_splash`). `hejka-theme::splash` (obrazek PNG / JPEG / WebP do
  1 MiB, napis: położenie 0–2000, kolor `#rgb`/`#rrggbb`, 8–24 pt; testy), `Library::skin_splash`, okno
  `splash` (`app/src/splash.rs`: ukryte do wczytania obrazka, `splash_ready` z rozmiarem w granicach – test,
  zamknięcie po 2,2 s / kliknięciu / klawiszu), opcja w Ustawienia → Ogólne (domyślnie wyłączona, tylko
  komputer). Przykład – „Linie”; zrzut 98. Odstępstwo: bez dźwięku powitania (wzór miał opcjonalny dźwięk
  kompozycji) – ☐ jeśli użytkownik zechce.
- ✖ Skrypty w skórkach (szablony HTML – tak, od 2026-12-07, punkt wyżej), ramki z obrazów AlphaSkins (ramkę
  rysuje program, skórka – CSS), zgodność z kompozycjami AQQ – decyzja 2026-12-06 i zasada „dane z zewnątrz są
  obce”; ramki obrazkowe dymków i poświata – `border-image` w arkuszu
  (przykład w skórce wzorcowej).
