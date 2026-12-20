# GALDR

A demoscene demo of Old Norse and Icelandic staves, **path traced on the GPU**: Vegvísir in obsidian
and gold over a fjord, Ægishjálmur on nested rings of gold, copper and steel, sunlight split into
the Bifrost by flint prisms across carved runes, a mead hall lit by its hearth alone, and a ring of
runestones under Ragnarök's eclipse. One shared engine (`engine/stage`), a ritual score on gameta's
instruments. 3:20.

*Galdr* is Old Norse for a spell sung aloud.

```sh
cargo run --release -p demos -- galdr    # from the repository root, in the launcher
cargo run --release -p galdr             # on its own
cargo run --release -p galdr -- --shots shots 30,70,110,150,179 --size 1280x800   # headless frames
cargo run --release -p galdr -- --wav galdr.wav                                   # the soundtrack
cargo test -p galdr -- --ignored         # the GPU smoke test (every scene, no GPU error, not black)
```

Keys: Space pause, Left/Right scene, E explore, F fullscreen, Esc/Q quit. Explore: drag to orbit,
wheel to zoom, 1-5 scenes, S the focal stave (Vegvísir / Ægishjálmur / Valknut / Futhark ring), D
spectral dispersion on/off, B one bounce or four, Space set time running (held still, the picture
converges), R replay.

## Scenes

| | Scene | Bars | What it shows |
|---|---|---|---|
| I | Vegvísir, the wayfinder | 0-12 | a carved obsidian disc floating over fjord water; the stave's channels ignite in molten gold and light the bevels, the gold lip and the water |
| II | Ægishjálmur, the helm of awe | 12-24 | the eightfold helm on a forged disc inside gimballed rings of burnished gold, hammered copper and forged steel, the Elder Futhark glowing round the steel |
| III | Bifrost prism | 24-36 | sunlight through slits in a basalt wall into three flint prisms; the spectrum fans across a stele carved with Tiwaz, Ansuz, Raido and Dagaz |
| IV | Skaldic hall | 36-48 | a timber longhouse lit only by its hearth: oak pillars, rafters, iron-bossed shields, sparks |
| V | Ragnarök eclipse | 48-60 | totality over a basalt promontory, a ring of standing stones whose runes ignite, embers; the outro quotes Hávamál 138-139 |

## The path tracer

A compute shader (`src/shaders/trace.wgsl`, with `common.wgsl` and `scenes.wgsl`) traces paths through
each scene's signed distance field:

- **Four bounces** a path (one in explore with B), Russian roulette after two; glass and mirror water
  are passed through without spending a bounce.
- **Cosine-weighted diffuse and GGX specular**, the specular lobe sampled by visible normals (Heitz
  2018), the lobes mixed by a one-sample estimator; metals (gold, copper, steel, iron) and
  dielectrics (obsidian, basalt, oak, paint).
- **Next-event estimation with multiple importance sampling** (power heuristic) for the sun, moon or
  key light (a cone) and for the hearth's ember bed (a sphere, sampled by its subtended cone).
- **Dispersive glass**: Cauchy's law n(λ) = 1.6 + 0.0165/λ² (λ in µm) for a dense flint, three
  wavelength bands carried by the RGB channels (R 590-700 nm, n 1.634-1.647; G 490-590, n 1.647-1.669;
  B 400-490, n 1.669-1.703). A path that meets glass picks one channel (weighted by three) and one
  wavelength in its band, so the bands meet in a continuous spectrum. D turns it off (one IOR).
- **The caustics through the prisms** are a deterministic next event: through flat faces a parallel
  beam stays parallel, so for each shading point, prism, wavelength and pair of faces the shader
  traces back from the point through the exit face and the entry face to the sun, checks both hits
  lie on the faces and both legs are clear, and adds the sun with both Fresnel transmissions and the
  beam's compression. Paths that reach the sun through glass after a diffuse bounce are not counted
  again. The spectrum on the stele is therefore exact and noise-free up to the sun's disc.
- **Emissive surfaces** (the molten channels, the runes, embers, glowing charcoal) light the scene by
  the bounces; the fire itself is emission along each path segment through its volume.
- **Fresnel water** with animated ripple normals for the fjord and the sea.
- **Stratified jitter** (an R2 sequence over frames, turned per pixel) and PCG random numbers.
- **Temporal accumulation**: colour and sample count, and depth, in ping-pong rgba32f/r32f textures;
  each pixel finds its surface in the last frame through the last camera and keeps that history when
  the depth agrees. A moving picture holds about ten samples; a still one (explore with time held,
  and every `--shots` frame, which the engine renders twelve times) gathers 8 paths a pixel a frame
  without limit. While a pixel has few samples a depth-aware 5x5 blur quiets it, fading as samples
  gather. A **firefly clamp** limits indirect light.

The staves (`src/staves.rs`) are strokes (lines, arcs, circles) flattened to segments, uploaded once
and baked on the GPU into a 1024² distance field per layer (`bake.wgsl`): Vegvísir (eight staves,
each with its own terminal figure, after the Huld manuscript of 1860; the proportions are ours),
Ægishjálmur (one trident arm turned eight times), the Valknut, the 24 runes of the Elder Futhark
round an invocation ring, and in a grid. The tracer carves channels and raises gold lips from them.

## The score

72 BPM in four, 60 bars, D Dorian (Aeolian for Ragnarök). Subbass drone, horn calls in fifths,
cello ostinato and drones, viola and fiddle tunes, choir and dark choir, tapan, bodhran (thud, tap,
rim), timpani, temple bell, vibes. The pictures read the score's envelopes and the spectrum's bands:
the runes glow on the bells and highs, the hearth flares on the drums and lows, the corona breathes
with the choir. Totality falls on bar 52 with the timpani roll's end.
