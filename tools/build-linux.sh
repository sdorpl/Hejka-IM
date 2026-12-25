#!/bin/sh
# Cały proces dla Linuksa od źródeł do działającego programu:
#   1. wymagania systemu,
#   2. bramka jakości (fmt, clippy, testy, AGENTS.md),
#   3. budowa wydania (program i serwer testowy do testu okna),
#   4. pakiety w target/dist/: hejka-im_<wersja>_amd64.deb, hejka-im-<wersja>-linux-x86_64.tar.gz
#      Hejka-IM_<wersja>_amd64.AppImage (pakowacz Tauri + linuxdeploy; kopia w katalogu głównym) z informacją
#      o aktualizacji (zsync z wydań GitHub) i obok Hejka-IM_<wersja>_amd64.AppImage.zsync (gdy jest zsyncmake),
#      i hejka-im-<wersja>-1.x86_64.rpm dla Fedory (pakowacz Tauri, bez rpmbuild),
#   5. próba okna ze zrzutami (Xvfb, osobny katalog danych; scenariusz „konto”) – target/screenshots/;
#      pełny przebieg wszystkich scenariuszy tylko z --full-test,
#   6. (--install) instalacja dla bieżącego użytkownika w ~/.local (bez sudo).
#
# Użycie: tools/build-linux.sh [--install] [--skip-gate] [--skip-test] [--full-test] [--no-appimage] [--no-rpm]
# Na podstawie AQQ-RS (tools/build-linux.sh), MIT.
set -eu

cd "$(dirname "$0")/.."
root="$(pwd)"
install=0 gate=1 test=1 full=0 appimage=1 rpm=1
case " $* " in *" --help "* | *" -h "*) ;; *) tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$root/tools/build-linux.sh" "$@" ;; esac
for a in "$@"; do
    case "$a" in
        --install) install=1 ;;
        --skip-gate) gate=0 ;;
        --skip-test) test=0 ;;
        --full-test) full=1 ;;
        --no-appimage) appimage=0 ;;
        --no-rpm) rpm=0 ;;
        -h | --help) sed -n '2,13p' "$0"; exit 0 ;;
        *) echo "Nieznana opcja: $a" >&2; exit 2 ;;
    esac
done

step() { printf '\n== %s\n' "$1"; }
need() { command -v "$1" >/dev/null || { echo "Brak programu: $1 ($2)" >&2; exit 1; }; }

step "1. Wymagania"
need cargo "https://rustup.rs"
need pkg-config "apt install pkg-config"
need dpkg-deb "apt install dpkg"
pkg-config --exists webkit2gtk-4.1 libsoup-3.0 javascriptcoregtk-4.1 || {
    echo "Brak bibliotek WebKitGTK – apt install libwebkit2gtk-4.1-dev libsoup-3.0-dev librsvg2-dev" >&2
    exit 1
}
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
conf_version="$(sed -n 's/^ *"version": "\(.*\)",/\1/p' app/tauri.conf.json | head -1)"
[ "$version" = "$conf_version" ] || {
    echo "Wersja w Cargo.toml ($version) różni się od app/tauri.conf.json ($conf_version)" >&2
    exit 1
}
echo "Hejka IM $version, $(cargo --version)"

if [ "$gate" = 1 ]; then
    step "2. Bramka jakości"
    cargo fmt --check
    tools/sync-agents.sh --check
    cargo clippy --all-targets -q -- -D warnings
    mkdir -p target
    tests_log="target/build-linux-tests.log"
    cargo test -q >"$tests_log" 2>&1 || true
    grep -E '^test result' "$tests_log" |
        awk '{ok += $4; bad += $6} END {print "testy: " ok " ok, " bad " błędów"; exit (bad > 0 || ok == 0)}' || {
        echo "BŁĄD: testy – końcówka $tests_log:" >&2
        grep -E -A15 '^failures:|panicked|^error(\[|:)' "$tests_log" | head -60 >&2 || true
        tail -40 "$tests_log" >&2
        exit 1
    }
fi

step "3. Budowa wydania"
cargo build --release -q -p hejka-app
cargo build --release -q -p hejka-xmpp --features testserver --bin hejka-xmpp-testserver
bin="$root/target/release/hejka-im"
ls -la "$bin"

step "4. Pakiety"
dist="$root/target/dist"
pkg="$dist/hejka-im_${version}_amd64"
rm -rf "$pkg" && mkdir -p "$pkg/DEBIAN" "$pkg/usr/bin" "$pkg/usr/share/applications" \
    "$pkg/usr/share/icons/hicolor/512x512/apps" "$pkg/usr/share/icons/hicolor/128x128/apps" \
    "$pkg/usr/share/icons/hicolor/32x32/apps" "$pkg/usr/share/doc/hejka-im" "$pkg/usr/share/mime/packages"
install -m 755 "$bin" "$pkg/usr/bin/hejka-im"
install -m 644 packaging/linux/hejka-im.desktop "$pkg/usr/share/applications/hejka-im.desktop"
# Typ plików .hjk; bazę typów odświeża wyzwalacz pakietu shared-mime-info (deb i rpm).
install -m 644 packaging/linux/hejka-im-mime.xml "$pkg/usr/share/mime/packages/hejka-im.xml"
install -m 644 app/icons/icon.png "$pkg/usr/share/icons/hicolor/512x512/apps/hejka-im.png"
install -m 644 app/icons/128x128.png "$pkg/usr/share/icons/hicolor/128x128/apps/hejka-im.png"
install -m 644 app/icons/32x32.png "$pkg/usr/share/icons/hicolor/32x32/apps/hejka-im.png"
install -m 644 LICENSE "$pkg/usr/share/doc/hejka-im/copyright"
size="$(du -sk "$pkg/usr" | cut -f1)"
cat >"$pkg/DEBIAN/control" <<EOF
Package: hejka-im
Version: $version
Section: net
Priority: optional
Architecture: amd64
Installed-Size: $size
Depends: libwebkit2gtk-4.1-0, libgtk-3-0 | libgtk-3-0t64, libgstreamer1.0-0, libgstreamer-plugins-base1.0-0, libgstreamer-plugins-bad1.0-0
Recommends: libayatana-appindicator3-1, libgtk-layer-shell0, gstreamer1.0-plugins-bad, gstreamer1.0-plugins-good, gstreamer1.0-nice
Suggests: xdg-utils
Maintainer: sdorpl
Description: Komunikator internetowy XMPP/Jabber
 Hejka IM to komunikator wzorowany na zachowaniu klasycznych polskich
 komunikatorów: lista kontaktów, rozmowy, pokoje rozmów, archiwum,
 wiele kont naraz, skórki i dodatki (paczki .hjk).
EOF
command -v desktop-file-validate >/dev/null && desktop-file-validate packaging/linux/hejka-im.desktop
dpkg-deb --root-owner-group --build "$pkg" >/dev/null
tar -C "$pkg/usr" -czf "$dist/hejka-im-$version-linux-x86_64.tar.gz" bin share
ls -la "$dist"/*.deb "$dist"/*.tar.gz

# Paczki pakowacza Tauri (bundle w tauri.conf.json jest wyłączony – włączamy go tylko tutaj):
# AppImage i RPM w jednym przebiegu `cargo tauri build`.
bundles=""
[ "$appimage" = 1 ] && bundles="appimage"
[ "$rpm" = 1 ] && bundles="${bundles:+$bundles,}rpm"
if [ -n "$bundles" ] && ! cargo tauri --version >/dev/null 2>&1; then
    echo "Pomijam paczki $bundles: brak cargo-tauri (cargo install tauri-cli --version \"^2\" --locked)" >&2
    bundles=""
fi
if [ -n "$bundles" ]; then
    # AppImage: linuxdeploy pobiera Tauri przy pierwszym użyciu do ~/.cache/tauri. GStreamer razem
    # z wtyczkami (`bundleMediaFramework`): dołączona biblioteka GStreamera szuka wtyczek tylko obok
    # siebie, więc bez nich WebKit nie odtwarza dźwięków (proces strony pada – puste okno), a rozmowy
    # audio nie działają. Zacinanie WebKitGTK w AppImage (DMA-BUF) program wyłącza sam przy starcie
    # (`WEBKIT_DISABLE_DMABUF_RENDERER=1`, gdy jest zmienna `APPIMAGE` – app/src/platform.rs).
    # Wtyczka GStreamera linuxdeploy wymaga `patchelf` w PATH; bez pakietu systemowego – kopia
    # z linuxdeploy pobranego przez Tauri (~/.cache/tauri).
    if [ "$appimage" = 1 ] && ! command -v patchelf >/dev/null; then
        ld_img="$(ls "$HOME"/.cache/tauri/linuxdeploy-*x86_64.AppImage 2>/dev/null | head -1)"
        [ -n "$ld_img" ] || { echo "Brak programu: patchelf (apt install patchelf)" >&2; exit 1; }
        pe_dir="$(mktemp -d)"
        (cd "$pe_dir" && "$ld_img" --appimage-extract usr/bin/patchelf >/dev/null)
        PATH="$pe_dir/squashfs-root/usr/bin:$PATH"
        export PATH
    fi
    # Tylko potrzebne wtyczki GStreamera – z całym zestawem systemu AppImage startował ok. 6 s (opis w pliku listy).
    # Zmienną czyta wtyczka linuxdeploy; katalog AppDir z poprzedniej budowy trzyma stary zestaw – od nowa.
    if [ "$appimage" = 1 ]; then
        gst_dir="$(mktemp -d)"
        tools/gstreamer-set.sh "$gst_dir"
        export GSTREAMER_PLUGINS_DIR="$gst_dir"
        rm -rf target/release/bundle/appimage/*.AppDir
        # libsrtp2 Debiana i Ubuntu szyfruje przez NSS, a NSS ładuje te moduły dopiero w trakcie działania, więc
        # linuxdeploy ich nie widzi. Bez nich (albo z modułami innej wersji z systemu użytkownika) rozmowa się łączy,
        # ale nie ma dźwięku ani obrazu.
        nss_files=""
        if [ -n "$(ldconfig -p | grep -m1 'libsrtp2\.so')" ] \
            && ldd "$(ldconfig -p | sed -n 's/.*libsrtp2\.so.* => //p' | head -1)" | grep -q libnss3; then
            nss_dir="$(dirname "$(ldconfig -p | sed -n 's/.*libnss3\.so .*=> //p' | head -1)")"
            for m in libsoftokn3 libfreebl3 libfreeblpriv3; do
                so="$(ls "$nss_dir/$m.so" "$nss_dir/nss/$m.so" 2>/dev/null | head -1 || true)"
                [ -z "$so" ] || nss_files="${nss_files:+$nss_files,}\"/usr/lib/$m.so\":\"$so\""
            done
        fi
    fi
    # RPM (Fedora; pakowacz Tauri, bez rpmbuild): zależności jak w .deb, nazwy pakietów Fedory.
    # Biblioteki zasobnika pakowacz i tak dopisuje jako wymagane (libayatana-appindicator3.so.1).
    # „Recommends” – warstwa powłoki i wtyczki GStreamera do rozmów.
    rpm_conf='"rpm":{"release":"1","desktopTemplate":"../packaging/linux/hejka-im.desktop",
        "files":{"/usr/share/mime/packages/hejka-im.xml":"../packaging/linux/hejka-im-mime.xml"},
        "depends":["webkit2gtk4.1","gtk3","libayatana-appindicator-gtk3","gstreamer1","gstreamer1-plugins-base",
            "gstreamer1-plugins-bad-free-libs"],
        "recommends":["gtk-layer-shell","gstreamer1-plugins-good",
            "gstreamer1-plugins-bad-free","libnice-gstreamer1","xdg-utils"]}'
    # Informacja o aktualizacji w AppImage (sekcja .upd_info): AppImageUpdate, appimaged, Gear Lever itp.
    # biorą plik .zsync z najnowszego wydania GitHub i dociągają tylko zmienione bloki. Inne źródło –
    # zmienna HEJKA_APPIMAGE_UPDATE (pusta – bez informacji o aktualizacji).
    LDAI_UPDATE_INFORMATION="${HEJKA_APPIMAGE_UPDATE-gh-releases-zsync|sdorpl|Hejka-IM|latest|Hejka-IM_*_amd64.AppImage.zsync}"
    export LDAI_UPDATE_INFORMATION
    [ -n "$LDAI_UPDATE_INFORMATION" ] || unset LDAI_UPDATE_INFORMATION
    (cd app && NO_STRIP=true cargo tauri build --bundles "$bundles" \
        --config '{"bundle":{"active":true,"category":"SocialNetworking",
            "fileAssociations":[{"ext":["hjk"],"mimeType":"application/x-hejka-addon"}],"linux":{"appimage":{"bundleMediaFramework":true,"files":{'"${nss_files:-}"'}},'"$rpm_conf"'}}}') \
        >"$dist/tauri-build.log" 2>&1 || {
        echo "BŁĄD: budowa paczek $bundles – zob. $dist/tauri-build.log" >&2
        tail -20 "$dist/tauri-build.log" >&2
        exit 1
    }
    [ -z "${gst_dir:-}" ] || rm -rf "$gst_dir"
    if [ "$rpm" = 1 ]; then
        rpm_file="$(ls -t target/release/bundle/rpm/*.rpm | head -1)"
        rpm_name="hejka-im-${version}-1.x86_64.rpm"
        install -m 644 "$rpm_file" "$dist/$rpm_name"
        ls -la "$dist/$rpm_name"
    fi
    if [ "$appimage" = 1 ]; then
        lib="$(ls -d target/release/bundle/appimage/*.AppDir | head -1)/usr/lib"
        if [ -e "$lib/libnss3.so" ] && ! { [ -e "$lib/libsoftokn3.so" ] && [ -e "$lib/libfreebl3.so" ]; }; then
            echo "BŁĄD: AppImage ma libnss3 bez modułów libsoftokn3 i libfreebl3 – rozmowy byłyby nieme" >&2
            exit 1
        fi
        img="$(ls -t target/release/bundle/appimage/*.AppImage | head -1)"
        name="Hejka-IM_${version}_amd64.AppImage"
        install -m 755 "$img" "$dist/$name"
        install -m 755 "$img" "$root/$name"
        # .zsync dla nazwy z wydania (zsyncmake z appimagetool robiłby go pod nazwą pakowacza Tauri).
        rm -f target/release/bundle/appimage/*.zsync app/*.AppImage.zsync "$dist"/*.AppImage.zsync
        if [ -n "${LDAI_UPDATE_INFORMATION:-}" ]; then
            if command -v zsyncmake >/dev/null; then
                (cd "$dist" && zsyncmake -u "$name" -o "$name.zsync" "$name" >/dev/null)
                ls -la "$dist/$name.zsync"
            else
                echo "Uwaga: brak zsyncmake (apt install zsync) – AppImage bez pliku .zsync do aktualizacji" >&2
            fi
        fi
        ls -la "$dist/$name"
        # Próba uruchomienia paczki (Xvfb, osobny katalog danych): okno listy musi się pokazać.
        if command -v xvfb-run >/dev/null && command -v xwininfo >/dev/null; then
            smoke="$(mktemp -d)"
            env -u WAYLAND_DISPLAY GDK_BACKEND=x11 HEJKA_DATA_DIR="$smoke" \
                xvfb-run -a -s "-screen 0 800x700x24" sh -c '
                "$1" >"$2/app.log" 2>&1 & pid=$!
                n=0
                until xwininfo -root -tree | grep -q "\"Hejka IM"; do
                    n=$((n + 1)); [ "$n" -lt 30 ] && kill -0 "$pid" 2>/dev/null || { kill "$pid" 2>/dev/null; exit 1; }
                    sleep 1
                done
                kill "$pid"' smoke "$dist/$name" "$smoke" || {
                echo "BŁĄD: AppImage nie pokazuje okna – zob. $smoke/app.log" >&2
                tail -20 "$smoke/app.log" >&2
                exit 1
            }
            rm -rf "$smoke"
            echo "AppImage: okno listy się pokazuje"
        fi
    fi
fi

if [ "$test" = 1 ]; then
    step "5. Test okna i zrzuty ekranu"
    if command -v xvfb-run >/dev/null && command -v import >/dev/null; then
        # Zrzutami testujemy zmiany (scenariusze zmienionych okien uruchamia się osobno); tu tylko
        # próba, że zbudowany program startuje i pokazuje okno. Całość – na prośbę (--full-test).
        if [ "$full" = 1 ]; then
            tools/screenshots.sh "$bin"
        else
            tools/screenshots.sh "$bin" konto
        fi
    else
        echo "(brak xvfb-run lub ImageMagick – pomijam test okna)"
    fi
fi

if [ "$install" = 1 ]; then
    step "6. Instalacja dla użytkownika (~/.local)"
    prefix="$HOME/.local"
    install -D -m 755 "$bin" "$prefix/bin/hejka-im"
    install -D -m 644 packaging/linux/hejka-im.desktop "$prefix/share/applications/hejka-im.desktop"
    install -D -m 644 packaging/linux/hejka-im-mime.xml "$prefix/share/mime/packages/hejka-im.xml"
    install -D -m 644 app/icons/icon.png "$prefix/share/icons/hicolor/512x512/apps/hejka-im.png"
    command -v update-desktop-database >/dev/null && update-desktop-database "$prefix/share/applications" 2>/dev/null || true
    command -v update-mime-database >/dev/null && update-mime-database "$prefix/share/mime" 2>/dev/null || true
    echo "Zainstalowano: $prefix/bin/hejka-im (menu: Hejka IM)"
    echo "Usunięcie: rm $prefix/bin/hejka-im $prefix/share/applications/hejka-im.desktop $prefix/share/icons/hicolor/512x512/apps/hejka-im.png $prefix/share/mime/packages/hejka-im.xml"
fi

printf '\nGotowe. Uruchomienie: %s\n' "$bin"
