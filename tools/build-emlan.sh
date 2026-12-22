#!/usr/bin/env bash
# Buduje dodatek sieci EmLan (czat w sieci lokalnej) z osobnego repozytorium (domyślnie
# ../Hejka-EmLan, inaczej HEJKA_EMLAN_DIR): paczkę .hjk.
# Użycie: tools/build-emlan.sh [paczka.hjk]   (domyślnie target/release/emlan.hjk)
# Wymaga: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$PWD/tools/build-emlan.sh" "$@"
emlan=${HEJKA_EMLAN_DIR:-$root/../Hejka-EmLan}
[ -f "$emlan/Cargo.toml" ] || { echo "Brak repozytorium dodatku EmLan w $emlan (HEJKA_EMLAN_DIR)" >&2; exit 1; }
out=${1:-$root/target/release/emlan.hjk}
case "$out" in /*) ;; *) out="$root/$out" ;; esac
export CARGO_TARGET_DIR="$root/target"   # wspólny katalog budowy z programem
"$emlan/tools/build.sh" "$out"
