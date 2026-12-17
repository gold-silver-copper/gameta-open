#!/bin/sh
# The frame time: the release build of the gunfight run headless
# (NATIVE_HEADLESS=1, 1280 x 800 drawn off screen, one 60 Hz step a frame)
# on seed $SEED (6 by default, the seed `last-bevy` was measured on:
# docs/parity.md), 180 frames to settle and then 300 measured. Written as
# JSON to $1 (frame-time.json in gameta's target folder by default): each
# frame's wall time, its step's and its draw's, and each stage of the
# step, as the median, 95th and 99th percentile and the worst
# (src/measure.rs).
# With SHOTS=<folder>, the last frame's picture is saved there too.
#
#   scripts/frame-time.sh [OUT]
#   SEED=11 SHOTS=target/shots scripts/frame-time.sh
#
# Numbers worth comparing come from desk alone (CLAUDE.md): build there or
# copy gameta's target/release/gunfight and assets/ to it, and run the
# binary as this script does, with ASSETS=<the copy's assets>.
set -eu
cd "$(dirname "$0")/.."
[ -n "${RUN_LIMITED:-}" ] || exec scripts/run.sh "scripts/$(basename "$0")" "$@"
target=$(cargo metadata --format-version 1 --no-deps | grep -oE '"target_directory":"[^"]*"' | cut -d'"' -f4)
mkdir -p "$target"
out=${1:-$target/frame-time.json}
cargo build --release -p gunfight > "$target/frame-build.log" 2>&1 || {
    tail -40 "$target/frame-build.log"
    exit 1
}
tail -1 "$target/frame-build.log"
NATIVE_HEADLESS=1 FRAMES=481 FRAME_TIME=$out "$target/release/gunfight" --seed "${SEED:-6}"
cat "$out"
