---
name: stage-workflow
description: Przebieg pracy nad etapem lub punktem docs/PLAN.md w Hejka IM – od podejrzenia AQQ-RS, przez implementację i wąskie testy, po dokumentację, bramkę i commit tylko własnych zmian. Używaj na początku każdego zadania z planu.
---

# Przebieg etapu planu

1. **Zakres:** `grep -n '^#' docs/PLAN.md`, przeczytaj tylko plik etapu `docs/plan/…` z odnośnika (starsze etapy: sekcję w `PLAN.md`).
   Nowy plan zmian zapisz punkt po punkcie w osobnym pliku etapu, w `PLAN.md` tylko nagłówek i odnośnik (skill `plan-docs`). Decyzje użytkownika
   z pamięci i z planu traktuj jako podjęte – nie pytaj ponownie.
2. **Wzór:** `rg` w `../AQQ-RS/` i przeczytaj, jak to zrobiono (tylko odczyt; więcej plików – skill `zwiad`); przy oknach AQQ – DFM/`.lng` (skill `aqq-analysis`).
3. **Stan drzewa:** `git status` – zanotuj cudze, niezacommitowane zmiany (równoległe sesje), żeby ich nie zabrać.
4. **Implementacja:** gotowe crate'y zamiast własnego kodu (zgodne z GPL-3.0, można dodawać bez pytania);
   nowe wejście (strofa, komenda Tauri, opcja) = walidacja + test (skill `tauri-ipc`).
5. **Wąskie testy:** `cargo check -p <crate>`, `cargo test -p <crate> <test>`; okna – jeden scenariusz
   przez skill `sprawdz-okno`; telefon – `phone-testing`. Maks. 3 próby naprawy tego samego błędu, potem stop i opis.
6. **Dokumentacja** (większa zmiana – skill `dokumentuj`, wynik przejrzyj w `git diff`): status punktu w pliku etapu i znak etapu w `docs/PLAN.md` (✅/◐/☐/✖) + opis w `docs/ANALIZA.md`; API wtyczek → `../Hejka-IM-SDK/docs/WTYCZKI.md` + jego `tools/sdk-site.py` (osobny commit w SDK).
7. **Bramka raz na końcu:** `tools/gate.sh` → `GATE OK`.
8. **Commit** (skill `build-release`, sekcja Commity): po angielsku, `Stage <n>: …`, tylko własne pliki i fragmenty
   (`git diff <plik>` przy wspólnych dokumentach). Przy przebiegu kilku etapów – commit między etapami bez pytania.
