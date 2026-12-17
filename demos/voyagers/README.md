# VOYAGERS

How we left home, on the real routes: a demoscene demo in four acts and 3:52, on the shared engine.

1. **Canoes.** The Lapita voyagers out of the Bismarcks about 3,300 years ago to Vanuatu, Fiji,
   Tonga and Samoa; the pause of nearly two thousand years; then the long crossings of East
   Polynesia to Hawai'i, Rapa Nui and Aotearoa. The Polynesian Triangle's size is computed from its
   corners.
2. **Sail.** Magellan and Elcano round the world (ships lost, kilometres sailed), Cook's three
   voyages from the Antarctic to the Bering Strait, then every noon position of 1,973 ships'
   logbooks, 1750-1855, and all of them at once: the trade winds, the Brouwer route, the doldrums.
3. **Up.** Apollo 11 from pad 39A: parking orbit, translunar injection, thirty orbits of the real
   Moon, Tranquility Base, home to the Pacific.
4. **Out.** Voyager 1 and 2 leaving in 1977, Voyager 1 past Jupiter and Saturn (their moons where
   they really were), Voyager 2's Grand Tour to Uranus and Neptune, the Pale Blue Dot from Voyager
   1's position on 14 February 1990, and both probes past the heliopause to where they are today.

```sh
cargo run --release -p demos -- voyagers       # from the launcher
cargo run --release -p voyagers                # on its own
cargo run --release -p voyagers -- --shots out 30,113,184 --size 1600x1000
```

Keys: Space pause, Left/Right scenes, E explore, F fullscreen, Esc/Q quit.
Explore: drag turn, wheel zoom, A/D scrub time, S switch between the Earth (every route and logbook
through the centuries) and the solar system (the Voyagers, 1977 to today), 1-4 eras, R replay.

## Data (downloaded once into `voyagers/data/`)

| What | Source | Licence |
|---|---|---|
| Ships' logbook positions 1662-1855 | CLIWOC 2.1, García-Herrera et al. (doi:10.1594/PANGAEA.611088), as "CLIWOC Slim", D. Arribas-Bel 2020 (figshare 10.6084/m9.figshare.11941224) | CC BY 3.0 / CC BY 4.0 |
| Voyager 1 and 2, the planets, Jupiter's and Saturn's moons, the Moon in July 1969 | NASA JPL Horizons (state vectors) | public domain |
| The Moon's colour map | NASA SVS 4720, LRO LROC WAC | public domain |
| Jupiter's map | NASA/JPL/Space Science Institute, Cassini, PIA07782 | public domain |
| The Earth by day and night | NASA Blue Marble, NASA/NOAA DMSP (the engine's shared assets) | public domain |

Cited, not downloaded (`src/history.rs`):

- Pacific settlement dates are **radiocarbon reconstructions**: Denham, Bronk Ramsey and Specht 2012
  (Bismarcks), Petchey et al. 2014 (Vanuatu), Burley, Weisler and Zhao 2012 (Tonga), Petchey 2001
  (Samoa), Wilmshurst et al. 2011 (East Polynesia, PNAS 108:1815), Wilmshurst et al. 2008 (New
  Zealand, PNAS 105:7676).
- Magellan-Elcano's waypoints from Antonio Pigafetta's account; Cook's from his journals.
- Apollo 11's event times from NASA's mission report.

## What is modelled (and said so on screen)

- **The routes of the canoes and the legs between the journals' waypoints are great circles.** The
  real tracks wandered; the dates and places are the sources'.
- **Apollo 11's path is computed**, not taken from a tracking record: a parking orbit at the real
  height and launch azimuth, then coasts in the Earth's and the real Moon's gravity (RK4), the
  translunar and transearth velocities found by Newton's method so that the spacecraft is 111 km
  above the Moon at the real insertion time and reaches the splashdown point at the real time
  (`src/apollo.rs`). It comes out at 10.96 km/s after injection (the real figure, from 334 km up,
  was 10.84). The lunar orbit is a circle.
- **Saturn's look** (bands and rings) is drawn from its ring radii, not a photograph.
- The Pale Blue Dot's sunbeam stands for the scattered light in the real frame.

## Music

Each era has its own band, meter and mode, one call (B, E, B) running through all of them:
a conch, slit drums, a pahu, a chant and a nose flute in 6/4 E pentatonic; a ship's bell, a fiddle
shanty answered by a concertina, upright bass and bodhran in 6/8 D Dorian; at the launch a key
change up a tone to E Lydian for timpani, brass, strings and choir; then a lone synthesizer over a
sub drone for the probes, one note held for the Pale Blue Dot. No four-on-the-floor, no saw
leads or 16th arpeggios (`music::tests::no_template_instruments`).
