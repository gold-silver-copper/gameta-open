# INSIDE

A demoscene demo down through the Earth: through the crust and the Moho, down the mantle between
sinking slabs and rising hot piles, the 2011 Tohoku earthquake's waves crossing the planet and the
shadow the liquid core casts, the outer core and its dynamo, the solid inner core; then out again
along the magnetic field to the South Atlantic Anomaly and the aurora. Real data, one shared engine
(`engine/stage`), a score on gameta's instruments. 3:55.

```sh
cargo run --release -p demos -- inside    # from the repository root, in the launcher
cargo run --release -p inside             # on its own
cargo run --release -p inside -- --shots shots 60,120 --size 1280x800   # headless frames
cargo run --release -p inside -- --wav inside.wav                       # the soundtrack
```

Keys: Space pause, Left/Right scene, E explore, F fullscreen, Esc/Q quit. Explore: drag to turn,
wheel to zoom (inside the planet too), 1-8 for the views (surface, crust, cut, slabs, plumes, core,
field, aurora), R replay.

## Scenes

| | Scene | What it shows |
|---|---|---|
| | Title | the Earth turning, INSIDE in blocks of cooling iron |
| I | The crust | CRUST1.0's thickness over Blue Marble: 80 km under Tibet, 7 under the oceans |
| | The cut | a quarter of the planet opens at 88.5 E: PREM's layers at their real radii |
| | The Moho | the cut face under Tibet at true scale; the camera passes CRUST1.0's Moho at 69 km |
| II | The mantle | down the face to the core-mantle boundary, the 400 and 670 km changes passing |
| | The slabs | the mantle turned to glass: TX2019slab's fast (cold) rock under the Pacific rim and its 130,667 relocated quakes, revealed by depth to 700 km |
| | The plumes | the slow (hot) rock: the two piles on the core under Africa and the Pacific |
| III | The earthquake | Tohoku's P and S rays traced through PREM by Snell's law, 25 minutes in 24 seconds; S stops at the liquid core, P leaves a shadow the inner core lights again |
| | The outer core | liquid iron, and IGRF's field continued down to the top of the core |
| | The inner core | the camera dives through the outer core to the solid centre; the key changes |
| IV | The field | out from the core through the planet along IGRF-14's field lines |
| | The South Atlantic Anomaly | the field's strength on the surface, contoured; the weakest point |
| | The aurora | NOAA's OVATION forecast as curtains, and the field lines that come down there |
| | Outro | credits and greetings |

The HUD gives the numbers from the data and models: PREM's speeds and density at the camera's depth,
gravity and pressure integrated from PREM's density (364 GPa at the centre), the crust's extremes,
the quakes' count and depth, the travel time and the rays back at the surface, the dipole's tilt
and pole, the field's range, the aurora forecast's time and peak. A gauge down the right edge shows
the depth on the way down.

## Data

Downloaded once on first run into `inside/data/` (not in git).

| Data | Source | Licence / terms |
|---|---|---|
| TX2019slab S-wave tomography (22 layers, 1 degree) and its relocated earthquake list | Lu, Grand, Lai & Garnero 2019, JGR Solid Earth 124, doi:10.1029/2019JB017448; from the EarthScope (IRIS) Earth Model Collaboration | distributed openly by the EMC for research and education, with citation |
| CRUST1.0 (crust thickness and Moho, 1 degree) | Laske, Masters, Ma & Pasyanos 2013, UC San Diego | freely available, with citation |
| IGRF-14 Gauss coefficients, epoch 2025 | IAGA Working Group V-MOD, via NOAA NCEI | public |
| OVATION Prime aurora forecast (the one current at first download) | NOAA Space Weather Prediction Center | US government work, public domain |
| The 2011 Tohoku earthquake (place, depth, magnitude) | USGS earthquake catalogue | US government work, public domain |
| Blue Marble, night lights | NASA (through the engine's shared assets) | public domain |
| PREM | Dziewonski & Anderson 1981, Phys. Earth Planet. Inter. 25: the model's published polynomials, in the code | published model |

## What is computed, and what is modelled

Computed from the data: the rays and their arrival times (Snell's law in a sphere through PREM:
the S shadow past about 100 degrees and the P shadow behind the core come out of it), gravity and
pressure by depth (integrated from PREM's density), the field and its lines (IGRF summed to degree
13; below the surface it is continued down through the mantle as an insulator), the field's
surface strength and its weakest point, the tomography's surfaces (each depth's anomaly in standard
deviations of that depth), the crust's statistics.

Modelled or illustrated, and labelled so on screen: the temperatures (PREM has none; a rounded
geotherm through commonly cited values), the rocks' colours and their glow, the outer core's flow
pattern, the inner core's crystals, the aurora's curtain shapes and the night side it is shown on,
the 25 minutes of the quake played in 24 seconds.

## Music

50 BPM in four, slow and heavy, no drum kit and none of the older demos' template sounds (a test
keeps it so). The drone is the Earth's chord: its gravest free oscillations (0S2 53.9 minutes,
0T2 43.9, 0S3 35.6, 0S5 19.8) raised seventeen octaves, so near E1, G1, B1 and A2, off the piano's
tuning; the score is in E Phrygian. Struck gong, singing bowl, temple bell, tapan and timpani; monks
chanting through the mantle; a horn sings PREM's P-wave speed at the camera's depth on the way down,
jumping at the Moho and the 670. In the earthquake every ray the tracer brings back to the surface is
a note when it arrives (P a bright bell, S a low gong, higher the nearer), the shadow zone is a
silence and a woodblock counts the minutes. At the inner core the key changes a major third up, to
G# Lydian: choir, vibraphone, glass and the aurora's sparkle.
