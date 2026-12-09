#!/usr/bin/env bash
# Buduje dodatek sieci GG z osobnego repozytorium (domyślnie ../Hejka-GG, inaczej HEJKA_GG_DIR):
# paczkę .hjk i serwer testowy hejka-gg-testserver (do target/release/ – test okna, scenariusz „gg”).
# Użycie: tools/build-gg.sh [paczka.hjk]   (domyślnie target/release/gg.hjk)
# Wymaga: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
gg=${HEJKA_GG_DIR:-$root/../Hejka-GG}
[ -f "$gg/Cargo.toml" ] || { echo "Brak repozytorium dodatku GG w $gg (HEJKA_GG_DIR)" >&2; exit 1; }
out=${1:-$root/target/release/gg.hjk}
case "$out" in /*) ;; *) out="$root/$out" ;; esac
export CARGO_TARGET_DIR="$root/target"   # wspólny katalog budowy z programem
cargo build --release -q --manifest-path "$gg/Cargo.toml" --features testserver --bin hejka-gg-testserver
"$gg/tools/build.sh" "$out"
