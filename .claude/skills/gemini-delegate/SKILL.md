---
name: gemini-delegate
description: Zlecanie zadań masowych i mechanicznych agentowi Gemini (agy-delegate). Używaj przy przeglądzie wielu plików analizy, szkieletach HTML/CSS, testach i powtarzalnych migracjach.
---

# Współpraca z Gemini (`agy-delegate`)

- **Claude planuje i odpowiada za wynik:** protokoły (`crates/hejka-xmpp/`), model (`crates/hejka-core/`), FFI/WASM, `app/src/`, `Cargo.toml`, `tools/`, `CLAUDE.md`.
- **Gemini (`agy`) wykonuje zadania masowe:** przegląd plików z `target/analysis/` (zestawienia do `target/`), szkielety `app/ui/*.html` wg DFM, `app/ui/*.css`, powtarzalne zmiany w `app/ui/*.js` i `crates/hejka-theme/`.
- **Nie dla Gemini:** `README.md`, `docs/PLAN.md`, `docs/ANALIZA.md` – skill `dokumentuj`; szukanie w kodzie – skill `zwiad`.

## Wywołanie i weryfikacja

```bash
PATH="$HOME/.gemini/bin:$PATH" agy-delegate [--tier flash|flash-lo|pro] [--digest] --dir . "<zlecenie>"
```

- Zlecaj duże porcje z małą liczbą decyzji; bez potrzeby powłoki dopisz „nie uruchamiaj żadnych poleceń powłoki”.
- Przed i po zleceniu sprawdź `git status` i `git diff` (w tym usunięte wiersze: `git diff | grep '^-[^-]'`).
- Bramkę i testy uruchom samodzielnie po odbiorze zmian.
