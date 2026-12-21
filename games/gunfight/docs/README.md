# Docs

## Gunfight: the arcade game

[Ten Days Out](ten-days-out.md) is the default game. The [arcade roadmap](arcade-roadmap.md) is a source audit and proposal for faster retries, physical movement, destructible venues, music and replay. It is separate from the Outbreak plans below.

## First person (native, experimental)

Run `cargo run --release -p gunfight -- --fps --theme cqb --room 1` to start at the first building, or `--fps` on its own for Ten Days Out. Omit `--fps` for the original overhead game. No browser or separate assets.

Move with WASD relative to the camera. Shift runs, Ctrl creeps, C changes stance, Q/E lean, Space vaults. Mouse looks, right button narrows the field of view, left fires. R reloads, X racks, F interacts, B kicks, Z toggles the torch. Tab opens the inventory and restores the pointer. Escape pauses. The centre dot is a sight line, not a guaranteed impact: the actual muzzle, walls, sway and recoil still matter.

`--fps-preview --script 800x450 --theme cqb --room 1 --seed 42` runs `scripts/first-person.txt` in the native offscreen window and writes seven PNGs in the working directory, including the impact after the muzzle flash and a wider view of the approach. For interactive scripting use `--fps --script 800x450` instead, with commands on stdin.

## Living-world campaign

Start with [campaign status](campaign-status.md) for the playable build and remaining gates. The [world design](world-design.md) describes the target, not the current feature list. See the [implementation plan](implementation-plan.md), [architecture contract](architecture-contract.md) and [execution brief](execution-prompt.md) for delivery and verification. Older documents below describe the original short game.

## Original game

Required reading, in order (and `CLAUDE.md` for how to work here):

1. `STATUS.md`: where the game stands today and what is next.
2. `docs/design.md`: what the player does. Every PR answers to it.
3. `docs/direction.md`: the kind of game it is, and the test for a feature.
4. `docs/crates.md`: the crates, what each owns and the rules between them.
5. `docs/rewrite-contract.md`: the `World`, the step's order, and who
   owns which files while the game is rewritten without Bevy.
6. `docs/parity.md`: every feature of the last Bevy game (tag
   `last-bevy`) and the pull request that brings it back.

Look up when a job needs it:

- `docs/ballistics-against-the-world.md`: the game's muzzle and
  penetration figures against published ones.

The Bevy game's own docs (its architecture `docs/one-truth.md`, the pass
records in `docs/history/`, the old prompts) were deleted with its code;
read them at tag `last-bevy` (`git show last-bevy:docs/one-truth.md`).

The tag `last-bevy` and the commit ids these docs name (29f85d8d, PR
numbers #N) belong to the game's old repo,
github.com/gold-silver-copper/top_down_shooter_game. gameta carries the same
history under `games/gunfight/` with new commit ids and no tags: run those
`git show` commands in a clone of the old repo.
