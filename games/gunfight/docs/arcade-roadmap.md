# Gunfight — Ten Days Out improvement roadmap

**Engineering roadmap · 16 December 2026 (updated with `feat/ten-days-out-improvements` progress).** This is a plan for elevating [Ten Days Out](ten-days-out.md)—the default one-life, ten-map survival journey—across performance, visuals, gunplay, movement, audio and simulation. [Outbreak](campaign-status.md) and Quick Play remain intact and share the same engine upgrades.

### Shipped in the current pass (`feat/ten-days-out-improvements`, Waves 1–30)
- **Pillar 1 (Retries, renderer reset & performance):** Fresh `Again` edge during `END_BEAT_STEPS` after loss (with held-key guard); `Renderer::reset_world()` / `Bricks::reset_world()` keeping GPU pipelines across retries, stairs and day transitions; opt-in `GUNFIGHT_TIMINGS=1` logging; bit-parallel `u16` sky occlusion bake (`SKY_CELL = 8`, 10 layers); parallel brick-direct `ground_map` and sparse-brick `StillMap::begin` fast path (Day 3 Frame-1 CPU `150.5 ms -> ~70 ms`, Outbreak `119.5 ms -> ~69 ms`); tight cone 2D AABB tile culling, zero-trig cone rear-hemisphere reject, flat `countTrailingZeros` sparse bitmask lighting (`TILE_LIGHTS = 6`), volumetric `air_pass` clipped unconditionally to `smoke_span`, and pre-allocated combat GPU buffers (`960x540` live steady-state `3.7–10.9 ms p50`, `gpu p50 3.1–7.1 ms`).
- **Pillar 2 (Gunplay, ballistics & attachments):** Starvation-free `Effects::saw` category budgets with player-priority scheduling; gun-class & muzzle-device dynamic muzzle flash (`flash_factor`) and tracer lights; `Event::NearMiss` (supersonic N-wave crack vs subsonic whiz), `Event::Ricochet`, brass/shotshell visual arcs + delayed surface-aware casing clinks; stance/movement/wounded recoil control; real weapon attachment mechanics (`Assembly`: optics sway, foregrips sway/recoil, crouched stationary bipod + `BIPOD` HUD tag, visible crimson laser dot + `LASER` HUD tag, suppressors `-26 dB` + `SUPP` tag + suppressed flash/report, compensators `+3 dB` & flare, flash hiders `0.45x` flash, subsonic `0.55x` acoustic energy); `Handling::DryFire`, `PinPull`, `RoundIn`, `Bolt`, `Bandage`, `Tourniquet`, plus delayed last-round slide/bolt-lock and low-magazine follower audio cues.
- **Pillar 3 (Destruction, firefights & simulation):** Per-deposit `Event::Broke` across six material families; persistent `glass_patches` (`StepSurface::Glass` +14 dB alert) & `scorch_marks`; persistent blood splatter (`still.lay_coat`), bleed trails, death pools, and blast wall soot charring; ballistic & blast door unhinging; melee environmental contact, glass shattering & door shove; volatile fuel drum (`barrel`) and vehicle petrol/diesel fuel tank (`car`/`lorry`) ignition (`Event::FuelBlast`) with bounded chain reactions, grenade fuel ignition, lingering volumetric blast smoke, ragdoll knockback, and death attribution; real tactical smoke grenades (`World::smokes`, `Event::SmokePop`, `sight::smoke_blocks`); single-release floor loot spill for destroyed fixtures.
- **Pillar 4 (Visuals, lighting & atmosphere):** Real baked directional sky occlusion; `LAMP_WORDS = 12` per-lamp RGB (`Warm`/`Cool`/`Beacon`) with persistent shootable/blastable `World::lamps` (`GFWRLD05`), breathing hazard beacons, subtle cool-tube ballast dip, outdoor site floodlights, Outbreak corner lamps, and multi-storey block corridor light rhythms; directional tactical flashlights (`Person::torch`, `KeyZ`, `TORCH` HUD tag); glossy wall/floor blood specular, rain-slicked pavement, procedural rain puddles & winter snow ground dusting; billowing 3D drifting volumetric smoke & muzzle gunsmoke wisps.
- **Pillar 5 (Audio, acoustics & AI):** Pre-synthesized breakage, armor trauma-plate vs soft aramid vest vs flesh hit acoustics, delayed body-fall & gear-clatter audio, close-quarters handling/body-fall hearing, velocity-sensitive door pushing (`Creep` silent / `Walk` creak / `Run` slam), shared mass-law wall attenuation (`hearing::wall_db`), `StepSurface::Snow` (`-4 dB` outdoor muffling), real hearing protection (`utility.ear_pro` + `EAR PRO` HUD tag), indoor early reflections, and zero-alloc ambience (rain with indoor muffling, wind, room tone, fluorescent 120/240 Hz hum, low-HP/bleed heartbeat); sweeping-beam torch stealth AI, shattered-lamp torch activation, squad `ManDown`/`UnderFire` hold-break, wounded cover-to-bandage, breach reactions, ajar-door targeting fix, tactical smoke screening, Outbreak infected physicality & fixed infected death attribution.
- **Pillar 6 (Movement & locations):** Smooth crouch-pace interpolation, wounded limp/hunch/sway, weapon-weight posture, kinetic lateral banking, recoil shoulder follow-through, hit/shove bracing, vault takeoff audio & landing knee compression; deterministic 4-candidate pre-voxelization 2D layout scoring (`map::layout::score_layout`), per-site lighting temperatures, waist-sill glass partitions in Offices/Wards, industrial fuel-hazard props, and Ten Days Out tactical gear/attachment scavenging.

### Phase II — Shipped (`feat/ten-days-out-improvements`, Phases 0–5 / Waves 1–32)

Both top priorities identified after Phase I are now implemented, unit/integration-verified, and live-audited on `feat/ten-days-out-improvements`:

- **#1 Physically-based procedural gunfight audio (`engine/gunfight/sound/` + `hearing/`):**
  - **Synthesis (`bank.rs`):** Asymmetric Friedlander shockwave muzzle blasts (`6` seeded variants × `11` classes, crest factors `18.4–23.7 dB`, monotonic sub-bass hierarchy `Smg 0.026 < Pistol 0.030 < Revolver 0.032 < Carbine 0.048 < Rifle 0.055 < Lmg 0.064 < Battle 0.068 < Bolt 0.079 < Shotgun 0.087`), supersonic Mach-cone N-waves, multi-modal foley (`pump_rack`, `bolt_turn`, `slide_rack`, `shell_in`, `cylinder_click`, 3-variant material strikes/breakage/ricochets, heel-to-toe footsteps, blast pressure sweep + debris fallout, 3-formant callouts), manual-action (`Bolt`/`Pump`/`Break`) shell ejection synced to `Handling::Bolt` in both `gunfight-sound` and `gunfight-draw`, and distinct flesh/ceramic-plate/soft-vest routing for all combatants.
  - **Real-time stereo `AcousticEngine` (`engine.rs` + `lib.rs`):** Zero-alloc lock-free `rtrb` command ring (`48` priority-safe voices), Woodworth ITD (`0..0.62 ms`) with `20 dB` far-ear head-shadow presence, ISO 9613-1 distance air absorption LPF, frequency-dependent mass-law wall LPF, single-bend doorway/breach diffraction (`hearing::diffracted_wall_path`), click-free fade-swap 8-ray early reflections (`hearing::acoustic_room` with floor Sabine reflectivity, winter snow hush, rain wetness), 16-line Hadamard FDN late reverb + outdoor terrain slapback, salience-ranked & micro-staggered breakage/strike/ricochet cascades, active electronic `ear_pro` compression, clean title/pause/world-swap silence, 1-pole stereo DC blocker (`dc <= 0.00005`), and `AdaaSoftClip` headroom (`peak 0.817–0.831`).
- **#2 Full material-driven ballistic environmental destruction (`engine/gunfight/src/{rounds,matter,doors,weapon/throw,world,nav,bots}` + `materials.ron` + `fixtures.ron` + `draw/`):**
  - **Ballistic physics:** Full ammo × caliber/deformability × velocity × angle × material × thickness destruction; energy-conserving surface ricochets; distance-weighted entry/exit craters; cubic 3D stress falloff; secondary ballistic exit spall; calibrated `materials.ron` masonry, wood, drywall & soft-cover profiles.
  - **Structural & explosive breaching:** Two-tier fracture cracking (`CRACKED` + `DEEP_CRACKED` + overhead rim cracks), lintel-guarded bounded overhang collapse with V-flare breach lips, wall-shielded explosive wall breaching, real `4 mm` sheet-glass building & car window blowout, blast-wall soot GPU sync, wall-shielded blast door breaching + ballistic shotgun/rifle door breaching, wall-shielded blast knockback & lamp shattering, four-zone vehicle ballistics (`2 mm` steel doors, `4 mm` glass cabin, cast-iron engine block cover, rear petrol/diesel tank detonation), material-true red brick/mortar/timber/plaster floor rubble (+6 dB crunch for bot hearing), and instant `Nav::topology_rev` bot breach exploitation.
- **#3 Performance & verification (`311/311` tests green, `0` clippy `-D warnings`):**
  - Split crack/ground rebuilds, incremental shrinking-bounds `StillMap` + cached `flat_occ`, and bounded detached debris rigid-body culling/capping/retirement (`-47%` post-breach CPU on 3-storey Meridian Tower).
  - Verified locked 60 FPS across all 5 core regression scenarios + 3 unseen *Ten Days Out* seeds/days at `960x540` (`p50 3.9–11.0 ms`, `p95 4.6–14.3 ms`, grenade wall-breach Office `p50 8.63 ms / p95 11.46 ms`).

**Still open (after Phase II):** `desk` release micro-benchmarking and separate research tracks (continuous multi-storey buildings, advanced body simulation).

**Make the simulation's existing depth unmistakable in every fight.** Gunfight already computes far more physical truth than it communicates to the player: 60 Hz ballistic penetration and voxel strain, 15-part articulated character rigs, raytraced shadow-casting lighting and GGX specular shaders, mass-law acoustic attenuation, and 82 scenario premises across ten pools. Spend complexity on unlocking and connecting what is already there before inventing new game modes or rewrites.

Keep the overhead perspective, chunky voxel silhouettes, fixed-step simulation, permadeath ten-day structure, and the original Rust engine. No new modes to learn, no arcade score-chasing pivot, no forced electronic soundtrack, no full-body ML rewrite.

## Build order

| Order | Focus | Decision gate before moving on |
|---|---|---|
| 1 | **Performance & responsiveness:** fresh retry edge, `Renderer::reset_world()`, real *Ten Days Out* profiling | Are restarts, stair swaps and day transitions free of GPU pipeline rebuilds and stale state? |
| 2 | **Gunplay & combat feedback:** fix `Effects` starvation, unify sound/visual priority, wire muzzle-flash & tracer lights, weapon character | Does a chaotic exchange read clearly at normal speed without staring at the HUD? |
| 3 | **Destruction & simulation:** rich per-deposit `Event::Broke`, distinct material responses (glass, plaster, timber, masonry, steel), bot hearing on breakage | Do broken holes, debris, sounds, navigation and bot reactions agree across distant simultaneous breaks? |
| 4 | **Visuals, lighting & atmosphere:** local shadow-casting lamps, indoor darkening/sky occlusion, volumetric smoke/dust, wet GGX reflections | Does lighting strengthen atmosphere and day-to-day mood without breaking simulation sight parity or actor readability? |
| 5 | **Audio & real room acoustics:** synthesized material breakage, shared mass-law wall attenuation for the player's ears, cheap room tails | Do walls, doors and blown-open breaches audibly change the soundscape with zero audio-thread allocations? |
| 6 | **Movement & distinctive locations:** grounded locomotion/contact continuity on the articulated rig, layout/lighting/destructibility contrast across the 82 scenarios | Do rooms play physically differently without per-room engine conditionals? |

## Audit findings: what already exists in the codebase

Paths below use `games/gunfight/src/` for the game and `engine/gunfight/` for its simulation, drawing and sound crates.

| Existing capability | Current gap and consequence |
|---|---|
| Fixed 60 Hz simulation clock | [`World::step`](../../../engine/gunfight/src/world.rs) runs ten stages and six physics substeps, clearing `World::events` each step. [`Game::step`](../src/windowed.rs) delivers events to sound and rendering after each completed step. |
| Restart & world-swap path | [`Play::keys`](../src/play.rs) ignores all keys for 60 steps (`END_BEAT_STEPS`) after death to prevent a held `R` (Reload) from firing `R` (Again). On every world swap—retries, stairs and day transitions—[`Game::render`](../src/windowed.rs) consumes `session.changed` and reconstructs the entire `Renderer`, recompiling all eight compute pipelines and rebuilding `Painter` and `Models`. |
| Starved visual effects vs. audio | [`Sound::hear`](../../../engine/gunfight/sound/src/lib.rs) deduplicates player hits per tick, while [`Effects::saw`](../../../engine/gunfight/draw/src/effects.rs) spends a raw event-order cap (`STRIKES_A_STEP = 2`) inside one shared 16-slot effect vector (`MOST_EFFECTS = 16`). Lingering 30–40 step dust puffs and blood can silently drop new muzzle flashes and player impacts. |
| Real destruction, weak event handoff | [`matter::damage`](../../../engine/gunfight/src/matter/mod.rs) tracks voxel strain, cracks, and knockouts, then collapses all `Owner::Still` breaks into one `Event::Broke { at, voxels }` at the first deposit's entry *after* `physics.knock` deletes the voxels. [Effects](../../../engine/gunfight/draw/src/effects.rs), [sound](../../../engine/gunfight/sound/src/lib.rs) and [bot hearing](../../../engine/gunfight/src/hearing/mod.rs) all ignore `Event::Broke`. |
| Dormant GPU lighting & specular | [`light.wesl`](../assets/shaders/bricks/light.wesl) already implements tile-culled shadow-casting spotlights (`LAMP_WORDS = 8`), point flashes (`FLASH_WORDS = 5`), tracer segment lights (`STREAK_WORDS = 7`), volumetric smoke transmission, and GGX microfacet specular (`shine`)—and [`pixel.wesl`](../assets/shaders/bricks/pixel.wesl) already keeps unseen tiles dark to local lights. [`bricks.rs`](../../../engine/gunfight/draw/src/bricks.rs) currently feeds empty `lights`, `smoke` and `air` buffers and hardcodes `CLEAR` daylight. |
| Split acoustic systems | [Simulation hearing](../../../engine/gunfight/src/hearing/mod.rs) computes voxel mass-law dB attenuation through walls for bots. The player's [`Sound::hear`](../../../engine/gunfight/sound/src/lib.rs) uses only distance, pan and speed-of-sound delay—ignoring intervening walls completely. |
| Physical articulated character rig | [Rig](../../../engine/gunfight/src/body/rig.rs), [walk](../../../engine/gunfight/src/body/walk.rs), [hand poses](../../../engine/gunfight/src/tasks/pose.rs), [lean and vault](../../../engine/gunfight/src/body/moves.rs), [ragdolls](../../../engine/gunfight/src/ragdoll/mod.rs) and [brawl](../../../engine/gunfight/src/brawl.rs) already provide 15 articulated parts, close-cursor poses, leaning, vaulting, kicks and throws. Improve continuity and contact response rather than replacing the body. |
| Ten-day scenario pools & shelved storeys | [Ten scenario pools](../../../engine/gunfight/src/campaign/scenarios.rs) hold 82 scenarios; [`stage::build`](../../../engine/gunfight/src/campaign/stage.rs) checks walkability. `Days::shelved` stores multi-storey buildings as separate `(World, Stage)` pairs swapped at stairs. |

---

## Pillar 1: Performance & responsiveness

1. **Instant fresh retry during the loss beat.** When `Play::step` enters `Ending::Lost` (outside retained-world Outbreak), track whether `Action::Again` was already held or pressed at death. If held, require release first; once armed, accept a fresh `Again` press immediately during `END_BEAT_STEPS` while keeping the 60-step beat when the player does nothing. Leave `Quit`, pause/controls, clicks, victories and retained-world deaths untouched, and respect rebinding.
2. **Separate device-lifetime from world-lifetime state in `Renderer` and `Bricks`.** Add `Renderer::reset_world()` / `Bricks::reset_world()` to preserve compiled compute/render pipelines, layouts, `Painter` and immutable `Models`, while resetting still/moving voxel maps, pool state, lookup tables, ground map, pose blend, marks, effects, dynamic buffers and UI cache. Call `reset_world()` from `Game::render` on `play.changed()`—eliminating GPU rebuild hitches on retries, stairs and day changes alike.
3. **Measure real *Ten Days Out* performance.** Instrument restart boundaries (`retry request → world ready → first presentation`) and measure full campaign stages—not just Quick Play (`Play::new`)—on quiet `desk`. Test A → B → A world switches with different layouts and equal generation counters.

**Trap:** Do not reuse [`checkpoint.rs`](../../../engine/gunfight/src/checkpoint.rs) as a retry cache. Outbreak saves restore `metabolism: true`, skip [`Place::Fixture`](../../../engine/gunfight/src/items/mod.rs), and omit campaign state owned by `Days`.

**Exit:** Fresh `Again` works on frame 1 after loss; held `R` never misfires; practice preserves its day/road while a full journey still resets to day 1; stairs and retries never recompile GPU pipelines and leave no ghost marks, stale sounds or leftover effects. Target warm retry p95 < 100 ms on `desk`.

---

## Pillar 2: Gunplay & combat feedback

1. **Eliminate effect starvation and align priorities.** Replace the single 16-slot effect cap and raw event-order strike cap in [`Effects::saw`](../../../engine/gunfight/draw/src/effects.rs) with category budgets (flashes, strikes, breakage, blood) and player-priority reservation so lingering dust puffs never drop fresh muzzle flashes or player hits.
2. **Wire muzzle flashes and tracer lights into `light.wesl`.** Pack active muzzle flashes (`n_flashes`) and tracer streaks (`n_streaks`) into `self.buf.lights` in [`bricks.rs`](../../../engine/gunfight/draw/src/bricks.rs) with calibrated intensity and cull radius (`s_flash`, `s_tracer`, `s_cull`). Quiet frames stay on the fast `seen_lut` path; firing tiles dynamically light nearby walls, cover and wet surfaces without revealing unseen rooms.
3. **Mechanical weapon identity and honest cues.** Pair weapon classes with distinct motion timing, recoil/pose follow-through and synthesized handling/report profiles in [`bank.rs`](../../../engine/gunfight/sound/src/bank.rs). Interrupting a reload or action halfway must never emit a phantom completion cue or leak gestures into the next attempt.

**Exit:** Record short normal-speed fights (clean exchange, interrupted reload, chaotic multi-actor burst) and inspect with HUD off, muted, and audio-only. Player flashes, impacts and interrupted actions remain unmistakable under load.

---

## Pillar 3: Destruction & simulation

1. **Rich per-deposit breakage handoff.** Extend [`Event::Broke`](../../../engine/gunfight/src/event.rs) to carry local world position, dominant `MaterialId`, voxel count, and impact impulse vector. Compute summaries in [`matter::damage`](../../../engine/gunfight/src/matter/mod.rs) *before* deposits merge into `gone` and *before* `world.physics.knock` deletes the voxels. Coalesce overlapping same-material hits within a small spatial radius while keeping distant breaks on `Owner::Still` (such as two windows in one tick) distinct, conserving total broken voxel counts.
2. **Unmistakable material responses.** Classify broken materials from physical properties (`clear`, `brittle`, `density_kg_m3`, `modulus_mpa`) rather than hardcoded names:
   - **Glass:** sharp specular shards spraying along impact impulse and settling on the floor.
   - **Plaster / drywall:** pale lingering dust plume.
   - **Wood / timber:** chunky splinters arcing outward.
   - **Masonry / concrete / brick:** heavy falling rubble chunks plus brief low dust.
   - **Metal:** tight hot spark burst.
3. **Bot hearing and loot integrity.** Feed `Event::Broke` into [`hearing::sound`](../../../engine/gunfight/src/hearing/mod.rs) scaled by material and broken voxel count so shattering glass or breaching cover alerts nearby hostiles. Enforce an explicit loot policy for destroyed searchable cabinets (release contents once or preserve reachable inventory; never duplicate or silently erase items).

**Exit:** Breaking two distant windows in one tick spawns distinct sounds, directional debris and nav holes at both sites; muting audio still differentiates glass, plaster, timber and masonry; multi-storey revisits preserve damage; retry clears it.

---

## Pillar 4: Visuals, lighting & atmosphere

1. **Bring *Ten Days Out*'s weather and hour-of-day to life.** Today's days already specify dawn, overcast noon, autumn haze, rain, dark building interiors and dusk ([`ten-days-out.md`](ten-days-out.md)), but only grade flat daylight. Introduce local shadow-casting lamps (overhead fixtures, street/interior lamps, optional weapon/carried light) through `light.wesl`'s existing `LAMP_WORDS = 8` path, and evaluate whether multi-colored venue contrast justifies per-lamp RGB tint over the single global `view.lamp_c_*`.
2. **Indoor darkness, sky occlusion and volumetric smoke/dust.** Activate `sky_cell` / roof dimming for interiors so local lights and muzzle flashes read with real contrast, and populate the dormant `smoke` / `air` buffers for blast smoke, drifting plaster dust and rain haze. Keep glossy surfaces (wet asphalt/concrete in rain, metal, glass) catching light via `light.wesl::shine`.
3. **Sight parity and accessibility.** [`sight::looker`](../../../engine/gunfight/src/sight/mod.rs) currently assumes uniform `day` illumination. Whenever dark interiors or local lamps affect illumination, keep simulation sight and GPU sight strictly aligned—either keeping ambient illumination above the gameplay floor (presentation-only mood) or sharing local light sources across both systems. Provide steady-light and reduced-motion settings.

**Exit:** Paired A/B runs on dark interiors and rain stages confirm lighting and smoke increase spatial clarity and atmosphere without hurting actor silhouette readability or leaking hidden actors/items.

---

## Pillar 5: Audio & real room acoustics

1. **Synthesized material breakage.** Add pre-synthesized clips in [`bank.rs`](../../../engine/gunfight/sound/src/bank.rs) for glass shatter, wood snap, drywall crumble, masonry break and metal clang, played in [`Sound::hear`](../../../engine/gunfight/sound/src/lib.rs) scaled by broken voxel count with per-step voice bounding.
2. **Unified acoustic wall attenuation.** Extract the mass-law wall loss calculation in [`hearing/mod.rs`](../../../engine/gunfight/src/hearing/mod.rs) into a shared query and apply bounded wall attenuation to non-player sounds in `Sound::hear` on the game thread (zero geometry queries or allocations in the audio callback). Shots behind concrete sound muffled; breaching a wall, shattering a window or opening a door physically opens the sound.
3. **Room response & diegetic ambience.** Pass cheap, amortized enclosure metrics from the game thread for room reverb tails and subtle environmental beds (rain on roofs, wind, interior hum). Keep all cues legible and ambience/volume configurable.

**Exit:** Audio-only review cleanly separates gunfire behind concrete vs. open line-of-sight, and differentiates glass, wood, masonry and metal breaks without clipping or starving `play::VOICES`.

---

## Pillar 6: Movement, physicality & distinctive locations

1. **Grounded locomotion & contact continuity.** Build a clean transition timeline on the existing 15-part rig across walk, run, creep, crouch, lean, vault and recovery—feet plant, hips follow, camera stays steady. Extend contact-aware stumbles and bracing to NPCs colliding with furniture or taking hits. Test any new committed move (such as a fast crouch/dive into cover) strictly on movement utility without granting invulnerability frames.
2. **Make the 82 scenarios physically distinctive.** Sample cheap 2D plans before voxelization, keep walkability and doorway laws, and select diverse layouts by loop count, sightline contrast, lighting contrast and **destructible-cover impact** (how much the room's sightlines and paths change as glass/timber/drywall break). Use a separate seed stream for decorative props and lamps so visual dressing never reshuffles campaign roads.

**Exit:** Unseen campaign seeds feel physically varied in rhythm and cover dynamics across all ten days without per-scenario engine hacks, and identical seeds reproduce layouts in the same build.

---

## Separate research tracks (off the critical path)

- **Connected multistorey spaces:** Prototype one mezzanine overlooking one lobby (thrown item crossing the opening, unified visibility/occlusion/sound/contact) and compare against a cutaway of today's shelved floors before touching the campaign.
- **On-demand last-3-seconds death review / slow-mo playback:** Only pursue once core combat, audio and performance meet targets, using compact pose + geometry delta rings so retry latency is never impacted.
- **Full-body physics / learned locomotion:** Only revisit if a concrete grounded movement cannot be expressed by contact-aware articulated poses.

---

## Verification & performance gates

Keep seed, route, resolution, input and build fixed for paired comparisons, then confirm on unseen seeds:

| Case | What it checks |
|---|---|
| `gunfight --seed 3 --column` | Shelter opening: loose kit, searchable locker, visible-only rim, no hidden directions. |
| `gunfight --seed 4 --day 3` | Recovery: broad search area legibility without exact item pins. |
| `gunfight --seed 151 --day 3` | Multi-storey building: stairs transitions (`reset_world()`), damage persistence, retry reset. |
| `gunfight --theme office --seed 6` | Quick Play control: fast retries, glass/drywall breakage, dynamic flash lighting. |
| `gunfight --world` | Retained-world Outbreak control: saves, deaths and successor handling intact. |

Proposed performance gates at 1280×800 on quiet `desk`: **p95 frame ≤ 16.7 ms**, **p99 simulation tick ≤ 8 ms**, reporting worst-frame max and warm retry latency separately. Extend [`measure.rs`](../src/measure.rs) / [`frame-time.sh`](../scripts/frame-time.sh) coverage to measure `Play::for_days` campaign runs alongside `Play::new`.
