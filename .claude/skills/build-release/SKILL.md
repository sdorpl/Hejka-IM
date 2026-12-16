---
name: build-release
description: Budowanie paczek dla Linux, Android i Windows oraz zasady commitowania w Hejka IM. Używaj przy wydaniach, pakowaniu i commitach.
---

# Budowanie i wydania

## Komendy budowania

- **Binarka Linux (release):**
  ```bash
  cargo build --release -p hejka-app   # wynik: target/release/hejka-im
  ```
- **Paczki Linux (AppImage / dist):**
  ```bash
  tools/build-linux.sh [--install] [--skip-gate] [--skip-test]
  ```
- **Android (APK):**
  ```bash
  tools/build-android.sh [--debug] [--target aarch64]
  ```
  Wymagania i szczegóły: `packaging/android/README.md`.
- **Windows:**
  ```bash
  tools/build-windows.sh
  ```

## Commity

- Jedna spójna zmiana = jeden commit, po angielsku, tylko na zielonej bramce.
- Temat do ~90 znaków (etap planu, np. `Stage 4: ...`), szczegóły po pustym wierszu.
- Dodawaj pliki jawnie (`git add ścieżka`), nigdy `git add -A`.
- Nie commituj `target/`, `app/gen/`, `*.AppImage`, `*.apk`, `*.aab`, zrzutów ani sekretów.
- Repo tylko lokalne – bez `origin` i bez pushowania. Commit tylko na prośbę użytkownika.
