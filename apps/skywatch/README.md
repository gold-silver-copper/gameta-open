# SKYWATCH

Live aircraft over San Diego and the whole world, with the weather, airspace and the sky, on a globe
that morphs into any map projection. An interactive app, keyboard first, free and open source; every
source is free (some for non-commercial use only, see below) and needs no key.

```sh
cargo run --release -p demos -- skywatch                         # from the repo root (also the first card in the menu)
cargo run --release -p demos -- skywatch --home 51.47,-0.45 --fullscreen
cargo run --release -p demos -- skywatch --shots DIR 10,30,57 --size 1280x800   # the scripted tour, headless
```

## Keys
Space shows what's over you: the nearest plane over home, selected with its card (or says there is
none). Arrows move, `+`/`-` zoom, Tab the next plane, Enter follow, Esc back. `/` search (the whole world),
`O` his sky (over home now, the house log, records, rare visitors, passes, launches and planets),
`A` airport board, `L` layers (Left/Right: group), `P`/Shift+P projection, `G` globe, `H` home,
`C` chase, `K` cockpit, `R` replay, `T` TV mode, `S` settings, `[`/`]` text size, `I` the photo's
page, `F` full screen, `?` every key (and `C` there: the credits).

Everything drawn can be clicked: a plane, an airport, a weather station, a warning, an airspace, a
TFR, a quake, a fire, a buoy, a launch, a satellite, a storm, a volcano, a pilot report, an airway or
a landmark. One thing opens its card at once; when several are under the pointer a small list asks
which (a plane right under it is always taken first). Resting the pointer on something names it.
Each card says what it is in plain words, the numbers in your units, when it was issued and until
when, and whose data it is; Enter flies there, and Enter again (or `I`) opens its page (the NWS,
USGS, the FAA's TFR page, the launch webcast, Wikipedia...). From the keyboard: `W` lists everything
under the middle of the screen, `N`/Shift+N go through the things near the middle one by one, and
Enter on a row of the layer panel lists that layer's items, nearest first (Space or the row's key
turns it on or off). `M`, or a click on its title, opens or folds the one legend of the colours of
the layers that are on.

The pointer works everywhere, not only on the map: a click on a row of any list (his sky, the
airport board, search, a layer's list, Worth a look), on a layer (on or off), a tab, a settings row
(the next value, or start typing) or a key on the strip at the bottom does what its key does, and
rows light up under the pointer. On a touchpad, two fingers over a list move it and anywhere else
zoom; a pinch zooms (on a Mac: winit reports no pinch on Linux or Windows). The key strip keeps six
keys; `?` has all of them.

A plane not heard from for a minute is drawn grey and faint where it would be by now, its card says
when and by which feed it was last heard (first, in orange), and the top badge no longer says LIVE
while it is selected; it is dropped a few minutes after its last position (the slow OpenSky world
feed's planes after one and a half of its polls, so the world never empties between them). The
wind row gives the wind at the plane's own height, worked out between the two GFS model levels
round it (10 m and 925 to 200 hPa), and names them.
`V` hides the card (and shows it again) while the plane stays selected and followed: a slim line
then says what you are watching (callsign, type, altitude, speed, route); SKYWATCH remembers it.

Aircraft are drawn at their true height: on the ground they stand on their wheels on the ground
under them (the same elevation tiles the 3D terrain and the airport are built from), and in the air
their pressure altitude is corrected with the nearest airport's altimeter setting and never drawn
below the ground. The card still gives the altitude the plane reports.

## Settings
`S` in the app, saved at once to `skywatch/settings.txt` in the config directory
(`~/.config/skywatch/settings.txt` on Linux): home (click "Home is", then the map where it is; or
"Find home" and type a town's name) and its name, units (feet or metres; knots, mph or
km/h; km, miles or nautical miles; Celsius or Fahrenheit), the 12- or 24-hour clock, text size, the
layers on at start, and alerts (an emergency within a distance of home, aircraft types to watch for
near home, flights to tell when they land, launches from the coast, the chime), and the download
cache's limit (`cache_mb`, 2000 by default, 0 for none: copies the feeds have moved past go first,
then the map tiles not used for longest, then other downloads; the house log, the lookups and the
feeds' daily quotas never). Every distance follows the unit chosen, the feeds' own words too ("8 km
W of Holtville" reads in miles). Text is never smaller than 0.9 of the screen's own pixels a point,
however small the window (and twice that on a Retina screen); "Text size" scales it from there.
`contact = ...` sets
the contact sent to the APIs that ask for one (the owner's GitHub profile by default).
Optional keys from the environment: `OPENSKY_CLIENT_ID`/`OPENSKY_CLIENT_SECRET`, `ADSB_LOL_API_KEY`,
`OPENAIP_API_KEY` (airspace outside the US).

## The first start
The first start downloads the globe's pictures, the stars, the terrain and the coasts (about 130
MB); the loading screen counts the files and megabytes. Whatever cannot be downloaded (no network,
a server down) is left out: SKYWATCH opens without it, says what is still missing, and adds it when
it arrives (tried again every few seconds to a minute). A map tile that fails is tried again later
(not when its server says it has none), and a weekly or monthly file whose refresh fails keeps its
last copy, says so in the layer panel and is tried again within minutes.

## On a slower laptop
- **Picture** (`picture = auto|high|medium|low`): automatic lowers the scene's resolution a little
  at a time when frames take too long, and raises it again when there is room; when that is not
  enough it lowers the picture (the globe's and the terrain's detail, wind particles, bloom, and at
  `low` edge smoothing, MSAA, which changes at once) and settles at the level the machine can hold.
  `low` holds the lightest picture.
- **Frames a second** (`max_fps = 60|30`): 30 halves the work while anything moves.
- When nothing moves, SKYWATCH draws only as often as the fastest thing on screen needs to move half
  a pixel (a plane, the selected route's dashes, a pulsing ring): five frames a second for a still
  view, and full rate again at the first key, touch or pointer move, a fly-to, chase or cockpit.
- Only what can show is worked on: the globe's imagery and night lights are drawn for the part of the
  Earth the camera sees, and the planes far from the view are brought up to date a few at a time.
- Lightning and earthquakes are fetched only while their layer is on; adsb.fi is asked every 4 s
  close up and up to every 25 s for a wide view.

## Measuring
`SKYWATCH_PROFILE=1 demos skywatch` writes a line every 10 s to the log: frames a second, the CPU
milliseconds of each stage of a frame (and of its slowest parts and of each layer's preparation),
the slowest frame and how many took over 8 and 16 ms, draw calls a frame, the main thread's
allocations a frame (for each stage too), the GPU milliseconds of the scene and of the post passes,
the process's CPU use and busiest threads, its memory, and the kilobytes a minute from each host.

## Sources and licences
The app's credits screen (`?` then `C`) lists the same, from the code.

- Aircraft: adsb.fi open data (https://adsb.fi, personal non-commercial use), adsb.lol (ODbL), The
  OpenSky Network (non-commercial); routes adsbdb.com and hexdb.io; photos Planespotters.net (each
  credits its photographer); FAA Aircraft Registry (public domain, via Simon Willison's daily mirror);
  ICAO Doc 8643 type designators and the FAA Aircraft Characteristics Database; OpenFlights
  (airlines and routes, ODbL); OurAirports (airports, runways, frequencies, navaids; public domain).
- Aviation: FAA NAS status (delays, ground stops), FAA TFRs, FAA ADDS / NASR airspace, airways and
  waypoints (public domain), OpenAIP (CC BY-NC 4.0, optional), NOAA Aviation Weather Center (METAR,
  TAF, SIGMET/AIRMET, pilot reports, CWAs).
- Weather: NOAA GFS, HRRR and MRMS (NOAA Open Data on AWS), RainViewer, NASA GIBS / Worldview (GOES,
  Himawari, VIIRS; NOAA/CIRA GeoColor; JMA), NOAA GOES GLM lightning, NOAA National Weather Service
  (api.weather.gov), NOAA NHC and US Navy JTWC, NOAA/NESDIS HMS smoke, NIFC WFIGS fire perimeters,
  NASA FIRMS, Open-Meteo (CC BY 4.0, non-commercial), NOAA NDBC buoys and CO-OPS tides.
- Earth and space: USGS earthquakes, Washington VAAC and the Smithsonian Global Volcanism Program,
  NOAA SWPC (Kp, OVATION aurora), The Space Devs Launch Library 2, CelesTrak (and SatNOGS DB, CC
  BY-SA), GeoNames (CC BY 4.0), Wikipedia (CC BY-SA 4.0; each extract names its article).
- Map: NASA Blue Marble and Black Marble, EOX Sentinel-2 cloudless (CC BY-NC-SA 4.0), USGS The National Map (NAIP,
  public domain), Mapzen Terrarium on AWS (USGS 3DEP, SRTM, ETOPO1), Natural Earth (public domain),
  OpenStreetMap contributors (ODbL), the HYG star database v4.1 (CC BY-SA 4.0), Atkinson
  Hyperlegible (SIL Open Font License).
