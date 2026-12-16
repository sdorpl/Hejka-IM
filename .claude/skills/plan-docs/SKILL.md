---
name: plan-docs
description: Praca z dużymi dokumentami projektu (docs/PLAN.md, docs/ANALIZA.md, README.md). Używaj przy aktualizacji statusów etapów i opisów zachowania.
---

# Dokumentacja i plan (`docs/PLAN.md`, `docs/ANALIZA.md`)

1. **Nie czytaj całych plików** – najpierw wypisz nagłówki:
   ```bash
   grep -n '^#' docs/PLAN.md
   ```
   Potem wczytaj wyłącznie potrzebny zakres linii (`StartLine` / `EndLine`).
2. **Aktualizuj razem z kodem:**
   - Zmiana zachowania funkcji = aktualizacja statusu w `docs/PLAN.md` (`✅` / `◐` / `☐` / `✖`) oraz opisu w `docs/ANALIZA.md`.
   - Zmiana budowy lub obsługiwanych platform = aktualizacja `README.md`.
3. **Odstępstwa od AQQ:** każde odstępstwo od wzorca AQQ 3.0.2.82 wymaga krótkiego uzasadnienia w `docs/PLAN.md`.
