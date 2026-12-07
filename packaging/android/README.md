# Android (APK) – przygotowanie i budowa

Hejka IM buduje się jako aplikacja Tauri 2 dla Androida (`aarch64`, `armv7`, `x86_64`; minimalnie Android 7.0,
API 24). Projekt Gradle `app/gen/android` generuje `cargo tauri android init` i **nie trafia do repo**
(`/app/gen/` w `.gitignore`); wszystkie poprawki w nim (uprawnienia, ikona, podpis) nakłada
`tools/build-android.sh`, więc można go w każdej chwili wygenerować od nowa (`--reinit`). Opis na podstawie
AQQ-RS (`packaging/android/README.md`), MIT.

Co w kodzie jest pod Androida:

- `app/Cargo.toml`: biblioteka `hejka_app_lib` jako `cdylib` (JNI `libhejka_app_lib.so`); `tauri-plugin-single-instance`
  tylko na komputerach.
- `app/src/lib.rs`: `#[cfg_attr(mobile, tauri::mobile_entry_point)] pub fn run()`; katalog danych – prywatny
  katalog aplikacji (`app_data_dir`).
- `app/src/platform.rs`: wywołania okien istniejące tylko na komputerach (minimalizacja, skupienie nowego okna)
  i `SSL_CERT_DIR=/system/etc/security/cacerts`, żeby TLS do serwera XMPP (rustls + `rustls-native-certs`) znał
  urzędy certyfikacji Androida. Zasobnik (`tray.rs`) na Androidzie nic nie robi.
- `app/tauri.conf.json`: adresy `xmpp:` jako intencja (`tauri-plugin-deep-link`, `mobile`).
- Rdzeń (`hejka-core`, `hejka-theme`, `hejka-xmpp`) kompiluje się na Androida bez zmian.

Sprawdzenie kompilacji bez Gradle (np. przed commitem zmian w `app/src/`):

```sh
NDK=$(ls -d ~/Android/Sdk/ndk/* | sort -V | tail -1)/toolchains/llvm/prebuilt/linux-x86_64/bin
CC_aarch64_linux_android=$NDK/aarch64-linux-android24-clang AR_aarch64_linux_android=$NDK/llvm-ar \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/aarch64-linux-android24-clang \
  cargo clippy -p hejka-app --target aarch64-linux-android -- -D warnings
```

## Narzędzia (w katalogu domowym, bez sudo)

| Narzędzie | Wersja | Miejsce |
|---|---|---|
| Cele Rusta | `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` | rustup (`rustup target add …`; skrypt dodaje brakujące) |
| tauri-cli | 2.13 | `~/.cargo/bin/cargo-tauri` (`cargo install tauri-cli --version "^2" --locked`) |
| JDK | Temurin 21 | `~/.local/jdk/jdk-21*` |
| Android SDK: command-line tools, platform-tools, `platforms;android-36`, `build-tools;35.0.0`, `ndk;28.2.13676358` | | `~/Android/Sdk` |
| Gradle, wtyczka Androida, Kotlin | z szablonu Tauri | `~/.gradle` (wrapper pobiera sam) |

```sh
# JDK 21
mkdir -p ~/.local/jdk && curl -L https://api.adoptium.net/v3/binary/latest/21/ga/linux/x64/jdk/hotspot/normal/eclipse \
  | tar xz -C ~/.local/jdk

# Android SDK + NDK
mkdir -p ~/Android/Sdk/cmdline-tools && cd ~/Android/Sdk/cmdline-tools
curl -LO https://dl.google.com/android/repository/commandlinetools-linux-17093898_latest.zip
unzip -q commandlinetools-linux-*_latest.zip && mv cmdline-tools latest && rm commandlinetools-linux-*_latest.zip
export ANDROID_HOME=~/Android/Sdk
yes | $ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager --licenses
$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager "platform-tools" "platforms;android-36" "build-tools;35.0.0" "ndk;28.2.13676358"
```

Miejsce na dysku: SDK + NDK ok. 3 GB, `~/.gradle` ok. 1 GB, kompilacja Rusta jednej architektury
w `target/<cel>/` 1–3 GB.

## Budowa

```sh
tools/build-android.sh --debug --target aarch64   # szybki APK debug, tylko arm64
tools/build-android.sh --debug                    # debug: aarch64 + armv7 + x86_64
tools/build-android.sh                            # release (podpisany, jeśli jest klucz – niżej)
tools/build-android.sh --aab                      # release jako AAB dla Google Play
tools/build-android.sh --init-only                # tylko app/gen/android
tools/build-android.sh --reinit                   # wygeneruj app/gen/android od nowa
```

Wynik Gradle: `app/gen/android/app/build/outputs/apk/universal/{debug,release}/app-universal-*.apk`; skrypt
kopiuje go do `target/dist/hejka-im_<wersja>_android_<tryb>.apk` (release podpisany także do
`Hejka-IM_<wersja>_android.apk` w katalogu głównym – w `.gitignore`). `--target` można powtarzać; APK
„universal” zawiera biblioteki wszystkich wybranych architektur.

Manifest (dopisuje skrypt): `INTERNET` (szablon), `ACCESS_NETWORK_STATE`, `POST_NOTIFICATIONS` (Android 13+).
Ikona – `app/icons/android/` (z `app/icons/src/make_icon.py`). Identyfikator `pl.hejka.im`, nazwa i wersja –
z `app/tauri.conf.json` (`versionCode` liczy Tauri: 1000000 × major + 1000 × minor + patch).

Sprawdzenie:

```sh
BT=$(ls -d ~/Android/Sdk/build-tools/* | sort -V | tail -1)
$BT/aapt dump badging target/dist/hejka-im_0.1.0_android_debug.apk | head -5
adb install -r target/dist/hejka-im_0.1.0_android_debug.apk   # urządzenie z debugowaniem USB albo emulator
```

## Podpis wydania

Klucz i hasła są **poza repo**. Skrypt wstawia do `app/gen/android/app/build.gradle.kts` blok `signingConfigs`
(`packaging/android/signing.gradle.kts.in`), który czyta plik właściwości – pierwszy istniejący z:
`$HEJKA_ANDROID_KEYSTORE_PROPERTIES`, `app/gen/android/keystore.properties`,
`~/.android/hejka-im-release.properties`; pola można nadpisać zmiennymi `HEJKA_ANDROID_KEYSTORE`,
`HEJKA_ANDROID_KEYSTORE_PASSWORD`, `HEJKA_ANDROID_KEY_ALIAS`, `HEJKA_ANDROID_KEY_PASSWORD`. Bez klucza Gradle
zostawia `app-universal-release-unsigned.apk` (skrypt kopiuje go z dopiskiem `_unsigned`).

Nowy klucz (**zrób kopię zapasową** – bez niego nie da się wydać aktualizacji tej samej aplikacji):

```sh
keytool -genkeypair -v -keystore ~/.android/hejka-im-release.jks -storetype PKCS12 \
  -alias hejka-im -keyalg RSA -keysize 4096 -validity 10000
cat > ~/.android/hejka-im-release.properties <<EOF
storeFile=/home/<użytkownik>/.android/hejka-im-release.jks
storePassword=…
keyAlias=hejka-im
keyPassword=…
EOF
chmod 600 ~/.android/hejka-im-release.*
```

`storeFile` – ścieżka bezwzględna (bez `~`).

## Ograniczenia (do etapu „Android” w `docs/PLAN.md`)

- **Wiele okien** – Tauri 2 na Androidzie ma jedną aktywność z jednym WebView; okna programu (rozmowa,
  ustawienia, usługi) trzeba otworzyć jako widoki w nim (wzór: stos widoków w AQQ-RS).
- **Połączenie w tle** – bez usługi pierwszoplanowej Android usypia proces po zejściu z ekranu (wzór:
  `ConnectionService` w AQQ-RS).
- **Zasobnik systemowy** – brak; zamiast niego powiadomienia.
- **Eksport kontaktów** do miejsc bez ścieżki (dostawcy treści) – jeszcze nieobsługiwany (komunikat).
- **Powiązanie adresów `xmpp:`** daje instalacja (intencja z konfiguracji), nie strona Ustawienia → Powiązania.
