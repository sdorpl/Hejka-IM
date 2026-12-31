<!-- AGENTS.md – wyciąg z CLAUDE.md dla Gemini (bez części tylko dla Claude); generuje tools/sync-agents.sh – nie edytuj -->
# Hejka IM

Komunikator w Ruście (Linux, Windows, macOS, Android) wzorowany na **AQQ 3.0.2.82** i `../AQQ-RS/`.
UI: Tauri 2 (`app/`). Rdzeń (`crates/`): `hejka-core`, `hejka-xmpp`, `hejka-theme`, `hejka-wasm`, `hejka-net-demo`.
Licencja: **GPL-3.0** (`LICENSE`). Język rozmowy, dokumentacji i UI: **polski**; commity: **angielski**.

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

