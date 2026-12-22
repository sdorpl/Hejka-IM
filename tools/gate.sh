#!/usr/bin/env bash
# Pełna bramka przed commitem: wypisuje GATE OK albo nazwę kroku, który padł, i do 30 linii jego błędu.
# Pełny log nieudanego kroku zostaje w pliku; każdy przebieg ma własny (równoległe sesje się nie mieszają).
set -euo pipefail

cd "$(dirname "$0")/.."
tools/heavy-lock.sh --held || exec tools/heavy-lock.sh "$PWD/tools/gate.sh" "$@"

LOG_FILE="$(mktemp "${TMPDIR:-/tmp}/hejka-gate.XXXXXX")"

# Od pierwszej linii błędu (rustc, clippy, rustfmt, testy); gdy jej nie ma – koniec logu.
show_error() {
    local first
    first="$(grep -nEm1 '^(error(\[|:)|failures:|Diff in )' "$LOG_FILE" | cut -d: -f1 || true)"
    if [ -n "$first" ]; then
        sed -n "${first},$((first + 29))p" "$LOG_FILE"
    else
        tail -n 30 "$LOG_FILE"
    fi
}

run_step() {
    local name="$1"
    shift
    if ! "$@" > "$LOG_FILE" 2>&1; then
        echo "GATE FAILED: $name (cały log: $LOG_FILE):"
        show_error
        exit 1
    fi
}

run_step "cargo fmt --check" cargo fmt --check
run_step "cargo clippy" cargo clippy --all-targets -- -D warnings
run_step "cargo test" cargo test
run_step "i18n check" python3 -I tools/i18n.py check
run_step "sync-agents --check" tools/sync-agents.sh --check
run_step "sync-sdk --check" python3 -I tools/sync-sdk.py --check

rm -f "$LOG_FILE"
echo "GATE OK"
