---
name: aqq-analysis
description: Analiza wzorca AQQ 3.0.2.82 z ../AQQ-RS/target/analysis/ (DFM, .lng) oraz przez REA/Ghidrę, a także podglądanie, jak funkcję zrobiono w kodzie ../AQQ-RS. Używaj przy odwzorowywaniu okien i funkcji AQQ.
---

# Analiza wzorca AQQ

0. **Najpierw kod AQQ-RS:** przed napisaniem funkcji znajdź (`rg`) i przeczytaj, jak zrobiono ją w `../AQQ-RS/`
   (kod Rust, pliki UI, serwer testowy, testy) i wzoruj się na nim. Tylko odczyt – bez obowiązku kopiowania
   i bez opisywania różnic. Przenosić wolno wyłącznie kod własny AQQ-RS (MIT), nigdy kod zdekompilowany.
1. **Materiały bazowe** są w `../AQQ-RS/target/analysis/` (nie kopiuj ich do tego repo):
   - Formularze AQQ 3.0: `../AQQ-RS/target/analysis/aqq3/dfm/`
   - Teksty i kompozycje: `../AQQ-RS/target/analysis/aqq3/inst/`
2. **Szukaj przez `rg`/`grep`**, nie czytaj całych plików DFM ani `.lng`.
3. **Nowa analiza `AQQ.exe` (REA / Ghidra):**
   - Serwer MCP `rea` (rejestracja lokalna: `claude mcp add --scope local`), działa na projekcie `target/analysis/ghidra-proj/aqq.gpr` i binarce `target/analysis/bin/AQQ.exe` (AQQ 2.6).
   - Opieraj wnioski wyłącznie na dowodach z narzędzi, nie zgaduj.
   - Wnioski opisuj własnymi słowami w `docs/ANALIZA.md`, surowe wyjścia zapisuj w `target/analysis/`.
4. **Zasada 1:1:** analiza -> implementacja -> test w oknie -> aktualizacja `docs/PLAN.md` (pełny przebieg: skill `stage-workflow`).
