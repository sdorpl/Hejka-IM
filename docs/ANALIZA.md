# Analiza – ustalenia własne Hejka IM

Zachowanie okien i funkcji wzoru opisuje `docs/ANALIZA-AQQ.md` w AQQ-RS. Tu – tylko różnice, uzupełnienia i
decyzje własne, okno po oknie. Stan funkcji – `docs/PLAN.md`.

## Lista kontaktów (wzór: okno główne `frmMain`)

- **Menu okna głównego (2026-12-12):** każda pozycja „Program”, „Kontakty” (z podmenu) ma ikonę w kolumnie ikon
  (wzór: menu AQQ z ikonami; zestaw Flat Color – `app/ui/icons/README.md`), poza „Pokaż niedostępnych”, gdzie
  kolumnę zajmuje znacznik zaznaczenia; separatory zaczynają się przy tekście, nie pod kolumną ikon; wiersz –
  co najmniej 24 px. Te same pozycje (przeniesione, nie kopiowane) ma menu kompaktowe i arkusz telefonu.
- **Stan łączny.** Ikona stanu w karcie „Ja” pokazuje wybrany stan, gdy choć jedno konto jest połączone; gdy żadne
  nie jest połączone, a któreś się łączy – miga „Łączenie…”, inaczej „Rozłączony”. Menu stanów obejmuje wszystkie konta (jak makro
  stanów wzoru). Wybór stanu przy rozłączonym koncie je łączy; „Rozłączony” i „Wyloguj” rozłączają wszystkie.
- **Pasek stanu** – ikona stanu każdego konta (jak we wzorze); kliknięcie daje menu konta (Połącz, Rozłącz,
  Ustawienia konta). Podpowiedź pokazuje stan połączenia z przyczyną („Ponowna próba za N s (powód)”).
- **Opis** wpisuje się klikiem w wiersz pod nazwą w karcie „Ja” albo „Zmień opis…” w menu stanów.
- **Prośby o autoryzację** – zamiast osobnego okna (`frmAuth`) pasek nad listą z „Autoryzuj”/„Odrzuć”; prośby
  nie giną, gdy użytkownik ich nie zauważy, i nie zasłaniają rozmowy. „Autoryzuj” dodaje też kontakt do listy
  (gdy go tam nie ma).
- **„Spoza listy”** – nadawca spoza listy trafia do tej grupy na koncie, na które napisał; „Usuń” zdejmuje go
  tylko lokalnie, „Dodaj do listy kontaktów…” otwiera okno dodawania z wpisanym identyfikatorem.
- **Grupy puste** (dodane bez kontaktów) i kolejność grup są w `settings.json` – serwer XMPP nie przechowuje
  pustych grup. Zmiana nazwy grupy wysyła na serwer zmianę każdego jej kontaktu.
- **Szukajka** – pole na dole listy; otwiera ją Ctrl+F albo zwykłe pisanie na liście. Klawisze jak we wzorze
  (↑/↓, Enter, Esc, F2, Delete na końcu tekstu). Odstępstwo: puste pole nie zamyka szukajki (we wzorze zamyka) –
  Menu → Szukaj i lupa na telefonie otwierają ją pustą; zamykają Esc, Wstecz, ✕ i Backspace na pustym polu.
  Szuka w nazwie, JID, pseudonimie i opisie, bez wielkości liter i polskich znaków („zolw” znajdzie „Żółw”);
  przy szukaniu grupy są rozwinięte, a wynik obejmuje też niedostępnych i grupy „tylko dostępni”.
- **Sortowanie** – klucze: stan i nazwa (sieć – gdy będzie druga sieć, etap 9); kolejność grup z „Dodaj” (z grup
  istniejących) i „Usuń”.
- **Ukrywanie niedostępnych w grupie** (2026-12-08, wzór `CC_GROUPVIS`/`CC_EXECVIS`, opis w ANALIZIE AQQ-RS):
  kropka po prawej stronie nagłówka grupy – szara: w grupie wszystkie kontakty, zielona: tylko dostępne, kontakty
  „zawsze widoczne” i wyniki szukajki zostają, licznik `(dostępni/wszyscy)` bez zmian. Wybór zapamiętany
  w ustawieniach (`online_groups`, jak zwinięte grupy; zmiana nazwy i usunięcie grupy go poprawiają). Szablon
  skórki: akcja `toggle-offline`, klasy `.group-vis` (kropka) i `.online-only` (na nagłówku); kropkę mają
  wszystkie przykładowe skórki (w Standard 0.3 kółko na końcu nagłówka otwierało menu grupy – teraz przełącza,
  menu zostaje pod prawym przyciskiem). Ponad wzór: ta sama pozycja z zaznaczeniem
  w menu grupy („Ukryj kontakty rozłączone”) – dla skórek, których szablon nie ma kropki – i zostaje ogólna opcja
  „Pokaż niedostępnych” (AQQ jej nie miał; wyłączona ukrywa niedostępnych we wszystkich grupach).
- **Duża lista** (2026-12-08, setki kontaktów): zmiana stanu kontaktu nie buduje od nowa wszystkich wierszy –
  wiersz z niezmienionymi danymi, zaznaczeniem i opcją opisów wraca na miejsce (zmiana skórki albo ustawień –
  lista od nowa); na telefonie wiersze poza widokiem nie są układane ani rysowane (`content-visibility: auto`).
  Na Linuksie (WebKitGTK) tej reguły nie ma (2026-12-09): silnik przy każdej klatce przewijania sprawdza
  widoczność wszystkich takich wierszy – przy 3000 kontaktów przewijanie kółkiem zajmowało cały rdzeń i gubiło
  klatki, bez niej ok. 0,6–0,7 rdzenia w tym samym pomiarze (Xvfb, rysowanie programowe, 600 kroków kółka
  w 10 s). Chromium na telefonie robi to tanio, a regułę zostawia przydatną przy pierwszym układaniu listy.
  Zmiany z rdzenia (obecności) odświeżają listę najwyżej co 250 ms – pierwsza po ciszy od razu, kolejne zebrane
  w jedno; działania użytkownika (szukajka, sortowanie, oznaczenia) – bez czekania. Sekcje grup zostają w drzewie,
  a wiersze są uzgadniane w miejscu: nowy, zmieniony albo przesunięty wiersz to jedna–dwie operacje, nie podmiana
  całej listy. Pomiar (2000 kontaktów, 500 dostępnych, Xvfb): przy ~50 zmianach stanu na sekundę proces okna
  zajmował cały rdzeń, a menu otwierało się po 1–2 s; po zmianie – ok. 20% rdzenia (przy ~5/s ok. 10%).
- **AppImage a DMA-BUF** (2026-12-19, własne). WebKitGTK uruchomiony z AppImage (biblioteki z paczki, sterownik
  grafiki z systemu) zacinał okna przy renderowaniu przez DMA-BUF; `.deb` tego nie miał. Program sam ustawia
  `WEBKIT_DISABLE_DMABUF_RENDERER=1` na początku `run()` (`platform::init_process`, przed WebView – procesy
  WebKita dziedziczą środowisko), tylko gdy jest zmienna `APPIMAGE` i użytkownik nie ustawił własnej wartości
  (także `0` albo pustej). Wybrane zamiast skryptu `AppRun`: działa niezależnie od tego, jak linuxdeploy
  generuje punkt startu, i jest sprawdzane testem. `.deb`, `.rpm` i `.tar.gz` – bez zmian.
- **Pasek przewijania listy.** WebKitGTK (Linux) rysuje pasek nakładkowy na treści – zasłaniał licznik
  i przycisk grupy. Gdy pasek nie zajmuje miejsca (próba przy starcie, poza telefonem), lista dostaje własny
  pasek 8 px w kolorach skórki, obok treści.
- **Podmenu paska menu** (Zaawansowane, Pokoje rozmów), które nie mieści się z prawej strony, otwiera się w lewo,
  a w wąskim oknie listy – przy prawej krawędzi okna pod pozycją nadrzędną, nie na niej (kliknięcie otwierające
  podmenu nie może wybrać jego pozycji).

## Okno rozmów (wzór: okno rozmowy `frmSend`)

- Jedno okno z zakładkami, domyślnie 460×336. Nowa wiadomość otwiera okno, a gdy opcja „Nowa wiadomość pokazuje
  okno rozmowy na wierzchu” jest włączona – także je aktywuje.
- Stan pisania wysyłamy: „pisze” przy pierwszym znaku, „przestał pisać” po 5 s bez zmian albo po skasowaniu
  tekstu, „aktywny” razem z wiadomością, „zamknął rozmowę” przy zamknięciu zakładki lub okna.
- Rozmowa przechowuje w pamięci ostatnie 500 wierszy, otwartych rozmów jest najwyżej 64 (ponad limit zamykana
  jest najstarsza bez nieprzeczytanych). Archiwum – etap 2.
- Pasek narzędzi na razie: Gumka (czyści okno). Pozostałe przyciski wzoru przychodzą z funkcjami (etapy 2–6).
- Potwierdzenia doręczenia (XEP-0184; 2026-12-08): wysłana wiadomość z potwierdzeniem dostaje znacznik „✓” przy
  czasie (klasa `.delivered`, skórka może go zmienić; dokładana do gotowego wiersza). Potwierdzamy tylko kontaktom, które i tak widzą naszą
  obecność; wiadomość od obcego zostaje bez potwierdzenia.
- Wiadomości doręczone z opóźnieniem (XEP-0203; 2026-12-08) mają w rozmowie czas wysłania, nie odbioru –
  jak wiadomości z historii pokoju. Czas spoza rozsądnego zakresu (przyszłość, ponad rok wstecz) zastępuje
  czas odbioru.
- Kopie wiadomości z innych połączeń konta (carbons, XEP-0280; 2026-12-08): wiadomość wysłana z innego urządzenia
  pojawia się w rozmowie jako wysłana i trafia do archiwum, ale okna rozmów nie otwiera (okno otwierają tylko
  wiadomości przychodzące). Kopię przyjmujemy wyłącznie od adresu własnego konta bez zasobu.
- Prośba o uwagę (XEP-0224; wzór: przycisk `tbAttention` paska rozmowy i opcja w ustawieniach rozmowy, której
  opis we wzorze mówi o trzęsącym się oknie, dźwięku i dymku oraz o tym, że wyłączenie blokuje też wysyłanie). WebView nie może przesunąć okna na każdym
  systemie (Wayland, Android), więc trzęsie się treść okna (CSS, bez animacji przy „ogranicz ruch”), a okno miga
  na pasku zadań. Prośby tylko od kontaktów z listy i najwyżej jedna na 10 s z rozmówcą w każdą stronę – własne
  zabezpieczenie przed zalewem; wzór nie miał limitu.
- Pasek kart (2026-12-08, po teście na Windows 11): przy wielu kartach karty zwężają się do 56 px (nazwa
  z wielokropkiem), aktywna jest przewijana do widoku, kółko myszy przewija pasek w poziomie (wzór miał strzałki
  przewijania – tu pasek bez suwaka i kółko); lista kart z lewej zostaje.
- **Przewijanie na dół** (2026-12-12, jak we wzorze): widok przy dole (≤ 40 px) zostaje przy dole, gdy przybywa
  treści (nowa wiadomość, wczytany obrazek, podgląd odnośnika, poprawka) i gdy pole rozmowy maleje (rosnące pole
  pisania, pasek odpowiedzi, klawiatura ekranowa); własna wiadomość zawsze przewija na dół; widok przewinięty
  w górę historii nie przeskakuje. Wcześniej stan „przy dole” liczono tylko w chwili dopisania wiersza – obrazki
  i zmiany wysokości pola zostawiały koniec rozmowy pod krawędzią.
- **Telefon, skórki z szablonem** (2026-12-12): pole pisania i „Wyślij” tworzą rząd także wtedy, gdy szablon
  skórki przeniósł je z `#bottom` do własnego bloku (reguła `:has(> #touch-send)` w `chat.css`); w „Linie”
  przycisk spadał pod pole w bloku o stałej wysokości i zostawało puste pole.
- Prawy przycisk poza menu programu nie otwiera menu WebView (Wstecz / Dalej / Wczytaj ponownie) – we wszystkich
  oknach (`common.js`); zostaje w polach do pisania i przy zaznaczonym tekście.

### Nowy widok rozmowy (etap 12c, 2026-12-15 – ponad wzór)

Projekt: `docs/projekt/rozmowa.html` (A – komputer, B – telefon, C2 – pokój XMPP). Opcja Ustawienia → Rozmowa →
„Nowy widok rozmowy” (`chat.header`, domyślnie włączona; nie-logiczna wartość w pliku – włączona); wyłączona – okno
jak we wzorze, bez żadnej z poniższych zmian poza `/me`.
- **Nagłówek rozmowy** (`#conv-head`, nad tematem pokoju; w szkielecie skórki nieobowiązkowe miejsce `head`):
  awatar rozmówcy z ikoną stanu albo znak „#” pokoju, nazwa, sieć (XMPP albo nazwa sieci z dodatku; „XMPP · pokój”),
  pod spodem stan i opis rozmówcy, a gdy pisze – „Pisze…”, w pokoju liczba uczestników i własny pseudonim.
  Akcje: Zadzwoń i Wideo (gdzie są rozmowy), Szukaj, Archiwum, Zaproś i „Pokój ▾” (pokój), Wizytówka (rozmowa),
  Uczestnicy (pokój), „⋯” – wizytówka, archiwum, szukanie, dodanie do listy, prośba o uwagę, zamknięcie zakładki
  (w pokoju – menu pokoju). Te polecenia znikają z paska narzędzi pod polem pisania (bez dublowania); pasek
  zostaje dla emotek, pliku, nagrania, uwagi, gumki i poleceń wtyczek. W wąskim oknie (< 560 px) – same ikony.
- **Treść:** kreska dnia („Dzisiaj”, „Wczoraj”, data) przed pierwszą wiadomością dnia. Temat pokoju w jednym
  wierszu – kliknięcie rozwija cały; pokój bez tematu – bez paska tematu.
- **Wzmianka** (od 0.9.29): odebrana wiadomość w pokoju z naszym pseudonimem ma pasek z boku i tło (klasa
  `mentioned`) – ta sama reguła co licznik wzmianek.
- **Akcja `/me`** (XEP-0245; wzór obsługiwał `/me` osobnym znacznikiem szablonu): „* nadawca reszta” kursywą
  (szablon `message-info`, klasy `msg action in|out`) – także przy wyłączonym nowym widoku.
- **Pokój (C2):** uczestnicy w grupach według roli – „Właściciele i moderatorzy”, „Uczestnicy”, „Goście” –
  z liczbą i zwijaniem (do końca działania okna), ★ przy właścicielu, ◆ przy administratorze, „(Ty)” przy
  własnym pseudonimie; kolumna uczestników zwijana przyciskiem „Uczestnicy”. Tab w polu pisania dokańcza
  pseudonim przed kursorem (kolejne Tab / Shift+Tab – następny / poprzedni pasujący; na początku wiadomości
  z „: ”). Wejścia i wyjścia uczestników jako wpisy w pokoju („Ola wchodzi do pokoju”, „Ola wychodzi z pokoju
  (opis)”; opcja „Pokazuj w pokoju wejścia i wyjścia uczestników”, `chat.room_notices`, domyślnie włączona; bez kanałów
  z drzewa sieci, np. serwerów Discorda). Bez
  wpisów: lista obecnych, którą serwer wysyła zaraz po naszym wejściu (2 s od wejścia – XEP-0045 nie ma znacznika
  końca listy, a program dostaje ją z bufora wejścia), zmiana samego stanu obecnego uczestnika i powrót pod
  nowym pseudonimem po jego zmianie (zostaje wpis „zmienia pseudonim”). Test – `model::room_presence_notices_skip_listing_and_renames`.
- **Szuflada nowego interfejsu telefonu** (`chat-drawer.js`, od 2026-12-22, decyzja użytkownika – wariant C): służy do
  przechodzenia między rozmowami wszystkich sieci i od 2026-12-27 zastępuje pasek zakładek (decyzja użytkownika).
  Wspólna lista łączy `recent_list`, otwarte rozmowy i kanały ze wzmianką; każda rozmowa jest w jednej sekcji:
  „Nieprzeczytane” (awatar ze stanem, sieć i początek wiadomości, godzina, licznik albo „@N”), „Otwarte” (z „×”; pokój –
  po pytaniu, bo zamknięcie to wyjście) i „Ostatnie” (do 30). Sieć ma login, gdy kont tej sieci jest kilka. Kanały drzewa
  nie trafiają do „Otwartych”: są w drzewie serwera, w „Ostatnich”, a ze wzmianką – w „Nieprzeczytanych”; wyciszone tylko
  otwarte (węższa wersja „tylko wzmianki”: stała `DRAWER_CHANNELS`). Nagłówek: lupa (szukanie po nazwie bez znaków
  diakrytycznych; Wstecz najpierw je zamyka) i „＋” – nowa rozmowa albo pokój. Szyna jest tylko przy koncie z drzewem
  kanałów: „Wszystkie rozmowy”, kreska i przestrzenie (liczba – wzmianki, kropka – nowe). W drzewie szukanie obejmuje
  zwinięte kategorie, a „⋯” otwiera to samo menu co przytrzymanie serwera. Z kanału szuflada otwiera się na drzewie jego
  przestrzeni, z innych rozmów – na wspólnej liście. „☰” ma licznik nowych w pozostałych rozmowach (kropka – nowe
  w pokojach bez wzmianki), a jego przytrzymanie wraca do poprzedniej otwartej rozmowy. Bez nagłówka rozmowy (opcja) pasek
  zakładek zostaje. Stary interfejs telefonu i komputer – bez zmian.
- **Dotyk rozmowy (od 2026-12-23):** szuflada i panel uczestników otwierają się też spoza pasa krawędzi (`drawer`, opcja
  `anywhere`), chyba że wiersz ma odpowiedź gestem w tę stronę albo element przewija się w bok (`data-hk-sideways`). Oś ruchu
  wybierana po 6 px; próg jest też dla pustego `pointerType` (dotyk bez rodzaju narzędzia, `adb input`) – bez niego
  @use-gesture nie wybiera osi. Odpowiedź działa na wiersze historii z identyfikatorem. Otwarty kanał sieci sam prosi o najnowszą
  stronę historii (`fillLatest`, „Okno rozmowy – wiersze z dysku”). Przytrzymanie kanału, serwera i wiersza listy otwiera menu (`nodeMenu`, `spaceMenu`,
  `rowMenu`); polecenia wtyczki miejsca `chat` dostają `jid` wskazanego kanału, także nieotwartego.
- **Telefon (B):** nagłówek zastępuje pasek widoku okna listy (`#views[data-top=chat]`), z „‹” (Wstecz – najpierw
  warstwy rozmowy) i – przy kilku rozmowach albo w pokoju – „☰”; w nagłówku tylko Uczestnicy / Wizytówka i „⋯”
  (arkusz od dołu), pozostałe polecenia w „⋯” i menu pokoju. **Szuflada rozmów** (`#context`): szyna kont, gdy
  rozmowy są z kilku kont, i drzewo – pigułki „Pokoje” i „Rozmowy” z ikoną stanu, nieprzeczytanymi i „Dołącz do
  pokoju…”; zamyka ją dotknięcie tła, przesunięcie w lewo, wybór rozmowy albo Wstecz. **Gesty** (nowy interfejs
  telefonu z włączonymi przesunięciami; każdy ma widoczny odpowiednik): przesunięcie w prawo zaczęte do 60 px od
  lewej krawędzi – szuflada („☰”); w pokoju przesunięcie w lewo od prawej krawędzi – uczestnicy („Uczestnicy”),
  w prawo po panelu – zamknięcie. W skrajnych 24 px pierwszeństwo ma systemowe Wstecz (decyzja użytkownika 2026-12-15):
  szuflada rusza tam dopiero po 24 px ruchu, gdy system nie zabrał dotyku (nawigacja trzema przyciskami), a gest
  przerwany (`pointercancel`) wraca do stanu sprzed ruchu (2026-12-22). Dotyk
  z pasa krawędzi nie uruchamia odpowiedzi przesunięciem wiadomości (`ev.hejkaEdge`). Od 2026-12-21 (prośba
  użytkownika – reakcja na przeciąganie; decyzja: gotowe biblioteki Motion i @use-gesture) szuflada i panel
  uczestników idą za palcem (`Hejka.touch.drawer`): od pasa przy krawędzi i po otwartej warstwie (także po tle),
  tło ciemnieje razem z ruchem; po puszczeniu kierunek z szybkości palca (próg 0,4 px/ms jak DrawerLayout
  Androida – szybki krótki ruch wystarcza; szybkość z ostatnich 80 ms), inaczej – czy minięto 1/3 drogi; domknięcie
  sprężyną z szybkością palca,
  animację można złapać palcem w połowie; przeciągnięcie za pełne otwarcie – opór (do 12 px). „☰”, „Uczestnicy”,
  dotknięcie tła i Wstecz – ta sama animacja. Przy wyłączonych animacjach albo przesunięciach – bez ruchu (od razu).
  Biblioteki w `app/ui/vendor/` (MIT): Motion 15.0.3 (`animate` ze sprężyną) i @use-gesture/vanilla 10.3.1
  (`DragGesture`: oś, odróżnienie dotknięcia od przeciągnięcia, szybkość), zebrane esbuild do plików IIFE
  (`HejkaMotion`, `HejkaGesture`) – bez narzędzia do budowania w programie.
  Odpowiedź gestem w prawo, arkusz wiadomości z reakcjami i szczypanie – bez zmian (etap 12b D).
  Gesty i animacje telefonu – badanie i poprawki 2026-12-21 (emulator, prawdziwe dotknięcia `adb input`, CPU ×4):
  - Szuflada przesuwa panele wprost (`transform`), nie dziedziczoną zmienną CSS – ta przeliczała style każdego
    wiersza w każdej klatce (300 wierszy, 60 klatek: 1287 ms → 19 ms). `touch-action: pan-y` musi mieć każdy
    przewijany element z gestem w bok (liczy się do najbliższego przewijanego) – bez tego WebView zabierał ruch
    (`pointercancel`) i szuflady ani panelu uczestników nie dało się zamknąć gestem, a z „Czatów” przejść dalej.
  - Widoki Kontakty / Czaty / Powiadomienia: bieżący i sąsiedni idą za palcem (`Hejka.touch.flick`, `beginPage`
    w `main.js`), puszczenie po 1/3 szerokości albo szybkim ruchu (0,2 px/ms pod koniec albo średnio 0,25) przełącza, inaczej powrót; bez
    sąsiada – opór. Wiersze i widoki ruszają od zera, bez przeskoku o próg rozpoznania.
  - Arkusz: zamykanie także za nagłówek, tło jaśnieje z ruchem, powrót sprężysty. Nowy widok i poziom ustawień
    wsuwają się nad widocznym poprzednim. Pierwszy arkusz po starcie rysowany raz zawczasu (`warmSheet`) –
    najdłuższa klatka przy pierwszym otwarciu 117–200 ms → 17–33 ms.
  - Dojazdy (`Hejka.touch.glide`) – Web Animations zamiast Motion: liczy je kompozytor. WebView przez ~0,2 s po
    przesunięciu sam nie wysyła kliknięcia; uchwyt i nagłówek arkusza mają `touch.still`, żeby nie trwało to dłużej.
- Skórki: nowe klasy i stany w kontrakcie (`#conv-*`, `#context*`, `.ctx-*`, `.rail-*`, `.occ-group`, `.occ-aff`,
  `.day-sep`, `.action`, `[data-hk-conv]`); kolory z `--hk-*`, więc skórki bez nowych reguł mają czytelny wygląd.
  W skórce „Linie” (szkielet bez miejsca `head`) nagłówek stoi przed tematem pokoju, czyli pod zakładkami.
- Zrzuty: `07-rozmowa`, `20-pokoj` (scenariusze `rozmowa`, `pokoje`), `t12`, `t13`, `t23-telefon-naglowek-menu`,
  `t24-telefon-szuflada`, `t24b-telefon-szuflada-krawedz` (scenariusz `telefon`).
- **Drzewo kanałów sieci z dodatku (C, API 3 `channels`, program 0.9.5):** wtyczka podaje dane – przestrzenie,
  kategorie, kanały, wątki, kanały głosowe z nieprzeczytanymi, wzmiankami i wyciszeniem (opis – SDK, `docs/WTYCZKI.md`
  „Drzewo kanałów”; granica danych – `hejka_core::channels`, do 5000 węzłów (do 0.9.25 – 2000), rodzaj zgodny ze zdolnościami
  `protocol.conversation`, rodzic przed dzieckiem; drzewo znika po rozłączeniu). Okno rozmowy: na komputerze
  kolumna z lewej strony rozmowy, gdy konto bieżącej rozmowy ma drzewo (szyna przestrzeni, zwijane kategorie,
  żółta plakietka nieprzeczytanych, czerwona „@N” wzmianek, wyciszone przyciemnione z 🔕, wątki wcięte, głosowe
  bez wejścia; „☰” w nagłówku chowa kolumnę), na telefonie to samo w szufladzie. Wybór kanału – zakładka, gdy
  otwarta, inaczej wejście (`room-join`). Widok „Czaty” okna listy dla sieci z drzewem pokazuje przestrzenie
  jako grupy-pigułki (−/+ i liczba kanałów z nowymi) zamiast folderów usługi pokoi. Zakładki zostają (pytanie
  z makiety rozstrzygnięte: drzewo nie zastępuje zakładek). Przypiętych wiadomości API nie ma – ☐.
  Zrzuty: `85d2-kanal-drzewo`, `85e-czaty-drzewo-kanalow` (scenariusz `siec-wtyczki`).
- **Starsze wiadomości z serwera sieci z dodatku** (API 3 `history`, po 0.9.5; ponad wzór): przewinięcie rozmowy
  albo konferencji na samą górę (także kółko i przeciągnięcie palcem, gdy wiersze mieszczą się bez przewijania,
  oraz „Wczytaj starsze wiadomości” w menu pustego miejsca) prosi sieć o stronę 50 wiadomości. Nad wierszami
  pasek (`.older-messages`): „Wczytywanie…”, „Początek rozmowy”, błąd z „Ponów”, karta pełna (500 wierszy).
  Czytane wiersze nie skaczą. Strona jest tylko w oknie – w archiwum zostaje to, co odebrał program. Gdy serwer
  nie ma już starszych, dalej idzie archiwum programu (niżej). Zrzuty: `85d3`–`85d5` (scenariusz `siec-wtyczki`).

### Poprawki interfejsu (etap 12a, 2026-12-15)

- **Menu podręczne** (`common.js`): podmenu otwiera najechanie po 120 ms, a przejście ukośne nad sąsiednimi
  pozycjami do otwartego podmenu go nie zamyka (zmiana dopiero po 300 ms – „korytarz”); kliknięcie pozycji
  z podmenu otwiera je od razu. Klawiatura: ↑/↓ (w kółko), Home/End, → albo Enter/spacja na pozycji z podmenu –
  wejście, ← i Esc w podmenu – poziom wyżej, Esc – zamknięcie, litera – następna pozycja na tę literę. Fokus
  w menu po otwarciu, zamknięcie po kliknięciu obok i po utracie fokusu okna, jedno menu naraz; podmenu
  w granicach okna (w lewo / wyżej). Pozycja z otwartym podmenu podświetlona. Klasy skórek bez zmian.
- **Kontakty sieci z dodatków w osobnej grupie** (Ustawienia → Ogólne, `net_groups`, domyślnie wyłączone):
  kontakty konta sieci z wtyczki w jednej grupie o nazwie sieci, przy kilku kontach tej sieci – „Sieć (login)”;
  tylko widok (grupy w sieci bez zmian), konta Jabber – jak dotąd. Test – `net::tests::net_groups_*`.
- **Zbiorowe zarządzanie kontaktami:** Ctrl+klik, Shift+klik (zakres widocznych kontaktów), Ctrl+A (grupa
  zaznaczonego), Esc – koniec zaznaczenia; na telefonie tryb zaznaczania (12b). Menu zaznaczonych: wiadomość do
  zaznaczonych (wzór „Wyślij do grupy” – `contacts_message`), Przenieś do / Skopiuj do (także nowa grupa), Usuń
  z grupy, Autoryzacja (nadaj, cofnij z pytaniem, poproś ponownie), Zablokuj (z pytaniem) / Odblokuj, eksport
  zaznaczonych (kontakty jednego konta, JSON albo CSV), Usuń z listy (jedno pytanie z liczbą). Rdzeń
  (`batch.rs`, `contacts_batch`): do 500 kontaktów, konta i adresy sprawdzane, jedno polecenie sesji na kontakt
  (blokowanie – lista na konto), podsumowanie „wykonano / pominięte / nie udało się”. Grupy kontaktów sieci
  z dodatków – pominięte (API wtyczek nie ma edycji grup), nadawca spoza listy – usunięcie lokalne. Testy –
  `batch::tests`.
- **Kształt awatara**: wybór użytkownika w „Dostosuj wygląd” (`avatar_shape`: według skórki – domyślnie, kwadratowe,
  okrągłe; 2026-12-24, AQQ tego nie miał) przed `skin.avatar`; działa też w listach telefonu i oknie połączenia. Wspólna klasa `.avatar` (koło przy `data-hk-avatar="circle"`, obrazek
  przycięty do środka) także w oknie rozmowy audio/video; ramka kadrowania w edytorze awatara w kształcie
  awatarów skórki (zapisany obrazek zawsze kwadratowy). Okna wtyczek poznają kształt ze zmiennej
  `--hk-avatar-radius` (od 0.9.20: `50%` przy kole, przy kwadracie nie istnieje) – np. kafelki losowania GG.

## Ustawienia (wzór: `frmSettings`)

- **Układ (2026-12-12):** każda strona ma ikonę – przy odnośniku na pulpicie i w nagłówku strony (podkreślonym
  linią); powrót na pulpit – przycisk „Wszystkie ustawienia” z ikoną ustawień w pasku na dole (na telefonie sama
  ikona). Pulpit na telefonie zawsze w jednej kolumnie (także gdy skórka ustala własną siatkę – wcześniej dwie
  kolumny wychodziły poza ekran). Strona „Skórki”: lista i podgląd tej samej wysokości, pozycja listy – nazwa
  pogrubiona, pod nią opis w dwóch wierszach (wcześniej jeden wiersz ucięty w pół zdania); wybór efektu
  przezroczystości w jednym rzędzie z opisem; „Zainstaluj z pliku…” i „Dodatki…” (od 2026-12-24 „Szczegóły i usuwanie…”) do prawej.
- Opcje stron czekają na OK/Zastosuj; zmiany kont zapisują się od razu (osobne okna edycji, jak we wzorze).
- Edycja połączonego konta je rozłącza – nowe dane obowiązują od następnego połączenia.
- Szyfrowanie: „Wybierane samo” (domyślnie), TLS od początku albo bez szyfrowania. Wybierane samo: rekordy SRV
  `_xmpps-client` (TLS od początku) i `_xmpp-client` (STARTTLS) razem, według wspólnych priorytetów i wag (XEP-0368),
  serwery po kolei do pierwszego działającego; odrzucony certyfikat kończy próby. Serwer podany ręcznie – STARTTLS.
  Bez szyfrowania – tylko z serwerem na tym komputerze (`localhost`, adres pętli zwrotnej); dla innych serwerów zapis jest odrzucany.

## Archiwum (wzór: `frmArch`)

- Pliki: `archive/<numer konta>/<rozmówca>.jsonl` (wiersz = wiadomość: czas UTC, kierunek, rodzaj, nadawca,
  treść) i `peers.json` (nazwa pliku → identyfikator). Własny, czytelny format zamiast bazy wzoru.
- Dni i godziny w czasie lokalnym (lista dni i podgląd tak samo).
- Wyszukiwarka szuka w całym archiwum (treść i nadawca), najwyżej 1000 wyników od najnowszych; F2/F3 i Enter
  przechodzą między wynikami. „Usuń” usuwa wybrany dzień, a przy jednym dniu – całą rozmowę.
- Pliki archiwum czytane są poza wątkiem okien (2026-12-22), więc odpowiedzi mogą przyjść nie po kolei: okno
  pokazuje tylko odpowiedź na ostatni wybór (rozmówca, dzień, szukany tekst). Po wyborze innego rozmówcy dni
  i wiadomości poprzedniego znikają od razu, a „Usuń” czeka na wczytanie dni. Dzień wczytany w czasie szukania
  nie przykrywa wyników.
- Telefon (nowy interfejs): zamiast dni – jedna przewijana historia z nagłówkami dat; „Wybierz dzień” przenosi do dnia,
  „⋮” usuwa dzień widoczny u góry albo całość.
- Własne emoji sieci wtyczek są obrazkami także tutaj (sieć poznawana po adresie konta – konferencje mają inny adres).
  Nieznane i niewczytane zostają jako `:nazwa:`.
- Wycofanie wiadomości z kilkoma plikami czyści też wiersze jej pozostałych plików: nie mają identyfikatora, więc
  poznaje się je po miejscu (tuż pod nią), nadawcy i czasie.
- Rozmowa otwarta po raz pierwszy w sesji pokazuje ostatnie wiadomości z archiwum przygaszone (opcja w Rozmowie).
- **Skorowidz** (`archive-index.json` konta, 2026-12-22): plik rozmowy podzielony na bloki pełnych wierszy (ok. 64 KiB),
  przy każdym liczba wpisów i zakres czasu – bez treści wiadomości. Ostatnie wiadomości, strona, dzień i lista rozmówców
  czytają tylko potrzebne bloki. Wiadomości z archiwum serwera stoją na końcu pliku mimo starszego czasu, więc o kolejności
  decyduje czas w blokach, nie miejsce w pliku. Skorowidz jest pochodną: przed każdym użyciem porównywany z plikiem
  (długość, skrót ostatnich 4 KiB), dopisane wiersze są doczytywane, a przy niezgodności powstaje od nowa – starsza
  wersja programu może pisać do tego samego archiwum. Zapisywany po otwarciu listy rozmówców i przy zamykaniu.
- **Szukanie** porównuje surowe wiersze wyrażeniem bez wielkości liter i rozbiera tylko pasujące; bloki starsze niż
  tysięczny wynik są pomijane.
- **Zapis** w osobnym wątku, w kolejności zleceń; `fsync` po opróżnieniu kolejki (przy ciągłym napływie co sekundę) i zawsze
  przed punktem synchronizacji z serwerem. Odczyt czeka na zapisy zlecone przed nim. Zamykanie programu czeka na zapis
  najwyżej 5 s. Wiadomość odebrana ułamek sekundy przed zanikiem zasilania może więc nie być jeszcze na dysku.
- Limit 64 MiB na rozmowę zniknął (dotąd większy plik blokował listę rozmówców i dopisywanie). Czas na liście
  rozmówców to najnowsza wiadomość, nie ostatnio dopisana.

## Konsola XML (wzór: `frmConsole`)

- Pokazuje strofy po przetworzeniu przez parser (taki sam XML, bez nieistotnych odstępów), nie surowe bajty
  strumienia; nagłówki strumienia i negocjacja (TLS, SASL) nie są widoczne – hasło logowania nie może do niej trafić.
- Strofy idą do okna tylko, gdy konsola jest otwarta (przy zamkniętej – bez kosztu). Hasła w `<password>`
  zastąpione gwiazdkami.
- Wysyłanie: wybór konta, Ctrl+Enter albo „Wyślij”; strofa bez `xmlns` dostaje `jabber:client`. Błędna strofa –
  komunikat, połączenie trwa.

## Wizytówka (wzór: `frmVCard`)

- Zakładki: Ogólne (pseudonim, pełne imię i nazwisko, imię, drugie imię, nazwisko, telefon komórkowy, Jabber ID,
  strona WWW, zawód, data urodzenia, adresy e-mail – jeden w wierszu), Dom i praca, Opis. Zakładki Ustawienia,
  Metakontakty i Notatka wzoru dotyczą funkcji z dalszych etapów (awatar – etap 6, prywatność – w tym etapie,
  metakontakty – etap 7) i przyjdą z nimi.
- Wizytówka kontaktu – tylko do odczytu („Zamknij”); własna – „OK” zapisuje na serwerze i zamyka okno po
  potwierdzeniu. Przy kilku kontach wybór konta własnej wizytówki w nagłówku okna.
- Brak wizytówki na serwerze (błąd „item-not-found”) – puste pola bez komunikatu.
- Kontakt i konto sieci z wtyczki: zamiast „Jabber ID” – etykieta loginu sieci (`protocol.login.label`, np.
  „Numer GG”), bez „Zmień awatar…”; własna wizytówka do zapisu tylko w sieci z funkcją `vcard` (API 3),
  inaczej – do odczytu; sieć API 3 bez `vcard` – „Wizytówka” w menu kontaktu szara.

## Lista zablokowanych (wzór: `frmBlocked`)

- Zamiast list prywatności wzoru (XEP-0016, wycofywane z serwerów) blokowanie robi lista zablokowanych
  XEP-0191. Można zablokować konto (`nazwa@serwer`) albo cały serwer (sama domena).
- Zmiany w oknie są zbierane i wysyłane dopiero po „OK” (jak we wzorze); „Anuluj” i Esc je porzucają.

## Pokoje rozmów (wzór: `frmChatJoin`, `frmChatCreate`, `frmChatConfig`)

- Pokój jest zakładką wspólnego okna rozmów (we wzorze opcja „w odrębnym oknie” – u nas jeszcze nie). Tytuł
  okna „Pokój <adres>”, nad wiadomościami temat, z prawej uczestnicy (moderatorzy, uczestnicy, goście; własny
  pseudonim wyróżniony). Nadawca wiersza to pseudonim; dwuklik w uczestnika – wiadomość prywatna
  (`pokój/pseudonim`).
- Adres pokoju sprowadzamy do małych liter (pokój odsyła go po nodeprep), żeby zakładka pasowała do zdarzeń.
  Identyfikator nowego pokoju do 64 znaków, hasło do 256.
- Nowy pokój: gdy „Pokaż ustawienia…” jest włączone, po wejściu (kod 201) otwiera się „Konfiguracja pokoju”;
  gdy wyłączone – program od razu zatwierdza domyślną konfigurację, żeby pokój nie został zablokowany.
- „Konfiguracja pokoju”: „OK” wysyła wprowadzone zmiany powiązań i formularz, a okno zamyka się po
  potwierdzeniu serwera; „Anuluj” i Esc zamykają okno bez wysyłania zmian. „Zniszcz pokój” pyta
  o potwierdzenie i opcjonalny powód.
- Wyjście z pokoju, wyrzucenie, ban, zniszczenie pokoju i rozłączenie zostawiają zakładkę z komunikatem
  („Nie jesteś w tym pokoju”); „Pokój → Dołącz ponownie” wchodzi znowu z tym samym pseudonimem.
- Pokój z hasłem (2026-12-08): odmowa `not-authorized` przy wejściu to osobne zdarzenie (nie tekst błędu) –
  otwiera się „Dołącz do pokoju” z pokojem, kontem i pseudonimem, kursor w polu hasła, tekst serwera tylko
  w podpowiedzi pola (wzór: hasło wpisuje się w oknie dołączania, `frmChatJoin`).
- Uczestnicy: serwer wysyła obecności osób w pokoju przed naszą (kod 110) – sesja trzyma je do wejścia i podaje
  oknu zaraz po nim (wcześniej lista pokazywała tylko nas).

## Dodatki, skórki, emotikony, dźwięki (wzór: `frmInstallAddon`, `tsEmots`, `frmGraphic`, `tsSounds`, `tsAuto`)

- Paczka `.hjk` zastępuje `.aqq`, ale ma własny format (`addon.json`, `docs/DODATKI.md`), zgodności z paczkami
  AQQ nie ma (decyzja 2026-12-06). Instalator pokazuje rodzaj, nazwę, wersję, autora, licencję, identyfikator,
  plik, liczbę plików i rozmiar, opis oraz wersję, którą zastąpi; „Włącz po instalacji” domyślnie zaznaczone.
  Enter instaluje, Esc anuluje; zamknięcie okna porzuca paczkę. Gdy zapis się nie uda, paczka zostaje
  w instalatorze.
- Ustawienia → Dodatki (od 2026-12-24 jedyne miejsce; dodatek względem wzoru): osobne okno „Dodatki” usunięte,
  bo powtarzało listę ze strony Ustawień (prośba użytkownika). Zakładki Wtyczki, Skórki, Emotikony i Dźwięki
  z liczbą dodatków (przy szukaniu – trafień), szukanie po nazwie, autorze, opisie i identyfikatorze, dodatki
  z błędem na górze, przełącznik wtyczki w wierszu i „Zainstaluj z pliku…”. Wiersz otwiera stronę dodatku: opis
  i stan, u wtyczki także ustawienia, działania, uprawnienia i dziennik; skórki i zestawy mają „Użyj”; na dole
  „Usuń dodatek…” (nie przy wbudowanych). Powrót – „‹ Dodatki” albo Esc. Włączanie, „Użyj” i usuwanie zapisują
  się od razu, bez OK; „Użyj” nie zapisuje przy okazji innych zmian czekających na OK, a o polecane zestawy skórki
  pyta. Plik wybiera okno wyboru plików WebView (w Flatpaku – portal systemu), program dostaje jego bajty, nie
  ścieżkę; na Androidzie bez filtra `.hjk` (system nie zna tego typu – paczkę i tak sprawdza rdzeń).
- Do strony „Dodatki” prowadzą Program → „Dodatki…”, „Ustawienia sieci …”, akcja `open: settings` wtyczki
  i przyciski „Szczegóły i usuwanie…” na stronach Skórki, Emotikony i Dźwięki. Miejsce to `addons`,
  `addons:rodzaj` albo `addons:rodzaj:id`; identyfikator sprawdza rdzeń (`addons_target`), bo trafia do adresu okna.
- Okno instalatora otwierane z wiersza poleceń powstaje dopiero po starcie pętli zdarzeń – utworzone w trakcie
  `setup` zostawało puste (WebKitGTK).
- Skórka działa we wszystkich oknach naraz (zdarzenie `skin-changed`). Zmienne nakładane na `:root`, arkusz –
  jako arkusz konstruowany, bo CSP okien (`style-src 'self'`) nie pozwala na `<style>`; obrazki tylko `data:`.
  Skórka wbudowana „Standardowy” to Standard „2.6-modern” (pliki paczki z `docs/przyklady/` wkompilowane
  w program, ta sama walidacja); arkusze okien (`app/ui/*.css`) są tylko podkładem, więc skórka z paczki
  zastępuje Standard, a nie nakłada się na niego.
- Wbudowane są też wszystkie pozostałe skórki przykładowe (2026-12-08; `build.rs` w `hejka-theme` dołącza pliki
  z `docs/przyklady/`, moduł `bundled`). Są tylko do odczytu – nie trafiają do katalogu danych, więc
  aktualizacja programu aktualizuje je bez ruszania danych użytkownika. Zainstalowana paczka o tym samym
  identyfikatorze wygrywa w tej samej albo nowszej wersji (ta sama – żeby autor mógł poprawiać skórkę bez
  przebudowy programu, np. przy `tools/skin-previews.sh`); starsza jest pomijana, a jej instalacja – odrzucana
  z komunikatem. Usunąć da się tylko taką kopię – wbudowana wraca, wybór skórki zostaje.
- Skórki na wzór kompozycji AQQ (wersje 2.0, 2026-12-09) – przepisane od nowa, żeby oddawały układ i obramowania
  wzoru, nie tylko kolory. Wzór: zrzuty oryginalnego AQQ 3.0.2.82 w AQQ-RS (`screenshots/aqq-orig/AQQ7/`,
  `Standard/`, `ProStandard/`), a dla Black Magic i Sweet Dreams (bez zrzutów okien) – podglądy `Preview/CL.png`,
  `CW.png` i pliki kompozycji (`Contacts/Body.htm`, `Message/body.htm`, gradienty z obrazków pasków). Wszystkie
  mają własną ramkę (`frame`) i szablony; bez grafik AQQ (tła z żarówką, serca, logo, ikony stanów z logo) –
  sam CSS. **Ramka (2026-12-27, zlecenie użytkownika):** skórki z własną ramką, oprócz „Srebrnej 7”, rysują ją jak „Standardowy” –
  nieprzezroczysta linia 1 px, pasek tytułu 26 px i zaokrąglenia programu, skórka daje tylko kolory i przyciski (bez
  podwójnych linii, grubszych marginesów i szkła z cieniem; opisy ramek niżej dotyczą wcześniejszych wersji).
  „Srebrna 7” 3.3 zostaje przy szkle (decyzja użytkownika), z rogami 8 px i rozmytym tłem tam, gdzie system to umie.
  Ikony: w „Srebrnej 7” (od 3.0) ikony z wolnej paczki w stylu Windows 7 (od 3.2 Oxygen Icons, wcześniej Fugue Icons).
  - „Srebrna 7” (AQQ 7): szklana, przezroczysta ramka Windows 7 z zaokrąglonymi górnymi rogami i cieniem
    (`frame_transparent`, `frame_shadow` 12 px, tafla na `#frame-bg`; własne dźwięki `dzwieki/` – szklane
    dzwonki syntezowane od zera, WAV 22 kHz; tafla 6 px, ciemny tytuł w jasnej poświacie, jasna i ciemna
    linia wokół treści), pasek kwadratowych przycisków w ramkach `#a1a9b4`, karta konta w jasnej ramce, grupy –
    trójkąt, nazwa `#1e329b` i linia `#8793c0` do prawej, zaznaczenie `#dfecf9`→`#c1dbfc` w ramce `#7da2ce`
    z identyfikatorem i awatarem, wiadomości na tle `#f1f5fa`→`#fcfcfd` z awatarem w ramce, nadawcą `#0066d3`
    i czasem przy treści, pasek stanu z przegródkami.
    **Wersja 3.0 (2026-12-21) – bliżej Windows 7 (Aero):** szkło 8 px w odcieniu nieba z połyskiem u góry
    i ukośnymi smugami, rogi 7/4 px, przyciski okna zwisające z górnej krawędzi we wspólnej ramce (26 px,
    „Zamknij” 45 px i czerwony; w nieaktywnym oknie szklany), znaczki białe z ciemnym obrysem
    (`ikony/frame-*.svg`, `ramka/zamknij.svg`). Szkło wchodzi w okno jak pasek adresu Eksploratora: szkielety
    mają `.sk-szklo` (okno główne – pasek widoków, rozmowa – zakładki rozmów jak karty) i `.sk-klient` (jasny
    obszar w cienkiej ciemnej linii); `<body>` okien ze szkieletem jest wtedy przezroczyste. Okno główne:
    pod szkłem menu, karta konta jak panel szczegółów, lista, pole „Znajdź” i pasek stanu jak w Eksploratorze;
    trójkąty grup jak w drzewie Windows 7 (rozwinięta – pełny ciemny, zwinięta – pusty szary). Rozmowa: pasek
    poleceń z ikonami nad polem wpisywania. Ikony: od 3.2 gotowa paczka **Oxygen Icons** (KDE,
    LGPL-3.0-or-later; z SVG w 96×96, `LICENSE-ikony.txt`, skrypt `tools/srebrna7-icons.py`) i własne kule
    stanów w SVG; wcześniejsza Fugue Icons miała tylko 32×32 i na telefonie była rozmyta. Oryginalnych ikon Windows
    (Microsoft) nie wolno dołączyć. Samo okno WebView nie widzi tła
    pulpitu, więc szkło rozmywa kompozytor (od 2026-12-27, KDE Plasma na Waylandzie – „Rozmycie tła na Linuksie”).
  - „Standard 0.3” (Standard AQQ 3.0): wąska prawie czarna ramka z jasną linią, belka z przyciskami
    w kwadratach, karta profilu i grupy jako zaokrąglone paski w czarnej ramce (gradient `#272c3b`→czerń,
    przycisk [–], licznik, kulka), tło `#252b40` z promieniami (`repeating-conic-gradient`), zaznaczenie –
    pas `#0f2d49` z krawędziami `#16456f` i identyfikatorem kursywą, wiadomości w blokach `#0f121a`
    z nagłówkiem (awatar, nadawca, „Dzisiaj, czas”).
  - „Grafitowa” (ProStandard): układ jak Standard 0.3 w grafitach bez promieni, żółte (`#ffd600`/`#d4a017`)
    nazwy grup, profil i czas, kontakty oddzielone linią `#2d2d2d`, nagłówek wiadomości „Nadawca :: jid”
    i „Dzisiaj :: czas” z ikoną stanu zamiast awatara.
  - „Neonowa” (Black Magic): czarna ramka z połyskiem, menu `#aaaaaa`, wskazane – `#64ebff` z podkreśleniem,
    pasek widoków z polami 39×42 świecącymi na niebiesko, lista na czerni w ramce `#353333`, grupy – pasek
    `#4f4f4f`→`#010101` z błękitnym trójkątem i nazwą, kontakty z kreską `#323232`, wiadomości z ciemnym paskiem
    nagłówka (przychodzące `#64caff`, wysłane `#128ccb`).
  - „Różana” (Sweet Dreams): okrągłe awatary (`avatar: circle`), fioletowa ramka i menu jako zakładki wersalikami, różowy pasek z okrągłymi
    przyciskami, lista `#ffbce6` w białej ramce, grupy z kreskami `#ffd1ee`/`#ff80c9`, śliwkowe nazwy `#8a0b53`
    i pochylone opisy `#a6437b`, malinowe zaznaczenie, wiadomości na półprzezroczystych pasach na `#ff77c4`,
    komunikaty na `#d94e9e`, fioletowy pasek narzędzi i stanu.
  Paczki poprzednich wersji (1.x) zostały zapisane poza repozytorium; zainstalowana starsza paczka jest pomijana
  (skórka wbudowana jest nowsza).
- Emotki: wyzwalacze ze wszystkich włączonych zestawów, przy powtórce wygrywa zestaw wyżej; dopasowanie od
  najdłuższego wyzwalacza wewnątrz słów, słowa wyglądające na adres (`http(s)://`, `www.`, `xmpp:`) bez zmian;
  „Restrykcyjnie” – emotka tylko między odstępami albo znakami interpunkcji. Okno wyboru (wzór 362×208) jest
  warstwą o wysokości 208 px nad polem wpisywania, na całą szerokość okna; zamyka je wybór, Esc, kliknięcie poza
  nią i ponowne „Emotki”. Wybór wstawia pierwszy wyzwalacz (jak wzór) albo – ponad wzór, etap 12d,
  2026-12-16 – znak emoji: opcja „Wstawiaj do wiadomości” (Ustawienia → Emotikony, `emoticons.insert`):
  automatycznie (domyślnie – na telefonie znak, na komputerze kod), kod albo znak; emotki obrazkowe zawsze
  wstawiają kod.
- Dźwięki gra okno listy (zawsze otwarte). Domyślnie wyciszone „Wysłana wiadomość” i „Wysłana wiadomość
  w pokoju”. Dla pokoju „przychodząca” to wiadomość innego uczestnika, „wysłana” – odtwarzana przy wysłaniu
  (kopia od pokoju nie gra drugi raz).
- Skąd dźwięk zdarzenia (wzór: `Sound/` kompozycji AQQ, brakujące – z kompozycji domyślnej): wybrany zestaw,
  potem dźwięki skórki (`skin.sound_set`, opcja „Dźwięki skórki”), na końcu tony wbudowane. Okno listy składa
  spis przy starcie, zmianie ustawień, dodatków i skórki (`sounds_view`).
- Automatyka sprawdza bezczynność co 10 s; okna zgłaszają aktywność najwyżej co 5 s. Zmiana dotyczy wszystkich
  kont naraz (jak menu stanów) i tylko, gdy któreś konto jest połączone.

## Skórki a kompozycje AQQ 3.0 (wzór: kompozycje 3.0, `frmThemeOptions`, `frmGraphic`)

Porównanie z 2026-12-07. Źródła: pliki czterech kompozycji 3.0.2.82 (`target/analysis/aqq3/inst/System/Shared/
Themes/`: Standard 3.0.28, AQQ7, Black Magic, Sweet Dreams), ANALIZA AQQ-RS (§ „Kompozycje: podstawianie
znaczników”, „Silverlight Features”, „Skórki okien”), zrzuty `AQQ-RS/screenshots/aqq-orig/` (Standard, AQQ7,
ProStandard; 01, 27b, 27c, 40) i kod `hejka-theme` / `app/ui/common.js`. Plan wdrożenia – `docs/PLAN.md`,
etap 5b.

### Budowa kompozycji 3.0 (wzór)

Kompozycja to katalog z czterema warstwami:

- **Szablony HTML** okien (lista: 8 plików, rozmowa: 17, dodatki, centrum powiadomień, SMS, archiwum, okno emotek)
  ze znacznikami podstawianymi przez program (nick, opis, czas, ikony, awatar). W 3.0 każdy szablon ma dwie wersje
  (osobną dla starego IE).
- **Skrypty i arkusze**: 59 plików w `Styles/`, skrypty kompozycji i wspólna biblioteka (`Utils/js`, ok. 150 KB)
  wstrzykiwana przez program. Biblioteka pozwala kompozycji **dodać własne opcje** do zakładki „Aktywna
  kompozycja” okna „Dostosuj wygląd” (Standard: tła okien, rozmiar i położenie awatarów na liście, w rozmowie,
  archiwum i centrum powiadomień, animacje interfejsu z czasem trwania i krzywą) i zapisywać je w katalogu
  ustawień kompozycji w profilu.
- **Skórka okien** (AlphaSkins, `Skin/`): ramka okna z cieniem i przezroczystością, pasek tytułu z przyciskami
  i menu kompaktowym, wszystkie kontrolki, poświata.
- **Paleta i zasoby**: kolory części rysowanych przez program i menedżera zakładek, opis kompozycji, 310 ikon
  numerowanych (stany, protokoły, pasek narzędzi, menu), 110 grafik (m.in. ikony 64 px pulpitu ustawień), emotki,
  19 dźwięków, dymki (obraz dzielony na 9 części, marginesy, czcionka), ekran powitalny (obraz, dźwięk, położenie
  i kolor tekstu), podgląd do ustawień (lista i rozmowa).

Program dokłada funkcje niezależne od kompozycji („Dostosuj wygląd”, zrzut 27b): awatary i JID na liście (zawsze /
tylko zaznaczonego, bez pustych awatarów), nagłówek z informacjami o kontach, przycisk „Kontakty”, **styl okna
głównego** (Normalny / Kompaktowy / Hybrydowy), pasek stanu i przycisk listy zakładek okna rozmowy, rozszerzone
efekty, podświetlanie kontrolek, animacja okien, **kolorystyka** (suwaki Barwa, Nasycenie, Jasność; kompozycja
może ją zablokować). Ustawienia → Kompozycje: lista, nazwa, opis, podgląd z przełącznikiem lista/rozmowa.
Zrzuty pokazują, że kompozycja zmienia **układ** okna, nie tylko kolory (Standard – granat z grafiką tła i dużymi
ikonami paska; AQQ7 – jasna, szklana ramka, grupy jako linie, inny pasek narzędzi).

### Porównanie z Hejką

| Obszar | Wzór | Hejka (stan 2026-12-07) |
|---|---|---|
| Struktura okna | szablony HTML kompozycji | stała, budowana w JS; skórka zmienia tylko CSS; plan (2026-12-07): szablony HTML skórki bez skryptów |
| Skrypty | pełny JS, zapis plików | brak – świadomie (zdarzenia szablonów – atrybuty `data-hk-action`) |
| Ramka okna | AlphaSkins | systemowa; plan (2026-12-07): własna ramka rysowana przez program, stylizowana CSS skórki (Android – bez ramki) |
| Kolory programu | plik palety | zmienne `--hk-*` (17 w użyciu) |
| Ikony | 310 PNG w kompozycji | kropki stanów i tekst w CSS, bez listy ikon do podmiany |
| Emotki, dźwięki | część kompozycji | osobne paczki, kilka zestawów emotek naraz; skórka może mieć własne dźwięki (`sound_set`) |
| Opcje kompozycji | deklarowane skryptem | brak |
| Kolorystyka | barwa, nasycenie, jasność | przeliczanie kolorów i PNG w rdzeniu (`hejka-theme::recolor`), bez ustawienia i suwaków |
| Podgląd w ustawieniach | dwa obrazki | brak |
| Ekran powitalny, dymki | pliki kompozycji | brak ekranu; dymki z CSS okien |
| Bezpieczeństwo | pełny dostęp HTML/JS | walidacja, limity, bez sieci i skryptów |
| Prostota dla autora | znaczniki, stary IE, narzędzie AlphaSkins | kopia przykładu, zmienne i CSS |

**Główny brak: nie ma kontraktu.** We wzorze umową programu z kompozycją są nazwy znaczników i plików. W Hejce
`DODATKI.md` opisuje tylko zmienne, a arkusz skórki (także wbudowanej – ok. 40 selektorów: `.contact`, `.msg`,
`#toolbar`, `.group-head`, `.status-dot`…) opiera się na wewnętrznych klasach okien. Zmiana nazwy klasy w
`app/ui/` psuje skórki po cichu, a autor nie wie, czego wolno używać. Okna nie są też oznaczone jednolicie
(`body` ma klasę okna tylko w części okien, 10 okien dzieli `room-window`, okno listy nie ma żadnej).

Pierwotnie (2026-12-06) bez szablonów HTML i skryptów – CSS (flex, grid, `order`, pseudo-elementy, `@media`)
pokrywa dużą część tego, co wzór robił szablonami. **Decyzja użytkownika 2026-12-07: szablony HTML w skórkach jak
w AQQ** – pozwalają zmienić budowę części okna (kolejność i zagnieżdżenie elementów, dodatkowe opakowania), czego
sam CSS nie da. Skrypty zostają poza skórkami – projekt niżej, § „Szablony HTML w skórkach”.

### Szablony HTML w skórkach (projekt, 2026-12-07)

**Jak było we wzorze.** Szablon to fragment HTML ze znacznikami `CC_*`, które program zamienia na dane (lista:
`CC_NICKNAME`, `CC_STATUS`, `CC_JID`, `CC_AVATAR`, `CC_GROUPNAMEEX`, `CC_GROUPCOUNT`…; rozmowa: `CC_YOU`,
`CC_TEXT`, `CC_TIME`, `CC_SMARTDATE`, `CC_SHOWTYPE`…; w Standard „2.6-modern” AQQ-RS ok. 60 różnych). Znaczniki
bywają sklejone (`CC_TIMECC_MSGEDIT`). Zdarzenia szablon przekazuje skryptem w atrybucie: `onclick=
"window.status='CC_SELECTED'"`, `ondblclick="…'CC_EXECUTE'"`, `'CC_GROUPCLICK'`, `'CC_EXECAVATAR'` – program
nasłuchuje zmian `window.status`. Szkielet (`Body.htm`) ma kontenery, do których program wstawia fragmenty, i
własny skrypt. Program nie sprawdzał treści – kompozycja miała pełny dostęp do okna.

**Co bierzemy, co zmieniamy.**

- Bierzemy: podział na szkielet i fragmenty, zestaw fragmentów (grupa, kontakt, kontakt zaznaczony, wiadomość
  przychodząca / wychodząca / kolejna / w pokoju / stan / informacja / błąd / plik), podstawianie znaczników przez
  program, szablon wbudowany, gdy skórka go nie ma.
- Zmieniamy: znaczniki własne `{{nick}}`, `{{status-text}}`, `{{time}}`… (składnia jednoznaczna – bez problemu
  sklejonych `CC_*`; nazwy wzoru nie trafiają do formatu); zdarzenia jako `data-hk-action="select|open|menu|
  toggle-group|avatar|…"` zamiast skryptu – obejmuje wszystko, do czego wzór używał `onclick` w szablonach
  Standard; bez skryptów w szkielecie (biblioteka skryptów kompozycji służyła m.in. opcjom kompozycji – w Hejce
  robi to `skin.options`).
- Dlaczego bez skryptów: okna Hejki mają most Tauri – skrypt skórki mógłby wysyłać wiadomości, czytać archiwum
  i hasła z ustawień. CSP okien (`script-src 'self'`) i tak blokuje wstawki skryptów i `on*`, a `style-src 'self'`
  – atrybut `style` (szablon stylizuje się klasami w arkuszu skórki).

**Bezpieczeństwo i walidacja.** Szablon to dane obce:

- dobrze zbudowany HTML (każdy znacznik zamknięty) z listy dozwolonych elementów (`div`, `span`, `p`, `b`, `i`,
  `u`, `strong`, `em`, `small`, `br`, `img`, `ul`, `ol`, `li`, `header`, `footer`, `section`, `time`, `hk-slot`)
  i atrybutów (`class`, `title`, `alt`, `data-*`, `data-hk-action`, `src` – tylko plik z paczki albo znacznik);
  poza listą – odmowa (nie ciche usunięcie: autor ma wiedzieć);
- `id` – tylko w przestrzeni skórki (`sk-…`), żeby nie kolidował z elementami programu;
- znane znaczniki i akcje (spis w kontrakcie), wymagane znaczniki szablonu (wiadomość bez `{{text}}` – odmowa);
- limity: 16 KiB na szablon, głębokość 32, 512 węzłów, 64 znaczniki;
- parser własny w `hejka-theme` (ścisły podzbiór HTML – bez nowej zależności); wynik – drzewo (element,
  atrybuty, tekst, znacznik), które okno zamienia na DOM przez `createElement` / `textContent`; wartości
  znaczników to zawsze tekst (`{{` w treści wiadomości nie jest znacznikiem), a części HTML (ikona, awatar,
  treść z odnośnikami i emotkami) wstawia program swoim kodem.

**Odporność.** Szablon uszkodzony na dysku albo niepasujący do wersji kontraktu – szablon wbudowany i komunikat
w „Dodatkach”; błąd przy budowie jednego elementu – ten element z szablonu wbudowanego. Okno nie zostaje puste.

**Szkielety (etap 2 punktu).** Szkielet okna listy i rozmowy może zmienić układ, ale musi zawierać obowiązkowe
miejsca `<hk-slot name="…">` (lista, karta konta, pasek widoków, pasek stanu; rozmowa: zakładki, wiadomości,
pasek narzędzi, pole wpisywania, pasek stanu) – program wstawia w nie swoje elementy sterowane kodem (pole
wpisywania, przewijanie, menu). Brak miejsca – odmowa instalacji.

**Kod AQQ-RS.** `crates/aqq-theme/src/template.rs` (`Vars::text` / `html`, `render`, `leftover_markers`) – wzór
podziału na wartości tekstowe i HTML programu oraz testu „żaden znacznik nie został”; `messages.rs` – wybór
szablonu dla rodzaju wiadomości i scalanie kolejnych od jednej osoby. Własny kod AQQ-RS (MIT); składnię znaczników
i budowę DOM piszemy od nowa, bo AQQ-RS składa napis HTML.

**Wdrożenie (2026-12-07).** Zgodnie z projektem, z różnicami wynikłymi przy kodzie:

- **Nazwy szablonów** odpowiadają plikom kompozycji AQQ-RS: `list-body` (`Contacts/Body.htm`), `group`
  (`Group.htm`), `contact` / `contact-selected` (`Item.htm` / `Selected.htm`), `chat-body` (`Message/body.htm`),
  `message-in` / `message-out` (`in.htm` / `out.htm`), `message-in-next` / `message-out-next` (`groupin.htm` /
  `groupout.htm`), `room-message` / `room-message-next` (`chat.htm` / `chatgroup.htm`), `message-info`
  (`info.htm`); Historia używa szablonów wiadomości (jak `Archive/body.htm` wzoru, który wstawiał te same pliki).
- **Program dokłada klasy części i stanów do elementu głównego** fragmentu (`contact`, `selected`, `msg`, `in`,
  `next`…) – we wzorze wpisywał je autor kompozycji (`class="msg in"`), u nas program i skórka zawsze się na nie
  zgadzają, a zaznaczanie i szukanie na liście działa bez zmian.
- **Części budowane przez program to miejsca, nie znaczniki** – ikona stanu (`CC_SHOWTYPE`), opis z emotkami
  (`CC_STATUS`), treść (`CC_TEXT`), awatar (`CC_AVATAR`), rozmówca w wynikach szukania. Miejsce bez treści znika
  (np. opis kontaktu bez opisu).
- **Zdarzenia** (`CC_SELECTED`, `CC_EXECUTE`, `CC_GROUPCLICK`, `CC_EXECAVATAR` w `onclick`) obsługuje program na
  elemencie głównym jak w oknie bez szablonu; `data-hk-action` dodaje je wewnętrznym elementom (zatrzymuje
  przekazanie kliknięcia, więc przełącznik grupy nie zwija jej dwa razy).
- **Scalanie kolejnych wiadomości** według reguły AQQ-RS (`app/src/lib.rs`: ten sam kierunek, w pokoju ten sam
  pseudonim, mniej niż 300 s) – tylko gdy skórka ma szablon „-next”; szablony wbudowane go nie mają, więc wygląd
  domyślny jest bez zmian.
- **Kolory pseudonimów** – zamiast palety z `Message/chat.xml` program daje klasę `nick-1 … nick-24` (indeks
  FNV-1a z pseudonimu jak `nick_color_index` w AQQ-RS), kolory ustala arkusz skórki.
- **Szkielet bez rysowania od nowa**: wzór ładował cały `Body.htm` z kontenerami (`#toolbar_header`,
  `#list_content`, `#tools_header`) i wypełniał je skryptem. Hejka przenosi istniejące elementy okna w miejsca
  szkieletu i zostawia w ich dawnym miejscu znacznik-komentarz – zmiana skórki bez restartu przywraca układ, a
  pole wpisywania, lista i menu działają dalej (te same węzły, te same zdarzenia).
- **Oznaczenie okna** – `<html data-hk-window>` wprost w pliku okna, nie z `common.js` (bez mignięcia przed
  wczytaniem skórki).
- **Fragmenty bez pliku we wzorze** (2026-12-07): karta konta `account` (nagłówek listy wzoru był częścią
  `Body.htm`), podpowiedź `tooltip` (okno `frmTooltip` – we wzorze bez szablonu), wiersz pokoju `room`, uczestnik
  `occupant`, dymek `toast` (`frmInfoAlert`). Karta konta składa się z elementów programu (przycisk stanu, nazwa,
  stan, opis, „Zasoby”) jako miejsc – skórka zmienia ich układ, a zdarzenia zostają przy tych samych węzłach;
  element główny dostaje `display: contents`, więc wygląd domyślny się nie zmienia. Dymek ma przycisk zamykania
  jako miejsce obowiązkowe (dymek zawsze da się zamknąć).
- **Błędy skórki przy starcie okna** – szablon uszkodzony na dysku i skórka, która się nie wczyta, wracają
  w odpowiedzi `skin_style` (`problems`), a okno listy pokazuje je jako komunikaty; zdarzenie z rdzenia
  przepadało, bo okno pyta o skórkę, zanim zacznie słuchać komunikatów.

### Rozmiary okien (2026-12-15)

Rozmiary okien we wzorze pochodzą z formularzy (piksele przy 96 dpi i czcionce 8 pt). Okna Hejki mają większą
czcionkę i odstępy skórek, więc w tych rozmiarach były ciasne. Program otwiera je 1,25 raza większe, najwyżej na
90% ekranu; najmniejszy rozmiar okna i rozmiar zapisany przez użytkownika (okno listy) się nie zmieniają.
Od 2026-12-19 skala wynosi 1,5, a okno rozmów ma domyślnie proporcje 16:9 (od 2026-12-27: 1200×675,
wcześniej 864×486); okno za duże na ekran jest zmniejszane z zachowaniem proporcji. Okna zapisują rozmiar przy każdym
zamknięciu, więc rozmiar zapisany przed zmianą domyślnych i nie większy od nowego domyślnego jest raz pomijany (`rev`). Rozmiar i położenie każdego okna (poza listą, która ma własny zapis, dymkiem,
okienkiem dzwonienia i ekranem powitalnym) program zapamiętuje przy jego zamknięciu i przy wyjściu z programu
i używa przy następnym otwarciu – położenie tylko, gdy trafia na podłączony ekran (na Waylandzie położenie
wybiera kompozytor).

### Dymki systemu (2026-12-19)

Na komputerze dymki są domyślnie powiadomieniami pulpitu – system pokazuje je w swoim miejscu (KDE Plasma
i Windows – prawy dolny róg, GNOME – u góry), z historią i trybem „Nie przeszkadzać”. Linux: D-Bus
`org.freedesktop.Notifications` z nazwą „Hejka IM”, ikoną i plikiem `.desktop` `hejka-im`, kategorią `im.received`;
kliknięcie dymka (działanie „default”) otwiera rozmowę; treść ma zabezpieczone znaki `& < >` (KDE i GNOME
rozumieją znaczniki). Windows: powiadomienie WinRT (zainstalowany program – identyfikator `pl.hejka.im`),
kliknięcie otwiera rozmowę; ponad 10 s – długie powiadomienie. Czas wyświetlania na Linuksie – z ustawień.
Ustawienia → Powiadomienia: „Używaj powiadomień systemu” (domyślnie włączone); wyłączone albo gdy usługa
powiadomień nie odpowiada – dymek programu w prawym dolnym rogu (jak niżej).

### Dymek w rogu ekranu na Waylandzie (2026-12-15)

Wzór stawia dymek (`frmInfoAlert`) w prawym dolnym rogu ekranu. Na X11 robi to położenie okna, ale na Waylandzie
zwykłe okno położenia nie wybiera – KWin stawiał dymek na środku ekranu (zgłoszenie użytkownika). Dymek na Linuksie
powstaje więc ukryty i przed pierwszym pokazaniem staje się powierzchnią protokołu layer-shell: warstwa nad oknami,
przypięcie do prawej i dolnej krawędzi z odstępem 16 px (panel omija kompozytor), bez zabierania klawiatury.
Protokół obsługują KDE Plasma i kompozytory wlroots (Sway, Hyprland); biblioteka `libgtk-layer-shell` (pakiet
`libgtk-layer-shell0`, w deb jako zalecany) jest wczytywana w czasie działania, nie linkowana – bez niej albo na
GNOME (bez protokołu) dymek zostaje zwykłym oknem tam, gdzie postawi go kompozytor. Sprawdzone na KDE Plasma
(Wayland, log protokołu: `get_layer_surface`, `set_anchor` dół+prawo) i w teście okna X11 (`drugi-klient` sprawdza
położenie dymka). Na Waylandzie dymek ma 340×200 zamiast 130 px wysokości – najmniejsza wysokość widoku WebKitGTK
(tak było i przed zmianą).

### Wygląd systemowy (wdrożony 2026-12-07)

- **Ustawienie**: `settings.appearance` = `{ "system": bool, "fluent": "none" | "mica" | "acrylic" | "mica-alt" }`,
  osobno od `skin` (po wyłączeniu wraca wybrana skórka). Odczyt tolerancyjny – nieznany efekt to `none`.
- **Okna**: `skin_style` zwraca przy wyglądzie systemowym puste zmienne i pusty arkusz skórki oraz `system`,
  `fluent` (efekt naprawdę nałożony) i `fluent_support`. `common.js` dokłada do każdego okna `system.css`
  i ustawia `<html data-hk-appearance="system">` (oraz `data-hk-fluent`, gdy efekt jest); ostatni stan
  w `localStorage`, żeby okno nie mignęło skórką. Arkusz systemowy podmienia zmienne `--hk-*` na kolory
  systemowe CSS (`Canvas`, `CanvasText`, `GrayText`, `Highlight`, `LinkText`, `Field`, odcienie przez
  `color-mix`), przywraca natywne kontrolki (`appearance: auto`, `revert`) i zostawia `forced-colors`
  przeglądarce. Układ okien – bez zmian, z arkuszy programu; warunkiem było przeniesienie kolorów wpisanych
  w reguły do zmiennych (`--hk-line`, `--hk-hover`, `--hk-pick`… – spis w `DODATKI.md`).
- **Odstępstwo od wzoru AQQ-RS**: tam wygląd systemowy był osobną kompozycją z własnymi szablonami; tu to ten sam
  HTML okien z innym zestawem zmiennych – mniej kodu i każde okno programu dostaje go od razu.
- **Fluent (Windows)**: wersja systemu z `cmd /C ver` (bez nowej zależności, bez okna konsoli); Mica od kompilacji
  22000, Mica Alt (`Effect::Tabbed`) od 22621, Acrylic od 17763. Zapisany efekt, którego system nie ma, przechodzi
  w najbliższy słabszy (Mica Alt → Mica → Acrylic → brak). Okna na Windows są tworzone z przezroczystym tłem
  (`tauri.windows.conf.json` dla okna głównego, `transparent` w `platform::open`); bez efektu tło WebView
  wraca do domyślnego, a efekt, który się nie ustawi, zostawia okno bez przezroczystości.
- **Android**: ten sam arkusz – kolory systemowe idą za jasnym / ciemnym motywem telefonu; opcji Fluent nie ma.
- **Barwy systemu** (2026-12-27, `app/src/system_colors.rs`): CSS ich nie daje – WebKitGTK ma stałe `AccentColor`,
  `Highlight` i szare `Canvas` niezależnie od motywu GTK. Rdzeń czyta je w tle przy starcie, po powrocie do okna
  i po zmianie motywu, a okna dostają je w `skin_style` (`system_colors`) i ustawiają jako `--sys-*` na `<html>`:
  - Linux: akcent z portalu pulpitu (`org.freedesktop.appearance` `accent-color`), zapas i tła z nazwanych kolorów
    motywu GTK (`theme_base_color`, `theme_bg_color`, `theme_text_color`, `borders`) – w KDE to barwy schematu;
  - Windows: akcent z rejestru (`Explorer\Accent` `AccentPalette`: jasny motyw – odcień ciemniejszy, ciemny –
    jaśniejszy); tła bez zmian (`Canvas`, Fluent);
  - Android 12+: kolory dynamiczne Material You (`ConnectionPlugin.systemColors`); starszy – jak dotąd.
  Tekst w kolorze akcentu jest przesuwany ku bieli lub czerni do kontrastu 4,5; motyw z nieczytelnym tekstem daje
  sam akcent. Gdy tła są znane (`data-hk-syspalette`), pola i przyciski rysuje arkusz – natywne WebKitGTK mają stałą
  szarość. Duży kontrast (`forced-colors`) pomija `--sys-*`.
- **Styl kontrolek** (2026-12-27): `platform::system_style` → `<html data-hk-style>`: `breeze` (KDE według
  `XDG_CURRENT_DESKTOP`), `adwaita` (inne pulpity Linuksa), `fluent` (Windows), `material` (Android). Wspólne reguły
  w `system.css`, style różnią się zmiennymi `--st-*` (zaokrąglenia, wysokość, wypełnienie, zaznaczenie). Duży
  kontrast i macOS – kontrolki natywne. W teście okna styl podaje `HEJKA_TEST_SYSTEM_STYLE`.
- **Rozmiar czcionki**: `--hk-fs` = rozmiar `font: menu` z silnika okna / 12 px (0,9–1,4); rozmiary w arkuszach okien
  to `calc(N px * var(--hk-fs, 1))`, więc skórki się nie zmieniają. DPI czcionek (`gtk-xft-dpi`) WebKitGTK dolicza sam.
  Telefon powiększa tekst przez WebView – tam mnożnika nie ma.
- **Rozmycie tła na Linuksie** (`app/src/blur.rs`, `appearance.blur`): protokół `ext-background-effect-v1` na połączeniu
  Waylanda z GTK (KDE Plasma); obszar – całe okno, nakładany przy każdym pokazaniu okna, bo GTK tworzy wtedy nową
  powierzchnię. Arkusz używa reguł Fluent (`data-hk-fluent="blur"`) z mocniej kryjącym tłem, bo kompozytor nie
  zabarwia. Bez protokołu (GNOME, X11) opcji nie widać.
  Przy skórce z `frame_transparent` (2026-12-27, „Srebrna 7”) rozmycie działa zawsze, bez opcji: obszar (`blur::Area`) to
  okno bez marginesu cienia, z rogami 8 px, liczony od nowa po zmianie rozmiaru, maksymalizacji i przyklejeniu.
  Siłę rozmycia ustawia KWin. Windows – bez rozmycia: Acrylic objąłby cały prostokąt okna, razem z cieniem.
- **Ikony**: zestaw jednobarwny w kolorze tekstu (`icons::mono()`, pliki skórki Różana); stany zostają kolorowe.
  Ikona jednobarwna w `<img data-hk-icon>` (pasek widoków) jest rysowana z maski – jako obrazek byłaby czarna.
- **Podgląd** w Ustawienia → Skórki: mała lista albo rozmowa rysowana w barwach systemu, także przy włączonej skórce.
- **Fluent – barwy przygaszone** (po teście na Windows 11): mieszanie z `Canvas` na tle półprzezroczystym dawało
  szary tekst na szarym pasku (licznik grupy w jasnym Acrylicu) – przy efekcie tekst ma pełny kolor systemu,
  a przygaszenie robi przezroczystość. Okno nieaktywne traci Acrylic i dostaje jednolite tło, Mica przygasa –
  tak działa Windows 11, bez poprawki.
- **Fluent – Acrylic na Windows 10** (zrzuty użytkownika 2026-12-09): przed kompilacją 22523 Acrylic idzie starą
  drogą (`SetWindowCompositionAttribute`, `window-vibrancy`), w której system nie zabarwia tła – bez koloru
  biblioteka daje krycie 1/255. Ciemny obiekt za oknem przebijał w pełni: pasek kart i pasek narzędzi rozmowy
  (tło przezroczyste) wychodziły czarne z czarnym tekstem. Program podaje zabarwienie według motywu systemu
  (`platform::acrylic_tint`: jasny `#f3f3f3`, ciemny `#202020`, krycie 192/255 – w przybliżeniu jak Acrylic
  Windows 11) i nakłada je ponownie przy zmianie motywu (`WindowEvent::ThemeChanged`). Windows 11 22523+ zabarwia
  sam – bez zmian.
  Ograniczenie bez poprawki (decyzja użytkownika 2026-12-10 – Acrylic na Windows 10 zostaje): stary Acrylic
  wypełnia też niewidzialne pola zmiany rozmiaru ramki systemu (ok. 8 px z lewej, prawej i od dołu), więc wokół
  okna widać półprzezroczysty pas. Tego nie da się wyciąć z CSS; usunęłoby go tylko okno bez ramki systemu.
- **Opcje skórki** przy wyglądzie systemowym: kolorystyka wyłączona (suwaki i „Przywróć…”), zakładka „Aktywna
  skórka” – napis „Przy wyglądzie systemowym opcje skórki nie działają.”.

### Ramka okien (krok 1, 2026-12-08)

Przy ramce systemu każde okno dostaje styl z DFM wzoru (`BorderStyle`, `BorderIcons`, AQQ 3.0
`target/analysis/aqq3/dfm/`) – `platform::frame_of`, test tabeli:

| Okno | Wzór | Rozmiar | Przyciski |
|---|---|---|---|
| lista kontaktów (`main`) | `frmMain` `[biSystemMenu]` | zmienny | ✕ |
| rozmowa, Historia, konsola, wyszukiwanie, Dodatki | `frmSend`, `frmArch`, `frmConsole`, `frmSearch`, `frmAddons` – domyślne | zmienny | min, max, ✕ |
| Ustawienia, przeglądarka usług | `bsSingle` `[biSystemMenu, biMinimize]` | stały | min, ✕ |
| Dostosuj wygląd, instalator dodatków | `bsSingle` `[biSystemMenu]` | stały | ✕ |
| wizytówka, zablokowani, pokoje (dołącz, nowy, konfiguracja), certyfikat, transporty, ulubione pokoje, import/eksport, lista zadań | `bsDialog` | stały | ✕ |
| okna bez wzoru (np. wtyczek) | – | zmienny | min, max, ✕ |

Rozmiar stały = rozmiar okna programu (zwykle z DFM; „Dostosuj wygląd” 771×540 zamiast 478 – więcej opcji).
Ikona okna przy `bsDialog` zostaje – ramka systemu jej nie chowa (krok 2, własna ramka).

### Własna ramka okien (kroki 2–3, 2026-12-08)

Wzór: ramka AlphaSkins w AQQ 3.0 (belka Standard – ciemny gradient, przyciski w kwadratach). U nas ramkę rysuje
program w HTML/CSS, skórka ją tylko stylizuje (`skin.frame: true`, części `#titlebar…`, `.resize-edge`).

- **Kiedy**: komputer, skórka z `frame`, bez wyglądu systemowego i bez `appearance.system_frame`
  (`addons::custom_frame`). Dymek powiadomienia i ekran startowy – zawsze bez ramki (jak `bsNone`).
- **Okno**: `decorations: false`, okno większe o 2×28 px (obramowanie 1 px i pasek 26 px), żeby treść miała
  rozmiar jak przy ramce systemu; zapamiętany rozmiar okna głównego – bez tego dodatku. Przełączenie skórki,
  opcji albo wyglądu systemowego – `platform::sync_frames` zmienia dekoracje i rozmiar działających okien.
- **Pasek tytułu**: ikona stanu (okno główne – własny, rozmowa – rozmówcy; okna `bsDialog` – bez ikony), tytuł
  śledzący `document.title`, przyciski według `frame_of` (krok 1). Przeciąganie za pasek, dwuklik
  maksymalizuje, strefy zmiany rozmiaru tylko w oknach o zmiennym rozmiarze. Stany na `<html>`:
  `data-hk-frame`, `data-hk-active`, `data-hk-maximized`.
- **Styl Hybrydowy** okna głównego: pasek widoków (z przyciskiem menu kompaktowego) przechodzi do paska tytułu,
  pasek menu zostaje. Bez własnej ramki – Normalny.
- **Odporność**: wyjątek przy budowie paska → komenda `frame_failed` → okno wraca do ramki systemu (zawsze da się
  je przesunąć i zamknąć). Uprawnienia ramki (`app/capabilities/frame.json`) – tylko okna programu.
- **Cień i przezroczystość**: Windows – cień i zaokrąglenia systemu (`set_shadow`). Przezroczystość ramki –
  z wyboru skórki (`skin.frame_transparent`, 2026-12-09): WebKitGTK i WebView2 ustalają przezroczystość przy
  tworzeniu okna, więc każde okno komputera powstaje z przezroczystym tłem (jak w AQQ-RS `apply_builder`),
  a nieprzezroczyste tło `<html>` daje zwykłe okno. Przy `frame_transparent` tło `<html>` znika (przezroczysty
  obrazek tła zatrzymuje przejęcie tła `<body>`, CSS 2.1 §14.2), widać `<body>` i `#frame-bg` (szkło skórki).
  Linux bez kompozytora okien (X11 bez kompozycji, np. Xvfb, menedżer okien bez kompozytora) przezroczyste
  miejsca byłyby czarne – od 2026-12-13 program sprawdza kompozytor (`gdk::Screen::is_composited`, przy budowie
  okna i zmianie skórki; `platform::composited`) i bez niego skórka z `frame_transparent` dostaje zwykłą,
  nieprzezroczystą ramkę bez cienia (`transparent_ok` w stylu okna). Z kompozytorem zaokrąglenia i cień działają
  – sprawdzone pod Xvfb z `xcompmgr` (scenariusz `ramka`, zrzuty `99f`/`99g`). Cień w CSS (`skin.frame_shadow`): okno większe o margines
  z każdej strony (`platform::sync_frames`, jak `sync_shadow` w AQQ-RS), ramka wcięta o `--hk-sh`; zmiana cienia
  przesuwa okna o różnicę (ramka na miejscu), start bez zapisanego położenia – bez przesuwania; na Windows cień
  systemu wyłączony, gdy skórka ma własny. Podglądy skórek (`tools/skin-previews.sh`) są przycinane o cień.
  **Zaokrąglenia na KDE i Windows 10 (2026-12-23):** KWin 6.7 (X11 i Wayland, skórka „Srebrna 7”) – rogi i cień
  przezroczyste. KWin nie dodaje oknu bez ramki własnego cienia ani zaokrąglenia, więc skórka z ramką
  nieprzezroczystą ma na KDE proste rogi. Okno przyklejone do krawędzi ekranu wygląda jak zmaksymalizowane
  (`data-hk-maximized`, dodatkowo `data-hk-tiled`; zmiana rozmiaru działa) – stan z Waylanda; w X11 KWin go nie podaje,
  więc od 0.9.29 program rozpoznaje przyklejenie z położenia okna (połowa albo ćwiartka obszaru roboczego ekranu,
  `platform::snapped`; na żywo w KDE X11 niesprawdzone). Kompozytor włączony albo wyłączony w czasie pracy od razu zmienia ramkę
  (`platform::watch_window`). Windows 10 (z kodu, nie sprawdzone na maszynie): system nie zaokrągla okien, więc skórka
  nieprzezroczysta ma proste rogi, a zaokrąglone daje tylko `skin.frame_transparent`; Acrylic nie wchodzi z tym
  w konflikt, bo działa tylko w wyglądzie systemowym z ramką systemu.
  **Windows – margines wokół ramki (naprawione 2026-12-12, zgłoszenie ze skórką „Srebrna 7” na Windows 11):**
  `platform::apply_fluent` bez efektu Fluent (zawsze przy skórce – Fluent działa tylko w wyglądzie systemowym)
  wołał `set_background_color(None)`; Tauri ustawia wtedy WebView2 tło `(255, 255, 255, 255)`
  (`tauri-runtime-wry`, `WebviewMessage::SetBackgroundColor` – `unwrap_or`), więc przezroczysty margines cienia
  (`frame_shadow`, w „Srebrnej 7” 12 px) i zaokrąglenia ramki były nieprzezroczyste – ramka wyglądała na
  odsuniętą od krawędzi okna. Teraz bez efektu tylko warstwa okna wraca do domyślnej (tao niczego nie maluje),
  a WebView zostaje przezroczysty jak po budowie okna; okna bez przezroczystej ramki zakrywa nieprzezroczyste tło
  `<html>`. Dotyczy każdej skórki z `frame_transparent`. Na Linuksie WebKitGTK tej ścieżki nie ma (kod tylko dla
  Windows); na Windows sprawdzone kompilacją, nie w oknie.
  Przepuszczanie kliknięć przez cień – ✖ (Tauri nie ma kształtu okna).
  **Zaokrąglenia ramki nieprzezroczystej (2026-12-26):** skórka z ramką bez `frame_transparent` ma zaokrąglone rogi
  wszędzie, gdzie okna mogą być przezroczyste (dotąd tylko w Windows 11, który robi to sam). `common.js` `frameRound`
  ustawia `data-hk-rounded`, a `main.css` przycina `<html>` przez `clip-path` i rysuje obramowanie na `::after`, bo pasek
  tytułu i treść zakrywają łuk. Chromium bierze jednolity kolor tła `<html>` na całe okno i go nie przycina (obrazki tak),
  więc kolor przechodzi do `--hk-frame-fill` na `::before`. Promień: `--hk-frame-radius` (8 px; `0px` w skórce – proste
  rogi). Po zmaksymalizowaniu, przyklejeniu i bez kompozytora rogi są proste. Windows 8 i 10: bez cienia systemu, bo
  jest prostokątny (`platform::set_frame`); na tych systemach niesprawdzone na maszynie.

### Kontrakt skórek (projekt)

- **Oznaczenie okna**: każde okno ma `<html data-hk-window="…">` (`list`, `chat`, `room`, `settings`, `archive`,
  `console`, `vcard`, `addons`, `install`, `popup`, `disco`, `search`, `blocked`, `cert`, `register`, `tasks`,
  `impexp`, `favorites`, `room-join`, `room-create`, `room-config`) – odpowiednik klasy okna, którą wzór dokładał do
  `<html>` kompozycji. Ustawia je `common.js` z jednej tabeli; dzisiejsze klasy `body` zostają jako aliasy do
  końca wersji 1 kontraktu.
- **Części i stany**: spis publicznych klas i identyfikatorów (np. `.contact`, `.group-head`, `.msg` z odmianami
  `.in`, `.out`, `.system`, `#toolbar`) oraz stanów jako klas albo atrybutów (`.selected`, `.active`, `.unread`,
  `[data-status="online|chat|away|xa|dnd|offline"]`). Punktem wyjścia są selektory skórki wbudowanej. Spis jest
  danymi w repo (`app/ui/skin-contract.json`: okno → części, stany, opis), z niego powstaje rozdział
  `docs/DODATKI.md` – jedno źródło dla programu, testów i autorów.
- **Wersja**: `skin.contract` w `addon.json` (brak = 1). Program obsługuje wersje od 1 do bieżącej; skórka
  z wyższą wersją – odmowa z komunikatem „wymaga nowszej wersji programu”. W obrębie wersji tylko dodajemy;
  zmiana nazwy albo usunięcie części = nowa wersja i alias starej nazwy w programie co najmniej przez jedno wydanie.
- **Pilnowanie**: test w `hejka-theme` – arkusz skórki wbudowanej używa tylko selektorów z kontraktu; test okna –
  każda część kontraktu istnieje w swoim oknie (zbierane przez `tools/screenshots.sh` z DOM, bo część elementów
  tworzy JS). Instalator nie odrzuca skórki z nieznanymi klasami (CSS i tak je pominie), ale pokazuje ostrzeżenie
  „skórka używa N części spoza kontraktu – może przestać działać po aktualizacji programu”.
- **Zmienne** stają się częścią kontraktu: pełna lista z opisem i wartością domyślną w tym samym spisie (dziś
  17 w użyciu, `DODATKI.md` wymienia 17 i „najważniejsze”).

### Funkcje kompozycji 3.0 w Hejce (projekt)

Kod AQQ-RS (MIT) przenosimy według zasad repo (nazwy bez AQQ, `Result`, walidacja, testy, nagłówek „na podstawie
AQQ-RS (`ścieżka`), MIT”). Nie przenosimy części powstałych z dekompilacji – w `aqq-theme/src/contacts.rs`
rysowanie listy ze znaczników (komentarze z adresami procedur); z tego pliku bierzemy tylko opcje i ich wartości
domyślne (ze zrzutu 27b).

- **Podgląd w Ustawienia → Skórki**: `skin.preview: { "list": "…png", "chat": "…png" }` (obrazki jak w arkuszu,
  do 1 MiB), przełącznik „Podgląd: lista / rozmowa”. Wzór działania – AQQ-RS `app/src/settings.rs` (pola
  `preview_list`/`preview_chat`) i `app/ui/settings.js` (`th-preview`, `th-preview-kind`). Skórka bez podglądu –
  podgląd rysowany na żywo: małe okno listy z przykładowymi kontaktami w ramce z arkuszem skórki.
- **Ikony**: `skin.icons` – mapa stałych nazw z kontraktu (stany: `online`, `chat`, `away`, `xa`, `dnd`,
  `offline`, `unknown`; potem przyciski paska rozmowy i pozycje menu) na obrazki z paczki. Program wstawia je jako
  zmienne `--hk-icon-<nazwa>: url(data:…)` (rdzeń, nie autor, tworzy `url(`), CSS okien rysuje ikonę, gdy zmienna
  jest ustawiona, a kropkę, gdy nie.
- **„Dostosuj wygląd”** (wzór `frmThemeOptions` 771×478; AQQ-RS `app/src/theme_options.rs`, `app/ui/
  theme_options.html`/`.js`): okno z zakładkami „Ogólne” i „Aktywna skórka” oraz przyciskiem „Dostosuj…” na
  stronie Skórki. „Ogólne” – opcje programu jako `settings.appearance` w `hejka-core` (struktura i walidacja jak
  `ThemeOptions::sanitized`): awatary i JID na liście (zawsze / tylko zaznaczonego, bez pustych – wartości
  domyślne z `ContactsOptions` AQQ-RS; działają, gdy będą awatary – etap 6), nagłówek konta, pasek stanu i przycisk
  listy zakładek okna rozmów, efekty wizualne, animacje (wyłączone także przy `prefers-reduced-motion`),
  kolorystyka. Program przekazuje opcje do okien jako atrybuty `<html data-hk-opt-…>`, więc skórka może na nie
  reagować.
- **Opcje skórki** (odpowiednik opcji deklarowanych przez kompozycję, bez skryptu): `skin.options` – do 32 pozycji
  `{ "id", "label", "type": "bool" | "choice", "choices", "default" }` (jak pola ustawień wtyczek,
  `hejka-theme::plugin`). Wartości w `settings.skin_options[<id skórki>]`, w oknie jako
  `<html data-hk-skin-<id>="on|off|wybór">`; arkusz skórki pisze np. `[data-hk-skin-tlo="rozjasnione"] #list {…}`.
  Zakładka „Aktywna skórka” rysuje je sama (tylko tekst). Identyfikatory i wartości – `[a-z0-9-]`, od litery, do 32
  znaków. Wdrożone 2026-12-08 (`hejka-theme::skin_options`): wybór 2–16 pozycji, `default` sprawdzany przy
  instalacji (brak – `false` / pierwsza pozycja). Zapis osobną komendą `skin_options_set` (sprawdza wartości
  z opisem włączonej skórki; `settings_update` pola `skin_options` nie przyjmuje), wartości innych skórek zostają
  (do 64 skórek). Wartość zapisana, której skórka nie zna, przy wysyłaniu do okien wraca do domyślnej. Przy
  wyglądzie systemowym zakładka pokazuje napis, że skórka nie ma ustawień. Przykład – „Linie” (tło okien płaskie
  / rozjaśnione u góry, wszystkie dymki po lewej); zrzuty 97b–97e.
- **Kolorystyka** (barwa 0–360, nasycenie i jasność −100–100, „Przywróć domyślne wartości”): rdzeń przelicza
  kolory zmiennych `--hk-*` i kolory zapisane wprost w arkuszu (`#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`/`rgba()`)
  funkcją `shift_color_rgb` z AQQ-RS (`crates/aqq-theme/src/skin.rs`; własny kod, odcienie szarości bez zmian, więc
  tekst i maski zostają). Obrazki PNG skórki przelicza się piksel po pikselu (jak `Rgba::shifted` w AQQ-RS),
  dekoderem `png` (decyzja użytkownika 2026-12-07; `hejka-theme::recolor`): paleta i 16 bitów rozwijane do
  8 bitów RGB/RGBA, piksele w pełni przezroczyste i obrazki szare bez zmian, animowane PNG bez zmian (koder
  zapisałby tylko pierwszą klatkę), limity 4096 px na bok, 4 Mpx i 24 MiB pamięci dekodera – sprawdzane
  z nagłówka, przed przydziałem bufora. GIF, JPEG, WebP i SVG zostają bez zmian (SVG można by przeliczać jak
  arkusz – kolory w tekście – jeśli skórki będą ich używać). Skórka może wyłączyć suwaki
  (`skin.recolor: false`, wzór – AQQ-RS `elements.rs` `disable_hue_controls`). Od 0.9.9 suwaki działają na
  żywo: okna przeliczają skórkę z wartościami suwaków (komenda `skin_colors_preview`, najwyżej co 150 ms) bez
  zapisu ustawień; OK/Zastosuj zapisuje, Anuluj i zamknięcie okna (`window_closed` „appearance”) wracają do
  zapisanej kolorystyki.
- **Styl okna głównego**: Normalny i Kompaktowy – menu Program / Kontakty / Pomoc pod jednym przyciskiem
  z ikoną stanu, z zakładkami u góry (AQQ-RS `app/ui/app.js` `showCompactMenu`, `syncCompactIcon`; tam w pasku
  tytułu, u nas w oknie, dopóki ramka jest systemowa). Na wąskich ekranach i Androidzie Kompaktowy może być
  domyślny. Hybrydowy (przyciski w pasku tytułu) – razem z własną ramką okna.
- **Własna ramka okna** (decyzja użytkownika 2026-12-07): okna bez ramki systemu, pasek tytułu z ikoną, tytułem
  i przyciskami według rodzaju okna (jak `BorderStyle` / `BorderIcons` w DFM), przeciąganie i strefy zmiany
  rozmiaru, przezroczystość i cień; rysuje program, skórka stylizuje części kontraktu (`skin.frame`). Wzór
  działania – AQQ-RS `app/ui/skin.js`, `app/src/skin.rs` (`skinned_frame`, `sync_shadow`). Bez ramki systemu
  nie wolno zostać z oknem nie do przesunięcia – błąd ramki = powrót do ramki systemu.
- **Wygląd systemowy** (decyzja użytkownika 2026-12-07; wzór – „Surowy wygląd systemowy” AQQ-RS): skórkowanie
  wyłączone – zostaje arkusz układu, barwy, czcionka i kontrolki systemu (`color-scheme`, kolory systemowe CSS,
  `forced-colors`), ramka systemu, ikony stanów z wbudowanego zestawu SVG. Na Windows przezroczystość Fluent
  (Mica, Acrylic, Mica Alt; Mica tylko Windows 11) – tylko przy wyglądzie systemowym, efekt niedostępny = okno
  bez przezroczystości.
- **Polecane zestawy**: `skin.suggests: { "emoticons": "<id>", "sounds": "<id>" }`. Gdy zestawy są zainstalowane,
  włączenie skórki pyta, czy włączyć też je – zastępuje „cały motyw jednym kliknięciem” z kompozycji wzoru bez
  łączenia paczek. Wdrożone 2026-12-08: pytanie tylko o zestawy zainstalowane, sprawne i jeszcze nie używane (emotikony –
  nie pierwsze na liście); „Tak” stawia emotikony na początku listy, dźwięki – jako zestaw. Na stronie Skórki
  zmiana trafia do szkicu (zapis z OK / Zastosuj), w instalatorze – od razu po instalacji ze „Używaj tej skórki”.
- **Ekran powitalny** (opcjonalnie): `skin.splash: { "image", "sound"?, "text": { "x", "y", "color", "size",
  "bold" } }` i opcja „Pokazuj ekran powitalny”. Wzór działania – AQQ-RS `app/src/theme_options.rs`
  (`SplashView`, `open_splash`, `splash_get`, `splash_close`; tam czytany z pliku INI kompozycji). Wdrożone
  2026-12-08: format JSON w `skin.splash` zamiast INI, bez dźwięku; okno bez ramki, na wierzchu, bez paska
  zadań, ukryte, dopóki obrazek się nie wczyta (rozmiar okna = obrazek, najwyżej 800×600 z zachowaniem
  proporcji, napis skalowany razem z nim); nie pokazuje się przy wyglądzie systemowym ani na telefonie.
- **Ramki obrazkowe** (dymki, przyciski, poświata): bez osobnego formatu – arkusz skórki ma `border-image`;
  przykład w skórce wzorcowej. Sposób zapisu poświaty dzielonej na 9 części – AQQ-RS `crates/aqq-theme/src/
  skin.rs` (`::before` z `border-image … fill`, `opacity` przy wskazaniu).

Każde nowe pole `addon.json` – walidacja w `hejka-theme` (nazwy, limity, pliki z paczki), test i opis
w `DODATKI.md` w tym samym commicie; skórka z błędnym polem nie jest instalowana.

### Podgląd, „Dostosuj wygląd”, menu kompaktowe i kolorystyka (wdrożone 2026-12-07)

- **Podgląd** (wzór: strona „Kompozycje” Ustawień AQQ 3.0 – „Rodzaj podglądu”; AQQ-RS `settings.js`
  `th-preview`): strona Ustawienia → Skórki ma listę z lewej i z prawej zrzut wybranej (nie zapisanej jeszcze)
  skórki 250×290 z przełącznikiem „Podgląd: lista / rozmowa” i przyciskiem „Dostosuj…”. Zrzuty to
  `skin.preview` (`list`, `chat` → PNG, JPEG albo WebP z paczki, do 1 MiB, rodzaj po sygnaturze pliku); przy
  instalacji sprawdzane, skórka na dysku – przy każdym odczycie (`Library::skin_preview`, komenda
  `skin_preview` sprawdza identyfikator i rodzaj). Do okien zrzuty nie trafiają (nie obciążają `skin_style`).
  Skórka wbudowana ma własne zrzuty okien Hejki (`docs/przyklady/standard-2-6-modern/podglad/`). Odstępstwo od
  projektu: skórka bez zrzutów – napis „Skórka nie ma podglądu.” (jak AQQ-RS), bez podglądu na żywo.
- **„Dostosuj wygląd”** (wzór `frmThemeOptions`): okno `appearance.html` – zakładki „Ogólne” (styl okna
  głównego) i „Aktywna skórka” (pola z `skin.options` albo napis, że skórka nie ma własnych ustawień),
  z prawej „Kolorystyka stylizacji okien” (Barwa, Nasycenie, Jasność z wartościami, „Przywróć domyślne
  wartości”), OK / Anuluj / Zastosuj (OK i Zastosuj czynne po zmianie). Zapis przez `settings_update`
  (`settings.appearance.main_style`, `.colors`, `.options`; odczyt tolerancyjny – nieznany styl = według
  platformy, liczby sprowadzane do zakresu, nie-liczby = 0, opcja nie-logiczna = domyślna), zmiana od razu we
  wszystkich oknach („skin-changed”). Opcje wzoru (2026-12-08): „Lista kontaktów” (awatary i JID – zawsze albo
  tylko zaznaczony, bez pustych awatarów, nagłówek z kontami, przycisk „Kontakty”), „Okno rozmowy” (pasek
  statusu, przycisk listy zakładek), „Efekty wizualne” (rozszerzone efekty – u nas cienie, podświetlanie
  kontrolek – wyróżnienie przycisków pasków pod kursorem, animacja okien – przejścia i animacje CSS); domyślne
  jak świeża instalacja wzoru (awatar i JID tylko przy zaznaczonym). Pola podrzędne nieczynne przy wyłączonej
  opcji nadrzędnej, jak we wzorze. JID pod nazwą tylko, gdy różni się od nazwy. Awatary działają od etapu 6.
- **Styl okna głównego**: Normalny / Kompaktowy; na komputerze domyślnie Normalny (`main_style: "auto"`), na
  telefonie zawsze Kompaktowy – górnego paska menu „Program Kontakty Pomoc” tam nie ma (prośba użytkownika
  2026-12-07; arkusz chowa go od pierwszego wyświetlenia, „Normalny” w „Dostosuj wygląd” niewidoczny). Kompaktowy chowa pasek menu, a na początku paska widoków pokazuje przycisk
  z ikoną stanu bieżącego konta (zmienia się razem ze stanem). Menu kompaktowe łączy „Program”, „Kontakty”
  i „Pomoc”: zakładki u góry (Standard) albo „Program” i podmenu „Kontakty” / „Pomoc” (ProStandard, AQQ7) –
  wybiera skórka (`skin.compact_menu`). Pozycje to te same listy co w pasku menu, przenoszone na czas otwarcia
  (jedno źródło, akcje i zaznaczenia bez kopii); Alt / F10 otwiera menu, Esc i systemowe Wstecz zamykają. Na
  telefonie menu na całą szerokość, zakładki pod palec, podmenu rozwijane w miejscu.
  Na komputerze menu kompaktowe nie ma pola przewijania – przycinało podmenu w wąskim oknie listy; podmenu bez
  miejsca z prawej idzie w lewo albo pod pozycję, a bez miejsca u dołu – wyżej (2026-12-13).
- **Kolorystyka**: `Recolor::style` w `hejka-theme` przelicza gotową skórkę przy wysyłaniu do okna: wartości
  zmiennych, wartości deklaracji arkusza (kawałki zakończone `{` – selektory i warunki `@` – bez zmian, bo `#abc`
  może być identyfikatorem), `#rgb[a]`, `#rrggbb[aa]`, `rgb()`/`rgba()` z liczbami (z `var()`/`calc()` – bez
  zmian), obrazki PNG `data:` w arkuszu i w szablonach (`src`); obrazek, który się nie przeliczy, zostaje.
  Skórka z `recolor: false` i wygląd systemowy – suwaki wyłączone z wyjaśnieniem.

### Ikony: zasób AQQ-RS i własny zestaw SVG (2026-12-07)

**Co ma AQQ-RS.** Kompozycja Standard „2.6-modern” (`../AQQ-RS/System/Shared/Themes/Standard/`): `Icons/` – 215 PNG
(209 × 16 px, 6 × 32 px) numerowanych jak we wzorze (`1_Online` … `200_BulletNone`, `Tool_*`, `GGNet_*`),
`Icons/HD/` – 61 większych (stany i protokoły), `Icons/Other/` – 11 (serwisy społecznościowe), `Icons/Perks/` – 8
(odznaki rankingu), `Graphics/` – 93 grafiki 32–64 px (pulpit i banery ustawień, logo, urządzenia, serwisy), części
listy (`Contacts/grouptable`, `usertable`, `statusbar`, `toolbar`, `mainmenu`) – 24, przycisk menu kompaktowego
(`Skin/CM/win7`, `win8`) – 8, emotki (`Smileys/Gadu` 153, `Mini` 41). Pozostałe kompozycje: AQQ7 – 340 plików
graficznych, Sweet Dreams – 128, Black Magic – 125, ProStandard – 39. Wszystko to grafiki AQQ bez licencji
(decyzja 2026-12-07) – do Hejki nie trafiają; służą tylko jako wzór znaczenia i miejsca ikony.

Jedyne własne ikony AQQ-RS (MIT) to wektory 16×16 w `crates/aqq-theme/src/system.rs` (`icon_svg`, wygląd
systemowy `__system`): 30 kształtów dla ok. 48 nazw – 7 stanów i połączony / rozłączony, dodaj, usuń, szukaj,
ustawienia, osoba, dymek, informacja, telefon, głośnik wł. / wył., kłódka, ostrzeżenie, emotka, historia, pinezka,
wyślij plik, wyślij obrazek, mikrofon, pauza, kopiuj, mów, wstecz i zapasowy kwadrat. Proste i płaskie, ale kolory
wpisane na stałe, a jeden kształt służy kilku znaczeniom (usuń = gumka, „Nie przeszkadzać” = zablokuj = zamknij).
Nadają się na punkt wyjścia (przeniesienie z dopiskiem „na podstawie AQQ-RS, MIT”), nie na gotowy zestaw.

**Ikony wzoru według znaczenia i potrzeb Hejki** (liczby – ile rysujemy):

| Grupa | Wzór (nazwy z `Icons/`) | Hejka |
|---|---|---|
| Stany | `1_Online`, `7_FreeForChat`, `3_Away`, `4_XA`, `5_DND`, `2_Offline`, `34_Connected`, `35_Disconnected` | 8: `online`, `chat`, `away`, `xa`, `dnd`, `offline`, `unknown`, `connecting`; `6_Invisible` ✖ jak stan |
| Stan pisania (XEP-0085) | `25_Active`, `26_Composing`, `27_Paused`, `24_InActive`, `23_Gone` | 5 – pasek stanu rozmowy (dziś tekst) |
| Pasek rozmowy | `9_Smileys`, `10_Eraser`, `30_History`, `14_Add`, `79_MultiChat`, `112_TabManager` | 6; `59_SendFile`, `38_SendImage` – z etapem 6; `105_VOIP`, `197_Speak` – etap 10 |
| Menu i okna | `17_VCard`, `12_Settings`, `43_Console`, `77_Service`, `20_Transport`, `44_Logout`, `22_Close`, `8_Message`, `125_Star`, `16_Search`, `18_Block`, `19_Refresh`, `45_Pencil`, `11_Copy`, `15_Delete`, `98_Up`/`99_Down`, `60_Open`, `39_Save`, `167_Help`, `21_About`, `67_SettingsPlugins`, `124_PrivacyList` | ok. 25 |
| Komunikaty | `56_Information`, `85_Exclamation`, `104_Attention`, `84_Wait`, `73_Secure`/`41_LockOn`, `126_Tick` | 6 – okna dialogowe, certyfikat, zadania |
| Ramka i menu | `22_Close`, `55_CloseBorder`, `110`/`111`/`168_Bullet*`, `Skin/CM/*` | ok. 6 – z punktem „Własna ramka” (min, max, przywróć, zamknij, strzałka podmenu, przycisk menu) |
| Widoki | `Tool_2_Contacts`, `Tool_4_MultiChat` | ✅ już własne (`app/ui/icons/view-*.svg`, 32 px); `Tool_0_SMS`, `Tool_1_Wapster`, `Tool_3_XSearch`, `Tool_5_News` ✖ (martwe usługi) |
| Pulpit Ustawień | `64`–`71_Settings*`, `Graphics/Settings_*` | ok. 10 kategorii w 32 px – z punktem „Standard 2.6-modern bliżej AQQ 3.0”; banery ✖ |
| Protokoły | `0_Jabber`, `81_GG`/`GGNet_*`, `80_ICQ`, `82_AIM`, `83_MSN`, `87`–`93_Tlen*`, `134`–`187` (GTalk, FB, NK, Skype, WL), `HD_*` | znaki towarowe i martwe sieci – bez logo: znak XMPP własny, transport = ogólna „bramka” z literą sieci; GG – własny symbol w etapie 9 |
| Pomijane ✖ | `Perks/*`, `100_Rank`, `Other/*`, `129`–`133` (serwisy), `159_Youtube`, `127_USB`, `72_Updates`, `107_UAC`, logo AQQ, `Graphics/Device*` | usługi i serwisy AQQ, których nie ma (§ „Pomijane” PLAN) |

Razem ok. 65 ikon 16 px i 10 w 32 px.

**Własny zestaw SVG – projekt.**

- **Wykonalność**: ikony 16 px to kilka prostych kształtów (koło, kreska, prostokąt z zaokrągleniem), rysowane
  ręcznie w kodzie SVG jak `view-*.svg`; 65 ikon to praca mechaniczna według tej tabeli – nadaje się na zlecenie
  dla Gemini (`app/ui/`), z przeglądem na zrzucie. **Decyzja użytkownika 2026-12-07**: akcje i pulpit Ustawień
  z gotowego zestawu **Phosphor Duotone** (MIT – zgodna z GPL-3.0; w repo tylko użyte pliki, licencja i źródło),
  stany – własne, na wzór ikon stanów kompozycji Standard AQQ 3.0 (wzór kształtu i koloru, rysunek własny).
  Phosphor jest jednobarwny (`currentColor`; Duotone – druga warstwa o 20% krycia), więc jako maska bierze kolor
  ze skórki i działa z kolorystyką i `forced-colors`. Porównane i odrzucone: Papirus (GPL-3.0, ale kolory na
  stałe), Remix Icon (własna licencja od 2026, status niejasny), kolorowe Fluent (wycofywane), Tabler / Lucide
  (płaskie liniowe).
- **Zmiana 2026-12-26 (od 0.9.34)**: akcje i pasek widoków z kolorowego zestawu **Flat Color Icons** (MIT) i rysunków
  własnych w tym stylu – bliżej kolorowych ikon AQQ Standard. Porównane na planszy: Oxygen (LGPL), Tango (domena
  publiczna), Papirus (GPL), Fluent Color (MIT); wybrał użytkownik. Koszt: ikony nie biorą już barwy ze skórki; Phosphor
  został tylko jako jednobarwne znaki na kolorowym tle (`icons/glyph/`).
- **Miejsce**: `app/ui/icons/<nazwa>.svg` (jedna ikona – jeden plik, nazwy z kontraktu skórek), wbudowane
  w program. Rdzeń ustawia z nich domyślne `--hk-icon-*`; skórka ma własny zestaw (`skin.icon_set` – katalog
  `<nazwa>.svg|png`, jak katalog `Icons/` kompozycji AQQ) i nadpisuje pojedyncze nazwy (`skin.icons`), a czego nie
  ma – dostaje z zestawu skórki domyślnej (wbudowanego), jak AQQ z kompozycji domyślnej. Ten sam zestaw obsługuje
  wygląd systemowy. Obrazki z `data-hk-icon` (pasek widoków) dostają adres z tego samego spisu.
- **Ikony spoza spisu** (etap 5c, od 0.9.22): podkatalog zestawu z identyfikatorem dodatku podmienia jego ikony
  (`app/src/skin_icons.rs`, zanim adresy trafią do okien), `app.png` i `tray.png` – ikonę okien i zasobnika
  (komputer). GIF sprawdza `hejka-theme` (biblioteka `gif`: rozmiar, liczba klatek, każda klatka daje się
  odczytać) i zapamiętuje pierwszą klatkę jako PNG – okna pokazują ją, gdy animacje są wyłączone w opcjach
  wyglądu albo w systemie (`Hejka.iconUrl`). Po zmianie skórki zdarzenie `addon-icons-changed` odświeża kropki
  stanów sieci, znaczki i polecenia wtyczek – tylko gdy te ikony naprawdę się zmieniły.
- **Styl**: siatka `viewBox="0 0 16 16"`, linia 1,5 px z zaokrąglonymi końcami, kształty wyrównane do pół
  piksela; ostre przy 1× i 2×. Ikony akcji jednobarwne w `currentColor` (wstawiane jako `mask-image`, kolor
  z `--hk-*` skórki) – działają na jasnych i ciemnych skórkach, z kolorystyką i w `forced-colors`. Stany –
  kolorowe, a znaczenie niesie też kształt (dla osób nierozróżniających barw): dostępny – pełne koło, „Wolny” –
  koło z punktem, „Oddalony” – zegar, „Nieobecny” – kreska, „Nie przeszkadzać” – minus na czerwonym, rozłączony –
  szare koło, nieznany – znak zapytania. Kolorystyka skórki stanów nie zmienia. Wersje 32 px rysowane osobno
  (więcej szczegółu, styl `view-*.svg`).
- **Bezpieczeństwo**: zestaw wbudowany jest nasz. Ikony skórek to dane obce: na start `skin.icons` przyjmuje PNG
  (jak dziś obrazki skórki); SVG – później, po walidacji w `hejka-theme` (do 16 KiB, korzeń `<svg>`, bez
  `<script>`, `<foreignObject>`, atrybutów `on*` i odnośników poza plik). SVG jako obrazek (`url()` w CSS) i tak
  nie wykonuje skryptów ani nie pobiera zasobów, ale walidacja nie polega na silniku okna.
- **Test**: każda nazwa z kontraktu ma plik; każdy plik to poprawny SVG z `viewBox="0 0 16 16"` (32 px – osobna
  lista), do 4 KiB, bez elementów zabronionych; strona „wszystkie ikony” w `tools/screenshots.sh` (1× i 2×, jasna
  i ciemna skórka) do oceny przed commitem.
- **Licencja**: grafika własna, GPL-3.0 jak repo, komentarz w pliku jak w `view-*.svg`; kształty przejęte
  z `system.rs` AQQ-RS – z dopiskiem „na podstawie AQQ-RS (`crates/aqq-theme/src/system.rs`), MIT”.

**Wdrożenie (2026-12-08).** Zgodnie z projektem, z ustaleniami przy kodzie:

- **Rysowanie**: jedna reguła na nazwę, tworzona w `common.js` z odpowiedzi `skin_style` – element z atrybutem
  `data-icon` ma ikonę w `::before` (bez dodatkowych znaczników w HTML, menu i przyciski dostają ją jednym
  atrybutem). Akcje wbudowane to maska (`mask-image`) z tłem `currentColor` – kolor z tekstu skórki, także przy
  kolorystyce i wyglądzie systemowym; stany i ikony skórki – obrazek. Arkusz ikon leży przed arkuszem skórki, więc
  skórka może zmienić rozmiar albo miejsce ikony.
- **Stany**: kula w kolorze stanu ze znaczkiem jak we wzorze (Połączony – żółta, Wolny – zielona z dymkiem,
  Oddalony – chmurka, Nieobecny – chmurka i zegar, Nie przeszkadzać – czerwona z minusem, Rozłączony – szara,
  nieznany – znak zapytania, łączenie – zielony pierścień); znak firmowy ze środka kul wzoru pominięty. Kropka
  stanu ma teraz 16 px (ikona), bez ikon – dawna kropka w kolorze.
- **Menu**: kolumna ikon z lewej, pozycje bez ikony wyrównane do tekstu (jak menu AQQ), skrót klawiszowy
  i strzałka podmenu dosunięte do prawej. Menu podręczne (kontakt, grupa, konto, uczestnik, pokój, wlepki, pole
  wpisywania) – ta sama kolumna; ikony przy najczęstszych poleceniach (Wiadomość, Archiwum, Wizytówka, Zmień
  nazwę, Kopiuj, Zablokuj, Usuń…), pozycja zaznaczana ma tam „✓” zamiast ikony (2026-12-08).
- **Pulpit Ustawień**: duża ikona kategorii w lewej kolumnie (jak pulpit AQQ 3.0); trzy kategorie Hejki zamiast
  dziesięciu stron wzoru.
- **Ikony skórek SVG** – od razu z PNG, bo walidacja (`icons::check_svg`) powstała dla zestawu wbudowanego.

## Wtyczki (wzór: host wtyczek, menedżer, `frmInstallAddon`, `frmFix`)

Opisy sieci wtyczek protokołowych program pamięta do zmiany zestawu wtyczek (instalacja, aktualizacja, usunięcie,
włączenie, uprawnienia). `addon.json` podmieniony ręcznie w katalogu danych widać w nazwach sieci po ponownym
uruchomieniu; połączenie konta zawsze wczytuje i sprawdza wtyczkę z dysku. Wyniku z wtyczką, której nie dało się
wczytać, program nie zapamiętuje.

Wzór (ANALIZA AQQ-RS, „Wtyczki: zachowanie hosta”) ładował biblioteki DLL z dostępem do całego programu: zaczepy
na powiadomienia (`HookEvent`), ok. 270 usług wołanych po nazwie (`CallService`), pozycje menu i przyciski paska
tworzone przez wtyczkę, okno „Wykryto problem” po nieudanym starcie. Hejka bierze z tego zakres (zdarzenia,
usługi-akcje, polecenia w menu i na pasku, menedżer, instalacja z paczki, tryb awaryjny), nie model: decyzja
użytkownika 2026-12-07 – wtyczki JS w Web Workerze teraz, WASM później. SDK dla autorów – osobne repozytorium `Hejka-IM-SDK` (`docs/WTYCZKI.md`, przykłady w `examples/`; od 2026-12-17).

- **Wykonanie.** Każda wtyczka to osobny Worker okna listy (okno istnieje przez cały czas, na Androidzie też),
  tworzony z adresu `blob:` – skrypt hosta (obiekt `hejka`) i skrypt wtyczki w jednym blobie. CSP okien dostało
  `worker-src blob:` (bez niego dla Workerów obowiązuje `script-src 'self'`, które wyklucza blob:). Worker z blob: **dziedziczy CSP okna**, więc
  w wtyczce obowiązuje `default-src 'self'; script-src 'self'` – bez `eval`, bez sieci i bez skryptów
  z zewnątrz. Skrypt hosta dodatkowo usuwa przed kodem wtyczki `fetch`, `XMLHttpRequest`, `WebSocket`,
  `EventSource`, `importScripts`, `Worker`, `BroadcastChannel`, `indexedDB`, `caches`, `navigator` i inne
  (także z prototypów) – to druga warstwa, pierwszą jest CSP.
- **Sprawdzenie izolacji (WebKitGTK, 2026-12-07, Linux/Xvfb).** Wtyczka próbna (poza repo) z serwerem HTTP na
  127.0.0.1; dwa przebiegi: z usuwaniem globali i – żeby sprawdzić samo CSP – bez niego. Bez usuwania globali:
  `fetch`, `XMLHttpRequest`, `importScripts`, `import()` (adres http i blob:) – odrzucone, `WebSocket`
  i `EventSource` – `SecurityError`; serwer nie dostał ani jednego zapytania (także od Workera zagnieżdżonego,
  który dziedziczy to samo CSP); `eval` i `new Function` – `EvalError` z CSP. Worker nie ma `window`,
  `document`, `__TAURI_INTERNALS__` ani `webkit.messageHandlers` (most `postMessage`). **Dostępny pozostaje
  adres IPC** `ipc://localhost` (CSP okna musi go dopuszczać, bo okno wywołuje nim komendy): zapytanie bez
  nagłówka `Tauri-Invoke-Key` – odpowiedź 500 „missing Tauri-Invoke-Key header”, ze zgadniętym kluczem – Tauri
  odrzuca je („__TAURI_INVOKE_KEY__ expected … but received …”) i komenda się nie wykonuje. Klucz jest losowy przy
  każdym uruchomieniu i siedzi w domknięciu skryptu startowego okna, do którego Worker nie ma dostępu.
  `fetch` na własne pliki programu (`tauri://localhost/…`) działa – to tylko odczyt plików interfejsu. Z usuwaniem
  globali wszystkie te drogi są `undefined`, a `import()` (którego usunąć się nie da) blokuje CSP. Test okna
  (`tools/screenshots.sh`) powtarza próbę sieci przy każdym przebiegu.
- **Sprawdzenie izolacji (Android, Chromium WebView, 2026-12-08, telefon Xiaomi arm64, Android 15).** Kopia
  debug obok wydania, próby przez DevTools WebView, serwer HTTP przekierowany na telefon (`adb reverse`).
  Wtyczka (z usuwaniem globali): wszystkie drogi z listy wyżej `undefined`, `eval` / `new Function` – `EvalError`,
  `import()` z http, blob: i `http://ipc.localhost` – odrzucone. Worker z blob: bez usuwania globali (samo CSP):
  `fetch`, `XMLHttpRequest`, `WebSocket`, `importScripts`, `import()`, Worker zagnieżdżony – odrzucone; serwer
  nie dostał żadnego zapytania. Jak na komputerze **dostępny pozostaje adres IPC** (`http://ipc.localhost`):
  bez klucza – 500 „missing Tauri-Invoke-Key header”, z nagłówkami Tauri zapytanie nie przechodzi sprawdzenia
  wstępnego CORS. Ściślej niż na komputerze: `fetch` na własne pliki programu też odrzucony.
- **CSP bez adresu IPC (od 0.9.29).** Sprawdzenia wyżej opisują stan sprzed tej zmiany. CSP okien nie dopuszcza już
  `ipc:` ani `http://ipc.localhost`, więc Tauri używa mostu `postMessage`, niedostępnego w Workerze – IPC jest
  zamknięte już na poziomie CSP. Most nie przenosi surowych bajtów, więc okno wysyła pliki (paczki dodatków, import
  kontaktów i inne) jako base64 na każdym systemie (`Hejka.fileBody`). Koszt: pełna lista 3674 kontaktów
  (908 kB) wczytuje się w 118 ms zamiast 78 ms (Linux, wersja debug); małe polecenia bez zmian.
- **Granica danych.** Wiadomości od wtyczki są obce: okno sprawdza wersję API (`api` 1 albo 2), rozmiar (do 64 KiB)
  i częstotliwość (ponad 50 na sekundę – zatrzymanie i wyłączenie, „zalew wiadomości”); akcje przekazuje do rdzenia
  (`plugin_action`), który sprawdza wersję, rozmiar (16 KiB), częstotliwość (20 naraz, 5 na sekundę), nazwę,
  argumenty i **uprawnienie** i dopiero wtedy wykonuje. Zdarzenia z treścią rdzeń wysyła tylko wtyczkom
  z uprawnieniem. Wiadomość wysłana przez wtyczkę trafia do okna rozmów i archiwum jak wysłana z okna (użytkownik
  widzi, co wtyczka napisała); w pokojach wtyczka pisać nie może. Dymek wtyczki ma w tytule jej nazwę.
- **Kontrola zawieszenia.** Ping co 3 s; pierwsza odpowiedź (= skrypt się wykonał) najpóźniej po 10 s, później
  brak odpowiedzi przez 8 s – `terminate()`, wtyczka wyłączona na stałe z komunikatem („Wtyczka „…” przestała
  odpowiadać i została wyłączona.”), powód widać w menedżerze. Pętla bez końca w Workerze nie blokuje okna ani
  innych wtyczek. Wyjątek w obsłudze zdarzenia – stan „błąd” z komunikatem, wtyczka działa dalej.
- **Tryb awaryjny (wzór `frmFix`, 506×385).** Wzór pokazywał „Wykryto problem”, gdy poprzedni start zawiesił się
  na wczytywaniu wtyczki, z trzema rozwiązaniami (wyłącz [zalecane] / usuń / pozostaw) i „Wyłącz AQQ”. W Hejce
  Worker nie zawiesza programu, więc sygnałem jest znacznik `plugins-start.json`: wtyczki uruchamiane, które
  jeszcze nie odpowiedziały. Gdy przy starcie znacznik zostaje (program przerwany albo padł proces WebView, np. od
  wtyczki zużywającej pamięć), wtyczki nie są uruchamiane, a okno listy pokazuje warstwę „Wykryto problem” z nazwą
  podejrzanych wtyczek i tymi samymi trzema rozwiązaniami oraz „Zakończ program”. `hejka-im --bez-wtyczek` – start
  bez wtyczek bez pytania (komunikat; menedżer pokazuje tryb awaryjny).
- **Okna.** Menedżer wtyczek to zakładka „Wtyczki” strony Ustawienia → Dodatki (Program → „Dodatki…”; do
  2026-12-24 zakładka osobnego okna „Dodatki”, do 2026-12-07 także
  podmenu Program → Wtyczki → „Menedżer wtyczek…” – usunięte jako powtórzenie „Dodatków”, wzór AQQ 3.0 ma w menu
  Program jedną pozycję „Dodatki dla AQQ”):
  lista ze stanem (działa, wyłączona, błąd, błąd przy starcie, zawieszona), na stronie wtyczki (od 0.8.5 w kartach) nagłówek
  z przełącznikiem „Włączona”, karta „Stan” (stan wtyczki, ostatni komunikat `log`, u wtyczki sieci stan każdego
  połączonego konta z akcji `info` – np. GG Premium), „Ustawienia” (pola w grupach `group` z opisami `help`,
  przełączniki zamiast pól wyboru, zapis od razu – bez „Zapisz ustawienia”), „Działania” (przyciski poleceń
  z miejscem `settings`, w grupach; nieaktywne, gdy wtyczka nie działa; na telefonie błąd działania jako
  snackbar), „Źródła powiadomień” i zwinięte
  „Szczegóły i uprawnienia” (autor, licencja, opis, uprawnienia z polami do odebrania, serwery, polecenia
  w innych oknach) – rysuje je program, tylko tekst. Menu ikony sieci z wtyczki ma „Ustawienia sieci …”
  (strona wtyczki). Odstępstwo od wzoru: wtyczka GG AQQ ma działania konta i listy w menu programu i ikony –
  Hejka trzyma je na stronie dodatku (zlecenie użytkownika 2026-12-12), w menu zostaje losowanie rozmówcy. Na liście wtyczek przełącznik w wierszu; usuwanie na dole strony wtyczki. Instalator
  pokazuje uprawnienia („instalacja oznacza zgodę”) i „Włącz wtyczkę po instalacji”; nowa wersja wtyczki sieci
  łączy jej połączone konta od nowa (sesja działa na module wczytanym przy łączeniu). Polecenia: menu Program
  wprost (nad „Dodatki…”, jak pozycje wtyczek w AQQ), koniec menu kontaktu, przyciski na końcu paska okna rozmów.
- **Stan.** `plugins.json`: włączona, zatwierdzone uprawnienia, wartości ustawień, dane wtyczki (`storage`,
  do 256 kluczy i 64 KiB), powód wyłączenia; zapis atomowy, uszkodzony plik odkładany na bok. Usunięcie wtyczki
  usuwa jej zapis. Nowa wersja paczki zatwierdza uprawnienia z instalatora od nowa.
- **API 2 (2026-12-09; wzór – SDK wzoru, `PluginAPI.pas` w AQQ-RS).** Rozbudowa zakresu bez zmiany modelu:
  program obsługuje wtyczki API 1 i 2 (API 2 tylko dodaje), uprawnienia nowej wersji może zadeklarować tylko opis
  z `"api": 2`, wtyczki protokołowe zostają przy API 1. Odpowiedniki usług wzoru:
  lista i wizytówki kontaktów (`RequestList`/`ReplyList`, `GetVCard` → `contacts-list`, `contact-get`,
  `contact-vcard`), dodawanie, usuwanie i blokowanie (`Add`/`Delete`/`Add/Ban` → `contact-add`, `contact-remove`,
  `contact-block`, uprawnienie `contacts.write`), zaznaczony kontakt (`Buddy/Selected` → `contact-selected`),
  pokoje (`rooms.read`: `room-message-in`/`-out`, `room-presence`), pisanie (`MsgComposing` → `typing`), karty
  (`Buddy/*Tab*`, `Function/Tab*` → `tab-opened`/`-closed`/`-activated`, `tabs-list`, `tab-open`/`-close`/`-focus`;
  osobne `chat-opened` z planu pokrywa `tab-opened` – karta okna rozmów to otwarta rozmowa), stan jednego konta
  i stan kierowany (`SetShowAndStatus` z kontem i adresem → `set-status` z `account`/`to`; w `hejka-xmpp` nowe
  polecenie `DirectedPresence`), stan połączenia (`Connection/State` → `account-disconnected`), zmiana pozycji
  menu (`EditPopUpMenuItem` → `command-update`: napis i ukrycie, tylko własnych poleceń z opisu), wiersz
  podpowiedzi (`ToolTip/AddItem` → `contact-tooltip`, tylko tekst z nazwą wtyczki), dźwięk (`Plugin/PlaySound` →
  `play-sound`: tylko dźwięki zdarzeń programu z zestawu użytkownika, nie pliki wtyczki), wersja i język programu
  (`GetLangCode` → `start.app`), pobieranie i wysyłanie (`URLGet` → `http-get`, `URLPost` → `http-post`).
- **Klient HTTP wtyczki.** Wzór pozwalał wtyczce pobrać dowolny adres; tu – tylko `https` do hostów z listy
  `plugin.http` w opisie (pokazywanej w instalatorze i menedżerze), przez klienta rdzenia (`hejka-xmpp::http`:
  pośrednik z ustawień, weryfikacja certyfikatu, adresy lokalne zablokowane) z wyłączonymi przekierowaniami – host
  sprawdzony przed pobraniem nie zmienia się po drodze. Odpowiedź do 256 KiB jako tekst. `URLPost` → `http-post`
  (decyzja użytkownika 2026-12-09: pod tym samym uprawnieniem `http`, więc zgoda na listę hostów to zgoda na
  pobieranie i wysyłanie – tak opisuje ją instalator): treść tekstem do 12 KiB, typ treści tylko `typ/podtyp`
  z opcjonalnym `charset` (nie da się nim dopisać nagłówka), te same hosty i zasady; przekierowanie odpowiedzi to
  błąd (treść nie idzie pod inny adres).
  Od 0.9.28 także `http-request` (API 3, bez wzoru w AQQ; decyzja użytkownika 2026-12-25: to samo uprawnienie `http`):
  metody `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, nagłówki z listy wspólnej z wtyczkami sieci i odpowiedź z każdym
  kodem – usługi takie jak Gofile wymagają `DELETE` i tokenu w nagłówku, a powód odmowy podają w treści 4xx.
- **Granice API 2.** Wizytówka: odpowiedź serwera albo błąd po 15 s, najwyżej 64 zapytania naraz. Dopiski
  w podpowiedziach i zmiany poleceń żyją tylko z uruchomioną wtyczką (start, wyłączenie, usunięcie – czyszczone),
  do 1000 dopisków na wtyczkę po 200 znaków. `tab-open` nie otwiera pokoju (wejście do pokoju to osobna decyzja
  użytkownika) ani rozmowy prywatnej w pokoju; `tab-close` w pokoju = wyjście z pokoju, jak w oknie. Stan
  kierowany i blokowanie – tylko konta Jabber. `contact-selected` z okna listy z opóźnieniem 300 ms (strzałki nie
  zalewają wtyczek), `tab-activated` tylko dla karty, która jest w rdzeniu.
- **Filtry wiadomości (2026-12-09; wzór `PreSendMsg`, `AddLine`).** We wzorze wtyczka dostawała wiadomość
  synchronicznie w wątku programu. Tu wtyczka działa w Workerze, więc rdzeń czeka asynchronicznie: zgłasza
  zapytanie oknu listy (`plugin-filter`), Worker woła filtry i odsyła wynik (`plugin_filter_reply`), na każdą
  wtyczkę najwyżej 0,5 s. Decyzje: spóźnienie = „bez zmian” (wiadomość nie ginie i nie czeka bez końca); trzy
  spóźnienia z rzędu wyłączają filtry wtyczki do jej ponownego uruchomienia; wynik sprawdzany jak tekst z okna
  (pusty albo za długi – bez zmian); zatrzymać można tylko wysłanie (okno zostawia tekst w polu i pokazuje, która
  wtyczka zatrzymała), wyświetlanie – tylko zmienić. Filtr przed wyświetleniem działa w pętli zdarzeń konta po
  zapisie do archiwum – kolejność wiadomości zostaje, archiwum ma oryginał (jak we wzorze `AddLine` zmieniał
  wiersz okna, nie archiwum). Bez zgłoszonych filtrów nic nie czeka. Okno rozmów nie wysyła drugi raz, gdy
  Enter przyjdzie w trakcie filtrowania.
- **Pominięte w API 2.** Surowe strofy (`SendXML`, `Interpret/XML`, `SendHook`) – do zaprojektowania z listą
  dozwolonych zapytań w `hejka-xmpp`.
- **API 2 wtyczek protokołowych (WASM, 2026-12-09).** Ten sam model co dla JS: wersja z opisu, moduł dostaje
  wiadomości w swojej wersji, API 1 bez zmian. Zdarzenia z okien programu idą do sesji konta jako polecenia
  połączenia (`hejka-xmpp::Command` – te same co dla XMPP, więc lista, menu kontaktu, prośby o dodanie
  i blokowanie nie mają osobnego kodu dla innych sieci); polecenia i ustawienia wtyczki – `Command::Plugin`
  (sesja przepuszcza tylko `command` i `settings`). Akcje wtyczki zamieniają się w zdarzenia połączenia
  (`RosterChanged`, `AuthorizationRequest`, `MessageSent`, `Message` z czasem, `Avatar`, `Blocklist`).
  Powiadomienia i dane wtyczki potrzebują programu – sesja woła je przez `PluginHost` (program sprawdza
  uprawnienia i limity jak dla JS); `http-get` robi sama sesja klientem rdzenia (tylko `https://` do hostów
  `plugin.http`, bez przekierowań i adresów lokalnych, do 1 MiB, 4 naraz; odpowiedź w base64, bo awatary to bajty).
  Odpowiedzi programu (`storage`) trafiają do kolejki i do modułu po obsłudze bieżących akcji – bez wywołań
  zagnieżdżonych w module. Czas wiadomości zaległej – tylko z zakresu od 2000 r. do „teraz + 5 min”.
  „Niewidoczny” (wzór: stan GG) – nowy stan własny `Availability::Invisible`, dostępny tylko w menu konta sieci
  z `protocol.invisible`; menu stanów wszystkich kont go nie ma, a konto Jabber odrzuca go komunikatem (bez list
  prywatności XMPP nie ma stanu niewidocznego – wysłanie zwykłej obecności zdradziłoby użytkownika).
  Katalog sieci (`protocol.directory`): okno „Wyszukiwanie kontaktów” zna tylko usługi XMPP, więc sesja wtyczki
  odpowiada na zapytania przeglądarki usług dla adresu domeny sieci jedną usługą wyszukiwania, formularzem rdzenia
  (stałe pola – wtyczka nie dostarcza formularza, więc nie wstrzyknie do okna niczego poza wynikami) i tabelą
  wyników; okno nie ma osobnego kodu dla innych sieci. Wersje awatarów: sieć bez skrótów obrazków (GG) podaje
  wersję, a sesja zamienia ją na klucz pamięci awatarów (SHA-1 z adresu i wersji) – pamięć awatarów programu
  rozpoznaje obrazek po kluczu jak po skrócie, więc nie trzeba osobnego spisu wersji ani danych wtyczki (te mają
  limit 64 KiB). Zwykłe HTTP – tylko z hostów `plain` wtyczki protokołowej, port 80, bez adresów lokalnych.
- **API dla dodatków GG i Discord („od 0.9.8”, 2026-12-17).** Wspólne braki obu sieci, ponad wzór:
  formatowanie (funkcja `formatting` – zakresy stylów w znakach, `hejka_core::format`; pole pisania zna tylko
  znaczniki `** _ __ ~~ {#rrggbb}…{/}`, które program zamienia na zakresy, bo edytor z formatowaniem to osobny
  komponent okna dla każdej platformy; archiwum trzyma sam tekst, żeby nie zmieniać jego formatu; od 0.9.24 także kod, spoiler, odnośnik z napisem i akapity –
  rozpoznawane po `host.styles`, a nie po numerze wersji, bo stary program nieznane pola zakresu pomija po cichu
  i wtyczka musi wtedy sama zamienić je na tekst), `silent`
  w konferencjach, miejsce poleceń `participant`, pola obrazka okna, konferencje tylko do odczytu, podpowiedzi
  w polu pisania (`protocol.suggest`, odpowiedź tylko na ostatnią prośbę – stara przychodząca po nowej literze nie
  podmienia listy) i widoki wtyczki (`view-open`). Widoki są deklaratywne jak `dialog`: program składa okno
  z bloków sprawdzonych w rdzeniu i przyjmuje z okna tylko przyciski i elementy z treści otwartego widoku – HTML
  wtyczki w ramce `sandbox` odrzucony, bo izolacji od IPC Tauri nie da się zapewnić tak samo na WebKitGTK,
  WebView2 i Android WebView. Captcha w oknie programu – odrzucona (klucz hCaptcha przypisany do domeny sieci;
  działałaby tylko obca strona w WebView programu). Szczegóły i testy – `docs/plan/09-gadu-gadu.md`.

### SDK wzoru a API Hejki – zestawienie braków (2026-12-10)

Źródło: lista 277 usług `AQQ/…` z `AQQ.exe` 3.0.2.82 (`target/analysis/aqq3/svc.txt`; 2.6 – 269, nowe w 3.0:
`GetDefLangCode`, `LangCodeChanged`, `SocialSend`, `ColorChangeV2`, `ColorGetBrightness`, `TrayIcon*`) i ich opisy
z `PluginAPI.pas` (AQQ-RS `sdk/PluginAPI/`, UTF-16). Usługi pogrupowane według tego, co dają wtyczce; zadania –
`docs/plan/08-sdk-api3.md` i `docs/plan/09-api3-protokoly.md`.

**Pokryte przez API 1–2** (odpowiedniki – wyżej, „API 2”): lista, wizytówki, dodawanie, usuwanie, blokowanie
(`RequestList`, `ReplyList*`, `FillSimpleInfo`, `RequestBuddy`, `Get/SimpleInfo`, `GetVCard`, `Create`, `Delete`,
`Add/Ban`, `Remove/Ban`, `Contacts/Add`, `Buddy/Selected`), wiadomości i pisanie (`RecvMsg`, `SendMsg`,
`PreSendMsg`, `AddLine`, `MsgComposing`), pokoje (`Chat/Presence`), karty (`Buddy/ActiveTab`, `CloseTab`,
`FetchAllTabs`, `PrimaryTab`, `ConferenceTab`, `ExecuteMsg`, `ExecuteMsg/NoPriority`, `Msgwindow`), stany
(`SetShowAndStatus`, `StateChange`, `Connection/State`), menu i paski (`CreatePopUpMenuItem`, `EditPopUpMenuItem`,
`DestroyPopUpMenuItem`, `Toolbar/…/CreateButton` – deklaratywne `commands` i `command-update`), podpowiedź
(`ToolTip/AddItem`), dźwięk (`Plugin/PlaySound`), HTTP (`URLGet`, `URLPost`, `URLEx`), wersja i język (`AppVer`,
`GetLangCode`, `GetDefLangCode` → `start.app`), dziennik (`Log`), dymek (`ShowInfo` → `notify`), dane wtyczki
(`INI/*`, `GetPluginUserDir` → `storage`), start (`ModulesLoaded`, `ThemeStart` → `start`). Wtyczki sieci: konto,
połączenie i stan (`SetNote`, `ForceStatus`, `Disconnect`, `SetLastState`, `PreConfig`), lista i stany kontaktów
(`Contacts/Message`, `Update`, `UpdateGroups`, `ChangeName`, `SetOffline`, `Offline`, `DestroyDomain`), ikony
stanów (`IconShowType*`, `GetCurrentShowType/Path` → `protocol.icons`), zasady loginu (`ValidateJID`), awatary
(`Set/Avatar`, `SetWeb/Avatar`, `ResetAvatar`), katalog (`GetSearchXML`, `SetSearchXML`, `ResSearchXML`,
`ErrSearchXML`, `LastSearchID` → `directory-search`/`-result`).

**Zaplanowane wcześniej** (etap 9, API 3 wtyczek protokołowych): okna dialogowe (`Controls/Form/*`,
`ShowMessage`, `GetToken` – kod z obrazka), konferencje sieci (`System/Chat`, `Chat/Open`), obrazki
(`SendPic`, `SendPic/SizeCheck`, `GetNewCacheItemPath`), pliki (`SendFile`, `Transfer/Status/Change`), hasło
konta (`Account/Events`, `Account/RunEvent` z `ACCOUNT_EVENT_CHANGEPASS`).

**Braki – do API 3** (każdy z odpowiednikiem w piaskownicy, bez ścieżek, okien i HTML wtyczki):

| Usługi wzoru | Brak w Hejce | Odpowiednik |
|---|---|---|
| `GetUserUID`, `GetUserExCount`, `GetNetworkState`, `GetNetworkInfo`, `GetAccountInfo`, `DefaultNick`, `QueryEx` | wtyczka zna konto tylko z numeru w zdarzeniu | ✅ akcja `accounts-list` (numer, adres, sieć, połączenie, stan, opis, pseudonim, gotowość listy; `status.read`). Pseudonim – część adresu przed „@” (wzór brał go z wizytówki głównego konta; Hejka nie trzyma własnej wizytówki w pamięci, a ten sam domyślny pseudonim podaje okno wejścia do pokoju) |
| `Contacts/Update` (powiadomienie), `ListReady`, `IsListReady`, `Have/Ban` | zmiana nazwy/grup kontaktu, gotowość listy, stan blokady | ✅ zdarzenia `contact-updated` (tylko zmiana nazwy albo grup kontaktu z listy; dodanie i usunięcie – dotychczasowe `contact-added`/`-removed`), `contacts-ready` (po wczytaniu listy w każdym połączeniu, przed stanami kontaktów); pole `blocked` w kontakcie |
| `Contacts/Attention` | prośba o uwagę (XEP-0224) niewidoczna dla wtyczki | ✅ zdarzenie `attention` (tylko prośby przyjęte przez program – opcja włączona, kontakt z listy, limit 10 s; `messages.read`), akcja `attention-send` (warunki przycisku okna rozmowy, tylko konta Jabber – wtyczki protokołowe nie mają jeszcze prośby o uwagę; `messages.send`) |
| `Contacts/AddLineInfo`, `System/Error` | wtyczka nie dopisze informacji w oknie rozmowy | ✅ akcja `chat-info` – wiersz informacji (komunikat programu „Wtyczka „…”: tekst”, bez archiwum; tylko w otwartej karcie – wzór też dopisywał do istniejącej zakładki) |
| `Buddy/TabCaption`, `Buddy/TabImage`, `MainStatus/SetPanelText` | zmiana wyglądu karty i paska stanu okna | ✅ akcja `tab-badge` (do 8 znaków albo ikona z `plugin.icons` przy karcie; napisu karty wtyczka nie zmienia – nazwę rozmówcy pokazuje program); pasek stanu okna – ✖ |
| `Buddy/CloseTabMessage`, `Buddy/FormActive`, `WindowEvent`, `Tray/Click`, `TabChange` | zdarzenia okien | z nich tylko ✅ `tab-closed` z `draft` (niewysłany tekst; za zgodą `messages.read`) – okno ma jedno pole pisania, więc tekst jest tylko przy zamknięciu oglądanej karty; reszta ✖ |
| `BuddyFill`, `SetHTMLStatus`, `GetHTMLStatus` | wtyczka zmieniała HTML kontaktu na liście | ✅ akcja `contact-badge` – znaczek (ikona z paczki albo do 2 znaków) przy kontakcie za ikonami kontaktu, bez HTML; podpowiedź – nazwa wtyczki |
| `Icons/LoadPNGIcon`, `ReplacePNGIcon`, `DestroyPNGIcon`, `GetPNG/FilePath`, `GetStatePNG/*` | polecenia wtyczek bez ikon | ✅ `icon` w `commands` – nazwa z `plugin.icons` (PNG/SVG z paczki, sprawdzane jak `protocol.icons`); ikona w kolumnie ikon menu, na przycisku przed napisem |
| `CreatePopUpMenu`, `DestroyPopUpMenu`, `GetPopupMenuItem`, `System/Popup`, `MultiPopup` | brak podmenu i poleceń dla kilku zaznaczonych kontaktów | ✅ `group` w `commands` (podmenu z napisem `group`; na pasku okna rozmów – przycisk z menu), miejsce `contacts`: lista kontaktów pozwala zaznaczyć kilka (Ctrl+klik, do 100; zwykły klik wraca do jednego), ich menu ma nagłówek „Zaznaczone kontakty: N”, polecenia wtyczek i „Usuń zaznaczenie”; polecenie `contacts` jest też w menu jednego kontaktu (lista z nim – działa na telefonie, gdzie Ctrl+klika nie ma). Limit poleceń API 3 – 32 |
| `OnMsgContent/Popup`, `OnMsgContent/Close` | brak poleceń w menu pola pisania i wiadomości | ✅ miejsce `text` – na końcu menu pola pisania (zaznaczenie albo całe pole) i menu wiadomości (zaznaczony tekst albo cała treść), tekst w zdarzeniu `command` (do 4000 znaków, z podziałem wierszy); wiadomości pokoju nie mają menu – tylko pole pisania |
| `RunAction`, `AddForm`, `OpenURL` | wtyczka nie otworzy okna programu ani strony | ✅ akcja `open` – stała lista okien (strona wtyczki w „Dodatkach”, historia kontaktu, wizytówka, dodanie kontaktu z wypełnionym adresem – zatwierdza użytkownik, rozmowa na wierzchu – z `tabs.write`); `open-url` – `https://`, tylko w ciągu 5 s po kliknięciu polecenia tej wtyczki i raz na kliknięcie (wzór otwierał strony bez ograniczeń; piaskownica – wtyczka nie zasypie użytkownika stronami) |
| `RegExp`, `LastURL` | brak własnych odnośników w treści | ✅ `links` w opisie – wzorzec → adres `https://` z hostów `plugin.http` (np. numer zgłoszenia); wzorzec to tekst dosłowny z polami `{liczba}`/`{slowo}` zamiast wyrażenia regularnego (wzór przyjmował wyrażenie – tu stały, krótki czas dopasowania w każdym oknie), sprawdzany przy instalacji, pokazywany w instalatorze; dopasowanie do całego słowa, wartości pól zakodowane w adresie. `LastURL` – ✖ (klik otwiera adres od razu) |
| `Automation/AutoAway/On`/`Off`, `Automation/AutoSecure` | brak informacji o automatycznym oddaleniu | ✅ zdarzenie `auto-away` (`status.read`); blokada „Zabezpiecz” – ✖ (nie ma jej w programie) |
| `Window/SetStatus`, `PreSetNote/Note`, `SetNote/PutNote`, `CurrentSong` | wtyczka nie zmieni opisu przed ustawieniem, nie poda utworu | ✅ filtr `hejka.filter("status")` (opis przed ustawieniem, zasady filtrów wiadomości); `now-playing` – wtyczka jest źródłem utworu, program publikuje XEP-0118 (decyzja użytkownika 2026-12-10; uprawnienie `tune`, ustawienie użytkownika „Pokazuj kontaktom słuchany utwór” w Ustawieniach → Bezpieczeństwo, najwyżej raz na 10 s). Filtr tylko dla opisu ustawianego przez użytkownika – `set-status` wtyczek i automatyczne oddalenie go omijają |
| `NewsSource/*` (11 usług), `NotificationClosed` | wtyczka nie zasila centrum powiadomień | ✅ „źródło powiadomień” wtyczki: akcje `news-source` (nazwa, ikona), `news-item` (tytuł, tekst, czas, adres `https://`; od 0.9.9 wtyczka sieci – `room`: klik otwiera konferencję w programie), zdarzenie `news-fetch` (odświeżenie), wpisy w widoku „Powiadomienia” (etap 11 C) |
| `SendXML`, `Interpret/XML`, `XMLDebug`, `XMLIDDebug`, `Debug/XML`, `GetAgents`, `SetAgent`, `RemoveAgent`, `IsAgentEnabled`, `Change/Resources` | brak rozszerzeń XMPP | ✅ `xmpp.namespaces` w opisie (lista przestrzeni nazw, zgoda w instalatorze, bez przestrzeni rdzenia: roster, auth, sasl, bind, MUC admin…); akcje `xmpp-iq` (get/set do adresu, odpowiedź do 15 s), `xmpp-message` (element rozszerzenia w wiadomości), zdarzenia `xmpp-iq` (zapytanie do nas – odpowiedź wtyczki) i `xmpp-extension` (element z przestrzeni wtyczki w wiadomości/obecności), funkcje w `disco#info`; strofy budowane i sprawdzane przez `hejka-xmpp` (JSON → XML, limit 16 KiB), konsola XML pokazuje je jak zwykłe |
| `SendHook` (`TPluginHook`: nazwa, `wParam`, `lParam`) + `HookEvent` między wtyczkami | wtyczki nie rozmawiają ze sobą | ✅ jak we wzorze (decyzja użytkownika 2026-12-10): `hook-send` rozgłasza dane JSON pod dowolną nazwą do wszystkich wtyczek zaczepionych na nią (`hejka.hook`), bez odpowiedzi i bez osobnego uprawnienia; nadawcę (`from`) wpisuje rdzeń, nazwy nie pokrywają się ze zdarzeniami programu. `CreateServiceFunction` – wzór wołał usługi wtyczek tylko z ich własnych pozycji menu, więc pokrywają je `commands` |

**Braki wtyczek sieci (protokołowych):**

| Usługi wzoru | Brak | Odpowiednik |
|---|---|---|
| `Contacts/AckMsg`, `System/Error` | wysłana wiadomość nie ma numeru – brak doręczenia i błędu przy wiadomości | ✅ `send-message` z `id`; akcje `message-ack` (`id`, `delivered`/`read`), `message-error` (`id`, `text` – w oknie rozmowy przy wiadomości) |
| `MaxMsgLength`, `MaxStatusLength` | program nie zna limitów sieci | ✅ `protocol.limits` (`message`, `description` – znaki); zbyt długiej wiadomości okno rozmowy nie wysyła, opis stanu – przycięty |
| `System/Chat`, `Chat/Open` (konferencje sieci) | rozmowy wieloosobowe innej sieci | ✅ `protocol.features: ["rooms"]`, zdarzenia `room-create`/`-send`/`-invite`/`-leave`/`-invite-reply`, akcje `room-joined`/`-participant`/`-message`/`-left`/`-invitation` – okno pokoju programu pod adresem `<id>@rooms.<domena>` (niżej, „Konferencje sieci wtyczki”) |
| `SendPic`, `SendPic/SizeCheck`, `GetNewCacheItemPath` (obrazki w wiadomości) | obrazki innej sieci | ✅ `protocol.features: ["images"]`, `images` w akcji `message`, zdarzenie `send-image` (od 0.9.10 z `image-album` kilka naraz – `send-images`); pamięć obrazków programu zamiast ścieżki od wtyczki (niżej, „Obrazki w wiadomościach sieci wtyczki”) |
| `SendFile`, `Transfer/Status/Change` (pliki) | przesyłanie plików innej sieci | ✅ `protocol.features: ["files"]`, akcje `file-offer`/`-data`/`-next`/`-done`/`-error`, zdarzenia `file-accept`/`-reject`/`-send`/`-read`/`-cancel`; okno „Transfery plików” i pytanie „Przyjęcie pliku” (niżej, „Pliki sieci wtyczki”) |
| `Query`, `OnlineCheck`, `IsAgentEnabled` | program nie wie, czego sieć nie umie (dziś komunikat po fakcie) | ✅ `protocol.features` (`rooms`, `images`, `files`, `vcard`, `typing`, `blocking`) – menu kontaktu sieci: „Wizytówka”, „Zablokuj” i zapytania XMPP z „Więcej” wyszarzone z góry; `typing` i `blocking` w API 3 trzeba podać (API 1–2 mają je bez wpisu) |
| `ResVCard` (wtyczka) | wizytówka kontaktu innej sieci | ✅ zdarzenie `vcard-get`, akcja `vcard` (pola jak w oknie wizytówki); zapis własnej – `vcard-set`/`vcard-saved` (`vcard`) |
| `Contacts/Attention` | prośba o uwagę w innej sieci | ✅ `attention` w obie strony (gdy sieć ma) |
| `GetImpExp`, `AddImpExp` | import/eksport listy sieci (GG – lista na serwerze / plik) | ✅ okno „Import/eksport” programu obejmuje konta wtyczek (ogólne polecenia listy, `contact-add` z API 2); format sieci – polecenie wtyczki + `dialog`; ✖ osobnej usługi |
| `Perform/CopyData` (odnośniki), `Clipboard/JID` | odnośniki sieci (`gg:`) i „Kopiuj adres” | ✅ `protocol.uri` – `<schemat>:<login>` otwiera rozmowę na pierwszym połączonym koncie sieci, `?add` – okno dodawania; odnośnik w rozmowie, argument i adres z systemu („Powiązania” rejestrują też schematy sieci; Android ✖ – stała konfiguracja pakietu); `protocol.copy: "login"` – „Kopiuj → <login.label>” kopiuje login bez domeny |
| `OnConnect/Silence` | – | ✅ obejmuje: konta wtyczek idą tą samą drogą co XMPP (`account_online` – ciche powiadomienia przez 10 s po połączeniu, dźwięki najwyżej co 2 s) |
| `SetInvisible`, `GetInvisible` (niewidoczny dla kontaktu) | – | XMPP ✖ (bez list prywatności); sieć wtyczki – `protocol.features.invisible_for` przy potrzebie |

**Bez odpowiednika (✖, z powodem):** okna i HTML wtyczki (`Controls/WebBrowser/*`, `Form/*` poza `dialog`,
`frmMiniStatus`); WinAPI/VCL (`Window/Transparent`, `TrayIcon*`, `Color*`, `FrameSettings`, `ProcessMessages`,
`SSLHandle`, `SSLLibHandle`, `SaveResource`); pliki i ścieżki (`GetAppPath`, `GetAppFilePath`, `GetUserDir`,
`GetPluginDir`, `GetThemeDir*`, `FindFiles`, `FileExists`, `ForceDirectories`, `GetNewCacheItemPath`); ustawienia
i sterowanie programem (`FetchSetup`, `SaveSetup`, `RefreshSetup`, `SetEnabled`, `Restart`, `Theme/Set`,
`Theme/Apply`, `Theme/Refresh`, `ThemeChanged` – wtyczka nie ma UI, które zależałoby od skórki); inne wtyczki
(`Plugin/Active`, `Plugin/Exclude`, `Plugin/RefreshList`, `Plugin/BeforeUnload`, `AddonInstalled`); pomocniki
języka (`Base64`, `Sha1`, `IntToStr`, `StrToIntDef`, `QuotedStr`, `ConvertToXML`, `ExtractFilename`,
`LastDelimiter`, `ExcludeTrailingPathDelimiter`, `IsVersionHigher`, `GetStrID`, `GetNumID`, `StateToStr`,
`GetLangStr`, `Normalize` – JS ma własne; `StateToStr`/`GetLangStr` – wtyczka ma język w `start.app`); martwe usługi
i serwisy (SMS: `AddSMSGate`, `RemoveSMSGate`, `RenameSMSGate`, `SMSSupported`, `SMSConfig`, `SMSSend`,
`ChangeSMS/*`, `SMSControls/Enable`; `SocialSend`, `Skype/Conversation`, `OpenYTURL`, `Say` – Google TTS,
`SetUpdateLink`, `SilentUpdateCheck`, `AddonBrowser/URL`, `GetExternalIP`); `GetProxy` (sieć idzie przez rdzeń);
`GetStartCount` (wtyczka liczy w `storage`); `TabMove`, `TabCount`, `TabIndex`, `TabWasClosed` (`tabs-list`
wystarcza); `LoadLastConv` (historię karty wczytuje program); `Attachments`, `LangCodeChanged`,
`System/BeforeUnload` (Worker jest zatrzymywany bez zdarzenia – dane trzymane od razu w `storage`).

### Odpowiedź z okna wtyczki w trakcie łączenia (2026-12-16)

Zgłoszenie: na telefonie dodatek Discord często kończył się błędem „okno wtyczki już jest otwarte (najpierw
„dialog-close”)”. Odtworzone na emulatorze (konto Discord bez sieci, więc bez łączenia z Discordem): dodatek
pyta o sposób logowania, zanim konto jest połączone; po „OK” okno znikało, następne okno (E-mail i hasło)
się nie pojawiało, a „Zaloguj” kończyło się tym błędem. Przyczyna: `plugin_dialog_reply` wysyłał odpowiedź
przez `Net::send`, który przyjmuje polecenia tylko dla połączonego konta – odpowiedź przepadała bez śladu,
sesja wtyczki dalej uważała okno za otwarte i odrzucała każde następne (dziennik sesji: brak `dialog-reply`,
potem `akcja dialog: okno wtyczki już jest otwarte`). Ten sam błąd był na komputerze; na telefonie częstszy,
bo tam konto częściej łączy się od nowa (zmiana sieci, praca w tle). Teraz odpowiedź (i „Anuluj” po zamknięciu
okna) idzie do sesji konta, jeśli ta istnieje (`Net::send_session`); dodatek Discord 1.15.1 ponadto zamyka
poprzednie okno przed nowym. Sprawdzone na emulatorze: po „OK” okno E-mail, „Zaloguj” przy otwartym oknie
i po Wstecz – nowe okno bez błędu.

Dalszy ciąg (2026-12-16, dodatek 1.15.2): „Zaloguj się ponownie…” przy otwartym oknie logowania kończyło się
„Nie zalogowano do Discorda” – nowe okno dostawało „Anuluj”. Na telefonie rdzeń zamyka widok okna wtyczki sam
(`dialog-close`) i zaraz otwiera nowy pod tą samą nazwą, a strona okna głównego po zamknięciu ramki odsyłała
`view_closed` – docierało po otwarciu nowego widoku i zamykało w rdzeniu właśnie ten nowy (z „Anuluj” dla
pokazanego już okna). Teraz zamknięcie zlecone przez rdzeń (`view-close`) nie jest odsyłane, a zamknięcie okna
programu, które zarządził sam program (wtyczka zamknęła ostatnie okno), nie jest „Anuluj” dla następnego (na
komputerze okno zamyka się asynchronicznie – znacznik w `Dialogs`). Sprawdzone na emulatorze: trzy „Zaloguj się
ponownie…” pod rząd – jedno okno, „OK” – okno e-mail, „Anuluj” – okno znika i nie wraca.

### Nazwa dodawanego kontaktu sieci wtyczki (2026-12-12)

Kontakt sieci z wtyczki dodany bez nazwy (okno „Dodaj kontakt” albo zaproszenie z okna rozmowy z obcym)
dostaje nazwę równą identyfikatorowi sprzed `@` (GG: numer), nie cały adres z domeną sieci (`numer@gg`).
Kontakty XMPP – bez zmian (adres jest identyfikatorem).

### Konferencje sieci wtyczki (API 3, 2026-12-10)

Wzór miał konferencje GG w osobnym oknie wtyczki (`System/Chat`, `Chat/Open`). Hejka nie dokłada okna: konferencja
sieci wtyczki to zwykły pokój programu pod adresem `<id>@rooms.<domena>` – okno pokoju z listą uczestników,
archiwum (rodzaj „pokój”), nieprzeczytane i powiadomienia działają bez zmian, bo sesja wtyczki (`hejka-wasm`,
`session/rooms.rs`) tłumaczy akcje wtyczki na te same zdarzenia, które daje pokój XMPP. Różnice wobec pokojów
Jabbera, wynikające z sieci: uczestnik to login (pseudonim w pokoju = login, własny – login konta); konferencję
zakłada się z kontaktami (menu kontaktu albo kilku zaznaczonych – „Konferencja <sieć>…”), a jej identyfikator
nadaje sieć; zaproszenie – pytanie „Czy chcesz dołączyć?” zamiast okna dołączania (bez pseudonimu i hasła);
wysłana wiadomość jest od razu w oknie jako własna (GG nie odsyła własnych wiadomości konferencji); temat,
konfiguracja, przynależności i zniszczenie – komunikat „W konferencjach sieci … tej funkcji nie ma”; po wyjściu
(zamknięcie karty) wraca się tylko z nowego zaproszenia. Sesja odrzuca akcje z konferencji, w której nie jest,
i trzyma do 128 konferencji (do 0.9.25 – 32) i 32 zaproszeń.

Okno konferencji (2026-12-11, porównanie z wtyczką GG wzoru): rdzeń rozpoznaje konferencję sieci z wtyczki po
koncie (konto sieci z wtyczki, pokój `…@rooms.<domena sieci>`) i podaje oknu domenę sieci oraz nazwy uczestników
z listy kontaktów konta (`chat_list`: `net`, `names`; bez nazwy na liście – login). Okno pokazuje nadawców
i uczestników po nazwie, przy uczestnikach ikony stanów sieci (słoneczka GG), bez paska „Brak tematu” (sieć
tematów nie ma; konferencja z tytułem od wtyczki – jak dotąd „Temat: …”). Nazwa karty bez tytułu – uczestnicy
poza nami (do trzech, potem „…”), tytuł okna „Konferencja <sieć>: <uczestnicy>” zamiast „Pokój <adres>”. Ta sama
nazwa w listach programu (widok „Powiadomienia”, ostatnie rozmowy, zaproszenia, ostatnio zamknięte zakładki) –
dotąd numer konferencji („43”); po wyjściu z konferencji uczestnicy są nieznani – samo „Konferencja <sieć>”. Menu
uczestnika: „Napisz wiadomość” (zwykła rozmowa z kontaktem sieci – sieć nie ma wiadomości prywatnych w pokoju),
„Kopiuj <login.label>”; menu pokoju: „Zaproś do konferencji…” (login kontaktu sieci) i „Opuść konferencję” – bez
tematu, konfiguracji, ulubionych i ponownego dołączenia. Wzór miał w menu sieci „Konferencja GG” z oknem
zaznaczania kontaktów (`TfrmCreateChat`: „Zaznacz kontakty, które chcesz zaprosić do rozmowy konferencyjnej:”,
„Zaproś”): Hejka – pozycja „Konferencja <sieć>…” w menu ikony sieci na pasku stanu, okno z polami do
zaznaczenia (kontakty konta z listy, dostępni pierwsi, do 60) obok dotychczasowych poleceń w menu kontaktu.

### Dodatki API 3 dla GG i Discorda (program 0.9.14, 2026-12-19)

- **Pobieranie do pliku** – `http-request` z `save` zapisuje treść odpowiedzi 2xx wprost do przyjętego odbioru
  (program woła `file_data` porcjami z wątku żądania); wtyczka dostaje `saved`/`complete`, przerwane pobranie
  wznawia z `Range`. Odbiór w czasie zapisu nie przyjmuje `file-data`.
- **Odpowiedzi w konferencjach** – `SendRoomMessage` niesie `reply_to` (identyfikator wiersza z sieci); sesja
  przepuszcza go tylko w sieci z `rooms` i `replies` przy włączonych odpowiedziach; cytat w pokoju pokazuje
  pseudonim autora (`Quote.who`).
- **Usunięcie konta** – `account_remove` wysyła do sesji wtyczki `account-removed` zamiast `Disconnect`; sesja
  przestaje wysyłać zdarzenia do okien (konta już nie ma), czeka na `connection: closed` albo 3 s.
- **Przeczytane wpisy** – wpis wtyczki sieci z `key` pamięta konto sesji (`News.notify`); oznaczenie jako
  przeczytany wysyła `news-read` tylko do połączonej sesji tego konta.
- **Wizytówka z konferencji** – `RequestVCard.room` (tylko konferencja, w której sesja jest); `VCard.roles`
  (do 20, tylko odczyt); obrazek tła jako pseudo-awatar `<id>@banners.<domena>` – ta sama pamięć awatarów i prośba
  `avatar-get` z `kind: "banner"`.
- **Foldery przestrzeni** – `Kind::Folder` w `channels.rs` (bez rodzica, wymaga `spaces`), przestrzeń może mieć
  folder za rodzica; nowej zdolności nie ma, bo starszy program odrzuciłby manifest z nieznaną zdolnością.
- **Limit poleceń** – `MAX_COMMANDS_API3` 96 (było 32): menu i tak grupuje polecenia (`group`), a polecenia
  `chat`/`message`/`participant` wtyczki sieci widać tylko w jej oknach.
- **Własne emoji w reakcjach** – reakcja to tekst do 64 bajtów, więc `:nazwa:` przechodzi bez zmian rdzenia;
  okno dostało „Inna reakcja…”. Od 2026-12-20 „Inna reakcja…” i „☺+” otwierają okno wyboru emoji z wyszukiwaniem
  i „Często używane”, a menu wiadomości ma rząd szybkich reakcji (najczęściej używane) – wzór: Discord.
- **Widoki wtyczek (0.9.15)** – okno widoku (Lit) dzieli treść na sekcje (`section`), ma wybór, przełączniki
  i pola zapisywane od razu (`send`) – ustawienia jednego obiektu sieci (np. serwera Discorda) w jednym oknie.
- **Widoki dodatków 2 (od 0.9.20, `docs/PLAN.md` „Widoki dodatków 2”)** – rozbudowa okna widoku pod makietę
  ustawień serwera Discorda (nr 1). Przełącznik pola `check` (A0): etykieta z lewej, przełącznik z prawej, opis
  pod spodem (wcześniej reguła `.room-window label.field` stawiała go w kolumnie nad etykietą); na telefonie
  wiersz co najmniej 48 px. Sekcje mają grupy, ikony, liczniki i działy ostrzegawcze (A1) – na telefonie
  (`touch-modern`) widok zaczyna się listą działów w grupach (poziom 0, wiersze jak K2), dział to poziom 1 paska K0
  (`mobileLayout()` okna przez `Hejka.m.whenActive`). Pasek zapisu (A3): pola bloku `commit: "bar"` bez `send`
  okno zbiera (stan `typed`/`server` w `stateOf()`), zmienione mają żółtą kreskę (`--hk-away`), „Zapisz” wysyła
  `save` tylko z wartościami zmienionych pól, zamknięcie z niezapisanymi pyta (`Hejka.confirm`). Elementy listy (A8):
  kolor (kropka przez CSSOM – CSP okna nie dopuszcza atrybutu `style`), ikona (jeden grafem – `unicode-segmentation`),
  licznik, wcięcie, nagłówki bez wyboru, przełącznik w wierszu, menu „⋮” (`Hejka.popup` – na telefonie arkusz;
  do wtyczki numer pozycji, nie napis, żeby tłumaczenie etykiet nie zmieniało działania), filtr w oknie, przeciąganie
  za uchwyt (zdarzenia wskaźnika – mysz i palec; Alt+↑/↓) z kolejnością wszystkich elementów, którą rdzeń sprawdza
  jako permutację. Przełącznik i kolejność zmienione w oknie trzymają się do czasu, aż wtyczka przyśle inną wartość
  (bez migania przy odświeżeniu innego widoku). Przycisk główny (A12) w kolorze akcentu. Podstrona (A2): widok
  z `back` i `tabs` – ten sam `view`, więc nie zajmuje limitu widoków; na komputerze okruszki, a działy strony głównej
  zostają z boku (okno pamięta je z poprzedniej treści; wybór działu wysyła `back`), na telefonie poziom nad działem.
  „‹” tylko prosi wtyczkę o powrót, treść podmienia ona; brak odpowiedzi – drugie „‹” (po 1,5 s) zamyka widok.
  Wpisane wartości należą do strony (role mają te same nazwy pól) – porzucenie niezapisanych pyta. Uprawnienia (A10):
  blok `perms` z przełącznikiem albo trzema stanami, osobny limit 100 pozycji w widoku.
  Pola (A4, A5, A7, A13): kolor z paletą, liczba, przedział i wybór kartami albo symbolami – rdzeń trzyma postać wartości
  (`Rule`) i tak samo sprawdza dane wtyczki i odpowiedź okna; symbole i przedział mają kształt z `dialog`. Tabela (A9):
  wspólne menu wierszy z `id` i obrazek w pierwszej kolumnie. `notice` (A11) i `person` (A14 – `card` z `dialog`). Pliki (A6): zwykły wybór pliku
  systemu (`<input type=file>`, także Android), typ po zawartości (`media::sniff`, `sniff_audio`), do 4 MiB; program
  sprawdza plik od razu (błąd w oknie), sesja – jeszcze rodzaj i limit z widoku. `view-patch` (B3) podmienia bloki
  w zapamiętanych argumentach `view-open` i sprawdza cały widok od nowa – jedna walidacja, te same limity; różnicę
  w oknie nakłada Lit. `busy` (B4): koło zamiast bloku albo zablokowany przycisk do następnej treści (`rev`), najwyżej
  30 s. Ponad 4 widoki (B6) zamyka się najstarszy z `view-closed`.
  Szkielety (C1): `settings` (nagłówek nad działami), `form` (jedna kolumna), `master-detail` (`detail`; na telefonie
  poziom otwierany wyborem elementu, „‹” zamyka go samo okno), `wizard` (`steps`, `step`; Wstecz systemu – poprzedni
  krok). Bloki układu (C2) na CSS grid i `<details>`, bez bibliotek; limit bloków liczy też zagnieżdżone. `required`
  (C3) pilnuje tylko okno – wtyczka i tak sprawdza. Wygląd według skórki standardowej: nagłówki stron i zakładki jak
  w Ustawieniach i oknie pokoju, belki grup i liczniki jak na liście kontaktów, „chipy” jak w Powiadomieniach. 
  Okna dla wtyczek JS (B1): zbiór widoków (`ViewSet`) i `Dialog` w `hejka-wasm` nie zależą od sesji – sesja sieci
  i `plugins.rs` używają tego samego walidatora i limitów; właściciel okna (`Owner`) to konto albo wtyczka. Skrypt
  potrzebuje `ui.windows` (sieci mają okna z natury), jego akcje okien mają limit 4 MiB zamiast 16 KiB (obrazki);
  zatrzymanie, wyłączenie i ponowny start skryptu zamyka jego okna. Osobne okno (B2): etykieta to stały skrót
  dodatku, konta i widoku – po niej program pamięta położenie; przy pełnej pamięci okien (64) znikają najpierw okna
  wtyczek. Na Androidzie `window` nic nie zmienia. `opens` (B5) – poza częścią `plugin`, bo starsze programy odrzucają
  nieznane pola poleceń; szkielet z kołem pokazuje rdzeń, zanim wtyczka dostanie `command`. Podgląd okna bez budowania
  programu: `tools/view-preview/` (prawdziwy `plugin-view.js` w ramkach komputera i telefonu, udawany Tauri,
  `shot.sh` – zrzut przez Chrome bez okna) i `hejka-view-check` (ten sam walidator co program, `--json` – postać
  dla okna).
- **Skórkowanie okien wtyczek (od 0.9.20, PLAN „Widoki dodatków 2”, część E)** – wtyczka wystawia kontrakt
  (`ui-contract.json`, sekcja `ui`), skórka odpowiada sekcją `plugins`. Obie są na najwyższym poziomie opisu, bo starsze
  programy odrzucają nieznane pola w `plugin` i `skin`, a nieznane sekcje pomijają. Nazwy w plikach są krótkie, przestrzeń
  wtyczki dokłada program (`--px-<wtyczka>-…`, `<wtyczka>.<część>`), więc dwie wtyczki nie wejdą sobie w drogę. CSS czyta
  `cssparser` (parser Firefoksa) – program składa arkusz od nowa z zasięgiem `[data-hk-plugin="…"]`; arkusz skórki
  dostaje wagę identyfikatora, więc wygrywa bez `!important`. Arkusz wtyczki jest obcy: błąd odrzuca paczkę; w skórce ta
  sama rzecz jest ostrzeżeniem. Animacje bez końca tylko w `[data-hk-busy]`; `position: fixed` wtyczki – odrzucone, a widok
  jest przewijany albo przycięty, więc treść nie zakryje reszty okna (nie `contain: paint` – pasek zapisu jest `fixed`).
  Hook = szablon jak w skórkach (`Hejka.hook` na `buildTree`); węzeł zostaje między odświeżeniami, dopóki nie zmieni się
  szablon albo wartości, żeby animacja nie zaczynała się od nowa. Zmiana skórki przełącza otwarte okna (`skin-changed`).

### Lista pokoi sieci wtyczki w widoku „Czaty” (API 3 `room-list`, 2026-12-14)

Ponad wzór (AQQ miał w „Czatach” tylko serwery Jabbera, a konferencje GG – w oknie wtyczki): jeden wzór listy
pokoi dla Jabbera i sieci dodatków (decyzja użytkownika 2026-12-14, wariant „foldery w liście” z makiet
`target/makiety/`). „Pokoje rozmów na:” ma grupy „Jabber” i „Sieci dodatków” (jedno konto sieci z funkcją
`room-list` = jeden wpis „<sieć> – <login>”; konta sieci bez listy pokoi nie są już źródłami – dotąd pojawiały się
jako serwer bez usługi pokoi). Sesja wtyczki (`session/room_list.rs`) udaje usługę pokoi `rooms.<domena>`:
disco#items z węzłem = folder → zdarzenie `room-list`, akcja `room-list` → pozycje (foldery jako węzły usługi,
pokoje jako `<id>@rooms.<domena>`), disco#info pokoju i folderu – z ostatniej odpowiedzi (liczba osób, temat,
kategoria w polu `x-hejka#group`, liczba pozycji folderu `x-hejka#count`). Widok (`rooms-view.js`) traktuje
pozycje z węzłem jako foldery każdej usługi pokoi – także Jabbera: folder na górze listy (ikona folderu, liczba
pozycji, „›”), wejście dwuklikiem, Enterem, „Otwórz” albo dotknięciem; nad listą ścieżka z „⬑”; Backspace
i systemowe „wstecz” – folder wyżej, potem kontakty. Pokoje sieci dodatku: kolejność sieci (np. kanały
Discorda), nagłówki kategorii, bez „stały/tymcz.”, liczba osób tylko znana; „Dołącz” bez okna dołączania
(zdarzenie `room-join`, okno pokoju po `room-joined`), „Utwórz” wyłączony. Karta pokoju sieci dodatku z tytułem
od wtyczki pokazuje sam tytuł (dotąd „<numer> (<tytuł>)”). Dodatki: Discord (serwery → kanały z kategoriami,
rozmowy grupowe), IRC (kanały z `LIST`), GG (znane konferencje konta).

### Dodatki do API 3 dla sieci spoza wzoru (program 0.9.4, 2026-12-14)

Ponad wzór (SDK AQQ nie miał nic z tego – wtyczki DLL miały system, sieć i zegar same). Analiza bibliotek
`../protocols-rs` (Steam, Teams, VKontakte, Telegram, WhatsApp) i planu dodatku Discord pokazała, że moduł WASM
w interpreterze bez importów poza `hejka.send` nie ma czym zasiać kryptografii ani skąd wziąć czasu, a sieci
z WebSocketem musiałyby same robić powitanie i ramki (każdy ping serwera budził interpreter). Ustalenia:
- **Losowość i czas od programu**: 32 bajty `entropy` w `start`/`connect` i `random-get`; pole `time`
  (`utc`, `mono`) w każdej wiadomości API 3 – zamiast zegara rosnącego tylko na budzikach wtyczki.
- **WebSocket w programie** nad tym samym gniazdem co `socket-open` (TLS z weryfikacją i oknem certyfikatu,
  pośrednik z ustawień sieci) – zasady celu i limit gniazd wspólne; ping/pong obsługuje biblioteka.
- **Ciasteczka tylko w programie**: wtyczka dalej nie może podać `Cookie` ani zobaczyć `Set-Cookie`; słoik sesji
  wystarcza logowaniom, które przenoszą ciasteczko między żądaniami (Teams), a nie wynosi go z sesji.
- **Własne nagłówki** deklarowane w opisie (`plugin.headers`) i pokazane przy instalacji – lista programu nie
  rośnie o nazwy jednej usługi (np. `Authentication: skypetoken=…`).
- **Magazyn konta** obok 64 KiB `storage` wtyczki: sieci z szyfrowaniem końcowym (Signal w WhatsApp) trzymają
  setki kluczy na konto; osobny plik na konto, zapis z opóźnieniem (seria zmian = jeden zapis), usuwany z kontem.
- **Zmiany wiadomości jak w XMPP**: identyfikator sieci (`id` w `message`) zostaje w wierszu jako `mid`, więc
  poprawka, wycofanie, reakcja i odpowiedź z okna rozmowy idą do wtyczki tym samym poleceniem co do XMPP
  (`SendExtra`), a zmiany od sieci – tymi samymi zdarzeniami modelu (`Corrected`, `Retracted`, `Reacted`);
  ustawienia Rozmowy działają tak samo (wyłączone – poprawka jak zwykła wiadomość). Odpowiedź do sieci bez
  `replies` idzie jako zwykła wiadomość (dotąd polecenie przepadało). Tylko rozmowy – konferencje nie mają tego
  w modelu także dla XMPP.
- **Historia z sieci** – ścieżka MAM (`SyncArchive` po połączeniu, `ArchivedMessage`, punkt synchronizacji), bez
  osobnego okna; **stan własny z sieci** (`OwnStatus`) zmienia stan konta bez odsyłania go do sieci (bez pętli);
  **`silent`** – wiersz bez dźwięku, dymka i otwierania okna (wyciszone rozmowy Discorda).
- **Rozmowy w sieciach wtyczek** (`calls`, zlecenie użytkownika 2026-12-14): ta sama maszyna rozmów co dla
  Jabbera – okno `call` z WebRTC (Linux: GStreamer), dzwonki, odbiór w oknie głównym, minuta na odebranie;
  wtyczka zamiast Jingle przenosi SDP i kandydatów ICE siecią. Serwery STUN/TURN podaje wtyczka (okno rozmowy
  na nie czeka – bez odpowiedzi w 3 s pusta lista). Sieci z własnym transportem mediów (głos Discorda: UDP/RTP
  z DAVE) tego nie użyją bez osobnego silnika.

### Obrazki w wiadomościach sieci wtyczki (API 3, 2026-12-10)

Wzór dawał wtyczce sieci ścieżkę w pamięci podręcznej (`GetNewCacheItemPath`) i wstawiał obrazek do HTML
wiadomości. Hejka nie daje wtyczce ścieżek ani HTML: wtyczka podaje dane obrazka (do 4 na wiadomość, do 1 MiB,
rodzaj sprawdzany po treści), rdzeń zapisuje je w katalogu danych `obrazki/` pod nazwą `<SHA-1>.<rozszerzenie>`
i wstawia do treści znacznik `{image:<nazwa>}`; okno rozmowy zamienia go na obrazek tylko w rozmowach sieci
z funkcją `images` i tylko dla nazw w tej postaci (komenda `chat_image` czyta wyłącznie ten katalog). Znacznik
bez obrazka (także wpisany przez rozmówcę) staje się tekstem. Odstępstwo od PLAN-u („z pliku pobranych”):
obrazki przychodzą bez pytania, więc trafiają do katalogu danych jak awatary, a nie do folderu odebranych.
Wysyłanie – ta sama „Forma doręczenia” co dla Jabbera; dla sieci wtyczki dostępne są tylko formy z jej funkcji
(„Obrazek” z `images`, „Plik” z `files`, „URL” – nigdy).

Limity wysyłki i zmniejszanie obrazków (program 0.9.12, prośba użytkownika – GG przyjmuje obrazki do 1 MB):
wtyczka podaje w części `send_limits` opisu dodatku (na najwyższym poziomie, nie w `plugin.protocol` – starszy
program odrzuca nieznane pola protokołu, a nieznane części opisu pomija, więc ten sam dodatek działa też z nim)
największy obrazek (`image`, bajty, 16 KiB–1 MiB) i plik (`file`, 1 KiB–100 MiB; sprawdza `hejka-theme`, tylko
wtyczka protokołowa API 3); bez nich – limity programu (1 MiB, 100 MiB). Obrazek ponad limit sieci program zmniejsza
przed wysłaniem (`hejka_core::shrink`, crate `image`): obrót z EXIF, przezroczystość na białym tle, JPEG – dłuższy
bok do 2560 px i jakość 85→50, potem coraz mniejszy obraz (najmniej 256 px), aż zmieści się w limicie; nazwa dla
sieci dostaje `.jpg`, animacja GIF – pierwsza klatka. Zmniejszane są obrazki do 32 MiB (większe – tylko „Plik”),
dekoder ograniczony wymiarami (16384 px) i pamięcią (512 MiB). Okno „Forma doręczenia” proponuje „Obrazek” dla
takich obrazków (`image_input` w `file_upload_info`), a „Plik” tylko do `file_max`; album liczy obrazek ponad
limit jako limit, łączny rozmiar sprawdzany po zmniejszeniu. Testy: `hejka-core` `shrink::tests`, `hejka-theme`
`protocol_send_limits`, program `plugin_send_limits_capped_by_program`.

Usuwanie metadanych zdjęć (po 0.9.12, niewydane, 2026-12-19, prośba użytkownika – jak klient GG na Androida przed wysłaniem
zdjęcia): każdy obrazek (JPEG, PNG, WebP) traci metadane, zanim trafi do kolejki wysyłki – w `stage_bytes`
(`files.rs`, funkcja `send_copy`), przez które przechodzi każdy plik: wybrany, upuszczony, wklejony, udostępniony
z Androida; potem idzie dowolną siecią i formą doręczenia (HTTP File Upload, Jingle, wtyczki, album, ponowienie
wysyłki – ta sama, już czysta kopia). Także własny awatar (`set_avatar`). Moduł `hejka_core::strip` (kod własny
z libgadu-rs, crate'y `img-parts` – MIT/Apache-2.0 i `kamadak-exif` – BSD-2-Clause): z EXIF zostaje tylko
orientacja (`Orientation`), znikają położenie GPS, aparat, program, autor, numery seryjne, daty, opisy i miniatura;
z JPEG także XMP, APP13 (IPTC) i komentarze (profil barw i JFIF/Adobe zostają), z PNG `eXIf`, teksty i `tIME`,
z WebP `EXIF` i `XMP `. Piksele bajt w bajt, treść nierozpoznana albo uszkodzona – bez zmian. Obrazki zmniejszane
(`shrink`) i tak wychodzą jako nowy JPEG bez metadanych. Nie dotyczy: drugiego obrazu doklejonego w JPEG (MPF,
np. mapa głębi w części telefonów). Testy: `hejka-core` `strip::tests`, program `staged_images_lose_metadata`.

Zawieszanie przy wysyłaniu kilku plików (2026-12-19, zgłoszenie użytkownika): komendy `file_stage`,
`file_staged_preview`, `file_send`, `file_send_plugin` i `file_send_images` były synchroniczne, więc Tauri
wykonywał je w wątku okien – zapis każdego pliku z `fsync`, odczyt i base64 kilku plików po kolei zatrzymywały
wszystkie okna. Teraz są `#[tauri::command(async)]` (pula wątków), a pliki upuszczone na okno rozmów program
czyta w osobnym wątku.

### Pliki sieci wtyczki (API 3, 2026-12-10)

Wzór: wtyczka sieci dostawała ścieżkę pliku (`SendFile`) i zgłaszała stan transferu do okna transferów
(`Transfer/Status/Change`), a przy odbiorze AQQ pytało oknem zgody (`frmTransferAuth`). Hejka: wtyczka nie zna
ścieżek – przy wysyłce prosi o porcje (`file-next` → `file-read`, do 64 KiB), przy odbiorze oddaje porcje
(`file-data`), a zapis robi program (plik tymczasowy w katalogu danych, po `file-done` – folder odebranych,
wolna nazwa, na Androidzie – systemowe Pobrane). Pozycje transferów sieci wtyczki są na tej samej liście okna
„Transfery plików” (Negocjacja → W trakcie → Zakończono / Przerwano / Błąd połączenia), „Przerwij” wysyła
wtyczce `file-cancel`. Zgoda na plik – na komputerze okienko „Przyjęcie pliku” w rogu ekranu (od 2026-12-20,
niżej „Okienka próśb”), na telefonie pytanie w oknie głównym (od kogo, nazwa, rozmiar; Przyjmij / Odrzuć).
Sesja pilnuje, by porcje przychodziły tylko po zgodzie i nie ponad zgłoszony rozmiar, a `file-done` odbioru –
dopiero po wszystkich bajtach; do 8 transferów naraz, plik do 1 GiB.

Obrazki i nagrania bez pytania (2026-12-19, poza wzorem – jak Conversations i klient GG): propozycja pliku
XMPP (Jingle/SI) od kontaktu, którego stan widzimy (subskrypcja „to” albo „both”), z rozszerzeniem obrazka
(png, jpg, gif, webp) albo nagrania (m4a, mp3, ogg, opus, wav, aac, webm) i rozmiarem do 16 MB
(`MAX_CHAT_MEDIA`) jest przyjmowana od razu, bez dźwięku i okna zgody; po odbiorze rodzaj i tak ustala treść.
Opcja `transfers.auto_accept_media` (domyślnie włączona). Sieci wtyczek decydują same.

Zbiorcze przyjmowanie plików (2026-12-19, poza wzorem – `frmTransferAuth` pytało o każdy plik osobno). Propozycje
plików (sieci wtyczek i XMPP – Jingle/SI) mają na liście transferów znacznik „czeka na odpowiedź” (`offer`). Okno
główne zbiera propozycje (krótkie opóźnienie, by kilka plików naraz dało jedno pytanie): jeden plik – jak dotąd
„Przyjęcie pliku” (Przyjmij / Odrzuć); kilka – „Przyjęcie plików” z listą zaznaczonych pozycji (nazwa, rozmiar,
nadawca przy kilku kontaktach), „Przyjmij wszystkie” (po odznaczeniu – „Przyjmij zaznaczone (N)”, odznaczone są
odrzucane) i „Odrzuć wszystkie”; nowa propozycja albo odpowiedź w innym oknie odświeża pytanie z zachowaniem
odznaczeń. Okno rozmowy (komputer i telefon) pokazuje pod wiadomościami dymek plików od rozmówcy – jeden plik:
Przyjmij / Odrzuć, kilka: „N plików od rozmówcy” z listą i „Przyjmij wszystkie” / „Odrzuć wszystkie”. „Transfery
plików”: stan „Czeka na przyjęcie”, pasek „Pliki do przyjęcia: N” z przyciskami zbiorczymi, w menu pozycji
Przyjmij / Odrzuć, a przy kilku zaznaczonych (Ctrl/Shift + kliknięcie, Ctrl+A) – „Przyjmij zaznaczone”. Komenda
`plugin_file_answer_many(ids, accept)`: lista niepusta, do 200 pozycji, bez powtórzeń, tylko przychodzące
propozycje wciąż czekające na odpowiedź (reszta pomijana); odpowiedź „zajmuje” propozycję pod blokadą listy, więc
dwa okna nie odpowiedzą na ten sam plik dwa razy.

Odebrane obrazki i nagrania w oknie rozmowy (2026-12-12, poza wzorem – AQQ pokazywało tylko pozycję w oknie
transferów): plik rozpoznany po zawartości jako obrazek albo nagranie (M4A, MP3, Ogg, WAV, AAC, WebM z rozszerzeniem `.webm`) do 16 MiB dostaje
kopię w katalogu danych (`media/<SHA-1>.<rozszerzenie>`) i wiersz rozmowy od kontaktu ze znacznikiem
`{media:…}` – okno pokazuje obrazek albo odtwarzacz (`<audio controls>`; odtwarza WebView – na Linuksie potrzebne
wtyczki GStreamera, np. `gst-libav` dla M4A). To samo dla odnośników `media` w wiadomości (API 3, od 0.8.7): sesja
pobiera plik z hostów `plugin.http` po `https://` – tak dodatek GG (3.13) pokazuje obrazki i wiadomości głosowe
z Dysku GG (`directDownloadLink` załącznika) zamiast samego odnośnika. Plik wysłany przez sieć wtyczki (np. nagranie
z okna rozmowy albo obrazek) po udanej wysyłce dostaje taki sam wiersz po stronie nadawcy (2026-12-13) – wcześniej
nadawca widział tylko pozycję w oknie transferów.

Jeden dymek i własny odtwarzacz (2026-12-13, po 0.8.8). Wiersz `{media:…}` i odnośnik do tego samego pliku
(u nadawcy „Plik: nazwa – adres”, u odbiorcy sam adres) – ten sam kierunek, do 2 minut różnicy, ten sam rodzaj
(obrazek / nagranie po rozszerzeniu) – okno pokazuje jako jeden dymek: obrazek albo odtwarzacz z „Pobierz”
(do folderu odebranych), wiersz z odnośnikiem jest schowany (archiwum bez zmian). Tylko rozmowy sieci z wtyczki,
nie pokoje. Zamiast `<audio controls>` – odtwarzacz jak w klientach z nagraniami (wygląd jak w kliencie GG):
okrągły ▶/⏸, falka z 40 słupków (średnia głośność odcinka z `decodeAudioData`, wyrównana do najgłośniejszego),
część odegrana kolorem akcentu, przewijanie kliknięciem albo przeciągnięciem po falce, czas „0:01 / 0:03”;
naraz gra jedno nagranie. Klasy w kontrakcie skórek (`.attachment-voice`, `.voice-play`, `.voice-bar`, `.voice-time`).

Wiadomości głosowe XMPP i odsłuch nagrania (poprawka 2026-12-17, zgłoszenie użytkownika z emulatora):
- Odnośnik z serwera plików kończący się rozszerzeniem nagrania (`.m4a`, `.mp3`, `.ogg`, `.oga`, `.opus`, `.wav`,
  `.aac`, `.webm`, `.weba` – np. głosówka wysłana z tego programu albo z innego klienta XMPP) – w rozmowie ten sam
  odtwarzacz z falką i „Pobierz” zamiast karty pliku. Nagranie pobiera rdzeń (`audio_preview` – ustawienia HTTP
  konta, do 8 MiB, tylko nagranie po treści i nazwie z adresu, test `audio_preview_only_recordings`), ostatnie
  podglądy w pamięci jak obrazki. Gdy pobranie albo rozpoznanie zawiedzie – karta pliku jak dotąd; wyłączone
  „podglądy obrazków” (Ustawienia → Transfery) – tylko karta, bez pobierania.
- Falka nie rysowała się wcale: wysokości słupków szły atrybutem `style` (blokuje go CSP okna) i dane
  do `decodeAudioData` przez `fetch(data:…)` (CSP `connect-src` tego nie dopuszcza) – teraz słupki przez CSSOM,
  a bajty z adresu `data:` dekodowane w oknie.
- Odsłuch nagrania przed wysłaniem (pasek nad polem pisania) – ten sam odtwarzacz z falką; wcześniej `<audio>`
  z adresem `blob:`, którego CSP okna (`media-src`) nie dopuszcza – podgląd stał na „0:00 / 0:00” i nie grał.
- Wąski dymek (telefon 360–411 px): przycisk, falka, czas i „Pobierz” nachodziły na siebie – falka się zwęża
  (słupki ucięte, nie pod czasem), na telefonie ciaśniejsze słupki i „Pobierz” jako ⤓ (napis w podpowiedzi).

Filmy, odnośniki w tekście i zdjęcie z kamery (ponad wzór, 2026-12-26, prośba użytkownika, od 0.9.34). Film rozpoznaje
`media::sniff_video`: MP4 i QuickTime po ścieżce `vide` w pudełku `moov`, WebM po kodeku VP8, VP9 albo AV1; limit
32 MiB (`MAX_CHAT_VIDEO`; pliki z odnośników `media` wtyczek dalej do 16 MiB). Kopia WebM ma rozszerzenie `mkv`, bo
`webm` w nazwie kopii oznacza nagranie; w folderze odebranych dostaje z powrotem `webm`. Film od kontaktu nie jest
przyjmowany bez pytania (obrazki i nagrania – tak). Okno (`chat-media.js`) bierze treść z programu (`chat_video`,
`video_preview`) i odtwarza ją z adresu `blob:` (CSP `media-src`): schemat własny programu nie działa w GStreamerze
WebKitGTK, a adres sieciowy ominąłby pośrednika z ustawień. W pamięci okna zostaje do 6 filmów (96 MiB), poza nimi
tylko klatka. Uwaga: WebKitGTK 2.54 zakleszczało całe okno, gdy wyciszony film był poza widokiem (sam wstrzymuje
wtedy obieg) – na Linuksie filmów nie wyciszamy, a w pętli grają tylko te bez dźwięku.
Podglądy odnośników w tekście obejmuje ta sama opcja co podgląd obrazków; obok pliku przysłanego przez sieć (podgląd
z wtyczki) drugiego podglądu nie ma. Zdjęcie (`camera.js`): kamera z ustawień „Kamera i mikrofon”; na Linuksie klatki
JPEG z GStreamera (`MediaTest::photo`, komendy `camera_photo_*`, adres klatek `/photo` tylko dla okna rozmów), bo
okno rozmów ma w WebKitGTK zgodę na sam mikrofon. Kamera gaśnie po zrobieniu zdjęcia, zamknięciu okna, przejściu
programu w tło i na początku rozmowy.

Powiększenie i pobieranie obrazków (ponad wzór, 2026-12-19, prośba użytkownika): obrazek w dymku (podgląd odnośnika
z serwera plików, `{image:…}` i `{media:…}` sieci wtyczek) otwiera się kliknięciem na całe okno (`#image-viewer`,
dopasowany do okna; kliknięcie obrazka – rozmiar rzeczywisty z przewijaniem; tło, ✕, Esc albo Wstecz – zamyka).
W rogu obrazka ⤓ jak przy wiadomości głosowej (karta odnośnika ma już „Pobierz”, więc tam ⤓ tylko w powiększeniu):
plik z odnośnikiem – `file_download`, obrazek z pamięci programu – `chat_file_save` (kopia do folderu odebranych
jako `obrazek-<8 znaków skrótu>.<rozszerzenie>`, na telefonie dalej do systemowych Pobranych; tylko nazwy nadane
przez rdzeń – test `stored_chat_file_accepts_core_names_only`).

Galeria (2026-12-19, prośba użytkownika): sieci i XMPP wysyłają każdy obrazek osobną wiadomością, więc okno łączy
kolejne wiersze z samym obrazkiem (`{media:…}` obrazka, `{image:…}`, odnośnik do obrazka przy włączonych podglądach;
bez cytatu, stylów i wycofania) tego samego kierunku i nadawcy, do 90 s od poprzedniego, w jeden dymek pierwszego
wiersza: duży obrazek, ‹ › (i przesunięcie palcem), licznik „2 / 4”, ⤓ bieżącego obrazka, miniatury. Kliknięcie –
powiększenie z ‹ ›, ←/→ i licznikiem; galeria idzie za nim. Archiwum bez zmian (wiersze osobno). Menu wiersza
(odpowiedź, wycofanie) dotyczy pierwszego obrazka grupy.
Gesty powiększenia (2026-12-23, `chat-viewer.js`): na ekranie dotykowym szczypanie i podwójne stuknięcie zmieniają
skalę, palec przesuwa powiększony obrazek, przy dopasowanym ruch w bok zmienia obrazek, a w pionie zamyka. Kliknięcie
palcem nie przełącza „rozmiaru rzeczywistego” – kolidowałoby z podwójnym stuknięciem; mysz działa jak wcześniej.
Miniatury galerii (2026-12-19, zgłoszenie: zawieszenie przy 25 obrazkach na Linuksie): wcześniej każda miniatura
ładowała pełny obrazek (`data:` do 8 MiB przez IPC, dekodowanie w pełnym rozmiarze), a `chat_image`/`chat_media`
były komendami synchronicznymi (wątek główny). Teraz pasek woła `image_thumb` (`kind`: `media` / `image` / `url`
z `account`; inne źródło – błąd, test `thumb_source_only_known_kinds`) dopiero dla miniatur widocznych w pasku
(IntersectionObserver); program dekoduje obrazek w wątku puli (`hejka_core::shrink::thumbnail`, limity dekodera
jak przy zmniejszaniu, test `thumbnail_small_jpeg_keeps_aspect`), najwyżej dwa naraz, i oddaje JPEG o dłuższym
boku 160 px. Błąd miniatury – pełny obrazek. Do czasu pokazania obrazka jego miejsce ma animację ładowania
(klasa `loading`; bez ruchu przy `prefers-reduced-motion`).

Album (program 0.9.10, prośba użytkownika): sieć wtyczki z funkcją `image-album` (wymaga `images`; sprawdza
`hejka-theme`) dostaje kilka obrazków wysłanych naraz formą „Obrazek” jednym zdarzeniem `send-images`
(`to` albo `room`, `images` – 2 do 10 obrazków `{ name, type, data }`, każdy sprawdzony jak w `send-image`: do
1 MiB, PNG/JPEG/GIF/WebP po treści; zła liczba, nie-obrazek, zły adres – błąd sesji, test `api3_image_album`).
Okno „Forma doręczenia” wysyła obrazki partii komendą `file_send_images` (`album` w `file_upload_info`), resztę
plików jak dotąd; program zapisuje kopie w pamięci obrazków i dodaje jeden wiersz rozmowy ze znacznikami
`{image:…}` jeden po drugim. Okno rozmowy pokazuje wiersz z samymi znacznikami kilku obrazków (także odebraną
wiadomość z kilkoma obrazkami, np. GG) jako galerię; może on dołączyć do sąsiedniej grupy pojedynczych obrazków.
Sieć bez `image-album` albo jeden obrazek – osobne `send-image`.

Limity i kolejka (2026-12-19, decyzja użytkownika po sprawdzeniu oryginalnego GG – bez limitu liczby obrazków):
odbiór do 10 obrazków w akcji `message` (`MAX_IMAGES`, wcześniej 4; akcja wtyczki do 6 MiB, więc wtyczka dzieli
większe wiadomości na kolejne – dodatek GG 3.17.0 po 10 obrazków i 4 MiB, dla programu ≤ 0.9.9 po 4 i 1400 KiB).
Wysyłka: `send-images` razem do 4 MiB (`MAX_ALBUM_BYTES`); okno „Forma doręczenia” dzieli obrazki na kolejne
albumy (do 10 sztuk i 4 MiB) wysyłane po kolei. Partia do 50 plików (`MAX_BATCH`, wcześniej 10 – nadmiar
odrzucany); wysyłki na serwer plików czekają w kolejce (2 naraz, semafor), formy doręczenia wtyczek też
(`upload_queue`, 2 naraz, do 200 czekających; przerwanie w oknie transferów usuwa z kolejki).

Obrazki doładowywane (program 0.9.11, prośba użytkownika – „najpierw wiadomość z kroplą, potem zdjęcie”, jak
w oryginalnym GG): klient GG na Androida pokazuje tekst wiadomości od razu, prosi o każdy zapowiedziany obrazek (do
1 MiB, bez limitu liczby) i dokłada obrazek, gdy przyjdzie. W API wtyczek: akcja `message` od rozmówcy z `id`
niesie `images_wait` (do 256 nazw, `MAX_WAITING`), a treść znaczniki `{image-wait:<nazwa>}` (brakujące – na
końcu; spoza listy – tekst `[obrazek …]`; bez `id` albo z `sent` – błąd). Akcja `message-images` (`from`, `id`,
`images` – do 10 obrazków jak w `message`, `missing` – nazwy, które nie przyjdą) zapisuje obrazki i daje zdarzenie
`ImagesFilled`; model (`change_line`) i archiwum (`Amend::Fill`) zamieniają znaczniki funkcją
`hejka_core::media::fill_waiting` – obrazek `{image:…}` albo „[obrazek niedostępny]”, bez znaku poprawki. Okno
rozmowy rysuje w miejscu znaczników oczekujących kafelki z pulsującą kroplą (`waitNode`, bez animacji przy
`prefers-reduced-motion`); wiersz z nierozstrzygniętym znacznikiem starszy niż 5 minut (program zamknięty
w trakcie) – napis „[obrazek niedostępny]”. Podgląd, powiadomienie, dymek: „[obrazek]”
(`image_marks_as_text`). Testy: `api3_images_wait`, `waiting_images_filled`, `modern_message_events_change_lines`,
`server_archive_ids_order_and_sync_point`. Dodatek GG 3.18.0 korzysta z tego przy programie ≥ 0.9.11 (starszy –
wiadomość wstrzymana jak dotąd) i prosi o wszystkie obrazki wiadomości (granica biblioteki gadu: 256 obrazków,
64 MiB naraz). Zrywanie połączenia przy wysyłaniu wielu obrazków: klient GG na Androida własne obrazki wysyła
przez Dysk GG (kolejka, 2 wysyłki naraz), Hejka – jak klienci GG na komputer – zapowiada je w wiadomości
i odsyła dane na prośbę odbiorcy porcjami po 1900 B; wszystkie porcje kilku obrazków naraz (tysiące pakietów)
serwer brał za zalew. Biblioteka gadu odsyła je teraz kolejką: 8 pakietów co 250 ms (ok. 60 KB/s).

Tekst `{media:…}` zamiast obrazka (poprawka 2026-12-19, zgłoszenie użytkownika): okno pokazywało obrazek tylko dla
kontaktu sieci z wczytanej listy sieci (`protocol_list`); wiersz wyrysowany przed nią albo w czasie ponownego
uruchamiania wtyczki zostawał tekstem. Znacznik nadaje tylko rdzeń, więc rozpoznawany jest bez listy sieci,
a po jej wczytaniu rozmowa rysuje się od nowa (obrazki `{image:…}`).

Pliki `media` w konferencjach i historii (2026-12-23, od 0.9.24; wcześniej tylko w `message`). Sesja zamienia odnośniki na
znaczniki `hejka_core::media::MediaMark`: `{media:<plik>}`, gdy program zna już adres, albo `{media-wait:<SHA-1
adresu>.<image|audio>}`. Zostają one poza treścią (`MessageExtra::media`, `HistoryLine::media`), a model robi z nich osobne
wiersze pod wiadomością – jak dotąd w rozmowach prywatnych, więc galeria, zapis i odtwarzacz działają bez zmian, a poprawka
treści nie gubi obrazków. Bieżące pobiera sesja od razu (plik trafia do archiwum po pobraniu, z czasem wiadomości), zaległe
i ze strony historii – gdy okno pokaże zastępnik (`IntersectionObserver` → `chat_media_load` → `media-load`), bo strona ma do
100 pozycji po 4 pliki do 16 MiB. Koniec pobierania to `Event::MediaReady`, zwykła zmiana wiersza. Obok kopii leży
`media/<SHA-1 adresu>.link` z nazwą pliku – ten sam adres nie pobiera się ponownie, a samego adresu (bywa podpisany) na dysku
nie ma. Znacznik wpisany przez rozmówcę zostaje tekstem (`plain_media_mark`: niewidoczny łącznik po klamrze).
Tą samą drogą idzie `message` bez treści i własna z innego klienta (`host.message_media`), ale jej pliki sesja pobiera od razu,
także zaległe – prywatnych jest mało, a bez pobrania nie trafiłyby do archiwum. Wiadomość z treścią i `media` od rozmówcy
zostaje na starej drodze (`chat_media`, osobny wiersz po pobraniu), bo okno łączy wtedy adres z kopią w jeden dymek (GG).

Dysk GG – odnośnik `https://www.gg.pl/dysk/<id>/<nazwa>` (prawdziwy serwer, 2026-12-13): bezpośredni plik
`https://p.gg.pl/p/d/<id>/<nazwa>` bez ciasteczka daje 403 `{"errorMsg":"publink managed page not visited"}` –
strona pliku ładuje ramkę `https://p.gg.pl/p/c/<id>/<nazwa>` (`edbox_cookie_path`), która ustawia ciasteczko
`<id>=1`; samo to ciasteczko wystarcza (bez odwiedzenia). Dlatego odebrane głosówki nie pobierały się
(do 0.8.8 / 3.14.2) – od programu 0.8.9 odnośnik `media` może nieść `cookie` (jedna para `nazwa=wartość`, znaki
tokenu, do 256 bajtów; test sesji `api3_message_media`), dodatek GG podaje `<id>=1`.

### Odnośniki do konferencji i odczyt poza programem (od 0.9.27, 2026-12-24)

- Zakres `room` w `styles` podaje identyfikator konferencji, nie adres: program dokleja domenę sieci konta, więc wtyczka
  nie skieruje kliknięcia do innej sieci ani na inne konto. `message` i `time` są dozwolone tylko razem z `room`.
- Archiwum dalej trzyma sam tekst; wyjątkiem są zakresy `room` (`Entry.rooms`), bo bez nich nazwa po ponownym otwarciu
  rozmowy przestawałaby prowadzić do konferencji. Zmiana albo wycofanie wiadomości usuwa je.
- Akcja `news-read` oznacza tylko wpisy tej samej wtyczki, źródła i konta; program nie odsyła zdarzenia, więc nie ma
  pętli między dwoma klientami sieci.

### Braki Discorda w API wtyczek (od 0.9.26, 2026-12-24)

Ponad wzór; bez nowych nazw w `protocol.features` (wtyczka patrzy na `host.version`), więc starszy program po prostu pomija pola
albo odrzuca nieznaną akcję. Ankieta to **dane**, nie HTML: `hejka-core/src/poll.rs` sprawdza pytanie, odpowiedzi
i liczniki (granice jak w tabeli SDK), a okno rysuje kartę w miejscu treści; treść wiadomości zostaje zwykłym tekstem, żeby
archiwum, powiadomienia i starsze programy nie traciły wiadomości. Zła ankieta nie gubi wiadomości (wpis w dzienniku
wtyczki). Głos wraca jako `poll-vote`, a własny głos okno zaznacza od razu. „Pisze…” w konferencji działa w obie strony,
ale własny stan program wysyła tylko do pokoi, których `room-joined` miało `typing: true` – sieć bez takiej zdolności nie dostaje
zbędnych zdarzeń. `open-file` z `transfer` zostawia plik w programie (wtyczka dostaje numer wysyłki, bez ścieżki i bez treści,
a `http-request` użyje go jako `file`); okno wyboru nadal wolno otworzyć tylko do 60 s po poleceniu użytkownika i raz na
polecenie – świadomie nie poluzowano, to ochrona przed wtyczkami, dlatego dodatek pyta o plik przed opisem i przed poleceniem
bota. `forum` w drzewie kanałów wchodzi jak pokój (`room-join`); `room-left` bez `reason` to ciche wyjście. Prawdziwe konto
i telefon niesprawdzone.

### Własne okna konta wtyczki (od 0.9.30, 2026-12-25 – własne)

- Sieć z sekcją `account` w opisie pokazuje własne okno dodania, rejestracji, edycji, zmiany hasła albo usunięcia konta;
  pozostałe okna zostają programu. Okno jest zwykłym widokiem wtyczki w osobnym oknie, a okno programu czeka na jego
  zamknięcie. „Zmień hasło” i „Zmień hasło na serwerze…” otwierają to samo okno wtyczki.
- Nowe albo rozłączone konto obsługuje sesja konfiguracji: osobna instancja modułu z tymczasowym magazynem, bez dostępu
  do rozmów i kontaktów. Konto łączy się dopiero po zamknięciu okna, żeby dwie sesje nie pisały do jednego magazynu.
  Zmiany w magazynie przechodzą na konto tylko po zapisie.
- Zapis i usunięcie wymagają przycisku klikniętego w tym oknie (raz na kliknięcie). O usunięcie program pyta zawsze
  sam. Gdy wtyczka zawiedzie albo nie pokaże okna w 10 s, program proponuje własne.

### Stany rozmów sieci wtyczki, znikanie, role (od 0.9.34, 2026-12-26 – własne)

- Konto sieci z sekcją `chat_state` ma w menu „Wycisz”, „Ukryj” i „Usuń u mnie” – tylko te, które sieć uzgadnia między
  urządzeniami. Sieci bez tej sekcji i konta Jabber działają jak dotąd.
- **Wyciszona:** bez dźwięku, dymka i otwierania okna; prywatna nadal liczy nieprzeczytane, w pokoju bez licznika wzmianek.
  Prośba o uwagę to tylko wiersz, propozycja pliku przychodzi bez dźwięku, rozmowy głosowe dzwonią.
- **Ukryta:** znika z „Powiadomień”, liczników, plakietki, „Moje” na telefonie i szuflady rozmów. Widać ją w „Ukryte
  rozmowy (N)” pod listą „Powiadomień” z przyciskiem „Przywróć”; wraca sama po nowej albo wysłanej wiadomości, nie po historii.
- **Usunięta u mnie:** znika z okna i archiwum bez śladu, w odróżnieniu od wycofania u wszystkich.
- Bez połączenia te trzy zmiany kończą się błędem, bo sieć by się o nich nie dowiedziała. Przypięcie działa, ale zostaje lokalne.
- **Znikające:** program usuwa wiadomość z okna i archiwum po terminie podanym przez sieć (sprawdza co 3 s, po błędzie
  ponawia po minucie). Zapisane obrazki zostają na dysku. Sieć może podać termin
  także później – własnej wiadomości wysłanej z programu albo wierszowi już zapisanemu (akcja `message-expires`).
- **Role:** polecenia z `command_roles` widać tylko przy pasującej własnej roli w konferencji; program sprawdza to także
  przy wykonaniu. Plik wysłany w konferencji ma jej nazwę i nadawcę, a obrazek trafia do niej, nie do rozmowy z osobą.

## Sieć GG – dodatek z wtyczką WASM (wzór: wtyczka sieci GG z AQQ 3.0, `GGNet.dll`)

AQQ 3.0 obsługiwało GG wbudowaną wtyczką `GGNet.dll` (`System/Shared/Plugins64/`): protokół GG 11, program
przedstawiał się jako „Gadu-Gadu Client build 11.0.26.8983”, konto GG zakładało się w ustawieniach wtyczki,
a kontakty GG trafiały na wspólną listę obok kontaktów Jabber. Hejka odwzorowuje to dodatkiem „Sieć GG” (paczka
`.hjk`): protokół w osobnym repozytorium `Hejka-GG` (od 2026-12-09; wcześniej `crates/hejka-gg`), skompilowany
do `gg.wasm` i uruchamiany przez wykonawcę WASM w rdzeniu (`crates/hejka-wasm`, `wasmi`; decyzja w PLAN,
„Otwarte decyzje”). Test okna: `tools/screenshots.sh --addon ../Hejka-GG` (opis w `tests/hejka.json` dodatku; od 0.9.22).

**Nagrania i lista kontaktów (od 0.9.22).** Dodatek podaje w `addon.json` formaty nagrań (`voice`) – program wybiera
pierwszy pasujący do tego, co nagrał system, i przerabia tylko na `mp4-flat` – oraz polecenia listy kontaktów (`impexp`),
które okno „Import / Eksport kontaktów” pokazuje po wyborze konta GG. Program nie ma już niczego tylko dla GG.

**Wczytanie modułu (2026-12-22).** Skompilowany moduł jest wspólny dla kont sieci i kolejnych połączeń (rozpoznawany po
skrócie treści, w pamięci cztery ostatnio używane); stan wtyczki ma każda sesja osobno. Przy starcie programu moduły kont
z „Łącz przy starcie” kompilują się w tle, a łączenie rusza po kompilacji.

- **Podział pracy.** Wtyczka nie ma dostępu do sieci ani plików: robi tylko protokół (`Client::handle` – zdarzenie
  wejściowe → lista akcji, bez wejścia-wyjścia). Gniazda, TLS, proxy i weryfikację certyfikatów robi rdzeń
  (`hejka-xmpp::stream`, ta sama droga co XMPP), liczniki czasu – też rdzeń. Rdzeń pozwala łączyć się tylko
  z adresami z `addon.json` (`protocol.network`): dla GG `appmsg.gadu-gadu.pl:80` bez TLS (hub) i
  `*.gadu-gadu.pl` na portach 443, 8074 i 8443 z TLS (hub odpowiadał 2026-12-08 adresem
  `ggproxy-secure-old-20.gadu-gadu.pl:8443` – port 8443 dodany w wersji 1.1 dodatku). Duże konto (test prawdziwego konta 2026-12-08): pierwszy limit
  paliwa (0,5 mld ≈ 0,13 s) przerywał wtyczkę przy liście kontaktów – odczyt listy w jednym przejściu i limit
  5 mld na zdarzenie (wersja 1.3 dodatku); test 6000 kontaktów z opisami (`large_account_fits_the_fuel_limit`). Odebrane w menedżerze uprawnienie `network` = brak połączeń.
- **Połączenie.** Hub (`/appsvc/appmsg_ver11.asp?tls=1&fmnumber=…`) zwraca adres serwera; połączenie TLS, pakiet
  powitania z ziarnem, logowanie (pakiet protobuf, skrót SHA-1 hasła i ziarna), lista kontaktów (XML GG100
  spakowany zlib, do 4 MiB po rozpakowaniu, 10 000 kontaktów i 1000 grup), zgłoszenie listy do powiadomień o stanach, ping co
  60 s. Bez odpowiedzi serwera w 30 s – ponowienie po 5, 10, 30, 60, 120, 300 s; zły numer albo hasło – koniec
  bez ponawiania („Zły login lub hasło” jak dla XMPP). Pakiet ponad 1 MiB – zerwanie połączenia. Wpisany w koncie
  serwer (Ustawienia → Konta, „Serwer”) pomija hub; dozwolony tylko z TLS albo na tym komputerze (serwer testowy).
- **Konto.** Odstępstwo od wzoru: konto GG dodaje się w oknie „Nowe konto” (wybór „Sieć”, gdy włączona jest
  wtyczka sieci) i w Ustawienia → Konta, nie w ustawieniach wtyczki – Hejka ma jedno okno kont dla wszystkich
  sieci i magazyn haseł. Konto zapisane jak konto Jabber: identyfikator `numer@gg` i `protocol: "gg"`, hasło
  w `secrets.json`. Numer sprawdza rdzeń według opisu sieci (`login`: tylko cyfry, do 10 znaków, zera na początku pomijane, sam ciąg zer – odmowa). Konto wtyczki usuniętej albo wyłączonej się nie łączy („wtyczka sieci … jest wyłączona”).
- **Stany.** GG ma mniej stanów niż Jabber: „Oddalony” i „Nieobecny” Hejki → „Zaraz wracam” GG, „Nie przeszkadzać”
  → „Nie przeszkadzać”, „Poszukuję rozmowy” – wprost; opis do 255 bajtów (przycinany na granicy znaku).
  „Niewidoczny” (dodatek 2.0) – wprost; Hejka pokazuje go w menu stanów konta tylko dla sieci, które go
  deklarują (`protocol.invisible`, API 2), konto Jabber go nie ma (polecenie kończy się komunikatem). Z sieci:
  „Zaraz wracam” → „Oddalony”. Od dodatku 3.4 menu stanów konta GG ma tylko stany sieci (`protocol.states`:
  Połączony, Wolny | Oddalony, Nie przeszkadzać | Niewidoczny, Rozłączony – jak menu wzoru, bez „Nieobecny”);
  „Nieobecny” z menu wszystkich kont albo autostanu dodatek dalej zamienia na „Zaraz wracam”.
- **Wiadomości.** Wysyłane jako HTML GG (tekst ze znakami ucieczki) z tekstem zwykłym; przychodzące – tekst
  zwykły, a gdy go brak, HTML zamieniony na tekst (znaczniki usunięte, encje rozwinięte). Wiadomości wysłane
  z innego programu na tym samym numerze (pakiet „własna wiadomość” – pole nadawcy to odbiorca) trafiają do
  rozmowy i archiwum jako własne (`message` z `sent`). Wiadomość zaległa – starsza o ponad 2 s od czasu serwera
  (podawanego przy logowaniu i w odpowiedzi na ping) – dostaje czas wysłania (`time`). Stan pisania – w obie
  strony.
- **Edycja listy (dodatek 2.0).** Lista GG to jeden dokument XML na serwerze z wersją. Dodanie, zmiana nazwy
  i grup, usunięcie i blokada zmieniają w nim tylko swój kontakt (brakujące grupy powstają; pola, których Hejka
  nie zna – telefony, e-maile, ustawienia innych programów – zostają) i wysyłają całą listę z wersją, na której
  ją zmieniono. Serwer przyjmuje zapis (nowa wersja) albo go odrzuca, gdy lista zmieniła się w międzyczasie
  w innym programie: wtedy komunikat „…wczytano ją ponownie, powtórz zmianę” i świeża lista (bez automatycznego
  powtórzenia – zmiana mogłaby nadpisać cudzą). Kolejne zmiany w czasie zapisu czekają na potwierdzenie
  poprzedniego. Zmiana listy z innego programu (zawiadomienie o nowej wersji) – pobranie listy i różnica
  powiadomień o stanach. Dodanie i usunięcie kontaktu zgłasza go do powiadomień albo z nich wycofuje; kontakt
  zablokowany – powiadomienie rodzaju „blokowany”. Edycja przed wczytaniem listy albo bez połączenia – komunikat.
  Sieć GG nie ma próśb o dodanie (autoryzacji): kontakt dodaje się bez zgody drugiej strony.
- **Ikony i pasek stanu.** Wzór miał ikony stanów GG (słoneczko w kolorze stanu) przy kontaktach i ikonę sieci
  GG na pasku stanu z menu stanów; konto GG nie miało karty nad listą. Hejka: dodatek podaje własne ikony
  (`protocol.icons`; słoneczka rysowane od zera, bez grafik GG i AQQ), okna przypisują je kontaktom po domenie
  adresu (`…@gg`, atrybut `data-net` kropki stanu, arkusz ikon sieci ładowany z `protocol_list`). Na pasku stanu
  konto GG ma słoneczko; kliknięcie – od razu stany GG (z „Rozłączony”), „Stan widoczny tylko dla znajomych”
  (zaznaczane, `protocol.menu`, dodatek 3.4), „Zmień opis…”, „Zmień awatar…” (sieć z funkcją `avatar`, dodatek
  3.7), „Konferencja GG…”, strona konta, polecenia dodatku z menu Program („Aktywne sesje GG…”, import i eksport
  listy, „Losuj rozmówcę GG…”, zalogowana strona konta – rozszerzenie względem wzoru, którego menu ikony GG ma
  tylko stany, „Tylko dla znajomych” i opis; decyzja użytkownika 2026-12-11), ustawienia. Karta „Ja” pokazuje tylko konta Jabber (stan łączny, awatar, nazwa, zasoby); gdy są wyłącznie konta sieci
  z wtyczek – karty nie ma. Nowy interfejs telefonu z dolnym paskiem: pasek stanu zostaje tylko z ikonami sieci
  z wtyczek, a arkusz menu ma wybór konta także dla kont GG (stany i ikony GG); gdy arkusz dotyczy konta GG,
  pod stanami jest przewijany rząd poleceń sieci („Zmień awatar…” i polecenia dodatku). Okno „Dostosuj swoje
  awatary”: dla konta sieci wtyczki bez funkcji `avatar` „Zmień” i „Usuń” są szare.
- **Strony gg.pl.** Wzór miał okna rejestracji (`frmRegister`) i przypomnienia hasła (`frmPassReminder`)
  z osadzonymi stronami `login.gg.pl/register` i `…/przypomnij-haslo-gg`. Rejestracja GG wymaga dziś danych
  i potwierdzenia telefonem na stronie sieci, więc Hejka nie rejestruje sama: okno „Rejestracja w sieci GG”
  otwiera stronę rejestracji w przeglądarce systemu, a potem przyjmuje nowy numer i hasło i dodaje konto.
  „Nie pamiętam hasła…” (okno nowego konta, edycja konta) i „Moje konto na stronie sieci…” (menu słoneczka,
  edycja konta) – też w przeglądarce. Adresy są w opisie dodatku (`protocol.links`); okno podaje rdzeniowi
  tylko rodzaj strony. Adresy (sprawdzone 2026-12-11, dodatek 3.5.1): rejestracja
  `https://login.gg.pl/pl/register2/create-gg`, przypomnienie hasła `https://login.gg.pl/pl/password/remind`,
  „Moje konto” – `https://www.gg.pl/` (dawny `https://login.gg.pl/` daje 404). Osobnej statycznej strony konta
  sieć nie ma: hasło, dane i usunięcie konta są w ustawieniach klienta WWW po zalogowaniu na `www.gg.pl`
  (sprawdzone na kopii profilu przeglądarki z zalogowanym kontem, tylko odczyt). Zalogowana strona konta bez
  podawania hasła – tak jak w kliencie na Androida (`sessionToken` → `mobileauthorize`, niżej) – wymaga
  rozszerzenia API wtyczek (nagłówek `Authorization` z `IMTOKEN`), decyzja użytkownika.
- **Katalog publiczny (dodatek 2.1).** Wzór miał okno katalogu wtyczki GG (`TfrmCatalog`); nowe GG szukało przez
  API HTTP `api.gadu-gadu.pl` z OAuth (klucze oficjalnego klienta – Hejka ich nie używa). Hejka: pakiety sesji
  `PUBDIR50` (opis libgadu; pary „nazwa\0wartość\0” w CP1250, osoby rozdzielone pustym polem, do 100 wyników)
  w zwykłym oknie „Wyszukiwanie kontaktów” – dla konta GG okno widzi jedną usługę „gg” z formularzem rdzenia
  (numer, imię, nazwisko, pseudonim, miejscowość, rok urodzenia albo przedział, płeć, tylko dostępni); wyniki
  z numerem, pseudonimem, imieniem, miejscowością, rokiem i stanem, „Dodaj kontakt”. Brak odpowiedzi w 15 s albo
  zerwane połączenie – komunikat. Serwery GG 11 odpowiadają na `PUBDIR50` (sprawdzone 2026-12-11 numerem
  testowym – wyszukiwanie po numerze i wizytówka).
- **Awatary (dodatek 2.1).** Wzór i Pidgin: obrazek z `avatars.gg.pl/<numer>/s,big` przez HTTP, wersja (czas
  zmiany) – z danych kontaktu; wzór miał też `api.gadu-gadu.pl/avatars/` z OAuth. Hejka: atrybut `avatar`
  z pakietu `USER_DATA` (klient zgłasza cechę „avatar” przy logowaniu) → `avatar-hint` z wersją; program pamięta
  obrazek pod kluczem z adresu i wersji, więc pobiera go tylko po zmianie. Pobranie: najpierw `https://`, po
  błędzie `http://` (host `plain` w opisie dodatku – decyzja użytkownika), do 4 naraz, do 256 KiB; odpowiedź,
  która nie jest obrazkiem – kontakt bez awatara. W sieci GG sprawdzone 2026-12-11: wersja przychodzi
  w `USER_DATA`, obrazek z `avatars.gg.pl` się pobiera. Serwer testowy
  domyślnie nie zgłasza awatarów, żeby test okna nie łączył się z `avatars.gg.pl`.
- **Ustawienia i aktywne sesje (dodatek 2.2).** Wzór – karty „Ogólne” i „Aktywne sesje” ustawień wtyczki GG
  (`TfrmSets.lng`: „Pokazuj linki od nieznajomych”, „Powiadomienie o pisaniu”, lista innych klientów na numerze)
  i akcja „Tylko dla znajomych” (`Const.lng`). Hejka: pola ustawień dodatku w menedżerze wtyczek –
  „Pokazuj odnośniki od nieznajomych” (domyślnie wyłączone: w wiadomości od numeru spoza listy albo
  zablokowanego słowa zaczynające się od `http://`, `https://`, `ftp://`, `www.` zastępuje dopisek
  „[odnośnik ukryty – nadawca spoza listy]”), „Powiadomienie o pisaniu” (wyłączone – dodatek nie wysyła stanu
  pisania; odbiera dalej) i „Stan widoczny tylko dla znajomych” (flaga `0x8000` w `NEW_STATUS80` – logowanie GG 11
  niesie stan bez flag, więc dodatek wysyła stan z flagą zaraz po zalogowaniu i przy każdej zmianie). Inne sesje
  na numerze – z pakietu `MULTILOGON_INFO` (adres, czas logowania, nazwa programu; do 32 sesji, nazwa do 64
  znaków); polecenia w menu Program: „Aktywne sesje GG…” (od dodatku 3.1 okno wtyczki z tabelą: program,
  adres, czas logowania; „Tak” – wylogowanie innych) i „Wyloguj inne sesje GG”
  (`MULTILOGON_DISCONNECT` z identyfikatorem każdej sesji). Odstępstwo: wzór miał przycisk „Odśwież” – serwer
  sam przysyła nową listę po każdej zmianie, dodatek pokazuje ostatnią. Sprawdzone z serwerem testowym
  i w sieci GG (2026-12-11: dwie sesje Hejki i inne programy GG na numerze w tabeli).
- **API 3 (dodatki 3.0–3.4, 2026-12-11).** Funkcje sieci `typing`, `blocking`, `vcard` (wizytówka z katalogu
  `PUBDIR50`; zapis własnej – komunikat ze stroną konta), `rooms` (konferencje `CHAT_*`, ustawienie „Nie dołączaj
  automatycznie do konferencji GG”), `images` (obrazki `<img name>` w obie strony); limity (wiadomość 1989
  znaków, opis 255), odnośniki `gg:`, „Kopiuj → Numer GG”, znacznik przy wiadomości po potwierdzeniu serwera,
  okno „Aktywne sesje GG…” (3.1), stany sieci i „Stan widoczny tylko dla znajomych” w menu słoneczka (3.4).
  Prośby o uwagę GG 11 nie ma (komunikat); pliki GG (Dysk GG) – ☐: po logowaniu serwer przysyła `IMTOKEN`
  (0x8c, token usług HTTP), `ACCESS_INFO` (0x8f), `OPTIONS` (0x9b, klucze konta) i `EVENT110` (0x84,
  powiadomienia JSON), ale usługi Dysku GG nie opisuje libgadu, a pakietu pliku bez drugiej osoby nie widać.
- **Sprawdzenie w sieci GG (2026-12-11, numer testowy użytkownika, lista ponad 3600 kontaktów).** Test
  `real_account` repozytorium GG (ręczny, hasło tylko w środowisku procesu, wiadomości i obrazek tylko do
  własnego numeru, lista tylko czytana): logowanie przez hub i TLS, lista i stany kontaktów w limicie pracy
  wtyczki, stany własne z opisem, „Niewidoczny”, „tylko dla znajomych”, aktywne sesje, `SEND_MSG_ACK110` jako
  znacznik przy wiadomości i kopia w drugiej sesji, obrazek, `PUBDIR50`, awatar, eksport listy (ok. 1,2 MB)
  i jej ponowny import (nic nowego – bez zapisu) – wszystko działa. Konferencji nie sprawdzono (potrzebna druga
  osoba). Strony: rejestracja i przypomnienie hasła
  przekierowują na nowe adresy `login.gg.pl/pl/…`, „Moje konto” (`https://login.gg.pl/`) – 404 (od 3.5.1
  `www.gg.pl`, punkt „Strony gg.pl”); usuwanie i odtwarzanie listy – punkt „Lista GG” niżej; usługa kodu
  z obrazka starego GG (`register.gadu-gadu.pl/appsvc/regtoken.asp`) – 403, więc zmiana hasła GG tylko na
  stronie sieci.
- **Lista GG: import, eksport, usunięcie z serwera (dodatek 3.5, program 0.8.3).** Wzór: menu „Import/Eksport”
  programu z pozycjami wtyczki GG „Import kontaktów GG z pliku” (filtr „Listy kontaktów (*.xml *.txt)”),
  „Eksport kontaktów GG do pliku” (tekst GG 7 z nagłówkiem `GG70ExportString,;`) i „Usuń listę z serwera GG”;
  komunikaty `MsgImportDone`, `MsgExportDone`, `MsgListErased`, `MsgListEmpty`, a do „importu z serwera”
  i „eksportu na serwer” – `MsgImportDoneExt`, `MsgExportServerDone`. Hejka: te trzy polecenia w menu Program
  (polecenia dodatku); plik wybiera użytkownik w oknie systemu – wtyczka prosi akcją `save-file` / `open-file`
  (API 3), tylko po poleceniu użytkownika, i nie zna ścieżki. Eksport – XML GG 10 prosto z serwera, ze
  wszystkimi polami kontaktów (odstępstwo: tekst GG 7 traci grupy, telefony i pola innych programów; nazwa
  `kontakty-gg-<numer>.xml`); pusta lista – „Lista kontaktów GG jest pusta.”. Import – XML GG 10 albo tekst
  starszych GG (pola rozdzielone `;`, numer w 7. polu, grupy po przecinku; UTF-8 albo CP1250): kontakty spoza
  listy dopisane jednym zapisem (także zablokowane i grupy), obecne bez zmian; do pustej listy plik XML wchodzi
  w całości (odtworzenie kopii sprzed usunięcia ze wszystkimi polami). Usunięcie – po pytaniu z liczbą
  kontaktów i radą o eksporcie (odstępstwo: wzór nie pytał), pusta lista zapisana z wersją jak każda zmiana;
  komunikaty wzoru dopiero po przyjęciu zapisu przez serwer (odrzucony zapis – komunikat o zmianie w innym
  programie, bez komunikatu wzoru). „Import z serwera” i „eksport na serwer” wzoru przenosiły listę między
  listą programu a serwerem – w Hejce lista konta GG to zawsze lista z serwera, a każda zmiana od razu na nim
  ląduje, więc osobnych poleceń nie ma.
  - *Prawdziwy serwer (2026-12-11, numer testowy użytkownika, lista 3842 kontaktów, w tym 168 zablokowanych,
    XML 1 166 772 B; za zgodą użytkownika, z kopią listy przed usunięciem).* (1) Usunięcie wysyłało
    `REMOVE_NOTIFY` dla każdego kontaktu – przy tysiącach pakietów serwer zrywa połączenie, a usunięcie nie
    dochodzi do skutku. Od dodatku 3.5.2 duża zmiana listy (ponad 64 kontakty) idzie po zapisie jednym
    zbiorczym `NOTIFY105` (pusta lista – `LIST_EMPTY`); usunięcie potem przyjęte, serwer zwrócił pustą listę.
    (2) Zapis `USERLIST100` większy niż ok. 1 MiB XML (przed kompresją) serwer odrzuca odpowiedzią **0x13**,
    nieopisaną w libgadu (1 032 192 B przyjęte, 1 093 774 B odrzucone). Dodatek 3.5.2 przed zapisem usuwa
    puste `<Avatars></Avatars>` (serwer je odtwarza), a gdy to nie wystarcza – nie wysyła listy, podaje
    komunikat i wczytuje listę z serwera; każda inna odmowa zapisu też wczytuje listę ponownie. (3) Import
    pliku zawierającego wszystkie kontakty z listy (kopia sprzed usunięcia) zastępuje listę plikiem w całości.
    (4) **Odtworzenie się nie udało:** zapisy z kopii (10–3842 kontaktów, także w częściach) serwer potwierdza
    (`ACK`), ale lista zwracana później przez serwer ma 1 kontakt (po zapisie 10 kontaktów – 10). Serwer
    zastępuje XML własną postacią (puste awatary, inne grupy), więc lista ma po stronie serwera inne źródło –
    usługa listy kontaktów (`contacter.mpa.gg.pl`, z której korzystają nowe klienty GG) – a zapis
    `USERLIST100` jest dla niego tylko propozycją; prawdopodobnie inna sesja konta (klient GG zalogowany
    w tym czasie) albo sama usługa nadpisuje listę. Odtworzenie – przez import pliku w oficjalnym kliencie GG
    albo przez usługę listy z tokenem `IMTOKEN` (rozszerzenie API wtyczek, decyzja użytkownika). Wniosek dla
    programu: przed usunięciem listy GG eksport do pliku jest konieczny, a odtworzenie przez protokół – niepewne.
- **Porównanie z `GGNet.dll` (2026-12-11; teksty `Plugins64/Languages/GGNet/PL/*.lng`, napisy modułu).**
  - Menu stanów ikony sieci (`_StatesPopUp_*`, kolejność z kodu): Dostępny, Pogadam | Zaraz wracam, Nie
    przeszkadzać | Niewidoczny, Niedostępny | „Tylko dla znajomych” (zaznaczane), „Ustaw opis…” – Hejka: te same
    stany (nazwy programu), pozycja zaznaczana z ustawienia dodatku, „Zmień opis…”, a dalej „Konferencja GG…”,
    strona konta, polecenia dodatku (od 2026-12-11) i ustawienia konta.
  - Akcje wtyczki „Ustawienia GG”, „Konferencja GG”, „Katalog publiczny GG”: ustawienia – okno kont (konto)
    i menedżer dodatków (pola wtyczki); konferencja – menu ikony sieci (okno zaznaczania kontaktów, wzór
    `TfrmCreateChat`) i menu kontaktu; katalog – okno „Wyszukiwanie kontaktów” z usługą „gg” (wzór `TfrmCatalog`).
  - Okno ustawień wtyczki (`TfrmSets`): „Ogólne” (numer i hasło – okno kont; „Rejestruj nowy numer GG”,
    „Przypomnij hasło” – strony sieci, wzór `TfrmRegister`, `TfrmPassReminder`; „Więcej…” – pola dodatku),
    „Twój profil GG” (wzór 3.0.2.82: „Edycja profilu publicznego jest możliwa z poziomu zewnętrznej strony
    WWW” – Hejka do dodatku 3.6: zapis – komunikat ze stroną konta; od 3.7 zapis przez usługę katalogu, niżej),
    „Aktywne sesje” (okno wtyczki), „Zmień awatar” (wzór: tylko przez gg.pl – Hejka od dodatku 3.7: okna awatara
    programu, usługa awatarów), „Zmień aktualne
    hasło” i „Usuń konto na serwerze” – usługi GG z kodem z obrazka. Hejka: „Zmień hasło na serwerze…”
    i usunięcie konta GG pytają o otwarcie strony konta GG w przeglądarce (okno usuwania nie ma opcji serwera
    dla kont sieci z wtyczek); własna zmiana hasła w programie (API 3 `account-password`) – ✖, usługa GG
    nie działa (403).
  - Komunikaty `Const.lng`: rozłączenie przez serwer (`MsgDisconnected`) i zły numer/hasło – odpowiedniki
    w dodatku; import i eksport listy GG, usunięcie listy z serwera – dodatek 3.5 (punkt „Lista GG” wyżej).
- **Analiza klienta GG na Androida (2026-12-11; ustalone z analizy klienta GG 4.39.16.20776, pakiet `pl.gadugadu`,
  podpis GG Network – opis własny, kodu klienta w repozytoriach nie ma; surowe wyniki poza repozytorium,
  `/srv/build/gg-re/`).** Klient jest w całości w Javie/Kotlinie (bez bibliotek natywnych), protokół GG
  i usługi HTTP rozpoznane z nazw komunikatów protobuf i interfejsów usług HTTP. Ustalenia:
  - *Adresy usług.* Klient pobiera je po starcie z publicznego, nieuwierzytelnionego pliku konfiguracji
    (`https://configs.mpa.gg.pl/configs?platformType=mobile&platform=Android&…`, JSON `result.configs[0].apis`):
    hub (`appmsg.gadu-gadu.pl/appsvc/appmsg_mgg.asp`), Dysk GG (`drive.mpa.gg.pl`), lista kontaktów
    (`contacter.mpa.gg.pl`), katalog (`pubdir.mpa.gg.pl`), awatary (wysyłanie `avatars.mpa.gg.pl`, obrazki
    `avatars.gg.pl`), centrum logowania (`login.mpa.gg.pl`, token sesji `…/sessionToken/user,<numer>`),
    archiwum (`aol.mpa.gg.pl`), rozmowy, zaproszenia, ustawienia konta, podglądy odnośników (`peeks.mpa.gg.pl`)
    i strony WWW konta (`login.gg.pl/mobileauthorize?target=profile|restore|migration&code=<token>&userId=<numer>`,
    rejestracja `login.gg.pl/register2/create-gg`, przypomnienie hasła `login.gg.pl/account/remindPassword/` –
    oba z identyfikatorem klienta WWW w adresie). Zmiany hasła w kliencie nie ma (tylko strony WWW); starej
    usługi z kodem z obrazka klient nie używa.
  - *Token usług (`IMTOKEN`, 0x8c).* Komunikat protobuf z jednym polem tekstowym (token). Klient trzyma go dla
    konta (nowy token zastępuje stary) i dodaje do żądań HTTP usług GG nagłówek `Authorization: IMToken <token>`
    – **tylko po HTTPS** (po HTTP odmawia). Kluczy aplikacji ani OAuth do tych usług nie trzeba – wystarcza
    token z sesji protokołu. Bez tokenu usługi odpowiadają 401 (sprawdzone bez konta: Dysk, lista, awatary).
  - *Hejka – żądania usług z tokenem (program 0.8.3).* Wtyczki protokołowe dostały akcję `http-request` (API 3:
    metoda, nagłówki, formularz, plik z transferu programu, kod i nagłówki odpowiedzi); `Authorization` program
    przepuszcza tylko po HTTPS – jak klient GG, który tokenu po HTTP nie wysyła.
    Od 0.9.14 `save` (numer przyjętego odbioru pliku): treść odpowiedzi 2xx program zapisuje wprost do pliku
    odbioru zamiast oddawać ją wtyczce w base64 (dotąd limit 1 MiB) – odebrane pliki Dysku GG pobiera program,
    wtyczka dostaje tylko `saved` i `complete` i wznawia przerwane pobranie z `Range`.
    Do tego `open-url`/`open` (strona albo okno rozmowy po działaniu użytkownika) i w oknie wtyczki własne napisy
    przycisków i pole wyboru – okno losowania rozmówcy składa się z nich bez własnego HTML.
  - *Hejka – odpowiedzi wtyczki na polecenie nie przepadają (program 0.8.4, zgłoszenie „losowanie nie reaguje”,
    2026-12-11).* Okno kryteriów otwierało się na komputerze i telefonie (serwer testowy, oba menu – Program
    i słoneczko GG/arkusz – to ta sama komenda `plugin_command`), ale wszystko po „Losuj” (błąd usługi, limit,
    „nie znaleziono nikogo” po 30 s) dodatek mówi akcją `notify`: na telefonie to było tylko powiadomienie systemu
    (ikonka na pasku stanu przy programie na ekranie, nic – bez zgody na powiadomienia), na komputerze nic przy
    wyłączonych dymkach. Teraz `notify` wtyczki bez dymka albo przy programie na ekranie telefonu – pasek
    komunikatu w oknie głównym (tytuł i tekst w jednym wierszu: „Losowanie rozmówcy GG – …”). Przy tym dwie
    inne ciche porażki rdzenia: odrzucone żądanie HTTP wtyczki nie dostawało odpowiedzi (wtyczka czekała bez
    końca – losowanie odpowiadało już tylko „Losowanie już trwa”), a odrzucone okno (`dialog`, np. drugie okno
    konta), strona i okno pliku po kliknięciu zostawiały tylko wpis w dzienniku; teraz `http-response` z błędem
    i komunikat programu.
  - *Hejka – okno losowania z animacją i kartą z awatarem (program 0.8.4, dodatek 3.8.0, 2026-12-11).* Wzór
    (klient GG na Androida) po „Losuj” zmienia ekran na animację i potem kartę osoby ze zdjęciem; Hejka robi to
    w jednym oknie wtyczki, bez HTML wtyczki: przycisk „Losuj” ma `keep` (okno nie znika, czeka na następne okno
    dodatku), dodatek od razu podaje okno z `busy: "draw"` (animacja programu – taśma sylwetek pod ramką, kolory
    z akcentu skórki) i „Anuluj”, a po zdarzeniu `vegas/roulette_result` pobiera awatar osoby tym samym adresem
    co awatary kontaktów (`avatars.gg.pl/<numer>/s,big`; HTTPS, zapasowo HTTP; bez tokenu sesji – adres jest
    publiczny) i podmienia okno kartą (`card` + `image`). Awatar czeka najwyżej 8 s – potem karta z sylwetką
    programu. Anulowanie w czasie losowania – odpowiedź usługi i późniejsze zdarzenie pomijane; „Losuj
    ponownie” po anulowaniu, gdy żądanie jeszcze w drodze, czeka na to samo żądanie (bez drugiego do usługi).
    Limit, brak dopasowania i błąd – komunikat w tym samym oknie („Losuj ponownie”, „Zmień kryteria”,
    „Zamknij”), a nie powiadomienie. Czy `avatars.gg.pl` ma zdjęcia wylosowanych (osób spoza listy) i po HTTPS –
    do sprawdzenia numerem testowym.
  - *Hejka – karta losowania zostaje (2026-12-12).* „Rozmawiaj”, „Dodaj” i „Zaproś” (dodanie i zaproszenie) mają
    `keep`: dodatek podaje tę samą kartę ponownie i dopiero potem otwiera rozmowę albo okno dodania (zaproszenie –
    jak plakietka rozmówcy spoza listy). Odświeżone okno wtyczki nie wychodzi na wierzch, więc na telefonie
    rozmowa leży nad kartą, a Wstecz wraca do wylosowanej osoby; losowanie od nowa – tylko „Losuj ponownie”.
  - *Wysyłanie wiadomości głosowych (program po 0.8.7, dodatek po 3.14.0, 2026-12-12).* Klient GG na Androida
    nagrywa mikrofonem do pliku `<czas w ms>.m4a` (kontener MPEG-4, AAC, 44,1 kHz, 64 kbit/s, najwyżej 10 min)
    i wysyła go na Dysk GG jak plik, z metadanymi `{"node_type":"file","is_voice_message":true}` – odbiorca
    dostaje załącznik z `isVoiceMessage`. Hejka: przycisk mikrofonu na pasku rozmowy (nagrywanie w widoku –
    `MediaRecorder`, AAC w MP4, gdy system go ma, inaczej Opus), drugie kliknięcie zatrzymuje nagrywanie
    i pokazuje nad polem wpisywania pasek odsłuchu (odtwarzacz, „Wyślij”, „Usuń”; 2026-12-13), „×” w czasie
    nagrywania przerywa i usuwa. WebView zapisuje MP4 w kawałkach (pusty spis próbek, długość ~0 – klient GG
    pokazywał 0:00): przed wysyłką program przepisuje nagranie na zwykły MP4 (`hejka-core` `mp4_flat`,
    biblioteki `mp4` i `mp4-atom`); plik idzie zwykłą drogą wysyłki (`file_stage`, `file_send`) z `voice: true`, sieć wtyczki dostaje
    `file-send` z `voice`, dodatek GG ustawia znacznik nagrania w Dysku GG. Linux (WebKitGTK) – mikrofon
    w widoku domyślnie wyłączony: program włącza go w oknie rozmowy (skrzynka `webkit2gtk`) i zgadza się tylko
    na sam mikrofon; przycisk ukryty, gdy widok nie nagrywa.
  - *Losowanie jak klient GG (dodatek po 3.13.0, libgadu-rs, 2026-12-12).* Z kodu klienta GG na Androida:
    limit **40 s liczony od startu**, równolegle z żądaniem (było: 30 s od odpowiedzi) – po nim „Nie znaleziono
    dopasowania”, a spóźniona odpowiedź i wynik przepadają; wynik przyjmowany tylko z `roulette_id`
    z odpowiedzi (wynik, który ją wyprzedził, czeka i liczy się przy tym samym identyfikatorze); kod `appStatus`
    z treści – tylko przy odmowie 403 (201 limit, 202 konto zawieszone, 203 wersja, inny – „błąd <kod>”), inne
    kody HTTP – „błąd serwera <kod>”, 200 bez identyfikatora – też błąd. Przed losowaniem klient sprawdza
    ustawienie konta „wiadomości od nieznajomych” (`account-settings.mpa.gg.pl`, slot
    `mobile-settings-england`, `im_text_message`, odczyt przy otwarciu okna): wyłączone – pytanie „Aby rozmawiać
    z osobami spoza listy kontaktów, zezwól na przyjmowanie wiadomości od nieznajomych” („Zezwól” zapisuje `ON`
    i losuje, „Odmów” wraca do kryteriów). Karta osoby zablokowanej ma wiersz „Blokada” (klient – znak blokady
    zamiast zdjęcia). Bez odpowiednika: położenie (prywatność), monety i reklamy, losowanie potrząśnięciem,
    dźwięki, zgłoszenie osoby. Na prawdziwym serwerze – do sprawdzenia numerem testowym (zwłaszcza odczyt
    i zapis ustawienia).
  - *Dodawanie i zaproszenia jak klient GG (dodatek po 3.13.0, 2026-12-12).* Klient GG przy dodaniu numeru
    zawsze pyta katalog (`pubdir…/persons/user,<numer>`): 404 – „Nie ma takiego numeru w sieci GG”, kontakt nie
    trafia na listę; nazwa z katalogu tylko, gdy użytkownik nie wpisał własnej. Hejka tak samo przy „Dodaj
    kontakt” i „Dodaj i zaproś” (przyjęcie zaproszenia od innej osoby – bez sprawdzenia, nazwa z zaproszenia).
    Lista z więcej niż 9990 wpisami (kontakty i konferencje) – odmowa dodania („Za dużo kontaktów na liście…”).
    Odmowa wysłania zaproszenia – kod z `result.errorData.systemCode`: 4 „już wysłano”, 6 „nie możesz zaprosić
    samego siebie”, 24 „zablokował(a) cię”, 26 tygodniowy limit zaproszeń (z zachętą do GG Premium), 21 – bez
    komunikatu, inny – kod; bez kodu w treści – kod HTTP. Zaproszenie kontaktu z listy (klient – przycisk
    „Zaproś” na karcie kontaktu): Hejka – „Zaproś do znajomych” w menu kontaktu sieci z `invite` (zdarzenie
    `contact-invite`), dodatek pyta „<nazwa> otrzyma zaproszenie do Twoich kontaktów” (OK / „Bez
    zaproszenia”); okno „Dodaj kontakt” ma pole „Wyślij zaproszenie (<sieć>)” – `contact-add` z `invite: true`,
    zaproszenie po zapisie na liście. Karta losowania: „Dodaj” otwiera to okno, „Zaproś” zaprasza od razu (bez
    potwierdzenia – przycisk jest wyborem, okno potwierdzenia zamknęłoby kartę); klient GG na karcie ma tylko
    „Rozpocznij czat” i „Losuj ponownie” (dodanie i zaproszenie – z rozmowy).
  - *Zdarzenia, błędy, losowanie (ustalone 2026-12-11 przy dodatku 3.6).* `EVENT110` (0x84) klient potwierdza
    `ACK110` rodzaju **6** (numer z pola 2, pole 3 „zrozumiane” – wynik obsługi), dane JSON ma rodzaj 2, typ
    tekstowy w polu 4. `SrvError` (0x9f) – potwierdzenie rodzaju **5**. Odrzucenie DCC7: pakiet 0x22 = nadawca
    (4 B), identyfikator (8 B), powód 6. Błąd zaproszenia 0x47: identyfikator (8 B), numer (4 B), kod (4 B).
    Losowanie: formularz `gender` (1 – kobiety, 2 – mężczyźni, brak – wszyscy), `age_ranges[]` = „od,do”
    (16–120), opcjonalnie `lat`/`lng` (Hejka nie wysyła); odpowiedź 200 `result.roulette_id`, odmowa 403
    z `appStatus` (201 limit losowań, 202 konto zawieszone, 203 za stara wersja); wynik – zdarzenie
    `vegas/roulette_result` (`roulette_id`, `user`: `uin`, `age`, `gender`, `label`, `city`,
    `status_description`, `about_me`). Klient liczy „monety” za reklamy – limit po stronie serwera nieznany.
    Prawdziwy serwer (2026-12-11, numer testowy, trzy losowania): żądanie **bez położenia** i bez reklam
    przyjęte (200, `result.roulette_id`, `status` 0), zdarzenie z wynikiem przychodzi po kilku sekundach
    (te same `roulette_id`), ale **`uin` jest tekstem JSON** (`"uin":"…"`), `age` i `gender` – liczbami.
    Klient GG czyta pola przez `JSONObject.getInt` (tekst z cyframi też przechodzi). Dodatek 3.7.0 czytał
    tylko liczbę, więc każdy wynik kończył na „Nie znaleziono nikogo” (to był „dymek z błędem” w 0.8.3);
    3.7.1 czyta liczbę albo tekst z cyframi (`uin`, `age`, `gender`) i pokazuje kartę osoby. Uwaga dla
    wtyczek: program przepuszcza najwyżej jeden `notify` na sekundę – drugi w tej samej chwili przepada.
    Adres zgłoszeń nadużyć (`nemesis`) jest w konfiguracji, ale kod klienta go nie używa.
  - *Strona konta.* `POST` (pusta treść) na adres tokenu sesji centrum logowania z `IMToken` → JSON
    `result.token` (jednorazowy kod) → przeglądarka z `login.gg.pl/mobileauthorize?target=profile&code=…&userId=…`
    (zalogowana strona edycji profilu, bez podawania hasła). Hejka (dodatek 3.5.1) otwiera na razie statyczny
    `https://www.gg.pl/` (punkt „Strony gg.pl”); ta ścieżka – po rozszerzeniu API wtyczek (decyzja użytkownika).
  - *Pliki (Dysk GG).* Klient na Androida nie używa pakietów przesyłania plików GG 11: (1) `PUT
    https://drive.mpa.gg.pl/me/sfpfile/OUTBOX/<nazwa>` z treścią pliku (typ z rozszerzenia) i nagłówkami
    `x-gged-api-version: 8`, `X-Gged-Metadata` (zakodowany w adresie JSON `{"node_type":"file"}`, dla głosówek
    z `is_voice_message`), `X-Gged-Local-Revision: 0`, `X-Gged-Upload-Id` (liczba losowa); odpowiedź 200/201
    z nagłówkiem `X-Gged-Target-Path` (ścieżka pliku na Dysku), 507 – brak miejsca; (2) `PUT
    https://drive.mpa.gg.pl/me/publink` z nagłówkiem `X-Gged-Source-Uri` = zakodowane `/me/file/<ścieżka>` →
    nagłówek `X-Gged-Publink-Managed-Link` (publiczny odnośnik); (3) **odnośnik idzie zwykłą wiadomością
    tekstową**. Odbiór: wiadomości (`SrvText` i pokrewne) mają pole `attachments` (identyfikator, treść JSON:
    `type` link/image/video/file, `link`, `fileName`, `fileSize`/`fileSizeInBytes`, `directDownloadLink`,
    `image`, `title`, `ggdriveSavable`, `isVoiceMessage`) – podgląd, który serwer dokleja do odnośników.
    Stare zaproszenie do przesłania pliku (DCC7, pakiet 0x20) klient od razu odrzuca pakietem 0x22 (powód 6 –
    „wersja”). Pakiet `GG112TransferInfo` (`drive://`) w kliencie nie występuje.
  - *Logowanie.* Hub `appmsg_mgg.asp?tls=1&tls2=1&fmnumber=<numer>&version=<klient>` – odpowiedź
    „`<kod> <tls> <host[:port]> …`”, drugie pole `1` = TLS, port domyślny 8074. Serwer wita starym 0x01 albo
    protobufem `SrvWelcome` (0x9c: `seed`, opcjonalnie `magicKey`). Logowanie `CliLogin` (0x83) w odmianie
    mobilnej: strefa „pl”, numer, `hashAlgorithm` 5 i **hasło jawnym tekstem w TLS** (pole 35), odpowiedź
    `magicResponse` = `magicKey ^ seed ^ 0xFB15DEAD`, wersja i możliwości (64 bity), ostatni znany numer
    wiadomości, identyfikator instalacji, ustawienia powiadomień push, język. Odpowiedzi: `SrvLoginOkGeneric`
    (0x9d), `SrvLoginFailedGeneric` (0xb2: powód, numer, dane), stary 0x43 (powód). Po zalogowaniu lista do
    powiadomień jednym `CliNotify` (0xa2: flagi, kontakty numer+grupa) zamiast `NOTIFY105_*`; zmiana stanu
    `CliStatusChange` (0xa7). Dodatek loguje się wariantem GG 11 z libgadu (skrót SHA-1) – sprawdzone na
    prawdziwym serwerze, zmiana niepotrzebna; wariant mobilny to zapas, gdyby serwer wycofał skróty.
  - *Tokeny i odmowy logowania (z kodu klienta, 2026-12-11).* Pole `loginToken` (18) logowania klient
    zostawia zawsze puste – logowania tokenem zamiast hasła w kliencie nie ma; jedynym „nowoczesnym” tokenem jest
    `IMTOKEN` (`SrvAccessToken`, 0x8c) z sesji. Klient trzyma go dla numeru konta (nowy zastępuje stary),
    usuwa przy rozłączeniu, a żądanie usługi HTTP **czeka na token** konta, zamiast od razu zgłaszać błąd; bez
    tokenu albo po HTTP żądanie nie wychodzi. Na 401 klient nie ma osobnej obsługi (nie odświeża tokenu).
    Powitanie: na stare 0x01 klient odpowiada bez `magicResponse`, na `SrvWelcome` (0x9c) – z nią. Odmowa
    (0x43 – powód 4 B, 0xb2 – pole 1) kończy łączenie bez ponawiania i pokazuje powód: 1 – zły numer albo
    hasło, 3 – konto zablokowane, 5 – konto usunięte, -1 – problem z profilem („usuń profil i dodaj
    ponownie”), inne – „błąd logowania: <kod>”. Hejka (dodatek 3.8.0): powitanie 0x9c (ziarno do skrótu SHA-1
    i odpowiedź na klucz w polu 21 logowania), odmowy 0x43 i 0xb2 z tymi komunikatami i bez ponawiania (wcześniej
    dodatek ich nie znał: czekał do limitu czasu i ponawiał logowanie złym hasłem), żądania usług tuż po
    zalogowaniu czekają na `IMTOKEN` do 20 s (potem – i przy rozłączeniu – komunikat danej funkcji), nagłówek
    z tokenem dokładany przy wysyłce (zawsze najnowszy token).
  - *Lista i katalog z usług HTTP (Hejka – dodatek na bibliotece gadu, 2026-12-11).* Klient GG na Androida nie
    używa `USERLIST100` ani `PUBDIR50`: listę czyta z `contacter.mpa.gg.pl` (`GET /contactList/user,<numer>?
    groups=all&attributes=…`, w odpowiedzi `x-contactlist-version`, grupy `gid`/`name`/`type` i kontakty
    `cid`/`gids`/`attributes` z `aid`, `type`, `value`), zmienia ją punktowo (`POST` – nowe grupy z `gid` -1,
    nowe kontakty bez `cid`, nowe przynależności i atrybuty; `DELETE` z treścią – przynależności i atrybuty
    do usunięcia; 409 – lista zmieniona gdzie indziej), a zablokowani to grupa specjalna 1 „Ignorowani”.
    Katalog i wizytówki – `pubdir.mpa.gg.pl` (`/persons?…`, `/persons/user,<numer>`). Dodatek robi tak samo:
    po każdej zmianie czyta listę od nowa i wysyła programowi całą; lista powiadomień (`CliNotify`) idzie po
    każdym odczycie. Potwierdzenie zdarzeń JSON (`CliAck` rodzaju 6) ma zawsze „zrozumiane” – jak klient GG.
  - *Pakiety bez opisu w libgadu* (numery typu, protobuf): `CliMessageRead` 0x99, `SrvForwardedMessageRead`
    0x9a, `SrvMessageRead` 0xb1 (przeczytanie); usuwanie wiadomości – `CliTextDelete` 0xb1 i
    `CliConferenceTextDelete` 0xb2 od klienta, `SrvTextDelete` 0xb3, `SrvForwardedTextDelete` 0xb4,
    `SrvConferenceTextDelete` 0xb5, `SrvConferenceForwardedTextDelete` 0xb6 od serwera (pola: nadawca/adresat,
    `cid`, `mid`); flaga klasy 0x08000000 = „wiadomość usunięta”; `SrvError` 0x9f (rodzaj, numer pakietu,
    numery); `SrvAccountSettings` 0x9b (ustawienia konta – „OPTIONS”), `SrvEndpointControl` 0xad (dźwięki,
    czyszczenie okien), `SrvMedia`/`SrvForwardedMedia` 0xa9/0xaa (plik na Dysku: `fileId`, typ, rozmiar, czas
    trwania – głosówki), SMS 0xa3/0xa5, `CliPushSettings` 0xaf. Nazwane, ale nieobsługiwane: 0x32 „alias info”,
    0x35 „login ok caps”, 0x52 „conference kicked”, 0x53 „conference closed”, 0x54 „conference properties
    changed”, 0x94 „conference membership changed”, 0x95 „conference forwarded invite”.
  - *Konferencje.* Tworzenie protobufem `CliConferenceCreateInvite` (0xb0: numer, właściwości – pary
    nazwa/wartość, uczestnicy) – od razu z członkami (dodatek używa starego 0x47 + 0x90). Zaproszenie – stary
    0x90, wyjście 0x52, **usunięcie uczestnika 0x53** (id, numer, numer kontaktu, tekst), prośba 0x48 (id,
    numer). Odpowiedź 0x47 od serwera to **błąd** zaproszenia z kodem: 1 uprawnienia, 2 klient, 3 serwer,
    16 „brak wzajemnej znajomości” (zapraszany musi mieć zapraszającego na liście), 32 już zaproszony – dodatek
    dziś ten pakiet pomija. Zmiana składu `SrvConferenceMembership` (0x9e: kto, kto zmienił, rodzaj, czas,
    uprawnienie, wersja) – w kliencie „X dodał Y”, „X usunął Y”, „Y wyszedł”. Nazwa konferencji w kliencie to
    nazwy uczestników (dwóch, trzech, „i inni”) – jak w Hejce.
  - *Lista kontaktów, katalog, awatary przez HTTP (z `IMToken`).* Lista: JSON `contacter.mpa.gg.pl/contactList/
    user,<numer>` (`GET` z `changedFromVersion`, `POST` zmiany, `DELETE` z treścią; nagłówek
    `x-contactlist-version`), pakiet 0x5c (wersja listy) każe pobrać zmiany – klient nie używa
    `USERLIST100`. Katalog: wyszukiwanie `GET pubdir.mpa.gg.pl/persons?…` (wiek od–do, płeć, miasto; bez tokenu),
    wizytówka `GET /persons/user,<numer>`, **zapis własnej `PUT /persons/user,<numer>`** (pola formularza:
    nick, imię, nazwisko, urodziny, płeć, miasto, telefon, e-mail, www, wykształcenie, zawód). Awatar własny:
    **`PUT avatars.mpa.gg.pl/avatars/user,<numer>`** – treścią żądania jest sam obrazek (nie formularz
    wieloczęściowy), typ w `Content-Type` z rozszerzenia pliku, nagłówek `Accept: application/json`;
    usunięcie `DELETE` na ten sam adres; powodzenie – kod 2xx. Hejka: okno „Moje awatary” i edytor
    awatara działają także dla konta sieci wtyczki z funkcją `avatar` (zdarzenie `avatar-set`, dodatek GG 3.7).
    Profil w katalogu: odczyt `GET /persons/user,<numer>` (`Accept: application/json`, `Content-Language`)
    zwraca `{"result": {"status": 0, "users": [{…}]}}`; pola osoby bywają wprost albo w obiekcie
    `{"_content": …}` (klient czyta oba), obok pól formularza są pola liczone przez serwer (`id`, `label`, `age`,
    `status`, `statusDescription`, `avatarTimestamp`, `properties`) i dodatkowe (`about`, `postcode`, `street`,
    `country`, `company*`). Zapis `PUT` – formularz; ekran profilu klienta wysyła tylko część pól (`labelSrc`
    – 1 pseudonim, 2 imię i nazwisko jako nazwa; `nick`, `birth` w postaci `RRRR-MM-DDTgg:mm:ssZ` UTC, `gender`
    – 1 kobieta, 2 mężczyzna, `city`), pozostałe pomija (puste wartości nie idą) – czy serwer zastępuje cały
    profil, czy tylko podane pola, nie wiadomo. Hejka (dodatek 3.7) robi więc zapis odporny na oba warianty:
    zmienia tylko pola zmienione w oknie „Wizytówka” (względem danych, które okno dostało), przed zapisem zawsze
    czyta obecny profil i odsyła go w całości ze zmianami – pola liczone przez serwer pomija, pozostałe (także
    `birth`, `labelSrc` i nieznane) przepisuje bez zmian; nieudany odczyt albo nieoczekiwany format (inny
    `status`, brak osoby z tym numerem, pole złożone, za dużo pól) – komunikat „nic nie zmieniono”, bez zapisu.
  - *Rejestracja w kliencie* – przez centrum logowania (`/api/account` z hasłem, potem telefon, kod SMS
    i obrazek reCAPTCHA); Hejka zostaje przy stronie rejestracji w przeglądarce. Klient ma też klucze usług
    zewnętrznych (reklamy, wyszukiwarka GIF-ów, analityka) – w repozytorium ich nie zapisujemy i nie używamy.
- **Dodatek 3.16.0 (2026-12-16)** – przeczytanie i usuwanie wiadomości jak w kliencie GG: wiadomość przychodząca
  ma w programie identyfikator sieci (`mid`); potwierdzenie przeczytania od rozmówcy (0xb1) – znacznik
  „przeczytana” przy ostatniej własnej wiadomości o `mid` nie większym; przeczytanie w innym programie na tym
  numerze (0x9a) – rozmowa bez znacznika nieprzeczytanych (`read-elsewhere`); usunięcie przez nadawcę (0xb3 albo
  zaległa wiadomość z flagą 0x08000000 – klient GG pokazuje wtedy „Message deleted”) – wiersz znika (wycofanie
  jak w XMPP); usunięcie własnej z menu wiadomości (przy włączonym wycofywaniu) – `TEXT_DELETE` z `mid` i `cid`
  z potwierdzenia serwera (bez potwierdzenia – komunikat). Okno „Prywatność konta GG…” (polecenie na stronie
  dodatku) – przełączniki sekcji „Prywatność” klienta GG odczytane ze slotu ustawień konta, zapis tylko zmian.
  Obrazek z okna konferencji idzie do konferencji (dane dostaje każdy uczestnik, który poprosi).
- **Dodatek 3.24.0 – zestaw „GG12” (2026-12-22)** – nazwa robocza rozszerzonej obsługi, protokół to nadal GG 11.
  Formatowanie (pogrubienie, kursywa, podkreślenie, kolor) w obie strony jako odcinki na tekście, czarny to kolor
  domyślny i nie jest przekazywany. Starsze wiadomości z archiwum GG dopiero po przewinięciu rozmowy na górę
  (po 20), nic nie jest pobierane samo. Wiadomości konferencji mają identyfikatory sieci: usunięcie w obie strony
  i przeczytanie w innym programie; usunięcie uczestnika – z jego menu. SMS z bramki: od numeru GG w rozmowie,
  z telefonu jako powiadomienie, bo na numer telefonu nie da się odpisać z okna. Sprawdzone serwerem testowym,
  nie prawdziwym.
- **Dodatek 3.25.0 (2026-12-22, program od 0.9.21)** – SMS z telefonu otwiera rozmowę „SMS +<numer>” z wyłączonym
  polem pisania. W oknie konferencji widać, kto kogo dodał albo usunął; gdy ktoś wchodzi lub wychodzi sam, zostaje
  zwykły wiersz programu. „Wizytówka” pokazuje wiek, płeć, wykształcenie, „O mnie” i zdjęcia z galerii profilu
  (zakładka „Zdjęcia” dopiero z pierwszym zdjęciem). Własna wizytówka czeka na galerię, bo drugie wypełnienie okna
  skasowałoby wpisywane zmiany. „Archiwum GG…” w menu kontaktu: wyszukiwanie, pobranie całej historii do archiwum
  programu (powtórzenia pomijane; własne wiadomości po treści i czasie ±120 s) i usunięcie rozmowy z serwera po
  osobnym pytaniu. Archiwum programu wyłączone w ustawieniach – pobrane wiadomości nie są zapisywane. Sprawdzone
  serwerem testowym, nie prawdziwym.

## Sieć IRC – dodatek z wtyczką WASM (ponad AQQ; bez wzoru)

AQQ 3.0 nie ma sieci IRC; dodatek „Sieć IRC” (repozytorium `Hejka-IRC`, etap 9b PLAN) używa wyłącznie API 3
wtyczek protokołowych, a zachowanie dopasowuje do okien programu.

- **Konto:** login to nick (sprawdzany regułami IRC – zły nick kończy połączenie jak złe hasło), hasło
  opcjonalne – SASL PLAIN, gdy serwer ogłasza `sasl` z PLAIN, inaczej `IDENTIFY` do NickServ po powitaniu.
  Serwer i port z konta (TLS; bez TLS tylko na tym komputerze), domyślnie `irc.libera.chat:6697`. Zajęty nick
  przy logowaniu – do 8 prób z `_` na końcu (pokój i tak pokazuje nas pod loginem konta).
- **Identyfikatory:** nick i kanał to adresy programu `nick@irc` i `kanał@rooms.irc`; znaki spoza
  `[A-Za-z0-9_-]` jako `.` z dwiema cyframi szesnastkowymi (`a|b` → `a.7cb`, `##rust` → `.23.23rust`), `#` na
  początku kanału pomijany. Wielkość liter jak w IRC (`rfc1459`): wiadomość od `ALA` trafia do kontaktu `Ala`.
- **Lista kontaktów:** IRC nie ma listy na serwerze – dodatek trzyma ją w swoich danych (klucz
  `konto.<nick>`, do 500 kontaktów, razem z ignorowanymi i kanałami do powrotu, limit 16 KiB programu).
  Obecność: `MONITOR` (IRCv3) albo `ISON` co 60 s; nieobecność z `away-notify` i z odpowiedzi `301` na
  wiadomość.
- **Kanały:** konferencja programu otwiera się po końcu listy osób (`366`) z tematem kanału jako tytułem
  (temat pusty – nazwa kanału); dalsze zmiany tematu, wejścia, wyjścia, zmiany nicków na bieżąco. Wejście –
  polecenie „Wejdź na kanał…”, lista kanałów, zgoda na zaproszenie albo `/join` (program nie zna nazw pokojów
  sieci wtyczki, więc nie ma tu okna „Dołącz do pokoju”). Zamknięcie karty – `PART` i kanał zapomniany;
  wyrzucenie – komunikat z powodem. Kanały są wchodzone ponownie po połączeniu (ustawienie „Wracaj na kanały
  po połączeniu”, do 32).
- **Okna** (dodatek 1.4.0): od programu 0.9.20 „Lista kanałów” to widok, który zostaje otwarty – szukanie, do 500
  największych kanałów, kliknięcie wiersza = wejście, menu wiersza = wejście z hasłem; „Polecenie IRC” pokazuje
  odpowiedzi serwera na bieżąco (do ok. 3800 znaków na polecenie). Wejście z hasłem i zmiana nicka to okna
  dialogowe, bo widok nie ma pola hasła. Starszy program – same okna dialogowe.
- **Odpowiedzi i reakcje na kanałach** (dodatek 1.4.0; reakcje od programu 0.9.6, odpowiedzi od 0.9.14; serwer z `message-tags`): `msgid`,
  `+draft/reply` i `+draft/react` jak w rozmowach prywatnych.
- **Wiadomości:** do 12 wierszy po ok. 380 bajtów (miejsce na przedrostek nadawcy dokładany przez serwer),
  limit programu 4000 znaków; `/me` ↔ CTCP ACTION (w rozmowie jako tekst „/me …”); polecenia `/…` wpisane
  w rozmowie wykonuje dodatek (program pokazuje je w oknie jako wysłany tekst – rozmowa nie ma miejsca na
  komunikaty sieci); kody mIRC usuwane; wiersz spoza UTF-8 czytany jako Windows-1250 (gdy ma bajty 0x80–0x9F)
  albo ISO-8859-2. Brak potwierdzeń doręczenia – IRC ich nie ma.
- **Okno kanału** (dodatek 1.6.0, program 0.9.36): kanał wybrany w „Wejdź na kanał…” albo na liście kanałów otwiera okno
  po wejściu (akcja `open` z `room`); wpisane `/join`, powrót na kanały po połączeniu i starszy program – bez okna.
- **Konto bez hasła** (jak wyżej, `password: "optional"`): puste hasło nie blokuje połączenia. Gdy program nie odczytał
  magazynu haseł, konto się nie łączy, bo hasło mogło być zapamiętane.
- **Przeczytane** (dodatek 1.5.0): na serwerze z `server-time` i `draft/read-marker` przeczytanie rozmowy albo kanału
  wysyła `MARKREAD` z czasem ostatniej wiadomości (raz), a znacznik z serwera nie starszy od niej zdejmuje
  „nieprzeczytane” (`read-elsewhere`). Znacznik starszy, nieznany (`*`) albo uszkodzony – pominięty.
- **Granice danych:** wiersz serwera do 8703 bajtów (z tagami IRCv3; dłuższy – zerwanie i ponowne łączenie),
  do 15 parametrów; tekst użytkownika trafia do wiersza tylko jako oczyszczony ostatni parametr albo słowo bez
  spacji i przecinków – bez wstrzykiwania poleceń (test `injection_is_impossible`); hasło tylko w `AUTHENTICATE`
  albo `IDENTIFY`, nigdy w dzienniku. Odpowiedzi CTCP – do 5 na 90 s.

## Sieć EmLan – dodatek z wtyczką WASM (ponad AQQ; wzór protokołu – EmLanProto z Mirandy NG)

Czat w sieci lokalnej bez serwera (repozytorium `Hejka-EmLan`, etap 9c PLAN). Pierwsza wtyczka na sieci
lokalnej z API 3 (`protocol.lan`, SDK `docs/WTYCZKI.md`).

- **Konto:** login to nazwa, pod którą widzą nas inne komputery (do 40 znaków); hasła sieć nie ma – od programu 0.9.36 (dodatek
  1.5.1, `password: "none"`) okna konta o nie nie pytają, a konto łączy się bez zapisanego.
  Połączenie = gniazdo UDP i nasłuch TCP na porcie 34074 i rozgłoszenie z prośbą o stan. Port zajęty (inny
  program EmLan na tym komputerze) – stan „ponawianie” z powodem, próba co minutę.
- **Android:** Wi-Fi telefonu odrzuca pakiety rozgłoszeniowe, zwłaszcza przy zgaszonym ekranie, więc dopóki konto
  sieci z `protocol.lan` łączy się albo działa, program trzyma blokadę multicast (`LanLock`, uprawnienie
  `CHANGE_WIFI_MULTICAST_STATE`). Kosztuje to baterię; bez takiego konta blokady nie ma.
- **Kontakty:** identyfikator to adres IPv4 komputera (`192.168.1.20@emlan`), nazwa – z pakietu. Lista w danych
  dodatku (klucz `contacts`, do 200); wykryte komputery dodawane same (ustawienie „Dodawaj wykryte komputery do
  listy kontaktów”, domyślnie włączone – w Mirandzie dodaje się je z wyszukiwania). Komputer bez wieści przez
  22 s – niedostępny (po 20 s ponowne pytanie o stan, jak w Mirandzie).
- **Własne pakiety:** wtyczka nie zna adresów komputera – rozgłoszenie, które wróciło (te same bajty w ciągu
  5 s), oznacza nasz adres; pakiety z niego są pomijane (inaczej bylibyśmy własnym kontaktem).
- **Stany:** dostępny, chętny do rozmowy, zaraz wracam, nieobecny (NA), nie przeszkadzać (DND); Zajęty z Mirandy
  pokazywany jako „nie przeszkadzać”. Opis stanu = „wiadomość nieobecności” EmLan: odsyłana na prośbę; od
  kontaktu pobierana, gdy zmieni stan na inny niż dostępny.
- **Wiadomości:** UDP z potwierdzeniem – znacznik doręczenia w oknie rozmowy; do nieobecnego komputera –
  błąd wiadomości. Tekst w UTF-8 (Miranda – strona kodowa systemu; odbiór spoza UTF-8 jako Windows-1250).
- **Wyszukiwanie:** okno „Wyszukiwanie kontaktów” szuka wśród wykrytych komputerów po nazwie (pole nazwy albo
  pseudonimu, puste – wszyscy) albo adresie IP.
- **Pliki:** EmLan wysyła ofertę z listą nazw, a rozmiar każdego pliku podaje dopiero, gdy go zaczyna. Dodatek
  przyjmuje ofertę od razu (to tylko lista) i o każdy plik pyta osobno oknem „Przyjęcie pliku” programu
  („Odrzuć” = plik pominięty, nadawca przechodzi do następnego; pusty plik pomijany – program przyjmuje od 1 B).
  Wysyłany plik z okna rozmowy to oferta z jednym plikiem; odbiorca może wznowić od bajtu – dodatek czyta plik
  od początku i pomija porcje do tego miejsca. Przerwanie w „Transferach plików” zrywa całe połączenie EmLan.
- **Menu:** Program → EmLan: „Komputery w sieci…” (od programu 0.9.20 widok: nazwa, adres, stan, opis, tabela
  odświeża się sama, kliknięcie – rozmowa, menu wiersza – opis i dodanie do kontaktów; starszy program – okno
  z tabelą, w którym „Odśwież” rozgłasza prośbę o stan i pokazuje tabelę od nowa), „Odśwież listę komputerów”, „Rozmowa z adresem IP…” (adres w sieci
  lokalnej → okno rozmowy i prośba o stan do tego komputera); menu kontaktu – „Pobierz opis”.
- **Ikony:** stany sieci – kule stanów XMPP programu ze znaczkiem monitora w prawym dolnym rogu (rysowane
  skryptem `tools/icons.py` dodatku z `app/ui/icons/state-*.svg`); polecenia – własne ikony w stylu dodatku GG.
- **Szyfrowanie (1.4.0, między komputerami z dodatkiem od tej wersji):** Noise `IK` (X25519, ChaCha20-Poly1305,
  BLAKE2s; biblioteka `snow`). Klucz publiczny i możliwości idą przy nazwie (pole pakietu `0x49`, Miranda je pomija);
  uzgodnienie (`0x4A`) i koperty (`0x4B`) – UDP z ponawianiem do potwierdzenia i ochroną przed powtórzeniem, pliki –
  osobny kanał Noise w połączeniu TCP. Szyfrowane: wiadomości, sygnalizacja rozmów (z odciskiem DTLS mediów), pliki
  z nazwami i konferencje. Jawne zostają: nazwa, stan i opis stanu.
  Klucz prywatny i klucze komputerów są w magazynie konta (`store`, plik tylko dla właściciela – ta sama ochrona co
  `secrets.json`). Pierwszy klucz adresu jest zapamiętywany; zmiana niezweryfikowanego – ostrzeżenie w rozmowie,
  zweryfikowanego – wiadomości nie są wysyłane ani przyjmowane. Z komputerem, który raz szyfrował, nie ma powrotu do
  jawnego tekstu bez „Zapomnij klucz”. „Zweryfikuj komputer…” (menu kontaktu i wiersza) pokazuje numer 8×5 cyfr,
  taki sam na obu komputerach. Ustawienie „Wymagaj szyfrowania” odcina Mirandę i starsze dodatki. Uszkodzony magazyn
  kluczy nie jest nadpisywany – konto działa wtedy bez szyfrowania, z komunikatem.
- **Konferencje (1.4.0):** pokój `pokoj-<16 znaków>` bez serwera, do 20 osób, zawsze szyfrowany. Każdy uczestnik ma
  listę osób (klucz, adres, nazwa, wersja wpisu, stan); przy scalaniu wygrywa wyższa wersja wpisu, więc równoczesne
  zaproszenia się nie gubią. Osobę określa klucz – po zmianie adresu (DHCP) zostaje w pokoju. Wiadomość idzie do
  każdego osobno; nieobecny jej nie dostanie (nadawca widzi, do kogo nie dotarła). Każdy uczestnik może zapraszać.
  Pokoje wracają po ponownym połączeniu.
- **Kłódka (1.5.0, program 0.9.29):** dodatek podaje stan każdej rozmowy (tylko zmiany): szyfrowana, także
  z niezweryfikowanym komputerem (sam brak porównania numeru to nie alarm – mówi o tym podpowiedź), inny klucz niż
  zweryfikowany, bez szyfrowania. Kliknięcie przy kontakcie otwiera „Zweryfikuj komputer…”. Program trzyma kłódki do
  rozłączenia konta.
- **Rozmowy grupowe (1.5.0, program 0.9.29):** w konferencji do 4 osób; dodatek przekazuje w niej, zawsze
  zaszyfrowane, kto jest w rozmowie, i sygnalizację łączy, a media prowadzi program. Sprawdzone testami dodatku;
  w prawdziwej sieci lokalnej – nie.
- **Granice danych:** pakiet UDP do 65 507 B, pola z kontrolą granic, nazwy bez znaków sterujących; program
  przyjmuje pakiety i połączenia tylko z adresów prywatnych, łącza lokalnego i pętli zwrotnej, wysyła tylko na
  nie i na `255.255.255.255`, tylko na porty z `protocol.lan`.

## Sieć, certyfikaty, konto (wzór: `frmSSLCert`, `tsProxy`, `tsSecurity`, `tsHotKeys`)

- Certyfikat, który nie przeszedł weryfikacji, kończy próbę połączenia bez ponawiania; konto pokazuje powód
  („Certyfikat serwera nie jest zaufany: …”), a okno „Weryfikacja certyfikatu” (456×284) dane certyfikatu.
  „Mimo to połącz” ufa odciskowi SHA-256 do końca działania programu, „Dodaj certyfikat do zaufanych” zapisuje go
  w ustawieniach (`network.trusted_certs`, do 100); w obu przypadkach konto łączy się od nowa. Zaufanie dotyczy
  dokładnie tego certyfikatu (odcisk), nie serwera. Listę czyści się w Ustawienia → Bezpieczeństwo.
- Błąd wewnętrzny biblioteki w czasie próby połączenia (panika, np. w odczycie DNS) jest zwykłą przyczyną
  ponowienia („Błąd wewnętrzny połączenia: …” w podpowiedzi paska stanu) – nie kończy połączenia konta bez słowa.
- Proxy (HTTP `CONNECT`, SOCKS 5 z loginem, SOCKS 4a) – jedno dla wszystkich kont, działa od następnego połączenia.
  Hasło proxy jest w `secrets.json` (jak hasła kont), w oknie pole puste znaczy „bez zmian”.
- Zmiana hasła na serwerze (XEP-0077): Ustawienia → Konta → „Zmień hasło na serwerze…” (dwa pola). Zapamiętane hasło
  zmienia się dopiero po potwierdzeniu serwera; konto bez zapamiętanego hasła go nie dostaje. „Zmień hasło” zmienia
  tylko hasło zapamiętane w programie.
- Skróty klawiaturowe: strona z listą skrótów okien programu (bez zmiany przypisań). Skróty globalne
  (`Ctrl+Shift+F1/L/F2/F12` z AQQ działały w całym systemie) wymagają kodu dla każdego systemu – pominięte.
- Hasło profilu i blokada „Zabezpiecz” z `tsSecurity` – pominięte (patrz PLAN, etap 5).

### Niezawodność połączenia (ponad AQQ – etap 8b, część B, 2026-12-09)

AQQ 3.0 tylko odpowiadał na ping serwera; zerwane łącze (zwłaszcza w telefonie) wychodziło na jaw po długim czasie,
a wiadomości wysłane w tej chwili mogły zginąć. Hejka – ponad wzór, bez nowych okien i opcji:

- Ping przy ciszy (XEP-0199): po 90 s bez danych od serwera program sprawdza połączenie – prośbą o potwierdzenie
  Stream Management albo pingiem; brak odpowiedzi w 30 s = połączenie zerwane i łączenie od nowa (wcześniej
  domyślne 5 + 5 min biblioteki).
- Sieć telefonu (Android, 2026-12-28): program słucha systemu (`registerDefaultNetworkCallback`,
  `HejkaPushService.kt`). Powrót albo zmiana sieci (Wi-Fi ↔ komórkowa) – konto łączy się od razu, a połączone
  sprawdza łącze pingiem; bez sieci próby co 5 min zamiast co minutę (nie ustają, bo zgłoszenie systemu może być
  błędne). Dotyczy kont Jabbera; sieci z dodatków łączą się po swojemu.
- Stream Management (XEP-0198), gdy serwer go ogłasza: po chwilowym zerwaniu sesja wznawia się bez utraty stanu –
  lista kontaktów i pokoje zostają, konto na pasku pokazuje tylko „Łączenie…”, wiadomości wysłane w tym czasie
  idą z kolejki, a serwer dosyła te, które czekały u niego. Gdy wznowienie się nie uda (sesja wygasła), program
  łączy się od nowa i wysyła jeszcze raz wiadomości, których serwer nie potwierdził (odbiorca może dostać
  wiadomość dwa razy – cena braku zgubionych). Obejście błędu `tokio-xmpp` 6.0: odpowiedź `<failed/>` bez
  atrybutu `h` (dozwolona w XEP-0198, serwery tak odpowiadają po wygaśnięciu sesji) biblioteka odrzucała
  i w kółko próbowała wznowić nieistniejącą sesję – podsłuch strumienia (`hejka-xmpp/src/tap.rs`) dopisuje `h='0'`.
- Client State Indication (XEP-0352), gdy serwer ją ogłasza: okno główne schowane (zasobnik, zwinięcie) albo
  program w tle na telefonie = stan „nieaktywny” – serwer wstrzymuje mniej ważne strofy (obecności, stany
  pisania), co oszczędza transfer i baterię; powrót na ekran = „aktywny”. Stan przetrwa ponowne połączenie.
  `tokio-xmpp` nie wysyła nonz poza Stream Management – wstawia je podsłuch strumienia, zawsze między strofami.
- Konflikt zasobów (z testu na telefonie; od 2026-12-13 1:1 z AQQ 3): gdy serwer kończy połączenie, bo inne
  połączenie konta użyło tego samego zasobu, konto przechodzi w stan „Rozłączony” i nie łączy się od nowa
  (wcześniej oba programy wyrzucały się nawzajem bez końca). Wzór (AQQ 3.0.2.82, Ghidra, projekt `aqq3`): błąd
  strumienia `conflict` ustawia znacznik konfliktu i wywołuje zdarzenie rozłączenia z tekstem serwera; obsługa
  rozłączenia przestawia konto na „Rozłączony”, przy konflikcie wyłącza ponowne łączenie i – tylko gdy serwer podał
  tekst – pokazuje „Utracono połączenie z serwerem Jabbera.”, „Nazwa serwera:” i „Powód:” (z tekstem serwera; Prosody
  i ejabberd – „Replaced by new connection”). Zasób domyślny w AQQ jest stały (`AQQ`, pole „Nazwa zasobu” w
  ustawieniach zaawansowanych konta) – u nas `Hejka`. Pozostałe zachowanie wielu połączeń konta jest już zgodne
  z AQQ: kopia wiadomości wysłanej z innego połączenia trafia do rozmowy bez otwierania okna i zeruje
  nieprzeczytane, kopia odebranej – jak zwykła wiadomość (dźwięk, dymek); przeczytania między urządzeniami AQQ nie
  synchronizuje (XEP-0333/0490 – nie dodajemy).
- Sprawdzanie obecności w pokojach (XEP-0410): po 7,5 min ciszy w pokoju program pinguje własny adres w pokoju;
  odpowiedź „nie ma cię” (np. usługa pokojów się zrestartowała) = ponowne wejście z tym samym pseudonimem, bez
  historii; serwer bez pingu do uczestników albo chwilowo nieosiągalny – bez zmian.
- Powiadomienia push na Androidzie (XEP-0357 + UnifiedPush, 2026-12-16): Ustawienia → Ogólne → „Działanie w tle”,
  pole „Bramka powiadomień push” (adres usługi XEP-0357, domyślnie puste). Z bramką program rejestruje się
  w dystrybutorze UnifiedPush telefonu (np. ntfy), dostaje adres `https://…` i po każdym połączeniu konta Jabbera
  wysyła serwerowi `enable` (bramka, węzeł – 32 znaki skrótu SHA-256 adresu i konta, adres UnifiedPush w polu
  `endpoint` formularza `pubsub#publish-options` – umowa z bramką, XEP-0357 zostawia ją bramce). Tryb konta sam:
  serwer przyjął `enable` – powiadomienia push (konto nie trzyma usługi pierwszoplanowej, stałe powiadomienie
  „Połączono” znika, gdy wszystkie konta mają push); inaczej stałe połączenie jak dotąd. Strona pokazuje tryb
  każdego konta z powodem (brak bramki, brak dystrybutora, serwer bez XEP-0357…). Powiadomienie od dystrybutora
  budzi program: rdzeń pinguje serwery kont z push (zerwane łącze – wznowienie sesji XEP-0198 i wiadomości z kolejki
  serwera jako zwykłe powiadomienia); proces zamknięty przez system – powiadomienie „Nowe wiadomości – dotknij, aby
  odebrać”. Treść od bramki nie jest czytana. Publicznej bramki XEP-0357 → UnifiedPush nie ma (stan 2026-12):
  istniejące (p2 Conversations, Openfire Push Server) prowadzą do FCM/APNS – bramka to decyzja użytkownika (PLAN).

### Logowanie SASL (ponad AQQ – etap 8b, część E, 2026-12-16)

Kolejność mechanizmów: SCRAM-SHA-256-PLUS, SCRAM-SHA-1-PLUS (wiązanie kanału `tls-exporter`, tylko TLS 1.3 i tylko
gdy serwer w `sasl-channel-binding` – XEP-0440 – ogłasza ten typ albo nie ogłasza żadnego), SCRAM-SHA-256,
SCRAM-SHA-1 (nagłówek GS2 `y`, gdy program umie wiązać, a serwer nie ogłasza `-PLUS` – serwer wykryje usunięcie
`-PLUS` po drodze), PLAIN. Używany jest pierwszy ogłoszony; odmowa serwera kończy próby (stan „błąd logowania”),
bez przechodzenia na słabszy mechanizm. Odpowiedź sukcesu SCRAM musi zawierać poprawny podpis serwera – inaczej
logowanie się nie udaje (serwer nie znał hasła).

### Szybkie logowanie XMPP (ponad AQQ – etap 8b, część E, 2026-12-23)

Gdy serwer ogłasza SASL2 (XEP-0388), program loguje się nim – chyba że SASL2 ma tylko PLAIN, a zwykłe logowanie SCRAM.
Razem z `<authenticate/>` idą prośby, które serwer dopuszcza: wznowienie poprzedniej sesji (XEP-0198 §9), związanie
zasobu z włączeniem Stream Management (Bind 2, XEP-0386) i wydanie tokenu (FAST, XEP-0484). Czego serwer nie ma,
to po staremu osobnym zapytaniem.

- **Token** zastępuje hasło przy następnych połączeniach (HT-SHA-256: skrót tokenu związany z kanałem TLS 1.3, a bez
  niego wariant NONE); jeden przebieg w obie strony. Serwer musi udowodnić, że zna token. Odrzucony token program
  usuwa i w tym samym połączeniu loguje się hasłem; przeterminowanego nie wysyła. Nowy token z odpowiedzi serwera
  zastępuje stary.
- **Zapis:** `secrets.json` (plik tylko dla właściciela), razem z losowym identyfikatorem programu, który serwer dostaje
  jako `user-agent` (obok nazwy „Hejka IM”; bez nazwy urządzenia). Tylko dla kont z zapamiętanym hasłem; zmiana albo
  usunięcie hasła i zmiana adresu konta unieważniają zapis. Token nie trafia do logów ani konsoli XML.
- **Zasób** przy Bind 2 nadaje serwer: „zasób z ustawień/dopisek serwera”, np. `Hejka/ab12cd34`.
- **Błąd w środku** (zerwanie, przekroczony czas, niezgodna odpowiedź): następna próba zwykłym SASL, potem znowu SASL2.
  Odmowa hasła kończy próby jak dotąd. Dodatkowy krok logowania (np. kod 2FA) – nieobsługiwany.
- **Nagłówek strumienia** po włączeniu TLS zawiera adres konta (`from`), którego żąda XEP-0484.

### Szyfrowanie OMEMO (ponad AQQ – etap 8b, część E, 2026-12-19)

OMEMO 0.3 (XEP-0384 w wersji `eu.siacs.conversations.axolotl` – ta, którą mają Conversations, Gajim i Dino) na
libsignal v0.74.1 (AGPL-3.0; od v0.75 libsignal przyjmuje tylko PQXDH z Kyberem, a OMEMO 0.3 to X3DH).
Wiadomości mają wersję 3 w górnych bitach pierwszego bajtu (dolne – wersja biblioteki; programy OMEMO sprawdzają
tylko górne).

- **Urządzenie.** Przy pierwszym połączeniu konto dostaje losowy numer urządzenia (1…2³¹−1), klucz tożsamości,
  podpisany klucz wstępny i 100 kluczy wstępnych. Stan (klucze, sesje, znane urządzenia z zaufaniem) program
  zapisuje w `omemo/<konto>.json` – plik prywatny (`0600`), zapis atomowy; uszkodzony plik – komunikat i nowe
  urządzenie. Po każdym połączeniu: własna lista urządzeń z PEP (bez tego urządzenia – dopisanie i publikacja),
  publikacja pakietu kluczy (`…bundles:<numer>`, dostęp otwarty; serwer odrzuca ustawienia węzła – ponowienie
  bez nich). Zużyty klucz wstępny jest od razu zastępowany i pakiet publikowany ponownie.
- **Włączenie.** Kłódka na pasku rozmowy i w nagłówku (nowy widok), w „⋯” – „Klucze OMEMO…”. Rozmowy
  z kontaktami kont Jabbera i odpowiednie pokoje (niżej); bez sieci wtyczek i rozmów z jednym zasobem. Lista rozmów z szyfrowaniem:
  `omemo/rozmowy.json`. Domyślnie wyłączone; Ustawienia → Rozmowy → „Szyfrowanie OMEMO” włącza je samo, gdy
  rozmówca ma klucze, a użytkownik nie zdecydował inaczej w tej rozmowie.
- **Usunięcie konta** kasuje jego klucze prywatne i listę rozmów z szyfrowaniem.
- **Wysyłanie.** Wiadomość do rozmówcy z szyfrowaniem czeka, aż przyjdą listy urządzeń (jego i własna) oraz
  pakiety kluczy urządzeń bez sesji (do 30 s). Szyfrowana jest dla zaufanych urządzeń rozmówcy i własnych innych;
  treść zastępcza: „Ta wiadomość jest zaszyfrowana OMEMO – Twój program jej nie odczyta.”, z `<encryption>`
  (XEP-0380) i `<store/>` (XEP-0334). Bez sesji z żadnym urządzeniem rozmówcy – komunikat „Wiadomość do … nie
  została wysłana…” i wiadomość **nie wychodzi** jawnie. Odpowiedzi i poprawki są szyfrowane tak samo;
  reakcje, wycofania i znaczniki – nie (jak w Conversations). Odnośnik do pliku (HTTP File Upload) idzie
  w zaszyfrowanej treści, bez jawnego `jabber:x:oob`.
- **Pliki (XEP-0454).** Przy włączonym szyfrowaniu plik jest przed wysłaniem szyfrowany (AES-256-GCM, klucz
  jednorazowy) i trafia na serwer pod losową nazwą; odnośnik `aesgcm://…#klucz` idzie tylko w wiadomości OMEMO.
  Gdy szyfrowanie zostało w międzyczasie wyłączone, odnośnik nie wychodzi. Wysyłanie bezpośrednie (Jingle)
  w takiej rozmowie jest niedostępne. Klucza nie widać w oknach: na liście ostatnich rozmów jest „🔒 nazwa”.
- **Odbiór.** Odszyfrowanie na żywo, w kopiach z innych połączeń konta (carbons) i w archiwum serwera (MAM).
  Wiadomości już odszyfrowane (archiwum powtarza je po połączeniu), własne z tego urządzenia i wymiany kluczy
  bez treści są pomijane. Wiadomość bez klucza dla tego urządzenia albo nie do odszyfrowania – wiersz
  „🔒 Nie udało się odszyfrować wiadomości OMEMO: …” (w archiwum serwera – pomijana). Wiersz odszyfrowanej
  wiadomości ma kłódkę przy czasie (także w archiwum programu); z niezaufanego urządzenia – „🔓⚠”
  i podkreślenie.
- **Sesje.** Po wiadomości zakładającej sesję program odsyła pustą wiadomość OMEMO, więc rozmówca przestaje
  zużywać klucze wstępne. Gdy wiadomości nie da się odszyfrować (np. rozmówca przywrócił kopię), program raz na
  połączenie zakłada nową sesję z tym urządzeniem i następne wiadomości są czytelne. Odpowiada tak tylko własnym
  urządzeniom, kontaktom widzącym jego stan i rozmówcom z szyfrowaniem – obcy nie sprawdzi, czy konto jest połączone.
- **Zaufanie (BTBV, jak Conversations).** Nowe urządzenie jest zaufane, dopóki kontakt nie ma żadnego
  sprawdzonego. Okno „Klucze OMEMO”: przełącznik szyfrowania, urządzenia rozmówcy i własne z odciskami
  (64 znaki szesnastkowe w grupach po 8 – jak w Conversations), „Sprawdzone” / „Odrzuć” / „Bez oceny”.
  Urządzenie odrzucone nie dostaje wiadomości; gdy kontakt ma sprawdzone urządzenie, nowe niesprawdzone też nie.
- **Pokoje (2026-12-23).** Tylko pokój dla członków, w którym każdy widzi prawdziwe adresy (`muc_membersonly`
  i `muc_nonanonymous`) – w innym nie wiadomo, dla kogo szyfrować, więc kłódki nie ma. Odbiorcy to lista członków
  pokoju (członkowie, administratorzy, właściciele), także nieobecni; najwyżej 200 osób. Nikt nie ma kluczy albo osób
  jest za dużo – wiadomość **nie wychodzi**, z komunikatem. Kto nie ma kluczy, tego program wymienia raz, a reszta
  wiadomość dostaje. Szyfrowanie w pokoju włącza się ręcznie, opcja „domyślnie” go nie dotyczy. Okno „Klucze OMEMO”
  pokazuje przy urządzeniu, czyje jest. Własna wiadomość wraca z pokoju zaszyfrowana, więc treść bierzemy
  z zapamiętanej; wysłanych z innego urządzenia sprzed wejścia nie da się odczytać ponownie.

### Archiwum na serwerze (ponad AQQ – etap 8b, część C, 2026-12-09)

Wzór nie pobierał historii z serwera – archiwum było tylko lokalne. Hejka uzupełnia je z archiwum serwera
(XEP-0313), żeby rozmowy z innego urządzenia albo z czasu bez połączenia trafiły do archiwum programu.

- Kiedy: po każdym połączeniu konta (nie po wznowieniu sesji – wznowienie niczego nie gubi), tylko gdy
  „Zapisuj rozmowy w archiwum” jest włączone. Pierwszy raz – wiadomości z ostatnich 14 dni, potem od punktu ostatniej
  synchronizacji (identyfikator ostatniej pobranej wiadomości, `server-archive.json` w katalogu konta archiwum).
  Serwer nie zna punktu (wyczyszczone archiwum) – od daty, jak za pierwszym razem.
- Ile: strony po 100, najwyżej 20 stron na połączenie; co zostanie, pobierze następna synchronizacja.
- Punkt synchronizacji zapisuje się dopiero po utrwaleniu wiadomości na dysku; gdy któraś się nie zapisała, zostaje poprzedni.
- Co: tylko rozmowy (`chat`, `normal`) z treścią; wynik przyjmujemy tylko od własnego serwera (nadawca – własny
  identyfikator bez zasobu albo brak) i tylko z identyfikatorem naszego zapytania.
- Bez dubli: każda wiadomość w archiwum ma stały identyfikator serwera (`stanza-id` – tylko nadany przez własny
  serwer, XEP-0359) i nadawcy (`origin-id`, wysyłany przy każdej naszej wiadomości). Wiadomość o znanym
  identyfikatorze się nie zapisuje; stary wpis bez identyfikatorów jest tą samą wiadomością, gdy ma ten sam kierunek
  i treść, a czas różni się najwyżej o 5 minut.
- Pobrane wiadomości trafiają na swoje miejsce w czasie, bez dźwięku i dymków. Od 2026-12-23 odebrane po
  ostatniej synchronizacji są nieprzeczytane (licznik, „Powiadomienia”), chyba że późniejsza jest nasza odpowiedź albo
  inne urządzenie je przeczytało. Przy pierwszym pobraniu (14 dni wstecz) nic nie jest oznaczane.
- Przeczytane na innym urządzeniu (XEP-0490, 2026-12-23): przeczytanie rozmowy zapisujemy w PEP na własnym koncie
  (węzeł prywatny), a wpis z innego urządzenia zdejmuje licznik tutaj. Działa razem z opcją „Przeczytane”.
- Pokoje (2026-12-23): po ponownym wejściu brakujące wiadomości pobieramy z archiwum pokoju (do 20 s; nowe czekają,
  żeby zachować kolejność), a przewinięcie w górę pobiera starsze, po 50. Pokój bez archiwum – historia jak dotąd, od
  czasu ostatniej wiadomości. Starszych wiadomości zaszyfrowanych nie da się już odczytać – są pomijane.

### Zakładki pokojów na serwerze (ponad AQQ – etap 8b, część C, 2026-12-09)

Wzór trzymał ulubione pokoje tylko lokalnie. Hejka zapisuje je też jako zakładki na serwerze konta (XEP-0402, węzeł
PEP `urn:xmpp:bookmarks:1`, prywatny; serwer bez niego – XEP-0048 w schowku prywatnym), więc inne programy
i urządzenia konta widzą te same pokoje, a zmiany z nich trafiają do Hejki.

- Ulubione pokoje są wspólne dla wszystkich kont (wejście po połączeniu – na każdym, jak dotąd), więc zakładki
  każdego konta odpowiadają całej liście.
- Po połączeniu – scalanie trójstronne: przy wpisie pamiętamy konta, z których serwerem był zgodny. Pokój z serwera,
  którego nie ma tutaj – dopisany (z „Wchodź do pokoju po połączeniu” – od razu wejście); zgodny wcześniej, a zmieniony na
  serwerze – zmiana z serwera; dodany albo zmieniony tutaj – na serwer; zgodny wcześniej, a na serwerze go nie ma –
  usunięty na innym urządzeniu, znika i tutaj (i z serwerów pozostałych kont).
- Zapis w oknie „Ulubione”: zmienione i nowe wpisy – na serwery połączonych kont; usunięte – z serwerów, na których
  były; konto rozłączone usunie zakładkę przy następnym połączeniu (do tego czasu pokój nie wraca z serwera).
- Z serwera przyjmujemy tylko listę od własnego konta, najwyżej 200 pozycji, adres z częścią lokalną, nazwę
  i pseudonim oczyszczone; hasło pokoju i rozszerzenia z cudzych programów przy zapisie zostają.

### Współczesne wiadomości (ponad AQQ – etap 8b, część D, 2026-12-09)

Wzór znał tylko zwykłe wiadomości (i potwierdzenie doręczenia). Program obsługuje sześć rozszerzeń, każde
włączane osobno w Ustawienia → Rozmowy → „Współczesne wiadomości”. Do 2026-12-16 domyślnie wyłączone (zachowanie
jak wzór); od etapu 12d **domyślnie wszystkie są włączone** – odstępstwo od wzoru (decyzja użytkownika). Dotyczy
nowych ustawień i braku klucza w pliku – zapisane wcześniej wartości (także `false`) zostają. Program ogłasza rozmówcom (możliwości klienta, XEP-0115) tylko włączone.

- **Przeczytane (XEP-0333):** nasze wiadomości proszą o znacznik; rozmówca, który przeczytał, oznacza wiadomość
  i wcześniejsze – „✓✓” przy czasie (klasa `.displayed`). Znacznik wysyłamy, gdy rozmowa jest na wierzchu i okno ma
  fokus, raz dla ostatniej przychodzącej wiadomości, która o niego prosi.
- **Poprawka (XEP-0308):** tylko ostatniej wysłanej wiadomości – strzałka w górę w pustym polu albo „Popraw” w menu
  wiadomości; nad polem pasek „Poprawiasz wiadomość” (× albo Esc – anulowanie). Poprawiona wiadomość ma dopisek
  „(poprawiona)”. Poprawka od rozmówcy zmienia jego wiadomość (tylko w tym samym kierunku).
- **Odpowiedź (XEP-0461):** „Odpowiedz” w menu wiadomości – nad polem „Odpowiedź na: …”. Wysyłana z cytatem
  zastępczym (`> …`, XEP-0428) dla programów bez odpowiedzi; przychodząca – cytat bez treści zastępczej nad
  wiadomością, kliknięcie przewija do cytowanej.
- **Cytat wiadomości spoza okna rozmowy** (2026-12-24, wszystkie sieci): okno pyta program (`chat_quote`) i dostaje
  początek wiadomości z archiwum, szukanej po identyfikatorze. Gdy archiwum jej nie ma – to, co podał nadawca odpowiedzi
  (cytat zastępczy XMPP albo wiersz `↪ kto: …` wtyczki), bez autora, bo program tego nie sprawdził. Kliknięcie
  dokłada strony archiwum albo historii sieci i przewija do wiadomości z krótkim wyróżnieniem (`.quoted`). Karta trzyma
  wtedy do 1500 wierszy zamiast 500, do zamknięcia. Wiadomości nieznanej archiwum szuka najwyżej 10 stron historii sieci;
  nieosiągalna – komunikat.
- **Odpowiedzi w archiwum** (2026-12-24): wpis ma `reply_to` (identyfikator nadawcy cytowanej wiadomości) i – gdy nadawca
  odpowiedzi go przysłał – `reply_text` (cytat zastępczy, do 200 znaków). Treść cytatu bierze się z samej wiadomości, więc
  pokazuje jej obecny stan (poprawiona, wycofana); `reply_text` służy tylko wtedy, gdy wiadomości nie ma w archiwum.
  Poprawka, wycofanie i usunięcie przez moderatora kasują `reply_text` w odpowiedziach na tę wiadomość – dawna treść nie
  zostaje na dysku. Usunięcie dnia z archiwum nie zmienia odpowiedzi z innych dni. Wyniki szukania są bez cytatów.
  Sieć wtyczki podaje wskazanie także w historii ze swojego serwera (`reply_to` w `history-page` i `history-message`, od
  0.9.26); zły identyfikator jest pomijany, a wiadomość zostaje.
- **Reakcje (XEP-0444):** „Reakcja ▸” w menu (👍 ❤️ 😂 😮 😢 🙏) albo kliknięcie istniejącej pod wiadomością; ta sama
  drugi raz – wycofana. Reakcje nie trafiają do archiwum. Z sieci: do 20 na wiadomość, krótkie, bez znaków
  sterujących.
- **Wycofanie (XEP-0424):** „Wycofaj…” w menu własnej wiadomości, z pytaniem; zamiast treści „Wiadomość wycofana”,
  w archiwum wpis bez treści. Programy bez XEP-0424 dostają treść zastępczą.
- **Usunięcie przez moderatora (XEP-0425, pokoje Jabbera; ponad wzór):** moderator ma w menu cudzej wiadomości „Usuń
  wiadomość…” z opcjonalnym powodem, gdy pokój to obsługuje. U wszystkich zamiast treści jest „Wiadomość usunięta przez
  moderatora: powód”, w archiwum programu wpis bez treści, z powodem. Usunięcie przyjmujemy tylko od samego pokoju, nie od
  uczestnika. Usunięte w czasie przerwy w połączeniu widać jako ślad bez treści, bez licznika i powiadomienia. Ta sama
  opcja co wycofywanie; programy bez XEP-0425 mogą wiadomość nadal pokazywać (mówi o tym pytanie).
- **Formatowanie znakami (XEP-0393, konta Jabbera; ponad wzór):** `*pogrubienie*`, `_kursywa_`, `~przekreślenie~`,
  `` `kod` ``, blok kodu między wierszami ```` ``` ```` i cytat `>` widać jako style, a same znaki zostają przygaszone. Treść
  się nie zmienia: archiwum, kopiowanie, poprawianie i wysyłanie mają oryginał. Dotyczy wiadomości odebranych i własnych,
  w rozmowach i pokojach, oprócz oznaczonych przez nadawcę jako niesformatowane. Znak działa tylko na granicy wyrazu
  i w jednym wierszu, więc `nazwa_pliku` i `2*3*4` zostają zwykłym tekstem. Wiadomości wczytane z archiwum programu są
  bez stylów, tak jak w sieciach dodatków.
- **Znaczniki obok treści (XEP-0394, tylko odbiór; od 0.9.29):** gdy nadawca je przysłał, zastępują znaki XEP-0393.
  Zakresy poza treścią i nieznane style są pomijane; po zmianie treści przez program (oczyszczenie, odcięty cytat
  odpowiedzi) zakresów nie ma.
- **Szybkie akcje (2026-12-22, przebudowa 2026-12-23 – decyzja użytkownika):** pasek przy treści wiadomości pod
  kursorem – pięć najczęstszych reakcji, „☺+” (okno wyboru), „Popraw” (ostatnia własna) i „Wycofaj” (własne; z pytaniem,
  Shift+klik – bez). Te same reguły i opcje co menu wiadomości. Miejsce liczone z samej treści (tekst, obrazki), nie
  z wiersza: w skórkach z wierszem na całą szerokość pasek stał daleko od krótkiej wiadomości. Alt+R – pasek przy
  ostatniej odebranej wiadomości: ←/→ przyciski, ↑/↓ wiadomości, Esc wraca do pisania.
  Kółko nad paskiem przewija wiadomości pod nim (wcześniej nic nie robiło).
- **„☺+” w każdym dymku (2026-12-23, decyzja użytkownika):** komputer i telefon, wiadomości odebrane i własne, wszędzie,
  gdzie można zareagować (`reactable`). Otwiera okno wyboru. Bez reakcji stoi na końcu treści, z reakcjami – za nimi.
  Na telefonie przyciski reakcji mają 36 px, a pole dotyku „☺+” 44 px. Zastąpił widżet telefonu pod ostatnią odebraną
  wiadomością (tylko 0.9.24). Znak rysuje arkusz, więc nie trafia do kopiowanego tekstu ani do wyszukiwania.
- **Zegar na pasku stanu rozmowy (2026-12-22):** bieżąca godzina co sekundę, w podpowiedzi data i czas ostatniej
  wiadomości. Wcześniej stał tam sam czas ostatniej wiadomości – wyglądał jak zatrzymany zegar.
- Wyłączone rozszerzenie: poprawka i wycofanie od rozmówcy przychodzą jak zwykła wiadomość (z jego treścią
  zastępczą), reakcje i znaczniki są pomijane, odpowiedź pokazuje pełną treść z cytatem.
- W pokojach (2026-12-23) działają odpowiedzi, reakcje, poprawki i wycofanie, gdy pokój nadaje wiadomościom
  identyfikatory (XEP-0359); „przeczytane” – tylko w rozmowach z kontaktem. Poprawkę i wycofanie przyjmujemy wyłącznie
  od autora wiadomości, a reakcje są sumowane po osobach. Program pamięta 500 ostatnich wiadomości pokoju –
  starszych te działania nie obejmują.
- Wiadomości z historii (archiwum) nie mają menu tych rozszerzeń.

### Przypięte rozmowy (etap 12e, 2026-12-23 – własne)

- Grupa „Przypięte” nad grupami listy kontaktów: pokoje, kanały sieci z dodatków i kontakty, najwyżej 50, w kolejności
  użytkownika. Kontakt zostaje też w swojej grupie. Szukajka listy chowa przypięte.
- Osobno od ulubionych pokojów: te są zakładkami na serwerach XMPP i wspólne dla kont; przypięcie należy do konta i do
  tego urządzenia, nie jest synchronizowane.
- Liczniki: kanał sieci – z drzewa kanałów (wszystkie nowe, wzmianki na czerwono z „@”, wyciszony tylko wzmianki);
  pokój XMPP – wzmianki na czerwono, inne nowe jako kropka (program liczy je tylko w pokoju, w którym jesteś); kontakt –
  nieprzeczytane. Zwinięta grupa pokazuje sumę w nagłówku.
- Nazwę, miejsce i stan liczy rdzeń (`pinned_list`), więc okna nie nadpisują sobie listy. Po rozłączeniu zostaje ostatnio
  znana nazwa; „Kanał niedostępny” – tylko gdy sieć podała drzewo, a kanału w nim nie ma.

### Wersjonowanie listy kontaktów (etap 8b, część A, 2026-12-09)

AQQ 3.0 obsługiwał wersjonowanie listy (XEP-0237): przy połączeniu podaje serwerowi wersję zapamiętanej listy, a serwer
odsyła tylko zmiany. Hejka robi to samo, gdy serwer ogłasza tę możliwość: lista z wersją leży w `roster/<konto>.json`;
odpowiedź „bez zmian” – lista z pliku (także kto widzi naszą obecność, do potwierdzeń doręczenia); każda zmiana
listy od serwera zapisuje nową wersję. Plik to obce dane – inny właściciel, pusta wersja albo błędny adres i plik
jest pomijany (serwer przyśle całą listę). Zmiana danych konta albo jego usunięcie kasuje plik. Lista z pliku jest też
pokazywana od razu przy łączeniu (kontakty rozłączone – jak po rozłączeniu konta), zanim serwer odpowie; wzór
też trzymał listę lokalnie i pokazywał ją przed połączeniem. Pełna lista od serwera zastępuje ją jak zwykle.

### Pseudonim i słuchany utwór kontaktu (etap 8b, część A, 2026-12-09)

AQQ 3.0 ogłasza pseudonim (XEP-0172) i utwór (XEP-0118, `tune+notify`). Teksty wzoru (`Const.lng`):
`TuneContactCaption=słucha`, `TuneContactGameCaption=gra w`, `TuneTitle=Tytuł`, `TuneLength=Czas trwania`,
a w Ustawieniach – „Informuj znajomych o aktualnie słuchanym utworze muzycznym” i „Auto-Tune”. Wniosek: utwór
kontaktu to **osobna informacja**, nie opis – na liście „słucha …”, w podpowiedzi tytuł i czas trwania. Hejka:

- **Utwór** z powiadomień PEP (`http://jabber.org/protocol/tune`): na liście w miejscu opisu „słucha Wykonawca –
  Tytuł”, tylko gdy kontakt nie ma opisu (opis wpisany ręcznie ważniejszy); w podpowiedzi zawsze – „Słucha:”,
  „Źródło:” (album) i „Czas trwania: m:ss”. Pusty `<tune/>` albo rozłączenie kontaktu – utwór znika. Pola
  oczyszczone i przycięte do 128 znaków, czas trwania tylko 1–65535 s. Własnego utworu program nie publikuje
  (wzór czytał odtwarzacze Windows – w AQQ-RS ✖); „gra w” (gry) – też nie.
- **Okienka próśb** (2026-12-20, poza wzorem – AQQ pytał oknami dialogowymi, Hejka dotąd w oknie listy): na
  komputerze przyjęcie plików, zaproszenie do pokoju / konferencji sieci wtyczki i prośba o autoryzację to osobne
  okienka w prawym dolnym rogu ekranu, na wierzchu, bez ramki i bez zabierania skupienia – jak okienko
  przychodzącej rozmowy. Pliki: jeden – Przyjmij / Odrzuć, kilka – lista z zaznaczeniem („Przyjmij wszystkie”,
  „Przyjmij zaznaczone (N)”, „Odrzuć wszystkie”), „Później” zamyka okienko (pliki czekają w „Transferach plików”).
  Zaproszenia – kolejka w rdzeniu (do 32, ten sam pokój zastępuje poprzednie), okienko pokazuje najstarsze
  („1 z N”): Dołącz (pokój XMPP – okno dołączania z hasłem z zaproszenia; konferencja sieci – odpowiedź do
  wtyczki) / Odrzuć. Autoryzacje – wszystkie czekające jedna pod drugą (Autoryzuj dodaje kontakt w zamian),
  także te czekające od startu programu; ramka nad listą kontaktów zostaje tylko na telefonie. Okienko zamyka
  rdzeń, gdy nie ma już o co pytać (odpowiedź w okienku, w rozmowie albo w „Transferach plików”); prośba, która
  przyjdzie w trakcie zamykania, otwiera je od nowa. Kilka okienek
  naraz staje jedno nad drugim. Telefon – pytania w oknie głównym jak dotąd.
- **Pseudonim** z prośby o autoryzację (`<nick/>` w `subscribe`): w ramce prośby „Pseudonim (adres) prosi
  o autoryzację”, w dymku tak samo; „Autoryzuj” dodaje kontakt w zamian z pseudonimem jako nazwą. Pseudonim z PEP
  (`http://jabber.org/protocol/nick`) – nazwa kontaktu na liście, gdy lista z serwera nazwy nie podaje (nazwa
  nadana przez użytkownika ma pierwszeństwo). Oczyszczony, do 64 znaków; powiadomienie z pełnego adresu (nie PEP)
  – pomijane. Pseudonim i utwór tylko dla kontaktów z listy (obcy – pomijani).

### Rejestracja nowego konta i CAPTCHA (etap 8b, część A, 2026-12-09)

Wzór: kreator kont (`TfrmNewAccount.lng`: „Chcę założyć nowe konto Jabber” / „Chcę dodać już istniejące konto”,
serwer, login, hasło dwukrotnie) i komunikaty z `Const.lng` – `UserNameConflict`, `ErrorRegisterUnsupported`,
`ErrorRegisterForbidden` (źle przepisana CAPTCHA, nowe w 3.0), `ErrorRegisterPassTooWeak` (nowe w 3.0),
`JabberAccountWebReg` (rejestracja przez stronę WWW). Hejka:

- **Gdzie:** Ustawienia → Konta → „Dodaj nowe konto” – pierwszy krok to wybór („Mam już konto Jabber”, „Chcę założyć
  nowe konto Jabber”, sieci z wtyczek); w oknie „Nowe konto” okna głównego – odnośnik „Załóż nowe konto Jabber…”.
- **Przebieg:** okno „Nowe konto Jabber – rejestracja” (serwer, szyfrowanie, adres serwera i port – jak przy koncie)
  → połączenie bez logowania (XEP-0077 §3.1, ten sam TLS, proxy i zaufane certyfikaty co konta) → formularz serwera
  „Nowe konto na <serwer>” (pola z serwera, nie stałe login/hasło – serwer może chcieć więcej; hasło raz, bo pola
  podaje serwer) → po sukcesie konto dodane do programu (hasło do sekretów), „Połącz po założeniu konta” domyślnie
  włączone. Formularz i wysłanie idą tym samym połączeniem (obrazek jest ważny tylko w nim); zamknięcie okna kończy
  połączenie.
- **CAPTCHA (XEP-0158):** obrazek z pola formularza (XEP-0221 `media`) – tylko z danymi dołączonymi do odpowiedzi
  (XEP-0231 `cid:`); adresów WWW obrazka program nie pobiera (obcy serwer poznałby adres użytkownika). Rodzaj
  PNG/JPEG/GIF/WebP, do 64 KiB, base64 sprawdzony i zakodowany na nowo. Formularz CAPTCHA odsyłany z jego typem
  (`urn:xmpp:captcha`) i ukrytymi polami (wyzwanie). „Nowy obrazek” pobiera formularz jeszcze raz; po źle
  przepisanym obrazku nowy przychodzi sam. To samo w oknie „Transporty” (formularz bramki z obrazkiem; po błędzie –
  ponowne pobranie formularza).
- **Błędy** (warunek XMPP → komunikat wzoru): `conflict` – „Wybierz inny login…”; `not-acceptable` z tekstem
  o haśle – „Wprowadzone hasło jest zbyt słabe.”; `not-allowed`/`bad-request` przy CAPTCHA – „Podana CAPTCHA
  została przepisana z błędem…”; inne `not-acceptable` – „Serwer odrzucił login bądź hasło…”; `resource-constraint`
  – „zbyt wiele kont zbyt szybko”; `forbidden`, `not-allowed`, `service-unavailable` – „Serwer posiada wyłączony moduł
  rejestracji…”. Tekst serwera – w nawiasie (oczyszczony, do 300 znaków).
- **Odstępstwa:** bez „konta AQQ” (serwer wzoru nie istnieje); niezaufany certyfikat serwera przy rejestracji –
  komunikat z odciskiem zamiast okna certyfikatu.
- **Kreator „Dodaj konto” (2026-12-13, rozwinięcie wzoru):** jedno okno z krokami (`HejkaForms.accountWizard`,
  wspólne dla okna głównego i Ustawień): karty wyboru → „Konto Jabber (XMPP)” (JID z podpowiedzią domen z listy,
  hasło z „pokaż”, „Łącz przy starcie”, zwinięte „Ustawienia połączenia”: szyfrowanie, adres, port, zasób,
  priorytet) albo „Nowe konto Jabber” – lista serwerów z grupami „Polskie serwery”, „Popularne serwery”, „Inny
  serwer”; szukajka zawęża listę, a nazwa spoza listy staje się „Innym serwerem”. Przy serwerze – kraj, opis
  i sposób zakładania konta (w programie / z obrazkiem / na stronie WWW). Serwer tylko z rejestracją WWW: strona
  w przeglądarce, potem krok logowania z wpisanym `@serwer`. Anulowany formularz serwera wraca do listy.
- **Lista serwerów** (`hejka-core::servers::PUBLIC_SERVERS`, stała w programie): sprawdzona 2026-12-13 sondą
  (STARTTLS, `iq-register` w cechach strumienia, `jabber:iq:register` get). Polskich serwerów z działającą
  rejestracją jest niewiele: jabbim.pl i jabster.pl (sieć Jabbim); jabber.wroc.pl nie odpowiada, jid.pl nie
  przyjmuje rejestracji, chrome.pl i inne – bez usługi XMPP. jabber.org pominięty (rejestracja wyłączona).

## Opisy, dymki, podpowiedź (wzór: `frmSetState`, `frmInfoAlert`, `frmTooltip`)

- „Zmień opis”: lista zapamiętanych opisów (najnowszy pierwszy, do 20, „(wyczyść listę)”) i „Automatycznie
  archiwizuj nowe opisy” (domyślnie włączone) – nowy niepusty opis trafia na początek listy.
- Dymek powiadomienia (340×130, bez ramki, zawsze na wierzchu, prawy dolny róg ekranu głównego): nowa wiadomość, gdy
  okno rozmów nie jest aktywne; prośba o autoryzację; kontakt dostępny – dla „Daj mi znać” zawsze (jednorazowo),
  dla pozostałych gdy włączone (domyślnie nie). Przez 10 s po połączeniu konta dymków „dostępny” nie ma (napływ
  stanów). Znika po czasie z ustawień (1–60 s, domyślnie 6), najechanie wstrzymuje znikanie, kliknięcie otwiera
  rozmowę, nowy dymek zastępuje poprzedni; gra dźwięk „Okno powiadomienia”.
- Podpowiedź kontaktu – warstwa w oknie listy po 0,7 s najechania (nazwa, identyfikator, stan, opis, zasoby
  z opisami, autoryzacja). We wzorze osobne okno 313×120; warstwa nie wymaga pozycjonowania okna systemowego.
- Zasobnik systemowy (`frmTray`): ikona programu z podpowiedzią „Hejka IM – <stan>” (stan własny, rozłączony gdy
  żadne konto nie jest połączone), lewy przycisk pokazuje albo chowa okno listy, menu: Pokaż/ukryj listę kontaktów,
  Stan ▸ (sześć stanów, opis bez zmian), Zmień opis… (pokazuje listę i okno „Zmień opis”), Zakończ. Zamknięcie okna
  listy chowa je do zasobnika tylko z opcją „Zamknięcie okna listy chowa je do zasobnika” (Ustawienia → Ogólne,
  domyślnie wyłączona – we wzorze zawsze chowa; nie każdy pulpit pokazuje ikony, a okna bez ikony nie dałoby się
  przywrócić); „Zakończ” (zasobnik, Program → Zakończ) zapamiętuje położenie okna i kończy program. Gdy ikony nie da
  się utworzyć – komunikat i działanie jak bez zasobnika. Krótka informacja (`frmShortInfo`) – zastępuje ją dymek.

## Okno rozmów: szukanie i centrum akcji (wzór: `frmFindDialog`, `frmFindAction`)

- Szukanie (`Ctrl+F`): warstwa u góry okna – tekst, „Tylko całe wyrazy”, „Uwzględnij wielkość liter”, kierunek
  (domyślnie w górę – od najnowszych); `F3`/Enter – następny, `Shift+F3` – w przeciwną stronę. Znaleziony wiersz
  jest obwiedziony, dopasowanie zaznaczone; brak – komunikat.
- Centrum akcji (`Ctrl+T`): warstwa 385×348 – tytuł „Centrum akcji - <tryb>”, przyciski trybów, lista, pole tekstu
  i „Anuluj”. Tryby: F1 „Kontakty” (sortowanie z menu „Sortowanie:” – domyślnie dostępni pierwsi, potem
  nazwy; do 50; Enter otwiera rozmowę), F2 „Szukaj”
  (Google, Wikipedia, YouTube, Allegro, Ceneo z opisem; Enter otwiera w przeglądarce wyniki dla tekstu z pola, pusty
  tekst – stronę główną), F3 „Wlepki” (pole filtruje; Enter wkleja w miejscu kursora; menu: Wklej, Wklej i wyślij,
  Usuń, Usuń wszystko z potwierdzeniem; Delete przy pustym polu usuwa; bez wlepek – podpowiedź, jak je dodać).
  `Ctrl+T` przy otwartej warstwie – następny tryb, ←/→ przy pustym polu – następny/poprzedni; ↑/↓ wybór, Esc
  zamyka. Klawisze warstwy nie trafiają do okna (F3 nie szuka w rozmowie).
- Wlepki w `notes.json` katalogu danych (zapis atomowy; do 100, po 4096 znaków, bez powtórzeń i znaków sterujących
  poza nowym wierszem). Dodaje je menu pola wpisywania „Zapisz jako wlepkę” (zaznaczenie albo cały tekst pola,
  komunikat o dodaniu); to samo menu ma „Znajdź w internecie” (tryb Szukaj z tym tekstem) i „Wlepki…”.
- Odnośniki w treści rozmowy: słowa zaczynające się od `http://`, `https://` albo `www.` są odnośnikami (`www.` –
  z `http://`); końcowe `.,!?;:)]"'»”` i początkowe nawiasy/cudzysłowy zostają tekstem. Kliknięcie otwiera adres
  w przeglądarce systemu; rdzeń przepuszcza tylko `http`/`https` do 2048 znaków bez odstępów i znaków sterujących.
  `xmpp:` – zwykły tekst (powiązania – etap 7).

## Awatary, ustawienia i dźwięk – mniej pracy okien (2026-12-25, od 0.9.31, własne)

- **Awatary** (`common.js`): `avatarNode` pobiera obrazek dopiero, gdy element widać (`IntersectionObserver`) – schowane
  przez „tylko zaznaczony” i te daleko na liście nic nie kosztują. Rdzeń zbiera zmiany przez 250 ms (`avatar_changed`
  w `files.rs`): jeden zapis spisu i jedno `avatars-changed` z listą adresów (`null` – wszystkie).
- **Ustawienia** (`main.js`, `refreshSettings`): wiersze listy powstają od nowa tylko po zmianie emotikonów.
- **Dźwięk** (`tone`): `AudioContext` jest usypiany po sygnale; działający budził procesor ok. 1000 razy na sekundę.
- **AppImage**: tylko wtyczki GStreamera z `packaging/linux/gstreamer-plugins.txt` (`tools/gstreamer-set.sh`). Paczka
  montuje się za każdym razem pod inną ścieżką, więc GStreamer sprawdza je przy każdym starcie, a okno na to czeka.
- **Zbędne klatki** (2026-12-26): każda klatka okna obciąża też wątek główny programu. Płynna zmiana tła wiersza
  (`transition` w `.contact`) dawała 85% kosztu ruchu myszy nad listą – skórka Standard 1.5 zmienia tło od razu. Animacja
  `opacity` składa okno 60 razy na sekundę nawet przy `steps()`, dlatego kropka „łączy się” (`hk-blink`) miga przez
  `visibility`. W skórkach nie dawać `transition` wierszom list ani stałych animacji `opacity`.
- **Zamykanie okna rozmów** (2026-12-26): po ostatniej karcie okno pyta rdzeń (`chat_window_leave`). Gdy w tej chwili
  otworzyła się nowa rozmowa, okno zostaje i wczytuje karty; gdy już znika – `chat_window_closed` otwiera nowe i nie
  zamyka tej rozmowy. Zamknięcie przyciskiem okna dalej zamyka wszystkie karty.
- **AppImage a rozmowy**: `libsrtp2` z Debiana i Ubuntu szyfruje przez NSS, a `libnss3` ładuje `libsoftokn3`
  i `libfreebl3` dopiero w trakcie działania – pakowacz ich nie widzi. Z modułami innej wersji z systemu użytkownika
  SRTP się nie uruchamia (`Could not initialize SRTP encoder`): licznik rozmowy biegnie, a dźwięku i obrazu nie ma.
  `tools/build-linux.sh` dokłada moduły z tej samej wersji co `libnss3` i przerywa budowę, gdy ich brakuje.

## Okno rozmowy – wiersze z dysku (od 0.9.34, 2026-12-26 – ponad wzór)

- Rozmowa prywatna od początku brała ostatnie wiersze z archiwum programu. Pokój i kanał czekały na serwer, dlatego przez chwilę
  były puste. Teraz też zaczynają od archiwum: 50 wierszy albo więcej, jeśli tak ustawiono w Ustawieniach
  („Przy otwarciu rozmowy pokazuj ostatnie…”; 0 wyłącza to także w pokojach).
- W tle program prosi sieć o najnowszą stronę (`chat_history_latest`, raz na otwarcie karty i po ponownym wejściu). Brakujące
  wiadomości trafiają na swoje miejsce w czasie, zmienione dostają nową treść i reakcje, a zmiana trafia też do archiwum.
  Czytane miejsce się nie przesuwa. Brak odpowiedzi serwera nie zabiera wierszy z archiwum.
- Strona, która nie styka się z archiwum, oznacza lukę: starsze wiersze znikają z karty (z dysku nie) i dochodzą przy przewijaniu.
- Historia z serwera (strony i wiersze przysłane przez pokój przy wejściu) trafia do archiwum bez powtórzeń, więc pusta
  jest tylko karta otwarta pierwszy raz. Przy wyłączonym archiwum wszystko działa jak dotąd.
- Ograniczenie: wiadomość usunięta w sieci, gdy programu nie było, zostaje w archiwum, jeśli sieć nie podaje śladu po niej.

## Okno rozmowy – odświeżanie (2026-12-22)

Pomiary i liczby – `docs/PLAN.md`, „Pomiar przed częścią 2 i po niej”. Zasady w `app/ui/chat.js`:

- **`chat_list` tylko przy wczytaniu okna i zmianie zestawu kart.** Zmiana listy kontaktów (`roster-changed`) pobiera
  `chat_heads` – nazwę, stan i opis rozmów; zmiana pokoju (`room-changed`) – `room_state` tego pokoju (nazwa, temat,
  uczestnicy). Częste zdarzenia łączy `coalesce`: pierwsze działa od razu, następne razem po 200 / 150 ms.
- **Zmieniony wiersz** (`chat-line-changed`: poprawka, wycofanie, reakcje) – podmiana jednego elementu
  (`replaceLine`). Pełne przerysowanie zostaje, gdy zmiana może sięgać dalej (`ownRow`): wiersz należy albo zaczyna
  należeć do pary plik–odnośnik lub galerii, jest schowany, przechodzi na „/me” lub z powrotem. Rdzeń przysyła cały
  wiersz bez pustych pól, więc zastępuje on stary, a nie łączy się z nim.
- **Najpierw ostatnie 100 wierszy** (`ROWS`, `firstRow`, od 0.9.31): zmiana karty nie rysuje całej rozmowy. Starsze
  wiersze karty dorysowuje `drawRows` porcjami przy przewijaniu w górę (zapas 800 px); dopiero nad pierwszym
  wierszem karty działa `loadOlder`. Szukanie i „Wczytaj ostatnią rozmowę” rysują całą kartę, przejście do cytatu –
  tyle, ile trzeba, a karta z „Nowymi wiadomościami” zaczyna się trochę przed kreską.
- **Czytany wiersz zostaje na miejscu** (`readingRow`, `keepReading`, od 0.9.31): WebKit nie ma `overflow-anchor`, a w
  Chromium (Android, Windows) jest wyłączone w `chat.css` (wyrównanie byłoby podwójne), więc okno samo wyrównuje
  przewinięcie, gdy obrazki nad wierszem dostają wysokość. Strony z `loadOlder` dokłada `mergeOlder` do tych samych obiektów, a `drawRows` rysuje tylko nowe wiersze – pokazane nie powstają od nowa.
  Zdarzenie „scroll” przychodzi później niż ruch, a treść mogła już urosnąć: `settle` liczy przesunięcie z położenia
  wiersza w treści, a `leftEnd` porównuje przewinięcie z ostatnim położeniem na dole (`endTop`). Obsługa działa
  w fazie przechwytywania, przed dociąganiem starszych stron.
- **Doręczenie i przeczytanie** (`chat-delivered`, `chat-displayed`) – tylko klasa wierszy. Znacznik „przeczytane”
  obejmuje wcześniejsze wiadomości i jest jednym zdarzeniem z listą wierszy.
- **Obrazki** (`imageItem`) – adresy `data:` i miniatury w pamięci okna, do 200 pozycji i 32 MB; wypadają najdawniej
  używane, nieudane pobranie nie zostaje.
- **Pasek kart i kolumna / szuflada rozmów** – szablony Lit z trwałym kluczem; drzewo kanałów na komputerze jest
  liczone od nowa tylko po zmianie drzewa, bieżącej rozmowy, wybranej przestrzeni albo zwinięcia.

## Nieprzeczytane i ostatnio zamknięte zakładki (etap 11, części A–B, 2026-12-09)

Wzór AQQ 3.0 ma tylko panel zasobnika „Ostatnio zamknięte zakładki” (`frmTray`); licznik nieprzeczytanych żyje
tam przy otwartej zakładce. Trwałe nieprzeczytane są **ponad AQQ** (z opcją wyłączenia).

- **Indeks `recent.json`** (katalog danych, `hejka-core::recent`): na konto do 200 ostatnich rozmów (JID, rodzaj –
  rozmowa, pokój, wiadomość prywatna z pokoju –, czas, kierunek, początek ostatniej wiadomości do 120 znaków bez
  znaków sterujących, licznik nieprzeczytanych do 9999, znak „nowe” pokoju, czas pierwszej i ostatniej
  nieprzeczytanej). Razem najwyżej 1000 rozmówców z nieprzeczytanymi; przy nadmiarze wypada najstarszy
  przeczytany wpis. Przy odczycie: JID walidowany, nieznane konto pominięte, liczniki przycięte. Zapis atomowy
  co 3 s po zmianie i od razu przy wyjściu albo zamknięciu okna głównego. Brak albo uszkodzenie pliku (odłożony
  obok, komunikat) – odbudowa w tle z końców plików archiwum (ostatnie 64 KiB pliku rozmówcy), bez liczników.
  Bez zapisu rozmów w archiwum indeks nie trzyma treści.
- **Przeczytane:** zakładka oglądana w aktywnym oknie; wysłanie odpowiedzi; kopia własnej wiadomości z innego
  urządzenia; zamknięcie zakładki oglądanej choć raz; „Oznacz jako przeczytane” (menu kontaktu) i Kontakty →
  „Oznacz przeczytane (wszystkie)”. Zamknięcie okna rozmów, programu, „Zamknij wszystkie” i wyparcie zakładki
  ponad 64 – licznik zostaje. Opcja „Pamiętaj nieprzeczytane wiadomości po zamknięciu programu” wyłączona –
  liczniki zerowane przy starcie.
- **Przeczytane w innym programie** (0.9.3): sieć wtyczki zgłasza to akcją `read-elsewhere` (np. Discord –
  `MESSAGE_ACK` z innego klienta); licznik karty i listy znika, okno rozmów odświeża karty, do sieci nic nie
  wraca (bez pętli `chat-read`).
- **Pokoje:** licznik liczy tylko wiadomości z pseudonimem (całe słowo, bez wielkości liter); pozostałe dają sam
  znak „nowe” (zakładka wyróżniona, bez liczby). Wiadomość prywatna z pokoju liczy się jak rozmowa.
- **Gdzie widać:** kontakt na liście – koperta (`state-unread`) zamiast ikony stanu i czerwony licznik
  (`--hk-unread`); niedostępny kontakt z nieprzeczytanymi zostaje na liście mimo „Pokaż niedostępnych”; nagłówek
  grupy – suma; karta konta „Ja” – „N nieprzeczytane wiadomości” pod opisem (klik – widok „Powiadomienia”, bez
  widoku – pierwsza rozmowa z nieprzeczytanymi; miejsce `unread` szablonu `account`, część `.me-unread`; ukryte
  przy zerze); tytuł okna listy „Hejka IM (N)”; podpowiedź zasobnika z liczbą nieprzeczytanych (odmiana:
  1 / 2–4 / 5+) i czerwona kropka na ikonie. Kontrakt skórek: znacznik i slot `unread` (kontakt), znacznik `unread`
  (grupa), części `.unread-count`, `.unread-mark`, `.group-unread`, `.new-messages`.
- **„Oznacz jako nieprzeczytane”** (menu wiersza w „Powiadomieniach” i „Czaty → Moje”): rozmowa wraca do nieprzeczytanych
  bez licznika – program nie zna liczby, więc pokazuje „•”. Otwarcie rozmowy zdejmuje znak jak zwykle.
- **Otwarcie rozmowy z nieprzeczytanymi:** okno dostaje z archiwum tyle wierszy, ile nieprzeczytanych (najwyżej
  500), nie mniej niż „ostatnie N”; przed pierwszą nieprzeczytaną kreska „Nowe wiadomości”, okno przewija się do
  niej. Kreska znika po przejściu do innej zakładki.
- **Ostatnio zamknięte zakładki:** do 10, od najnowszej, bez powtórzeń; zamknięcie zakładki (także „Zamknij
  wszystkie”) dopisuje, otwarcie rozmowy usuwa, usunięcie konta czyści. Wejścia: menu zasobnika (podmenu),
  menu listy zakładek okna rozmów, Kontakty → „Ostatnio zamknięte zakładki…”. Pokój – ponowne dołączenie
  z zapamiętanym pseudonimem.
- Ustawienia → Rozmowa: „Pamiętaj nieprzeczytane…” (włączone), „Pokazuj widok „Powiadomienia”” (włączone),
  „Pamiętaj N ostatnich rozmów” (10–200, domyślnie 50 – długość listy widoku „Powiadomienia”).

### Archiwum przy przewijaniu w górę (2026-12-22, ponad wzór)

Przewinięcie rozmowy albo pokoju na samą górę (kółko, suwak, klawiatura, palec albo „Wczytaj starsze wiadomości”
w menu pustego miejsca) dokłada nad wierszami kolejną stronę 50 wiadomości z archiwum programu, w kolejności czasu
i bez przeskoku czytanych wierszy; następne przewinięcie – następną (polecenie `chat_archive_older`). Granica strony
to najstarszy pokazany wiersz: po identyfikatorze, bez niego po czasie (z liczbą wierszy z tej samej sekundy).
W pokojach i w sieciach z własną historią powtórzenia odsiewa porównanie wierszy. Koniec archiwum – napis
„W archiwum nie ma starszych wiadomości”; karta pełna (500 wierszy) – przycisk „Otwórz archiwum”.

### „Wczytaj ostatnią rozmowę” i sortowanie centrum akcji (etap 11, część A, 2026-12-09)

- **Wzór** (dekompilacja 2.6 `aLoadLastConvExecute` → `0xba1fb0`, wyjście w AQQ-RS
  `target/analysis/decomp51/`; formularz 3.0 ma tę samą akcję w menu podglądu): działa tylko w zakładce bez
  wierszy, nie w pokoju; otwiera archiwum rozmówcy, idzie od ostatniej wiadomości wstecz, dopóki odstęp między
  kolejnymi wiadomościami jest mniejszy niż **30 minut** (stała `30.0` porównywana z `MinutesBetween`), i dokłada
  ten ciąg (bez pustych treści) jako wiersze historii, po czym przewija okno.
- **Hejka:** zakładka zwykle ma już „ostatnie N” wiadomości, więc polecenie dokłada **poprzednią** rozmowę – ciąg
  bez przerwy ≥ 30 minut kończący się przed najstarszym wierszem zakładki (pusta zakładka – ostatnia rozmowa, jak
  wzór); kolejne wywołania sięgają coraz dalej. Najwyżej 500 wierszy w zakładce (nadmiar – najstarsze z dokładanej
  rozmowy pominięte). Brak wcześniejszej rozmowy – komunikat. Wejście: menu wiadomości i menu pustego miejsca
  podglądu (bez pokojów).
- **Centrum akcji, tryb Kontakty:** prawy przycisk na liście – menu „Sortowanie:” Alfabetyczne, Stan, Sieć,
  Ostatnie rozmowy, Ulubione (wybór w ustawieniach, domyślnie „Stan” – dostępni pierwsi). „Ostatnie rozmowy” –
  otwarte zakładki (od najnowszej), potem lista ostatnich rozmów, reszta alfabetycznie; „Sieć” i „Ulubione” – na
  razie alfabetycznie (jedna sieć, bez statystyk rozmów).
- Menu (`.popup`) jest nad warstwami okna (centrum akcji, szukanie) – wcześniej menu wlepek chowało się pod warstwą.

### Widok „Powiadomienia” (etap 11, część C, 2026-12-09)

Ponad AQQ (nazwa jak widok powiadomień AQQ). Trzeci przycisk paska widoków okna głównego (dzwonek) z czerwonym
licznikiem nieodczytanych zdarzeń – rozmowa z nowymi wiadomościami to jedno zdarzenie, pokój z samym znakiem
„nowe” też. Widok zastępuje kartę konta i listę kontaktów jak „Czaty”; „Kontakty” albo Escape (Wstecz na
Androidzie) wraca.

- U góry przełącznik „Wszystkie / Nieprzeczytane”; niżej ostatnie rozmowy ze wszystkich kont: nieprzeczytane na
  górze, potem od najnowszej, do liczby z ustawień (nieprzeczytane zawsze). Wiersz: ikona stanu kontaktu albo
  pokoju, nazwa, nazwa konta (przy kilku kontach), czas (dziś „gg:mm”, wczoraj „wczoraj”, starsze – data),
  początek ostatniej wiadomości („Ja: …” dla wysłanej), licznik albo kropka „nowe” pokoju; nieprzeczytane
  pogrubione.
- Klik albo Enter otwiera rozmowę (pokój – ponowne wejście z zapamiętanym pseudonimem), ↑/↓/Home/End wybór,
  Delete – „Usuń z widoku” (archiwum zostaje). Menu: Otwórz, Oznacz jako przeczytane, Archiwum, Wizytówka (nie dla
  pokoju), Usuń z widoku | Oznacz wszystkie jako przeczytane, Usuń wszystko z widoku (nieprzeczytane zostają).
- **Inne zdarzenia** (`events.json` w katalogu danych, `hejka-core::events`; do 200, starsze niż 30 dni
  wypadają, zapis atomowy razem z listą rozmów): prośba o autoryzację (pasek nad listą zostaje; odpowiedź z paska
  albo z menu kontaktu oznacza zdarzenie jako przeczytane, klik wraca do listy z paskiem), odrzucenie albo cofnięcie
  autoryzacji (klik – rozmowa), odebrany plik (klik – transfery), zaproszenie do pokoju (klik – okno dołączania
  z hasłem z zaproszenia; hasło nie trafia do okna listy), „Daj mi znać” (kontakt dostępny; klik – rozmowa), błąd
  logowania konta (klik – Ustawienia → Konta; połączenie konta oznacza go jako przeczytany). To samo nieprzeczytane
  zdarzenie się nie powtarza. Ikony: `contact-add`, `block`, `save`, `rooms`, kula stanu, `notice-error`.
  Komunikaty okna głównego (0.9.3, prośba użytkownika 2026-12-14 – ponad wzór): ostrzeżenia i wyniki poleceń
  z programu, sieci i wtyczek nie są paskami nad listą, tylko wpisami „Komunikat” (rodzaj `notice`, bez konta,
  do 300 znaków, ikona `notice-warning`, klik – przeczytany); ten sam nieprzeczytany tekst – jeden wpis z nowszym
  czasem. Wyłączone w Ustawienia → Powiadomienia („Komunikaty programu”) – pasek jak dawniej. Inne okna – paski
  bez zmian.
  Bez „pliku przychodzącego” – pliki przychodzą jako odnośniki w wiadomości (rozmowa w widoku); bez „wiadomości
  od nieznajomego” – program nie ma jeszcze blokowania nieznajomych (wiadomość i tak jest rozmową w widoku).
- **Telefon** (2026-12-10): widok po uruchomieniu – `chat.start_view` („auto” – Kontakty jak wzór, od 2026-12-21
  także na telefonie – prośba użytkownika; wcześniej Powiadomienia; opcja w Ustawienia → Rozmowa tylko na telefonie). Stuknięcie w powiadomienie
  systemu przełącza okno główne na „Powiadomienia”, a powiadomienie o wiadomości otwiera też rozmowę – Wstecz
  z rozmowy wraca do widoku. Powiadomienie bez rozmowy (np. prośba o autoryzację) – sam widok.
- **Rodzaje zdarzeń** (Ustawienia → Powiadomienia → „Widok „Powiadomienia””, `notify.events`, domyślnie wszystkie):
  wyłączony rodzaj nie jest zapisywany, a zapisane wcześniej są ukryte w widoku i nie liczą się w liczniku
  (ikona widoku, zasobnik); po ponownym włączeniu wracają. Rozmowy z nowymi wiadomościami są zawsze.
- Skórki: szablon wiersza `event`; w szkielecie okna głównego miejsce `events` jest nieobowiązkowe – skórka bez
  niego dostaje widok za widokiem „Czaty” (pierwsze miejsce nieobowiązkowe kontraktu, pole `optional`).

## Usługi XMPP (wzór: `frmServiceDisco`, `frmSearch`, `frmTransport`, `frmChatEditor`)

- Przeglądarka usług (657×424): Program → Zaawansowane → Przeglądarka usług; na start serwer pierwszego połączonego
  konta. Lista usług zamiast drzewa (jeden poziom; dwuklik przechodzi do usługi, Wstecz/Dalej). Właściwości usług
  pobierane dla najwyżej 100 pozycji, na serwerze rozmów – wcale. „Dołącz” na serwerze rozmów proponuje
  `pokoj-NNNN@serwer`.
- Wyszukiwanie (755×424): Kontakty → Wyszukaj kontakty…; katalogi z usług serwera konta z `jabber:iq:search` albo
  jeden z przeglądarki. Wyniki – kolumny z odpowiedzi; „Dodaj kontakt” (i dwuklik) bierze identyfikator i pseudonim.
- Transporty (433×393): lista bramek serwera (tożsamość `gateway` z rejestracją) albo adres wpisany ręcznie →
  formularz z serwera → wynik; „Odłącz transport” (`<remove/>`) przy istniejącej rejestracji. Bramki nie trafiają
  same na listę kontaktów (robi to bramka prośbą o autoryzację).
- Komendy Ad-Hoc (703×347, XEP-0050; wzór `frmAdHoc`): po lewej lista komend (nazwa, węzeł w podpowiedzi), po
  prawej pole uwag (73 px; puste – „Brak dodatkowej informacji.”) i formularz kroku, w stopce „<< Wstecz” (tylko
  gdy usługa podaje akcję `prev`), „Wykonaj”, „Anuluj”. Pusta lista albo błąd listy – „Serwer nie posiada obsługi
  komend Ad-Hoc.”; koniec sesji – „Polecenie zostało wykonane.” (gdy usługa nie przysłała uwag). „Wykonaj” bez
  sesji uruchamia zaznaczoną komendę (trwająca sesja innej komendy jest anulowana), w sesji wysyła akcję domyślną
  (`execute` z `<actions/>`), inaczej `complete`, `next` albo `execute`. Formularz wyniku (`result`) – do odczytu.
  Odstępstwo: wzór miał tylko komendy serwera konta; Hejka także usługi z przeglądarki i klienta kontaktu.
  Limity: najwyżej 200 komend, 20 uwag po 2000 znaków, węzeł do 1024, sesja do 256 znaków; odpowiedzi ze
  stanem i formularzem tylko od adresata zapytania. Serwer testowy: komenda „Wiadomość dnia” (`motd`).
- Formularze XEP-0004 i klasyczne (pola `username`, `password`, `nick`, `first`, `last`, `email`…) – jeden kod okien
  (`forms.js`) dla konfiguracji pokoju, wyszukiwania, transportów i komend Ad-Hoc.
- Wersja programu i ostatnia aktywność (menu kontaktu → Więcej): pytanie do najlepszego zasobu; niedostępny kontakt
  – wersja: komunikat, aktywność: pytanie do adresu bez zasobu (serwer podaje czas od rozłączenia). Wynik w pasku
  komunikatów listy. Program sam odpowiada na `jabber:iq:version` („Hejka IM”, wersja, system),
  `jabber:iq:last` (0 – połączony) i `disco#info` (tożsamość `client/pc`, na Androidzie `client/phone`).
- Ulubione pokoje: okno „Ulubione pokoje rozmów” (393×431 jak edytor serwerów), lista w Kontakty → Pokoje rozmów,
  „Dodaj do ulubionych…” w menu pokoju, „Wchodź do pokoju po połączeniu”.
- Lista pokoi rozmów (wzór: widok „Czaty” okna głównego `pnMultiChat` i „Edycja serwerów czatowych” `frmChatEditor`):
  widok okna głównego. Pod menu pasek widoków z ikonami (własne grafiki SVG `app/ui/icons/view-*.svg`: osoba –
  Kontakty, grupa osób – Czaty; nazwa w podpowiedzi); „Czaty” (też Kontakty → Pokoje rozmów → „Czaty – lista pokoi”) zastępuje kartę konta i listę kontaktów,
  powrót: „Kontakty”, „◀”, Escape, Backspace na liście, systemowe Wstecz na Androidzie. U góry „◀”, „⚙ ▾”
  (ustawienia) i serwer („Pokoje rozmów na:”; bez połączenia „Połącz się z serwerem Jabber”), w środku pokoje (nazwa – pusta: część adresu przed
  `@`; 🔒 – hasło, ● – jesteśmy w pokoju, „stały”/„tymcz.”, liczba osób), w czasie wczytywania „Wczytywanie pokoi
  rozmów…” z paskiem postępu, na dole Dołącz (też dwuklik, Enter, na ekranie dotykowym dotknięcie), Utwórz (okno
  tworzenia z kontem i serwerem pokoi), Odśwież. Serwery: każde połączone konto (usługa z MUC, bez bramek), potem
  serwery z edycji – przez preferowane konto, gdy połączone, inaczej przez pierwsze połączone; dla nich usługą jest
  pozycja z tożsamością `conference` (albo sam serwer, gdy to usługa pokoi). Dane pokoju z `disco#info`:
  `muc_persistent`, `muc_passwordprotected`, `muc#roominfo_occupants` (XEP-0128); zapytań najwyżej 10 naraz.
  Menu ustawień: Filtr pokoi (Wszystkie pokoje | Własne | Stałe, Tymczasowe | Nie pokazuj pustych), Normalizuj nazwy
  | Edycja serwerów rozmów…; „Wszystkie” zdejmuje resztę, „Stałe” i „Tymczasowe” wykluczają się, bez żadnego
  warunku wracają „Wszystkie”; filtr w ustawieniach (`room_list.filter`). Edycja serwerów – okno dialogowe w oknie
  głównym (lista, Nazwa wyświetlana, Serwer (host), Preferowane konto: „Dowolne konto (domyślnie)” albo konto; Dodaj,
  Usuń, OK, Anuluj); zmiana pola od razu zmienia zaznaczony serwer, OK z pustą nazwą albo serwerem zaznacza ten
  wpis: „Uzupełnij brakujące pola lub usuń zaznaczony serwer z listy.”; lista w `room_list.servers` (do 100).
  Przybliżenia jak w AQQ-RS: „Własne” – pokoje, w których mamy przynależność właściciela albo administratora (z pokoi,
  do których weszliśmy); kolejność – liczba osób malejąco, potem nazwa; „Normalizuj nazwy” – wielka pierwsza litera
  i podkreślenia jako spacje. Domyślna lista serwerów – „jix.im (domyślny)” (jak we wzorze jeden serwer publiczny;
  bez zapisanej listy w ustawieniach, zapisana pusta zostaje pusta). Bez pozycji „Pomoc”. Serwer testowy odpowiada na disco usługi pokoi
  (`muc.<domena>`: pokoje bez blokady konfiguracji) i pokoju (stały/tymczasowy, hasło, liczba osób).
- Oznaczenia kontaktów (menu kontaktu → Więcej): VIP (pogrubiony, na górze grupy), „Zawsze widoczny” (także przy
  ukrywaniu niedostępnych), „Daj mi znać, gdy będzie dostępny” (⏰ przy nazwie, jednorazowy dymek). Zapis
  w ustawieniach według adresu (małe litery), wspólny dla kont.
- Scalanie grup: zmiana nazwy grupy na nazwę istniejącej pyta „Scal grupy” i przenosi kontakty.

## Wiele kont i zasoby (wzór: pasek stanu i karta konta `frmMain`, `muResources`, `frameAccounts`)

- Menu stanów karty „Ja” działa jak makro wzoru – ustawia stan i opis wszystkich kont. Menu konta (kropka konta na
  pasku stanu) ma „Stan tego konta” ▸ (sześć stanów) i „Zmień opis tego konta…”; konto ze stanem wybranym osobno
  nie idzie za makrem, dopóki makro nie zostanie użyte ponownie. Autostan („Oddalony”/„Nieobecny” po
  bezczynności i powrót) zmienia tylko połączone konta bez stanu wybranego osobno i nie łączy rozłączonych.
  Podpowiedź kropki: konto, połączenie, stan i opis.
- Stan zbiorczy (karta „Ja”, zasobnik): najbardziej dostępny stan połączonych kont – Wolny, Połączony, Oddalony,
  Nieobecny, Nie przeszkadzać. Nazwa na karcie – pierwsze konto, przy kilku „konto (+N)”, podpowiedź – wszystkie.
- Zasoby: pod opisem na karcie „Ja”, gdy któreś konto jest połączone – „Zasoby: N połączenie/połączenia/połączeń”
  (odnośnik) albo „Brak zasobów.”. Menu: dla każdego konta z innymi połączeniami nagłówek z adresem konta, pod nim
  zasoby „nazwa – stan (opis)”; wybór otwiera rozmowę z „konto/zasób”. We wzorze brak kontaktu tworzy kontakt
  tymczasowy – tu rozmowa z pełnym adresem nie potrzebuje kontaktu na liście (nie trafia do „Spoza listy”).
  Pamiętanych jest do 32 połączeń na konto; lista znika po rozłączeniu konta.
- Zasoby kontaktu (2026-12-13, wzór: AQQ 3.0.2.82 – dekompilacja projektu `aqq3`, surowe wyjścia
  `target/analysis/aqq3/decomp-resources/`). **Poprawka do ANALIZY AQQ-RS** (§ menu kontaktu: „W AQQ nie ma podmenu
  zasobów…”) – to opis AQQ 2.6; AQQ 3 ma wybór zasobu. AQQ 3 trzyma wpis na każdy zasób kontaktu (zasób, stan,
  priorytet obecności). Dwuklik kontaktu: gdy rozmowa z tym kontaktem jest otwarta – przejście do niej; inaczej
  zebrane dostępne (nie rozłączone) zasoby kontaktu na tym koncie: jeden – zwykła rozmowa, kilka – menu przy
  kursorze z nazwami zasobów i ikoną stanu, malejąco po priorytecie, pierwsza pozycja pogrubiona (domyślna).
  Wybór otwiera rozmowę z tym zasobem (wysyłka na pełny adres). Menu kontaktu przy co najmniej dwóch dostępnych
  zasobach ma tę samą listę (u nas – podmenu „Wiadomość”). Okno rozmowy nie ma przełącznika zasobu.
  - Hejka: priorytet z obecności (`<priority>`, RFC 6121 -128..127; brak = 0, wartość spoza zakresu odrzuca parser
    strofy; wtyczka sieci podaje `priority` w `presence` – spoza zakresu = błąd) w `Event::Presence` i w modelu listy;
    zasoby sortowane: priorytet malejąco, przy równym – lepszy stan, potem nazwa. Ta kolejność wybiera też
    „najlepszy zasób” dla wersji programu i komend Ad-Hoc. Telefon: dotknięcie kontaktu działa jak dwuklik (menu
    zasobów – arkusz akcji), menu kontaktu – to samo podmenu.
  - Rozmowa z zasobem to osobna zakładka „kontakt/zasób”. Program przekazuje sesji listę otwartych zakładek
    z pełnym adresem; wiadomości, stany pisania, potwierdzenia doręczenia, prośby o uwagę i kopie z innych połączeń
    (carbons) od takiego zasobu mają wtedy adres „kontakt/zasób” i trafiają do tej zakładki. Bez otwartej zakładki
    zasobu – jak dotąd do rozmowy z kontaktem (adres bez zasobu). Archiwum: zakładka zasobu kontaktu z listy pisze
    i czyta wspólną historię kontaktu (adres bez zasobu); archiwum serwera (MAM) – bez zmian, zawsze bez zasobu.
  - Odstępstwa: podmenu „Wiadomość” ma nad zasobami pozycję „Do kontaktu” (rozmowa bez zasobu – inaczej przy kilku
    zasobach nie dałoby się jej otworzyć z menu); nieprzeczytane i „Ostatnie rozmowy” liczą zakładkę zasobu osobno
    (adres „kontakt/zasób”).
- Własny JID na liście kontaktów (2026-12-08) ma stan najlepszego połączenia konta, także bieżącego – serwer
  odsyła obecność do wszystkich zasobów razem z nadawcą (RFC 6121 §4.4.2), sesja podaje ją jak obecność
  kontaktu. Bieżące połączenie nigdy nie trafia do „Zasobów”, a wiadomość wysłana do samego siebie (do
  bieżącego zasobu) nie wraca jako przychodząca. „zasób (moje połączenie)” – ta sama nazwa w oknie rozmowy
  i w Historii (wspólna funkcja nazwy rozmówcy; wiadomość prywatna z pokoju – „pseudonim (pokój)”).
- Autoryzacja własnego JID (poprawka 2026-12-13). Wcześniej sesja odrzucała dodanie własnego konta („Nie można
  dodać własnego konta”) i ponowną prośbę, a prośbę `subscribe` od samego siebie (z innego klienta) po cichu
  pomijała – wpis zostawał bez autoryzacji („czeka”). Teraz własny JID można dodać jak każdy kontakt: dodanie
  wysyła `subscribe` do własnego adresu bez zasobu, serwer dostarcza prośbę do wszystkich zasobów konta
  (RFC 6121 §3.1.3), a każde połączenie przyjmuje ją samo (`subscribed`) – bez paska z prośbą, bo prosi zawsze
  własne konto (`from` wstawia serwer). Serwer zmienia wpis na „none + ask” → „from” → „both” i wysyła zmiany
  listy; okno pokazuje stan jak u innych kontaktów. Serwer, który sam traktuje własny JID jako „both”, prośby nie
  dostarcza – wtedy nic się nie dzieje. „subscribed”/„unsubscribe(d)” od samego siebie sesja pomija (zmianę
  przynosi lista); obecność własnych zasobów działa jak wcześniej – bieżące połączenie tylko jako stan kontaktu,
  nie jako „inne połączenie”. Zapytanie o własną wizytówkę z listy idzie bez adresata (XEP-0054). Serwer testowy
  prowadzi stan autoryzacji obu stron (prośba, zgoda, odmowa, cofnięcie; zapis listy go nie zmienia).
- Usunięcie konta (Ustawienia → Konta → Usuń): okno z opcją „Usuń konto także z serwera”; zaznaczona – drugie
  potwierdzenie („nie da się cofnąć”), konto musi być połączone, prośba `<remove/>` do serwera konta; z programu
  konto znika dopiero po odpowiedzi serwera, odmowa – komunikat z powodem.

## Adresy xmpp: i powiązania (wzór: Ustawienia → Powiązania)

- Adres `xmpp:` (RFC 5122) z akcją XEP-0147: bez akcji i `?message` – rozmowa (z zasobem – z tym połączeniem);
  `;body=` trafia do pola wpisywania, gdy jest puste – program nigdy nie wysyła treści z odnośnika sam. `?join` –
  okno „Dołącz do pokoju” z adresem i hasłem, `?roster` – okno dodawania kontaktu z nazwą i grupą, `?subscribe` –
  dodawanie kontaktu (wysyła prośbę o autoryzację), `?vcard` – wizytówka; nieznana akcja – rozmowa. Część
  „authority” (`xmpp://konto@serwer/…`) jest pomijana – używane jest pierwsze połączone konto.
- Granica danych: adres do 8192 znaków, `%XX` tylko jako poprawny UTF-8, bez znaków sterujących (w treści dozwolony
  nowy wiersz), JID sprawdzany jak każdy inny (małe litery), nazwa i grupa do 256 znaków, najwyżej 16 parametrów.
- Skąd: odnośnik w rozmowie (jak adresy WWW), argument uruchomienia, drugie uruchomienie programu (adres przechodzi
  do działającego okna; uruchomienie bez argumentów – ikona programu, AppImage – pokazuje na wierzchu okno listy,
  także schowane do zasobnika; z osobnym katalogiem danych `HEJKA_DATA_DIR` – osobny program), Android – intencja
  systemu. Adres z uruchomienia, gdy konta jeszcze się łączą, czeka na połączenie pierwszego konta; bez kont
  łączonych przy starcie – komunikat.
- Ustawienia → Powiązania: stan („Adresy xmpp: otwiera Hejka IM” albo inny program), „Otwieraj adresy xmpp:
  w Hejka IM” i „Usuń powiązanie” (Windows – rejestr użytkownika, Linux – plik `.desktop` i `xdg-mime`); tylko na
  życzenie użytkownika. Na Androidzie powiązanie daje instalacja (intencja z konfiguracji).

## Import i eksport kontaktów (wzór: `frmImpExp`, `frmTaskManager`, `frmProgress`)

- We wzorze okno importu i eksportu jest puste, dopóki opcji nie dodadzą wtyczki (lista opcji z usług SDK);
  tutaj opcje są wbudowane. Układ jak we wzorze: konto u góry, zakładki Import / Eksport / Inne, lista opcji
  z opisem, przycisk działania i Zamknij; klawiatura – ↑/↓ opcja, ←/→ zakładka, Enter, Esc.
- Import: plik programu (JSON `hejka-contacts` w wersji 1 – konto, kontakty z nazwą i grupami), CSV (kolumny `jid`,
  `nazwa`, `grupy` rozdzielone średnikiem, pierwszy wiersz może być nagłówkiem, pola w cudzysłowach jak w RFC 4180)
  albo inne konto z programu. Błędne adresy i powtórzenia są pomijane i liczone; plik do 4 MB, do 10 000
  kontaktów, nazwa i grupy jak na liście kontaktów. Na Androidzie wybór pliku bez filtra rozszerzeń (system nie
  zna typu `.json`/`.csv` u wielu dostawców).
- Eksport: lista kontaktów konta (bez „Spoza listy”) do pliku wybranego w systemowym oknie „Zapisz jako”; zapis
  atomowy, komunikat z liczbą kontaktów. W CSV pola zaczynające się od `=`, `+`, `-`, `@` dostają `'` (arkusz nie
  potraktuje ich jak formuł).
- Inne: „Usuń kontakty bez autoryzacji” (bez autoryzacji w żadną stronę i bez czekającej prośby), „Poproś ponownie
  o autoryzację” (kontakty, których stanu nie widać).
- Lista zadań: każda opcja najpierw buduje plan – pozycje „dodaj”, „uzupełnij” (dopisane grupy, nazwa tylko gdy jej
  nie było), „usuń”, „poproś o autoryzację” i pominięte z powodem (bez zmian, własne konto). Nic nie trafia na
  serwer przed „Wykonaj”; zmiany idą po kolei z odstępem, pasek postępu, potem sprawdzenie na liście kontaktów –
  „Gotowe” albo „Bez potwierdzenia serwera”. Wymaga połączonego konta; nowy plan zastępuje poprzedni, chyba że ten
  właśnie trwa.

## Pliki i awatary (wzór: `frmTransfers`, `frmDeliveryType`, `frmAvatar`, `frmProfileAvatar`)

Zestawienie formularzy i tekstów (`TFRMTRANSFERS.dfm`, `TFRMDELIVERYTYPE.dfm`, `TFRMAVATAR.dfm`,
`TFRMPROFILEAVATAR.dfm`, `Const.lng`) – stany transferu „Negocjacja”, „W trakcie”, „Zakończono”, „Przerwano”,
„Błąd połączenia”; limit awatara 100 KB; limit plików upuszczonych naraz – 10.

- **Wysyłanie.** Plik trafia do programu jako bajty (wybór w oknie, schowek – działa też na Androidzie) albo jako
  ścieżka (upuszczenie na okno rozmów); program kopiuje go do katalogu tymczasowego (`transfers/` w danych, czyszczony przy
  starcie; zwykły zapis bez `fsync` – to kopia robocza, po 4 pliki naraz, by okno pokazało się od razu jak w GG;
  na Androidzie bajty z okna idą jako base64 `{ "b64": … }` – IPC tam to JSON, a surowy `Uint8Array` stawał się
  obiektem „indeks → bajt”, wielokrotnie większym od pliku)
  i czeka na formę doręczenia. Są wśród plików obrazki – okno „Forma doręczenia” (jeden wybór dla
  wszystkich; obrazek większy niż 8 MB – tylko Plik/URL, napis „Zbyt duży rozmiar – wysyłka tylko w formie pliku
  lub jako URL”), same pliki – od razu jako „Plik”. Wysyłka: przydział miejsca z usługi serwera (XEP-0363),
  `PUT`, potem wiadomość. „Obrazek” i „Plik” wysyłają odnośnik w treści z `jabber:x:oob` (jak Conversations
  i Gajim – inne programy pokazują podgląd), „URL” – sam odnośnik tekstem. Wysłana wiadomość trafia do archiwum
  jak zwykła.
- **Formy doręczenia wtyczek** (od 0.9.10; rozwinięcie wzoru w miejsce chmur Dropbox/OneDrive z
  `frmDeliveryType`): wtyczka JS z `plugin.upload` i uprawnieniem `files.upload` dodaje przycisk do „Formy
  doręczenia”; przy takiej wtyczce okno otwiera się także dla zwykłych plików. Wybór → wpis transferu
  (Negocjacja) i `file-upload` tylko dla tej wtyczki; wtyczka podaje adres, pole pliku, pola formularza
  i nagłówki (`Authorization`, `Accept`, `Accept-Language`, `X-*`), a plik wysyła program
  (`http::upload_form` – `multipart/form-data` z losową granicą, nazwa pliku oczyszczona, `Content-Type` po
  treści i nazwie, bez przekierowań, tylko `https` na host z `plugin.http`). Wtyczka nigdy nie dostaje treści
  pliku, tylko odpowiedź serwera; odnośnik z `file-upload-done` (tylko `https`) program wysyła jak zwykłą
  wiadomość z okna. Granice: każdy krok wtyczki do 60 s, 16 wysyłek naraz, akcje tylko dla własnych wysyłek
  i w dobrej kolejności (`file-upload-send` raz). Domyślny tekst bez nawiasu („nazwa, rozmiar: odnośnik”) – „B)”
  w „(1,3 KB)” zamieniało się w emotkę. Test okna: `HEJKA_TEST_PLUGIN_HTTP` kieruje wysyłkę na lokalny serwer
  (jak dla wtyczek sieci – tylko z osobnym katalogiem danych).
- **Klient HTTP** (`hejka-xmpp::http`): `http` i `https` (rustls, certyfikaty systemu jak połączenie XMPP),
  przekierowania do 3, bez przejścia z `https` na `http`, limity czasu i rozmiaru, proxy z ustawień. Adresy
  lokalne i prywatne (pętla, sieci prywatne, link-local) są zablokowane – wyjątek tylko dla kont bez TLS (serwer
  testowy). Postęp do okna co 250 ms; przerwanie zatrzymuje przesyłanie i usuwa plik `.part`.
  TLS ogłasza ALPN `http/1.1` (2026-12-08): serwery dzielące port 443 między XMPP przez TLS i HTTPS (np.
  `xmpp.jix.im`, SRV `xmpps` → 443) rozdzielają połączenia po ALPN – bez niego `PUT` trafiał do serwera XMPP
  i kończył się „Connection reset by peer” (sprawdzone `openssl s_client` z ALPN i bez).
- **Odbiór.** Wiadomość będąca samym odnośnikiem `http(s)` dostaje kartę: nazwa z adresu, „Pobierz” (do folderu
  odebranych, wolna nazwa, plik `.part` → zmiana nazwy po pobraniu) i podgląd obrazka (rozszerzenie obrazka;
  rodzaj sprawdzany po treści, do 8 MB, pamięć ostatnich 24 podglądów). Odnośnik pozostaje zwykłym odnośnikiem.
  Od 2026-12-19 karta tylko dla adresu pliku – ścieżka kończy się nazwą z rozszerzeniem spoza stron WWW
  (`.html`, `.php`, `.aspx`…); zwykłe strony (`/`, `/watch?v=…`, `/news/2026`) zostają samym odnośnikiem.
- **Odbiór na Androidzie** (2026-12-08): pobrany plik przechodzi z katalogu danych programu do systemowych
  Pobranych, `Download/Hejka IM` (MediaStore, Android 10+ bez uprawnień; `ConnectionPlugin.kt`
  `publishDownload`), transfer zapamiętuje adres `content://` (rdzeń sprawdza go – `platform::check_content_uri`).
  „Uruchom” – `ACTION_VIEW` z prawem odczytu (system pyta, czym otworzyć), „Folder odebranych” i „Otwórz
  lokalizację pliku” – systemowe Pobrane (`DownloadManager.ACTION_VIEW_DOWNLOADS`). Android 7–9: plik zostaje
  w programie (Pobrane wymagałyby uprawnienia), otwierany przez kopię w `cache` i FileProvider. Wcześniej
  `open_path` wtyczki opener dawał systemowi gołą ścieżkę katalogu programu – żaden program jej nie otworzył.
- **Okno „Transfery plików”** jak wzór: lista bez nagłówków, pod nią „Folder odebranych”, „Usuń zakończone ▾”
  (menu: „Zawsze usuwaj przy zamykaniu okna” – zapisane w ustawieniach), „Zamknij”, wiersz stanu z liczbą
  aktywnych transferów. Lista do 200 pozycji, w pamięci programu (wzór też nie zapamiętywał listy).
- **Awatary.** Kontakt ogłasza skrót w obecności (`vcard-temp:x:update`) albo przez PEP (`urn:xmpp:avatar:metadata`);
  nowy skrót – pobranie z PEP (`urn:xmpp:avatar:data`) albo z wizytówki, sprawdzenie SHA-1 i rodzaju obrazka, zapis
  `avatars/<skrót>` i przypisanie w `avatars/index.json` (zapis atomowy). Przyjmowane tylko od kontaktów z listy
  i własnych kont (obcy nie zapełnią dysku). Własny awatar: PEP (dane, potem metadane z wymiarami) i wizytówka
  `PHOTO`, skrót w każdej następnej obecności; „Usuń” publikuje puste metadane i wizytówkę bez zdjęcia.
- **Edytor awatara**: obszar w ramce (kwadrat na środku podglądu) staje się awatarem 96×96 (XEP-0153 zaleca
  32–96 px); efekty liczone na pikselach (bez `ctx.filter`, którego WebKitGTK nie wszędzie ma); JPG z jakością
  obniżaną do zmieszczenia w 100 KB, znak ✔/✖ przy rozmiarze jak wzór.

- **Bezpośrednie przesyłanie (2026-12-13, etap 6)** – wzór miał SI z okna zgody `frmTransferAuth`; Hejka:
  - *Wysyłanie:* Jingle File Transfer (XEP-0234) przez IBB (XEP-0261/0047), porcje po 4096 B, do 8 w drodze bez
    czekania na potwierdzenie. Adresat – zasób rozmówcy o najwyższym priorytecie (z obecności); rozmówca
    niepołączony – komunikat. Okno „Forma doręczenia” ma „Bezpośrednio”; bez serwera plików (HTTP File Upload)
    albo plik ponad jego limit – „Plik” i „Obrazek” idą bezpośrednio same, „URL” wymaga serwera. Limit 100 MB.
  - *Odbiór:* oferta Jingle z IBB albo SOCKS5 (XEP-0260 – łączymy się z kandydatami nadawcy, także z jego
    pośrednikiem XEP-0065, bez własnych kandydatów; gdy nikt się nie połączy – `candidate-error` i czekanie na
    przejście nadawcy na IBB, `transport-replace`) oraz starsze SI (XEP-0096) z IBB. Pytanie w oknie głównym
    („Przyjęcie pliku”, Przyjmij/Odrzuć – jak pliki sieci z wtyczek), pozycja w „Transferach plików”, plik do
    folderu odebranych, zdarzenie „Odebrano plik”. Skrót z oferty (SHA-256, SHA-1) sprawdzany po odbiorze.
  - *Granice danych:* tylko IQ od pełnego adresu rozmówcy transferu; porcja do rozmiaru bloku, po kolei (`seq`),
    nie ponad zapowiedziany rozmiar ani 1 GiB; do 32 transferów naraz na koncie; do 8 kandydatów SOCKS5. Obca
    aplikacja Jingle (np. rozmowa głosowa bez obsługi) – `unsupported-applications`.
  - *Odstępstwa:* wysyłanie tylko przez IBB (bez własnych kandydatów SOCKS5 – adres komputera nie trafia do
    rozmówcy; IBB działa przez każdy serwer); wysyłanie SI – ✖ (klienty bez Jingle dostają plik przez serwer).

## Rozmowy audio/video (wzór: `frmVOIP`; etap 10, 2026-12-13)

- **Wzór:** okno „Rozmowa audio/video” (432×360): „Rozmawiasz z:”, JID, stan, czas `00:00:00`, „Głośność”,
  „Zakończ”, obraz 320×240 z własnym w rogu; odbiór „Odbierz/Odrzuć”, komunikaty `VOIPRejected`, `VOIPError`,
  `VOIPEnd`, `VOIPSenderCancel`, `VOIPAutoRejected`, dźwięki `SoundCallIn`, `SoundCallEnd`. Media szły własnym
  połączeniem p2p AQQ (porty TCP 8010–8016) – niezgodnym z innymi klientami.
- **Hejka:** sygnalizacja XMPP jak współczesne klienty – XEP-0353 (propose → proceed/reject/retract, kopie
  z innych urządzeń), Jingle RTP (XEP-0167) z ICE-UDP (XEP-0176), DTLS-SRTP (XEP-0320), BUNDLE (XEP-0338),
  XEP-0293/0294/0339; sesja bez zaproszenia (`session-initiate` od starszych klientów) też dzwoni. Media – WebRTC
  w oknie rozmowy (`call.js`); rdzeń przekłada SDP ↔ Jingle (`hejka-xmpp::sdp`), kandydaci ICE na bieżąco
  (`transport-info`). Serwery STUN/TURN – z serwera konta (XEP-0215), bez publicznych serwerów firm
  trzecich (adres użytkownika nie trafia do obcych). Serwer konta bez STUN (2026-12-14, np. jabster.pl – bez
  XEP-0215): STUN z rekordu DNS `_stun._udp` (RFC 5389 §9) domeny konta, a gdy go brak – domeny rozmówcy
  (jego serwer i tak uczestniczy w rozmowie; jix.im ma `_stun._udp` → `xmpp.jix.im:3478`). Bez tego strona
  bez STUN znała tylko adresy w sieci lokalnej i rozmowa między dwoma sieciami za routerami kończyła się
  błędem ICE, mimo poprawnej sygnalizacji (sprawdzone na jix.im ↔ jabster.pl).
  Od 2026-12-21 (prośba użytkownika): własne serwery STUN/TURN w ustawieniach „Kamera i mikrofon”
  (`media.ice_servers`, do 8, adres `stun:`/`turn:`/`turns:` sprawdzany w `parse_ice_url`) – przed
  serwerami konta i DNS; zapasowy publiczny STUN Google (`media.fallback_stun`, domyślnie włączony) tylko
  wtedy, gdy żadne źródło nie dało STUN/TURN (`hejka_xmpp::has_stun`) – wtedy Google zna adres IP
  użytkownika; brak STUN/TURN mimo to – okno rozmowy ostrzega, że połączy się tylko w sieci lokalnej.
  Zapasowy serwer TURN (2026-12-21, `media.fallback_turn`): nie wbudowany (publiczne TURN wymagają konta
  albo są tylko do testów – brak wiarygodnego bez klucza), wpisuje go użytkownik; używany wyłącznie po nieudanym
  zestawieniu („Błąd połączenia…” albo rozłączenie w trakcie łączenia). Od 2026-12-21 (prośba użytkownika – zgoda
  w oknie rozmowy przeszkadzała) okno ponawia samo, bez pytania (`call_start` z `relay`; rdzeń stawia ten TURN
  na początku listy i w rozmowie z `relay` go już nie proponuje – jedno ponowienie): dzwoniący po 2 s, odbierający
  po 8 s, chyba że rozmówca zadzwoni wcześniej (nowa rozmowa odwołuje odliczanie – bez dwóch rozmów naraz). Okno
  pokazuje serwer i odliczanie, „Połącz teraz” i „Nie ponawiaj”; informacja o tym, co widzi właściciel serwera,
  jest przy polu w ustawieniach. Pola serwerów (2026-12-21): adres, login i hasło (ukryte) osobno, lista
  z „Dodaj serwer”/„Usuń” (szablon Lit); do szkicu trafiają tylko wiersze z adresem `stun:`/`turn:`/`turns:`.
  Dostawcy zapasowego TURN (2026-12-21, prośba użytkownika; `hejka_core::turn`): oprócz własnego serwera
  Cloudflare Realtime TURN, rstream, Metered, Twilio i Xirsys – przed rozmową ponowioną program pobiera świeże
  dane (ważne 10 min) kluczem użytkownika: identyfikator w `media.fallback_key`, sekret w `secrets.json`
  (`turn`, polecenie `turn_secret_set`). Wspólnego klucza projektu nie ma i być nie może: dostawcy wymagają
  trzymania sekretu po stronie serwera, a Hejka nie ma własnego serwera – każdy użytkownik zużywa własny limit.
  Zapytanie przez pośrednika z ustawień, bez przekierowań, limit 10 s i 64 KiB; odpowiedź obca – tylko poprawne
  adresy `stun:`/`turn:`/`turns:`, najwyżej 8, wymagany TURN z danymi logowania; błąd bez adresu zapytania
  (Metered ma klucz w adresie). Nieudane pobranie – rozmowa idzie bez zapasu, okno pokazuje powód. Przycisk
  „Sprawdź” w ustawieniach (`turn_check`) pobiera dane i pokazuje adresy. ExpressTURN (darmowy: stałe dane,
  1000 GB) – jako „Własny serwer”; jego dane czasowe wymagają HMAC z sekretem planu płatnego – pominięte.
  Okno zakończonej rozmowy zostawione na ekranie wczytuje się od nowa przy nowej rozmowie (`call-changed`) –
  wcześniej nie wysyłało `call_ready` i blokowało przyjęcie następnej rozmowy. Diagnoza 2026-12-21: rozmowa wi-fi ↔ sieć komórkowa (IPv6 + 464XLAT,
  NAT operatora) wymaga przekaźnika; TURN jix.im przydziela adresy, ale nie przekazuje ruchu (strona serwera).
- **Okno:** treść wzoru (rozmówca, adres, stan, czas, głośność, „Rozłącz się”) plus „Wycisz” i „Kamera”; bez „Zrób
  zdjęcie” i „Aby móc mówić przytrzymaj CTRL” (tryb krótkofalówki wzoru – zbędny przy WebRTC z tłumieniem echa).
  Układ (2026-12-20, prośba użytkownika – przebudowa okna i widoku na telefonie) jak w dzisiejszych
  komunikatorach: ciemna scena na całe okno (420×520, pionowo); bez obrazu rozmówcy – duży awatar (fale, gdy
  dzwonimy), nazwa, adres (z zasobem, gdy dzwonimy na wybrane urządzenie), stan albo czas; z obrazem – obraz
  rozmówcy na całej scenie, nazwa i czas w półprzezroczystym pasku u góry, własny obraz w prawym górnym rogu.
  Na dole okrągłe przyciski: Mikrofon (wyciszony – jasne kółko), czerwone „Rozłącz się” zawsze na środku, Kamera
  (gdy jest obraz), nad nimi suwak głośności (na telefonie – przyciski telefonu). Koniec – powód i czas rozmowy,
  w miejscu „Rozłącz się” – „Zamknij”; zamknięcie okna kończy rozmowę. Telefon – ten sam widok na całe okno, większe
  przyciski, marginesy wcięć ekranu; w nagłówku widoku rozmowy z kontaktem „Rozmowa głosowa” i „Rozmowa wideo”
  (wizytówka przeszła do „⋯”, znaczek sieci na wąskim ekranie ustępuje nazwie).
- **Wybór urządzenia** (2026-12-20, poza wzorem – AQQ dzwonił do zasobu z najwyższym priorytetem): przy kilku
  dostępnych zasobach kontaktu „Rozmowa głosowa/wideo” w menu kontaktu i przyciski w nagłówku rozmowy dają wybór
  „Wszystkie urządzenia” (zaproszenie XEP-0353 na adres bez zasobu – dzwonią wszystkie) albo jedno urządzenie
  (zaproszenie na pełny adres z `<private/>` i `<no-copy/>` – bez kopii XEP-0280 dla pozostałych urządzeń,
  dzwoni tylko wybrane). Rozmowa z zakładką „kontakt/zasób” dzwoni od razu na ten zasób.
- **Granice danych:** wiadomości dzwonienia tylko od rozmówcy rozmowy; SDP z okna do 64 KiB, kandydat do 1 KiB;
  z sieci – limity treści, ładunków i kandydatów, wartości bez znaków sterujących (nie da się dopisać linii
  SDP); najwyżej 4 rozmowy na konto w rdzeniu, jedna w programie.
- **Linux (WebKitGTK):** WebKitGTK z Debiana jest zbudowany bez WebRTC (`RTCPeerConnection` nie istnieje mimo
  ustawienia `enable-webrtc`), więc dźwięk idzie natywnie: GStreamer `webrtcbin` w programie (`media.rs`) –
  mikrofon → (tłumienie echa `webrtcdsp`) → Opus; strumień rozmówcy → mikser → głośność → sonda echa → głośnik.
  Głośnik jest w systemie osobnym strumieniem (`as_call_stream`: `application.id` dla WirePlumbera, rola `phone` dla
  PulseAudio) – inaczej zapamiętana cisza dźwięków okien wyciszała rozmowy (2026-12-25).
  Opis sesji i kandydaci idą tą samą drogą co z WebRTC widoku (przekład `hejka-xmpp::sdp`); okno steruje
  (start, wyciszenie, kamera, głośność) i dostaje stan połączenia. Obraz (2026-12-14): kamera
  (`autovideosrc`) → 640×480, 15 kl./s → VP8 (`vp8enc`, ok. 600 kb/s) → RTP; obraz rozmówcy po zdekodowaniu
  i własny podgląd → JPEG (`appsink`, do 12 i 6 kl./s) → okno. Klatki nie idą zdarzeniami (duży kod JS
  w wątku głównym), tylko przez schemat `hejkaframe://localhost/remote|local` (tylko okno rozmowy, ostatnia
  klatka, `no-store`); zdarzenie niesie numer, a okno bierze następną klatkę dopiero po wczytaniu poprzedniej.
  Bez kamery – odbiór obrazu (transceiver `recvonly`) i uwaga „Nie wykryto kamery…”. Dźwięk rozmówcy idzie do
  miksera przez pad-pośrednik bin-u odtwarzania (bezpośrednie łączenie padów z różnych bin-ów się nie udaje –
  do 2026-12-14 dźwięk rozmówcy na Linuksie nie dochodził). `webrtcbin` przyjmuje jeden serwer STUN – pierwszy z nazwą albo adresem
  IPv4 (IPv6 działa tylko w części sieci); adresy IPv6 w URL STUN/TURN w nawiasach, TURN z `?transport=`
  (wcześniej kolejne STUN nadpisywały poprzedni, a adres IPv6 bez nawiasów psuł URL).

- Brak odbioru (2026-12-13, ponad wzór – wzór czekał bez końca): wychodząca dzwoni najwyżej 60 s (jak
  Conversations), potem koniec z komunikatem „Rozmówca nie odebrał rozmowy.” i odwołanie zaproszenia (XEP-0353
  `retract`), więc pytanie „Odbierz/Odrzuć” u rozmówcy znika.
- Przychodząca rozmowa (2026-12-19, ponad wzór – wzór pytał oknem „Odbierz/Odrzuć” jak każde pytanie; do tej
  pory Hejka – pytaniem w oknie listy kontaktów): jak w komunikatorach osobne okienko (komputer: `ringing.html`
  bez ramki, na wierzchu, w prawym dolnym rogu – na Waylandzie przypięte layer-shell jak dymek; nie zabiera
  skupienia, więc pisanie w innym oknie nie odbierze rozmowy klawiszem) z awatarem i falami dzwonka, nazwą,
  rodzajem rozmowy, czerwonym „Odrzuć” i zielonym „Odbierz” (ikony białe – kształt ikony skórki jako maska).
  Telefon: ekran na całe okno główne (`.ring-overlay`, także po wczytaniu strony od nowa), Wstecz nie odpowiada
  na rozmowę (program schodzi do pulpitu, dzwoni dalej); gdy program jest w tle albo ekran zablokowany –
  powiadomienie kategorii „rozmowa” z „Odrzuć” (odbiorca akcji) i „Odbierz” (otwiera program – Android 12+ nie
  pozwala otwierać aktywności z odbiorcy), pełnoekranowa intencja (`USE_FULL_SCREEN_INTENT`), dzwonek kanału
  powtarzany do odpowiedzi; na ekranie – samo okno (bez drugiego dzwonka). Akcje wracają kanałem akcji
  powiadomień do rdzenia (`NotifyAction::Call`), który odpowiada tylko rozmowie, która właśnie dzwoni.
  Od 2026-12-21 (prośba użytkownika – jak systemowy telefon i komunikatory): przez cały czas rozmowy (dzwonienie,
  łączenie, rozmowa) rdzeń włącza `MainActivity` tryb „nad blokadą” (`setShowWhenLocked` + `setTurnScreenOn`,
  przed Androidem 8.1 flagi okna; polecenie `setCallScreen`) – ekran przychodzącej rozmowy i okno rozmowy widać
  bez odblokowania, ekran się włącza. Koniec rozmowy wyłącza tryb (program znowu za blokadą). Na zablokowanym
  ekranie systemowe Wstecz schodzi do blokady (rozmowa trwa), a nie do list programu.
  Nieodebrana po 70 s (dłużej niż minuta dzwoniącego) – odrzucenie i komunikat „Nieodebrana rozmowa od …”.

- **Rozmowa grupowa** (od 0.9.29, ponad wzór; konferencje sieci wtyczek z `group_calls`, najwyżej 4 osoby): przyciski
  „Zadzwoń” i „Wideo” w konferencji zaczynają rozmowę, a gdy już trwa, nad rozmową jest pasek z uczestnikami
  i „Dołącz”. Zaproszenie dzwoni tym samym okienkiem co rozmowa z kontaktem; w czasie innej rozmowy nie dzwoni,
  zostaje pasek. Okno `group-call` ma siatkę kafelków (uczestnicy i własny), mikrofon, „Rozłącz się”, kamerę
  i głośność, a po zakończeniu ekran z powodem i „Zamknij”. Jedna rozmowa programu naraz – grupowa i z kontaktem
  wykluczają się. Każdy łączy się z każdym (bez serwera mediów), stąd limit osób: łącze i procesor rosną z ich
  liczbą. Linux: kamera otwarta raz (`SharedCamera`), osobny obieg na uczestnika; tłumienie echa obejmuje tylko
  dźwięk własnego łącza.

### Kamera i mikrofon w ustawieniach (wzór: strona „Rozmowa Audio/Video” okna ustawień, 2026-12-15)

Wzór (DFM `TFRMSETTINGS`, strona `tsVoiceCall`): „Korzystaj z urządzenia” (`cbxDevices` – tylko kamera),
„Jakość wysyłanego obrazu” (Dostateczna, Dobra, Bardzo dobra, HD 720p), „Przetestuj, zobacz jak Cię widzą Twoi
rozmówcy” (okno podglądu `frmVideoPreview` 656×341), „Wysyłaj strumień video w trakcie rozmowy A/V”, odrzucanie
zaproszeń spoza listy i wszystkich. Hejka: strona „Kamera i mikrofon” w „Podstawowych ustawieniach” – wybór
mikrofonu, głośnika i kamery (wzór miał tylko kamerę; mikrofon i głośnik brał z systemu), próba mikrofonu ze
wskaźnikiem poziomu i odsłuchem, dźwięk próbny głośnika, podgląd kamery na stronie zamiast osobnego okna.
Wybór zapisują „OK” i „Zastosuj”, próba działa od razu. Linux: lista i próby z GStreamera (ten sam obieg co
rozmowy – urządzenie z listy to nazwa z `DeviceMonitor`, element tworzy GStreamer); inne systemy – WebRTC widoku
(`deviceId`, głośnik – `setSinkId`, gdy widok go ma; na Androidzie wybór głośnika nieczynny). Urządzenie
niepodłączone zostaje w ustawieniach („niepodłączone”), rozmowa bierze wtedy domyślne. Jakości obrazu
i odrzucania zaproszeń z tej strony wzoru program nie ma.

## Źródła powiadomień (wzór: `frmSourceAdd`, `frmSourceRSSEditor`, `frmSourceMailEditor`; etap 10)

- **Wzór:** „Kreator centrum powiadomień” i okno „Źródła powiadomień” (RSS lub Atom, Poczta, Facebook, Twitter,
  Blip; Włącz/Wyłącz, Edycja, Usuń, Zamknij); „Kanał RSS/Atom” (adres, nazwa), „Dodawanie poczty IMAP” (nazwa
  skrzynki, użytkownik, hasło, serwer, port, „Serwer wymaga połączeń szyfrowanych SSL/TLS”), komunikaty
  `NewsMailBadAuth`, `NewsMailFormNotValid`.
- **Hejka:** okno „Źródła powiadomień” z dwoma rodzajami (RSS lub Atom, Poczta) i listą (nazwa, rodzaj, adres,
  stan: działa / błąd / liczba nieprzeczytanych), edytory jak we wzorze (okna pytań). Wpisy – w widoku
  „Powiadomienia” (etap 11) razem z wpisami wtyczek: kanał – tytuł, opis, odnośnik `https`; poczta – „skrzynka:
  temat”, „Od: …” (nagłówki MIME dekodowane). Sprawdzanie co 15 min, „Odśwież” w oknie i w menu widoku.
- **Odstępstwa:** bez kreatora (okno źródeł wystarcza); serwisy społecznościowe ✖ (zamknięte API); poczta tylko
  IMAP (jak wzór), bez szyfrowania – odmowa (wyjątek: serwer na tym komputerze w testach).
- **Granice danych:** kanał do 4 MiB (klient HTTP programu: pośrednik, bez sieci lokalnej), do 50 wpisów,
  teksty bez HTML i znaków sterujących; poczta – `EXAMINE` (tylko odczyt), do 20 nowych naraz, limit 40 s;
  `news.json` zapis atomowy, uszkodzony – bez nadpisania; hasła skrzynek w `secrets.json`.

## Android (własne – wzór nie miał wersji na telefon)

- Jedno okno: okna programu otwierają się jako widoki na całym ekranie, nad listą kontaktów, z paskiem tytułu
  (tytuł okna) i strzałką Wstecz; widok otwarty z innego (np. wizytówka z ustawień) przykrywa go, Wstecz wraca
  do poprzedniego bez utraty wpisanych zmian; ponowne otwarcie okna, które już jest na stosie, przenosi je na
  wierzch. „Zamknij”/„OK”/„Anuluj” w oknie zamykają widok. Zamknięcie widoku rozmowy zamyka zakładki jak
  zamknięcie okna rozmów na komputerze. Najwięcej 8 widoków – najstarszy znika (ze stosu i z ekranu).
- Zmiana wielkości czcionki, skali ekranu, pogrubienia tekstu, kierunku pisma albo kolorów systemu (etap 12d M1.2,
  2026-12-16): aktywność nie jest odtwarzana (`configChanges`) – układ przelicza WebView, skalę tekstu ustawia
  `MainActivity` (`textZoom` z czcionki systemu), a otwarte widoki wczytują się od nowa, żeby ją przejęły (stos
  widoków, lista, połączenie i stan rozmów zostają; niezapisane zmiany w formularzu widoku przepadają). Powód:
  przy odtworzeniu wry niszczy stary WebView, wysyłając z głównego wątku do kolejki o 8 miejscach, którą
  opróżnia tylko ten wątek – gdy kolejka była pełna (zdarzenia rdzenia do okna), główny wątek czekał na siebie
  na stałe (ANR po drugiej zmianie czcionki z otwartymi Ustawieniami; stos z `adb bugreport`:
  `WryActivity.onDestroy` → `Rust.onWebviewDestroy` → `MainPipe::send` → `crossbeam_channel … send`). Tauri
  2.11 nie obsługuje też odtworzenia w pluginach (zostają przy pierwszej aktywności) – plugin programu bierze
  bieżącą aktywność od `MainActivity`.
- Odtworzenie aktywności przy żywym procesie z innego powodu (system zwolnił pamięć programu w tle, a usługa
  połączenia trzyma proces): strona okna głównego wczytuje się od nowa,
  wszystkie widoki są zamknięte (rozmowa – razem z zakładkami), lista i połączenie zostają. Do 0.7.1 rdzeń
  pamiętał wtedy widoki sprzed odtworzenia i „otwarcie” rozmowy tylko przenosiło nieistniejący widok na
  wierzch – rozmowa nie otwierała się ani z listy, ani z „Powiadomień”, ani z powiadomienia systemu aż do
  ponownego uruchomienia programu (zgłoszenie z telefonu 2026-12-10, odtworzone na emulatorze zmianą wielkości
  czcionki). Teraz okno główne przy wczytaniu zeruje stos widoków w rdzeniu, a rdzeń przy każdym otwarciu
  podaje stronę widoku – ramka powstaje, gdy jej nie ma.
- Widok rozmowy czeka gotowy: ~1,5 s po starcie (i po każdym zamknięciu rozmowy) okno główne wczytuje ukrytą
  ramkę rozmowy poza stosem widoków; otwarcie rozmowy ją przejmuje (bez wczytywania strony, skórki i emotikon)
  i dociąga rozmowy z rdzenia. Na komputerze (także w teście trybu telefonu) – bez zmian, rozmowa to okno.
- Wstecz systemu: najpierw menu, okno dialogowe albo podmenu, potem widok, potem tryb zaznaczania kontaktów
  (od etapu 12d M4.7 – wcześniej Wstecz kasowało zaznaczenie, a otwarte menu zostawało); na liście bez warstw
  program schodzi do pulpitu (nie kończy się – połączenie i usługa trwają, wiadomości dochodzą); kończy go
  tylko „Zakończ” (etap 12d M1.1, decyzja użytkownika 2026-12-16). Do 0.9.6 Wstecz na dnie stosu oddawał
  obsługę systemowi, a ten kończy aktywność uruchomioną nie z ikony (z powiadomienia, „Udostępnij”, adresu
  `xmpp:`) – razem z nią proces, usługę i połączenie. Warstwy w widoku (arkusz akcji wiadomości, pytanie „Wycofaj”,
  podmenu) zamyka ramka widoku przez `window.hejkaBack` – do 0.7.1 okno listy szukało `Hejka` w ramce (stała,
  nie właściwość `window`), więc Wstecz od razu zamykało cały widok (sprawdzone na emulatorze 2026-12-10).
  Gest Wstecz od krawędzi (nawigacja gestami) działa tak samo; podglądu „Wstecz z podglądem” nie ma – wywołanie
  zwrotne Wstecz w `MainActivity` jest zawsze włączone i nie śledzi postępu gestu.
- Wiadomość przychodząca: rozmowy nie wypycha na wierzch (opcja „Nowa wiadomość pokazuje okno rozmowy na wierzchu”
  dotyczy otwartego widoku); dymki – jako powiadomienia systemu z tytułem i treścią dymka. Dotknięcie
  powiadomienia o wiadomości otwiera rozmowę z nadawcą (jak kliknięcie dymka); powiadomienie sprzed ponownego
  uruchomienia programu otwiera tylko program.
- Powiadomienie o wiadomości (etap 12d M1.3, 2026-12-16; ponad wzór): jedno na rozmowę – kolejne wiadomości
  dopisują się (do 8 wierszy, styl rozmowy systemu z nadawcą, treścią i awatarem kontaktu), kanał „Wiadomości”
  z wyskakiwaniem (nowy kanał – ważności starego „default” program nie podniesie; zostaje dla próśb
  o autoryzację i komunikatów wtyczek), powiadomienia rozmów zebrane w grupę. Akcje: **„Odpowiedz”** – pole
  odpowiedzi w powiadomieniu; odpowiedź idzie jak z okna rozmowy (te same sprawdzenia i filtry wtyczek), trafia
  do rozmowy i archiwum, rozmowa staje się przeczytana, a powiadomienie zostaje z odpowiedzią „Ty” na końcu
  (błąd – wiersz „Nie wysłano: …” w powiadomieniu); **„Oznacz jako przeczytane”** – jak przeczytanie rozmowy
  w programie (licznik, znacznik „przeczytane”), powiadomienie znika. Przeczytanie rozmowy w programie też je
  zdejmuje. Akcja z powiadomienia to obce dane: znana nazwa, identyfikator powiadomienia rozmowy, niepusta
  treść, limit długości (`platform::parse_notify_action`, testy).
- Treść na zablokowanym ekranie (etap 12d, decyzja użytkownika 2026-12-16): Ustawienia → Powiadomienia →
  „Pokazuj nadawcę i treść wiadomości na zablokowanym ekranie” (tylko telefon, domyślnie włączone; wartość
  nie-logiczna w pliku – włączone). Wyłączona: powiadomienie ma `VISIBILITY_PRIVATE` z wersją publiczną
  „Hejka IM – Nowa wiadomość”, a ponieważ system przy domyślnym „pokazuj poufne treści” i tak pokazałby treść
  (kanału z wymuszonym ukryciem program nie utworzy – system pomija tę cechę kanału od programu), po wygaszeniu
  ekranu powiadomienia rozmów dostają treść zastępczą bez nadawcy, treści i „Odpowiedz”, a po odblokowaniu –
  pełną (program sprawdza odblokowanie co sekundę po włączeniu ekranu; `USER_PRESENT` nie docierał na emulatorze).
- Działanie w tle: dopóki konto łączy się, jest połączone albo czeka na ponowienie, stałe ciche powiadomienie trzyma
  program przy życiu i mówi, w jakim stanie są konta: „Łączenie…”, „Brak połączenia – ponawianie próby”,
  „Połączono – rozmowy docierają także w tle”, przy kilku kontach „Połączono 2 konta – …” albo „Połączono 1 z 2
  kont, 1 ponawia próbę” / „…, 1 łączy się”; przy pierwszym połączeniu system pyta o wyjątek od oszczędzania
  baterii, później przycisk w Ustawienia → Ogólne → „Działanie w tle” (stan odświeżany po powrocie do programu).
- Mniej pracy w tle (2026-12-28): źródła powiadomień (RSS, poczta) sprawdzane co godzinę zamiast co 15 min, a po
  powrocie na ekran od razu, gdy minął zwykły odstęp; bez sieci – wcale. Automatyczne oddalenie liczone co minutę
  zamiast co 10 s, kontrola zawieszenia wtyczek JS co 30 s zamiast co sekundę (ta także w schowanym oknie na komputerze).
- Kopia zapasowa systemu (2026-12-28): wyłączona w chmurze (`allowBackup="false"`, `data_extraction_rules.xml`).
  Przeniesienie na nowy telefon (Android 12+) obejmuje rozmowy i ustawienia, ale nie hasła, klucze OMEMO, sesje dodatków
  ani dane WebView – hasło trzeba wpisać od nowa, a telefon dostaje własne klucze OMEMO.
- DNS: serwer konta bez podanego adresu szukany jak na komputerze – rekordy SRV (`_xmpp-client`, `_xmpps-client`)
  przez serwery DNS systemu. Gdy program nie może ich odczytać (brak kontekstu Androida), łączy się z domeną konta
  na porcie domyślnym (bez SRV), a przyczyna nieudanej próby mówi o tym i podpowiada adres serwera w ustawieniach
  konta.
- Eksport kontaktów: okno „Zapisz jako” Androida daje dokument dostawcy treści (Pobrane, dysk w chmurze) – zapis
  przez system, komunikat z liczbą kontaktów jak na komputerze.
- Wąski ekran: podmenu paska menu rozwija się pod pozycją nadrzędną (wcięte), nie obok; okna z dwoma panelami
  (wyszukiwanie kontaktów, przeglądarka usług) mają panele jeden pod drugim, przyciski stopki się zawijają.
- Dotyk: dotknięcie kontaktu otwiera rozmowę (na komputerze – zaznacza), przytrzymanie włącza tryb zaznaczania
  (zob. niżej); na każdej liście, gdzie komputer otwiera pozycję podwójnym kliknięciem (konta w ustawieniach,
  usługi, Ad-Hoc, wyniki szukania, bramki, transfery, pokoje w „Czatach”, uczestnicy pokoju, import/eksport,
  centrum akcji, awatary kont), na telefonie wystarcza jedno dotknięcie – wybiera i otwiera (`onopen` w `h()`,
  `open` w szablonach; podwójnego dotknięcia nie ma). Menu bez skrótów klawiszowych (także „[F2]”/„[F3]”
  w archiwum), w ustawieniach bez opcji zasobnika.
- Widoczne odpowiedniki gestów i skrótów (2026-12-12, oba interfejsy telefonu): wiersze z menu kontekstowym
  (nagłówek grupy, wiersz „Powiadomień”, transfer, uczestnik pokoju, pozycja centrum akcji) mają po prawej „⋮”,
  które otwiera to samo menu co przytrzymanie (`Hejka.moreButton` – wysyła do wiersza `contextmenu`);
  dotknięcie wiadomości w rozmowie otwiera jej menu (bez „⋮” przy każdej wiadomości – zaśmiecał rozmowę;
  odnośniki, obrazki, odtwarzacz, reakcje, cytat i zaznaczony tekst – bez zmian). Zakładki rozmów mają „×”
  36 px, lista zakładek („≡”) jest zawsze widoczna i ma na telefonie „Znajdź w rozmowie…” i „Zamknij zakładkę”
  (odpowiedniki Ctrl+F, Ctrl+W, Ctrl+Tab); „Znajdź w rozmowie…” jest też w menu wiadomości i pustego miejsca
  rozmowy. „Popraw” (strzałka w górę) – w menu ostatniej własnej wiadomości. Zwykłe menu (bez nowego
  interfejsu) ma nagłówek obiektu jak arkusz, podmenu rozwija się dotknięciem (Wstecz zwija je przed
  zamknięciem menu), menu nie wyższe od ekranu (przewijane). Przytrzymanie bez nowego interfejsu to
  systemowe `contextmenu` WebView (jak w 0.6.0) – menu wierszy działają tak samo.
- Podpowiedź kontaktu (najechanie) na telefonie nie istnieje – opis, autoryzacja, zasoby i dopiski wtyczek
  (`contact_tip`) dochodzą do nagłówka menu kontaktu (arkusz albo zwykłe menu), gdy rdzeń odpowie.
- Rozmowa w pokoju: lista uczestników nie mieści się obok rozmowy – przycisk „Uczestnicy” (pierwszy na pasku
  narzędzi, tylko w pokoju) otwiera ją jako panel z prawej (80 % szerokości, do 300 px, nieprzezroczysty
  podkład pod półprzezroczystym tłem skórki), wiersze 44 px z „⋮”; dotknięcie uczestnika – wiadomość prywatna;
  zamyka „×”, dotknięcie rozmowy albo Wstecz (`Hejka.onBack`).
- Niski ekran (klawiatura przy dzielonym ekranie albo poziomo, wysokość widoku < 320 px – `visualViewport`):
  `data-hk-low` na `<html>` chowa pasek tytułu widoku, a w rozmowie temat pokoju, pasek nieznajomego,
  zakładki, narzędzia i stopkę – zostają wiadomości, pole pisania i „Wyślij”.
- Okna na 360 px (oba interfejsy): pokoje (dołączanie, tworzenie, konfiguracja z powiązaniami pod listą),
  usługi, Ad-Hoc, certyfikat, ulubione, import/eksport, rejestracja, wyszukiwanie, zadania, wizytówka (jedna
  kolumna, zakładki przewijane), konsola XML (pole strofy nad „Wyślij”), zablokowani (lista nad przyciskami),
  ustawienia (strony nie wychodzą za prawą krawędź – `fieldset` z `min-width: 0`, wiersze przycisków zawijane)
  – pola, przyciski, zakładki, przełączniki i wiersze list ≥ 44 px. Kadrowanie awatara: szczypanie dwoma
  palcami zmienia skalę (ten sam suwak co kółko myszy) na każdym telefonie. Zdjęcie z systemowego wyboru zdjęć
  (etap 12d M1.4): gdy dekodowanie samego pliku zawiedzie, edytor czyta jego bajty wprost (jak wysyłanie obrazka
  w rozmowie), rozpoznaje typ z treści (PNG, JPEG, GIF, WebP) i próbuje jeszcze elementem `<img>`; pusty albo
  nieczytelny plik – komunikat „Nie można odczytać wybranego pliku…” zamiast „nie jest obrazkiem”.

### Wstecz z podglądem i „Udostępnij do Hejki” (etap 12b, 2026-12-15)

- **Wstecz z podglądem** (Android 13+): manifest z `enableOnBackInvokedCallback`; `main.js` zgłasza, czy okno
  listy ma co zamknąć – widok, arkusz, menu, okno pytania, tryb zaznaczania, szukajkę, widok „Czaty” albo
  „Powiadomienia” (komenda `back_state`). Od etapu 12d M1.1 obsługa Wstecz programu (`MainActivity`) jest zawsze
  włączona: gdy nie ma czego zamknąć, program sam schodzi do pulpitu (`moveTaskToBack`) – bez systemowego
  podglądu powrotu do pulpitu (system pokazuje go tylko, gdy obsługę oddaje się jemu, a wtedy kończy aktywność
  uruchomioną nie z ikony).
- **Wstecz z podglądem w programie** (Android 14+, nowy interfejs, 2026-12-30): podczas gestu widok na wierzchu odsuwa się
  za palcem (do 30% szerokości) i odsłania poprzedni albo listę (`MainActivity` → `__hejkaBackPeek` → `peek` w `views.js`).
  Dokończony gest to zwykłe Wstecz – widok wysuwa się dalej z tego miejsca; przerwany wraca. Podglądu nie ma, gdy
  Wstecz zamknęłoby najpierw coś w widoku (szufladę, arkusz, obrazek, poziom ustawień) – strona mówi to przez `open()`
  przy `onBack(fn, open)`; obsługa bez `open` wyłącza podgląd tego okna. Bez animacji („ogranicz ruch”) – jak dotąd.
- **Udostępnij do Hejki:** filtr intencji `SEND` / `SEND_MULTIPLE` (dowolny typ) na aktywności głównej;
  `ConnectionPlugin` przekazuje tekst i adresy `content://` rdzeniowi (`share.rs`: tekst jak wiadomość, do 10
  plików, tylko `content://`, pliki do limitu wysyłki – czytane przez system i przygotowane jak z wyboru pliku).
  Okno listy pyta „Do kogo wysłać…?” (kontakty z nieprzeczytanymi i dostępni na górze); wybrana rozmowa

### Budowa interfejsu: moduł widoków i szablony Lit (etap 12d R8, 2026-12-19 – własne)

- Okna to zwykłe HTML, CSS i JS w `app/ui/` (Tauri 2, bez bundlera). Nawigacja między oknami ma jedno miejsce –
  `app/ui/views.js`: na komputerze okna otwiera rdzeń jako osobne okna systemu, na telefonie te same strony są
  ramkami na stosie okna głównego (`HejkaViews.host`), a strona okna rozmawia z oknem głównym tylko przez
  `HejkaView` (tytuł, zamknięcie, własny pasek, komunikat po zamknięciu, Wstecz, znacznik „Napisz”). Okno główne
  przyjmuje wiadomości tylko od ramki tego widoku z tego samego źródła; adres widoku – tylko plik okna z kotwicą.
- Szablony okien: Lit (lit-html) – `Lit.html` + `Lit.render` do DOM okna. Wartości trafiają do DOM jako tekst
  (jak `textContent`), funkcje surowego HTML nie są udostępniane, bez Shadow DOM i stylów w kodzie (skórki, CSP
  `style-src 'self'`). Okna przechodzą na Lit stopniowo – pierwsza lista „Listy zablokowanych”.
  dostaje tekst w polu pisania (bez wysyłania) i pliki do wysyłki (obrazki – okno „Forma doręczenia”).
  Anulowanie usuwa przygotowane pliki. Test – `share::tests`.

### Wielojęzyczność (2026-12-21 – własne)

- Językiem źródłowym jest polski, kluczem tłumaczenia – polski tekst; bez wpisu zostaje polski. Jeden katalog
  `app/lang/<kod>.json` służy rdzeniowi (`hejka_core::i18n`, `tr!`, `trn!`) i oknom (`app/ui/i18n.js`, `tr`, `trn`);
  odmiana przez liczby według CLDR. Katalog jest sprawdzany przy wczytaniu (rozmiar, te same pola `{…}`, forma
  `other`); zły – program zostaje przy polskim.
- Rdzeń ustawia język przy starcie i wstawia katalog każdemu oknu przed skryptami strony; ramki telefonu biorą go
  z okna głównego. Teksty z plików HTML tłumaczą się same. Polski jest domyślny, angielski wybiera się na stronie „Język”
  w ustawieniach (2026-12-24). Zasady i dodawanie języka: `docs/TLUMACZENIA.md`.
- **Android (od 0.9.29):** Kotlin nie czyta katalogu. Rdzeń przy starcie podaje mu przetłumaczone teksty
  (`app/src/android_texts.rs`), a `Texts.kt` zapisuje je w `SharedPreferences`, bo usługi i odbiorniki działają też bez
  rdzenia; bez zapisu – tekst polski. Kanały powiadomień są tworzone ponownie z tym samym identyfikatorem. Na
  telefonie niesprawdzone.
- **Dodatki (od 0.9.29):** tłumaczenia są w paczce dodatku (`languages`), więc nowy dodatek nie wymaga zmian
  w katalogu programu. Opis tłumaczy program (i sprawdza przy instalacji, czy po przetłumaczeniu mieści się
  w limitach), a katalog bieżącego języka dostaje wtyczka przy starcie.

### Nowy interfejs telefonu (etap 13, eksperyment – ponad wzór)

- Opcja Ustawienia → Ogólne → „Telefon” (tylko na telefonie): „Nowy interfejs telefonu (eksperyment)”
  (`touch.modern`, domyślnie wyłączona), „Pasek widoków na dole ekranu” (`touch.bottom_bar`, domyślnie
  włączona – decyzja użytkownika 2026-12-10, wariant B; wyłączona – pasek u góry jak wzór AQQ-RS), „Gesty
  przesuwania” (`touch.swipes`, domyślnie włączone; przytrzymanie działa zawsze). Wyłączony nowy interfejs –
  telefon wygląda i działa jak w 0.6.0. Włączony – okna dostają klasę `touch-modern` na `<html>` (obok
  `mobile`); wszystkie nowe elementy, gesty i style skórek są pod nią, więc komputer jest bez zmian.
- Test okna na komputerze: `HEJKA_TEST_PHONE=1` razem z osobnym katalogiem danych (`HEJKA_DATA_DIR`) daje tryb
  telefonu – wąskie okno główne (360×680), klasa `mobile`, styl Kompaktowy, bez ramki skórki; okna programu
  zostają osobnymi oknami (na telefonie – widoki). Scenariusz zrzutów `telefon`.
- Dotyk (A): przytrzymanie 500 ms (jak AQQ-RS) – własne, na zdarzeniach wskaźnika, zamiast systemowego
  przytrzymania WebView: bez zaznaczania tekstu i lupy (lista, widoki, menu i – od 0.7.1 – wiadomości rozmowy:
  systemowe przytrzymanie Androida trwa 400 ms i zaznaczało słowo przed własnym; treść kopiuje „Kopiuj”
  w arkuszu wiadomości), ten sam czas na każdym telefonie; ruch > 10 px albo
  przewinięcie anuluje, po przytrzymaniu dotknięcie się nie wykonuje, krótka wibracja (`navigator.vibrate`,
  uprawnienie `VIBRATE`; bez wibracji – tylko podświetlenie). Przytrzymanie otwiera to samo menu co prawy
  przycisk (grupa, wiadomość, zdarzenie, transfer); w polach do pisania zostaje systemowe (kopiuj,
  wklej). Przesunięcie poziome rozpoznaje się od 40 px przy przewadze nad ruchem pionowym (inaczej przewija
  listę), akcję wykonuje puszczenie po 88 px; element idzie za palcem, wraca sprężyście. Gesty nie startują
  w pasach 24 px przy lewej i prawej krawędzi (systemowe Wstecz). Animacje znikają przy „ogranicz ruch”
  systemu albo wyłączonej „Animacji okien”.
- Zaznaczanie kontaktów na telefonie (2026-12-12, oba interfejsy): przytrzymanie kontaktu włącza tryb
  zaznaczania – pasek nad listą widoków (✕, „Zaznaczone: N”, ⋮); w trybie dotknięcie dokłada albo zdejmuje
  kontakt (zamiast otwierać rozmowę; zdjęcie ostatniego kończy tryb), przytrzymanie zaznaczonego albo ⋮
  otwiera menu – przy jednym kontakcie zwykły arkusz kontaktu, przy kilku menu zaznaczonych (polecenia
  wtyczek `contacts`, konferencja). ✕, systemowe Wstecz, wybrane polecenie menu albo przejście do innego
  widoku kończy tryb. Jak Ctrl+klik na komputerze.
- Menu kompaktowe (B): przycisk menu (na dolnym pasku albo u góry) otwiera arkusz od dołu zamiast menu spod
  przycisku: uchwyt, przyciemnione tło (dotknięcie zamyka), przeciągnięcie uchwytu w dół zamyka, Wstecz zwija
  najpierw rozwiniętą sekcję, potem zamyka arkusz. Każde zamknięcie arkusza (także samo – tłem, uchwytem, Wstecz albo innym
  arkuszem) odkłada menu na jego miejsce w oknie, więc następne otwarcie je znajduje. Paski komunikatów nad listą
  (wszystkie okna): ten sam tekst, póki poprzedni pasek jest widoczny, nie dokłada nowego – pasek dostaje licznik
  „(×N)” i przechodzi na koniec. Na górze arkusza „Ja” (awatar z ikoną stanu, nazwa, stan
  i adres, opis, przycisk „Zmień opis…”), rząd stanów – jedno dotknięcie zmienia stan wszystkich kont, a przy
  kilku kontach wybór „Wszystkie konta” / jedno konto (Jabber albo sieci z wtyczki, np. „GG 12345”; konto sieci
  ma stany i ikony swojej sieci, z „Niewidoczny”, gdy sieć go ma; jedyne konto sieci z wtyczki – od razu jego stany); potem cztery szybkie polecenia (Nowa rozmowa,
  Dodaj kontakt, Szukaj, Dołącz do pokoju – te same akcje co w menu), a pod nimi te same listy co pasek menu
  (jedno źródło pozycji): skórka z `compact_menu: tabs` – zakładki Program / Kontakty / Pomoc, z `submenus` –
  Program i sekcje rozwijane w miejscu (rozwinięcie z animacją wysokości 0,2 s, bez niej przy „ogranicz ruch”);
  wygląd systemowy – zawsze sekcje (decyzja użytkownika 2026-12-10); zakładki 44 px.
  Stanów jest sześć (Połączony, Wolny, Oddalony, Nieobecny, Nie przeszkadzać, Rozłączony) – „Niewidoczny”
  mają tylko sieci z wtyczek, które go obsługują (menu ikony sieci), więc projektowy siódmy przycisk odpada.
- Pasek widoków (B): domyślnie na dole (decyzja użytkownika 2026-12-10) – Menu (ikona stanu), Kontakty, Czaty,
  Powiadomienia z licznikiem; karta „Ja” zostaje u góry z lupą („Znajdź na liście”), pasek stanu kont Jabber znika (stan
  pokazuje karta, przycisk Menu i arkusz); konta sieci z wtyczek (np. GG) zostają na pasku stanu nad dolnym
  paskiem – ikona sieci (pole 44×40 px) otwiera jej stany jak w klasycznym widoku, a bez takich kont pasek znika. Wyłączona opcja „Pasek widoków na dole ekranu” – pasek u góry jak
  wzór AQQ-RS: przycisk menu z ikoną stanu, nazwą konta, stanem i „▾”, przyciski widoków (pola 48 px) i lupa.
- Arkusze akcji (C): każde menu kontekstowe (przytrzymanie albo prawy przycisk – kontakt, grupa, wiadomość,
  wiersz „Powiadomień”, transfer) otwiera się jako arkusz od dołu z tymi samymi pozycjami – jedna zmiana
  w funkcji menu, okna podają tylko nagłówek: awatar z ikoną stanu, nazwa, stan i adres albo czas, opis albo
  skrót treści. Do czterech pozycji oznaczonych jako szybkie idzie do siatki nad listą (kontakt: Napisz,
  Archiwum, Wizytówka; wiadomość: Odpowiedz, Kopiuj), podmenu rozwijają się w miejscu, pozycje niszczące
  (Usuń, Wycofaj…) – w kolorze ostrzeżenia. Wiadomość: reakcje w pierwszym rzędzie arkusza zamiast podmenu
  „Reakcja”. Dotknięcie w arkuszu poza pozycją go nie zamyka – zamyka tło, przeciągnięcie, Wstecz albo wybór.
  Okna pytań (`<dialog>`) – zadokowane u dołu ekranu na pełną szerokość, z uchwytem, przyciski jeden pod
  drugim na całą szerokość (≥ 48 px).
- Gesty (D), wszystkie wyłącza „Gesty przesuwania” (każdy ma odpowiednik w menu): wiersz kontaktu w prawo –
  „Napisz” (rozmowa z fokusem w polu pisania), w lewo – wizytówka (decyzja użytkownika 2026-12-10);
  przesunięcie w bok poza wierszami (puste miejsce listy, nagłówki grup, Czaty, dolny pasek) – sąsiedni widok
  w kolejności przycisków (Kontakty → Czaty → Powiadomienia), nowy widok wsuwa się od strony gestu. Wiersz
  „Powiadomień” w prawo – „Oznacz jako przeczytane” (tylko nieprzeczytany), w lewo – „Usuń z widoku”: wiersz
  znika od razu, pasek „Cofnij” nad dolnym paskiem przez 5 s, dopiero potem polecenie idzie do rdzenia (zamknięcie
  programu w tym czasie – wiersz zostaje). Widok „Powiadomień” w nowym interfejsie (2026-12-21, projekt
  zaakceptowany przez użytkownika – kanwa „Hejka IM – nowy widok Powiadomień (telefon)”; szablon Lit, nie
  szablon skórki `event`): tytuł z „Oznacz wszystkie jako przeczytane” i „Źródła powiadomień”; filtry-pigułki
  Wszystkie (liczba wszystkich), Nieprzeczytane, Wiadomości, Prośby (autoryzacja, zaproszenie), Pliki, Źródła
  (wpisy wtyczek) – przy nich liczba nieprzeczytanych; sekcje Nowe (nieprzeczytane) / Dzisiaj / Wczoraj /
  Wcześniej; awatar według ustawień wyglądu jak na liście kontaktów (kształt ze skórki, „Wyświetlaj awatary”
  zawsze / przy zaznaczonym / wcale, „Nie wyświetlaj pustych awatarów”) z kropką stanu i plakietką rodzaju
  zdarzenia, a gdy awatar schowany – kropka stanu albo ikona jak w starym widoku; pokoje i zdarzenia bez
  kontaktu – kafelek z ikoną. Akcje w wierszu (te same polecenia co gdzie indziej): prośba – „Akceptuj”
  (z dodaniem w zamian) i „Odrzuć”, potem wpis znika; zaproszenie – „Dołącz”; plik – „Transfery”; błąd
  połączenia – „Połącz teraz”. Kolejne „Daj mi znać” w sekcji – jeden rozwijany wiersz „N kontaktów jest
  dostępnych”. Pusty filtr – „Wszystko przeczytane” / „Brak powiadomień” z „Pokaż wszystkie”. Na komputerze
  i w starym interfejsie telefonu – bez zmian. Wiadomość w prawo – odpowiedź z cytatem (jak „Odpowiedz”; tylko
  rozmowa, nie pokój, przy włączonych odpowiedziach). Szczypanie w rozmowie – wielkość wiadomości 80–160 %
  co 5 % (`touch.chat_font`, rdzeń przycina zakres; powiększenie całego podglądu, więc szablon skórki
  z czcionką w pikselach też rośnie); poza nowym interfejsem zawsze 100 %. Widoki (okna na stosie) wsuwają się
  z prawej, Wstecz wysuwa je w prawo; własnego gestu „od krawędzi = Wstecz” nie ma (systemowy). Przeciągnięcia
  listy w dół nie ma (decyzja 3). Kierunek przewijania przeglądarki (`touch-action`) ustawiany tylko w nowym
  interfejsie – telefon bez opcji przewija jak w 0.6.0. `touch-action` liczy się tylko do najbliższego
  przewijanego elementu, więc każda przewijana lista widoku potrzebuje własnego `pan-y` (lista pokojów „Czaty”
  go nie miała – do 0.7.1 przesunięcie w bok przełączało tam widok tylko myszą, nie palcem).
- Układ pod kciuk (E): w rozmowie przycisk „Wyślij” (52×48 px) obok pola pisania – wysyła jak Enter, fokus
  zostaje w polu (klawiatura się nie chowa); pole rośnie z treścią do 30 % ekranu, narzędzia (emotki, plik,
  uwaga, historia) w jednym rzędzie pod nim z polami 48 px. Na listach wiersze kontaktów i nagłówki grup ≥ 48 px,
  wiersze „Powiadomień” 56 px, przełączniki „Wszystkie / Nieprzeczytane” i przyciski „Czatów” 44 px; napisy
  dolnego paska bez pogrubienia (wybrany – kolor i pole), więc „Powiadomienia” mieszczą się w 90 px.
  Przy dużej czcionce systemu (130 %) napis zajmuje całą szerokość przycisku i kończy się wielokropkiem
  (etap 12d M2.8 – wcześniej wychodził poza ekran).
- Okna komputerowe w nowym interfejsie (etap 12d M2, 2026-12-17 – szybkie poprawki przed przepisaniem okien R0–R7;
  domyślny interfejs telefonu i komputer bez zmian, decyzja użytkownika P1):
  - Menu, arkusze, okna pytań i pasek „Cofnij” zawsze z pełnym tłem (`--hk-card`): skórki – także wbudowana –
    dają menu tło lekko przezroczyste (np. `rgba(16, 19, 29, 0.94)`), a na telefonie prześwitywały spod niego
    wiersze listy. Obrazy tła skórki zostają nad kolorem.
  - Przyciski „Zamknij” powtarzające „‹” paska widoku (klasa `view-close`: Dodatki, Transfery, Źródła
    powiadomień, Dostosuj swoje awatary, Archiwum, Przeglądarka usług, Import i eksport, Wyszukaj kontakty) są
    ukryte; „Anuluj” w oknach z zapisem (OK/Anuluj) zostaje.
  - Stopki okien zawijane w ekranie, przyciski ≥ 44 px bez łamania napisu; okna pytań (arkusz od dołu)
    przewijane, pola, pola wyboru, listy i przyciski (np. Sortowanie – „Wyżej/Niżej”) ≥ 44 px.
  - Dodatki: Skórki, Emotikony i Dźwięki jak Wtyczki – lista na całą szerokość, „Zainstaluj z pliku…” i „Usuń”
    w rzędzie pod nią, opis pod spodem, całe okno przewijane; lista wtyczek do 30 % ekranu (było 96 px).
  - Dostosuj swoje awatary: lista na całą szerokość, „Zmień/Usuń” pod nią.
  - Ustawienia → Dźwięki: „Graj” w jednej linii (≥ 64×44 px); pola tekstowe, liczbowe i listy wyboru stron ≥ 44 px,
    w wierszu z podpisem na resztę szerokości (Proxy).
  - Przeglądarka usług, Transporty, Ad-Hoc: przyciski narzędzi w jednym rzędzie przewijanym w bok, adres i węzeł
    na całą szerokość pod podpisami, „Przeglądaj” pod nimi.
- Import i eksport kontaktów (wszędzie, poprawka 2026-12-17): zakładki okna mają identyfikator `#tabs` jak pasek
  widoków okna głównego, więc dostawały jego reguły (przyciski po 42 px, tło paska) i napisy się zlepiały
  („ImportEksport Inne”); `services.css` przywraca w oknach usług wygląd zakładek.
- Rozmowa w nowym interfejsie (etap 12d M3, 2026-12-17):
  - Klawiatura nie wyskakuje sama: przy otwarciu rozmowy pole pisania dostaje fokus tylko po „Napisz”
    (polecenie w menu kontaktu, gest wiersza w prawo, „Nowa rozmowa”) – okno główne zostawia znacznik czasu
    (`__hejkaWriteAt`, ważny 5 s), który czyta ramka rozmowy i kasuje po udanym fokusie (ramka wczytana zawczasu
    bywa jeszcze ukryta – fokus ukrytego pola przepada, więc znacznik czeka na pokazanie widoku). Krótkie
    przesunięcie system bierze za dotknięcie – rozmowa otwiera się wtedy do czytania. Dotknięcie wiersza, powiadomienie
    i zmiana zakładki otwierają rozmowę do czytania; klawiatura – po dotknięciu pola.
  - Wysyłane pliki bieżącej rozmowy – dymki po prawej na końcu wiadomości: nazwa, „Przygotowanie wysyłki…” albo
    „Wysyłanie… 45%” z paskiem, po błędzie „Nie wysłano: <powód>” z „Ponów” i „Usuń”. Nieudana wysyłka przez
    serwer plików (obrazek, plik, adres) zachowuje swój plik tymczasowy – „Ponów” (`transfer_retry`) wysyła go
    jeszcze raz tą samą formą do tego samego rozmówcy (nowy wpis w Transferach), „Usuń” (albo usunięcie wpisu
    w Transferach, „Usuń zakończone”) kasuje plik; przy starcie programu katalog plików tymczasowych i tak jest
    czyszczony. Wysyłka bezpośrednia (Jingle) i pliki sieci z wtyczek – bez „Ponów”.
  - Komunikaty okna głównego (błąd wysyłki, „Nie ma ostatnio zamkniętych zakładek.”) – także krótki pasek na
    dole ekranu na 4 s, nad otwartym widokiem; wpis w „Powiadomieniach” zostaje.
  - Nagłówek: „☰” zawsze (także przy jednej rozmowie). Przy jednej rozmowie bez paska zakładek, zawsze bez stopki
    z godziną („pisze…” jest w nagłówku). Poziomo bez klawiatury widać wiadomości, pole i narzędzia; z klawiaturą
    (ok. 126 px) – dotychczasowy układ niski (wiadomości, pole, „Wyślij”).
  - Pusta rozmowa – napis „Napisz pierwszą wiadomość.” (pokój: „Brak wiadomości w tym pokoju.”).
  - Emotki: panel nad polem pisania (dawniej przykrywał pole), po wyborze zostaje otwarty i nie wywołuje
    klawiatury – można wstawić kilka; zamyka go dotknięcie poza panelem. Zestawy i komórki ≥ 44 px.
  - Wiadomość głosowa: przycisk mikrofonu otwiera nad polem pasek nagrywania – migająca czerwona kropka, czas,
    „Anuluj” (nagranie przepada), „Odsłuchaj” (zatrzymanie i odsłuch z „Wyślij/Usuń”), „Wyślij” (zatrzymanie
    i wysyłka od razu). Limit długości jak dotąd. Mikrofon potrafi się włączać kilka sekund – kolejne dotknięcie
    w tym czasie nie zaczyna drugiego nagrania (wszędzie).
  - Pasek stanu i nawigacji systemu (Android 15+ rysuje program pod nimi): pasy pod nimi w kolorze góry i dołu
    tego, co widać (nagłówek rozmowy, pasek widoku, dolny pasek – także ze skórki), ikony systemu jasne na
    ciemnym tle i ciemne na jasnym; sprawdzane co 0,7 s, zmiana wysyłana do `MainActivity` (`system_bars`).
    Wyłączenie nowego interfejsu przywraca wygląd motywu.
- Nagłówek pokoju (nowy widok rozmowy, wszędzie – 2026-12-17): nazwa pokoju z ulubionych, a bez niej – z serwera
  (disco#info pokoju, tożsamość „conference”, jedno zapytanie na pokój i okno), ta sama nazwa na karcie; do
  odpowiedzi i gdy nazwa to sam adres – „#adres” (karta – nazwa rozmowy) jak dotąd.
- Dziennik wtyczki (2026-12-22): karta „Dziennik” na stronie wtyczki z modułem WASM w Ustawienia → Dodatki (do 2026-12-24 – w oknie „Dodatki”), zwinięta. Wpisy
  akcji `log`, błędy (`error`), start i nieudany start sesji, zbyt długa obsługa zdarzenia. Trzymane tylko w pamięci
  (`hejka_core::plugin_log`): do 200 wpisów na wtyczkę i 500 znaków na wpis, powtórzenia liczone w jednym wierszu;
  znikają po zamknięciu programu i po usunięciu wtyczki. Otwarta karta odświeża się co 2 s; „Kopiuj” i „Wyczyść”.
  Treść pisze autor wtyczki, więc obok jest prośba o sprawdzenie jej przed wysłaniem komuś. Wpisy idą też jak dotąd
  na standardowe wyjście błędów (Android: logcat).
- Debugowanie wtyczki (2026-12-26): karta „Debugowanie” na stronie każdej wtyczki, zwinięta, zapis domyślnie wyłączony
  (`hejka_core::plugin_trace`): zdarzenia do wtyczki (→), jej akcje z czasem, wynikiem i błędem (←), konsola wtyczki JS (>)
  i zmiany stanu (•). Do 500 wpisów na wtyczkę i 16 wtyczek naraz, dane wpisu do 8 KiB; tylko w pamięci, bez standardowego
  wyjścia. Hasła, tokeny, nagłówki, ustawienia, magazyn, pola okien i treść gniazd oraz HTTP zastępuje długość, adresy tracą
  zapytanie; adresy kontaktów i treść rozmów zostają, o czym karta uprzedza. Wyłączony zapis kosztuje jeden odczyt flagi.
  Worker przekazuje `console.*` tylko w czasie zapisu, najwyżej 20 wpisów/s (poniżej granicy zalewu). Ślad błędu podaje
  wiersz w `plugin.js`, a przy odrzuconej akcji – miejsce jej wywołania. „Uruchom od nowa” tworzy nowy Worker,
  a przy wtyczce sieci „Połącz konta od nowa” wczytuje moduł przy ponownym połączeniu.
- Układ telefonu okien (etap 12d R0, 2026-12-17 – fundament przepisania okien komputerowych; tylko nowy interfejs):
  - Wspólne komponenty w `app/ui/mobile.js` i `mobile.css` (`Hejka.m`), czynne tylko pod `html.touch-modern`;
    okno, które je ma, buduje z nich swój układ w funkcji `mobileLayout()` z tych samych danych i akcji (logika
    okna zostaje jedna), a jego układ komputerowy znika (`body.m-built`). Na komputerze i w domyślnym interfejsie
    telefonu okna bez zmian; włączenie nowego interfejsu przy otwartym oknie buduje układ od razu.
  - Reguły telefonu okien (`.mobile`, `.touch-modern`) są w `mobile.css`, w sekcji na okno, a nie w arkuszu okna
    (R7, 2026-12-22); ogólne selektory zawęża `:where([data-hk-window="…"])`, które nie zmienia ich wagi.
  - Pasek widoku w oknie (K0): „‹”, tytuł bieżącego poziomu, do dwóch akcji ikonowych, „⋮” z resztą poleceń
    (arkusz akcji), lupa z polem szukania na żądanie. Okno z takim paskiem zgłasza go oknu głównemu (`ownBar`),
    które chowa wtedy swój pasek widoku – bez dwóch „‹” jeden nad drugim.
  - Poziomy w oknie (K1): Wstecz systemu, „‹” i Esc najpierw zamykają arkusz/menu, potem pole szukania, potem
    cofają poziom (z przesunięciem w prawo), dopiero na pierwszym poziomie zamykają okno; Wstecz na dnie stosu
    widoków – pulpit jak dotąd (M1.1).
  - Lista (K2): wiersze 56–72 px z ikoną albo awatarem, tytułem, podtytułem, przełącznikiem, „⋮” albo „›”;
    dotknięcie otwiera poziom (albo menu wiersza, gdy nie ma czego otwierać), przytrzymanie i „⋮” – to samo menu
    jako arkusz akcji z nagłówkiem obiektu; pusta lista – napis (z przyciskiem, gdy poziom nie ma akcji głównej).
  - Akcja główna (K3): przycisk na całą szerokość u dołu poziomu w kolorze wyróżnienia (albo pływający „+”).
  - Arkusz pytania (K5): te same pytania co okno pytania (`Hejka.askForm` – wspólny formularz), ale jako arkusz
    od dołu z uchwytem; Wstecz, dotknięcie tła i przeciągnięcie w dół = Anuluj; „Anuluj” i przycisk wykonania
    obok siebie po 48 px; klawiatura sama tylko przy jednym polu do pisania. Pole „gotowe wartości” (`choices`)
    – lista do dotknięcia zamiast listy rozwijanej.
  - Krótki komunikat (K10): wynik działania u dołu na 4 s z opcjonalnym „Cofnij”, nad akcją główną, pod arkuszami.
  - Zmienne skórki `--hk-m-bar-bg`, `--hk-m-row-height`, `--hk-m-touch`, `--hk-m-primary-bg`, `--hk-m-primary-fg`
    (kontrakt w wersji 1 – tylko dopisane, jak części `.m-*`); bez nich – barwy skórki.
  - Lista zablokowanych (okno próbne listy): przy kilku kontach najpierw lista kont („›”), dotknięcie – zablokowani
    tego konta z adresem konta w tytule; przy jednym koncie od razu zablokowani. Wiersz: adres, „Cały serwer” przy
    samej domenie, „⋮”/dotknięcie – „Odblokuj”. „Zablokuj…” – akcja główna z arkuszem pytania. Odstępstwo od okna
    komputerowego (zmiany zbierane, zapis „OK”): na telefonie zmiana idzie na serwer od razu, z komunikatem
    „Zablokowano/Odblokowano: <adres>” i „Cofnij” (jak zapis ustawień od razu – decyzja 2026-12-16).
  - Zmień opis (okno próbne pytania): arkusz z polem opisu na górze, zapamiętanymi opisami jako listą do dotknięcia
    (dotknięcie wpisuje opis do pola), odnośnikiem „Wyczyść zapamiętane opisy” i „Automatycznie archiwizuj nowe
    opisy”; „Zapisz” zamiast „OK”. Zapis jak dotąd (ten sam kod).
- Pytania i formularze na telefonie (etap 12d R1, 2026-12-17; tylko nowy interfejs):
  - Każde okno pytania programu (pytania, potwierdzenia, „Dodaj grupę”, „Zmiana nazwy” itd., we wszystkich oknach)
    jest arkuszem od dołu jak „Zmień opis”; Wstecz przy zwykłym oknie dialogowym (kreator, rejestracja, pytanie
    o połączenie) działa jak Esc tego okna, a nie samo zamknięcie bez odpowiedzi.
  - Formularz na cały ekran (K4): pasek z „‹” (Anuluj), tytułem i przyciskiem wykonania (np. „Dodaj”), etykiety
    nad polami 48 px, błąd sprawdzenia na górze formularza. „Dodaj kontakt” – formularz z polami jak okno pytania
    i z „Ostatnio pisali (spoza listy)” – adresy z ostatnich rozmów do dotknięcia (wpisują adres i konto).
  - Wybór kontaktu (K6) zamiast pola adresu: „Nowa rozmowa”/„Wyślij wiadomość do…”, „Udostępnij do Hejki”
    (z napisem, co jest udostępniane) i „Zaproś do pokoju” (także konferencja sieci z wtyczki). Na górze pole
    „Szukaj albo wpisz adres” (przy kilku kontach – żetony kont), niżej „Ostatnie rozmowy” (do 8) i „Kontakty”
    (wszyscy z listy, także rozłączeni i z grup „tylko dostępni”; dostępni pierwsi). Wpisany tekst zawęża listy
    i jest wierszem „Wpisany adres” (dla konta sieci z wtyczki sam login – domena konta dopisana; bez „@” przy
    Jabberze – napis „Adres ma postać nazwa@serwer”); Enter – jedyny pasujący kontakt, a bez takiego – adres.
    Adres sprawdza dalej rdzeń jak dotąd. Zaproszenie do pokoju: po wyborze – arkusz z wiadomością, potem
    komunikat „Wysłano zaproszenie”.
  - Kreator „Dodaj konto” i rejestracja na serwerze (K8): na cały ekran, w pasku „‹” i tytuł kroku, pod nim
    pasek postępu (wybór → dane → formularz serwera), „Dalej”/„Dodaj konto”/„Zarejestruj” u dołu na całą
    szerokość; „‹” i Wstecz – krok wstecz, na pierwszym – Anuluj (na komputerze Esc nadal zamyka kreator).
    Klawiatura nie wyskakuje sama na każdym kroku – pole dostaje fokus po dotknięciu.
  - Forma doręczenia: pasek „Wyślij jako” („‹” i Wstecz = Anuluj – przygotowane pliki są usuwane), podgląd
    obrazka, plik z „◀ ▶” przy kilku, formy (Obrazek, Plik, Odnośnik, Bezpośrednio) jako wiersze z opisem –
    dotknięcie wysyła; forma, której konto nie przyjmuje, jest wyszarzona.
  - Okno wtyczki: pasek z tytułem okna wtyczki, treść (tekst, obrazek, tabela, karta, pola z etykietami nad
    polami 48 px), przyciski u dołu na całą szerokość – OK/Tak/Akceptuj w kolorze akcji głównej; „‹” i Wstecz =
    Anuluj (jak ✕ okna).
  - Konta sieci z wtyczek na listach i w wyborach konta (Lista zablokowanych, Dodaj kontakt, Nowa rozmowa, Import,
    Konsola, Usługi, Wyszukaj, pokoje, „Powiadomienia”, okno wtyczki) jako „<sieć> <login>” (np. „Discord
    ola@example.org”) zamiast adresu `ola\40example.org@discord`; konta Jabbera – adres jak dotąd (także na
    komputerze).
  - Klawiatura w arkuszu widoku (zgłoszenie z R0): na emulatorze (Android 16) klawiatura pokazuje się w arkuszu
    ramki widoku zarówno po dotknięciu, jak i przy fokusie z kodu – arkusz stoi nad klawiaturą; zrzut bez arkusza
    zaraz po dotknięciu to stara klatka ekranu, nie błąd.
- Listy z akcjami na telefonie (etap 12d R2, 2026-12-17; tylko nowy interfejs):
  - Lista przestawiana (K7, `Hejka.m.reorder`): wiersz z uchwytem „≡” – przeciągnięcie palcem przesuwa wiersz,
    sąsiednie robią mu miejsce, puszczenie ustawia nowe miejsce; ten sam ruch bez gestu – „Wyżej/Niżej” w „⋮”
    wiersza i w arkuszu po dotknięciu (klawiatura fizyczna: Alt+↑/↓).
  - Sortowanie (Kontakty → Sortowanie…): na cały ekran zamiast okna pytania – „Sortuj kontakty według” i
    „Kolejność grup” jako listy przestawiane, grupa z „Usuń z kolejności” w „⋮”, „Dodaj grupę…” jako akcja główna
    (arkusz z wyborem grupy); każda zmiana zapisuje się od razu i od razu przestawia listę kontaktów, bez OK.
  - Dodatki (od 2026-12-24 strona Ustawień ze wszystkimi rodzajami w zakładkach, strona dodatku to kolejny poziom
    widoku; „Szczegóły i usuwanie…” na stronach Skórki, Emotikony i Dźwięki otwiera zakładkę ich rodzaju): lista (wersja i autor albo „wbudowany”; wtyczka – stan i przełącznik „Włączona” w wierszu; „⋮” Szczegóły/Usuń) → strona dodatku (ta sama
    co na komputerze – opis, a dla wtyczki stan, ustawienia, działania, źródła powiadomień, uprawnienia; „Usuń”
    w „⋮” paska). „Zainstaluj z pliku…” – przycisk nad listą. Strona wtyczki otwierana poleceniem wtyczki („open”)
    albo z menu ikony sieci – od razu na poziomie wtyczki; usunięty dodatek – powrót do listy z komunikatem.
  - Instalator dodatku: opis paczki na cały ekran (nagłówek, dane, opis, ostrzeżenia), „Włącz po instalacji” jako
    przełącznik, uprawnienia wtyczki jako lista czytelnym pismem (z serwerami przy sieci, https i XMPP) pod
    napisem „Uprawnienia – instalacja oznacza zgodę”, „Zainstaluj” jako akcja główna; Wstecz = Anuluj. Po
    instalacji okno się zamyka, a okno główne pokazuje krótki komunikat „Zainstalowano: <nazwa>” (widok w ramce
    prosi o niego okno główne – wiadomość `snack`, tekst do 300 znaków).
  - Moje awatary: konta z awatarami jako lista – dotknięcie otwiera edytor awatara,
    „⋮” Zmień…/Usuń (z pytaniem i komunikatem); konto sieci bez zmiany awatara – wiersz wyszarzony z napisem
    „Ta sieć nie pozwala zmienić awatara”; „Ustaw awatar…” – akcja główna (przy kilku kontach arkusz z kontem).
  - Transfery plików: lista od najnowszych z paskiem postępu w wierszu (trwające), stanem, rozmiarem, prędkością
    i czasem do końca w podtytule; dotknięcie odebranego pliku go otwiera, „⋮”/przytrzymanie – Uruchom, Otwórz
    lokalizację pliku, Usuń (albo Przerwij); w pasku „Folder odebranych” i „Usuń zakończone”, w „⋮” paska –
    „Zawsze usuwaj zakończone przy zamykaniu okna”. Wstecz zamyka okno jak „Zamknij” (z usunięciem zakończonych,
    gdy włączone).
  - Źródła powiadomień: lista źródeł (rodzaj i stan; przełącznik włączenia w wierszu) → strona źródła
    (sprawdzanie z przełącznikiem, stan z pełnym błędem, rodzaj, adres kanału albo skrzynka) z „Edytuj” i „Usuń”
    w pasku; „Odśwież” w pasku listy, „Dodaj źródło…” – akcja główna z arkuszem rodzaju (kanał RSS/Atom,
    skrzynka IMAP); edytory jako formularze na cały ekran (K4).
  - Formularz na cały ekran (K4) działa też w oknach z układem telefonu (wcześniej tylko w oknie głównym).
  - Wyszukaj kontakty: konto (przy kilku), sposób wyszukiwania i formularz katalogu, „Szukaj” jako akcja główna;
    wyniki – poziom wyżej jako lista („Wyniki (n)”), dotknięcie wyniku – pytanie „Dodaj kontakt” jak na komputerze,
    wynik dodania – krótki komunikat; Wstecz z wyników wraca do formularza.
- Nawigacja wielopoziomowa, profil i narzędzia na telefonie (etap 12d R3–R5, 2026-12-17; tylko nowy interfejs):
  - Ustawienia: pulpit kategorii jako lista z ikonami, strona – poziom wyżej z nazwą w pasku (Wstecz wraca do
    pulpitu; odnośniki z wnętrza strony też jako poziom). Każda zmiana opcji zapisuje się od razu (krótkie
    opóźnienie dla pól i suwaków, zaległy zapis przed zamknięciem okna) – bez OK/Anuluj/Zastosuj (decyzja
    użytkownika 2026-12-16; na komputerze bez zmian). Skróty klawiaturowe i Powiązania – ukryte na telefonie.
  - Archiwum: rozmówcy jako lista (liczba wpisów w podtytule) → rozmowa dnia z datą w nagłówku,
    „Wybierz dzień” w pasku (arkusz dat, bieżący zaznaczony) i „Usuń archiwum…” w „⋮”; archiwum otwarte
    z kontaktu – od razu na jego rozmowie, Wstecz do listy rozmówców. Usunięcie całej historii wraca do listy.
  - Wizytówka: karta na cały ekran, zakładki (Ogólne, Dom i praca, Opis) jako sekcje jedna pod drugą; przy własnej
    i kilku kontach – wybór konta; w pasku „Zapisz” (tylko własna, edytowalna) i „Pobierz dane z serwera”.
  - Edytor awatara, certyfikat serwera, Zadania, Konsola XML, Przeglądarka usług, Komendy Ad-Hoc
    (`Hejka.m.adopt`): pasek widoku z tytułem i najważniejszą akcją nad dotychczasową treścią okna (kolumna,
    przyciski zawijane, bez „Zamknij”/„Anuluj” – zamyka Wstecz; certyfikat: Wstecz = Anuluj, czyli bez połączenia).
- Widok „Czaty” na telefonie (etap 12d R6, 2026-12-17; tylko nowy interfejs, decyzja użytkownika 2026-12-16):
  - Na górze przełącznik „Moje | Przeglądaj”; na starcie „Moje”, potem widok pamięta ostatnią zakładkę (do końca
    działania programu, nie w ustawieniach).
  - „Moje”: sekcja „Pokoje” – pokoje, w których jesteś (podtytuł: początek ostatniej wiadomości albo adres),
    i „Ostatnie rozmowy” – jak w widoku „Powiadomienia” (nieprzeczytane z liczbą i pogrubione), bez pokoi z pierwszej
    sekcji. Dotknięcie otwiera rozmowę albo pokój (wejście z zapamiętanym pseudonimem); „⋮”/przytrzymanie –
    „Opuść pokój” albo „Usuń z ostatnich” (archiwum zostaje). Lista odświeża się przy zmianie ostatnich rozmów
    i kont. Pusta – napis i „Przeglądaj pokoje”.
  - „Przeglądaj” (nowy widok od 2026-12-24, logika wspólna z komputerem): serwer albo sieć – arkusz wyboru, obok
    „Odśwież” i filtr; pole szukania po nazwie i adresie; pasek postępu; lista z podtytułem (liczba osób, „na hasło”,
    „tymczasowy”, „jesteś w pokoju”) – dotknięcie dołącza albo otwiera, „⋮” – Dołącz i przypięcie. Foldery z powrotem
    nad listą; sieć z drzewem kanałów – przestrzenie (serwery) po każdym wejściu do widoku
    zwinięte (2026-12-24, także na komputerze), kategorie jako nagłówki. Pokazuje 200 wierszy i „Pokaż więcej” (serwery publiczne mają tysiące pokoi). „Utwórz pokój” – akcja główna. Serwer jest przeglądany
    dopiero po wejściu w tę zakładkę. Serwery rozmów – lista i formularz z zapisem od razu.
  - Dołącz do pokoju: pokój z listy jako nagłówek (pytamy tylko o pseudonim i hasło), bez wybranego – adres i ulubione
    pokoje, które wchodzą jednym dotknięciem. Nowy pokój: pod polami pełny adres. Konfiguracja pokoju: formularz serwera,
    powiązania poziom niżej (zmiana od razu na serwerze, odmowa przywraca stan), „Zniszcz pokój”, „Zapisz”.
  - Wstecz z rozmowy tylko zamyka widok (decyzja użytkownika 2026-12-24; tylko telefon): pokoje zostają otwarte
    w „Moje” i dalej odbierają wiadomości, wychodzi z nich „Opuść pokój” – po nim widać listę, a nie inny pokój.
    Pokój otwarty w tle gra dźwiękiem tylko przy wzmiance i nie otwiera widoku rozmów. Rozmowy z osobami zamykają się
    jak dotąd. Na komputerze zamknięcie okna rozmów nadal wychodzi ze wszystkich pokoi (jak we wzorze).
- Położenie i odświeżanie widoków wtyczek (2026-12-23, od 0.9.25, zlecenie użytkownika; AQQ nie ma obu funkcji):
  - Położenie mierzy WebView (`navigator.geolocation`), bez własnego kodu na system: GeoClue na Linuksie, usługi
    systemu na Windows, macOS i Androidzie (tam pytanie systemu o uprawnienie). Na Linuksie zgodę WebKitGTK daje
    `mic.rs` tylko oknu „Położenie” i oknu głównemu.
    `Hejka.position` próbuje najpierw szybkiego pomiaru z sieci, potem GPS – telefon bez sieciowej usługi położenia
    (sprawdzone na emulatorze) na pierwszy nie odpowiada.
  - Prośba wtyczki liczy się tylko po działaniu użytkownika (sieć 60 s, skrypt 5 s), jedna na działanie. Okno pokazuje,
    kto i po co prosi; zamknięcie to odmowa. Zaokrągla rdzeń (`hejka_core::location::Position::coarse`), więc
    dokładne współrzędne nie docierają do wtyczki.
  - Stała zgoda (`Record.location`) trzyma ostatnie przybliżone położenie i znacznik `measured`. Przy `measured` każda
    prośba to nowy pomiar w oknie głównym (`location-measure` → `location_measured`, do 18 s), a zapisane położenie jest
    tylko zapasem; miejsce wpisane ręcznie nie jest mierzone. Zgoda cofnięta w czasie pomiaru nie wraca.
  - Odnośnik do mapy (OpenStreetMap) w rozmowie to zwykły tekst w polu pisania – wysyła go użytkownik; działa
    w każdej sieci.
  - Pociągnięcie w dół działa tylko od góry przewiniętej treści, nie zaczyna się na polu ani suwaku i ma ten sam skutek
    co przycisk „Odśwież” i F5, żeby funkcja nie zależała od dotyku.
- Naklejki (2026-12-24, etap 12f, zlecenie użytkownika; AQQ ich nie ma):
  - Treść wiadomości niesie znacznik `{sticker:<id>:<nazwa>}` w osobnym wierszu, więc archiwum, historia i odpowiedzi działają
    bez zmiany formatu danych. Znacznik stawia tylko program (`hejka_core::sticker`); wpisany przez rozmówcę zostaje
    tekstem. Powiadomienia, cytaty i kopiowanie pokazują `[naklejka: nazwa]`.
  - Plik sprawdza rdzeń po zawartości: obrazek do 1 MiB z limitem wymiarów, Lottie z limitem rozmiaru, warstw i klatek,
    bez zasobów z sieci i czcionek. Kopie leżą w `naklejki/<źródło>/` z limitem miejsca.
  - Lottie rysuje `lottie-web` 5.13.0 (`app/ui/vendor/`, MIT, odmiana `lottie_light_canvas` bez wyrażeń i `eval`), wczytywane dopiero przy
    pierwszej takiej naklejce; animacja działa tylko, gdy naklejkę widać, i nie rusza przy `prefers-reduced-motion`.
  - Okno, zdarzenia i pamięć plików nie znają wtyczek: źródło (dziś API 3, `sticker-set`) wybiera `app/src/stickers.rs`,
    więc naklejki XMPP (XEP-0449) dołożą tylko swoje źródło.
  - GIF-y: wyszukiwarka sieci w tym samym oknie wyboru. Wysyła się adres jako zwykła wiadomość. Odebrany GIF dostaje
    obrazek zamiast adresu, gdy sieć dośle go osobno (`message-correct` z `media`), ale dopiero po pobraniu pliku.
  - Sama naklejka nie ma dymku (klasa `sticker-only` wiersza) – także w skórkach.
