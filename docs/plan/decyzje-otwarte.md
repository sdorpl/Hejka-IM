# Otwarte decyzje (użytkownika)

Spis etapów: [PLAN.md](../PLAN.md)

- ✅ Szyfrowanie OMEMO (2026-12-19): libsignal (signalapp, AGPL-3.0-only) w wydaniu v0.74.1 – zgodność
  z Conversations, Gajimem i Dino (OMEMO 0.3 = format Signal z X3DH). Program z OMEMO podlega warunkom AGPL-3.0
  (GPL-3.0 §13). Odrzucone: `vodozemac` (Olm/Megolm z Matriksa – niezgodny z OMEMO), własne OMEMO 2 i 0.3.

- ✅ Model wtyczek (2026-12-07): wtyczki JS w Web Workerze teraz, WASM później. API (zdarzenia, akcje,
  uprawnienia, wersjonowany protokół wiadomości) jest niezależne od wykonawcy, żeby wykonawca WASM w rdzeniu
  obsłużył te same wtyczki. Odrzucone: natywne `.so`/`.dll` z C ABI (bez Androida, bez piaskownicy).
- ✅ Zależności etapu 0 zatwierdzone 2026-12-06 („zacznij etap 0”, zestaw jak w AQQ-RS): `tauri` 2, `tauri-build`,
  `serde`, `serde_json`, `tokio`, `tokio-xmpp` 6, `xmpp-parsers`, `tokio-rustls`/`rustls-native-certs`/`ring`,
  `sasl`, `base64`, `futures`, `chrono`, `tauri-plugin-notification`. Poza listą (decyzje użytkownika
  2026-12-06): `flate2` (paczki `.hjk`), funkcja `tray-icon` Tauri (zasobnik), `tauri-plugin-opener` (adresy
  w przeglądarce); 2026-12-07: `png` 0.18 (MIT/Apache-2.0, bez funkcji domyślnych) – dekoder i koder PNG do
  kolorystyki skórek; ta sama wersja była już w drzewie zależności przez Tauri (`tray-icon`), więc żadna nowa
  skrzynka nie doszła.
- ✅ Grafiki interfejsu (2026-12-07): Standard „2.6-modern” w AQQ-RS zawiera grafiki AQQ, których nie wolno
  rozpowszechniać – do Hejki nie trafiły. Skórka wbudowana rysuje wszystko w CSS (stany – kolorowe kropki,
  awatar – własny znak), ikona programu jest własna (`app/icons/src/make_icon.py`), emotki – znaki Unicode,
  dźwięki – tony syntezowane.
- ✅ Ikony (2026-12-07): akcje (menu, pasek rozmowy, komunikaty) i pulpit Ustawień 32 px – **Phosphor Icons,
  wersja Duotone** (MIT, https://github.com/phosphor-icons/core; do repo tylko użyte pliki SVG z licencją
  i źródłem); stany – **własne**, rysowane na wzór ikon stanów kompozycji Standard AQQ 3.0 (kształt i kolor jako
  wzór, bez kopiowania grafik AQQ). Odrzucone: Remix Icon (licencja niejasna od 2026), kolorowe Fluent
  (wycofywane), Papirus (kolory wpisane na stałe – bez skórki i kolorystyki).
  **Zmiana 2026-12-26 (od 0.9.34):** akcje na kolorowe **Flat Color Icons** (MIT), brakujące – własne w tym stylu;
  Phosphor tylko jako jednobarwne znaki na kolorowym tle ([05c](05c-ikony-skorek.md), punkt G).
- ✅ Szablony HTML w skórkach (2026-12-07; zmienia decyzję 2026-12-06): skórka może podać szablony części okien
  jak kompozycje AQQ – własne znaczniki `{{…}}`, zdarzenia jako `data-hk-action`, bez skryptów, z walidacją
  w `hejka-theme` (etap 5b, „Szablony HTML”). Format skórek nadal własny, bez zgodności z kompozycjami AQQ.
- ✅ Gadu-Gadu (2026-12-08): **dodatek**, nie protokół w rdzeniu; wzór – wtyczka sieci GG wbudowana w AQQ 3.0
  (`GGNet.dll`, protokół GG 11, przedstawia się jako „Gadu-Gadu Client build 11.0.26.8983”). Gotowej implementacji
  GG w Ruście nie ma (skrzynka `gadu` to coś innego, libgadu – C na LGPL-2.1), więc protokół jest napisany od nowa
  (od 2026-12-09 w osobnym repozytorium `Hejka-GG`, wcześniej `crates/hejka-gg`), z libgadu tylko jako opisem formatu pakietów (do czytania, kod nieprzenoszony). Wykonawca
  – **WASM w rdzeniu na `wasmi`** (wariant A; zależność zatwierdzona 2026-12-08: czysty Rust, interpreter, działa
  na Androidzie; `wasmtime` odrzucony – JIT, cięższy i bez gwarancji na Androidzie).
- ◐ XMPP ponad AQQ (etap 8b, części B–E): zakres przyjęty 2026-12-08 (rozszerzenia wiadomości z części D – każde
  z opcją wyłączenia, domyślnie wyłączone); powiadomienia na Androidzie rozstrzygnięte 2026-12-09 (UnifiedPush,
  zapasowo FCM, bez push – usługa w tle; bramka serwera, a bez niej publiczna; zależności zatwierdzone – opis
  w części B); zależność OMEMO rozstrzygnięta 2026-12-19 – libsignal (AGPL-3.0, opis w części E).
- ✅ Nieprzeczytane i ostatnie rozmowy (etap 11, 2026-12-08): zamknięcie zakładki oglądanej choć raz =
  przeczytane, zamkniętej bez oglądania – nie; widok „Powiadomienia” na pasku widoków (centrum powiadomień)
  z licznikiem nieodczytanych zdarzeń; na Androidzie widok startowy – Powiadomienia.
