# Plan Hejka IM

Hejka IM to komunikator pisany od zera według AQQ 3.0.2.82, z zachowaniem odwzorowanym 1:1. Źródłem wiedzy jest
AQQ-RS (`../AQQ-RS/`): jego `docs/ANALIZA-AQQ.md` (zachowanie okien), `docs/PLAN.md` (inwentaryzacja 85 formularzy
3.0, kolejność, pułapki) i `target/analysis/` (DFM, `.lng`, REA). Wzorem wyglądu jest kompozycja Standard „2.6-modern”
z AQQ-RS. Etapy idą w kolejności sprawdzonej w AQQ-RS. Kryterium pierwszego wydania: XMPP nie gorszy niż w AQQ-RS
(etapy 1–5).

Oznaczenia: ✅ jest, ◐ częściowo, ☐ do zrobienia, ✖ pomijamy (powód w nawiasie).

**Układ planu** (zasada użytkownika, 2026-12-22 – oszczędność tokenów): punkty etapu są w osobnym pliku
`docs/plan/<etap>-<nazwa>.md`, a tutaj tylko nagłówek etapu ze znakiem wykonania i odnośnik do pliku. Sekcje z punktami
w tym pliku pochodzą sprzed tej zasady: poprawiamy w nich statusy, ale nowych planów tu nie dopisujemy.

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

- ✅ Szyfrowanie OMEMO (2026-12-19): libsignal (signalapp, AGPL-3.0-only) w wydaniu v0.74.1 – zgodność
  z Conversations, Gajimem i Dino (OMEMO 0.3 = format Signal z X3DH). Program z OMEMO podlega warunkom AGPL-3.0
  (GPL-3.0 §13). Odrzucone: `vodozemac` (Olm/Megolm z Matriksa – niezgodny z OMEMO), własne OMEMO 2 i 0.3.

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
- ✅ Ikony (2026-12-07): akcje (menu, pasek rozmowy, komunikaty) i pulpit Ustawień 32 px – **Phosphor Icons,
  wersja Duotone** (MIT, https://github.com/phosphor-icons/core; do repo tylko użyte pliki SVG z licencją
  i źródłem); stany – **własne**, rysowane na wzór ikon stanów kompozycji Standard AQQ 3.0 (kształt i kolor jako
  wzór, bez kopiowania grafik AQQ). Odrzucone: Remix Icon (licencja niejasna od 2026), kolorowe Fluent
  (wycofywane), Papirus (kolory wpisane na stałe – bez skórki i kolorystyki).
- ✅ Szablony HTML w skórkach (2026-12-07; zmienia decyzję 2026-12-06): skórka może podać szablony części okien
  jak kompozycje AQQ – własne znaczniki `{{…}}`, zdarzenia jako `data-hk-action`, bez skryptów, z walidacją
  w `hejka-theme` (etap 5b, „Szablony HTML”). Format skórek nadal własny, bez zgodności z kompozycjami AQQ.
- ✅ Gadu-Gadu (2026-12-08): **dodatek**, nie protokół w rdzeniu; wzór – wtyczka sieci GG wbudowana w AQQ 3.0
  (`GGNet.dll`, protokół GG 11, przedstawia się jako „Gadu-Gadu Client build 11.0.26.8983”). Gotowej implementacji
  GG w Ruście nie ma (skrzynka `gadu` to coś innego, libgadu – C na LGPL-2.1), więc protokół jest napisany od nowa
  (od 2026-12-09 w osobnym repozytorium `Hejka-GG`, wcześniej `crates/hejka-gg`), z libgadu tylko jako opisem formatu pakietów (do czytania, kod nieprzenoszony). Wykonawca
  – **WASM w rdzeniu na `wasmi`** (wariant A; zależność zatwierdzona 2026-12-08: czysty Rust, interpreter, działa
  na Androidzie; `wasmtime` odrzucony – JIT, cięższy i bez gwarancji na Androidzie).
- ◐ XMPP ponad AQQ (etap 8b, części B–E): zakres przyjęty 2026-12-08 (rozszerzenia wiadomości z części D – każde
  z opcją wyłączenia, domyślnie wyłączone); powiadomienia na Androidzie rozstrzygnięte 2026-12-09 (UnifiedPush,
  zapasowo FCM, bez push – usługa w tle; bramka serwera, a bez niej publiczna; zależności zatwierdzone – opis
  w części B); zależność OMEMO rozstrzygnięta 2026-12-19 – libsignal (AGPL-3.0, opis w części E).
- ✅ Nieprzeczytane i ostatnie rozmowy (etap 11, 2026-12-08): zamknięcie zakładki oglądanej choć raz =
  przeczytane, zamkniętej bez oglądania – nie; widok „Powiadomienia” na pasku widoków (centrum powiadomień)
  z licznikiem nieodczytanych zdarzeń; na Androidzie widok startowy – Powiadomienia.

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
  bramka, wydanie, pakiety w `target/dist/` (`.deb`, `.tar.gz` z `bin`/`share`, AppImage przez pakowacz Tauri –
  z GStreamerem i jego wtyczkami oraz próbą uruchomienia paczki pod Xvfb od 2026-12-13; RPM dla Fedory
  `hejka-im-<wersja>-1.x86_64.rpm` przez pakowacz Tauri od 2026-12-19 – zależności `webkit2gtk4.1`, `gtk3`,
  zasobnik, GStreamer, zalecane `gtk-layer-shell` i wtyczki rozmów; także w wydaniu na GitHubie), test okna,
  `--install` do `~/.local`. AppImage (2026-12-19): program uruchomiony z AppImage (zmienna `APPIMAGE`) ustawia
  przy starcie `WEBKIT_DISABLE_DMABUF_RENDERER=1`, gdy użytkownik jej nie ustawił – naprawia zacinanie okien
  (`.deb`, `.rpm`, `.tar.gz` bez zmian). Wpis menu `packaging/linux/hejka-im.desktop` (bez przejmowania adresów
  `xmpp:` – to robi Ustawienia → Powiązania). AppImage z aktualizacją zsync (2026-12-21): informacja
  `gh-releases-zsync|sdorpl|Hejka-IM|latest|Hejka-IM_*_amd64.AppImage.zsync` w paczce (`LDAI_UPDATE_INFORMATION`,
  inne źródło – `HEJKA_APPIMAGE_UPDATE`) i plik `.zsync` obok (`zsyncmake`, w wydaniu na GitHubie) – AppImageUpdate,
  Gear Lever i podobne aktualizują program, pobierając tylko zmienione bloki.
- ✅ `tools/build-android.sh` (APK/AAB, debug/release, wybór architektur, podpis wydania spoza repo):
  `app/gen/android` generowany i poprawiany przez skrypt (uprawnienia `ACCESS_NETWORK_STATE`,
  `POST_NOTIFICATIONS`, ikona z `app/icons/android`). `app/src/platform.rs` – wywołania okien tylko dla komputerów
  i urzędy certyfikacji Androida dla TLS. Sprawdzone 2026-12-07 na emulatorze (Android 16, x86_64): program
  startuje z listą kontaktów i oknem nowego konta. Opis: `packaging/android/README.md`.

## Etap 1 – rdzeń: lista kontaktów, rozmowa, stany ✅

Wzory: okno główne `frmMain`, okno rozmowy `frmSend`, `frmSetState`, `frmAdd`, `frmAuth`, `frmSort`,
`frmSeekOnList`, `frmGroupMessage`, `frmAbout`, `frmSettings`. Zachowanie i odstępstwa – `docs/ANALIZA.md`.

- ✅ Połączenia kont w aplikacji (`app/src/net.rs`): łączenie przy starcie („Łącz przy starcie” i zapamiętane
  hasło), połącz/rozłącz konto z paska stanu, zdarzenia rdzenia → zdarzenia okien. Stan aplikacji (lista wielu
  kont, stany połączeń, rozmowy, prośby o autoryzację) w `app/src/model.rs` z testami, także z prawdziwym
  połączeniem do serwera testowego (`app/tests/model_live.rs`).
- ✅ `hejka-xmpp`: zmiany listy na serwerze (dodaj, nazwa, grupy, usuń), autoryzacje (prośba, zgoda,
  odmowa, cofnięcie, ponowna prośba; własny JID na liście – prośba od samego siebie przyjmowana sama,
  poprawka 2026-12-13), stany pisania (XEP-0085), odpowiedź `service-unavailable` na nieznane zapytania.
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
- ✅ Prawy przycisk na pustym miejscu listy otwierał menu przeglądarki (Wstecz / Dalej / Wczytaj ponownie) –
  zablokowane we wszystkich oknach (2026-12-08, `common.js`; zostaje w polach do pisania i przy zaznaczeniu).
- ✖ „Niewidoczny” w menu stanów – XMPP nie ma stanu niewidocznego bez list prywatności (XEP-0016/0126);
  wraca razem z prywatnością w etapie 2.
- ✅ Strona „Wygląd/Kompozycje” – w etapie 5 jako Skórki, Emotikony, Dźwięki.
- ✅ Zmiana hasła na serwerze (XEP-0077) – zrealizowana w etapie 3.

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
  „Okno powiadomienia”. Ustawienia → Powiadomienia. Miejsce – prawy dolny róg ekranu jak we wzorze; na Waylandzie
  przez layer-shell (`app/src/layer_shell.rs`, ANALIZA „Dymek w rogu ekranu na Waylandzie”).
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
  Sortowanie trybu Kontakty (menu „Sortowanie:”) – etap 11.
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
- ✅ **Domyślne rozmiary okien** (zgłoszenie użytkownika 2026-12-15: okna za małe): rozmiary ze wzoru (formularze
  przy 96 dpi i czcionce 8 pt) zostają w kodzie jako baza, a okno otwiera się 1,25 raza większe
  (`platform::WINDOW_SCALE`, `opening_size`), najwyżej na 90% ekranu, nie mniejsze niż jego najmniejszy rozmiar;
  okno listy – tak samo przy pierwszym uruchomieniu (zapisany rozmiar użytkownika bez zmian). Odstępstwo od wzoru:
  treść Hejki (czcionka i odstępy skórek) nie mieści się w rozmiarach AQQ. Scenariusze zrzutów klikają we
  współrzędne dla rozmiarów wzoru – `HEJKA_TEST_WINDOW_SCALE=1` w `tools/screenshots.sh` (inna wartość pokazuje
  rozmiary domyślne). Test `opening_size_scaled_and_bounded`. 2026-12-19 (prośba użytkownika): skala 1,5,
  okno rozmów domyślnie 864×486 (16:9, `CHAT_SIZE`), za duże na ekran – zmniejszane z zachowaniem proporcji.
- ✅ **Zapamiętane rozmiary i położenie okien** (2026-12-19, ponad wzór): wszystkie okna komputera poza listą
  (osobno, `main_window`), dymkiem, dzwonieniem i ekranem powitalnym – `settings.windows` (etykieta → rozmiar treści
  bez własnej ramki i położenie w px logicznych), zapis przy zamykaniu okna i przy wyjściu z programu, rozmiar
  tylko dla okien o zmiennym rozmiarze, położenie tylko gdy trafia na któryś ekran; zminimalizowane – bez zapisu,
  zmaksymalizowane – tylko położenie. Granice w `Settings::sanitize` (etykiety `a-z0-9-`, 64 okna).
- ✅ **Dymki systemu** (2026-12-19, prośba użytkownika): na komputerze domyślnie powiadomienia pulpitu
  (`app/src/sysnotify.rs`): Linux – D-Bus `org.freedesktop.Notifications` (KDE Plasma, GNOME; kliknięcie otwiera
  rozmowę, treść bez znaczników), Windows – powiadomienia WinRT z kliknięciem, macOS – Centrum powiadomień.
  Opcja `notify.system` (Ustawienia → Powiadomienia); wyłączona albo bez usługi powiadomień – dymek programu
  w prawym dolnym rogu. Test okien – `HEJKA_TEST_OWN_POPUPS=1` (dymek programu). ☐ Sprawdzenie na Windows i GNOME.
- ✅ **Logo „H!…”** (2026-12-19, prośba użytkownika): w dymku pochylony napis „H!” i trzy kropki – skrót nazwy
  Hejka IM (`app/icons/src/make_icon.py`, wszystkie ikony i strona). Ikona Androida maskowalna: tło – pełny granat,
  pierwszy plan – sam dymek w bezpiecznym kole 66/108 dp, warstwa jednobarwna (ikony motywowe Androida 13+),
  okrągła dla starszych systemów (`make_icon.py --android`). ☐ Sprawdzenie na telefonie.
- ✅ **Wszystkie skórki w programie** (2026-12-08): przykładowe skórki z `docs/przyklady/` są wbudowane obok
  „Standardowego” (`hejka-theme` `build.rs` → `bundled`, bez kopiowania do katalogu danych; sprawdzane przy
  użyciu jak paczka, test – każda skórka przykładowa wbudowana, poprawna, z podglądami). Nie da się ich usunąć;
  paczka o tym samym identyfikatorze zastępuje wbudowaną w tej samej albo nowszej wersji, starsza – odmowa
  instalacji (kopia sprzed wbudowania zostaje na dysku, nieużywana). Nowe skórki na wzór kompozycji AQQ, których
  brakowało – własny CSS i własne nazwy, bez grafik AQQ (jak „Srebrna 7”): **Neonowa** (wzór Black Magic AQQ 3.0:
  czerń i neonowy błękit), **Różana** (wzór Sweet Dreams AQQ 3.0: róż i fiolet, na szablonach „Srebrnej 7”),
  **Grafitowa** (wzór ProStandard AQQ 2.6: grafit i żółć). Kompozycje AQQ 3.0 mają teraz odpowiedniki wszystkie
  (Standard – „Standardowy” i „Standard 0.3”, AQQ7 – „Srebrna 7”).
- ✅ **Skórki na wzór AQQ 2.0** (2026-12-09): „Srebrna 7”, „Standard 0.3”, „Grafitowa”, „Neonowa” i „Różana”
  przepisane od nowa według zrzutów oryginalnego AQQ (AQQ-RS `screenshots/aqq-orig/`) i podglądów kompozycji –
  własna ramka okien (szkło Windows 7 w „Srebrnej 7”), układ pasków, grup, zaznaczenia i wiadomości jak we
  wzorze, zastępczy awatar z sylwetką; opis w `docs/ANALIZA.md`. Odstępstwa: bez grafik AQQ (tła, logo, ikony
  stanów z logo).
- ✅ **„Srebrna 7” 3.0 na wzór Windows 7 Aero** (2026-12-21): ramka Aero (szkło z połyskiem, przyciski okna
  Windows 7), pasek widoków i zakładki rozmów na szkle, paski jak w Eksploratorze, ikony z paczki Fugue Icons
  (CC BY 3.0); opis w `docs/ANALIZA.md`. `tools/skin-previews.sh` – okno rozmowy nie jest już czarne (bez
  `WEBKIT_DISABLE_COMPOSITING_MODE`), stała skala okien, margines cienia ścinany tylko, gdy jest.
- ✅ **Przezroczysta ramka i kształt awatarów** (2026-12-09): `skin.frame_transparent` – tło `<html>` przezroczyste,
  szkło i zaokrąglenia skórka rysuje na `#frame-bg` (wzór: AQQ-RS, `#sk-frame-bg`; „Srebrna 7” – szkło Windows 7
  z zaokrąglonymi rogami); okna komputera mają przezroczyste tło WebView od utworzenia (Linux – wymaga
  kompozytora). `skin.avatar` – `square` albo `circle`; awatar zawsze 1:1 (rozmiar z `width`), „Różana” – koło.
  Poprawka: klasa pustej listy `.empty` nie rozciąga już awatara bez obrazka. `skin.frame_shadow` – cień ramki:
  okna większe o margines cienia (wzór: FORMOFFSET w AQQ-RS), ramka wcięta o `--hk-sh`, przy zmianie skórki
  widoczna ramka zostaje na miejscu, zapisane położenie okna listy – położenie ramki; bez cienia po
  maksymalizacji; „Srebrna 7” – cień 12 px. Odstępstwo: kliknięcia w cień nie przechodzą do okna pod spodem
  (Tauri nie ma kształtu okna).
- ✅ **Zestawy ikon skórek** (2026-12-09; wzór: katalog `Icons/` kompozycji AQQ, brakujące – z kompozycji
  domyślnej): `skin.icon_set` – katalog z ikonami `<nazwa>.svg|png` według spisu kontraktu, `skin.icons` nadpisuje
  pojedyncze, brakujące – z zestawu skórki domyślnej (wbudowanego). Ikony paska widoków („Kontakty”, „Czaty”)
  weszły do spisu (`view-contacts`, `view-rooms`), więc skórka podmienia też je. „Srebrna 7” – zestaw `ikony/`.
- ✅ **Dźwięki skórek** (2026-12-09; wzór: katalog `Sound/` kompozycji AQQ): `skin.sound_set` – katalog
  `<zdarzenie>.ogg|mp3|wav`; zestaw-dodatek może też podać katalog (`"sounds": "katalog"`). Kolejność: wybrany
  zestaw → dźwięki skórki (opcja „Dźwięki skórki”, domyślnie włączona; nie przy wyglądzie systemowym) → zestaw
  wbudowany (tony). Zmiana skórki przeładowuje dźwięki bez restartu. „Srebrna 7” – własne, syntezowane dzwonki
  (pierwsza i przychodząca wiadomość, prośba o uwagę, kontakt dostępny).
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
- ✅ Ukrywanie niedostępnych – od etapu 1 (Kontakty → Pokaż niedostępnych, Ustawienia → Ogólne); 2026-12-08 –
  także osobno dla każdej grupy, jak w AQQ: kropka po prawej stronie nagłówka grupy („Pokaż/Ukryj kontakty
  rozłączone”, wzór `CC_GROUPVIS`) i pozycja w menu grupy.
- ✖ Autouzupełnianie emotek (`frmCompletion`), emotki tymczasowe z Gadu-Gadu, emotki w Centrum Powiadomień,
  przezroczystość okien, czcionki – poza zakresem pierwszego wydania; zabezpieczenie hasłem przy bezczynności –
  razem z hasłem profilu (nie planowane). Ekran powitalny i „Dostosuj wygląd” (kolorystyka) – etap 5b.
- ✖ Rejestracja typu pliku `.hjk` w systemie (dwuklik w menedżerze plików) – przy pakietach; gdy program już
  działa, drugie uruchomienie z paczką otwiera drugą kopię (jedna kopia programu wymaga wtyczki
  `single-instance` – decyzja przy pakietach).

## Etap 5b – skórki: kontrakt i funkcje kompozycji AQQ 3.0 ✅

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
  wzmianka w przerywanej ramce (program liczy wzmianki – licznik karty pokoju i drzewa kanałów, `mentions`
  w `chat.js` – ale nie oznacza wiersza wiadomości; ☐ klasa wiersza z wzmianką).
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

## Etap 5c – kompozycja podmienia każdą ikonę ✅ (zlecenie użytkownika 2026-12-19, od 0.9.22)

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
- ✅ **D. Wygoda autora** (poza podglądem skórki: pokazuje ikony ze spisu, ikon dodatków nie)**.** Polecenie „Zapisz szablon ikon…” na stronie skórki w oknie „Dodatki” – zapisuje do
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

## Etap 6 – pliki i obrazki ✅

`frmTransfers`, `frmTransferAuth`, `frmDeliveryType` (HTTP File Upload XEP-0363, Jingle/SI), `frmPos`, awatary
(`frmAvatar`, `frmProfileAvatar`, vCard/PEP). Opis zachowania – `docs/ANALIZA.md` § „Pliki i awatary”. Bez nowych
zależności: własny klient HTTP/1.1 (`hejka-xmpp::http`, tokio + rustls), SHA-1 z `ring`.

- ✅ Wysyłanie plików przez serwer (HTTP File Upload, XEP-0363): usługa szukana w `disco#items` domeny konta (limit
  rozmiaru z formularza), przydział miejsca, `PUT` z nagłówkami przydziału (tylko `Authorization`, `Cookie`,
  `Expires`), wiadomość z adresem w treści i `jabber:x:oob` (XEP-0066). Okno rozmowy: „Wyślij plik” na pasku
  narzędzi, wklejony obrazek, pliki upuszczone na okno (do 100 MB; wzór `FileTransferDropLimit` odrzucał ponad 10 – od 0.9.10 do 50 w partii
  i kolejka: na serwer plików 2 wysyłki naraz, formami wtyczek 2 naraz – reszta czeka na liście transferów).
- ✅ Forma doręczenia (`frmDeliveryType`, 541×379) przy obrazkach: podgląd, poprzedni/następny plik, „Wyślij jako:”
  Obrazek (odnośnik z podglądem) / Plik / URL (sam adres tekstem) / Anuluj; obrazek ponad limit – tylko Plik i URL.
- ✅ Odbiór: wiadomość będąca samym odnośnikiem `http(s)` do pliku (ścieżka z rozszerzeniem spoza stron WWW, od 2026-12-19 – strony bez karty) – karta z nazwą pliku i „Pobierz” (do folderu odebranych:
  Pobrane/Hejka IM, na telefonie – systemowe Pobrane/Hejka IM, Android 7–9 – katalog danych/Odebrane; do 1 GB,
  wolna nazwa), obrazki z podglądem (do 8 MB,
  rodzaj po treści; opcja `transfers.image_previews`, domyślnie włączona – Ustawienia → Rozmowy).
- ✅ Obrazek w rozmowie (podgląd odnośnika, obrazek sieci wtyczki, odebrany plik) – kliknięcie otwiera go na całe okno
  (kliknięcie obrazka – rozmiar rzeczywisty; tło, ✕, Esc, Wstecz – zamyka); ⤓ na obrazku i w powiększeniu pobiera go
  do folderu odebranych (obrazki z pamięci programu – komenda `chat_file_save`, 2026-12-19).
- ✅ Kilka obrazków wysłanych razem (osobne wiadomości tej samej osoby, do 90 s jedna po drugiej, bez tekstu między nimi)
  – jeden dymek z pokazem slajdów (‹ ›, przesunięcie palcem, licznik, miniatury, ⤓ bieżącego obrazka; powiększenie
  z ‹ › i ←/→). ✅ Wysyłka kilku obrazków jedną wiadomością sieci (np. Discord) – program 0.9.10: funkcja
  `image-album` w `protocol.features` i zdarzenie `send-images` (2–10 obrazków naraz z okna „Forma doręczenia”,
  komenda `file_send_images`), jeden wiersz rozmowy z kilkoma znacznikami `{image:…}` – galeria; także odebrana
  wiadomość z kilkoma obrazkami (2026-12-19). Więcej obrazków – kolejka albumów (każdy do 10 obrazków i 4 MiB,
  wysyłane po kolei); odbiór do 10 obrazków w wiadomości (wcześniej 4), wtyczka dosyła resztę kolejnymi
  wiadomościami. ✅ Dodatki: GG 3.17.0, Discord 1.19.0 (niewydane).
  ✅ Galeria z kilkudziesięcioma obrazkami nie zawiesza okna (Linux, 25 obrazków, 2026-12-19): miniatury liczy
  program (komenda `image_thumb`, JPEG 160 px, najwyżej dwie naraz, poza wątkiem głównym, pamięć 256 miniatur),
  pasek ładuje je dopiero, gdy je pokazuje; `chat_image`/`chat_media` czytają pliki poza wątkiem głównym.
  Obrazek jeszcze w drodze – animacja ładowania (połysk w dymku, galerii i miniaturach, kółko w powiększeniu).
- ✅ Limity wysyłki sieci wtyczki i zmniejszanie obrazków (program 0.9.12, 2026-12-19): `send_limits.image`
  i `.file` (bajty, część opisu dodatku pomijana przez starszy program – zgodność wstecz) – obrazek ponad limit sieci program zmniejsza do niego przed wysłaniem (JPEG, `hejka_core::shrink`),
  plik ponad limit nie idzie formą „Plik”. GG 3.19.0 (niewydany): obrazek 1 MiB, plik 100 MiB. ✅ Okna nie stają
  przy wysyłaniu kilku plików (komendy plików poza wątkiem okien, upuszczone pliki w osobnym wątku).
  ☐ Sprawdzenie w działającym programie i na telefonie.
- ✅ Zdjęcia bez metadanych (2026-12-19, od 0.9.13): każdy wysyłany obrazek (wszystkie sieci i formy
  doręczenia) i własny awatar tracą EXIF (zostaje orientacja), XMP, IPTC i teksty PNG – `hejka_core::strip`,
  w `stage_bytes`. ◐ Drugi obraz doklejony w JPEG (MPF) – bez zmian. ☐ Sprawdzenie zdjęciem z telefonu.
- ✅ Obrazki doładowywane jak w kliencie GG (program 0.9.11, API wtyczek): wiadomość od razu, w miejscu obrazków
  kropla (zastępnik ładowania), obrazki podmieniane w tym samym wierszu, gdy przyjdą – `images_wait` w akcji
  `message`, znaczniki `{image-wait:…}`, akcja `message-images` (`images`, `missing` → „[obrazek niedostępny]”),
  zdarzenie modelu `ImagesFilled`, zmiana archiwum `Amend::Fill`; do 256 obrazków w wiadomości, bez limitu jednej
  akcji (2026-12-19). ✅ Dodatek GG 3.18.0 (niewydany): bez wstrzymywania wiadomości, odpowiedzi na prośby
  o obrazki kolejką z ograniczeniem tempa (biblioteka gadu) – wysłanie wielu obrazków nie zrywa połączenia.
- ✅ Poprawka: odebrany obrazek sieci z wtyczki pokazywał tekst `{media:…}`, gdy wiersz wyrysował się przed wczytaniem
  listy sieci (start, wtyczka uruchamiana od nowa) – znacznik rozpoznawany bez niej (2026-12-19).
- ✅ Transfery plików (`frmTransfers`, 450×563, Program → „Transfery plików”): lista z kierunkiem, stanem
  (Negocjacja, W trakcie, Zakończono, Przerwano, Błąd połączenia), postępem i prędkością; menu pozycji (Uruchom,
  Otwórz lokalizację pliku, Przerwij albo Usuń), „Folder odebranych”, „Usuń zakończone ▾” z „Zawsze usuwaj przy
  zamykaniu okna”, „Zamknij”, wiersz stanu. Dźwięki „Nowy transfer pliku” i „Zakończony transfer pliku”. Zakończenie
  programu z trwającymi transferami pyta o ich przerwanie (wzór `ExitWithTransfers`).
- ✅ Awatary kontaktów: skrót z obecności (XEP-0153) i powiadomienia PEP (XEP-0084, `+notify` w możliwościach
  XEP-0115), pobranie z PEP albo wizytówki, pamięć `avatars/` (plik na skrót, sprawdzony SHA-1, do 256 KB, PNG, JPEG,
  GIF, WebP) – tylko dla kontaktów z listy i własnych kont. Widać je na liście (opcje „Dostosuj wygląd”: zawsze,
  tylko zaznaczony, wcale; ukrywanie pustych), na karcie „Ja”, w wizytówce i w szablonach skórek (miejsce `avatar`).
- ✅ Własny awatar: „Dostosuj swoje awatary” (`frmProfileAvatar`, 431×319, Program menu; Zmień/Usuń/Zamknij) i edytor
  (`frmAvatar`, 745×568; menu konta → „Zmień awatar…”, wizytówka): wczytanie zdjęcia, przesuwanie, skala, Wycentruj,
  Przybornik (Brak, Sepia, Manualna korekta: jasność, kontrast, nasycenie; rotacja), JPG/PNG 96×96 do 100 KB; zapis
  do PEP (dane i metadane) i do wizytówki (`PHOTO`), skrót w obecności.
  Przybliżenia: bez „Moje obrazy”, „Auto korekta”, „Naświetlenie”, „Zapisz plik jako…”, ramki przed zapisem
  i „Ustaw jako awatar oryginalny plik”.
- ✅ Bezpośrednie przesyłanie plików (2026-12-13): wysyłanie Jingle (XEP-0234) przez IBB (XEP-0261/0047) –
  „Bezpośrednio” w „Formie doręczenia”, samo, gdy serwer nie ma HTTP File Upload albo plik jest ponad jego limit;
  odbiór Jingle przez IBB i SOCKS5 (XEP-0260/0065, z pośrednikiem nadawcy) oraz starszego SI (XEP-0096) z IBB;
  zgoda w oknie głównym (wzór `frmTransferAuth`), lista „Transfery plików”, skrót pliku sprawdzany. Testy
  `hejka-xmpp/tests/jingle.rs`, scenariusz zrzutów `pliki`. Odstępstwa (bez własnych kandydatów SOCKS5, bez
  wysyłania SI) – `docs/ANALIZA.md`.
- ✅ Obrazki i wiadomości głosowe bez pytania (2026-12-19): propozycja Jingle/SI od kontaktu z autoryzacją
  (subskrypcja „to”/„both”) z rozszerzeniem obrazka albo nagrania i do 16 MB przyjmowana od razu; opcja
  `transfers.auto_accept_media` (domyślnie włączona) w Ustawieniach → Rozmowy → „Obrazki i pliki od kontaktów”
  (tam też `transfers.image_previews`).
- ✅ Szybsze przyjmowanie plików do wysłania (2026-12-19): kopia tymczasowa bez `fsync`, po 4 pliki naraz
  (upuszczone – wątki programu, wybrane/wklejone – równoległe `file_stage`); okno „Forma doręczenia” bez
  kilkusekundowego „myślenia” przy kilku zdjęciach.
- ✅ Szybsze przyjmowanie wielu plików na Androidzie (2026-12-21): okno wysyła bajty pliku jako base64
  (`Hejka.fileBody`, `{ "b64": … }` w `invoke_bytes`) zamiast obiektu JSON „indeks → bajt” (~10 bajtów JSON na bajt
  pliku – przy 30 zdjęciach ponad 1 GB tekstu); dotyczy też awatara, importu kontaktów i paczek dodatków.
- ✅ Szybsza wysyłka wielu plików (2026-12-20): rodzaj pliku przed wysyłką na serwer plików rozpoznawany
  z pierwszych 16 bajtów (wcześniej program czytał cały plik, do 100 MiB); odświeżanie okien w trakcie
  transferów najwyżej co 250 ms łącznie dla wszystkich (wcześniej osobno dla każdej wysyłki, a pliki sieci
  wtyczek i Jingle – po każdym MiB); okno rozmowy i „Transfery plików” łączą kolejne pobrania listy.
  Test `file_head_reads_only_the_start`.
- ✅ Zbiorcze przyjmowanie plików (2026-12-19): kilka propozycji plików (XMPP i sieci wtyczek, od jednego albo wielu
  kontaktów) – jedno pytanie w oknie głównym z zaznaczaniem („Przyjmij wszystkie” / „Przyjmij zaznaczone” /
  „Odrzuć wszystkie”), dymek „N plików od rozmówcy” w oknie rozmowy (komputer i telefon), pasek i zaznaczanie
  (Ctrl/Shift) w „Transferach plików”. Komenda `plugin_file_answer_many` (do 200 pozycji, tylko czekające na
  odpowiedź; test `bulk_answer_takes_only_pending_offers`).
- ✖ Przechwytywanie ekranu (`frmPos`): WebView nie ma przenośnego dostępu do ekranu (Wayland, Android) – zamiast
  tego wklejanie obrazka ze schowka.
- ✖ Wysyłka przez chmurę (Dropbox, OneDrive w `frmDeliveryType`) – usługi zewnętrzne z kontami użytkownika.
  Zamiast tego od 0.9.10 formy doręczenia wtyczek (`plugin.upload`, np. wtyczka „Gofile”) – niżej, „Forma
  doręczenia plików wtyczki”.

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
- ✅ Zasoby kontaktu jak w AQQ 3 (2026-12-13): priorytet obecności w `Event::Presence` i w modelu listy; dwuklik –
  otwarta rozmowa albo, przy kilku dostępnych zasobach, menu zasobów (ikona stanu, priorytet malejąco, pierwszy
  pogrubiony); menu kontaktu – podmenu „Wiadomość” z zasobami (i „Do kontaktu” – odstępstwo); zakładka
  „kontakt/zasób” wysyła na pełny adres, a wiadomości, stany pisania i potwierdzenia od zasobu trafiają do niej
  (`Command::ResourceChats`); archiwum wspólne z kontaktem. Testy: `hejka-core` (sortowanie), `hejka-xmpp`
  (dwa zasoby na serwerze testowym), `hejka-app`, zrzuty `tools/screenshots.sh zasoby`.
- ✅ Podmenu i pasek narzędzi w wąskich oknach (2026-12-13): podmenu menu podręcznego, które nie mieści się ani
  z prawej, ani z lewej (wąskie okno listy – np. zasoby w „Wiadomość”), otwiera się pod pozycją zamiast na menu
  (nie zakrywa jej napisu ani pozycji nad nią) i nie ma już pustego poziomego paska przewijania. Pasek narzędzi
  okna rozmów: gdy przyciski z napisami (skórka z napisami) się nie mieszczą, zostają same ikony – „Zadzwoń”
  nie jest ucięty (`chat.js`, klasa `tight`). Scenariusze zrzutów dostosowane do nowych pozycji menu (rozmowy
  głosowe w menu kontaktu, wyższe pozycje menu).
- ✅ Okna bez zbędnych pasków przewijania (2026-12-13): okna rozmowy audio/wideo, transferów, potwierdzeń
  doręczenia, awatara i źródeł powiadomień miały `<body>` o wysokości `100vh` – przy własnej ramce z cieniem
  (`html` z marginesem cienia) treść wychodziła poza okno; teraz `100%` jak pozostałe okna.
- ✅ Usunięcie konta z serwera (XEP-0077 `<remove/>`): Ustawienia → Konta → Usuń, opcja „także z serwera” z drugim
  potwierdzeniem; z programu konto znika po potwierdzeniu serwera, odmowa – komunikat.
- ✅ Adresy `xmpp:` (RFC 5122, akcje XEP-0147; `hejka-core::uri`, `app/src/links.rs`): odnośniki w rozmowie,
  argument uruchomienia, drugie uruchomienie (`tauri-plugin-single-instance` – adres trafia do działającego
  programu, bez argumentów pokazuje okno listy; z `HEJKA_DATA_DIR` osobny program), Android – intencja (`tauri-plugin-deep-link`). Rozmowa (treść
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
- ✅ UI deklaratywne: polecenia wprost w menu Program (nad „Dodatki…”; podmenu Program → Wtyczki z „Menedżerem
  wtyczek…” usunięte 2026-12-07 – powtarzało „Dodatki…”, wzór AQQ 3.0 ma jedną pozycję), pozycje na końcu menu kontaktu,
  przyciski na pasku okna rozmów, pola ustawień na stronie wtyczki – rysowane przez program, tylko tekst.
- ✅ Menedżer wtyczek: zakładka „Wtyczki” okna „Dodatki” (stan, włącz/wyłącz, uprawnienia do odebrania,
  ustawienia, ostatni komunikat, usuwanie) i wtyczki w Ustawienia → Dodatki. Instalator (wzór `frmInstallAddon`)
  pokazuje uprawnienia; instalacja = zgoda, „Włącz wtyczkę po instalacji”.
- ✅ Tryb awaryjny (wzór `frmFix`): `--bez-wtyczek` i znacznik `plugins-start.json` po przerwanym starcie
  wtyczek → „Wykryto problem” z wyłącz [zalecane] / usuń / pozostaw i „Zakończ program”.
- ✅ SDK: `docs/WTYCZKI.md` (format, cykl życia, zdarzenia, akcje, uprawnienia, limity, protokół) i przykład
  `docs/przyklady/autoodpowiedz/` (autoodpowiedź w stanie „Nieobecny”, polecenia we wszystkich miejscach,
  ustawienia, `storage`); witryna `docs/sdk.html` (2026-12-09; generowana z `docs/WTYCZKI.md` przez
  `tools/sdk-site.py`, `--check` – czy aktualna: indeks wszystkich zdarzeń i akcji JS i WASM z filtrem, pełny kod
  przykładów); test przykładów i test okna (instalacja, menedżer, polecenia, autoodpowiedź przez
  serwer testowy, zatrzymanie pętli bez końca, próba sieci, „Wykryto problem”).
- ✅ SDK w osobnym repozytorium `Hejka-IM-SDK` (2026-12-17, https://github.com/sdorpl/Hejka-IM-SDK, lokalnie
  `../Hejka-IM-SDK`): opis API `docs/WTYCZKI.md` (od tej chwili tylko tam), strona `docs/sdk.html` z generatorem
  `tools/sdk-site.py`, format paczki `docs/PACZKA.md`, `tools/pack-addon.py`, przykłady wtyczek JS
  (`examples/`, przeniesione z `docs/przyklady/`) i WASM (`hello-plugin`, `przekaznik` z `build.sh`) – do pisania
  wtyczek nie trzeba kodu programu; SDK nie zawiera kopii skrzynek programu. W programie zostają skórki
  i emotki przykładowe (`docs/przyklady/`, wbudowane) i `crates/hejka-net-demo` jako moduł testów hosta.
  Test `hejka-theme` `sdk_plugin_examples_install_and_load` i scenariusze zrzutów wtyczek czytają przykłady
  z SDK (`../Hejka-IM-SDK` albo `HEJKA_SDK`); bez SDK obok test wtyczek wypisuje ostrzeżenie i nic nie sprawdza.
  Synchronizacja (2026-12-17): `tools/sync-sdk.py` kopiuje do SDK `tools/pack-addon.py` i „Przekaźnika”
  (`crates/hejka-net-demo/src/lib.rs` → `examples/przekaznik/src/lib.rs`), wpisuje wersję programu i API wtyczek
  (README SDK, `Cargo.toml` Przekaźnika) i odświeża `docs/sdk.html`; `--check` w `tools/gate.sh` (bez SDK – ostrzeżenie).
- ◐ Wykonawca WASM w rdzeniu – wtyczki protokołowe (inne sieci), `crates/hejka-wasm` na `wasmi` (decyzja
  2026-12-08). Opis ABI, zdarzeń i akcji – SDK, `docs/WTYCZKI.md` § „Wtyczki protokołowe (WASM)”.
  - ✅ **Host WASM:** moduł `.wasm` z paczki `.hjk` (`plugin.module`, tylko binarny, do 8 MiB) w piaskownicy `wasmi`:
    pamięć do 64 MiB, paliwo na każde zdarzenie (5 mld, ok. 1,5 s; zawieszenie = przerwanie i stan „błąd”
    w menedżerze), do 16 384 akcji i 2 MiB na wiadomość; jedyny import – `hejka.send`. Tryb awaryjny i wyłączenie wtyczki rozłączają jej
    konta. Linux sprawdzony; Windows i Android – ten sam kod (czysty Rust), ☐ sprawdzenie na urządzeniu.
  - ✅ **Kontrolowana sieć (TCP/TLS):** uprawnienie `network` razem z listą `protocol.network` (host dokładny albo
    `*.domena`, port, `plain` dla połączeń bez TLS) w `addon.json`, pokazywaną w instalatorze i menedżerze;
    gniazda otwiera rdzeń (`hejka-xmpp::stream`: proxy z ustawień, weryfikacja certyfikatów, limit 30 s), do 4
    gniazd i 16 liczników czasu na konto. Serwer wpisany w koncie – tylko z TLS albo na tym komputerze.
    Odebrane uprawnienie = brak sieci.
  - ◐ **API wtyczek protokołowych:**
    - ✅ rodzaj sieci (`protocol`: nazwa, domena kont, etykieta i zasady loginu) – wybór „Sieć” w oknie „Nowe
      konto” i w Ustawienia → Konta, pola: login, hasło, serwer i port (puste – domyślne sieci), łączenie przy
      starcie; konto zapisane jak konto Jabber (`login@domena`, `protocol`), hasło w magazynie haseł;
    - ✅ cykl połączenia (`connect`, `disconnect`, `set-status` z opisem; stan połączenia, ponawianie i zły
      login/hasło – w pasku stanu, zasobniku i komunikatach jak dla XMPP);
    - ✅ lista kontaktów z grupami i stany kontaktów z sieci; dwukierunkowe wiadomości i stan pisania (okno
      rozmowy, archiwum, powiadomienia działają bez zmian);
    - ✅ ikony stanów sieci (`protocol.icons`, PNG/SVG sprawdzane przez rdzeń) i strony sieci (`protocol.links`:
      rejestracja, przypomnienie hasła, konto – adres tylko z opisu wtyczki);
    - ✅ **API 2 wtyczek protokołowych** (2026-12-09; opis – `docs/WTYCZKI.md`): host obsługuje moduły API 1 i 2
      (wiadomości w wersji z opisu; API 1 bez zmian – zmiany listy z okien kończą się komunikatem „ta funkcja nie
      jest jeszcze dostępna”). Program → wtyczka: zmiany listy z okien (`contact-add`, `-update`, `-remove`,
      `-block`), `auth-reply`, `auth-request`, `blocklist-get`, `avatar-get`, `set-status` z `invisible`,
      `command` i `settings` (polecenia i ustawienia wtyczki protokołowej – do sesji jej kont, `Command::Plugin`),
      odpowiedzi `storage` i `http-response`. Wtyczka → program: `roster-update`, `roster-remove`,
      `auth-request`, `auth-revoked`, `blocklist`, `message` z `time` (zaległa) albo `sent` (z innego programu
      na tym koncie), `avatar-hint` i `avatar` (obrazek sprawdzany, skrót liczy program), `notify` (najwyżej
      1/s), `storage-get`/`-set` i `http-get` (uprawnienia `notify`, `storage`, `http`; te same limity co dla
      wtyczek JS). Stan „Niewidoczny” (`Availability::Invisible`, `protocol.invisible`) – tylko w menu konta
      sieci, która go ma; konto Jabber go odrzuca. Przykład i test hosta – wtyczka „Przekaźnik”
      (`crates/hejka-net-demo`, testy `hejka-wasm` `session/tests.rs`). Uzupełnienia dla GG (2026-12-09, decyzje
      użytkownika): **katalog sieci** (`protocol.directory`; okno „Wyszukiwanie kontaktów” bez zmian – sesja wtyczki
      podaje jedną usługę pod domeną sieci, formularz rdzenia, zdarzenie `directory-search` i akcja
      `directory-result`, `hejka-wasm` `session/directory.rs`); **wersje awatarów** (`avatar-hint`/`avatar`
      z `version` – klucz pamięci awatarów z adresu i wersji, obrazek pobierany tylko po zmianie, bez danych
      wtyczki); **zwykłe HTTP z hostów `plain`** (`plugin.http` `{"host", "plain": true}` – tylko wtyczki
      protokołowe, port 80, instalator pokazuje dopisek; decyzja: HTTPS, zapasowo HTTP – serwer awatarów GG
      w oficjalnych klientach działał po HTTP).
- ☐ Twardsza izolacja IPC: CSP bez `ipc:` (most `postMessage`, niedostępny w Workerze) – wymaga przerobienia komend
  przyjmujących surowe bajty (paczki, import kontaktów).
- ✅ Android: izolacja Workera w Chromium WebView sprawdzona na telefonie (2026-12-08; wynik – `docs/ANALIZA.md`
  „Sprawdzenie izolacji (Android…)”); na komputerze (WebKitGTK) – wcześniej.
- ✅ Menedżer wtyczek (2026-12-09): opis wtyczki w polach jak w instalatorze – Stan, Autor, Licencja,
  Identyfikator, Rodzaj (skrypt JS / wtyczka sieci WASM), API; opis pozostałych dodatków – Wersja, Autor,
  Licencja, Identyfikator (wcześniej jeden sklejony wiersz; przegląd 2026-12-07).
- ✖ Okno mini-statusu (`frmMiniStatus`, wzór wołał w nim usługi wtyczek) i usługi wzoru dające wtyczce własne okna (formularze,
  HTML) – UI wtyczek jest deklaratywne.
- ✅ Rozbudowa SDK wtyczek (**API 2**, 2026-12-09; wzór: SDK AQQ w `../AQQ-RS/sdk/PluginAPI/PluginAPI.pas`
  i `../AQQ-RS/docs/ANALIZA-AQQ.md`, z zachowaniem piaskownicy, deklaratywnego UI i działania na Androidzie).
  Program obsługuje API 1 i 2; nowe uprawnienia (`contacts.write`, `rooms.read`, `tabs.read`, `tabs.write`,
  `sound`, `http`) – tylko z `"api": 2`; wtyczki WASM – API 1. Opis – `docs/WTYCZKI.md`, ustalenia –
  `docs/ANALIZA.md` „API 2”, przykład `docs/przyklady/statystyki/`, test okna `wtyczki-api2`:
  - ✅ **Lista kontaktów i wizytówki:** akcje `contacts-list`, `contact-get`, `contact-vcard` (`contacts.read`; wizytówka
    – czekanie na serwer do 15 s) oraz `contact-add`, `contact-remove`, `contact-block` (`contacts.write`); zdarzenia
    `contact-added`, `contact-removed`, `contact-selected`.
  - ✅ **Wiadomości, pisanie i pokoje MUC:** ✅ zdarzenia `room-message-in`, `room-message-out`, `room-presence`
    (`rooms.read`) i `typing` (`messages.read`); `chat-opened` – pokrywa je `tab-opened`. ✅ Filtry wiadomości
    (2026-12-09; uprawnienie `messages.filter`, wzór `PreSendMsg`, `AddLine`): `hejka.filter("send" | "display")`
    – zmiana treści przed wysłaniem (także zatrzymanie) i przed wyświetleniem (archiwum – oryginał); rdzeń czeka
    na każdą wtyczkę do 0,5 s, trzy spóźnienia z rzędu wyłączają jej filtry. Przykład `docs/przyklady/skroty/`,
    test okna `wtyczki-filtr`.
  - ✅ **Karty i okno rozmowy:** zdarzenia `tab-opened`, `tab-closed`, `tab-activated`, akcja `tabs-list`
    (`tabs.read`), akcje `tab-open` (w tle), `tab-focus`, `tab-close` (`tabs.write`). `LoadLastConv` – ✖ (historię
    karty wczytuje program).
  - ✅ **Wielo-kontowość i stany kierowane:** `set-status` z `account` (jak menu konta) i `to` (stan kierowany,
    `hejka-xmpp` `Command::DirectedPresence`, tylko konta Jabber); zdarzenie `account-disconnected` (`status.read`).
  - ✅ **Rozszerzenia XMPP/IQ** (wzór `SendXML`, `Interpret/XML`, `SetAgent`) – zrobione w API 3 (niżej, punkt
    8); warstwa innych sieci – wtyczki protokołowe (wyżej) i API 3 wtyczek protokołowych (etap 9).
  - ✅ **Rozszerzenia deklaratywnego UI i pomocników:** `command-update` (napis, ukrycie własnych poleceń),
    `contact-tooltip` (wiersz tekstu w podpowiedzi kontaktu), `play-sound` (dźwięki zdarzeń programu, uprawnienie
    `sound`), `start.app` (nazwa, wersja, język, system, API), `http-get` (uprawnienie `http`, tylko `https`
    do hostów z `plugin.http`, bez przekierowań, do 256 KiB). ✅ `http-post` (wzór `URLPost`; 2026-12-09, decyzja
    użytkownika: pod tym samym uprawnieniem `http`, opis uprawnienia – „Pobieranie i wysyłanie danych”): treść
    tekstem do 12 KiB (WASM – 64 KiB), typ treści sprawdzany, zasady jak `http-get`; także w wtyczkach WASM.
  - ✖ Funkcje SDK AQQ zależne od WinAPI/VCL (przezroczystość i chowanie okien za krawędź, manipulacja paskiem tytułu
    i zasobnikiem, diody LED klawiatury) – nieprzenośne na Linux/Android i poza piaskownicą.

### Błędy znalezione przy dodatku Discord 1.17 (2026-12-18) ◐

Sprawdzenie dodatku Discord 1.17.0/1.17.1 na emulatorze z programem 0.9.8 (szczegóły –
`../Hejka-Discord/docs/PLAN.md`, „Poprawki 1.17.1”).
- ✅ Nagłówek okien wtyczki (`plugin-view`, zadania) pokazywał adres konta z `\40` zamiast „@” – `Hejka.accountShort`
  (65d974c).
- ✅ Aktualizacja dodatku z pliku przy działającej wtyczce sieci nie uruchamiała jej od nowa (Android, 0.9.8) – od
  0.9.10 konta tej sieci łączą się od nowa na nowym module (`net::reconnect_protocol`, 714da89); sprawdzone
  2026-12-22 w oknie na Linuksie: GG 3.23.0 → 3.26.0 na serwerze testowym.
- ✅ Najwyżej 4 widoki wtyczki naraz (`MAX_VIEWS`): piąty się nie otwierał bez komunikatu – od 0.9.20 zamyka się
  najstarszy widok, a wtyczka dostaje `view-closed` (B6 w „Widokach dodatków 2”, 1b69cd0).
- ☐ Dziennik wtyczki na Androidzie tylko w logcat (`RustStdoutStderr`) – brak podglądu w programie utrudnia
  szukanie cichych błędów (np. „Zapisane wiadomości” Discorda).

### Widoki dodatków 2 – okno ustawień serwera, własne okna, szkielety układu i skórki okien wtyczek ◐ (zlecenie użytkownika 2026-12-21; A–D i E1–E8 ✅ w 0.9.20, zostało E9)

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
  `mobileLayout()` okna przez `Hejka.m.whenActive`, wzór `addons.js`).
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
  „Dodatki” może mieć przycisk „Otwórz…” do widoku (zamiast samych pól ustawień).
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
- ☐ **E9 – własny układ nagłówka okna** (wpis na polecenie użytkownika 2026-12-21, na później; żadna obecna skórka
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

### Sieć w całości w dodatku – usunięcie pozostałości GG z programu ✅ (zlecenie użytkownika 2026-12-21, od 0.9.22 z dodatkiem GG 3.26.0)

Cel: program nie ma kodu ani wyglądu „pod GG” – wszystko, co dotyczy sieci GG, jest w dodatku (`../Hejka-GG`),
a program daje tylko ogólne API, z którego może skorzystać każda sieć. Przegląd z 2026-12-21: protokół, logika
losowania, Dysk GG, zaproszenia, katalog, awatary, Premium – już w dodatku; ogólne i ustawiane przez wtyczkę są też
limit obrazków (`shrink` z `max` sieci), odnośniki `gg:` (`protocol.uri`), rozmowy (`calls`), formatowanie,
podpowiedzi, wizytówka, polecenia. Przykłady w komentarzach i danych testów (`12345@gg`, „Numer GG”) to nie
pozostałości – zostają.

**Pozostałości w programie (do usunięcia):**

- ✅ **G1 – okno losowania GG.** (2026-12-21: dodatek GG 3.23.0 – losowanie, sesje
  i prywatność na widokach z kontraktem okien, krótkie pytania zostają w `dialog`; program przed 0.9.20 dostaje okna
  dialogowe. Scenariusz `gg` w `tools/screenshots.sh` dostosowany do części telefonu – 79a8b9d, 9d4551a.
  2026-12-22, od 0.9.22: `busy: "draw"` program pokazuje jak `wait`, animacja sylwetek jest tylko w dodatku.) Animacja „losowanie” (`busy: "draw"` w `dialog`, CSS `.busy-reel` w `services.css`)
  powstała tylko dla GG; w widoku wygląda tak samo, a kafelki biorą kształt awatarów skórki ze zmiennej programu
  `--hk-avatar-radius` (✅ 2026-12-21, API okien wtyczek). Potrzebne (dopisane do „Widoków dodatków 2”):
  - **A13** – pola widoku `range` (dwa suwaki, wartość „od,do”, ta sama walidacja `range_value` co w `dialog`)
    i `options` ze `style: "symbols"` (duże przyciski z symbolem, do 6);
  - **A14** – blok `person` (karta osoby z `dialog`: obrazek albo sylwetka programu, nazwa, do 12 par
    „etykieta – wartość”; może mieć `part`/`hook` z części E);
  - **B4** – `busy` w widoku: z puli programu (`wait` – koło) albo hook wtyczki z własną animacją (E4/E5);
  - **E5** rozszerzone – w CSS wtyczki dozwolone `@keyframes`, `animation`, `transition` (walidacja jak arkuszy
    skórek, `url()` tylko do plików paczki; czas animacji do 10 s, bez nieskończonych animacji poza `busy`).
  Dodatek GG przenosi okno losowania na widok (własne okno B2, kryteria A13, karta A14, animacja sylwetek
  w `ui/default.css` i hooku `gg.roulette-draw`). Po wydaniu, od którego dodatek wymaga takiego programu:
  `busy: "draw"` w `dialog` – rdzeń przyjmuje i pokazuje jak `wait` (zgodność ze starszym dodatkiem), CSS sylwetek
  usunięty z programu. `card`, `symbols`, `range` i `keep` w `dialog` zostają jako ogólne.
- ✅ **G2 – nagrania głosowe** (2026-12-22, od 0.9.22): sekcja `voice` na najwyższym poziomie `addon.json` zamiast
  `protocol.voice` (starszy program ją pomija). Bez niej nagranie idzie bez zmian, do Jabbera – zwykły MP4 jak dotąd.
  Dodatek GG: `mp4-flat`, `ogg-opus`, `webm-opus`. **Starszy dodatek GG z programem 0.9.22 wysyła nagranie bez przeróbki
  – trzeba go zaktualizować.** Testy `protocol_voice_and_impexp`, `voice_format_by_content`. Założenia: każde nagranie z okna rozmowy wysłane do sieci wtyczki jest przerabiane na płaski
  MP4 (`app/src/files.rs` `flatten_recording`, `hejka_core::mp4_flat`) – bo tylko taki plik odtwarza klient GG.
  Zmiana: manifest sieci podaje `protocol.voice` – `formats` (kolejność preferencji, z listy stałej programu:
  `mp4-flat`, `mp4`, `ogg-opus`, `webm-opus`), `max_seconds`, `max_bytes`. Program nagrywa w formacie, który ma
  system, i przerabia na pierwszy z listy, który umie (`mp4_flat` zostaje jako ogólny konwerter); brak pola –
  plik bez zmian (jak XMPP). Nagranie dłuższe niż `max_seconds` – przycisk nagrywania kończy je sam. Dodatek GG
  podaje `["mp4-flat"]`. Test: każdy format i brak pola, zbyt długie nagranie.
- ✅ **G3 – testy GG w narzędziach programu** (2026-12-22: `tools/screenshots.sh --addon <katalog>`, opis w
  `tests/hejka.json` dodatku, czyta go `tools/addon-test.py`)**.** Było: `tools/build-gg.sh`, scenariusz `gg` w `tools/screenshots.sh`
  i `hejka-gg-testserver` uruchamiany przez program testów → ogólny **zestaw testowy dodatku**: w repozytorium dodatku
  `tests/hejka.json` (polecenie budowy paczki, serwer testowy do uruchomienia i jego port, mapa hostów dla
  `HEJKA_TEST_PLUGIN_HTTP` – nazwa zmiennej już ogólna, scenariusz zrzutów jako lista kroków z gotowych działań
  `tools/xtest.py`). `tools/screenshots.sh --addon ../Hejka-GG` czyta go dla dowolnego dodatku (GG, IRC, Discord,
  EmLan); `build-gg.sh` i opis scenariusza przechodzą do `../Hejka-GG`. Nic z GG nie zostaje w `tools/`.

**Czego jeszcze brakuje dodatkowi do pełnej sieci GG (API dla każdej sieci):**

- ✅ **G4 – wiersze informacji w oknie pokoju** (2026-12-22, od 0.9.21): akcja `room-notice` (`room`,
  `text` do 300 znaków, `kind`: `info`, `join`, `leave`, `error`, opcjonalnie `id` uczestnika – wtedy program nie
  dopisuje drugiego wiersza „wchodzi/wychodzi”). Dodatek GG 3.25.0: „X dodaje do konferencji: Y”, „X usuwa
  z konferencji: Y”, odmowa zaproszenia i usunięcia. Testy `api3_room_notice_and_message_kind`, `conference_notices`.
- ✅ **G5 – wiadomości konferencji jak rozmowy 1:1:** (2026-12-22: dodatek 3.24.0 na obecnym API –
  identyfikatory, usunięcie w obie strony, przeczytanie w innym programie; ✖ poprawki i znacznik przeczytania
  przez uczestników – protokół GG 11 w `libgadu-rs` nie ma takich pakietów) identyfikatory sieci w `room-message` z przeczytaniem do
  wiadomości, usunięciem i poprawką (jak `chat-read`, `message-deleted`, `correct-message` w rozmowie) – GG
  0xb5/0xb6; sprawdzić, co już dały reakcje w kanałach (0.9.15), i uzupełnić resztę.
- ✅ **G6 – wizytówka sieci** (2026-12-22, od 0.9.21): akcja `vcard` przyjmuje obok `card` pola `extra`
  (do 16: `id`, `label`, `value`, `editable`; zmienialne wracają w `vcard-set` jako `extra`) i `gallery` (do 16
  zdjęć `url`, `label`, `headers`; pobiera je program z hostów `plugin.http`, do 4 MiB każde) – zakładka „Zdjęcia”
  i powiększenie w oknie „Wizytówka”. Dodatek GG 3.25.0: „O mnie” (własne do zmiany), wiek, płeć, wykształcenie (tylko
  odczyt) i galeria profilu. Testy `api3_vcard_extra_and_gallery`, `services_vcard_gallery`.
- ✅ **G7 – nietypowe wiadomości** (2026-12-22, od 0.9.21): `message` z `kind` (`sms`, `system`) i
  `reply: false` – oznaczenie przy wiadomości, pole pisania wyłączone. Dodatek GG 3.25.0: SMS z telefonu jako rozmowa
  `sms-<numer>` pod nazwą „SMS +<numer>” (pole `nick` – nazwa rozmówcy spoza listy, zgoda użytkownika 2026-12-22);
  `system` w GG nieużywane. Testy `message_without_reply`, `sms_as_a_conversation`.
- ✅ **G8 – limit odpowiedzi `http-request` z manifestu** (2026-12-22, od 0.9.21): `"http":
  {"max_response": N}` na najwyższym poziomie `addon.json` (obok `plugin`, więc starszy program je pomija), wtyczka
  dostaje go w `start` jako `host.http_max`. Odstępstwo: najwyżej 16 MiB zamiast 64, bo odpowiedź idzie do modułu
  w całości (base64 w JSON) i musi się zmieścić w jego pamięci; większe pliki zapisuje `save`. Dwa pobrania ponad
  1 MiB naraz. Testy `api3_http_max_response`, `http_limits_scale`, `services_whole_archive`.
- ✅ **G9 – import i eksport listy kontaktów w formacie sieci** (2026-12-22, od 0.9.22): sekcja `impexp` w `addon.json`
  (`import`, `export` – polecenia dodatku miejsca `settings`), w oknie „Import / Eksport kontaktów” dodatkowe pozycje po
  wyborze konta sieci. Plik wybiera i zapisuje dodatek akcjami `open-file` i `save-file` – nowych zdarzeń nie trzeba było.
  Pierwotne założenie: polecenie z manifestu w „Import/eksport” (`contacts-import`
  z treścią pliku wybranego przez użytkownika, do 4 MiB; `contacts-export` – wtyczka zwraca treść i nazwę pliku,
  program zapisuje atomowo). Lista GG klienta (`.txt`/`.xml`) bez kodu GG w programie.
- ✅ **G10 – okna dodatku** jako widoki z szablonami i skórkami („Widoki dodatków 2” A–E) zamiast ciągów okien
  `dialog`: ✅ losowanie, aktywne sesje, prywatność (dodatek 3.23.0, `Hejka-GG/src/views.rs`), konto z ustawieniami
  i Premium, archiwum z serwera (3.26.0). ✖ Dysk GG jako okno – pliki są w „Transferach plików”, a sieć nie podaje zajętego miejsca.

**Kolejność:** G3 (same narzędzia, bez API) → A13/A14/B4/E5 i G1 → G2 → G4, G5 → G6–G9 → G10 razem z dalszymi
punktami „Widoków dodatków 2”. Każda zmiana API – dokładny opis i zgoda użytkownika przed wdrożeniem; nowe pola
manifestu tylko w sekcjach najwyższego poziomu albo za `host.version` (zgodność ze starszym programem, test
z poprzednim wydaniem). Usunięcie kodu z programu (G1, G2) dopiero, gdy wydany dodatek GG wymaga programu z nowym
API.

### Podgląd kolorystyki skórki na żywo (od 0.9.9) ✅

Prośba użytkownika (2026-12-19): suwaki „Kolorystyka stylizacji okien” w „Dostosuj wygląd” zmieniały wygląd
dopiero po Zastosuj. Teraz okna przeliczają skórkę od razu (`skin_colors_preview` – kolorystyka chwilowa
w rdzeniu, bez zapisu ustawień); OK/Zastosuj zapisuje, Anuluj i zamknięcie okna wracają do zapisanej.
Zrzut `wyglad` 91 (sprawdza, że przed OK plik ustawień jest bez zmian).

### Forma doręczenia plików wtyczki (od 0.9.10) ✅

Zgłoszenie użytkownika (2026-12-19): wtyczka „Gofile” (repozytorium `Hejka-IM-Gofile`) nie instalowała się
na 0.9.9 („unknown field `upload`”) – jej API było opisane tylko w gałęzi SDK, program go nie miał.
- ✅ Opis wtyczki: pole `plugin.upload` (`label` do 32 znaków, `description` do 120) razem z uprawnieniem
  `files.upload` (API 3, tylko wtyczki JS, wymaga listy `http`); instalator pokazuje uprawnienie i hosty.
- ✅ Okno „Forma doręczenia”: przyciski form włączonych wtyczek za formami programu (na telefonie – wiersze
  listy); przy formie wtyczki okno otwiera się dla każdego pliku (nie tylko obrazków) i dla każdego konta, także
  bez serwera plików i w sieciach bez plików (limit programu 100 MiB).
- ✅ Przebieg: zdarzenie `file-upload` tylko dla tej wtyczki → `file-upload-send` (program wysyła plik
  `multipart/form-data` – `hejka_xmpp::http::upload_form`, porcjami, z postępem i przerwaniem, tylko `https` na
  host z `plugin.http`, bez przekierowań; wtyczka nie widzi treści pliku, dostaje odpowiedź z każdym kodem) →
  `file-upload-done` (wiadomość „tekst” + odnośnik albo „nazwa, rozmiar: odnośnik”; wiersz w rozmowie
  i archiwum, w pokoju z kopii serwera) albo `file-upload-error` („wtyczka: powód” i „Ponów”). Każdy krok
  wtyczki do 60 s, inaczej „wtyczka nie odpowiedziała na czas”; najwyżej 16 wysyłek naraz; „Usuń” w oknie
  transferów przerywa i wysyła `file-upload-cancel`; „Ponów” – tą samą formą.
- ✅ Testy: `api3_upload_form` (opis), `upload_form_sends_multipart_and_returns_any_status` (klient HTTP),
  `file_upload_actions_are_checked` (granica akcji), `plugin_upload_message_and_retry`; test okna
  `wtyczki-pliki` (wtyczka „Gofile”, serwer testowy zamiast gofile.io przez `HEJKA_TEST_PLUGIN_HTTP`).
  `tools/screenshots.sh` przyjmuje osobny katalog wyników (`HEJKA_SCREENSHOTS_OUT`) dla równoległych przebiegów.
- ✅ Wtyczka „Gofile” 1.1.0 (2026-12-22, wymaga 0.9.20): okno „Pliki na Gofile” (`master-detail`) z wysłanymi
  plikami i odnośnikami, w danych wtyczki.

### Wpisy „Powiadomień” do rozmowy w programie, działania strony wtyczki (od 0.9.9) ✅

Prośba użytkownika (2026-12-18): wzmianka Discorda w „Powiadomieniach” otwierała aplikację Discord zamiast
wiadomości w Hejce; sekcje „Konto Discord” na stronę wtyczki jak „Konto GG”.
- ✅ `news-item` wtyczki sieci (WASM) przyjmuje `room` – konferencję tej sieci; sesja zamienia go na cel
  (konto sesji, adres `<pokój>@rooms.<domena>`; `target` od samej wtyczki – precz), rdzeń trzyma go we wpisie
  (`events::NewsTarget`, cel z usuniętego konta znika przy odczycie). Klik: rozmowa w programie jak z listy
  ostatnich (`recent_open` – pokój otwarty na wierzch, inaczej wejście, czyli `room-join` do wtyczki); konto
  rozłączone – komunikat, bez strony sieci. Wpisy bez celu – adres w przeglądarce jak dotąd.
- ✅ Polecenia `place: "settings"` (strona wtyczki w „Dodatkach”) poza limitem 32 poleceń menu API 3 –
  własny limit 16 (`MAX_SETTINGS_COMMANDS`).
- ✅ Poprawka (2026-12-19, zgłoszenie: działania Discorda 1.18 na stronie wtyczki nie reagowały na telefonie):
  sesja konta sieci wczytuje moduł wtyczki przy łączeniu, a instalacja nowej wersji go nie podmieniała – stary
  moduł (1.17) pomijał nieznane polecenia. Teraz instalacja wtyczki łączy jej połączone konta od nowa
  (`net::reconnect_protocol`). Układ telefonu: błąd działania (np. „Konto sieci … nie jest połączone”) jako
  snackbar – pasek komunikatów okna był poza poziomem strony dodatku i nic nie było widać.

### Rozbudowa SDK wtyczek – API 3: braki względem SDK AQQ 3.0 ✅ (punkty 1–8, 10–11; 9 ✖)

Przegląd wszystkich 277 usług SDK wzoru (2026-12-10) – zestawienie i powody ✖ w `docs/ANALIZA.md` „SDK wzoru
a API Hejki – zestawienie braków”. Ta sama zasada co przy API 2: **wersja 3** w `addon.json` wspólna z API 3
wtyczek protokołowych (etap 9), host obsługuje 1–3, nowe uprawnienia tylko z `"api": 3`; każda akcja i zdarzenie –
granica danych w `app/src/plugins.rs` i test; opis w `docs/WTYCZKI.md`, witryna `docs/sdk.html`, przykład
w `docs/przyklady/`. Kolejność (każdy punkt – osobny commit):

1. ✅ **Konta i lista** (2026-12-10; wzór `GetUserUID`, `GetNetworkState`, `GetAccountInfo`, `DefaultNick`,
   `Contacts/Update`, `ListReady`, `Have/Ban`, `Attention`): wersja API 3 w programie (`addon.json` 1–3,
   protokół wiadomości Workera – 3); akcja `accounts-list` (numer, adres, sieć, połączenie, stan, opis,
   pseudonim, gotowość listy; `status.read`), zdarzenia `contact-updated` (nazwa, grupy) i `contacts-ready`
   (lista konta wczytana), pole `blocked` w kontakcie (`contacts.read`); zdarzenie `attention` i akcja
   `attention-send` (XEP-0224, `messages.read` / `messages.send`; tylko konta Jabber). Przykład
   `docs/przyklady/konta/`, test okna `wtyczki-api3`.
2. ✅ **Okno rozmowy** (2026-12-10; wzór `AddLineInfo`, `System/Error`, `TabCaption`, `TabImage`,
   `MainStatus/SetPanelText`, `CloseTabMessage`): akcja `chat-info` – wiersz informacji w otwartej karcie
   (komunikat programu z nazwą wtyczki, tekst, bez archiwum; nowe uprawnienie `chat.info`), `tab-badge` – do 8
   znaków albo ikona przy karcie (`tabs.write`; ikony z nowego pola `plugin.icons` – do 32 plików SVG/PNG
   sprawdzanych jak `protocol.icons`, wspólne z ikonami poleceń z punktu 3), `draft` w `tab-closed` (niewysłany
   tekst oglądanej karty zamkniętej w oknie, tylko z `messages.read`). Przykład `docs/przyklady/niewyslane/`,
   test okna `wtyczki-api3`.
3. ✅ **Wygląd poleceń i listy** (2026-12-10; wzór `Icons/*`, `CreatePopUpMenu`, `System/Popup`, `MultiPopup`,
   `OnMsgContent/*`, `BuddyFill`, `SetHTMLStatus`): `icon` w `commands` (nazwa z `plugin.icons`), `group` –
   podmenu z poleceniami wtyczki o tym samym napisie (na pasku okna rozmów – przycisk z menu), miejsca
   `contacts` (kilka kontaktów zaznaczonych Ctrl+klikiem na liście, na telefonie przytrzymaniem – tryb
   zaznaczania z paskiem, 2026-12-12 – nowe w programie, do 100; w menu jednego
   kontaktu – lista z nim) i `text` (menu pola pisania i menu wiadomości – zaznaczony tekst albo całe pole /
   treść, do 4000 znaków); akcja `contact-badge` – znaczek przy kontakcie (ikona z paczki albo do 2 znaków, bez
   HTML; `contacts.read`, do 1000 na wtyczkę). Limit poleceń (decyzja): API 3 – 32 (podmenu mieszczą więcej
   bez zalewania menu), API 1–2 – nadal 16. Przykład `docs/przyklady/gwiazdki/`, test okna `wtyczki-polecenia`.
4. ✅ **Otwieranie okien i stron** (2026-12-10; wzór `RunAction`, `AddForm`, `OpenURL`): akcja `open` ze stałą
   listą – `settings` (strona wtyczki w „Dodatkach”), `archive`, `vcard`, `add-contact` (okno z wypełnionym
   adresem, zatwierdza użytkownik), `chat` (rozmowa na wierzchu – z uprawnieniem `tabs.write`, jak `tab-open`;
   pozostałe bez uprawnienia – dane z okien do wtyczki nie wracają) i `open-url` (`https://`, tylko w ciągu 5 s
   po kliknięciu polecenia wtyczki, raz na kliknięcie; na Androidzie – przeglądarka systemu). Przykład
   `docs/przyklady/otwieranie/`, test okna `wtyczki-otwieranie` (przeglądarka podmieniona na zapis adresu).
5. ✅ **Własne odnośniki w treści** (2026-12-10; wzór `RegExp`): `links` w opisie – wzorzec → adres `https://`
   z hostów `plugin.http` (np. „#1234” → system zgłoszeń), do 16 wzorców po 200 znaków, pokazywane w instalatorze
   i menedżerze; okno rozmowy robi z nich odnośniki jak z adresów. Decyzja (zamiast „składni bez wstecznych
   odwołań”): wzorzec to tekst dosłowny z polami `{liczba}` i `{slowo}` (1–3 różne, rozdzielone tekstem) –
   program składa z niego wyrażenie z ograniczonymi powtórzeniami dopasowywane do jednego słowa, więc czas
   dopasowania jest zawsze krótki bez nowej zależności (silnik wyrażeń o liniowym czasie – nowy crate) i bez
   ryzyka wyrażeń o wykładniczym czasie w WebView; wystarcza na numery zgłoszeń, hasła wiki, skróty projektów.
   Przykład `docs/przyklady/zgloszenia/`, test okna `wtyczki-odnosniki`.
6. ✅ **Stany i automatyka** (wzór `Automation/AutoAway/*`, `Window/SetStatus`, `PreSetNote/Note`): zdarzenie
   `auto-away` (`status.read`; włączenie i koniec automatycznego oddalenia), filtr `hejka.filter("status")` – opis
   przed ustawieniem (`status.write`; zasady i limity filtrów wiadomości). Słuchany utwór z wtyczki (wzór
   `CurrentSong`; decyzja użytkownika 2026-12-10 – źródłem utworu jest wtyczka, np. odtwarzacz przez MPRIS,
   napisana osobno): uprawnienie `tune`, akcja `now-playing` (`artist`, `title`, `source`, `length`, `uri` – tekst
   przycięty, `uri` tylko `http(s)`; `null` – koniec słuchania) publikuje XEP-0118 (`http://jabber.org/protocol/tune`,
   PEP) na kontach Jabber z włączonym ustawieniem „Pokazuj słuchany utwór” (domyślnie wyłączone), najwyżej raz na
   10 s – częstsze zmiany zastępują oczekującą; wyłączenie wtyczki albo ustawienia wysyła pusty utwór.
   Zrobione (decyzje): `auto-away` z `active` i stanem (nadanym albo przywróconym); filtr `status` tylko dla opisu
   ustawianego przez użytkownika (menu stanów, „Zmień opis”, menu konta, zasobnik) – `set-status` wtyczek
   i automatyczne oddalenie go omijają (wtyczka nie filtruje sama siebie, oddalenie nie czeka na wtyczki);
   zatrzymać zmiany stanu filtr nie może, pusty opis wolno; zapamiętane opisy dostają opis po filtrach.
   Ustawienie `statuses.publish_tune` – Ustawienia → Bezpieczeństwo („Pokazuj kontaktom słuchany utwór”);
   `now-playing` zwraca, czy utwór trafi do kontaktów; utwór tylko na kontach Jabber (wtyczki protokołowe go nie
   mają). Przykład `docs/przyklady/utwor/`, test okna `wtyczki-stany`.
7. ✅ **Źródła powiadomień wtyczek** (wzór `NewsSource/*`, `NotificationClosed`; po etapie 11 C): uprawnienie
   `news`, akcje `news-source` (nazwa, ikona z paczki), `news-item` (tytuł, tekst, czas, adres `https://`; do 200
   wpisów na źródło), zdarzenie `news-fetch` (użytkownik odświeża) – wpisy w widoku „Powiadomienia” i jego
   liczniku, wyłączenie źródła w menedżerze. Tą drogą mogą przyjść RSS/IMAP z etapu 10 jako wtyczki.
   Zrobione (decyzje): wpisy w tym samym `events.json` co zdarzenia kont (rodzaj `news`, bez konta) z osobnymi
   limitami (200 na źródło, 1000 razem), więc wtyczka nie wypchnie zdarzeń kont; ten sam wpis (źródło, tytuł,
   adres) się nie dubluje i nie wraca jako nieprzeczytany; odświeżanie – „Odśwież wpisy wtyczek” w menu widoku;
   wyłączone źródła w `plugins.json` (`news_off`), wyłączenie usuwa wpisy; usunięcie wtyczki – też; rodzaj
   „Wpisy wtyczek” w Ustawienia → Powiadomienia; ikona źródła z `plugin.icons`. `NotificationClosed` – ✖ (wpis
   nie ma dymka do zamknięcia). Przykład `docs/przyklady/nowosci/`, test okna `wtyczki-nowosci`.
8. ✅ **Rozszerzenia XMPP** (wzór `SendXML`, `Interpret/XML`, `XMLDebug`, `XMLIDDebug`, `SetAgent`; zastępuje punkt
   „Rozszerzenia XMPP/IQ” z API 2): `xmpp.namespaces` w opisie (lista przestrzeni nazw pokazana w instalatorze;
   przestrzenie rdzenia – roster, SASL, bind, MUC admin, blokowanie, MAM, carbons… – zabronione), uprawnienie
   `xmpp`; akcje `xmpp-iq` (get/set do adresu, odpowiedź do 15 s, najwyżej 16 naraz) i `xmpp-message` (element
   rozszerzenia w wiadomości), zdarzenia `xmpp-iq` (zapytanie do nas w przestrzeni wtyczki – odpowiedź wtyczki
   do 5 s, inaczej `service-unavailable`) i `xmpp-extension` (element z przestrzeni wtyczki w wiadomości albo
   obecności); funkcje wtyczki w `disco#info` i skrócie caps. Strofy jako JSON (element, atrybuty, dzieci,
   tekst) budowane i sprawdzane w `hejka-xmpp` (do 16 KiB, głębokość, bez `id`/`from` od wtyczki); konsola XML
   pokazuje je jak inne. Test na `testserver`.
   Zrobione (decyzje): format elementu `{ name, ns, attrs, children }` (`hejka_xmpp::XmlElement`; do 16 poziomów,
   512 węzłów, 16 KiB); lista zabronionych przestrzeni w `hejka-core` (`xmpp_ns`, cała rodzina `jabber:`,
   `urn:ietf:params:xml:ns:`, MUC, PubSub, MAM, carbons, rozszerzenia wiadomości…), sprawdzana w opisie i ponownie
   w sesji; do 8 przestrzeni na wtyczkę; zapytanie do nas dostaje pierwsza wtyczka (według identyfikatora) z tą
   przestrzenią, odpowiedź – wartość zwrócona przez `hejka.on("xmpp-iq")` (bez osobnej akcji w kodzie wtyczki);
   `xmpp-extension` – do 4 elementów ze strofy, bez kopii z archiwum serwera i carbons; adresat `to` może być
   serwerem albo usługą. Przykład `docs/przyklady/pukanie/`, test okna `wtyczki-xmpp`, test sesji
   `plugin_extensions_iq_and_message_elements`.
9. ✖ Usługi bez odpowiednika (okna i HTML wtyczki, WinAPI/VCL, pliki i ścieżki, ustawienia programu, sterowanie
   innymi wtyczkami, pomocniki języka, SMS, Skype, YouTube, TTS Google, aktualizacje AQQ) – lista z powodami
   w `docs/ANALIZA.md`.
10. ✅ **Wiadomości między wtyczkami – jak we wzorze** (decyzja użytkownika 2026-12-10; wzór `SendHook`
   z `TPluginHook {HookName, wParam, lParam}` + `HookEvent`: dowolna nazwa, rozgłoszenie do wszystkich wtyczek
   zaczepionych na tę nazwę, bez odpowiedzi i bez osobnej zgody). Akcja `hook-send` (`name` – litery, cyfry,
   `.`, `_`, `-`, `/`, do 64 znaków; `data` – JSON do 16 KiB) i `hejka.hook(nazwa, (dane, od) => …)` (akcja
   `hook-register`); zdarzenie `hook` z `name`, `data` i `from` – identyfikatorem nadawcy wpisanym przez rdzeń
   (wtyczka nie podszyje się pod inną ani pod program: zdarzenia programu idą osobnymi nazwami). Bez nowego
   uprawnienia, jak we wzorze; nadawca nie dostaje własnej wiadomości; limity akcji jak dla innych (5/s) i do
   64 zaczepów na wtyczkę; wtyczki JS i protokołowe (WASM – zdarzenie i akcja o tych samych nazwach). Kolejność
   dostarczania – kolejność rejestracji, jak we wzorze; wtyczka zatrzymana – jej zaczepy znikają. Opis
   w `docs/WTYCZKI.md` z uwagą dla autorów, że dane trafiają do każdej wtyczki, która zaczepi się na nazwę.
   Zrobione dla wtyczek JS (decyzje): zdarzenie `hook` obsługuje `hejka.hook(nazwa, fn)`, nie `hejka.on`
   (wtyczka bez zaczepu nic nie dostaje); `hook-send` zwraca liczbę odbiorców; nazwy tylko ASCII. Wtyczki
   protokołowe (WASM) – w API 3 wtyczek protokołowych (etap 9, niżej), bo zmiana API 2 modułów WASM nie
   wchodzi w grę bez nowej wersji; 2026-12-10 ✅ – te same akcje i zdarzenie `hook` w sesji WASM (test sesji
   `api3_hooks`, scenariusz `siec-wtyczki`: „Przekaźnik” ↔ `zaczep-odpowiedz`); zaczep zgłasza się dla
   wtyczki, wiadomość trafia do każdej połączonej sesji jej kont. Przykłady `docs/przyklady/zaczep-pytanie/`, `zaczep-odpowiedz/`, test
   okna `wtyczki-zaczepy`.

## Etap 8b – XMPP: zgodność z AQQ 3.0 i współczesne rozszerzenia ◐

Przegląd 2026-12-08. Porównano kod `hejka-xmpp` z przestrzeniami nazw XML zapisanymi w `AQQ.exe` 3.0
(`target/analysis/aqq3/ns.txt`, `RAPORT-AQQ3.md` § 2.5) i ze współczesnymi klientami (zestawy zgodności XEP-0479,
Conversations, Gajim, Dino, Monal). Sama przestrzeń nazw w `AQQ.exe` nie dowodzi pełnej obsługi, więc przed
każdą pozycją z części A trzeba sprawdzić zachowanie AQQ w REA albo w `.lng` i opisać je w `docs/ANALIZA.md`.

Klasyczne XMPP z AQQ jest już pokryte (etapy 0–4 i 6): lista, autoryzacje, obecność, usługi (0030, 0115, 0004,
0128), pokoje (0045, 0249), wizytówka i awatary (0054, 0153, 0084), rejestracja i transporty (0077, 0100),
wyszukiwanie (0055), wersja, ostatnia aktywność, odpowiedź na ping (0092, 0012, 0199), stany pisania (0085),
odnośnik do pliku (0066). Ponad AQQ 3.0: HTTP File Upload (0363 – nie ma go w `AQQ.exe` 3.0), lista
zablokowanych (0191 zamiast list prywatności), TLS bezpośrednio (0368), weryfikacja certyfikatów i proxy.

### A. Braki względem AQQ 3.0 (zasada 1:1) ✅

- ✅ **Kopie wiadomości z innych zasobów (carbons, XEP-0280 + XEP-0297; 2026-12-08, na podstawie AQQ-RS):**
  włączenie po zalogowaniu (serwer bez tej usługi – bez komunikatu), kopie przyjmowane tylko od własnego JID bez
  zasobu (podszyta kopia odrzucana w całości – test). Kopia wysłanej wiadomości trafia do rozmowy i archiwum jako
  wysłana, bez otwierania okna rozmów; kopia odebranej – jak zwykła wiadomość. Stany pisania i prośby o uwagę
  z kopii są pomijane. Serwer testowy wysyła kopie (`enable`).
- ✅ **Opóźnione wiadomości w rozmowach (XEP-0203; 2026-12-08):** wiadomość doręczona z opóźnieniem (np. po
  powrocie do sieci) dostaje w rozmowie i archiwum czas wysłania z `delay`, także kopia z innego połączenia.
  Znacznik z przyszłości (ponad 5 min) albo sprzed roku jest pomijany – zostaje czas odbioru; czas wysłania nie
  bywa późniejszy niż odbiór.
- ✅ **Potwierdzenia doręczenia (XEP-0184; 2026-12-08):** wiadomość z okna rozmowy i od wtyczki ma identyfikator
  nadany przez aplikację i prośbę `<request/>` (jak wzór); potwierdzenie `<received/>` oznacza wiersz klasą
  `.delivered` (wbudowany wygląd: „✓” przy czasie; wzór – znacznik doręczenia `SysDeliveryImg`). Program
  potwierdza tylko kontaktom widzącym naszą obecność (subskrypcja „from”/„both”) i własnym połączeniom –
  potwierdzenie zdradza obecność (XEP-0184 §8); obcy i pokoje – bez odpowiedzi. Rozszerzenie AQQ
  `urn:xmpp:receipts:erase` ✖ – własne, działało tylko między klientami AQQ.
- ✅ **Komendy Ad-Hoc (XEP-0050, okno wzorowane na `frmAdHoc`, 703×347; 2026-12-08):** Program → Zaawansowane →
  Komendy Ad-Hoc (serwer konta), „Komendy” w przeglądarce usług (usługa z `commands`) i menu kontaktu → Więcej
  (najlepszy zasób). Lista komend z `disco#items` węzła `commands`, formularz XEP-0004 krok po kroku: „Wykonaj”
  wysyła akcję domyślną usługi, „<< Wstecz” – gdy usługa pozwala, „Anuluj” przerywa sesję i zamyka okno; uwagi
  (`info`/`warn`/`error`) nad formularzem. Potrzebne także do administrowania serwerem i do bramek (np. Slidge).
  Sam program komend nie udostępnia.
- ✅ **Proszenie o uwagę (XEP-0224, `urn:xmpp:attention:0`; 2026-12-08, na podstawie AQQ-RS):** przycisk
  „Poproś kontakt o uwagę” na pasku rozmowy (wzór `tbAttention`; nie w pokojach), wysyłanie jak wzór – wiadomość
  `chat` z samym `<attention/>`; odbiór z `chat`, `normal` i `headline`, tylko od kontaktów z listy. Odebrana:
  komunikat „Prosi o Twoją uwagę.” w rozmowie, dźwięk „Rozmówca prosi o uwagę”, dymek, trzęsienie treści okna
  rozmów i miganie na pasku zadań. Opcja „Pozwalaj innym na proszenie o moją uwagę” (Ustawienia → Rozmowa,
  domyślnie włączona) działa w obie strony. Limit: jedna prośba na 10 s z rozmówcą w każdą stronę (odstępstwo –
  wzór limitu nie miał; chroni przed zalewem dźwięków). Możliwość ogłaszana w `disco#info`.
- ✅ **Czas kontaktu (XEP-0202, `urn:xmpp:time`; 2026-12-08):** program odpowiada czasem UTC i strefą
  systemu; menu kontaktu → Więcej → „Czas u kontaktu” pyta najbardziej dostępny zasób i pokazuje komunikat
  z czasem, strefą i różnicą względem naszego zegara. Strefa spoza ±14 h – jako UTC.
- ✅ **Wersjonowanie listy kontaktów (XEP-0237; 2026-12-09):** zapamiętana wersja listy per konto, przy zmianie tylko
  różnice. Lista z wersją w `roster/<konto>.json` (zapis atomowy, prywatny; przy odczycie sprawdzane konto, wersja,
  adresy i limit), podawana sesji przy połączeniu; „bez zmian” od serwera – lista z pliku, zmiany – nowa wersja do
  pliku. Zmiana albo usunięcie konta kasuje plik.
- ✅ **Pseudonim i słuchany utwór (XEP-0172, XEP-0118, PEP; 2026-12-09):** pseudonim z prośby o autoryzację –
  w ramce prośby i nazwą kontaktu dodanego w zamian; pseudonim z PEP – nazwa kontaktu bez nazwy na liście. Utwór
  (wzór: osobna informacja „słucha …”) – na liście w miejscu opisu, gdy opisu brak, w podpowiedzi tytuł, źródło
  i czas trwania. Publikowanie własnego utworu (wzór: odtwarzacze Windows, „Auto-Tune”) – przez wtyczkę, API 3 (etap 8, punkt 6).
  Opis – `docs/ANALIZA.md`.
- ✅ **Rejestracja nowego konta i CAPTCHA (XEP-0077, XEP-0158, XEP-0231 `urn:xmpp:bob`; 2026-12-09):** „Chcę
  założyć nowe konto Jabber” (wzór: kreator kont) – w Ustawieniach → Konta → „Dodaj nowe konto” i w oknie „Nowe
  konto” („Załóż nowe konto Jabber…”): serwer i szyfrowanie → formularz serwera tym samym połączeniem, bez
  logowania → konto dodane (hasło w sekretach) i połączone. Obrazek do przepisania w formularzu konta i transportu
  (tylko dane BoB, adresów WWW program nie pobiera), „Nowy obrazek”, po błędzie nowy obrazek sam. Błędy rejestracji
  z AQQ 3.0: zajęty login, za słabe hasło, źle przepisana CAPTCHA, wyłączona rejestracja, zbyt wiele kont; strona
  WWW rejestracji, gdy serwer ją podaje. Niezaufany certyfikat – tylko komunikat z odciskiem (okna certyfikatu przy
  rejestracji brak). Opis – `docs/ANALIZA.md`.
- ✅ **Kreator „Dodaj konto” i lista serwerów (zlecenie użytkownika 2026-12-13):** jedno okno z krokami zamiast
  osobnych okien w oknie głównym i Ustawieniach: karty „Mam już konto Jabber”, „Załóż nowe konto Jabber” i sieci
  z wtyczek → logowanie (pokaż hasło, podpowiedzi domen, zwinięte ustawienia połączenia) albo wybór serwera z listy
  (polskie na górze, szukajka, „Inny serwer”, sposób zakładania konta przy każdym) → formularz serwera. Lista
  publicznych serwerów w rdzeniu (`hejka-core::servers`), sprawdzona 2026-12-13 (rejestracja w programie po
  STARTTLS albo strona WWW); polskie działające to tylko jabbim.pl i jabster.pl. Scenariusze `konto`,
  `rejestracja`.
- ✅ Bezpośrednie przesyłanie plików (SI XEP-0096, XEP-0065, IBB XEP-0047) – w etapie 6 (2026-12-13).
- ✖ Listy prywatności (XEP-0016) – wycofywane z serwerów, zastąpione listą zablokowanych (etap 2).
- ✖ Kompresja strumienia (XEP-0138) – niebezpieczna razem z TLS (ataki CRIME/BREACH), serwery ją wyłączają.
- ✖ Logowanie bez SASL (`jabber:iq:auth`, XEP-0078), `jabber:iq:agents` – przestarzałe.
- ✖ Własne rozszerzenia AQQ (`aqq.eu/protocol/rtt`, `aqq.eu/protocol/sivoip`) – działały tylko między klientami
  AQQ; tekst w czasie rzeczywistym i rozmowy głosowe – według standardów (XEP-0301, Jingle w etapie 10).

### B. Niezawodność połączenia (ponad AQQ; najwięcej zyskuje Android) ◐

Opis – `docs/ANALIZA.md` § „Niezawodność połączenia”. Bez nowych zależności; obecność w AQQ-RS – tylko konflikt
zasobów (przeniesiony), reszta – własna.

- ✅ **Ping do serwera (XEP-0199; 2026-12-09):** sprawdzenie po 90 s ciszy (`connect.rs`, `KEEPALIVE`), brak odpowiedzi
  w 30 s = zerwane połączenie i ponowienie (wcześniej 5 + 5 min domyślne w `tokio-xmpp`). Test z „zamrożonym”
  łączem serwera testowego.
- ✅ **Stream Management (XEP-0198; 2026-12-09):** wznawianie sesji robi `tokio-xmpp`; program: zdarzenia
  `Suspended`/`Resumed` (lista i pokoje zostają, wiadomości idą do kolejki), ponowne wysłanie niepotwierdzonych
  wiadomości po nieudanym wznowieniu, obejście błędu biblioteki z `<failed/>` bez `h` (podsłuch `tap.rs`). Serwer
  testowy: SM z wznawianiem, zerwanie i zamrożenie łącza.
- ✅ **Client State Indication (XEP-0352; 2026-12-09):** okno schowane / program w tle (`visibilitychange` →
  `app_visible`) → `Command::SetInactive`; nonzy wstawia podsłuch strumienia między strofami (`tokio-xmpp` ich nie
  wysyła). Stan przetrwa ponowne połączenie.
- ✅ **Sprawdzanie obecności w pokojach (XEP-0410; 2026-12-09):** ping własnego adresu w pokoju po 5 okresach ciszy
  (7,5 min), „nie ma cię” → ponowne wejście. Test z pokojem, który „zapomina” uczestnika.
- ✅ **Konflikt zasobów (z listy Androida; 2026-12-09, na podstawie AQQ-RS; 2026-12-13 – 1:1 z AQQ 3):** błąd
  strumienia `conflict` rozpoznany w podsłuchu strumienia razem z tekstem serwera (`<text>`) – konto „Rozłączony”
  (nie „błąd logowania”), koniec prób, komunikat jak w AQQ („Utracono połączenie z serwerem Jabbera.” / „Nazwa
  serwera:” / „Powód:” z tekstem serwera) tylko, gdy serwer podał powód. Zasób domyślny stały (`Hejka`, wzór:
  `AQQ`) – jak w AQQ zmienia się go w ustawieniach konta.
- ◐ **Powiadomienia na Androidzie w tle (push XEP-0357 i usługa w tle)** – wszystkie decyzje podjęte 2026-12-09.
  Stan 2026-12-16: ✅ usługa pierwszoplanowa (tryb 3, od etapu 8b); ✅ XEP-0357 w `hejka-xmpp` (`Command::SetPush`,
  `Event::Push`, włączenie po każdym połączeniu, `Command::Ping` po obudzeniu; serwer testowy z bramką
  `push.<domena>` wywołującą adres UnifiedPush, test `push_enable_notify_and_disable`); ✅ UnifiedPush na Androidzie
  (`HejkaPushService.kt`, łącznik 3.3.6, `app/src/push.rs`): pole „Bramka powiadomień push” w Ustawienia → Ogólne →
  „Działanie w tle”, tryb każdego konta z powodem, konta z push nie trzymają usługi; sprawdzone na emulatorze
  (kopia `pl.hejka.im.test`, dystrybutor ntfy z F-Droid i ntfy.sh, proces zamrożony `am freeze` i zerwana sesja –
  wiadomość dotarła jako zwykłe powiadomienie; proces zamknięty – powiadomienie „Nowe wiadomości – dotknij, aby
  odebrać”). ☐ **bramka** – publicznej bramki XEP-0357 → UnifiedPush nie ma (p2 Conversations i Openfire Push
  Server prowadzą do FCM/APNS), więc decyzja użytkownika: własna bramka (np. mały komponent XMPP na serwerze
  konta, umowa – pole `endpoint` w opcjach publikacji, `docs/ANALIZA.md`) albo moduł serwera; do tego czasu push
  działa tylko z bramką podaną ręcznie. ☐ **FCM** – wymaga projektu Firebase użytkownika
  (`google-services.json`, klucz serwera dla bramki) – kod nie powstał, kluczy nie zgadujemy. ☐ test na telefonie.
  - **Tryb – osobno dla każdego konta, wybierany sam i pokazywany użytkownikowi** (pierwszy, który zadziała):
    1. **UnifiedPush** (sposób główny; otwarty standard, bez Google, zgodny z GPL i F-Droid) – gdy telefon ma
       dystrybutor (np. ntfy);
    2. **Google FCM** (sposób zapasowy, osobny wariant pakietu) – gdy jest bramka serwera, a telefon ma usługi
       Google;
    3. **stałe połączenie w usłudze pierwszoplanowej Androida** (stałe powiadomienie w pasku) – gdy push nie
       zadziała: serwer nie ogłasza `urn:xmpp:push:0`, telefon nie ma dystrybutora ani Google, albo dla FCM brak
       bramki serwera.
  - **Bramka push (XEP-0357 „app server”):** bramka serwera XMPP konta, gdy ją ogłasza; gdy nie – bramka publiczna
    (wybór przy pracy, zmiana w ustawieniach). Bramka publiczna obsłuży tylko UnifiedPush – FCM dostarcza wyłącznie
    bramce z kluczem projektu Firebase programu (własna bramka – osobna decyzja, na razie nie).
  - **Zależności (zatwierdzone):** `org.unifiedpush.android:connector` (Apache-2.0) i
    `com.google.firebase:firebase-messaging` (Apache-2.0, ciągnie zamknięte usługi Google Play – tylko wariant
    pakietu z FCM; pakiet bez Google zostaje, np. dla F-Droid). Licencja i źródło – w commicie z zależnością.
  - **Praca:** włączanie i wyłączanie push na serwerze (XEP-0357 `enable`/`disable`, formularz opcji bramki), odbiór
    powiadomienia → wznowienie połączenia i pobranie wiadomości (MAM, część C), usługa pierwszoplanowa z trybem
    na koncie, warianty pakietu Androida (z FCM i bez), serwer testowy z bramką push, test na telefonie.

### C. Wiele urządzeń (ponad AQQ)

- ◐ **Archiwum na serwerze (MAM, XEP-0313) ze stałymi identyfikatorami (XEP-0359):** pobranie brakującej
  historii po zalogowaniu do archiwum lokalnego (bez dubli – po identyfikatorze), historia pokojów z MAM zamiast
  `maxstanzas`. ✅ rozmowy: po połączeniu (archiwum programu włączone) pobranie od punktu ostatniej synchronizacji
  (pierwszy raz – 14 dni), stronami po 100, do 2000; `stanza-id` (tylko nadany przez własny serwer) i `origin-id`
  w archiwum, dwa razy ta sama wiadomość się nie zapisuje. ☐ historia pokojów z MAM; ☐ pobrane wiadomości jako
  nieprzeczytane (zależność widoku „Powiadomienia”).
- ✅ **Zakładki pokojów na serwerze (XEP-0402, zgodnie wstecz XEP-0048):** ulubione pokoje synchronizowane między
  urządzeniami zamiast tylko lokalnego zapisu. Po połączeniu lista z serwera scalana z ulubionymi (trójstronnie:
  dodane tutaj → na serwer, usunięte na innym urządzeniu → usunięte tutaj), zmiany z innych urządzeń na bieżąco
  (powiadomienia PEP), zmiany z okna „Ulubione” – na serwery połączonych kont, usunięcia przy rozłączonym koncie
  czekają do jego połączenia; serwer bez XEP-0402 – schowek prywatny XEP-0048.

### D. Współczesne wiadomości (ponad AQQ – odstępstwo do opisania w `docs/ANALIZA.md`)

- ✅ Poprawianie ostatniej wiadomości (XEP-0308), znaczniki „przeczytane” (XEP-0333), odpowiedzi z cytatem
  (XEP-0461), reakcje (XEP-0444), wycofanie wiadomości (XEP-0424). Każde – z opcją wyłączenia, żeby domyślne
  zachowanie zostało jak w AQQ. Ustawienia → Rozmowy → „Współczesne wiadomości” (domyślnie wszystko wyłączone);
  menu wiadomości (prawy przycisk), strzałka w górę – poprawka, pasek odpowiedzi/poprawki nad polem; poprawka
  i wycofanie zmieniają też archiwum. Tylko rozmowy z kontaktem (☐ pokoje); własny znacznik z innego urządzenia
  (XEP-0490) – ☐. Scenariusz zrzutów `wiadomosci`.

### E. Bezpieczeństwo (ponad AQQ)

- ◐ **Szyfrowanie OMEMO (XEP-0384)** (2026-12-19) – OMEMO 0.3 (`eu.siacs.conversations.axolotl`, zgodne
  z Conversations, Gajimem, Dino) na libsignal v0.74.1 (AGPL-3.0, decyzja użytkownika 2026-12-19; ostatnie wydanie
  z sesjami X3DH bez Kyber). ✅ skrzynka `crates/hejka-omemo` (klucze, 100 kluczy wstępnych z uzupełnianiem,
  AES-128-GCM treści, zaufanie BTBV, zapis stanu; testy dwóch urządzeń, wersji wiadomości 3, starszego układu
  wektora 16 B); ✅ sesja `hejka-xmpp/src/session/omemo.rs` (lista urządzeń i pakiet w PEP z dostępem otwartym,
  `devicelist+notify`, kolejka wiadomości czekających na klucze, odszyfrowanie na żywo, kopii z innych połączeń
  i archiwum serwera z pomijaniem powtórek; bez kluczy rozmówcy wiadomość **nie wychodzi**; adres pliku tylko
  w zaszyfrowanej treści; test `tests/omemo.rs`); ✅ program: klucze w `omemo/<konto>.json` (plik prywatny),
  przełącznik kłódki w rozmowie (pasek i nagłówek), kłódka przy wiadomościach, okno „Klucze OMEMO” (odciski,
  Sprawdzone / Odrzuć / Bez oceny), scenariusz zrzutów `omemo` z rozmówcą `examples/omemo-peer.rs`.
  ☐ Sprawdzenie z prawdziwym Conversations/Gajimem; ☐ pliki zaszyfrowane (`aesgcm://`); ☐ OMEMO w pokojach
  (MUC); ☐ domknięcie sesji pustą wiadomością po kluczu wstępnym; ☐ kłódka w archiwum programu; ☐ OMEMO 2
  (`urn:xmpp:omemo:2`); ☐ szyfrowanie domyślnie dla nowych rozmów (opcja).
- ◐ Logowanie: SCRAM z wiązaniem kanału (`-PLUS`), SASL2 + Bind2 (XEP-0388, XEP-0386) i szybkie ponowne logowanie
  (FAST, XEP-0484). ✅ SCRAM-PLUS (2026-12-16, `hejka-xmpp/src/sasl_login.rs`): własny wybór mechanizmu zamiast
  `client_login` z `tokio-xmpp` – `-PLUS` z wiązaniem `tls-exporter` (TLS 1.3), gdy serwer ogłasza ten typ
  (XEP-0440), potem SCRAM bez wiązania (flaga `y`, gdy serwer nie ogłasza `-PLUS`), na końcu PLAIN; wcześniej przy
  TLS 1.3 serwer z samym SCRAM (bez `-PLUS`) dostawał hasło przez PLAIN. Podpis serwera SCRAM sprawdzany. Serwer
  testowy loguje SCRAM-SHA-1/256 (serwerowa część `sasl`) i – na życzenie – tylko PLAIN (test
  `login_prefers_scram_and_falls_back_to_plain`); prawdziwe konta (test `live_login`, `--ignored`, 2026-12-16):
  jix.im (ejabberd, TLS 1.3, SCRAM-SHA-1-PLUS) i jabster.pl (tylko PLAIN) – logowanie działa. ☐ SASL2, Bind2,
  FAST: `tokio-xmpp` 6 (najnowszy) nie ma klienta SASL2, a `StanzaStream` sam wiąże zasób i wznawia sesję po
  restarcie strumienia – SASL2 bez restartu i Bind2 wymagają zmian w bibliotece (łata/rozwidlenie `tokio-xmpp`
  albo czekanie na wydanie z SASL2 – decyzja użytkownika); `xmpp-parsers` ma już elementy `sasl2`, `bind2`,
  `fast`. Serwery kont użytkownika (jix.im, jabster.pl) SASL2 nie ogłaszają (sprawdzone 2026-12-16), więc
  korzyść dziś – żadna.

Kolejność: A (zgodność 1:1, najpierw carbons i opóźnione wiadomości), B, C, D, E. Każda pozycja to nowa strofa,
więc w tym samym commicie walidacja na granicy danych, test na serwerze testowym (`testserver`) i wpis w
`FEATURES` (`session/services.rs`), gdy program ogłasza możliwość.

## Etap 9 – Gadu-Gadu ◐

Program bez kodu i wyglądu „pod GG” (od 0.9.22) – etap 8, „Sieć w całości w dodatku – usunięcie pozostałości
GG z programu” (G1–G10: okno losowania jako widok, format nagrań z manifestu, zestaw testowy dodatku,
API dla reszty funkcji sieci).

Dodatek „Sieć GG” – **osobne repozytorium `Hejka-GG`** (obok tego; wydzielone 2026-12-09 z `crates/hejka-gg`
z historią zmian; `gg.wasm` i paczka z jego `tools/build.sh`), wzór – wtyczka sieci GG
z AQQ 3.0 (`GGNet.dll`, GG 11). Protokół bez wejścia-wyjścia (`Client::handle`), testowany bez sieci,
z serwerem testowym (`hejka-gg-testserver`) i w wykonawcy wtyczek programu (`tests/host.rs` repozytorium GG,
rdzeń z `../Hejka-IM`). Test okna – `tools/screenshots.sh --addon ../Hejka-GG`. Opis – `docs/ANALIZA.md`
§ „Sieć GG”.

- ✅ Połączenie: zapytanie do huba (`appmsg.gadu-gadu.pl`, adres serwera), TLS do serwera, logowanie GG 11
  (skrót SHA-1 hasła z ziarnem), ping co minutę, ponawianie po zerwaniu (5 s → 5 min), zły numer albo hasło –
  bez ponawiania, komunikat jak dla XMPP. Serwer wpisany w koncie zastępuje hub.
- ✅ Lista kontaktów z serwera (format GG100, spakowany zlib; z limitami) z grupami i nazwami.
- ✅ Stany i opisy w obie strony (dostępny, zaraz wracam, nie przeszkadzać, poszukuję rozmowy, niedostępny);
  „Oddalony” i „Nieobecny” Hejki → „Zaraz wracam” GG. ✅ „Niewidoczny” (dodatek 2.0, API 2 – menu stanów konta GG;
  konto Jabber go nie ma).
- ✅ Wiadomości w obie strony (tekst ↔ HTML GG ze znakami ucieczki), potwierdzenia serwera, powiadomienia
  o pisaniu. ✅ Wiadomości wysłane z innego programu na tym samym numerze (w rozmowie i archiwum jako własne)
  i zaległe z czasem wysłania (dodatek 2.0).
- ✅ Konto w oknie „Nowe konto” / Ustawienia → Konta (odstępstwo od wzoru: w AQQ konto GG jest w ustawieniach
  wtyczki – Hejka ma jedno okno kont dla wszystkich sieci i bezpieczny magazyn haseł).
- ✅ Ikony stanów GG – własne słoneczka w kolorach stanów (`addon/icons/` repozytorium GG, rysowane od zera, bez
  grafik GG i AQQ), przy kontaktach GG, w kartach okna rozmów i na pasku stanu.
- ✅ Pasek stanu: słoneczko konta GG w kolorze stanu, kliknięcie – od razu stany GG, „Zmień opis…”, strona konta,
  ustawienia (wzór: ikona sieci GG na pasku AQQ). Karta „Ja” nad listą – tylko konta Jabber; samo konto GG karty
  nie ma.
- ✅ Strony gg.pl (wzór: okna rejestracji i przypomnienia hasła wtyczki GG): okno „Rejestracja w sieci GG”
  (strona rejestracji, potem nowy numer i hasło – konto dodane), „Nie pamiętam hasła…” i „Moje konto na stronie
  sieci…”. Odstępstwo: wzór pokazywał strony `login.gg.pl` w okienku programu – Hejka otwiera je w przeglądarce
  systemu (bez osadzonej przeglądarki; rejestracja wymaga potwierdzenia telefonem na stronie sieci). Adresy
  z opisu dodatku: rejestracja i przypomnienie hasła działają (2026-12-11, przekierowania na
  `login.gg.pl/pl/register2/create-gg` i `/pl/password/remind`, od dodatku 3.5.1 te adresy wprost); „Moje
  konto” – `https://www.gg.pl/` (dodatek 3.5.1; dawny `https://login.gg.pl/` – 404; ustawienia konta są
  w kliencie WWW po zalogowaniu); zalogowana strona bez hasła (`mobileauthorize`) – ✅ dodatek 3.6 (niżej, „Strona konta GG zalogowana”).
- ✅ Sprawdzenie na prawdziwym serwerze GG (2026-12-11, numer testowy użytkownika, lista ponad 3600 kontaktów;
  test `real_account` w `tests/host.rs` repozytorium GG, uruchamiany ręcznie, hasło tylko w środowisku procesu):
  ✅ logowanie przez hub i serwer TLS, lista z serwera i stany kontaktów (wtyczka mieści się w limicie pracy),
  ✅ stany własne z opisem, „Niewidoczny”, „tylko dla znajomych” (bez rozłączenia), ✅ aktywne sesje (dwie sesje
  Hejka i inne programy GG w tabeli), ✅ potwierdzenie wiadomości (`SEND_MSG_ACK110` → znacznik) i kopia
  w drugiej sesji, ✅ obrazek (do siebie), ✅ `PUBDIR50` – wyszukiwanie i wizytówka, ✅ awatar (wersja
  w `USER_DATA`, obrazek z `avatars.gg.pl`), ✅ eksport listy (ok. 1,2 MB XML) i ponowny import bez zmian;
  ☐ konferencje – brak drugiej osoby do testu; usunięcie i odtworzenie listy – punkt „Lista GG” niżej.
  Wiadomości i obrazek – tylko do własnego numeru.
- ✅ Edycja listy kontaktów na serwerze GG (dodawanie, usuwanie, nazwa, grupy) i blokowanie z listą zablokowanych
  (dodatek 2.0). ✖ Prośby o dodanie – sieć GG ich nie ma (kontakt dodaje się bez zgody drugiej strony; polecenie
  autoryzacji kończy się komunikatem).
- ◐ Katalog publiczny (dodatek 2.1): okno „Wyszukiwanie kontaktów” dla konta GG, pakiety sesji `PUBDIR50` (CP1250;
  API HTTP nowego GG wymaga OAuth z kluczami oficjalnego klienta – odrzucone, decyzja użytkownika). Działa
  z serwerem testowym (scenariusz „gg”); ☐ czy serwery GG 11 jeszcze obsługują `PUBDIR50` – numerem testowym.
- ◐ Awatary kontaktów GG (dodatek 2.1): wersja z pakietu `USER_DATA` (atrybut `avatar`), obrazek
  z `avatars.gg.pl/<numer>/s,big` (https, po błędzie http), pobierany tylko po zmianie wersji; ☐ sprawdzenie
  formatu atrybutu i adresu numerem testowym.
- ✅ Aktywne sesje (lista i wylogowanie innych), odnośniki od nieznajomych, powiadomienie o pisaniu, stan tylko
  dla znajomych (dodatek 2.2 – niżej, „Dokończenie etapu bez nowego API”).
- ✅ Dodatek GG na API 3 (2026-12-11, dodatki 3.0–3.3 w `Hejka-GG`): funkcje sieci (`typing`, `blocking`,
  `vcard`, `rooms`, `images`), adresy `gg:` i „Kopiuj → Numer GG”, limity (wiadomość 1989 znaków – wartość
  z libgadu, opis 255), znacznik przy wiadomości po potwierdzeniu serwera (`SEND_MSG_ACK110` – libgadu traktuje
  je jak doręczenie), wizytówka z katalogu `PUBDIR50` (zapis własnej – komunikat ze stroną konta), okno
  „Aktywne sesje GG…”, konferencje (`CHAT_*`, ustawienie „Nie dołączaj automatycznie do konferencji GG”),
  obrazki w obie strony (`<img name>` i prośba o obrazek). Sprawdzone z serwerem testowym (`tests/host.rs`
  repozytorium GG); ☐ w sieci GG – numerem testowym. ✖ prośba o uwagę – GG 11 jej nie ma (komunikat).
- ✅ Porównanie z wtyczką GG wzoru (2026-12-11, dodatek 3.4, opis – `docs/ANALIZA.md` § „Sieć GG”): menu
  słoneczka z samymi stanami GG (bez „Nieobecny”, pole `protocol.states`) i zaznaczanym „Stan widoczny tylko dla
  znajomych” (`protocol.menu` – pole logiczne ustawień, oba od programu 0.8.1), „Konferencja GG…” z oknem
  zaznaczania kontaktów (wzór `TfrmCreateChat`); okno konferencji z nazwami kontaktów, tytułem z uczestników,
  słoneczkami i bez paska tematu; „[obrazek]” w podglądach i powiadomieniach; zmiana hasła i usunięcie konta
  sieci z wtyczki – przez stronę konta.
- ✅ Lista GG – import, eksport i usunięcie z serwera (2026-12-11, dodatek 3.5, program 0.8.3; wzór: menu
  „Import/Eksport” wtyczki GG – „Import kontaktów GG z pliku”, „Eksport kontaktów GG do pliku”, „Usuń listę
  z serwera GG”, komunikaty jak we wzorze): polecenia w menu Program; plik wybiera użytkownik w oknie systemu
  (nowe akcje API 3 `save-file` / `open-file`, `docs/WTYCZKI.md`). Eksport – XML GG 10 z serwera ze wszystkimi
  polami (odstępstwo: wzór zapisywał tekst GG 7 `GG70ExportString`); import – XML GG 10 albo tekst starszych GG
  (także CP1250), dopisuje kontakty spoza listy, do pustej listy wczytuje XML w całości. Usunięcie – po pytaniu
  (odstępstwo: wzór pytania nie miał), pusta lista zapisana jak każda zmiana. ✖ osobne „import z serwera” /
  „eksport na serwer” – lista Hejki jest zawsze zsynchronizowana z serwerem (opis w ANALIZIE).
  Prawdziwe konto (2026-12-11, 3842 kontakty, za zgodą użytkownika, kopia przed usunięciem): ✅ usunięcie
  (dodatek 3.5.2 – zbiorcze `NOTIFY105` zamiast pakietu na kontakt, przy którym serwer zrywał połączenie;
  limit zapisu ok. 1 MiB – odpowiedź 0x13, sprawdzany przed wysłaniem); ✖ odtworzenie przez protokół –
  serwer potwierdza zapis, ale potem zwraca 1 kontakt (lista ma źródło w usłudze `contacter.mpa.gg.pl`,
  ANALIZA). ☐ Odtworzenie listy konta testowego z kopii – przez oficjalny klient GG albo usługę listy
  z `IMTOKEN` (zmiana API, decyzja użytkownika).
- ✅ (dodatek 3.11.0, na prawdziwym serwerze 3.11.1; API 3 punkt 4 niżej) Pliki GG: GG 11 przesyła je przez Dysk GG (`GG112TransferInfo` z adresem `drive://…`, usługa HTTP
  z tokenem `IMTOKEN`) – formatu usługi nie ma w opisie libgadu; `files` zostaje niezadeklarowane. Sprawdzone
  2026-12-11: serwer przysyła po logowaniu `IMTOKEN` (0x8c), `ACCESS_INFO`, `OPTIONS` (klucze konta)
  i `EVENT110` (powiadomienia JSON). Analiza klienta GG na Androida (2026-12-11, `docs/ANALIZA.md` § „Sieć GG”,
  „Analiza klienta GG na Androida”): wysyłanie = `PUT` pliku na Dysk GG (`drive.mpa.gg.pl`, nagłówek
  `Authorization: IMToken …`), publiczny odnośnik (`/me/publink`) i **odnośnik zwykłą wiadomością**; odbiór –
  odnośnik w treści z podglądem (`attachments`). Do zrobienia: (a) dodatek zapamiętuje `IMTOKEN` (mała);
  (b) API wtyczek – żądanie HTTP z nagłówkami, `PUT` z treścią binarną z pliku wskazanego przez użytkownika
  i nagłówki odpowiedzi (średnia–duża, decyzja użytkownika – zmiana API 3 i uprawnień); (c) wysyłanie pliku
  w dodatku (średnia); (d) odbiór – pokazanie nazwy i rozmiaru z `attachments` przy odnośniku (mała).
- ✅ (dodatek 3.6, niżej „Rozbudowa dodatku GG…”, krok 2) Strona konta GG zalogowana (z analizy klienta GG): `POST` z `IMToken` na `login.mpa.gg.pl/sessionToken/
  user,<numer>` → jednorazowy kod → `login.gg.pl/mobileauthorize?target=profile&code=…&userId=…`
  w przeglądarce. Wymaga (a) z „Pliki GG” i nagłówka `Authorization` w `http-post` (mała–średnia, zmiana API).
  Uzgodnić z równoległą pracą nad stroną konta gg.pl.
- ✅ (dodatek 3.6) Błędy zaproszeń do konferencji GG (z analizy klienta GG, mała, z testem): pakiet 0x47 od serwera to kod
  błędu (1 uprawnienia, 2 klient, 3 serwer, 16 „zapraszany nie ma Cię na liście”, 32 już zaproszony) –
  dodatek dziś go pomija; komunikat w oknie konferencji. ✅ Tworzenie od razu
  z uczestnikami (`CliConferenceCreateInvite` 0xb0, dodatek na bibliotece gadu – `rooms.rs`). ☐ Usuwanie
  uczestnika (0x53) – do rozważenia po teście konferencji numerem testowym.
- ✅ (dodatek 3.6) Stare zaproszenie DCC7 (0x20) – odrzucić pakietem 0x22 (powód 6) jak klient GG, żeby nadawca nie czekał
  (mała, z testem).
- ◐ Przeczytanie i usuwanie wiadomości GG (dodatek 3.16.0, 2026-12-16, niżej „Rozbudowa…”, krok 1). ☐ czy serwer
  wysyła je programom GG 11 – numerem testowym.
- ✖ Zmiana hasła GG w programie: usługa kodu z obrazka starego GG (`register.gadu-gadu.pl/appsvc/regtoken.asp`)
  odpowiada 403 (2026-12-11) – hasło zmienia się na stronie sieci (okno i `account-password` w programie gotowe,
  gdyby sieć miała usługę; klient GG na Androida też zmienia hasło tylko na stronie WWW); ✖ własny awatar
  w programie (przez stronę konta, jak w AQQ 3.0). ☐ Z analizy klienta GG: własny awatar (`PUT`/`DELETE`
  `avatars.mpa.gg.pl/avatars/user,<numer>`) i zapis własnej wizytówki (`PUT pubdir.mpa.gg.pl/persons/
  user,<numer>`) działają z `IMToken`, bez OAuth – wymagają tego samego rozszerzenia API co pliki (średnia;
  decyzja użytkownika – wcześniejsze „✖, wymaga OAuth” dotyczyło API z kluczami klienta, nie tokenu sesji).

### Strona dodatku z ustawieniami i stanem GG Premium ✅ (zlecenie użytkownika 2026-12-12; program 0.8.5, dodatek 3.9)

- ✅ Program: miejsce poleceń `settings` (przyciski w karcie „Działania” strony wtyczki), `group` i `help` pól
  ustawień, akcja `info` wtyczki sieci (stan konta w karcie „Stan”, znika z końcem sesji), strona wtyczki
  w kartach z przełącznikami i zapisem od razu, „Ustawienia sieci …” w menu ikony sieci (`open_plugin_settings`),
  większe okno „Dodatki” (560×600). Testy `api3_settings_place_groups_and_help`, `info_rows_are_checked`;
  scenariusz `gg` – zrzut `77f-strona-dodatku-gg`.
- ✅ Dodatek 3.9: działania konta (strona konta, aktywne sesje, wylogowanie innych) i listy (import, eksport,
  usunięcie) przeniesione z menu na stronę dodatku; w menu zostaje „Losuj rozmówcę GG…”; ustawienia w grupach
  „Rozmowy”, „Stan”, „Konferencje” z opisami. Stan konta (`info`): numer, połączenie, GG Premium, liczba
  kontaktów i zablokowanych, inne sesje. GG Premium – `GET premium-api.gg.pl/v1/gg/ggPremiumStatus/<numer>`
  z tokenem sesji raz na połączenie (`ggPremiumActive`, `ggPremiumEndTime` w ms) → „aktywne do D.MM.RRRR” /
  „nieaktywne” / „nie udało się sprawdzić”. Testy `account_info_and_premium`, `premium_states_and_dates`,
  `services_account_info_and_premium`. ☐ Na prawdziwym serwerze numerem testowym. Wymaga programu 0.8.5
  (starszy odrzuci nieznane miejsce `settings`).

### Graficzne kryteria losowania GG ✅ (zlecenie użytkownika 2026-12-12; program 0.8.5, dodatek 3.9)

- ✅ Okno wtyczki: pole wyboru z symbolami (`style: "symbols"`) i pole przedziału `range` (dwa suwaki, wartość
  „od,do” sprawdzana w sesji – `symbols_and_ranges`); większe cele na telefonie.
- ✅ Dodatek GG: „Kogo szukasz” – przyciski ⚥ ♀ ♂, „Wiek” – suwaki 16–120 (pole `age`; starsze `from`/`to`
  nadal czytane). Zrzuty `77b-losowanie-kryteria`, `77h-telefon-losowanie-gg`.
- Wydanie 0.8.5 (2026-12-12) zawiera te zmiany; dodatek GG 3.10 z gałęzi `gadu`.

### Zaproszenia do znajomych GG od innych ✅ (dodatek 3.11, 2026-12-12)

- ✅ Okno zaproszenia (Przyjmij / Odrzuć / Ukryj / Później) ze zdarzeń `notifications/*` – serwer testowy i testy.
- ✅ Prawdziwy serwer, dwa numery testowe (`real_invitation_between_numbers`): wysłanie, okno z nazwą nadawcy,
  przyjęcie (nadawca na liście), komunikat o przyjęciu u nadawcy. Warunek: nazwa klienta w formacie klienta GG
  `GG-Android/4.39.16 (OS;<system>;0) (HWD;Hejka IM;<system>;0)` (z prawdziwym systemem) – z dawną
  `Wasky's GGProtocol/…` serwer nie wysyłał sesji żadnych zdarzeń powiadomień (ustalone w dekompilacji klienta:
  ta sama nazwa idzie w logowaniu i w HTTP).

### Pozostałe powiadomienia GG ✅ (zlecenie użytkownika 2026-12-12; dodatek 3.12)

- ✅ Powiadomienia inne niż zaproszenia (np. „X dodał(a) cię do swoich kontaktów”) – treść z szablonów serwera
  jak w kliencie GG (`notifications-dictionaries.gg.pl/templates/lang,pl`, pola tekst / nazwa nadawcy z listy /
  wpis słownika `dictionaries.gg.pl`; biblioteka gadu `Template::render`), powiadomienie programu, potem stan
  `NS_VIEWED`; bez szablonu – tekst zastępczy o dodaniu, inne tylko w dzienniku; każde raz na sesję. Test
  `general_notifications_from_templates`. ☐ Szablony i słowniki na prawdziwym serwerze (numer testowy).

### Formatowanie wiadomości GG (pogrubienie, kursywa, podkreślenie, kolor) ✅ (zlecenie użytkownika 2026-12-12; dodatek 3.24.0)

- ✅ 2026-12-22: program ma już odcinki formatowania (`styles`), więc dodatek 3.24.0 przekazuje je w obie strony, w rozmowach
  i konferencjach (biblioteka gadu: `richtext::Span`); ustawienie „Pokazuj formatowanie wiadomości GG”.
  Przekreślenia GG nie ma. Test `api3_formatting_history_and_conference_changes`. ☐ numerem testowym. Niżej stan
  sprzed tej zmiany.

- ✅ Przychodzące – jako opcja dodatku do wyłączenia w ustawieniach („Pokazuj formatowanie wiadomości GG”).
  Stan 2026-12-16: nie zrobione – po stronie programu to osobna, duża zmiana (odcinki formatowania w modelu wiersza,
  archiwum i oknie rozmowy razem z emotikonami i odnośnikami, które dziś liczone są na zwykłym tekście); dodatek
  bez tego nie ma czym przekazać formatowania.
  Biblioteka gadu czyta atrybuty (pole 7, `richtext::Format`) i XHTML. Brakuje strony programu: API wtyczek
  przekazuje dziś tylko zwykły tekst (`message.body`). Potrzebne: pole akcji `message`/`room-message` z odcinkami
  formatowania (pozycja, długość, pogrubienie/kursywa/podkreślenie, kolor `#rrggbb` – walidacja i limity), zapis
  w archiwum, wyświetlenie w oknie rozmowy bez HTML od wtyczki (znaczniki składa program, treść ze znakami
  ucieczki), test w oknie. Potem dodatek: odczyt pola 7/XHTML → odcinki, opcja w ustawieniach.
- ✅ Wychodzące – `send_formatted` i `send_conference_formatted` z odcinków, które podaje okno rozmowy.

### Obrazki w konferencjach GG ✅ (plan 2026-12-12; dodatek 3.16.0, 2026-12-16)

- ✅ Biblioteka gadu: `send_conference_image` (każdy uczestnik może poprosić o dane raz, do końca sesji; cccb6e3).
  Program od 0.9.4 wysyła `send-image` z `room` zamiast `to`; dodatek 3.16.0 wysyła wtedy obrazek do konferencji
  (test `own_images_are_sent_on_request`). Odbiór obrazków w konferencjach już działał. ☐ numerem testowym.

### Losowanie GG – przejście do rozmowy i z powrotem ✅ (zlecenie użytkownika 2026-12-12; program 0.8.6, dodatek 3.10)

- ✅ Karta wylosowanej osoby zostaje po „Rozmawiaj”, „Dodaj” (dawniej „Dodaj do kontaktów”) i nowym „Zaproś”, który dodaje i zaprasza (dodatek:
  przyciski z `keep`, ta sama karta z awatarem podana ponownie) – po rozmowie (telefon: Wstecz) wraca się do
  karty bez nowego losowania. Program: odświeżone okno wtyczki nie wychodzi na wierzch (`dialog_set` – na
  wierzch tylko nowe okno), więc rozmowa otwarta z karty zostaje nad nią. Test dodatku `roulette_*` (karta po
  „Rozmawiaj” i „Dodaj”). ☐ Sprawdzenie na telefonie.
- Wydanie 0.8.6 (2026-12-12) zawiera te zmiany, `User-Agent` w `http-request` (Dysk GG, dodatek 3.11.1+),
  poprawioną szukajkę listy kontaktów i przewijanie okna rozmowy; pakiety Linux (tar.gz, deb, AppImage),
  Windows (zip) i Android (APK).

### Rozmówca spoza listy i widoki telefonu nowych okien ✅ (zlecenie użytkownika 2026-12-12; program 0.8.5, dodatek 3.9)

- ✅ Okno rozmowy: plakietka nad wiadomościami przy rozmówcy spoza listy („Tego kontaktu nie ma na twojej
  liście”, `ChatView.stranger`), „Dodaj kontakt” – okno „Dodaj kontakt” z adresem; sieć z funkcją `invite` –
  „Dodaj i zaproś” (`chat_add_contact` → zdarzenie wtyczki `contact-invite`); „×” ukrywa plakietkę do zamknięcia
  okna. Zrzut `77i-rozmowa-spoza-listy-gg`.
- ✅ Dodatek GG: funkcja `invite` – kontakt spoza listy dodany w usłudze `contacter`, po odczycie listy
  `POST invitations.mpa.gg.pl/invitations.json` (`recipient=user,cid:<cid>`, `context=contacts,<numer>` – format
  z kodu klienta GG); już na liście – zaproszenie od razu. Testy `stranger_is_added_and_invited`,
  `api3_invite_stranger`. ☐ Format i odpowiedź usługi na prawdziwym serwerze (numer testowy).
- ✅ Telefon: strona wtyczki (lista niska, przyciski w rzędzie, przełączniki 44×24 obok opisu, działania na
  całą szerokość), okno wtyczki (większe pola, przyciski ≥ 44 px w rzędzie), plakietka (cele 40 px), rząd
  poleceń sieci w arkuszu zawijany z „Ustawienia <sieć>…”. Test okna w trybie telefonu otwiera każde okno
  w rozmiarze telefonu (360×680) – zrzuty `77g-telefon-dodatki-gg`, `77h-telefon-losowanie-gg`.

### Rozbudowa dodatku GG o funkcje klienta GG ◐ (plan 2026-12-11, zlecenie użytkownika; dodatek 3.6–3.7 – wymaga programu 0.8.3)

Wzór: oficjalny klient GG na Androida 4.39.16 (`docs/ANALIZA.md` § „Sieć GG”, „Analiza klienta GG na Androida”;
surowe wyniki poza repo, `/srv/build/gg-re/`). Kod klienta nie trafia do repo – tylko własny opis. Punkty
tu zastępują rozproszone ☐ z listy wyżej (pliki, strona konta, 0x47, DCC7, przeczytanie, awatar, wizytówka).
Każdy krok: serwer testowy `hejka-gg-testserver` rozszerzony o ten pakiet lub usługę + test w `tests/host.rs`,
potem sprawdzenie numerem testowym użytkownika (tylko za jego zgodą, bez pisania do obcych).

**Krok 0 – fundament (warunek kroków 2–4; decyzja użytkownika)**
- ✅ Program, API 3 (0.8.3): akcja `http-request` – metoda `GET`/`POST`/`PUT`/`DELETE`, nagłówki z listy
  dozwolonych (`Authorization` – tylko po `https://`, `Accept`, `Accept-Language`, `Content-Language`,
  `Content-Type`, `If-Match`, `If-None-Match`, `X-*`; bez `Host`, `Cookie`, `Proxy-*`, `X-Forwarded-*`), treść: tekst,
  formularz, dane base64 (do 4 MiB – plik z `open-file` przechodzi przez wtyczkę) albo **plik wysyłany przez
  program** (`file` = numer transferu z `file-send`, do 100 MiB – treść czyta program, nie wtyczka); w odpowiedzi
  kod (także 3xx–5xx), wybrane nagłówki (`x-*`, `location`, `etag`…, bez ciasteczek) i treść; tylko hosty
  `plugin.http`, bez przekierowań i adresów lokalnych (jak `http-get`); `start` podaje wersję programu
  (`host.version`). Testy: `hejka-xmpp` `http::request`, `hejka-wasm` `api3_http_request` (serwer HTTP na tym
  komputerze przez `Config.http_test` – tylko testy, program zawsze bez). WTYCZKI.md, sdk.html. Wtyczki JS – bez
  zmian (`http-get`/`http-post`).
- ✅ Program, API 3 (0.8.3): `open-url` (strona https://) i `open` (okno rozmowy, wizytówki, „Dodaj kontakt” dla
  kontaktu tej sieci, także spoza listy) – tylko do 60 s po poleceniu użytkownika albo odpowiedzi w oknie wtyczki,
  raz na działanie (zalogowana strona konta, „Rozmawiaj” po losowaniu); okno wtyczki: własne napisy przycisków
  (`labels`) i pole wyboru (`kind: choice`, `options`); do 8 żądań HTTP sesji naraz (usługi obok awatarów).
  Testy `api3_open_after_user_action`, `labels_and_choices`; zrzut `siec-wtyczki` (okno wtyczki z polem wyboru
  i napisem „Potwierdź”, okno wyższe – 400 px).
- ✅ Dodatek 3.6: `IMTOKEN` (0x8c) tylko w pamięci (`Token` bez treści w `Debug`, żądania bez wartości nagłówków
  w `Debug`, token nie trafia do dziennika ani komunikatów; koniec połączenia go usuwa); hosty `*.mpa.gg.pl`
  w `plugin.http`. Konsola XML programu nie pokazuje ruchu wtyczek – maskowanie niepotrzebne. ☐ numerem
  testowym: czy serwer przysyła token także po logowaniu wariantem GG 11 z libgadu (dziś: tak, 2026-12-11).
- ✅ Dodatek 3.8.0 (z analizy klienta GG, 2026-12-11; ANALIZA „Tokeny i odmowy logowania”): żądania usług przed
  `IMTOKEN` czekają na token (do 20 s, potem komunikat funkcji), nagłówek z najnowszym tokenem przy wysyłce;
  powitanie protobuf 0x9c z odpowiedzią na klucz serwera; odmowy 0x43 i 0xb2 kończą łączenie bez ponawiania
  z powodem (zły numer/hasło, konto zablokowane, usunięte, problem z kontem, kod). Testy
  `service_requests_wait_for_token`, `protobuf_welcome_logs_in_with_magic_response`,
  `login_refusals_stop_with_reason`, `protobuf_welcome_and_magic_response`, `login_failure_reasons`.
  ☐ Na prawdziwym serwerze nie sprawdzone (serwer dziś wita pakietem 0x01, a złego hasła numerem testowym
  nie próbujemy).
- ◐ Dodatek na bibliotece **gadu** (`../libgadu-rs`, klient GG na Androida; Hejka-GG gałąź `gadu`, zlecenie
  użytkownika 2026-12-11): protokół (logowanie wariantem mobilnym – hasło w polu 35 przez TLS, powitania 0x01
  i 0x9c, ping, ponawianie, potwierdzenia, konferencje, obrazki, aktywne sesje) prowadzi `gadu::Session`;
  lista kontaktów z usługi `contacter.mpa.gg.pl` (odczyt, `POST`/`DELETE` zmian punktowych, blokada = grupa
  specjalna 1, import, usunięcie) zamiast `USERLIST100`; katalog i wizytówki z `pubdir.mpa.gg.pl` zamiast
  `PUBDIR50` (ANALIZA „Lista i katalog z usług HTTP”). Serwer testowy mówi protokołem gadu i udaje obie usługi.
  Bramka dodatku zielona (71 testów jednostkowych, 18 z rdzeniem), scenariusz `gg` przechodzi. ☐ Prawdziwy
  serwer numerem testowym (lista z usługi, zmiany, katalog). ☐ Limit odpowiedzi `http-request` w programie
  (1 MiB) może nie pomieścić dużej listy z usługi (konto testowe: ok. 3800 kontaktów) – decyzja: wyższy limit
  dla listy albo odczyt porcjami.
- ✅ Dodatek 3.6: zdarzenia JSON serwera (`EVENT110` 0x84: rodzaj 2 = JSON, typ tekstowy w polu 4) rozdzielane
  według typu (`vegas/roulette_result`; inne – pomijane) i potwierdzane `ACK110` rodzaju 6 z polem „zrozumiane”
  (jak klient GG); serwer testowy wysyła zdarzenia i liczy potwierdzenia. ☐ Powiadomienia `notifications/*` –
  krok 4.

**Krok 1 – sam protokół (bez zmian API, od razu)**
- ✅ Dodatek 3.6: błędy zaproszeń do konferencji (0x47: identyfikator, numer, kod – 1, 2, 3, 16; 32 „już
  zaproszony” bez komunikatu) – komunikat programu (wiersza informacji w oknie pokoju wtyczka sieci nie ma);
  `SrvError` (0x9f) – potwierdzenie rodzaju 5 i błąd przy wysłanej wiadomości o tym numerze (inne – dziennik).
  ☐ numerem testowym: zaproszenie osoby bez wzajemnej znajomości (kod 16).
- ◐ Konferencje: ✅ tworzenie od razu z uczestnikami (0xb0, `rooms.rs`); ✅ usunięcie uczestnika (0x53, „Usuń z konferencji GG”
  w menu uczestnika, dodatek 3.24.0; ☐ numerem testowym), ✅ informacja „X dodał/usunął Y” z 0x9e (3.25.0, G4). Mała–średnia.
- ✅ Dodatek 3.6: odrzucenie DCC7 (0x20 → 0x22: nadawca, identyfikator, powód 6 – układ z klienta GG).
- ✅ Ustawienia prywatności konta (dodatek 3.16.0, 2026-12-16): polecenie „Prywatność konta GG…” na stronie
  dodatku – okno z wartościami z serwera (slot ustawień konta, biblioteka gadu `services::privacy`): stan i opis,
  wiadomości, odnośniki/zdjęcia/pliki od nieznajomych, potwierdzenia przeczytania; zapis tylko zmienionych pól
  (test `account_privacy_dialog`). Zamiast ustawień logicznych wtyczki – program nie ma akcji zmiany wartości pól
  ustawień przez wtyczkę, a stan żyje na serwerze. ☐ numerem testowym.
- ◐ Przeczytanie i usuwanie wiadomości (dodatek 3.16.0, 2026-12-16; API programu już było: `chat-read`,
  `message-ack` ze stanem `read`, `read-elsewhere`, `message-retract`, `retract-message`): „przeczytane” po
  otwarciu rozmowy (0x99, wcześniej), znacznik „przeczytana” przy własnej wiadomości (0xb1), rozmowa przeczytana
  w innym programie (0x9a), wiadomość usunięta przez nadawcę znika (0xb3 i zaległe z flagą 0x08000000), usunięcie
  własnej („Wycofaj”, `TEXT_DELETE` z `mid`/`cid` z potwierdzenia serwera; funkcja `retraction`). Test
  `read_markers_and_deleted_messages`. ✅ konferencje (0xb5/0xb6, dodatek 3.24.0, 2026-12-22);
  ☐ numerem testowym.
- ✅ Odbiór SMS z bramki GG (`SrvSms`) i wiadomości głosowych (`SrvMedia` – na razie wiersz „wiadomość głosowa
  (n s)” z odnośnikiem; odtwarzanie po kroku 2). Mała. ✅ wiadomości głosowe z Dysku GG – odtwarzacz w rozmowie
  (dodatek 3.13.0, niżej); ✅ SMS z bramki (dodatek 3.24.0): od numeru GG w rozmowie („SMS: …”),
  z telefonu jako powiadomienie; osobna rozmowa z oznaczeniem SMS – G7, dodatek 3.25.0. ☐ numerem testowym.

**Krok 2 – usługi z tokenem (po kroku 0)**
- ✅ Pliki przez Dysk GG: wysyłanie (`PUT /me/sfpfile/OUTBOX/<nazwa>` → `/me/publink` → odnośnik wiadomością),
  odbiór – nazwa, rozmiar i „Zapisz” z `attachments`; deklaracja `files`. Średnia. Zrobione w dodatku 3.11.0
  (prawdziwy serwer – 3.11.1), API 3 punkt 4.
- ✅ Dodatek 3.6: zalogowana strona konta – polecenie „Moje konto GG na stronie (zalogowane)…” (menu Program):
  `POST login.mpa.gg.pl/sessionToken/user,<numer>` z tokenem → `result.token` (sprawdzany: litery, cyfry,
  `-_.~`) → `open-url` `login.gg.pl/mobileauthorize?target=profile&code=…&userId=…`; adres statyczny
  `links.account` zostaje. Test: `services_account_page` (serwer testowy). ☐ numerem testowym.
- ✅ Własny awatar (decyzja użytkownika 2026-12-11). Program, API 3 (0.8.3): funkcja sieci `avatar`, zdarzenie
  `avatar-set` (`data` base64, `type`, `width`, `height`; `data: null` – usunięcie) z okna „Dostosuj swoje
  awatary” i edytora – obrazek sprawdzony jeszcze raz w sesji (rodzaj z sygnatury PNG/JPEG/GIF/WebP, do
  100 KiB), akcja `avatar-saved` tylko po `avatar-set` – program od razu pokazuje nowy obrazek (albo jego brak);
  błąd – `error`. Test `api3_own_avatar`; WTYCZKI.md, sdk.html. Dodatek 3.7: `PUT` obrazka (treść – sam
  obrazek, typ w `Content-Type`, jak klient GG) albo `DELETE` na `avatars.mpa.gg.pl/avatars/user,<numer>`
  z tokenem; typ i sygnatura sprawdzane także w dodatku. Testy `services_own_avatar`, `api3_own_avatar`
  (dodatek). ☐ numerem testowym.
- ✅ (dodatek 3.7, serwer testowy; ☐ numerem testowym – najpierw sam odczyt profilu, potem zapis jednego pola)
  Zapis własnej wizytówki z okna programu „Wizytówka” (decyzja użytkownika 2026-12-11 – „najpierw zapis
  wtyczki”, bezpiecznie): zmieniane tylko pola zmienione w oknie (pseudonim, imię, nazwisko, data urodzenia
  `RRRR-MM-DD`, miejscowość, telefon, e-mail, strona, zawód – względem danych, które okno dostało), przed
  zapisem zawsze `GET /persons/user,<numer>` i `PUT` całego profilu ze zmianami – `birth`, `labelSrc`, płeć,
  wykształcenie i pola nieznane przepisane bez zmian, pola liczone przez serwer pominięte; nieudany odczyt albo
  nieoczekiwany format – komunikat, bez zapisu. Program bez zmian (`vcard-set` już jest). Testy
  `services_own_vcard` (serwer testowy: nieedytowane i nieznane pola przechodzą bez zmian; 404 i zły format –
  bez `PUT`), `card_edits_only_changed_fields`, `person_is_read_whole_or_not_at_all`, `api3_vcard_set`.
- ◐ Wiadomości głosowe – pobranie i odtworzenie w oknie rozmowy (✅ dodatek 3.13 + program 0.8.7, odtwarzacz
  z `media`); 2026-12-13 po 0.8.8: odnośniki `www.gg.pl/dysk/…` pobierane
  z ciasteczkiem `<id>=1` – `cookie` w `media` (program 0.8.9, dodatek po 3.14.2), na prawdziwym serwerze
  sprawdzone `curl`em, w programie ☐ telefon; jeden dymek na plik z odnośnikiem i własny odtwarzacz z falką –
  ANALIZA „Jeden dymek i własny odtwarzacz”). **Wysyłanie** (zlecenie użytkownika 2026-12-12, po 0.8.7 / dodatek po 3.14.0): przycisk mikrofonu
  na pasku rozmowy (ikona `microphone`, rysunek własny) – kliknięcie nagrywa (licznik czasu, „×” przerywa, do
  10 min jak klient GG), drugie kliknięcie wysyła plik `<czas>.m4a` (AAC w MP4 jak klient GG; gdy system go
  nie nagrywa – Opus `.ogg`/`.webm`) przez `file_send` z `voice: true` → `file-send` z `voice` dla sieci
  wtyczki (test sesji w `hejka-wasm`, `plugin_voice_flag_only_for_recordings`); GG wysyła na Dysk GG
  z metadanymi `is_voice_message` (test `file_goes_through_gg_drive`); XMPP – zwykły plik (HTTP File Upload).
  Android – uprawnienia `RECORD_AUDIO`, `MODIFY_AUDIO_SETTINGS` (zgodę obsługuje Tauri). Linux: WebKitGTK ma
  domyślnie wyłączony dostęp do mikrofonu (wry go nie włącza) – **nowa zależność `webkit2gtk` 2.0.2 (MIT,
  tylko Linux, ta sama wersja i funkcja `v2_40` co w wry – bez drugiej kopii; decyzja użytkownika 2026-12-12)**:
  `app/src/mic.rs` w oknie rozmowy włącza strumienie mediów i przyjmuje tylko prośby o sam mikrofon (kamera,
  ekran – odmowa; test `only_microphone_is_allowed`); przycisk i tak ukryty, gdy widok nie ma `MediaRecorder`. ☐ Nagranie sprawdzone tylko kodem – mikrofonu
  pod Xvfb nie ma; Windows (WebView2 – systemowe pytanie o zgodę), Android i prawdziwy serwer GG – do
  sprawdzenia; ☐ czy klient GG odtworzy nagranie Opus (gdy system nie nagrywa AAC).

**Krok 3 – losowanie rozmówcy („Ruletka”, wzór: „Lucky Pick” klienta GG; po krokach 0 i 2 – wizytówka)**
- ✅ (dodatek 3.6, serwer testowy; numerem testowym ✅ od dodatku 3.7.1) Polecenie „Losuj rozmówcę GG…” – menu Program, a od
  2026-12-11 także menu słoneczka GG i arkusz menu telefonu (niżej, „Polecenia sieci w menu jej ikony”). Zrobione: okno kryteriów (pole wyboru płci, wiek
  od–do przycinany do 16–120, zapamiętane w danych dodatku – uprawnienie `storage`), żądanie z formularzem
  bez położenia, wynik ze zdarzenia (także gdy wyprzedzi odpowiedź HTTP), karta z „Rozmawiaj” (`open` chat),
  „Losuj ponownie”, „Dodaj do kontaktów” (`open` add-contact), komunikaty: limit (`appStatus` 201), konto
  zawieszone (202), za stara wersja (203), brak tokenu (401), brak dopasowania (30 s bez wyniku). Bez „Zgłoś”
  (✖, niżej). Testy `roulette_flow`, `services_roulette`. Pierwotny opis: Okno – akcja `dialog` (bez nowego API okien):
  kryteria (płeć: wszyscy / mężczyźni / kobiety; wiek od–do, 16–120; zapamiętane w ustawieniach dodatku),
  „Losuj”. Żądanie `POST vegas.mpa.gg.pl/roulettes/gg/pl:<numer>` (`gender`, `age_ranges[]`; **bez położenia** –
  odstępstwo od wzoru, prywatność), wynik przychodzi zdarzeniem `vegas/roulette_result` (krok 0): karta osoby
  (awatar, nazwa, wiek, płeć, miasto, opis, „o mnie”) z przyciskami „Rozmawiaj” (okno rozmowy, kontakt spoza
  listy), „Losuj ponownie”, „Dodaj do kontaktów”, „Zgłoś”. Komunikaty: brak dopasowania, limit losowań
  („Osiągnięto limit losowań…”), błąd. Średnia.
- ✅ Program 0.8.4 (zgłoszenie „Losowanie rozmówcy nie reaguje”, 2026-12-11): komunikaty wtyczki (`notify`) bez
  dymka (wyłączone dymki, Android bez zgody) i na ekranie telefonu – pasek komunikatu w oknie głównym (wcześniej
  wynik losowania na telefonie był tylko ikonką na pasku stanu); odrzucone `http-*` wtyczki – od razu
  `http-response` z błędem; odrzucone `dialog`/`open`/`open-url`/`save-file`/`open-file` – komunikat. Testy
  `api3_dialog`, `api3_http_request`, `api3_open_after_user_action`, `api2_program_to_plugin`,
  `plugin_popup_text_joins_title_and_text`; sprawdzone w oknie (Xvfb, dymki wyłączone) i na emulatorze (Android
  15, serwer testowy, bez sieci). ✅ Losowanie na prawdziwym serwerze (numer testowy, 2026-12-11, dodatek
  3.7.1): serwer przyjmuje żądanie bez położenia i bez reklam, `vegas/roulette_result` przychodzi, karta osoby
  się pokazuje. Błąd 3.7.0 („Nie znaleziono nikogo” przy każdym wyniku) – serwer podaje `uin` tekstem
  (ANALIZA); test `real_roulette` (ręczny) w repozytorium GG.
- ✅ Okno losowania z animacją i karta z awatarem (dodatek 3.8.0 + program 0.8.4, zlecenie użytkownika 2026-12-11;
  serwer testowy i test okna ✅, awatary wylosowanych na prawdziwym serwerze ☐). Program: okno wtyczki dostało
  `busy` (animacja z puli programu: `draw` – przewijające się sylwetki pod ramką, `wait` – koło; własna grafika
  CSS w barwach skórki, stoi przy ograniczeniu ruchu i wyłączonej „Animacji okien”), `keep` (okno zostaje po
  przycisku i czeka do 10 s z wyłączonymi przyciskami na następne okno wtyczki – podmiana w miejscu z płynnym
  wejściem) i `card` (nazwa, pary etykieta – wartość, `image` jako awatar albo sylwetka; na telefonie w kolumnie);
  obrazek okna do 256 KiB, także WebP. Dodatek: jedno okno – kryteria → animacja („Anuluj”: odpowiedź usługi
  pomijana) → karta (awatar z `avatars.gg.pl/<numer>/s,big` jak awatary kontaktów, HTTPS i zapasowo HTTP, bez
  tokenu; najwyżej 8 s, potem karta bez awatara) z „Rozmawiaj”, „Losuj ponownie” (znowu animacja), „Dodaj do
  kontaktów”; limit, brak dopasowania i błędy – w tym samym oknie z „Losuj ponownie” i „Zmień kryteria”. Przy
  okazji `notify` wtyczki sieci ponad jedno na sekundę nie przepada: kolejka do 8, ponad nią łączenie
  z ostatnim. Testy: `busy_keep_and_card`, `api3_dialog_keep`, `notify_queue_keeps_everything`,
  `dialog_keep_and_test_http` (program), `roulette_flow`, `card_avatar`, `services_roulette` (dodatek); test
  okna – scenariusz `gg` (serwer testowy z `--http`, program z `HEJKA_TEST_PLUGIN_HTTP` – tylko z osobnym
  katalogiem danych i adresem pętli zwrotnej, nie na Androidzie).
- ✅ Losowanie jak klient GG (libgadu-rs + dodatek po 3.13.0, zlecenie użytkownika 2026-12-12; serwer testowy ✅,
  prawdziwy serwer ☐): limit 40 s od startu (było 30 s od odpowiedzi), wynik tylko z `roulette_id` z odpowiedzi,
  `appStatus` tylko przy 403 (inny kod – „błąd <kod>”), 200 bez identyfikatora – błąd; ustawienie konta
  „wiadomości od nieznajomych” (`im_text_message`) odczytane przy otwarciu okna, wyłączone – pytanie
  „Zezwól”/„Odmów” przed losowaniem; karta osoby zablokowanej – wiersz „Blokada” (ANALIZA). Testy
  `roulette_like_gg_client`, `roulette_flow`, `services_roulette` (dodatek), `tracker`, `strangers_setting`
  (libgadu-rs).
- ✅ Własny profil przed losowaniem (wzór pokazuje „Twój profil”): „Mój profil…” w oknie losowania otwiera własną
  wizytówkę, kryteria zostają (dodatek 3.24.0, 2026-12-22).
- ✖ Zgłoszenie nadużycia (`nemesis.mpa.gg.pl/abuse-reports`) w menu kontaktu spoza listy i karcie losowania –
  pominięte (decyzja użytkownika 2026-12-11): adres jest w konfiguracji klienta GG, ale kod klienta go nie
  używa, więc formatu zgłoszenia nie znamy, a zgadywanie go na prawdziwej usłudze odpada.
- ✖ Reklamy i „monety” za reklamy (wzór: ograniczenie losowań w kliencie) – bez reklam; jeśli serwer sam liczy
  limit, pokazujemy jego komunikat. ✅ Serwer przyjmuje losowanie od programu bez reklam (numer testowy,
  2026-12-11; limitu przy trzech losowaniach nie było). ☐ Ile wiadomości do nieznajomych wolno bez GG Premium
  (`ggpremiumLimit`).

**Polecenia sieci w menu jej ikony (decyzja użytkownika 2026-12-11)**
- ✅ Program 0.8.3: polecenia wtyczki sieci z menu Program (np. „Losuj rozmówcę GG…”, „Moje konto GG na stronie
  (zalogowane)…”, „Aktywne sesje GG…”) także w menu ikony sieci na pasku stanu (między stroną konta
  a „Ustawienia konta…”, grupy jako podmenu) i w arkuszu menu nowego interfejsu telefonu – rząd przycisków pod
  stanami, gdy arkusz dotyczy konta tej sieci (jedyne konto albo wybrane); oba miejsca mają też „Zmień awatar…”
  dla sieci z funkcją `avatar` (okno „Wizytówka” – „Zmień awatar…” jak dla Jabbera; okno „Dostosuj swoje
  awatary” – „Zmień” i „Usuń” szare dla sieci bez `avatar`). Zrzuty `75a-menu-stanow-gg`,
  `77a-telefon-arkusz-gg` (scenariusz `gg` rozszerzony o arkusz telefonu).

**Krok 4 – historia i powiadomienia z serwera**
- ◐ Archiwum rozmów GG z serwera (`conversations.mpa.gg.pl`: ostatnie rozmowy, wiadomości, wyszukiwanie,
  usuwanie) – pobranie do archiwum Hejki (bez duplikatów, wg `mid`) przy pierwszym połączeniu i na żądanie
  („Pobierz historię z serwera GG…”). Wymaga w programie akcji wtyczki „dopisz do archiwum” (granica + test).
  Średnio-duża. ✅ 2026-12-22 (dodatek 3.24.0, biblioteka gadu `services::archive`): starsze wiadomości rozmowy
  i konferencji po przewinięciu na górę, po 20, przez istniejącą funkcję `history` – bez zmian w programie.
  ✅ 2026-12-22 (dodatek 3.25.0, `src/archive_tools.rs`): „Archiwum GG…” w menu kontaktu – wyszukiwanie, pobranie
  całej historii rozmowy (program od 0.9.21, który rozpoznaje własne wiadomości po treści i czasie –
  `KnownIds::take_own`), usunięcie rozmowy z serwera po osobnym pytaniu; „Pobierz historię rozmów z serwera GG…”
  na stronie dodatku – wszystkie kontakty. Bez konferencji i bez pobierania przy pierwszym połączeniu (tylko na
  żądanie). ☐ numerem testowym – zwłaszcza układ odpowiedzi wyszukiwania i usunięcia.
- ✅ Centrum powiadomień GG (zdarzenia `notifications/*`) → powiadomienia programu – zrobione w dodatku 3.12
  („Pozostałe powiadomienia GG”, wyżej).
- ✅ Zaproszenia do kontaktów (`invitations.mpa.gg.pl`: wysłanie, przyjęcie, odrzucenie) – zgodnie z nagłówkiem
  rozmowy z nieznajomym („Dodaj bez zaproszenia”). Średnia. Zrobione: „Dodaj i zaproś” (dodatek 3.10), przyjęcie
  i odrzucenie zaproszeń od innych (3.11.2, prawdziwy serwer ✅); po 3.13.0 (2026-12-12) jak klient GG: odmowy
  z kodem `systemCode` (4, 6, 21, 24, 26 – tygodniowy limit z GG Premium), dodanie numeru tylko po sprawdzeniu
  w katalogu (404 – „Nie ma takiego numeru w sieci GG”), limit 9990 wpisów listy (testy
  `stranger_is_added_and_invited`, `typed_name_kept_and_directory_timeout_adds_with_number`). API wtyczek
  (zlecenie użytkownika 2026-12-12): „Zaproś do znajomych” w menu kontaktu z listy (potwierdzenie w dodatku)
  i pole „Wyślij zaproszenie” w oknie „Dodaj kontakt” (`contact-add` z `invite`; testy
  `add_with_invite_is_checked`, `stranger_is_added_and_invited`, zrzut `77n-dodaj-kontakt-zaproszenie`).
  Na prawdziwym serwerze ☐.
- ◐ Galeria zdjęć profilu kontaktu (tylko odczyt) w oknie „Wizytówka”. Stan 2026-12-16: biblioteka gadu ma
  żądania (`gallery_list`), ale klient GG czyta odpowiedź przez nieopisany model, a okno „Wizytówka” nie ma
  miejsca na zdjęcia z wtyczki – potrzebny format odpowiedzi (numer testowy) i pole `photos` w akcji `vcard`
  (zmiana API). Nie zrobione. 2026-12-22: biblioteka czyta listę zdjęć (`parse_gallery`), dodatek 3.25.0
  pokazuje ją w oknie „Wizytówka” (G6). ☐ prawdziwa odpowiedź (numer testowy).

**Poza zakresem (✖, powód):** gry P2P i aplikacje zewnętrzne (`UserApp`), radio i muzyka, GIF-y (klucz
usługi zewnętrznej klienta), reklamy, GG Premium i płatności, potwierdzenie telefonu, eksport książki
adresowej telefonu (dane osób trzecich), rejestracja przez SMS w programie (zostaje strona), wideokonferencje
(`vc.gg.pl` – najwyżej odnośnik), mobilny wariant logowania (obecne działa).

**„GG12” (zlecenie użytkownika 2026-12-22)** – robocza nazwa powyższego rozszerzonego zestawu w bibliotece gadu
i dodatku; protokół sieci to nadal GG 11. Dodatek 3.24.0 i biblioteka: scalone do `main` 2026-12-22; wymaga
programu 0.9.10 (starszy nie zna `image-album`; opis paczki sprawdzony rdzeniem 0.9.8, 0.9.10 i 0.9.20).
Dodatek 3.25.0 (2026-12-22) używa G4, G6, G7 i G8, gdy program je ma (`host.http_max`, od 0.9.21);
w starszym działa jak 3.24.0, bez pobierania całej historii.

**Decyzje użytkownika przed startem:** (1) akcja `http-request` w API 3 (krok 0) – zgoda; (2) cofnięcie „✖ awatar
i wizytówka – OAuth”; (3) losowanie bez położenia; (4) pobieranie historii z serwera do archiwum – domyślnie
włączone czy na żądanie; (5) test kroków 2–4 numerem testowym (losowanie pokazuje cudze profile, wiadomości do
wylosowanych – tylko ręcznie przez użytkownika).
Decyzje z 2026-12-11: (1) i (2) – zgoda; (3) – bez położenia; (4) – historia tylko na żądanie (polecenie).

**Do sprawdzenia numerem testowym (dodatek 3.6, program 0.8.3; za zgodą użytkownika):** (a) po zalogowaniu przychodzi
`IMTOKEN`, „Moje konto GG na stronie (zalogowane)…” otwiera stronę profilu bez hasła; (b) „Losuj rozmówcę GG…”:
kryteria, czy serwer przyjmuje losowanie bez położenia i bez reklam, karta osoby, „Rozmawiaj” (okno rozmowy
z kimś spoza listy – wiadomość wysyła tylko użytkownik), „Losuj ponownie” do komunikatu limitu (treść
`appStatus`), „Dodaj do kontaktów”; (c) potwierdzenia `EVENT110` – czy serwer przestaje powtarzać zdarzenia;
(d) zaproszenie do konferencji kogoś bez wzajemnej znajomości (kod 16); (e) plik ze starego GG (DCC7) –
nadawca dostaje odmowę.

### Przepisanie dodatku GG na API 2 ✅ (zlecenie użytkownika 2026-12-09; sprawdzenie w sieci GG – ☐ numerem testowym)

Do 2026-12-09 wtyczki protokołowe (WASM) miały tylko `"api": 1` (`hejka-wasm` `sandbox::API`, `hejka-gg`
`abi::API`, `hejka-theme::plugin` `PROTOCOL_API`), a API 1 wtyczek protokołowych zna tylko połączenie, całą listę
kontaktów, stany, wiadomości i stan pisania. Braki z listy wyżej (edycja listy, prośby o dodanie, blokowanie, „Niewidoczny”,
wiadomości z innego programu, awatary, katalog) wymagają nowych zdarzeń i akcji – dodajemy je jako **API 2 wtyczek
protokołowych** i przepisujemy na nie dodatek GG. Kolejność:

1. ✅ **Host WASM obsługuje API 1 i 2** (`crates/hejka-wasm`, `hejka-theme::plugin`): wersja z `addon.json`
   modułu, wiadomości do modułu w jego wersji (jak dla wtyczek JS), API 1 bez zmian (starsze paczki GG działają);
   nowe zdarzenia i akcje – tylko dla `"api": 2`. Testy obu wersji.
2. ✅ **Protokół wtyczek protokołowych API 2** (szczegóły – etap 8, „API wtyczek protokołowych”) (opis – `docs/WTYCZKI.md` § „Wtyczki protokołowe (WASM)”, witryna
   `docs/sdk.html`); każda nowa akcja z limitami sprawdzanymi w rdzeniu i testem:
   - program → wtyczka: zmiany listy z okien programu (`contact-add`, `contact-remove`, `contact-update` – nazwa
     i grupy, `contact-block`), odpowiedź na prośbę o dodanie (`auth-reply`), `set-status` z `invisible`,
     `settings` i `command` (pola ustawień i polecenia wtyczki protokołowej – dziś ☐ w etapie 8);
   - wtyczka → program: zmiana jednego kontaktu bez wysyłania całej listy (`roster-update`, `roster-remove`),
     prośba o dodanie (`auth-request` – to samo okno co dla Jabbera), `message` z `sent` (wiadomość wysłana
     z innego programu na tym samym koncie – do okna rozmowy i archiwum jako własna) i `time` (wiadomości
     zaległe), `avatar` (obrazek sprawdzany przez rdzeń: format, rozmiar), wspólne akcje API 2, które mają sens
     w rdzeniu (`notify`, `storage-get`/`-set`, `log`; `http-get` z listą hostów – awatary i katalog przez HTTPS).
3. ✅ **Dodatek GG na API 2** (repozytorium `Hejka-GG`): `abi.rs` i `addon/addon.json` na `"api": 2`, wersja dodatku 2.0;
   dotychczasowe funkcje bez zmian zachowania (testy `hejka-gg` i scenariusz okna GG – zielone przed dalszymi
   krokami).
4. ✅ **Nowe funkcje GG na API 2**, każda z obsługą w `hejka-gg-testserver` i testem: edycja listy kontaktów na
   serwerze (dodawanie, usuwanie, nazwa, grupy), blokowanie, „Niewidoczny”, wiadomości wysłane z innego programu na
   tym samym numerze, wiadomości zaległe z czasem (testy klienta i `api2_list_blocking_invisible_and_own_messages`
   w wykonawcy wtyczek); katalog publiczny (`PUBDIR50`) i awatary (`USER_DATA`, `avatars.gg.pl`) – dodatek 2.1,
   test `api2_directory_and_avatar_hints`; ✖ prośby o dodanie (GG ich nie ma). Działanie katalogu i awatarów
   w prawdziwej sieci GG – ☐ numerem testowym (punkt 5).
   Format pakietów – jak dotąd z opisu libgadu (do czytania, kod nieprzenoszony).
5. ◐ **Dokumentacja i sprawdzenie:** ✅ `docs/WTYCZKI.md` (tabele API 2 WASM), `docs/ANALIZA.md` § „Sieć GG”, stan
   punktów wyżej w tym etapie; ✅ test okna GG (scenariusz „gg”: lista, menu stanów z „Niewidoczny” – stan
   dochodzi do serwera, rozmowa, katalog w oknie wyszukiwania); ☐ sprawdzenie na prawdziwym serwerze GG – nadal
   tylko numerem testowym od użytkownika (także katalog i awatary).

### Dokończenie etapu bez nowego API (dodatek 2.2, 2026-12-10) ✅

Funkcje GG, które mieszczą się w API 2 (polecenia, ustawienia i powiadomienia wtyczki protokołowej), wzór – karty
„Ogólne” i „Aktywne sesje” ustawień wtyczki GG z AQQ 3.0 (`TfrmSets.lng` wtyczki `GGNet`) i jej akcja „Tylko
dla znajomych”:

- ✅ ustawienie „Pokazuj odnośniki od nieznajomych” (domyślnie wyłączone): w wiadomościach od numerów spoza listy
  adresy stron zastąpione dopiskiem;
- ✅ ustawienie „Powiadomienie o pisaniu” (domyślnie włączone): wyłączone – dodatek nie wysyła stanu pisania;
- ✅ ustawienie „Stan widoczny tylko dla znajomych” (flaga stanu GG `FRIENDS_MASK` przy logowaniu i zmianie stanu);
- ✅ aktywne sesje (pakiety `MULTILOGON_INFO` / `MULTILOGON_DISCONNECT`): polecenia „Aktywne sesje GG” (lista
  w powiadomieniu – zastępczo; od dodatku 3.1 okno wtyczki z tabelą, API 3 niżej) i „Wyloguj inne sesje GG”.

Testy klienta w `Hejka-GG` (`settings_strangers_typing_and_friends`, `friends_only_after_login`,
`active_sessions_list_and_logout`), serwer testowy z innymi sesjami (`TestServer::sessions`); ☐ sprawdzenie
w sieci GG numerem testowym; paczka `gg-2.2.hjk` – przy następnym wydaniu (`tools/build.sh` repozytorium GG).

### Rozbudowa API wtyczek protokołowych – API 3 (dla reszty etapu 9) ◐

Reszta etapu wymaga nowych zdarzeń i akcji w rdzeniu – jak przy API 2: **wersja 3** w `addon.json`, host obsługuje
1–3, nowe wiadomości tylko dla `"api": 3`, każda z granicą danych w `hejka-wasm` i testem na wtyczce „Przekaźnik”
(`crates/hejka-net-demo`); opis – `docs/WTYCZKI.md`, witryna `docs/sdk.html`. Kolejność (każdy punkt – osobny
commit w programie, potem w `Hejka-GG`):

1. ✅ **Okna dialogowe wtyczki** (potrzebne do 2–5; 2026-12-10 program ✅ – `PROTOCOL_API` 3, host 1–3,
   `hejka-wasm` `session/dialog.rs`, okno `plugin-dialog.html`, test sesji `api3_dialog` i scenariusz zrzutów
   `siec-wtyczki` z „Przekaźnikiem” i `tools/relay-peer.py`; część GG ✅ 2026-12-11 – dodatek 3.1: okno
   „Aktywne sesje GG…” z tabelą (program, adres, czas logowania), odświeżane nową listą z serwera, „Tak” –
   wylogowanie innych; zaproszenie do konferencji – pytaniem programu, pkt 2. Decyzje: zamknięcie
   okna ✕/Escape = `cancel` z pustymi polami; drugi `dialog` z tym samym `request` odświeża okno, z innym –
   odrzucony do odpowiedzi albo nowej akcji `dialog-close`; okna kilku kont czekają w kolejce jednego okna
   programu (do 16); pole hasła nie dostaje `value` od wtyczki; okno nie wymaga uprawnienia – jak polecenia,
   jest pod kontrolą programu i użytkownika): akcja `dialog` (`request`, `title`, `text`, przyciski
   z listy stałych – `ok`, `cancel`, `yes`, `no`, `accept`, `reject`; opcjonalnie `fields` – pola tekstowe
   i hasła z etykietą i limitem, `image` – obrazek PNG/JPEG/GIF do 64 KiB, np. kod z obrazka; `table` – kolumny
   i do 100 wierszy) i zdarzenie `dialog-reply` (`request`, `button`, wartości pól). Okno programu w stylu skórki,
   bez HTML wtyczki (rdzeń składa okno z danych, tekst ze znakami ucieczki), najwyżej jedno okno wtyczki naraz na
   konto. Dla GG: **lista aktywnych sesji** (tabela: adres, program, czas logowania; przycisk „Wyloguj”) – wzór
   karta „Aktywne sesje”, i zapytanie o zaproszenie do konferencji. Poprawka 2026-12-16 (telefon, dodatek
   Discord): odpowiedź z okna idzie do sesji konta także w trakcie łączenia (`Net::send_session`) – okna
   logowania wtyczki pojawiają się, zanim konto jest połączone; wcześniej odpowiedź przepadała, a każde
   następne okno było odrzucane („okno wtyczki już jest otwarte”). Test `session_commands_reach_connecting_account`,
   sprawdzone na emulatorze (ANALIZA „Odpowiedź z okna wtyczki w trakcie łączenia”). Druga poprawka tego dnia:
   okno wtyczki zamknięte przez wtyczkę i od razu otwarte następne – następne nie dostaje już „Anuluj” (telefon:
   `view-close` od rdzenia nie wraca jako `view_closed`; komputer – znacznik zamknięcia przez program), test
   `closing_window_cancels_only_user_close`.
2. ✅ **Konferencje (pokoje) w sieci wtyczki** (2026-12-10 program ✅; część GG ✅ 2026-12-11 – dodatek 3.2, `rooms.rs` repozytorium GG; konferencje sprzed zalogowania otwierają się dopiero przy nowej wiadomości – `hejka-wasm` `session/rooms.rs`, test
   sesji `api3_rooms`, polecenie „Konferencja <sieć>…” w menu kontaktu i kilku kontaktów, zaproszenie jako
   pytanie bez okna dołączania, zrzut 84f scenariusza `siec-wtyczki`; w listach programu (widok „Powiadomienia”,
   ostatnie rozmowy, zaproszenia, zamknięte zakładki) nazwa „Konferencja <sieć>: <uczestnicy>” zamiast numeru
   (2026-12-11, `net::room_list_name`, test, zrzut 84f2). Decyzje: zamiast osobnego
   `protocol.rooms` – lista `protocol.features` z `rooms` (ta sama lista posłuży punktom 3, 4 i 6); identyfikator
   konferencji nadaje sieć, więc `room-create` niesie tylko uczestników, a okno pokoju otwiera się po
   `room-joined`; wysłaną wiadomość program pokazuje od razu jako własną (sieci jak GG jej nie odsyłają);
   wyjście z konferencji = zamknięcie karty, powrót tylko z nowego zaproszenia; temat, konfiguracja
   i uprawnienia pokoju – komunikat w oknie. Część GG w `Hejka-GG`: `features: ["rooms"]`, pakiety
   `CHAT_*` – `room-create` → nowa konferencja z listą numerów, `room-send`, `room-invite`, `room-leave`,
   `room-invite-reply`; z sieci `room-joined` (identyfikator konferencji GG jako `room`), `room-participant`,
   `room-message`, `room-left`, `room-invitation` – albo od razu `room-joined`, gdy ustawienie „Nie dołączaj
   automatycznie do konferencji GG” jest wyłączone) – `protocol.features: ["rooms"]`; pokój wtyczki to pokój programu pod
   adresem `<pokój>@rooms.<domena>` w istniejących oknach czatu (okno pokoju, lista uczestników, archiwum).
   Program → wtyczka: `room-create` (`participants` – loginy, do 100), `room-send` (`room`, `body`),
   `room-invite` (`room`, `id`), `room-leave` (`room`), `room-invite-reply` (`room`, `accept`). Wtyczka → program:
   `room-joined` (`room` – identyfikator jak `id`, `title`, `participants`), `room-participant` (`room`, `id`,
   `present`), `room-message` (`room`, `from`, `body`, `time`/`sent` jak w `message`), `room-left`,
   `room-invitation` (`room`, `from` – program pyta użytkownika, chyba że ustawienie wtyczki mówi inaczej). Dla GG:
   pakiety `CHAT_*` GG 11 (opis z libgadu), ustawienie „Nie dołączaj automatycznie do konferencji GG” (wzór
   AQQ 3.0), polecenie „Konferencja GG” w menu kontaktu i programu.
3. ✅ **Obrazki w wiadomościach** (2026-12-10 program ✅; część GG ✅ 2026-12-11 – dodatek 3.3, `images.rs` repozytorium GG: wiadomość czeka na obrazki do 20 s, suma CRC32 i rodzaj sprawdzane, własne obrazki odsyłane po 4 porcje bez potwierdzenia jak w libgadu – funkcja `images` w `protocol.features`, `hejka-wasm`
   `session/images.rs`, test sesji `api3_images`, zrzut 84g scenariusza `siec-wtyczki`. Decyzje: obrazki
   przychodzą bez pytania, więc program trzyma je w katalogu danych (`obrazki/<SHA-1>.<rozszerzenie>`, jak
   awatary – bez zaśmiecania folderu odebranych i bez nazw od nadawcy), nie w folderze pobranych; znacznik
   w treści zamienia rdzeń na tę nazwę, a znacznik bez obrazka staje się tekstem `[obrazek …]` (rozmówca nie
   wstawi cudzego pliku); zły obrazek odrzuca całą wiadomość; wysyłka – forma „Obrazek” okna „Forma doręczenia”,
   wiersz rozmowy ze znacznikiem i kopią obrazka; archiwum pokazuje znacznik tekstem. Część GG
   w `Hejka-GG`: `features` z `images`, obrazki GG 11 – `<img name>` w treści → znacznik, prośba o obrazek
   i odpowiedź z danymi (pakiety `IMAGE_REQUEST`/`IMAGE_REPLY`) → `images` w `message`; `send-image` → obrazek
   w wiadomości GG z odpowiedzią na prośbę odbiorcy) – wtyczka → program: `message` z `images` (`[{name, type, data}]` – do 4 na
   wiadomość, do 1 MiB każdy, PNG/JPEG/GIF/WebP sprawdzane przez rdzeń jak awatary; w treści znacznik
   `{image:<name>}` zamieniany przez okno rozmowy na obrazek z pliku pobranych); program → wtyczka:
   `send-image` (`to`, `name`, `type`, `data`) z przycisku obrazka w oknie rozmowy (dziś „Ta sieć nie obsługuje
   wysyłania plików”). Dla GG: obrazki w treści GG 11 (`<img name>`, prośba i odpowiedź z obrazkiem).
4. ◐ **Przesyłanie plików** (2026-12-10 program ✅; część GG ◐ 2026-12-12 – **wysyłanie** ✅ w dodatku (funkcja `files`): jak klient GG – `PUT` do `OUTBOX` Dysku GG z treścią z programu (`http-request` z `file`), publiczny odnośnik (`/me/publink`), odnośnik wiadomością; kroki z biblioteki gadu `services::drive`; testy `file_goes_through_gg_drive` i w hoście programu `api3_file_through_gg_drive`, serwer testowy z Dyskiem GG; odebrane załączniki Dysku GG – w rozmowie nazwa, rozmiar i odnośnik (dodatek 3.11.0); ◐ 2026-12-12 obrazki i wiadomości głosowe z Dysku GG pokazane w rozmowie (obrazek / odtwarzacz) – `media` w akcji `message` (program 0.8.7, test sesji `api3_message_media`), dodatek 3.13 podaje `directDownloadLink` (test `voice_and_images_go_to_the_program`); ☐ prawdziwy serwer: host i dostęp `directDownloadLink` niesprawdzone (dodatek zakłada `drive.gg.pl` / `*.mpa.gg.pl`); odebrane przez `file-offer` obrazki i nagrania (do 16 MiB) też w rozmowie – zrzut 84h2; ✅ pobieranie w programie (`file-offer`, 2026-12-19): API – `http-request` z `save` (od 0.9.14) zapisuje treść odpowiedzi 2xx wprost do przyjętego odbioru (bez limitu 1 MiB, wynik `saved`/`complete`; test `api3_http_request_saves_to_file`), dodatek GG 3.22.0 zgłasza pliki i filmy z załączników z rozmiarem i wznawia przerwane pobranie z `Range` (test `drive_files_are_offered_and_saved_by_the_program`); ☐ prawdziwy serwer; ✅ prawdziwy serwer (numer testowy, 2026-12-12, test `real_drive_and_notices`): Dysk GG wymaga `User-Agent` w formacie klienta GG (`GG-Android/4.39.16 (OS;…) (HWD;…)`, z prawdziwym systemem) – program 0.8.6 przepuszcza `User-Agent` w `http-request`, dodatek 3.11.1; ścieżka z `X-Gged-Target-Path` dekodowana (libgadu-rs); odnośnik `www.gg.pl/dysk/…` działa – funkcja `files` w `protocol.features`, `hejka-wasm`
   `session/files.rs`, test sesji `api3_files`, zrzut 84h i odebrany plik w scenariuszu `siec-wtyczki`.
   Decyzje: XMPP w Hejce nie ma okna zgody na transfer (pliki przez serwer, Jingle ☐), więc pytanie
   „Przyjęcie pliku” (Przyjmij / Odrzuć – wzór `frmTransferAuth`) jest w oknie głównym, a transfer od razu na
   liście „Transfery plików”; porcje odbioru – do pliku tymczasowego w katalogu danych, po `file-done` – do
   folderu odebranych (jak pobranie z odnośnika, wolna nazwa); wysyłka – forma „Plik” okna „Forma doręczenia”,
   porcje na prośbę wtyczki (`file-next` → `file-read`); przerwanie – nowe zdarzenie `file-cancel` w obie
   strony programu; numery transferów: wtyczka poniżej 2³¹, program od 2³¹; do 8 transferów, do 1 GiB. Zostaje
   część GG w `Hejka-GG`: `features` z `files`, przesyłanie plików GG 11 przez serwer sieci (pakiety
   `GG112TransferInfo*` z punktu niżej) – sposób ustalić z opisu libgadu i numerem testowym; dane mapuje dodatek
   na `file-offer`/`file-data`/`file-done` i z `file-read` na wysyłkę) – wtyczka → program: `file-offer` (`transfer`, `from`, `name`, `size` do limitu
   z ustawień programu), `file-data` (`transfer`, `data` base64 do 64 KiB – rdzeń zapisuje do pliku
   tymczasowego, po `file-done` – zapis atomowy w katalogu pobranych), `file-done`, `file-error`; program →
   wtyczka: `file-accept`/`file-reject` (okno przyjmowania pliku jak dla XMPP), `file-send` (`transfer`, `to`,
   `name`, `size`) i `file-read` w odpowiedzi na prośbę wtyczki `file-next` (porcje do 64 KiB – wtyczka nie
   dostaje ścieżki). Dla GG: przesyłanie plików GG 11 (`GG112TransferInfo*` – przez serwer sieci, sposób
   do ustalenia z opisu libgadu i numerem testowym).
5. ◐ **Zmiana hasła i własny profil** (2026-12-10 program ✅: akcja `account-password`, test sesji
   `api3_account_password`; decyzja – „potwierdzenie użytkownika” to wpisanie hasła w polu hasła okna
   wtyczki i zatwierdzenie go `ok`/`yes`/`accept`: sesja przyjmuje tylko takie hasło, raz; część GG ☐ – usługa zmiany hasła GG niesprawdzalna bez numeru testowego) – przez `dialog` z polami (stare, nowe hasło, kod z obrazka); zmiana hasła
   konta wtyczki zapisuje nowe hasło w magazynie haseł programu akcją `account-password` (tylko dla konta tej
   sesji, po potwierdzeniu użytkownika). Dla GG – czy usługa zmiany hasła i kodu z obrazka jeszcze działa,
   sprawdzić numerem testowym; jeśli nie – ✖ z odesłaniem do strony konta (`protocol.links.account`), jak
   AQQ 3.0 robiło z awatarem („zmiana awatara jest możliwa tylko przez serwis WWW”). Własny awatar GG – tylko
   przez stronę konta (✖ w programie: API sieci wymaga OAuth kluczy oficjalnego klienta).
6. ✅ **Braki względem SDK wzoru** (2026-12-10 program ✅; część GG ✅ 2026-12-11 – dodatek 3.0: funkcje, `gg:`, `copy`, limity, potwierdzenia, wizytówka z katalogu; zapis własnej – komunikat ze stroną konta; prośby o uwagę GG 11 nie ma; program: `send-message` z `id`, `message-ack`, `message-error`,
   `attention` w obie strony – test sesji `api3_acks_and_attention`; wizytówka kontaktu `vcard-get`/`vcard` –
   test `api3_vcard`, zrzut 84d scenariusza `siec-wtyczki`; decyzja: `message-error` na razie jako
   komunikat programu, bo okno rozmowy nie ma błędów przy pojedynczej wiadomości – do zmiany razem z nimi;
   `protocol.limits` – test `api3_description_limit`, `message_limit_of_network`, zrzut 84e (decyzja: zbyt
   długiej wiadomości program nie wysyła i zostawia tekst w polu z komunikatem zamiast przycinać – przycięcie
   zmieniałoby treść bez wiedzy piszącego; opis stanu przycina, jak opis za długi dla XMPP);
   `protocol.features` z `vcard`, `typing`, `blocking` (menu kontaktu sieci – szara „Wizytówka”, „Zablokuj”
   i zapytania XMPP z „Więcej”; sesja: bez `vcard` – od razu pusta wizytówka, bez `typing` – stan pisania nie
   idzie do wtyczki, bez `blocking` – komunikat), zapis własnej wizytówki `vcard-set`/`vcard-saved` (bez `vcard`
   własna wizytówka sieci – tylko do odczytu; okno pokazuje `login.label` zamiast „Jabber ID”, bez „Zmień
   awatar”) – test sesji `api3_features_vcard_typing_blocking`; `protocol.uri` – odnośniki `<schemat>:<login>`
   i `?add` w rozmowie, z argumentów i z systemu (`links.rs`, test `network_addresses_from_plugins`;
   rejestracja w „Powiązaniach” razem z `xmpp:`; Android ✖ – schemat w stałej konfiguracji pakietu);
   `protocol.copy` – „Kopiuj → <login.label>”; wyciszenie po połączeniu – bez zmian w kodzie: konta wtyczek
   idą tą samą drogą co XMPP (`account_online` – ciche powiadomienia przez 10 s, dźwięki co 2 s); import/eksport
   – okno „Import/eksport” działa na konta wtyczek przez ogólne polecenia listy (`contact-add`, API 2), import
   z formatu sieci – poleceniem wtyczki i `dialog`. Decyzje: `typing` i `blocking` w API 3 trzeba podać
   (API 1–2 – bez wpisu, jak dotąd); w API 3 bez `vcard` „Wizytówka” jest szara. Część GG w `Hejka-GG`:
   `features` (`vcard` – katalog `PUBDIR50` jako wizytówka, `typing`, `blocking`; zapis własnej wizytówki GG –
   od dodatku 3.7 przez usługę katalogu, krok 2 „Rozbudowy dodatku GG”), `"uri": "gg"`, `"copy": "login"`) (przegląd 2026-12-10, `docs/ANALIZA.md` „SDK wzoru a API Hejki”):
   `send-message` z `id` i akcje `message-ack` (`id`, `delivered`/`read` – znaczniki doręczenia jak dla XMPP)
   oraz `message-error` (`id`, `text` – błąd przy wiadomości w oknie rozmowy; wzór `AckMsg`, `System/Error`);
   `protocol.limits` (`message`, `description` – okno rozmowy i okno opisu przycinają; wzór `MaxMsgLength`,
   `MaxStatusLength`); `protocol.features` (pliki, obrazki, pokoje, wizytówka, pisanie, blokowanie – menu
   i przyciski wyszarzone z góry zamiast komunikatu po fakcie; wzór `Query`, `OnlineCheck`); wizytówka kontaktu
   sieci – zdarzenie `vcard-get`, akcja `vcard` (wzór `ResVCard`); `attention` w obie strony; `protocol.uri`
   (schemat odnośników sieci, np. `gg:` → nowa rozmowa albo dodanie kontaktu, rejestracja jak `xmpp:`; wzór
   `Perform/CopyData`) i `protocol.copy` („Kopiuj adres” – login bez domeny; wzór `Clipboard/JID`); sprawdzić
   wyciszenie zmian stanu po połączeniu dla kont wtyczek (wzór `OnConnect/Silence`). Import/eksport listy sieci
   (wzór `GetImpExp`) – poleceniem wtyczki i `dialog`, bez osobnej usługi.
7. ✅ **Pliki użytkownika** (2026-12-11, program 0.8.3; część GG ✅ – dodatek 3.5, import i eksport listy GG):
   akcje `save-file` (tekst do 4 MiB w pliku wybranym w oknie „Zapisz jako”) i `open-file` (wybór pliku
   w oknie „Otwórz”), zdarzenia `save-file-reply` / `open-file-reply` (treść UTF-8 jako `text`, inne kodowanie –
   `data` w base64). Granica w `hejka-wasm` `session/userfile.rs`: tylko do 60 s po poleceniu użytkownika
   (`command`), jedno okno na polecenie i jedno naraz, odpowiedź tylko na czekającą prośbę, nazwa oczyszczona,
   limit pliku i wiadomości (limity wiadomości wtyczki 2 → 6 MiB); program (`app/src/userfile.rs`) – okno
   systemu, zapis atomowy, Android – dokumenty `content://` (`writeContent`, nowe `readContent`). Test sesji
   `api3_user_files`, test GG `api3_export_erase_import`; ☐ okno systemu sprawdzone tylko testem jednostkowym
   (zrzuty pod Xvfb nie rysują menu – osobna usterka środowiska testu), ☐ Android – na telefonie.
8. ✅ **Przeczytanie rozmowy** (2026-12-12, program 0.8.5): zdarzenia `chat-read` (`to`) i `room-read` (`room`,
   tylko konferencja, w której jesteśmy) – gdy karta jest wybrana w aktywnym oknie, przy „Oznacz jako
   przeczytane” i „Oznacz wszystkie jako przeczytane”; polecenie `Command::MarkRead` (sesja XMPP je pomija –
   znacznik XEP-0333 idzie osobno, według ustawienia). Potrzebne GG: serwer GG 11 trzyma nieprzeczytane i wysyła
   je przy każdym logowaniu, dopóki klient nie potwierdzi `MESSAGE_READ`. Test sesji `api3_acks_and_attention`
   i `api3_rooms`. Część GG – dodatek: potwierdzenie do ostatniej odebranej wiadomości rozmowy.
9. ✅ **Lista pokoi sieci w widoku „Czaty”** (2026-12-14, program 0.9.3; decyzja użytkownika – wariant
   „foldery w liście”, jeden wzór listy pokoi dla Jabbera i sieci dodatków): funkcja `room-list`
   w `protocol.features` (wymaga `rooms`), zdarzenia `room-list` (`request`, `folder`) i `room-join` (`room`),
   akcja `room-list` (`request`, `items` – foldery i pokoje z kategorią, liczbą i tematem – albo `error`).
   Sesja udaje usługę pokoi `rooms.<domena>` (`session/room_list.rs`, test `api3_room_list`), widok „Czaty” –
   grupy „Jabber”/„Sieci dodatków”, foldery (węzły disco, także Jabbera), ścieżka „⬑”, nagłówki kategorii,
   wejście bez okna dołączania; zrzuty 85a–85e scenariusza `siec-wtyczki`. Dodatki: ✅ Discord, ✅ IRC, ✅ GG
   (znane konferencje). ☐ Telefon – sprawdzenie na urządzeniu.
10. ✅ **Przeczytane w innym programie** (2026-12-14, program 0.9.3): akcja `read-elsewhere` (`from` albo
   `room` – tylko konferencja, w której jesteśmy) → zdarzenie sesji `ReadElsewhere`; model zeruje licznik karty
   i listy ostatnich (bez zwrotnego `chat-read`), okno rozmów odświeża karty. Testy `api3_acks_and_attention`,
   `api3_rooms`, `read_elsewhere_clears_unread_once`. Dodatki: ✅ Discord (`MESSAGE_ACK`), ✅ GG (3.16.0,
   `read-elsewhere`), IRC – ☐.
11. ✅ **Strefa czasowa dla wtyczek** (2026-12-14, program 0.9.3): `start` → `host.utc_offset` (minuty od UTC,
   przycięte do UTC−14…+14) – daty z sieci w czasie lokalnym (Discord `<t:…>`). Test `start_gives_host_utc_offset`.
12. ✅ **Powiadomienia z sieci wtyczek** (2026-12-14, program 0.9.3): wtyczka protokołowa API 3 może prosić o `news`
   i wysyłać `news-source`/`news-item` (sprawdza je program, jak dla JS – `PluginHost::news`). Testy
   `api3_news_to_program`, `protocol_news_from_api3`. Dodatki: ✅ Discord (wzmianki z kanałów spoza pokojów).
13. ✅ **Pobieranie porcjami** (2026-12-14, program 0.9.3): `http-request` przyjmuje nagłówek `Range` (jeden
   przedział `bytes=od-[do]`), odpowiedź przekazuje `Content-Range` – plik większy niż 1 MiB (limit odpowiedzi)
   wtyczka pobiera kawałkami. Test `headers_and_forms_are_checked`. Dodatki: ✅ Discord (odbiór plików).
14. ✅ **Dodatki do API 3 dla sieci z `protocols-rs` i Discorda** (zlecenie użytkownika 2026-12-14, program 0.9.4;
   analiza braków bibliotek Steam, Teams, VKontakte, Telegram, WhatsApp i planu dodatku Discord). Opis – rozdział
   „Od programu 0.9.4” w `docs/WTYCZKI.md`; sesja – `hejka-wasm` `session/{changes,cookies,store,ws}.rs`.
   - ✅ Losowość systemu (`entropy` w `start`/`connect`, `random-get` → `random`) i czas programu (`time`:
     `utc`, `mono` w każdej wiadomości API 3) – moduł WASM nie ma źródła losowości ani zegara.
   - ✅ WebSocket prowadzony przez program (`ws-open`/`ws-send`/`ws-close`, zdarzenia `ws-open`/`ws-message`/
     `ws-closed`; `tokio-tungstenite` MIT nad gniazdem `hejka_xmpp::stream` – TLS, pośrednik, zaufane
     certyfikaty; wspólny limit 4 gniazd, wiadomość do 4 MiB; ping/pong bez budzenia wtyczki).
   - ✅ Słoik ciasteczek sesji (`cookies: true` w `http-request` i `ws-open`; `cookie_store` MIT/Apache-2.0;
     wtyczka ciasteczek nie widzi; do 64 ciasteczek po 4 KiB, tylko w pamięci sesji).
   - ✅ Własne nagłówki żądań `plugin.headers` (do 8, bez zastrzeżonych; instalator je pokazuje) – np.
     `Authentication` usług Teams; `PATCH` w `http-request`.
   - ✅ Magazyn konta (funkcja `store`, `store-get`/`store-set`/`store-keys`): plik na konto i wtyczkę
     (`plugin-store/<konto>/<wtyczka>.json`, zapis atomowy z prawami właściciela co ≥ 2 s i na końcu sesji,
     uszkodzony – nie nadpisywany), do 4096 kluczy, 256 KiB na wartość, 4 MiB razem; usuwany z kontem.
   - ✅ Identyfikatory wiadomości (`id` w `message`), poprawki, wycofania, reakcje i odpowiedzi w obie strony
     (funkcje `corrections`, `retraction`, `reactions`, `replies`; tylko rozmowy – jak w XMPP; wyłączone
     w ustawieniach – jak w XMPP); program odrzuca polecenia okna dla sieci bez funkcji.
   - ✅ Historia z serwera sieci (funkcja `history`: `history-sync` → `history-message`, `history-done`) – ta sama
     ścieżka co MAM (archiwum bez powtórzeń po `id`, punkt synchronizacji).
   - ✅ Stan własny z innego programu (`own-status` → `Event::OwnStatus`, model zapamiętuje stan konta bez
     odsyłania do sieci); wiadomość bez powiadomienia (`silent: true`); pliki i obrazki do konferencji
     (`file-send`/`send-image` z `room`).
   - Testy: `api3_entropy_time_cookies_headers`, `api3_websocket`, `api3_account_store`,
     `api3_message_changes`, `api3_changes_need_features`, `protocol_plugin_headers_and_features`, testy
     modułów `store`, `cookies`, `ws`. Okna bez zmian (zrzuty – nie dotyczy).
   - ✅ Rozmowy głosowe i wideo w sieciach wtyczek (funkcja `calls`, zlecenie użytkownika 2026-12-14): wtyczka
     przenosi sygnalizację (`call-start`/`-accept`/`-hangup`/`-sdp`/`-candidate`/`-servers` ↔ akcje
     `call-incoming`/`-proceed`/`-sdp`/`-candidate`/`-servers`/`-ended`), okno rozmowy i media – program jak
     dla Jabbera (`session/calls.rs` tłumaczy polecenia `Call*` i zdarzenia; przycisk i menu kontaktu dla sieci
     z `calls`). Testy `api3_calls`, `api3_calls_need_feature`. ☐ Silnik głosu Discorda (UDP/RTP, DAVE) – nie
     WebRTC, osobna decyzja; EmLan – sygnalizacja przez TCP sieci lokalnej (etap 9c C).
   - ✅ **Starsze wiadomości przy przewijaniu w górę** (2026-12-15, zlecenie użytkownika – punkt P4 planu dodatku
     Discord; program po 0.9.5, opis w SDK „od 0.9.6”): zdarzenie `history-request` (rozmowa albo konferencja,
     najstarszy wiersz) → akcja `history-page` (sesja – `session/history.rs`; polecenie okna `chat_history_older`,
     czekanie do 20 s). Ponad wzór i tylko w sieciach z funkcją `history`; konta Jabbera bez zmian („Wczytaj
     ostatnią rozmowę”). Decyzja: strona trafia do okna, nie do archiwum – własne wiadomości mają w archiwum
     identyfikator programu, więc by się powtórzyły. Także `id` w `room-message`. Testy `api3_history_pages`,
     `api3_history_needs_feature`, `network_page_goes_before_lines_without_repeats`, zrzuty `siec-wtyczki`
     85d3–85d5.
   - ✅ **Archiwum przy przewijaniu w górę** (2026-12-22, zlecenie użytkownika): każda rozmowa i pokój, strony po 50
     wiadomości z archiwum programu (`chat_archive_older`); sieć z funkcją `history` – najpierw serwer, potem
     archiwum. Limit karty bez zmian (500 wierszy), dalej przycisk „Otwórz archiwum”. Testy
     `pages_go_back_without_gaps_or_repeats`, zrzuty `powiadomienia` 51b1–51b3.
   - ✅ Okno rozmowy: „Odpowiedz”, „Popraw”, „Wycofaj” i reakcje dla rozmów sieci wtyczki tylko z jej funkcją.
   - ✅ **Poprawki, wycofania i reakcje w konferencjach sieci wtyczek** (2026-12-15, zlecenie użytkownika – braki
     API dla dodatku Discord, punkt P8; opis w SDK „od 0.9.6”): `room-send` z `id` (sesja nadaje identyfikator
     własnemu wierszowi), `message-correct`/`-retract`/`-react` z `room` (konferencja, w której sesja jest;
     `sent: true` – własna), zdarzenia `correct-message`/`retract-message`/`react` z okna pokoju z `room`; model
     i archiwum – te same ścieżki co w rozmowach (`change_line`, `archive_amend` po adresie pokoju); okno pokoju
     ma menu wiersza tylko w konferencji sieci z tymi funkcjami. Decyzje: reakcje innych w konferencji to jeden
     zestaw (wtyczka podaje wszystkie reakcje uczestników – model ma jeden zestaw „ich” na wiersz); odpowiedzi
     z okna pokoju – ☐ (okno pokoju nie ma cytatu); pokoje Jabbera bez zmian (XEP-0308/0424/0444 w MUC ☐). Test
     `api3_room_message_changes`.
   - ✅ **Temat konferencji sieci wtyczki** (2026-12-15, punkt P9 dodatku Discord; „od 0.9.6”): akcja `room-subject`
     (`room`, `subject`, `from`) → `Event::RoomSubject`; funkcja `subject` (wymaga `rooms`) – „Zmień temat…”
     w menu konferencji, `SetRoomSubject` → zdarzenie `room-subject`; nowy temat pokazuje dopiero akcja sieci.
     Testy `api3_room_subject`, wczytanie opisu (`subject` bez `rooms` – błąd).
   - ✅ **Polecenia wtyczek sieci w konferencjach i na wiadomościach** (2026-12-15, punkt P10 dodatku Discord;
     „od 0.9.6”): miejsce `chat` w oknie konferencji sieci daje `room` zamiast `contact`; nowe miejsce `message`
     (tylko wtyczki sieci) – pozycja menu wiersza z `message` (identyfikator z modelu po numerze wiersza – okno
     identyfikatorów nie zna) i `sent`; przyciski `chat` i polecenia `message` sieci – tylko w jej oknach
     (`domain` w `plugin_ui`). Na tym wtyczka buduje własne okna (`dialog`): przypięte, wyszukiwanie, ankiety,
     przekazywanie. Testy: wczytanie opisu (`message` we wtyczce JS – błąd), `network_target`; zrzut 85d6.
   - ✅ **Obrazki sieci poza kontaktami i ikony poleceń z zestawu programu** (2026-12-15, punkt P11 dodatku Discord;
     „od 0.9.6”): `avatar-hint`/`avatar` z `kind` – `own` (własne konto), `room` (konferencja), `space` (przestrzeń,
     adres `<id>@spaces.<domena>`), `avatar-get` z tym samym `kind`; program przyjmuje obrazki sieci wtyczki także
     spoza listy kontaktów (uczestnicy, konferencje, przestrzenie – tylko adresy jej domeny, `files::network_image`);
     okno: obrazek przestrzeni na szynie drzewa nad inicjałami, obrazek konferencji w nagłówku nad „#”, awatary
     uczestników w wierszach konferencji sieci (skórki z miejscem „avatar”). `icon` polecenia – także nazwa ikony
     z zestawu programu (`set_icon` w `plugin_ui`). Testy `api3_avatar_kinds`, `network_images_only_of_its_domain`,
     wczytanie opisu; zrzut 85d2.
   - ✅ **API dla dodatków GG i Discord – „od 0.9.14”** (2026-12-19, zlecenie użytkownika: GG pkt 2, Discord pkt 4):
     - ✅ `http-request` z `save` – treść do przyjętego odbioru pliku, bez limitu 1 MiB (test `api3_http_request_saves_to_file`).
     - ✅ Odpowiedzi w konferencjach – „Odpowiedz” w oknie pokoju sieci z `replies`, `room-send`/`room-message`
       z `reply_to`, cytat z pseudonimem autora (test `api3_room_replies`).
     - ✅ `account-removed` – usunięcie konta z programu odróżnione od rozłączenia; wtyczka ma 3 s na wylogowanie,
       okna nie dostają już zdarzeń (test `api3_account_removed_gives_time_to_log_out`).
     - ✅ `news-item` z `key` → `news-read` po przeczytaniu wpisu „Powiadomień” (klik, oznaczenie, „wszystkie”;
       test `api3_news_read_goes_to_plugin`).
     - ✅ Wizytówka: `vcard-get` z `room` (uczestnik konferencji – nowe „Wizytówka” w menu uczestnika), `roles`
       w karcie, obrazek tła `avatar-hint` z `kind: "banner"` (test `api3_vcard_room_roles_and_banner`).
     - ✅ Foldery przestrzeni – węzeł `folder` w drzewie kanałów (szyna: zwijany folder; widok „Czaty” – nagłówek),
       bez nowej zdolności – zgodność manifestu ze starszym programem.
     - ✅ Dowolna reakcja – „Inna reakcja…” (emoji albo `:nazwa:` własnego emoji serwera; wtyczka ją tłumaczy).
     - ✅ **Widoki wtyczek z sekcjami** (2026-12-20, program 0.9.15; okno przeniesione na Lit): blok `section`
       (nawigacja z boku, na telefonie zakładki), pola `options`/`check`/`send`/`description`, przyciski `danger`,
       do 64 bloków (od 0.9.21 do 128 – zlecenie użytkownika 2026-12-22, okno serwera Discorda doszło do 64) i 32 pól; zdarzenie `view-event` z `field`. Pierwsze użycie – okno serwera Discorda 1.20.2.
     - ✅ **Reakcje w historii sieci** (2026-12-20, program 0.9.15): pozycja `history-page` z opcjonalnym
       `reactions: {their, mine}`; na wierszach historii z identyfikatorem można reagować (`has_id` wiersza).
       Discord 1.20.2 wypełnia pole i podaje reakcje na żywo w kanałach serwerów.
     - ✅ **Szybkie reakcje** (zlecenie użytkownika 2026-12-20, wzór: klient Discorda; wszystkie rozmowy z reakcjami):
       rząd 5 najczęściej używanych emoji (liczone lokalnie, `localStorage`) nad menu wiadomości także na komputerze
       (zamiast podmenu „Reakcja”), „☺+” przy reakcjach pod wiadomością i w rzędzie – okno wyboru (Lit,
       `chat-reactions.js`): wyszukiwanie po polskich słowach, „Często używane”, grupy, Enter z `:nazwa:` – własne
       emoji serwera. ☐ obrazki własnych emoji serwera w oknie wyboru – wymaga API programu (Discord etap 17).
     - ✅ **Szybkie akcje przy wiadomości** (zlecenie użytkownika 2026-12-22; komputer): po najechaniu pasek z trzema
       reakcjami, „☺+”, „Popraw” i „Wycofaj” (`chat-quick.js`, Lit; część `#msg-quick`). Przy okazji `#last-time` na
       pasku stanu to działający zegar (był czas ostatniej wiadomości).
     - ✅ Najwięcej poleceń wtyczki API 3 (bez działań `settings`): 96 zamiast 32 (zlecenie użytkownika
       2026-12-19; Discord miał 32). Starszy program odrzuci opis z ponad 32 poleceniami.
     - Bez dymków dla wyciszonych kanałów – program miał już `silent` w `room-message` (0.9.8); brakowało dodatku.
   - ◐ **API dla dodatków GG i Discord – „od 0.9.8”** (2026-12-17, zlecenie użytkownika po przeglądzie
     `libgadu-rs` i `libdiscord-rs`; braki wspólne obu dodatków; dodatki jeszcze z tego nie korzystają):
     - ✅ **Formatowanie wiadomości** – funkcja `formatting`: pole `styles` (zakresy w znakach: `start`, `end`,
       `bold`, `italic`, `underline`, `strike`, `color` `#rrggbb`; do 256, przycinane do treści) w `message`,
       `room-message`, stronach `history-page`; w `history-message` tylko sprawdzane (archiwum trzyma sam tekst).
       Program wysyła `styles` w `send-message`, `room-send` i `correct-message`. Pole pisania nie ma edytora:
       znaczniki `**pogrubienie**`, `_kursywa_`, `__podkreślenie__`, `~~przekreślenie~~`, `{#rrggbb}kolor{/}`
       (Ctrl+B/I/U/S wstawiają je wokół zaznaczenia), program zamienia je na zakresy (`hejka_core::format`) – tylko
       w sieciach z `formatting`, gdzie indziej treść bez zmian. Okno pokazuje style; poprawka własnej wiadomości
       wraca do pola ze znacznikami. Obrazki zmieniające treść – wiadomość bez stylów (pozycje by się rozjechały).
       ◐ Archiwum i podgląd poprawionej własnej wiadomości bez stylów; XMPP (XEP-0393/0394) – ☐. Testy
       `markup_to_spans_and_back`, `styles_from_plugin_are_checked`, `api3_formatting_and_silent_rooms`.
     - ✅ **`silent` w `room-message`** – bez dźwięku, otwierania okna i licznika wzmianek (wyciszony kanał). Test jak wyżej.
     - ✅ **Miejsce poleceń `participant`** (tylko wtyczki sieci) – menu uczestnika na liście konferencji; zdarzenie
       `command` z `room`, `participant` (login sieci uczestnika z listy pokoju) i `nick`. Test wczytania opisu.
     - ✅ **Pole obrazka w `dialog`** – `kind: "image"`, `data` (PNG/JPEG/GIF/WebP do 256 KiB, najwyżej 6 w oknie,
       razem 1 MiB), tylko do oglądania (galeria), bez wartości w odpowiedzi. Test `image_fields`.
     - ✅ **Konferencja tylko do odczytu** – `readonly` w `room-joined` (`true`, `false` albo powód); okno wyłącza
       pole pisania z powodem w podpowiedzi, program odrzuca wysyłkę. Test `api3_room_readonly`.
     - ✅ **Podpowiedzi w polu pisania** – `protocol.suggest` (znaki `@ / : #`): okno wysyła fragment po znaku
       (`chat_suggest` → zdarzenie `suggest` z `to`/`room`, `trigger`, `text`, `request`), wtyczka odpowiada akcją
       `suggestions` (`request`, `items`: `label`, `insert`, `description`; do 20) – liczy się tylko odpowiedź na
       ostatnią prośbę; lista nad polem (strzałki, Enter/Tab, Esc). Testy `api3_suggestions`, wczytanie opisu.
     - ✅ **Widoki wtyczki** – akcje `view-open` (`view`, `title`, `blocks`; otwarcie albo podmiana treści) i
       `view-close`; zdarzenia `view-event` (`view`, `action` przycisku albo `block` + `item`, `values` pól) i
       `view-closed`. Bloki: `text` (`heading`/`normal`/`dim`), `list` (elementy z obrazkiem i opisem, wybór),
       `table` (wiersze z `id` do wyboru), `images` (galeria), `fields` (tekst, `multiline`), `buttons`. Limity: 4
       widoki na sesję (32 w programie), 24 bloki, 200 elementów, 500 wierszy, 16 obrazków do 2 MiB. Jedno okno
       programu z zakładkami (Android – widok w stosie); zamknięcie zakładki – `view-closed`, koniec sesji zamyka
       widoki. **Decyzja: treść deklaratywna, nie HTML wtyczki w piaskownicy** – Tauri 2 nie gwarantuje na wszystkich
       silnikach (WebKitGTK, WebView2, Android WebView), że ramka `sandbox` bez `allow-same-origin` nie dostanie
       skryptów IPC programu; ostra CSP dla `srcdoc` i most `postMessage` to druga ścieżka kodu z danymi obcymi do
       sprawdzenia na każdej platformie, a skrypt wtyczki w oknie omija piaskownicę WASM/Web Workera. Bloki
       pokrywają potrzeby GG i Discorda (przypięte, wyszukiwanie, ankiety, galeria, urządzenia konta); HTML –
       do ponownej oceny, gdy zabraknie bloku. Testy `api3_views`, `view_events_from_window_are_checked`.
     - ✖ **Captcha (hCaptcha) w oknie programu** – nie robimy: klucz witryny hCaptcha jest przypisany do domeny sieci
       (discord.com), widżet na stronie programu (`tauri://`, `http://tauri.localhost`) odmawia działania. Działałby
       tylko w oknie WebView z prawdziwą stroną sieci – to obca strona z dostępem do okna programu (uprawnienia
       `remote` Tauri, wstrzykiwanie skryptu w cudzą domenę, osobna aktywność na Androidzie), czyli ryzyko większe
       niż korzyść, i bez gwarancji, że sieć nie uzna tego za automat. Propozycja: zostaje komunikat z przyczyną
       i logowanie kodem QR (Discord) albo dokończenie w przeglądarce; wrócić, jeśli sieć da captchę na osobnej
       stronie (adres zwrotny) – wtedy `open-url` + kod wklejany w `dialog`.
   - ◐ Dodatki na nowym API (2026-12-14, bez wydania): ✅ Discord 1.12.0 (WebSocket programu, losowość, czas,
     zmiany wiadomości w rozmowach, stan z innego klienta, `silent`, `PATCH` nazw znajomych, pliki do
     konferencji; `libdiscord-rs` – tryb `host_ws`, `send_reply`), ✅ EmLan 1.2.0 (rozmowy `call-*` –
     sygnalizacja polem pakietu EmLan, czas), ✅ IRC 1.2.0 (identyfikatory, odpowiedzi i reakcje IRCv3
     w rozmowach), ✅ GG 3.15.1 (czas programu; GG 11 nie ma zmian wiadomości ani rozmów). Dodatki z nowymi
     funkcjami w `protocol.features` wymagają programu 0.9.4 (starszy odrzuci je przy instalacji).
     ☐ Sieci z `../protocols-rs` (VKontakte, Steam, Teams, Telegram, WhatsApp).

## Etap 9b – IRC (dodatek, ponad AQQ) ◐

Zlecenie użytkownika 2026-12-12 („na podstawie SDK 3 API zbuduj wtyczkę do obsługi sieci IRC”). AQQ 3.0 nie
ma sieci IRC – odstępstwo od zasady 1:1 z powodu prośby użytkownika; zachowanie dopasowane do okien programu
(konta, konferencje, wizytówka, wyszukiwanie), nie do wzoru. Dodatek „Sieć IRC” – **osobne repozytorium
`Hejka-IRC`** (obok tego, jak `Hejka-GG`; `irc.wasm` i paczka z jego `tools/build.sh`, tu – `tools/build-irc.sh`),
wtyczka protokołowa API 3 bez zmian w programie. Klient bez wejścia-wyjścia (`Client::handle`), testy bez sieci,
z serwerem testowym (`hejka-irc-testserver`), w wykonawcy wtyczek programu (`tests/host.rs` repozytorium IRC)
i w oknie (`tools/window-test.sh` repozytorium IRC – kopia programu, osobny katalog danych). Opis –
`docs/ANALIZA.md` § „Sieć IRC”.

- ✅ Połączenie TLS (serwer z konta, domyślnie Libera.Chat), CAP IRCv3, SASL PLAIN albo NickServ, zajęty nick,
  serwery bez CAP, sprawdzanie serwera, ponawianie po zerwaniu z powrotem na kanały.
- ✅ Rozmowy prywatne, `/me`, podział długich wiadomości, pisanie (`+typing`), CTCP, kolory mIRC, ISO-8859-2
  i Windows-1250.
- ✅ Kanały jako konferencje (`#kanał` → `kanał@rooms.irc`): uczestnicy, temat, wejścia i wyjścia, nicki,
  wyrzucenie, zaproszenia, „Konferencja IRC…” z kontaktami; „Wejdź na kanał…”, „Lista kanałów…”, „Zmień nick…”,
  „Polecenie IRC…”; polecenia `/join`, `/part`, `/nick`, `/topic`, `/msg`, `/notice`, `/invite`, `/away`, `/quote`.
- ✅ Lista kontaktów w danych dodatku (osobno dla konta), obecność z `MONITOR` albo `ISON`, nieobecność z opisem;
  własny stan → `AWAY`; blokowanie = ignorowanie; wizytówka z `WHOIS`; wyszukiwanie z `WHO`; stan konta na
  stronie dodatku.
- ✅ Test okna (2026-12-12, program 0.8.5 z drzewa roboczego): instalacja, nowe konto (Sieć: IRC, pole „Nick”),
  logowanie SASL, menu ikony sieci z podmenu „IRC”, okno wejścia, okno kanału z tematem i uczestnikami,
  rozmowa na kanale z archiwum, wyjście, lista kanałów.
- ✅ Dodatek 1.4.0 (2026-12-22): „Lista kanałów” i „Polecenie IRC” (z odpowiedziami serwera) jako widoki od
  programu 0.9.20, starszy – okna dialogowe; na kanałach identyfikatory i reakcje (od 0.9.6), odpowiedzi (od 0.9.14), temat
  przez `room-subject`, prawdziwe nicki uczestników. ☐ Test okna z programem 0.9.20
  (`tools/window-test.sh` repozytorium IRC klika jeszcze w dawne okno listy kanałów).
- ☐ Sprawdzenie na prawdziwej sieci (np. Libera.Chat) – tylko za zgodą użytkownika (testy łączą się wyłącznie
  z serwerem testowym).
- ☐ Decyzje użytkownika: jedno konto na nick (adres `nick@irc` nie zawiera sieci – drugie konto z tym samym
  nickiem na innej sieci program odrzuca jako duplikat); serwer bez portu w koncie program pomija (łączy
  z domyślnym serwerem sieci) – czy okno konta ma podpowiadać port; przesyłanie plików (DCC) wymagałoby
  połączeń przychodzących – poza API.

## Etap 9c – EmLan, czat w sieci lokalnej (dodatek, ponad AQQ) ◐

Zlecenie użytkownika 2026-12-14 („odczytaj proto-rs/emlan i napisz implementację dla Hejka IM”). AQQ 3.0 nie ma
sieci lokalnej – odstępstwo od zasady 1:1 z powodu prośby użytkownika. Wzór protokołu – EmLanProto z Mirandy NG
(rdzeń sans-I/O z `../proto-rs/crates/emlan`, przeniesiony do dodatku, bo proto-rs nie ma obszaru roboczego).
Dodatek „Sieć EmLan” – **osobne repozytorium `Hejka-EmLan`** (`emlan.wasm`, paczka z jego `tools/build.sh`, tu –
`tools/build-emlan.sh`). Opis – `docs/ANALIZA.md` § „Sieć EmLan”.

- ✅ Program: sieć lokalna w API 3 wtyczek protokołowych (`protocol.lan` – porty; `udp-bind`, `udp-send`,
  `tcp-listen`, zdarzenia `udp-data`, `socket-accepted`, `lan-error`; `socket-open` bez TLS do adresu IPv4 sieci
  lokalnej); tylko adresy prywatne, łącza lokalnego i pętli zwrotnej; instalator pokazuje porty. Testy
  `hejka-wasm` (`lan_*`) na prawdziwych gniazdach.
- ✅ Dodatek: wykrywanie komputerów (rozgłoszenia UDP, limit 22 s), lista kontaktów w danych dodatku
  (adres IPv4 jako identyfikator, wykryte dodawane same – ustawienie), stany z opisami („wiadomość
  nieobecności” EmLan), wiadomości z potwierdzeniem doręczenia, wyszukiwanie komputerów; testy klienta
  w symulowanej sieci i w wykonawcy programu z prawdziwym UDP (`tests/host.rs`).
- ✅ Pliki w obie strony (dodatek 1.1.0): każdy plik oferty EmLan to osobny transfer programu z pytaniem,
  wznawianie u odbiorcy; polecenia w menu Program → EmLan (komputery w sieci, odświeżenie, rozmowa z adresem
  IP) i w menu kontaktu (pobranie opisu); własne ikony stanów sieci i poleceń.
- ✅ Dodatek 1.3.0 (2026-12-22): „Komputery w sieci” jako widok od programu 0.9.20 – tabela odświeża się sama,
  menu wiersza (rozmowa, opis, dodanie do kontaktów); starszy program – okno dialogowe.
- ☐ Test okna i z Mirandą NG w prawdziwej sieci lokalnej; Android – odbiór rozgłoszeń przy uśpionym ekranie
  (blokada multicast Wi-Fi).

### Rozbudowa EmLan (zlecenie użytkownika 2026-12-14) ◐ (C ✅; A, B ☐)

EmLanProto nie ma szyfrowania, rozmów ani grup – to **rozszerzenia Hejki**, zgodne wstecz: nowe pola pakietu UDP
(kody od 32; Miranda pomija nieznane pola) i nowe ramki TCP tylko po ogłoszeniu możliwości w pakiecie stanu
(pole `caps`). Z Mirandą działa dalej czysty EmLan; między Hejkami – rozszerzenia. Kolejność: szyfrowanie
(fundament), konferencje, rozmowy. Każdy punkt: rdzeń w `src/proto/` (sans-I/O, testy na pakietach), klient,
test w symulowanej sieci i w wykonawcy programu.

- ☐ **A. Szyfrowanie end-to-end między Hejkami.**
  - Tożsamość: para kluczy X25519 + Ed25519 komputera, trzymana w danych dodatku (WASM nie ma bezpiecznego
    magazynu – decyzja użytkownika: dane wtyczki albo nowa usługa programu „sekret wtyczki” w magazynie haseł).
    Klucz publiczny ogłaszany w pakiecie stanu; pierwsze spotkanie – TOFU, zmiana klucza – ostrzeżenie w oknie
    rozmowy i stan „niezweryfikowany”.
  - Weryfikacja: polecenie „Zweryfikuj komputer…” – okno wtyczki z odciskiem (grupy cyfr) do porównania głosem;
    zweryfikowane – znaczek kontaktu (`contact-badge`, kłódka).
  - Wiadomości: sesja Noise `IK` po TCP (handshake raz na połączenie) albo – dla krótkich wiadomości UDP –
    koperta ChaCha20-Poly1305 z kluczem z X25519 i licznikiem (ochrona przed powtórzeniem); pliki – w tym samym
    kanale Noise. Ustawienie „Wymagaj szyfrowania” (bez niego – jawny tekst tylko do Mirandy, z oznaczeniem).
  - Biblioteki zamiast własnej kryptografii (zasada projektu): `snow` (Noise, Apache-2.0/MIT) albo
    `x25519-dalek` + `chacha20poly1305` + `ed25519-dalek` (RustCrypto/dalek, BSD-3/Apache/MIT) – sprawdzić budowę
    do `wasm32-unknown-unknown` i losowość (`getrandom` przez entropię od programu, jak `hejka-proto/entropy.rs`).
  - Program: wskaźnik szyfrowania w oknie rozmowy dla wtyczek – dziś tylko XMPP/OMEMO; nowe pole akcji `message`
    (`encrypted: true`) i stan rozmowy (API 3, mała zmiana w `hejka-wasm` i oknie rozmowy).
- ☐ **B. Konferencje (`rooms`).**
  - Pokój bez serwera: identyfikator losowy (`pokoj-<16 znaków>@emlan`), lista uczestników (adresy IP) u każdego;
    założyciel zaprasza (`room-invitation` u odbiorcy), zmiany listy rozsyła każdy uczestnik (wersja listy,
    ostatnia wygrywa).
  - Wiadomości: wysyłane każdemu uczestnikowi osobno (unicast UDP z potwierdzeniem, jak 1:1) – w sieci lokalnej
    bez multicastu (rozgłoszenia bywają filtrowane, multicast niepewny w Wi-Fi); po A – szyfrowane osobno dla
    każdego (do ~20 osób wystarczy; większe – klucz grupowy rozsyłany w kanałach 1:1 i zmieniany przy wyjściu).
  - Obecność w pokoju z obecności komputerów (niedostępny > 22 s – wychodzi z listy obecnych, nie z pokoju);
    pokoje zapamiętane w danych dodatku i wznawiane po połączeniu.
  - Program: istniejące API `rooms` (room-joined/participant/message, zaproszenia) – bez zmian.
- ✅ **C. Rozmowy audio/video** (dodatek EmLan 1.2.0, 2026-12-14; API `calls` programu 0.9.4 – `Hejka-EmLan/src/calls.rs`;
  sygnalizacja w polu pakietu EmLan `MCODE_HEJKA_CALL`, jawnie – kanału Noise z A jeszcze nie ma).
  - Sygnalizacja przez EmLan (TCP, po A – w kanale Noise): oferta/odpowiedź SDP i kandydaci ICE, dzwonienie,
    odrzucenie, rozłączenie – odpowiedniki stanów Jingle z etapu 10.
  - Media robi program – ta sama ścieżka co rozmowy XMPP (WebRTC okna rozmowy; Linux – GStreamer `webrtcbin`):
    tylko kandydaci lokalni (host), bez STUN/TURN; DTLS-SRTP szyfruje media niezależnie od A, odcisk DTLS
    przesyłany w kanale Noise wiąże rozmowę z tożsamością komputera.
  - **Nowe API wtyczek** (warunek): `call-*` – wtyczka przekazuje sygnalizację, program prowadzi okno rozmowy,
    urządzenia i media (`protocol.features`: `calls`); wspólne z przyszłymi sieciami wtyczek (np. GG, Discord).
    Projekt API przed kodem dodatku; okno rozmowy audio/wideo – to samo co dla XMPP.
  - Rozmowy grupowe (po B) – na później: siatka połączeń do ~4 osób, większe wymagałyby miksera w jednym z komputerów.

## Etap 10 – multimedia i źródła powiadomień ✅ (zlecenie użytkownika 2026-12-13)

Wzór: `frmVOIP` („Rozmowa audio/video”, 432×360), `frmSourceAdd` („Źródła powiadomień”, 626×441),
`frmSourceRSSEditor` („Kanał RSS/Atom”), `frmSourceMailEditor` („Dodawanie poczty IMAP”). Opis – `docs/ANALIZA.md`
§ „Rozmowy audio/video” i § „Źródła powiadomień”.

- ✅ **Rozmowy głosowe i wideo:** zamiast własnego p2p wzoru (porty 8010–8016, tylko między AQQ) – standard
  zgodny z Conversations, Dino, Gajimem: dzwonienie na wszystkie urządzenia (Jingle Message Initiation XEP-0353,
  także kopie z innych naszych urządzeń – „Odebrano na innym urządzeniu”), sesja Jingle RTP (XEP-0167) z ICE-UDP
  (XEP-0176), DTLS-SRTP (XEP-0320), BUNDLE (XEP-0338), rtcp-fb/rozszerzenia/źródła (XEP-0293/0294/0339), serwery
  STUN/TURN z serwera konta (XEP-0215). Media – WebRTC w oknie rozmowy, rdzeń przekłada SDP ↔ Jingle
  (`hejka-xmpp::sdp`, limity i ochrona przed wstrzyknięciem linii). Wejścia: „Zadzwoń”/„Wideo” na pasku okna
  rozmów, „Rozmowa głosowa”/„Rozmowa wideo” w menu kontaktu. Przychodząca (od 2026-12-19, prośba użytkownika –
  zamiast pytania w oknie listy kontaktów): na komputerze osobne okienko bez ramki na wierzchu w prawym dolnym
  rogu (`ringing.html`, 300×380, nie zabiera skupienia) – awatar dzwoniącego z falami, nazwa, JID, rodzaj
  (głosowa/wideo), duże „Odrzuć” (czerwone) i „Odbierz” (zielone), Esc = Odrzuć; na telefonie (stary i nowy
  interfejs) – ekran na całe okno główne z tymi przyciskami, a w tle powiadomienie systemu z „Odbierz”
  i „Odrzuć” (kanał „Rozmowy głosowe i wideo”, dzwonek systemu, pełnoekranowa intencja na zablokowanym ekranie
  – `CallNotifier.kt`). Dzwonek co 3 s (dźwięki „Przychodząca/Zakończona rozmowa głosowa”). Okienko, ekran
  i powiadomienie znikają po odebraniu, odrzuceniu, rozłączeniu przez dzwoniącego i po 70 s bez odpowiedzi
  (odrzucenie, komunikat „Nieodebrana rozmowa od …”). Odbiór otwiera okno rozmowy jak dotąd. Scenariusz
  `rozmowa-przychodzaca` (dzwoni drugi klient – `media::call_answering_peer` z `HEJKA_CALL_PEER_DIAL`). Okno:
  rozmówca, czas, obraz rozmówcy i własny w rogu, Głośność, Wycisz, Kamera, Zakończ. Jedna rozmowa naraz –
  kolejna odrzucana sama (wzór „automatycznie odrzucona”). Linux: WebKitGTK z Debiana nie ma WebRTC – dźwięk
  natywnie przez GStreamer `webrtcbin` (`media.rs`: Opus, tłumienie echa `webrtcdsp`, ICE/DTLS z GStreamera;
  test łączy dwa obiegi przez przekład SDP ↔ Jingle). Obraz na Linuksie ✅ (2026-12-14): kamera → VP8 → RTP,
  obraz rozmówcy i własny podgląd w oknie klatkami JPEG (`appsink` → `hejkaframe://`), „Kamera” wyłącza
  własny obraz, bez kamery obraz rozmówcy tylko do odbioru (z uwagą w oknie). Poprawki przy okazji: dźwięk
  rozmówcy na Linuksie nie dochodził do głośnika (wejście miksera w innym bin-ie – obieg stawał po pierwszej
  porcji, test liczył tylko ją); zakleszczenie Tauri, gdy rozmówca odebrał w trakcie tworzenia okna rozmowy
  (okno otwiera się teraz przed wysłaniem zaproszenia). Testy `media::two_native_peers_connect`,
  `native_video_call_shows_both_sides`, `native_video_call_without_camera_still_receives` (dźwięk i obraz płyną
  dalej, klatki do okna); scenariusz `rozmowa-wideo` (drugi klient – test `media::call_answering_peer`);
  prawdziwe konta jix.im ↔ jabster.pl – obraz i dźwięk w obie strony.
  Windows i Android – WebRTC widoku, Android – uprawnienie `CAMERA`. Testy `hejka-xmpp/tests/calls.rs`, `sdp.rs`; scenariusz
  `rozmowy-zrodla`. Sprawdzone 2026-12-13 dwoma programami na serwerze testowym (Linux, GStreamer, ton zamiast
  mikrofonu): zestawienie, rozłączenie z obu stron, odrzucenie, odwołanie w trakcie dzwonienia; dźwięk w obie
  strony – test `media::two_native_peers_connect` (liczniki odebranych buforów). Poprawka: rozmowa wychodząca
  bez odbioru dzwoniła bez końca – po 60 s koniec („Rozmówca nie odebrał rozmowy.”) i odwołanie zaproszenia
  (pytanie u rozmówcy znika); awatar rozmówcy w oknie rozmowy. Poprawka 2026-12-14 (rozmowa między serwerami
  się nie zestawiała): serwer konta bez STUN (jabster.pl) – STUN z DNS `_stun._udp` domeny konta albo rozmówcy;
  GStreamer – poprawny przekład serwerów (IPv6, jeden STUN, TURN z `transport`). ✅ 2026-12-21: własne serwery
  STUN/TURN w ustawieniach, zapasowy STUN Google (wyłączalny), ostrzeżenie w oknie rozmowy bez STUN/TURN. ✅ 2026-12-21: zapasowy TURN
  z ustawień, używany po nieudanym połączeniu – okno samo ponawia rozmowę przez niego (bez pytania, „Nie ponawiaj”);
  pola serwerów: adres, login, hasło osobno; okno zakończonej rozmowy nie blokuje nowej. ✅ 2026-12-21: dostawcy
  zapasowego TURN z danymi pobieranymi przed ponowieniem (Cloudflare, rstream, Metered, Twilio, Xirsys; klucz
  użytkownika, „Sprawdź”) – ☐ sprawdzenie z prawdziwym kluczem. ◐ Telefon: okno rozmowy
  na zablokowanym ekranie (z włączeniem ekranu) przez cały czas rozmowy – ☐ sprawdzenie na urządzeniu. Sprawdzone 2026-12-14 na
  prawdziwych kontach jix.im ↔ jabster.pl w obie strony (test `media::real_accounts_call`, ręczny, bez adresów
  lokalnych – jak dwie sieci za routerami): zestawienie i dźwięk w obie strony. ☐ sprawdzenie z prawdziwym
  klientem (Conversations/Dino) i między dwoma komputerami w różnych sieciach; ☐ widok rozmowy
  na telefonie (zgoda na mikrofon/kamerę w Androidzie).
- ◐ **Kamera i mikrofon w ustawieniach** (zlecenie użytkownika 2026-12-15, po wydaniu 0.9.4; wzór – strona
  „Rozmowa Audio/Video” okna ustawień: „Korzystaj z urządzenia”, „Przetestuj, zobacz jak Cię widzą Twoi
  rozmówcy”): strona „Kamera i mikrofon” (Podstawowe ustawienia) – wybór mikrofonu, głośnika i kamery
  (`media` w ustawieniach, identyfikatory oczyszczane, puste – urządzenie domyślne), próba mikrofonu (wskaźnik
  poziomu, odsłuch w głośniku), dźwięk próbny głośnika, podgląd kamery. Linux – lista i próby w GStreamerze
  (`DeviceMonitor`, ten sam obieg co rozmowy; `devices.rs`, `media.rs` `MediaTest`), rozmowa na wybranych
  urządzeniach (`Native::start_on`); Windows i Android – widok (`enumerateDevices`, `getUserMedia` z `deviceId`,
  `setSinkId`, gdzie jest), także w oknie rozmowy. Próba kończy się ze stroną, oknem i przed rozmową; nie w trakcie
  rozmowy. Testy `media::device_tests_report_level_frames_and_end`, `settings::media_devices_are_cleaned`,
  `state::settings_patch_is_validated_and_saved`; zrzuty `47b`–`47e` scenariusza `ustawienia`. ☐ Sprawdzenie na
  prawdziwych urządzeniach (Linux z kilkoma mikrofonami, Windows, Android); jakość obrazu i odrzucanie zaproszeń
  z tej strony wzoru – bez zmian (brak w programie).
- ✅ **Źródła powiadomień:** kanały RSS/Atom/JSON Feed (`feed-rs`) i skrzynki IMAP (`async-imap`, tylko odczyt –
  nieprzeczytane w INBOX, TLS albo STARTTLS; hasło w `secrets.json`) sprawdzane co 15 min i przez „Odśwież
  źródła powiadomień”; nowe wpisy w widoku „Powiadomienia” (jak wpisy wtyczek, rodzaj `news`). Okno „Źródła
  powiadomień” (przycisk w widoku „Powiadomienia” i menu wiersza): „RSS lub Atom”, „Poczta”, Włącz/Wyłącz,
  Edycja, Usuń, Odśwież; lista w `news.json`. Pierwsze pobranie kanału – trzy najnowsze wpisy, skrzynki – tylko
  punkt odniesienia (bez zasypania widoku). Testy `hejka-xmpp/tests/news.rs` (udawany serwer IMAP), `news.rs`.
  ✖ Facebook, Twitter, Blip, YouTube, Instagram ze wzoru – zamknięte API serwisów.
- ✅ **Okno rozmowy audio/wideo od nowa, widok na telefonie, wybór urządzenia** (2026-12-20, prośba użytkownika):
  scena z obrazem rozmówcy albo dużym awatarem, okrągłe przyciski (Mikrofon, Zakończ na środku, Kamera), suwak
  głośności, koniec z czasem rozmowy – szablon Lit (`call.js`), ten sam układ na telefonie (większe cele dotyku);
  przyciski rozmowy w nagłówku widoku rozmowy na telefonie (dotąd ukryte – nie dało się zadzwonić z rozmowy).
  Wybór urządzenia przy kilku zasobach (menu kontaktu, przyciski rozmowy) – zaproszenie na pełny adres bez kopii
  XEP-0280 (`hejka-xmpp`, test `call_to_chosen_resource_rings_only_that_device`; serwer testowy respektuje
  `<private/>`). Scenariusze: `rozmowy-zrodla`, `rozmowa-wideo` (prawdziwa rozmowa z obrazem), `zasoby` (wybór
  „Dom” – zaproszenie tylko do niego), nowy `telefon-rozmowa`. ☐ emulator Androida.
- ✅ **Okienka próśb poza oknem listy** (2026-12-20, prośba użytkownika – jak okienko przychodzącej rozmowy): na
  komputerze przyjęcie plików, zaproszenia do pokoi (XMPP) i konferencji sieci z wtyczek oraz prośby o autoryzację
  są osobnymi okienkami bez ramki w prawym dolnym rogu, na wierzchu, bez zabierania skupienia (`prompts.rs`,
  `offers.html`/`invitation.html`/`auth-request.html` + `prompts.js` na Lit). Okienka same czytają dane
  (`transfers_list`, `overview`, kolejka zaproszeń w rdzeniu – `invitations_list`), odświeżają się po zdarzeniach,
  a zamyka je rdzeń, gdy nie ma już o co pytać. Kilka naraz – jedno nad drugim (także nad dymkiem i dzwonieniem).
  Telefon bez zmian (pytania w oknie głównym). Scenariusze `pliki-zbiorczo` i `profil` (prośba i zaproszenie od
  drugiego klienta). ✅ `siec-wtyczki` (plik od kontaktu sieci – okienko).
  ✅ Prośba, która przyszła, gdy okienko się zamykało (np. drugi plik zaraz po przyjęciu pierwszego), ginęła bez
  okienka – teraz otwiera się ono od nowa (2026-12-22, `prompt_close`, test
  `request_during_closing_reopens_the_window`).

## Etap 11 – nieprzeczytane i ostatnie rozmowy ◐

Plan 2026-12-08. Cel: nieprzeczytane wiadomości nie giną po zamknięciu okna rozmów albo programu, a ostatnie
rozmowy (z kontaktami i w pokojach) da się otworzyć z jednej listy – na komputerze i na Androidzie.

**Stan obecny.** Licznik nieprzeczytanych istnieje tylko w pamięci, przy otwartej zakładce
(`app/src/model.rs`, `Conversation::unread`; zerowany przez `mark_read` przy aktywacji zakładki). Ginie razem
z zakładką, oknem rozmów i programem, a ponad 64 zakładki zamykana jest najstarsza bez nieprzeczytanych. Lista
kontaktów nieprzeczytanych nie pokazuje. Archiwum zna rozmówców od ostatniej rozmowy (`Archive::peers`), ale
czyta przy tym całe pliki – na stałą listę jest za wolne. Na Androidzie usługa w tle pamięta 32 ostatnie
wiadomości tylko na potrzeby powiadomień.

**Wzór w AQQ 3.0** (`.lng`, DFM w `target/analysis/aqq3/`): panel zasobnika „Ostatnio zamknięte zakładki”
(`frmTray`, lista `btn`, dwuklik otwiera rozmowę; w AQQ-RS – 10 pozycji, `tray.rs`), sortowanie „Ostatnie
rozmowy” w trybie Kontakty Centrum akcji (`TfrmFindAction.lng` 0012), „Wczytaj ostatnią rozmowę” w menu podglądu
rozmowy (`frmSend`, `popWeb` → `aLoadLastConv`). Stałej listy nieprzeczytanych ani widoku ostatnich rozmów AQQ
nie ma – „Oznacz jako przeczytaną” (`TfrmMain.lng` 0159) dotyczy Centrum Powiadomień (etap 10). Części B i C są
więc **ponad AQQ** – odstępstwo do opisania w `docs/ANALIZA.md`, z opcją wyłączenia.

### A. Z AQQ 3.0 (zasada 1:1)

- ✅ **Ostatnio zamknięte zakładki:** (2026-12-09: model, menu zasobnika, menu listy zakładek i Kontakty →
  „Ostatnio zamknięte zakładki…”; 2026-12-10: menu kompaktowe ma tę pozycję z listy Kontakty – jedno źródło;
  lista otwiera się przy pozycji menu, nie w rogu okna – zrzut 53a) w modelu do 10 pozycji (konto, JID, rodzaj – rozmowa albo pokój), od
  najnowszej, bez powtórzeń; zamknięcie zakładki dopisuje, otwarcie rozmowy usuwa. Wejścia: menu zasobnika
  „Ostatnio zamknięte zakładki ▸” (zasobnik Hejki to menu systemowe, nie panel `frmTray`), menu listy zakładek
  okna rozmów, menu kompaktowe na Androidzie. Pokój otwiera się przez ponowne dołączenie z zapamiętanym
  pseudonimem.
- ✅ **Centrum akcji – sortowanie trybu Kontakty:** (2026-12-09; domyślnie „Stan”, jak dotąd) menu „Sortowanie:” Alfabetyczne, Stan, Ostatnie rozmowy
  (wybór zapamiętany w ustawieniach). Usuwa przybliżenie z etapu 4 („bez sortowania listy kontaktów”). „Ostatnie
  rozmowy” – według listy z części C, a bez niej (opcja wyłączona) – otwarte i ostatnio zamknięte zakładki, jak
  w AQQ-RS. „Sieć” i „Ulubione” – jak w AQQ-RS (alfabetycznie), dopóki nie będzie statystyk rozmów.
- ✅ **„Wczytaj ostatnią rozmowę”** (2026-12-09; ustalenia – `docs/ANALIZA.md`) w menu podglądu rozmowy: dokłada nad bieżącymi wierszami poprzednią rozmowę
  z archiwum. Przed implementacją ustalić w REA (`aLoadLastConvExecute`, projekt 2.6, jeśli tam jest), co AQQ
  uważa za „rozmowę” (ostatni dzień archiwum czy ciąg wiadomości bez dłuższej przerwy) i ile wierszy dokłada;
  wynik do `docs/ANALIZA.md`.

### B. Trwałe nieprzeczytane (ponad AQQ)

- ✅ **Model:** dla każdej pary (konto, JID): liczba nieprzeczytanych, czas pierwszej i ostatniej z nich. Zapis
  w katalogu danych (wspólnie z indeksem z części C – `recent.json`, zapis atomowy), odczyt przy starcie; limity: do 1000 rozmówców, licznik do
  9999, JID walidowany, nieznane konto – pomijane. Uszkodzony plik nie jest nadpisywany: odkładany obok,
  program startuje z pustą listą i komunikatem.
- ✅ **Kiedy wiadomość jest przeczytana:** aktywna zakładka w aktywnym oknie (jak dziś `mark_read`); wysłanie
  odpowiedzi; kopia własnej wiadomości z innego urządzenia (carbons) – rozmowa przeczytana gdzie indziej.
  Zamknięcie okna rozmów albo programu i wyparcie zakładki ponad limit 64 **nie** zeruje licznika. Zamknięcie
  zakładki (decyzja 2026-12-08): oglądanej choć raz – przeczytane (jak AQQ); zamkniętej bez oglądania (np.
  „Zamknij wszystkie”, zamknięcie z listy zakładek) – licznik zostaje.
- ✅ **Otwarcie rozmowy z nieprzeczytanymi:** okno rozmowy dostaje z archiwum wszystkie nieprzeczytane wiadomości
  (najwyżej 500 – `MAX_LINES`), nie tylko „ostatnie N wiadomości”, z kreską „Nowe wiadomości” przed pierwszą
  nieprzeczytaną (część kontraktu skórek: klasa i pozycja szablonu). Bez zapisu rozmów w archiwum treść żyje
  tylko w pamięci – po ponownym uruchomieniu zostaje sam licznik.
- ◐ **Gdzie widać:** (2026-12-09: lista, grupy, tytuł, zasobnik; 2026-12-10: suma na karcie konta – miejsce `unread`
  szablonu `account`, zrzut 50; brak – plakietka Androida) kontakt na liście – znak nieprzeczytanej wiadomości zamiast ikony stanu (i licznik),
  grupa – suma w nagłówku; karta konta – suma; podpowiedź zasobnika („Hejka IM – Połączony – 3 nieprzeczytane”)
  i ikona zasobnika ze znakiem; tytuł okna listy; plakietka powiadomienia na Androidzie (usługa w tle bierze
  licznik z rdzenia zamiast własnych 32 wiadomości). Dźwięk i dymek bez zmian (jak dziś przy nowej wiadomości).
- ✅ **Pokoje:** licznik tylko wiadomości z wzmianką pseudonimu albo do mnie (prywatnych); pozostałe – sam znak
  „nowe” bez liczby, żeby ruchliwy pokój nie zalewał licznika (jak Gajim, Conversations).
- ✅ **Polecenia:** menu kontaktu i widoku Powiadomienia „Oznacz jako przeczytane”, Kontakty → „Oznacz wszystkie jako
  przeczytane”.

### C. Widok „Powiadomienia”: ostatnie rozmowy i zdarzenia (ponad AQQ)

- ✅ **Indeks w `hejka-core`** (`recent`, obok `archive`): na konto lista do 200 rozmów – JID, rodzaj (kontakt,
  pokój, wiadomość prywatna w pokoju), czas, kierunek i początek ostatniej wiadomości (do 120 znaków, bez znaków
  sterujących), liczba nieprzeczytanych z części B. Aktualizowany przy każdej wiadomości (`append` archiwum –
  bez czytania całych plików), zapis atomowy z opóźnieniem (kilka sekund, natychmiast przy zamknięciu programu).
  Brak albo uszkodzenie indeksu – odbudowa z końców plików archiwum w tle. Bez zapisu rozmów w archiwum indeks
  trzyma tylko JID i czas, bez treści. „Usuń” w Historii (całość rozmówcy) i usunięcie konta usuwają też wpis.
- ✅ **Widok „Powiadomienia” – centrum powiadomień** (2026-12-09; inne zdarzenia bez „pliku przychodzącego”
  i „wiadomości od nieznajomego” – zob. `docs/ANALIZA.md`) (decyzja 2026-12-08) na pasku widoków okna głównego, obok
  Kontaktów i Czatów. Nazwa jak widok powiadomień AQQ (`TfrmMain.lng` 0143); źródła Centrum Powiadomień z etapu
  10 (RSS/IMAP) trafią później do tego samego widoku. Ikona widoku ma **licznik nieodczytanych zdarzeń**.
  Rozmowa z nowymi wiadomościami liczy się jako jedno zdarzenie (liczba wiadomości stoi przy jej wierszu), więc
  licznik nie skacze przy każdej wiadomości. Licznik pokazują też podpowiedź i ikona zasobnika oraz plakietka
  na Androidzie (część B).
  - **Rozmowy** (z indeksu): wiersz – ikona stanu albo pokoju, nazwa, początek ostatniej wiadomości („Ja: …” dla
    wysłanej), czas (dziś „gg:mm”, wczoraj „wczoraj”, starsze – data), liczba nieprzeczytanych; nieprzeczytane
    pogrubione i na górze.
  - **Inne zdarzenia** (zapisywane, do 200, starsze niż 30 dni usuwane): prośba o autoryzację (dziś pasek nad
    listą – zostaje, zdarzenie jest dodatkowe), cofnięcie autoryzacji, plik przychodzący i odebrany, zaproszenie
    do pokoju, „Daj mi znać” (kontakt dostępny), wiadomość od nieznajomego (gdy włączone ich blokowanie), błąd
    połączenia konta; ✅ komunikaty okna głównego zamiast pasków (2026-12-14, 0.9.3, prośba użytkownika – rodzaj
    `notice`, scenariusz `powiadomienia`, zrzut 50a). Zdarzenie jest przeczytane po kliknięciu, po obsłużeniu w innym miejscu (np. autoryzacja
    zatwierdzona z paska) albo po „Oznacz wszystkie jako przeczytane”. Dymek i dźwięk – bez zmian.
  - Przełącznik u góry „Wszystkie / Nieprzeczytane”. Klik albo Enter wykonuje zdarzenie (otwiera rozmowę – pokój
    przez ponowne dołączenie –, okno autoryzacji, transfery), ↑/↓, Delete – „Usuń z widoku” (archiwum zostaje).
    Menu: Otwórz, Oznacz jako przeczytane, Historia, Wizytówka, Usuń z widoku | Oznacz wszystkie jako
    przeczytane, Usuń wszystko z widoku (napisy jak w AQQ – `TfrmMain.lng` 0138/0140).
  - Wiele kont – wspólna lista z nazwą konta przy wierszu, gdy kont jest więcej niż jedno. Konta GG (dodatek) –
    tak samo, przez wspólny model rozmów i zdarzeń; wtyczki – źródła powiadomień (API 3, etap 8 punkt 7, 2026-12-10).
- ✅ **Skórki:** (2026-12-09: szablon `event`, miejsce szkieletu `events` nieobowiązkowe – skórki bez niego
  dostają widok za „Czatami”) nowa część kontraktu `events` (`app/ui/skin-contract.json`, szablon wiersza rozmowy i zdarzenia,
  klasy `.unread`, `.room`, `.out`, `.event-<rodzaj>`, licznik na ikonie widoku), wystylowana w skórce wbudowanej
  i przykładowych; dokumentacja kontraktu (`tools/skin-contract-doc.py`).
- ◐ **Android:** (2026-12-10: `chat.start_view` – auto/Kontakty/Powiadomienia, test ustawień; stuknięcie
  w powiadomienie systemowe przełącza okno główne na „Powiadomienia” i otwiera rozmowę – test `Taps`; ☐ sprawdzenie
  na telefonie) opcja „Widok po uruchomieniu: Kontakty / Powiadomienia”, domyślnie Powiadomienia (decyzja
  2026-12-08; na komputerach domyślnie Kontakty, jak AQQ – odstępstwo do opisania w `docs/ANALIZA.md`); stuknięcie
  w powiadomienie systemowe otwiera rozmowę albo zdarzenie, Wstecz wraca do widoku Powiadomienia.
- ✅ **Ustawienia → Rozmowa:** (2026-12-09: trzy opcje; 2026-12-10: rodzaje zdarzeń w Ustawienia → Powiadomienia –
  `notify.events`, wyłączone ukryte i bez licznika, testy w `hejka-core::events` i `model.rs`, zrzut 44)
  widok Powiadomienia” (domyślnie włączone), „Liczba ostatnich rozmów” (10–200, domyślnie 50); Ustawienia →
  Powiadomienia: które rodzaje zdarzeń trafiają do widoku i do licznika.

### D. Granice danych, testy, kolejność

- Nowe wejścia (każde z walidacją i testem w tym samym commicie): pliki `unread.json` i indeks `recent` (obce
  dane: JID, długości, liczby, czasy w przyszłości przycinane do „teraz”), plik zdarzeń `events.json` (rodzaj
  z zamkniętej listy, długości, wiek), komendy Tauri `events_list`, `events_remove`, `events_clear`,
  `unread_mark_read`, `unread_mark_all_read`, `closed_tabs_list`, `chat_load_previous`, nowe pola ustawień
  (zakresy, `sanitize`). Treść i nazwy w widoku i szablonach – ze znakami ucieczki.
- Testy: `hejka-core` – indeks (dopisywanie, limit, odbudowa z archiwum, uszkodzony plik, usuwanie rozmówcy
  i konta); `app/src/model.rs` – kiedy licznik rośnie i się zeruje (zakładka, okno, carbons, wyparcie ponad
  limit, pokój ze wzmianką i bez), trwałość po ponownym utworzeniu modelu; `app/tests/model_live.rs` – wiadomość
  przy zamkniętym oknie rozmów → licznik po restarcie; zdarzenia – każdy rodzaj trafia do widoku i licznika,
  obsłużenie gdzie indziej je odczytuje, limit i wiek. Zrzuty: nowy scenariusz `powiadomienia` (widok, licznik na
  ikonie, przełącznik, znak na liście, kreska „Nowe wiadomości”, menu zasobnika), rozszerzony `drugi-klient`
  (sortowanie Centrum akcji).
- Kolejność commitów: (1) `hejka-core::recent` + trwałe nieprzeczytane z testami; (2) model i komendy, ostatnio
  zamknięte zakładki, znak na liście i w zasobniku; (3) widok „Powiadomienia” z rozmowami i część kontraktu
  skórek; (4) inne zdarzenia w widoku; (5) Centrum akcji – sortowanie, „Wczytaj ostatnią rozmowę” (po REA);
  (6) Android – widok startowy i plakietka; przy każdym – `docs/ANALIZA.md` i stan tutaj.
- Zależności z etapu 8b: wiadomości pobrane z archiwum serwera (MAM, część C) liczą się jako nieprzeczytane, gdy
  są nowsze od ostatnio przeczytanej; stan „przeczytane” między urządzeniami – znaczniki XEP-0333 i synchronizacja
  XEP-0490 (Message Displayed Synchronization) jako rozszerzenie części C etapu 8b; do tego czasu stan
  przeczytania jest lokalny dla urządzenia.

**Decyzje użytkownika (2026-12-08):** (1) zamknięcie zakładki – według propozycji (część B); (2) widok
„Powiadomienia” na pasku widoków – centrum powiadomień z licznikiem nieodczytanych zdarzeń (część C);
(3) widok startowy na Androidzie – Powiadomienia.

## Etap 12 – interfejs użytkownika ◐

Jeden etap na wszystko, co dotyczy interfejsu: poprawki okien (12a), interfejs dotykowy na telefonie (12b) i nowy,
uniwersalny widok rozmowy (12c). Wygląd, skórki, emotikony i dźwięki (etapy 5 i 5b) oraz nieprzeczytane
(etap 11) zostają w swoich etapach – są zrobione i odwołuje się do nich kod. **Nazewnictwo:** dawny etap 12 = 12a,
dawny etap 13 = 12b (litery A–H zachowane, więc „etap 13 G” w kodzie i dokumentach = 12b G), dawny etap 14 = 12c.
Kolejność: 12a i 12b trwają równolegle; 12c po akceptacji makiet i decyzji o API wtyczek.

### 12a – poprawki interfejsu ◐ (dawny etap 12)

Zgłoszone przez użytkownika 2026-12-09. Każda pozycja – osobny commit, test w oknie (scenariusz zrzutów zmienionego
okna) i na Androidzie (emulator albo telefon, kopia `pl.hejka.im.test`).

- ✅ (2026-12-15: opis – ANALIZA „Poprawki interfejsu”; menu paska okna głównego – bez zmian) **Menu kontekstowe i podmenu – działanie i wygląd:** wspólny kod menu (`common.js`) – podmenu otwierane
  po najechaniu z opóźnieniem i „korytarzem” do podmenu (nie zamyka się przy ukośnym ruchu myszy), klawiatura
  (←/→ wchodzi i wychodzi z podmenu, ↑/↓, Enter, Esc, litera skrótu), podmenu i menu zawsze w granicach ekranu
  (odwrócenie w lewo/w górę), jedno otwarte menu naraz, zamknięcie po kliknięciu poza menu i po utracie fokusu
  okna; wygląd – odstępy, separatory, wyłączone pozycje, ikony i znaczniki zaznaczenia w jednej kolumnie,
  strzałka podmenu; skórki – te same klasy w kontrakcie (`menu`), poprawione w skórce wbudowanej i przykładowych.
- ✅ **Menu okna głównego i okno ustawień – ikony i układ; margines ramki skórki na Windows** (zgłoszenie ze
  zdjęciem z Windows 11, 2026-12-12) – ikony przy wszystkich pozycjach menu „Program” i „Kontakty” (22 nowe
  ikony zestawu, kontrakt skórek), separatory przy tekście; strony ustawień z ikonami na pulpicie i w nagłówkach,
  przycisk „Wszystkie ustawienia”, strona „Skórki” bez ucinanych opisów, pulpit telefonu w jednej kolumnie;
  przezroczysty margines cienia ramki skórki na Windows nie jest już biały (opis – ANALIZA: lista kontaktów,
  ustawienia, własna ramka okien). Zrzuty: `konto`, `dodatki`, `ustawienia`, `wyglad`, `telefon`
  (`t02a`, `t02b`). ☐ Sprawdzenie na Windows 11 (bez maszyny z Windows).
  Wydanie 0.8.7 (2026-12-12) zawiera te zmiany oraz obrazki i nagrania odebrane z sieci wtyczek w oknie rozmowy;
  pakiety Linux (tar.gz, deb, AppImage), Windows (zip) i Android (APK).
  Wydanie 0.8.8 (2026-12-13): odsłuch nagrania przed wysłaniem, wiadomości głosowe jako zwykły MP4 (słyszalne
  w kliencie GG), tryb zaznaczania i poprawki telefonu, „Ustawienia GG…” z arkusza telefonu otwiera stronę
  dodatku; pakiety Linux (tar.gz, deb, AppImage), Windows (zip i instalator NSIS `-setup.exe`) i Android (APK).
  Wydanie 0.9.2 (2026-12-14): rozmowy wideo na Linuksie (GStreamer) i rozmowy między serwerami bez STUN serwera
  konta; API 3 wtyczek: klucze RSA programu, hasło konta uzyskane z sieci, sieć lokalna (`protocol.lan`), login
  jak e-mail albo telefon (`protocol.login.email`), nagłówki `Origin` i `Referer`, pseudonimy uczestników
  konferencji; okno rozmowy nie wraca do kreski „nowe” przy przerysowaniu (przewijanie w ruchliwych pokojach);
  pakiety Linux x86_64 (tar.gz, deb, AppImage) i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.8 (2026-12-18): telefon (etap 12d, nowy interfejs) – listy z akcjami i listy przestawiane (R2:
  Dodatki, instalator, Moje awatary, Transfery, Źródła powiadomień, Sortowanie, Wyszukaj kontakty), Ustawienia
  z zapisem od razu, Archiwum i wizytówka na cały ekran, narzędzia zaawansowane z paskiem widoku (R3–R5), „Czaty:
  Moje | Przeglądaj” (R6); API wtyczek (opis w SDK): formatowanie wiadomości i ciche wiadomości w konferencjach,
  polecenia w menu uczestnika, obrazki w oknach wtyczek, konferencje tylko do odczytu, podpowiedzi w polu pisania,
  widoki wtyczek; SDK wtyczek w osobnym repozytorium `Hejka-IM-SDK`; rozmowy wideo na Linuksie z GStreamerem 1.24
  (Ubuntu 24.04) bez przerwania programu przy obrazie rozmówcy; paczki budowane na GitHubie
  (`.github/workflows/release.yml`) – Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS)
  i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.7 (2026-12-17): telefon (etap 12d) – Android: Wstecz na dnie stosu schodzi do pulpitu z działającym
  połączeniem, bez ANR przy zmianie czcionki i skali ekranu, powiadomienia o wiadomościach z nadawcą i treścią,
  „Odpowiedz” i „Oznacz jako przeczytane”, treść na zablokowanym ekranie (opcja); współczesne wiadomości domyślnie
  włączone, wariant wstawiania emotek; nowy interfejs telefonu: okna komputerowe w układzie telefonu (M2 – menu
  i arkusze nieprzezroczyste, stopki, Dodatki, Dźwięki, Usługi), rozmowa (M3 – bez samoczynnej klawiatury, błąd
  wysyłki z „Ponów”, emotki nad polem, pasek nagrywania, pasy pod paskami systemu w kolorze widoku), wspólne
  komponenty okien telefonu z poziomami i Wstecz (R0 – Lista zablokowanych, Zmień opis), pytania i formularze
  (R1 – arkusze pytań, formularz na cały ekran, wybór kontaktu, kreator konta, Forma doręczenia, okno wtyczki);
  wszędzie: wiadomości głosowe z serwera plików XMPP z odtwarzaczem i falką (wcześniej plik `.m4a`), falka
  odtwarzacza i odsłuch nagrania (CSP), nazwa pokoju z serwera w nagłówku, zakładki Import i eksport, nazwy kont
  sieci z wtyczek zamiast surowego JID; pakiety Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS)
  i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.6 (2026-12-16): API 3 wtyczek sieci – starsze wiadomości z sieci przy przewijaniu w górę
  (`history-request`/`history-page`), poprawki, wycofania i reakcje w konferencjach, temat konferencji w obie strony
  (`room-subject`, funkcja `subject`), polecenia wtyczek w oknie konferencji i w menu wiadomości (miejsce `message`),
  obrazki sieci poza kontaktami (awatar konta, konferencje, przestrzenie drzewa kanałów, uczestnicy – `kind`) i ikony
  poleceń z zestawu programu; okna otwierane 1,25 raza większe niż we wzorze (w granicach ekranu); dymki na Waylandzie
  w prawym dolnym rogu (layer-shell, 24a597d); okna wtyczek: odpowiedź w trakcie łączenia konta (5486040) i nowe okno
  zaraz po zamknięciu poprzedniego bez „Anuluj” (0c69907); wtyczka z wyjątkiem przy starcie – stan „błąd przy
  starcie” (6e9fcb7); Android: powiadomienia push XEP-0357 + UnifiedPush z bramką z ustawień (b700573); logowanie
  SCRAM-PLUS bez przechodzenia na PLAIN (66b75bf); dodatki wydania: Discord 1.15.2 (ponowne logowanie bez dublowania
  okien), GG 3.16.0 (przeczytanie i usuwanie wiadomości, prywatność konta, obrazki w konferencjach), IRC, EmLan;
  pakiety Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS) i Android (APK arm – aarch64 i armv7,
  APK x86_64).
  Wydanie 0.9.5 (2026-12-15): nowy widok rozmowy (nagłówek z siecią, stanem i poleceniami, dni, `/me`, uczestnicy
  pokoju według ról, wejścia i wyjścia w pokoju, Tab dokańcza pseudonim; na telefonie szuflada rozmów i gesty od
  krawędzi), API 3 wtyczek: drzewo kanałów (`channels`, `protocol.conversation`) – kolumna kanałów i przestrzenie
  w „Czatach”; menu podręczne z klawiaturą i „korytarzem” do podmenu, kontakty sieci z dodatków w osobnej grupie,
  zbiorowe zarządzanie zaznaczonymi kontaktami; Android – „Wstecz z podglądem” i „Udostępnij do Hejki”; strona
  „Kamera i mikrofon” w ustawieniach; pakiety Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS)
  i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.4 (2026-12-14): API 3 wtyczek sieci – losowość i czas programu, WebSocket prowadzony przez program,
  ciasteczka sesji, własne nagłówki (`plugin.headers`) i `PATCH`, magazyn konta (`store`), identyfikatory,
  poprawki, wycofania, reakcje i odpowiedzi w rozmowach, historia z sieci, stan własny z innego programu,
  wiadomości bez powiadomień, pliki do konferencji, rozmowy głosowe i wideo (`call-*`); dodatki Discord 1.12.0,
  EmLan 1.2.0 (rozmowy), IRC 1.2.0, GG 3.15.1; pakiety Linux x86_64 (tar.gz, deb, AppImage) i Android (APK arm –
  aarch64 i armv7, APK x86_64).
  Wydanie 0.9.3 (2026-12-14): komunikaty okna głównego jako wpisy widoku „Powiadomienia” zamiast pasków; lista
  pokoi sieci dodatków w widoku „Czaty”; API 3 wtyczek: przeczytane w innym programie (`read-elsewhere`), strefa
  czasowa (`host.utc_offset`), wpisy w „Powiadomieniach” dla wtyczek sieci (`news`), pobieranie porcjami
  (`Range`); pakiety Linux x86_64 (tar.gz, deb, AppImage) i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.1 (2026-12-13): konflikt zasobów jak w AQQ 3, zasoby kontaktu (priorytet, wybór zasobu, zakładka
  kontakt/zasób), poprawka czarnych okien po zamknięciu okna dialogowego (WebKitGTK 2.54), podmenu i pasek
  narzędzi w wąskich oknach, ramka skórki bez kompozytora, koniec rozmowy bez odbioru po 60 s; pakiety Linux
  (tar.gz, deb, AppImage), Windows (zip i NSIS) i Android (APK).
  Wydanie 0.9.0 (2026-12-13): kreator „Dodaj konto” z listą serwerów i rejestracją, bezpośrednie przesyłanie
  plików (Jingle, SI – etap 6), rozmowy audio/video (Jingle RTP; Linux – dźwięk przez GStreamer), źródła
  powiadomień RSS/Atom i IMAP (etap 10), wiadomości głosowe w jednym dymku z własnym odtwarzaczem; pakiety Linux
  (tar.gz, deb, AppImage), Windows (zip i NSIS) i Android (APK). Pakiety przebudowane tego samego dnia
  z poprawkami: autoryzacja własnego JID na liście kontaktów, AppImage z wtyczkami GStreamera (dźwięki w oknie
  i rozmowy audio; wcześniej proces strony padał przy pierwszym dźwięku) i ponowne uruchomienie programu, które
  pokazuje okno listy schowane do zasobnika (wcześniej druga kopia kończyła się bez śladu – „AppImage nie
  startuje”).
- ✅ **Okno rozmowy: przewijanie na dół i puste pole w skórce „Linie” na telefonie** (2026-12-12) – widok przy
  dole zostaje przy dole przy nowej treści, obrazkach i zmianie wysokości pola pisania, przewinięty w górę nie
  przeskakuje; na telefonie pole pisania i „Wyślij” w jednym rzędzie także w szablonach skórek (opis – ANALIZA,
  okno rozmów; zrzuty `t18-telefon-rozmowa-<skórka>` w scenariuszu `telefon`).
- ◐ **Wyszukiwarka na liście kontaktów – łatwy dostęp i naprawa na Androidzie.** Błąd: polecenie „Szukaj”
  z menu otwiera szukajkę z pustym tekstem, a `applyFilter` przy pustym polu od razu ją zamyka
  (`app/ui/main.js`, „szukajka”) – na komputerze otwiera się ją zwykle wpisaniem litery, na telefonie nie ma
  innej drogi. Naprawa: puste pole nie zamyka szukajki (zamyka Esc, Wstecz, przycisk ✕, Backspace na pustym
  polu – jak dziś na komputerze). Dostęp: ikona lupy na pasku widoków (zawsze widoczna, na telefonie także
  w menu kompaktowym), na Androidzie systemowe Wstecz zamyka szukajkę, klawiatura ekranowa otwiera się sama;
  szukanie po nazwie, JID i opisie, bez wielkości liter i polskich znaków.
  Zrobione 2026-12-12: puste pole nie zamyka szukajki, przycisk ✕, Backspace zamyka tylko na pustym polu;
  szukanie po nazwie, JID, pseudonimie i opisie bez wielkości liter i polskich znaków (`roster::fold`); przy
  szukaniu grupy są rozwinięte (wynik w zwiniętej grupie był niewidoczny i pomijany przez ↑/↓/Enter); pierwszy
  kontakt zaznaczany z wyniku dla bieżącego tekstu (wcześniej – z poprzedniego, gdy odświeżenie już trwało).
  Lupa (pasek telefonu, szybkie polecenia) i Wstecz już były. Zostało: sprawdzenie na telefonie.
- ✅ (2026-12-15: Ustawienia → Ogólne, `net_groups`; test `net::tests::net_groups_*`) **Kontakty GG w osobnej grupie:** opcja (Ustawienia → Lista kontaktów albo ustawienia konta GG) „Pokaż
  kontakty sieci GG w osobnej grupie” – grupa o nazwie sieci (albo konta, gdy kont GG jest kilka) zamiast grup
  z listy GG; ogólnie dla każdej sieci z dodatku (rodzaj sieci z `protocol`), nie tylko GG. Grupy na serwerze
  GG bez zmian (to tylko widok).
- ✅ (2026-12-15: `contacts_batch`, `contacts_message`, eksport zaznaczonych; testy `batch::tests`; grupy kontaktów sieci z dodatków – pominięte do edycji listy w API wtyczek; ☐ sprawdzenie na serwerze testowym zrzutem) **Zbiorowe zarządzanie kontaktami:** zaznaczanie wielu kontaktów – Ctrl+klik, Shift+klik (zakres),
  Ctrl+A w grupie; na telefonie tryb zaznaczania po przytrzymaniu (pole wyboru przy kontaktach, licznik
  i polecenia na pasku, Wstecz wychodzi z trybu). Polecenia dla zaznaczonych: Usuń (jedno potwierdzenie
  z liczbą), Przenieś do grupy / Kopiuj do grupy, Usuń z grupy, Zablokuj / Odblokuj, cofnij i nadaj
  autoryzację, wyślij wiadomość do wielu (wzór: AQQ „Wyślij do grupy”, jeśli jest – sprawdzić w ANALIZIE),
  eksport zaznaczonych. Zmiany listy na serwerze – jedną strofą `iq` na kontakt, z kolejką i podsumowaniem
  błędów; kontakty różnych kont i sieci – każde konto osobno (sieci z dodatku – gdy API wtyczek protokołowych
  dostanie edycję listy, etap 8). Granica danych: komenda Tauri z listą (limit liczby kontaktów, JID
  walidowane), test modelu i na serwerze testowym.
- ✅ (2026-12-15: `.avatar` także w oknie rozmowy audio/video, ramka edytora w kształcie skórki) **Kształt awatara wymuszony globalnie:** ustawienie skórki `skin.avatar` (`square` – kwadrat 1:1, `circle` –
  koło) obowiązuje we wszystkich miejscach – lista kontaktów, karta „Ja”, okno rozmowy i wiadomości, wizytówka,
  edytor awatara (podgląd), powiadomienia w programie, uczestnicy pokoju, Centrum akcji, okna wtyczek; obrazek
  dowolnych proporcji przycinany do środka (`object-fit: cover`), nigdy rozciągany. Wspólna klasa i zmienna CSS
  w kontrakcie skórek zamiast stylów w każdym oknie; skórka bez ustawienia – kwadrat.
- ✅ **Android – przebudowane menu:** przeniesione do 12b i zrobione tam (B – menu kompaktowe, C – arkusze akcji).

### 12b – telefon: interfejs dotykowy, menu kompaktowe i gesty ◐ (dawny etap 13)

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
- ◐ (2026-12-10: emulator – wsunięcie ~330 ms, wysunięcie przy Wstecz ~270 ms, bez animacji przy „ogranicz ruch”; gest Wstecz od krawędzi zamyka warstwę jak przycisk; podglądu „Wstecz z podglądem” nie ma – `OnBackPressedCallback` zawsze włączony, bez postępu gestu – ☐) **Stos widoków:** przejście widoku animowane (wsunięcie z prawej, wysunięcie przy Wstecz); systemowy gest
  Wstecz z podglądem (Android 14+, `enableOnBackInvokedCallback`) – sprawdzić, czy Tauri/WebView go przepuszcza
  (☐ 2026-12-12: bez urządzenia nie do sprawdzenia – wymaga zmiany `MainActivity` i testu na Androidzie 14+);
  własnego gestu „przesuń od krawędzi = Wstecz” nie dodajemy (konflikt z systemowym).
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
- ◐ (2026-12-10: okno główne, rozmowa, arkusze, okna pytań; emulator przy 130 %: lista, dolny pasek i arkusz menu czytelne (napisy szybkich poleceń w dwóch wierszach); 2026-12-12: ✅ Ustawienia – „Bezpieczeństwo” mieści się (`fieldset` bez minimalnej szerokości treści), pozycje pulpitu, przyciski stron i stopki, przełączniki i wiersze list ≥ 44 px (zrzut `telefon` t02a–t02c); ✅ zakładki arkusza menu 44 px; ✅ okna pokoi, usług, Ad-Hoc, certyfikatu, ulubionych, import/eksportu, rejestracji, wyszukiwania, zadań, wizytówki, konsoli i zablokowanych – reguły 360 px (zrzut t19a – dołączanie; reszta bez zrzutu); ☐ skala 130 % po tych zmianach – emulator) Pola dotyku ≥ 48 dp w całym programie (przegląd okien z etapu „Układ pozostałych okien”), czytelność przy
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
  `pokoje` na komputerze, przyczyna niezbadana, ☐).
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

### 12c – nowy widok rozmowy: komputer, telefon, rozmowa grupowa ◐ (dawny etap 14)

Propozycja użytkownika z 2026-12-15: nowy, uniwersalny widok okna rozmowy w trzech spójnych wariantach. Makiety
(Desktop 1:1, telefon w języku mobilnej listy kontaktów, rozmowa grupowa serwera Discord i pokoju XMPP) –
`docs/projekt/rozmowa.html`. Zachowanie grupowe wzorowane na kliencie RustCord (tylko zachowanie, kod
nieprzenoszony – licencja PolyForm Noncommercial). Stan: zlecenie wdrożenia 2026-12-15 (z gestami na telefonie) –
A, C2 i B zrobione (opcja `chat.header`, opis – `docs/ANALIZA.md` „Nowy widok rozmowy”); C czeka na opis
zdolności w API wtyczek i etap P dodatku Discord. Decyzja użytkownika 2026-12-15: szuflada na telefonie – „☰” albo
przesunięcie w prawo zaczęte ≥ 24 px od lewej krawędzi (skrajny pas zostaje systemowemu Wstecz).

- **Zasada:** jedna rama i jeden model wiadomości; dodatek opisuje **zdolności** (`reply`, `reactions`,
  `attachments`, `threads`, `spaces`, `channels`, `members`, `mentions`, `subject`, `voice-message`, `call`…), a
  widok pokazuje tylko zgłoszone elementy. Dodatek podaje dane (węzły, wiadomości, uczestnicy), nie HTML.
- **Miejsca widoku:** `rail` (przestrzenie: serwery, konta), `context` (drzewo: kategorie, kanały, wątki,
  głosowe; stany nieprzeczytane / wzmianki / wyciszone), strumień, `members` (role, stan), pole pisania (przyciski
  z zdolności). Skórki: nowe nieobowiązkowe miejsca `hk-slot` `rail`, `context`, `members`; istniejące (`compose`,
  `send`, `voice`) bez zmian – skórki bez nowych miejsc działają jak dziś.
- ✅ (2026-12-15: zrzut `07-rozmowa`) **A. Komputer, rozmowa 1:1:** zakładki zostają; nagłówek z siecią, stanem i akcjami, odpowiedź cytująca,
  reakcje, załączniki, jednolity pasek akcji. Odpowiedź, reakcje i załączniki – już były (etapy 6, 8b D); nowe:
  nagłówek z akcjami (Zadzwoń, Wideo, Szukaj, Historia, Wizytówka, „⋯”), polecenia zdjęte z paska narzędzi,
  kreski dni, `/me`; opcja Ustawienia → Rozmowa → „Nowy widok rozmowy” (`chat.header`, test odczytu).
- ✅ (2026-12-15: nagłówek z „‹”, „☰” i „⋯”, szuflada rozmów – szyna kont i pigułki Pokoje / Rozmowy, gesty od
  krawędzi – szuflada z lewej, uczestnicy z prawej; zrzuty `t13`, `t23`, `t24`; widok „Czaty” z przestrzeniami
  jako grupami-pigułkami i wątki z drzewa kanałów – zrzut `85e`; ✅ emulator (Android 16, 2026-12-15): nagłówek
  z „‹” zamiast paska widoku, szuflada przesunięciem od pasa przy lewej krawędzi, Wstecz zamyka szufladę;
  ✅ POCO: szuflada od pasa przy krawędzi, nie ze strefy 24 px, Wstecz zamyka szufladę; ☐ panel uczestników
  gestem od prawej krawędzi (pokój); ✅ 2026-12-21: szuflada i panel uczestników za palcem, sprężyna z szybkością
  palca, przerywalna animacja (Motion + @use-gesture; test dotyku w Chrome przez CDP); ☐ sprawdzenie na telefonie;
  ✅ 2026-12-21: gesty i animacje po badaniu na emulatorze – zamykanie szuflad gestem, sąsiedni widok za palcem,
  arkusz za nagłówek, płynne pierwsze otwarcie arkusza, nowy widok nad poprzednim (`docs/ANALIZA.md`); ☐ telefon;
  ✅ 2026-12-22: szuflada otwierana gestem ma treść (wysuwała się pusta), ciągnięcie także od samej krawędzi przy
  nawigacji trzema przyciskami, przerwany gest wraca (test dotyku w Chrome); ☐ telefon;
  ✅ 2026-12-22 (M4, decyzja użytkownika – wariant C „z kanałami”): szuflada nowego interfejsu to wspólna lista rozmów
  wszystkich sieci (Nieprzeczytane, Ostatnie), a na szynie – „Wszystkie rozmowy” i serwery sieci z drzewem kanałów;
  z kanału otwiera się na drzewie jego serwera; licznik na „☰” (`chat-drawer.js`); zakładki na razie bez zmian; ☐ telefon;
  ✅ 2026-12-21: widok po uruchomieniu na telefonie – Kontakty (było: Powiadomienia); arkusz akcji wiadomości bez „Wątek” i „Przypnij” – sieć nie ma ich w API) **B. Telefon** (`touch.modern`): dolny pasek widoków; widok „Czaty” – serwery i pokoje jako grupy jak na
  liście kontaktów (pigułki ±, wiersze 48 px, żółta odznaka, czerwona dla wzmianek); kanał z nagłówkiem jak
  w rozmowie 1:1, ☰ wysuwa kontekst (szyna + drzewo), uczestnicy z 👥; arkusz akcji wiadomości (reakcje,
  Odpowiedz, Wątek, Kopiuj, Archiwum, Edytuj, Przypnij, Usuń); odpowiedź gestem w prawo.
- ◐ (2026-12-15: kolumna drzewa kanałów z szyną przestrzeni, zwijane kategorie, wątki, głosowe, wzmianki,
  wyciszenia; uczestnicy i „Nowe wiadomości” – jak w pokojach; zrzut `85d2`; ☐ przypięte – brak w API; ☐ dodatek
  Discord – akcja `channels` w etapie P dodatku) **C. Rozmowa grupowa – serwer (Discord):** cztery zwijalne kolumny (szyna, drzewo kanałów, strumień,
  uczestnicy), linia „Nowe wiadomości”, wątki, przypięte, wzmianki, wyciszenia.
- ✅ (2026-12-15: zrzut `20-pokoj`; test `model::room_presence_notices_skip_listing_and_renames`) **C2. Pokój XMPP (MUC):** bez szyny, płaskie drzewo pokoi z konta, zakładki jak dziś; temat pokoju, uczestnicy
  według roli i afiliacji, wpisy stanu (wejście, wyjście, zmiana nicku), `/me`, wiadomość prywatna do
  uczestnika, zaproszenie, konfiguracja; bez reakcji i wątków. Nowe: nagłówek pokoju (liczba uczestników,
  pseudonim, Zaproś, „Pokój ▾”, Uczestnicy – zwija kolumnę), grupy uczestników z ★/◆/„(Ty)”, wpisy wejścia
  i wyjścia (`chat.room_notices`), Tab dokańcza pseudonim; drzewo pokoi konta – w szufladzie na telefonie.
  Na komputerze drzewo pokoi XMPP – ✖ (makieta C2: zakładki jak w AQQ; kolumna – tylko sieci z drzewem kanałów).
- ✅ (2026-12-15, decyzja użytkownika: tak; program 0.9.5) **API wtyczek 3:** funkcja `channels` (akcja z całym
  drzewem: przestrzenie, kategorie, kanały, wątki, głosowe; nieprzeczytane, wzmianki, wyciszenie) i zdolności
  `protocol.conversation` (`spaces`, `threads`, `voice`, `mentions`, `mute`); granica danych
  `hejka_core::channels` (do 2000 węzłów, nazwy do 100 znaków, rodzic przed dzieckiem, rodzaj zgodny ze
  zdolnościami) – testy `channels::tests`, `plugin::tests::protocol_plugin_channels_and_conversation`,
  `session::tests::api3_channels_tree`, `model::tests::channels_tree_kept_until_disconnect`; opis –
  `docs/WTYCZKI.md` „Drzewo kanałów”.
- ✅ **Kolejność:** A → C2 (istniejące pokoje XMPP) → B → C (Discord, wymaga etapu P dodatku); po każdym
  wariancie zrzut zmienionego okna (`tools/screenshots.sh`) i test na emulatorze.
- Rozstrzygnięte 2026-12-15: zakładki zostają obok drzewa; uczestnicy na telefonie – panel z prawej (gest od
  prawej krawędzi i 👥); zdolności w API wtyczek – tak.

### 12d – widoki telefonu: przepisanie okien komputerowych na układ mobilny ◐ (plan 2026-12-16)

Zlecenie użytkownika 2026-12-16: przegląd wszystkich widoków na emulatorze (0.9.6, Android 16, ok. 50 widoków)
i plan przepisania okien komputerowych na układ mobilny. Przegląd i zrzuty – `target/mobile-review/`
(`PLAN-MOBILNY.md` – inwentarz i błędy, `PLAN-PRZEPISANIA.md` – wzorce i układ docelowy każdego okna; poza repo).
Ponad AQQ (AQQ nie miał wersji na telefon) – odstępstwa do `docs/ANALIZA.md` § Android.

- ✅ (2026-12-21) Widok Powiadomień w nowym interfejsie według zaakceptowanego projektu: sekcje, filtry-pigułki,
  awatary według ustawień wyglądu, akcje w wierszu, grupa „dostępny”, pusty stan (Lit; zrzuty
  `telefon-powiadomienia` t30–t34); ☐ telefon; ☐ „Oznacz jako nieprzeczytane” z projektu (potrzebuje rdzenia).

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
  dotknięcie innej skórki ginęło – także na komputerze po „Zastosuj”); sprawdzane zrzutem x04a. ☐ Archiwum jako jedna przewijana historia z nagłówkami dat
  (decyzja P8 – teraz dzień po dniu); ☐ emulator.
- ◐ **R4 – profil:** wizytówka na cały ekran (zakładki jako sekcje, wybór konta przy własnej, „Zapisz” tylko
  przy własnej i „Pobierz dane z serwera” w K0); edytor awatara – pasek widoku z „Ustaw jako awatar” nad
  dotychczasową treścią. Zrzut x05. ☐ kadrowanie gestem (szczypanie); ☐ emulator.
- ◐ **R5 – narzędzia:** `Hejka.m.adopt` – pasek widoku nad dotychczasową treścią okna (kolumna, stopka zawijana,
  bez „Zamknij”): certyfikat („‹” = Anuluj), Zadania, Konsola XML („Wyczyść” w K0), Usługi („Odśwież” w K0),
  Ad-Hoc. Zrzuty x10–x12. ☐ import/eksport, ulubione, wygląd, Transporty; ☐ emulator.
- ◐ **R6 – „Czaty”: Moje | Przeglądaj** (2026-12-17, tylko `touch-modern`): przełącznik nad widokiem „Czaty”.
  „Moje” – pokoje, w których jesteś (`room_list_info.rooms`: konto, adres, nazwa), i ostatnie rozmowy
  (`recent_list`, bez pokoi z pierwszej sekcji) jako listy K2: dotknięcie otwiera (`recent_open`), „⋮” – Opuść
  pokój / Usuń z ostatnich; pusta lista z akcją „Przeglądaj pokoje”. „Przeglądaj” – dotychczasowa lista pokoi
  serwera i sieci dodatków bez zmian (wczytywana dopiero po wejściu w zakładkę). Ostatnia zakładka pamiętana do
  końca działania programu. Zrzuty: `telefon-narzedzia` x30–x35 (rozmowa, usunięcie z ostatnich, pusta lista,
  Przeglądaj, dołączenie do pokoju, pokój w „Moje”, Opuść pokój). ☐ emulator; ☐ telefon ARM.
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
- ☐ **R7 – sprzątanie:** reguły `.mobile` z plików okien do `mobile.css`, skórki przykładowe na telefonie, test
  na telefonie ARM.
- **Kolejność:** M1 → domyślne ustawienia → R0 → R1 → R2 → R3 → R4 → R5 → R6 → R7; M3 równolegle po R0. Po każdym
  etapie zrzuty zmienionych okien i test na emulatorze (`-gpu host`, kopia `pl.hejka.im.test`, serwer testowy).

## Android ◐

Jeden kod z komputerami; różnice okien w `app/src/platform.rs`, opis budowy i działania –
`packaging/android/README.md`. Wnioski z AQQ-RS (`../AQQ-RS/docs/PLAN.md` § Android) przeniesione na Hejkę.

- ✅ Widoki zamiast okien: rdzeń otwiera, szuka i zamyka okna przez `platform` (`open`, `is_open`, `emit_to`,
  `close`); na telefonie okno to ramka na stosie widoków w oknie głównym (do 8, `main.js` „Widoki”) z paskiem
  tytułu i Wstecz. Widok otwarty z innego przykrywa go, Wstecz odsłania poprzedni w stanie, w jakim był; strona
  w ramce korzysta z API okna głównego (`common.js`) – `close()` zamyka widok, `setTitle()` zmienia tytuł paska.
  Rozmowa po wiadomości przychodzącej nie zasłania bieżącego widoku (czeka na liście).
- ✅ (2026-12-11, zgłoszenie z telefonu POCO 2026-12-10: „nie otwiera się rozmowa”) Odtworzona aktywność przy
  żywym procesie (zmiana czcionki lub skali ekranu systemu, system zwolnił pamięć w tle, proces trzyma usługa
  połączenia) wczytuje stronę okna głównego od nowa: rdzeń zostawał ze stosem widoków sprzed odtworzenia, więc
  rozmowa „już otwarta” się nie otwierała (lista, „Powiadomienia”, powiadomienie systemu) aż do ponownego
  uruchomienia. Teraz okno główne zeruje stos przy wczytaniu (`views_reset`, test stosu), rdzeń zawsze podaje
  stronę widoku, a najstarszy widok, który wypada ze stosu, znika też z ekranu. Sprawdzone na emulatorze
  (Android 16, `settings put system font_scale`) – przed poprawką rozmowa się nie otwierała, po – otwiera się
  z listy, gestem i z „Powiadomień”. ☐ Sprawdzenie na telefonie POCO (telefon odłączony przy poprawce).
- ✅ Systemowe Wstecz: menu, okno dialogowe, widok, zaznaczenie, a na liście bez warstw – program schodzi do
  pulpitu z działającym połączeniem (etap 12d M1.1 – wcześniej system kończył aktywność uruchomioną nie z ikony).
- ✅ Odstęp od pasków systemu i klawiatury ekranowej (Android 15+ rysuje program pod paskami).
- ✅ Połączenie w tle: usługa pierwszoplanowa `ConnectionService` (typ `specialUse`, ciche stałe powiadomienie
  ze stanem kont – „Łączenie…”, „Brak połączenia – ponawianie próby”, „Połączono…”, „Połączono 1 z 2 kont,
  1 ponawia próbę”; treść liczy rdzeń, `platform::background_text`), włączana przez rdzeń, dopóki któreś konto
  łączy się albo jest połączone; pytanie o wyjątek od oszczędzania baterii raz, potem Ustawienia → Ogólne →
- ✅ **R8 – szablony Lit i jeden moduł widoków** (zlecenie użytkownika 2026-12-19; wydane od 0.9.17):
  - ✅ Nawigacja widoków w jednym pliku `app/ui/views.js`: `HejkaView` (strona – ramka widoku, podmiana API Tauri
    na API okna głównego, tytuł, własny pasek, komunikat po zamknięciu, Wstecz strony, znacznik „Napisz”) i
    `HejkaViews.host` (stos ramek okna głównego, animacje, zapas rozmowy, wiadomości ramek, Wstecz widoku na
    wierzchu). Z `main.js`, `common.js`, `mobile.js` i `chat.js` zniknęły bezpośrednie `window.parent.*` i
    `postMessage`; `views.js` wczytuje każde okno przed `common.js`. Zachowanie bez zmian. Sprawdzone: zrzuty
    `zablokowani`, `telefon-widoki`; stos ramek – test strony w Chrome (otwarcie, kolejność, zły adres, tytuł,
    pasek, komunikat, Wstecz najpierw w ramce, `close()` przez API Tauri, zamknięcie przez rdzeń). ☐ emulator.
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
- ✅ Powiadomienia: dymki na telefonie jako powiadomienia systemu (`tauri-plugin-notification`, jednobarwna mała
  ikona `ic_stat_hejka`); zgoda – pytanie przy pierwszym starcie; wiadomość do widoku rozmowy na wierzchu też
  powiadamia, gdy program jest w tle. Wiadomości od etapu 12d M1.3 – własne powiadomienie rozmowy
  (`MessageNotifier.kt`: nadawca, treść, „Odpowiedz”, „Oznacz jako przeczytane”, kanał z wyskakiwaniem).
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
- ◐ Wydanie 0.2.1 (2026-12-07, etap 5b – wygląd systemowy): jeden APK release dla ARM i x86 (`arm64-v8a`,
  `armeabi-v7a`, `x86_64`, `x86`), ten sam klucz, `versionCode` 2001; razem z nim Windows x86_64 (`.exe`
  w `.zip`, kompilacja skrośna `tools/build-windows.sh`) i AppImage x86_64. Na Androidzie wygląd systemowy idzie
  za jasnym / ciemnym motywem telefonu (kolory systemowe CSS), bez Fluent. Zbudowane i sprawdzone narzędziami:
  APK – `versionName` 0.2.1, cztery architektury, podpis zweryfikowany (`apksigner`; certyfikat SHA-256
  `b04dbab1…36b04ea`); `.exe` – PE32+ x86-64 (GUI); AppImage i `.deb` – `tools/build-linux.sh` z testem okna.
  Nieuruchomione na telefonie ani na Windows (Fluent – punkt etapu 5b).
- ✅ Pliki z okna na Androidzie (2026-12-08, sprawdzone na emulatorze z wydaniem 0.3.0): IPC Tauri na Androidzie
  przesyła bajty jako tablicę JSON, nie surową treść – wysyłka pliku, awatar, paczka dodatku i import kontaktów
  z pliku kończyły się błędem „Oczekiwano zawartości pliku”. Wspólne przyjęcie obu postaci z limitem i walidacją
  (`platform::invoke_bytes`). Wąski ekran: zawijana stopka „Formy doręczenia” i pasek edytora awatara, przybornik nad
  podglądem, karta obrazka w granicach dymka.
- ◐ Wydanie 0.3.0 (2026-12-08, etap 5b – własna ramka okien, styl hybrydowy, skórka Standard 1.1; etap 6 – pliki
  przez HTTP File Upload, transfery, awatary): APK release dla ARM i x86 (`arm64-v8a`, `armeabi-v7a`, `x86_64`,
  `x86`), ten sam klucz (certyfikat SHA-256 `b04dbab1…36b04ea`, `apksigner`), `versionCode` 3000; Windows x86_64
  (`.exe` PE32+ GUI w `.zip`); AppImage, `.deb` i `.tar.gz` – `tools/build-linux.sh` z bramką i testem okna
  (także wysyłka obrazka, transfery i awatar). Sprawdzone na emulatorze (Android 16, x86_64) – wysyłka pliku
  i awatar nie działały (poprawka niżej, w 0.3.1).
- ◐ Wydanie 0.3.1 (2026-12-08, poprawka plików z okna na Androidzie i układu na wąskim ekranie): APK release dla ARM
  i x86, ten sam klucz (`b04dbab1…36b04ea`), `versionCode` 3001; Windows x86_64 (`.exe` PE32+ GUI w `.zip`);
  AppImage, `.deb` i `.tar.gz` z bramką i testem okna. Sprawdzone na emulatorze: aktualizacja z 0.3.0 bez utraty
  danych, wysyłka obrazka z podglądem; wcześniej (APK x86_64 z tą poprawką) forma doręczenia, odbiór i pobieranie,
  transfery, edytor awatara, awatar na liście i w wizytówce. Nieuruchomione na telefonie ARM ani na Windows.
- ◐ Wydanie 0.4.0 (2026-12-08; sieć GG jako dodatek WASM, etap 8b – kopie wiadomości, prośba o uwagę, opóźnione
  wiadomości, czas kontaktu, potwierdzenia doręczenia, komendy Ad-Hoc – skórki z szablonami HTML i własna ramka
  okien): AppImage, `.deb` i `.tar.gz` (Linux x86_64) oraz jeden APK release dla `arm64-v8a`, `armeabi-v7a`,
  `x86_64` i `x86`, ten sam klucz (`b04dbab1…36b04ea`), `versionCode` 4000. Szybka budowa na prośbę użytkownika –
  bez bramki i testu okna w tym przebiegu (bramka zielona na tym samym kodzie przed scaleniem `xmpp-8b`).
  Nieuruchomione na telefonie ani na emulatorze.
- ◐ Wydanie 0.5.0 (2026-12-09; wszystkie skórki przykładowe wbudowane, skórki na wzór AQQ przepisane jako 2.0,
  przezroczysta ramka, cień okna, awatary 1:1 albo okrągłe, zestawy ikon i dźwięków skórek, szybsze duże listy
  kontaktów, przełącznik rozłączonych w grupie): AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką i testem
  okna (scenariusz `wtyczki` przeszedł za drugim razem – niestabilny czas odpowiedzi rozmówcy testowego) oraz
  jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86`, ten sam klucz (`b04dbab1…36b04ea`),
  `versionCode` 5000. Nieuruchomione na telefonie ani na emulatorze; przezroczystości i cienia nie sprawdzono
  z kompozytorem okien.
- ◐ Wydanie 0.5.1 (2026-12-09; etap 11 – „Wczytaj ostatnią rozmowę”, sortowanie trybu Kontakty w Centrum akcji):
  AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką jakości (377 testów ok) i zrzutami scenariusza
  `powiadomienia`, archiwum `.zip` z `hejka-im.exe` (Windows x86_64, kompilacja skrośna) oraz jeden APK
  release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86`, ten sam klucz (`b04dbab1…36b04ea`), `versionCode` 5001.
  Nieuruchomione na telefonie, emulatorze ani na Windows.
- ◐ Wydanie 0.6.0 (2026-12-10; etap 11 – rodzaje zdarzeń, suma nieprzeczytanych na karcie konta, widok startowy
  i stuknięcie w powiadomienie na telefonie; etap 8 – filtry wiadomości i `http-post` wtyczek; etap 5b – Acrylic
  na Windows 10): AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką jakości (362 testy ok), archiwum `.zip`
  z `hejka-im.exe` (Windows x86_64, kompilacja skrośna), jeden APK release dla `arm64-v8a`, `armeabi-v7a`,
  `x86_64` i `x86` (ten sam klucz) oraz dodatek `gg-2.1.hjk`; kopia publiczna – gofile.io. Zrzuty scenariuszy
  `powiadomienia`, `ustawienia` i `wtyczki` ok; pełny przebieg zrzutów staje w scenariuszu `wtyczki` – ☐ przycisk
  wtyczki klikany w stałym miejscu paska narzędzi rozmowy trafia w pełnym przebiegu (więcej przycisków po
  wcześniejszych scenariuszach) w „Wyślij plik”, a okno wyboru pliku zabiera klawiaturę (błąd skryptu, nie
  programu) – od 0.7.0 klikany według zrzutu (ostatni przycisk paska). Nieuruchomione na telefonie, emulatorze ani na Windows.
- ◐ Wydanie 0.7.0 (2026-12-10; etap 13 jako eksperyment – opcja „Nowy interfejs telefonu”: arkusz menu,
  dolny pasek widoków, arkusze akcji, okna pytań u dołu, gesty, „Wyślij” i pola 48 px; uprawnienie `VIBRATE`):
  AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką jakości i pełnym przebiegiem zrzutów (ok, także
  `wtyczki`), archiwum `.zip` z `hejka-im.exe` (Windows x86_64, kompilacja skrośna), jeden APK release dla
  `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz, wersja 7000) oraz dodatek `gg-2.1.hjk`; kopia
  publiczna – gofile.io. Telefon sprawdzony tylko trybem telefonu na komputerze (scenariusz `telefon`);
  nieuruchomione na telefonie, emulatorze ani na Windows; szczypanie i stos widoków – niesprawdzone.
- ◐ Wydanie 0.7.1 (2026-12-10; szybsze otwieranie okien – wspólny proces WebKit, skórka bez mignięcia;
  wirtualizowana lista i lista z pamięci przed połączeniem; poprawki z przebiegu etapu 13 G – Wstecz w widokach,
  przesunięcie w Czatach, przytrzymanie wiadomości): AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką
  jakości (scenariusze zrzutów `rozmowa`, `wyglad`, `telefon` – ok), `.zip` z `hejka-im.exe` (Windows x86_64),
  jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (wersja 7001). APK debug x86_64
  sprawdzony na emulatorze (etap 13 G); nieuruchomione na telefonie ani na Windows. Poprawka
  `tools/build-android.sh`: brał pierwszy APK według ścieżki zamiast najnowszego – do `dist` trafiał stary
  APK debug z innej budowy (0.3.1, `.test`).
- ◐ Wydanie 0.8.0 (2026-12-11; API 3 wtyczek – etapy 8 i 9, poprawka otwierania rozmowy po odtworzeniu
  aktywności Androida): AppImage, `.deb` i `.tar.gz` (Linux x86_64) – bramka ok, pełny test okna przerwany
  na zrzucie 03 (czarne okno pod Xvfb po aktualizacji WebKitGTK – znany problem środowiska), scenariusze
  `rozmowa` i `telefon` uruchomione osobno – ok; `.zip` z `hejka-im.exe` (Windows x86_64, bez instalatora –
  brak NSIS); jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz co 0.7.0,
  wersja 8000); dodatki – przykłady z `docs/przyklady` i `gg-3.3.hjk`. Bez Linuksa i Windows arm64 (brak
  narzędzi skrośnych). APK debug x86_64 sprawdzony na emulatorze; nieuruchomione na telefonie ani na Windows.
- ◐ Wydanie 0.8.2 (2026-12-11; bez 0.8.1): poprawki sieci z wtyczki wzorem dodatku GG dla AQQ – znacznik
  `[obrazek]` w podglądach i dymkach, zmiana hasła i usunięcie konta sieci ze strony konta, lista stanów sieci,
  pozycje zaznaczane w menu ikony sieci i okno „Konferencja <sieć>…”, nazwa konferencji w listach zamiast numeru;
  stan konta GG na dolnym pasku telefonu; okno rozmowy wczytane w tle na Androidzie. Paczki jak w 0.8.0:
  AppImage, `.deb` i `.tar.gz` (Linux x86_64) – bramka ok, pełny test okna znów przerwany na zrzucie 03 (czarne
  okno pod Xvfb, jak w 0.8.0), scenariusze `rozmowa`, `telefon` i `siec-wtyczki` osobno – ok; `.zip` z `hejka-im.exe` (Windows x86_64), jeden APK release dla
  `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz, wersja 8002); dodatki – przykłady z
  `docs/przyklady` i `gg-3.4.hjk`. APK debug x86_64 sprawdzony na emulatorze; nieuruchomione na telefonie ani
  na Windows.
- ◐ Wydanie 0.8.3 (2026-12-11): API 3 sieci z wtyczki – okna zapisu i otwarcia pliku (import, eksport
  i czyszczenie listy GG), `http-request` z tokenem sesji, `open-url` i `open` po działaniu użytkownika, własne
  przyciski i pola wyboru w oknach wtyczki, własny awatar sieci (`avatar-set`/`avatar-saved`), polecenia wtyczki
  i „Zmień awatar…” w menu ikony sieci i w arkuszu telefonu. Paczki jak w 0.8.2: AppImage, `.deb` i `.tar.gz`
  (Linux x86_64) – bramka ok, pełny test okna pominięty (`--skip-test`, czarne okno pod Xvfb od 0.8.0),
  scenariusze `rozmowa`, `siec-wtyczki`, `gg` i `telefon` osobno – ok; `.zip` z `hejka-im.exe` (Windows x86_64),
  jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz, wersja 8003); dodatki –
  przykłady z `docs/przyklady`, dodatek GG wydawany osobno. Nieuruchomione na telefonie ani na Windows.
- ✅ Dotknięcie powiadomienia o wiadomości otwiera rozmowę: identyfikator powiadomienia wraca z intencji
  (`ConnectionPlugin.kt`) kanałem do rdzenia, który zna rozmowę tylko dla własnych powiadomień (32 ostatnie).
- ✅ Układ pozostałych okien na wąskim ekranie (sprawdzone na emulatorze: konfiguracja pokoju z powiązaniami,
  wyszukiwanie, transporty, przeglądarka usług): panele jeden pod drugim, zawijana stopka, podmenu paska menu pod
  pozycją nadrzędną (obok wychodziło poza ekran).
- ✅ Menu kompaktowe jako domyślny styl okna głównego na telefonie (zamiast paska menu) – etap 5b „Styl okna
  głównego i menu kompaktowe”.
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
  telefon (2026-12-08, Xiaomi 23013PC75G, Android 15, arm64; kopia debug `pl.hejka.im.test` obok wydania
  użytkownika, serwer testowy przez `adb reverse`): połączenie, lista, stan i opis kontaktu, rozmowa w obie
  strony (polskie znaki, emoji), powiadomienie o wiadomości na wierzchu i w tle, usługa pierwszoplanowa, proces
  niezamrożony w tle (> 1 min), dotknięcie powiadomienia otwiera rozmowę, systemowe Wstecz (widok → lista →
  tło), przytrzymanie kontaktu – menu, menu kompaktowe, wygląd systemowy jasny i ciemny przełączany na żywo
  z motywem telefonu, okna na wąskim ekranie (Ustawienia, Skórki, Dodatki, Wtyczki, Transfery, Wizytówka) –
  działa. Z kontem użytkownika (jix.im, za jego zgodą, zasób „Test”): STARTTLS z certyfikatem sprawdzonym na
  urzędach Androida, wysyłka obrazka przez HTTP File Upload, podgląd, „Pobierz” do Pobranych, „Uruchom”
  i „Folder odebranych” (wybór programu systemu) – działa po poprawkach niżej.
- ✅ Poprawki po teście na telefonie (2026-12-08): klient HTTP z ALPN `http/1.1` (wysyłka na serwery z XMPP i HTTPS
  na porcie 443 – wszystkie systemy); odebrane pliki w systemowych Pobranych, „Uruchom” i „Folder odebranych”
  przez system (wcześniej nie działały); bez dublowania komunikatu błędu wtyczki (V8 zaczyna `stack` od
  komunikatu); napis „Wygląd systemowy nie ma podglądu.” na stronie Skórki; na telefonie tytuł rozmowy bez
  powtórzonego JID (gdy nick to sam JID – odstępstwo od „nick - JID - opis” wzoru: wąski pasek widoku) i bez
  napisu o upuszczaniu paczek w oknie Dodatków.
- ✅ Konflikt zasobu (2026-12-09, etap 8b B): drugie połączenie z tym samym zasobem – pierwsze kończy się stanem
  „Rozłączony” i komunikatem jak w AQQ (od 2026-12-13; wcześniej „Konflikt zasobów…” jak w AQQ-RS) zamiast wzajemnego wyrzucania bez końca; błąd strumienia rozpoznaje podsłuch
  strumienia (`hejka-xmpp/src/tap.rs`), bo `tokio-xmpp` go nie przekazuje.
- ✅ Czarne okna po zamknięciu okna dialogowego (2026-12-13, Linux): WebKitGTK 2.54.4 wywraca wspólny proces stron
  wszystkich okien, gdy okno zamyka się z fokusem w polu tekstowym (zadanie metody wprowadzania po utracie fokusu
  trafia na zamkniętą stronę – `WebPage::resetInputMethodStateAfterBlur`, ślad z rdzenia). Objaw: po „Dołącz do
  pokoju” → OK lista i rozmowa czarne, okno pokoju bez treści (scenariusz `pokoje`). `common.js` przed `close()`
  i `destroy()` zdejmuje fokus i czeka 30 ms.
- ✅ Wtyczka, która rzuca wyjątek od razu przy starcie (poza obsługą zdarzeń), zostawała w stanie „działa” bez
  komunikatu – błąd z `onerror` Workera nadpisywała pierwsza odpowiedź na `ping` (2026-12-16). Program dopisuje
  po skrypcie znak `loaded`; błąd przed nim albo `pong` bez niego – wtyczka zatrzymana, stan „błąd przy starcie”
  (`failed`) z komunikatem i wierszem (scenariusz `wtyczki`, wtyczka „Wyjątek”).
- ✅ DNS na Androidzie: `hickory-resolver` czyta serwery DNS przez kontekst Androida (`ndk-context`), którego
  Tauri 2.11 (`tao` 0.35) nie ustawia (wcześniej panika, 255be12). Program ustawia go raz przy starcie
  (`platform::init_dns`: JavaVM i aktywność z `tao`, globalna referencja do kontekstu aplikacji przez `jni`
  z Tauri; `ndk-context` 0.1.1 – decyzja użytkownika 2026-12-07). Do ustawienia próba połączenia czeka do 5 s;
  gdy się nie uda – droga zapasowa bez SRV (`hejka_xmpp::dns`: domena konta albo podany serwer, adres z funkcji
  systemu `getaddrinfo`) i przyczyna z podpowiedzią w stanie konta. Hosty `localhost` w trybie bez szyfrowania –
  jako 127.0.0.1, bez resolvera.

## Wielojęzyczność ◐ (zlecenie użytkownika 2026-12-21)

Program na razie tylko po polsku, gotowy do dodania języków; zasady – `docs/TLUMACZENIA.md`.

- ✅ Mechanizm w rdzeniu i w oknach (`hejka_core::i18n`, `app/src/i18n.rs`, `app/ui/i18n.js`), ustawienie języka
  (ukryte przy jednym), teksty z plików HTML, menu zasobnika, stany, okno „Lista zablokowanych” jako wzór.
- ✅ Narzędzie `tools/i18n.py` (`update`, `pseudo`, `report`, `check`) i krok w bramce.
- ✅ Witryna: polska strona źródłowa, angielska składana z `site/_jezyki/en.json`, wykrywanie języka i flagi.
- ☐ Pozostałe teksty okien i rdzenia przez `tr()`, okno po oknie – gałęzie `ui-api` i gestów są już scalone, nic nie
  blokuje. Stan 2026-12-22 (`tools/i18n.py report`): 586 tekstów objętych
  tłumaczeniem, zostało ok. 2357 napisów (liczone tylko te z polskimi literami).
- ☐ Teksty Androida (Kotlin), szablony skórek, `hejka-omemo`; tłumaczenia dodatków (zmiana API – do uzgodnienia).
- ☐ Pierwszy język poza polskim.

## Pomijane ✖

Jak w AQQ-RS (§ „Pomijane”): martwe serwery AQQ (konto administracyjne, staż, migracja z aqq.eu, aktualizacje,
katalog dodatków, pomoc, SMS), zewnętrzne serwisy (Dropbox, portale, YouTube), okna Windows/VCL bez odpowiednika.
