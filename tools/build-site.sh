#!/usr/bin/env bash
# Składa witrynę Hejka IM (GitHub Pages) w jednym katalogu:
#   site/              → strona główna (polska; inne języki w <kod>/ składa site/_jezyki/build.py) i jej zasoby,
#   docs/index.html    → skorki.html (poradnik skórek i dodatków),
#   SDK docs/sdk.html  → sdk.html (API wtyczek; repozytorium Hejka-IM-SDK, inne miejsce – HEJKA_SDK).
# Publikuje ją repozytorium Hejka-IM/hejka-im.github.io (przepływ pages.yml) – https://hejka-im.github.io/
# Użycie: tools/build-site.sh [katalog-wyjściowy]   (domyślnie target/site)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$ROOT/target/site}"
SDK="${HEJKA_SDK:-$ROOT/../Hejka-IM-SDK}"

if [[ ! -f "$SDK/docs/sdk.html" ]]; then
  echo "Brak $SDK/docs/sdk.html – ustaw HEJKA_SDK na katalog repozytorium Hejka-IM-SDK" >&2
  exit 1
fi

rm -rf "$OUT"
mkdir -p "$OUT"
cp -r "$ROOT/site/." "$OUT/"
rm -rf "$OUT/_jezyki"
python3 -I "$ROOT/site/_jezyki/build.py" "$OUT"
cp "$ROOT/docs/index.html" "$OUT/skorki.html"
# Odnośnik SDK do „poradnika twórcy” (w SDK: index.html obok) prowadzi na witrynie do skorki.html.
sed 's/href="index\.html"/href="skorki.html"/g' "$SDK/docs/sdk.html" > "$OUT/sdk.html"
touch "$OUT/.nojekyll"

for page in "$OUT"/{index,skorki,sdk}.html "$OUT"/*/index.html; do
  [[ -s "$page" ]] || { echo "Pusta strona: $page" >&2; exit 1; }
done
# Każdy plik z assets/, do którego odwołuje się strona główna (każdy język) albo jej arkusz, musi istnieć (nazwy zrzutów – docs/ZRZUTY-WITRYNY.md).
{ grep -ohE 'assets/[A-Za-z0-9_./-]+' "$OUT/index.html" "$OUT"/*/index.html
  grep -oE 'ikony/[a-z-]+\.svg' "$OUT/assets/site.css" | sed 's|^|assets/|'; } | sort -u | while read -r file; do
  [[ -s "$OUT/$file" ]] || { echo "Brak pliku: $file" >&2; exit 1; }
done
echo "Witryna: $OUT ($(du -sh "$OUT" | cut -f1))"
