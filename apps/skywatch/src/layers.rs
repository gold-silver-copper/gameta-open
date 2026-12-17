//! Every layer SKYWATCH has: its id, name, draw order, the key that turns
//! it on in the layer panel, whether it starts on, and where its data
//! comes from (for the panel's source and last update).

use engine::geo::Meta;
use skyfeeds::Source;

/// The layer panel's tabs (Left/Right), in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Aircraft,
    Airspace,
    WeatherNow,
    Forecast,
    Earth,
    Map,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Aircraft,
        Group::Airspace,
        Group::WeatherNow,
        Group::Forecast,
        Group::Earth,
        Group::Map,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Group::Aircraft => "Aircraft",
            Group::Airspace => "Airspace and navigation",
            Group::WeatherNow => "Weather now",
            Group::Forecast => "Forecast",
            Group::Earth => "Earth and space",
            Group::Map => "Map",
        }
    }
}

pub struct Def {
    pub group: Group,
    pub id: &'static str,
    pub name: &'static str,
    pub order: i32,
    pub on: bool,
    pub only_3d: bool,
    /// The live source(s) behind it; none for built-in data.
    pub sources: &'static [Source],
    /// Where built-in data comes from.
    pub credit: &'static str,
    /// One line on what it shows.
    pub what: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn d(
    group: Group,
    id: &'static str,
    name: &'static str,
    order: i32,
    on: bool,
    sources: &'static [Source],
    credit: &'static str,
    what: &'static str,
) -> Def {
    Def {
        group,
        id,
        name,
        order,
        on,
        only_3d: false,
        sources,
        credit,
        what,
    }
}

/// The keys of a group's rows in the layer panel, in order.
pub const KEYS: &str = "1234567890qwertyuiopasdfghjklzxcvbnm";

/// The layers of `g` in the panel's order (by name within the group's
/// draw order).
pub fn in_group(g: Group) -> Vec<&'static Def> {
    DEFS.iter().filter(|d| d.group == g).collect()
}

/// The layer `key` turns on in group `g`.
pub fn by_key(g: Group, key: char) -> Option<&'static Def> {
    let i = KEYS.find(key.to_ascii_lowercase())?;
    in_group(g).get(i).copied()
}

pub const AIRCRAFT_SOURCES: &[Source] = &[
    Source::AdsbFi,
    Source::AdsbLol,
    Source::OpenSkyLocal,
    Source::OpenSkyGlobal,
    Source::AdsbLolMilitary,
];

/// In draw order.
pub const DEFS: &[Def] = &[
    Def {
        only_3d: true,
        ..d(
            Group::Earth,
            "stars",
            "Stars",
            0,
            true,
            &[],
            "HYG database v4.1 (David Nash, astronexus.com), CC BY-SA 4.0",
            "the night sky, and the sky's colour close up",
        )
    },
    d(
        Group::Map,
        "imagery",
        "Imagery (Blue Marble)",
        10,
        true,
        &[],
        "NASA Blue Marble",
        "the Earth from space",
    ),
    d(
        Group::Map,
        "sentinel2",
        "Sentinel-2 close up",
        11,
        true,
        &[],
        "EOX Sentinel-2 cloudless (CC BY-NC-SA 4.0)",
        "10 m imagery when zoomed in",
    ),
    d(
        Group::Map,
        "relief",
        "Relief",
        12,
        false,
        &[],
        "Terrarium elevation (Mapzen/AWS)",
        "hill shading",
    ),
    d(
        Group::Earth,
        "night",
        "Night side and city lights",
        16,
        true,
        &[],
        "NASA Black Marble / DMSP",
        "where it is night now, and the lights",
    ),
    Def {
        only_3d: true,
        ..d(
            Group::Map,
            "terrain",
            "Terrain in 3D (chase and cockpit)",
            17,
            true,
            &[],
            "Terrarium elevation and Sentinel-2 (EOX, CC BY-NC-SA 4.0)",
            "hills and mountains under the plane's cameras",
        )
    },
    Def {
        only_3d: true,
        ..d(
            Group::Map,
            "city",
            "Downtown San Diego in 3D",
            18,
            true,
            &[],
            "OpenStreetMap buildings (ODbL)",
            "the buildings of downtown, close up",
        )
    },
    Def {
        only_3d: true,
        ..d(
            Group::WeatherNow,
            "clouds3d",
            "Clouds in 3D (chase and cockpit)",
            19,
            true,
            &[Source::CloudsInfrared],
            "",
            "clouds you fly through close up, from the infrared cloud cover",
        )
    },
    d(
        Group::WeatherNow,
        "clouds_ir",
        "Clouds now (infrared)",
        20,
        true,
        &[Source::CloudsInfrared],
        "",
        "GOES and Himawari infrared, about 20 min old",
    ),
    d(
        Group::WeatherNow,
        "clouds_tc",
        "Clouds today (true colour)",
        21,
        false,
        &[Source::CloudsTrueColour],
        "",
        "VIIRS true colour, today over yesterday",
    ),
    d(
        Group::WeatherNow,
        "radar",
        "Rain radar",
        22,
        false,
        &[Source::Mrms, Source::Radar],
        "",
        "NOAA MRMS over the US (1 km, every 2 min), RainViewer elsewhere",
    ),
    d(
        Group::Forecast,
        "pressure",
        "Pressure",
        23,
        false,
        &[Source::Winds],
        "",
        "sea-level pressure (GFS): blue low, red high",
    ),
    d(
        Group::Forecast,
        "isobars",
        "Isobars",
        24,
        false,
        &[Source::Winds],
        "",
        "lines of equal pressure every 4 hPa",
    ),
    d(
        Group::Map,
        "graticule",
        "Graticule",
        25,
        false,
        &[],
        "",
        "latitude and longitude every 10 degrees",
    ),
    d(
        Group::Forecast,
        "aurora",
        "Aurora chance",
        26,
        false,
        &[Source::Aurora],
        "",
        "NOAA SWPC OVATION: the chance of seeing an aurora overhead, next hour",
    ),
    d(
        Group::WeatherNow,
        "smoke",
        "Smoke",
        27,
        false,
        &[Source::Smoke],
        "",
        "NOAA HMS smoke drawn by analysts from satellite: light, medium, heavy",
    ),
    d(
        Group::WeatherNow,
        "nws_alerts",
        "Weather warnings",
        28,
        false,
        &[Source::NwsAlerts],
        "",
        "National Weather Service warnings and advisories: red warnings, orange watches, yellow advisories",
    ),
    Def {
        only_3d: true,
        ..d(
            Group::Earth,
            "air",
            "Atmosphere",
            29,
            true,
            &[],
            "SKYWATCH engine (Rayleigh and Mie scattering)",
            "the blue limb round the globe and haze on its day side",
        )
    },
    d(
        Group::Map,
        "coast",
        "Coastlines",
        30,
        true,
        &[],
        "Natural Earth 1:50m",
        "the shore",
    ),
    d(
        Group::Map,
        "borders",
        "Borders",
        31,
        false,
        &[],
        "Natural Earth 1:50m",
        "countries and states",
    ),
    d(
        Group::Map,
        "rivers",
        "Rivers",
        32,
        false,
        &[],
        "Natural Earth 1:50m",
        "the big rivers",
    ),
    d(
        Group::Earth,
        "wildfires",
        "Wildfire perimeters",
        33,
        false,
        &[Source::Wildfires],
        "",
        "the edges of the large US wildfires burning now (NIFC)",
    ),
    d(
        Group::Airspace,
        "hazards",
        "SIGMET / AIRMET areas",
        34,
        false,
        &[Source::Hazards],
        "",
        "turbulence, icing, storms and ash areas",
    ),
    d(
        Group::Forecast,
        "storms",
        "Hurricanes and typhoons",
        35,
        false,
        &[Source::Tropical],
        "",
        "active storms with their forecast cones and tracks (NHC, JTWC)",
    ),
    d(
        Group::Airspace,
        "airspace",
        "Airspace",
        36,
        false,
        &[Source::FaaAirspace, Source::OpenAip],
        "",
        "Class B (blue), C (magenta), D (light blue) and restricted or military areas (red, orange)",
    ),
    d(
        Group::Airspace,
        "tfrs",
        "Flight restrictions (TFRs)",
        37,
        false,
        &[Source::Tfrs],
        "",
        "temporary flight restrictions: VIP visits, fires, stadiums, space launches",
    ),
    d(
        Group::Airspace,
        "cwas",
        "Centre weather advisories",
        38,
        false,
        &[Source::PilotReports],
        "",
        "short-notice warnings from the air traffic centres",
    ),
    d(
        Group::Airspace,
        "airways",
        "Airways",
        39,
        false,
        &[Source::Navigation],
        "",
        "the published routes between beacons (Victor low, Jet high)",
    ),
    d(
        Group::Forecast,
        "wind_jet",
        "Winds at jet level",
        40,
        false,
        &[Source::Winds],
        "",
        "250 hPa (about 34,000 ft), GFS",
    ),
    d(
        Group::Forecast,
        "wind_sfc",
        "Winds at the surface",
        41,
        false,
        &[Source::Winds],
        "",
        "10 m above the ground, GFS",
    ),
    d(
        Group::WeatherNow,
        "buoys",
        "Buoys",
        43,
        false,
        &[Source::Buoys],
        "",
        "NOAA buoys at sea: wind, waves and water temperature",
    ),
    d(
        Group::WeatherNow,
        "metars",
        "Airport weather (METAR)",
        44,
        false,
        &[Source::Metars],
        "",
        "green VFR, blue MVFR, red IFR, magenta LIFR",
    ),
    d(
        Group::Airspace,
        "navaids",
        "Radio beacons",
        45,
        false,
        &[Source::Navigation],
        "",
        "VORs and NDBs, with their frequencies",
    ),
    d(
        Group::WeatherNow,
        "lightning",
        "Lightning",
        46,
        false,
        &[Source::Lightning],
        "",
        "GOES lightning flashes, last 15 min",
    ),
    d(
        Group::Airspace,
        "pireps",
        "Pilot reports",
        47,
        false,
        &[Source::PilotReports],
        "",
        "turbulence and icing pilots met in the last two hours (yellow light, orange moderate, red severe)",
    ),
    d(
        Group::Earth,
        "quakes",
        "Earthquakes",
        48,
        false,
        &[Source::Quakes],
        "",
        "USGS, the last day",
    ),
    d(
        Group::Earth,
        "fires",
        "Fires",
        49,
        false,
        &[Source::Fires],
        "",
        "NASA FIRMS hot spots, the last day",
    ),
    d(
        Group::Airspace,
        "airports",
        "Airports",
        50,
        true,
        &[Source::Airports],
        "",
        "airports near the view, runways close up",
    ),
    d(
        Group::Earth,
        "volcanoes",
        "Volcanoes and ash",
        51,
        false,
        &[Source::Volcanoes],
        "",
        "this week's active volcanoes and the ash clouds forecast round them",
    ),
    d(
        Group::Earth,
        "satellites",
        "ISS and Starlink",
        52,
        false,
        &[Source::Satellites],
        "",
        "the ISS with its path, and Starlink",
    ),
    d(
        Group::Earth,
        "launches",
        "Rocket launches",
        53,
        true,
        &[Source::Launches],
        "",
        "the next launches from the pads near home, with the way they fly",
    ),
    d(
        Group::Earth,
        "landmarks",
        "Landmarks (Wikipedia)",
        54,
        false,
        &[Source::Wikipedia],
        "",
        "places with a Wikipedia article near the middle of the view, when zoomed in",
    ),
    d(
        Group::Aircraft,
        "trails",
        "Trails",
        58,
        true,
        &[Source::AdsbFi, Source::AdsbLol],
        "",
        "where each plane near the view has been",
    ),
    d(
        Group::Aircraft,
        "path",
        "Selected flight path",
        59,
        true,
        &[Source::Lookups],
        "",
        "the trail flown and the way to its destination",
    ),
    d(
        Group::Aircraft,
        "aircraft",
        "Aircraft",
        60,
        true,
        AIRCRAFT_SOURCES,
        "",
        "every tracked aircraft, coloured by altitude",
    ),
    d(
        Group::Aircraft,
        "world",
        "Rare and military, worldwide",
        61,
        false,
        &[Source::WorldWatch],
        "",
        "emergencies, military, rare types, privacy-listed aircraft the whole world over",
    ),
    d(
        Group::Aircraft,
        "alerts",
        "Alerts",
        62,
        true,
        AIRCRAFT_SOURCES,
        "",
        "emergency squawks pulse red; military ringed",
    ),
];

pub fn def(id: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.id == id)
}

pub fn meta(d: &Def) -> Meta {
    let m = Meta::new(d.id, d.name, d.order);
    if d.only_3d { m.only_3d() } else { m }
}

/// Every layer, on as `start` says (the saved start set), else as each
/// layer's own default.
pub fn registry(start: Option<&[String]>) -> engine::geo::Layers {
    let mut l = engine::geo::Layers::new();
    for d in DEFS {
        let on = start.map_or(d.on, |s| s.iter().any(|x| x == d.id));
        l.add(meta(d), on);
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_has_its_own_key_and_id() {
        for (i, a) in DEFS.iter().enumerate() {
            for b in DEFS.iter().skip(i + 1) {
                assert_ne!(a.id, b.id);
            }
        }
        for g in Group::ALL {
            assert!(in_group(g).len() <= KEYS.len(), "{}", g.name());
            for (i, d) in in_group(g).iter().enumerate() {
                let k = KEYS.chars().nth(i).unwrap_or(' ');
                assert_eq!(by_key(g, k).map(|x| x.id), Some(d.id));
            }
        }
        assert!(
            DEFS.windows(2)
                .all(|w| w.first().map(|a| a.order) < w.get(1).map(|b| b.order))
        );
    }
}
