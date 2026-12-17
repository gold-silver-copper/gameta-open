# Status

As of 2026-11-08, master after rewrite 2 (#127-#129), themed maps (#131),
more gear (#130) and rounds 5-7 (#132-#140). Keep this under 80 lines,
dated and true.

## What it is

A top-down tactical shooter on our own voxel physics engine,
voxphys (`physics/voxphys/` in gameta), with no Bevy
(owner's hard constraint): gameta's engine/window, engine/gpu (winit, wgpu) and audio/play (cpal), and plain data. The owner's
decision of 2026-11-08 (rewrite 2): simulation where the player sees it and
it pays (walls you shoot through and break, debris, ragdolls, doors); simple
designed rules where feel matters (people, damage, recoil). The plan:
`~/code/notes/projects/top_down_shooter_game/REWRITE2-PLAN.md`. Layout:
`docs/rewrite-contract.md`, `docs/crates.md`. The last matter-people version
is commit 29f85d8d; the last Bevy version is tag `last-bevy`.

## What you can play today

- **Ten days out** (`gunfight [--seed N]`, 2026-12-15): the default. A ten-map journey
  with permadeath, four objectives and one carried survivor: `docs/ten-days-out.md`.
  The title (`M`, or `--world`) keeps the outbreak worlds and quick play.

Quick play (`gunfight --theme NAME [--seed N]`):


- Maps of 2-3 sites, each in a theme drawn by the seed or forced with
  `--theme`: open, cqb, office, home, warehouse, compound, market, each its
  own generator with materials and props. Win when the last site is clear.
- Loadouts drawn per seed from 71 guns, 34 armour pieces, 77 clothes and 20
  rigs and packs, by archetype and theme; grenades and medical items in
  kits; reloads by feed type (magazine, belt, tube, cylinder, single).
- People are rigs of 15 capsules drawn as authored voxel models, no
  outlines, hit markers or screen effects; every action animated; sides
  told by armbands, worn items you can take off and loot.
- Damage is zone x round; armour by class wears by hits; bleeding a rate;
  down at 20 hp. Recoil a spring; a capsule ragdoll on death.
- Hostiles fire only from what your camera shows and your eyes see (not
  from the fog), after a reaction delay;
  a hostile shot through a wall comes after the shooter.
- Looting: dropped guns, ammo and armour off bodies through the inventory.
- W A S D, Shift runs, Ctrl creeps, C crouches, B kicks, R reloads, X
  chambers, Q/E lean, Space vaults, F interacts, Tab inventory, 1-0 slots,
  Esc pause, F1 keys.

## Not yet

- Later, each with the owner's yes: lights, weather, smoke, grab and drag.

## Known

- Bodies stopped by desks and racks like walls; no door locks; a kick makes only a
  foot-sized hole in boards.

- Worst steps of 7-55 ms on themed bot fights, in the physics narrow phase
  when a ragdoll or debris lands on still matter whose collision data isn't
  built yet (voxphys work). The 8 ms budget is not met.
- One damage step of ~20 ms on warehouse seed 1 (one large round's damage).
- 5 of 40 bot fights have a 32-41 s stretch with no shots.
- A pump or bolt gun reloaded empty needs X to chamber: easy to miss.
- The player's kit starts nearly full: little room for loot.

## Numbers (desk, bot fights, 7 themes)

Map making 0.5-1.5 s; frame p99 13-26 ms; peak memory 311-673 MB over 21
runs of 180 s. Bot clears the first site on 4-5 of 5 seeds in every theme.
