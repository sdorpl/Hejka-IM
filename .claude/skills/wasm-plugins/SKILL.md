---
name: wasm-plugins
description: Praca nad hostem wtyczek (WASM w crates/hejka-wasm/, JS w Web Workerze), API wtyczek i budowaniem dodatków GG/IRC/EMLAN/Discord. Używaj przy zmianach w API wtyczek i skryptach build-*.sh.
---

# Wtyczki (`hejka-wasm`, API wtyczek)

- **Testy hosta wtyczek:**
  ```bash
  cargo test -p hejka-wasm <nazwa_testu>
  ```
  *(W `Cargo.toml` `wasmi` ma `opt-level = 3` w profilu `dev`, żeby testy nie trwały minut).*
- **Dodatki sieci żyją w osobnych repozytoriach** (budowane do wspólnego `target/`):
  - GG: `../Hejka-GG` (na `../libgadu-rs`) – `tools/build-gg.sh` (`HEJKA_GG_DIR` zmienia ścieżkę; buduje też `hejka-gg-testserver`).
  - IRC: `../Hejka-IRC` – `tools/build-irc.sh`; EMLAN: `tools/build-emlan.sh`.
  - Discord: `../Hejka-Discord` (na `../libdiscord-rs`).
  - Budowa dodatku podbija jego `Cargo.lock` do wersji Hejka IM – cofnij tę zmianę w repo dodatku.
  - Pakowanie i wydanie dodatku: skill `addon-release`.
- **Wtyczka testowa „Przekaźnik”:** `crates/hejka-net-demo` + serwer `tools/relay-peer.py` (scenariusze w `tools/screenshots.sh`).
- **Zmiana API:** opis w `../Hejka-IM-SDK/docs/WTYCZKI.md`, potem tam `python3 -I tools/sdk-site.py` (→ `docs/sdk.html`); przykłady wtyczek – `../Hejka-IM-SDK/examples/` (test `hejka-theme` `sdk_plugin_examples_install_and_load`). Zmiana `crates/hejka-net-demo`, `tools/pack-addon.py`,
  wersji programu albo `plugin::API` → `python3 -I tools/sync-sdk.py` i commit w SDK (bramka sprawdza `--check`).
  Nowe pola/akcje są rozpoznawalne po `host.version` w zdarzeniu `start` – wpisz, od której wersji programu działają.
- **Zasady:**
  - Wtyczki mają działać na każdej platformie (w tym Android); API niezależne od sposobu uruchamiania (JS/WASM).
  - Błąd lub panika wtyczki nie może zamykać okna ani połączenia aplikacji.
  - Każda wiadomość mostu wtyczki przechodzi walidację na granicy danych (+ test).
