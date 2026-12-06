#!/bin/sh
# Generuje AGENTS.md – wyciąg z CLAUDE.md dla Gemini (Antigravity, `agy` wczytuje go sam):
# całość bez części między <!-- tylko-claude --> a <!-- /tylko-claude --> (start sesji, budowa, testy, commity).
# AGENTS.md to zwykły plik, nie dowiązanie; zasady zmienia się tylko w CLAUDE.md.
#
# Użycie: tools/sync-agents.sh           # zapisuje AGENTS.md
#         tools/sync-agents.sh --check   # błąd, gdy AGENTS.md ≠ wyciąg z CLAUDE.md (bramka)
set -eu

cd "$(dirname "$0")/.."

extract() {
    echo '<!-- AGENTS.md – wyciąg z CLAUDE.md dla Gemini (bez części tylko dla Claude); generuje tools/sync-agents.sh – nie edytuj -->'
    awk '$0=="<!-- tylko-claude -->" {skip=1; next} $0=="<!-- /tylko-claude -->" {skip=0; next} !skip {print}' CLAUDE.md | cat -s
}

case "${1:-}" in
    --check)
        if [ -f AGENTS.md ] && [ ! -L AGENTS.md ] && extract | cmp -s - AGENTS.md; then
            exit 0
        fi
        echo "AGENTS.md ≠ wyciąg z CLAUDE.md – uruchom tools/sync-agents.sh" >&2
        exit 1
        ;;
    "")
        tmp="AGENTS.md.tmp.$$"
        extract > "$tmp"
        mv -f "$tmp" AGENTS.md
        ;;
    *)
        echo "Nieznana opcja: $1 (użycie: $0 [--check])" >&2
        exit 2
        ;;
esac
