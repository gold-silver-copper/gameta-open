#!/usr/bin/env bash
# A new agent's worktree, its first build in two minutes rather than five
# or ten: ~/.cache/gameta-wt/NAME on a new branch (NAME by default) from
# BASE (this checkout's HEAD by default), its target/ seeded with a
# copy-on-write copy of the most recently built worktree's default build
# (a btrfs reflink: a second, and no disk until either side changes), so
# cargo rebuilds only our own crates. Keep target/ inside the worktree
# (no CARGO_TARGET_DIR) so the next worktree can be seeded from it.
#
#   scripts/worktree.sh NAME [BRANCH [BASE]]
set -euo pipefail
name=$1
branch=${2:-$1}
base=${3:-HEAD}
dir=$HOME/.cache/gameta-wt/$name
git worktree add -b "$branch" "$dir" "$base"
# The worktree whose default build changed last.
seed=$(git worktree list --porcelain | sed -n 's/^worktree //p' | while read -r wt; do
    if [ "$wt" != "$dir" ] && [ -d "$wt/target/debug/deps" ]; then
        echo "$(stat -c %Y "$wt/target/debug/deps") $wt"
    fi
done | sort -rn | head -1 | cut -d' ' -f2-)
if [ -z "$seed" ]; then
    echo "no built worktree to seed target/ from: the first build is a cold one"
elif mkdir -p "$dir/target" && cp -a --reflink=always "$seed/target/debug" "$dir/target/"; then
    echo "target/ seeded from $seed"
else
    rm -rf "${dir:?}/target/debug"
    echo "no copy-on-write here (not btrfs?): the first build is a cold one"
fi
