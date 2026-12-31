#!/bin/sh
# Budowa pakietu APK (albo AAB) dla Androida – Tauri 2 mobile.
# Narzędzia, podpis wydania i ograniczenia: packaging/android/README.md.
#
# Wymagania (szukane też w domyślnych miejscach z README):
#   - cargo-tauri 2 (`cargo tauri`)
#   - JDK 17 lub 21 (JAVA_HOME albo ~/.local/jdk/jdk-21*)
#   - Android SDK + NDK (ANDROID_HOME / NDK_HOME albo ~/Android/Sdk)
#
# Użycie:
#   tools/build-android.sh                    # release, podpisany, jeśli jest klucz
#   tools/build-android.sh --debug            # wydanie debugowe (klucz debug Gradle)
#   tools/build-android.sh --aab              # AAB dla Google Play zamiast APK (release)
#   tools/build-android.sh --target aarch64   # tylko wybrane architektury (można powtarzać;
#                                             # aarch64, armv7, x86_64, i686; domyślnie trzy pierwsze)
#   tools/build-android.sh --init-only        # tylko przygotuj app/gen/android
#   tools/build-android.sh --reinit           # usuń app/gen/android i wygeneruj od nowa
# Na podstawie AQQ-RS (tools/build-android.sh), MIT.
set -eu

cd "$(dirname "$0")/.."
root="$(pwd)"
mode="release" format="apk" init_only=0 reinit=0 targets=""

case " $* " in *" --help "* | *" -h "*) ;; *) tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$root/tools/build-android.sh" "$@" ;; esac
while [ $# -gt 0 ]; do
    case "$1" in
        --debug) mode="debug" ;;
        --release) mode="release" ;;
        --aab) format="aab" ;;
        --init-only) init_only=1 ;;
        --reinit) reinit=1 ;;
        --target) shift; targets="$targets ${1:?brak nazwy architektury}" ;;
        -h | --help) sed -n '2,18p' "$0"; exit 0 ;;
        *) echo "Nieznana opcja: $1" >&2; exit 2 ;;
    esac
    shift
done
[ -n "$targets" ] || targets="aarch64 armv7 x86_64"
if [ "$format" = "aab" ] && [ "$mode" = "debug" ]; then
    echo "AAB tylko w wydaniu release (Google Play) – bez --debug" >&2
    exit 2
fi

step() { printf '\n== %s\n' "$1"; }
need() { command -v "$1" >/dev/null || { echo "Brak programu: $1 ($2)" >&2; exit 1; }; }

step "1. Wymagania"
need cargo "https://rustup.rs"
need rustup "https://rustup.rs"
cargo tauri --version >/dev/null 2>&1 || {
    echo "Brak cargo-tauri (cargo install tauri-cli --version '^2' --locked)" >&2
    exit 1
}
if [ -z "${JAVA_HOME:-}" ]; then
    jdk="$(ls -1d "$HOME"/.local/jdk/jdk-21* "$HOME"/.local/jdk/jdk-17* 2>/dev/null | sort -V | tail -1 || true)"
    [ -n "$jdk" ] && export JAVA_HOME="$jdk"
fi
[ -n "${JAVA_HOME:-}" ] && export PATH="$JAVA_HOME/bin:$PATH"
need java "JDK 21 w ~/.local/jdk – packaging/android/README.md"
if [ -z "${ANDROID_HOME:-}" ] && [ -d "$HOME/Android/Sdk" ]; then
    export ANDROID_HOME="$HOME/Android/Sdk"
fi
[ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME" ] || {
    echo "Brak ANDROID_HOME (np. $HOME/Android/Sdk – packaging/android/README.md)" >&2
    exit 1
}
if [ -z "${NDK_HOME:-}" ]; then
    ndk="$(ls -1d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1 || true)"
    [ -n "$ndk" ] && export NDK_HOME="$ndk"
fi
[ -n "${NDK_HOME:-}" ] && [ -d "$NDK_HOME" ] || {
    echo "Brak NDK w $ANDROID_HOME/ndk – zainstaluj Android NDK" >&2
    exit 1
}
echo "JAVA_HOME=$JAVA_HOME ANDROID_HOME=$ANDROID_HOME NDK_HOME=$NDK_HOME"

step "2. Cele kompilacji Rusta"
for t in $targets; do
    case "$t" in
        aarch64) rt=aarch64-linux-android ;;
        armv7) rt=armv7-linux-androideabi ;;
        x86_64) rt=x86_64-linux-android ;;
        i686) rt=i686-linux-android ;;
        *) echo "Nieznana architektura: $t" >&2; exit 2 ;;
    esac
    rustup target list --installed | grep -qx "$rt" || rustup target add "$rt"
done

step "3. Projekt Android (app/gen/android)"
cd "$root/app"
gen="gen/android"
[ "$reinit" = 1 ] && rm -rf "$gen"
[ -d "$gen" ] || cargo tauri android init --ci

# Uprawnienia: sieć (XMPP), powiadomienia (Android 13+; zgodę pobiera tauri-plugin-notification),
# usługa pierwszoplanowa utrzymująca połączenie w tle (typ specialUse od Androida 14) i pytanie
# o wyjątek od oszczędzania baterii; krótka wibracja przy gestach nowego interfejsu telefonu (etap 13). Mikrofon (RECORD_AUDIO, MODIFY_AUDIO_SETTINGS) – nagranie wiadomości głosowej w oknie rozmowy i rozmowy audio/video; kamera (CAMERA) – rozmowy wideo i zdjęcie z okna rozmowy; odbiór rozgłoszeń Wi-Fi (CHANGE_WIFI_MULTICAST_STATE) – konto sieci lokalnej, np. EmLan; położenie (ACCESS_COARSE_LOCATION, ACCESS_FINE_LOCATION) – okno „Położenie”; system pyta o zgodę przy pierwszym użyciu. Ekran przychodzącej rozmowy na zablokowanym telefonie (USE_FULL_SCREEN_INTENT, CallNotifier.kt).
manifest="$gen/app/src/main/AndroidManifest.xml"
for p in ACCESS_NETWORK_STATE CHANGE_WIFI_MULTICAST_STATE ACCESS_COARSE_LOCATION ACCESS_FINE_LOCATION POST_NOTIFICATIONS FOREGROUND_SERVICE FOREGROUND_SERVICE_SPECIAL_USE \
         REQUEST_IGNORE_BATTERY_OPTIMIZATIONS VIBRATE RECORD_AUDIO MODIFY_AUDIO_SETTINGS CAMERA \
         USE_FULL_SCREEN_INTENT; do
    if ! grep -q "android.permission.$p" "$manifest"; then
        sed -i "s|^\( *\)<uses-permission android:name=\"android.permission.INTERNET\" />|&\n\1<uses-permission android:name=\"android.permission.$p\" />|" "$manifest"
    fi
done
grep -q "android.permission.POST_NOTIFICATIONS" "$manifest" || {
    echo "Nie udało się dopisać uprawnień do $manifest (zmieniony szablon Tauri?)" >&2
    exit 1
}

# Ikona programu i mała ikona powiadomień (app/icons/android – z app/icons/src/make_icon.py).
cp -rf "$root/app/icons/android/." "$gen/app/src/main/res/"

# Aktywność (paski systemu, Wstecz, bateria), usługa połączenia w tle i plugin, przez który włącza ją
# rdzeń w Ruście (packaging/android/*.kt).
src_dir="$gen/app/src/main/java/pl/hejka/im"
for f in MainActivity ConnectionService ConnectionPlugin HejkaPushService MessageNotifier CallNotifier Texts; do
    cp -f "$root/packaging/android/$f.kt" "$src_dir/$f.kt"
done
# Starszy app/gen/android (sprzed akcji powiadomień o wiadomościach) – wpisy programu przed </application>
# (od usługi połączenia do końca) wstawiane od nowa.
if grep -q "Hejka IM: usługa pierwszoplanowa" "$manifest" && ! grep -q "MessageActionReceiver" "$manifest"; then
    awk '/<!-- Hejka IM: usługa pierwszoplanowa/ { skip = 1 } /^ *<\/application>/ { skip = 0 } !skip' \
        "$manifest" >"$manifest.tmp" && mv "$manifest.tmp" "$manifest"
fi
if ! grep -q "Hejka IM: usługa pierwszoplanowa" "$manifest"; then
    # wpis <service> tuż przed </application>
    awk -v f="$root/packaging/android/manifest-service.xml.in" \
        '/^ *<\/application>/ { while ((getline l < f) > 0) print l } { print }' \
        "$manifest" >"$manifest.tmp" && mv "$manifest.tmp" "$manifest"
    grep -q "Hejka IM: usługa pierwszoplanowa" "$manifest" || {
        echo "Nie udało się dopisać usługi do $manifest" >&2
        exit 1
    }
fi

# „Udostępnij do Hejki” (etap 12b H): filtry intencji SEND przed końcem aktywności głównej
# (packaging/android/manifest-share.xml.in).
# Starszy app/gen/android (bez otwierania plików .hjk) – oba bloki wstawiane od nowa.
if grep -q "Hejka IM: „Udostępnij do Hejki”" "$manifest" && ! grep -q "Hejka IM: pliki .hjk" "$manifest"; then
    awk '/<!-- Hejka IM: „Udostępnij do Hejki”/ { skip = 1 } /^ *<\/activity>/ { skip = 0 } !skip' \
        "$manifest" >"$manifest.tmp" && mv "$manifest.tmp" "$manifest"
fi
if ! grep -q "Hejka IM: „Udostępnij do Hejki”" "$manifest"; then
    awk -v f="$root/packaging/android/manifest-share.xml.in" \
        '!done && /^ *<\/activity>/ { while ((getline l < f) > 0) print l; done = 1 } { print }' \
        "$manifest" >"$manifest.tmp" && mv "$manifest.tmp" "$manifest"
    grep -q "Hejka IM: pliki .hjk" "$manifest" || {
        echo "Nie udało się dopisać udostępniania do $manifest" >&2
        exit 1
    }
fi
# Kopia zapasowa: nic do chmury, a na nowy telefon bez haseł i kluczy (data_extraction_rules.xml).
mkdir -p "$gen/app/src/main/res/xml"
cp -f "$root/packaging/android/data_extraction_rules.xml" "$gen/app/src/main/res/xml/data_extraction_rules.xml"
grep -q "dataExtractionRules" "$manifest" \
    || sed -i 's|^\( *\)<application$|&\n\1    android:allowBackup="false"\n\1    android:dataExtractionRules="@xml/data_extraction_rules"|' "$manifest"
grep -q 'android:allowBackup="false"' "$manifest" && grep -q "dataExtractionRules" "$manifest" || {
    echo "Nie udało się wyłączyć kopii zapasowej w $manifest" >&2
    exit 1
}

# „Wstecz z podglądem” (Android 13+, etap 12b D): MainActivity wyłącza swoją obsługę Wstecz, gdy okno nie ma
# nic do zamknięcia – system pokazuje wtedy podgląd powrotu do pulpitu.
grep -q "enableOnBackInvokedCallback" "$manifest" \
    || sed -i 's|^\( *\)<application$|&\n\1    android:enableOnBackInvokedCallback="true"|' "$manifest"
grep -q "enableOnBackInvokedCallback" "$manifest" || {
    echo "Nie udało się włączyć enableOnBackInvokedCallback w $manifest" >&2
    exit 1
}

# Zmiana czcionki, skali ekranu, pogrubienia tekstu, kierunku pisma i kolorów systemu bez odtwarzania aktywności
# (etap 12d M1.2): Tauri (2.11) nie obsługuje odtworzenia – pluginy trzymają starą aktywność, a wry przy
# niszczeniu WebView wysyła z głównego wątku do kolejki, którą opróżnia tylko ten wątek (zablokowanie na
# stałe – ANR). WebView przelicza układ sam, skalę tekstu ustawia MainActivity.onConfigurationChanged.
extra_config="fontScale|density|fontWeightAdjustment|layoutDirection|colorMode|navigation|touchscreen"
if ! grep -q 'android:configChanges="[^"]*fontScale' "$manifest"; then
    sed -i "s#\(android:configChanges=\"[^\"]*\)\"#\1|$extra_config\"#" "$manifest"
fi
grep -q 'android:configChanges="[^"]*fontScale' "$manifest" || {
    echo "Nie udało się dopisać configChanges do $manifest" >&2
    exit 1
}

# Powiadomienia push: łącznik UnifiedPush (Apache-2.0; zależność zatwierdzona 2026-12-09, PLAN etap 8b B).
gradle_app="$gen/app/build.gradle.kts"
if ! grep -q "org.unifiedpush.android:connector" "$gradle_app"; then
    sed -i 's|^dependencies {|&\n    implementation("org.unifiedpush.android:connector:3.3.6")|' "$gradle_app"
    grep -q "org.unifiedpush.android:connector" "$gradle_app" || {
        echo "Nie udało się dopisać łącznika UnifiedPush do $gradle_app" >&2
        exit 1
    }
fi

# Reguły R8 dla wydania: klasy wołane z Rusta przez JNI zostają (proguard-hejka.pro).
cp -f "$root/packaging/android/proguard-hejka.pro" "$gen/app/proguard-hejka.pro"

# Podpis wydania: blok signingConfigs w app/build.gradle.kts (raz).
gradle_app="$gen/app/build.gradle.kts"
if ! grep -q "Hejka IM: podpis wydania" "$gradle_app"; then
    sed -i "/^android {/r $root/packaging/android/signing.gradle.kts.in" "$gradle_app"
    sed -i 's|^\( *\)getByName("release") {|&\n\1    signingConfigs.getByName("release").takeIf { it.storeFile != null }?.let { signingConfig = it }|' "$gradle_app"
    grep -q "Hejka IM: podpis wydania" "$gradle_app" || {
        echo "Nie udało się wstawić podpisu do $gradle_app" >&2
        exit 1
    }
fi

if [ "$init_only" = 1 ]; then
    echo "Przygotowano projekt Android: $root/app/$gen"
    exit 0
fi

step "4. Budowa $(echo "$format" | tr a-z A-Z) ($mode:$targets)"
set --
for t in $targets; do set -- "$@" --target "$t"; done
[ "$mode" = "debug" ] && set -- "$@" --debug
# versionCode liczy Tauri z wersji w tauri.conf.json: 1000000 × major + 1000 × minor + patch.
cargo tauri android build "--$format" "$@"

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
dist="$root/target/dist"
mkdir -p "$dist"

if [ "$format" = "aab" ]; then
    found="$(find "$gen/app/build/outputs/bundle" -type f -name '*.aab' -path '*elease*' -printf '%T@ %p\n' | sort -nr | head -1 | cut -d' ' -f2- || true)"
    [ -n "$found" ] || { echo "Nie znaleziono pliku AAB w $gen/app/build/outputs/bundle" >&2; exit 1; }
    out="$dist/hejka-im_${version}_android_release.aab"
    cp -f "$found" "$out"
    echo "Gotowy pakiet AAB: $out"
    exit 0
fi

# Najnowszy APK tego trybu – w katalogu wyjść zostają pakiety z wcześniejszych budów (inne architektury).
found="$(find "$gen/app/build/outputs/apk" -type f -path "*/$mode/*.apk" -printf '%T@ %p\n' | sort -nr | head -1 | cut -d' ' -f2- || true)"
[ -n "$found" ] || { echo "Nie znaleziono pliku APK ($mode) w $gen/app/build/outputs/apk" >&2; exit 1; }
case "$found" in
    *-unsigned.apk) suffix="_unsigned"; echo "Uwaga: APK bez podpisu – brak klucza wydania (packaging/android/README.md)" >&2 ;;
    *) suffix="" ;;
esac
out="$dist/hejka-im_${version}_android_${mode}${suffix}.apk"
cp -f "$found" "$out"
if [ "$mode" = "release" ] && [ -z "$suffix" ]; then
    cp -f "$found" "$root/Hejka-IM_${version}_android.apk"
fi
echo "Gotowy pakiet APK: $out"
