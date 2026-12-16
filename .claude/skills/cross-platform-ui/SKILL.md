---
name: cross-platform-ui
description: Różnice między desktopem (Linux, Windows, macOS) a Androidem w Tauri 2 (app/src/platform.rs, app/capabilities/). Używaj przy zmianach okien i uprawnień.
---

# Wieloplatformowe UI (Desktop vs Android)

- **Rdzeń bez OS:** `crates/` nie mogą mieć zależności od konkretnego systemu operacyjnego.
- **Różnice okien i platform:** izoluj w `app/src/platform.rs`.
- **Uprawnienia Tauri 2:** `app/capabilities/`.
- **Sprawdzanie kompilacji:**
  ```bash
  cargo check -p hejka-app
  ```
- **Android:** wymagania i konfiguracja w `packaging/android/README.md`, budowanie przez `tools/build-android.sh [--debug] [--target aarch64]`.
- **Windows:** budowanie przez `tools/build-windows.sh`.
