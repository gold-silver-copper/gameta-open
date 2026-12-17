# What the rewrite must match

Every feature a player meets in the game at tag `last-bevy` (commit
9f3537f6, the last version on Bevy), one line each: what it is, where it
lives in the old code (read it with `git show last-bevy:<path>`), and which
pull request of the rewrite brings it back
(`~/code/notes/projects/top_down_shooter_game/no-bevy-rewrite-plan-2026-11-07.md`,
section 5):

- **1**: walk and shoot (a generated room, one posed player, a rifle from
  the data, rounds knocking out voxels, the crack of a shot).
- **2**: enemies (bots, sight, hearing, wounds, ragdolls, blood stains,
  the room-clear check).
- **3**: the run (the rooms in turn, loadouts per seed, magazines, reload,
  treatment, armour, HUD, title, seed prompt, death screen).
- **4**: kit (the inventory's drag and drop, picking up, attachments).
- **later**: past parity, each with the owner's yes (plan section 5).
- **gone**: dropped by the plan or by the owner's decisions of 2026-11-07.

A PR number with a `*` is my placement: the plan does not name the
feature, so the owner may move it. Written from the code, `docs/design.md`
and two headless pictures; nothing was played in a window. The owner
corrects it.

Paths are under `crates/`: `core/` is `game_core`, `client/` the drawing,
interface and sound, `body/` and `combat/` the feature crates,
`gunfight/` the binary.

## Moving

| Feature | Old code | PR |
|---|---|---|
| Walk with W A S D at a jog; Shift sprints, Ctrl walks | `core/src/body/posed.rs`, `client/src/input.rs`, `client/src/bindings.rs` | 1 |
| Stamina: a sprint drains it, empty means no sprint | `core/src/body/control.rs` (`allowed`), `body/src/control.rs` | 3* |
| The load slows the legs, the hands' tasks and the turn | `core/src/items/encumbrance.rs`, `core/src/items/load.rs` | 3* |
| The body turns to face the aim no faster than it can turn; the head follows the eyes | `core/src/body/control.rs`, `core/src/body/limbs.rs` | 1 |
| A walking cycle the legs play, timed to the speed | `core/src/model/gait.rs`, `core/src/body/legs.rs` | 1 |
| A wall stops the walker (its torso swept along its way) | `core/src/body/posed.rs` (`walk`) | 1 |
| Lean left and right (Q, E), held; a wall stops the lean | `core/src/body/lean.rs`, `body/src/lean.rs` | 2* |
| Vault a low wall, sandbags or a sill (Space while moving into it) | `core/src/body/vault.rs`, `body/src/vault.rs` | 2* |
| Stoop to reach what lies low (a body, an item on the floor) | `core/src/body/stoop.rs` | 4* |
| Camera: top-down at real scale, leads toward the cursor; the wheel zooms within a range | `client/src/camera.rs`, `client/src/native/ladder.rs` | 1 |
| The game's own cursor: a crosshair in play, an arrow over menus | `client/src/cursor.rs` | 1 |
| Inspection camera: F6 or the middle mouse held, free pan and zoom | `client/src/camera.rs` | later* |

## Guns and rounds

| Feature | Old code | PR |
|---|---|---|
| A gun held in two hands at the shoulder, the stance bladed, arms solved to it | `core/src/body/hold.rs`, `core/src/body/wield.rs` | 1 |
| Fire (left mouse): the mechanism's state per action (closed bolt, open bolt and belt, pump, bolt) | `core/src/weapon/firearm.rs`, `combat/src/weapon.rs` | 1 (one rifle); 3 (the rest) |
| Fire modes semi, burst, auto (V) | `core/src/content/items.rs` (`FireMode`), `core/src/weapon/firearm.rs` | 3* |
| Rack the action (X); open and shut a belt's cover (O) | `core/src/weapon/tasks/mod.rs` | 3* |
| Recoil: the shooter pushed back by what left the muzzle, the gun kicked and brought back | `combat/src/weapon.rs` | 1 |
| A shot leaves within the gun's precision circle at the speed its cartridge and barrel give | `core/src/weapon/mod.rs`, `core/src/weapon/assembly.rs`, `core/src/model/ballistics.rs` | 1 |
| A gun's stats come from its parts (barrel, bolt, handguard, stock, muzzle) | `core/src/weapon/assembly.rs`, `assets/data/items/attachments.ron` | 1 (fixed parts); 4 (changing them) |
| Rounds are rays: drag, gravity, each run of matter met decided in order (through, stopped, ricochet) | `combat/src/rounds/flight.rs`, `combat/src/rounds/resolve.rs`, `combat/src/rounds/apply.rs` | 1 |
| Penetration by material and thickness: drywall, wood and sheet steel let rifle rounds through, brick and concrete hold | `core/src/model/ballistics.rs`, `core/src/model/materials.rs`, `assets/data/materials.ron`, `assets/data/ballistics.ron` | 1 |
| Shotgun pellets, slugs, hollow points, armour-piercing and subsonic rounds | `assets/data/items/ammunition.ron`, `core/src/model/ballistics.rs` | 3 |
| Spall: a round through a plate throws its back face (steel plugs, ceramic cones) | `combat/src/rounds/spall.rs` | 3 |
| Tracers drawn as a glowing streak | `client/src/native/scene/effects.rs`, `client/src/effects/` | 2* |
| Spent cases thrown from the port, bouncing to rest; the oldest go past a budget | `core/src/rounds/casings.rs` | 3* |
| Low ready (Y, a toggle); a wall or door in the gun's line draws it in; fire or zoom raises it | `core/src/body/ready.rs` | 3* |
| Blind fire (Left Alt, held) | `client/src/input.rs`, `core/src/body/hold.rs` | 3* |
| Swap hands (Z); a one-handed grip | `core/src/body/hold.rs`, `body/src/wield.rs` | 3* |
| Aim through the sight (right mouse): the lens, a circle round the cursor showing the world closer by the optic's power | `core/src/weapon/sights.rs`, `client/src/native/lens.rs`, `client/src/cursor.rs` | 3* |
| Aim circle where the round would go, dimmed while the gun is lowered | `client/src/ui/hud/mod.rs` | 1* |
| Hit ticks round the crosshair when the player's round strikes a body | `client/src/cursor.rs` (`HitTick`) | dropped (owner, 2026-11-08: not realistic) |
| Attachments worked in play: light, laser, magnifier, bipod, folding stock; the list on T, worked by 1 to 0 | `core/src/weapon/devices.rs`, `client/src/ui/attachments.rs` | 4 |
| A gun holed in its action or feed stops working (`Broken`) | `combat/src/weapon.rs` (`inspect`) | 3* |
| Grenades: frag (blast, fragments, a chest driven) and smoke; thrown over or under hand, G throws what is in the hands; the rewrite: the trigger throws what is in the hands after a wind-up of 0.3-0.5 s by the throw's strength (r7) | `combat/src/rounds/blast.rs`, `core/src/weapon/throw.rs`, `core/src/body/throwing.rs`, `core/src/rounds/blast.rs` | 3* (frag); later (smoke, with the air) |
| Kick (B): a timed push kick; a door driven open, weak matter (drywall, boards, shards) broken, a person staggered and shoved, a fallen one moved (r7). Punch: not brought back | `core/src/body/kick.rs`, `core/src/body/knock.rs`, `body/src/kick.rs`; now `sim/src/body/kick.rs` | r7 (kick); punch dropped* |
| The guns in the data: maple M4 and C7, kestrel AK, heron DMR, osprey bolt, condor LMG, grouse pump, skylark9, swift9, wren9, vireo9, magpie357 | `assets/data/items/weapons.ron` | 1 (one rifle); 3 (all, by loadout) |

## Matter and damage

| Feature | Old code | PR |
|---|---|---|
| One world of voxel matter at 32 a metre, each voxel a material | `core/src/objects.rs`, `core/src/voxels/` | 1 |
| A strike leaves energy in the voxels; past the material's `knock_j` a voxel is knocked out and stays out | `core/src/world/damage/mod.rs` | 1 |
| Strain shown: a voxel that took a quarter of its limit drawn a step darker (cracked) | `client/src/native/bricks/marks.rs` | 2* |
| Knocked-out matter flies as loose clumps and lands as rubble that is matter again | `core/src/world/loose.rs` | 1* |
| What loses its support falls away as a physics body | `core/src/world/fall.rs` | 2* |
| Coats on matter: blood, soot, footprints | `client/src/native/bricks/overlay.rs`, `client/src/native/bricks/paint.rs` | 2 (blood); later (soot) |
| Doors (hinged, heavy, double, broken) pushed open by the hand; windows (sill, broken, boarded) | `core/src/world/build.rs`, `core/src/actor/interact.rs` | 1* (built); 2* (opened) |
| Props as cover: crate, block, vehicle, barrel, drum; low walls of concrete or sand; thin wood, steel and brick walls | `core/src/world/things.rs`, `assets/data/fixtures.ron` | 1 |
| Grab and drag (B): a dead body, a prop, a floor item, a door's leaf | `core/src/body/grab.rs`, `body/src/grab.rs` | later* |
| The sky's light baked from the matter, rebaked where it changes | `core/src/voxels/sky.rs` | 1* |
| The air: smoke and dust in quarter-metre cells, a blast's hot gas glowing | `core/src/air/` | gone (the game's own gas grid); later (from voxphys's air) |
| Weather: clear, overcast, rain, dust, night; F8 cycles it; it changes sight, hearing and light | `core/src/environment.rs`, `client/src/light.rs`, `client/src/debug.rs`, `assets/data/senses.ron` | later* |
| Lights: a gun's flashlight, muzzle flashes and tracers light what they reach; sight needs light | `core/src/sight/light.rs`, `core/src/weapon/devices.rs` | later (lights) |
| The world drawn on the GPU (bricks, ground, rays), enlarged by a whole number; a line while pipelines build | `client/src/native/bricks/`, `client/src/native/canvas.rs`, `client/src/native/bricks/notice.rs`, `assets/shaders/` | 1 |
| Grounds drawn by recipe: turf, gravel, asphalt, mud, concrete; lettering on the ground in a 5x7 font | `client/src/native/voxels/look.rs`, `client/src/native/letters.rs`, `assets/data/native/voxels.ron` | 1 |
| Fog of sight: what the player cannot see is drawn as unseen | `core/src/sight/mod.rs`, `assets/shaders/` (the sight pass) | 2 |

## Wounds and bodies

| Feature | Old code | PR |
|---|---|---|
| A body of twelve segments of voxel tissue (skin, flesh, bone, organs), each drawn as its matter | `core/src/body/model.rs`, `core/src/model/body_plan.rs`, `core/src/model/body_measures.rs` | 1 |
| Living people animated (posed); physics only on events | `core/src/body/posed.rs`, `body/src/posed.rs` | 1 |
| Wounds are the matter: a round tears or knocks out voxels, the only wound record | `combat/src/wounds/mod.rs`, `combat/src/rounds/resolve.rs` | 2 |
| Physiology without hit points: blood volume, bleeding per torn voxel, shock, brain and heart, limb function from bone and cord | `core/src/model/physiology.rs`, `assets/data/physiology.ron` | 2 |
| Blood: drops from wounds that land as coats (the rewrite: a stain once a drop lands) | `combat/src/wounds/blood.rs` | 2 |
| Death: the body let go as a limp ragdoll, the gun dropped to the floor | `core/src/body/death.rs`, `body/src/death.rs` | 2 |
| Knocked down by a hit, a blast or a blow past a speed; the limb hit spins | `body/src/react.rs`, `core/src/body/knock.rs` | 2 |
| Getting up after a knockdown; crawling to room first if there is none | `core/src/body/rise.rs`, `body/src/rise.rs` | 2 |
| Armour as matter: carriers with plates (polymer, steel, ceramic), soft vests, helmets; holed and cracked, worse in the next room | `core/src/wounds/armor.rs`, `assets/data/items/armor.ron` | 3 |
| Treatment: bandage, hemostatic and medkit packed into a wound while the use is held; tourniquet; keys 4 and 5 | `core/src/wounds/treat.rs`, `core/src/weapon/using.rs` | 3 |
| Clothing as worn layers over the skin, drawn in their cloth's tones and patterns | `core/src/body/dress.rs`, `core/src/content/wear.rs`, `assets/data/items/clothing.ron` | 3* |
| Appearance: skin tone, hair colour and style drawn per body by seed | `core/src/content/appearance.rs`, `assets/data/appearance.ron` | 2* |
| Ringing ears after an unsuppressed shot unless hearing protection is worn | `core/src/hearing.rs`, `assets/data/senses.ron` | 3* |

## Bots

| Feature | Old code | PR |
|---|---|---|
| Bots play by the player's rules: the same body, gun, kit, sight, hearing and wounds, through the same `Intent` | `core/src/bots/mod.rs`, `core/src/bots/think.rs` | 2 |
| Six archetypes: rifleman, pistol rusher, shotgun brawler, marksman, shield bearer, gun position | `assets/data/archetypes.ron`, `assets/data/minds.ron`, `assets/data/kits.ron` | 2 |
| Postures: free (hunt), guard, patrol, ambush | `core/src/content/layout.rs` (`Posture`) | 2 |
| Plans: fight what it sees, search where it heard or saw, look around, fall back with nothing to fight with | `core/src/bots/mind.rs` (`Plan`), `core/src/bots/think.rs` | 2 |
| Comes at a far foe from the side; holds fire when a friend or a wall is in the line | `core/src/bots/think.rs` (`fight`, `on_target`, `friends_moving`) | 2 |
| Reacts after a human's delay (`notice_s`, 0.75 s) | `assets/data/minds.ron` | 2 |
| Reloads, racks and treats its own wounds | `core/src/bots/think.rs` | 3 |
| Nav: a half-metre grid from the matter's heights; low cover crossed by vaulting at a cost; gets unstuck | `core/src/bots/nav.rs`, `core/src/bots/think.rs` (`unstick`) | 2 |
| Sight: one rule for every pair of eyes, a near circle and a cone ahead, blocked by matter, needing light | `core/src/sight/mod.rs`, `assets/data/senses.ron` | 2 |
| Hearing: one rule for every pair of ears, 6 dB a doubling of distance, muffled by matter crossed | `core/src/hearing.rs` | 2 |

## The run and the generated gunfight

| Feature | Old code | PR |
|---|---|---|
| A map from a seed: 72 by 48 m of lots inside an earth bank, the player behind a concrete wall west of them | `gunfight/src/map.rs`, `gunfight/src/dice.rs`, `assets/data/gunfight.ron` | 1 |
| Buildings with outer walls of one matter (concrete, brick, wood, sheet steel), a partition across a long one, doors and windows | `gunfight/src/map.rs` | 1 |
| Cover of different matter in every lot; yards of gravel, asphalt or mud | `gunfight/src/map.rs` | 1 |
| No one placed in matter, where the start can be seen, or where the start cannot be walked to | `gunfight/src/map.rs` (`Reach`) | 1 (matter, reach); 2 (sight) |
| Hostiles in and around each building, 1 to 3 inside and 0 to 1 outside, archetype and posture by weight | `gunfight/src/map.rs`, `assets/data/gunfight.ron` (`people`) | 2 |
| Loadouts drawn from the item data by id: a gun its feed and round fit, parts by chance, worn gear, medical on quick keys, grenades | `gunfight/src/loadout.rs`, `assets/data/gunfight.ron` (`loadout`) | 3 |
| Each building a room, nearest first; a room is clear when every armed hostile in it is dead or down for good | `core/src/session.rs` (`judge_round`) | 2 (one room); 3 (in turn) |
| The run's clock; you win when the last room is clear, lose when you die | `core/src/session.rs` (`Round`, `Ending`) | 3 |
| The seed printed with the map and every loadout, a line each; a new seed each start without one | `gunfight/src/main.rs` (`made`) | 1 |
| `gunfight --seed N`, `--room N` (start inside room N's door) | `gunfight/src/main.rs` | 1 (`--seed`); 3 (`--room`) |
| `gunfight --sim [SECONDS]` headless, with `--open` and `--bot` (a mind plays the player room to room), and the end report | `gunfight/src/main.rs` (`sim`, `report`, `lead`) | 1 (`--sim`); 2 (`--bot`, `--open`) |
| The smoke test: a new seed's fight played headless, no panic, every place a number | `gunfight/tests/smoke.rs` | 1 |
| The hand-built facility (the pen, offices, hall) and the testing area, its armory, loot furniture and restock | `assets/data/facility.ron`, `app/`, `core/src/items/loot.rs` | gone (owner decision 4) |

## Items and inventory

| Feature | Old code | PR |
|---|---|---|
| Every item one entry in the data by id; kits name ids | `core/src/content/items.rs`, `assets/data/items/`, `assets/data/kits.ron` | 1 |
| Each item in exactly one place: floor, a grid cell, worn, in the hands, mounted, seated in a feed | `core/src/items/mod.rs` | 1 (the rifle); 3 (kit) |
| Item operations planned first, refused with a reason, applied once | `core/src/items/ops.rs`, `core/src/items/view.rs` | 4 |
| Magazines and their rounds; loading round by round; filling a magazine from loose rounds | `core/src/weapon/tasks/mod.rs`, `core/src/weapon/using.rs` | 3 |
| Reload (R) tactical, emergency (Shift+R), each a movement of the support hand | `core/src/weapon/tasks/reload.rs`, `core/src/body/gesture.rs`, `assets/data/gestures.ron` | 3 |
| Weapon slots 1 to 3, quick slots 4 to 0 bound to an item kind; put away (H) | `core/src/items/quick.rs`, `client/src/ui/quick.rs` | 3 |
| Containers with grids: rigs, packs, pockets; items fit by footprint | `core/src/items/grid.rs`, `assets/data/items/containers.ron` | 3 (as issued); 4 (moved) |
| The inventory (Tab): a card per worn slot with its pouches, what is open, the ground at the feet, on a groundsheet | `client/src/ui/inventory/` | 4 |
| Drag and drop with the verdict shown before release; R turns while dragging; hotkeys (Enter, D, X, N, P, S, K, U, W, M, C, O) and arrow keys | `client/src/ui/inventory/pointer.rs` | 4 |
| Every item's picture drawn from its matter, holes included | `client/src/pictures/mod.rs`, `core/src/items/model.rs`, `core/src/items/profile.rs`, `core/src/items/shape.rs` | 4 |
| Interact (F): pick up from the floor, open a corpse or container to reach into it, push a door | `core/src/actor/interact.rs`, `core/src/weapon/carry.rs` | 4 (pick up, corpse); 2* (doors) |
| Items carried by the hand from place to place, the move done when the hand gets there | `core/src/weapon/carry.rs`, `core/src/body/grasp.rs`, `core/src/body/reach.rs` | 4 |
| Changing attachments by the socket's tag | `core/src/weapon/assembly.rs`, `client/src/ui/inventory/pointer.rs` | 4 |

## HUD and screens

| Feature | Old code | PR |
|---|---|---|
| HUD, bottom left: the health figure tinted by wounds, blood left, bleeding and where, shock, stamina, load, the weapon line, ringing | `client/src/ui/hud/mod.rs`, `client/src/ui/hud/figure.rs` | 3 |
| The magazine drawn as its rounds, the count in stencilled numerals with the chambered plus | `client/src/ui/hud/rounds.rs`, `assets/shaders/` (`hud_rounds`, `hud_numerals`) | 3 |
| The run line: ROOM n/N, LEFT, DOWN, the clock, SEED | `client/src/ui/hud/mod.rs` (`round_line`) | 3 |
| The prompt for what F reaches | `client/src/ui/hud/mod.rs` (`prompt_line`) | 4 |
| Quick slots strip, bottom right | `client/src/ui/quick.rs` | 3 |
| Death screen: the cause, how long alive, what hit you (whose round, the gun, how far), where you bled; again with the same seed (R), a new seed (N), main menu | `client/src/ui/menu/draw.rs` (`death_page`), `client/src/ui/killed.rs` | 3 |
| Cleared screen: CLEARED and the time, downed survivors, the same choices | `client/src/ui/menu/draw.rs` | 3 |
| Pause (Esc stops the clock): resume, restart, main menu, settings and keys, controls, quit | `client/src/ui/menu/mod.rs`, `client/src/ui/menu/draw.rs` | 3 |
| Controls card (F1, and at the first start): the basics, then "advanced" | `client/src/ui/menu/card.rs` | 3* |
| Title (`proving-ground` only; the gunfight starts straight into the fight) with the best run time | `client/src/ui/menu/draw.rs` | 3 |
| The interface on its own 2-pixel grid, monospaced Iosevka (the rewrite: the engine's shared 5x9 bitmap font until PR 3) | `client/src/native/interface.rs`, `assets/fonts/` | 1 (grid); 3 (font, owner decision 3) |
| Pacing overlay (F10): steps a frame, time owed and dropped, the step's parts | `client/src/pacing.rs` | later* |
| Showcase (F9): two riflemen trading tracer fire and a frag far off | `client/src/showcase.rs` | gone* |
| The screen reacting: shake (own shots, hits, blasts), a hit-stop on a kill, a red edge when hit or badly hurt, a wedge pointing where a hit came from | `client/src/camera.rs`, `client/src/ui/hud/` | dropped (owner, 2026-11-08: nothing the person could not see or feel) |

## Sound

| Feature | Old code | PR |
|---|---|---|
| Sounds synthesised at start: a report's crack and thump | `client/src/audio.rs` | 1 |
| A suppressed shot's cough, footfalls, a round on steel and on softer matter, a blast's roar, a round striking a body | `client/src/audio.rs` | 2* |
| Heard through the one hearing rule: fading with distance and matter between; no pan, no delay today (the rewrite adds both) | `client/src/audio.rs` (`listen`), `core/src/hearing.rs` | 2 |
| The ring in deafened ears, as long as the content says | `client/src/audio.rs` (`make_ring`) | 3* |

## Settings

| Feature | Old code | PR |
|---|---|---|
| Volume and interface size (- and +) | `client/src/settings.rs`, `client/src/ui/menu/draw.rs` | 3* |
| Every action rebindable to a key or mouse button with Shift, Ctrl or Alt; clashes marked; reset keys | `client/src/bindings.rs`, `client/src/ui/menu/` | 3* |
| Held or toggled per action (lean, zoom, blind fire, use, low ready; low ready a toggle by default) | `client/src/bindings.rs` (`Toggles`) | 3* |
| Kept between runs in `~/.proving-ground` (`PROVING_GROUND_DATA`), with the best run time | `client/src/storage.rs`, `client/src/settings.rs` | 3* |
| Long work kept on disk per build (`kept/`) | `core/src/kept.rs` | later* |
| Content validated as it loads, a refusal naming the file and field; reloading edited content (`dev-watch` feature) | `core/src/content/`, `client/src/look/` | 1 (validation); 1 (F5 reload, new in the plan) |

## The bar: frame time and pictures at `last-bevy`

Measured on desk (GTX 1060 6 GB, 6 cores, otherwise idle: load under
0.3) on 2026-11-07, headless (`NATIVE_HEADLESS=1`, 1280 x 800 drawn off
screen), the `--release` build of tag `last-bevy` made on box2. One run
each; a second run was not made, so the spread between runs is unknown.
The rewrite is measured against these by the same kind of run on desk.

**The generated gunfight, seed 6** (2 rooms, 4 hostiles). The wall time of
each frame, measured as fast as frames come after 180 frames to settle
(`FRAMES=300 gunfight --seed 6`, `src/main.rs`):

| Run | Median | 95th | 99th | Worst |
|---|---|---|---|---|
| The start: behind the wall, no one in sight | 3.08 ms | 4.27 ms | 4.64 ms | 29.65 ms |
| Mid-fight: `--room 1`, just inside room 1's door, shot at within 2.4 s | 4.75 ms | 7.67 ms | 12.61 ms | 14.75 ms |

**The hand-built run's rooms** (the proving ground's frame-time scenes,
`NATIVE_ONLY=pen,offices,hall NATIVE_FRAMETIME=<file> proving-ground`, the
script's way: 180 frames to settle, 300 measured, one 60 Hz step a frame).
"Frame" is the frame's CPU work, "step" the simulation's part of it, "GPU"
the drawing's GPU time:

| Room | Frame median | Frame 95th | Frame 99th | Worst | Step median | Step 95th | GPU median | GPU 95th |
|---|---|---|---|---|---|---|---|---|
| Pen | 6.81 ms | 15.14 ms | 17.62 ms | 41.03 ms | 4.80 ms | 12.29 ms | 6.32 ms | 6.50 ms |
| Offices | 7.98 ms | 12.86 ms | 16.20 ms | 18.54 ms | 5.77 ms | 10.34 ms | 6.94 ms | 7.33 ms |
| Hall | 8.19 ms | 13.42 ms | 16.89 ms | 23.69 ms | 6.48 ms | 11.55 ms | 5.14 ms | 6.03 ms |

The step's median split in the offices: bodies 2.01 ms, physics 1.66 ms
(the engine alone 1.42 ms), bots' minds 0.84 ms, the bodies' matter laid
0.21 ms, weapons 0.20 ms. These rooms go with the hand-built facility
(owner decision 4); they are kept here as the bar for a room of the same
size in the rewrite.

**Pictures looked at** (kept on desk in `~/ex/last-bevy/baseline/shots/`):

- Seed 6 at the start, 2.5 s in: the player behind the concrete blind
  wall, the earth bank's strip to the west, turf, everything past the wall
  drawn dark as unseen, the mud yard of the first lot beyond. HUD: the run
  line (`ROOM 1/2  2 LEFT  0 DOWN  0:02.4  SEED 6`), the health figure,
  blood 6300 ml, the stamina bar, load 21.5 kg, `Maple C7 semi 19+1`, the
  magazine drawn as rounds with `19+`, and the quick slots (4 medkit, 5
  tourniquet, 6 frag).
- Seed 6 `--room 1`, 2.5 s in: the player inside building 1's north door,
  already hit (bleeding 8.4 ml/s, the figure's torso tinted); concrete
  outer walls, a thin partition with a doorway, wooden doors east and
  west, window gaps, sun shadows; a hostile by the east wall; the lit
  ground outside seen through the openings in yellow-green cones.
- The offices (proving ground): the player at the doorway with an empty
  magazine, blood on the ground, bodies down inside.

**The saved game:** desk `~/ex/last-bevy/` holds the release `gunfight`
and `proving-ground`, their `assets/`, and `RUN.md`
(`cd ~/ex/last-bevy && ./gunfight --seed 6`). The game finds its assets at
a path fixed when it is built, so the two binaries were rewritten in that
one string to `/mnt/ex/last-bevy/assets` (same length, padded with
slashes); nothing else in them changed. The folder must stay where it is.
