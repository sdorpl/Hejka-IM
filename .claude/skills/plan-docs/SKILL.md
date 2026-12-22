---
name: plan-docs
description: Praca z planem i dużymi dokumentami projektu (docs/PLAN.md, docs/plan/, docs/ANALIZA.md, README.md). Używaj przy pisaniu nowego planu zmian, aktualizacji statusów etapów i opisów zachowania.
---

# Dokumentacja i plan (`docs/PLAN.md`, `docs/ANALIZA.md`)

Większy opis po zmianie w kodzie zleca się skillem `dokumentuj`; poniższe zasady obowiązują każdego, kto pisze.

## Plan: spis i pliki etapów

- **`docs/PLAN.md` to spis.** Etap ma w nim tylko nagłówek ze znakiem i odnośnik, bez punktów i opisów:
  ```markdown
  ## Etap 15 – nazwa ◐
  [Punkty](plan/15-nazwa.md)
  ```
- **Punkty są w `docs/plan/<etap>-<nazwa>.md`** (małe litery, bez polskich znaków i spacji): cel, decyzje użytkownika
  z datą, ponumerowane punkty, każdy ze znakiem `✅` / `◐` / `☐` / `✖`, oraz co sprawdzono i co zostało.
- **Znak w spisie wynika z punktów:** `☐` – nic nie zaczęte, `◐` – część zrobiona, `✅` – wszystkie punkty `✅` lub `✖`,
  `✖` – etap pominięty. Zmieniasz znak punktu – sprawdź w tym samym commicie znak etapu w spisie.
- **Czytaj tylko plik swojego etapu.** Duży podetap (np. 12d) dostaje własny plik i własny nagłówek w spisie.

## Zasady wspólne

1. **Nie czytaj całych plików** – najpierw wypisz nagłówki:
   ```bash
   grep -n '^#' docs/ANALIZA.md      # tak samo w dużym pliku docs/plan/<etap>.md
   ```
   Potem czytaj wyłącznie potrzebny zakres linii.
2. **Aktualizuj razem z kodem:**
   - Zmiana zachowania funkcji = aktualizacja statusu w pliku etapu i w spisie (`✅` / `◐` / `☐` / `✖`) oraz opisu w `docs/ANALIZA.md`.
   - Zmiana budowy lub obsługiwanych platform = aktualizacja `README.md`.
   - Zmiana API wtyczek = `../Hejka-IM-SDK/docs/WTYCZKI.md` + tam `python3 -I tools/sdk-site.py` (generuje `docs/sdk.html`, nie edytuj go ręcznie); commit w repozytorium SDK.
   - Zmiana formatu dodatków / skórek = `docs/DODATKI.md` (kontrakt skórek: `tools/skin-contract-doc.py`).
3. **Odstępstwa od AQQ:** każde odstępstwo od wzorca AQQ 3.0.2.82 wymaga krótkiego uzasadnienia w pliku etapu.
4. **Cudze fragmenty:** w `docs/plan/` i `docs/PLAN.md` bywają niezacommitowane zmiany równoległej pracy – commituj tylko własne.
