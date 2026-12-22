# Sieć w całości w dodatku – usunięcie pozostałości GG z programu ✅ (zlecenie użytkownika 2026-12-21, od 0.9.22 z dodatkiem GG 3.26.0)

Spis etapów: [PLAN.md](../PLAN.md)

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
