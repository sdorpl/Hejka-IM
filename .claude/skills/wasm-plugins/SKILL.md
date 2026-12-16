---
name: wasm-plugins
description: Praca nad hostem wtyczek WASM (crates/hejka-wasm/) oraz budowaniem wtyczek GG/IRC/EMLAN. Używaj przy zmianach w API wtyczek i skryptach build-*.sh.
---

# Wtyczki WASM (`hejka-wasm`)

- **Testy hosta wtyczek:**
  ```bash
  cargo test -p hejka-wasm
  ```
  *(W `Cargo.toml` `wasmi` ma `opt-level = 3` w profilu `dev`, żeby testy nie trwały minut).*
- **Budowanie i pakowanie wtyczek:**
  - `tools/build-gg.sh`
  - `tools/build-irc.sh`
  - `tools/build-emlan.sh`
  - `tools/pack-addon.py`
- **Zasady:**
  - Wtyczki mają działać na każdej platformie (w tym Android).
  - Błąd lub panika wtyczki nie może zamykać okna ani połączenia aplikacji.
  - Każda wiadomość mostu WASM przechodzi walidację na granicy danych.
