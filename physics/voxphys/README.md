# voxphys

A voxel physics engine in which everything is voxel matter. There are no
colliders and no shapes kept beside the voxels: a body is an object of
voxels, its mass, middle and inertia are its voxels', and contacts are
found where two objects' voxels meet. Contacts and joints are solved with
Box2D v3's soft step, still islands sleep, and contacts that are pushed
past what their matter can take crush it.

In gameta it is used by gunfight (`games/gunfight`). breach, a
first-person game on it, is archived in the tag `archive/games-2026-11-09`;
the drive game, outside gameta, still uses the copy in the archived voxphys
repo.

It lives in gameta at `physics/voxphys/` and stands alone: it depends on
no other gameta crate, window, GPU or audio crate (gameta's dependency test
holds it to that).

## Crates

- **`voxphys-matter`** (`physics/voxphys/matter`): materials, voxel objects in
  sparse 8³ bricks placed by a pose, the ray walk through them, damage as
  editing, and what still holds together.
- **`voxphys`** (`physics/voxphys/voxphys`): the physics over that matter: bodies,
  contacts, the soft-step solver, joints and muscles, destruction inside the
  contacts, islands and sleep, and queries (rays, overlaps, sweeps).
- **`voxphys-systems`** (`physics/voxphys/systems`): what the matter does
  beyond moving, beside a voxphys physics and told of its changes
  (`voxphys::Hooks`): heat, the air and its hot layer, liquids, fire, and
  the load the still matter carries, with what gives (`give_way`). A
  physics that needs none of it (gunfight) uses voxphys alone.

How it works, and why: [`docs/engine.md`](docs/engine.md).

## Build and test

```sh
cd ~/code/gameta/physics/voxphys && scripts/slow-tests.sh            # the slow tests
cd ~/code/gameta && cargo test -p voxphys -p voxphys-matter -p voxphys-systems  # just the engine's tests
```

The engine's crates build optimised in every profile (gameta's root
`Cargo.toml` overrides `profile.dev` for them): the physics is too slow to
test unoptimised.

## The contact bench

A contact-model change is measured, not judged by eye: `voxphys/examples/contact_bench.rs`
rests steel bars on an edge and on a corner, rolls and bounces balls, sets
cubes at a ledge and over a slot, and times a 200-block rubble heap, one
JSON line a measurement. `scripts/contact-bench.py` builds it into any
commit or tree on box2, adds the suites' own heavy-body and rubble probes,
times the heap and the slow suite on desk, and compares a run against a
baseline's:

```sh
cd ~/code/gameta && physics/voxphys/scripts/contact-bench.py run main origin/main --out main.jsonl
cd ~/code/gameta && physics/voxphys/scripts/contact-bench.py compare main.jsonl candidate.jsonl
cd ~/code/gameta && cargo run -p voxphys --example contact_bench -- 1 4   # bands 1 and 4, no remotes
```
