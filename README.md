# Hejka IM

Komunikator Jabber/XMPP w Ruście, wzorowany na AQQ 3.0. Funkcje są odwzorowane 1:1 w zachowaniu, wygląd ma własne
grafiki. Działa na Linuksie, Windows i Androidzie (Tauri 2). Gadu-Gadu jest planowane po osiągnięciu pełnego XMPP.
Licencja: GPL-3.0-or-later (`LICENSE`).

Stan prac i kolejność etapów: `docs/PLAN.md`; ustalenia o zachowaniu okien: `docs/ANALIZA.md`.

## Budowa

Wymagania (Linux): Rust ≥ 1.88, WebKitGTK 4.1 i biblioteki Tauri 2 (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
`librsvg2-dev`, do ikony w zasobniku `libayatana-appindicator3-dev`; powiązanie adresów `xmpp:` korzysta
z `xdg-mime`), opcjonalnie `tauri-cli` (`cargo install tauri-cli`).

```bash
cargo build --release -p hejka-app     # program: target/release/hejka-im
cargo test                             # testy rdzenia i aplikacji
tools/screenshots.sh                   # test okna na Xvfb, zrzuty w target/screenshots/
tools/skin-previews.sh                 # zrzuty podglądu skórek (docs/przyklady/*/podglad/)
python3 -I tools/icon-sheet.py         # arkusz ikon wbudowanych do oceny (target/screenshots/ikony.html)
```

Pakiety dla Linuksa – całość od bramki do testu okna:

```bash
tools/build-linux.sh [--install] [--skip-gate] [--skip-test] [--no-appimage]
```

Wynik w `target/dist/`: `hejka-im_<wersja>_amd64.deb`, archiwum `hejka-im-<wersja>-linux-x86_64.tar.gz`
i `Hejka-IM_<wersja>_amd64.AppImage` (AppImage wymaga `tauri-cli`; przy pierwszej budowie pakowacz pobiera
`linuxdeploy`). `--install` kopiuje program, wpis menu i ikonę do `~/.local` (bez sudo).

Windows x86_64 – kompilacja skrośna na Linuksie: `tools/build-windows.sh` (`cargo-xwin`, LLVM: `clang`,
`llvm-ar`); wynik `target/dist/hejka-im-<wersja>-windows-x86_64.zip` z jednym `hejka-im.exe` bez
instalatora (wymaga WebView2 Runtime, obecnego w Windows 10 i 11). Na Windows w wyglądzie systemowym okna mogą mieć
przezroczystość Fluent (Mica, Acrylic, Mica Alt).

Android (APK, AAB) – `tools/build-android.sh [--debug] [--target aarch64]`; narzędzia, podpis i ograniczenia
w `packaging/android/README.md`.

Serwer testowy XMPP (bez TLS, tylko 127.0.0.1; domyślnie konta `jan`/`jan` i `ola`/`ola` w domenie
`hejka.test`):

```bash
cargo run -p hejka-xmpp --features testserver --bin hejka-xmpp-testserver -- [--port 15222]
```

Test okna wymaga `xvfb-run`, `xwininfo`, ImageMagick i `libXtst`. Działa na osobnym katalogu danych i łączy się
z serwerem testowym (program `hejka-xmpp-testserver` musi leżeć obok `hejka-im`), np. na wersji debug:

```bash
cargo build -p hejka-app && cargo build -p hejka-xmpp --features testserver --bin hejka-xmpp-testserver
tools/screenshots.sh target/debug/hejka-im
```

## Budowa kodu

- `crates/hejka-core`: model danych, konta, kontakty, ustawienia, zapis atomowy plików.
- `crates/hejka-theme`: dodatki – skórki, zestawy emotikon i dźwięków, wtyczki (opis i skrypt), paczki `.hjk`
  (odczyt ZIP z limitami, instalacja atomowa). Format dla autorów: `docs/DODATKI.md`, wtyczki – `docs/WTYCZKI.md`,
  przykłady w `docs/przyklady/`.
- Wtyczki działają w Web Workerach okna listy (`app/ui/plugins.js`), akcje sprawdza i wykonuje rdzeń
  (`app/src/plugins.rs`); `hejka-im --bez-wtyczek` uruchamia program bez wtyczek.
- `crates/hejka-xmpp`: połączenie Jabber/XMPP (`tokio-xmpp`; własny łącznik TLS z obsługą proxy HTTP/SOCKS
  i zaufanych certyfikatów), usługi (przeglądarka usług, wyszukiwanie, transporty, zmiana hasła) i serwer
  testowy.
- `app`: aplikacja Tauri. `src/` – stan (`state.rs` ustawienia i konta, `model.rs` lista, połączenia i rozmowy),
  komendy (`commands.rs`, `net.rs`); `ui/` – okna w HTML/CSS/JS (lista `index.html`, rozmowy `chat.html`,
  ustawienia `settings.html`, wspólne `common.js` i formularze z serwera `forms.js`; okna usług – `disco`,
  `search`, `register`, `favorites`, certyfikat `cert`, dymek `popup`).
- `packaging`: wpis menu dla Linuksa i pliki budowy na Androida.
- `tools`: budowa pakietów (`build-linux.sh`, `build-android.sh`) i narzędzia pomocnicze (test okna, synchronizacja `AGENTS.md`, pakowanie dodatku
  `pack-addon.py <katalog> <paczka.hjk>`, drugi klient do testu okna `xmpp-peer.py` – tylko serwer testowy).

## Dane użytkownika

Ustawienia i konta są w katalogu danych systemu (Linux: `~/.local/share/hejka-im/`). Pliki to `settings.json`,
`accounts.json`, `notes.json` (wlepki centrum akcji) i `secrets.json`. Ostatni zawiera hasła kont i proxy i jest
czytelny tylko dla właściciela. Zmienna `HEJKA_DATA_DIR` (ścieżka bezwzględna) wskazuje inny katalog, co służy
do testów. Dodatki leżą w `addons/`
(`skins/`, `emoticons/`, `sounds/`, `plugins/`), stan wtyczek – w `plugins.json`. Paczkę `.hjk` instaluje się z menu Program → „Zainstaluj dodatek z pliku…”,
upuszczając ją na okno albo podając przy uruchomieniu (`hejka-im paczka.hjk`). Uszkodzony plik jest odkładany
obok jako `*.uszkodzony-N`, a program startuje z wartościami domyślnymi.
