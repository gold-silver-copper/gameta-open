#!/usr/bin/env bash
# A heavy command (a build, a test, a measurement) run within one
# agent's share of this machine (32 cores, 125 GB, several agents at once):
# 12 cores and 12 GB at most (no swap: a leak is killed, not thrashed), at
# the lowest priority, stopped after 15 minutes. Prints how long it took.
# The heavy scripts (gates, frame-time) run themselves
# through it; CLAUDE.md asks the same of every heavy cargo command.
#
#   scripts/run.sh cargo build --workspace
#   RUN_TIMEOUT=25m RUN_CORES=4 RUN_MEMORY=6G scripts/run.sh cargo build
set -uo pipefail
timeout=${RUN_TIMEOUT:-15m}
cores=${RUN_CORES:-12}
memory=${RUN_MEMORY:-12G}
# Marks the limits as applied, so a script run by this one doesn't apply
# them again; and cargo's jobs to the cores.
export RUN_LIMITED=1
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$cores}
SECONDS=0
# timeout outermost: on time it kills the whole process group, tests too.
timeout --kill-after=30s "$timeout" \
    systemd-run --user --scope --quiet -p MemoryMax="$memory" -p MemorySwapMax=0 \
    -p CPUQuota="$((cores * 100))%" nice -n 19 "$@"
status=$?
[ "$status" -eq 124 ] && echo "run.sh: stopped after $timeout (RUN_TIMEOUT for longer, if the user agrees)" >&2
echo "run.sh: exit $status after $((SECONDS / 60))m$((SECONDS % 60))s: $*" >&2
exit "$status"
