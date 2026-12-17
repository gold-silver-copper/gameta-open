# The data in this folder: sources, licences, citations

Everything here was baked by `games/antarctica/crates/bake` from the datasets below (downloaded by
`crates/bake/fetch.sh`). Each is redistributed under its own licence; the citations are the ones each
provider asks for.

## Heights: REMA (4km/, 500m/, 32m/, and the 32 m tiles the game fetches as you walk)

The Reference Elevation Model of Antarctica, mosaic version 2.0 (1 km and 500 m `filled_cop30`, 32 m tiles),
Polar Geospatial Center, University of Minnesota, and the Byrd Polar and Climate Research Center, Ohio State
University. Licence: Creative Commons Attribution 4.0 International (CC BY 4.0), per the dataset's terms of use on
Harvard Dataverse. Changed here: resampled to this game's grid, heights converted from the WGS 84 ellipsoid to the
EGM96 geoid, quantised to 10 cm, and the 32 m tiles' voids filled from the 500 m mosaic. The game fetches REMA's
other 32 m tiles from the Polar Geospatial Center's public host as the walker nears them, bakes them the same way
on the player's machine, and keeps them there (not redistributed).

- Howat, I., et al., 2022, "The Reference Elevation Model of Antarctica - Mosaics, Version 2",
  https://doi.org/10.7910/DVN/EBW8UC, Harvard Dataverse, V1, accessed 2026-11-11.
- Howat, I. M., Porter, C., Smith, B. E., Noh, M.-J., and Morin, P., The Reference Elevation Model of
  Antarctica, The Cryosphere, 13, 665-674, https://doi.org/10.5194/tc-13-665-2019, 2019.
- Acknowledgement (required): DEMs provided by the Byrd Polar and Climate Research Center and the Polar
  Geospatial Center under NSF-OPP awards 1043681, 1542736, 1543501, 1559691, 1810976, and 2129685.
  Geospatial support for this work provided by the Polar Geospatial Center under NSF-OPP awards 1043681,
  1559691, 2129685, and 2434541.
- The 1 km and 500 m `filled_cop30` mosaics fill REMA's no-data south of 88 S with the Copernicus GLO-30 DEM:
  produced using Copernicus WorldDEM-30 (c) DLR e.V. 2010-2014 and (c) Airbus Defence and Space GmbH 2014-2018
  provided under COPERNICUS by the European Union and ESA; all rights reserved.

## Geoid: EGM96 (sources/egm96-south.geoid)

Earth Gravitational Model 1996, 15-minute grid, National Geospatial-Intelligence Agency (NGA), as distributed by
PROJ (cdn.proj.org, `us_nga_egm96_15.tif`). A work of the US Government: public domain. Changed here: the rows
from 50 S to the Pole, kept so the game can bake the 32 m tiles it fetches.

## Rock: SCAR Antarctic Digital Database (sources/rock-outcrop-v7.10.rings, and the rock share in every tile)

Gerrish, L., Fretwell, P., & Cooper, P. (2024). Medium resolution vector polygons of Antarctic rock outcrop
(Version 7.10) [Data set]. NERC EDS UK Polar Data Centre. https://doi.org/10.5285/4b179c31-9515-49f2-9859-542f4f0b0854
Data from the SCAR Antarctic Digital Database. Licence: CC BY 4.0. Changed here: converted to a compact binary of
rings and rasterised as the share of each cell that is rock.

## Names: SCAR Composite Gazetteer of Antarctica (names.tsv)

Secretariat, SCAR (1992, updated 2024). Composite Gazetteer of Antarctica, Scientific Committee on Antarctic
Research. Australian Antarctic Data Centre, https://data.aad.gov.au/aadc/gaz/scar/ . Licence: CC BY 4.0.
Changed here: one row per feature (of the names countries gave it, an English-language gazetteer's, else one in plain letters; the position that entry's own, unless it gives only whole degrees, then the finest another country gave), with its position, height and kind.

## Ice flow: ITS_LIVE (flow/500m)

Gardner, A. S., Greene, C. A., Kennedy, J. H., Fahnestock, M. A., Liukis, M., López, L. A., Lei, Y.,
Scambos, T. A., and Dehecq, A. (2024). MEaSUREs ITS_LIVE Regional Glacier and Ice Sheet Surface Velocities,
Version 2. NASA National Snow and Ice Data Center DAAC. https://doi.org/10.5067/JQ6337239C96
The Antarctic 120 m mosaic (2014-2022), from the public AWS bucket its-live-data; licence: CC0 1.0 (AWS Open
Data registry), no rights reserved; the CC0 1.0 legal text is in CC0-1.0.txt beside this file. Changed here: averaged to 500 m cells, turned into the surface's largest
stretching rate and its direction, and the floating-ice mask sampled at each cell.

## Blue ice: Hui and Scambos (blue/500m)

Hui, F., and Scambos, T. (2023). Distribution of blue ice areas in Antarctica derived from Landsat ETM+ and
Modis images. U.S. Antarctic Program (USAP) Data Center. https://doi.org/10.15784/601742
Hui, F., Ci, T., Cheng, X., Scambos, T. A., Liu, Y., Zhang, Y., Chi, Z., Huang, H., Wang, X., Wang, F., Zhao, C.,
and Jin, Z. (2014). Mapping blue-ice areas in Antarctica using ETM+ and MODIS data. Annals of Glaciology
55(66), 129-137. https://doi.org/10.3189/2014AoG66A069
Licence: CC BY 4.0. Taken from Quantarctica 3 (Norwegian Polar Institute), which serves the map as it is.
Changed here: each 500 m sample is blue ice where more than half its cell lies in a mapped area.

## Licence text

CC BY 4.0: the full text is in CC-BY-4.0.txt beside this file (https://creativecommons.org/licenses/by/4.0/legalcode). You may share and adapt the data for any
purpose, giving appropriate credit, linking the licence and saying what was changed (as above).
