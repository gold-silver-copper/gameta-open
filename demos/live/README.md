# LIVE

A demoscene demo of the planet at the moment it runs, from live public feeds, so no two runs are the same. It shows the Earth from orbit at this second, with the real day and night line, the Sun and the Moon's real phase. Then every airliner in the air over the busy hemispheres, at their hour. Then the restless Earth: every earthquake of the past day replayed, and the fires seen from orbit. Then the ISS passing overhead, and the night side's lights. About 3:32, four acts.

After the acts it stays on as the live view, running on the wall clock for as long as you leave it. The feeds keep streaming in the background, and the music keeps following how busy the world is.

## Run

```sh
cargo run --release -p demos -- live
```

It is also a card in the demos menu (`cargo run --release -p demos`), or standalone (`cargo run --release -p live`).

Options are the engine's: `--start SECONDS`, `--scale 0.25..1`, `--fullscreen`, `--mute`, `--shots DIR T1,T2,... [--size WxH]` (headless PNG frames), `--wav FILE` (the soundtrack).

Environment:
- `OPENSKY_CLIENT_ID` and `OPENSKY_CLIENT_SECRET`: OpenSky API client credentials (OAuth client credentials flow). With them the aircraft refresh about every 90 s instead of about every 15 min. They are read from the environment only and never stored.
- `LIVE_RECORDED=1`: play the recorded snapshot without touching the network.

## Keys

Space pauses. Left and right go to the previous or next scene. E jumps to the live view, F toggles fullscreen, and Esc or Q quits.

In the live view:
- drag to turn the globe, and use the wheel to zoom;
- `1` toggles the aircraft, `2` the quakes, `3` the fires and `4` the ISS's track;
- `i` rides along with the ISS;
- `r` replays the acts.

## The four acts

1. **Now.** The title is made of the aircraft themselves: they fly in to spell LIVE, then fly back to their places on the globe. Then:
   - *This second*: the subsolar point and the nearest city to it.
   - *Day and night*: the line the Sun is setting on, and the cities where the Sun is setting and rising right now.
   - *The Moon*: rising over the Earth's limb on a long lens, lit by the same Sun, so its phase is its own.
2. **The busy hemispheres.** All the aircraft appear, coloured by height. Then the two regions with the most aircraft at this hour, found from the data. Each shows the local sun time, the highest and the fastest flight, and runs at 120 times real time with trails.
3. **The restless Earth.** Every earthquake of the past 24 hours is replayed in 24 seconds while the day and night line turns once round the planet. Each quake is a ring, coloured by depth. Then the past day's fires, framed on the region with the most of them.
4. **Overhead.** Riding behind the ISS (SGP4 from its current elements) over its ground track, at 40 times. Then the night side: the region with the most city light in the dark, and the share of the world's city lights in the dark now. Then the credits and the greetings scroller.

## The live view

It shows the planet now, on the wall clock:
- Background threads poll each feed as often as its terms allow, and never hold up a frame.
- Between reports, each aircraft dead-reckons along its reported track and speed. When a new report comes, each aircraft eases over 30 seconds from where the old report put it to where the new one does. New aircraft fade in, and those that stopped reporting fade out.
- Newly reported earthquakes ripple out.
- The HUD shows each feed as LIVE with the time of its last update, or as RECORDED with the snapshot's date, plus any trouble (OFFLINE, RATE LIMITED).

| Feed | Source | Polled |
|---|---|---|
| Aircraft state vectors | OpenSky Network `/states/all` | ~15 min anonymous (daily credit limit), ~90 s with credentials; 429s are honoured |
| Earthquakes, past day | USGS `all_day.geojson` | every minute |
| Active fires, past 24 h | NASA FIRMS MODIS C6.1 global CSV | every 30 min |
| ISS position | wheretheiss.at | every 5 s |
| ISS orbital elements | CelesTrak GP (TLE) | every 2 h |
| Sun, Moon, day/night | computed | every frame |

Until a feed answers, and whenever it fails, its data is the recorded snapshot committed in `live/snapshot/` (about 250 KB, deflated CSV). The screen says so. If the aircraft can't be fetched at launch, the acts play at the snapshot's moment, so the sky, the hour and the traffic agree. To record a new snapshot: `cargo test --release -p live record_snapshot -- --ignored`.

## The music

The score is an original systems piece: marimbas, vibes, upright bass, claves, woodblocks, glass, bells, timpani, gong, reed, choir and a music box. It is written at launch from the feeds:
- The pulse, 92 to 116 BPM, comes from the number of aircraft in the air.
- A twelve-eighth marimba pattern builds up note by note. A second marimba then phases against it, gaining one note every four patterns.
- The claves play a Euclidean rhythm with as many strokes in twelve as there are thousands of aircraft.
- Each quake of the replay strikes as it appears: glass below magnitude 2.5 (pitched by longitude), a temple bell up to 4.5, then timpani and gong.
- The fires set the density of the chocalho.
- The modes are D Lydian, then B Aeolian for the restless Earth.

In the live view, each new aircraft report rewrites the pulse and the parts that move with it on the playing sequencer, and each newly reported quake strikes once as it arrives.

## Data and licences

| What | Source | Terms |
|---|---|---|
| Aircraft | The OpenSky Network, opensky-network.org (M. Schäfer et al., "Bringing up OpenSky", IPSN 2014) | free for non-commercial and research use, with credit |
| Earthquakes | U.S. Geological Survey, Earthquake Hazards Program | public domain |
| Fires | NASA FIRMS / LANCE, MODIS Collection 6.1 NRT | NASA open data, with credit |
| ISS elements | CelesTrak (T. S. Kelso) | free, at most one request per 2 hours for the same data |
| ISS position | wheretheiss.at | free API (about 1 request a second) |
| Blue Marble, city lights | NASA (Blue Marble; DMSP 1994-95), via the engine | public domain |

### Models and approximations (labelled on screen)
- The aircraft fly on from their last report along great circles (dead reckoning, at most two hours). In the acts' 120-times scenes that means up to an hour of flying on.
- The city lights are the DMSP image of 1994-95, not live. Only the dark side they are shown on is computed for now.
- The Sun and the Moon come from the Astronomical Almanac's low-precision formulas: the Sun to about 0.01°, the Moon to about 0.3°. The Moon's face is noise, not a map.
- "Sun time" is mean solar time at a longitude, not a time zone.
- Places are named after the nearest of 96 big cities, and regions are circles round a centre.
