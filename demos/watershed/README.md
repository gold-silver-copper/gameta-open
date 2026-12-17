# WATERSHED

A demoscene demo about where every raindrop goes. Every river on Earth drawn as light, a glowing tree that drains to the sea. Rain runs down Nevado Mismi into the farthest source of the Amazon. One drop travels 5,899 km to the Atlantic. The Nile, the Mississippi and the Ganges are each followed from source to sea. The great basins light up one by one, then every river on Earth at once, then the rivers that never reach the sea. About 3:50, in four acts, to an original score on gameta's instruments.

What is real is data. What is modelled says so on screen.

## Run

```sh
cargo run --release -p demos -- watershed
```

It is also a card in the demos menu (`cargo run --release -p demos`), or standalone (`cargo run --release -p watershed`).

The first run downloads HydroRIVERS (eight continental zips, about 550 MB) into `watershed/data/`. It reads them once, in about 10 s, into a 75 MB cache there (`rivers_v1.bin`). The Terrarium and Sentinel-2 tiles go to the shared `data/`. After that it starts in about a second.

Options: `--start SECONDS`, `--scale 0.25..1`, `--fullscreen`, `--mute`, `--shots DIR T1,T2,... [--size WxH]` (headless PNG frames), `--wav FILE` (the soundtrack).

## Keys

Space pauses. Left and right go to the previous or next scene. E explores, F toggles fullscreen, Esc or Q quits.

After the end comes the explore mode, on a looping stretch of the score:
- drag to turn the globe, wheel to zoom;
- `1`-`4` send a drop down the Amazon, the Nile, the Mississippi or the Ganges;
- `b` lights the next great basin, `i` the inland rivers, `h` toggles the basin colours;
- `r` replays.

## The four acts

1. **The drop.** Rain falls on the real terrain round Nevado Mismi in Peru. 2,600 simulated drops run downhill and gather in the valleys where HydroRIVERS maps the first streams. Then one drop follows the Carhuasanta, the Apurímac, the Ucayali and the Amazon to the Atlantic. The camera rides with it while the Amazon's basin lights up behind.
2. **The great rivers.** The same journey down the Nile (from the Rukarara in Rwanda), the Missouri-Mississippi (from Brower's Spring) and the Ganges (from Gaumukh to the delta it shares with the Brahmaputra). The HUD gives the distance, the river's discharge where the drop is, and the basin's area and discharge at the mouth.
3. **Every river.** Sixteen great basins light up one by one, each its own tree with a single mouth. Then the key changes and every river on Earth appears, lit from its sources down to the sea: 8,340,795 reaches and 34 million km of river.
4. **Never the sea.** The Caspian, the Great Basin, and Kati Thanda-Lake Eyre. Then every river that ends inland (22 % of the land), in amber.

## Data and licences

| What | Source | Licence |
|---|---|---|
| Rivers: every reach with its topology, distances, upstream area, Strahler order, endorheic flag and discharge | HydroRIVERS v1.0, B. Lehner and G. Grill (2013), *Hydrological Processes* 27(15): 2171-2186, doi:10.1002/hyp.9740, hydrosheds.org | HydroSHEDS licence: free for non-commercial and commercial use, with attribution |
| Elevation and bathymetry | Mapzen Terrarium tiles (AWS Open Data) | open data, credit Mapzen and its sources |
| Imagery at Mismi | EOX Sentinel-2 cloudless (contains modified Copernicus Sentinel data) | CC BY-NC-SA 4.0 |
| The globe's colour wash | NASA Blue Marble | public domain |

### Models and other labels
- **Discharge** is HydroRIVERS' long-term average from the WaterGAP model, not gauge data. GRDC gauge data needs a request and has redistribution terms, so it is not used. Every discharge on screen carries the label "modelled".
- **The rain on Mismi** is a simulation. Drops land at random and follow the slope of the Terrarium heights with some momentum. Nothing tells them where the streams are.
- **Basins** are HydroRIVERS' own: every reach that shares an outlet (`MAIN_RIV`). Their areas are the outlet's upstream area. HydroBASINS polygons are not drawn.
- **The Caspian.** HydroRIVERS routes the Volga into the Caspian as if it were a sea, so its reaches are not flagged endorheic. The scene says so.
- **Two lake levels**, the Caspian at -28 m and Kati Thanda at -15 m, are the usual cited figures, not computed.
- The world map keeps the reaches that drain at least 400 km² (1.84 million segments), simplified to about 600 m. Mismi's map keeps every reach.

## Code

The demo runs on the shared engine in `engine/stage` (window, renderer, HUD, music, assets).
- `src/data.rs`: the HydroRIVERS shapefiles read straight out of their zips (dBase and shapefile parsing), filtered and cached; the drops' ways to the sea; the basins; elevation and the Mismi close-up.
- `src/sim.rs`: the rain.
- `src/gfx.rs`, `src/shaders/`: the dark relief globe, the rivers as instanced capsules of light (width and glow from discharge, pulses running downstream along each reach's real distance to the sea), the terrain close-up (the engine's terrain layer), and the title in falling drops.
- `src/timeline.rs`: the scenes, cameras, numbers, credits and the explore mode.
- `src/music.rs`: the score.

Tests: `cargo test --release -p watershed`. They check the shaders, the parsers' arithmetic, the timeline and the score: its modes, the key change, voices entering in order, levels, and no template instruments. `--include-ignored` adds the real data and a headless render of every scene.

## The score

The idea is confluence, at 72 BPM in 3/4 with no drum kit. Small motifs start alone and join into bigger lines, the way streams join into rivers:
- the bansuri's "spring" (three notes);
- the kanun's "stream" (running eighths);
- the "river": the two joined, slow, on fiddle, flute and strings.

A choir comes in at the great rivers. Act I is D Dorian. Act III's basins pile up voices on a pedal A, then the key changes up to E Lydian when every river appears. Act IV is E Hijaz on oud, ney and darbuka in the deserts. The end is in E major.
