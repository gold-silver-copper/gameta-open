# DEEP TIME

A demoscene demo that travels through time instead of space. The camera holds on one planet while the clock runs: Pangaea 250 million years ago, the continents drifting to today, the ice of the last glacial and the thaw, then forward into a warmer future as the sea comes up over Manhattan, the Netherlands and Shanghai. About 3:40, four acts, to an original score on gameta's instruments.

Everything shown as real is data, or computed from data. What is a model or a scenario says so on screen.

## Run

```sh
cargo run --release -p deeptime
```

It is also card 5 of the demos menu: `cargo run --release -p demos`, or `cargo run --release -p demos -- deeptime`.

The first run downloads the data into `data/` (about 40 MB) and the shared tiles into the shared data directory. After that it starts in a few seconds.

Options: `--start SECONDS`, `--scale 0.25..1`, `--fullscreen`, `--mute`, `--shots DIR T1,T2,... [--size WxH]` (headless PNG frames), `--wav FILE` (the soundtrack).

## Keys

Space pauses. Left and right go to the previous or next scene. E explores, F toggles fullscreen, Esc or Q quits.

After the end comes the explore mode, on a looping groove:
- drag to turn the globe, and use the wheel to zoom;
- `a`/`d` (or `,`/`.`) scrub time from Pangaea to an ice-free Earth;
- `1`-`4` jump to an era;
- `r` replays.

## The four acts

1. **The drift** (250 Ma to today). Pangaea and Panthalassa. The Atlantic opens and India races north into Asia, on the PALEOMAP PaleoDEMs. Then the Himalaya rises on a close-up of today's relief, scaled to the height the PaleoDEM gives each age. That scaling is a model, and it is labelled.
2. **The ice** (30 to 15 ka). The ice sheets grow to the Last Glacial Maximum and the sea falls about 120 m on today's elevation. Doggerland lets you walk from Britain to France on dry land, and Beringia joins Asia to America.
3. **The thaw** (15 ka to today). The ice collapses and the sea comes back up, drowning Doggerland. The first cities light up one by one on the night side, then today's lights come on.
4. **Tomorrow** (2025 to AD 4000+). The sea rises metre by metre over METROPOLIS's OpenStreetMap Manhattan, then over the Netherlands and Shanghai. The dates and amounts are IPCC AR6 numbers, labelled by scenario. Last, the sea rises 70 m: all the ice there is.

## Data and licences

| What | Source | Licence |
|---|---|---|
| Paleogeography, 0 to 250 Ma, 5 Myr steps | C. R. Scotese and N. M. Wright (2018), PALEOMAP Paleodigital Elevation Models, doi:10.5281/zenodo.5460860 | CC BY 4.0 |
| Ice-sheet margins, 25 ka to today | E. J. Gowan et al. (2021), *Nature Communications* 12, 1199, PaleoMIST 1.0, doi:10.1594/PANGAEA.905800 | CC BY 4.0 |
| Global mean sea level, last 30 kyr | R. M. Spratt and L. E. Lisiecki (2016), *Climate of the Past* 12, 1079, data via NOAA NCEI | CC BY 3.0 |
| Elevation and bathymetry today | Mapzen Terrarium tiles (AWS Open Data) | open data, credit Mapzen and its sources |
| Imagery | EOX Sentinel-2 cloudless (contains modified Copernicus Sentinel data) | CC BY-NC-SA 4.0 |
| Blue Marble, city lights | NASA (Blue Marble; DMSP 1994-95 city lights) | public domain |
| Manhattan's buildings | OpenStreetMap contributors, via METROPOLIS | ODbL |
| Sea-level projections | IPCC AR6 WG1 (2021), Summary for Policymakers B.5 and chapter 9 | cited numbers |

### Models, interpolations and scenarios
- **Ice thickness:** Gowan's margins are real. The thickness inside them is Nye's perfectly plastic ice-sheet profile, `h = sqrt(2 tau d / (rho g))`, from the distance `d` to the margin (tau = 100 kPa), capped at 4 km.
- **Between frames:** the PaleoDEM frames (5 Myr apart) and the ice slices (2.5 kyr apart) are blended linearly.
- **The Himalaya:** today's relief, scaled by the PaleoDEM's height of the Tibet region at each age.
- **Flooding:** a bathtub model. Water covers wherever the ground is lower than the sea, with no dikes, defences, tides or land movement. In the Netherlands, land already below sea level shows as water at +0 m; dikes keep it dry today.
- **Future sea levels** (AR6):
  - 2050: +0.2 m, all scenarios.
  - 2100: +0.8 m and 2150: +1.3 m, SSP5-8.5 medians.
  - 2300: +5 m, inside SSP5-8.5's likely range of 1.7 to 6.8 m.
  - About AD 4000: +20 m, AR6's 19 to 22 m for 5 °C of warming held for 2000 years.
  - +70 m is not a projection. It is the ice that exists.
- **First cities:** founding dates are archaeology's rough dates, rounded.

## Code

The demo is built on the shared engine in `engine/stage` (window, renderer, HUD, music, assets).
- `src/data.rs`: downloads and parses the data.
- `src/gfx.rs` and `src/shaders/`: the globe through time, the close-ups with the sea at any level, the flood, and the rock-strata title.
- `src/timeline.rs`: the scenes, cameras, dates, labels and the explore mode.
- `src/music.rs`: the score.

Tests: `cargo test --release`. They cover shader validation, the timeline, the dates, the score, and the data parsers; the data tests need the network and are `--ignored`.
