# Tłumaczenia

Hejka IM i witryna są po polsku i po angielsku; językiem domyślnym programu jest polski. Ten plik opisuje, jak pisać teksty,
żeby dało się je przetłumaczyć, i jak dodać język.

Zasada wspólna: **językiem źródłowym jest polski, a kluczem tłumaczenia – sam polski tekst**. Bez tłumaczenia
program pokazuje tekst polski, więc nic się nie psuje, gdy katalog jest niepełny. Zmiana polskiego tekstu
to nowy klucz: stare tłumaczenie wypada przy `update` i trzeba je wpisać od nowa.

## Teksty w programie

| Gdzie | Jak |
|---|---|
| Plik HTML okna (`app/ui/*.html`) | Zwykły polski tekst. Treść i atrybuty `title`, `placeholder`, `aria-label`, `alt` tłumaczą się same. Pierwszy skrypt strony to `i18n.js`. |
| Szablony wbudowane i skórek z programem (`app/ui/templates/`, `docs/przyklady/*/szablony/`) | Zwykły polski tekst; tekst przed znacznikiem `{{…}}` i po nim to osobne klucze. Tłumaczy się przy budowaniu elementu, w skórce użytkownika – gdy taki tekst jest w katalogu. |
| Kod okna (`app/ui/*.js`) | `tr("Zakończ")`, `tr("Nie ma konta {jid}", { jid })` |
| Rdzeń (`app/src`, `crates/*/src`) | `tr!("Zakończ")`, `tr!("Nie ma konta {jid}", jid = jid)` |
| Liczby w oknie | `trn(n, "{n} kontakt", "{n} kontakty", "{n} kontaktów")` |
| Liczby w rdzeniu | `trn!(n, "{n} kontakt", "{n} kontakty", "{n} kontaktów")` |
| Stała z tekstem w rdzeniu | `tr_mark!("…")` przy definicji, `i18n::tr(stała)` przy użyciu |
| Błąd `hejka-omemo` w komunikacie | `i18n::tr(&e.to_string())` – skrzynka nie zależy od `hejka-core`, klucze ma z własnego `tr_mark!` |
| Stała w polu wysyłanym do okna | `tr_mark!("…")` i `#[serde(serialize_with = "hejka_core::i18n::serialize_tr")]` przy polu |

- Klucz jest zawsze napisem w cudzysłowie, nie zmienną ani szablonem z `${…}` – inaczej narzędzie go nie znajdzie
  (pilnuje tego `tools/i18n.py check`).
- Całe zdanie to jeden tekst z polami `{nazwa}`. Nie sklejamy zdań z kawałków: w innym języku szyk bywa inny.
- Kod nie porównuje przetłumaczonych tekstów (np. powodu błędu) – potrzebny jest osobny znacznik.
- Tłumaczymy tylko teksty programu. Nazwy kontaktów, opisy, wiadomości i komunikaty serwera zostają bez zmian.
- Nie tłumaczymy wartości zapisywanych do plików, wysyłanych do sieci ani porównywanych w kodzie; tłumaczenie
  dopiero przy pokazaniu.
- Nie tłumaczymy wpisów dziennika, w tym odmów niepoprawnych akcji wtyczki, które trafiają tylko tam.
- Wynik `tr()` to zwykły tekst: wstawiamy go przez Lit albo `textContent`.
- Daty i godziny przez `Intl` z `I18n.locale`, ułamki przez `I18n.decimal` (rdzeń: `i18n::decimal`).
- Sortowanie i porównywanie nazw: `localeCompare(b, I18n.language)`.
- Wzór okna w całości na `tr()`: `app/ui/blocked.js`.

## Teksty Androida (Kotlin)

Napis w Kotlinie to `Texts.of(context, "…")` z polskim tekstem w cudzysłowie; ten sam tekst trzeba dopisać jako
`tr_mark!` do listy w `app/src/android_texts.rs` (test `kotlin_texts_match_the_list` porównuje obie strony).
Tłumaczenie wpisuje się w katalogu programu jak każde inne.

## Katalog języka

`app/lang/<kod>.json`, wbudowany w program:

```json
{
  "language": "en",
  "name": "English",
  "texts": {
    "Zakończ": "Quit",
    "{n} kontakt|{n} kontakty|{n} kontaktów": { "one": "{n} contact", "other": "{n} contacts" }
  }
}
```

Kluczem odmiany są trzy polskie formy złączone `|`, a w tłumaczeniu – kategorie CLDR danego języka
(`one`, `few`, `many`, `other`…; `other` jest wymagane). Pusty tekst znaczy „jeszcze nie przetłumaczone”.
Tłumaczenie musi mieć te same pola `{…}` co polski tekst.

Jeden polski napis ma jedno tłumaczenie. Gdy to samo słowo znaczy w dwóch miejscach co innego, użyj dokładniejszego
napisu po polsku: „Zakończ” to tylko wyjście z programu, ostatni krok kreatora to „Gotowe”, zakładka wizytówki to „Opis”,
a opis przy dostępności – „Opis stanu”.

## Nowy język w programie

1. `python3 -I tools/i18n.py update en English` – zakłada katalog; to samo polecenie później dopisuje nowe teksty
   i usuwa nieużywane.
2. Wpisać tłumaczenia, sprawdzić `python3 -I tools/i18n.py check`.
3. Dopisać język do `LANGUAGES` (`crates/hejka-core/src/i18n.rs`) i katalog do `CATALOGS` (`app/src/i18n.rs`).
   Test pilnuje, żeby oba miejsca się zgadzały.

Język wybiera się na stronie „Język” w ustawieniach (lista z `LANGUAGES`). Nowy język działa
od następnego uruchomienia. Ustawienie z nieznanym językiem wraca do polskiego.

## Sprawdzanie

- `tools/i18n.py report` – ile polskich tekstów w kodzie nie przechodzi jeszcze przez `tr()`.
- `tools/i18n.py pseudo <plik.json>` – sztuczny język. Uruchomienie z nim, zawsze na osobnym katalogu danych:

  ```sh
  HEJKA_DATA_DIR=<pusty katalog> HEJKA_TEST_LANG=<plik.json> hejka-im
  ```

  Tekst bez znaczników sztucznego języka nie przechodzi przez tłumaczenia; dłuższe napisy pokazują, gdzie brakuje
  miejsca. Bez `HEJKA_DATA_DIR` zmienna jest pomijana.

Przebieg scenariuszy zrzutów w innym języku: `HEJKA_SHOTS_LANG=en tools/screenshots.sh` (katalog
`app/lang/en.json`; okna są szukane po przetłumaczonych tytułach).

## Dodatki

Dodatek ma własne katalogi `lang/<kod>.json` w paczce, wskazane w `addon.json` polem `languages` (od programu 0.9.29);
format jak katalogu programu. Opis API i narzędzie `tools/lang.py` – SDK, `docs/WTYCZKI.md`, „Tłumaczenia dodatku”.

## Witryna

Źródłem jest polska strona `site/index.html`. Wersje w innych językach składa `site/_jezyki/build.py` (wołany przez
`tools/build-site.sh`) z plików `site/_jezyki/<kod>.json`; klucz to polski tekst elementu razem ze znacznikami.

- Zmiana treści: poprawić `site/index.html`, uruchomić `python3 -I site/_jezyki/build.py --update`, uzupełnić puste
  teksty. Brak tłumaczenia przerywa budowę i wypisuje, czego brakuje.
- Nowy język: plik `site/_jezyki/<kod>.json` z polami `name`, `label` (podpis flagi), `flag` i pustym `texts`, flaga
  `site/assets/flagi/<flag>.svg`, potem jak wyżej. Odnośniki, flagi i wykrywanie języka dochodzą same.
- Akapit tylko dla pozostałych języków: `data-poza="pl"`.
- Poradnik skórek i dokumentacja SDK są tylko po polsku.

## Czego jeszcze nie ma

Co w angielskiej wersji zostaje po polsku – `docs/plan/wielojezycznosc.md`.

- Odmowy niepoprawnych akcji wtyczki, które trafiają tylko do dziennika, zostają po polsku celowo. Dlatego
  `tools/i18n.py report` nie dochodzi do zera: liczy też teksty dziennika, testów, porównywane w kodzie i –
  w plikach JS – część tekstów już objętych.
- Dodatki bez własnego katalogu albo z katalogiem tylko opisu (stan – `docs/plan/wielojezycznosc.md`).
