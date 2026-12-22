#!/usr/bin/env python3
"""Wersje językowe strony głównej. Źródłem jest polska `site/index.html`; język to plik `<kod>.json` obok
(klucz – polski tekst, jak w programie: docs/TLUMACZENIA.md) i flaga `site/assets/flagi/<flag>.svg`.

Użycie: build.py <katalog witryny>   zapisuje index.html (polski) i <kod>/index.html
        build.py --update            dopisuje do plików języków brakujące teksty (puste), usuwa nieużywane

Jednostką jest treść elementu z tekstem razem ze znacznikami w środku (<code>, <a>, <kbd>, <strong>).
`data-poza="pl"` na elemencie – element tylko w pozostałych językach.
Brak tłumaczenia przerywa budowę. Leży w `site/`, bo publikacja pobiera tylko ten katalog.
"""
import json
import re
import sys
from html import escape
from pathlib import Path

HERE = Path(__file__).resolve().parent
SITE = "https://hejka-im.github.io/"
SOURCE = "pl"
UNIT = re.compile(r"(<(title|h1|h2|h3|p|dt|dd|summary|figcaption|span|a)(?=[\s>])[^>]*>)((?:(?!<(?:p|h[1-6]|dl|ul|img|span(?! data-latest)|a class|div)\b).)*?)(</\2>)", re.S)
CODE = re.compile(r'("(?:name|id)": ")([^"]+)(")|(?<=\n    ")([^"\n]+)(?=",\n)')
ATTRIBUTE = re.compile(r'(\s(?:alt|aria-label|title)=")([^"]+)(")')
META = re.compile(r'(<meta (?:name="description"|property="og:(?:title|description)") content=")([^"]+)(")')
WORD = re.compile(r"[^\W\d_]{2}")


def key(text):
    return " ".join(text.replace("\u00a0", " ").split())


def translate(page, tr):
    """Przechodzi po tekstach strony; `tr(klucz)` zwraca tłumaczenie albo None (bez zmian)."""

    def unit(m):
        k = key(m[3])
        t = tr(k) if WORD.search(re.sub(r"<[^>]+>", "", k)) else None
        return m[0] if t is None else m[1] + t + m[4]

    def attr(m):
        t = tr(key(m[2]))
        return m[0] if t is None else m[1] + escape(t) + m[3]

    out = []
    # Kod przykładu – osobno: tylko napisy, bez rozbijania składni.
    for part in re.split(r"(<pre>.*?</pre>|<!--.*?-->)", page, flags=re.S):
        if part.startswith("<pre>"):
            part = CODE.sub(lambda m: m[1] + (tr(m[2]) or m[2]) + m[3] if m[1] else tr(m[4]) or m[4], part)
        elif not part.startswith("<!--"):
            part = UNIT.sub(unit, part)
            part = ATTRIBUTE.sub(attr, META.sub(attr, part))
        out.append(part)
    return "".join(out)


def load():
    langs = {p.stem: json.loads(p.read_text(encoding="utf-8")) for p in sorted(HERE.glob("*.json"))}
    return {SOURCE: langs.pop(SOURCE), **langs}


def head_links(langs):
    links = [(c, SITE if c == SOURCE else f"{SITE}{c}/") for c in langs]
    links.append(("x-default", f"{SITE}en/" if "en" in langs else SITE))
    return "\n".join(f'  <link rel="alternate" hreflang="{c}" href="{u}">' for c, u in links)


def switch(langs, code):
    """Flagi pozostałych języków."""
    root = "" if code == SOURCE else "../"
    items = []
    for c, l in langs.items():
        if c == code:
            continue
        href = (root or "./") if c == SOURCE else f"{root}{c}/"
        label = escape(l["label"])
        items.append(f'<a class="lang" href="{href}" hreflang="{c}" lang="{c}" title="{label}" aria-label="{label}">'
                     f'<img src="{root}assets/flagi/{l["flag"]}.svg" alt="" width="24" height="16"></a>')
    return '<span class="langs">' + "".join(items) + "</span>"


def render(page, langs, code):
    texts, missing = langs[code].get("texts", {}), []

    def tr(k):
        if code == SOURCE:
            return None
        if not texts.get(k):
            missing.append(k)
        return texts.get(k) or None

    page = re.sub(rf'\n[^\n]*<(\w+)[^>]* data-poza="{code}".*?</\1>', "", page, flags=re.S)
    page = re.sub(r' data-poza="\w+"', "", page)
    page = translate(page, tr)
    if missing:
        sys.exit(f"Brak tłumaczenia ({code}):\n  " + "\n  ".join(missing))
    page = page.replace("  <!-- języki: hreflang -->", head_links(langs)).replace("<!-- języki: flagi -->", switch(langs, code))
    page = page.replace('<html lang="pl">', f'<html lang="{code}" data-langs="{" ".join(langs)}">')
    if code != SOURCE:
        page = page.replace(f'content="{SITE}"', f'content="{SITE}{code}/"')
        page = re.sub(r'(src|href|poster)="(?=assets/|sdk\.html|skorki\.html)', r'\1="../', page)
    return page


def main():
    page = (HERE.parent / "index.html").read_text(encoding="utf-8")
    langs = load()
    if sys.argv[1:] == ["--update"]:
        keys = {}
        translate(page, lambda k: keys.setdefault(k))
        for code, l in langs.items():
            if code != SOURCE:
                l["texts"] = {k: l["texts"].get(k, "") for k in keys}
                (HERE / f"{code}.json").write_text(json.dumps(l, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                print(f"{code}: {len(keys)} tekstów, bez tłumaczenia: {sum(not v for v in l['texts'].values())}")
        return
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = Path(sys.argv[1])
    for code in langs:
        target = out if code == SOURCE else out / code
        target.mkdir(parents=True, exist_ok=True)
        (target / "index.html").write_text(render(page, langs, code), encoding="utf-8")


if __name__ == "__main__":
    main()
