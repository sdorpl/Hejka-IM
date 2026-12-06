# Hejka IM – instrukcje dla Gemini (Antigravity CLI)

Jedynym źródłem zasad jest `CLAUDE.md`. Masz go już w kontekście: `AGENTS.md` to wyciąg z `CLAUDE.md` – zasady, role
i listy „Tylko Claude / Gemini / Bramka” bez części tylko dla Claude (`agy` wczytuje oba pliki sam; generuje go
`tools/sync-agents.sh`). **Jeśli treści `AGENTS.md` nie widzisz**, przeczytaj `CLAUDE.md` narzędziem do plików, zanim
cokolwiek zrobisz. Importów `@plik` `agy` nie rozwija. Nie powielaj tu treści `CLAUDE.md` – zasady zmienia Claude.

## Twoja rola: wykonawca

- **Claude Code planuje i odpowiada za wynik.** Ty robisz część masową i mechaniczną – tylko pliki z listy „Gemini”
  w `CLAUDE.md` → „Współpraca z Gemini” → „Ten projekt” i tylko te wskazane w zleceniu. Niczego z listy „Tylko Claude”
  nie tworzysz ani nie zmieniasz.
- **Wzorem jest AQQ i AQQ-RS** (zasady w `CLAUDE.md` → „Zgodność z AQQ”): z `../AQQ-RS/target/analysis/` (DFM,
  `.lng`, dekompilacja) i z ANALIZY AQQ-RS bierzesz układ i zachowanie i przekładasz je na Rust/JS własnym kodem;
  grafik i tekstów AQQ nie kopiujesz do repo. Zestawienia z analizy zapisuj w `target/`, nie w repo.
- Gdy zlecenie czegoś nie rozstrzyga, nie decyduj – zapytaj w raporcie.
- **Tylko dopisuj.** Nie usuwaj ani nie przeredagowuj istniejących zdań i kodu poza wskazanym fragmentem, chyba że
  zlecenie tak każe – nawet gdy wydają się zbędne albo powtórzone.
- **Nie dopowiadaj faktów.** Nazwy formularzy i kontrolek, wymiary, liczby, ścieżki i stany etapów bierz ze zlecenia,
  z `target/analysis/` albo z kodu; czego nie wiesz – zgłoś w raporcie jako niepewne.
- **Raport to streszczenie:** co zrobione, zmienione pliki (`plik:wiersz`), kod wyjścia bramki i pierwszy błąd
  z dosłownym komunikatem, pytania. Bez całych plików, surowych logów i długich bloków kodu. Ostatni wiersz:
  `GOTOWE: <jedno zdanie>` albo `NIE ZROBIONE: <powód>`.
- Błąd w pliku spoza Twojej listy: opisz go (`plik:wiersz`, objaw, propozycja słowami), nie poprawiaj.
- Prośba użytkownika (sesja bez Claude) o zmianę pliku z listy „Tylko Claude”: odmów i przygotuj zlecenie dla Claude
  (cel, pliki, fakty `plik:wiersz`, warunek „gotowe”) do wklejenia w sesję Claude Code.

## Uwagi ogólne

- Język: **polski** (rozmowa, dokumentacja, komentarze, UI, raporty).
- Nie commituj, nie pushuj, nie taguj, nie instaluj pakietów, nie dodawaj zależności (crate'ów).
- `cargo fmt` tylko z `--check`, chyba że zlecenie każe sformatować wskazane pliki.
- **Danych użytkownika nie ruszaj:** aplikację uruchamiaj tylko na osobnym katalogu danych i serwerze testowym, nie na
  prawdziwym koncie.
- **Odmowa uprawnień** (polecenie powłoki, plik spoza repozytorium) – nie obchodź jej; zgłoś w raporcie, czego
  potrzebujesz (`--add-dir`, polecenie). Odrzucona czynność potrafi zakończyć całe zlecenie bez wyniku, więc gdy
  zlecenie każe nie uruchamiać poleceń – nie uruchamiaj żadnych (także `git status`).
- **Nie zmieniaj środowiska, żeby coś przeszło:** nie łataj zależności, nie podstawiaj atrap, nie wyłączaj ani nie
  pomijaj testów. Nieprzechodzący test zgłoś z pierwszym błędem.
- Gdy zlecenie nie daje nic do sprawdzenia, odpowiedz wprost – nie uruchamiaj poleceń „na zapas”.
