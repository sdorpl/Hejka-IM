# Rozbudowa dodatku GG o funkcje klienta GG ◐ (plan 2026-12-11, zlecenie użytkownika; dodatek 3.6–3.7 – wymaga programu 0.8.3)

Spis etapów: [PLAN.md](../PLAN.md)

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
  serwer numerem testowym (lista z usługi, zmiany, katalog). ◐ Duża lista: limit odpowiedzi
  `http-request` wynosi od programu 0.9.21 8 MiB, a dodatek (2026-12-25, gałąź `gg-poprawki`, niescalona) czyta listę
  ponad 3 MiB porcjami danych (starszy program – od 1 MiB); sprawdzone na 9990 kontaktach z serwerem testowym,
  ☐ czy usługa GG przyjmuje odczyt wybranych danych – numerem testowym.
- ✅ Dodatek 3.6: zdarzenia JSON serwera (`EVENT110` 0x84: rodzaj 2 = JSON, typ tekstowy w polu 4) rozdzielane
  według typu (`vegas/roulette_result`; inne – pomijane) i potwierdzane `ACK110` rodzaju 6 z polem „zrozumiane”
  (jak klient GG); serwer testowy wysyła zdarzenia i liczy potwierdzenia. ✅ Powiadomienia `notifications/*` –
  dodatek 3.12 (niżej).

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
