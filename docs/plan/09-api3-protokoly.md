# Rozbudowa API wtyczek protokołowych – API 3 (dla reszty etapu 9) ◐

Spis etapów: [PLAN.md](../PLAN.md)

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
   Decyzje: XMPP w komunikatorze Hejka IM nie ma okna zgody na transfer (pliki przez serwer; Jingle doszło później – etap 6), więc pytanie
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
   `read-elsewhere`), ✅ IRC (1.5.0, 2026-12-30: znacznik `draft/read-marker` z IRCv3).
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
     z okna pokoju – ✅ od 0.9.14 (`room-send` z `reply_to`); pokoje Jabbera mają
     poprawki, wycofanie i reakcje osobno (etap 8b D, ✅ 2026-12-23). Test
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
       emoji serwera. ✅ obrazki własnych emoji serwera – niżej, „Własne emoji sieci”.
     - ◐ **Własne emoji sieci** (zlecenie użytkownika 2026-12-22, od 0.9.23; opis API – SDK, „Własne emoji sieci”): znacznik
       `{emoji:<id>:<nazwa>}` w treści i reakcjach (tylko emoji z pola `emojis` wiadomości), akcja `emoji-set` (zestawy
       w oknie wyboru, z wyszukiwaniem), `emoji-get` → `emoji-image` (pamięć `emoji/<wtyczka>/`, do 4000 plików), pole
       `emoji` podpowiedzi. Kod: `hejka-core/src/emoji.rs`, `hejka-wasm/src/session/emoji.rs`, `app/src/emoji.rs`,
       `app/ui/emoji.js`. Używa go dodatek Discord (etap 17). ✅ obrazki w oknie „Historia” (2026-12-23),
       ✅ zestawy sieci w oknie emotek pola pisania – zakładki za zestawami programu, wstawiają `:nazwa:` (2026-12-23; zrzuty
       `85d9`–`85d9c`), ☐ prawdziwe konto i telefon.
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
       Archiwum trzyma sam tekst (bez zmiany formatu);
       ✅ poprawiona własna wiadomość zachowuje w nim adresy odnośników z napisem (2026-12-23); XMPP: XEP-0393 ✅, XEP-0394 ✅ odbiór (etap 8b). Testy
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
   - ◐ **Położenie i odświeżanie gestem** (zlecenie użytkownika 2026-12-23; program 0.9.25, dodatek GG 3.27.0):
     - ✅ **Odświeżanie widoku wtyczki** – pole widoku `refresh: true`: pociągnięcie w dół na dotyku
       (`Hejka.touch.pull`), przycisk „Odśwież” oraz F5/Ctrl+R na komputerze; wtyczka dostaje `view-event`
       z `action: "refresh"`. Lista kontaktów zostaje bez tego gestu (decyzja z etapu 13).
     - ✅ **Położenie dla wtyczek** – sekcja `location {reason}` w `addon.json`, akcja `location-get`, zdarzenie
       `location-reply` (sieci) i `hejka.location()` (JS). Okno „Położenie” samo mierzy położenie urządzenia;
       wtyczka dostaje współrzędne co 0,01° (ok. 1 km). „Nie pytaj ponownie” – kolejne prośby mierzą bez okna;
       zgodę cofa się na stronie dodatku.
     - ✅ „Udostępnij położenie…” w menu rozmowy i pokoju – odnośnik do mapy w polu pisania.
     - ✅ GG: „W pobliżu” w kryteriach losowania (`lat`, `lng` w zapytaniu), pociągnięcie karty losuje dalej.
     - ✅ Emulator Androida: gest, pytanie systemu, stała zgoda i nowe położenie po przeniesieniu.
     - ☐ Pomiar na prawdziwym urządzeniu (GeoClue, Windows, macOS, telefon) i losowanie w pobliżu na prawdziwym serwerze GG.
   - ✅ **Odnośnik do konferencji i przeczytany wpis (od 0.9.27, 2026-12-24, za zgodą użytkownika; ogólne, nie dla jednej
     sieci):**
     - ✅ Zakres `styles` z `room` (i `message`, `time`), na liście `host.styles`: klik przechodzi do konferencji albo
       wysyła `room-join`, potem do wiadomości. Granica danych: `hejka-core/src/format.rs`; sieć bez `rooms` – błąd akcji.
     - ✅ Akcja `news-read {source, key}` – wpis „Powiadomień” przeczytany w innym kliencie sieci.
   - ◐ **Braki Discorda w API (od 0.9.26, zlecenie 2026-12-24 z raportu braków; głos i wideo pominięte na życzenie
     użytkownika)** – bez nowych nazw w `protocol.features`, wtyczka rozpoznaje po `host.version`:
     - ✅ `message-error {id, to|room, text}` – powód pod niewysłaną wiadomością; `message-encrypted` i pole `encrypted`
       (kłódka przy wierszu).
     - ✅ Ankiety: pole `poll` w `message`, `room-message` i `history-page`, akcja `poll-update`, zdarzenie `poll-vote`.
       Granica danych w `hejka-core/src/poll.rs` (pytanie 300 znaków, do 25 odpowiedzi po 100, liczniki do 9 999 999);
       zła ankieta nie gubi wiadomości, trafia do dziennika wtyczki.
     - ✅ `chat-state` z `room` + `from` + `nick` do programu; zdarzenie `chat-state {room, state}` tylko gdy
       `room-joined` miało `typing: true`.
     - ✅ `open` z `window: "message"` (`id` albo `room`, `message`, `time?`) – przejście do wiadomości.
     - ✅ `open-file` z `transfer: true` → `open-file-reply {request, transfer, name, size}` (albo anulowano, albo `error`);
       numer użyteczny w `http-request` jako `file`. Okno wyboru nadal tylko do 60 s po poleceniu użytkownika i raz na
       polecenie – świadomie nie poluzowano (ochrona przed wtyczkami), więc dodatek Discord wybiera plik przed opisem
       i przed poleceniem bota.
     - ✅ Drzewo kanałów: rodzaj `forum` (klik = `room-join`; `room-left` bez `reason` = cicho).
     - Testy: `hejka-wasm` `api3_` (74), `poll` i `channels` w `hejka-core`, `hejka-app` model (39), scenariusz okna
       `siec-wtyczki` (ankieta widoczna, głos z okna dociera do wtyczki).
     - ☐ Prawdziwe konto Discorda i telefon.
15. ✅ **API 0.9.29** (zgoda użytkownika na trzy zmiany API: 2026-12-25; opis – SDK, „Od programu 0.9.29” i „Tłumaczenia
    dodatku”). Sprawdzone testami jednostkowymi sesji i scenariuszem `siec-wtyczki` (rozmowa grupowa z dwoma łączami
    natywnymi i obrazem próbnym).
    - ✅ **Kłódka rozmowy**: akcja `chat-encryption` (`on`/`off`/`untrusted`/`none`) i zdarzenie `chat-encryption`
      po kliknięciu. Stan podaje wtyczka, bo tylko ona zna swoje szyfrowanie; trwa do końca sesji.
    - ✅ **Rozmowy grupowe**: sekcja opisu `group_calls` (`max` 3–4, sieć z `calls` i `rooms`), `host.group_calls`,
      zdarzenia `group-call-start`/`-join`/`-leave`, akcje `group-call`, `group-call-peer`, `group-call-ended`
      (`session/calls.rs`, `app/src/group_calls.rs`, okno `group-call`). ☐ Windows/WebRTC i telefon.
    - ✅ **Tłumaczenia dodatków**: `languages`, `texts` w `start`, `host.language`, w JS `hejka.tr`/`hejka.trn`.
16. ✅ **API 0.9.29 dla sieci z własnym szyfrowaniem** (zgoda użytkownika: 2026-12-25; potrzebne dodatkowi WhatsApp;
    opis – SDK, „Od programu 0.9.29: potwierdzony zapis…”). Sprawdzone testami sesji (`hejka-wasm` `api3_store_sync`,
    `api3_media_from_plugin_data`, `api3_http_body_in_parts`, `api3_room_acks`) i modelu.
    - ✅ **Potwierdzony zapis**: `store-sync` → `store-saved` (`session/store.rs`, odstęp 200 ms, prośby łączone).
    - ✅ **Naprawa zapisu magazynu konta**: od 0.9.4 plik powstawał dopiero na końcu sesji (termin pierwszego zapisu
      był zawsze o chwilę późniejszy niż chwila sprawdzania), więc awaria gubiła całą sesję zmian. Nieudany zapis jest
      teraz ponawiany.
    - ✅ **`media` z `data`** do 4 MiB – nagrania i obrazki odszyfrowane przez wtyczkę od razu w rozmowie.
    - ✅ **`http-part` i `parts`** – treść żądania do 64 MiB w porcjach.
    - ✅ **`message-ack` z `room`** – ✓ i ✓✓ przy własnych wiadomościach w konferencji.
    - ☐ Okno programu z prawdziwą siecią i telefon.
17. ◐ **API 0.9.34: stany rozmów, znikające wiadomości, plik w konferencji, role** (zlecenie użytkownika: 2026-12-26 –
    siedem potrzeb z planu dodatku WhatsApp i nic poza nimi; opis – SDK, „Od programu 0.9.34”). Sekcje opisu są na
    najwyższym poziomie, więc starszy program je pomija.
    - ✅ **`chat_state`** (`hide`, `mute`, `pin`, `archive`): zdarzenia i akcje `message-hide`, `chat-mute`, `chat-pin`,
      `chat-archive` (`hejka-wasm` `session/chat_state.rs`, `hejka-core/src/chat_state.rs`, `app/src/chat_state.rs`,
      okna: `chat-flags.js`). Na akcję nie wraca zdarzenie. Stan w `chat-state.json`, do 5000 rozmów na konto.
    - ✅ **`expires`** w `message`, `room-message`, `history-message` i `history-page`.
    - ✅ **`file-offer` z `room` i `nick`**.
    - ✅ **`role`** w `room-participant` i sekcja `command_roles` – sprawdzana w oknie i w komendzie programu.
    - ✅ **`message-expires`** (`to` albo `room`, `id`, `sent`, `expires`; zgoda użytkownika 2026-12-27) – termin wiadomości,
      która już jest w rozmowie, więc także własnej wysłanej z programu; w oknie i archiwum razem z wierszami plików.
    - ☐ Prawdziwa sieć, Windows i telefon.
