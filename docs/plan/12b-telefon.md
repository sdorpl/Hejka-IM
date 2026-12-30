# 12b – telefon: interfejs dotykowy, menu kompaktowe i gesty ◐ (dawny etap 13)

Spis etapów: [PLAN.md](../PLAN.md)

Zlecenie użytkownika 2026-12-09: lepsze doświadczenie na telefonie – nowocześniejsze menu kompaktowe na wzór
AQQ-RS i gesty. Ponad AQQ (AQQ nie miał wersji na telefon) – odstępstwa opisane w `docs/ANALIZA.md` § Android.
Zasada: **każdy gest ma widoczny odpowiednik** (przycisk albo pozycja menu) – gest przyspiesza, niczego nie
ukrywa; **na komputerze bez zmian** (gesty, arkusze i nowy wygląd tylko na telefonie – klasa `mobile`, zob.
„Wygląd docelowy”). Bez nowych zależności (zdarzenia wskaźnika w WebView); wibracja – patrz F.

**Wzór z AQQ-RS** (czytanie, nie kopiowanie zdekompilowanego): pasek okna głównego na telefonie
(`app/ui/skin.js` `buildMobileBar`, `app/ui/app.css` `#mobile-home-bar`) – po lewej przycisk menu kompaktowego
z ikoną stanu, napisem i strzałką `▾`, po prawej przyciski widoków i Ustawienia; menu kompaktowe
(`app/ui/app.js` `showCompactMenu`) na całą szerokość, zakładki Program / Kontakty / Pomoc albo podmenu
(`hide_tabs_in_compact_menu`), pozycje ≥ 44 px, bez skrótów klawiszowych, zaokrąglone pola w wyglądzie
systemowym; przytrzymanie 500 ms = menu kontekstowe (`bridge.js`). Hejka ma dziś to samo w uboższej postaci
(`index.html` `#tabs` / `#compact-menu`, `main.js` „menu kompaktowe” – listy z paska menu przenoszone na czas
otwarcia) – etap to rozwija, nie zastępuje: jedno źródło pozycji i oba warianty skórki (`skin.compact_menu`) zostają.

#### Wygląd docelowy – zmodernizowany Standard na telefonie (zaakceptowany 2026-12-09) ✅

Decyzja użytkownika 2026-12-09: modernizacja mobilnego interfejsu to **zmodernizowana skórka domyślna
„Standardowy” (Standard 2.6-modern)** według projektu `docs/projekt/telefon.html`, ekrany S1–S6 (wzory:
`docs/projekt/wzory/S1-standard.png` … `S6-standard.png`). Ekrany A1–D2 projektu (wygląd systemowy) pokazują
układ i gesty; kolory i kształty w skórce domyślnej – według S1–S6.

**Komputer – dotychczasowy wygląd bez zmian** (decyzja użytkownika 2026-12-09): okno listy, menu (pasek menu
i menu kompaktowe rozwijane spod przycisku), menu kontekstowe, rozmowa i pozostałe okna Standardu na Linuksie
i Windows wyglądają i działają jak dziś. Zasady:
- Nowe reguły skórki w bloku dla telefonu `html.mobile` (klasa z `common.js`, tylko Android), nie w `@media
  (pointer: coarse)` – zapytanie o wskaźnik obejmuje też laptopy i tablety z Windows z ekranem dotykowym.
  Istniejący blok `pointer: coarse` w `skin.css` zostaje bez zmian.
- Nowe części (arkusz, szybkie polecenia, zakładki segmentowe, dolny pasek, tła gestów) program buduje tylko na
  telefonie – na komputerze nie ma ich w DOM; klasy kontraktu wspólne, wygląd domyślny też pod `.mobile`.
- Moduł gestów (A) włącza się tylko przy `mobile`; skróty klawiszowe, prawy przycisk i podpowiedzi na komputerze
  bez zmian.
- Sprawdzenie: zrzuty scenariuszy `wyglad` i `rozmowa` na komputerze przed zmianą i po niej – piksel w piksel
  (różnica tylko tam, gdzie zmiana jest zamierzona i opisana w commicie).

**Wygląd na telefonie (S1–S6)** – barwy i kształty z `docs/przyklady/standard-2-6-modern/skin.css` (zmienne
`--std-*`, `--hk-*`), zaokrąglenia dotykowe 8–10 px zamiast 3 px:
- **Tło:** granat z promienistym rozjaśnieniem od środka (jak dziś); pasek systemowy i górny pasek w `--std-header`.
- **Pasek górny (wariant A) / dolny (wariant B – decyzja 1):** przycisk menu – gradient `#2c3247 → #141826`,
  ramka `#4a5270`, ikona stanu, nazwa konta, stan i `▾`; przyciski widoków 46 px z ikonami 30 px, wybrany widok –
  wklęsłe pole `#0a0c13` z ramką `#7a829c` i wewnętrznym cieniem; plakietka nieprzeczytanych czerwona; lupa.
  Dolny pasek (B) – gradient paska stanu `#1a1e2c → #0e1018`, ramka górna `#2c3247`, wybrany widok – to samo
  wklęsłe pole.
- **Karta „Ja”:** gradient `#181c2b → #0d1018`, ramka `#2c3247`, zaokrąglenie 10 px; awatar kwadratowy 46 px
  z ikoną stanu w rogu, nazwa pogrubiona ze stanem obok, opis pod kreską.
- **Lista:** grupy jako paski-pigułki (gradient `--std-pill-*`, ramka `#454d6a`, 44 px, `−`/`+` w kwadracie,
  licznik szary, zielone kółko przełącznika rozłączonych); kontakt 54 px – ikona stanu (bez awatara, jak dziś),
  nazwa pogrubiona 15,5 px, opis szary; nieprzeczytane – koperta zamiast ikony stanu i licznik w złotym kółku
  (`--hk-accent`); przytrzymany / zaznaczony – niebieski gradient zaznaczenia (`--std-blue-*`, ramka `#4677b3`).
- **Arkusz menu (S2):** tło menu skórki `rgba(16,19,29,.97)`, jasna ramka `#6a7290`, uchwyt w kolorze ramki,
  przyciemnione tło okna; nagłówek „Ja” z ołówkiem (opis); 7 stanów jako pigułki, wybrany – gradient
  zaznaczenia; szybkie polecenia – przyciski skórki (`--std-button-*`, ramka `#5a6178`) ze złotymi ikonami;
  zakładki Program / Kontakty / Pomoc jak `.compact-tabs` (skórka ma `compact_menu: tabs`); pozycja pod palcem –
  gradient zaznaczenia.
- **Arkusz akcji (S4):** ten sam styl, nagłówek obiektu (awatar, nazwa, stan, JID), 4 akcje jako przyciski
  skórki, „Usuń…” w kolorze ostrzeżenia `#f08a80`.
- **Gesty (S5):** pod wierszem – zielony gradient (`#3fae2f → #1d6418`, „Napisz”) i gradient zaznaczenia
  („Wizytówka”); wskaźnik odświeżania i kropki widoków złote.
- **Rozmowa (S6):** belka rozmowy w gradiencie belki okna (`#23283a → #11141e`); dymki z obecnego wariantu
  dotykowego (przychodzące z cienką ramką, własne `#2e3652` ze złotą ramką, nazwa pogrubiona, godzina
  `--std-date`); pasek narzędzi skórki z kreskami między ikonami (44 px); cytat odpowiedzi ze złotym paskiem;
  pole pisania `#0a0c13` z ramką `#3e455d`; przycisk Wyślij – złoty gradient `#ffe14d → #d4a017`.
- Skórka zostaje ciemna niezależnie od motywu telefonu; jasny / ciemny motyw telefonu – tylko wygląd systemowy.
- ✅ (2026-12-15: skórka 1.4 – także nagłówek rozmowy i szuflada z 12c; porównanie zrzutów emulatora z S1–S6 – F)
  Wdrożenie: style w `docs/przyklady/standard-2-6-modern/skin.css` (blok `html.mobile`, wersja skórki 1.3)
  w commitach części B–E, razem z klasami kontraktu; podglądy skórki (`podglad/`) bez zmian – to zrzuty z komputera.

**Zakres zmian: program i skórka** (ustalenie 2026-12-09). Sama skórka nie wystarczy: skórka to zmienne, arkusz
CSS i szablony HTML bez skryptów – zmienia wygląd i układ tego, co program buduje, ale nie dodaje zachowania ani
nowych elementów okna. Proporcje – ok. 80 % pracy w programie (interfejs JS, trochę rdzenia), ok. 20 % w skórce.
- **Program – interfejs (`app/ui/`):** moduł gestów w `common.js` (przytrzymanie, przesunięcia, przeciąganie
  arkusza, wibracja, strefy systemowego Wstecz – część A); arkusze od dołu zamiast menu rozwijanego spod
  przycisku i menu kontekstowych przy palcu – arkusz z uchwytem i przyciemnionym tłem, nagłówek (Ja / obiekt),
  rząd 7 stanów, siatka szybkich poleceń, Wstecz warstwa po warstwie (`main.js`, kod menu w `common.js` – B, C);
  dolny pasek nawigacji w `index.html` z przeniesieniem przycisków widoków (tylko wariant B – decyzja 1); gesty
  w oknach – odsłanianie akcji spod wiersza, przełączanie widoków, przeciągnięcie listy w dół, odpowiedź
  przesunięciem wiadomości, szczypanie z zapisem wielkości czcionki (D).
- **Program – rdzeń (Rust, niewiele):** ustawienia `settings.touch` („Gesty przesuwania”) i wielkość czcionki
  rozmowy – granica danych z testem; uprawnienie `VIBRATE` w manifeście Androida; jeśli przeciągnięcie listy ma
  odświeżać listę kontaktów – polecenie ponownego pobrania listy (decyzja 3).
- **Kontrakt skórek:** nowe klasy (arkusz, uchwyt, nagłówek, siatka szybkich poleceń, rząd stanów, zakładki
  segmentowe, sekcja, dolny pasek, tła gestów) w kontrakcie (`app/ui/skin-contract.json`, `crates/hejka-theme`)
  i w `docs/DODATKI.md` – bez nich skórka nie ma czego stylować.
- **Skórka Standard (sam CSS):** blok `html.mobile { … }` w `docs/przyklady/standard-2-6-modern/skin.css`
  z wyglądem S1–S6; `.mobile` jest już w kontrakcie, więc selektor przejdzie walidację skórki. Bez zmian
  w programie da się od razu tylko część (większe pola, zaokrąglenia, kolory listy, dymki); arkusz, szybkie
  polecenia, rząd stanów i gesty – po zmianach programu.
- **Kolejność w commitach:** każdy nowy element w jednym commicie z klasą w kontrakcie, wyglądem domyślnym
  (wygląd systemowy) i stylem w Standardzie – wszystko pod `.mobile`, więc komputer bez zmian.

#### A. Wspólna obsługa dotyku (`common.js`, fundament B–E) ✅

- ✅ (2026-12-10: `Hejka.touch` – hold, swipe, flick, drag, pinch; zrzut `telefon` t05) Moduł gestów w `common.js` (jeden dla okna głównego i widoków w ramkach): na zdarzeniach `pointer*` –
  **przytrzymanie** (500 ms jak AQQ-RS, ruch > 10 px albo przewinięcie anuluje, po wyzwoleniu bez `click`),
  **przesunięcie poziome** z progiem (≥ 40 px i przewaga nad ruchem pionowym, inaczej oddaje przewijanie listy),
  **przeciągnięcie pionowe** arkusza; `touch-action` ustawiane per element, nie globalnie. Dziś przytrzymanie
  idzie przez systemowe `contextmenu` WebView – przejście na własne usuwa zaznaczanie tekstu i lupę przy
  przytrzymaniu kontaktu i daje ten sam czas na wszystkich telefonach.
- ✅ Strefy krawędzi (≈ 24 px z lewej i prawej) zostawione systemowemu gestowi Wstecz Androida – gesty programu
  zaczynają się dalej od krawędzi.
- ✅ Odpowiedź wizualna: podświetlenie przy dotknięciu, element podąża za palcem przy przesunięciu, sprężynowy
  powrót przy anulowaniu; animacje skracane do zera przy `prefers-reduced-motion`.
- ✅ Ustawienia → Ogólne (tylko telefon): „Gesty przesuwania” wł./wył. (`settings.touch.swipes`, nieznana
  wartość – domyślna; test odczytu). Przytrzymanie działa zawsze.

#### B. Menu kompaktowe – arkusz od dołu (rozwinięcie wzoru AQQ-RS) ✅

- ✅ (2026-12-10: wariant A – opcja „Pasek widoków na dole ekranu” wyłączona; zrzut `telefon` t09) **Pasek górny jak AQQ-RS:** przycisk menu = ikona stanu + nazwa/stan bieżącego konta (zamiast „Menu”) + `▾`,
  po prawej przyciski widoków z plakietką nieprzeczytanych i lupa (12a „Wyszukiwarka”); pola ≥ 48 px.
- ✅ **Arkusz od dołu** zamiast menu rozwijanego spod przycisku: przyciemnione tło, uchwyt u góry, wysokość do
  ~85 % ekranu z przewijaniem, zamknięcie – dotknięcie tła, przeciągnięcie w dół, Wstecz (najpierw rozwinięte
  podmenu, potem arkusz – jak dziś). Poprawka 2026-12-10 (błąd w 0.7.0): arkusz zamknięty tłem,
  uchwytem albo Wstecz zabierał menu z DOM – kolejne „Menu” dawało „Błąd okna … querySelector”; menu wraca na
  miejsce przy każdym zamknięciu (zrzut `telefon` t06b), a jednakowe komunikaty błędów łączą się w jeden z „(×N)”.
- ✅ (2026-12-10: sześć stanów – „Niewidoczny” tylko w sieciach z wtyczek, zob. `docs/ANALIZA.md`; 2026-12-11: przełącznik
  obejmuje konta sieci z wtyczek – np. „GG 1234” ze stanami i ikonami GG; emulator) **Nagłówek arkusza – „Ja”:** awatar, nazwa, opis; rząd przycisków stanu (Dostępny, Pogadam, Zaraz wracam,
  Nieobecny, Zajęty, Niewidoczny, Rozłączony) – zmiana stanu jednym dotknięciem; „Zmień opis…”; przy wielu
  kontach – przełącznik konta, którego dotyczy stan (polecenie „wszystkie konta” jak w menu stanu).
- ✅ **Szybkie polecenia** (siatka 4 ikon pod nagłówkiem): Nowa rozmowa, Dodaj kontakt, Szukaj, Dołącz do pokoju –
  te same akcje (`data-action`) co w pasku menu.
- ✅ (2026-12-10: zakładki i sekcje; 2026-12-12: animacja wysokości sekcji 0,2 s, bez niej przy „ogranicz ruch”, zakładki 44 px; zrzut `telefon` t08) **Reszta pozycji** z list paska menu (jedno źródło, bez kopii): wariant `tabs` – zakładki segmentowe
  Program / Kontakty / Pomoc; wariant `submenus` – sekcje rozwijane w miejscu (akordeon) z animacją wysokości.
  Ikona przy każdej pozycji (zestaw ikon skórki), znaczniki zaznaczenia po prawej, wyłączone pozycje wyszarzone.
- ✅ Kontrakt skórek: klasy arkusza (tło, uchwyt, nagłówek, siatka szybkich poleceń, zakładki segmentowe, sekcja)
  w `crates/hejka-theme` i dokumencie kontraktu (`tools/skin-contract-doc.py`); wystylowane w skórce wbudowanej,
  wyglądzie systemowym (jasny / ciemny) i przykładowych; skórka bez nowych klas – czytelny wygląd domyślny.
- ✅ Komputer bez zmian: styl Kompaktowy na komputerze nadal otwiera menu spod przycisku.

#### C. Arkusze akcji zamiast menu kontekstowych ✅

- ✅ (2026-12-10: `Hejka.popup` → `actionSheet`; nagłówek, szybkie polecenia, reakcje w pierwszym rzędzie; zrzut `telefon` t05, t11) Na telefonie każde menu kontekstowe (`common.js` menu – kontakt, grupa, pokój, uczestnik, wiadomość,
  transfer, zdarzenie w „Powiadomieniach”) otwiera się jako arkusz od dołu z nagłówkiem obiektu (awatar,
  nazwa, stan / treść wiadomości skrócona), te same pozycje i podmenu rozwijane w miejscu. Jedna zmiana
  w kodzie menu, nie w każdym oknie.
- ✅ (2026-12-10: zrzut `telefon` t12) Okna dialogowe (`<dialog>`: pytania, nowe konto, opis) – na telefonie przyklejone do dołu ekranu nad
  klawiaturą, przyciski na pełną szerokość.

#### D. Gesty ◐

- ✅ (2026-12-10: poza wierszami i na dolnym pasku; zrzut `telefon` t14, t15) **Lista kontaktów / Czaty / Powiadomienia – przesunięcie w bok po obszarze listy** przełącza widok
  (kolejność jak przyciski widoków), z animacją przesuwania.
- ✅ (2026-12-10: obie strony; 2026-12-12: tryb zaznaczania przytrzymaniem – pasek ✕ / „Zaznaczone: N” / ⋮, w trybie bez przesuwania; zrzut `telefon` t05a, t05, t02d, t02e) **Wiersz kontaktu:** przesunięcie w prawo – „Odpowiedz/Napisz” (otwiera rozmowę z fokusem w polu pisania),
  w lewo – wizytówka; ikona akcji odsłaniana spod wiersza. Wiersz w trybie zaznaczania (12a „Zbiorowe
  zarządzanie”) – bez przesuwania.
- ✅ (2026-12-10: „Cofnij” przy usunięciu – polecenie po 5 s; przeczytane – od razu, bez cofnięcia; zrzut t16, t17) **Widok „Powiadomienia”:** przesunięcie wiersza w bok – oznacz jako przeczytane / usuń zdarzenie
  (odpowiedniki z menu wiersza; cofnięcie z paska „Cofnij” przez kilka sekund).
- ✅ (2026-12-10: zrzut t12, t13) **Rozmowa – przesunięcie wiadomości w prawo:** odpowiedź z cytatem (polecenie „Odpowiedz” z etapu 8b D);
  przytrzymanie wiadomości – arkusz akcji (C) z reakcjami w pierwszym rzędzie.
- ✅ (2026-12-10: `chat_font_set`, granice w `hejka-core` z testem; emulator – dwa palce przez CDP: 160 % i 80 % na granicach, zapis w ustawieniach) **Rozmowa – szczypanie** zmienia wielkość czcionki wiadomości (zapis w ustawieniach okna rozmowy,
  zakres 80–160 %, test granic).
- ✖ (decyzja użytkownika 2026-12-10 nr 3 – pominięte) **Przeciągnięcie w dół na liście kontaktów** (u góry listy): przy rozłączonych kontach – „Połącz”, przy
  połączonych – odświeżenie listy i awatarów; wskaźnik jak w systemie. Do potwierdzenia przy projekcie układu
  (może przeszkadzać przy przewijaniu długich list).
- ◐ (2026-12-10: emulator – wsunięcie ~330 ms, wysunięcie przy Wstecz ~270 ms, bez animacji przy „ogranicz ruch”; gest Wstecz od krawędzi zamyka warstwę jak przycisk; podgląd gestu ✅ 2026-12-30, niżej) **Stos widoków:** przejście widoku animowane (wsunięcie z prawej, wysunięcie przy Wstecz); systemowy gest
  Wstecz z podglądem (Android 14+, `enableOnBackInvokedCallback`) – sprawdzić, czy Tauri/WebView go przepuszcza
  własnego gestu „przesuń od krawędzi = Wstecz” nie dodajemy (konflikt z systemowym).
  ✅ 2026-12-30 podgląd: przy geście Wstecz widok odsuwa się za palcem (do 30 % szerokości) i odsłania to, co pod nim;
  porzucony gest cofa widok, dokończony zamyka go od tego miejsca. Bez podglądu, gdy Wstecz zamknęłoby najpierw coś
  w widoku (arkusz, szuflada, głębszy poziom ustawień). Emulator (Android 16, gesty systemowe); ☐ telefon ARM.
  2026-12-15: `enableOnBackInvokedCallback` w manifeście, obsługa Wstecz programu włączona tylko, gdy jest co
  zamknąć (`back_state`) – na liście kontaktów system pokazuje podgląd powrotu do pulpitu. ✅ emulator (Android 16,
  2026-12-15): z Powiadomień Wstecz obsługuje program (powrót do kontaktów), na liście – system (przejście
  `CLOSE` do pulpitu); Wstecz w rozmowie zamyka najpierw szufladę. ✅ POCO (Android 15, kopia `pl.hejka.im.test`,
  2026-12-15): `setBackEnabled` przy wejściu do Powiadomień i przy powrocie do listy; ☐ systemowe Wstecz ręką na
  liście (adb nie wysyła klawiszy na tym telefonie).

#### E. Układ pod kciuk ◐

- ✅ (2026-12-10: część 0/B – domyślnie włączona, decyzja 1; zrzut `telefon` t03, t09) Opcja (tylko telefon) „Pasek widoków na dole ekranu” – przyciski widoków i menu w dolnym pasku nawigacji,
  pasek „Ja” na górze; domyślna wartość – decyzja przy akceptacji projektu (wzór AQQ-RS ma pasek u góry).
  Pasek stanu przy dolnym pasku – tylko z kontami sieci z wtyczek (ikona GG i jej stany; 2026-12-11, zgłoszenie
  użytkownika: bez niego stanu konta GG nie dało się wybrać; emulator).
- ◐ (2026-12-10: „Wyślij” 52×48 px, narzędzia w rzędzie pod polem; zrzut t13; emulator: z klawiaturą okno maleje do 554 px, pole i „Wyślij” nad klawiaturą; 2026-12-12: niski ekran < 320 px (`visualViewport`, `data-hk-low`) – bez paska tytułu widoku, zakładek, narzędzi, tematu pokoju i stopki, zostają wiadomości, pole i „Wyślij”; zrzut `telefon` t22 przy oknie 360×260; ☐ emulator/telefon z klawiaturą na dzielonym ekranie) Pole pisania w rozmowie: przycisk Wyślij ≥ 48 px, emotki i załącznik w jednym rzędzie, pasek nad
  klawiaturą (jest) – sprawdzić z wysoką klawiaturą i trybem dzielonego ekranu.
- ◐ (2026-12-10: okno główne, rozmowa, arkusze, okna pytań; emulator przy 130 %: lista, dolny pasek i arkusz menu czytelne (napisy szybkich poleceń w dwóch wierszach); 2026-12-12: ✅ Ustawienia – „Bezpieczeństwo” mieści się (`fieldset` bez minimalnej szerokości treści), pozycje pulpitu, przyciski stron i stopki, przełączniki i wiersze list ≥ 44 px (zrzut `telefon` t02a–t02c); ✅ zakładki arkusza menu 44 px; ✅ okna pokoi, usług, Ad-Hoc, certyfikatu, ulubionych, import/eksportu, rejestracji, wyszukiwania, zadań, wizytówki, konsoli i zablokowanych – reguły 360 px (zrzut t19a – dołączanie; reszta bez zrzutu); ✅ 2026-12-30 emulator przy 130 %: własna wizytówka, dołączanie, nowy pokój, usługi, wyszukiwanie, transporty, ulubione, Ad-Hoc – bez wyjścia poza ekran; ☐ certyfikat, zadania, konsola, zablokowani) Pola dotyku ≥ 48 dp w całym programie (przegląd okien z etapu „Układ pozostałych okien”), czytelność przy
  dużej czcionce systemu (skala 130 %) – bez uciętych napisów.

#### F. Decyzje i projekt

- ✅ Wibracja (zgoda użytkownika 2026-12-09): uprawnienie `VIBRATE` w manifeście Androida, `navigator.vibrate`
  w WebView (bez nowego crate'a) – krótka przy przytrzymaniu i przy przekroczeniu progu przesunięcia; bez
  wibracji, gdy system wyłącza wibracje dotyku albo `navigator.vibrate` nie działa (wtedy tylko sygnał wizualny).
- ◐ **Projekt układu (2026-12-09): `docs/projekt/telefon.html`** (wygląd skórki domyślnej S1–S6 zaakceptowany,
  decyzje 1–4 otwarte). **Wzory (PNG w repo, prośba użytkownika 2026-12-09 – wyjątek od „bez zrzutów
  w repo”, bo to wzorzec projektu, nie zrzut programu): `docs/projekt/wzory/`** – po jednym pliku na ekran:
  `A1…D2-systemowy-jasny.png` / `-ciemny.png` (wygląd systemowy) i `S1…S6-standard.png` (skórka domyślna). Przy
  wdrożeniu każdej części zrzut z emulatora porównać z odpowiednim wzorem; zmiana makiety = ponowne wygenerowanie
  wzorów w tym samym commicie: dla każdego ekranu `google-chrome --headless=new --no-sandbox --hide-scrollbars
  --force-device-scale-factor=2 --window-size=384,1010 --screenshot=docs/projekt/wzory/<plik>.png
  "file://$PWD/docs/projekt/telefon.html#<ekran>[-ciemny]"` (adres z `#A1`, `#S2`, `#D1-ciemny` pokazuje
  jeden ekran). – makieta statyczna (wygląd systemowy jasny
  i ciemny, ikony z `app/ui/icons`, kontakty zmyślone). Zrzuty PNG (poza repo):
  `google-chrome --headless=new --no-sandbox --hide-scrollbars --force-device-scale-factor=2
  --window-size=1240,5250 --screenshot=target/screenshots/projekt-telefon/projekt-jasny.png
  "file://$PWD/docs/projekt/telefon.html"` (ciemny – adres z `#ciemny`). **Przy zleceniu wdrożenia etapu 13
  najpierw pokazać użytkownikowi ten projekt (oba zrzuty) i zebrać decyzje poniżej**; potem zrzuty
  z emulatora z wdrożenia porównać z makietą. Ekrany:
  - **A1 / A2 – wariant A, pasek u góry (wzór AQQ-RS):** przycisk menu z ikoną stanu, nazwą konta i `▾`, widoki
    z plakietką i lupa po prawej; menu jako arkusz od dołu: „Ja” (7 stanów jednym dotknięciem, opis), szybkie
    polecenia, zakładki segmentowe Program / Kontakty / Pomoc.
  - **B1 / B2 – wariant B, pasek na dole:** pasek „Ja” u góry (awatar, stan, opis, lupa), dolna nawigacja Menu /
    Kontakty / Czaty / Powiadomienia; menu jako arkusz nad dolnym paskiem z sekcjami rozwijanymi w miejscu
    (wariant skórki `submenus`).
  - **C1 – arkusz akcji kontaktu** po przytrzymaniu: nagłówek kontaktu, 4 akcje na wierzchu (Napisz, Wizytówka,
    Archiwum, Wyślij plik), reszta menu z podmenu w miejscu.
  - **D1 – gesty na liście:** wiersz w prawo – Napisz, w lewo – Wizytówka, w bok po liście – następny widok,
    w dół u góry listy – odśwież / połącz. **D2 – rozmowa:** wiadomość w prawo – odpowiedź z cytatem nad polem
    pisania, szczypanie – czcionka (80–160 %).
  - **S1–S6 – skórka domyślna „Standardowy”** – zaakceptowane 2026-12-09 jako wygląd docelowy na telefonie,
    opis – „Wygląd docelowy” na początku etapu.
- ✅ Decyzje użytkownika do projektu (2026-12-10):
  1. Pasek widoków na telefonie – **wariant B (na dole)**; wariant A (u góry) – opcja w Ustawieniach.
  2. Menu kompaktowe w wyglądzie systemowym – **sekcje rozwijane (B2)**; skórki nadal wybierają przez
     `skin.compact_menu` (Standard – zakładki).
  3. Przeciągnięcie listy w dół (D1) – **pominięte** (przypadkowe wyzwolenie przy długich listach; „Połącz”
     i odświeżanie zostają w menu).
  4. Przesunięcia wiersza kontaktu (D1) – **w prawo Napisz, w lewo Wizytówka**.
- ✅ **Najpierw jako opcjonalny eksperyment** (zlecenie użytkownika 2026-12-10): nowy interfejs telefonu włącza
  opcja Ustawienia → Ogólne (tylko telefon) „Nowy interfejs telefonu (eksperyment)” (`settings.touch.modern`,
  domyślnie wyłączona, nieznana wartość – wyłączona; test odczytu). Wyłączona – telefon wygląda i działa jak
  w 0.6.0. Program dokłada `<html class="mobile touch-modern">` tylko przy włączonej opcji; nowe elementy (arkusze,
  dolny pasek, gesty) i style skórki – pod `.touch-modern`, nie samym `.mobile`. Domyślne włączenie i usunięcie
  opcji – osobna decyzja po teście na telefonie.

#### G. Testy i kolejność ◐

- Kolejność: (0) ✅ (2026-12-10: `touch.modern` / `touch.bottom_bar` / `touch.swipes` / `touch.chat_font`
  w `hejka-core` z testem odczytu; `HEJKA_TEST_PHONE=1` tylko z `HEJKA_DATA_DIR` – okno główne tworzone w rdzeniu
  ze znacznikiem trybu telefonu, scenariusz `telefon`) opcja `settings.touch.modern` i wymuszenie trybu telefonu w teście okna (zmienna środowiskowa
  tylko w buildzie testowym, wąskie okno – scenariusz `telefon`) → A → B → C → D (lista, rozmowa, Powiadomienia,
  stos widoków; bez przeciągnięcia w dół – decyzja 3) → E (dolny pasek – domyślny, decyzja 1);
  12a „Wyszukiwarka” i „Zbiorowe zarządzanie” (tryb zaznaczania) – przed D, bo dzielą przytrzymanie i pasek.
- Każda część – osobny commit; ustawienia (`settings.touch`, wielkość czcionki rozmowy) – granica danych z testem.
- Zrzuty: nowy scenariusz `telefon` w `tools/screenshots.sh` – okno w trybie telefonu na komputerze (klasa
  `mobile` wymuszana zmienną środowiskową w buildzie testowym, wąskie okno), arkusz menu, arkusz kontaktu,
  przełączanie widoków; gesty sterowane zdarzeniami wskaźnika przez CDP na emulatorze i telefonie (kopia
  `pl.hejka.im.test`, jak dotąd).
- Gotowe: emulator (Android 16) i telefon ARM – menu, arkusze, każdy gest i jego odpowiednik w menu, Wstecz na
  każdej warstwie, wyłączone gesty, `prefers-reduced-motion`; komputer – bez zmian zachowania (scenariusze
  `rozmowa` i `wyglad`). Opis w `docs/ANALIZA.md` § Android, kontrakt skórek w `DODATKI.md`.
- ◐ **Przebieg 2026-12-10 (wydanie 0.7.1):** ✅ emulator (Android 16, x86_64, APK debug; dotyk przez `adb input`,
  dwa palce i odczyt stanu przez CDP; serwer testowy) – arkusz menu (otwarcie, zamknięcie tłem, uchwytem i Wstecz,
  ponowne otwarcie, zakładki, sekcja w miejscu, zmiana stanu jednym dotknięciem), arkusze akcji kontaktu
  i wiadomości, pytanie u dołu, przesunięcia: lista ↔ widoki, wiersz kontaktu (wizytówka / rozmowa z fokusem),
  wiersz „Powiadomień” (usunięcie z „Cofnij”, przeczytane), wiadomość (odpowiedź), szczypanie, stos widoków,
  Wstecz na każdej warstwie (menu, sekcja, arkusz, pytanie, widok; gest od krawędzi), wyłączone gesty
  (przytrzymanie działa), `prefers-reduced-motion` (emulacja CDP), pasek u góry, czcionka 130 %, niski ekran;
  komputer – scenariusze `rozmowa`, `wyglad`, `telefon` bez zmian zachowania. Poprawione po przebiegu:
  Wstecz w widoku zamykało cały widok zamiast arkusza albo pytania w nim (od 767e508 – `window.hejkaBack`);
  przesunięcie w bok w widoku Czaty nie działało palcem (`touch-action` listy pokojów); przytrzymanie wiadomości
  zaznaczało słowo (systemowe przytrzymanie 400 ms przed własnym). Uwagi bez zmian: Wstecz przy pasku
  odpowiedzi zamyka rozmowę (pasek nie jest warstwą); po otwarciu arkusza menu zostaje podświetlona pozycja pod
  palcem; rozmowa otwarta gestem ma fokus w polu, ale klawiatura się nie pokazuje (fokus po wczytaniu ramki, nie
  z dotyku). ☐ Telefon ARM – nie był podłączony.
- ✅ Mniej pracy wątku okien, część 1 (2026-12-22, raport o wydajności; zysku nie mierzono):
  - **Opisy sieci wtyczek w pamięci** (`Plugins::protocols`): dotąd każde odświeżenie list czytało z dysku każdą
    wtyczkę dwa razy, z całym modułem WASM. Pamięć unieważnia każda zmiana zestawu wtyczek; „włączona” zawsze
    z bieżącego stanu. Próbne wczytanie sprawdza rozmiar i nagłówek modułu bez czytania całego pliku. Testy
    `protocol_descriptions_follow_the_plugin_set`, `module_header_is_checked_on_disk`.
  - **`accounts-changed`** (też każda zmiana stanu połączenia) nie buduje wierszy listy od nowa.
  - **Archiwum poza wątkiem głównym:** okno „Historia” i „Wczytaj ostatnią rozmowę”; spóźnione odpowiedzi
    odrzucane, dwa wczytania naraz nie powtarzają wierszy (test
    `concurrent_previous_conversation_is_not_repeated`).
  - **Potwierdzenie doręczenia** dokłada klasę do jednego wiersza zamiast przerysować rozmowę.
- ◐ Dalsze etapy wydajności (raport z analizy samego kodu, 2026-12-22; kolejność do potwierdzenia pomiarem):
  - ✅ **Pomiar przed częścią 2 i po niej** (2026-12-22, Linux, WebKitGTK w Xvfb, serwer testowy `--roster 3674`,
    21 kart po 500 wierszy i pokój z 201 osobami; po 2 przebiegi, przed – 4). Czas zajęty = suma klatek dłuższych niż
    25 ms ponad zwykłą klatkę, okna mają wspólny wątek JS. Skrypty i surowe wyniki poza repo
    (`target/perf/czesc2-2026-12-22/`: `full.sh`, `measure.js`, `img.js`, `rowne.js`).

    | Pomiar | Przed | Po |
    |---|---|---|
    | odpowiedź na `roster-changed` / `room-changed` | `chat_list`: 1908 kB, 32–73 ms | `chat_heads`: 2 kB, 1–2 ms |
    | 200 zmian w pokoju, na wierzchu inna karta – zajęte | 5,4–10,3 s | 0,03–0,2 s |
    | 200 zmian w pokoju, na wierzchu ten pokój – zajęte | 5,4–10,3 s | 0,2–1,1 s |
    | „przeczytane” dla 200 wiadomości naraz – zajęte | 15–67 s | 0,03–0,7 s |
    | reakcja w rozmowie z 500 wierszami – zajęte | 0,3–0,6 s | 0,03–0,2 s |
    | pasek kart przy drzewie 2000 kanałów (JS) | 60–106 ms | < 1 ms |
    | zmiana jednego węzła drzewa 2000 kanałów (JS) | 55–85 ms | 7–14 ms |
    | powrót do karty z 20 obrazkami – do pokazania wszystkich | 349–377 ms | 236–243 ms |
    | 591 / 3674 obecności naraz – zajęte | 0,8–1,5 / 2,3–3,7 s | 0,8–1,9 / 2,2–3,4 s (bez zysku) |

    `recent_list` (200 rozmów): 47 kB, 1–9 ms – zmiana niepotrzebna. Pełne przerysowanie rozmowy z 500 wierszami
    nadal kosztuje 0,3–0,8 s (przełączenie karty), a napływ obecności to głównie okno listy.
  - ✅ **Część 2 – okno rozmowy** (2026-12-22; opis – `docs/ANALIZA.md`, „Okno rozmowy – odświeżanie”):
    - `chat_heads` (nazwy, stany, opisy bez wierszy) i `room_state` (jeden pokój) zamiast `chat_list`; zdarzenia
      łączone: pierwsze od razu, następne co 200 / 150 ms (test `light_commands_match_the_full_list`);
    - reakcja, poprawka i wycofanie podmieniają jeden wiersz; pary plik–odnośnik, galerie i „/me” – pełne
      przerysowanie; „przeczytane” – jedno zdarzenie `chat-displayed` na znacznik, tylko klasa wierszy;
    - naprawione przy okazji: wycofana ostatnia reakcja zostawała na ekranie do ponownego wczytania rozmowy;
    - obrazki rozmowy w pamięci okna (do 200 pozycji i 32 MB, wypadają najdawniej używane);
    - pasek kart i kolumna / szuflada rozmów na Lit (`Lit.repeat`); drzewo nie jest liczone, gdy się nie zmieniło.
  - ✅ **Część 3 – archiwum** (2026-12-22; `hejka-core` `archive.rs`, `archive/blocks.rs`, `app` `archive_writer.rs`;
    opis – `docs/ANALIZA.md` § Archiwum). Format plików bez zmian. Pomiar (`cargo test --release -p hejka-core
    --test archive_perf -- --ignored --nocapture`; 200 rozmów po 5 tys. wpisów i jedna 250 tys., razem 244 MiB, mediana, ms):

    | Pomiar | Przed | Po |
    |---|---|---|
    | lista rozmówców: pierwszy raz / po ponownym uruchomieniu / kolejny raz | 1312 / 1322 / 1741 | 774 / 2,6 / 1,9 |
    | ostatnie 50 wiadomości (5 tys. / 250 tys. w rozmowie) | 5,2 / 266 | 0,2 / 0,1 |
    | starsza strona (5 tys. / 250 tys.) | 5,1 / 271 | 0,2 / 0,8 |
    | jeden dzień (5 tys. / 250 tys.) | 6,3 / 310 | 1,7 / 1,8 |
    | lista dni (5 tys. / 250 tys.) | 6,6 / 324 | 4,0 / 207 |
    | poprawka wiadomości (5 tys. / 250 tys.) | 18 / 248 | 10 / 137 |
    | szukanie w całym archiwum: rzadki / częsty tekst | 2956 / 3378 | 99 / 11 |
    | pierwsze dopisanie po uruchomieniu (250 tys.) | 265 | 0,5 |
    | 100 wiadomości z synchronizacji | 100 × `fsync` po ok. 2,7 | 5,8 (jeden `fsync`) |

    - ✅ skorowidz bloków plików (`archive-index.json`): liczba wpisów i zakres czasu co 64 KiB, odczyt od najnowszych;
    - ✅ synchronizacja z serwerem: jeden `fsync` przed punktem synchronizacji; gdy zapis się nie udał, punkt zostaje;
    - ✅ kolejka zapisu w osobnym wątku, opróżniana przy zamykaniu (najwyżej 5 s);
    - ✅ odczyty bez wspólnej blokady: długie szukanie nie wstrzymuje innych ani zapisu;
    - ✅ urwany ostatni wiersz (przerwany zapis) nie zabiera już następnej wiadomości;
    - ✖ poprawka bez przepisywania pliku: dopisywane „zmiany” byłyby niezrozumiałe dla starszych wersji programu,
      a wycofana treść zostawałaby na dysku. Plik dalej jest przepisywany, ale poza oknem i bez rozbioru całości;
    - ☐ SQLite z FTS5 – osobna decyzja użytkownika; po pomiarze szukania (0,1 s na 244 MiB) wygląda na zbędne.
  - ✅ **Część 4 – reszta, po pomiarze** (2026-12-22, Linux, wydanie; testy `roster_perf` w `hejka-core` i `load_perf`
    w `hejka-wasm`, uruchamiane ręcznie; mediana, ms):

    | Pomiar | Przed | Po |
    |---|---|---|
    | pełna lista od serwera, 3700 / 10 000 kontaktów | 36 / 236 | 1,7 / 4,7 |
    | ta sama lista po ponownym połączeniu | 64 / 579 | 2,3 / 8,5 |
    | obecność każdego kontaktu | 31 / 261 | 0,5 / 2,2 |
    | widok listy (grupy i sortowanie) | 13 / 45 | 3,3 / 9,6 |
    | wczytanie modułu Discord / GG / EmLan, drugie i kolejne | 63–79 / 11–13 / 9–12 | 26 / 5–6 / 1,5 |
    | emotikony w 500 wierszach, 614 wyzwalaczy (Node) | 33 | 7 |

    - ✅ indeks kontaktów po (konto, JID) w `roster.rs`; klucz sortowania listy liczony raz;
    - ✅ skompilowany moduł WASM wspólny dla kont i kolejnych połączeń (4 ostatnio używane), a przy starcie
      kompilowany w tle – pierwsze wczytanie trwa tyle, co dotąd, ale nie wstrzymuje okna;
    - ✅ emotikony z indeksem po pierwszym znaku; ✅ sprawdzanie Wstecz na telefonie wstrzymane w tle (kolor pasków
      już był);
    - ◐ ustawienia: kopia całości trwa 0,3 µs, przy dużo używanym programie 24 µs, więc bez przebudowy; ustawienia
      rozmowy, czytane przy każdej wiadomości, są kopiowane osobno (`chat_settings`);
    - ✖ profil `lto = "thin"`, `codegen-units = 1`: plik mniejszy o 7% (41,0 → 38,1 MB), ale praca wtyczek i listy
      praktycznie bez zmian, a budowa po zmianie w rdzeniu 170 → 413 s;
    - ☐ zapis stanu OMEMO – bez zmian bez osobnej analizy bezpieczeństwa.
- ◐ **Audyt wydajności na komputerze i poprawki** (2026-12-25, zlecenie użytkownika, na 0.9.31; opis – `docs/ANALIZA.md`,
  „Awatary, ustawienia i dźwięk” i „Okno rozmowy – odświeżanie”; raport i skrypty poza repo:
  `target/perf/audyt-2026-12-25/`). Linux, 700 kontaktów, 670 awatarów, rozmowy po 500 wierszy:

  | Pomiar | Przed | Po |
  |---|---|---|
  | AppImage: od startu do widocznej listy | 5,9–6,2 s | 1,9–2,6 s |
  | Zmiana karty rozmowy (500 wierszy) | 280–300 ms | 70–76 ms |
  | Zapis ustawień: najdłuższa klatka listy | ok. 365 ms | 17–18 ms |
  | Zmiana jednego awatara: najdłuższa klatka | ok. 175 ms | 17–25 ms |
  | Awatary wczytane bez pokazania na ekranie | 670 | 0 |
  | Dźwięk po zagraniu | silnik działa stale (3,6–3,8% rdzenia) | uśpiony |
  | Paczka AppImage zbudowana lokalnie | 224 MB | 182 MB |

  - ✅ starsze strony historii dokładane nad czytanym wierszem (`mergeOlder`); w narysowanych klatkach wiersz stoi
    z dokładnością do 1 px (9 stron z obrazkami; Linux i emulator Androida); w Windows niesprawdzone;
  - ✅ szybki skok z dołu rozmowy na samą górę potrafił wrócić na dół (dociąganie stron przed zauważeniem ruchu);
  - ✅ niema rozmowa głosowa w Linuksie: dźwięk okna z głośnością 0 albo wyciszony film wyciszał późniejsze rozmowy
    (system pamięta głośność według nazwy programu) – głośnik rozmowy jest osobnym strumieniem;
  - ✅ rozmowa głosowa z nowego AppImage z wirtualnym mikrofonem i głośnikiem: łączy się, mikrofon jest
    czytany, ton rozmówcy słychać w głośniku; ☐ prawdziwy mikrofon i rozmówca;
  - ✅ w AppImage budowanym w GitHub Actions (0.9.30 i 0.9.31) rozmowa łączyła się bez dźwięku i obrazu: brakowało
    modułów NSS, których używa `libsrtp2`. `build-linux.sh` je dokłada, a scenariusz `rozmowa-wideo` sprawdza obraz
    rozmówcy; wydane w 0.9.32, obraz sprawdzony w opublikowanej paczce;
  - ✅ kreska „Nowe wiadomości” była 32 px nad widokiem, teraz jest 8 px pod górną krawędzią;

  - ✅ limit modułu WASM i pliku w paczce 8 → 16 MiB (moduł Discorda miał 8,26 z 8,39 MB); starszy program odrzuci
    dodatek z modułem ponad 8 MiB, a paczka nie ma pola z wymaganą wersją programu – trzeba to napisać w opisie wydania;
  - ✅ emulator Androida; ☐ Windows, prawdziwy telefon i prawdziwe konta; ◐ wątek główny rdzenia (29 z 47 s
    pracy w sesji użytkownika; 2026-12-26): w próbach obciążało go rysowanie klatek i ruch myszy, a nie
    zdarzenia sieci (7000 zmian obecności – 0,05 s). Zbędne klatki usunięte: płynne tło wiersza przy ruchu myszy
    (skórka Standard) i migająca kropka „łączy się”; opis – `docs/ANALIZA.md`, „Awatary, ustawienia i dźwięk”. ☐ pomiar
    w prawdziwej sesji.
- ✅ Wydajność dużej listy (pomiar 2026-12-10, 3675 kontaktów, Linux i emulator; raport poza repo
  w `target/perf/`, serwer testowy `--roster N` i polecenia `online/burst/offline N`). Przed: przewijanie
  60 fps i szukajka < 0,2 s, ale wszystko, co dotyka całego DOM listy, trwało 0,3–0,5 s (powrót do Kontaktów,
  pełna przebudowa, zamknięcie szukajki), 3674 obecności naraz 1 s (Linux) / 2,8 s przy 26 fps (emulator).
  - ✅ **Wirtualizacja listy** (`main.js`): kontakty grupy porcjami po 40 wierszy (`div.roster-chunk`), w drzewie
    tylko porcje w pobliżu widocznej części, reszta – puste bloki o zmierzonej wysokości; struktura sekcji,
    szablony skórek, zaznaczenie i nawigacja klawiaturą, gesty – bez zmian. Po: pełna przebudowa 49 ms (było
    499), powrót do Kontaktów 32 ms (349–386), widok Czaty 33 ms (175–207), zamknięcie szukajki 46 ms,
    3674 obecności 0,3 s (Linux) / ~0,4 s przy 53 fps (emulator), DOM okna ~700 elementów. Od 2026-12-10
    **tylko telefon** – na komputerze zmieniała wygląd i przewijanie listy (decyzja użytkownika: komputer bez
    zmian z etapu 13); tam wszystkie porcje narysowane, `div.roster-chunk` z `display: contents`.
  - ✅ **Lista z pamięci przed połączeniem:** wersjonowana lista z poprzedniego połączenia od razu na liście
    (kontakty rozłączone, jak po rozłączeniu), zanim serwer odpowie (`Model::preload_roster`, test).
  - ✖ Przyrostowe zmiany listy przy napływie obecności – po wirtualizacji zysk mały (pełny `roster_view`
    11–30 ms co 250 ms), bez zmian. Zimny start na emulatorze (~4,5 s do
    strony) to start WebView, nie lista.
  - ✅ **Okno rozmowy wczytane w tle na Androidzie** (`main.js` `prewarmChat`, `chat.js` `hejkaViewShown`):
    ~1,5 s po starcie strony (i po zamknięciu rozmowy) ukryta ramka `chat.html` poza stosem widoków; widok
    rozmowy ją przejmuje i tylko dociąga rozmowy z rdzenia – stos widoków w rdzeniu bez zmian. Emulator
    (`-gpu host`, kompilacja debug), od `chat_open` do narysowanej rozmowy: było 186–278 ms, teraz 67–102 ms,
    kolejne otwarcie 30 ms. Koszt: jedna ukryta strona w pamięci, gdy rozmowa zamknięta.
  - ✅ **Otwieranie okien (rozmowa, ustawienia i inne) na Linuksie:** każde okno uruchamiało własny proces
    WebKit (WebKitWebProcess z piaskownicą) – strona zaczynała się wczytywać ~0,65 s po kliknięciu, pierwsze
    rysowanie po ~0,74 s. Teraz okna dzielą proces okna listy (`related_view`, `platform::open` buduje okno
    w wątku głównym): pierwsze rysowanie po 80–100 ms. Koszt: wspólny wątek JS okien – ciężka strona w jednym
    oknie spowalnia pozostałe (dotąd bez takich stron).
  - ✅ **Skórka bez mignięcia:** ostatni styl każdego rodzaju okna w pamięci przeglądarki (do 1 MB), nakładany
    przy wczytaniu strony przed pierwszym rysowaniem; odpowiedź rdzenia go poprawia, gdy się różni (zmiana
    skórki przy zamkniętym oknie). Dotąd skórka z rdzenia dochodziła czasem ~40 ms po pierwszym rysowaniu.

#### H. Braki z przeglądu interfejsu telefonu (2026-12-12, zlecenie użytkownika) ◐

Oba interfejsy telefonu (klasa `mobile`), komputer bez zmian; opis – `docs/ANALIZA.md` § Android.
- ✅ Jedno dotknięcie zamiast dwukliku na każdej liście (`onopen` w `h()`, `open` w `fragment()`; `Hejka.openEvent`).
- ✅ Widoczne odpowiedniki przytrzymania: „⋮” w wierszu (grupa, „Powiadomienia”, transfer, uczestnik pokoju,
  centrum akcji – `Hejka.moreButton`), dotknięcie wiadomości otwiera jej menu; zakładki rozmów z „×” 36 px,
  lista zakładek zawsze widoczna z „Znajdź w rozmowie…” i „Zamknij zakładkę”; „[F2]”/„[F3]” archiwum ukryte
  (`.key`). Zrzuty `telefon` t05, t12, t21.
- ✅ Podpowiedź kontaktu – autoryzacja, zasoby i dopiski wtyczek w nagłówku menu kontaktu (zrzut t05, t02e).
- ✅ Zwykłe menu: nagłówek obiektu, podmenu rozwijane dotknięciem, wysokość do ekranu (zrzut t02e).
- ✅ Panel uczestników pokoju z przycisku „Uczestnicy” (sprawdzony zrzutem 2026-12-12; krok wejścia do pokoju
  w scenariuszu `telefon` usunięty – w tym przebiegu okno rozmowy pokoju bywało puste także w scenariuszu
  `pokoje` na komputerze). Zbadane 2026-12-26: ani dzisiejszy program, ani wersja z 2026-12-13 już tego nie pokazują
  (6 przebiegów każdej, do tego 60 wejść do pokoju), przyczyna tamtego objawu zostaje nieustalona. ✅ Przy okazji
  znaleziony i naprawiony błąd: rozmowa otwarta w chwili zamykania okna rozmów znikała razem z nim
  (`chat_window_leave`, `chat_window_closed`).
- ✅ Kadrowanie awatara – szczypanie (`Hejka.touch.pinch` z `phone: true`); ☐ sprawdzenie dwoma palcami na
  emulatorze/telefonie (XTest ma jeden wskaźnik).
- ◐ (2026-12-15: `share.rs`, `ConnectionPlugin.setShareHandler`, `packaging/android/manifest-share.xml.in`; test
  `share::tests`; ✅ emulator (Android 16, 2026-12-15): tekst z intencji – pytanie „Do kogo wysłać…”, rozmowa z tekstem
  w polu pisania; obrazek z aplikacji „Pliki” (arkusz udostępniania systemu → Hejka IM) – „Forma doręczenia”
  z podglądem; plik bez prawa dostępu – komunikat w „Powiadomieniach”; ✅ POCO: tekst – arkusz pytania u dołu,
  rozmowa z tekstem w polu; ☐ obrazek z „Plików” na POCO) „Udostępnij do Hejki” (intencja `ACTION_SEND` – tekst, obraz, plik z innych aplikacji do rozmowy): filtr
  intencji w manifeście, odbiór w `MainActivity` i przekazanie do okna (wybór rozmowy) – bez nowej zależności,
  ale wymaga kodu Androida i testu na urządzeniu; osobny punkt.
- ☐ Test wszystkich zmian na emulatorze i telefonie ARM (dotyk, Wstecz na panelu uczestników i podmenu).
