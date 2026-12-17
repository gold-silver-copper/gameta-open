# fractal surf: hyper-surf rewritten: the gap list

fractal surf becomes a whole rewrite of hyper-surf ([the original Bevy game](https://github.com/gold-silver-copper/hyper-surf/tree/b9f4959d7f0c1cc03662b4a9be9109d0121fec37)) on gameta's
own engine (engine/window, engine/gpu). One line per player-facing
thing: **have** / **partly** / **missing** in fractal surf today, and where it lives in hyper-surf
(`hs:` = `hyper-surf/crates/`; `cg` = course_gen, `game` = game).

hyper-surf's premise wins where fractal surf disagrees: *no score, no route, no timer, no finish: you explore.*

## Fractal Planets · the default

**Enter** starts on the lower period-three bulb of a single **Mandelbrot**. Look up the wave: the big blue bay is its main cardioid, the round basin on the left is period two. Look down: the ground under you curls all the way up to that horizon. These are kilometres of terrain. A throw reaches about 275 metres.

Try `fractal-surf --seed 43` on the surf preset. Hold **W** for half a second, then hold **Space** too. A few things to try:

- **Dive into the neck.** Stay centred in the hollow. Look down as the opening comes into view: you can drop right through to the red **Sierpinski** tetrahedron below. The long edge runs for over seven kilometres. Watch its sides fold up into banks; cast left or right into a triangular window. Look back up at the blue planet after you clear the folds.
- **Carve round it instead.** Strafe up the rim, or throw up at the left bank before jumping. **Left click** casts, **right click** releases with speed intact. Look for the bright crests between the nested basins.
- **Take the other planet.** From the start turn about 45° right, towards the violet mouth, before running and hopping. The right crease leads to an open transfer over the void. Try seed **583** for the tilted **Menger** sponge, **584** for a power-eight **Mandelbulb**, **585** for the folded bells of a quaternion **Julia**. Their approaches span 2.54–4.33 km. The seed also moves the tides on the home planet and changes the depth of the tetrahedron.

**Keep going.** These three are just the launch. Look down past the end of the red spine: the next layer is already there. Keep your speed to cross to a neighbouring planet, or let yourself fall and aim for one below. New worlds keep coming in all directions. Gravity stays down; there's no invisible floor or automatic catch. **R** returns to the launch, **Fractals** opens the other visits.

### How the ground is made

`crates/world_gen/src/build/mega/planets.wgsl` bends the complex parameter plane into a wave. The low part is a running surface; the high part rises nearly vertically. The silhouette comes from iterating `z → z² + c` (32 iterations with an exterior derivative estimate and a narrow rim for meshing). The two largest basins use analytic interiors with ridges following the multiplier contours. The pierced isthmus, surf banks and transfer are physical cuts and extensions of this terrain, not a separate camera overlay. The tetrahedron folds around its long edge. The eastern transfer leads into a passage through one of three seeded neighbours.

**Follow the luminous seams.** The outer planets are close enough to grow into one another. A gyroid controls how far each join bulges out into space: where the edges almost touch you can find a smooth saddle to ride across. These are surfaces you can land on and grapple, not a colour fade. There are still open drops and not every pair connects.

The seed and integer address choose a planet's family, orientation, size and colour. The original Mandelbrot, Sierpinski, Menger, Mandelbulb, Julia and gyroid are joined by ten more forms:

- **Mandelbox**, **Apollonian**, **Vicsek** and **Octaflake** fold space into halls, nested bowls, branching crosses and triangular ridges.
- **Boxbulb** alternates a box-and-sphere fold with the Mandelbulb power map inside the same iteration. **Inversion Halo** cuts a torus out of an Apollonian packing. **Schwarz Diamond** carves one triply periodic sheet through another at three times its frequency.
- **Sea Foam** opens passages through recursively packed shells. **Ring Lotus** folds a ring into eight petals, then grows another rosette perpendicular to each one. **Recursive Vaults** cuts smaller arches through the piers of larger ones.

The 3.584 km grid splits by parity into two interleaved face-centred cubic lattices. A planet can extend beyond its own cube, but not beyond its inset rhombic dodecahedron in its own lattice. That means only two outer fields can contribute at any point. The launch stays open, and the generator needs no growing list of planets.

The same field builds the near collision and hook triangles and is raymarched for the distant terrain. The survey map rolls from `BiomeKit::SURVEY`; a whole planetary system isn't a patch to cut up and scatter there. To measure its own launch use `fractal-surf --measure-worlds --world Planets 43`.

## Explore the Mixed Atlas

Choose **Fractals → Mixed Atlas**, then press **Enter**. Try `fractal-surf --seed 43`. Aim just above the horizon at the underside of the hanging triangles, cast with **left click**, run and jump. Let go with **right click** before the arch to skim under the reef into the pearls. Or aim high at the triangle on the right and hold on for the swing over the roof. Nothing makes you go through the middle.

Look for turquoise **gyroids** you can ride on either side, gold **quaternion Julia** reefs, violet **Apollonian** pearl banks, red **Sierpinski** combs and blue **Mandelbox** towers. The name that appears briefly tells you whose waters you're in. Their centres are 224 m apart; a good throw reaches about 275 m. Below them, one swell covers the other’s openings. Miss the high bank? Look for a bright-edged wing hanging over the next trough. Carve down its face, or swing back up while you can still see the underside. The tips leave room to dive deeper.

### Landfalls

The islands also form larger provinces. Start in the **Lagoon** facing north. Stay on the first hook a little longer on seed 43: as you swing up, release to clear the pearls. The giant brass gear behind them is real. Land on the dial and dive between its teeth.

Each province has all four others as neighbours. Ride across without a menu, or use **Landfalls** on the atlas title or pause screen to start on another shore of this same world. The bearings are from the Lagoon. Press Enter to play; **R** returns to the shore you picked.

- **Sunwheel · north.** Ride an orbit along the banked dial or take a high swing off a spoke. Look east for blue ice pierced by windows.
- **Hanging Grove · east.** Follow either rising root around the trunk, or grapple the pale branch above the opening and pass between them.
- **Rime · west.** Take the snow lip into a curling barrel. Cast for the leaning white shard or slip out through a skylight.
- **Violet Loom · south.** A three-dimensional Hilbert curve bends the rails into a braid. Drop off the spine onto a tilted thread and jump across its next elbow.

## Explore The Chasm

Choose **Fractals → The Chasm** on the title or pause menu, then press Enter. The linked suns, hanging rose vaults and luminous caves are different heights of one world. Aim into the rings for a swing, take the cyan spiral across the gap, or ride a curling stair down into the vaults.

**Turn left for the Tetracosm.** Look for the violet barrel with a mint rim. Aim at the notch in the upper rim, cast as you run, and hop. Release W in the air. Keep Space held and let go of the line just before you enter. Look down the barrel: with enough speed you can ride from one bank across the ceiling to the other. Each opening is a quarter turn around from the last. Take one back out into the open air or swing farther along the bore.

## Single visits

**Fractals** on the title or pause menu lets you choose a mixed world, choose one family, roll a random single or visit the practice ramps. Press Enter to play the selected world. The seed controls the visit.

- **Gyroid**: take the saddle through a green window, or roll over the outside onto the next sheet.
- **Julia Reef**: dive between the lobes of a four-dimensional coral cut in three dimensions.
- **Apollonian**: carve round the large pearls. Smaller generations fill the gaps and give you a way back up.
- **Sierpinski**: nested tetrahedra, from immense spans to the little faces on their edges.
- **Mandelbulb**: a three-dimensional escape-time fractal. Look below the rosette for an eight-lobed blue rim. Carve along the inside or hook across to the opposite petals. Missed the rim? Look down and across the gap: a smaller, offset generation of bulbs cups the openings. Catch a flared petal or throw back up to the rim to swing beneath it.
- **Menger Slices**: recursive openings through a sponge of stone.
- **Kaleidoscope**: reflected folds with icosahedral symmetry.
- **Kleinian**: alternating box folds and conformal sphere inversions carving curved vaults and arches at every scale.

Nearby surfaces are meshed from the field. You walk, surf and hook on those triangles. Beyond them the renderer raymarches the same distance field, then a fractal sky fills the gaps. This is distance estimation along view rays, not path tracing.

**What changed since Hyper Surf?** The movement presets, throw and release, zoom, procedural sky and seamless exploration survive. The regional survey map is developer-only (`--measure-worlds` without `--world`); the playable atlas combines five island families with four new regional formations under one sky. Clockwork gears, Branching trees, Frozen Wave arcs, vaults, crystals and Hilbert rails are adapted from the original field library, not loaded as separate worlds. Mandelbox is atlas-only in normal play. There are no saved places, continue button, marks, location codes or speed effects. Only preferences persist.

Start with **W** for a short run-up, then hold **Space** to bunnyhop on the surf preset. In the air release W and strafe into a bank with **A/D**, steering with the mouse. Left click to grapple, right click to let go. **R** returns to the same starting point without regenerating the world. Keys are rebindable. No speed blur, streaks, speed-dependent colour separation, vignette changes or FOV kick; **Shift** still zooms deliberately.

The rush of air brightens as you pick up speed. A passing bank brings a sharper rush to the nearer ear; the line sounds under load and softens as you let go. **Settings** keeps the volume and mute separately. `GAMETA_MUTE=1` disables sound output and `--script` stays silent.

## Practice ramps

For uninterrupted banks, choose **Fractals → Practice ramps**. These three worlds keep their launch decks and open horizons.

- **Silk**: two rolling channels under a pair of raked bows. Cross the low spine to change sides through the bend.
- **Volute**: ride the tall outer wall or hop the low inside rail to a shorter orbit around the suspended lighthouse. Look up for the counter-banked high line.
- **Pleat**: a rising fold splits the valley below a hanging chevron. Transfer between its faces where the ridges meet.

Try looking up from each deck and casting the hook before you jump. The overhead holds offer a high start without a run-up. Hold **Shift** to check the arc: a small white ring means the claw can bite, a wide amber ring means it falls short. On long throws a second amber dot shows how far below your aim the claw will land.

Below the main banks are rolling return lanes and overhead transfers. The same distance fields build the visible mesh and the collision surface. No course timer or score.

```sh
fractal-surf --measure-worlds --reach 96 --rides 4 --world Silk --world Volute --world Pleat 7
```

## Movement (Counter-Strike: Source, exact)

| Thing | fractal surf | hyper-surf |
|---|---|---|
| Source units inside (1 u = 0.0254 m, as hyper-surf; brief's 0.01905 is the 0.75-inch player-scale reading, not used) | have | hs:bevy_ahoy/src/kcc.rs `HU_TO_M` |
| Ground move: friction (`sv_friction` 4, `sv_stopspeed` 75), `Accelerate` (`sv_accelerate` 5), run speed 250 (knife), `sv_maxspeed` 320 | have | kcc.rs `friction`, `walk_move` |
| Air move: `AirAccelerate` with the 30 u/s wish cap, `sv_airaccelerate` 150 default | have | kcc.rs `accelerate_air` |
| Gravity 800 in two halves (`StartGravity` / `FinishGravity`, twice on the jump tick) | have | kcc.rs `full_walk_move` |
| Jump impulse sqrt(2·800·57) = 301.99, apex 54.75 u at 66.67 Hz | have | kcc.rs `check_jump_button` |
| `CategorizePosition`: 2 u probe, quadrant probes, 0.7 standable, 140 u/s rule, `surfaceFriction` 0.25 while rising | have | kcc.rs `categorize_position` |
| `sv_optimizedmovement`: no categorise at tick start, unground above 250 u/s | have | kcc.rs `run_kcc` |
| `TryPlayerMove`: 4 bumps, 5 planes, first airborne plane, crease, stop-dead, `allsolid` | have | kcc.rs `try_player_move` |
| `StepMove` 18 u, `StayOnGround` | have | kcc.rs `step_move`, `stay_on_ground` |
| `CheckVelocity` per axis 3500 | have | kcc.rs `check_velocity` |
| Duck: hull 62 → 45, eyes 64 / 47, 0.4 s down / 0.2 s up on ground, instant in air with the half-delta lift (crouch-jump 65 u), speed ×0.34, `CanUnduck`, `FixPlayerCrouchStuck` | have | kcc.rs `duck`, `finish_duck` |
| Stamina (CS:S jump fatigue: 100 / 25 / 19, the 1/70 s brake) on the Stock preset | have | kcc.rs `check_jump_button`, `walk_move` |
| Bunnyhop cap 1.1× (`sv_enablebunnyhopping` 0) and auto-bunnyhop (held jump) | have | kcc.rs `check_jump_button` |
| Fixed tick 66.67 or 100, view interpolated between ticks, frame-rate independent | have | cg/src/movement.rs `STOCK_TICKRATE` |
| Exact hull trace: box swept against planes, stops 1/32 u short (`CM_ClipBoxToBrush`), triangles with bevels | have (the drawn chunks' own triangles, `collide.rs`; the plane a sweep meets is the one it truly crosses last, and a hull a hair behind a facet's face is held by the face, so a ride along meshed terrain is not stopped by its facets' edges) | hs:bevy_ahoy/src/brush_trace.rs |
| Not CS:S: Momentum's slope fix, hyper-surf's air step (Quake III) | have, behind SURF EVERYTHING on the movement screen (the default, kept between runs; each re-derived and tested); CSS PURIST is CS:S and nothing else. Momentum's ramp fix was built and removed: once the triangle sweep was right, forcing it off changed no ride | kcc.rs `try_player_move`, `air_step` |
| Presets by clicking: CS:S Surf (default), Surf aa 100, Stock, Bhop, KZ, Beginner | have (the movement screen) | hs:game/src/gameplay/surf_settings.rs |
| Movement screen: 10 sliders + 3 switches + tick pick, saved presets (12), "weaker than tuned" note | partly (six presets, gravity / air accelerate / accelerate / friction by - and +, tick, held-jump hops, SURF EVERYTHING / CSS PURIST; no saved presets) | cg/src/movement.rs, game/src/ui/menus.rs |
| Tests holding CS:S's numbers: apex 54.75, 18 u step, 45°/46° slope, crouch-jump, bhop gain, stop from 250, surf on 0.7 | have | kcc.rs tests, game/src/gameplay/ride.rs |

## The hook and zoom

| Thing | fractal surf | hyper-surf |
|---|---|---|
| Throw from the eye, 110 m/s, falls 7 m/s², 2.5 s (~275 m), not inheriting the player's speed | have | game/src/gameplay/weapons.rs |
| Bite swept through the drawn triangles (what is drawn bites) | have | cg/src/explore/service.wgsl `trace` |
| Rope: pull 70 m/s² to 40 m/s, eases to rest at 3 m, only shortens, sideways untouched, let go keeps speed | have | weapons.rs `rope_tick` |
| Throw replaces, Let Go (right click / RB) | have | weapons.rs |
| Claw (three talons each carrying three), braided rope (verlet, 40 points), bite flash and sparks | unfolding talons, braided rope, bite sparks and a return pulse; one damped bow mode instead of a chain of masses | game/src/rendering/hook.rs, hook.wgsl |
| Zoom 3.5× held, 0.2 s, mouse slowed by the magnification | have | game/src/rendering/camera_feel.rs |
| Zoom ring: bite / pending / falls short (9 / 13 / 17 px) | have | game/src/gameplay/hud.rs |

## The world (survey map and development tools)

`fractal-surf --measure-worlds --world Gyroid --grow 2 --reach 96 --rides 12 311` measures a wider island layout. For **Atlas**, **Gyroid**, **Julia** and **Apollonian**, `--grow` varies island spacing and the wave period, not individual body radii or wall thickness. Fixed-size islands cannot be packed closer than the authored pitch: requests containing these kits (including `--world all`) reject non-finite factors and factors below 1 before running any measurements. This override is for surveys only; wider gaps may be out of hook range. Other kits retain their own layout rules.

| Thing | fractal surf | hyper-surf |
|---|---|---|
| One infinite world, a pure function of seed and place | have (own field) | cg/src/explore/world.wgsl |
| Regions: Voronoi columns 2.2 km, layers 2.2 km staggered, up to 6 near a point | have in the survey map (`explore/map.rs`); the secondary Mixed Atlas uses a 224 m island grid | cg/src/explore/map.rs |
| 85 world kits (74 fractal and made worlds + 11 canyon kits), equal odds | have in the survey map, plus Silk, Volute, Pleat, Mixed Atlas and The Chasm | cg/src/worlds.rs, build/mega/*.w |
| A visit rolls: sub-style, scale, density, field parameters, tint, time of day (7), openness, sky | partly (time of day, materials) | cg/src/build/dials.rs, tint.rs |
| Frontier blend: 480 m band, 3D waver ±110 m, fade, round, melt 20 m | have in the survey map; the island fields meet by overlapping banks instead | world.wgsl `regions_at` |
| Megastructure: hollows at four scales (caverns, halls, chambers, windows), roof 3 km | partly (galleries, roof) | cg/src/explore/structure.rs |
| Everything reachable is solid; nothing pops | partly | game/src/gameplay/explore.rs |
| Halls and safe spawns: spiral search, level floor, headroom, room to stand, scored by hold/ride/view | partly (fractal surf's own spots) | cg/src/explore/mod.rs `spawn_near` |
| Region names "Mandelbulb by night", changing after 1.5 s in a region | partly (planet families in the endless field, coast and island names in the atlas; material + time in single visits) | cg/src/explore/map.rs `Region::name`, game/src/gameplay/places.rs |
| Floating origin, f64 generation, portable rolls | partly (f32 positions) | game/src/gameplay/origin.rs |
| Surf faces 46–65° with faint level lines every 4 m | have (`chunks.wgsl`) | world_surface_material.wgsl |

## Rendering and look

| Thing | fractal surf | hyper-surf |
|---|---|---|
| Near world drawn exactly | have (chunks meshed by the vendored mesher, drawn as triangles; the body and the hook meet exactly those triangles) | game/src/gameplay/explore.rs |
| Far pass to 4–20 km fog, texel reprojection | have, its own way (a complete lower-resolution march with temporal reconstruction) | game/src/rendering/far.rs |
| Fog = the sky's horizon colour, squared-exponential, deep haze | partly | far_air.wgsl |
| Sky: six fractal families painted into a cube map an eighth of a face a frame | a static fractal panorama painted in full whenever its parameters change | game/src/rendering/sky.rs, sky.wgsl |
| Sun + fill + ambient, time of day, easing at 0.9/s toward the region 1.2 s ahead | partly (reflected light changes gradually inland without replacing the sky) | game/src/rendering/lighting.rs |
| Material families (15) and per-family surface detail | partly (rock, built and organic detail; the rest plain) | world_surface_material.wgsl, materials.rs |
| Creatures: motes, schools, drifters on the GPU | partly: motes (`life.rs`: the same swarm in a place every time, homes in open air by the walls, drifting on a flow, off the walls, aside from the player; simulated on a thread against the field the chunks are meshed from, drawn as lights); schools and drifters missing | game/src/rendering/creatures.rs |
| Speed FOV kick (+5.5°) and chromatic rush; Reduce Motion | removed by design | camera_feel.rs |
| ACES tonemap, bloom, grade per region | partly | game/src/rendering/lighting.rs |

## Explore structure and menus (all by clicking)

Two owner decisions change this part. **No saves:** fractal surf has no Continue, Places, marks, codes
or saved spots; every start is a fresh procedurally generated world, and only preferences persist
(sensitivity, bindings, the preset chosen). **Not hyper-surf's screens:** its functions, in a
minimalist demoscene manner: the world live behind the menu, type as the graphic, a few words a screen,
no panels or widget chrome, a near-empty HUD.

| Thing | fractal surf | hyper-surf |
|---|---|---|
| Start: one word into a fresh world (hyper-surf's Explore) | have (EXPLORE FRACTAL PLANETS; FRACTALS → RANDOM FRACTAL for a single) | game/src/ui/menus.rs |
| New World from the pause | have (FRACTALS) | game/src/gameplay/scene.rs |
| Continue, Places, marks, codes | dropped (owner: no saves) | game/src/gameplay/places.rs, progression/places.rs |
| Movement: presets by clicking, the convars as sliders | have (four convars by - and +) | cg/src/movement.rs, game/src/ui/menus.rs |
| Settings: sensitivity, FOV (82 vertical), units, fullscreen, vsync, reduce motion, volume | partly (aim, view, picture, volume and mute) | game/src/ui/settings.rs |
| Rebinding by clicking an action and pressing a key or button; Escape always pauses | have (the keys screen) | game/src/progression/bindings.rs |
| Gamepad: fixed mapping, sticks, menus by d-pad | partly (plays; the menus want the pointer; not tried with a real pad) | bindings.rs, game/src/ui/navigation.rs |
| How to play (your own bindings, the technique lines), a first-visit tip | partly (the how screen, your own keys; no first-visit tip) | game/src/ui/screens.rs |
| Credits (a scroller, in the demo tradition) | have (a line running along the menus' foot) | menus.rs |
| HUD: near nothing (speed; the region's name as it changes; the zoom ring) | have (brief planet and territory names in mixed visits) | game/src/gameplay/hud.rs |
| Preferences saved (settings, bindings, preset); nothing else | have | game/src/progression/persistence.rs |

## What fractal surf has that hyper-surf doesn't

| Thing | Fits "you explore"? | Kept? |
|---|---|---|
| Tally (take-offs, landings, misses, strafes) | only as the bot's measurements; never shown as a score | kept for the bot, off the HUD |
| R = back to the last level spot | hyper-surf has no such key | returns to the launch deck in play; old field replays keep the last level spot |
| `--bot`, `--tour`, `--bench`, `--play-check`, replays | dev harnesses | kept, follow the new movement |

## CS:S movement: each rule, its value, where, its test

All in `src/body.rs` (tests in its `tests` module; `mesh.rs` for the world's triangles). Values were
checked against Valve's published `gamemovement.cpp` and CS:S's own movement code as publicly
described; the code is our own. y is up where Source has z.

| Rule / convar | Value | Code | Test |
|---|---|---|---|
| Tick | 66.67 (15 ms, CS:S) or 100 (surf and bhop servers) | `Tickrate`, `game::tick_samples` | every test runs on a preset's tick |
| Order of a tick | CheckParameters, ReduceTimers, unground above 250 u/s up, Duck, StartGravity, jump, Friction, CheckVelocity, WalkMove or AirMove, CategorizePosition, CheckVelocity, FinishGravity | `Body::step`, `full_walk_move` | `a_standing_jump_peaks_at_54_75_units_at_66_tick` (the order makes the number) |
| `sv_gravity` | 800, half before the move and half after | `start_gravity`, `finish_gravity` | same |
| Jump impulse | sqrt(2·800·57) = 301.993; standing it adds, ducking it replaces | `check_jump_button` | apex 54.75 u at 66 tick, 55.5 at 100; `a_crouch_jump_clears_63_and_a_duck_first_jump_65` |
| One jump a press | last tick's buttons | `old_jump` | `stock_caps_the_hop_and_tires_the_second_jump` |
| `sv_enablebunnyhopping` 0 | jump speed cut to 1.1 × 260 = 286 u/s | `check_jump_button` | same |
| Stamina | 100 max, 25 a jump, 19 a second back; scales the jump, brakes the ground per 1/70 s; landing costs none | `check_jump_button`, `walk_move`, `reduce_timers` | same (second hop lower) |
| `sv_friction`, `sv_stopspeed` | 4; 100 stock, 75 surf | `friction` | `let_go_at_250_stops_in_about_half_a_second` |
| `sv_accelerate` | 10 stock, 5 surf | `accelerate` | `the_ground_speed_is_the_run_speed_and_ducked_a_third` |
| Run speed, `sv_maxspeed` | 250 (knife), 320 | `Convars::max_speed` | same |
| `sv_airaccelerate`, air cap | 10 stock, 150 surf, 1000 bhop; 30 u/s on the target only | `air_accelerate` | `the_best_air_strafe_tick_adds_the_cap_squared`, `a_perfect_hop_from_300_gains_96_at_100_tick_and_67_at_66` |
| `surfaceFriction` 0.25 | rising under 140 u/s with nothing below: next tick's air acceleration quartered | `categorize_position` | best strafe tick at stock: 474.6 instead of 900 |
| `sv_maxvelocity` | 3500 per axis | `check_velocity` | — |
| Standable | normal up ≥ 0.7 (45.573°) | `STANDABLE`, `categorize_position` | `a_face_at_45_5_degrees_is_ground_and_at_45_6_a_surf` |
| Ground probe | 2 u down, then the four quarter hulls; never above 140 u/s up | `categorize_position`, `touch_ground_in_quadrants` | slope and step tests |
| `TryPlayerMove` | 4 bumps, 5 planes, first airborne plane clipped once, crease, stop dead, `allsolid` | `try_player_move` | surf tests, `a_held_jump_keeps_every_unit_of_speed` |
| `ClipVelocity` | overbounce 1 (`sv_bounce` 0), one re-projection | `clip_velocity` | `a_surf_face_speeds_you_down_it_at_g_sin_alpha` |
| `sv_stepsize` | 18 | `step_move`, `stay_on_ground` | `an_18_unit_step_is_walked_and_a_19_is_not` |
| Hull, eyes | 32×32×62, 45 ducked; 64 / 47 | `HULL_*`, `EYE` | crouch-jump test |
| Duck | 0.4 s down, 0.2 s up on the ground; at once in the air, origin ±8.5 u; keys ×0.34 holding duck, air too | `duck`, `finish_duck`, `finish_unduck` | crouch-jump and ducked-speed tests |
| Trace | box against planes, stops 1/32 u short | `clip_box_to_brush`, `Brush::triangle` | `a_triangle_stops_the_hull_one_32nd_short`, `mesh::tests::*` |

**Quirks kept** (they come out of the algorithm and players use them): the 54.75 u jump (not the
formula's 57), crouch-jump heights, rampslide (no ground above 140 u/s up), the quartered air
acceleration at a jump's top, speed past the run speed by turning on the ground, per-axis max velocity,
no jump while unducking, the eye above the hull's top.

**Left out:** the ramp bug (a slide that rounds toward its face stopping dead). Source compares a sweep
along a face exactly; here it passes with rounding as slack, and a sweep that only grazes toward a face
it is clear of passes too, because the world's faces are many small triangles that rounding tilts a
hair apart. Also left out: water, ladders, moving ground, the walk key, weapon speeds, damage slowdown,
and the 12 u view drop under a ceiling.

**Not CS:S, so only under SURF EVERYTHING:** hyper-surf's air step (Quake III's: a toe under a ledge
steps onto it) and Momentum's slope fix. CSS PURIST has neither: a ledge side met in the air takes your
speed, as in CS:S.

**Added:** auto-bunnyhop as a convar (a held jump hops), which CS:S servers did with a plugin; the surf
preset runs at 100 tick as hyper-surf's does (Momentum's surf uses 66.67).
