#!/usr/bin/env python3
"""Zużycie tokenów Claude Code w tym projekcie: sumy z lokalnych logów sesji, bez treści rozmów.

Użycie: python3 -I tools/token-report.py [--days N | --from RRRR-MM-DD [--to RRRR-MM-DD]] [--logs KATALOG]
Kwoty to szacunek według cennika API (niżej) – do porównywania okresów, nie rachunek.
"""
import argparse
import collections
import datetime as dt
import json
import pathlib
import re
import sys

# USD za 1 mln tokenów: wejście, odczyt z pamięci podręcznej, wyjście (cennik z 2026-11). Zapis do pamięci
# podręcznej (Haiku bez dopłaty za zapytania ponad 100 tys. tokenów): 1,25 × wejście (5 min) albo 2 × wejście (1 h). Nowsza wersja rodziny liczy się po cenie rodziny.
PRICES = {
    "fable": (8.0, 0.20, 40.0),
    "opus": (4.0, 0.20, 20.0),
    "sonnet": (2.0, 0.10, 10.0),
    "haiku": (0.10, 0.01, 0.50),
}
BUILD = re.compile(r"cargo (test|check|clippy|build)")
# Edycja z powłoki: sed -i, zapis przez heredoc, skrypt Pythona zapisujący plik.
SHELL_EDIT = re.compile(r"\bsed -i|\bperl -\w*i|cat >+ ?\S|\btee \S|write_text|\.write\(|git apply|\bpatch -p")
SEARCH = re.compile(r"(^|[;&|]\s*)(sed -n|grep|rg|cat|head|ls|find|graphify)\b")


def family(model):
    return next((f for f in PRICES if f in model), None)


def activity(calls):
    """Czynność zapytania – zgadywana z nazw narzędzi, ścieżek i poleceń."""
    if not calls:
        return "bez narzędzi"
    names = {n for n, _ in calls}
    text = "\n".join(t for _, t in calls)
    if re.search(r"screenshots|\.png|view-preview", text):
        return "zrzuty ekranu"
    if re.search(r"\badb\b", text):
        return "emulator i telefon"
    if re.search(r"gate\.sh|tools/build-|\bgh ", text):
        return "bramka i wydania"
    if BUILD.search(text):
        return "cargo"
    if re.search(r"\.md\b", text) and not re.search(r"\.(rs|js|css|html)\b", text):
        return "dokumentacja"
    if names & {"Edit", "Write"} or SHELL_EDIT.search(text):
        return "edycja kodu"
    if re.search(r"\bgit ", text):
        return "git"
    if names <= {"Read", "Grep", "Glob"} or SEARCH.search(text):
        return "czytanie i szukanie"
    return "reszta"


def read_log(path, start, end):
    """Zapytania (po identyfikatorze) i użyte skille z jednego pliku; uszkodzone wiersze pomija."""
    requests, used = {}, {}
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            try:
                row = json.loads(line)
            except ValueError:
                continue
            msg = row.get("message") if isinstance(row, dict) else None
            if not isinstance(msg, dict) or row.get("type") != "assistant" or not msg.get("id"):
                continue
            try:
                day = dt.datetime.fromisoformat(row["timestamp"].replace("Z", "+00:00")).astimezone().date()
            except (KeyError, ValueError, AttributeError):
                continue
            if not start <= day <= end:
                continue
            req = requests.setdefault(msg["id"], {"model": str(msg.get("model")), "usage": {}, "calls": []})
            req["usage"] = msg.get("usage") or req["usage"]
            content = msg.get("content")
            for block in content if isinstance(content, list) else []:
                if not isinstance(block, dict) or block.get("type") != "tool_use":
                    continue
                data = block.get("input") if isinstance(block.get("input"), dict) else {}
                name = str(block.get("name"))
                req["calls"].append((name, str(data.get("file_path") or data.get("command") or "")))
                if name == "Skill":
                    used[block.get("id")] = f"skill {data.get('skill')}"
                elif name == "Agent":
                    used[block.get("id")] = f"agent {data.get('subagent_type') or 'domyślny'}"
    return requests, used


def cost(req):
    fam = family(req["model"])
    if not fam:
        return None
    price_in, price_cached, price_out = PRICES[fam]
    u = req["usage"]
    n = lambda key: u.get(key) or 0
    hour = (u.get("cache_creation") or {}).get("ephemeral_1h_input_tokens") or 0
    write = hour * 2 * price_in + (n("cache_creation_input_tokens") - hour) * 1.25 * price_in
    context = n("input_tokens") * price_in + n("cache_read_input_tokens") * price_cached + write
    return context / 1e6, n("output_tokens") * price_out / 1e6


def table(title, rows, total, limit=12):
    print(f"\n{title}")
    for name, (count, usd) in sorted(rows.items(), key=lambda r: -r[1][1])[:limit]:
        print(f"  {name:<34}{count:>7}{usd:>10.2f} USD{100 * usd / total if total else 0:>6.0f}%")


def main():
    ap = argparse.ArgumentParser(description="Zużycie tokenów Claude Code w tym projekcie (same sumy).")
    ap.add_argument("--days", type=int, default=7, help="ile ostatnich dni (domyślnie 7)")
    ap.add_argument("--from", dest="start", type=dt.date.fromisoformat, help="od dnia RRRR-MM-DD")
    ap.add_argument("--to", dest="end", type=dt.date.fromisoformat, help="do dnia RRRR-MM-DD (włącznie)")
    ap.add_argument("--logs", type=pathlib.Path, help="katalog logów (domyślnie logi tego projektu)")
    args = ap.parse_args()
    if args.days < 1:
        ap.error("--days musi być dodatnie")
    end = args.end or dt.date.today()
    start = args.start or end - dt.timedelta(days=args.days - 1)
    if start > end:
        ap.error("początek okresu jest po jego końcu")
    root = pathlib.Path(__file__).resolve().parent.parent
    logs = args.logs or pathlib.Path.home() / ".claude/projects" / re.sub(r"[^A-Za-z0-9]", "-", str(root))
    if not logs.is_dir():
        sys.exit(f"Brak katalogu logów: {logs}")

    group = lambda: collections.defaultdict(lambda: [0, 0.0])
    models, acts, sessions, where = group(), group(), group(), group()
    sizes, seen, used, unknown = collections.Counter(), set(), {}, collections.Counter()
    context_usd = output_usd = 0.0
    for path in logs.rglob("*.jsonl"):
        requests, skills = read_log(path, start, end)
        used.update(skills)
        rel = path.relative_to(logs)
        sub = "subagents" in rel.parts
        for rid, req in requests.items():
            if rid in seen:  # wznowiona sesja powtarza wcześniejsze wpisy
                continue
            seen.add(rid)
            usd = cost(req)
            if usd is None:
                unknown[req["model"]] += 1
                continue
            context_usd, output_usd = context_usd + usd[0], output_usd + usd[1]
            who = "subagenci" if sub else "główna sesja"
            for rows, key in ((models, f"{req['model']} ({who})"), (acts, activity(req["calls"])),
                              (sessions, rel.parts[0].removesuffix(".jsonl")[:8]), (where, who)):
                rows[key][0] += 1
                rows[key][1] += sum(usd)
            u = req["usage"]
            size = sum(u.get(k) or 0 for k in ("input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"))
            sizes["do 100 tys." if size < 1e5 else "100–200 tys." if size < 2e5 else "200–400 tys." if size < 4e5
                  else "ponad 400 tys."] += 1

    total, count = context_usd + output_usd, sum(sizes.values())
    print(f"Okres {start} – {end}: {count} zapytań, ok. {total:.2f} USD według cennika API (szacunek)")
    if not count:
        return
    print(f"Kontekst {100 * context_usd / total:.0f}%, pisanie {100 * output_usd / total:.0f}%")
    table("Kto", where, total)
    table("Modele", models, total)
    table("Czynności (przybliżenie)", acts, total)
    table("Najdroższe sesje (z subagentami)", sessions, total, 5)
    print("\nWielkość kontekstu zapytania")
    for name in ("do 100 tys.", "100–200 tys.", "200–400 tys.", "ponad 400 tys."):
        print(f"  {name:<34}{sizes[name]:>7}{100 * sizes[name] / count:>20.0f}%")
    print("\nUżyte skille i subagenci")
    for name, n in collections.Counter(used.values()).most_common(20):
        print(f"  {name:<34}{n:>7}")
    if unknown:
        print("\nPominięte (bez ceny):", ", ".join(f"{m} ×{n}" for m, n in unknown.items()))


if __name__ == "__main__":
    main()
