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
#
# Ochrona komputera: zadanie rusza, gdy wolnej pamięci jest co najmniej HEJKA_MIN_FREE_MB (domyślnie 6144; czeka do
# HEJKA_MEM_WAIT = 120 s, potem kod 75). Dostaje niski priorytet i limit pamięci: tyle, ile było wolne, bez 2048 MB
# zapasu dla systemu (HEJKA_RESERVE_MB), najwyżej 75% całej. Po przekroczeniu system kończy samo zadanie. Limit
# wymaga systemd użytkownika; bez niego zostają kontrola pamięci i priorytet.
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

mem_mb() { awk -v key="$1:" '$1 == key { print int($2 / 1024) }' /proc/meminfo; }

# Uruchamia polecenie pod limitem pamięci i z niskim priorytetem (blokadę ma już przodek).
limited() {
    need="${HEJKA_MIN_FREE_MB:-6144}" waited=0
    while free="$(mem_mb MemAvailable)" && [ "$free" -lt "$need" ]; do
        if [ "$waited" -ge "${HEJKA_MEM_WAIT:-120}" ]; then
            echo "Za mało wolnej pamięci: $free MB, potrzeba $need MB – zadanie nie ruszyło." >&2
            return 75
        fi
        [ "$waited" -gt 0 ] || echo "Czekam na wolną pamięć: $free z $need MB" >&2
        sleep 5
        waited=$((waited + 5))
    done
    max=$((free - ${HEJKA_RESERVE_MB:-2048}))
    top=$(($(mem_mb MemTotal) * 3 / 4))
    [ "$max" -le "$top" ] || max="$top"
    if [ "$max" -lt 256 ] || ! systemd-run --user --scope -q --collect true 2>/dev/null; then
        echo "Bez limitu pamięci (brak systemd użytkownika) – tylko niski priorytet." >&2
        nice -n 10 "$@"
        return
    fi
    code=0
    systemd-run --user --scope -q --collect -p MemoryMax="${max}M" -p MemoryHigh="$((max * 9 / 10))M" \
        -p MemorySwapMax=1G -p CPUWeight=30 -- nice -n 10 "$@" || code=$?
    case "$code" in
        137 | 143) echo "Zadanie przerwane (kod $code) – zatrzymane albo przekroczyło limit pamięci $max MB." >&2 ;;
    esac
    return "$code"
}

case "${1:-}" in
    "" | -h | --help) sed -n '2,16p' "$0" ;;
    --held) held ;;
    --limited) shift; limited "$@" ;;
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
        exec flock -o "$lock" "$0" --limited "$@"
        ;;
esac
