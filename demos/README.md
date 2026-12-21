# demos

Demoscene demos on real data, in Rust (wgpu + winit), on one shared engine, with scores played on
gameta's instruments. One binary plays them all from a menu, in one window.

| Demo | Folder | What it is |
|---|---|---|
| SKYWATCH | `../apps/skywatch/` | live aircraft, weather, airspace and the sky over San Diego and the world: an app, not a timed demo |
| MERIDIAN | `src/mapdemo/` | every map projection and overlay on the real Earth |
| ABYSS | `src/abyss/` | from the ocean surface to Challenger Deep |
| EPHEMERIS | `src/ephemeris/` | the night sky, computed, out to the black hole at the galaxy's centre |
| METROPOLIS | `src/metropolis/` | four cities from OpenStreetMap, alive for a day |
| DEEP TIME | `src/deeptime/` | 250 million years of the planet, and the sea rising tomorrow |
| INSIDE | `src/inside/` | down through the crust, mantle and core on seismic models, and out along the magnetic field |
| LIVE | `src/live/` | the planet right now from live feeds (flights, quakes, fires, the ISS), and it stays live |
| WATERSHED | `src/watershed/` | every river on Earth draining to the sea, from one raindrop to all of them |
| VOYAGERS | `src/voyagers/` | Polynesian canoes, Magellan, ships' logbooks, Apollo 11 and the Voyager probes |
| SIGNAL | `src/signal/` | the submarine cables, the internet's day, Starlink, and one packet London to Sydney |
| WEATHER | `src/weather/` | one real week of the atmosphere, inside Hurricane Ian's eye, a storm over Manhattan |
| JOURNEY | `src/journey.rs` | one camera from the Moon to under New York harbour, through all of them |
| PYSANKA | `culture/src/pysanka/` | wax-resist Carpathian pysanka egg ornamentation, dye baths, and 40-wedge sorokoklyn |
| RUSHNYK | `culture/src/rushnyk/` | macro homespun linen cross-stitch, wallpaper symmetries, Tree of Life, and kylym loom |
| TSERKVA | `culture/src/tserkva/` | nail-less Carpathian wooden churches, sun-crosses, gilded iconostasis, and bell tower |
| FUTHARK | `culture/src/futhark/` | 3-bounce Monte Carlo path-traced Old Norse Elder Futhark runestones, forge, ice & aurora |
| GALDR | `culture/src/galdr/` | 4-bounce Monte Carlo path-traced Vegvísir, Ægishjálmur, Bifrost dispersion, and eclipse |
| SRI YANTRA | `culture/src/sanskrit/` | nine interlocking triangles in bronze, gold and lotus petals |
| AKSHARA | `culture/src/sanskrit/` | devanagari calligraphy from palm leaf to firelit sandstone |
| NAKSHATRA | `culture/src/sanskrit/` | twenty-seven lunar mansions on a siddhantic brass armillary |
| LAPIDARIA | `culture/src/latin/` | trajan v-cut roman capitals chiselled in carrara marble |
| TESSERA | `culture/src/latin/` | pompeiian opus tessellatum guilloche and compass mosaic |
| OCULUS | `culture/src/latin/` | the pantheon coffered dome under a sweeping roman sunbeam |
| MEANDER | `culture/src/greek/` | attic red-figure amphorae, greek key friezes and palmettes |
| ANTIKYTHERA | `culture/src/greek/` | bronze astronomical gear trains on metonic and saros ratios |
| ACROPOLIS | `culture/src/greek/` | doric pentelic marble colonnade from aegean dawn to stars |
| CUNEIFORM | `culture/src/sumerian/` | wet euphrates clay impressed with reed stylus wedge signs |
| ZIGGURAT | `culture/src/sumerian/` | the great ziggurat of ur under crescent moon and braziers |
| URUK SEAL | `culture/src/sumerian/` | lapis and carnelian cylinder seal stamping sacred friezes |
| HAMMURABI | `culture/src/akkadian/` | black diorite stele of legal columns and solar crown |
| ISHTAR GATE | `culture/src/akkadian/` | glazed cobalt-lapis brick reliefs along the processional way |
| MUL.APIN | `culture/src/akkadian/` | babylonian clay planisphere of enlil, anu and ea |
| CARTOUCHE | `culture/src/egyptian/` | sunken-relief royal hieroglyphs in gold, lapis and faience |
| KARNAK | `culture/src/egyptian/` | the great hypostyle hall and volumetric desert light shafts |
| DUAT | `culture/src/egyptian/` | twelve hours of the night: solar barque on the obsidian nile |
| KELLS KNOT | `culture/src/celtic/` | insular illuminated over-under knotwork and triple spirals |
| OGHAM | `culture/src/celtic/` | mossy granite standing stones notched with ogham strokes |
| NEWGRANGE | `culture/src/celtic/` | winter solstice passage tomb lit by the dawn roof-box beam |
| SHAN SHUI | `culture/src/chinese/` | song dynasty ink-wash karst peaks, mist and cinnabar seals |
| ORACLE BONE | `culture/src/chinese/` | shang ritual bronze ding and heat-cracked oracle pictographs |
| DOUGONG | `culture/src/chinese/` | nail-less crimson and gilded pagoda brackets at lantern dusk |
| KINTSUGI | `culture/src/japanese/` | matte black raku bowl mended with flowing 24k gold urushi |
| KUMIKO | `culture/src/japanese/` | asanoha and seigaiha cedar latticework over backlit washi |
| UKIYO | `culture/src/japanese/` | prussian-blue woodblock waves, mount fuji and sakura petals |
| SUN DAGGER | `culture/src/native/` | chaco canyon solstice spiral petroglyphs and sandstone slabs |
| WAMPUM | `culture/src/native/` | haudenosaunee quahog shell beadwork and treaty belt motifs |
| FORMLINE | `culture/src/native/` | carved pacific northwest red cedar ovoids in firelight |
| SOLSTICE | `culture/src/solstice/` | 4-bounce path-traced sanctuary uniting ogham, newgrange, shan shui, kintsugi, galdr, futhark & tserkva |

```sh
cargo run --release -p demos                 # the menu
cargo run --release -p demos -- deeptime     # one screen directly (skywatch, meridian, abyss, ephemeris, metropolis, deeptime, inside, live,
                                             # watershed, voyagers, signal, weather, journey)
cargo run --release -p abyss                 # a demo on its own
```

Menu: arrows or 1-9 choose, PgUp/PgDn or [/] or scroll wheel page across all 49 worlds, Enter or click play, A play all, F fullscreen, Esc quit.
In a demo: Esc back to the menu, Q quit, E explore mode.

## Layout
- `../engine/stage/`: the shared engine: one-window shell, world camera and spaces, layers (stars, globe,
  terrain), assets with tile pyramids, compositor, WESL shader modules, clock and tempo map, music
  player and sections, HUD and text, smoke test; and `engine::geo`, geographic scenes whose layers
  all draw through one projection that morphs between the globe and the maps (`cargo run --release
  -p demos -- atlas` shows every layer on a test screen; not in the menu).
- `src/`: the launcher (menu, JOURNEY).
- One crate per demo, each a workspace member.
- `../audio/`: the audio crates the scores play on.

## Requirements
- Nothing outside this repository. The audio crates in `../audio/` (`dsp`, `play`, `song`,
  `instruments`, `score`) live in this workspace.
- Data is downloaded on first run into each crate's `data/` (and `data/` here for shared datasets);
  it is not in git. The shared data directory is `DEMOS_DATA` if set, else `data/` here if it
  exists, else the platform's data directory (`~/.local/share/demos` and the like). Sources and licences are in each demo's README and its outro.
- LIVE uses OpenSky anonymously (about one aircraft refresh every 15 minutes); set
  `OPENSKY_CLIENT_ID` and `OPENSKY_CLIENT_SECRET` from a free OpenSky account for about every 90 s.
