#!/usr/bin/env bash
# A line for each problem with the agents' work, and silence otherwise: an
# orchestrating session runs it in the background with Monitor, so each
# line becomes a notification within minutes. Every few minutes it checks
#   idle      a worktree of this repo whose files
#             stopped changing 20 minutes ago (told once, as it goes idle);
#   load      the load above twice the cores, or under 10 GB available;
#   long run  a cargo, rustc, linker or test process 30 minutes old (told
#             again every 30 minutes);
#   waiter    a shell looping on pgrep -f, or on a grep of a log alone (the
#             Bash hook refuses those; this catches what got past);
#   zombie    a zombie process.
# It keeps no state: what is told once is told when an age crosses a
# threshold within the last check.
#
#   scripts/watchdog.sh [SECONDS between checks, 120]
set -uo pipefail
every=${1:-120}
repos=("$(git -C "$(dirname "$0")" rev-parse --path-format=absolute --git-common-dir)")
cores=$(nproc)

# Whether an age (seconds) crossed `start`, or `start` plus a multiple of
# `again`, since the last check.
due() {
    local age=$1 start=$2 again=${3:-0}
    [ "$age" -ge "$start" ] || return 1
    [ "$again" -gt 0 ] && age=$(((age - start) % again + start))
    [ "$age" -lt $((start + every)) ]
}

while :; do
    # Idle: nothing changed in 20 minutes, something in the 20 before the last check.
    for repo in "${repos[@]}"; do
        git -C "$repo" worktree list --porcelain 2> /dev/null | sed -n 's/^worktree //p'
    done | while read -r wt; do
        recent() {
            find "$wt" \( -name target -o -name '*-target' -o -name .git \) -prune -o \
                -type f -mmin "-$1" -print -quit 2> /dev/null
        }
        [ -z "$(recent 20)" ] && [ -n "$(recent $((20 + (every + 59) / 60)))" ] &&
            echo "idle: $wt: no file changed for 20 minutes"
    done

    read -r load _ < /proc/loadavg
    [ "${load%.*}" -ge $((2 * cores)) ] && echo "load: $load on $cores cores"
    avail=$(awk '/^MemAvailable/ { print int($2 / 1048576) }' /proc/meminfo)
    [ "$avail" -lt 10 ] && echo "memory: $avail GB available"

    ps -eo pid=,ppid=,stat=,etimes=,comm=,args= | while read -r pid ppid stat age comm args; do
        case $stat in Z*)
            due "$age" 60 900 && echo "zombie: $pid ($comm), parent $ppid"
            continue ;;
        esac
        case $comm in cargo | rustc | ld | ld.lld | mold | cc | cargo-nextest | gunfight) long=1 ;;
        *) [[ $args == */target/*/deps/* ]] && long=1 || long=0 ;;
        esac
        [ "$long" = 1 ] && due "$age" 1800 1800 &&
            echo "long run: $pid ($comm) running $((age / 60)) minutes: ${args:0:120}"
        case $comm in bash | sh | zsh) ;; *) continue ;; esac
        if [[ $args =~ (until|while)[[:space:]] ]] &&
            { [[ $args =~ pgrep[[:space:]]+-[A-Za-z]*f ]] ||
                { [[ $args =~ (until|while)[[:space:]]+(![[:space:]]+)?grep ]] &&
                    ! [[ $args =~ kill[[:space:]]+-0|/proc/|timeout|SECONDS ]]; }; }; then
            due "$age" 60 900 && echo "waiter: $pid looping $((age / 60)) minutes: ${args:0:120}"
        fi
    done
    sleep "$every"
done
