---
name: build-release
description: Budowanie paczek dla Linux, Android i Windows oraz zasady commitowania w Hejka IM. Używaj przy wydaniach, pakowaniu i commitach.
---

# Budowanie i wydania

## Przed wydaniem

- Wersja zgodna w `Cargo.toml` (`[workspace.package].version`) i `app/tauri.conf.json`.
- Po podbiciu wersji: `python3 -I tools/sync-sdk.py` (wersja programu w SDK) i commit w `../Hejka-IM-SDK`.
- Buduj z czystego drzewa. Gdy w głównym drzewie są cudze, niezacommitowane zmiany – osobny worktree
  (np. `/srv/build/hejka-wt-<wersja>`, `target` jako dowiązanie do wspólnego katalogu budowy); świeży worktree
  nie ma wygenerowanych plików `app/gen/android` – skopiuj je z głównego drzewa.

## Komendy budowania

- **Binarka Linux (release):**
  ```bash
  cargo build --release -p hejka-app   # wynik: target/release/hejka-im
  ```
- **Paczki Linux (deb, rpm, tar.gz, AppImage w `target/dist/`):**
  ```bash
  tools/build-linux.sh [--install] [--skip-gate] [--skip-test] [--full-test] [--no-appimage] [--no-rpm]
  ```
  RPM dla Fedory (`hejka-im-<wersja>-1.x86_64.rpm`) i AppImage robi pakowacz Tauri w jednym przebiegu
  (`cargo tauri build --bundles appimage,rpm`; RPM bez `rpmbuild`). Sprawdzenie RPM bez systemowego `rpm`:
  kontener `docker run --rm -v target/dist:/d fedora:latest dnf install -y /d/hejka-im-*.rpm`.
  AppImage: `WEBKIT_DISABLE_DMABUF_RENDERER=1` ustawia sam program przy starcie (zmienna `APPIMAGE`).
  Aktualizacja zsync: skrypt osadza informację o aktualizacji (wydania GitHub, `HEJKA_APPIMAGE_UPDATE` zmienia/wyłącza)
  i robi `Hejka-IM_<wersja>_amd64.AppImage.zsync` przez `zsyncmake` (pakiet `zsync`) – w wydaniu muszą być oba pliki.
  Domyślnie test okna to tylko scenariusz `konto`; wszystkie scenariusze wyłącznie z `--full-test` na prośbę.
- **Android (APK/AAB):**
  ```bash
  tools/build-android.sh [--debug] [--aab] [--target aarch64|armv7|x86_64|i686]…
  ```
  Bez `--target`: aarch64 + armv7 + x86_64. Wydanie zwykle jako dwa APK: `--target aarch64 --target armv7`
  (telefony) i `--target x86_64` (emulator). Szczegóły: `packaging/android/README.md`; testy na telefonie – skill `phone-testing`.
  `apksigner` potrzebuje `JAVA_HOME=~/.local/jdk/jdk-21*`.
- **Windows (zip + instalator NSIS):**
  ```bash
  tools/build-windows.sh
  ```
- Android i Windows razem przekraczają 10 min – Androida buduj w tle.
- Samo budowanie lokalnych paczek można zlecić agentowi `wydawca`.
- Publikacja paczek: GitHub (niżej), wersje testowe na gofile – skill `release-hosting`; dodatki: skill `addon-release`.

## Commity

- Jedna spójna zmiana = jeden commit, po angielsku, tylko na zielonej bramce (`tools/gate.sh` → `GATE OK`).
- Temat do ~90 znaków (etap planu, np. `Stage 4: ...`), szczegóły po pustym wierszu.
- Dodawaj pliki jawnie (`git add ścieżka`), nigdy `git add -A`. W drzewie bywa równoległa praca (np. skórki) –
  przed commitem wspólnych plików (`docs/PLAN.md`, `docs/DODATKI.md`) sprawdź `git diff <plik>` i dodaj tylko własne fragmenty.
- Nie commituj `target/`, `app/gen/`, `*.AppImage`, `*.apk`, `*.aab`, `*.hjk` z katalogu głównego, zrzutów ani sekretów.
- Repozytorium na GitHubie: `origin` = https://github.com/sdorpl/Hejka-IM (publiczne) – push `main` po zielonej bramce.

## Wydanie na GitHubie

- `.github/workflows/release.yml` buduje te same paczki skryptami `tools/build-*.sh` (Linux: deb, rpm, tar.gz,
  AppImage; Windows: zip i instalator – kompilacja skrośna; Android: APK `_arm` i `_x86_64`).
- Wydanie: podbij wersję (`Cargo.toml` i `app/tauri.conf.json`), commit, `git tag v<wersja>`,
  `git push origin main v<wersja>` → wydanie GitHub z paczkami i `SHA256SUMS.txt`. Tag musi się zgadzać z wersją.
- Próba bez wydania: Actions → „Wydanie” → Run workflow (albo `gh api -X POST repos/sdorpl/Hejka-IM/actions/workflows/release.yml/dispatches -f ref=main`) – paczki jako artefakty.
- Podpis APK: sekrety repozytorium `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
  `ANDROID_KEY_PASSWORD` (bez nich APK `_unsigned`). Dodatki (`.hjk`) dalej lokalnie – skill `addon-release`.
