# EPHEMERIS

The night sky, computed. A demoscene demo in Rust (wgpu + winit, music on gameta's audio stack):
every star where it really is, every planet where it really will be, then outward until the Milky
Way is one galaxy among many, and past it the oldest light there is. 3 min 56 s, four acts,
eighteen scenes, an original score.

```sh
cargo run --release -p ephemeris
```

The first run downloads about 190 MB of public data into `data/` (gitignored). The gameta audio
crates live in this workspace under `audio/`.

## Options and keys

```
ephemeris [--start SECONDS] [--scale 0.25..1] [--fullscreen] [--mute]
ephemeris --shots DIR T1,T2,... [--size WxH]   headless PNG frames (default 1600x1000)
ephemeris --wav FILE                          the soundtrack as a WAV file
```

Space pause, Left/Right previous/next scene, E explore, F fullscreen, Esc/Q quit.
`GAMETA_MUTE=1` also silences the sound card.

After the end (or on E) the demo becomes a planetarium over La Palma on a looping groove: drag to
look, wheel to zoom, L constellation lines, G grids (equator, ecliptic, galactic), P the all-sky
Hammer map, T time ×6, Space stop/start time, R replay the demo.

## The scenes

| Bars | Scene | What is computed |
|---|---|---|
| I. The sky | | |
| 0-4 | Logo | chrome dot-matrix logo reflecting the real Milky Way |
| 4-12 | First light | dusk at La Palma, 14 Nov 2026: the Sun sets, the crescent Moon (real phase), stars appear as the sky's limiting magnitude falls, then the sky turns and star trails grow about the pole of date |
| 12-20 | Constellations | the IAU figures draw in; names decode |
| 20-28 | Planisphere | the dome rises to the zenith (a stereographic planisphere), then unrolls into a Hammer-Aitoff map in galactic coordinates with ecliptic and galactic equator |
| II. The wanderers | | |
| 28-36 | The wanderers | Mars and Jupiter 1.2° apart before dawn on 15 Nov 2026; then a month of the Moon along the ecliptic with a close-up of its phase |
| 36-44 | Retrograde | Mars' loop of 2026-27 traced day by day; stationary points found from the path |
| 44-50 | Totality | the total eclipse of 12 Aug 2026 from Burgos: second contact found by bisection, the sky darkened by the uncovered fraction of the Sun, corona at totality, on the downbeat after the music's breath |
| 50-56 | Precession | 3000 BC to AD 14000: the pole moves from Thuban past Polaris towards Vega |
| III. The system | | |
| 56-62 | Earthrise | from lunar orbit 110 km up, over the real ground below (IAU rotation model, libration included), the LOLA relief ray-marched to a mountainous horizon with terrain shadows; the Earth rises lit by the real Sun of that evening (74% lit) |
| 62-70 | Orrery | orbits to scale, time accelerating to 900 days a second; planets pulse with their voices in the score (Venus:Earth 13:8, Jupiter:Saturn 5:2) |
| 70-76 | Jupiter | the Galilean moons from Meeus' theory (checked against JPL Horizons), run on to the first double shadow transit after the demo's night, found by search: Io and Europa, 8 Dec 2026; shadows with umbra and penumbra from the real Sun; the moons sound in their 1:2:4 Laplace resonance |
| 76-82 | Saturn | ray-traced, its pole and the Sun where they really are; rings with the C, B, A, F rings, Cassini division and Encke gap, ring shadows |
| 82-86 | One star | pulling away until the Sun is a magnitude-4.8-at-10-pc star |
| IV. Outward | | |
| 86-94 | The neighbourhood | Orion from the side: the figure is a projection; sight lines from the Sun to each star, each distance labelled |
| 94-100 | The galaxy | a ray-marched model of the Milky Way (labelled as a model): disc, four trailing arms, bar, bulge, dust lanes absorbing the light behind, H II regions; the Sun marked |
| 100-106 | Sagittarius A* | rays integrated (RK4) through Schwarzschild geometry; a Keplerian thin disc from the ISCO, its light shifted by the exact redshift of a circular orbit, so the approaching side is bright and blue-white and the receding side dim and red; the photon ring; the lensed Milky Way behind |
| 106-112 | The oldest light | the stars and the Milky Way fade, leaving WMAP's map of the microwave background, which unrolls into the familiar Mollweide map |
| 112-118 | Outro | credits, greetings scroller |

## How it works

- `astro.rs`: Julian dates, JPL approximate Keplerian elements (Standish, 1800-2050) for the
  planets with light time, the Moon from the main ELP-2000/82 terms (Meeus ch. 47), sidereal time,
  precession, topocentric parallax, the IAU rotation models of the Moon and Jupiter, the Galilean
  moons (Meeus ch. 44) and a shadow-transit search. Tests check it against real events: the total
  eclipses of 2024-04-08 and 2026-08-12 come out total at their published times and places, Mars
  is opposite the Sun at its 2027 opposition, the pole passes Thuban, Polaris and Vega, the
  Galilean moons sit within a degree of JPL Horizons, the Moon librates within its known bounds,
  and Io's shadow crosses Jupiter every orbit for about two hours.
- `sky.rs`: the catalogue and fixed lines on the GPU, a galaxy model, and the camera: a
  stereographic lens that morphs into Hammer and Mollweide all-sky maps, or a pinhole (the same
  projection in the shaders and on the CPU for labels). Each view is the engine's camera in its
  ecliptic space; the lens and the rest of a view's settings are the demo's own uniform.
- `gfx.rs` + `shaders/`: HDR, 4× MSAA scene pass (sky backdrop mesh, star sprites and trails,
  screen-space lines, ray-traced worlds with sphere-on-sphere shadows, the Moon's heightfield, the
  Earth as the engine's globe layer (also the demo's layer for JOURNEY: the Earth and the Moon from
  any camera, writing depth),
  black hole, the galaxy volume, the microwave background, chrome logo, dot-matrix text), bloom,
  lens flare, hexagon wipes, ACES composite. Dynamic resolution backs up 60 fps.
- `music.rs`: the score, written note by note on gameta's instruments, D minor rising to F minor
  at the climax. A motif per act (the sky, the wanderers, the horn call, the anthem), the sky
  motif returning at totality, Saturn, the climax (as the counter-melody) and the oldest light;
  the orrery's planets and Jupiter's moons play their real resonances. `pulse()` drives the
  pictures, a 12-band analyser sits in the HUD.

## Data and licences

| Data | Source | Licence |
|---|---|---|
| Stars (48,684: all to mag 8 and all within 60 pc) | HYG database v4.1, astronexus (Hipparcos, Yale BSC, Gliese) | CC BY-SA 4.0 |
| Constellation figures and names | d3-celestial, Olaf Frohn | BSD 3-Clause |
| Milky Way panorama | NASA/Goddard SVS, Deep Star Maps 2020 (Gaia DR2: ESA/Gaia/DPAC) | NASA media (public domain); Gaia data CC BY-SA 3.0 IGO |
| Moon colour map (8k) and elevation (LOLA, 16 px/degree) | NASA SVS CGI Moon Kit (LRO LROC, LOLA) | NASA media (public domain) |
| Earth | NASA Blue Marble via Wikimedia Commons (the engine's shared copy) | public domain |
| Jupiter's clouds | NASA/JPL/Space Science Institute, Cassini, PIA07782 | NASA media (public domain) |
| Cosmic microwave background | NASA/WMAP Science Team, 9-year ILC map (LAMBDA) | NASA data (public domain) |
| Planet elements, Moon series, Galilean moons | E. M. Standish (JPL); J. Meeus, *Astronomical Algorithms* | published tables |
| Moon and Jupiter rotation | IAU WGCCRE 2009 (Archinal et al. 2011) | published tables |

Models, labelled as such on screen: the galaxy seen from outside, the black hole's thin disc,
the small craters below LOLA's 1.9 km grid, the Galilean moons' surface colours.

Credits are also in the outro.
