# Direction

A top-down tactical shooter where every fight is decided by what things
are made of. Play is the goal; physical matter is the means.

## The game

You go into places held by armed people and come out alive, with what
you carried in and what you took. Today that is a short run of rooms
(`docs/design.md`); later it is an open world to survive in, with guns
you build from parts.

What makes it this game and not another:

- **Cover is real.** A wall stops a round or doesn't, by what it is made
  of and how thick it is. Drywall hides you but doesn't protect you;
  concrete does both, until enough of it is shot away.
- **Damage stays.** A hole in a wall is a new line of fire. A cracked
  plate protects less in the next room. A wound bleeds until you treat it.
- **Guns are physical things.** A gun is its parts and the round it
  fires: weight, length and barrel decide how it handles in a doorway and
  how far it reaches.
- **Enemies are bodies like yours.** They see along real lines of sight,
  hear real sounds, miss for the same reasons you do, and fall the same
  way. They are hard because of where they stand and how many they are,
  not because they cheat.

Its kin: Teardown (everything is voxels, every interaction physical) and
Noita (every pixel a simulated material), here in a top-down tactical
shooter.

## The means: everything is matter

The world has one source of truth: voxel matter, each voxel a material
(concrete, brick, drywall, wood, steel, cloth, flesh, glass…). Every
system is a view of that matter or a question asked of it:

- **The picture** is what the camera's rays meet.
- **Sight, light, sound and rounds** are rays through it. What blocks,
  dims, muffles or stops them is the matter in the way.
- **Destruction** edits it: what a round or a blast knocks out is gone,
  and what was knocked out flies as itself.
- **Physics** moves pieces of it: a body, a door, a crate, a wall section
  that lost its support. The engine is our own,
  voxphys (`physics/voxphys/` in gameta); improve it
  whenever the game needs something from it.

So there is one representation (no collider, hull or box beside the
voxels; `last-bevy:docs/one-truth.md`), one physics, one ray query for sight,
light, sound and rounds, and a picture that shows the simulation and
invents nothing.

## The test for a feature

1. **Does it change what the player does or decides?** A new room, a new
   gun, a reason to pick one door over another. If a player would not
   notice it, it waits.
2. **Is it made of what already exists?** Prefer a property of matter
   (a material that burns, a surface that ricochets) or a thing made of
   matter (a door, a plate, a gun part) over a rule of its own. A
   scripted outcome, a hidden number tuned to force a result, or a second
   copy of the world is the wrong shape: find the property or the object
   instead.
3. **Is it data?** A new item, gun, room or bot type is an entry in
   `assets/data`, by id, with one source of truth (`docs/design.md`).

## What it does not mean

- Not realism for its own sake. When a faithful outcome plays badly, the
  game changes the place, the numbers in the data or the matter's
  properties until it plays well. Play wins.
- Not faithfulness before fun. Matching published figures is a fine
  default for the data, never a reason to hold up a feature.
- Not voxels where they cannot help: the interface and the audio mix stay
  as they are, fed by the matter where it matters.
