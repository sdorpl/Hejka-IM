#!/bin/sh
# Budowa dla Windows x86_64 na Linuksie (kompilacja skrośna, bez Windows i bez Visual Studio):
#   1. wymagania: cel Rust x86_64-pc-windows-msvc, cargo-xwin (pobiera nagłówki i biblioteki MSVC/SDK
#      do ~/.cache/cargo-xwin i sam dokłada clang-cl i lld-link), clang i llvm-ar z LLVM (katalog LLVM
#      dokładany do PATH – llvm-ar bywa w /usr/bin tylko z numerem wersji),
#   2. budowa wydania hejka-im.exe (WebView2Loader wkompilowany – jeden plik),
#   3. archiwum target/dist/hejka-im-<wersja>-windows-x86_64.zip (program, LICENSE, CZYTAJ.txt),
#   4. instalator NSIS target/dist/hejka-im-<wersja>-windows-x86_64-setup.exe (pakowacz Tauri; makensis
#      z PATH albo z ~/.local/nsis – rozpakowany pakiet Debiana `nsis` i `nsis-common`, bez sudo:
#      `apt-get download nsis nsis-common` i `dpkg-deb -x <plik> ~/.local/nsis`); --no-installer – bez niego.
#
# Bramki i testu okna tu nie ma (uruchom tools/build-linux.sh albo bramkę z CLAUDE.md przed wydaniem).
# Program wymaga WebView2 Runtime (w Windows 10 i 11 jest od 2021 r.; instalator doinstaluje go, gdy brak).
#
# Użycie: tools/build-windows.sh [--no-installer]
set -eu

cd "$(dirname "$0")/.."
root="$(pwd)"
target=x86_64-pc-windows-msvc
installer=1
case " $* " in *" --help "* | *" -h "*) ;; *) tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$root/tools/build-windows.sh" "$@" ;; esac
case "${1:-}" in
    "") ;;
    --no-installer) installer=0 ;;
    -h | --help) sed -n '2,14p' "$0"; exit 0 ;;
    *) echo "Nieznana opcja: $1" >&2; exit 2 ;;
esac

need() { command -v "$1" >/dev/null || { echo "Brak programu: $1 ($2)" >&2; exit 1; }; }

# llvm-ar i llvm-lib bywają tylko z numerem wersji w /usr/bin – katalog LLVM ma nazwy bez numeru.
for d in /usr/lib/llvm-*/bin; do
    [ -x "$d/llvm-ar" ] && PATH="$d:$PATH"
done
export PATH
need cargo-xwin "cargo install cargo-xwin --locked"
need clang "pakiet clang"
need llvm-ar "pakiet llvm"
need zip "pakiet zip"
rustup target list --installed | grep -qx "$target" || rustup target add "$target"

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
dist="$root/target/dist"
mkdir -p "$dist"

# Biblioteka uruchomieniowa C wbudowana (crt-static) – bez tego program wymaga VCRUNTIME140.dll
# (Visual C++ Redistributable), którego w czystym Windows nie ma, i wcale się nie uruchamia.
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static"

echo "== Budowa hejka-im.exe $version ($target)"
cargo xwin build --release --target "$target" -p hejka-app >"$dist/windows-build.log" 2>&1 || {
    echo "BŁĄD: budowa – zob. $dist/windows-build.log" >&2
    grep -E '^error' -A8 "$dist/windows-build.log" | head -40 >&2
    exit 1
}
exe="$root/target/$target/release/hejka-im.exe"
[ -f "$exe" ] || { echo "BŁĄD: brak $exe" >&2; exit 1; }

echo "== Archiwum"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
dir="$stage/hejka-im-$version"
mkdir -p "$dir"
cp "$exe" "$dir/hejka-im.exe"
cp LICENSE "$dir/LICENSE.txt"
cat >"$dir/CZYTAJ.txt" <<EOF
Hejka IM $version – Windows x86_64 (64-bit)

Uruchom hejka-im.exe. Instalacja nie jest potrzebna; ustawienia i archiwum są w %APPDATA%\\pl.hejka.im.
Program używa WebView2 Runtime (Microsoft Edge WebView2) – jest w Windows 10 i 11; gdyby go brakowało:
https://developer.microsoft.com/microsoft-edge/webview2/

Licencja: GPL-3.0 (LICENSE.txt).
EOF
zipfile="$dist/hejka-im-$version-windows-x86_64.zip"
rm -f "$zipfile"
(cd "$stage" && zip -qr9 "$zipfile" "hejka-im-$version")
echo "Gotowe: $zipfile ($(du -h "$zipfile" | cut -f1))"

[ "$installer" = 1 ] || exit 0
echo "== Instalator NSIS"
if ! command -v makensis >/dev/null && [ -x "$HOME/.local/nsis/usr/bin/makensis" ]; then
    PATH="$HOME/.local/nsis/usr/bin:$PATH"
    export NSISDIR="$HOME/.local/nsis/usr/share/nsis"
fi
need makensis "pakiet nsis (albo ~/.local/nsis – zob. nagłówek)"
# Pakowacz Tauri buduje program jeszcze raz w tym samym katalogu (bez zmian – tylko łączy).
(cd app && cargo tauri build --runner cargo-xwin --target "$target" --bundles nsis \
    -c '{"bundle":{"active":true,"fileAssociations":[{"ext":["hjk"],"name":"HejkaIM.Addon","description":"Dodatek Hejka IM"}]}}') >"$dist/windows-nsis.log" 2>&1 || {
    echo "BŁĄD: instalator – zob. $dist/windows-nsis.log" >&2
    tail -30 "$dist/windows-nsis.log" >&2
    exit 1
}
setup="$(ls -t "$root/target/$target/release/bundle/nsis/"*-setup.exe 2>/dev/null | head -1)"
[ -n "$setup" ] || { echo "BŁĄD: brak instalatora w target/$target/release/bundle/nsis/" >&2; exit 1; }
cp "$setup" "$dist/hejka-im-$version-windows-x86_64-setup.exe"
echo "Gotowe: $dist/hejka-im-$version-windows-x86_64-setup.exe ($(du -h "$setup" | cut -f1))"
