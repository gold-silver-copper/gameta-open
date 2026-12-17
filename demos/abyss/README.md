# ABYSS

A demoscene descent through the ocean, in Rust: from a sunlit swell to the
bottom of the Mariana Trench, 10.8 km down, over real bathymetry and real
ocean data, to a hand-written soundtrack. The sequel to MERIDIAN: that one
looked at the Earth from above; this one turns the camera down. Light
disappears as you sink, so the demo grows darker and stranger as it goes.

```sh
cargo run --release -p abyss
```

The first run downloads about 20 MB of data (cached after that): the
seafloor elevation into the shared data directory (`DEMOS_DATA`, `data/`, or platform data dir), the ocean
data only ABYSS uses (sea-surface temperature, Argo) into `data/`.
3 min 28 s, then a free explore mode on a looping groove.

## Options

```
abyss [--start SECONDS] [--scale 0.25..1] [--fullscreen] [--mute]
abyss --shots DIR T1,T2,... [--size WxH]   headless PNG frames
abyss --wav FILE                          render the soundtrack
```

`GAMETA_MUTE=1` also silences it. Without `--scale` the scene resolution
follows the frame rate (dynamic resolution, 50%-100%).

## Keys

Space pause, Left/Right previous/next scene, E explore, F fullscreen, Esc/Q quit.

Explore (after the end, or E): drag to look, W/S or the wheel for speed,
1 Challenger Deep, 2 the Mid-Atlantic Ridge, 3 the TAG black smokers,
4 the surface, Space a sonar ping, R replay.

## The four acts

| Bars | Scene | What it shows |
|---|---|---|
| I 0-7 | Title | A chrome dot-matrix ABYSS assembling over a sunlit swell (sharp-crested waves at deep-water speeds, glitter, foam, lens flare); the chrome reflects a horizon across every row and a smoky dark halo sets it off against the sky |
| 8-15 | The breach | The camera goes through the surface (the waterline cuts across the lens), bubbles, Snell's window, caustics on the sand, god rays, a fish school milling |
| 16-23 | Sunlit zone | Looking up into the shafts and the school against the light, sinking to 190 m; the HUD counts the red, green and blue sunlight left. Then a sperm whale dives through: the school splits round it (each fish flees it in the simulation) |
| II 24-31 | The warm skin | The globe: NOAA sea-surface temperature over the real bathymetry's relief, a week of Argo float profiles rising as points, the two dive sites marked |
| 32-39 | Twilight zone | 200-1000 m: the last blue, marine snow, raymarched jellyfish lit from above and starting to glow |
| 40-47 | Midnight zone | 1000-3000 m: only bioluminescence; a swarm of 32,768 lights in a curl-noise current that flashes on the plucks, ripples on the kick and draws into a spiral |
| III 48-59 | The ridge | A survey ship steams up the Mid-Atlantic Ridge's rift valley towards TAG over the real seafloor (vertical x3). Each ping, on every beat, is a fan of beams (+-65 degrees) across its track; the wavefront runs down the fan and lights a fresh stripe of floor, centre beams first. Behind the ship the swath is mapped (false colour by depth, shaded relief, 100 m contours); ahead and outside it the floor is only a wireframe grid |
| 60-71 | Black smokers | The TAG field at about 3,600 m: knobbly sulphide chimneys, black smoke plumes, swarms of vent shrimp packed on the chimney walls (32,768 of them, jostling, shivering on the kick), the submersible's lamps |
| IV 72-87 | The trench | The key change. First the whole Mariana Trench from above the sea (vertical x2.5), mapped, with two rulers: sea level to the deepest sample, and Everest (8,849 m) stood on the floor beside it, its summit still 2 km under water. Then down with the bathyscaphe Trieste, 23 January 1960: its clock runs from the published start (08:23) to touchdown (4 h 47 min later, 10,916 m reported) at the dive's average rate; its lamps come on near the bottom and it lands |
| 88-95 | Challenger Deep | Near silence; the Trieste on the ooze with its lamps on, and one glowing animal whose path draws the last melody, note by note |
| 96-103 | Outro | Credits and the greetings scroller at the bottom of the world |

The HUD: depth, pressure (Saunders 1981, depth to pressure), water
temperature (Argo-measured to 2000 m, marked ARGO; below that interpolated
towards published bottom-water values, marked EST), sunlight left (clear
ocean, Kd = 0.035/m), position, a depth gauge through the ocean's zones,
a sonar scope that pings with the music, and a spectrum analyser.

## The music

An original score, written note by note in `src/music.rs` on
gameta's instruments (`audio/`): 120 BPM, D minor, 104 bars in four acts.
A motif per act: the flute's syncopated surface motif over marimba and
four on the floor; long glass notes over drones, timpani and a sonar ping
(a bell) as it sinks; a phrygian ridge motif (its flat second the colour of
the act) on the kanun over the sonar pings, then on the sitar over the
vents' heavy groove and tanpura; the anthem a minor third higher (F minor)
down the trench, in three steps (half-time over the whole trench, the beat
as the Trieste goes under, then the climax with timpani, the anthem
doubled on glass and the surface motif returning on the flute against it);
at the bottom a lone vibraphone melody (the surface motif, slowed) over a
barely-there drone.
Breaths (a silent last beat) before the drops, snare rolls into them.
The pictures hit on the music's own events (kick, snare, crash, lead,
pluck, ping) and on twelve analysed frequency bands.

## Data and licences

| Data | Source | Licence |
|---|---|---|
| Seafloor and land elevation | AWS Terrain Tiles (Terrarium, zoom 8 at the sites, zoom 3 worldwide), built from GEBCO, ETOPO1, SRTM15+ and others | Open; attribution per the Terrain Tiles docs (tilezen/joerd) |
| Sea-surface temperature, 2026-10-15 | NOAA OISST v2.1 via NOAA CoastWatch ERDDAP | US Government work, public domain |
| Argo float profile positions (this week's index) | Argo GDAC (Ifremer) | CC BY 4.0 (Argo, doi:10.17882/42182) |
| Argo temperature profiles near the sites | Ifremer ERDDAP, ArgoFloats | CC BY 4.0 |
| Bottom-water temperatures below 2000 m | Published values (about 2.4 C at Challenger Deep, 2.7 C at TAG), marked EST on the HUD | facts |
| The Trieste's dive | Published: left the surface 08:23, 23 January 1960; 4 h 47 min down; 10,916 m reported. The clock between is interpolated at the average rate (0.63 m/s) | facts |
| Everest | 8,849 m (2020 survey) | fact |

What is made up, and says so: the waves, the sky, the fish, the whale (a
sperm whale's proportions, not a model of a real animal), the jellyfish,
the swarm, the chimneys' shapes, where the shrimp sit, the Trieste's simple
shape, the survey ship's track and the sediment detail below the data's
600 m resolution at the bottom. The Trieste is shown landing a few hundred
metres from the deepest sample, not at its real (uncertain) spot. The sonar's sweep speed is far faster than
sound in water (for the picture). Vertical scales are exaggerated in the
seafloor scenes (x3 ridge, x2.5 trench).

## Building, checks

```sh
cargo clippy --release
cargo test --release -- --test-threads=2
cargo run --release -- --shots shots 5,27,43,59,85,101,127,153,187,199
cargo run --release -- --wav abyss.wav
```

No unwrap, expect, indexing or panics in non-test code (clippy lints).
