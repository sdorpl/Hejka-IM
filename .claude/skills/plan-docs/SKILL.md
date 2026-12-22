---
name: plan-docs
description: Praca z dużymi dokumentami projektu (docs/PLAN.md, docs/ANALIZA.md, README.md). Używaj przy aktualizacji statusów etapów i opisów zachowania.
---

# Dokumentacja i plan (`docs/PLAN.md`, `docs/ANALIZA.md`)

Większy opis po zmianie w kodzie zleca się skillem `dokumentuj`; poniższe zasady obowiązują każdego, kto pisze.

1. **Nie czytaj całych plików** – najpierw wypisz nagłówki:
   ```bash
   grep -n '^#' docs/PLAN.md
   ```
   Potem czytaj wyłącznie potrzebny zakres linii.
2. **Aktualizuj razem z kodem:**
   - Zmiana zachowania funkcji = aktualizacja statusu w `docs/PLAN.md` (`✅` / `◐` / `☐` / `✖`) oraz opisu w `docs/ANALIZA.md`.
   - Zmiana budowy lub obsługiwanych platform = aktualizacja `README.md`.
   - Zmiana API wtyczek = `../Hejka-IM-SDK/docs/WTYCZKI.md` + tam `python3 -I tools/sdk-site.py` (generuje `docs/sdk.html`, nie edytuj go ręcznie); commit w repozytorium SDK.
   - Zmiana formatu dodatków / skórek = `docs/DODATKI.md` (kontrakt skórek: `tools/skin-contract-doc.py`).
3. **Odstępstwa od AQQ:** każde odstępstwo od wzorca AQQ 3.0.2.82 wymaga krótkiego uzasadnienia w `docs/PLAN.md`.
4. **Cudze fragmenty:** w `docs/PLAN.md` bywają niezacommitowane zmiany równoległej pracy – commituj tylko własne.
