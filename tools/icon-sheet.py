#!/usr/bin/env python3
"""Arkusz wszystkich ikon wbudowanych (app/ui/icons/) do oceny na zrzucie: 1× i 2×, na jasnym i ciemnym tle,
jednobarwne (`currentColor`) jako maska w kolorze tekstu, kolorowe jako obrazek (jak w oknach). Nazwy i rodzaje – kontrakt skórek.
Pod nimi ikony dodatków z sąsiednich repozytoriów (../Hejka-*/addon) pod nazwami `<dodatek>/<klucz>`, których
szuka zestaw ikon kompozycji (`icon_set`).

Użycie: python3 -I tools/icon-sheet.py [plik.html]   (domyślnie target/screenshots/ikony.html)
Zrzut: google-chrome --headless=new --screenshot=target/screenshots/96-ikony.png --window-size=900,760 \\
       --allow-file-access-from-files file://…/ikony.html   (albo dowolna przeglądarka)
"""
import html
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "app/ui/icons"


def addon_icons():
    """Ikony dodatków: (nazwa w zestawie kompozycji, plik)."""
    for manifest in sorted(ROOT.parent.glob("Hejka-*/addon/addon.json")):
        spec = json.loads(manifest.read_text(encoding="utf-8"))
        icons = {**(spec.get("plugin") or {}).get("icons", {}), **(spec.get("protocol") or {}).get("icons", {}),
                 **((spec.get("plugin") or {}).get("protocol") or {}).get("icons", {})}
        for key, path in sorted(icons.items()):
            file = (manifest.parent / path).resolve()
            if file.is_file() and manifest.parent.resolve() in file.parents:
                yield f"{spec['id']}/{key}", file


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/screenshots/ikony.html"
    contract = json.loads((ROOT / "app/ui/skin-contract.json").read_text(encoding="utf-8"))
    cells = []
    for name, spec in contract["icons"].items():
        url = (ICONS / f"{name}.svg").resolve().as_uri()
        style = (f"-webkit-mask-image:url('{url}');mask-image:url('{url}');background-color:currentColor"
                 if "currentColor" in (ICONS / f"{name}.svg").read_text(encoding="utf-8") else f"background-image:url('{url}')")
        cells.append(f'<div class="c" title="{html.escape(spec["description"])}"><i style="{style}"></i>'
                     f'<i class="x2" style="{style}"></i><span>{html.escape(name)}</span></div>')
    for name, file in addon_icons():
        style = f"background-image:url('{file.as_uri()}')"
        cells.append(f'<div class="c"><i style="{style}"></i><i class="x2" style="{style}"></i>'
                     f'<span>{html.escape(name)}</span></div>')
    body = "".join(cells)
    page = f"""<!DOCTYPE html><html lang="pl"><head><meta charset="utf-8"><title>Ikony Hejka IM</title><style>
body {{ margin: 0; font: 10px sans-serif; display: grid; grid-template-columns: 1fr 1fr; }}
section {{ padding: 6px; display: grid; grid-template-columns: repeat(4, 1fr); gap: 3px 4px; align-content: start; }}
.dark {{ background: #1c2233; color: #c9d4e8; }} .light {{ background: #eef3f8; color: #1b2733; }}
.c {{ display: flex; align-items: center; gap: 4px; min-width: 0; }}
i {{ flex: none; width: 16px; height: 16px; background: center / contain no-repeat;
     -webkit-mask: center / contain no-repeat; mask: center / contain no-repeat; }}
i.x2 {{ width: 32px; height: 32px; }}
span {{ overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
</style></head><body><section class="dark">{body}</section><section class="light">{body}</section></body></html>
"""
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(page, encoding="utf-8")
    print(out)


if __name__ == "__main__":
    main()
