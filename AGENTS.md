<!-- AGENTS.md – wyciąg z CLAUDE.md dla Gemini (bez części tylko dla Claude); generuje tools/sync-agents.sh – nie edytuj -->
# Hejka IM

Komunikator w Ruście pisany od zera, wzorowany na AQQ (wzorzec zachowania: **AQQ 3.0.2.82**) i na eksperymencie
AQQ-RS (`../AQQ-RS/` – skarbnica wiedzy: analiza AQQ, plan, rozwiązania i kod do ponownego użycia – zob. „Kod z AQQ-RS”). Funkcje
odwzorowane 1:1 w zachowaniu. Okno na **Tauri 2** (`app/`, UI w HTML/CSS/JS), rdzeń w skrzynkach `crates/`
(`hejka-core` model i archiwum, `hejka-xmpp` protokół na `tokio-xmpp` + `xmpp-parsers`, `hejka-theme` skórki).
Opis i stan – `README.md`, kolejność etapów i stan każdej funkcji – `docs/PLAN.md`, zachowanie okien AQQ –
`docs/ANALIZA-AQQ.md` w AQQ-RS (tutaj – tylko różnice i uzupełnienia, gdy powstaną).

Protokoły: na start XMPP nie gorszy niż w AQQ-RS; Gadu-Gadu – osobny, późniejszy etap (warunek niekonieczny).
Licencja: **GPL-3.0** (`LICENSE`). Język pracy z użytkownikiem, dokumentacji, komentarzy, komunikatów i UI:
**polski**; **commity – po angielsku**.

## Niepodważalne zasady

### Zgodność z AQQ

- **Zachowanie 1:1 z AQQ 3.0.2.82**, funkcja po funkcji według `docs/PLAN.md`: analiza (ANALIZA AQQ-RS, DFM, `.lng`,
  REA) → implementacja → test w oknie → stan w PLAN. Odstępstwo od AQQ – z powodem w PLAN.
- **Wygląd:** wzorem UI jest kompozycja Standard „2.6-modern” z AQQ-RS (`../AQQ-RS/System/Shared/Themes/Standard/`).
  Zgodność z oryginalnymi kompozycjami i skórkami AQQ **nie jest wymagana** (decyzja użytkownika 2026-12-06) – własny,
  udokumentowany format skórek, prosty do tworzenia przez społeczność (HTML/CSS + opis).
- **Wtyczki:** format DLL AQQ **nie jest wymagany**; wtyczki mają działać na każdej platformie (także Android) –
  model (np. WASM, skrypty) to otwarta decyzja użytkownika w PLAN; do tego czasu rdzeń z myślą o punktach rozszerzeń.
- **Bez nazw z oryginalnego AQQ.** W kodzie, UI, nazwach plików, identyfikatorach, kluczach ustawień i formatach
  (skórki, wtyczki, archiwum) nie używamy nazw z AQQ: nazwy marki („AQQ”), nazw formularzy (`frmMain`, `frmSend`…),
  stałych i usług SDK (`AQQ_*`), sekcji kompozycji, nazw procedur z dekompilacji. Nadajemy własne, opisowe nazwy.
  W dokumentacji nazwa z AQQ może wystąpić tylko jako odwołanie do wzoru (np. „okno rozmowy – wzór `frmSend`”).
- **Kod z AQQ-RS – wolno używać** (decyzja użytkownika 2026-12-06): kod napisany w AQQ-RS (MIT, zgodny z GPL-3.0)
  można przenosić i przerabiać. **Nie przenosimy kodu zdekompilowanego** – fragmentów przełożonych z dekompilacji
  `AQQ.exe` (w AQQ-RS mają w komentarzu nazwę albo adres procedury `AQQ.exe`, surowy pseudokod Ghidry), generatora
  wiązań SDK (`aqq-sdk-gen`, `generated.rs`) ani grafik i kompozycji AQQ. Przeniesiony kod dostosowujemy do zasad tego
  repo (nazwy bez AQQ, `Result`, walidacja, testy); w nagłówku pliku albo komentarzu – „na podstawie AQQ-RS
  (`ścieżka`), MIT”.
- **Grafiki i teksty AQQ** (bez licencji na rozpowszechnianie) – wzór do analizy, nie do repo GPL; zasoby w repo –
  własne albo na zgodnej licencji, ze źródłem.

### Kod

- **Platformy:** Linux, Windows, Android. Rdzeń (`crates/`) bez zależności od systemu; różnice okien między systemami stacjonarnymi a Androidem – `app/src/platform.rs`.
- **Aplikacja nie pada przez nasz błąd.** Błędy przez `Result`, limity czasu na połączeniach, blokady odporne na
  zatrucie; awaria kompozycji, wtyczki albo zapisu archiwum nie zamyka okna ani połączenia.
- **Dane z zewnątrz są obce.** Strofy XMPP, kompozycje, skórki, archiwum, pliki AQQ i wtyczki – walidacja i limity.
  Treść rozmowy i nazwy w HTML kompozycji – zawsze ze znakami ucieczki; bez `eval`.
- **Nowe wejście = granica danych + test** – nowa strofa, komenda Tauri, pole modelu, opcja albo wiadomość mostu:
  w tym samym commicie walidacja w miejscu granicy i test.
- **Zapis atomowy:** plik tymczasowy, `fsync`, `rename`; uszkodzonego pliku (ustawienia, archiwum) się nie nadpisuje.
- **Sekrety:** hasła kont nie trafiają do logów, konsoli XML (maskowanie) ani do repo.
- **Gotowa biblioteka zamiast własnego kodu** (decyzja użytkownika 2026-12-13): gdy istnieje utrzymywana biblioteka
  (crate, pakiet JS) z licencją zgodną z licencją projektu (`LICENSE`), używamy jej – nie piszemy sami tego, co ona
  robi. Nową zależność dodajemy, gdy jest potrzebna; w opisie commita – nazwa, licencja i po co. Cudzy kod – ze
  źródłem.
- **Danych użytkownika nie ruszaj bez prośby.** Testy na osobnym katalogu danych i serwerze testowym
  (`hejka-xmpp` `testserver`), nie na prawdziwym koncie.
- **Zobacz wynik:** przy pracy nad oknem zrzut ekranu (`tools/screenshots.sh`, PNG w `target/screenshots/`) obejrzany
  przed commitem.
- **Zrzutami testujemy tylko to, co właśnie wprowadziliśmy** – zmienione okno albo funkcję
  (`tools/screenshots.sh <scenariusz>`, lista – `--list`; nowe okno = nowy albo rozszerzony scenariusz), nie całą
  aplikację przy każdej zmianie – także przy zmianie wspólnej (ramka, skórki, `common.js`, `main.css`): wtedy
  scenariusze okien, których poprawka dotyczy, i jeden scenariusz okna listy, nie wszystkie. Pełny przebieg –
  tylko na wyraźną prośbę użytkownika (także `tools/build-linux.sh` robi domyślnie tylko próbę okna;
  `--full-test` – całość).

### Dokumentacja

- **Gdzie co opisywać:** README wprowadza, opisuje budowę i odsyła; kolejność etapów i stan funkcji – tylko
  `docs/PLAN.md`; zachowanie okien i funkcji AQQ – ANALIZA AQQ-RS, własne ustalenia – `docs/ANALIZA.md`; pakiety Androida – `packaging/android/README.md`.
  Nie powielaj tego w `CLAUDE.md`.
- **Dokumentacja razem z kodem:** commit zmieniający zachowanie aktualizuje stan w PLAN (✅/◐/☐/✖) i opis w `docs/ANALIZA.md`;
  zmiana budowy albo platform – README.

## Współpraca z Gemini

Wzór: `../VizRS CG System/docs/AGENCI.md` (role, kiedy zlecać §4, zlecenie i ustalenia o `agy` §5, raport §6,
przegląd §7) – tutaj z rozszerzonym zakresem Gemini (decyzja użytkownika 2026-12-04: także mechaniczna część
kodowania; w pakiecie VizRS Gemini kodu nie pisze).

- **Claude planuje, robi trudną część i odpowiada za wynik:** protokoły (XMPP), model i stan aplikacji, FFI i host
  wtyczek, granice danych, bramka, decyzje w PLAN. **Gemini (`agy`)** robi część masową i mechaniczną: przegląd wielu
  plików z `target/analysis/` (DFM, `.lng`, dekompilacja) do zwięzłego zestawienia, szkielety okien HTML według DFM,
  testy, powtarzalne zmiany w wielu plikach, redakcję dokumentacji; streszcza długie wyjścia; nie commituje.
- **Kontekst Gemini:** `agy` sam wczytuje `AGENTS.md` i `GEMINI.md` (także w `-p`; importów `@plik` nie rozwija).
  `AGENTS.md` to **wyciąg** z `CLAUDE.md` bez części `<!-- tylko-claude -->` – generuje go `tools/sync-agents.sh`,
  `--check` porównuje; zwykły plik, nie dowiązanie. Zmiana `CLAUDE.md` = `tools/sync-agents.sh` w tym samym commicie.
  Zlecenie podaje cel, pliki do zmiany i warunek „gotowe” – zasad nie powtarza.
- **Wywołanie:** `PATH="$HOME/.gemini/bin:$PATH" agy-delegate [--tier flash|flash-lo|pro] [--digest] [--mode plan]
  --dir . "<zlecenie>"` (wtyczka antigravity; poziomy = Gemini 4 Hydrogen Medium/Low/High; zadania w tle –
  `agy-job`). Kody: 10 limit, 11 logowanie, 12 czas, 14 brak modelu, 15 odmowa uprawnień, 3 pusta odpowiedź; na
  stderr `AGY_USAGE`. Tylko subskrypcja Google. `--yolo` / `--dangerously-skip-permissions` – nigdy (zgoda na cały
  komputer). Polityka z tej sekcji zastępuje wstrzykiwaną przez wtyczkę (jej `coding_policy` – wyłączone). Zlecenie
  bez potrzeby powłoki mówi wprost „nie uruchamiaj żadnych poleceń powłoki” – odrzucone polecenie kończy zlecenie bez
  wyniku (z kodem 0).
- **Próg opłacalności:** zlecenie ma koszt stały (zlecenie, czekanie, przegląd) – małe i wymagające oceny zadania rób
  sam. Zlecaj duże porcje przy niewielu decyzjach, jedno duże zamiast wielu małych, ze streszczeniem (`--digest`).
  Logi bramki i kompilacji – filtr w powłoce (`tail`, `grep`), nie zlecenie. Plików przerobionych przez Gemini nie
  czytaj ponownie – przeglądaj diff.
- **Weryfikacja:** przed zleceniem `git status` (i `git diff`, gdy pliki mają zmiany), po – diff razem z usuniętymi
  wierszami (`git diff | grep '^-[^-]'` – Gemini usuwa sąsiednie zdania). Kod 0 i „gotowe” niczego nie dowodzą;
  bramkę i test w oknie uruchom sam, w czystym stanie (`agy` potrafi połatać środowisko, żeby test przeszedł); Gemini
  dopowiada fakty – liczby, nazwy formularzy, ścieżki i stany z zestawień sprawdź wyrywkowo ze źródłami
  w `target/analysis/` i z kodem. Wyniku `agy` nie przyjmuje się bez weryfikacji.

### Ten projekt

- **Tylko Claude:** `crates/hejka-xmpp/`, `crates/hejka-core/`, API wtyczek (gdy powstanie),
  `app/src/` (komendy Tauri, stan, sieć), `app/capabilities/`, `app/tauri.conf.json`, `tools/`, `Cargo.toml`,
  `CLAUDE.md`, `AGENTS.md` (tylko przez `tools/sync-agents.sh`), `GEMINI.md`, `.gitignore`.
- **Gemini – tylko pliki wskazane w zleceniu:** `app/ui/*.html` (szkielety okien według DFM), `app/ui/*.css`, testy,
  powtarzalne zmiany w `app/ui/*.js` i `crates/hejka-theme/`, dokumentacja (`README.md`, `docs/PLAN.md`,
  `docs/ANALIZA.md`); zestawienia z `target/analysis/` – do pliku w `target/`, nie do repo.
- **Bramka (Gemini może uruchomić i streścić):** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `tools/sync-agents.sh --check`; `cargo fmt` bez `--check`
  tylko na wskazanych plikach.

