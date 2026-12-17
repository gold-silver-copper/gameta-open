# vehicles

Soft-body vehicles on `physics/xpbd`, for any game: a dirt bike, a dune buggy and a road coupé, with their
rider or driver as a ragdoll, and the one person's body every game shares (`body`). No sound, no window, no
GPU: it depends on `xpbd`, glam and `shapes/mesh` only. What to draw is handed over as plain data, built in
`look` apart from the physics. It came from borrego (which rides the bike and the buggy); nightline drives the
coupé. The long account of how the vehicles are made and why is in `games/borrego/docs/architecture.md`,
section `vehicles`.

## The idea

A vehicle is real parts in the solver, not a formula: heavy frame nodes joined by beams that bend, stay bent
and snap; rigid parts beamed into the frame on brackets; suspension arms on sprung hinges, uprights on ball
joints, links as beams, wheels as hubs on hinges with rims on spokes; a rack on a slide; an engine with a
clutch and gearbox turning the wheels. Only the tyre's grip is a model (`tyre.rs`): the solver gives the
ground's push, the patch's pull is worked out from its slip.

Four-wheelers are built from a **plan** (`car::Plan`): the structure's nodes and members, crumple zones, the
rigid parts and their brackets, each corner's wishbone geometry, springs and dampers, tyres and wheels, the
rear as trailing arms or wishbones, anti-roll bars, the differential, brakes, steering, a driver's seat or
none, the parts that can come off, and the look. `buggy::plan()` and `coupe::plan()` (or `coupe::unmanned()`)
are two plans for the one builder; a game may change a plan's numbers or write its own.

## Using it

```rust
let mut car = Vehicle::spawn(&mut sim, Kind::Coupe, at, heading, dt, group)?;      // or Kind::Bike, Kind::Buggy
let mut car = Vehicle::spawn_car(&mut sim, Kind::Coupe, coupe::unmanned(), at, heading, dt, group)?;
// each step:
car.drive(&mut sim, &ground, &Controls { throttle, brake, steer, lean, start }, dt)?;
sim.step(dt, Some(&ground))?;
let t = car.telemetry();            // speed, revs, gear, each wheel's contact, impacts, broken beams
for look in car.looks() { /* what to draw, bound to the bodies it moves with */ }
```

- `ground` is the game's: `trait Ground: xpbd::Terrain { fn grip(&self, x, z) -> Grip }`.
- Spawn under the coarsest substep count the game runs: every beam is made as stiff as that substep resolves.
- `set_manual`/`shift`, `set_handbrake`, `set_wheel` (the front wheels' angle asked outright, for a game with
  a steering layer of its own), `launch` and `in_gear`, `place`, `set_down_clear` and `stand_up_clear` (at the first of the
  spots offered where it, and with the second its rider, lies in nothing: the solver throws what is set down
  inside another body), `mount`/`dismount`, `car()` for a
  four-wheeler's parts (nodes with where they were built, hubs, the parts that can come off).
- `keys::Eased` turns all-or-nothing keys into a hand's and a foot's movement.
- `body`: one person in the solver for every game: an 80 kg adult's eleven capsules and their muscled joints
  (`Person::build` from a `Skeleton` of joints, placed in the world by a `Frame`),
  `two_bone` reach, and `Muscle::aim`/`Person::aim` to pull it towards a pose. The rider, fjell's skier (who
  adds skis and poles) and borrego's dropped ragdoll are all this body.
- `look`: the surface table (`Finish`, `Surface`), the person's figure, the bike's and buggy's looks, and
  `forms` putting a look together from `mesh::build`'s shapes.

## Checks

```sh
cd ~/code/gameta && cargo test -p vehicles
cd ~/code/gameta && cargo run --release -p vehicles --example cost
```
