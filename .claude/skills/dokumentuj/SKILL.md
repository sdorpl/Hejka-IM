---
name: dokumentuj
description: Aktualizacja docs/PLAN.md, docs/plan/, docs/ANALIZA.md, README.md i dokumentacji SDK przez tańszy model na podstawie diffu. Używaj po większej zmianie zachowania. W argumentach podaj zakres (commit lub pliki), etap planu, decyzje z powodami i co sprawdzono. Status w jednym wierszu popraw sam.
argument-hint: <commit lub zakres> <etap, decyzje, co sprawdzono>
context: fork
agent: dokumentalista
model: sonnet
background: false
---

Zaktualizuj dokumentację według zlecenia:

$ARGUMENTS

Gdy nie podano zakresu, weź niezacommitowane zmiany; jeśli widać w nich kilka niezależnych prac,
opisz tylko tę pasującą do zlecenia, a resztę wymień w odpowiedzi.
