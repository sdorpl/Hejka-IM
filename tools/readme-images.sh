#!/usr/bin/env bash
# Grafiki do README.md i README.en.md: docs/readme/grafiki.html → docs/readme/*.webp (Chrome bez okna, ImageMagick).
# Uruchom po podmianie zrzutów w site/assets/img. Ikony (docs/readme/ikony) to ikony programu (app/ui/icons) na kafelku.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CHROME="${CHROME:-google-chrome}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
shot() { # nazwa zapytanie wysokość
  "$CHROME" --headless=new --no-sandbox --user-data-dir="$TMP/chrome" --hide-scrollbars --force-device-scale-factor=2 \
    --default-background-color=00000000 --virtual-time-budget=4000 --window-size="1280,$3" \
    --screenshot="$TMP/$1.png" "file://$ROOT/docs/readme/grafiki.html?$2" >/dev/null 2>&1
  convert "$TMP/$1.png" -strip -quality 88 "$ROOT/docs/readme/$1.webp"
}
shot baner-pl 'g=baner&l=pl' 520
shot baner-en 'g=baner&l=en' 520
shot skorki 'g=skorki' 400
shot telefon 'g=telefon' 560
ls -l "$ROOT"/docs/readme/*.webp
