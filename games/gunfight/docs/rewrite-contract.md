# The rewrite's contract

The game rewritten without Bevy (the plan:
`~/code/notes/projects/top_down_shooter_game/no-bevy-rewrite-plan-2026-11-07.md`).
This page is the interface the lanes build on. Only the orchestrator changes
the files it names as the contract; a lane that needs a change asks.

## The crates

| Crate | What it is | Depends on (ours) |
|---|---|---|
| `sim` | The game's state and its step. No GPU, audio or window code. voxphys, glam, serde, ron. | none |
| `draw` | wgpu: the renderer, the interface's quads, pictures off screen. | `sim` |
| `sound` | The step's events as effect voices on gameta's sound output (`play::Out`). | `sim` |
| `gunfight` | The binary: the window and fixed-step loop (`engine/window`), headless mode, `--sim`. | all three |

`draw` and `sound` never depend on each other. The old Bevy game is gone from the tree (PR 1); copy from tag
`last-bevy` (`git show last-bevy:<path>`), only in the PR that plays it.

## The contract (orchestrator only)

- Each crate's `Cargo.toml`, and gameta's
  root `Cargo.toml` (the members, the stack with its versions).
- `crates/sim/src/lib.rs`, `ids.rs`, `world.rs`, `intent.rs`, `event.rs`.
- `crates/draw/src/frame.rs`.

What they define:
- **`World`** (`world.rs`). One struct owns every fact: `content`
  (`Arc<Content>`, never changed), `physics` (`voxphys::Physics<BodyKey>`,
  owned directly with nothing mirroring it), `people: Arena<Person>`,
  `items: Arena<Item>`, `player`, `changes` (the change log of the still
  matter), `events` (cleared at the start of each step), `steps`, and
  `stopwatch` (each stage's time in the last step).
- **Ids** (`ids.rs`). `Arena<T>` is a generational arena and `Id<T>` is an
  index plus a generation, so a stale id finds nothing. Every lookup returns
  an `Option`. `PersonId` and `ItemId` are arena ids. `DefId` names a
  definition in `Content` and only `Content` makes one. `BodyKey` is the
  engine's own `voxphys::Owner`.
- **`Intent`** (`intent.rs`). What a person means to do this step: where to
  walk, the aim point, pace, stance, the trigger, and one `Act` for the
  hands. The player's input writes the same intent a bot's mind writes.
- **`Event`** (`event.rs`). What happened this step, for sound, hearing and
  the screen: `Shot`, `Struck`, `Broke`, `Footstep`, `Wounded` and `Died`.
  Each has a position. Events report what happened; they are never the
  state.
- **`Frame`** (`frame.rs`). Everything `draw` reads in a frame: `&World`,
  `blend` (how far the clock is between the last step and the next), the
  camera `View`, and the interface's `Quad`s.

## The step

`World::step` runs once every 1/60 s, with 6 engine substeps. Its stages
run in this order:

1. **think**: bots write their intents, at 15 Hz, staggered.
2. **hands**: intents become hand tasks and movement.
3. **weapons**: guns cycle and fire.
4. **rounds**: rounds and fragments fly and hit matter.
5. **damage**: the energy they leave knocks voxels out (at most a budget's worth a step; the rest carried over).
6. **pose**: the recoil springs settle and the standing people's rigs and
   held guns are placed.
7. **physics**: `Physics::step`.
8. **ragdoll**: health goes on a step (bleeding, down, dead), the fallen are
   handed to the engine, and rigs are read back from their ragdolls.
9. **derive**: the change log updates what is derived from the matter
   (light, the walking grid).
10. **hearing**: the step's sounds reach the people who hear them.

Each stage is an empty function in `world.rs`. A lane wires its stage with
a one-line call into its own module, and that line is the only edit a lane
makes to `world.rs`. A new field on `World` goes through the orchestrator.

The loop (`engine/window`'s `Clock`, `src/windowed.rs`) runs at most 2 catch-up steps per
frame and drops any time it still owes after that. It then draws once,
blended between steps. Headless mode runs the same loop counted in steps,
one step per frame.

## People, as draw reads them (rewrite 2)

Rewrite 2 (`~/code/notes/projects/top_down_shooter_game/REWRITE2-PLAN.md`)
replaced the voxel bodies with rigs: a person is fifteen capsules, posed by
animation while it stands and read back from a ragdoll once it falls.
`sim` gives `draw` this, per person (`sim::body::Person`), and only this:

- `rig.parts: [glam::Affine3A; sim::body::PARTS]`, world transforms indexed
  by `sim::body::Part::index`, in this order: `Head, Torso, Pelvis,
  UpperArmL, ForearmL, HandL, UpperArmR, ForearmR, HandR, ThighL, ShinL,
  FootL, ThighR, ShinR, FootR` (15). Valid standing (animation and aim) and
  fallen (the ragdoll's bodies).
  **A part's frame:** origin at the middle of its capsule; +z along the
  capsule toward its near joint (up the spine for pelvis, torso and head; up
  a hanging limb toward the shoulder or hip; a hand's toward its wrist), a
  foot's capsule along +x heel to toe with its +z up; +x forward (the way the
  body faces, for a part at rest standing), +y to its left. A person
  standing still has every part turned only by its facing. Capsule sizes:
  `Part::capsule(&world.content.people.rig)` and `Part::axis`.
- `team: sim::body::Team` (`Player`, `Hostile`).
- `look: sim::LookId`: the kit's look, by place in `Content::looks()`; its
  name is `Content::look_name(id)`, the name given in `kits.ron`'s `look`
  (`look.operator`, `look.rifleman`, `look.pistol_rusher`, `look.heavy`),
  which LOOK keys its look data by (palette, worn pieces such as helmet,
  vest, pack).
- `held: Option<sim::body::Held { item: ItemId, model: ModelId, at: Affine3A,
  muzzle: Vec3 }>`: what is in its hands, posed. `at` is the model's frame
  in the world: **origin at the grip, +x along the bore toward the muzzle,
  +z up**. `muzzle` is the muzzle's tip in the world. Absent when the hands
  are empty, and always once fallen (it lies on the floor as an item).
- `ModelId`: place in `Content::models()`; its name is
  `Content::model_name(id)` and it names `assets/models/<name>.ron` (LOOK's
  format). A gun's name is its class's (`WeaponDef::class`): `pistol`,
  `revolver`, `smg`, `carbine`, `rifle`, `battle`, `dmr`, `bolt`, `shotgun`,
  `lmg`, unless the item's `model` names another (`bullpup`, `belt_lmg`,
  `bolt_scoped`, `sawn_off`); anything else in the hands is its category's,
  lower case (`medical`, `grenade`). A part on a gun with a `model` shows at
  the gun's point its socket says (`rail`, `under`, `muzzle`).
- Standing people are not bodies in the engine nor in its scene; a fallen
  person's ragdoll bodies are (`ragdoll.bodies`), and `draw` draws them from
  `rig.parts`, leaving those bodies out of the moving things it draws.
- Effects stay as before (`sim::Event`s, `crates/draw/src/effects.rs`).

The game's rules for people are `assets/data/people.ron` (`PeopleRules`):
zones, each round's damage and class, armour by class, bleeding, flinch,
recoil spring.

## Who owns what (PR 1)

| Lane | Files |
|---|---|
| Orchestrator | the contract above, this page |
| Renderer | `crates/draw/**` except `frame.rs`, `assets/shaders/**` |
| Simulation | `crates/sim/src/{content,map,body,items,weapon,rounds,matter}/**`, `assets/data/**` |
| Shell | `src/**`, `tests/**`, `crates/sound/**`, `scripts/**`, other docs |

`content/`, `body/` and `items/` start as small seeds: `Content` loads the
manifest and item files by id, `Person`, and `Item` with its one `Place`.
The simulation lane grows them.

## Running it

- `gunfight`: opens a window. `Esc` or closing the window quits.
- `NATIVE_HEADLESS=1 SHOTS=<dir> [FRAMES=N] gunfight`: no window; a wgpu
  adapter with no surface draws N frames and writes the last one to
  `<dir>/gunfight.png`.
- `gunfight --sim [SECONDS]`: the simulation alone, with no GPU, then
  `every place finite` (this is the smoke test).
- Content comes from the `assets/` the binary was built from, or from
  `$ASSETS` (on a copy somewhere else).

## Rules from the first commit (plan, section 2)

- No `bevy` or `bevy_*` package in gameta's `Cargo.lock`. The gates refuse one.
- Lints: forbid `unsafe`; deny unwrap, expect, indexing, panic and
  `dbg!`. Code outside tests doesn't panic.
- No ECS crate, egui, kira, rodio, gilrs or slotmap.
- wgpu's errors are kept and returned, not panicked on. A lost or outdated
  surface is reconfigured. A missing audio device means silence.
- Copy Bevy-free code file by file, only in the PR that plays it. A file
  that needs more than mechanical edits is rewritten. No `Entity`
  stand-in, and no compatibility layer.
- Scope stays frozen until parity (`docs/parity.md`). Anything extra needs
  the owner's yes.
