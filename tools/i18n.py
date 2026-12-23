#!/usr/bin/env python3
"""Tłumaczenia interfejsu Hejka IM (opis: docs/TLUMACZENIA.md). Kluczem jest polski tekst z kodu.

Użycie: tools/i18n.py update <kod> [nazwa]   zakłada albo uzupełnia app/lang/<kod>.json (nowe teksty puste,
                                             nieużywane usunięte)
        tools/i18n.py pseudo <plik.json>     sztuczny język do testu okien (HEJKA_TEST_LANG)
        tools/i18n.py report                 ile polskich tekstów w kodzie czeka jeszcze na tr()
        tools/i18n.py check                  kontrola w bramce: wywołania tr() i katalogi
"""
import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UI = ROOT / "app/ui"
LANG = ROOT / "app/lang"
# Szablony wbudowane i skórek dołączonych do programu; tekst wokół znaczników {{…}} to osobne klucze.
TEMPLATES = [*sorted((UI / "templates").glob("*.html")), *sorted((ROOT / "docs/przyklady").glob("*/szablony/*.html"))]
RUST = [ROOT / "app/src", *sorted((ROOT / "crates").glob("*/src"))]
ATTRIBUTES = {"title", "placeholder", "aria-label", "alt"}  # ta sama lista w app/ui/i18n.js
POLISH = re.compile("[ąćęłńóśźżĄĆĘŁŃÓŚŹŻ]")
STR = r'"(?:[^"\\]|\\.)*"'
# Komentarz albo napis – napis pierwszy, żeby „//” w adresie nie był komentarzem.
JS_SKIP = re.compile(rf"({STR}|`(?:[^`\\]|\\.)*`)|//[^\n]*|/\*.*?\*/", re.S)
JS_CALL = re.compile(rf"(?<![\w.$])tr\(\s*({STR})")
JS_BAD = re.compile(r'(?<![\w.$])(?<!function )(trn?)\(\s*(?![")\s])([^\n]{0,40})')
JS_PLURAL = re.compile(rf"(?<![\w.$])trn\((?:[^\"]*?),\s*({STR}),\s*({STR}),\s*({STR})")
RS_CALL = re.compile(rf"\btr(?:_mark)?!\(\s*({STR})", re.S)
RS_PLURAL = re.compile(rf"\btrn!\([^\"]*?,\s*({STR}),\s*({STR}),\s*({STR})", re.S)
VOID = {"meta", "link", "img", "input", "br", "hr", "source", "wbr"}


def literal(s):
    """Treść napisu JS albo Rust (Rust: `\\` na końcu wiersza łączy wiersze)."""
    s = re.sub(r"\\\n\s*", "", s)
    s = re.sub(r"\\u\{([0-9a-fA-F]+)\}", lambda m: chr(int(m[1], 16)), s).replace("\\'", "'")
    return json.loads(s, strict=False)


def strip_js(text):
    return JS_SKIP.sub(lambda m: m[1] or " ", text)


def strip_rust(text):
    # Testy na końcu pliku nie są tekstami programu.
    text = re.split(r"\n#\[cfg\(test\)\]\n(?:mod|pub\(crate\) mod) ", text)[0]
    # Znak `'"'` nie otwiera napisu.
    return re.sub(rf"({STR})|'\\?\"'|//[^\n]*", lambda m: m[1] or " ", text, flags=re.S)


class Page(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.texts, self.stack = [], []

    def handle_starttag(self, tag, attrs):
        if tag not in VOID:
            self.stack.append(tag)
        self.texts += [v for k, v in attrs if k in ATTRIBUTES and v]

    def handle_startendtag(self, tag, attrs):
        self.texts += [v for k, v in attrs if k in ATTRIBUTES and v]

    def handle_endtag(self, tag):
        if tag in self.stack:
            while self.stack.pop() != tag:
                pass

    def handle_data(self, data):
        if not {"script", "style"} & set(self.stack):
            self.texts.append(" ".join(data.split()))


def js_files():
    return [f for f in sorted(UI.glob("*.js")) if f.name != "i18n.js"]


def rust_files():
    return [f for d in RUST for f in sorted(d.rglob("*.rs")) if f.name != "i18n.rs" and "testserver" not in str(f)]


def collect():
    """Teksty programu w kolejności plików: klucz → True, gdy to odmiana przez liczby."""
    found = {}
    for f in [*sorted(UI.glob("*.html")), *TEMPLATES]:
        page = Page()
        page.feed(f.read_text(encoding="utf-8"))
        for t in (" ".join(p.split()) for x in page.texts for p in re.split(r"\{\{.*?\}\}", x)):
            if re.search(r"[^\W\d_]{2}", t):
                found.setdefault(t, False)
    for files, strip, call, plural in ((js_files(), strip_js, JS_CALL, JS_PLURAL),
                                       (rust_files(), strip_rust, RS_CALL, RS_PLURAL)):
        for f in files:
            text = strip(f.read_text(encoding="utf-8"))
            for m in call.finditer(text):
                found.setdefault(literal(m[1]), False)
            for m in plural.finditer(text):
                found["|".join(literal(x) for x in m.groups())] = True
    return found


def save(path, language, name, texts):
    body = json.dumps({"language": language, "name": name, "texts": texts}, ensure_ascii=False, indent=2)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(body + "\n", encoding="utf-8")


def update(code, name=None):
    if not re.fullmatch(r"[a-z]{2,3}(-[A-Z]{2})?", code) or code == "pl":
        sys.exit(f"Zły kod języka: {code}")
    path = LANG / f"{code}.json"
    old = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {"name": code, "texts": {}}
    texts = {k: old["texts"].get(k, {"other": ""} if plural else "") for k, plural in collect().items()}
    save(path, code, name or old["name"], texts)
    empty = sum(1 for v in texts.values() if not (v.get("other") if isinstance(v, dict) else v))
    print(f"{path.relative_to(ROOT)}: {len(texts)} tekstów, bez tłumaczenia: {empty}")


def pseudo(path):
    letters = str.maketrans("aeiouyAEIOUYcnsz", "åëïøüýÅËÏØÜÝçñšž")

    def change(t):
        parts = re.split(r"(\{\w+\})", t)
        return "[" + "".join(p if p.startswith("{") else p.translate(letters) for p in parts) + "]"

    texts = {}
    for key, plural in collect().items():
        forms = key.split("|")
        texts[key] = {"one": change(forms[0]), "other": change(forms[2])} if plural else change(key)
    save(Path(path), "en-XA", "Pseudo", texts)
    print(f"{path}: {len(texts)} tekstów")


def report():
    total = 0
    for files, strip, marked in ((js_files(), strip_js, (JS_CALL, JS_PLURAL)), (rust_files(), strip_rust, (RS_CALL, RS_PLURAL))):
        for f in files:
            text = strip(f.read_text(encoding="utf-8"))
            for r in marked:
                text = r.sub("", text)
            # Napisy (także szablony) z polskimi literami – przybliżenie: teksty bez nich („Dodaj”) nie są liczone.
            left = [s for s in re.findall(rf"{STR}|`(?:[^`\\]|\\.)*`", text) if POLISH.search(s)]
            if left:
                total += len(left)
                print(f"{len(left):5}  {f.relative_to(ROOT)}")
    print(f"{total:5}  razem; objęte tłumaczeniem: {len(collect())}")


def check():
    errors = []
    for f in js_files():
        text = strip_js(f.read_text(encoding="utf-8"))
        for m in JS_BAD.finditer(text):
            if m[1] == "tr":
                errors.append(f"{f.relative_to(ROOT)}: tr() tylko ze stałym napisem w cudzysłowie: {m[0].strip()}")
        if len(re.findall(r"(?<![\w.$])trn\(", text)) != len(JS_PLURAL.findall(text)):
            errors.append(f"{f.relative_to(ROOT)}: trn() wymaga liczby i trzech stałych napisów")
    known = collect()
    for path in sorted(LANG.glob("*.json")):
        texts = json.loads(path.read_text(encoding="utf-8"))["texts"]
        if set(texts) != set(known):
            errors.append(f"{path.relative_to(ROOT)}: nieaktualny – uruchom tools/i18n.py update {path.stem}")
    if errors:
        sys.exit("\n".join(errors))


if __name__ == "__main__":
    args = sys.argv[1:]
    commands = {"update": (update, 1, 2), "pseudo": (pseudo, 1, 1), "report": (report, 0, 0), "check": (check, 0, 0)}
    if not args or args[0] not in commands or not commands[args[0]][1] <= len(args) - 1 <= commands[args[0]][2]:
        sys.exit(__doc__)
    commands[args[0]][0](*args[1:])
