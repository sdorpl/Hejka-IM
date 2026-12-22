#!/usr/bin/env bash
# Buduje dodatek sieci IRC z osobnego repozytorium (domyślnie ../Hejka-IRC, inaczej HEJKA_IRC_DIR):
# paczkę .hjk i serwer testowy hejka-irc-testserver (do target/release/).
# Użycie: tools/build-irc.sh [paczka.hjk]   (domyślnie target/release/irc.hjk)
# Wymaga: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$PWD/tools/build-irc.sh" "$@"
irc=${HEJKA_IRC_DIR:-$root/../Hejka-IRC}
[ -f "$irc/Cargo.toml" ] || { echo "Brak repozytorium dodatku IRC w $irc (HEJKA_IRC_DIR)" >&2; exit 1; }
out=${1:-$root/target/release/irc.hjk}
case "$out" in /*) ;; *) out="$root/$out" ;; esac
export CARGO_TARGET_DIR="$root/target"   # wspólny katalog budowy z programem
cargo build --release -q --manifest-path "$irc/Cargo.toml" --features testserver --bin hejka-irc-testserver
"$irc/tools/build.sh" "$out"
