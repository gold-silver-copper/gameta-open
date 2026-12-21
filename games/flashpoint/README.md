# Flashpoint — Operation Iron Ridge

A native tactical combined-arms milsim FPS on Gameta.

```sh
cargo run --release -p flashpoint
```

You insert with **Fireteam Alpha** (`ALPHA 1-2` SAW Gunner, `ALPHA 1-3` Rifleman, `ALPHA 1-4` Marksman) on **South Overwatch Ridge** (`Grid 03 05`), overlooking an OPFOR-held valley radar & comms outpost defended by sandbag PKM bunkers, a concrete watchtower sniper, checkpoint roadblock, armored technical, and two-story Command HQ.

## Systems

- **External, Terminal & Acoustic Ballistics (`src/ballistics.rs`)**: Zero hitscan. Every 5.56×45mm, 7.62×51mm, 7.62×54mmR tracer, M67 frag, M18 smoke canister and 81mm mortar shell integrates gravity, quadratic aerodynamic drag, and crosswind (`RK2`). Elevation zeroing (`100–500 m`) solves the exact ballistic pitch angle. Supersonic rounds (`Mach > 1`) trigger sharp ballistic snaps before the `343 m/s` speed-of-sound delayed muzzle report arrives.
- **Constructive Destructible Compound (`src/terrain.rs`)**: 520 m × 520 m continuous ridge-and-valley heightfield with solid walls, sandbags, timber, glass, vehicle armor and comms array. Thick concrete stops rifle rounds; 7.62 punches timber; 81mm mortars and C4 carve physical breaches.
- **Articulated Hit-Zones & Trauma (`src/combat.rs`)**: Exact capsule intersection via `gunfight_sim::body::rig::Rig::ray`. Level IV ceramic plate absorbs torso 5.56 while degrading; penetrating hits cause active bleeding until bandaged (`H`). Smoke clouds drift with the wind and physically occlude AI line-of-sight.
- **Real-Time Procedural Combat Audio (`src/sound.rs`)**: Zero-allocation `play::Out` synth generating layered rifle/MG reports with valley slapback echo, supersonic cracks, incoming mortar Doppler whistles, seismic HE blasts, bolt clicks, ridge wind and stress heartbeat.

## Controls

- `WASD` move, `Shift` sprint, `C` crouch, `Z` prone, `Q`/`E` lean left/right
- `Left Click` fire, `Right Click` ADS optic (1x CCO / 4x ACOG / 6x Mil-Dot), `V` toggle optic magnification
- `1` M4A1 5.56 SOPMOD, `2` M110 SASS 7.62 DMR, `B` fire mode (`SEMI`/`AUTO`), `R` tactical/dry reload (retains partial magazines), `PageUp`/`PageDown` or `[`/`]` adjust zeroing (`100–500 m`)
- `G` throw M67 frag grenade, `T` throw M18 smoke canister, `X` call 81mm mortar Fire-For-Effect on lased crosshair, `F` plant C4 on Comms Array, `H` bandage bleeding
- `F1` Squad Follow, `F2` Squad Hold Overwatch, `F3` Squad Suppress Target, `F4` Squad Assault Compound
- `M` toggle Tactical Topographic Map, `F9` reset mission, `Esc` exit

Run headless preview captures:
```sh
flashpoint --script 1280x720 --preview
```
