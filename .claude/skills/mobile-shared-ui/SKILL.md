---
name: mobile-shared-ui
description: Tworzenie i dostosowanie wspólnego UI dla desktopu (Linux, Windows, macOS) i mobile (Android) w app/ui/. Używaj przy zmianach layoutu, nawigacji i responsywności.
---

# Wspólne UI Desktop + Mobile (`app/ui/`)

1. **Jedna baza UI (`app/ui/`):** unikaj duplikowania widoków HTML/JS osobno dla Androida – stosuj responsywny CSS (media queries, safe-area insets, elastyczne kontenery) oraz klasy platformowe.
2. **Różnice okien:** Tauri na Androidzie działa w jednym oknie, a na desktopie w wielu oknach – logikę otwierania/zarządzania oknami izoluj w `app/src/platform.rs`, a po stronie JS sprawdzaj tryb okna zamiast zakładać desktopowe multi-window.
3. **Ergonomia dotyku i klawiatury:**
   - Elementy interaktywne min. 40–44 px wysokości/celu dotyku w trybie mobilnym.
   - Brak polegania wyłącznie na `:hover` lub prawym przycisku myszy (zapewnij akcje kontekstowe także pod dotyk).
4. **Testy po zmianie:**
   - Desktop: `tools/screenshots.sh <scenariusz_zmienionego_okna>`
   - Android: `tools/build-android.sh --debug --target aarch64` (tylko gdy wymagana weryfikacja mobilna).
