# Etap 9 – Gadu-Gadu ◐

Spis etapów: [PLAN.md](../PLAN.md)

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
  z serwerem testowym (scenariusz „gg”). Od dodatku 3.x na bibliotece gadu katalog idzie przez HTTP, nie `PUBDIR50`.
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
  z uczestnikami (`CliConferenceCreateInvite` 0xb0, dodatek na bibliotece gadu – `rooms.rs`). ✅ Usuwanie
  uczestnika (0x53) – dodatek 3.24.0; ☐ numerem testowym.
- ✅ (dodatek 3.6) Stare zaproszenie DCC7 (0x20) – odrzucić pakietem 0x22 (powód 6) jak klient GG, żeby nadawca nie czekał
  (mała, z testem).
- ◐ Przeczytanie i usuwanie wiadomości GG (dodatek 3.16.0, 2026-12-16, niżej „Rozbudowa…”, krok 1). ☐ czy serwer
  wysyła je programom GG 11 – numerem testowym.
- ✖ Zmiana hasła GG w programie: usługa kodu z obrazka starego GG (`register.gadu-gadu.pl/appsvc/regtoken.asp`)
  odpowiada 403 (2026-12-11) – hasło zmienia się na stronie sieci (okno i `account-password` w programie gotowe,
  gdyby sieć miała usługę; klient GG na Androida też zmienia hasło tylko na stronie WWW); ✖ własny awatar
  w programie (przez stronę konta, jak w AQQ 3.0). ✅ Zrobione w dodatku 3.7 (opis – „Funkcje klienta GG”): z analizy klienta GG: własny awatar (`PUT`/`DELETE`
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
  (test `own_images_are_sent_on_request`). Odbiór: dodatek nie prosił o obrazki uczestników konferencji – poprawione 2026-12-25
  (`main` dodatku, jeszcze niewydane). ☐ numerem testowym.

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
