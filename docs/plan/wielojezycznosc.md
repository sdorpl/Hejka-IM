# Wielojęzyczność – co zostało po objęciu okien i rdzenia ◐

Cel: wszystkie teksty programu przez `tr()`, żeby dało się dodać drugi język. Zasady i narzędzia:
[`docs/TLUMACZENIA.md`](../TLUMACZENIA.md). Starsze punkty są w `docs/PLAN.md` („Wielojęzyczność”).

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
