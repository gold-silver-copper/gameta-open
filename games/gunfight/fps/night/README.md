# NIGHT SHIFT — a Gunfight stealth heist in first person

Open `index.html` in Firefox (file:// works). There are no dependencies or external files, and no engine: the raycaster, lighting, figures, viewmodel and Web Audio synth are all in this folder. The **Lobby** button links to `../index.html`.

**Goal:** lift the vault keycard from night supervisor **Okafor** (he patrols the hall), open the vault in the north-east, take the **ledger**, and get back to the van in the south-west. Cash bundles (7) are optional score. You get a **GHOST** rating if you are never spotted and nobody is choked out or killed. You lose if the guards shoot you down. Restart from the end screen, with **R** or from the pause menu.

## Controls
| Key | Action |
|---|---|
| Mouse (pointer lock) | look; pitch is y-shear, look down to see your legs and boots |
| WASD | move (walk 3.0 m/s) · **Shift** sprint 5.5 m/s · **C** toggles crouch 1.2 m/s; C while sprinting does a slide (58 dB) |
| E | use: light switch / main fuse / vault / loot / coin pickup; on a guard from behind: **lift the keycard** or **choke out** |
| Right-click or G | throw a coin (aim higher to throw farther); it lands with 70 dB and draws guards |
| Left-click / R | suppressed 9x19 pistol (133 dB at 1 m, still heard a room away); it also **shoots out lamps** (90 dB of glass) / reload |
| Esc | pause (releases the pointer) |

The HUD reads the rules back to you. The **light gem** shows "seen from X m", which is `LightNeed::reach` of the light on you. The **steps** line shows "N dB · heard to X m", which is `footfall_db` at your current speed. Guards show `?` with a rising awareness bar, `!` when hunting, and speak their barks aloud.

## How to win by being clever
- Guards see only as far as the light on you allows (170 m × L^0.75). Moonlight leaves you invisible beyond about 1 m. A lamp gives you away from 6 to 12 m. A guard's torch beam reveals you within about 7 m.
- Switch a room's lights off, or pull the **main fuse** at the east end of the south corridor, and the guards who notice will turn on their torches. The nearest one walks over to fix the switch or fuse, so a dark room can be a lure. A lamp you shoot out stays dark.
- Footfalls cross blockwork walls 47 dB quieter, so through a wall nobody hears you even at a sprint. A doorway carries a step around the corner for only 7.5 dB. Crouch near doors.
- A coin moves a patrol out of your way. A body found by a guard raises a "Man down!" callout (88 dB) and starts a search of the floor.

## Provenance: what was ported from `games/gunfight`
| Here (`core.js`) | Gunfight source |
|---|---|
| `footfallDb` = 45 + 20·log10(v/1.4), v floored at 0.05 | `crates/sim/src/hearing/mod.rs` `HearingMeasures::footfall_db`; numbers from `assets/data/senses.ron` |
| `releasedDb(j)` = 164.4 + 10·log10(j/1000) | `HearingMeasures::released_db` |
| `received` = db − 20·log10(max(d,1)) − 0.0028·d − wall loss, heard if > 30 dB | `free_field_db`, `level`, `hears`, `noise_db` |
| wall loss = mass law 20·log10(m·500) − 47, with a single-bend aperture within 1 m of the midpoint for +7.5 dB | `wall_db`, `diffracted_wall_path` (senses.ron `mass_law_hz`) |
| sight = 12 m near circle plus a ±1.05 rad cone with a 0.12 rad soft edge, capped by `170·L^0.75` | `crates/sim/src/sight/mod.rs` `LightNeed::reach`; senses.ron `sight` |
| sound ≥ 80 dB puts a mind on alert; callouts at 88 dB | `crates/sim/src/bots/mod.rs` `heard`; senses.ron `callout_db` |
| guard: refire 0.6 s, aim 1.1, shaken 2.5 s (backs away and holds fire), hold_break 9 s | `assets/data/archetypes.ron` `enemy.guard` |
| fight ranges: engage 12 m, ideal 6 m | `assets/data/gunfight.ron` loadout.fight `Pistol` |
| 9x19 22 hp; zones Head ×2.5, Torso ×1, Pelvis ×0.9, Arm ×0.5 | `assets/data/people.ron` |
| eyes 1.65 m (shoulder 1.44 + head 0.19 + eyes 0.02), crouch −0.38 m | `people.ron` rig |
| paces Creep 1.4 / Walk 3 / Run 5.5 | `archetypes.ron` header |
| office building, guard-heavy roster | `gunfight.ron` office theme (guard 3.0 weight) |

**Night-specific differences, invented for this game:** there are no lights in the Gunfight sim yet ("until lights come back every thing is lit as a clear day"), so lamp, moon and torch illuminance values are ours. Walls are 100 kg/m² blockwork on a 1 m grid, not voxels. Footstep surfaces, rooms, reverb and rain are dropped. Guards run a small state machine (patrol → suspicious → investigate/search → hunt), not Gunfight's minds and tactics. Light awareness is accumulated over time. A peripheral (out-of-cone) sighting is weighted 0.35. Glass, coin, switch and fuse levels are plausible figures, not derived from impact energy. Guard hits are rolled, not ballistic.

## Test
`node games/gunfight/fps/night/test.js` checks the following:
- the ported constants still match the `.ron` files;
- the formulas;
- the map can be completed;
- dark and lit visibility;
- a sealed wall versus a doorway;
- a lit walker gets spotted, while a crouched player in the dark does not;
- a coin lures a guard;
- winning and losing;
- the same seed gives the same run.

The GUI has not been machine-tested; open it in Firefox to play.
