#!/usr/bin/env python3
"""Pole opisu zestawu testowego dodatku (`tests/hejka.json` w jego repozytorium) dla tools/screenshots.sh.

Użycie: addon-test.py <katalog dodatku> <pole>   (np. name, steps, server.port)
Brak pola opcjonalnego – pusty wiersz; zły opis – komunikat i kod 1.

Opis: `format` (1), `name`, `build` (skrypt: dostaje katalog wyniku, zostawia `addon.hjk` i serwer testowy),
`steps` (skrypt kroków okna), `server` (opcjonalnie): `bin`, `args`, `port`, `http_port` (HTTP wtyczki).
"""
import json
import re
import sys
from pathlib import Path

FIELDS = {"format", "name", "build", "steps", "server"}
SERVER = {"bin", "args", "port", "http_port"}


def check(d: dict, root: Path) -> None:
    if d.get("format") != 1 or set(d) - FIELDS or not {"name", "build", "steps"} <= set(d):
        raise ValueError("format 1 i pola: name, build, steps, opcjonalnie server")
    for key in ("build", "steps"):
        path = (root / d[key]).resolve()
        if not path.is_relative_to(root) or not path.is_file():
            raise ValueError(f"{key}: nie ma pliku {d[key]}")
    server = d.get("server", {})
    if set(server) - SERVER or (server and "bin" not in server):
        raise ValueError("server: bin, args, port, http_port")
    if not all(re.fullmatch(r"[\w.:/=-]+", a) for a in [server.get("bin", "-"), *server.get("args", [])]):
        raise ValueError("server: nazwa i argumenty bez spacji i znaków powłoki")
    for key in ("port", "http_port"):
        if key in server and not (isinstance(server[key], int) and 1024 <= server[key] <= 65535):
            raise ValueError(f"server.{key}: od 1024 do 65535")


def main() -> int:
    root = Path(sys.argv[1]).resolve()
    try:
        d = json.loads((root / "tests/hejka.json").read_text(encoding="utf-8"))
        check(d, root)
    except (OSError, ValueError, TypeError, AttributeError) as e:
        print(f"{root}/tests/hejka.json: {e}", file=sys.stderr)
        return 1
    value = d
    for part in sys.argv[2].split("."):
        value = value.get(part, "") if isinstance(value, dict) else ""
    print(" ".join(value) if isinstance(value, list) else value)
    return 0


if __name__ == "__main__":
    sys.exit(main())
