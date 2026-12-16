---
name: github-release
description: Publikacja wydań i paczek na GitHub (tagi, gh release create, załączanie AppImage/APK/Windows). Używaj przy tworzeniu release na GitHubie.
---

# Wydania i paczki na GitHub (`gh`)

1. **Zasada bezpieczeństwa:** nigdy nie rób `git push`, `git tag` ani `gh release create` bez wyraźnej prośby użytkownika.
2. **Przed wydaniem:**
   - Sprawdź zgodność wersji w `Cargo.toml` (`[workspace.package].version`) i `app/tauri.conf.json`.
   - Uruchom `tools/gate.sh` (musi zwrócić `GATE OK`).
   - Zbuduj paczki odpowiednim skryptem (`tools/build-linux.sh`, `tools/build-android.sh`, `tools/build-windows.sh`).
3. **Publikacja na GitHubie (przez `gh`):**
   ```bash
   git tag -a "v<wersja>" -m "Release v<wersja>"
   git push origin "v<wersja>"
   gh release create "v<wersja>" \
     --title "Hejka IM v<wersja>" \
     --generate-notes \
     <ścieżki_do_paczek_AppImage_apk_exe>
   ```
4. **Po wydaniu:** nie commituj wygenerowanych paczek (`*.AppImage`, `*.apk`, `*.aab`) do repozytorium.
