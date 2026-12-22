# Wielojęzyczność ◐ (zlecenie użytkownika 2026-12-21)

Spis etapów: [PLAN.md](../PLAN.md)

Program na razie tylko po polsku, gotowy do dodania języków; zasady – `docs/TLUMACZENIA.md`.

- ✅ Mechanizm w rdzeniu i w oknach (`hejka_core::i18n`, `app/src/i18n.rs`, `app/ui/i18n.js`), ustawienie języka
  (ukryte przy jednym), teksty z plików HTML, menu zasobnika, stany, okno „Lista zablokowanych” jako wzór.
- ✅ Narzędzie `tools/i18n.py` (`update`, `pseudo`, `report`, `check`) i krok w bramce.
- ✅ Witryna: polska strona źródłowa, angielska składana z `site/_jezyki/en.json`, wykrywanie języka i flagi.
- ☐ Pozostałe teksty okien i rdzenia przez `tr()`, okno po oknie – gałęzie `ui-api` i gestów są już scalone, nic nie
  blokuje. Stan 2026-12-22 (`tools/i18n.py report`): 586 tekstów objętych
  tłumaczeniem, zostało ok. 2357 napisów (liczone tylko te z polskimi literami).
- ☐ Teksty Androida (Kotlin), szablony skórek, `hejka-omemo`; tłumaczenia dodatków (zmiana API – do uzgodnienia).
- ☐ Pierwszy język poza polskim.
