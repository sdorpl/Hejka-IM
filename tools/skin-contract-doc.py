#!/usr/bin/env python3
"""Rozdział „Kontrakt skórek” w docs/DODATKI.md z app/ui/skin-contract.json (jedno źródło).

Użycie: python3 -I tools/skin-contract-doc.py [--check]
Bez --check przepisuje część między znacznikami <!-- kontrakt:początek --> i <!-- kontrakt:koniec -->;
z --check kończy się kodem 1, gdy rozdział jest nieaktualny.
"""
import json
import sys
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONTRACT = ROOT / "app/ui/skin-contract.json"
DOC = ROOT / "docs/DODATKI.md"
BEGIN = "<!-- kontrakt:początek -->"
END = "<!-- kontrakt:koniec -->"
WIDTH = 118

WINDOW_NAMES = {"*": "Wszystkie okna"}


def wrap(text, indent=""):
    return textwrap.wrap(text, WIDTH, subsequent_indent=indent, break_on_hyphens=False,
                         break_long_words=False)


def listing(items):
    return ", ".join(f"`{k}` ({v})" for k, v in items.items())


def render(c):
    out = []
    out.append(f"### Kontrakt skórek (wersja {c['version']})")
    out.append("")
    out += wrap(
        "Kontrakt to spis tego, czego skórka może używać: okna, części (klasy i identyfikatory), stany, zmienne "
        "i szablony HTML. Źródłem jest plik programu `app/ui/skin-contract.json` (te same dane czytają program "
        "i testy); ten rozdział powstaje z niego (`tools/skin-contract-doc.py`). W obrębie wersji kontraktu "
        "program tylko dodaje; zmiana nazwy albo usunięcie oznacza nową wersję, a stara nazwa działa jeszcze co "
        "najmniej przez jedno wydanie.")
    out.append("")
    for item in [
        "**Wersja**: `\"contract\": 1` w części `skin` (brak = 1). Skórka z wyższą wersją jest odrzucana "
        "z komunikatem „wymaga nowszej wersji programu”.",
        "**Części spoza kontraktu** – instalator nie odrzuca skórki (CSS i tak pominie nieznane klasy), ale "
        "ostrzega, że może przestać działać po aktualizacji programu. Własne klasy i identyfikatory skórki "
        "(np. w szablonach) zaczynaj od `sk-` – nie są ostrzeżeniem i nie zderzą się z programem.",
        "**Okno** rozpoznasz po atrybucie `<html data-hk-window=\"…\">`, np. `[data-hk-window=\"chat\"] .msg "
        "{ … }`. Dawne klasy `body` (w ostatniej kolumnie) działają do końca wersji 1.",
    ]:
        out += wrap("- " + item, "  ")
    out.append("")
    out.append("| Okno | `data-hk-window` | Dawna klasa `body` |")
    out.append("|---|---|---|")
    for name, w in c["windows"].items():
        alias = ", ".join(f"`.{a}`" for a in w["alias"].split()) or "–"
        out.append(f"| {w['description']} | `{name}` | {alias} |")
    out.append("")
    out.append("**Części:**")
    out.append("")
    for win, parts in c["parts"].items():
        label = WINDOW_NAMES.get(win, f"Okno `{win}`")
        out += wrap(f"- {label}: {listing(parts)}.", "  ")
    out.append("")
    out += wrap(f"**Stany:** {listing(c['states'])}.")
    out.append("")
    out += wrap(f"**Zmienne:** {listing(c['variables'])}.")
    out.append("")
    out.append("**Szablony** (opis działania – „Szablony HTML” wyżej):")
    out.append("")
    for name, t in c["templates"].items():
        kind = "szkielet okna" if t.get("skeleton") else "fragment"
        parts = [f"- `{name}` – {kind} `{t['window']}`: {t['description']}."]
        if t.get("markers"):
            parts.append("Znaczniki: " + ", ".join(f"`{{{{{k}}}}}` ({v})" for k, v in t["markers"].items())
                         + ".")
        if t.get("slots"):
            parts.append("Miejsca: " + listing(t["slots"]) + ".")
        if t.get("actions"):
            parts.append("Akcje: " + listing(t["actions"]) + ".")
        if t.get("required"):
            parts.append("Wymagane: " + ", ".join(f"`{r}`" for r in t["required"]) + ".")
        if t.get("optional"):
            parts.append("Nieobowiązkowe: " + ", ".join(f"`{r}`" for r in t["optional"]) + ".")
        out += wrap(" ".join(parts), "  ")
    out.append("")
    out += wrap("**Ikony** (zmienna `--hk-icon-<nazwa>` z obrazkiem, atrybut `data-icon=\"<nazwa>\"` – ikona "
                "w `::before`; zestaw wbudowany – `app/ui/icons/`, podmiana – `skin.icons`; na kolorowym tle – kółka rozmowy, przyciski akcentu, „Zamknij” ramki – jednobarwny znak `--hk-glyph-<nazwa>`, a przy ikonie skórki ona sama):")
    out.append("")
    states = {k: v["description"] for k, v in c["icons"].items() if v["kind"] == "state"}
    actions = {k: v["description"] for k, v in c["icons"].items() if v["kind"] == "action"}
    out += wrap(f"- Stany: {listing(states)}.", "  ")
    out += wrap(f"- Akcje: {listing(actions)}.", "  ")
    return "\n".join(out) + "\n"


def main():
    c = json.loads(CONTRACT.read_text(encoding="utf-8"))
    doc = DOC.read_text(encoding="utf-8")
    try:
        head, rest = doc.split(BEGIN, 1)
        _, tail = rest.split(END, 1)
    except ValueError:
        sys.exit(f"{DOC}: brak znaczników {BEGIN} / {END}")
    new = f"{head}{BEGIN}\n{render(c)}{END}{tail}"
    if "--check" in sys.argv[1:]:
        if new != doc:
            sys.exit("docs/DODATKI.md: rozdział kontraktu nieaktualny – uruchom tools/skin-contract-doc.py")
        return
    if new != doc:
        DOC.write_text(new, encoding="utf-8")


if __name__ == "__main__":
    main()
