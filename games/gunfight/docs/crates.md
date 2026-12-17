# The crates

Four crates, each line a crate and the crates of ours it uses:

```
gunfight-sim     (none)                       crates/sim
gunfight-draw    gunfight-sim                 crates/draw
gunfight-sound   gunfight-sim                 crates/sound
gunfight         gunfight-sim, -draw, -sound  . (src/, tests/)
```

The packages are named `gunfight-*` in gameta, so a short name like
`sound` never collides with another crate's; below, `sim`, `draw` and `sound` are short for
them.

`draw` and `sound` never use each other.

| crate | owns |
|---|---|
| `sim` | The game's state and its step, with no GPU, audio or window code. One `World` owns the engine (`voxphys::Physics`, nothing mirroring it), the people and items (generational arenas: every lookup an `Option`), the content (loaded once, never changed), the change log of the still matter and the step's events. `World::step` runs its stages in a fixed order (`docs/rewrite-contract.md`). Its modules: `content` (the data files by id, validated as they load), `map` (the seeded map), `body` (people as rigs of capsules: posed by animation standing, by a ragdoll fallen; health by zone and armour class: `assets/data/people.ron`), `items` (each in one place), `weapon`, `rounds` (rays against matter and the rigs), `matter`. |
| `draw` | wgpu on `engine/gpu`'s device: the bricks compute renderer drawing the world into its image at 32 pixels a metre, that image enlarged by a whole number onto the view it is given (the window's image, or a `gpu::Picture` with no window), the interface's quads over it. People and held guns are authored voxel models (`assets/models/*.ron`, the format in `crates/draw/src/models.rs`), coloured by the kit's look (`assets/models/looks.ron`). It reads a `Frame` (the world, the camera, the quads) and never changes the world. |
| `sound` | Each step's events as effect voices on gameta's one sound output (`play::Out`), heard at the player's ears (6 dB quieter a doubling of distance, panned, late by the speed of sound; the player's own shot and hit at once, centred), every sound synthesised as the game starts. No audio device is silence. |
| `gunfight` | The binary: the content loaded, the map made from `--seed`, and the window (gameta's `engine/window`: the keys and mouse into the player's `Intent`, the camera, the fixed-step clock, one draw a frame; the GPU and its surface from `engine/gpu`), headless pictures and frame times, or the simulation alone (`--sim`). |

```
gunfight --seed 6                                  # a window
gunfight --sim 3 --seed 6                          # the simulation alone, then: every place finite
NATIVE_HEADLESS=1 SHOTS=target/shots gunfight --seed 6   # target/shots/gunfight.png
scripts/frame-time.sh                              # target/frame-time.json
```

The data lives in `assets/data` (`content.manifest.ron` names the files),
the shaders in `assets/shaders`.
