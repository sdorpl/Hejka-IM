---
name: tokeny
description: Pomiar i ograniczanie zużycia tokenów w pracy nad Hejka IM – raport z logów sesji (modele, czynności, kontekst, użycie skilli) i wnioski. Używaj, gdy użytkownik pyta o koszt, limity lub oszczędzanie tokenów albo chce porównać okresy.
---

# Zużycie tokenów

## Pomiar

```bash
python3 -I tools/token-report.py --days 7                      # ostatnie 7 dni
python3 -I tools/token-report.py --from 2026-12-06 --to 2026-12-22   # wybrany okres
```

Skrypt czyta logi tylko lokalnie i wypisuje same sumy, bez treści rozmów. Kwoty to szacunek według cennika API –
do porównań, nie rachunek. Podział na czynności jest przybliżony. Porównuj **udziały**, nie sumy: ilość pracy bywa różna.

Punkt odniesienia z tego skryptu (6–21.12.2026, przed podziałem na modele; prawie wszystko na Opusie): kontekst 82% kosztu;
czytanie i szukanie 34%, zrzuty 17%, edycja 13%, `cargo` 10%, dokumentacja 8%; 51% zapytań z kontekstem ponad 200 tys. tokenów.

## Jak czytać wynik

| Objaw | Co zrobić |
|---|---|
| Dużo zapytań ponad 200 tys. tokenów | nowa sesja lub `/clear` między etapami, `/compact` w naturalnej przerwie |
| Duży udział czytania i szukania w głównej sesji | `zwiad`; samodzielnie `rg` i zakres linii |
| Duży udział zrzutów w głównej sesji | `sprawdz-okno` raz, po zebraniu poprawek |
| Subagenci na Opusie | zlecenie bez modelu lub `fork` – użyj agentów z `.claude/agents/` |
| Duży zapis pamięci podręcznej | zmiana modelu w trakcie sesji albo długie przerwy |
| Skill nieużywany | popraw jego opis albo go usuń |

Wnioski podaj krótko: trzy największe pozycje, zmiana wobec poprzedniego okresu, jedna lub dwie propozycje.

## Nawyki, które dają najwięcej

- Każde wywołanie narzędzia czyta cały kontekst: łącz niezależne polecenia w jedno, a poprawki rób seriami.
- Duży wynik zostaje w kontekście do końca sesji: `| tail -n 40`, zakres linii, log do pliku.
- Model wybieraj na początku sesji, nie w trakcie.
- Nie zlecaj drobiazgów – uruchomienie subagenta też kosztuje.
