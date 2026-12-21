# BREACH — Gunfight, first person, through the walls

Open `index.html` directly (file:// works; no dependencies, no network). Click to lock the pointer.
Tactile close-quarters destruction: kick doors off their hinges, boot holes in stud walls,
chew sightlines through plywood with buckshot, slug block walls, and blow concrete with a charge.
Clear every hostile across the 2–3 kill houses to win. If you die, R retries the same seed and N gives a new house.
After a win, N steps up a level, which adds hostiles.

## Controls
WASD move · mouse look · LMB fire · RMB aim (zoom, tighter spread) · Shift sprint · Space jump/vault onto rubble ·
C crouch (sprint + C = slide) · Q/E lean · F kick (doors fly, plywood breaks, steel needs 3) · E open/close door quietly ·
G breaching charge (2, 3 s fuse) · R reload · V M4 auto/semi or Grouse buck↔slug · 1–3 / wheel weapons · H bandage (2) ·
Esc pause. The lobby link is on every menu (`../index.html`). The seed is kept in the URL hash.

## Files
- `core.js`: headless rules. Slab-voxel world (0.25 m cells × four 0.6 m slabs), kill-house generator, ballistics, doors, kicks, charges, hostile AI.
- `client.js`: everything here is our own code. A software raycaster with slab occlusion, caps and per-pixel depth, plus billboard people and debris. Also the procedural viewmodel, own legs and kicking boot, synthesized WebAudio, HUD and menus.
- `index.html`: the shell. `tests.js` and `test.html` hold the core checks (`node tests.js`, or open test.html).

## Provenance (Gunfight source, games/gunfight)
- `assets/data/materials.ron`: plywood/wood, brick, concrete and mild steel use that file's density, strength_j_m3, hardness and brittleness. Block uses brick's row, since I didn't read a "block" row.
  The penetration law in its header, dE/dx = -(S·A + ρ·Cd·A·E/m), is solved in closed form in `through()`.
- `assets/data/ballistics.ron`: matter_drag_coefficients (Spitzer 1.3, RoundNose .75, Ball .5, Slug .75), air drag_coefficients and air density, and ricochet_hardness_reach 0.45 (critical incidence π/2·(1 − 0.45·hardness)).
- `crates/sim/src/rounds/mod.rs`:
  - `can_penetrate`: at most 2 layers, each leaving more than 30 J. Ported as `canPenetrate()`, which bots use before suppressing through walls. The 30 J cut is also applied in `through()`.
  - `leg`: the nearest person before the first matter run is struck. That ordering is ported in `trace()`.
- `crates/sim/src/doors/mod.rs`:
  - `check_damaged`: a leaf that has lost 12% of itself snaps off. Ported in `breakSlab()`.
  - `kick_door`: there the kick swings the leaf with a slam. **Difference:** here a wood door is torn off and shakes whoever is behind it, and steel takes 3 kicks.
- `crates/sim/src/bots/think.rs` `kicking`: in Fight/Search a bot's Interact becomes Kick. Here alerted hostiles kick wood doors in on their way to you.
- `assets/data/gunfight.ron`, cqb theme:
  - layout and size: KillHouse (room 3.4–7 m, extra_doors 0.25), sites (2, 3), gap 8 m, most_length 134 m, hostiles (3, 4) per site, most_hostiles 16
  - materials: outer walls block/concrete 0.2 m; inner walls plywood 18 mm or block 0.1 m
  - weights: doors Hinged 4 / Heavy 1 / Broken 2, archetype weights, postures Ambush 3 / Guard .5 / Free 1, the concrete blind 0.3 × 4 m 1.5 m east of the start
- `assets/data/archetypes.ron`: pace (Walk 3, Run 5.5), refire_s, aim, shaken_s, suppress_chance, and hold_break_s (Ambush/Guard hold that long before pushing).
  **Not ported:** cover_bias and flank_bias.
- `assets/data/appearance.ron`: skin and hair likelihoods. The RGB values are ours.
- `items/weapons.ron` names: Maple M4, Grouse 12 (internal 6), Magpie .357 (6). `ammunition.ron`: 12ga buckshot and slug.

**Not ported, or simplified:**
- Rounds are hitscan, with drag over distance, rather than gunfight's time-stepped flight (`v/(1+kvt)`).
- No ricochet continuation: a ricochet stops the round.
- Wounds are energy deposited × 0.075 per zone, not gunfight's tissue-layer body.
- Muzzle energies are approximate, rather than taken from barrel_efficiency.
- Hostiles path on a BFS flow field instead of the nav mesh.
- An opened door vanishes instead of swinging.

## Test
`node tests.js` checks:
- penetration figures
- seed determinism
- reachability of every hostile
- wallbang through plywood but not concrete
- slab breaking and debris
- kicking a hinged door off
- can_penetrate gating
- a minute of headless play

The GUI is untested here: no desktop was allowed.
