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

## Niepodważalne zasady

- **Bez nazw z AQQ:** w kodzie, UI, identyfikatorach, kluczach i formatach nie używamy nazw z oryginalnego AQQ (`AQQ_*`, `frmMain` itd.). W dokumentacji tylko jako odwołanie do wzoru.
- **Kod z `../AQQ-RS/`:** wolno przenosić kod własny (MIT), **nigdy** kodu zdekompilowanego ani grafik/tekstów AQQ.
- **Platformy:** `crates/` bez zależności od OS; różnice okien desktop vs Android w `app/src/platform.rs`.
- **Nowe okna i widoki tylko na Lit:** każde nowe okno, widok lub większy element UI w `app/ui/` budujemy szablonem Lit (`lit.js`: `Lit.html` + `Lit.render`, listy przez `repeat` z kluczem; bez Shadow DOM i `unsafeHTML`), nie przez `h()`/`createElement`. Wyjątek: szkielety skórek (`templates/*.html`, `Hejka.fragment()`). Przy większej przebudowie starego okna przenosimy je na Lit (lista: `docs/PLAN.md`, etap 12d R8).
- **Bezpieczeństwo i granice danych:** błędy przez `Result`, limity czasu, walidacja + test przy każdym nowym wejściu (strofa, komenda Tauri, opcja), zapis atomowy (`tmp` + `fsync` + `rename`), brak sekretów w logach.
- **Gotowe biblioteki:** używaj utrzymywanych crate'ów/pakietów zgodnych z GPL-3.0 zamiast pisać od zera.
- **Dane użytkownika:** testy wyłącznie na osobnym katalogu danych i `hejka-xmpp` `testserver`.
- **Dokumentacja razem z kodem:** zmiana zachowania = aktualizacja `docs/PLAN.md` (✅/◐/☐/✖) i `docs/ANALIZA.md`.

<!-- tylko-claude -->
## Skille

Skille projektu są w `.claude/skills/` i ładują się same po opisie (nie trzeba ich tu wymieniać).
Przebieg etapu planu: `stage-workflow`; wydanie: `build-release` + `release-hosting`; telefon: `phone-testing`.
Szukanie w kodzie: `graphify` – gdy istnieje `graphify-out/`, pytania o strukturę i powiązania kieruj najpierw do grafu (`graphify query`), dopiero potem `rg`; graf odświeża się sam po commicie, checkoutcie i merge (hooki `graphify hook install` w `.git/hooks/`, lokalne); ręcznie: `graphify update`.
Zadania masowe i mechaniczne: `gemini-delegate` (`agy-delegate`, Claude weryfikuje wynik).

## Podział pracy między modele

Użytkownik zgodził się na używanie tych subagentów (`.claude/agents/`) bez pytania; mają własny, mały kontekst:

- **Szukanie w wielu plikach** (kod, `../AQQ-RS/`): skill `zwiad` (Haiku). Pojedynczy symbol – samodzielnie przez `rg`.
- **Oglądanie zrzutów i emulatora:** skill `sprawdz-okno` (Sonnet) – podaj scenariusz i oczekiwania.
- **Dokumentacja po większej zmianie:** skill `dokumentuj` (Sonnet) – podaj zakres, decyzje i co sprawdzono. Drobne statusy – samodzielnie.
- **Budowanie paczek:** agent `wydawca` (Sonnet); publikacja, tagi i push zostają w głównej sesji.
- **Główna sesja:** projekt, kod, protokoły, bezpieczeństwo i ocena wyników. Wnioski, od których zależy zmiana w kodzie, sprawdź w pliku.
- Subagent nie widzi rozmowy – zlecenie musi być kompletne. Nie używaj `fork` do takich zadań (kopiuje cały kontekst).
<!-- /tylko-claude -->
