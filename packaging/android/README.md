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
- `app/src/platform.rs`: okna jako widoki (niżej), usługa połączenia w tle, powiadomienia, wyjątek od
  oszczędzania baterii i `SSL_CERT_DIR=/system/etc/security/cacerts`, żeby TLS do serwera XMPP (rustls +
  `rustls-native-certs`) znał urzędy certyfikacji Androida. Zasobnik (`tray.rs`) na Androidzie nic nie robi.
- DNS: `hickory-resolver` (rekordy SRV w `tokio-xmpp`) pyta system o serwery DNS przez kontekst Androida
  z `ndk-context` (MIT OR Apache-2.0, <https://github.com/rust-windowing/android-ndk-rs>; zależność tylko dla
  `target_os = "android"`). Tauri 2.11 / `tao` 0.35 go nie ustawia – robi to `platform::init_dns` przy starcie
  (JavaVM i aktywność z `tao`, kontekst aplikacji przez `jni` z Tauri, raz na proces). W logcat
  (`RustStdoutStderr`): „hejka: DNS systemu (SRV) dostępny” albo „…niedostępny (przyczyna) – połączenia bez
  rekordów SRV” – wtedy połączenie idzie do domeny konta na port domyślny (`hejka_xmpp::dns`).
- `packaging/android/*.kt` (kopiuje skrypt): `MainActivity` (odstęp od pasków i klawiatury, Wstecz, usługa,
  bateria), `ConnectionService` (usługa pierwszoplanowa, treść powiadomienia ze stanem kont), `ConnectionPlugin`
  (plugin `hejka-connection` wołany tylko z rdzenia: usługa, bateria, zapis do dokumentu `content://`, odebrane
  pliki do Pobranych `Download/Hejka IM` i ich otwieranie, kanał dotknięć powiadomień, kanał udostępnień,
  stan Wstecz i powiadomienia rozmów), `HejkaPushService` (UnifiedPush), `MessageNotifier` (powiadomienia
  rozmów z odpowiedzią i odbiorca ich akcji), `CallNotifier` (powiadomienie o przychodzącej rozmowie); wpisy usług i odbiorcy – `manifest-service.xml.in`, filtry
  „Udostępnij do Hejki” (`SEND`, `SEND_MULTIPLE`) – `manifest-share.xml.in`;
  `android:enableOnBackInvokedCallback="true"` („Wstecz z podglądem”, Android 13+) – skrypt dopisuje do
  `<application>`, a do `configChanges` aktywności – `fontScale|density|fontWeightAdjustment|layoutDirection|
  colorMode|navigation|touchscreen` (bez odtwarzania aktywności – „Widoki zamiast okien”).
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

Manifest (dopisuje skrypt): `INTERNET` (szablon), `ACCESS_NETWORK_STATE`, `POST_NOTIFICATIONS` (Android 13+),
`FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_SPECIAL_USE`, `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`, `VIBRATE` (gesty
nowego interfejsu telefonu, `navigator.vibrate`), `RECORD_AUDIO` i `MODIFY_AUDIO_SETTINGS` (nagranie wiadomości głosowej
w oknie rozmowy i rozmowy audio/video – Android pyta o zgodę przy pierwszym użyciu), `CAMERA` (rozmowy wideo i zdjęcie z okna rozmowy),
`CHANGE_WIFI_MULTICAST_STATE` (odbiór rozgłoszeń Wi-Fi, tylko przy działającym koncie sieci lokalnej, np. EmLan),
`ACCESS_COARSE_LOCATION` i `ACCESS_FINE_LOCATION` (położenie dla wtyczki albo do rozmowy – za zgodą w oknie „Położenie”),
`USE_FULL_SCREEN_INTENT` (ekran przychodzącej rozmowy na zablokowanym telefonie) i usługa
`ConnectionService`. Ikony – `app/icons/android/` (z `app/icons/src/make_icon.py`; mała ikona powiadomień
`drawable-*/ic_stat_hejka.png` – `make_icon.py --status app/icons/android`). Identyfikator `pl.hejka.im`, nazwa i wersja –
z `app/tauri.conf.json` (`versionCode` liczy Tauri: 1000000 × major + 1000 × minor + patch).

Sprawdzenie:

```sh
BT=$(ls -d ~/Android/Sdk/build-tools/* | sort -V | tail -1)
$BT/aapt dump badging target/dist/hejka-im_0.8.3_android_debug.apk | head -5
adb install -r target/dist/hejka-im_0.8.3_android_debug.apk   # urządzenie z debugowaniem USB albo emulator
```

## Podpis wydania

Klucz i hasła są **poza repo**. Skrypt wstawia do `app/gen/android/app/build.gradle.kts` blok `signingConfigs`
(`packaging/android/signing.gradle.kts.in`), który czyta plik właściwości – pierwszy istniejący z:
`$HEJKA_ANDROID_KEYSTORE_PROPERTIES`, `app/gen/android/keystore.properties`,
`~/.android/hejka-im-release.properties`; pola można nadpisać zmiennymi `HEJKA_ANDROID_KEYSTORE`,
`HEJKA_ANDROID_KEYSTORE_PASSWORD`, `HEJKA_ANDROID_KEY_ALIAS`, `HEJKA_ANDROID_KEY_PASSWORD`. Bez klucza Gradle
zostawia `app-universal-release-unsigned.apk` (skrypt kopiuje go z dopiskiem `_unsigned`).

Klucz utworzony na tej maszynie 2026-12-07: `~/.android/hejka-im-release.jks` (PKCS12, RSA 4096, alias
`hejka-im`, ważny 10000 dni), hasło losowe w `~/.android/hejka-im-release.properties` (oba 0600). **Zrób kopię
zapasową** – bez tego klucza nie da się wydać aktualizacji tej samej aplikacji. Nowy klucz:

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

## Widoki zamiast okien

Tauri 2 na Androidzie ma jedną aktywność z jednym WebView. Rdzeń otwiera okna przez `platform::open` – na
telefonie wysyła do okna głównego zdarzenie `view-open`, a `main.js` („Widoki”) kładzie stronę okna w ramce
`<iframe>` na stosie (do 8; najstarszy wypada). Strona w ramce korzysta z API Tauri okna głównego (`common.js`,
początek): `getCurrentWindow().close()` zamyka widok, `setTitle()` zmienia tytuł paska, nasłuchy zdarzeń giną
razem z ramką. Zdarzenia do okien rdzeń wysyła przez `platform::emit_to` – na telefonie do okna głównego, gdy widok
jest otwarty. Zamknięcie widoku wraca do rdzenia komendą `view_closed` (sprzątanie jak po zamknięciu okna).
Systemowe Wstecz woła `window.__hejkaBack()` (`MainActivity.kt`); obsługa Wstecz w aktywności jest zawsze
włączona – gdy okno nie ma czego zamknąć (`main.js` → `back_state`), program schodzi do pulpitu
(`moveTaskToBack`), nigdy `finish()` (system kończy tak aktywność uruchomioną nie z ikony – z procesem i usługą).
Postęp gestu (Android 14+) idzie do `window.__hejkaBackPeek(0…1)`, a przerwanie – `null` (podgląd zamykanego widoku).

Zmiana czcionki, skali ekranu, pogrubienia tekstu, kierunku pisma i kolorów systemu nie odtwarza aktywności
(`configChanges` dopisywane do manifestu przez `tools/build-android.sh`): Tauri 2.11 nie obsługuje odtworzenia
(pluginy zostają przy pierwszej aktywności – `ConnectionPlugin` bierze bieżącą od `MainActivity`), a wry 0.55
przy niszczeniu WebView potrafi zablokować główny wątek na stałe (wysyła z niego do kolejki o 8 miejscach,
którą opróżnia tylko ten wątek – ANR). Skalę tekstu WebView ustawia `MainActivity.onConfigurationChanged`
(`textZoom`), a ramki widoków wczytują się od nowa (`window.__hejkaFontScale` w `main.js`).

## Połączenie w tle i powiadomienia

Android zamraża program po zejściu z ekranu. Dopóki któreś konto łączy się albo jest połączone, działa usługa
pierwszoplanowa `ConnectionService` (typ `specialUse`, kanał „Połączenie w tle” o najniższej ważności). Włącza ją
rdzeń (`net.rs` → `platform::set_background_connection` → plugin `hejka-connection`), nie okno – JS programu w tle
nie działa. Android 12+ nie pozwala uruchomić usługi z tła: próba w `onStop` (chwilę po zejściu z ekranu system
jeszcze pozwala) i w `onResume`. Wyjątek od oszczędzania baterii (Doze): systemowe pytanie raz, przy pierwszym
starcie usługi, potem przycisk w Ustawienia → Ogólne → „Działanie w tle” (komendy `background_status`,
`background_request` → plugin; JS nie ma dostępu do pluginu).

Powiadomienia push (etap 8b B): z bramką w Ustawienia → Ogólne → „Działanie w tle” program rejestruje się
w dystrybutorze UnifiedPush telefonu (`HejkaPushService.kt`, łącznik `org.unifiedpush.android:connector`, Apache-2.0
– dopisywany do `app/build.gradle.kts` przez `tools/build-android.sh`), a adres od dystrybutora przekazuje serwerom
kont (XEP-0357, `app/src/push.rs`). Konta z push nie trzymają usługi pierwszoplanowej; obudzenie przez dystrybutora
– ping serwerów i wznowienie sesji, proces zamknięty – powiadomienie „Nowe wiadomości”. Sprawdzenie na emulatorze:
ntfy z F-Droid jako dystrybutor (emulator potrzebuje sieci: `adb shell svc wifi enable`), serwer testowy z bramką
`push.hejka.test` (polecenia na wejściu: `cut jan` – zerwanie sesji, `pushes jan` – wysłane powiadomienia),
`adb shell am freeze pl.hejka.im.test` – proces zamrożony jak po zejściu z ekranu.

Treść stałego powiadomienia usługi liczy rdzeń ze stanu kont (`platform::background_text`: „Łączenie…”,
„Brak połączenia – ponawianie próby”, „Połączono…”, „Połączono 1 z 2 kont, 1 ponawia próbę”) i wysyła razem
z poleceniem `setConnected`; działająca usługa podmienia powiadomienie od razu.

Zgoda na powiadomienia (Android 13+) – pytanie przy pierwszym starcie. Dymki idą jako powiadomienia systemu;
wiadomość do widoku rozmowy na wierzchu też powiadamia, gdy program jest w tle (`app_visible` z `main.js`).
Dotknięcie powiadomienia o wiadomości: wtyczka powiadomień Tauri wznawia aktywność z intencją
(`NotificationId`), `ConnectionPlugin` przekazuje identyfikator kanałem do rdzenia, a ten otwiera rozmowę
zapamiętaną dla tego powiadomienia (tylko własne, 32 ostatnie).

Wiadomości w rozmowach (etap 12d M1.3) mają własne powiadomienie – `MessageNotifier.kt` (plugin: `showMessage`,
`cancelMessage`, `messageNotice`, `setMessageHandler`): jedno na rozmowę (identyfikator od rdzenia, ten sam dla
kolejnych wiadomości), `MessagingStyle` z nadawcą, treścią i awatarem (plik z katalogu danych programu), grupa
z podsumowaniem, kanał `hejka_messages` z `IMPORTANCE_HIGH` (nowy – ważności istniejącego kanału „default”
wtyczki Tauri nie da się podnieść; ten zostaje dla pozostałych zdarzeń). Akcje „Odpowiedz” (`RemoteInput`,
`PendingIntent` z `FLAG_MUTABLE` do jawnego odbiorcy) i „Oznacz jako przeczytane” odbiera `MessageActionReceiver`
(manifest, `exported="false"`) i przekazuje kanałem do rdzenia (`platform::parse_notify_action` sprawdza je jak
obce dane; odpowiedź – `net::reply_from_notification`, jak z okna rozmowy). Gdy rdzenia nie ma (system uruchomił
proces tylko dla akcji), w powiadomieniu – „Nie wysłano – Hejka IM nie działa…”. Opcja „treść na zablokowanym
ekranie” (wyłączona): `VISIBILITY_PRIVATE` z wersją publiczną, a ponieważ przy domyślnym ustawieniu systemu
(„pokazuj poufne treści”) to nie wystarcza – po wygaszeniu ekranu treść zastępcza, po odblokowaniu pełna
(odbiornik `SCREEN_OFF`/`SCREEN_ON`/`USER_PRESENT` w kodzie i sprawdzanie `KeyguardManager` co sekundę).

Przychodząca rozmowa (2026-12-19) – `CallNotifier.kt` (plugin: `showCall`, `cancelCall`): pokazywane przez rdzeń
tylko, gdy program jest w tle (na ekranie – ekran rozmowy w oknie głównym, `ringing.js`), znika z końcem
dzwonienia. Kanał `hejka_calls` (`IMPORTANCE_HIGH`, dzwonek systemu, `FLAG_INSISTENT`), kategoria `CALL`,
pełnoekranowa intencja do `MainActivity`, awatar dzwoniącego. „Odrzuć” – `MessageActionReceiver`
(`CALL_DECLINE`) → kanał akcji (`call-decline`); „Odbierz” – intencja aktywności z `CALL_ANSWER`, którą
`ConnectionPlugin` zamienia na `call-answer` w kanale akcji (rdzeń: `NotifyAction::Call`, `calls::answer_ringing`).

Sprawdzenie na emulatorze (wersja debug; dane w `/data/data/pl.hejka.im/`):

```sh
target/release/hejka-xmpp-testserver --port 15299 &
adb reverse tcp:15299 tcp:15299
printf '%s' '{"accounts": [{"id": 1, "jid": "jan@hejka.test", "resource": "Telefon", "priority": 0, "host": "127.0.0.1", "port": 15299, "auto_connect": true, "tls": "none"}]}' \
  | adb shell "run-as pl.hejka.im sh -c 'cat > /data/data/pl.hejka.im/accounts.json'"
printf '%s' '{"passwords": {"1": "jan"}}' \
  | adb shell "run-as pl.hejka.im sh -c 'cat > /data/data/pl.hejka.im/secrets.json && chmod 600 /data/data/pl.hejka.im/secrets.json'"
python3 -I tools/xmpp-peer.py 15299 ola ola hejka.test --message jan@hejka.test "Wiadomość" 20 --stay 60
adb shell dumpsys activity services pl.hejka.im | grep isForeground          # usługa
adb shell dumpsys activity processes pl.hejka.im | grep isFrozen             # proces w tle
adb shell dumpsys notification --noredact | grep android.text=               # treść powiadomień
adb logcat -d | grep 'hejka: DNS'                                            # kontekst DNS (SRV)
adb shell pm clear pl.hejka.im                                               # usunięcie danych testowych
```

DNS (SRV) bez logowania na prawdziwe konto: konto z wymyślonym JID w domenie z rekordami SRV, która sama nie ma
portów XMPP (np. `jix.im` → `xmpp.jix.im`), bez pola „Serwer” – odrzucenie hasła oznacza, że SRV odczytano,
a TCP i TLS się udały.

Emulator: AVD `medium_phone` (Android 16, x86_64) –
`ANDROID_SDK_ROOT=~/Android/Sdk emulator -avd medium_phone -no-window -gpu swiftshader_indirect`, potem
`tools/build-android.sh --debug --target x86_64`, `adb install -r …`, `adb exec-out screencap -p > zrzut.png`.

## Ograniczenia

- **Zasobnik systemowy** – brak; zamiast niego powiadomienia i usługa połączenia.
- **Dotknięcie powiadomienia** sprzed ponownego uruchomienia programu (proces zamknięty przez system) otwiera
  tylko program – rozmowy z poprzedniego procesu rdzeń nie zna.
- **Powiązanie adresów `xmpp:`** daje instalacja (intencja z konfiguracji), nie strona Ustawienia → Powiązania.
