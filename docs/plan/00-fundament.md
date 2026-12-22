# Etap 0 – fundament ✅

Spis etapów: [PLAN.md](../PLAN.md)

- ✅ Workspace Cargo: `app` (`hejka-app`, Tauri 2, program `hejka-im`), `crates/hejka-core`, `crates/hejka-xmpp`.
  `hejka-theme` powstanie razem z pierwszym kodem, który go potrzebuje (etap 5).
- ✅ Katalog danych (`HEJKA_DATA_DIR` do testów), zapis atomowy (plik tymczasowy, `fsync`, `rename`, `fsync`
  katalogu). Uszkodzony albo za duży plik jest odkładany jako `*.uszkodzony-N` i zostają wartości domyślne. Plik
  nieodczytany z powodu błędu systemu plików jest chroniony przed zapisem.
- ✅ Model wielu kont (`accounts.json`, limit 32, stały identyfikator, walidacja JID, zasobu, hosta i portu) oraz
  hasła osobno (`secrets.json`, `0600`, `Debug` maskuje).
- ✅ Ustawienia (`settings.json`) z poprawianiem wartości z pliku. Rozmiar i położenie okna listy są zapamiętywane
  przy zamykaniu.
- ✅ Most UI ↔ rdzeń: komendy Tauri (`commands.rs`, `net.rs`), nieznane pola odrzucane, logika w `state.rs`
  z testami. UI tylko przez `textContent`, CSP bez skryptów inline.
- ✅ Okno listy (wygląd według Standard „2.6-modern”, własne grafiki i ikona `app/icons/src/make_icon.py`): menu
  Program/Kontakty/Pomoc, karta „Ja”, pusta lista z „Dodaj konto”, okno nowego konta, „O programie”, pasek stanu,
  komunikaty o uszkodzonych plikach.
- ✅ `tools/screenshots.sh` + `tools/xtest.py`: test okna na Xvfb (dodanie konta, hasło tylko w `secrets.json`).
- ✅ `hejka-xmpp`: połączenie jednego konta jako zadanie tokio (polecenia → zdarzenia). Łączenie jest własne
  (`connect.rs`), bo domyślne w `tokio-xmpp` 6 ponawia bez końca i nie podaje przyczyny. Własne zgłasza
  „łączę” i „ponawiam za N s (powód)” z czekaniem 1 s … 60 s i limitem 30 s na próbę, a po odrzuceniu hasła
  kończy bez ponawiania. STARTTLS, Direct TLS albo bez szyfrowania (tylko serwer lokalny). Lista kontaktów,
  zmiany listy (tylko od własnego serwera), obecność z opisem, wiadomości, ping. Dane z sieci są oczyszczane
  (`hejka-core::contact`: limity długości, znaki sterujące, najwyżej 10 000 kontaktów, 64 KiB treści).
  Autoryzacje, własne zasoby, czaty grupowe – etap 1 i dalej.
- ✅ Serwer testowy (`hejka-xmpp` z cechą `testserver`, program `hejka-xmpp-testserver`): SASL PLAIN, wiązanie
  zasobu, lista, obecność, wiadomości, `inject` do testów granicy danych. Testy integracyjne
  `crates/hejka-xmpp/tests/session.rs`.
- ✅ Połączenie w aplikacji (komendy, stan konta w oknie) – zrobione w etapie 1.
- ✅ `tools/build-linux.sh` (na podstawie AQQ-RS): wymagania, zgodność wersji `Cargo.toml` i `tauri.conf.json`,
  bramka, wydanie, pakiety w `target/dist/` (`.deb`, `.tar.gz` z `bin`/`share`, AppImage przez pakowacz Tauri –
  z GStreamerem i jego wtyczkami oraz próbą uruchomienia paczki pod Xvfb od 2026-12-13; RPM dla Fedory
  `hejka-im-<wersja>-1.x86_64.rpm` przez pakowacz Tauri od 2026-12-19 – zależności `webkit2gtk4.1`, `gtk3`,
  zasobnik, GStreamer, zalecane `gtk-layer-shell` i wtyczki rozmów; także w wydaniu na GitHubie), test okna,
  `--install` do `~/.local`. AppImage (2026-12-19): program uruchomiony z AppImage (zmienna `APPIMAGE`) ustawia
  przy starcie `WEBKIT_DISABLE_DMABUF_RENDERER=1`, gdy użytkownik jej nie ustawił – naprawia zacinanie okien
  (`.deb`, `.rpm`, `.tar.gz` bez zmian). Wpis menu `packaging/linux/hejka-im.desktop` (bez przejmowania adresów
  `xmpp:` – to robi Ustawienia → Powiązania). AppImage z aktualizacją zsync (2026-12-21): informacja
  `gh-releases-zsync|sdorpl|Hejka-IM|latest|Hejka-IM_*_amd64.AppImage.zsync` w paczce (`LDAI_UPDATE_INFORMATION`,
  inne źródło – `HEJKA_APPIMAGE_UPDATE`) i plik `.zsync` obok (`zsyncmake`, w wydaniu na GitHubie) – AppImageUpdate,
  Gear Lever i podobne aktualizują program, pobierając tylko zmienione bloki.
- ✅ `tools/build-android.sh` (APK/AAB, debug/release, wybór architektur, podpis wydania spoza repo):
  `app/gen/android` generowany i poprawiany przez skrypt (uprawnienia `ACCESS_NETWORK_STATE`,
  `POST_NOTIFICATIONS`, ikona z `app/icons/android`). `app/src/platform.rs` – wywołania okien tylko dla komputerów
  i urzędy certyfikacji Androida dla TLS. Sprawdzone 2026-12-07 na emulatorze (Android 16, x86_64): program
  startuje z listą kontaktów i oknem nowego konta. Opis: `packaging/android/README.md`.
