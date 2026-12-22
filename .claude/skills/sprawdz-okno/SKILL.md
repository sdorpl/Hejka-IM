---
name: sprawdz-okno
description: Sprawdzenie okna Hejka IM na zrzutach przez tańszy model; zwraca opis i ścieżki PNG zamiast obrazów. Używaj po zmianie w app/ui/, komendzie Tauri lub hejka-theme. W argumentach podaj scenariusz, co się zmieniło i czego oczekujesz.
argument-hint: <scenariusz> <co się zmieniło i czego oczekuję>
context: fork
agent: tester-okien
model: sonnet
background: false
---

Sprawdź okno według zlecenia (scenariusz, zmiana, oczekiwania):

$ARGUMENTS

Gdy nie podano scenariusza, wybierz jeden pasujący z `tools/screenshots.sh --list` i napisz który.
Gdy nie podano oczekiwań, wywnioskuj je z `git diff -- app/ui app/src crates/hejka-theme` i wypisz.
