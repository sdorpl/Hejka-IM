# Hejka IM

Komunikator w Ruście (Linux, Windows, macOS, Android) wzorowany na **AQQ 3.0.2.82** i `../AQQ-RS/`.
UI: Tauri 2 (`app/`). Rdzeń (`crates/`): `hejka-core`, `hejka-xmpp`, `hejka-theme`, `hejka-wasm`, `hejka-net-demo`.
Licencja: **GPL-3.0** (`LICENSE`). Język rozmowy, dokumentacji i UI: **polski**; commity: **angielski**.

<!-- tylko-claude -->
## Zasady pracy (oszczędność tokenów i anty-pętla)

- **Nie czytaj całych plików** – najpierw `rg`/`grep`, potem czytaj tylko potrzebny zakres linii.
- **Testuj wąsko w trakcie pracy:** uruchamiaj wyłącznie `cargo check -p <crate>` lub `cargo test -p <crate> <nazwa_testu>`.
- **Pełną bramkę uruchom RAZ na końcu** (przed oddaniem zadania / commitem): `tools/gate.sh` (wypisuje `GATE OK` lub do 30 linii błędu z kroku, który padł).
- **Limit prób (STOP przy zapętleniu):** maksymalnie **3 próby** naprawy tego samego błędu kompilacji, testu lub UI. Jeśli po 3. próbie nadal nie działa – **zatrzymaj się**, opisz błąd i zaproponuj użytkownikowi dalsze kroki zamiast zgadywać dalej.
- **Krótkie logi:** długie wyjścia (`cargo`, `build-*.sh`, `screenshots.sh`) ograniczaj (`| tail -n 40`) lub zapisuj do pliku tymczasowego.
<!-- /tylko-claude -->


## Kilka sesji naraz

- **Stan:** `tools/heavy-lock.sh --status` (kto pracuje, kto czeka, osierocone programy testowe). Cudzych procesów nie zamykaj.
- **Ciężkie zadania pojedynczo:** `gate.sh`, `build-*.sh`, `screenshots.sh` czekają na blokadę same; `cargo build`/`cargo test` całego
  repozytorium, skrypty dodatków i emulator uruchamiaj przez `tools/heavy-lock.sh <polecenie>`. Osobno na każdy krok, nie na całą serię.
- **Własny katalog:** gdy w głównym drzewie są cudze zmiany – osobny worktree, gałąź, `CARGO_TARGET_DIR` w `/srv/build` i
  `HEJKA_SCREENSHOTS_OUT`. Na koniec usuń swój katalog budowania i procesy w tle.

## Ochrona komputera (pamięć i zawieszanie)

Komputer ma 15 GB RAM i 8 wątków, a użytkownik na nim pracuje. Brak pamięci zawiesza cały pulpit.

- **Ciężkie zadanie tylko przez `tools/heavy-lock.sh`:** pilnuje wolnej pamięci, daje limit i niski priorytet. Nie obchodź go
  i nie zmieniaj `HEJKA_MIN_FREE_MB`, `HEJKA_RESERVE_MB` ani `HEJKA_HEAVY_LOCK`, żeby zadanie „przeszło”.
- **Jedno naraz:** nie uruchamiaj równolegle dwóch kompilacji, kompilacji z emulatorem ani emulatora z testami okien. Równolegle
  wolno tylko lekkie kroki (`rg`, `node --check`, `cargo fmt --check`, sprawdzanie dokumentacji).
- **Wątki:** `cargo` najwyżej z `-j 4`; nie podnoś `jobs`. Nie ustawiaj `-j` na liczbę wszystkich wątków.
- **Przed emulatorem i kompilacją wydania:** `free -m`. Gdy kolumna „dostępne” ma poniżej 6000 MB, nie zaczynaj.
- **Przerwane zadanie (kod 75, 137 lub 143):** nie powtarzaj w pętli. Sprawdź `free -m` i `--status`, zamknij własne
  procesy w tle i spróbuj raz, z `-j 2`. Gdy znów padnie – zatrzymaj się i opisz to użytkownikowi.
- **Sprzątanie:** emulator, serwery testowe i przeglądarkę zamknij od razu po użyciu. Pętle czekające mają limit czasu.
- **Dysk:** przy mniej niż 15 GB wolnego w `/srv/build` nie zaczynaj budowania; usuń własne katalogi budowania albo zapytaj.

## Niepodważalne zasady

- **Bez nazw z AQQ:** w kodzie, UI, identyfikatorach, kluczach i formatach nie używamy nazw z oryginalnego AQQ (`AQQ_*`, `frmMain` itd.). W dokumentacji tylko jako odwołanie do wzoru.
- **Kod z `../AQQ-RS/`:** wolno przenosić kod własny (MIT), **nigdy** kodu zdekompilowanego ani grafik/tekstów AQQ.
- **Platformy:** `crates/` bez zależności od OS; różnice okien desktop vs Android w `app/src/platform.rs`.
- **Nowe okna i widoki tylko na Lit:** każde nowe okno, widok lub większy element UI w `app/ui/` budujemy szablonem Lit (`lit.js`: `Lit.html` + `Lit.render`, listy przez `repeat` z kluczem; bez Shadow DOM i `unsafeHTML`), nie przez `h()`/`createElement`. Wyjątek: szkielety skórek (`templates/*.html`, `Hejka.fragment()`). Przy większej przebudowie starego okna przenosimy je na Lit (lista: `docs/plan/12d-widoki-telefonu.md`, R8).
- **Bezpieczeństwo i granice danych:** błędy przez `Result`, limity czasu, walidacja + test przy każdym nowym wejściu (strofa, komenda Tauri, opcja), zapis atomowy (`tmp` + `fsync` + `rename`), brak sekretów w logach.
- **Gotowe biblioteki:** używaj utrzymywanych crate'ów/pakietów zgodnych z GPL-3.0 zamiast pisać od zera.
- **Dane użytkownika:** testy wyłącznie na osobnym katalogu danych i `hejka-xmpp` `testserver`.
- **Dokumentacja razem z kodem:** zmiana zachowania = aktualizacja planu (✅/◐/☐/✖) i `docs/ANALIZA.md`.
- **Plany w osobnych plikach (oszczędność tokenów):** punkty planu zmian opisujemy w pliku etapu `docs/plan/<etap>-<nazwa>.md`. W `docs/PLAN.md` jest tylko nagłówek etapu ze znakiem wykonania i odnośnik do tego pliku – bez punktów i opisów. Czytaj tylko plik swojego etapu. Szczegóły: skill `plan-docs`.

<!-- tylko-claude -->
## Skille – zasady używania

Skille są w `.claude/skills/`, subagenci w `.claude/agents/`. Użytkownik zgodził się na ich używanie bez pytania.
**Zanim zaczniesz krok z tabeli, uruchom jego skill** – nie rób tego z pamięci ani „ręcznie”.

| Kiedy | Skill / agent | Nie używaj, gdy |
|---|---|---|
| Początek zadania z `docs/PLAN.md` | `stage-workflow` | drobna poprawka spoza planu |
| Szukanie wymagające przejrzenia więcej niż 3–4 plików (też `../AQQ-RS/`) | `zwiad` (Haiku) | jeden symbol lub znany plik – `rg` |
| Przed pierwszą zmianą w `app/ui/` (okno, widok, styl) | `ui-dev` | sama literówka w tekście |
| Po zmianie w `app/ui/`, komendzie Tauri lub `hejka-theme`, przed bramką | `sprawdz-okno` (Sonnet) | zmiana nie wpływa na wygląd ani działanie okna |
| Po większej zmianie zachowania, przed bramką | `dokumentuj` (Sonnet) | jeden status lub zdanie – popraw sam |
| Budowanie paczek z podbitą i zacommitowaną wersją | agent `wydawca` (Sonnet) | publikacja, tag, push – główna sesja za zgodą użytkownika |
| Commit, wydanie | `build-release`; dodatki: `addon-release` | – |
| Wysyłka na gofile | `release-hosting` | bez wyraźnej prośby użytkownika |
| Pytanie o koszt lub zużycie tokenów | `tokeny` | – |
| Zadania masowe i mechaniczne | `gemini-delegate` | dokumentacja, szukanie w kodzie, małe zadania |

Pozostałe skille (`tauri-ipc`, `theme-skin-dev`, `wasm-plugins`, `xmpp-testing`, `mobile-shared-ui`, `phone-testing`, `aqq-analysis`) uruchom przed pierwszą zmianą w obszarze z ich opisu.

- **Kompletne zlecenie:** `zwiad`, `sprawdz-okno`, `dokumentuj` i `wydawca` nie widzą rozmowy – podaj zakres, decyzje, oczekiwania i co sprawdzono.
- **Wynik sprawdza główna sesja:** wniosek, od którego zależy zmiana w kodzie, potwierdź w pliku; dokumentację przejrzyj w `git diff`. Obrazów nie oglądaj ponownie, chyba że wynik jest niejasny.
- **W głównej sesji zostają:** projekt, kod, protokoły, bezpieczeństwo i ocena wyników. Do zadań z tabeli nie używaj `fork` (kopiuje cały kontekst).
- **Graf kodu:** gdy istnieje `graphify-out/`, pytania o strukturę i powiązania kieruj najpierw do `graphify query`, potem `rg`. Graf odświeżają lokalne hooki git (`graphify hook install`); ręcznie: `graphify update`.
<!-- /tylko-claude -->
