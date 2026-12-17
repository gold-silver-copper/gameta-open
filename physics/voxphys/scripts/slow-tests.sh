#!/usr/bin/env bash
# The slow tests: those marked `#[ignore = "slow: scripts/slow-tests.sh"]`
# (minutes of simulated time each) in the engine's suites of the matter's
# systems and the struck tower (`physics/voxphys/systems/tests/` heat, load,
# liquid, air, fire, matter and crash), run a few at once. The other
# suites' ignored tests, and the tests skipped below (ignored as open),
# are open problems, not slow tests. Every file runs even when one fails
# (--no-fail-fast), so one run reports every failing slow test.
#
# `RUNNER` wraps the cargo command (a resource cap, say
# `RUNNER=path/to/run.sh`); `THREADS` caps the test threads (default 3).
# Further arguments go to the test harness (a name to filter by,
# `--nocapture`).
#
#   scripts/slow-tests.sh            # all of them
#   scripts/slow-tests.sh standard   # those whose names hold "standard"
set -euo pipefail
cd "$(dirname "$0")/.."
: "${THREADS:=3}"
export RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-$THREADS}"
# Ignored as open: T17, until the contacts carry a floor's blow; T18's
# flashover flux; T6 (c) at μ 0.6, open on the hot plastic moment; T21's
# fitting probe; and a struck tower's spark, pool fire's layer and
# rubble at rest, and a hot core's storeys let down.
open=(--skip a_hot_floor_falls_and_the_floors_below_give_in_turn
    --skip char_probe
    --skip floor_items_ignite_at_flashovers_flux
    --skip a_joist_under_a_slab_gives_where_its_bottom_flange_reaches_its_critical_temperature
    --skip a_strike_lights_its_spray
    --skip a_fallen_tower_s_rubble_comes_to_rest
    --skip a_hot_core_lets_the_storeys_over_it_down)
# shellcheck disable=SC2086 # RUNNER may be a command with arguments
exec ${RUNNER:-} cargo test --no-fail-fast -p voxphys-systems --test air --test fire --test heat --test load --test liquid --test matter --test crash \
    -- --ignored "${open[@]}" --test-threads "$THREADS" "$@"
