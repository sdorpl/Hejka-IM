<!-- AGENTS.md – wyciąg z CLAUDE.md dla Gemini (bez części tylko dla Claude); generuje tools/sync-agents.sh – nie edytuj -->
# Hejka IM

Komunikator w Ruście (Linux, Windows, macOS, Android) wzorowany na **AQQ 3.0.2.82** i `../AQQ-RS/`.
UI: Tauri 2 (`app/`). Rdzeń (`crates/`): `hejka-core`, `hejka-xmpp`, `hejka-theme`, `hejka-wasm`, `hejka-net-demo`.
Licencja: **GPL-3.0** (`LICENSE`). Język rozmowy, dokumentacji i UI: **polski**; commity: **angielski**.

## Niepodważalne zasady

- **Bez nazw z AQQ:** w kodzie, UI, identyfikatorach, kluczach i formatach nie używamy nazw z oryginalnego AQQ (`AQQ_*`, `frmMain` itd.). W dokumentacji tylko jako odwołanie do wzoru.
- **Kod z `../AQQ-RS/`:** wolno przenosić kod własny (MIT), **nigdy** kodu zdekompilowanego ani grafik/tekstów AQQ.
- **Platformy:** `crates/` bez zależności od OS; różnice okien desktop vs Android w `app/src/platform.rs`.
- **Nowe okna i widoki tylko na Lit:** każde nowe okno, widok lub większy element UI w `app/ui/` budujemy szablonem Lit (`lit.js`: `Lit.html` + `Lit.render`, listy przez `repeat` z kluczem; bez Shadow DOM i `unsafeHTML`), nie przez `h()`/`createElement`. Wyjątek: szkielety skórek (`templates/*.html`, `Hejka.fragment()`). Przy większej przebudowie starego okna przenosimy je na Lit (lista: `docs/PLAN.md`, etap 12d R8).
- **Bezpieczeństwo i granice danych:** błędy przez `Result`, limity czasu, walidacja + test przy każdym nowym wejściu (strofa, komenda Tauri, opcja), zapis atomowy (`tmp` + `fsync` + `rename`), brak sekretów w logach.
- **Gotowe biblioteki:** używaj utrzymywanych crate'ów/pakietów zgodnych z GPL-3.0 zamiast pisać od zera.
- **Dane użytkownika:** testy wyłącznie na osobnym katalogu danych i `hejka-xmpp` `testserver`.
- **Dokumentacja razem z kodem:** zmiana zachowania = aktualizacja `docs/PLAN.md` (✅/◐/☐/✖) i `docs/ANALIZA.md`.

