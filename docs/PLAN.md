# Plan Hejka IM

Hejka IM to komunikator pisany od zera według AQQ 3.0.2.82, z zachowaniem odwzorowanym 1:1. Źródłem wiedzy jest
AQQ-RS (`../AQQ-RS/`): jego `docs/ANALIZA-AQQ.md` (zachowanie okien), `docs/PLAN.md` (inwentaryzacja 85 formularzy
3.0, kolejność, pułapki) i `target/analysis/` (DFM, `.lng`, REA). Wzorem wyglądu jest kompozycja Standard „2.6-modern”
z AQQ-RS. Etapy idą w kolejności sprawdzonej w AQQ-RS. Kryterium pierwszego wydania: XMPP nie gorszy niż w AQQ-RS
(etapy 1–5).

Oznaczenia: ✅ jest, ◐ częściowo, ☐ do zrobienia, ✖ pomijamy (powód w nawiasie).

**Układ planu** (zasada użytkownika, 2026-12-22 – oszczędność tokenów): punkty etapu są w osobnym pliku
`docs/plan/<etap>-<nazwa>.md`, a tutaj tylko nagłówek etapu ze znakiem wykonania i odnośnik do pliku. Punktów
i opisów tu nie dopisujemy.

## Decyzje (2026-12-06, pierwsza sesja)
[Punkty](plan/decyzje.md)

## Otwarte decyzje (użytkownika)
[Punkty](plan/decyzje-otwarte.md)

## Etap 0 – fundament ✅
[Punkty](plan/00-fundament.md)

## Etap 1 – rdzeń: lista kontaktów, rozmowa, stany ✅
[Punkty](plan/01-rdzen.md)

## Etap 2 – archiwum, czaty MUC, wizytówka, prywatność, konsola ✅
[Punkty](plan/02-archiwum-muc.md)

## Etap 3 – konto, nowa rozmowa, powiadomienia ✅
[Punkty](plan/03-konto-powiadomienia.md)

## Etap 4 – usługi XMPP ✅
[Punkty](plan/04-uslugi-xmpp.md)

## Etap 5 – wygląd, emotikony, dźwięki, automatyka ✅
[Punkty](plan/05-wyglad.md)

## Etap 5b – skórki: kontrakt i funkcje kompozycji AQQ 3.0 ✅
[Punkty](plan/05b-skorki.md)

## Etap 5c – kompozycja podmienia każdą ikonę ✅ (zlecenie użytkownika 2026-12-19, od 0.9.22)
[Punkty](plan/05c-ikony-skorek.md)

## Etap 6 – pliki i obrazki ✅
[Punkty](plan/06-pliki-obrazki.md)

## Etap 7 – wiele kont, import/eksport, odnośniki ✅
[Punkty](plan/07-konta-import.md)

## Etap 8 – wtyczki i paczki dodatków ◐
[Punkty](plan/08-wtyczki.md)

### Widoki dodatków 2 – okno ustawień serwera, własne okna, szkielety układu i skórki okien wtyczek ◐ (zlecenie użytkownika 2026-12-21; A–D i E1–E8 ✅ w 0.9.20, zostało E9 – dodatek Discord)
[Punkty](plan/08-widoki-dodatkow-2.md)

### Sieć w całości w dodatku – usunięcie pozostałości GG z programu ✅ (zlecenie użytkownika 2026-12-21, od 0.9.22 z dodatkiem GG 3.26.0)
[Punkty](plan/08-siec-w-dodatku.md)

### Rozbudowa SDK wtyczek – API 3: braki względem SDK AQQ 3.0 ✅ (punkty 1–8, 10–11; 9 ✖)
[Punkty](plan/08-sdk-api3.md)

### Żądania HTTP wtyczek JS – akcja `http-request` ◐ (zlecenie użytkownika 2026-12-25, od 0.9.28)
[Punkty](plan/08-http-wtyczek-js.md)

## Etap 8b – XMPP: zgodność z AQQ 3.0 i współczesne rozszerzenia ◐
[Punkty](plan/08b-xmpp.md)

## Etap 9 – Gadu-Gadu ◐
[Punkty](plan/09-gadu-gadu.md)

### Rozbudowa dodatku GG o funkcje klienta GG ◐ (plan 2026-12-11, zlecenie użytkownika; dodatek 3.6–3.7 – wymaga programu 0.8.3)
[Punkty](plan/09-funkcje-klienta-gg.md)

### Rozbudowa API wtyczek protokołowych – API 3 (dla reszty etapu 9) ◐
[Punkty](plan/09-api3-protokoly.md)

## Etap 9b – IRC (dodatek, ponad AQQ) ◐
[Punkty](plan/09b-irc.md)

## Etap 9c – EmLan, czat w sieci lokalnej (dodatek, ponad AQQ) ◐
[Punkty](plan/09c-emlan.md)

## Etap 10 – multimedia i źródła powiadomień ✅ (zlecenie użytkownika 2026-12-13)
[Punkty](plan/10-multimedia.md)

## Etap 11 – nieprzeczytane i ostatnie rozmowy ◐
[Punkty](plan/11-nieprzeczytane.md)

## Etap 12 – interfejs użytkownika ◐
[Punkty](plan/12-interfejs.md)

### 12a – poprawki interfejsu ◐ (dawny etap 12)
[Punkty](plan/12a-poprawki.md)

### 12b – telefon: interfejs dotykowy, menu kompaktowe i gesty ◐ (dawny etap 13)
[Punkty](plan/12b-telefon.md)

### 12c – nowy widok rozmowy: komputer, telefon, rozmowa grupowa ◐ (dawny etap 14)
[Punkty](plan/12c-widok-rozmowy.md)

### 12d – widoki telefonu: przepisanie okien komputerowych na układ mobilny ◐ (plan 2026-12-16)
[Punkty](plan/12d-widoki-telefonu.md)

### 12e – przypięte pokoje i widżet reakcji ◐ (zlecenie użytkownika 2026-12-23; wybrany wariant A2)
[Punkty](plan/12e-przypiete-i-reakcje.md)

### 12f – naklejki ◐ (zlecenie użytkownika 2026-12-24)
[Punkty](plan/12f-naklejki.md)

## Android ◐
[Punkty](plan/android.md)

## Wielojęzyczność ◐ (zlecenie użytkownika 2026-12-21)
[Punkty](plan/wielojezycznosc.md)

## Pomijane ✖
[Punkty](plan/pomijane.md)
