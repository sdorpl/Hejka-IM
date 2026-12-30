# 12d – widoki telefonu: przepisanie okien komputerowych na układ mobilny ◐ (plan 2026-12-16)

Spis etapów: [PLAN.md](../PLAN.md)

Zlecenie użytkownika 2026-12-16: przegląd wszystkich widoków na emulatorze (0.9.6, Android 16, ok. 50 widoków)
i plan przepisania okien komputerowych na układ mobilny. Przegląd i zrzuty – `target/mobile-review/`
(`PLAN-MOBILNY.md` – inwentarz i błędy, `PLAN-PRZEPISANIA.md` – wzorce i układ docelowy każdego okna; poza repo).
Ponad AQQ (AQQ nie miał wersji na telefon) – odstępstwa do `docs/ANALIZA.md` § Android.

- ✅ (2026-12-21) Widok Powiadomień w nowym interfejsie według zaakceptowanego projektu: sekcje, filtry-pigułki,
  awatary według ustawień wyglądu, akcje w wierszu, grupa „dostępny”, pusty stan (Lit; zrzuty
  `telefon-powiadomienia` t30–t34); ☐ telefon; ✅ „Oznacz jako nieprzeczytane” (2026-12-23,
  `unread_mark_unread`, `Unread::mark_unread` w `recent.rs` + test): rozmowa wraca do nieprzeczytanych bez zmyślonego
  licznika („•” zamiast liczby); też w „Czaty → Moje”.

- ◐ (2026-12-23) Przegląd nowego interfejsu (zgłoszenie: listy wydarzeń dodatku nie dało się przewinąć). Poprawione:
  bloki widoku wtyczki nie ściskają się poniżej treści (lista była ucięta – też na komputerze w widoku bez działów);
  Przeglądarka usług i Ad-Hoc przewijają się w całości („Lista właściwości” miała zerową wysokość); okno wtyczki
  z tabelą przewija się w całości; przełączniki wierszy wyglądają jak na stronie wtyczki; pola wyboru w kolorze
  akcentu skórki w każdym oknie; pola Proxy na całą szerokość; błąd źródła powiadomień na czerwono bez podwójnego
  „Błąd:”; szuflada rozmów bez zaznaczania tekstu; usunięte powtórzenia: „Odśwież”/„Wyczyść” pod paskiem widoku,
  zapis awatara w pasku, nazwa skórki pod tytułem, „Inna reakcja…” obok „☺+”. ☐ Telefon.
- ◐ (2026-12-24) Porządek po przeglądzie (decyzje użytkownika). ☐ Telefon.
  - Nazwy: wszędzie „Archiwum” (było też „Historia”), „Moje awatary” (było „Dostosuj swoje awatary”), „Edytor awatara”
    – także na komputerze.
  - Arkusz menu bez poleceń, które są na kafelkach, dolnym pasku albo w „Dodatkach” (Wyślij wiadomość do, Dodaj kontakt,
    Znajdź na liście, Dołącz do pokoju, Czaty – lista pokoi, Zainstaluj dodatek z pliku).
  - „Dodatki” = wtyczki i instalacja; skórki, emotikony i dźwięki tylko w Ustawieniach, a z ich stron „Szczegóły
    i usuwanie…” otwiera listę tego rodzaju. Strona „Dodatki” Ustawień na telefonie ukryta.
    Od 2026-12-24 wszystkie rodzaje są na stronie w Ustawieniach, także na telefonie ([etap 8](08-wtyczki.md)).
  - Nowe widoki: „Czaty → Przeglądaj” (`browsePhone` w `rooms-view.js`: wybór serwera arkuszem, szukanie, filtr, postęp,
    pokoje, foldery i drzewo kanałów jako lista K2, 200 wierszy naraz), Serwery rozmów, Dołącz do pokoju, Nowy pokój,
    Konfiguracja pokoju (powiązania poziom niżej, zapis powiązania od razu).
  - Kształt awatarów: jedna opcja „Dostosuj wygląd” → według skórki / kwadratowe / okrągłe (`avatar_shape`,
    `WindowOptions`, test); obejmuje listę, rozmowę, Czaty, Powiadomienia i połączenia. Nieprzeczytane w „Czaty → Moje”
    – jedna plakietka na całym telefonie (kontakty, grupy, przypięte, Czaty, Powiadomienia,
    szuflada rozmów): kolor `--hk-unread`, 22 px.
  - Sprawdzone na telefonie (OnePlus 6T, Android 10, 2026-12-24): menu, Czaty, drzewo kanałów, Dołącz, Nowy pokój,
    Serwery rozmów, Dodatki ↔ Ustawienia, Wstecz. Po próbie: liczba osób bez powtórzenia w nazwie, konto ukryte przy
    pokoju z listy, „Utwórz pokój” schowane przy klawiaturze.
  - ✅ Wstecz z rozmowy zostawia pokoje otwarte, wychodzi z nich „Opuść pokój” (decyzja użytkownika 2026-12-24);
    w „Przeglądaj” serwery sieci dodatków zawsze zaczynają zwinięte.
  - ✅ Limity pod pokoje otwarte na stałe (2026-12-24, rozpoznanie w dodatkach po wersji 0.9.26): 128 konferencji
    sieci wtyczki (było 32), 192 otwarte rozmowy (było 64), 5000 węzłów drzewa kanałów (było 2000). Nazwa konferencji
    przy wejściu nie dokłada już wiersza „Temat: …” – widać ją w nagłówku; wiersz jest dopiero przy zmianie nazwy.

**Decyzje użytkownika 2026-12-16:**
- Nowe układy okien **tylko w nowym interfejsie telefonu** (`html.touch-modern`, eksperyment); domyślny interfejs
  telefonu i komputer bez zmian; nowy interfejs zostaje opcją.
- „Współczesne wiadomości” (potwierdzenia, poprawki, odpowiedzi, reakcje, wycofanie) **domyślnie włączone wszędzie**
  – odstępstwo od AQQ, wyłączane w Ustawieniach → Rozmowa.
- Wstecz na dnie stosu = przejście na pulpit z utrzymaniem połączenia; program kończy tylko „Zakończ”.
- Ustawienia na telefonie zapisują się od razu, bez OK/Anuluj/Zastosuj.
- „Czaty”: przełącznik **„Moje | Przeglądaj”** – „Moje” = ostatnie rozmowy i pokoje, w których jestem, od
  najnowszej, z nieprzeczytanymi (etap 11); „Przeglądaj” = dzisiejsza przeglądarka pokoi i serwerów dodatków.
- Powiadomienie: akcja „Odpowiedz” i treść na zablokowanym ekranie (opcja w Ustawieniach → Powiadomienia).
- Emotki: oba warianty – znak emoji albo kod tekstowy (opcja w Ustawieniach → Emotikony).
- Archiwum na telefonie: rozmówca → cała historia jako jedna przewijana rozmowa z nagłówkami dat (bez poziomu dni).
- Narzędzia zaawansowane (Konsola XML, Przeglądarka usług, Ad-Hoc, Transporty): tylko doprowadzone do
  używalności i zebrane w menu telefonu pod „Zaawansowane”, bez pełnego przepisania.

**Podejście:** te same okna i ta sama logika; układ mobilny ze wspólnych komponentów (`app/ui/mobile.js`,
`app/ui/mobile.css`, aktywne tylko pod `touch-modern`) – pasek widoku z akcjami i „⋮”, nawigacja poziomów
w widoku (Wstecz cofa poziom), wiersze 56–72 px, akcja główna, formularz pełnoekranowy, arkusz pytania, wybór
kontaktu, lista przestawiana, kreator krokowy, karta profilu, krótki komunikat; zmienne skórki z wartościami
domyślnymi w `skin-contract.json`. Każde okno – funkcja `mobileLayout()` w swoim JS.

- ◐ **M1 – błędy krytyczne Androida** (oba interfejsy; 2026-12-16, emulator Android 16 x86_64, kopia
  `pl.hejka.im.test`, serwer testowy; ☐ telefon ARM):
  - ✅ M1.1 Wstecz na dnie stosu schodzi do pulpitu (`moveTaskToBack`), program kończy tylko „Zakończ”. Przyczyna:
    przy oknie bez warstw obsługę Wstecz dostawał system, a ten kończy aktywność uruchomioną nie z ikony
    (powiadomienie, „Udostępnij”, `xmpp:`) – a z nią proces, usługę i połączenie („FORTIFY … destroyed mutex” to
    już sprzątanie przy `exit` – zostaje przy „Zakończ”, kod wyjścia 0). Obsługa Wstecz w `MainActivity` zawsze
    włączona, `main.js` zgłasza tylko, czy jest co zamknąć; przy okazji M4.7 – Wstecz najpierw zamyka menu, potem
    kasuje zaznaczenie. Sprawdzone: Wstecz (klawisz i gest od krawędzi) na liście w obu interfejsach, także po
    starcie z `xmpp:` – proces i usługa żyją, wiadomość dochodzi jako powiadomienie; menu zaznaczenia → Wstecz
    zamyka menu, drugie – zaznaczenie.
  - ✅ M1.2 ANR po odtworzeniu aktywności: stos z `adb bugreport` (`/data/anr` z przeglądu) – główny wątek
    w `WryActivity.onDestroy` → `Rust.onWebviewDestroy` → `MainPipe::send` czeka na miejsce w kolejce wry
    (8 miejsc), którą opróżnia tylko on sam (błąd wry 0.55). Aktywność nie jest już odtwarzana przy zmianie
    czcionki, skali ekranu, pogrubienia, kierunku pisma i kolorów (`configChanges` – `tools/build-android.sh`);
    skalę tekstu WebView ustawia `MainActivity.onConfigurationChanged`, otwarte widoki wczytują się od nowa
    (WebView zmienia skalę tylko w nowych ramkach); plugin bierze bieżącą aktywność (Tauri zostawia w nim
    pierwszą). Sprawdzone: 2× (1,0→1,3→1,0) z otwartymi Ustawieniami i rozmową – bez odtworzenia i ANR, tekst
    w widokach się zmienia; `wm density` – układ przeliczony.
  - ✅ M1.3 Powiadomienie o wiadomości: `MessagingStyle` z nadawcą, treścią i awatarem, jedno na rozmowę
    (kolejne wiadomości dopisane), grupa, nowy kanał „Wiadomości” z wyskakiwaniem (`IMPORTANCE_HIGH`), akcje
    „Odpowiedz” (wysłanie przez rdzeń jak z okna rozmowy; akcja sprawdzana – `parse_notify_action`, test)
    i „Oznacz jako przeczytane”; opcja „Pokazuj nadawcę i treść wiadomości na zablokowanym ekranie”
    (Ustawienia → Powiadomienia, telefon, domyślnie włączona; `notify.lock_screen_content`, test). Sprawdzone:
    rozwinięte powiadomienie, odpowiedź dociera do rozmówcy i jest w rozmowie, „przeczytane” zeruje licznik,
    zablokowany ekran (PIN) z opcją wł. – treść, wył. – „Nowa wiadomość”, po odblokowaniu – pełna treść.
  - ◐ M1.4 Awatar z systemowego wyboru zdjęć: błąd nie powtórzył się w tej budowie (ten sam PNG z przeglądu
    i drugi, 16-bitowe, przez wybór zdjęć – kadrowanie i „Ustaw jako awatar” działają); przyczyny nie ustalono
    (logi przeglądu z tej chwili się nie zachowały, możliwy związek z wcześniejszym odtworzeniem aktywności –
    M1.2). Edytor wczytuje teraz zdjęcie drugą drogą, gdy dekodowanie pliku zawiedzie (bajty wprost jak przy
    wysyłaniu w rozmowie, typ z treści, `<img>`), i odróżnia plik nieczytelny od nie-obrazka. ☐ Sprawdzenie
    na telefonie.
- ✅ **Domyślne ustawienia** (2026-12-17): współczesne wiadomości domyślnie włączone (`chat.read_markers`,
  `corrections`, `replies`, `reactions`, `retraction`; zapisane wcześniej wartości zostają); treść na zablokowanym
  ekranie – opcja z M1.3 (domyślnie wł.); wariant emotek – „Wstawiaj do wiadomości” (Ustawienia → Emotikony,
  `emoticons.insert`: automatycznie – na telefonie znak emoji, na komputerze kod; kod; znak), testy
  `modern_messages_default_on`, `emoticon_insert_variant`.
- ✅ **M2 – szybkie poprawki okien komputerowych** (2026-12-17, tylko nowy interfejs `touch-modern`; z
  `PLAN-MOBILNY.md`, przed przepisaniem R0–R7): menu, arkusze i okna pytań nieprzezroczyste (skórki dawały menu
  tło `rgba`), „Zamknij” dublujące „‹” ukryte (`view-close`), stopki zawijane z przyciskami ≥ 44 px, okna pytań
  przewijane z polami i przyciskami ≥ 44 px, Dodatki (Skórki/Emotikony/Dźwięki) jak Wtyczki – lista na całą
  szerokość, przyciski pod nią, lista wtyczek wyższa, Dostosuj swoje awatary w jednej kolumnie, Dźwięki – „Graj”
  bez łamania, pola ustawień ≥ 44 px, Usługi/Transporty/Ad-Hoc – narzędzia w jednym przewijanym rzędzie i adres
  na całą szerokość, napis dolnego paska z wielokropkiem przy dużej czcionce. Import i eksport – zakładki
  poprawione wszędzie (kolizja `#tabs` z paskiem widoków). Scenariusz zrzutów `telefon-okna`. Sprawdzone na
  emulatorze (Android 16, kopia `pl.hejka.im.test`, serwer testowy): kreator konta, arkusz menu, Dodatki,
  Transfery (przy okazji „▾” przy „Usuń zakończone” ściśnięte do 15 px – teraz 44 px), Awatary, Import i eksport,
  Sortowanie, Dźwięki, Proxy, Przeglądarka usług; czcionka 130 % – „Powiadomienia” mieszczą się, 150 % –
  „Powiadomi…”. ☐ Sprawdzenie na telefonie ARM.
- ✅ **R0 – fundament** (2026-12-17, tylko nowy interfejs `touch-modern`): komponenty `app/ui/mobile.js` +
  `mobile.css` (`Hejka.m`): K0 pasek widoku w oknie (`view`, „‹”, tytuł, do 2 akcji, „⋮”, szukanie na żądanie;
  okno główne chowa wtedy swój pasek – `ownBar`), K1 poziomy (`push/pop`; Wstecz systemu, „‹” i Esc: arkusz →
  szukanie → poziom → okno), K2 lista (`list`, wiersze 56–72 px, „⋮”/przytrzymanie = arkusz akcji), K3 akcja główna
  (`primary`), K5 arkusz pytania (`ask`/`confirm` na wspólnym `Hejka.askForm`, pole `choices`), K10 krótki
  komunikat z „Cofnij” (`snackbar`); zmienne skórki `--hk-m-*` i części `.m-*` dopisane do kontraktu (wersja 1,
  `docs/DODATKI.md`). Okna próbne: Lista zablokowanych (K0/K1/K2/K3/K5/K10 – kilka kont jako poziom, zmiany od razu
  na serwerze z „Cofnij”) i Zmień opis (K5 – zapamiętane opisy do dotknięcia). Scenariusz zrzutów `telefon-widoki`
  (pusta lista, arkusz „Zablokuj”, lista z komunikatem, arkusz akcji, odblokowanie, Zmień opis, dwa konta: poziom
  i Wstecz do kont); komputer bez zmian – scenariusz `zablokowani`. Sprawdzone na emulatorze (Android 16, kopia
  `pl.hejka.im.test`, serwer testowy, dwa konta): pasek okna głównego ukryty, poziom konta, „Zablokuj…” z arkuszem
  i klawiaturą, „⋮” → „Odblokuj”, komunikat, Wstecz systemu i „‹” cofają poziom, na dnie zamykają widok (proces
  żyje); Zmień opis z klawiaturą nad arkuszem, Wstecz – najpierw klawiatura, potem arkusz. ☐ Przegląd okien „?”
  z `PLAN-PRZEPISANIA.md` § 4 (Certyfikat, Zadania, Ulubione, Wygląd, Rejestracja, okna wtyczek) – przy R1/R5;
  ☐ telefon ARM.
- ✅ **R1 – pytania i formularze** (2026-12-17, tylko nowy interfejs `touch-modern`): nowe komponenty w `mobile.js` –
  K4 formularz na cały ekran (`Hejka.m.form`, te same opcje co `ask`, wykonanie w pasku, błąd nad polami), K6 wybór
  kontaktu (`Hejka.m.pickContact` – pole „Szukaj albo wpisz adres”, ostatnie rozmowy, wszyscy z listy także
  rozłączeni – `roster_view` z `all`, wpisany adres jako wiersz, żetony kont; `typedAddress` – login sieci z wtyczki
  dostaje domenę konta), warstwa na cały ekran (`layer`, Wstecz okna głównego zamyka ją przed widokami), K8 kreator
  krokowy (`forms.js` – okno na cały ekran, „‹” = krok wstecz, pasek postępu, „Dalej” u dołu), wiersz wyłączony
  i nagłówek sekcji w K2. Okna: wszystkie pytania programu (`Hejka.ask`/`confirm`) jako arkusz K5 (`mobile.css`
  w każdym oknie; Wstecz przy oknie dialogowym = Esc okna); Dodaj kontakt – K4 z rozmówcami spoza listy z ostatnich
  rozmów; Nowa rozmowa / Wyślij wiadomość do, Udostępnij do…, Zaproś do pokoju (też konferencja sieci z wtyczki) –
  K6 (zaproszenie z wiadomością w arkuszu i komunikatem); Dodaj konto i rejestracja na serwerze – K8; Forma
  doręczenia – podgląd, plik, formy jako wiersze z opisem (wyłączone wyszarzone), Wstecz = Anuluj; okno wtyczki –
  K0 + K4, przyciski na całą szerokość, domyślny jak akcja główna, Wstecz = Anuluj. Zaległości R0: (a) klawiatura
  w arkuszu widoku-ramki – nie powtórzyła się (emulator: dotknięcie i fokus z kodu w ramce Listy zablokowanych
  pokazują klawiaturę; arkusz nad nią), bez zmian w `MainActivity`; (b) konta sieci z wtyczek jako „<sieć> <login>”
  (`Hejka.accountName`) na listach kont, w wyborach konta, w „Powiadomieniach” i w oknie wtyczki. Test granicy
  danych: `typed_addresses_are_checked` (adres wpisany ręcznie idzie do `chat_open`/`contact_add`/`room_invite`/
  `share_deliver`). Zrzuty: `telefon-widoki` (v10–v17: wybór kontaktu, zły i dobry adres, Dodaj kontakt z błędem,
  kreator – wybór, logowanie, Wstecz), komputer bez zmian – `konto`, `zablokowani`, `pliki`, `siec-wtyczki`; okno
  wtyczki w trybie telefonu – jednorazowym przebiegiem `siec-wtyczki` z telefonem. Sprawdzone na emulatorze
  (Android 16, kopia `pl.hejka.im.test`, serwer testowy): Nowa rozmowa z klawiaturą, adres wpisany → rozmowa;
  Dodaj kontakt – błąd, Wstecz (klawiatura, potem formularz); kreator – krok, Wstecz do wyboru, Wstecz zamyka;
  Forma doręczenia z obrazkiem → „Plik”; zaproszenie do pokoju „Ogólny” (wybór, wiadomość, komunikat); „Udostępnij
  do Hejki” (tekst w polu rozmowy). ☐ Okna z formularzami serwera (`forms.js` – konfiguracja pokoju, Wyszukaj,
  Ad-Hoc, Transporty) – przy R2/R3/R5; ☐ telefon ARM.
- ◐ **R2 – listy z akcjami** (2026-12-17, tylko nowy interfejs `touch-modern`): K7 lista przestawiana
  (`Hejka.m.reorder` – uchwyt „≡” z przeciąganiem, „Wyżej/Niżej” w „⋮”, Alt+↑/↓); K2 – wiersz z paskiem postępu
  (`extra`), z błędem (`m-row-error`), zawijany (`m-row-wrap`), przełącznik wyłączony; komunikat po zamknięciu
  okna w oknie głównym (`snackbarAfterClose`, wiadomość `snack`); formularz K4 także w oknach z układem telefonu.
  Okna: Dodatki (Rodzaje → lista z przełącznikiem wtyczki i „⋮” Szczegóły/Usuń → strona dodatku, „Zainstaluj
  z pliku…” jako K3, strona wtyczki z polecenia „open”), Instalator (opis na cały ekran, uprawnienia jako lista,
  przełącznik „Włącz po instalacji”, K3 „Zainstaluj”, K10 w oknie głównym), Moje awatary (K2 z awatarami, „⋮”
  Zmień/Usuń, K3 „Ustaw awatar…”), Transfery (postęp w wierszu, „⋮” Uruchom/Otwórz lokalizację/Usuń|Przerwij,
  akcje w K0), Źródła powiadomień (K1 lista → strona źródła, Edytuj/Usuń/Odśwież w K0, K3 „Dodaj źródło…” z
  arkuszem rodzaju, edytory K4), Sortowanie (warstwa z dwiema listami K7, zapis od razu, „Dodaj grupę…”).
  Komputer bez zmian (napisy pytań też). Zrzuty: `telefon-widoki` v20–v35 (Dodatki – rodzaje, skórki, strona;
  Transfery; Awatary; Sortowanie z arkuszem i przeciągnięciem – zapis sprawdzany w `settings.json`; Źródła –
  pusta lista, arkusz rodzaju, formularz, lista, strona; Instalator wtyczki z uprawnieniami – instalacja
  sprawdzana; Wtyczki – przełącznik w wierszu wyłącza wtyczkę, sprawdzane w `plugins.json`); komputer –
  `pliki`, `dodatki`. Lista zablokowanych – już na K0/K2 (R0). ✅ Wyszukaj kontakty (2026-12-17): formularz katalogu z K3 „Szukaj”, wyniki
  poziom wyżej jako K2 – dotknięcie dodaje kontakt (zrzuty x13–x14); ☐ Emulator (dodatek
  GG/Discord instalowany i wyłączany, przeciąganie „≡” palcem); ☐ telefon ARM.
- ◐ **R3 – nawigacja wielopoziomowa** (2026-12-17, tylko `touch-modern`): Ustawienia – pulpit kategorii jako
  lista K2, strona poziom wyżej (Wstecz wraca do pulpitu, odnośniki „Dodatki…” ze strony też jako poziom), zmiany
  opcji zapisują się od razu (bez OK/Zastosuj; zaległy zapis przed zamknięciem), strony tylko komputerowe (Skróty
  klawiaturowe, Powiązania) ukryte; Konta – dotychczasowa strona w poziomie. Archiwum – rozmówcy (K2) → rozmowa
  dnia (data w nagłówku) z „Wybierz dzień” w pasku (arkusz dat) i „⋮” Usuń; otwarcie archiwum kontaktu od razu na
  jego rozmowie. Zrzuty: `telefon-narzedzia` x01–x04a, x20–x22 (zapis opcji od razu sprawdzany w `settings.json`,
  Wstecz ze strony i z rozmowy nie zamyka okna). ✅ Poprawka 2026-12-19: zapis od razu obejmuje też zmiany spoza
  pól `data-setting` (lista skórek, wygląd systemowy, emotikony, dźwięki zdarzeń, urządzenia) – wybrana skórka
  na telefonie nie zmieniała się; po zapisie listy rysowane od nowa (wiersze pamiętały porzucony szkic, więc
  dotknięcie innej skórki ginęło – także na komputerze po „Zastosuj”); sprawdzane zrzutem x04a. ✅ Archiwum jako jedna przewijana historia z nagłówkami dat
  (decyzja P8, 2026-12-23): dni doczytują się przy końcach widoku bez przesuwania czytanych wierszy, nagłówek dnia zostaje
  u góry, „Wybierz dzień” przenosi do dnia, „⋮” usuwa widoczny dzień albo całość (zrzuty x21–x21c). Przy okazji: arkusz
  „Wybierz dzień” znikał zaraz po otwarciu (kliknięcie paska zamykało menu). ✅ emulator (Android 16, dotyk).
- ◐ **R4 – profil:** wizytówka na cały ekran (zakładki jako sekcje, wybór konta przy własnej, „Zapisz” tylko
  przy własnej i „Pobierz dane z serwera” w K0); edytor awatara – pasek widoku z „Ustaw jako awatar” nad
  dotychczasową treścią. Zrzut x05. ✅ kadrowanie gestem (szczypanie – etap 12b H); ✅ emulator
  (2026-12-30: otwarcie, układ i Wstecz; bez zapisu na serwerze).
- ◐ **R5 – narzędzia:** `Hejka.m.adopt` – pasek widoku nad dotychczasową treścią okna (kolumna, stopka zawijana,
  bez „Zamknij”): certyfikat („‹” = Anuluj), Zadania, Konsola XML („Wyczyść” w K0), Usługi („Odśwież” w K0),
  Ad-Hoc. Zrzuty x10–x12. ✅ 2026-12-23: Import/eksport – trzy sekcje K2, dotknięcie uruchamia; Ulubione pokoje – lista,
  formularz, zapis od razu, usunięcie z „Cofnij”; Dostosuj wygląd – pod paskiem widoku, zapis od razu bez OK/Zastosuj;
  Transporty – Wstecz z formularza wraca do listy (zrzuty x04b, x15, x17, x18). ✅ emulator (otwarcie i wygląd).
- ◐ **R6 – „Czaty”: Moje | Przeglądaj** (2026-12-17, tylko `touch-modern`): przełącznik nad widokiem „Czaty”.
  „Moje” – pokoje, w których jesteś (`room_list_info.rooms`: konto, adres, nazwa), i ostatnie rozmowy
  (`recent_list`, bez pokoi z pierwszej sekcji) jako listy K2: dotknięcie otwiera (`recent_open`), „⋮” – Opuść
  pokój / Usuń z ostatnich; pusta lista z akcją „Przeglądaj pokoje”. „Przeglądaj” – dotychczasowa lista pokoi
  serwera i sieci dodatków bez zmian (wczytywana dopiero po wejściu w zakładkę). Ostatnia zakładka pamiętana do
  końca działania programu. Zrzuty: `telefon-narzedzia` x30–x35 (rozmowa, usunięcie z ostatnich, pusta lista,
  Przeglądaj, dołączenie do pokoju, pokój w „Moje”, Opuść pokój). ✅ emulator (2026-12-30, ta sama ścieżka); ☐ telefon ARM.
- ✅ **M3 – rozmowa** (2026-12-17, przed R0 na prośbę użytkownika; tylko nowy interfejs `touch-modern`, poza
  nazwą pokoju). Sprawdzone na emulatorze (Android 16, kopia `pl.hejka.im.test`, serwer testowy): rozmowa
  z listy bez klawiatury, gest „Napisz” z klawiaturą, „☰” i brak zakładek przy jednej rozmowie, zakładki przy
  dwóch, napis pustej rozmowy, emotki nad polem, błąd wysyłki z „Ponów” (wysłane po udostępnieniu serwera plików),
  pasek nagrywania (Anuluj, Odsłuchaj, Wyślij), pokój „Ogólny” z serwera, krótki pasek komunikatu, ciemne pasy
  pod paskami systemu; poziomo z klawiaturą i bez. ☐ Telefon ARM.
  - ✅ M3.1 Bez samoczynnej klawiatury: pole dostaje fokus tylko po „Napisz” (polecenie, gest w prawo, „Nowa
    rozmowa” – znacznik `__hejkaWriteAt` okna głównego, ważny 5 s, kasowany po udanym fokusie, bo wczytana
    zawczasu ramka bywa jeszcze ukryta) albo dotknięciu pola; nie przy dotknięciu wiersza, powiadomieniu ani
    zmianie zakładki. Osobne okno rozmowy (komputer, test telefonu na komputerze) – jak dotąd.
  - ✖ M3.2 „Wyślij” w starym interfejsie – nie (decyzja P1: zmiany tylko w nowym; tam „Wyślij” już jest).
  - ✅ M3.3 Wysyłane pliki w rozmowie: dymek z postępem, a po błędzie – „Nie wysłano: …” z „Ponów” i „Usuń”.
    Nieudana wysyłka przez serwer plików zachowuje plik tymczasowy (`Transfer.retry`) do ponowienia
    (`transfer_retry`), usunięcia wpisu albo następnego uruchomienia; test `failed_server_uploads_keep_file_for_retry`.
    Komunikaty okna głównego także jako krótki pasek na dole ekranu (4 s, nad widokami); wpis w „Powiadomieniach”
    zostaje.
  - ✅ M3.4 „☰” w nagłówku rozmowy zawsze (także przy jednej rozmowie) – odpowiednik gestu od krawędzi.
  - ✅ M3.5 Jedna rozmowa – bez paska zakładek (Znajdź / Zamknij zakładkę w „⋯”), bez stopki z godziną. Poziomo:
    363 px z przeglądu to ekran bez klawiatury (stary interfejs z zakładkami i stopką) – w nowym mieści wiadomości,
    pole i narzędzia; z klawiaturą zostaje ok. 126 px i działa dotychczasowy układ niski (< 320 px) – próg bez
    zmian (emulator, 2026-12-17).
    Od 2026-12-27 (M5) paska nie ma także przy kilku rozmowach.
  - ✅ M3.6 Emotki: panel nad polem pisania (nie na nim), zostaje otwarty po wyborze (kilka emotek, bez
    klawiatury), zestawy i komórki ≥ 44 px; znak emoji zamiast kodu – opcja „Wstawiaj do wiadomości” (wcześniej).
  - ✅ M3.7 Wiadomość głosowa: pasek nagrywania nad polem – migająca kropka, czas, „Anuluj”, „Odsłuchaj”,
    „Wyślij” (od razu); odsłuch – odtwarzacz i „Wyślij/Usuń” ≥ 44 px; pole pisania zostaje widoczne. Poprawka
    (zgłoszenie 2026-12-17, wszędzie): odsłuch nie grał (`blob:` poza CSP), falka się nie rysowała (atrybut `style`
    i `fetch(data:)` poza CSP), głosówka XMPP była kartą pliku `.m4a` – teraz odtwarzacz z falką także dla
    odnośników z serwera plików (`audio_preview`) i przy odsłuchu przed wysłaniem; w wąskim dymku falka bez
    nachodzenia na czas, „Pobierz” na telefonie jako ⤓. Sprawdzone na emulatorze (nagranie `.wav` z tonem i `.m4a`
    z mikrofonu – fala, odtwarzanie, odsłuch) i zrzutem 84h2 (nagranie sieci z dodatku).
  - ✅ M3.8 Pusta rozmowa – „Napisz pierwszą wiadomość.” (pokój – „Brak wiadomości w tym pokoju.”); nagłówek
    pokoju (wszędzie): nazwa z ulubionych albo z serwera (disco#info, tożsamość „conference”) zamiast „#adres”.
    Poprawka 2026-12-17: funkcja nagłówka miała tę samą nazwę co tytuł okna pokoju (`roomTitle`) i go
    zastąpiła (okno „#k1” zamiast „Konferencja …” – scenariusz `siec-wtyczki`); teraz `roomHeadName`.
  - ✅ M3.9 Pasy pod paskiem stanu i nawigacji w kolorze góry i dołu widoku, ikony jasne/ciemne według tła
    (`system_bars`, `MainActivity.setBarColors`; test `bar_colors_only_hex_rgb`); bez nowego interfejsu – motyw.
- ◐ **R7 – sprzątanie:** ✅ reguły telefonu z plików okien w `mobile.css` (2026-12-22; wyliczone style okien przed
  i po bez różnic; w `main.css` zostały reguły wspólne, bo nie każde okno wczytuje `mobile.css`), ✅ skórki
  przykładowe w układzie telefonu na komputerze (poprawiony kontrast pasków i zakładek „Różanej” 2.2);
  ☐ test na telefonie ARM.
- **Kolejność:** M1 → domyślne ustawienia → R0 → R1 → R2 → R3 → R4 → R5 → R6 → R7; M3 równolegle po R0. Po każdym
  etapie zrzuty zmienionych okien i test na emulatorze (`-gpu host`, kopia `pl.hejka.im.test`, serwer testowy).
- ✅ **R8 – szablony Lit i jeden moduł widoków** (zlecenie użytkownika 2026-12-19; wydane od 0.9.17):
  - ✅ Nawigacja widoków w jednym pliku `app/ui/views.js`: `HejkaView` (strona – ramka widoku, podmiana API Tauri
    na API okna głównego, tytuł, własny pasek, komunikat po zamknięciu, Wstecz strony, znacznik „Napisz”) i
    `HejkaViews.host` (stos ramek okna głównego, animacje, zapas rozmowy, wiadomości ramek, Wstecz widoku na
    wierzchu). Z `main.js`, `common.js`, `mobile.js` i `chat.js` zniknęły bezpośrednie `window.parent.*` i
    `postMessage`; `views.js` wczytuje każde okno przed `common.js`. Zachowanie bez zmian. Sprawdzone: zrzuty
    `zablokowani`, `telefon-widoki`; stos ramek – test strony w Chrome (otwarcie, kolejność, zły adres, tytuł,
    pasek, komunikat, Wstecz najpierw w ramce, `close()` przez API Tauri, zamknięcie przez rdzeń). ✅ emulator
    (2026-12-30: kilkanaście widoków otwartych i zamkniętych przez Wstecz).
  - ✅ Lit 3.3.3 (BSD-3-Clause) bez bundlera: `app/ui/vendor/lit-all.min.js` + moduł `app/ui/lit.js` (`window.Lit`
    bez funkcji surowego HTML); tylko `html` + `render` do zwykłego DOM okna (bez Shadow DOM – działają skórki i CSP).
    Pierwsze okno: lista w „Liście zablokowanych” (`blocked.js`).
  - ✅ **Lista przepisana na Lit** (spis 2026-12-19, skończone 2026-12-22 w 0.9.22; w nawiasie – liczba wywołań `h()` w pliku). Zasada:
    funkcje `render*()`, które czyszczą kontener (`replaceChildren`) i składają go z `h()`, zamieniamy na jeden
    szablon `html` + `render` (`repeat` z kluczem dla list). **Nie** przepisujemy szkieletów skórek
    (`templates/*.html`, `Hejka.fragment()` – kontakt, grupa, konto, wiadomości, uczestnik, pokój, zdarzenie,
    dymek, podpowiedź): to kontrakt skórek; Lit buduje tylko kontener i wstawia gotowe węzły z `fragment()`.
    1. Wspólne części (najpierw – używa ich wiele okien):
       - ✅ `forms.js` (89) – formularze danych XEP-0004 (`HejkaForms.render`: komendy ad-hoc, rejestracja,
         wyszukiwanie w katalogu, ustawienia pokoju) i ich `show()`.
       - ✅ `common.js` (71) – `askForm`/`ask`, `popup` (menu i podmenu), `actionSheet`, `sheet`, `objectHead`,
         `noticeBar`, `buildFrame` (własna ramka okna, przyciski ramki). Bez `h()` samego (zostaje dla drobnych węzłów).
       - ✅ `mobile.js` (59) – pasek dolny (`drawBar`), `list()` (wspólna lista sekcji telefonu), szuflada / arkusze.
       - ✅ okna i strony wtyczek: ✅ `plugin-view.js` na Lit; ✅ `plugin-dialog.js` – własne `createElement`
         (treść od wtyczki – tylko tekst i atrybuty, nigdy surowy HTML).
    2. Okna małe (szybkie, jeden `render`):
       - ✅ `search.js` (10) – katalogi i wyniki; ✅ `transfers.js` (9) – lista transferów (często odświeżana –
         największy zysk z `repeat`); ✅ `news-sources.js` (7); ✅ `addon-install.js` (7); ✅ `disco.js` (6) –
         drzewo usług; ✅ `archive.js` (6) – lista rozmów i dni (wiadomości zostają przez `fragment()`);
         ✅ `impexp.js` (5); ✅ `appearance.js` (5); ✅ `register.js` (4); ✅ `favorites.js` (4); ✅ `console.js` (4);
         ✅ `adhoc.js` (4); ✅ `plugins.js` (4); ✅ `vcard.js` (3); ✅ `tasks.js` (3); ✅ `room-config.js` (3);
         ✅ `profile-avatar.js` (3); ✅ `delivery.js` (2); ✅ `room-join.js`, `room-create.js` (1); ✖ `popup.js` (1) – sam szablon skórki `toast` (`fragment()`), zostaje.
         Przepisane 2026-12-20 (gałąź `lit`): listy przez `repeat`, pasek „Wyślij jako” w `delivery.js` z formami
         wtyczek w jednym szablonie; pojedyncze komunikaty w `#form` (wypełnia `forms.js`) zostają na `h()`.
         Druga paczka 2026-12-20: transfery (przycisk „⋮” telefonu w szablonie – `Hejka.moreFire`), wyszukiwanie,
         źródła, instalator, usługi, archiwum, polecenia wtyczek w menu Program, ekran dzwonienia (okno główne
         wczytuje `lit.js`). Uwaga: `render()` Lit nie czyści kontenera – kontener w HTML ma być pusty.
       - ✅ `ringing.js` (15) – okienko połączenia przychodzącego (desktop) i ekran na telefonie.
    3. Okna średnie:
       - ✅ `addons.js` (51) – ✅ karta „Dla twórców skórek”; ✅ lista dodatków i karta wtyczki (`render`, `renderPlugin`).
       - ✅ `settings.js` (28) – ✅ serwery STUN/TURN; ✅ strony ustawień: `renderOptions`, `renderMedia`, `renderFluent`, `renderAddons`/
         `renderAllAddons`, `renderSkinPreview`, `renderAccounts`, `renderSecurity`, `renderAssociations`.
       - ✅ `chat-find.js` (29) – wyszukiwanie w rozmowie i lista poleceń (`renderActions`).
       - ✅ `events-view.js` (12) – ✅ nowy widok telefonu (`renderModern`); ✅ widok „Powiadomienia” (`render`, `rowHead`; wiersze przez `fragment("event")`).
       - ✅ `rooms-view.js` (29) – przeglądarka pokoi: ścieżka, drzewo, serwery (`renderPath`, `renderTree`,
         `renderServers`; pokoje przez `fragment("room")`).
    4. Okna duże (na końcu, po kawałku, każdy z osobnym zrzutem / sprawdzeniem na emulatorze):
       - ✅ `main.js` (75) – okno główne: `renderHeader`, `renderAccountCard`, `renderResources`, `renderUnreadSum`,
         `renderAuthRequests`, `renderSort`, `renderCompactLabel`, `renderFavoriteRooms`, `showOffers`,
         `showTip`; lista kontaktów (`renderRoster`/`fillChunk` – wczytywanie porcjami i wydajność z gałęzi
         roster-perf zostały: 2000 kontaktów rysuje się tak samo szybko – od nowa ok. 50 ms, bez zmian ok. 4 ms).
       - ✅ `chat.js` (119) – okno rozmowy: ✅ `renderTabs`, `renderContext`, `renderTree` (drzewo kanałów
         wtyczek) – 2026-12-22; ✅ `renderHead`, `renderStatus`, `renderStranger`,
         `renderRoom`/`showOccupants`, `renderSending`, `renderOffers`,
         `renderSuggest`; lista wiadomości (`renderMessages`, `showOlder`, `refreshMessages`)
         – bez zmian: dymki zostają na `fragment()`, a przewijanie i dociąganie historii bez zmian.
    Świadomie na `h()` (gotowe elementy wkładane w szablony skórek, tysiące sztuk albo żyjące dłużej niż jedno rysowanie):
    części wiersza kontaktu i porcje listy w `main.js`, dymki z załącznikami, galerią, reakcjami i odtwarzaczem w `chat.js`,
    `popup.js` (szablon `toast`).
    Poza listą (bez ręcznego DOM albo rysowanie na płótnie): `splash.js`, `cert.js`, `call.js`, `avatar.js`,
    `views.js`, `lit.js`.
  „Działanie w tle”.
