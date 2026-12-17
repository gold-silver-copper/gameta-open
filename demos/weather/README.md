# WEATHER

A demoscene demo of the atmosphere at work, on one real week: 23 to 29 September 2022. The jet streams and the trade winds run as particles through NOAA's GFS analyses, with the rain belt, the highs and the lows. Hurricane Ian grows along its best track from orbit, then you go inside its eye and watch it come ashore in Florida. After that comes a night thunderstorm over Manhattan, lightning across the whole planet, and finally the planet's weather all at once. It runs about 3:38, in four acts, to an original score in which wind is the tempo and pressure is the harmony.

Everything shown as real comes from data, or is computed from data. Anything modelled says so on screen.

## Run

```sh
cargo run --release -p demos -- weather
```

It is also a card in the demos menu (`cargo run --release -p demos`), or standalone (`cargo run --release -p weather`).

The first run downloads about 85 MB, kept in `weather/data/`:
- the GFS fields, about 20 MB;
- the IBTrACS North Atlantic file, about 60 MB, read once with only Ian's rows kept;
- the lightning climatology, 14 MB.

It also uses the shared Blue Marble and night lights in `data/`, and METROPOLIS's New York. Later runs start in a few seconds.

Options: `--start SECONDS`, `--scale 0.25..1`, `--fullscreen`, `--mute`, `--shots DIR T1,T2,... [--size WxH]` (headless PNG frames), `--wav FILE` (the soundtrack).

## Keys

Space pauses. Left and right go to the previous or next scene. E explores, F toggles fullscreen, Esc or Q quits.

After the end comes the explore mode, on a looping groove:
- drag to turn the globe, and use the wheel to zoom;
- `a`/`d` scrub through the week;
- `1` shows the jet, `2` the surface winds, `3` rain and isobars, `4` lightning;
- `r` replays.

## The four acts

1. **The circulation** (28 September 2022). First the jet streams at 250 hPa, as particles moved by the analysed winds and coloured by speed; the fastest core that day was about 364 km/h. Then the trade winds at 10 m, with Ian's circulation already turning in the Gulf. Last, the rain as a radar would show it and the isobars of sea-level pressure, with the highs and lows found in the field. The Sun stands where it really was at each hour, so day and night move across the planet.
2. **The hurricane**.
   - From orbit, five and a half days pass along IBTrACS's track, from a tropical depression at 30 kt to a Category 5 at 140 kt and 937 hPa. The HUD gives the wind, pressure and category of each fix.
   - Inside the eye there is a marched volume of the eyewall. It leans outward with height (the stadium effect), with low cloud on the eye's floor, the sea, and blue sky overhead. The music stops dead.
   - Landfall: Ian comes ashore at Cayo Costa at 19:05 UTC with 130 kt winds. The score changes key at that moment.
3. **The storm**.
   - A summer night thunderstorm over METROPOLIS's OpenStreetMap Manhattan. The city is relit as night from its own depth: lit windows on the facades, wet streets, and haze. Each flash comes before its thunder by the strike's distance divided by 343 m/s. The HUD gives LIS/OTD's flash rate for New York (5.8 flashes per km² a year).
   - Then the night side of the planet flickers with lightning wherever LIS/OTD saw it, in proportion, sped up 120 times. Lake Maracaibo is the brightest spot. Altogether there are 46 flashes every second worldwide.
4. **The whole**. Clouds, jets, Ian and lightning appear together as the camera pulls back. Then the credits and greetings.

## Data and licences

| What | Source | Licence |
|---|---|---|
| Clouds (total cloud cover), rain rate, sea-level pressure, winds at 250 hPa and 10 m, every 6 h, 23-29 Sep 2022 | NOAA NCEP GFS 0.5 degree analyses (`pgrb2.0p50.f000`), NOAA Open Data Dissemination on AWS (`noaa-gfs-bdp-pds`), fetched by byte range from each file's index | public domain (US government data) |
| Hurricane Ian's track, wind, pressure, category, radius of maximum wind | IBTrACS v04r01, NOAA NCEI (Knapp et al. 2010, BAMS 91, 363); USA agency (NHC HURDAT2) values | public domain (NOAA) |
| Lightning flash rate climatology, 0.5 degree | NASA LIS/OTD High Resolution Flash Climatology V2.3.2015 (Cecil, Buechler and Blakeslee 2014; NASA GHRC, doi:10.5067/LIS/LIS-OTD/DATA311). The demo downloads the unmodified file from a public mirror (github.com/bausteine-der-datenanalyse), because NASA's copy needs an Earthdata login. | NASA open data |
| Blue Marble, city lights | NASA (shared with the other demos) | public domain |
| Manhattan's buildings | OpenStreetMap contributors, via METROPOLIS | ODbL |

## Modelled, and labelled so
- **Ian's cloud structure.** The GFS grid smears a hurricane into a blob. The vortex drawn over it is a parametric model placed on IBTrACS's fix: its centre, its maximum wind, and its radius of maximum wind. It has an eye (about 0.55 times the radius of maximum wind, from 64 kt on), an eyewall, a central dense overcast, and logarithmic spiral rain bands. It turns with a Rankine-like wind profile, sped up.
- **Cloud heights.** Tops are 2 to 15 km, higher where it rains, and exaggerated 3 times so they read from orbit.
- **The eye.** The eyewall's radius comes from the best track. Its lean (1.1 m outward for every metre up) and its tops (15 km) are typical values. The eye shows 28 September near 18 UTC, with the Sun high.
- **The New York thunderstorm and its bolts.** These are modelled. The flash rate quoted is LIS/OTD's for that place. Flash-to-thunder delays use the speed of sound.
- **The lightning globe.** Flashes fall at random, as often in each cell as the climatology says, sped up 120 times.

## The score

There are 20 tracks on gameta's instruments: strings, chant, subbass, upright, kanun, ney, fiddle, marimba, vibes, temple bell, struck glass, chocalho, axatse, timpani, struck gong, tapan, surdo, caixa, tamborim and horn. There is no kit, and nothing from the older demos' template.
- **Wind is tempo and density.** Each bar's tempo is the wind it shows. Through Ian it is the best-track wind bar by bar, rising from 68 to 128 dotted quarters a minute. The kanun's ripples and the rain thicken with it.
- **Pressure is harmony.** The mode follows the sea-level pressure on screen: Lydian under a high, then Ionian, Mixolydian, Dorian and Aeolian, down to Phrygian in Ian's 937 hPa core. The bass steps down as the pressure falls.
- **Rain is granular percussion.** Rain is Poisson-timed grains on chocalho and axatse, never on a grid, as dense as the rain, with pitched drops on struck glass.
- **Thunder lands on the drops.** Thunder (timpani roll, tapan, gong) lands on downbeats, and over Manhattan the flashes come first.
- **The eye and the landfall.** Inside the eye there are five seconds of true digital silence. At landfall the key changes from D to F.
- **Meter.** 6/8, 7/8, 5/4, 3/4 and 4/4. The song runs at 60 BPM with each note at its real time, and the pictures read the same bars.

## Code

The demo uses the shared engine in `engine/stage` (window, renderer, HUD, music, assets).
- `src/data.rs`: the downloads. GFS fields by HTTP range from their index, Ian's IBTrACS rows, and the LIS/OTD grid read straight out of its HDF5 file.
- `src/grib.rs`: a small GRIB2 reader (grid 3.0, simple and complex packing with spatial differencing).
- `src/gfx.rs` and `src/shaders/`:
  - the globe: GFS clouds with relief and shadows, Ian's vortex, the radar, isobars, lightning and the track;
  - the wind particles: a compute pass, plus streamlines traced back through the field;
  - the eye's volume;
  - the night storm, which draws METROPOLIS's city offscreen and relights it from its depth, and its bolts;
  - the title in cumulus.
- `src/story.rs`: the times the pictures and the score share: scene starts, Ian's dates, the strikes.
- `src/timeline.rs`: the scenes, cameras, the Sun's place, the HUD and the explore mode.
- `src/music.rs`: the score.

Tests: `cargo test --release -p weather`. They cover the GRIB2 decoding, the track and index parsing, the shaders, the timeline, the strikes, the noise, and the score (tempo from wind, modes from pressure, the key change, grains, the silence, every part heard, and levels). `cargo test --release -p weather -- --ignored` checks the real files once they are downloaded, including that the score's copy of Ian's track matches IBTrACS.
