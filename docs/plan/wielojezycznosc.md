# Wielojęzyczność ◐ (zlecenie użytkownika 2026-12-21)

Spis etapów: [PLAN.md](../PLAN.md)

Program na razie tylko po polsku, gotowy do dodania języków; zasady – `docs/TLUMACZENIA.md`.

- ✅ Mechanizm w rdzeniu i w oknach (`hejka_core::i18n`, `app/src/i18n.rs`, `app/ui/i18n.js`), ustawienie języka
  (ukryte przy jednym), teksty z plików HTML, menu zasobnika, stany, okno „Lista zablokowanych” jako wzór.
- ✅ Narzędzie `tools/i18n.py` (`update`, `pseudo`, `report`, `check`) i krok w bramce.
- ✅ Witryna: polska strona źródłowa, angielska składana z `site/_jezyki/en.json`, wykrywanie języka i flagi.
- ◐ Teksty okien i rdzenia przez `tr()` – punkty 1–10 niżej.
- ☐ Teksty Androida (Kotlin) – punkt 9; tłumaczenia dodatków (zmiana API – do uzgodnienia).
- ◐ Pierwszy język poza polskim: angielski katalog `app/lang/en.json` jest pełny (3325 tekstów, 2026-12-24, razem z tekstami
  z wydań 0.9.25–0.9.27 oraz naklejkami i GIF-ami).
  Zostaje przejrzenie okien po angielsku i włączenie języka (`LANGUAGES`, `CATALOGS`) – decyzja użytkownika.

## Teksty okien i rdzenia przez `tr()`

1. ✅ Teksty okien `app/ui/*.js` (bez `addons.js`) i rdzenia (`app/src`, `hejka-core`, `hejka-theme`, `hejka-xmpp`,
   `hejka-wasm`) przez `tr()` – 2940 tekstów objętych (2026-12-22, wcześniej 586).
2. ✅ Okno „Dodatki” (`app/ui/addons.js`) (2026-12-23).
3. ✅ Wtyczki programu (`app/src/plugins.rs`), także opis uprawnienia w `PermissionView`. Powód wyłączenia wtyczki
   zostaje w `plugins.json` po polsku i tłumaczy się przy pokazaniu. Odmowy niepoprawnych akcji (tylko dziennik)
   bez tłumaczenia.
4. ✅ Główna część sesji wtyczki sieci (`crates/hejka-wasm/src/session.rs`) – teksty, które widzi użytkownik albo
   które wracają do wtyczki jako powód błędu połączenia lub pobrania.
5. ☐ Zdarzenia w widoku „Powiadomienia” są zapisywane z gotowym tekstem: po zmianie języka starsze zostają
   w poprzednim. Do decyzji, czy zapisywać rodzaj zdarzenia zamiast tekstu.
6. ☐ Scenariusze `tools/screenshots.sh` szukają okien po polskich tytułach – przebieg w innym języku wymaga
   szukania po etykiecie okna.
7. ✅ Stałe teksty szablonów wbudowanych i skórek dołączonych do programu (`I18n.trHtml`, `tools/i18n.py`).
8. ✅ `hejka-omemo`: błędy mają klucze i tłumaczą się przy plikach oraz w komunikatach sesji (pole `{error}`
   w `crates/hejka-xmpp/src/session/omemo.rs`) (2026-12-24).
9. ☐ Android: rdzeń podaje teksty przy starcie, a Kotlin zapisuje je w `SharedPreferences`, bo usługi i odbiorniki
   działają też bez rdzenia; bez zapisu – tekst polski. Kanały powiadomień trzeba po zmianie języka utworzyć
   ponownie z tym samym identyfikatorem (system podmienia wtedy nazwę i opis).
10. ☐ Kilka polskich napisów ma dwa znaczenia i jedno tłumaczenie: „Zakończ” (program / kreator wtyczki), „Cofnij”
    (cofnięcie zmiany / poprzednia strona w przeglądarce usług), „Opis” (opis stanu / zakładka wizytówki).
    Do decyzji: inne brzmienie polskie w jednym z miejsc albo klucz z kontekstem.
