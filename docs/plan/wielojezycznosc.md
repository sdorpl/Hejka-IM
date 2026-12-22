# Wielojęzyczność ◐ (zlecenie użytkownika 2026-12-21)

Spis etapów: [PLAN.md](../PLAN.md)

Program na razie tylko po polsku, gotowy do dodania języków; zasady – `docs/TLUMACZENIA.md`.

- ✅ Mechanizm w rdzeniu i w oknach (`hejka_core::i18n`, `app/src/i18n.rs`, `app/ui/i18n.js`), ustawienie języka
  (ukryte przy jednym), teksty z plików HTML, menu zasobnika, stany, okno „Lista zablokowanych” jako wzór.
- ✅ Narzędzie `tools/i18n.py` (`update`, `pseudo`, `report`, `check`) i krok w bramce.
- ✅ Witryna: polska strona źródłowa, angielska składana z `site/_jezyki/en.json`, wykrywanie języka i flagi.
- ◐ Teksty okien i rdzenia przez `tr()` – punkty 1–6 niżej.
- ☐ Teksty Androida (Kotlin), szablony skórek, `hejka-omemo`; tłumaczenia dodatków (zmiana API – do uzgodnienia).
- ☐ Pierwszy język poza polskim.

## Teksty okien i rdzenia przez `tr()`

1. ✅ Teksty okien `app/ui/*.js` (bez `addons.js`) i rdzenia (`app/src`, `hejka-core`, `hejka-theme`, `hejka-xmpp`,
   `hejka-wasm`) przez `tr()` – 2940 tekstów objętych (2026-12-22, wcześniej 586).
2. ☐ Okno „Dodatki” (`app/ui/addons.js`).
3. ☐ Wtyczki programu (`app/src/plugins.rs`); opis uprawnienia w `PermissionView` jest stałą z `tr_mark!` –
   pole potrzebuje `serialize_with = "hejka_core::i18n::serialize_tr"`, a komunikat o braku uprawnienia `i18n::tr`.
4. ☐ Główna część sesji wtyczki sieci (`crates/hejka-wasm/src/session.rs`).
5. ☐ Zdarzenia w widoku „Powiadomienia” są zapisywane z gotowym tekstem: po zmianie języka starsze zostają
   w poprzednim. Do decyzji, czy zapisywać rodzaj zdarzenia zamiast tekstu.
6. ☐ Scenariusze `tools/screenshots.sh` szukają okien po polskich tytułach – przebieg w innym języku wymaga
   szukania po etykiecie okna.
