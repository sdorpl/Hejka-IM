# Hejka IM

Komunikator Jabber/XMPP w Ruście, wzorowany na AQQ 3.0. Funkcje są odwzorowane 1:1 w zachowaniu, wygląd ma własne
grafiki. Działa na Linuksie, Windows i Androidzie (Tauri 2). Inne sieci – jako dodatki (wtyczki WebAssembly): Gadu-Gadu
(protokół GG 11, `../Hejka-GG`), Discord (`../Hejka-Discord`), IRC (`../Hejka-IRC`); wysyłka plików przez Gofile
(`../Hejka-IM-Gofile`). Autorzy dodatków: `docs/DODATKI.md` (format paczek, skórki) i Hejka-IM-SDK (API wtyczek).
Strona projektu: https://hejka-im.github.io/.
Licencja: GPL-3.0-or-later (`LICENSE`). Szyfrowanie OMEMO korzysta z libsignal (AGPL-3.0-only), więc program
w całości podlega warunkom AGPL-3.0 (GPL-3.0 §13 pozwala na takie połączenie).

Stan prac i kolejność etapów: `docs/PLAN.md`; ustalenia o zachowaniu okien: `docs/ANALIZA.md`.

## Instalacja

Paczki są w wydaniach na GitHubie (https://github.com/sdorpl/Hejka-IM/releases):

- **Debian, Ubuntu, Mint:** `sudo apt install ./hejka-im_<wersja>_amd64.deb`
- **Fedora (i inne dystrybucje z RPM):** `sudo dnf install ./hejka-im-<wersja>-1.x86_64.rpm`
- **Inne Linuksy:** `Hejka-IM_<wersja>_amd64.AppImage` (`chmod +x`, uruchomienie bez instalacji) albo archiwum
  `hejka-im-<wersja>-linux-x86_64.tar.gz`. AppImage sam wyłącza renderowanie WebKitGTK przez DMA-BUF
  (`WEBKIT_DISABLE_DMABUF_RENDERER=1`, gdy zmienna nie jest ustawiona) – bez tego okna potrafiły się zacinać.
- **Windows:** instalator `hejka-im-<wersja>-windows-x86_64-setup.exe` albo `.zip`.
- **Android:** APK `_arm` (telefony) albo `_x86_64` (emulator).

## Budowa

Wymagania (Linux): Rust ≥ 1.88, WebKitGTK 4.1 i biblioteki Tauri 2 (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
`librsvg2-dev`, do ikony w zasobniku `libayatana-appindicator3-dev`, do rozmów audio GStreamer z `webrtcbin` –
`libgstreamer1.0-dev`, `libgstreamer-plugins-base1.0-dev`, `libgstreamer-plugins-bad1.0-dev`; powiązanie adresów `xmpp:` korzysta
z `xdg-mime`), opcjonalnie `tauri-cli` (`cargo install tauri-cli`).

```bash
cargo build --release -p hejka-app     # program: target/release/hejka-im
cargo test                             # testy rdzenia i aplikacji
tools/screenshots.sh                   # test okna na Xvfb, zrzuty w target/screenshots/
tools/skin-previews.sh                 # zrzuty podglądu skórek (docs/przyklady/*/podglad/)
tools/build-site.sh                    # witryna hejka-im.github.io (site/ + poradnik skórek + SDK) do target/site/
python3 -I tools/icon-sheet.py         # arkusz ikon wbudowanych do oceny (target/screenshots/ikony.html)
```

Pakiety dla Linuksa – całość od bramki do testu okna:

```bash
tools/build-linux.sh [--install] [--skip-gate] [--skip-test] [--no-appimage] [--no-rpm]
```

Wynik w `target/dist/`: `hejka-im_<wersja>_amd64.deb`, archiwum `hejka-im-<wersja>-linux-x86_64.tar.gz`
`Hejka-IM_<wersja>_amd64.AppImage` i `hejka-im-<wersja>-1.x86_64.rpm` dla Fedory (AppImage i RPM wymagają
`tauri-cli`; przy pierwszej budowie pakowacz pobiera `linuxdeploy`; RPM powstaje bez `rpmbuild`). `--install` kopiuje program, wpis menu i ikonę do `~/.local` (bez sudo).

Windows x86_64 – kompilacja skrośna na Linuksie: `tools/build-windows.sh` (`cargo-xwin`, LLVM: `clang`,
`llvm-ar`, `makensis` z pakietu `nsis`); wynik `target/dist/hejka-im-<wersja>-windows-x86_64.zip` z jednym
`hejka-im.exe` (wymaga WebView2 Runtime, obecnego w Windows 10 i 11) i instalator NSIS
`hejka-im-<wersja>-windows-x86_64-setup.exe` (doinstaluje WebView2, gdy go brak; `--no-installer` – bez niego). Na Windows w wyglądzie systemowym okna mogą mieć
przezroczystość Fluent (Mica, Acrylic, Mica Alt).

Dodatek „Sieć GG” (wtyczka WASM) ma **osobne repozytorium** `Hejka-GG` (obok tego, w `../Hejka-GG`; opis
i budowa – jego `README.md`). `tools/build-gg.sh [paczka.hjk]` buduje z niego paczkę (domyślnie
`target/release/gg.hjk`) i serwer testowy GG do `target/release/` (wymaga
`rustup target add wasm32-unknown-unknown`; inne miejsce repozytorium – `HEJKA_GG_DIR`). Paczkę instaluje się
jak każdy dodatek (otwarcie pliku `.hjk` albo „Dodatki…”), konto GG – w oknie „Nowe konto”, „Sieć: GG”.

Dodatek „Sieć IRC” – tak samo, w repozytorium `Hejka-IRC` (`../Hejka-IRC`, opis – jego `README.md`):
`tools/build-irc.sh [paczka.hjk]` buduje paczkę (domyślnie `target/release/irc.hjk`) i serwer testowy IRC
(inne miejsce repozytorium – `HEJKA_IRC_DIR`); konto – „Sieć: IRC”, login to nick.

Android (APK, AAB) – `tools/build-android.sh [--debug] [--target aarch64]`; narzędzia, podpis i ograniczenia
w `packaging/android/README.md`.

Serwer testowy XMPP (bez TLS, tylko 127.0.0.1; domyślnie konta `jan`/`jan` i `ola`/`ola` w domenie
`hejka.test`):

```bash
cargo run -p hejka-xmpp --features testserver --bin hejka-xmpp-testserver -- [--port 15222]
```

Serwer testowy GG (bez TLS, tylko 127.0.0.1; numer `1234`, hasło `tajne`, kontakty 555 i 777 – „Bot Echo”
odpowiada na wiadomości) – z repozytorium `Hejka-GG` (`hejka-gg-testserver [adres:port]`, domyślnie
`127.0.0.1:18074`); w koncie GG wpisz go jako serwer i port.

Test okna wymaga `xvfb-run`, `xwininfo`, ImageMagick i `libXtst`. Działa na osobnym katalogu danych i łączy się
z serwerami testowymi (obok `hejka-im` muszą leżeć `hejka-xmpp-testserver`, a dla scenariusza „gg” –
`hejka-gg-testserver` i paczka `gg.hjk` z `tools/build-gg.sh`; bez nich scenariusz GG jest pomijany), np.:

```bash
cargo build --release -p hejka-app && cargo build --release -p hejka-xmpp --features testserver --bin hejka-xmpp-testserver
tools/build-gg.sh            # target/release/gg.hjk i hejka-gg-testserver z ../Hejka-GG
tools/screenshots.sh target/release/hejka-im
```

## Budowa kodu

- `crates/hejka-core`: model danych, konta, kontakty, ustawienia, zapis atomowy plików.
- `crates/hejka-theme`: dodatki – skórki, zestawy emotikon i dźwięków, wtyczki (opis i skrypt), paczki `.hjk`
  (odczyt ZIP z limitami, instalacja atomowa). Format dla autorów: `docs/DODATKI.md` (skórki, emotikony, dźwięki; przykłady
  w `docs/przyklady/`, strona `docs/index.html`). Wtyczki – **osobne repozytorium SDK** `Hejka-IM-SDK`
  (https://github.com/sdorpl/Hejka-IM-SDK, lokalnie `../Hejka-IM-SDK`): opis API `docs/WTYCZKI.md`, strona
  `docs/sdk.html`, przykłady wtyczek JS i WASM w `examples/` – do pisania wtyczek nie trzeba kodu programu.
  Części wspólne (narzędzie paczek, „Przekaźnik”, wersja programu i API) odświeża w SDK
  `python3 -I tools/sync-sdk.py`; bramka sprawdza zgodność (`--check`).
- Wtyczki działają w Web Workerach okna listy (`app/ui/plugins.js`), akcje sprawdza i wykonuje rdzeń
  (`app/src/plugins.rs`); `hejka-im --bez-wtyczek` uruchamia program bez wtyczek.
- `crates/hejka-wasm`: wykonawca wtyczek protokołowych WASM (`wasmi`, limity pamięci i czasu) i sesja konta
  innej sieci (API 1 i 2) – gniazda TCP/TLS tylko do adresów z opisu wtyczki, HTTPS tylko do hostów
  `plugin.http` (SDK, `docs/WTYCZKI.md` § „Wtyczki protokołowe”).
- `crates/hejka-net-demo`: wtyczka protokołowa „Przekaźnik” (Rust → WASM) – moduł testów hosta `hejka-wasm`
  (API 1 i 2); wersja dla autorów wtyczek – `examples/przekaznik` w SDK. Prawdziwa sieć – dodatek GG w repozytorium `Hejka-GG`.
- `crates/hejka-xmpp`: połączenie Jabber/XMPP (`tokio-xmpp`; własny łącznik TLS z obsługą proxy HTTP/SOCKS
  i zaufanych certyfikatów), usługi (przeglądarka usług, wyszukiwanie, transporty, zmiana hasła) i serwer
  testowy.
- `app`: aplikacja Tauri. `src/` – stan (`state.rs` ustawienia i konta, `model.rs` lista, połączenia i rozmowy),
  komendy (`commands.rs`, `net.rs`); `ui/` – okna w HTML/CSS/JS (lista `index.html`, rozmowy `chat.html`,
  ustawienia `settings.html`, wspólne `common.js` i formularze z serwera `forms.js`; okna usług – `disco`,
  `search`, `register`, `favorites`, certyfikat `cert`, dymek `popup`).
- `packaging`: wpis menu dla Linuksa i pliki budowy na Androida.
- `tools`: budowa pakietów (`build-linux.sh`, `build-android.sh`, dodatki GG i IRC z `../Hejka-GG` i `../Hejka-IRC` – `build-gg.sh`, `build-irc.sh`) i narzędzia pomocnicze (test okna, synchronizacja `AGENTS.md`, pakowanie dodatku
  `pack-addon.py <katalog> <paczka.hjk>`, drugi klient do testu okna `xmpp-peer.py` – tylko serwer testowy).

## Dane użytkownika

Ustawienia i konta są w katalogu danych systemu (Linux: `~/.local/share/hejka-im/`). Pliki to `settings.json`,
`accounts.json`, `notes.json` (wlepki centrum akcji), `news.json` (źródła powiadomień: kanały RSS/Atom i skrzynki
IMAP) i `secrets.json`. Ostatni zawiera hasła kont, proxy i skrzynek pocztowych i jest
czytelny tylko dla właściciela. Zmienna `HEJKA_DATA_DIR` (ścieżka bezwzględna) wskazuje inny katalog, co służy
do testów. Dodatki leżą w `addons/`
(`skins/`, `emoticons/`, `sounds/`, `plugins/`), stan wtyczek – w `plugins.json`. Paczkę `.hjk` instaluje się z menu Program → „Zainstaluj dodatek z pliku…”,
upuszczając ją na okno albo podając przy uruchomieniu (`hejka-im paczka.hjk`). Uszkodzony plik jest odkładany
obok jako `*.uszkodzony-N`, a program startuje z wartościami domyślnymi.
