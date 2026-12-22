#!/bin/sh
# Jedno ciężkie zadanie naraz na komputerze: kilka sesji buduje i testuje ten sam program, a dwa przebiegi naraz
# zapychają pamięć, zajmują te same porty testów i psują sobie wyniki. Blokada: plik HEJKA_HEAVY_LOCK (domyślnie
# /srv/build/hejka-heavy.lock). Bez katalogu na ten plik (CI, inny komputer) albo bez `flock` – bez blokady.
#
# Użycie: tools/heavy-lock.sh <polecenie> [argumenty]   # czeka na swoją kolej i uruchamia
#         tools/heavy-lock.sh --held                    # kod 0: blokady nie trzeba już zakładać (ma ją przodek albo jej nie ma)
#         tools/heavy-lock.sh --status                  # kto pracuje, kto czeka, osierocone programy testowe
# Skrypty gate.sh, build-*.sh, screenshots.sh i podobne zakładają blokadę same; wywołane z zadania, które już ją ma,
# nie czekają drugi raz.
set -eu

lock="${HEJKA_HEAVY_LOCK-/srv/build/hejka-heavy.lock}"

available() {
    [ -n "$lock" ] && [ -d "$(dirname "$lock")" ] && command -v flock >/dev/null && [ -r /proc/locks ]
}

# Procesy z blokadą ($1 = holders) albo czekające (waiters); w /proc/locks czekający mają strzałkę „->”.
pids() {
    [ -e "$lock" ] || return 0
    awk -v inode="$(stat -c %i "$lock")" -v want="$1" '
        { wait = ($2 == "->"); pid = wait ? $6 : $5; file = wait ? $7 : $6; n = split(file, part, ":")
          if (part[n] == inode && wait == (want == "waiters")) print pid }' /proc/locks
}

parent() { sed -n 's/^PPid:[[:space:]]*//p' "/proc/$1/status" 2>/dev/null; }

held() {
    available || return 0
    holders=" $(pids holders | tr '\n' ' ')"
    p=$$
    while [ -n "$p" ] && [ "$p" -gt 1 ]; do
        case "$holders" in *" $p "*) return 0 ;; esac
        p="$(parent "$p")"
    done
    return 1
}

show() {
    for p in $(pids "$1"); do
        # Bez pustych wierszy, gdy proces właśnie się skończył.
        ps -o pid=,etime=,args= -p "$p" | cut -c1-200 || true
    done
}

case "${1:-}" in
    "" | -h | --help) sed -n '2,12p' "$0" ;;
    --held) held ;;
    --status)
        available || { echo "Blokada wyłączona (brak katalogu na $lock albo flock)."; exit 0; }
        echo "Pracuje:"; show holders
        echo "Czekają:"; show waiters
        # Programy testowe bez rodzica-skryptu: rodzicem jest init (1) albo systemd użytkownika.
        echo "Osierocone programy testowe (sprawdź właściciela, zanim zamkniesz):"
        ps -u "$(id -u)" -o pid=,ppid=,etime=,args= | grep -E 'Xvfb :|hejka-[a-z]+-testserver|(xmpp|relay)-peer\.py' |
            while read -r pid ppid age args; do
                [ "$ppid" = 1 ] || [ "$(cat "/proc/$ppid/comm" 2>/dev/null)" = systemd ] || continue
                owner="$(tr '\0' '\n' <"/proc/$pid/environ" 2>/dev/null | sed -n 's/^CLAUDE_CODE_SESSION_ID=//p' | head -1)"
                printf '%s %s sesja:%s %s\n' "$pid" "$age" "${owner:-?}" "$args" | cut -c1-200
            done
        ;;
    *)
        if held; then exec "$@"; fi
        busy="$(show holders)"
        [ -z "$busy" ] || printf 'Czekam na swoją kolej, teraz pracuje:\n%s\n' "$busy" >&2
        # -o: programy zostawione w tle nie dziedziczą blokady.
        exec flock -o "$lock" "$@"
        ;;
esac
