# SOLSTICE

A single 3:20 (50-bar, 60 BPM) GPU Monte Carlo path-traced demoscene sanctuary uniting the signature techniques of seven craft and architectural traditions into one coherent world:

- **Shan Shui** — layered Song Dynasty ink-wash karst peaks, drifting low mist ribbons, calm mirror lake, and glowing vermilion cinnabar seal stamp.
- **Ogham** — weathered Atlantic mossy granite standing stones notched along their vertical arris stemline with the four *aicmi* stroke groups.
- **Elder Futhark** — all 24 Elder Futhark runes baked into a 1024×1024 GPU signed-distance field, carved into dark basalt steles beneath shimmering northern aurora curtains and Beer-Lambert translucent glacier-ice/amber crystals.
- **Carpathian Tserkva** — three-part nail-less Boyko/Hutsul cedar timber sanctuary (`zrub` log courses, overhanging `opasannia` skirt, tiered `makivky` pyramidal roofs, and gilded sun-crosses) with depth-occluded rising HDR embers.
- **Newgrange** — corbelled dry-stone passage chamber with staggered mortar beds, carved triple-spiral (*triskelion*) kerbstones, and a stratified 16-step volumetric winter-solstice sunbeam piercing the roof-box aperture.
- **Galdr** — 4-bounce compute path tracer (Heitz VNDF GGX, NEE + power-heuristic MIS, ping-pong RGBA32F/R32F temporal reprojection accumulation), floating obsidian-and-gold Vegvísir wayfinder disc, Ægishjálmur helm, Cauchy-dispersive Bifrost flint prisms, and totality eclipse corona with diamond ring.
- **Kintsugi** — 3D Voronoi (`0.5 * (F2 - F1)`) fractured matte-black raku tea bowl & monolith mended by a climbing molten 24k gold *urushi* front.

## Five Acts

1. **Act I · Mist & Ogham** (`0:00–0:40`) — D Dorian mist over the mirror lake, karst ridges, mossy Ogham monoliths, Elder Futhark stele, and cinnabar seal.
2. **Act II · Timber Shrine** (`0:40–1:20`) — Carpathian cedar tserkva at golden alpenglow, liturgical chant ison, floating Vegvísir disc, and rising incense embers.
3. **Act III · Solstice Chamber** (`1:20–2:00`) — Inside the corbelled Newgrange vault as winter-solstice dawn pierces the roof-box through three Cauchy flint prisms onto the triple-spiral backstone.
4. **Act IV · Kintsugi Heart** (`2:00–2:40`) — D Hirajoshi chamber under a timber oculus skylight as the raku vessel fractures into hovering 3D Voronoi shards, reassembles, and ignites with molten 24k gold seams among orbiting ice/amber crystals.
5. **Act V · Eclipse Sanctuary** (`2:40–3:20`) — All seven techniques united across the mirror lake under totality corona, diamond ring, and northern aurora.

## Run

```sh
cargo run --release -p demos -- solstice
cargo run --release -p solstice
```

**Controls:** `Space` pause, `Left`/`Right` previous/next act, `E` explore mode (`drag` orbit, `wheel` zoom — hold still to converge up to 65k SPP, `1`–`5` scenes, `k` cycle Kintsugi intact/fractured/gold-mend/auto, `d` toggle prism dispersion, `b` toggle 1/4 bounces, `Space` freeze/run time, `r` replay), `F` fullscreen, `Esc`/`Q` quit.
