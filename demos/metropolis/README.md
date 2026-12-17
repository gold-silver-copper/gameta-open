# METROPOLIS

A demoscene demo: four of the world's great cities built from OpenStreetMap,
alive with simulated traffic, people and trains through one day — 12 July
2026 — to a hand-written house/techno score. Rust, wgpu, winit, and the
gameta audio stack. About 3:37.

```sh
cargo run --release -p metropolis
```

The first run downloads the map data (four Overpass queries, about 40 s each,
one at a time) and the two Earth pictures into the demos' shared data
directory (through the engine's asset service, so every
demo showing the same city or the Earth shares one download); later runs start
in a few seconds.

## What you see

| Act | Bars | Scene |
|---|---|---|
| I. Dawn | 0-7 | **METROPOLIS** as a city: the title in a dot-matrix font, every dot a chrome tower rising out of a mirror floor at sunrise |
| | 8-11 | The globe: the night side, Japan on the terminator at the real moment, a dive to Tokyo |
| | 12-19 | **Tokyo, Shinjuku at sunrise**: 04:15 to 05:12 JST, the Sun where it was (NOAA solar position), the first light on the towers, haze |
| | 20-27 | **The railways**: every mapped track at Shinjuku station with trains on it, then an x-ray of the tunnels beneath and the street-orientation rose of Tokyo |
| II. Day | 28-31 | The flight Tokyo to Paris on the great circle |
| | 32-39 | **Paris at midday**: from the Trocadero over the Seine (planar reflections) to the Eiffel Tower, a wrought-iron lattice generated over its mapped footprint and height |
| | 40-47 | **L'Etoile**: the twelve avenues, the traffic on the roundabout, Paris's rose, then every building coloured by its mapped height (the Haussmann uniformity) |
| | 48-55 | **Fifteen minutes**: a walking isochrone from the tower spreading along the real footpaths (Dijkstra at 5 km/h) |
| III. Dusk | 56-59 | The flight Paris to New York |
| | 60-67 | **Manhattanhenge**: on 42nd Street, the camera looks where the Sun really sets on 12 July — down the street, because the grid lines up |
| | 68-75 | **Midtown as the lights come on**: windows switch on one by one as the Sun goes, headlights, street lights |
| | 76-83 | **Mapped heights**, then the x-ray: the subway and rail tunnels under Midtown |
| IV. Night | 84-87 | The flight New York to Dubai, a whole tone higher |
| | 88-95 | **Dubai**: a spiral up the Burj Khalifa (828 m, from its building parts) at night |
| | 96-103 | **Four cities at once**, each at its own hour, then their four orientation roses and orientation order |
| | 104-111 | Credits, greetings scroller, the globe |

The numbers on screen are read from the data: building counts, the share with a
mapped height, km of streets and track, the number of traffic lights, mapped
trees, the cars and people simulated, the Sun's azimuth and elevation.

## Keys

- Space pause, Left/Right previous/next scene, E explore, F fullscreen, Esc or Q quit.
- Explore (after the end, or on E; the music loops the Dubai anthem): 1-4 city,
  drag to turn, wheel to zoom, W/A/S/D move, T / Shift-T one hour later/earlier
  (the Sun, shadows and lights follow), V data view (heights, walking time,
  x-ray), Space auto-orbit, R replay.

## Options

```
metropolis [--start SECONDS] [--scale 0.25..1] [--fullscreen] [--mute]
metropolis --shots DIR T1,T2,... [--size WxH]   (headless PNG frames)
metropolis --wav FILE                           (render the soundtrack)
```

The scene renders at a dynamic resolution that keeps about 60 fps; `--scale`
fixes it. `GAMETA_MUTE=1` also silences the sound card.

## How it works

- `osm.rs`: Overpass JSON to a city. Buildings and `building:part`s (Simple 3D
  Buildings: an outline with parts is drawn by its parts), multipolygon
  courtyards (ear clipping with hole bridging), heights from `height`,
  `building:levels`, `min_height`; colours from `building:colour` and
  `roof:colour`. A `man_made=tower` over 150 m (the Eiffel Tower) becomes a
  lattice tower over its footprint. Streets become ribbons and a directed graph
  (one-way streets, lanes, bridges and tunnels by `layer`); traffic lights where
  three or more streets meet; rail routes by following the straightest track.
  Water, parks and plazas are rasterized into a ground mask. Mapped trees
  (`natural=tree`) are drawn where they stand; `landuse=forest` is filled.
- `sim.rs`: cars on the street graph with the intelligent driver model, lanes,
  red lights, left-hand traffic in Tokyo, buses and (in New York) yellow cabs;
  people walking the sidewalks and footpaths; trains along the rail routes.
- `sun.rs`: the NOAA solar position, tested against Paris's noon, Tokyo's
  sunrise and Manhattanhenge.
- `gfx.rs` + `shaders/`: per view a 3072² shadow map fitted round the camera's
  focus, a half-size mirrored pass for water and wet streets, the HDR scene with
  4x MSAA (alpha to coverage for the iron lattice), bloom, lens flare, a
  hexagon wipe, dot-matrix text; an analytic sky with clouds and stars; the
  globe is the engine's Earth layer (Blue Marble by day, city lights by night),
  with the stars, the flight's route and the cities marked over it.
- `music.rs`: the score, note by note: Tokyo's marimba motif, Paris's French
  house on electric piano and brass, New York's organ stabs and acid, Dubai's
  anthem in the Hijaz mode with an oud; breaths before drops and a key change
  at bar 84.

## Data and licences

- Map data © OpenStreetMap contributors, under the Open Database Licence
  (ODbL 1.0), fetched from the Overpass API (overpass-api.de). The demo shows
  it rendered (a produced work); the attribution is in the outro.
- Earth by day: NASA Blue Marble ("Whole world - land and oceans"), public
  domain, via Wikimedia Commons.
- Earth by night: NASA/NOAA DMSP "Earth's City Lights", public domain, via
  Wikimedia Commons.
- Sun positions: computed (NOAA's published algorithm); street-orientation
  order phi after Geoff Boeing (2019).

What is not from the data, said plainly: buildings with no height or levels
mapped get a per-city default (shown hatched grey in the heights view); street
lights are placed every 30 m along the streets; traffic lights are guessed at
junctions of three or more streets; the cars, people and trains are simulated,
not real counts; window lights are random; the Eiffel Tower's lattice shape is
a generated profile over its mapped footprint and height.

## Checks

```sh
cargo clippy -p metropolis --release && cargo test -p metropolis --release
```
