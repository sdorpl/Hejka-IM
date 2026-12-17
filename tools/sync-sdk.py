#!/usr/bin/env python3
"""Synchronizacja programu z repozytorium SDK wtyczek (`../Hejka-IM-SDK`, inne miejsce – zmienna HEJKA_SDK).

Program jest źródłem dla części SDK, które muszą się z nim zgadzać:
- pliki wspólne – kopiowane bajt w bajt (`SHARED`): narzędzie paczek i wtyczka „Przekaźnik”
  (w programie moduł testów hosta, w SDK przykład dla autorów);
- wersja programu i API wtyczek – w README SDK i w `Cargo.toml` przykładu „Przekaźnik”;
- strona `docs/sdk.html` SDK – aktualna względem `docs/WTYCZKI.md` (generator SDK `tools/sdk-site.py`).

Opis API (`docs/WTYCZKI.md`) i przykłady wtyczek żyją tylko w SDK – zmienia się je tam (osobny commit w SDK).

Użycie:
    python3 -I tools/sync-sdk.py           # zapis do SDK (potem commit w repozytorium SDK)
    python3 -I tools/sync-sdk.py --check   # kod 1, gdy SDK odbiega od programu (bramka); bez SDK – ostrzeżenie, kod 0
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SDK = Path(os.environ.get("HEJKA_SDK") or ROOT.parent / "Hejka-IM-SDK").resolve()

# (plik programu, plik SDK)
SHARED = [
    ("tools/pack-addon.py", "tools/pack-addon.py"),
    ("crates/hejka-net-demo/src/lib.rs", "examples/przekaznik/src/lib.rs"),
]


def program_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"', text, re.M | re.S)
    if not m:
        raise SystemExit("brak version w [workspace.package] Cargo.toml")
    return m.group(1)


def plugin_api() -> str:
    text = (ROOT / "crates/hejka-theme/src/plugin.rs").read_text(encoding="utf-8")
    m = re.search(r"^pub const API: u32 = (\d+);", text, re.M)
    if not m:
        raise SystemExit("brak `pub const API` w crates/hejka-theme/src/plugin.rs")
    return m.group(1)


# (plik SDK, wzorzec z grupami: przed, wartość, po; funkcja wartości)
def stamps(version: str, api: str) -> list[tuple[str, re.Pattern[str], str]]:
    return [
        ("README.md", re.compile(r"(programowi Hejka IM \*\*)([^*]+)(\*\*)"), version),
        ("README.md", re.compile(r"(\(API wtyczek )(\d+)(\))"), api),
        ("examples/przekaznik/Cargo.toml", re.compile(r'(?m)(^version = ")([^"]+)(")'), version),
    ]


def main() -> int:
    check = "--check" in sys.argv[1:]
    if not (SDK / "docs" / "WTYCZKI.md").is_file():
        msg = f"brak repozytorium SDK w {SDK} (ustaw HEJKA_SDK)"
        if check:
            print(f"UWAGA: {msg} – synchronizacja z SDK niesprawdzona", file=sys.stderr)
            return 0
        raise SystemExit(msg)

    diffs: list[str] = []
    for src, dst in SHARED:
        data = (ROOT / src).read_bytes()
        target = SDK / dst
        if target.is_file() and target.read_bytes() == data:
            continue
        diffs.append(f"{dst} ≠ {src}")
        if not check:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)

    version, api = program_version(), plugin_api()
    for rel, pattern, value in stamps(version, api):
        path = SDK / rel
        text = path.read_text(encoding="utf-8")
        m = pattern.search(text)
        if not m:
            diffs.append(f"{rel}: brak miejsca na „{value}” ({pattern.pattern})")
            continue
        if m.group(2) == value:
            continue
        diffs.append(f"{rel}: {m.group(2)} → {value}")
        if not check:
            path.write_text(text[: m.start(2)] + value + text[m.end(2) :], encoding="utf-8")

    site = [sys.executable, "-I", str(SDK / "tools" / "sdk-site.py")]
    if subprocess.run([*site, "--check"], capture_output=True).returncode != 0:
        diffs.append("docs/sdk.html nieaktualny względem docs/WTYCZKI.md")
        if not check:
            subprocess.run(site, check=True, capture_output=True)

    if not diffs:
        if not check:
            print(f"SDK zgodne z programem ({SDK})")
        return 0
    if check:
        print(f"SDK ({SDK}) odbiega od programu – uruchom python3 -I tools/sync-sdk.py i zrób commit w SDK:",
              file=sys.stderr)
        for d in diffs:
            print(f"  {d}", file=sys.stderr)
        return 1
    print(f"Zaktualizowano SDK ({SDK}) – zrób commit w repozytorium SDK:")
    for d in diffs:
        print(f"  {d}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
