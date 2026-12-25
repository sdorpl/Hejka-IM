# Etap 8b – XMPP: zgodność z AQQ 3.0 i współczesne rozszerzenia ◐

Spis etapów: [PLAN.md](../PLAN.md)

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

- ✅ **Archiwum na serwerze (MAM, XEP-0313) ze stałymi identyfikatorami (XEP-0359):** pobranie brakującej
  historii po zalogowaniu do archiwum lokalnego (bez dubli – po identyfikatorze), historia pokojów z MAM zamiast
  `maxstanzas`. ✅ rozmowy: po połączeniu (archiwum programu włączone) pobranie od punktu ostatniej synchronizacji
  (pierwszy raz – 14 dni), stronami po 100, do 2000; `stanza-id` (tylko nadany przez własny serwer) i `origin-id`
  w archiwum, dwa razy ta sama wiadomość się nie zapisuje. ✅ (2026-12-23) pokoje z archiwum: po ponownym wejściu
  brakujące wiadomości z przerwy, a przewinięcie w górę pobiera starsze stronami po 50; pierwsze wejście – jak dotąd
  ostatnie wiadomości od pokoju. ✅ (2026-12-23) wiadomości pobrane po przerwie są nieprzeczytane.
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
  i wycofanie zmieniają też archiwum. ✅ (2026-12-23) odpowiedzi, poprawki, wycofanie i reakcje także
  w pokojach, które nadają wiadomościom identyfikatory; ✅ (2026-12-23) przeczytane na innym urządzeniu (XEP-0490). Scenariusz zrzutów `wiadomosci`.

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
  ✅ (2026-12-23) pliki zaszyfrowane (`aesgcm://`, XEP-0454); domknięcie sesji pustą wiadomością po kluczu
  wstępnym i naprawa zepsutej sesji; kłódka w archiwum programu; opcja szyfrowania domyślnie; usunięcie konta
  kasuje jego klucze. ☐ Sprawdzenie z prawdziwym Conversations/Gajimem; ✅ (2026-12-23) OMEMO w pokojach
  tylko dla członków, z jawnymi adresami (`session/room_msgs.rs`, `tests/rooms.rs`, scenariusz `omemo-pokoj`).
  ☐ W jednym przebiegu scenariusza drugi klient nie wszedł do pokoju w 20 s; 29 powtórzeń (15 pod obciążeniem) tego
  nie odtworzyło, przyczyna nieznana.
  ✖ OMEMO 2 (`urn:xmpp:omemo:2`) – inny protokół sesji niż w libsignal; własnej kryptografii nie piszemy (decyzja
  użytkownika 2026-12-19).
- ✅ Logowanie: SCRAM z wiązaniem kanału (`-PLUS`), SASL2 + Bind2 (XEP-0388, XEP-0386) i szybkie ponowne logowanie
  (FAST, XEP-0484). ✅ SCRAM-PLUS (2026-12-16, `hejka-xmpp/src/sasl_login.rs`): własny wybór mechanizmu zamiast
  `client_login` z `tokio-xmpp` – `-PLUS` z wiązaniem `tls-exporter` (TLS 1.3), gdy serwer ogłasza ten typ
  (XEP-0440), potem SCRAM bez wiązania (flaga `y`, gdy serwer nie ogłasza `-PLUS`), na końcu PLAIN; wcześniej przy
  TLS 1.3 serwer z samym SCRAM (bez `-PLUS`) dostawał hasło przez PLAIN. Podpis serwera SCRAM sprawdzany. Serwer
  testowy loguje SCRAM-SHA-1/256 (serwerowa część `sasl`) i – na życzenie – tylko PLAIN (test
  `login_prefers_scram_and_falls_back_to_plain`); prawdziwe konta (test `live_login`, `--ignored`, 2026-12-16):
  jix.im (ejabberd, TLS 1.3, SCRAM-SHA-1-PLUS) i jabster.pl (tylko PLAIN) – logowanie działa. ✅ SASL2, Bind 2,
  FAST (2026-12-23, `hejka-xmpp/src/sasl2_login.rs`, zlecenie użytkownika): logowanie, zasób, Stream Management albo
  wznowienie sesji i token w jednej wymianie, bez restartu strumienia. Działa samo, gdy serwer to ogłasza – bez
  nowej opcji. `tokio-xmpp` 6 nie ma klienta SASL2, więc w `vendor/tokio-xmpp` jest kopia z małymi zmianami (opis:
  `HEJKA.md`, licencja MPL-2.0; ścieżka zamiast `[patch]`, bo dodatki budują się z tych samych skrzynek). Testy na
  serwerze testowym (`TestServer::set_fast`): token, odrzucony i przeterminowany token, wznowienie, nowa sesja, Bind 2
  bez Stream Management, serwer zrywający SASL2. ☐ Prawdziwy serwer z SASL2 niesprawdzony: jix.im i jabster.pl go nie
  ogłaszają (2026-12-16), więc tam nic się nie zmienia; niesprawdzone też HT-SHA-256-EXPR na żywym TLS (tylko test
  jednostkowy).

### F. Uzupełnienie po przeglądzie XEP-ów (zlecenie użytkownika 2026-12-23) ✅

Porównanie kodu z zestawem zgodności XEP-0479 (2023, nowszego nie znaleziono). Kolejność: F1, F2, F3, każdy punkt
osobnym commitem. Gałąź `xep-uzupelnienie`.

- ✅ **F1 – moderacja w pokojach (XEP-0425, `urn:xmpp:message-moderate:1`)** (2026-12-23).
  - Odbiór: `<retract>` z `<moderated>` wyłącznie od samego pokoju (adres bez pseudonimu); od uczestnika – odrzucone.
    `id` to `stanza-id` nadany przez pokój. Zdarzenie `RoomMessageRemoved` zmienia okno i archiwum programu (także
    wiadomość starszą niż dziennik sesji): treść znika, zostaje „Wiadomość usunięta przez moderatora” z powodem (jeden
    wiersz, do 300 znaków). Późniejsza poprawka autora nie przywraca treści. Działa z opcją „Wycofywanie wiadomości”.
  - Historia: ślad `<retracted>` z archiwum pokoju (MAM) – przy uzupełnianiu po przerwie i na stronie historii – jako
    wiadomość usunięta, także gdy treść mamy już zapisaną. Ślad po poprawce (`<replace/>` w śladzie, XEP-0425 0.3.1)
    liczy się do pierwotnej wiadomości, bez osobnego wiersza.
  - „Usuń wiadomość…” w menu wiadomości, z opcjonalnym powodem: tylko dla moderatora i tylko, gdy pokój ogłasza tę
    możliwość. Bieżącą własną wiadomość nadal się wycofuje. Odmowa pokoju – komunikat, wiadomość zostaje.
  - Testy na serwerze testowym: usunięcie, podszycie się uczestnika, brak uprawnień, nieznana wiadomość, poprawka po
    usunięciu, ślad po przerwie i na stronie historii; okno – scenariusz `moderacja`.
- ✅ **F2 – TLS od początku połączenia wybierany sam (XEP-0368).** Dotąd tylko po wybraniu w ustawieniach konta.
  - Serwer z DNS: rekordy `_xmpps-client` i `_xmpp-client` razem, według wspólnych priorytetów i wag (RFC 2782), najwyżej
    8 serwerów po kolei, każdy z własnym limitem czasu (`hejka-xmpp::srv`, bez rozwidlenia `tokio-xmpp`). Cel `.` – brak
    usługi; gdy nic innego nie ma, program nie łączy się z samą domeną. Bez rekordów: domena, port 5222, STARTTLS.
  - Do `_xmpps-client` zawsze TLS od razu, do `_xmpp-client` zawsze STARTTLS; certyfikat sprawdzany tak samo, SNI –
    domena konta, ALPN `xmpp-client`. Nigdy bez szyfrowania. Odrzucony certyfikat kończy próby, a logowanie jest już po
    wyborze serwera – żaden z tych błędów nie prowadzi do następnego rekordu.
  - Bez zmian: serwer podany ręcznie, jawne „TLS od początku”, serwer pośredniczący, Android bez DNS systemu.
  - Zapisane `start_tls` było wartością domyślną, więc znaczy teraz „Wybierane samo”; samo STARTTLS – po podaniu serwera
    ręcznie.
  - Testy: kolejność i wagi, cel `.`, brak rekordów, limit, następny serwer po braku połączenia, stop po złym
    certyfikacie, rodzaj szyfrowania zgodny z rekordem. Nie sprawdzono na prawdziwym serwerze.
- ✅ **F3 – formatowanie z innych klientów (XEP-0393, `urn:xmpp:styling:0`)** (2026-12-23).
  - Rozmowy i pokoje Jabbera: `*pogrubienie*`, `_kursywa_`, `~przekreślenie~`, kod w wierszu, blok kodu i cytat jako
    zakresy stylów (`hejka-core::format::from_styling`, limit `MAX_SPANS`); reguły XEP-a, inne niż `from_markup`. Także
    poprawki, strona historii pokoju i własne wiadomości. `<unstyled/>` wyłącza formatowanie wiadomości.
  - ✅ (od 0.9.29) Odbiór znaczników XEP-0394 (`urn:xmpp:markup:0`, `session/extras.rs`): pogrubienie, pochylenie,
    przekreślenie, kod, blok kodu i cytat; mają pierwszeństwo przed znakami XEP-0393. Gdy program zmienił treść
    (oczyszczenie, odcięty cytat odpowiedzi), zakresów nie ma, bo pozycje by się rozjechały. Listy zostają tekstem.
    Wysyłania XEP-0394 nie ma.
  - Znaki formatujące zostają w treści, w oknie przygaszone (`Span::mark`, klasa `fmt-mark`); archiwum i kopiowanie mają
    oryginał. Wiersze wczytane z archiwum programu są bez stylów, jak w sieciach wtyczek.
  - Opcja „Formatowanie w rozmowach Jabbera” we „Współczesnych wiadomościach” (`chat.styling`), domyślnie włączona.
    Wysyłana treść bez zmian. API wtyczek bez zmian: `mark` nie jest odczytywany od wtyczek.
  - Testy: przykłady z XEP-a, znaczniki niedomknięte i zagnieżdżone, bardzo długa treść, `<unstyled/>`, wyłączona opcja;
    okno – scenariusz `formatowanie`.

Później, bez zlecenia: kolory osób jak w innych klientach (XEP-0392), opis plików z miniaturą (XEP-0385/0447),
zaproszenia do założenia konta (XEP-0379/0401).

Kolejność: A (zgodność 1:1, najpierw carbons i opóźnione wiadomości), B, C, D, E, F. Każda pozycja to nowa strofa,
więc w tym samym commicie walidacja na granicy danych, test na serwerze testowym (`testserver`) i wpis w
`FEATURES` (`session/services.rs`), gdy program ogłasza możliwość.
