#!/usr/bin/env bash
# Zestaw wtyczek GStreamera do AppImage: kopiuje do KATALOGU wtyczki z packaging/linux/gstreamer-plugins.txt.
# Brak obowiązkowej = błąd. Do prób na komputerze:
#   tools/gstreamer-set.sh /tmp/gst && GST_PLUGIN_SYSTEM_PATH_1_0=/tmp/gst GST_REGISTRY=/tmp/gst.bin cargo test …
# Użycie: tools/gstreamer-set.sh KATALOG
set -euo pipefail
out="${1:?podaj katalog docelowy}"
list="$(cd "$(dirname "$0")/.." && pwd)/packaging/linux/gstreamer-plugins.txt"
src="${GSTREAMER_PLUGINS_DIR:-/usr/lib/$(uname -m)-linux-gnu/gstreamer-1.0}"
[ -d "$src" ] || src=/usr/lib/gstreamer-1.0
mkdir -p "$out"
missing=""
while read -r a b; do
    case "$a" in
        "" | "#"*) continue ;;
        "?") name="$b" need=0 ;;
        *) name="$a" need=1 ;;
    esac
    if [ -f "$src/libgst$name.so" ]; then
        cp "$src/libgst$name.so" "$out/"
    elif [ "$need" = 1 ]; then
        missing="$missing $name"
    else
        skipped="${skipped:-} $name"
    fi
done <"$list"
if [ -n "$missing" ]; then
    echo "Brak wtyczek GStreamera ($src):$missing" >&2
    exit 1
fi
echo "Wtyczki GStreamera: $(find "$out" -name '*.so' | wc -l)${skipped:+; nieobowiązkowe, których nie ma:$skipped}"
