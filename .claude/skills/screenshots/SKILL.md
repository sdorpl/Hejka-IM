---
name: screenshots
description: Testowanie okien aplikacji Hejka IM za pomocą zrzutów ekranu (tools/screenshots.sh, Xvfb, tools/xtest.py). Używaj wyłącznie przy zmianach w app/ui/, komendach Tauri lub hejka-theme.
---

# Testy okienkowe (`tools/screenshots.sh`)

Samo sprawdzenie wyglądu zleca się skillem `sprawdz-okno`; ten opis jest dla tego, kto uruchamia scenariusze lub je pisze.

1. Przed testem przebuduj program (`cargo build --release -p hejka-app`) – skrypt używa `target/release/hejka-im`
   (albo podanej ścieżki binarki jako pierwszego argumentu, np. rozpakowanego wydania).
2. Sprawdź dostępne scenariusze:
   ```bash
   tools/screenshots.sh --list
   ```
3. Uruchom **tylko** scenariusz zmienionego okna lub funkcji:
   ```bash
   tools/screenshots.sh <scenariusz> 2>&1 | tail -n 40
   ```
   - Przy zmianie wspólnej (`common.js`, `main.css`, ramka, skórki) uruchom scenariusze dotkniętych okien oraz jeden scenariusz okna listy – **nie** wszystkie.
   - Pełny przebieg (`tools/screenshots.sh` bez argumentu) wyłącznie na wyraźną prośbę użytkownika.
   - Dodatek z osobnego repozytorium: `tools/screenshots.sh --addon ../Hejka-GG` (opis w jego `tests/hejka.json`; paczkę i serwer testowy buduje sam).
4. Obejrzyj wygenerowane PNG w `target/screenshots/` przed commitem (zrzut, który oglądasz tylko Ty, wystarczy w skali 1).
5. Nowe okno = dodaj lub rozszerz scenariusz w `tools/screenshots.sh`.

## Narzędzia pomocnicze

- `python3 -I tools/xtest.py click|rclick|dclick|ctrlclick|move X Y` – mysz i klawiatura na Xvfb
  (`move` – podmenu i podpowiedzi po najechaniu).
- `python3 -I tools/icon-sheet.py [plik.html]` – arkusz wszystkich ikon wbudowanych (1×/2×, jasne/ciemne tło)
  do oceny na zrzucie.
