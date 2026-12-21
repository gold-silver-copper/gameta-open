# Crucible — The Golden Mile

A maximalist combined-arms milsim vertical slice unifying **18 real `gameta-open` workspace crates** under one Narrow Waist (`src/bridge.rs`):

- **`world`** (`world::alpine::world::Terrain`, `world::alpine::solar`): multi-km alpine ridge-and-valley terrain, procedural conifers, and NOAA/Meeus solar ephemeris.
- **`xpbd` + `vehicles`**: 300 Hz × 8-substep BeamNG-style soft-body node-beam dune buggy with elasto-plastic crumple-zone beams, spoked wheels, tire rutting, gearbox/LSD, and an 11-body dual-quaternion skinned ragdoll rider (`Vehicle::mount`/`dismount`).
- **`voxphys` + `voxphys-matter` + `gunfight-sim`**: local destructible compound anchored on the graded plateau via `SectorFrame` (`f64 Y-up <-> f32 Z-up`), 107 weapons, 43 attachments, 40 armor pieces, Tarkov grid inventory, 800-fragment Mott-Gurney grenades, and tactical bots — coupled bidirectionally to `xpbd` via `couple_vehicle_with_voxphys` so ramming a wall shatters real `voxphys` bricks AND jolts/bends the vehicle's chassis beams.
- **`surf`**: exact Counter-Strike: Source (`CGameMovement`) on-foot FPS movement over `MilsimSolid` (`TerrainField` + live `voxphys` walls/breaches + parked vehicle hull), driving `gunfight_sim::World` (`external_motion = true`).
- **`gunfight-sound` + `door::sfx::Engine` + `dsp` + `play`**: one shared `play::Out` running Friedlander muzzle shockwaves, supersonic N-waves, Woodworth ITD, 8-ray room early reflections, mass-law wall low-pass, a physical 4-stroke waveguide piston engine driven live by `vehicles::Telemetry`, and a muffled dashboard FM/shortwave radio.
- **`tui` + `gpu`**: live `ratatui` Tactical PDA (`Tab`) AND an offscreen `512×384` `wgpu::TextureView` rendered live onto a **3D in-world Bunker CRT terminal** displaying vehicle telemetry, `gunfight-sim` vitals, solar ephemeris, and a Dijkstra RF comms relay graph.

```sh
cargo run --release -p crucible
```

## Controls
- **Mounted (`xpbd` Soft-Body Vehicle):** `WASD` throttle/brake/steer, `Space` handbrake, `V` chase/cockpit camera, `K` dashboard radio, `F` dismount to FPS
- **Dismounted (`surf` CS:S + `gunfight-sim`):** `WASD` move, `Space` jump, `C`/`Ctrl` crouch, `LMB` fire, `RMB` ADS, `R` reload, `B` fire mode, `G` throw grenade, `1`–`4` slots, `E` interact door/CRT relay, `F` enter vehicle
- **Diegetic Comms:** `Tab` open/close live `engine/tui` Tactical PDA, `Esc` exit

Headless 1280×720 Golden Mile preview:
```sh
crucible --script 1280x720 --preview
```
