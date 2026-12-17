---
name: phone-testing
description: Testowanie Hejka IM na emulatorze Androida i telefonie użytkownika (adb, kopia testowa pl.hejka.im.test, CDP przez WebView DevTools, serwer testowy przez adb reverse). Używaj przy sprawdzaniu zmian UI telefonu, usług i powiadomień Androida.
---

# Testy na Androidzie

## Zasady

- **Telefon użytkownika** ma prawdziwą instalację `pl.hejka.im` z jego danymi – nigdy jej nie nadpisuj ani nie odinstalowuj.
  Testuj kopię `pl.hejka.im.test`. Przed przejęciem ekranu telefonu zapytaj (użytkownik go używa).
- Dane testowe tylko z serwera testowego (skill `xmpp-testing`); prawdziwe konto wyłącznie za zgodą i z innym zasobem
  (np. „Test”) – ten sam zasób = niekończąca się walka o sesję.
- Emulator to szybsza pierwsza linia; telefon (arm64) – końcowe sprawdzenie.

## Emulator

```bash
ANDROID_SDK_ROOT=$HOME/Android/Sdk ~/Android/Sdk/emulator/emulator -avd medium_phone -no-window -gpu host &
```

- Zawsze `-gpu host`. Przy `swiftshader_indirect` pierwszy rysunek nowego widoku trwa 3–6 s i ekran pokazuje
  stałą klatkę, choć DOM jest już dobry – to nie jest błąd programu.
- AVD `medium_phone` to x86_64 → buduj `--target x86_64`.

## Kopia testowa `pl.hejka.im.test`

1. `tools/build-android.sh --debug --target x86_64` (telefon: `--target aarch64`).
2. Dopisz `applicationIdSuffix = ".test"` w bloku debug `app/gen/android/app/build.gradle.kts`
   (CLI Tauri nadpisuje ten plik – dopisuj **po** skrypcie), potem w `app/gen/android`:
   `./gradlew assembleX86_64Debug -x rustBuildX86_64Debug` (telefon: `assembleArm64Debug -x rustBuildArm64Debug`;
   potrzebne `ANDROID_HOME`, `JAVA_HOME=~/.local/jdk/jdk-21*`). Na końcu przywróć plik gradle.
3. Gdy `/data` emulatora jest pełne (APK debug ~380 MB): `llvm-strip --strip-all` na bibliotece `.so` w APK,
   spakuj ponownie bez kompresji (`zip -0`), `zipalign -p 4`, `apksigner` z `~/.android/debug.keystore` (→ ~75 MB).
   `pm uninstall -k` nie zwalnia miejsca po APK.
4. `adb install -r <apk>`; dane: `adb shell run-as pl.hejka.im.test …` w `/data/data/pl.hejka.im.test/`.

## Serwer testowy i dane konta

Przepis w `packaging/android/README.md` (sekcja „Sprawdzenie na emulatorze”): `hejka-xmpp-testserver --port 15299`,
`adb reverse tcp:15299 tcp:15299`, `accounts.json` i `secrets.json` (chmod 600) przez `run-as`
(dla kopii testowej zamień `pl.hejka.im` na `pl.hejka.im.test`). Dodatek GG: `adb reverse tcp:18074 tcp:18074`.
Sprzątanie: `adb shell pm clear pl.hejka.im.test`.

## Sterowanie UI

- WebView DevTools: `adb forward tcp:9333 localabstract:webview_devtools_remote_<pid>`, potem CDP
  (`Runtime.evaluate` – stan DOM, wywołania JS). Wstecz systemu: `window.__hejkaBack()`.
- Kliknięcia: CDP `Input.dispatchTouchEvent` tylko podświetla pozycje arkuszy – na emulatorze używaj
  `adb shell input tap X Y` (X,Y = CSS × `devicePixelRatio` (2.625) + pasek stanu 63 px w Y).
  Na telefonie `adb shell input` jest zablokowane (INJECT_EVENTS) – zostaje CDP; długie przytrzymanie
  i dotknięcia powiadomień robi użytkownik.
- Testowy CSS: inline `<style>` blokuje CSP – wstrzykuj przez `document.styleSheets[0].insertRule(...)`.
- To, co widać na ekranie, sprawdzaj `adb exec-out screencap -p > /tmp/x.png` (CDP widzi DOM, nie ekran).
- Pomocnicze skrypty CDP trzymaj w `/tmp/<zadanie>/` (nie w repo).

## Typowe pułapki

- Odtworzenie aktywności przy żywym procesie (np. `adb shell settings put system font_scale 1.1`) przeładowuje
  stronę główną – dobry test na nieaktualny stos widoków.
- Usługa w tle / proces zamrożony / powiadomienia: polecenia `dumpsys` w `packaging/android/README.md`;
  `adb shell am freeze pl.hejka.im.test` – jak po zejściu z ekranu.
- Osobny worktree = własny katalog `target` przy budowaniu Androida (wspólny się nadpisuje).
