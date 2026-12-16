---
name: screenshots
description: Testowanie okien aplikacji Hejka IM za pomocą zrzutów ekranu (tools/screenshots.sh). Używaj wyłącznie przy zmianach w app/ui/, komendach Tauri lub hejka-theme.
---

# Testy okienkowe (`tools/screenshots.sh`)

1. Sprawdź dostępne scenariusze:
   ```bash
   tools/screenshots.sh --list
   ```
2. Uruchom **tylko** scenariusz zmienionego okna lub funkcji:
   ```bash
   tools/screenshots.sh <scenariusz>
   ```
   - Przy zmianie wspólnej (`common.js`, `main.css`, ramka, skórki) uruchom scenariusze dotkniętych okien oraz jeden scenariusz okna listy – **nie** wszystkie.
   - Pełny przebieg (`tools/screenshots.sh` bez argumentu) uruchamiaj wyłącznie na wyraźną prośbę użytkownika.
3. Obejrzyj wygenerowane pliki PNG w `target/screenshots/` przed commitem.
4. Nowe okno = dodaj lub rozszerz scenariusz w `tools/screenshots.sh`.
