# SIGNAL

A demoscene demo about the hidden wiring of the world. It starts on the seafloor off Bilbao, following the MAREA cable across the shelf, down the continental slope and onto the abyssal plain at 4,300 m. Then it pulls back to every submarine cable on Earth, lit in the year it came into service. Next comes the internet's day, its load following the evening round the planet, then the data centres, then the Starlink sky. Last, one packet makes the round trip from London to Sydney, first slowed down, then in real time, so you hear the latency. About 3:28, four acts, to an original electronic score on gameta's instruments.

Everything shown as real is data, or computed from data. Anything modelled says so on screen.

## Run

```sh
cargo run --release -p demos -- signal
```

It is also a card in the demos menu (`cargo run --release -p demos`), or standalone (`cargo run --release -p signal`). The first run downloads its data into `signal/data/` (about 13 MB, plus one small file per cable, fetched once and kept together in `cable-info.json`) and the seafloor tiles into the shared `data/`. After that it starts in a few seconds.

Options: `--start SECONDS`, `--scale 0.25..1`, `--fullscreen`, `--mute`, `--shots DIR T1,T2,... [--size WxH]` (headless PNG frames), `--wav FILE` (the soundtrack).

## Keys

Space pauses, and left/right go to the previous or next scene. E opens the explore mode, F toggles fullscreen, and Esc or Q quits.

After the end comes the explore mode, on a looping groove. Drag to turn the globe and use the wheel to zoom. `a`/`d` run the day's clock backwards or forwards, `1`-`4` show or hide the cables, data centres, satellites and people, and `r` replays.

## The four acts

1. **The cable**, in 5/8. MAREA lies on the shelf off Bilbao in 10 to 18 m of water, then drops down the slope into the dark. Depth comes from the elevation data under the cable, and the sunlight dies colour by colour with depth. The abyssal plain is lit only by the camera's lamp.
2. **The network**, in 7/8. First MAREA alone (6,605 km; light crosses it in 32 ms). Then every cable from 1988 to today lights up in its year, with a running count and total length. Last, the cables that squeeze through Egypt between the Mediterranean and the Red Sea, counted from the map.
3. **The day**, in 7/8. Twenty-four hours of 14 November 2026 at the real position of the Sun. Cities glow with their population times a typical internet exchange's daily curve at their local solar time, and each cable glows with the load near its ends. A sparkline shows the world's total. Then the data centres: 299 within 30 km of Ashburn, Virginia, and 4,854 worldwide, as mapped in OpenStreetMap.
4. **The sky**, in 11/8. 11,188 Starlink satellites where their element sets put them, at 60 times real speed. Then one packet goes London to Sydney and back along the shortest path the cable map allows: 21,299 km each way, 104 ms one way at the speed of light in glass. It is slowed about 96 times, with a ping when it leaves and a pong when it arrives. Then the same round trip in real time, 209 ms: each ping on a bar line and its answer one round trip later, just off the eighth note.

## Music

140 BPM, never four on the floor, with the meter changing each act: 5/8, then 7/8 (2+2+3), then 11/8 (3+3+3+2). The modes are D Phrygian, then D Dorian, then E Lydian. The instruments are subbass, a bell for the sonar and packet pings, a music box with ratchets for the glitch bells (gameta has no bit-crusher, so the crushed sound comes from stuttered repeats), a square lead, an acid line, a modelled kick, hat and clap, a glass pad, stabs, a reese bass, struck glass, a synth lead and vibes. The `no_template_instruments` test keeps the other demos' template instruments out and checks that no bar has an even kick.

## Data and licences

| What | Source | Licence |
|---|---|---|
| Submarine cables, their years, lengths and owners; landing points | TeleGeography, Submarine Cable Map (submarinecablemap.com API) | CC BY-NC-SA 3.0 (the licence of TeleGeography's published map repository; for non-commercial use) |
| Data centres (`telecom=data_center`) | OpenStreetMap contributors, via the Overpass API | ODbL |
| Populated places and populations | Natural Earth, `ne_10m_populated_places_simple` | public domain |
| Starlink element sets | CelesTrak GP data (from the US Space Force's 18th Space Defense Squadron) | free to use, credited |
| Seafloor and coast | Mapzen Terrarium tiles on AWS Open Data (from GEBCO, ETOPO and others) | open data, credited |
| Earth by day, city lights | NASA Blue Marble; NASA/NOAA DMSP city lights | public domain |

PeeringDB was considered for the data centres and not used: its acceptable use policy limits bulk downloads to Internet operational use.

### Models and simplifications
- **Cable routes** are TeleGeography's schematic lines, not surveyed routes. On the seafloor the cable is draped on Terrarium's depths at about 100 m resolution. Close to the coast that data is poor (it reads 10 to 18 m for over 30 km), so Act I joins the cable where the data first passes 30 m. The sediment close to the camera (sand ripples, abyssal mounds and burrows, the cable buried in places) is made up; the depths under it are the data's.
- **The slope** is drawn with its relief four times higher than it is, lit by a light that is not there and contoured every 100 m, so its shape can be seen; the screen says so.
- **The siphonophore** on the abyssal plain is drawn, not filmed.
- **Light in the water:** sunlight fades per colour (red, green and blue fall off at roughly 0.32, 0.055 and 0.028 per metre, about right for clear ocean water). The lamp and the drifting snow are for the picture. The pulses of light along the cables are drawn, not to speed.
- **The day's load:** population (Natural Earth's `pop_max`) times a typical exchange's daily curve (lowest about 5:00, highest about 21:00), by local solar time from longitude. This is a model, not measured traffic.
- **The route:** the shortest path on the cables in service. Land links between stations, and from London and Sydney to the coast, are modelled as 1.25 times the great circle and limited to 700 km a hop. The latency is the length divided by c / 1.468 (the group index of silica fibre). A real ping is slower: it also waits in routers and queues, and takes detours.
- **Satellites** are moved from their epochs on Kepler orbits with J2's drift of the node and perigee. SGP4's drag terms are left out; over a day that is good to tens of kilometres.

## Code

- `src/data.rs`: downloads and parsers.
- `src/world.rs`: the data made into geometry and counts.
- `src/route.rs`: the London–Sydney path (Dijkstra).
- `src/orbit.rs`: satellites, the Sun, Earth rotation.
- `src/gfx.rs` and `src/shaders/`: seafloor and water, cable threads, points, the title.
- `src/timeline.rs`: scenes, cameras, HUD, explore mode.
- `src/music.rs`: the score.

Tests: `cargo test --release -p signal`. Two tests that need the network are `--ignored`.
