# Rozbudowa SDK wtyczek – API 3: braki względem SDK AQQ 3.0 ✅ (punkty 1–8, 10–11; 9 ✖)

Spis etapów: [PLAN.md](../PLAN.md)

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
