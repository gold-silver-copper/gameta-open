# demos

Demoscene demos on real data, in Rust (wgpu + winit), on one shared engine, with scores played on
gameta's instruments. One binary plays them all from a menu, in one window.

| Demo | Folder | What it is |
|---|---|---|
| SKYWATCH | `../apps/skywatch/` | live aircraft, weather, airspace and the sky over San Diego and the world: an app, not a timed demo |
| MERIDIAN | `mapdemo/` | every map projection and overlay on the real Earth |
| ABYSS | `abyss/` | from the ocean surface to Challenger Deep |
| EPHEMERIS | `ephemeris/` | the night sky, computed, out to the black hole at the galaxy's centre |
| METROPOLIS | `metropolis/` | four cities from OpenStreetMap, alive for a day |
| DEEP TIME | `deeptime/` | 250 million years of the planet, and the sea rising tomorrow |
| INSIDE | `inside/` | down through the crust, mantle and core on seismic models, and out along the magnetic field |
| LIVE | `live/` | the planet right now from live feeds (flights, quakes, fires, the ISS), and it stays live |
| WATERSHED | `watershed/` | every river on Earth draining to the sea, from one raindrop to all of them |
| VOYAGERS | `voyagers/` | Polynesian canoes, Magellan, ships' logbooks, Apollo 11 and the Voyager probes |
| SIGNAL | `signal/` | the submarine cables, the internet's day, Starlink, and one packet London to Sydney |
| WEATHER | `weather/` | one real week of the atmosphere, inside Hurricane Ian's eye, a storm over Manhattan |
| JOURNEY | `src/journey.rs` | one camera from the Moon to under New York harbour, through all of them |
| PYSANKA | `pysanka/` | wax-resist Carpathian pysanka egg ornamentation, dye baths, and 40-wedge sorokoklyn |
| RUSHNYK | `rushnyk/` | macro homespun linen cross-stitch, wallpaper symmetries, Tree of Life, and kylym loom |
| TSERKVA | `tserkva/` | nail-less Carpathian wooden churches, sun-crosses, gilded iconostasis, and bell tower |
| FUTHARK | `futhark/` | 3-bounce Monte Carlo path-traced Old Norse Elder Futhark runestones, forge, ice & aurora |
| GALDR | `galdr/` | 4-bounce Monte Carlo path-traced Vegvísir, Ægishjálmur, Bifrost dispersion, and eclipse |

```sh
cargo run --release -p demos                 # the menu
cargo run --release -p demos -- deeptime     # one screen directly (skywatch, meridian, abyss, ephemeris, metropolis, deeptime, inside, live,
                                             # watershed, voyagers, signal, weather, journey)
cargo run --release -p abyss                 # a demo on its own
```

Menu: arrows or 1-9 choose, Enter or click play, A play all, F fullscreen, Esc quit.
In a demo: Esc back to the menu, Q quit, E explore mode.

## Layout
- `../engine/stage/`: the shared engine: one-window shell, world camera and spaces, layers (stars, globe,
  terrain), assets with tile pyramids, compositor, WESL shader modules, clock and tempo map, music
  player and sections, HUD and text, smoke test; and `engine::geo`, geographic scenes whose layers
  all draw through one projection that morphs between the globe and the maps (`cargo run --release
  -p demos -- atlas` shows every layer on a test screen; not in the menu).
- `src/`: the launcher (menu, JOURNEY).
- One crate per demo, each a workspace member.
- `../audio/`: the audio crates the scores play on.

## Requirements
- Nothing outside this repository. The audio crates in `../audio/` (`dsp`, `play`, `song`,
  `instruments`, `score`) live in this workspace.
- Data is downloaded on first run into each crate's `data/` (and `data/` here for shared datasets);
  it is not in git. The shared data directory is `DEMOS_DATA` if set, else `data/` here if it
  exists, else the platform's data directory (`~/.local/share/demos` and the like). Sources and licences are in each demo's README and its outro.
- LIVE uses OpenSky anonymously (about one aircraft refresh every 15 minutes); set
  `OPENSKY_CLIENT_ID` and `OPENSKY_CLIENT_SECRET` from a free OpenSky account for about every 90 s.
