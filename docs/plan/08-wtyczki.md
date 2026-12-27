# Etap 8 – wtyczki i paczki dodatków ◐

Spis etapów: [PLAN.md](../PLAN.md)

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
  ustawienia, ostatni komunikat, usuwanie) i wtyczki w Ustawienia → Dodatki (od 2026-12-24 strona w Ustawieniach,
  osobnego okna nie ma – punkt niżej). Instalator (wzór `frmInstallAddon`)
  pokazuje uprawnienia; instalacja = zgoda, „Włącz wtyczkę po instalacji”.
- ◐ **Dodatki jako strona Ustawień** (2026-12-24, prośba użytkownika: jedno miejsce zamiast dwóch powtarzających
  się list). Okno „Dodatki” (`addons.html`/`.js`/`.css`) usunięte, całość w Ustawienia → Dodatki
  (`app/ui/settings-addons.js`): zakładki Wtyczki / Skórki / Emotikony / Dźwięki z liczbą (przy szukaniu – trafień),
  szukanie po nazwie, autorze, opisie i identyfikatorze, dodatki z błędem na górze, przełącznik wtyczki w wierszu,
  „Zainstaluj z pliku…”; wiersz otwiera stronę dodatku (powrót „‹ Dodatki” albo Esc). Włączanie, „Użyj”
  i usuwanie zapisują się od razu. Na telefonie strona nie jest już ukryta. API wtyczek bez zmian; kontrakt skórek
  bez okna `addons` (klasa `.addons-window` – alias okna instalatora). Sprawdzone: testy
  `addon_places_in_settings_have_checked_ids`, `window_frames_follow_the_pattern`, `every_window_loads_i18n_first`,
  przebieg w przeglądarce z atrapą mostu (komputer, telefon, po angielsku), pełna bramka i zrzuty programu na Linuksie
  (`dodatki`, `wtyczki`, `wtyczki-polozenie`, `telefon-okna`, `telefon-widoki`). `wtyczki-otwieranie` też przechodzi
  (stanął na Archiwum, bo na ekranie testowym bez menedżera okien Esc szedł do innego okna – poprawiony scenariusz).
  Prawdziwy telefon (OnePlus 6T, Android 10, 2026-12-25): lista, strony wtyczek i skórek, szukanie, Wstecz
  i przejście ze strony „Dźwięki”. ☐ Windows.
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
  - ✅ **Host WASM:** moduł `.wasm` z paczki `.hjk` (`plugin.module`, tylko binarny, do 16 MiB, do 0.9.30 – 8 MiB) w piaskownicy `wasmi`:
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
- ✅ Twardsza izolacja IPC (od 0.9.29): CSP bez `ipc:` i `http://ipc.localhost` – polecenia idą mostem
  `postMessage`, niedostępnym w Workerze; surowe bajty (paczki, import kontaktów) idą jako base64. Zmierzone
  2026-12-25 (Linux, wersja debug): `roster_view` z 3674 kontaktami (908 kB) – 118 ms zamiast 78 ms, małe polecenia bez zmian.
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
- ✅ Dziennik wtyczki w programie (2026-12-22): karta „Dziennik” na stronie wtyczki sieci (także na telefonie) zamiast
  samego logcat; wpisy wtyczki, jej błędy i start sesji. API wtyczek bez zmian.
- ✅ Narzędzia debugowania wtyczek (2026-12-26): karta „Debugowanie” na stronie każdej wtyczki (JS i WASM) – zapis
  zdarzeń, akcji z wynikiem, czasem i błędem, konsoli wtyczki JS i zmian stanu, filtr, „Tylko błędy”, kopiowanie,
  uruchomienie od nowa. Domyślnie wyłączone, tylko w pamięci, hasła i treść połączeń ukryte. Błędy wtyczek JS podają
  wiersz w `plugin.js`. API wtyczek bez zmian. Scenariusz `wtyczki-debugowanie`. ☐ Sprawdzenie na telefonie.
- ✅ Wpis dziennika „wolna obsługa zdarzenia” podawał zawsze „event” zamiast nazwy zdarzenia (2026-12-26).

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

## Własne okna konta wtyczki sieci ◐ (zlecenie i zgoda użytkownika 2026-12-25, API 3, od 0.9.30)

Wtyczka sieci zastępuje okna konta programu własnymi, z polami, jakich potrzebuje jej sieć.

- ✅ Sekcja `account.windows` na najwyższym poziomie `addon.json`: `add`, `register`, `edit`, `password`, `remove` – tylko
  okna, które wtyczka zastępuje. Starszy program ją pomija.
- ✅ Zdarzenie `account-window` i widok `account`; połączone konto dostaje je w swojej sesji, inaczej działa **sesja
  konfiguracji** (`hejka-wasm` `session/account.rs`, `app/src/account_windows.rs`): `start` bez `connect`, bez rozmów
  i kontaktów, z tymczasowym magazynem, który po zapisie przechodzi na konto.
- ✅ Akcje `account-save` i `account-delete` tylko po przycisku użytkownika, raz na kliknięcie; usunięcie potwierdza
  program. Po 10 s bez okna wtyczki albo po jej błędzie program proponuje swoje okno.
- ✅ Pole widoku `password: true` – zamaskowane, bez wartości początkowej, poza dziennikiem.
- ✅ SDK: rozdział „Od programu 0.9.30: własne okna konta”, budowniczy w Ruście, przykład „Przekaźnik”.
- ✅ Dodatki: WhatsApp od 0.3.0 (kraj i numer, bez hasła), GG od 3.28.0 (numer, hasło, serwer, odnośniki do strony sieci;
  dodanie i logowanie sprawdzone w oknie z serwerem testowym) i Discord od 1.37.0 (hasło, kod QR albo token; sprawdzone
  testami i podglądem widoku, bez prawdziwego konta).
- ☐ Sprawdzenie na telefonie i na Windows.
- ✅ Obrazek w oknie wtyczki (`dialog`) rośnie z oknem do 440 px (było 120 px – kod QR był za mały do zeskanowania).
