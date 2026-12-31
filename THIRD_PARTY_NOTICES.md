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

- **The strategy games' kit (`engine/board/fonts/`)**:
  Atkinson Hyperlegible as above (`OFL-Atkinson.txt`), and STIX Two Text, Copyright 2001-2021 The STIX Fonts Project Authors, cut down to Latin, Greek and Cyrillic; SIL Open Font License 1.1 (`OFL-STIX.txt`).

## Bundled & Runtime Data Sources

- **The strategy games' Earth (`engine/board/data/`)**:
  `earth.bin` is made from Natural Earth 1:50m vectors (public domain; naturalearthdata.com). `elevation.png` is made from Mapzen's Terrarium terrain tiles (AWS Terrain Tiles), whose required attribution is (github.com/tilezen/joerd, docs/attribution.md):
  - ArcticDEM terrain data DEM(s) were created from DigitalGlobe, Inc., imagery and funded under National Science Foundation awards 1043681, 1559691, and 1542736;
  - Australia terrain data © Commonwealth of Australia (Geoscience Australia) 2017;
  - Austria terrain data © offene Daten Österreichs – Digitales Geländemodell (DGM) Österreich;
  - Canada terrain data contains information licensed under the Open Government Licence – Canada;
  - Europe terrain data produced using Copernicus data and information funded by the European Union - EU-DEM layers;
  - Global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration;
  - Mexico terrain data source: INEGI, Continental relief, 2016;
  - New Zealand terrain data Copyright 2011 Crown copyright (c) Land Information New Zealand and the New Zealand Government (All rights reserved);
  - Norway terrain data © Kartverket;
  - United Kingdom terrain data © Environment Agency copyright and/or database right 2015. All rights reserved;
  - United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data courtesy of the U.S. Geological Survey.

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
