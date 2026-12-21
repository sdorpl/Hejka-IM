#!/usr/bin/env bash
set -euo pipefail

LOG_FILE="/tmp/hejka-gate.log"
: > "$LOG_FILE"

run_step() {
    local name="$1"
    shift
    if ! "$@" >> "$LOG_FILE" 2>&1; then
        echo "GATE FAILED: $name (pierwsze 30 linii z $LOG_FILE):"
        head -n 30 "$LOG_FILE"
        exit 1
    fi
}

run_step "cargo fmt --check" cargo fmt --check
run_step "cargo clippy" cargo clippy --all-targets -- -D warnings
run_step "cargo test" cargo test
run_step "i18n check" python3 -I tools/i18n.py check
run_step "sync-agents --check" tools/sync-agents.sh --check
run_step "sync-sdk --check" python3 -I tools/sync-sdk.py --check

echo "GATE OK"
