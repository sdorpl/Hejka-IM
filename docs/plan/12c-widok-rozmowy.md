# 12c – nowy widok rozmowy: komputer, telefon, rozmowa grupowa ◐ (dawny etap 14)

Spis etapów: [PLAN.md](../PLAN.md)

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
  z kanału otwiera się na drzewie jego serwera; licznik na „☰” (`chat-drawer.js`); zakładki bez zmian do M5; ☐ telefon;
  ✅ 2026-12-27 (M5, decyzja użytkownika po makiecie): na telefonie nie ma paska zakładek; szuflada ma sekcje
  Nieprzeczytane, Otwarte („×”) i Ostatnie, szukanie, „＋”, a na serwerze „⋯” z menu serwera; przytrzymanie „☰” wraca do
  poprzedniej rozmowy; stary interfejs telefonu i komputer – bez zmian; ☐ telefon;
  ✅ 2026-12-21: widok po uruchomieniu na telefonie – Kontakty (było: Powiadomienia); arkusz akcji wiadomości bez „Wątek” i „Przypnij” – sieć nie ma ich w API) **B. Telefon** (`touch.modern`): dolny pasek widoków; widok „Czaty” – serwery i pokoje jako grupy jak na
  liście kontaktów (pigułki ±, wiersze 48 px, żółta odznaka, czerwona dla wzmianek); kanał z nagłówkiem jak
  w rozmowie 1:1, ☰ wysuwa kontekst (szyna + drzewo), uczestnicy z 👥; arkusz akcji wiadomości (reakcje,
  Odpowiedz, Wątek, Kopiuj, Archiwum, Edytuj, Przypnij, Usuń); odpowiedź gestem w prawo.
- ◐ (2026-12-15: kolumna drzewa kanałów z szyną przestrzeni, zwijane kategorie, wątki, głosowe, wzmianki,
  wyciszenia; uczestnicy i „Nowe wiadomości” – jak w pokojach; zrzut `85d2`; ✅ przypięte wiadomości – okno i polecenia dodatku Discord, bez zmian API; ✅ dodatek
  Discord – akcja `channels` od 1.13.0) **C. Rozmowa grupowa – serwer (Discord):** cztery zwijalne kolumny (szyna, drzewo kanałów, strumień,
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
  `hejka_core::channels` (do 5000 węzłów, do 0.9.25 – 2000, nazwy do 100 znaków, rodzic przed dzieckiem, rodzaj zgodny ze
  zdolnościami) – testy `channels::tests`, `plugin::tests::protocol_plugin_channels_and_conversation`,
  `session::tests::api3_channels_tree`, `model::tests::channels_tree_kept_until_disconnect`; opis –
  `docs/WTYCZKI.md` „Drzewo kanałów”.
- ✅ **Kolejność:** A → C2 (istniejące pokoje XMPP) → B → C (Discord, wymaga etapu P dodatku); po każdym
  wariancie zrzut zmienionego okna (`tools/screenshots.sh`) i test na emulatorze.
- Rozstrzygnięte 2026-12-15: zakładki zostają obok drzewa; uczestnicy na telefonie – panel z prawej (gest od
  prawej krawędzi i 👥); zdolności w API wtyczek – tak.

## Poprawki po porównaniu z klientem Discorda (2026-12-23)

- ✅ Kanał z drzewa sieci (serwer) – bez wpisów „wchodzi / wychodzi z pokoju”; lista uczestników to tam lista obecnych.
  Pokoje spoza drzewa (Jabber, IRC, rozmowy grupowe) bez zmian.
- ✅ Odpowiedź z cytatem programu – bez drugiego cytatu z treści wtyczki (`↪ kto: …`); w archiwum wiersz zostaje.
- ✅ Cytat wiadomości spoza okna rozmowy (2026-12-24, zgłoszenie użytkownika; wszystkie sieci): treść z archiwum, a bez
  niej – z danych nadawcy odpowiedzi; kliknięcie wczytuje starsze wiadomości i przewija do cytowanej (`chat_quote`,
  `chat-quote.js`; testy `message_is_found_by_sender_id`, `quote_of_a_message_outside_the_window`,
  `jump_to_a_quote_widens_only_its_chat`; zrzuty `48c`–`48e`, scenariusz `cytat`). ☐ Telefon i prawdziwe konta.
- ✅ Odpowiedzi w archiwum (2026-12-24, zlecenie użytkownika): wpis zapisuje, na co odpowiada (`reply_to`, `reply_text`),
  więc cytat zostaje po ponownym otwarciu rozmowy i widać go w oknie Archiwum – kliknięcie przechodzi do wiadomości, także
  w innym dniu. Także wiadomości z archiwum serwera i pokoju XMPP (MAM). Testy `replies_are_stored_and_forget_changed_quotes`,
  `day_entries_carry_quotes`; zrzuty `48f`–`48h`. ✖ Wpisy sprzed zmiany – nie mają wskazania. ☐ Telefon.
- ✅ Cytat w historii z serwera sieci wtyczki (2026-12-24, API za zgodą użytkownika, od 0.9.26): nieobowiązkowe `reply_to`
  w pozycjach `history-page` i w `history-message`, warunki jak w `message`; test `api3_history_replies`, opis w SDK.
  Dodatek Discord wysyła pole (✅ kod i testy 2026-12-24, ☐ wydanie i prawdziwe konto). ✖ GG – protokół i archiwum GG nie
  mają odpowiedzi na wiadomość.
- ✅ Szuflada: najwyżej 4 nieotwarte kanały ze wzmianką, reszta pod „Pozostałe wzmianki (n)”, żeby było widać „Ostatnie”.
- ✅ Okno wyboru reakcji: zestawy emoji sieci pojawiają się także, gdy przyjdą po otwarciu okna; na ekranie dotykowym
  klawiatura dopiero po dotknięciu pola szukania.
- ✅ Awatar, który nie dotarł: program prosi o niego ponownie po 15 minutach, a nie dopiero po uruchomieniu od nowa
  (dodatek Discord 1.28.0 ponawia pobieranie sam).
- ✅ Odnośnik z napisem jako klikalny napis – niżej, „Formatowanie jak w sieci”.

## Dotyk i menu po przytrzymaniu (2026-12-23)

- ✅ Menu po przytrzymaniu (na komputerze prawy przycisk) w szufladzie i kolumnie: kanał i wątek (Otwórz, Kopiuj, polecenia
  dodatku sieci, a w otwartym także Przeczytane i wyjście), serwer na szynie (nieprzeczytane kanały, zwijanie kategorii), wiersz wspólnej
  listy. Widoki dodatków: przytrzymanie wiersza otwiera jego menu.
- ✅ Szuflada i panel uczestników otwierają się także ze środka wiadomości; w prawo na wierszu, na który można odpowiedzieć,
  zostaje odpowiedź. Galerie i bloki przewijane w bok nie uruchamiają gestów.
- ✅ Drgnięcie palca w pionie na początku ruchu nie blokuje szuflady (oś z 6 px, nie z pierwszej próbki).
- ✅ Odpowiedź (gest i menu) także na wiadomość z historii, która ma identyfikator.
- ✅ Kanał otwarty bez nowych wiadomości sam wczytuje ostatnią stronę historii.
- ✅ Android 10 i starsze: klawiatura nie zasłania pola pisania (`adjustResize` w `MainActivity.kt`; od Androida 11 bez zmian).
- ✅ Przesuwany wiersz historii nie prześwituje kolorem akcji.
- ✅ Polecenia dodatku w menu serwera na szynie – sekcja `space_commands` opisu dodatku (za zgodą użytkownika; dodatek
  Discord 1.31.0: „Ustawienia serwera…”, „Oznacz serwer jako przeczytany”).
- ✅ Podgląd obrazka: powiększanie dwoma palcami i podwójnym stuknięciem, przesuwanie, w bok – sąsiedni obrazek, w dół
  albo w górę – zamknięcie (`chat-viewer.js`; test dotyku w Chrome); ☐ sprawdzenie na telefonie.

## Formatowanie jak w sieci (2026-12-23)

- ✅ Kod w wierszu i blok kodu (bez emotikonów i odnośników w środku – `:/` w kodzie zostaje), spoiler do kliknięcia,
  odnośnik z napisem, cytat, nagłówki i drobny tekst: nowe pola zakresów `styles` (`code`, `spoiler`, `link`, `block`).
  Program podaje je wtyczce w `host.styles`, więc dodatek nie zgaduje po numerze wersji.
- ✅ Napis odnośnika, który udaje inny adres, ma obok prawdziwą domenę.
- ✅ Spoiler zakryty także w powiadomieniu, cytacie i na liście ostatnich rozmów.
- ✅ Poprawiona wiadomość zachowuje style (wcześniej je traciła).
- ✖ Style w archiwum – trzyma sam tekst, odnośnik jako „napis (adres)”; po ponownym uruchomieniu rozmowa z archiwum jest
  bez stylów.
- ◐ Sprawdzenie na telefonie i z prawdziwym kontem (2026-12-23): ✅ odbiór – pogrubienie, nagłówki, kod w wierszu, cytat,
  odnośnik z napisem, menu serwera; obrazki na kanale i w historii, „[obrazek]” na listach,
  gesty podglądu (podwójne stuknięcie, przesuwanie, ruch w dół); ☐ spoiler, blok kodu, szczypanie, wysyłanie.
- ✅ Obrazki (`media`) w konferencjach sieci i w historii – niżej.
- ✅ Znacznik `{media:…}` jako „[obrazek]” albo „[nagranie]” na liście ostatnich rozmów, w widoku Powiadomienia, w dymku,
  cytacie i archiwum; wpisy zapisane wcześniej poprawiają się przy wczytaniu. Jedno miejsce:
  `recent::image_marks_as_text` i `media::MediaMark`, w oknach `Hejka.emojiText`.

## Obrazki w kanałach i w historii (2026-12-23)

- ✅ API (za zgodą użytkownika): `media` w `room-message` i w pozycjach `history-page`, ograniczenia jak w `message`. Wtyczka
  rozpoznaje je po `host.media` w `start`.
- ✅ Plik to osobny wiersz pod wiadomością, od jej nadawcy i z jej czasem, także nad starszymi wierszami; bez treści – sam
  jest wierszem wiadomości. Zły odnośnik daje napis, wiadomość nie znika.
- ✅ Zaległe i ze strony historii pobierają się dopiero, gdy je widać (`chat_media_load`), najwyżej 3 naraz; raz pobrany adres
  nie pobiera się drugi raz, także po ponownym uruchomieniu.
- ✅ Bez dźwięku, dymka i licznika dla zaległych.
- ✅ Testy: `api3_room_message_media`, `api3_history_media_is_lazy`, `api3_room_and_history_media_need_files`,
  `media_lines_belong_to_their_message`, `linked_media_points_to_an_existing_copy`; okno w Chrome bez okna (komputer i telefon).
- ☐ Telefon i prawdziwe konto. ✅ Wycofanie wiadomości z kilkoma obrazkami usuwa z archiwum także
  wiersze pozostałych obrazków (2026-12-23; wiersze plików tuż pod nią, ten sam nadawca i czas – `Archive::amend`, test).
- ✅ API (za osobną zgodą użytkownika): `media` w `message` także przy pustej treści i z `sent: true`; wtyczka rozpoznaje to
  po `host.message_media`. Sam obrazek jest wierszem wiadomości: identyfikator, czas, licznik, powiadomienie „[obrazek]”;
  zaległy i własny cicho, ten sam `id` drugi raz się nie pokazuje. Wiadomość z treścią i `media` od rozmówcy (GG) bez zmian.
  Testy: `api3_message_media_empty_and_sent`, `private_picture_is_a_message`. Dodatek Discord 1.31.2.

## Odnośniki do konferencji i reakcje przy obrazkach (od 0.9.27, 2026-12-24)

- ✅ Nazwa konferencji w treści i w cytacie jest odnośnikiem (`roomLink` w `chat-net.js`, styl `room`); archiwum trzyma
  tylko te zakresy (`rooms` we wpisie), więc odnośnik działa też po ponownym otwarciu rozmowy.
- ✅ Obrazek bez treści (osobny wiersz pod wiadomością) ma „☺+”, pasek szybkich reakcji, menu z „Odpowiedz” i odpowiedź
  przeciągnięciem – działają na wiadomości, do której należy (`messageOf` w `chat.js`).
- ✅ Przeczytanie w innym kliencie sieci zdejmuje też znak „nowe” bez licznika i powiadomienie telefonu, a przeczytanie
  z listy ostatnich – powiadomienie telefonu.
- ✅ Sprawdzone na telefonie (OnePlus 6T, kopia testowa z siecią testową): przejście z cytatu, reakcja z obrazka, odczyt
  w innym kliencie.
- ☐ Sprawdzenie na prawdziwym koncie Discorda.

## Ankieta, „pisze…” w pokoju i forum (od 0.9.26, 2026-12-24)

- ✅ Ankieta sieci wtyczki w dymku: karta w miejscu treści (pytanie, odpowiedzi z licznikami, własny głos zaznaczony,
  zakończenie głosowania); głos z okna wraca do wtyczki jako `poll-vote`, nowy stan przychodzi z `poll-update`. Treść
  wiadomości zostaje tekstem w archiwum i powiadomieniach. Powód niewysłanej wiadomości (`message-error`) widać pod nią,
  kłódka (`message-encrypted`) przy wierszu; `open` z `window: "message"` przewija do wiadomości.
- ◐ „pisze…” w konferencji: `chat-state` z `room`; własny stan wysyłany tylko do pokoi, których `room-joined` miało `typing: true`.
- ◐ Forum w drzewie kanałów (`forum`): klik wchodzi jak do pokoju, wątki pod nim.
- ☐ Klik w forum w prawdziwym oknie, prawdziwe konto i telefon.

## Wiersze z dysku przed odpowiedzią serwera ◐ (zlecenie użytkownika 2026-12-26, od 0.9.34)

- ✅ Pokój i kanał od razu z archiwum programu, najnowsza strona z serwera dokładana w tle (`Model::merge_latest`, `fillLatest`).
- ✅ Historia z serwera zapisywana w archiwum bez powtórzeń.
- ✅ Testy modelu i scenariusz `historia-z-dysku` (serwer odpowiada po 6 s).
- ☐ Prawdziwe konto Discorda, pokój Jabber z historią na serwerze i telefon.

## Multimedia w rozmowie i zdjęcie z kamery ◐ (zlecenie użytkownika 2026-12-26, od 0.9.34)

- ✅ Filmy MP4, MOV i WebM do 32 MiB: odebrane – kafelek z pierwszą klatką i czasem, z odnośnika – pobranie dopiero po ▶.
  Rodzaj po treści (`media::sniff_video`), znacznik `{media:….mp4|mov|mkv}`, napis „[film]” w podglądach i powiadomieniach.
- ✅ Film bez dźwięku do 30 s (tak sieci zapisują GIF-y) gra w pętli, gdy go widać; ruch ograniczony w systemie – stoi.
- ✅ WebM ze ścieżką obrazu jest filmem, nie nagraniem.
- ✅ Podglądy odnośników także w środku tekstu (do 4: obrazki, nagrania, filmy) i stron z GIF-em (Giphy, Tenor, `.gifv`).
- ✅ Film, którego system nie zna, i uszkodzony plik – komunikat i karta z „Pobierz”.
- ✅ Przycisk „Zdjęcie”: podgląd kamery, „Zrób zdjęcie”, „Powtórz” albo „Wyślij” – bez pliku i bez okna „Forma doręczenia”
  (`camera.js`; Linux – GStreamer w `media.rs`, inne systemy – kamera widoku, na telefonie „Obróć kamerę”).
- ✅ Scenariusz `multimedia` na obrazie próbnym.
- ✅ Emulator Androida: filmy, GIF, zgoda na kamerę, obrót, wysłanie; kamera gaśnie po Wstecz, zdjęciu i w tle.
- ☐ Prawdziwa kamera komputera, prawdziwy telefon i Windows w działaniu.
