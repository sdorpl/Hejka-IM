#!/usr/bin/env bash
# Buduje dodatek sieci GG: moduł WASM (crates/hejka-gg, cel wasm32-unknown-unknown) i paczkę .hjk.
# Użycie: tools/build-gg.sh [paczka.hjk]   (domyślnie target/dist/gg-<wersja>.hjk)
# Wymaga: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")/.."
ver=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' crates/hejka-gg/addon/addon.json)
out=${1:-target/dist/gg-$ver.hjk}
cargo build --release -p hejka-gg --lib --target wasm32-unknown-unknown
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp -R crates/hejka-gg/addon/. "$stage/"   # opis i ikony stanów
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/hejka_gg.wasm" "$stage/gg.wasm"
mkdir -p "$(dirname "$out")"
python3 -I tools/pack-addon.py "$stage" "$out"
