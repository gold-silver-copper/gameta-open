# Third-Party Notices and Data Licences

The source code in this repository is dual-licensed under **MIT OR Apache-2.0** (see `LICENSE-MIT` and `LICENSE-APACHE`).
Bundled assets, third-party algorithm ports, recorded parser test fixtures, and runtime public data feeds remain under their respective licences and terms:

## Code & Font Attributions

- **Audio DSP (`audio/dsp/src/chorus.rs`, `audio/dsp/src/machine.rs`)**:
  Includes ports inspired by Mutable Instruments DSP algorithms by Emilie Gillet (MIT Licence; full notices retained in source headers).
- **Audio FM Engine (`audio/instruments/src/rack/fm.rs`)**:
  Includes FM architecture inspired by Dexed / Music Synthesizer for Android, Copyright 2016–2025 Pascal Gauthier and Copyright 2012 Google Inc. (Apache Licence 2.0; full notice retained in source header).
- **Atkinson Hyperlegible Font (`apps/skywatch/assets/AtkinsonHyperlegible-*.ttf`)**:
  Braille Institute of America, SIL Open Font License 1.1 (`apps/skywatch/assets/OFL.txt`).
- **Chinese typefaces (`games/chinarl/fonts/*.ttf`)**:
  Noto Serif SC, Noto Sans SC, LXGW WenKai, Ma Shan Zheng, ZCOOL XiaoWei, ZCOOL QingKe HuangYou and Fusion Pixel, cut down to the game's characters and renamed, SIL Open Font License 1.1 (`games/chinarl/fonts/OFL.txt`).

## Bundled & Runtime Data Sources

- **Antarctica (`games/antarctica/data/LICENSES.md`)**:
  REMA elevation tiles, Antarctic Digital Database, SCAR Composite Gazetteer and BedMachine Antarctica (CC BY 4.0 / open scientific licences — see `games/antarctica/data/LICENSES.md` and `games/antarctica/data/CC-BY-4.0.txt`).
- **Atlas Universe (`apps/universe/`)**:
  OpenStax textbooks (CC BY-NC-SA 4.0), Wikipedia (CC BY-SA 4.0), Wikidata (CC0). The compiled pack and corpus text retain their source licences; Atlas Universe is strictly non-commercial.
- **SKYWATCH & Demos (`apps/skywatch/`, `apps/skyfeeds/`, `demos/`)**:
  Runtime live feeds and test fixtures come from public providers, several of which are **non-commercial only**:
  - Aircraft & aviation: adsb.fi (personal, non-commercial), adsb.lol (ODbL), The OpenSky Network (non-commercial & research), OpenFlights (ODbL), OurAirports (public domain), FAA NASR/ADDS/TFR/Registry (US public domain), ICAO Doc 8643, OpenAIP (CC BY-NC 4.0, optional), Planespotters.net (crediting photographers).
  - Weather, earth & space: NOAA (GFS, HRRR, MRMS, NWS, NHC, NDBC, CO-OPS, SWPC, AWC — US public domain), NASA (Blue Marble, Black Marble, GIBS, FIRMS — NASA open data), USGS (earthquakes, NAIP, 3DEP — public domain), Open-Meteo (CC BY 4.0, non-commercial), RainViewer, CelesTrak, SatNOGS DB (CC BY-SA), The Space Devs Launch Library 2, GeoNames (CC BY 4.0), Wikipedia (CC BY-SA 4.0).
  - Map & catalogue data: OpenStreetMap contributors (ODbL), EOX Sentinel-2 cloudless (CC BY-NC-SA 4.0), Mapzen Terrarium / AWS Terrain Tiles, Natural Earth (public domain), HydroRIVERS / HydroSHEDS (attribution required), TeleGeography Submarine Cable Map (CC BY-NC-SA 3.0), HYG star database v4.1 (CC BY-SA 4.0), Argo GDAC (CC BY 4.0).

See each application's `README.md` (and SKYWATCH's in-app credits screen) for full source-by-source citations.
