# Plan Hejka IM

Hejka IM to komunikator pisany od zera według AQQ 3.0.2.82, z zachowaniem odwzorowanym 1:1. Źródłem wiedzy jest
AQQ-RS (`../AQQ-RS/`): jego `docs/ANALIZA-AQQ.md` (zachowanie okien), `docs/PLAN.md` (inwentaryzacja 85 formularzy
3.0, kolejność, pułapki) i `target/analysis/` (DFM, `.lng`, REA). Wzorem wyglądu jest kompozycja Standard „2.6-modern”
z AQQ-RS. Etapy idą w kolejności sprawdzonej w AQQ-RS. Kryterium pierwszego wydania: XMPP nie gorszy niż w AQQ-RS
(etapy 1–5).

Oznaczenia: ✅ jest, ◐ częściowo, ☐ do zrobienia, ✖ pomijamy (powód w nawiasie).

## Decyzje (2026-12-06, pierwsza sesja)

- Pisane od zera. AQQ-RS służy za wzór i źródło wiedzy, nie za bazę kodu.
- Nazwa wszędzie: Hejka IM. Skrzynki `hejka-*`, binarka `hejka-im`, katalog danych `hejka-im`.
- Licencja GPL-3.0. Repo lokalne, bez `origin`.
- Stos: Rust + Tauri 2 (UI w HTML/CSS/JS), XMPP na `tokio-xmpp` + `xmpp-parsers` (MPL-2.0, zgodne z GPL-3.0).
  Tauri wybrano, bo skórki w HTML/CSS są najprostsze dla społeczności, a jeden kod działa na Linuksie, Windows
  i Androidzie.
- Wzorzec zachowania: AQQ 3.0.2.82. Wygląd: Standard „2.6-modern” z AQQ-RS.
- Zgodność z kompozycjami i skórkami AQQ nie jest wymagana, Hejka IM ma własny format skórek. Format wtyczek DLL
  AQQ też nie jest wymagany, wtyczki mają działać na każdej platformie.
- Gadu-Gadu dopiero po osiągnięciu zgodności XMPP (etap 9).
- Materiały analizy czytamy w miejscu, z `../AQQ-RS/target/analysis/`.

## Otwarte decyzje (użytkownika)

- ✅ Model wtyczek (2026-12-07): wtyczki JS w Web Workerze teraz, WASM później. API (zdarzenia, akcje,
  uprawnienia, wersjonowany protokół wiadomości) jest niezależne od wykonawcy, żeby wykonawca WASM w rdzeniu
  obsłużył te same wtyczki. Odrzucone: natywne `.so`/`.dll` z C ABI (bez Androida, bez piaskownicy).
- ✅ Zależności etapu 0 zatwierdzone 2026-12-06 („zacznij etap 0”, zestaw jak w AQQ-RS): `tauri` 2, `tauri-build`,
  `serde`, `serde_json`, `tokio`, `tokio-xmpp` 6, `xmpp-parsers`, `tokio-rustls`/`rustls-native-certs`/`ring`,
  `sasl`, `base64`, `futures`, `chrono`, `tauri-plugin-notification`. Poza listą (decyzje użytkownika
  2026-12-06): `flate2` (paczki `.hjk`), funkcja `tray-icon` Tauri (zasobnik), `tauri-plugin-opener` (adresy
  w przeglądarce); 2026-12-07: `png` 0.18 (MIT/Apache-2.0, bez funkcji domyślnych) – dekoder i koder PNG do
  kolorystyki skórek; ta sama wersja była już w drzewie zależności przez Tauri (`tray-icon`), więc żadna nowa
  skrzynka nie doszła.
- ✅ Grafiki interfejsu (2026-12-07): Standard „2.6-modern” w AQQ-RS zawiera grafiki AQQ, których nie wolno
  rozpowszechniać – do Hejki nie trafiły. Skórka wbudowana rysuje wszystko w CSS (stany – kolorowe kropki,
  awatar – własny znak), ikona programu jest własna (`app/icons/src/make_icon.py`), emotki – znaki Unicode,
  dźwięki – tony syntezowane.
- ☐ Gadu-Gadu: wersja protokołu (GG 11 / nowy protokół) i źródła opisu, decyzja przed etapem 9.

## Etap 0 – fundament ✅

- ✅ Workspace Cargo: `app` (`hejka-app`, Tauri 2, program `hejka-im`), `crates/hejka-core`, `crates/hejka-xmpp`.
  `hejka-theme` powstanie razem z pierwszym kodem, który go potrzebuje (etap 5).
- ✅ Katalog danych (`HEJKA_DATA_DIR` do testów), zapis atomowy (plik tymczasowy, `fsync`, `rename`, `fsync`
  katalogu). Uszkodzony albo za duży plik jest odkładany jako `*.uszkodzony-N` i zostają wartości domyślne. Plik
  nieodczytany z powodu błędu systemu plików jest chroniony przed zapisem.
- ✅ Model wielu kont (`accounts.json`, limit 32, stały identyfikator, walidacja JID, zasobu, hosta i portu) oraz
  hasła osobno (`secrets.json`, `0600`, `Debug` maskuje).
- ✅ Ustawienia (`settings.json`) z poprawianiem wartości z pliku. Rozmiar i położenie okna listy są zapamiętywane
  przy zamykaniu.
- ✅ Most UI ↔ rdzeń: komendy Tauri (`commands.rs`, `net.rs`), nieznane pola odrzucane, logika w `state.rs`
  z testami. UI tylko przez `textContent`, CSP bez skryptów inline.
- ✅ Okno listy (wygląd według Standard „2.6-modern”, własne grafiki i ikona `app/icons/src/make_icon.py`): menu
  Program/Kontakty/Pomoc, karta „Ja”, pusta lista z „Dodaj konto”, okno nowego konta, „O programie”, pasek stanu,
  komunikaty o uszkodzonych plikach.
- ✅ `tools/screenshots.sh` + `tools/xtest.py`: test okna na Xvfb (dodanie konta, hasło tylko w `secrets.json`).
- ✅ `hejka-xmpp`: połączenie jednego konta jako zadanie tokio (polecenia → zdarzenia). Łączenie jest własne
  (`connect.rs`), bo domyślne w `tokio-xmpp` 6 ponawia bez końca i nie podaje przyczyny. Własne zgłasza
  „łączę” i „ponawiam za N s (powód)” z czekaniem 1 s … 60 s i limitem 30 s na próbę, a po odrzuceniu hasła
  kończy bez ponawiania. STARTTLS, Direct TLS albo bez szyfrowania (tylko serwer lokalny). Lista kontaktów,
  zmiany listy (tylko od własnego serwera), obecność z opisem, wiadomości, ping. Dane z sieci są oczyszczane
  (`hejka-core::contact`: limity długości, znaki sterujące, najwyżej 10 000 kontaktów, 64 KiB treści).
  Autoryzacje, własne zasoby, czaty grupowe – etap 1 i dalej.
- ✅ Serwer testowy (`hejka-xmpp` z cechą `testserver`, program `hejka-xmpp-testserver`): SASL PLAIN, wiązanie
  zasobu, lista, obecność, wiadomości, `inject` do testów granicy danych. Testy integracyjne
  `crates/hejka-xmpp/tests/session.rs`.
- ✅ Połączenie w aplikacji (komendy, stan konta w oknie) – zrobione w etapie 1.
- ✅ `tools/build-linux.sh` (na podstawie AQQ-RS): wymagania, zgodność wersji `Cargo.toml` i `tauri.conf.json`,
  bramka, wydanie, pakiety w `target/dist/` (`.deb`, `.tar.gz` z `bin`/`share`, AppImage przez pakowacz Tauri),
  test okna, `--install` do `~/.local`. Wpis menu `packaging/linux/hejka-im.desktop` (bez przejmowania adresów
  `xmpp:` – to robi Ustawienia → Powiązania).
- ✅ `tools/build-android.sh` (APK/AAB, debug/release, wybór architektur, podpis wydania spoza repo):
  `app/gen/android` generowany i poprawiany przez skrypt (uprawnienia `ACCESS_NETWORK_STATE`,
  `POST_NOTIFICATIONS`, ikona z `app/icons/android`). `app/src/platform.rs` – wywołania okien tylko dla komputerów
  i urzędy certyfikacji Androida dla TLS. Sprawdzone 2026-12-07 na emulatorze (Android 16, x86_64): program
  startuje z listą kontaktów i oknem nowego konta. Opis: `packaging/android/README.md`.

## Etap 1 – rdzeń: lista kontaktów, rozmowa, stany ◐

Wzory: okno główne `frmMain`, okno rozmowy `frmSend`, `frmSetState`, `frmAdd`, `frmAuth`, `frmSort`,
`frmSeekOnList`, `frmGroupMessage`, `frmAbout`, `frmSettings`. Zachowanie i odstępstwa – `docs/ANALIZA.md`.

- ✅ Połączenia kont w aplikacji (`app/src/net.rs`): łączenie przy starcie („Łącz przy starcie” i zapamiętane
  hasło), połącz/rozłącz konto z paska stanu, zdarzenia rdzenia → zdarzenia okien. Stan aplikacji (lista wielu
  kont, stany połączeń, rozmowy, prośby o autoryzację) w `app/src/model.rs` z testami, także z prawdziwym
  połączeniem do serwera testowego (`app/tests/model_live.rs`).
- ✅ `hejka-xmpp`: zmiany listy na serwerze (dodaj, nazwa, grupy, usuń), autoryzacje (prośba, zgoda,
  odmowa, cofnięcie, ponowna prośba), stany pisania (XEP-0085), odpowiedź `service-unavailable` na nieznane
  zapytania.
- ✅ Lista kontaktów: grupy „Nazwa (dostępni/wszyscy)” zwijane kliknięciem, kontakt w kilku grupach, „Spoza
  listy” dla obcych nadawców, opisy pod nazwą (opcja), sortowanie (stan, nazwa) i kolejność grup, pokazywanie
  niedostępnych, nawigacja klawiaturą (↑/↓, Enter, F2, Delete).
- ✅ Menu: Program (Ustawienia, Dodaj konto, Wyloguj), Kontakty (Dodaj kontakt, Wyślij wiadomość do…, Sortowanie,
  Znajdź na liście Ctrl+F, Pokaż niedostępnych, Dodaj grupę, Zwiń/rozwiń grupy, Odśwież), Pomoc (O programie);
  menu kontaktu (Wiadomość, Dodaj do listy – obcy, Zmień nazwę, Przenieś do / Skopiuj do z „Dodaj grupę”,
  Kopiuj identyfikator/opis/pseudonim, autoryzacja, Usuń – z grupy, gdy kontakt jest w kilku); menu grupy
  (Wyślij wiadomość grupie, Zmień nazwę, Sortowanie, Dodaj grupę, Usuń – „razem z kontaktami”).
- ✅ Stany: menu stanów (Połączony, Wolny | Oddalony, Nieobecny, Nie przeszkadzać | Rozłączony | Zmień opis…)
  dla wszystkich kont naraz; stan każdego konta na pasku stanu.
- ✅ Okna: dodawanie kontaktu, prośby o autoryzację (pasek nad listą), sortowanie, szukajka, wiadomość do grupy,
  zmiana nazwy, zmiana opisu, O programie.
- ✅ Okno rozmów: jedno okno z zakładkami, Enter wysyła (Shift+Enter – nowy wiersz; opcja – Ctrl+Enter),
  stan pisania rozmówcy na pasku stanu, czas `gg:mm:ss`, nieprzeczytane w zakładce, lista zakładek, Ctrl+Tab,
  Ctrl+W, Gumka, tytuł „nazwa - JID - opis”. Zamknięcie okna zamyka rozmowy (rozmówca dostaje „zamknął”).
- ✅ Ustawienia (791×490): pulpit kategorii, Ogólne (opisy, niedostępni), Rozmowa (Enter, stany pisania,
  okno na wierzchu), Konta (dodaj, edycja – serwer, port, szyfrowanie, priorytet, zasób –, zapamiętane hasło,
  usuń, kolejność); OK / Anuluj / Zastosuj.
- ✅ Test okna `tools/screenshots.sh`: połączenie z serwerem testowym, lista, szukajka, rozmowa, ustawienia.
- ☐ Prawy przycisk na pustym miejscu listy otwiera menu przeglądarki (Wstecz / Dalej / Wczytaj ponownie) – do
  zablokowania w oknach programu (znalezione 2026-12-07).
- ✖ „Niewidoczny” w menu stanów – XMPP nie ma stanu niewidocznego bez list prywatności (XEP-0016/0126);
  wraca razem z prywatnością w etapie 2.
- ✅ Strona „Wygląd/Kompozycje” – w etapie 5 jako Skórki, Emotikony, Dźwięki.
- ✖ Zmiana hasła na serwerze (XEP-0077) – etap 3 („Zmień hasło” zmienia na razie hasło zapamiętane).

## Etap 2 – archiwum, czaty MUC, wizytówka, prywatność, konsola ✅

`frmArch`, `frmChatJoin`, `frmChatCreate`, `frmChatConfig`, `frmVCard`, `frmPrivacy`, `frmBlocked`, `frmConsole`
(z maskowaniem haseł). Czas w archiwum od początku lokalny (w AQQ-RS lista była w UTC, a podgląd w czasie lokalnym).

- ✅ Archiwum (`hejka-core::archive`, na podstawie AQQ-RS): JSONL na rozmówcę w `archive/<konto>/`, indeks
  identyfikatorów, dopisywanie z `fsync`, usunięcie dnia przepisuje plik atomowo, uszkodzone i za długie wiersze
  pomijane, limit 64 MiB na rozmowę, dni w czasie lokalnym. Zapis rozmów (opcja „Zapisuj rozmowy w archiwum”),
  ostatnie wiadomości przy otwarciu rozmowy (opcja, domyślnie 10), „Zapisz wiadomość w archiwum” w wiadomości do
  grupy. Okno „Historia” (895×523): rozmówcy, dni, podgląd, wyszukiwarka z F2/F3, Odśwież, Usuń (dzień albo
  całość); wejścia: Kontakty → Archiwum, menu kontaktu, „Historia” w oknie rozmowy.
- ✅ Konsola XML (Program → Zaawansowane → Konsola XML): strofy obu kierunków wszystkich kont, tylko gdy okno
  jest otwarte; elementy `<password>` maskowane (logowanie SASL odbywa się przed sesją i nie trafia do konsoli);
  wysyłanie strof `message`/`presence`/`iq` (`jabber:client` dopisywane, limit 64 KiB, sprawdzane przed
  wysłaniem); Wstrzymaj, Wyczyść, najwyżej 2000 wpisów.
- ✅ Wizytówka (vcard-temp, XEP-0054): własna – edycja i zapis (Program → Moja wizytówka; elementy, których
  program nie zna, np. zdjęcie, zostają), kontaktu – podgląd (menu kontaktu → Wizytówka); zakładki Ogólne,
  Dom i praca, Opis; „Pobierz dane z serwera”. Pola oczyszczane i przycinane po obu stronach. Odpowiedzi IQ
  przyjmowane tylko od adresata zapytania (wszystkie zapytania, także lista kontaktów).
- ✅ Lista zablokowanych (XEP-0191): okno „Lista zablokowanych kontaktów” (Kontakty → Lista zablokowanych;
  Dodaj/Usuń, „OK” wysyła zmiany), „Zablokuj”/„Odblokuj” w menu kontaktu; lista pobierana po zalogowaniu
  (bez komunikatu, gdy serwer jej nie obsługuje), zmiany od serwera (także z innych zasobów) od razu w oknach.
  Puste „odblokuj” (= wszyscy) nie jest wysyłane.
- ✅ Pokoje rozmów (XEP-0045; `hejka-xmpp::session::muc`, odczyt `muc#user` i formularzy na podstawie AQQ-RS):
  Kontakty → Pokoje rozmów → „Dołącz do pokoju…” (265×273: pokój, pseudonim, hasło, ostatnie wiadomości
  z serwera – 20), „Utwórz nowy pokój…” (266×322: tożsamość, identyfikator `pokoj-NNNN`, pseudonim, serwer,
  „Pokaż ustawienia pokoju po jego utworzeniu”; nowy pokój bez ustawień dostaje domyślną konfigurację).
  Pokój to zakładka okna rozmów: temat, lista uczestników z rolami (menu: wiadomość prywatna, kopiowanie,
  przynależność i ban dla administratorów), przycisk „Pokój” (temat, zaproszenie, konfiguracja dla właściciela,
  opuść / dołącz ponownie); zamknięcie zakładki = wyjście. „Konfiguracja pokoju” (433×535): formularz
  XEP-0004 z serwera (pola nieznane programowi zostają), „Powiązania” (właściciele, administratorzy, członkowie,
  zbanowani – Dodaj/Usuń), „Zniszcz pokój”. Zaproszenia (bezpośrednie i przez pokój) – pytanie, potem okno
  dołączania z wypełnionym pokojem i hasłem. Wiadomości z pokoi w archiwum. Strofy przyjmowane tylko z pokoi,
  do których wchodzimy; limity: 100 pokoi, 2000 uczestników, 200 pól formularza, 5000 powiązań.
  Serwer testowy ma usługę pokoi (`--room`).
- ✖ „Otwórz kanał rozmowy w odrębnym oknie” i przycisk ulubionych pokoi w oknie dołączania – okno rozmów ma
  na razie jedno wystąpienie z zakładkami; ulubione pokoje razem z `frmChatEditor` i widokiem „Czaty” (etap 4).
- ✖ Listy prywatności (`frmPrivacy`, XEP-0016) – wycofywane z serwerów; blokowanie robi lista zablokowanych
  XEP-0191 (wyżej), a bez list prywatności nie ma też stanu „Niewidoczny” (etap 1).
- ✖ Tryby archiwum SMS / Transfery / YouTube / Dropbox / Linki, „Kompaktuj”, drukowanie – usługi i funkcje,
  których program nie ma; zapis do TXT/HTML – razem z oknem wyboru pliku (etap 6, przy przesyłaniu plików).

## Etap 3 – konto, nowa rozmowa, powiadomienia ✅

`frmNewConv`, `frmAdvAccount` (zasób, priorytet, serwer, port, SRV), zmiana hasła (XEP-0077), `frmSSLCert`,
zapamiętane opisy, zasobnik i dymki (`frmTray`, `frmInfoAlert`, `frmShortInfo`, `frmTooltip`), `frmFindDialog`,
ustawienia: Proxy, Bezpieczeństwo, Skróty klawiaturowe.

- ✅ Nowa rozmowa – Kontakty → „Wyślij wiadomość do…” (od etapu 1); konto – zasób, priorytet, serwer, port, TLS
  w edycji konta, bez serwera – rekord SRV (od etapu 1).
- ✅ Certyfikaty (`hejka-xmpp::transport`, na podstawie AQQ-RS `tls_proxy.rs`): własny łącznik TLS (STARTTLS
  i TLS bezpośrednio) z weryfikacją certyfikatami systemu; certyfikat odrzucony – okno „Weryfikacja certyfikatu”
  (456×284: serwer, wystawiono dla, wystawca, ważność, numer seryjny, odcisk SHA-256, powód), „Mimo to połącz”
  (w tej sesji), „Dodaj certyfikat do zaufanych” (ustawienia), „Anuluj”; zaufanie według odcisku certyfikatu.
- ✅ Proxy: HTTP `CONNECT`, SOCKS 5 (z loginem, RFC 1928/1929), SOCKS 4a; limit czasu 20 s; hasło proxy
  w `secrets.json`. Ustawienia → Proxy.
- ✅ Zmiana hasła na serwerze (XEP-0077): Ustawienia → Konta → „Zmień hasło na serwerze…”; zapamiętane hasło
  zmienia się po potwierdzeniu serwera.
- ✅ Bezpieczeństwo: zaufane certyfikaty (Usuń, Wyczyść listę), zapamiętane opisy (archiwizacja, czyszczenie).
  Skróty klawiaturowe – strona z listą skrótów okien.
- ✅ Zapamiętane opisy (`frmSetState`): lista w oknie „Zmień opis”, „Automatycznie archiwizuj nowe opisy”, do 20.
- ✅ Dymki (`frmInfoAlert`, 340×130): nowa wiadomość przy nieaktywnym oknie rozmów, prośba o autoryzację, kontakt
  dostępny („Daj mi znać” – zawsze, pozostali – opcja); czas 1–60 s, kliknięcie otwiera rozmowę, dźwięk
  „Okno powiadomienia”. Ustawienia → Powiadomienia.
- ✅ Podpowiedź kontaktu (`frmTooltip`): warstwa po najechaniu – nazwa, adres, stan, opis, zasoby, autoryzacja.
- ✅ Szukanie w rozmowie (`frmFindDialog`): `Ctrl+F`, `F3`/`Shift+F3`, całe wyrazy, wielkość liter, kierunek.
- ✅ Zasobnik (`frmTray`, tylko komputery; `app/src/tray.rs`): ikona z podpowiedzią stanu („Hejka IM – Połączony”),
  lewy przycisk pokazuje albo chowa listę, menu: Pokaż/ukryj listę, Stan ▸, Zmień opis…, Zakończ. Program →
  Zakończ. Ustawienia → Ogólne: „Zamknięcie okna listy chowa je do zasobnika” – **domyślnie wyłączone**
  (odstępstwo od AQQ: nie każdy pulpit Linuksa pokazuje ikony w zasobniku, a schowane okno bez ikony byłoby nie do
  przywrócenia). Brak zasobnika – komunikat, program działa bez niego. `frmShortInfo` (krótka informacja) –
  zastąpiona dymkiem (`frmInfoAlert`).
- ✖ Hasło profilu i blokada „Zabezpiecz”, skróty globalne całego systemu (`Ctrl+Shift+F1/L/F2/F12`) – kod
  osobny dla każdego systemu; autologowanie – „Łącz przy starcie” w koncie (od etapu 1).

## Etap 4 – usługi XMPP ✅

`frmSearch` (XEP-0055), `frmServiceDisco` (XEP-0030), `frmChatEditor`, widok „Czaty”, `frmTransport`
(XEP-0077/0100), wersja programu (XEP-0092), ostatnia aktywność (XEP-0012), autoryzacje, wiadomość do zasobu,
„Daj mi znać”, VIP, zawsze widoczny, scalanie grup, `frmFindAction`.

- ✅ Usługi w `hejka-xmpp::session::services`: zapytania i odpowiedzi tylko od adresata, limity (1000 pozycji,
  500 właściwości, 500 wyników, 30 kolumn), formularze XEP-0004 i klasyczne. Program odpowiada na pytania
  o wersję, ostatnią aktywność i możliwości (`disco#info`). Serwer testowy: usługi domeny `search.` (katalog)
  i `gg.` (bramka z rejestracją), wersja serwera, zmiana hasła, ostatnia aktywność, przekazywanie IQ między
  klientami.
- ✅ Przeglądarka usług (`frmServiceDisco`, 657×424): adres, węzeł, lista usług, dane i właściwości, Cofnij/Dalej,
  Odśwież, Rejestruj, Wyszukaj, Dołącz, Dodaj do listy, Wizytówka (Program → Zaawansowane).
- ✅ Wyszukiwanie (`frmSearch`, 755×424): katalogi serwera, formularz, wyniki, Dodaj kontakt (Kontakty → Wyszukaj
  kontakty…).
- ✅ Transporty (`frmTransport`, 433×393): bramki serwera, formularz rejestracji, „Odłącz transport”
  (Program → Zaawansowane → Transporty).
- ✅ Wersja programu i ostatnia aktywność – menu kontaktu → Więcej; wynik w komunikacie.
- ✅ Autoryzacje – menu kontaktu → Więcej (od etapu 1: poproś, wyślij, cofnij).
- ✅ VIP, „Zawsze widoczny”, „Daj mi znać, gdy będzie dostępny” – menu kontaktu → Więcej.
- ✅ Scalanie grup – zmiana nazwy grupy na istniejącą pyta o scalenie.
- ✅ Ulubione pokoje: okno „Ulubione pokoje rozmów” (393×431), lista w menu Pokoje rozmów, wejście po połączeniu,
  „Dodaj do ulubionych…” w menu pokoju.
- ✅ Widok „Czaty” i `frmChatEditor`: pasek widoków z ikonami (Kontakty, Czaty) pod menu okna głównego; „Czaty”
  zastępuje kartę konta i listę kontaktów listą pokoi – serwery kont i serwery z edycji serwerów rozmów (domyślnie
  jix.im), pokoje z danymi z `disco#info` (stały, hasło, liczba osób – XEP-0128), filtr (Wszystkie | Własne | Stałe,
  Tymczasowe | Nie pokazuj pustych, Normalizuj nazwy), Dołącz, Utwórz, Odśwież. Na pasku nie ma ikon
  powiadomień i SMS – tych widoków program nie ma.
- ✅ Centrum akcji (`frmFindAction`, warstwa 385×348 nad oknem rozmów): tryby F1 Kontakty, F2 Szukaj (Google,
  Wikipedia, YouTube, Allegro, Ceneo; pusty tekst – strona główna), F3 Wlepki (Enter wkleja; menu Wklej, Wklej
  i wyślij, Usuń, Usuń wszystko; `notes.json`, do 100 po 4096 znaków); `Ctrl+T` – następny tryb, ←/→ przy pustym
  polu. Menu pola wpisywania: Wytnij, Kopiuj, Wklej, „Zapisz jako wlepkę”, „Znajdź w internecie”, „Wlepki…”.
  Przybliżenie: bez sortowania listy kontaktów (kolejność jak na liście).
- ✅ Wiadomość do własnego zasobu – z menu zasobów na karcie „Ja” (etap 7).

## Etap 5 – wygląd, emotikony, dźwięki, automatyka ✅

- ✅ Dodatki i paczki `.hjk` (odpowiednik `.aqq`; `hejka-theme`, odczyt ZIP na podstawie AQQ-RS): archiwum ZIP
  z opisem `addon.json` (rodzaje: skórka, emotikony, dźwięki), format dla autorów w `docs/DODATKI.md`,
  przykłady w `docs/przyklady/`, pakowanie `tools/pack-addon.py`. Limity (paczka 32 MiB, 512 plików, plik 8 MiB,
  razem 64 MiB – także po rozpakowaniu), ścieżki bez wyjścia poza katalog, bez nazw urządzeń Windows i powtórzeń
  różniących się wielkością liter; ZIP64 i szyfrowanie – odmowa. Instalacja atomowa (katalog roboczy z `fsync`,
  próbne wczytanie, `rename`; uszkodzona paczka nie rusza zainstalowanej wersji). Wejścia: Program → „Zainstaluj
  dodatek z pliku…”, upuszczenie pliku na okno, `hejka-im paczka.hjk`. „Instalator dodatków” (321×427): opis
  paczki, zastępowana wersja, „Włącz po instalacji”. Okno „Dodatki” (Program → Dodatki…): zakładki Skórki /
  Emotikony / Dźwięki, opis, instalacja, usuwanie (używany dodatek → wbudowany). Ustawienia → Dodatki (pulpit
  i przyciski „Dodatki…” stron Skórki / Emotikony / Dźwięki): instalacja z pliku i lista wszystkich dodatków
  z usuwaniem, bez osobnego okna – dla Flatpaka, AppImage i Androida (plik z okna wyboru systemu, bez dostępu do
  katalogów; na Androidzie bez filtra typu `.hjk`). Nowa zależność `flate2`
  (decyzja użytkownika 2026-12-06), `base64` z zatwierdzonej listy.
- ✅ Własny format skórek: zmienne `--hk-*` i arkusz CSS (bez `@import`, `\` i adresów z sieci; obrazki z katalogu
  skórki jako `data:`), nakładane w każdym oknie jako arkusz konstruowany (CSP okien bez zmian dla stylów).
  Ustawienia → Skórki; zmiana działa od razu we wszystkich oknach. Uszkodzona skórka – komunikat i wygląd
  domyślny.
- ✅ Skórka wbudowana „Standardowy” = Standard „2.6-modern” (od 2026-12-07 domyślna, bez instalowania paczki;
  `hejka-theme::skin::builtin`, sprawdzana jak każda paczka): arkusze kompozycji z AQQ-RS przeniesione na klasy
  okien Hejki (MIT), bez grafik AQQ – gradienty karty „Ja”, grup, zaznaczenia, pasków; wiadomości jako pasy na
  całą szerokość (przychodzące / wysłane / komunikaty), na ekranach dotykowych dymki i większe pola. Odstępstwo
  od AQQ-RS: pasek menu zostaje na Androidzie (jedyna droga do poleceń). Źródło – przykładowa paczka
  `docs/przyklady/standard-2-6-modern/` (wzór dla autorów; program wbudowuje jej pliki przy kompilacji).
- ✅ Emotikony: zestaw wbudowany ze znaków Unicode (bez grafik), zestawy z paczek (obrazki albo tekst), kilka
  zestawów naraz z priorytetem; w rozmowach i opisach kontaktów na liście (opcje), „Restrykcyjnie”, adresy bez
  zmian; zamiana tylko na węzły DOM. Okno wyboru – warstwa nad polem wpisywania (przycisk „Emotki”, zakładka na
  zestaw, wstawia pierwszy wyzwalacz).
- ✅ Dźwięki: 8 zdarzeń (pierwsza / przychodząca / wysłana wiadomość, w pokoju przychodząca / wysłana, kontakt
  dostępny, prośba o autoryzację, okno powiadomienia – od etapu 3), włączanie, głośność, zestaw, wyciszanie
  zdarzeń, „Graj”; zestaw wbudowany – tony syntezowane (Web Audio), zestawy z paczek – OGG/MP3/WAV. Ten sam
  dźwięk najwyżej co 2 s (wiele kontaktów dostępnych po połączeniu).
- ✅ Automatyka: po N min bez aktywności „Połączony”/„Wolny” → „Oddalony”, po M min → „Nieobecny” (domyślnie 5
  i 15, 0 – wyłączone), powrót przy aktywności; stan zmieniony ręcznie w międzyczasie zostaje. Aktywność – ruch
  myszy i klawisze w oknach programu (jak AQQ-RS; AQQ mierzył bezczynność w całym systemie – wymagałoby to
  kodu dla każdego systemu osobno).
- ✅ Ukrywanie niedostępnych – od etapu 1 (Kontakty → Pokaż niedostępnych, Ustawienia → Ogólne).
- ✖ Autouzupełnianie emotek (`frmCompletion`), emotki tymczasowe z Gadu-Gadu, emotki w Centrum Powiadomień,
  przezroczystość okien, czcionki – poza zakresem pierwszego wydania; zabezpieczenie hasłem przy bezczynności –
  razem z hasłem profilu (nie planowane). Ekran powitalny i „Dostosuj wygląd” (kolorystyka) – etap 5b.
- ✖ Rejestracja typu pliku `.hjk` w systemie (dwuklik w menedżerze plików) – przy pakietach; gdy program już
  działa, drugie uruchomienie z paczką otwiera drugą kopię (jedna kopia programu wymaga wtyczki
  `single-instance` – decyzja przy pakietach).

## Etap 6 – pliki i obrazki ☐

`frmTransfers`, `frmTransferAuth`, `frmDeliveryType` (HTTP File Upload XEP-0363, Jingle/SI), `frmPos`, awatary
(`frmAvatar`, `frmProfileAvatar`, vCard/PEP).
## Etap 5b – skórki: kontrakt i funkcje kompozycji AQQ 3.0 ◐

Porównanie z kompozycjami 3.0 i projekt – `docs/ANALIZA.md` § „Skórki a kompozycje AQQ 3.0” (2026-12-07). Format
skórki zostaje: zmienne i CSS, bez szablonów HTML i skryptów. Kod AQQ-RS – tylko własny (bez części
z dekompilacji), przeniesiony według zasad repo. Kolejność według zależności; każdy punkt = walidacja nowego pola
w `hejka-theme`, test, opis w `docs/DODATKI.md`, zrzut okna.

- ☐ **Kontrakt skórek**: `<html data-hk-window>` we wszystkich oknach (klasy `body` – aliasy do końca wersji 1),
  spis części, stanów i zmiennych `app/ui/skin-contract.json` → rozdział `DODATKI.md`, `skin.contract`
  w `addon.json` (brak = 1, wyższa – odmowa), test „skórka wbudowana używa tylko kontraktu”, test okna „części
  kontraktu istnieją”, ostrzeżenie instalatora o częściach spoza kontraktu. Pierwszy, bo reszta dokłada do
  kontraktu.
- ☐ **Podgląd** w Ustawienia → Skórki: `skin.preview` (lista / rozmowa) z przełącznikiem, bez obrazka – podgląd
  na żywo. Wzór: AQQ-RS `app/src/settings.rs`, `app/ui/settings.js` (`th-preview`).
- ☐ **Ikony**: `skin.icons` (najpierw stany, potem pasek rozmowy i menu) jako zmienne `--hk-icon-*` tworzone przez
  rdzeń; bez ikony – kropka jak dziś.
- ☐ **„Dostosuj wygląd”** (wzór `frmThemeOptions` 771×478; AQQ-RS `app/src/theme_options.rs`,
  `app/ui/theme_options.*`): przycisk „Dostosuj…” na stronie Skórki, zakładki „Ogólne” / „Aktywna skórka”, opcje
  programu `settings.appearance` (nagłówek konta, pasek stanu i lista zakładek rozmowy, efekty, animacje; awatary
  i JID na liście – wartości domyślne z AQQ-RS `ContactsOptions`, działanie po awatarach z etapu 6), w oknach jako
  `data-hk-opt-*`.
- ☐ **Opcje skórki**: `skin.options` (`bool` / `choice`, do 32, jak pola ustawień wtyczek), wartości
  w `settings.skin_options`, w oknach `data-hk-skin-*`; zakładka „Aktywna skórka”. Wzorcowa skórka dostaje
  przykład (np. położenie awatarów, tło okien).
- ◐ **Kolorystyka** (barwa, nasycenie, jasność; „Przywróć domyślne wartości”). ✅ Przeliczanie w rdzeniu:
  `hejka-theme::recolor` (`Recolor::rgb` – na podstawie AQQ-RS `shift_color_rgb`, `Recolor::png` – obrazki PNG
  skórki przez `png` 0.18; odcienie szarości, piksele przezroczyste, PNG szare i animowane bez zmian; do
  4096 px na bok i 4 Mpx, dekoder do 24 MiB; obcy albo uszkodzony plik – błąd, nie awaria). ☐ Kolory
  zmiennych i arkusza (`#rgb`…, `rgb()`), obrazki PNG arkusza przy tworzeniu `data:`, inne formaty obrazków bez
  zmian; ustawienie w `settings.appearance`, suwaki w „Dostosuj wygląd”; `skin.recolor: false` blokuje suwaki.
- ☐ **Styl okna głównego** Normalny / Kompaktowy (menu w jednym przycisku z ikoną stanu; AQQ-RS `app/ui/app.js`
  `showCompactMenu`). ✖ Hybrydowy – wymaga własnej ramki okna.
- ☐ **Polecane zestawy**: `skin.suggests` (emotki, dźwięki) – pytanie przy włączeniu skórki.
- ☐ **Ekran powitalny** (opcjonalnie): `skin.splash` i opcja „Pokazuj ekran powitalny”. Wzór: AQQ-RS
  `app/src/theme_options.rs` (`SplashView`, `open_splash`).
- ✖ Szablony HTML i skrypty w skórkach, własne ramki okien (AlphaSkins), zgodność z kompozycjami AQQ – decyzja
  2026-12-06 i zasada „dane z zewnątrz są obce”; ramki obrazkowe dymków i poświata – `border-image` w arkuszu
  (przykład w skórce wzorcowej).


## Etap 7 – wiele kont, import/eksport, odnośniki ✅

- ✅ (z etapu 4) Odnośniki w rozmowie: adresy `http(s)://` i `www.` klikalne, otwierane w przeglądarce systemu
  (`tauri-plugin-opener`, tylko `http`/`https`, do 2048 znaków); końcowe znaki przestankowe poza odnośnikiem.

Wiele kont naraz (od etapu 0 model ma zakładać wiele kont, żeby nie migrować jak w AQQ-RS), `frmImpExp`,
`frmProgress`, `frmTaskManager`, powiązania `xmpp:`. Zależności zatwierdzone 2026-12-07: `tauri-plugin-dialog`,
`tauri-plugin-single-instance`, `tauri-plugin-deep-link`.

- ✅ Stan osobno dla konta: menu konta na pasku stanu – „Stan tego konta” ▸ i „Zmień opis tego konta…”; menu
  stanów karty „Ja” zostaje makrem dla wszystkich kont (i znosi stany wybrane osobno); autostan zmienia tylko
  połączone konta bez stanu wybranego osobno i nie łączy rozłączonych. Karta
  „Ja” i zasobnik pokazują stan zbiorczy – najbardziej dostępny z połączonych kont; karta – „konto (+N)”.
- ✅ Zasoby własnego konta (wzór `muResources`): inne połączenia kont (`hejka-xmpp` `Event::OwnResource`, do 32
  na konto) – „Zasoby: N połączenia” / „Brak zasobów.” na karcie „Ja”, menu z kontami i zasobami, wybór otwiera
  rozmowę z „konto/zasób”; wiadomości od innego połączenia konta – osobna zakładka „konto/zasób”. Serwer testowy
  rozsyła obecność między połączeniami jednego konta.
- ✅ Usunięcie konta z serwera (XEP-0077 `<remove/>`): Ustawienia → Konta → Usuń, opcja „także z serwera” z drugim
  potwierdzeniem; z programu konto znika po potwierdzeniu serwera, odmowa – komunikat.
- ✅ Adresy `xmpp:` (RFC 5122, akcje XEP-0147; `hejka-core::uri`, `app/src/links.rs`): odnośniki w rozmowie,
  argument uruchomienia, drugie uruchomienie (`tauri-plugin-single-instance` – adres trafia do działającego
  programu; z `HEJKA_DATA_DIR` osobny program), Android – intencja (`tauri-plugin-deep-link`). Rozmowa (treść
  `?message;body=` do pola wpisywania, nigdy wysyłana sama), `?join` – okno wejścia do pokoju, `?roster` /
  `?subscribe` – dodawanie kontaktu z nazwą i grupą, `?vcard`. Adres z uruchomienia czeka na połączenie konta.
  Ustawienia → Powiązania: ustawienie i zdjęcie programu jako obsługi `xmpp:` (Windows, Linux – tylko na życzenie,
  bo zmienia ustawienia systemu).
- ✅ Import i eksport kontaktów (wzór `frmImpExp`, 428×373; Kontakty → „Import i eksport…”): konto, zakładki Import
  (plik Hejka IM `.json`, plik CSV `jid,nazwa,grupy`, inne moje konto), Eksport (`.json`, CSV – okno „Zapisz jako”,
  zapis atomowy) i Inne (usuń kontakty bez autoryzacji, poproś ponownie o autoryzację); format i plan zmian –
  `hejka-core::contacts_io` (plik do 4 MB, do 10 000 kontaktów, CSV chroniony przed formułami arkusza). Zmiany
  przed wykonaniem pokazuje „Lista zadań” (wzór `frmTaskManager` z paskiem postępu `frmProgress`, 418×321):
  nowi – dodani z prośbą o autoryzację, znani – uzupełnieni o grupy i nazwę, reszta i własne konto pominięte;
  „Wykonaj” wysyła zmiany po kolei i sprawdza potwierdzenia serwera. Przybliżenie: Android – eksport do miejsc
  bez ścieżki (dostawcy treści) jeszcze nieobsługiwany (komunikat).

## Etap 8 – wtyczki i paczki dodatków ◐

Model: wtyczki JS w Web Workerze (decyzja 2026-12-07). Opis zachowania i wynik sprawdzenia izolacji –
`docs/ANALIZA.md` § „Wtyczki”, SDK – `docs/WTYCZKI.md`.

- ✅ Paczki `.hjk` rodzaju `plugin` (`hejka-theme::plugin`): `api` (dziś 1), skrypt `.js` do 512 KiB w UTF-8,
  uprawnienia (8: `messages.read`, `messages.send`, `contacts.read`, `status.read`, `status.write`, `notify`,
  `chat.insert`, `storage`; nieznane – odmowa), do 16 poleceń (`program` / `contact` / `chat`), do 32 pól
  ustawień (`text` / `bool` / `number` z zakresem i wartością domyślną); inne pola – odmowa. Uszkodzona wtyczka
  na dysku – komunikat w menedżerze, nie jest uruchamiana.
- ✅ Wykonanie: osobny Worker z `blob:` na wtyczkę w oknie listy (`app/ui/plugins.js`), CSP okna dziedziczone
  (`worker-src blob:`), bez sieci, `eval` i mostu Tauri (sprawdzone doświadczalnie w WebKitGTK; adres IPC osiągalny,
  ale bez klucza wywołań Tauri komendy się nie wykonują). Ping co 3 s, zawieszenie → `terminate()`
  i wyłączenie z komunikatem; wyjątek w wtyczce – stan „błąd”, reszta działa; limity wiadomości (64 KiB, 50/s).
- ✅ Zdarzenia (`message-in`, `message-out`, `contact-status`, `own-status`, `account-connected`, `command`,
  `settings`, `start`) i akcje (`send-message`, `notify`, `set-status`, `insert-text`, `storage-get`/`-set`,
  `log`); akcje sprawdza i wykonuje rdzeń (`app/src/plugins.rs`: wersja API, rozmiar 16 KiB, 20 naraz i 5/s,
  argumenty, uprawnienie), zdarzenia z treścią idą tylko do wtyczek z uprawnieniem. Protokół wersjonowany
  (`api: 1`).
- ✅ UI deklaratywne: Program → Wtyczki (polecenia i „Menedżer wtyczek…”), pozycje na końcu menu kontaktu,
  przyciski na pasku okna rozmów, pola ustawień na stronie wtyczki – rysowane przez program, tylko tekst.
- ✅ Menedżer wtyczek: zakładka „Wtyczki” okna „Dodatki” (stan, włącz/wyłącz, uprawnienia do odebrania,
  ustawienia, ostatni komunikat, usuwanie) i wtyczki w Ustawienia → Dodatki. Instalator (wzór `frmInstallAddon`)
  pokazuje uprawnienia; instalacja = zgoda, „Włącz wtyczkę po instalacji”.
- ✅ Tryb awaryjny (wzór `frmFix`): `--bez-wtyczek` i znacznik `plugins-start.json` po przerwanym starcie
  wtyczek → „Wykryto problem” z wyłącz [zalecane] / usuń / pozostaw i „Zakończ program”.
- ✅ SDK: `docs/WTYCZKI.md` (format, cykl życia, zdarzenia, akcje, uprawnienia, limity, protokół) i przykład
  `docs/przyklady/autoodpowiedz/` (autoodpowiedź w stanie „Nieobecny”, polecenia we wszystkich miejscach,
  ustawienia, `storage`); test przykładów i test okna (instalacja, menedżer, polecenia, autoodpowiedź przez
  serwer testowy, zatrzymanie pętli bez końca, próba sieci, „Wykryto problem”).
- ☐ Wykonawca WASM w rdzeniu (wtyczki protokołowe, np. inne sieci; ten sam protokół zdarzeń i akcji). Zależność
  (np. `wasmtime`/`wasmi`) – do decyzji użytkownika.
- ☐ Twardsza izolacja IPC: CSP bez `ipc:` (most `postMessage`, niedostępny w Workerze) – wymaga przerobienia komend
  przyjmujących surowe bajty (paczki, import kontaktów).
- ☐ Android: sprawdzenie izolacji Workera w Chromium WebView (na komputerze – WebKitGTK – sprawdzone).
- ☐ Menedżer wtyczek: wiersz „Autor / Licencja / Identyfikator / Stan” sklejony w jeden ciąg – rozbić na pola
  jak w instalatorze (przegląd 2026-12-07).
- ✖ Okno mini-statusu (`frmMiniStatus`, wzór wołał w nim usługi wtyczek) i usługi wzoru dające wtyczce własne okna (formularze,
  HTML) – UI wtyczek jest deklaratywne.

## Etap 9 – Gadu-Gadu ☐

Drugi protokół w rdzeniu (konto GG, lista, stany, wiadomości), według decyzji o wersji protokołu.

## Etap 10 – multimedia (opcjonalnie) ☐

Rozmowy głosowe i wideo (Jingle), Centrum Powiadomień (RSS/IMAP).

## Android ◐

Jeden kod z komputerami; różnice okien w `app/src/platform.rs`, opis budowy i działania –
`packaging/android/README.md`. Wnioski z AQQ-RS (`../AQQ-RS/docs/PLAN.md` § Android) przeniesione na Hejkę.

- ✅ Widoki zamiast okien: rdzeń otwiera, szuka i zamyka okna przez `platform` (`open`, `is_open`, `emit_to`,
  `close`); na telefonie okno to ramka na stosie widoków w oknie głównym (do 8, `main.js` „Widoki”) z paskiem
  tytułu i Wstecz. Widok otwarty z innego przykrywa go, Wstecz odsłania poprzedni w stanie, w jakim był; strona
  w ramce korzysta z API okna głównego (`common.js`) – `close()` zamyka widok, `setTitle()` zmienia tytuł paska.
  Rozmowa po wiadomości przychodzącej nie zasłania bieżącego widoku (czeka na liście).
- ✅ Systemowe Wstecz: menu, okno dialogowe, widok, a na liście bez warstw – program schodzi do tła.
- ✅ Odstęp od pasków systemu i klawiatury ekranowej (Android 15+ rysuje program pod paskami).
- ✅ Połączenie w tle: usługa pierwszoplanowa `ConnectionService` (typ `specialUse`, ciche stałe powiadomienie
  ze stanem kont – „Łączenie…”, „Brak połączenia – ponawianie próby”, „Połączono…”, „Połączono 1 z 2 kont,
  1 ponawia próbę”; treść liczy rdzeń, `platform::background_text`), włączana przez rdzeń, dopóki któreś konto
  łączy się albo jest połączone; pytanie o wyjątek od oszczędzania baterii raz, potem Ustawienia → Ogólne →
  „Działanie w tle”.
- ✅ Powiadomienia: dymki na telefonie jako powiadomienia systemu (`tauri-plugin-notification`, jednobarwna mała
  ikona `ic_stat_hejka`); zgoda – pytanie przy pierwszym starcie; wiadomość do widoku rozmowy na wierzchu też
  powiadamia, gdy program jest w tle.
- ✅ Dotyk: dotknięcie kontaktu otwiera rozmowę, przytrzymanie – menu; większe pola menu i listy; bez skrótów
  klawiszowych w menu i opcji tylko dla komputerów (zasobnik); archiwum w jednej kolumnie.
- ✅ Wydanie testowe 0.1.0 (APK release podpisany kluczem spoza repo) – sprawdzone 2026-12-07 na emulatorze
  (Android 16, x86_64) z serwerem testowym: połączenie, rozmowa w obie strony, Wstecz, powiadomienie w tle,
  proces niezamrożony w tle, wyjątek od oszczędzania baterii, ustawienia, archiwum, wizytówka, przeglądarka
  usług, import/eksport.
- ◐ Wydanie 0.2.0 (2026-12-07, etap 8 – wtyczki): APK release tylko ARM (`arm64-v8a`, `armeabi-v7a`;
  `tools/build-android.sh --target aarch64 --target armv7`), podpisany tym samym kluczem co 0.1.0, `versionCode`
  2000. Zbudowane i sprawdzone narzędziami (wersja, podpis, architektury); nieuruchomione – emulator jest x86_64,
  sprawdzenie na telefonie ARM razem z izolacją Workera (etap 8).
- ✅ Dotknięcie powiadomienia o wiadomości otwiera rozmowę: identyfikator powiadomienia wraca z intencji
  (`ConnectionPlugin.kt`) kanałem do rdzenia, który zna rozmowę tylko dla własnych powiadomień (32 ostatnie).
- ✅ Układ pozostałych okien na wąskim ekranie (sprawdzone na emulatorze: konfiguracja pokoju z powiązaniami,
  wyszukiwanie, transporty, przeglądarka usług): panele jeden pod drugim, zawijana stopka, podmenu paska menu pod
  pozycją nadrzędną (obok wychodziło poza ekran).
- ✅ Eksport kontaktów do miejsc bez ścieżki: dokument `content://` z okna „Zapisz jako” zapisuje system
  (`writeContent` w `ConnectionPlugin.kt`; adres i rozmiar sprawdza rdzeń).
- ◐ Sprawdzenie na prawdziwym telefonie i z serwerem z TLS (urzędy certyfikacji systemu) – 2026-12-07 z serwerem
  jix.im (konto użytkownika, za jego zgodą). Komputer (Xvfb): STARTTLS (SRV → port 5222) i TLS od początku (SRV
  `xmpps` → 443) z weryfikacją na certyfikatach systemu, lista kontaktów, opis i stan, rozmowa (do własnego
  zasobu), konsola XML (bez haseł) – działa; poprawione obcięte podmenu paska menu (255be12). Emulator (Android 16,
  wydanie 0.1.0): konto dodane w programie, ale **bez podanego serwera się nie łączy** (punkt niżej); z adresem IP
  w polu „Serwer” – STARTTLS z certyfikatem `jix.im` sprawdzonym na urzędach systemu Androida, lista, rozmowa,
  usługa pierwszoplanowa (proces niezamrożony w tle), powiadomienie o wiadomości z drugiego zasobu konta, gdy
  program jest w tle – działa. Hasło tylko w `secrets.json` (0600), nie w logach ani logcat. Po naprawie DNS
  (punkt niżej) emulator bez adresu serwera: konta z wymyślonym JID w `jix.im` (STARTTLS i TLS od początku)
  dochodzą do odrzucenia hasła – rekordy SRV odczytane (sama domena `jix.im` nie ma portów XMPP). Prawdziwy
  telefon – jeszcze nie.
- ✅ DNS na Androidzie: `hickory-resolver` czyta serwery DNS przez kontekst Androida (`ndk-context`), którego
  Tauri 2.11 (`tao` 0.35) nie ustawia (wcześniej panika, 255be12). Program ustawia go raz przy starcie
  (`platform::init_dns`: JavaVM i aktywność z `tao`, globalna referencja do kontekstu aplikacji przez `jni`
  z Tauri; `ndk-context` 0.1.1 – decyzja użytkownika 2026-12-07). Do ustawienia próba połączenia czeka do 5 s;
  gdy się nie uda – droga zapasowa bez SRV (`hejka_xmpp::dns`: domena konta albo podany serwer, adres z funkcji
  systemu `getaddrinfo`) i przyczyna z podpowiedzią w stanie konta. Hosty `localhost` w trybie bez szyfrowania –
  jako 127.0.0.1, bez resolvera.

## Pomijane ✖

Jak w AQQ-RS (§ „Pomijane”): martwe serwery AQQ (konto administracyjne, staż, migracja z aqq.eu, aktualizacje,
katalog dodatków, pomoc, SMS), zewnętrzne serwisy (Dropbox, portale, YouTube), okna Windows/VCL bez odpowiednika.
