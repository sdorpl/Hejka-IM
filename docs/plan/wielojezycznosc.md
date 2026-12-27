# Wielojęzyczność ◐ (zlecenie użytkownika 2026-12-21)

Spis etapów: [PLAN.md](../PLAN.md)

Program po polsku i po angielsku; domyślny jest polski. Zasady – `docs/TLUMACZENIA.md`.

- ✅ Mechanizm w rdzeniu i w oknach (`hejka_core::i18n`, `app/src/i18n.rs`, `app/ui/i18n.js`), ustawienie języka
  (strona „Język” w Ustawieniach, 2026-12-24), teksty z plików HTML, menu zasobnika, stany, okno „Lista zablokowanych” jako wzór.
- ✅ Narzędzie `tools/i18n.py` (`update`, `pseudo`, `report`, `check`) i krok w bramce.
- ✅ Witryna: polska strona źródłowa, angielska składana z `site/_jezyki/en.json`, wykrywanie języka i flagi.
- ◐ Teksty okien i rdzenia przez `tr()` – punkty 1–10 niżej.
- ✅ Teksty Androida (Kotlin) – punkt 9; ☐ na telefonie.
- ✅ Tłumaczenia dodatków (od 0.9.29, zgoda użytkownika na API 2026-12-25): sekcja `languages` w `addon.json`
  i katalogi `lang/<język>.json` w paczce (`crates/hejka-theme/src/lang.rs`). Opis dodatku tłumaczy program, teksty
  z kodu – wtyczka (JS `hejka.tr`/`hejka.trn`, WASM pole `texts` w `start`). Opis API – SDK, „Tłumaczenia dodatku”.
- ✅ Pierwszy język poza polskim: angielski (`app/lang/en.json`, 3331 tekstów) włączony 2026-12-24 decyzją użytkownika
  po przejrzeniu okien. Nowe i istniejące instalacje zostają przy polskim; zmiana działa po ponownym uruchomieniu.
  Scenariusz `jezyk` sprawdza przełączenie w obie strony.

## Co po angielsku zostaje po polsku

- Teksty zapisane w danych, np. nazwa „jix.im (domyślny)” na liście serwerów rozmów.
- Opisy skórek dołączonych do programu (pole `description` w ich `addon.json`).
- Teksty dodatków zależą od dodatku (katalogi od 0.9.29). GG, Discord i IRC jeszcze ich nie mają; EmLan ma
  przetłumaczony opis i ustawienia, a ok. 157 tekstów z kodu w Ruście zostaje po polsku.
- Odmowy niepoprawnych akcji wtyczek w dzienniku wtyczki, wpisy konsoli, plik z opisem w folderze ikon skórki.
- Teksty wysyłane rozmówcy, którego program nie zna OMEMO albo wycofywania wiadomości.
- Witryna do wydania mówi, że interfejs jest tylko po polsku (`site/index.html`, akapit `data-poza="pl"`) – usunąć
  razem z wydaniem z angielskim.
- Teksty serwera i systemu (np. okno wyboru pliku) są w ich własnym języku.

## Teksty okien i rdzenia przez `tr()`

1. ✅ Teksty okien `app/ui/*.js` (bez `addons.js`) i rdzenia (`app/src`, `hejka-core`, `hejka-theme`, `hejka-xmpp`,
   `hejka-wasm`) przez `tr()` – 2940 tekstów objętych (2026-12-22, wcześniej 586).
2. ✅ Okno „Dodatki” (`app/ui/addons.js`) (2026-12-23).
3. ✅ Wtyczki programu (`app/src/plugins.rs`), także opis uprawnienia w `PermissionView`. Powód wyłączenia wtyczki
   zostaje w `plugins.json` po polsku i tłumaczy się przy pokazaniu. Odmowy niepoprawnych akcji (tylko dziennik)
   bez tłumaczenia.
4. ✅ Główna część sesji wtyczki sieci (`crates/hejka-wasm/src/session.rs`) – teksty, które widzi użytkownik albo
   które wracają do wtyczki jako powód błędu połączenia lub pobrania.
5. ✅ Zdarzenia w widoku „Powiadomienia” po zmianie języka są po uruchomieniu w nowym języku (2026-12-27, od 0.9.34).
   Zapis zostaje gotowym zdaniem z kodem języka (`lang` w `events.json`); przy innym języku program rozpoznaje zdanie
   w katalogu, odczytuje pola i układa je na nowo (`crates/hejka-core/src/i18n/restate.rs`). Dzięki temu działa to też dla
   wpisów starszych wersji i komunikatów z okien. Tekst serwera i wpisy wtyczek zostają bez zmian.
6. ✅ Przebieg zrzutów w innym języku: `HEJKA_SHOTS_LANG=en tools/screenshots.sh`; scenariusze zostają te same,
   a `window_title` zamienia polski tytuł okna na tytuł z katalogu.
7. ✅ Stałe teksty szablonów wbudowanych i skórek dołączonych do programu (`I18n.trHtml`, `tools/i18n.py`).
8. ✅ `hejka-omemo`: błędy mają klucze i tłumaczą się przy plikach oraz w komunikatach sesji (pole `{error}`
   w `crates/hejka-xmpp/src/session/omemo.rs`) (2026-12-24).
9. ✅ Android (`packaging/android/Texts.kt`, `app/src/android_texts.rs`): rdzeń podaje teksty przy starcie, a Kotlin
   zapisuje je w `SharedPreferences`, bo usługi i odbiorniki działają też bez rdzenia; bez zapisu – tekst polski.
   Kanały powiadomień po zmianie języka są tworzone ponownie z tym samym identyfikatorem (system podmienia wtedy
   nazwę i opis). Sprawdzone kompilacją i testem jednostkowym; ☐ na telefonie.
10. ✅ Napisy o dwóch znaczeniach mają różne brzmienie po polsku (2026-12-25 i 2026-12-27): rozmowa głosowa – „Rozłącz
    się”, przeglądarka usług – „Wstecz”, ostatni krok kreatora i rejestracji – „Gotowe”, okno zadań – „Zamknij”
    („Zakończ” tylko kończy program), opis przy dostępności – „Opis stanu” („Opis” to zakładka wizytówki), role w pokoju –
    „Osoby i role” („Powiązania” to pliki i adresy w Ustawieniach).
