# antarctica: the data

What the land is made from, where it comes from, under what licence, and how it is baked into the game's tiles.
The baked tiles are committed under `data/` (owner, 2026-11-11: "download gis data and commit it"), so a
checkout runs with no download. `crates/bake` rebuilds them from the sources; `crates/bake/fetch.sh DIR`
downloads the sources.

## Datasets

| what | dataset | resolution | licence | used for |
|---|---|---|---|---|
| surface height | REMA, Reference Elevation Model of Antarctica, mosaic v2.0, `filled_cop30` (PGC / Byrd Polar and Climate Research Center) | 1 km, 500 m, 32 m (also 100 m, 10 m, 2 m) | CC BY 4.0 (Harvard Dataverse terms) | every height in the game |
| geoid | EGM96 15-minute grid (NGA), from cdn.proj.org `us_nga_egm96_15.tif`; its rows south of 50 S committed (`sources/egm96-south.geoid`, 0.93 MB) | 15' | public domain (US government work) | REMA is above the WGS 84 ellipsoid; the game's heights are above sea level |
| rock | SCAR Antarctic Digital Database, medium-resolution rock outcrop polygons v7.10 (BAS / UK Polar Data Centre) | polygons, generalised from 1:250k mapping | CC BY 4.0 | where the ground is bare rock |
| place names | SCAR Composite Gazetteer of Antarctica (Australian Antarctic Data Centre) | points | CC BY 4.0 | names on the map and where you stand; of the names countries gave a place, an English-language gazetteer's is kept (US, UK, NZ, Australia), else one in plain letters; its position is that entry's own, unless it gives only whole degrees (then the finest another gave) |
| ice flow | ITS_LIVE v2 Antarctic velocity mosaic, 120 m, 2014-2022 (NASA MEaSUREs ITS_LIVE, JPL; public AWS bucket `its-live-data`) | 120 m, baked at 500 m | CC0 (AWS Open Data registry) | where the ice stretches fast enough to crevasse, which way, and where it floats |
| blue ice | Distribution of blue ice areas in Antarctica derived from Landsat ETM+ and MODIS images (Hui and Scambos, USAP Data Center; mapped by Hui et al. 2014), as Quantarctica 3 serves it | polygons from 15 m Landsat and 125 m MODIS, baked at 500 m | CC BY 4.0 | where the ground is bare blue ice: the colour of the ground and the sound of a step |
| sun, moon | computed (NOAA solar position algorithm; low-precision lunar theory) | | | the sky for the place and moment |

Not used, and why:
- BedMachine Antarctica / MEaSUREs ice velocity on NSIDC: downloads need a NASA Earthdata login, which this
  project does not send. ITS_LIVE's mosaic is open (above).
- Bedmap3: bed and thickness, not needed for walking on the surface.
- REMA 10 m and 2 m: 2 m is ~ 40 TB for the continent; 10 m would be ~ 40 times the 32 m tiles. The 32 m tiles
  were chosen as the finest level that fits the repository at the places that matter (below).

## How they combine

- Coordinates: EPSG:3031 (polar stereographic, true scale at 71 S), as REMA uses. The game keeps positions in
  map metres (f64) and draws everything relative to the walker (a floating origin), with horizontal distances
  scaled by the projection's local scale (0.97 at the pole to 1.03 at 60 S) so a metre walked is a metre.
- Heights: REMA height minus the EGM96 undulation, metres above sea level, stored in 10 cm steps. REMA's
  no-data is the sea (open ocean beyond the ice fronts), height 0.
- Three levels, each in square tiles on one grid from (-3200 km, -3200 km):
  - 4 km, one tile, from the 1 km mosaic (mean of each cell): the map and the far horizon;
  - 500 m, 200 km tiles, the whole continent with its ice shelves;
  - 32 m, REMA's own 100 km tiles, at the places below.
- Rock: the outcrop polygons rasterised to each level as the share of each cell that is rock.
- Synthetic detail is not survey data. Terrain noise has zero expected mean, not zero mean in each cell.
  Only wavelengths shorter than the cell contribute. Amplitude rolls off above 16 m; even on full rock
  the peak amplitudes together are under 5 m. Sastrugi and broken stone shading do not move the ground.

## Crevasses (data/flow/500m)

From ITS_LIVE's velocities: for each 500 m sample, the velocity averaged over the cell, its gradients over
the next samples, and the surface's largest stretching rate (the strain-rate tensor's largest eigenvalue)
with its direction; floating from ITS_LIVE's floating-ice mask. The game draws crevasses across the stretch
where it passes about 0.006-0.03 a year, not on rock. 391 files, 80 MB. Where ITS_LIVE has no velocity (most
of the Beardmore Glacier; south of about 82.7 S) there is no stretch and so no crevasses; floating still comes
from the mask. ITS_LIVE also reads some motion over rock (5.9% of mostly-rock samples over 0.01 a year: a rough
measure of its noise); crevasses are never drawn on rock. At 32 m the layer would be 228 MB more for nothing
seen at the crevasses' kilometre scale, so it is baked at 500 m only.

## Blue ice (data/blue/500m)

From Hui and Scambos's map of blue ice areas (23,586 polygons): a 500 m sample is blue ice where more than half
its cell lies in one, measured as the rock's share is. 195 tiles hold some, 0.29 MB; together 231,870 km2, against
the map's own 234,549 km2 (about 1.7 % of the continent). The game draws it as bare blue ice and a step on it
ticks and scrapes; nowhere else is a step on ice. The source shapefile (72 MB) is not committed: `fetch.sh`
fetches it.

## 32 m places (REMA tile row_col)

- McMurdo Dry Valleys, Ross Island and the Royal Society Range: 17_33 17_34 17_35 18_33 18_34 18_35
- Vinson Massif and the Sentinel Range (Ellsworth Mountains): 31_18 32_18
- Beardmore Glacier and the Queen Alexandra Range (the Transantarctic front): 24_32 25_32
- Queen Maud Land's spires, Ulvetanna and Fenriskjeften: 50_33 50_34. The 32 m data reads Ulvetanna's top
  at 2,366 m; the real spire is 2,931 m, narrower than one or two 32 m cells (REMA's 2 m strips would hold it).
- The Antarctic Peninsula at the Lemaire Channel: 42_06 43_06
- The Byrd Glacier, its mouth on the Ross Ice Shelf and its trough up through the Transantarctic Mountains: 20_34 21_34 21_35
- Pine Island Glacier, its trunk and its floating tongue to the front and the open sea: 27_14 27_15 28_15
- The Heritage Range's "pyramid" peak (1,309 m in the 32 m data, 79.98 S 81.96 W), by the Patriot Hills and Union
  Glacier: 32_20. At 500 m it was a bump of two or three samples.

## Additional 32 m coverage: optional `--stream`

The default game is offline. It reads installed tiles at launch. Only with `--stream`, outside vehicle trips, additional REMA 32 m tiles are fetched when the walker comes near them (`src/stream.rs`): the
whole 100 km tile (40 to 130 MB, `https://data.pgc.umn.edu/elev/dem/setsm/REMA/mosaic/v2.0/32m/R_C/R_C_32m_v2.0.tar.gz`)
is downloaded on a thread of its own, its DEM read out of the archive as it comes, and baked there as
`crates/bake` bakes the committed ones (the same code: `antarctica_bake::fine`; the geoid and the rock outlines
are committed for it). The tile is kept in `~/.cache/gameta-data/antarctica/32m/` (`$XDG_CACHE_HOME`, or
`ANTARCTICA_DATA_FULL`) and never fetched again; `manifest.txt` there records each one: REMA id, URL, bytes and
sha256 of the download, and the tile's file. `none.txt` lists the tiles REMA has none of (open sea), asked for once.

- Order: the tile under the walker, the one 10 km ahead the way it faces, then those within 3 km. One at a time.
- Nothing waits for it: the land is the 500 m data until the tile is in, then fades into the 32 m over a second
  (the eye eases onto the new ground as it does). A new tile's edges are made to meet the tiles beside it: its east
  and north edges are theirs; their east and north edges become its (for the committed tiles, which are never
  rewritten, its west and south edges become theirs instead). By a square with no 32 m tile the 32 m data
  blends into the 500 m over 1.5 km, as before.
- Offline: the kept tiles and 500 m everywhere else. A failed fetch is said once in the corner and tried again a
  minute later.
- What is sent: plain HTTPS requests (rustls, Mozilla's roots) saying `User-Agent: gameta-antarctica`; no account,
  nothing of who plays. The map screen's "32 m downloads" setting turns it off (kept between runs; `--offline` for
  one run); "clear 32 m cache" deletes the kept tiles. Both interactive and scripted sessions require `--stream`.
- The corner mark: a thin ring that fills as the tile comes and a few dim words, top right, only while a tile is
  fetched or baked.
- Seeded: the 241 tiles the stopped whole-continent bake made on the build server (`crates/bake/bake32.sh`, 607 MB),
  stitched, with their manifest, can be copied into the cache as they are.

## Offline corridors for aircraft and overland travel

Plan before leaving. Use a straight line on the polar map (not a great circle), plus a 3 km margin on each axis, in whole 100 km tiles. Join several legs for a winding route. For example, a point near Svarthornbotnen Cirque and the longer approach to the Pole:

```sh
antarctica --corridor -71.55,12.6 -71.55,12.6
antarctica --corridor -77.6,163 -90,0
```

These commands only inspect installed coverage and estimate transfer size. The estimate is an average, not a cap. **Append `--stream` only to install**; `--offline` or disabled downloads on the map veto installation. Run with the game closed. Finish the download before starting a trip; rerun the same command after an interruption. Each tile goes through the walking stream's DEM conversion, edge stitching and manifest, one at a time. Existing tiles are skipped. No fine tile is promised over sea or where REMA reports none. Installed relief is available to vehicles without in-game downloads. To keep a separate expedition pack, set `ANTARCTICA_DATA_FULL` to the same private directory for planning, installation and play. The map's clear-cache action also clears tiles installed this way.

## Sizes

Committed: 240.7 MB (240,725,348 bytes) in 1,031 files, none over 8.4 MB (git's own compression changes little: the tiles are
already deflated).

| | files | size |
|---|---|---|
| `4km/` | 1 | 1.3 MB |
| `500m/` | 417 (all-sea tiles left out) | 47 MB |
| `32m/` | 21 | 103.3 MB |
| `names.tsv` | 1 (20,159 places) | 0.9 MB |
| `sources/rock-outcrop-v7.10.rings` | 1 (31,480 polygons) | 6.9 MB |
| `sources/egm96-south.geoid` | 1 (1440 x 161 values) | 0.93 MB |
| `flow/500m/` | 391 | 80.0 MB |
| `blue/500m/` | 195 | 0.29 MB |

What more would cost: every REMA 32 m tile with land under it is 1,531 tiles (the 500 m data says which), about
3.9 GB baked (the 241 baked so far average 2.5 MB): fetched as you walk instead (above). The 100 m
mosaic baked over the continent about 1.2 GB. The REMA sources themselves (1 km 98 MB, 500 m 331 MB, the ten
twenty 32 m tiles about 1.7 GB, as downloaded) are not committed: `crates/bake/fetch.sh` fetches them by URL.

## Citations

See `data/LICENSES.md` (and the full CC BY 4.0 text, `data/CC-BY-4.0.txt`); the game's credits button on the map shows LICENSES.md as it is.
