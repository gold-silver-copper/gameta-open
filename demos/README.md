# demos

Demoscene demos on real data, in Rust (wgpu + winit), on one shared engine, with scores played on
gameta's instruments. One binary plays them all from a menu, in one window.

| Demo | Folder | What it is |
|---|---|---|
| SKYWATCH | `../apps/skywatch/` | live aircraft, weather, airspace and the sky over San Diego and the world: an app, not a timed demo |
| MERIDIAN | `mapdemo/` | every map projection and overlay on the real Earth |
| ABYSS | `abyss/` | from the ocean surface to Challenger Deep |
| EPHEMERIS | `ephemeris/` | the night sky, computed, out to the black hole at the galaxy's centre |
| METROPOLIS | `metropolis/` | four cities from OpenStreetMap, alive for a day |
| DEEP TIME | `deeptime/` | 250 million years of the planet, and the sea rising tomorrow |
| INSIDE | `inside/` | down through the crust, mantle and core on seismic models, and out along the magnetic field |
| LIVE | `live/` | the planet right now from live feeds (flights, quakes, fires, the ISS), and it stays live |
| WATERSHED | `watershed/` | every river on Earth draining to the sea, from one raindrop to all of them |
| VOYAGERS | `voyagers/` | Polynesian canoes, Magellan, ships' logbooks, Apollo 11 and the Voyager probes |
| SIGNAL | `signal/` | the submarine cables, the internet's day, Starlink, and one packet London to Sydney |
| WEATHER | `weather/` | one real week of the atmosphere, inside Hurricane Ian's eye, a storm over Manhattan |
| JOURNEY | `src/journey.rs` | one camera from the Moon to under New York harbour, through all of them |
| PYSANKA | `pysanka/` | wax-resist Carpathian pysanka egg ornamentation, dye baths, and 40-wedge sorokoklyn |
| RUSHNYK | `rushnyk/` | macro homespun linen cross-stitch, wallpaper symmetries, Tree of Life, and kylym loom |
| TSERKVA | `tserkva/` | nail-less Carpathian wooden churches, sun-crosses, gilded iconostasis, and bell tower |
| FUTHARK | `futhark/` | 3-bounce Monte Carlo path-traced Old Norse Elder Futhark runestones, forge, ice & aurora |
| GALDR | `galdr/` | 4-bounce Monte Carlo path-traced Vegvísir, Ægishjálmur, Bifrost dispersion, and eclipse |
| SRI YANTRA | `sanskrit/` | nine interlocking triangles in bronze, gold and lotus petals |
| AKSHARA | `sanskrit/` | devanagari calligraphy from palm leaf to firelit sandstone |
| NAKSHATRA | `sanskrit/` | twenty-seven lunar mansions on a siddhantic brass armillary |
| LAPIDARIA | `latin/` | trajan v-cut roman capitals chiselled in carrara marble |
| TESSERA | `latin/` | pompeiian opus tessellatum guilloche and compass mosaic |
| OCULUS | `latin/` | the pantheon coffered dome under a sweeping roman sunbeam |
| MEANDER | `greek/` | attic red-figure amphorae, greek key friezes and palmettes |
| ANTIKYTHERA | `greek/` | bronze astronomical gear trains on metonic and saros ratios |
| ACROPOLIS | `greek/` | doric pentelic marble colonnade from aegean dawn to stars |
| CUNEIFORM | `sumerian/` | wet euphrates clay impressed with reed stylus wedge signs |
| ZIGGURAT | `sumerian/` | the great ziggurat of ur under crescent moon and braziers |
| URUK SEAL | `sumerian/` | lapis and carnelian cylinder seal stamping sacred friezes |
| HAMMURABI | `akkadian/` | black diorite stele of legal columns and solar crown |
| ISHTAR GATE | `akkadian/` | glazed cobalt-lapis brick reliefs along the processional way |
| MUL.APIN | `akkadian/` | babylonian clay planisphere of enlil, anu and ea |
| CARTOUCHE | `egyptian/` | sunken-relief royal hieroglyphs in gold, lapis and faience |
| KARNAK | `egyptian/` | the great hypostyle hall and volumetric desert light shafts |
| DUAT | `egyptian/` | twelve hours of the night: solar barque on the obsidian nile |
| KELLS KNOT | `celtic/` | insular illuminated over-under knotwork and triple spirals |
| OGHAM | `celtic/` | mossy granite standing stones notched with ogham strokes |
| NEWGRANGE | `celtic/` | winter solstice passage tomb lit by the dawn roof-box beam |
| SHAN SHUI | `chinese/` | song dynasty ink-wash karst peaks, mist and cinnabar seals |
| ORACLE BONE | `chinese/` | shang ritual bronze ding and heat-cracked oracle pictographs |
| DOUGONG | `chinese/` | nail-less crimson and gilded pagoda brackets at lantern dusk |
| KINTSUGI | `japanese/` | matte black raku bowl mended with flowing 24k gold urushi |
| KUMIKO | `japanese/` | asanoha and seigaiha cedar latticework over backlit washi |
| UKIYO | `japanese/` | prussian-blue woodblock waves, mount fuji and sakura petals |
| SUN DAGGER | `native/` | chaco canyon solstice spiral petroglyphs and sandstone slabs |
| WAMPUM | `native/` | haudenosaunee quahog shell beadwork and treaty belt motifs |
| FORMLINE | `native/` | carved pacific northwest red cedar ovoids in firelight |
| SOLSTICE | `solstice/` | 4-bounce path-traced sanctuary uniting ogham, newgrange, shan shui, kintsugi, galdr, futhark & tserkva |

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
