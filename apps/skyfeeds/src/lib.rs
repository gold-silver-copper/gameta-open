//! SKYWATCH's live data, with no graphics: every source polled on its own
//! background thread, as often as its terms allow, into shared state a
//! frame reads without waiting on the network (an `Arc` clone under a
//! lock no poller holds while fetching).
//!
//! ```no_run
//! use skyfeeds::{Config, Feeds, geo::LatLon};
//! let feeds = Feeds::start(Config::from_env());
//! feeds.set_view(LatLon::new(32.72, -117.16), 120.0);
//! // Each frame:
//! let now = skyfeeds::net::now();
//! for o in feeds.overhead(30.0, now).iter().take(5) {
//!     println!("{}", o.describe());
//! }
//! for s in feeds.status() {
//!     println!("{:<20} {:?}", s.source.name(), s.state);
//! }
//! ```
//!
//! Sources, their cadence and terms are listed by [`Source`]. Everything
//! fetched is cached under the data root ([`net::data_root`]), and the
//! cache's file times pace the polls across restarts; the metered sources
//! (OpenSky, adsb.lol) also keep a ledger of what they spent in the last
//! day, so no restart or view change can overspend them.

pub mod air;
pub mod aircraft;
pub mod astro;
pub mod below;
pub mod board;
pub mod earth;
pub mod geo;
pub mod gfs;
pub mod glm;
pub mod grib;
pub mod hrrr;
pub mod imagery;
pub mod kml;
pub mod launches;
pub mod lookup;
pub mod mrms;
pub mod net;
pub mod nws;
pub mod openmeteo;
pub mod orbit;
pub mod passes;
pub mod photo;
pub mod planets;
pub mod reference;
pub mod satview;
pub mod sea;
pub mod smoke;
pub mod space;
pub mod traffic;
pub mod tropical;
pub mod volcano;
pub mod words;
pub mod world;
pub mod wx;
pub mod zip;

use aircraft::Aircraft;
use geo::LatLon;
use imagery::{Clouds, Radar, Rgba};
use lookup::{AircraftInfo, Answer, Lookups, Route};
use net::{Cache, Fail, now};
use orbit::Satellite;
use reference::{Airline, Airlines, Airports};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::Duration;
use traffic::{Interest, Overhead, Traffic};
use wx::{Hazard, Metar, Taf};

// ---------------------------------------------------------------- sources

/// Every source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    /// OpenSky, the whole world.
    OpenSkyGlobal,
    /// OpenSky, a box round the view.
    OpenSkyLocal,
    /// OpenSky's track of one aircraft, on request.
    OpenSkyTracks,
    /// adsb.lol, a circle round the view.
    AdsbLol,
    /// adsb.lol's military aircraft, the whole world.
    AdsbLolMilitary,
    /// adsb.fi's open data, a circle round the view: the fast one (every
    /// few seconds, no key).
    AdsbFi,
    /// adsbdb and hexdb.io: type, registration, owner, route.
    Lookups,
    /// Planespotters.net photos, on request (needs a contact, `Config::contact`).
    Photos,
    /// OurAirports.
    Airports,
    /// OpenFlights.
    Airlines,
    /// Every METAR (aviationweather.gov's cache file).
    Metars,
    /// TAFs round the view.
    Tafs,
    /// SIGMETs, G-AIRMETs, international SIGMETs.
    Hazards,
    /// RainViewer's radar frames (and the tiles asked for).
    Radar,
    /// GIBS geostationary infrared.
    CloudsInfrared,
    /// GIBS VIIRS true colour.
    CloudsTrueColour,
    /// NOAA GFS winds and pressure.
    Winds,
    /// GOES GLM lightning.
    Lightning,
    /// USGS.
    Quakes,
    /// NASA FIRMS.
    Fires,
    /// CelesTrak (SatNOGS when it refuses).
    Satellites,
    /// adsb.fi and adsb.lol, the whole world: emergencies, military,
    /// LADD, PIA, rare types, and searches.
    WorldWatch,
    /// FAA NAS status: ground stops, delays, closures, runways in use.
    NasStatus,
    /// FAA temporary flight restrictions.
    Tfrs,
    /// FAA Class B/C/D and special-use airspace round the view.
    FaaAirspace,
    /// OpenAIP airspace outside the US (needs `OPENAIP_API_KEY`).
    OpenAip,
    /// FAA airways and waypoints; OurAirports beacons and frequencies.
    Navigation,
    /// AWC pilot and airliner reports, centre weather advisories.
    PilotReports,
    /// The FAA aircraft registry, on request.
    Registry,
    /// ICAO type designators and the FAA's aircraft characteristics.
    AircraftTypes,
    /// OpenFlights routes; hexdb.io routes on request.
    StaticRoutes,
    /// The aircraft passing over home, logged.
    HouseLog,
    // Weather, earth and space (`earth`).
    NwsAlerts,
    NwsForecasts,
    Tropical,
    Smoke,
    Wildfires,
    OpenMeteo,
    Buoys,
    Tides,
    Volcanoes,
    Places,
    Wikipedia,
    SatView,
    SpaceWeather,
    Aurora,
    Launches,
    Passes,
    Hrrr,
    Mrms,
}

impl Source {
    pub const ALL: [Source; 50] = [
        Source::OpenSkyGlobal,
        Source::OpenSkyLocal,
        Source::OpenSkyTracks,
        Source::AdsbLol,
        Source::AdsbLolMilitary,
        Source::AdsbFi,
        Source::Lookups,
        Source::Photos,
        Source::Airports,
        Source::Airlines,
        Source::Metars,
        Source::Tafs,
        Source::Hazards,
        Source::Radar,
        Source::CloudsInfrared,
        Source::CloudsTrueColour,
        Source::Winds,
        Source::Lightning,
        Source::Quakes,
        Source::Fires,
        Source::Satellites,
        Source::WorldWatch,
        Source::NasStatus,
        Source::Tfrs,
        Source::FaaAirspace,
        Source::OpenAip,
        Source::Navigation,
        Source::PilotReports,
        Source::Registry,
        Source::AircraftTypes,
        Source::StaticRoutes,
        Source::HouseLog,
        Source::NwsAlerts,
        Source::NwsForecasts,
        Source::Tropical,
        Source::Smoke,
        Source::Wildfires,
        Source::OpenMeteo,
        Source::Buoys,
        Source::Tides,
        Source::Volcanoes,
        Source::Places,
        Source::Wikipedia,
        Source::SatView,
        Source::SpaceWeather,
        Source::Aurora,
        Source::Launches,
        Source::Passes,
        Source::Hrrr,
        Source::Mrms,
    ];

    /// Polled only while something shows it ([`Feeds::want`]): the
    /// heavy or busy sources nothing else reads.
    pub fn on_demand(self) -> bool {
        matches!(self, Source::Lightning | Source::Quakes)
    }

    pub fn name(self) -> &'static str {
        match self {
            Source::OpenSkyGlobal => "OpenSky (world)",
            Source::OpenSkyLocal => "OpenSky (view)",
            Source::OpenSkyTracks => "OpenSky tracks",
            Source::AdsbLol => "adsb.lol (view)",
            Source::AdsbLolMilitary => "adsb.lol (military)",
            Source::AdsbFi => "adsb.fi (view)",
            Source::Lookups => "adsbdb / hexdb",
            Source::Photos => "Planespotters photos",
            Source::Airports => "OurAirports",
            Source::Airlines => "OpenFlights airlines",
            Source::Metars => "METARs",
            Source::Tafs => "TAFs",
            Source::Hazards => "SIGMETs / AIRMETs",
            Source::Radar => "RainViewer radar",
            Source::CloudsInfrared => "GIBS infrared",
            Source::CloudsTrueColour => "GIBS true colour",
            Source::Winds => "NOAA GFS",
            Source::Lightning => "GOES lightning",
            Source::Quakes => "USGS quakes",
            Source::Fires => "NASA FIRMS",
            Source::Satellites => "CelesTrak",
            Source::WorldWatch => "adsb.fi / adsb.lol (world)",
            Source::NasStatus => "FAA NAS status",
            Source::Tfrs => "FAA TFRs",
            Source::FaaAirspace => "FAA airspace",
            Source::OpenAip => "OpenAIP airspace",
            Source::Navigation => "Airways and beacons",
            Source::PilotReports => "Pilot reports",
            Source::Registry => "FAA registry",
            Source::AircraftTypes => "Aircraft types",
            Source::StaticRoutes => "OpenFlights / hexdb routes",
            Source::HouseLog => "House log",
            Source::NwsAlerts => "NWS alerts",
            Source::NwsForecasts => "NWS forecasts",
            Source::Tropical => "NHC / JTWC storms",
            Source::Smoke => "NOAA HMS smoke",
            Source::Wildfires => "NIFC fire perimeters",
            Source::OpenMeteo => "Open-Meteo",
            Source::Buoys => "NDBC buoys",
            Source::Tides => "NOAA tides",
            Source::Volcanoes => "VAAC / GVP volcanoes",
            Source::Places => "GeoNames places",
            Source::Wikipedia => "Wikipedia nearby",
            Source::SatView => "GOES / Himawari view",
            Source::SpaceWeather => "NOAA SWPC",
            Source::Aurora => "OVATION aurora",
            Source::Launches => "Launch Library 2",
            Source::Passes => "Visible passes",
            Source::Hrrr => "NOAA HRRR",
            Source::Mrms => "NOAA MRMS radar",
        }
    }

    /// Whose data it is, under what terms.
    pub fn credit(self) -> &'static str {
        match self {
            Source::OpenSkyGlobal | Source::OpenSkyLocal | Source::OpenSkyTracks => {
                "The OpenSky Network, opensky-network.org (non-commercial use)"
            }
            Source::AdsbLol | Source::AdsbLolMilitary => "adsb.lol, ODbL",
            // Its terms: personal, non-commercial use; credit adsb.fi and
            // link to its home page.
            Source::AdsbFi => "adsb.fi open data, https://adsb.fi (personal, non-commercial use)",
            Source::Lookups => "adsbdb.com (routes by David Taylor and Jim Mason), hexdb.io",
            Source::Photos => "Planespotters.net; each photo credits its photographer",
            Source::Airports => "OurAirports, public domain",
            Source::Airlines => "OpenFlights, ODbL",
            Source::Metars | Source::Tafs | Source::Hazards => "NOAA Aviation Weather Center",
            Source::Radar => "RainViewer",
            Source::CloudsInfrared | Source::CloudsTrueColour => "NASA GIBS / Worldview",
            Source::Winds => "NOAA GFS (NOAA Open Data on AWS)",
            Source::Lightning => "NOAA GOES GLM (NOAA Open Data on AWS)",
            Source::Quakes => "USGS",
            Source::Fires => "NASA FIRMS",
            Source::Satellites => "CelesTrak; SatNOGS DB (CC BY-SA)",
            Source::WorldWatch => {
                "adsb.fi open data, https://adsb.fi (personal, non-commercial use); adsb.lol, ODbL"
            }
            Source::NasStatus => "FAA Air Traffic Control System Command Center, nasstatus.faa.gov",
            Source::Tfrs => "FAA, tfr.faa.gov",
            Source::FaaAirspace => "FAA Aeronautical Data Delivery Service (NASR), public domain",
            Source::OpenAip => "OpenAIP, openaip.net (CC BY-NC 4.0)",
            Source::Navigation => "FAA ADDS (NASR), public domain; OurAirports, public domain",
            Source::PilotReports => "NOAA Aviation Weather Center",
            Source::Registry => {
                "FAA Aircraft Registry (public domain), via Simon Willison's daily mirror"
            }
            Source::AircraftTypes => {
                "ICAO Doc 8643 aircraft type designators; FAA Aircraft Characteristics Database"
            }
            Source::StaticRoutes => "OpenFlights routes (ODbL); hexdb.io",
            Source::HouseLog => "Your own log, kept on this computer",
            Source::NwsAlerts | Source::NwsForecasts => {
                "NOAA National Weather Service, api.weather.gov"
            }
            Source::Tropical => {
                "NOAA National Hurricane Center; US Navy Joint Typhoon Warning Center"
            }
            Source::Smoke => "NOAA/NESDIS Hazard Mapping System",
            Source::Wildfires => "National Interagency Fire Center, WFIGS open data",
            Source::OpenMeteo => "Open-Meteo.com, CC BY 4.0 (non-commercial use)",
            Source::Buoys => "NOAA National Data Buoy Center",
            Source::Tides => "NOAA CO-OPS Tides and Currents",
            Source::Volcanoes => {
                "Washington VAAC (NOAA); Smithsonian Global Volcanism Program / USGS"
            }
            Source::Places => "GeoNames, CC BY 4.0",
            Source::Wikipedia => "Wikipedia, CC BY-SA 4.0",
            Source::SatView => "NASA GIBS; NOAA/NESDIS, CIRA GeoColor; JMA Himawari",
            Source::SpaceWeather | Source::Aurora => space::CREDIT,
            Source::Launches => launches::CREDIT,
            Source::Passes => "Computed from CelesTrak's elements",
            Source::Hrrr => hrrr::CREDIT,
            Source::Mrms => mrms::CREDIT,
        }
    }
}

/// How a source is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Not answered yet.
    Waiting,
    Live,
    /// Its data is older than it should be.
    Stale,
    /// Its last try failed and what it has (if anything) is stale.
    Offline,
    /// It said "too many requests", or its daily budget is spent.
    RateLimited,
    /// Turned off.
    Off,
}

/// A source's state for the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub source: Source,
    pub state: State,
    /// When its data was last refreshed (Unix seconds).
    pub updated: Option<f64>,
    pub tried: Option<f64>,
    /// When it will next be asked.
    pub next: Option<f64>,
    /// How many things it holds (aircraft, stations, flashes...).
    pub items: usize,
    /// Why it failed, or how it is paced.
    pub note: String,
}

#[derive(Clone, Debug)]
struct Book {
    enabled: bool,
    /// Not wanted now ([`Source::on_demand`] until [`Feeds::want`]).
    asleep: bool,
    updated: Option<f64>,
    tried: Option<f64>,
    failed: Option<Fail>,
    limited_until: f64,
    next: f64,
    items: usize,
    /// Stale once older than this, seconds.
    stale_after: f64,
    note: String,
    /// This try's refresh failed and the last copy was served instead
    /// ([`Hub::fresh_or_old`]): tried again soon, not a whole period on.
    old: Option<Fail>,
    /// The note says the last copy is being served (cleared once a
    /// refresh works).
    serving_old: bool,
}

impl Book {
    /// A try of `s` at `t` that published `g`: next due a period on, or
    /// soon if it served its last copy because the refresh failed.
    fn worked(&mut self, s: Source, g: Got, t: f64, every: f64) {
        self.items = g.items;
        self.updated = Some(g.updated);
        self.failed = None;
        self.next = t + every;
        if let Some(f) = self.old.take() {
            eprintln!("skyfeeds: {}: {f} (kept its last copy)", s.name());
            self.note = format!("kept its last copy: the refresh failed ({f})");
            self.serving_old = true;
            self.next = t + retry_wait(&f, every);
        } else if self.serving_old {
            self.note.clear();
            self.serving_old = false;
        }
    }

    fn state(&self, now: f64) -> State {
        if !self.enabled || self.asleep {
            return State::Off;
        }
        if self.limited_until > now {
            return State::RateLimited;
        }
        let stale = self.updated.is_none_or(|u| now - u > self.stale_after);
        match (&self.failed, self.updated) {
            (Some(Fail::RateLimited { .. }), _) => State::RateLimited,
            (Some(_), _) if stale => State::Offline,
            (_, None) => State::Waiting,
            _ if stale => State::Stale,
            _ => State::Live,
        }
    }
}

// ---------------------------------------------------------------- config

/// What to fetch and how.
#[derive(Clone, Debug)]
pub struct Config {
    pub cache: Cache,
    /// Where "overhead" is measured from.
    pub home: LatLon,
    /// The view the local feeds follow, and its radius (nautical miles,
    /// at most 250).
    pub centre: LatLon,
    pub radius_nm: f64,
    /// OpenSky OAuth client credentials (`OPENSKY_CLIENT_ID`,
    /// `OPENSKY_CLIENT_SECRET`): ten times the daily credits.
    pub opensky: Option<(String, String)>,
    /// adsb.lol API key (`ADSB_LOL_API_KEY`) and its daily request quota
    /// (`ADSB_LOL_DAILY`; 500 without a key or with a free one).
    pub adsblol_key: Option<String>,
    pub adsblol_daily: f64,
    /// How long trails are kept, seconds.
    pub history: f64,
    /// Width of the cloud images (height half of it).
    pub cloud_width: u32,
    /// The sources to run.
    pub sources: Vec<Source>,
    /// Lightning kept this long, seconds.
    pub lightning_window: f64,
    /// A contact URL or email for the User-Agent (`SKYWATCH_CONTACT`),
    /// which Planespotters requires: photos are off without it.
    pub contact: Option<String>,
    /// OpenAIP's free API key (`OPENAIP_API_KEY`): airspace outside the
    /// US; off without it.
    pub openaip_key: Option<String>,
    /// The house log's circle round home, km.
    pub house_radius_km: f64,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            cache: Cache::default_dir(),
            home: geo::SAN_DIEGO,
            centre: geo::SAN_DIEGO,
            radius_nm: 120.0,
            opensky: None,
            adsblol_key: None,
            adsblol_daily: 500.0,
            history: 3.0 * 3600.0,
            cloud_width: 2048,
            sources: Source::ALL.to_vec(),
            lightning_window: 15.0 * 60.0,
            contact: None,
            openaip_key: None,
            house_radius_km: 8.0,
        }
    }
}

impl Config {
    /// The defaults, with keys and the data root from the environment.
    pub fn from_env() -> Config {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Config {
            opensky: env("OPENSKY_CLIENT_ID").zip(env("OPENSKY_CLIENT_SECRET")),
            adsblol_key: env("ADSB_LOL_API_KEY"),
            adsblol_daily: env("ADSB_LOL_DAILY")
                .and_then(|d| d.parse().ok())
                .unwrap_or(500.0),
            contact: env("SKYWATCH_CONTACT"),
            openaip_key: env("OPENAIP_API_KEY"),
            ..Config::default()
        }
    }
}

// ---------------------------------------------------------------- pacing

/// What a metered source spent in the last day, kept in the cache so a
/// restart remembers.
#[derive(Debug, Default)]
struct Ledger {
    name: String,
    spent: VecDeque<(f64, f64)>,
}

impl Ledger {
    fn load(cache: &Cache, name: &str) -> Ledger {
        let mut l = Ledger {
            name: format!("quota/{name}.txt"),
            spent: VecDeque::new(),
        };
        if let Some((b, _)) = cache.read(&l.name) {
            for line in String::from_utf8_lossy(&b).lines() {
                if let Some((t, c)) = line.split_once(' ')
                    && let (Ok(t), Ok(c)) = (t.parse(), c.parse())
                {
                    l.spent.push_back((t, c));
                }
            }
        }
        l
    }

    fn day(&mut self, now: f64) -> f64 {
        while self.spent.front().is_some_and(|(t, _)| *t < now - 86_400.0) {
            self.spent.pop_front();
        }
        self.spent.iter().map(|(_, c)| c).sum()
    }

    fn spend(&mut self, cache: &Cache, now: f64, cost: f64) {
        self.spent.push_back((now, cost));
        self.day(now);
        let text: String = self
            .spent
            .iter()
            .map(|(t, c)| format!("{t:.0} {c}\n"))
            .collect();
        if let Err(e) = cache.write(&self.name, text.as_bytes()) {
            eprintln!("skyfeeds: {e}");
        }
    }
}

/// OpenSky's credits a day: anonymous, and with credentials.
const OPENSKY_ANON: f64 = 400.0;
const OPENSKY_AUTH: f64 = 4000.0;
const OPENSKY_TOKEN: &str =
    "https://auth.opensky-network.org/auth/realms/opensky-network/protocol/openid-connect/token";
const OPENSKY_STATES: &str = "https://opensky-network.org/api/states/all";
const OPENSKY_TRACKS: &str = "https://opensky-network.org/api/tracks/all";
const ADSBLOL: &str = "https://api.adsb.lol";
const ADSBFI: &str = "https://opendata.adsb.fi/api/v3";
/// adsb.fi allows one request a second; this asks a quarter as often
/// (close up; see [`adsbfi_every`]).
const ADSBFI_EVERY: f64 = 4.0;

/// Seconds between adsb.fi's answers for a view of `radius_nm`: every 4 s
/// to 40 nm, then a second for each 10 nm more, at most 25 s. A jet takes
/// that long to cross a few pixels of so wide a view, and dead reckoning
/// carries it in between.
pub fn adsbfi_every(radius_nm: f64) -> f64 {
    (radius_nm / 10.0).clamp(ADSBFI_EVERY, 25.0)
}

/// The OpenSky box round `c`: at most 25 square degrees (one credit).
pub fn opensky_box(c: LatLon) -> (f64, f64, f64, f64) {
    let cos = c.lat.to_radians().cos().max(0.2);
    let h = 2.5 * cos.sqrt();
    let w = h / cos;
    (
        (c.lat - h).max(-90.0),
        (c.lon - w).max(-180.0),
        (c.lat + h).min(90.0),
        (c.lon + w).min(180.0),
    )
}

// ---------------------------------------------------------------- the hub

/// A value pollers replace whole.
struct Slot<T>(RwLock<Option<Arc<T>>>);

impl<T> Slot<T> {
    fn new() -> Slot<T> {
        Slot(RwLock::new(None))
    }
    fn get(&self) -> Option<Arc<T>> {
        self.0.read().ok().and_then(|g| g.clone())
    }
    fn set(&self, v: T) {
        if let Ok(mut g) = self.0.write() {
            *g = Some(Arc::new(v));
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct View {
    centre: LatLon,
    radius_nm: f64,
    home: LatLon,
}

/// Radar tiles: those fetched, and those asked for.
#[derive(Default)]
struct Tiles {
    have: HashMap<String, Option<Arc<Rgba>>>,
    order: VecDeque<String>,
    queue: VecDeque<String>,
}
const MAX_TILES: usize = 160;

struct Hub {
    cfg: Config,
    books: Mutex<HashMap<Source, Book>>,
    view: Mutex<View>,
    traffic: RwLock<Arc<Traffic>>,
    lookups: Mutex<Lookups>,
    photos: Mutex<photo::Photos>,
    trails: Mutex<VecDeque<u32>>,
    airports: Slot<Airports>,
    airlines: Slot<Airlines>,
    metars: Slot<Vec<Metar>>,
    tafs: Slot<Vec<Taf>>,
    hazards: Slot<Vec<Hazard>>,
    radar: Slot<Radar>,
    tiles: Mutex<Tiles>,
    clouds_ir: Slot<Clouds>,
    clouds_true: Slot<Clouds>,
    winds: Slot<gfs::Gfs>,
    lightning: Slot<Vec<glm::Flash>>,
    quakes: Slot<Vec<world::Quake>>,
    fires: Slot<Vec<world::Fire>>,
    satellites: Slot<Vec<Satellite>>,
    air: air::Air,
    earth: earth::Store,
}

/// One successful poll: how many things, and the data's time.
struct Got {
    items: usize,
    updated: f64,
}

impl Hub {
    fn book<R>(&self, s: Source, f: impl FnOnce(&mut Book) -> R) -> Option<R> {
        let mut g = self.books.lock().ok()?;
        g.get_mut(&s).map(f)
    }

    fn view(&self) -> View {
        self.view.lock().map(|v| *v).unwrap_or(View {
            centre: self.cfg.centre,
            radius_nm: self.cfg.radius_nm,
            home: self.cfg.home,
        })
    }

    fn due(&self, s: Source, t: f64) -> bool {
        self.book(s, |b| {
            b.enabled && !b.asleep && t >= b.next && t >= b.limited_until
        })
        .unwrap_or(false)
    }

    fn note(&self, s: Source, note: String) {
        self.book(s, |b| b.note = note);
    }

    /// Records a try's outcome and when to try next (`every` seconds on;
    /// adsb.fi's view by its radius: a wide view's planes move less on
    /// screen between answers).
    fn done(&self, s: Source, r: Result<Got, Fail>, every: f64) {
        let t = now();
        let every = match s {
            Source::AdsbFi => adsbfi_every(self.view().radius_nm),
            _ => every,
        };
        self.book(s, |b| {
            b.tried = Some(t);
            match r {
                Ok(g) => b.worked(s, g, t, every),
                Err(f) => {
                    eprintln!("skyfeeds: {}: {f}", s.name());
                    let wait = retry_wait(&f, every);
                    if matches!(f, Fail::RateLimited { .. }) {
                        b.limited_until = t + wait;
                    }
                    b.note = f.to_string();
                    b.failed = Some(f);
                    b.next = t + wait;
                }
            }
        });
    }

    /// `name` from the cache if younger than `every`, else fetched; when
    /// the fetch fails, the last copy if there is one, and the source is
    /// tried again soon with the failure in its note (not counted as a
    /// refresh that worked).
    fn fresh_or_old(
        &self,
        src: Source,
        name: &str,
        every: f64,
        fetch: impl FnOnce() -> Result<Vec<u8>, Fail>,
    ) -> Result<(Vec<u8>, f64), Fail> {
        match self.cfg.cache.fresh(name, every, fetch) {
            Ok(x) => Ok(x),
            Err(e) => {
                let old = self.cfg.cache.read(name).ok_or_else(|| e.clone())?;
                self.served_old(src, e);
                Ok(old)
            }
        }
    }

    /// `name` is missing from the cache or older than `every`.
    fn out_of_date(&self, name: &str, every: f64) -> bool {
        self.cfg
            .cache
            .written(name)
            .is_none_or(|t| now() - t > every)
    }

    /// `src` served its last copy this try because `f` failed.
    fn served_old(&self, src: Source, f: Fail) {
        self.book(src, |b| b.old = Some(f));
    }

    /// Asks the source to poll soon (the view moved), no sooner than
    /// `gap` seconds after its last try.
    fn kick(&self, s: Source, gap: f64) {
        self.book(s, |b| {
            let soon = b.tried.map_or(0.0, |t| t + gap);
            b.next = b.next.min(soon.max(now()));
        });
    }

    fn merge(&self, reports: &[Aircraft], hold: f64) {
        let t = now();
        let mut next = self
            .traffic
            .read()
            .map(|g| (**g).clone())
            .unwrap_or_default();
        next.apply(reports, t, hold, self.cfg.history);
        next.expire(t);
        if let Ok(mut g) = self.traffic.write() {
            *g = Arc::new(next);
        }
    }
}

/// How long after failure `f` a source polled every `every` seconds is
/// tried again.
fn retry_wait(f: &Fail, every: f64) -> f64 {
    match f {
        Fail::RateLimited { retry } => retry.unwrap_or(every.max(300.0)).clamp(60.0, 6.0 * 3600.0),
        // A block (CelesTrak's lasts two hours after the asking stops):
        // back right off.
        Fail::Refused(_) => every.max(2.0 * 3600.0),
        // Not sooner than 30 s: adsb.fi counts failed requests towards a
        // block.
        _ => every.clamp(30.0, 300.0),
    }
}

/// `name` from the cache if younger than `every`, else fetched; when the
/// fetch fails and nothing is published yet, the stale cached copy is
/// published anyway (and the failure still reported).
fn cached<T>(
    hub: &Hub,
    src: Source,
    name: &str,
    every: f64,
    fetch: impl FnOnce() -> Result<Vec<u8>, Fail>,
    parse: impl Fn(&[u8]) -> Result<T, String>,
    publish: impl Fn(&Hub, T, f64) -> usize,
) -> Result<Got, Fail> {
    let have = hub.book(src, |b| b.updated.is_some()).unwrap_or(false);
    match hub.cfg.cache.fresh(name, every, fetch) {
        Ok((b, at)) => {
            let v = parse(&b)?;
            Ok(Got {
                items: publish(hub, v, at),
                updated: at,
            })
        }
        Err(f) => {
            if !have
                && let Some((b, at)) = hub.cfg.cache.read(name)
                && let Ok(v) = parse(&b)
            {
                let n = publish(hub, v, at);
                hub.book(src, |b| {
                    b.items = n;
                    b.updated = Some(at);
                });
            }
            Err(f)
        }
    }
}

/// Runs `step` whenever `s` is due, until the hub is dropped.
fn run(
    w: Weak<Hub>,
    s: Source,
    every: f64,
    mut step: impl FnMut(&Hub) -> Result<Got, Fail> + Send + 'static,
) {
    let spawned = std::thread::Builder::new()
        .name(format!("skyfeeds {}", s.name()))
        .spawn(move || {
            loop {
                let Some(hub) = w.upgrade() else { return };
                if hub.due(s, now()) {
                    let r = step(&hub);
                    hub.done(s, r, every);
                }
                drop(hub);
                std::thread::sleep(Duration::from_millis(250));
            }
        });
    if let Err(e) = spawned {
        eprintln!("skyfeeds: cannot start {}: {e}", s.name());
    }
}

// ---------------------------------------------------------------- the feeds

/// The live feeds. Dropping it stops every poller (within a second).
pub struct Feeds {
    hub: Arc<Hub>,
}

impl Feeds {
    /// Starts every source in `cfg.sources` polling.
    pub fn start(cfg: Config) -> Feeds {
        let t = now();
        let anon = cfg.opensky.is_none();
        let os_daily = if anon { OPENSKY_ANON } else { OPENSKY_AUTH };
        // OpenSky: 45% of the credits to the world (4 a call), 50% to the
        // view's box (1 a call). adsb.lol: an hourly military list, the rest
        // to the view.
        let os_global = 86_400.0 * 4.0 / (os_daily * 0.45);
        let os_local = 86_400.0 / (os_daily * 0.5);
        let lol_mil = 3600.0;
        let lol_point = (86_400.0
            / ((cfg.adsblol_daily - 24.0 - air::world::LOL_DAILY).max(10.0) * 0.9))
            .max(5.0);
        let every: HashMap<Source, f64> = [
            (Source::OpenSkyGlobal, os_global),
            (Source::OpenSkyLocal, os_local),
            (Source::OpenSkyTracks, 30.0),
            (Source::AdsbLol, lol_point),
            (Source::AdsbLolMilitary, lol_mil),
            (Source::AdsbFi, ADSBFI_EVERY),
            (Source::Lookups, 1.5),
            (Source::Photos, PHOTO_EVERY),
            (Source::Airports, reference::EVERY),
            (Source::Airlines, reference::EVERY),
            (Source::Metars, 600.0),
            (Source::Tafs, 1800.0),
            (Source::Hazards, 900.0),
            (Source::Radar, 300.0),
            (Source::CloudsInfrared, 1200.0),
            (Source::CloudsTrueColour, 3.0 * 3600.0),
            (Source::Winds, 1800.0),
            (Source::Lightning, 60.0),
            (Source::Quakes, 60.0),
            (Source::Fires, 3600.0),
            (Source::Satellites, 6.0 * 3600.0),
        ]
        .into_iter()
        .chain(earth::every())
        .collect();
        let pace = |s: Source| every.get(&s).copied().or(air::every(s)).unwrap_or(600.0);
        let books = Source::ALL
            .iter()
            .map(|&s| {
                let note = match s {
                    Source::OpenSkyGlobal | Source::OpenSkyLocal => {
                        format!("{} credits a day; every {:.0} s", os_daily, pace(s))
                    }
                    Source::AdsbLol | Source::AdsbLolMilitary => format!(
                        "{} requests a day; every {:.0} s",
                        cfg.adsblol_daily,
                        pace(s)
                    ),
                    Source::OpenAip if cfg.openaip_key.is_none() => {
                        "off: no key (a free one from openaip.net, as OPENAIP_API_KEY)".to_string()
                    }
                    Source::Photos if cfg.contact.is_none() => {
                        "off: no contact (set SKYWATCH_CONTACT to a URL or email: Planespotters asks for one)"
                            .to_string()
                    }
                    _ => format!("every {:.1} s", pace(s)).replace(".0 s", " s"),
                };
                let stale_after = match s {
                    Source::OpenSkyTracks | Source::Lookups | Source::Photos => f64::INFINITY,
                    Source::Registry | Source::AircraftTypes => f64::INFINITY,
                    s if earth::on_request(s) => f64::INFINITY,
                    s if let Some(a) = earth::stale_after(s) => a,
                    // Its time is the model cycle's: one every six hours,
                    // out three and a half hours after.
                    Source::Winds => 12.0 * 3600.0,
                    // Its time is the newest frame's.
                    Source::Radar => 1800.0,
                    _ => pace(s) * 3.0 + 120.0,
                };
                (
                    s,
                    Book {
                        enabled: cfg.sources.contains(&s)
                            && (s != Source::Photos || cfg.contact.is_some())
                            && (s != Source::OpenAip || cfg.openaip_key.is_some()),
                        asleep: s.on_demand(),
                        updated: None,
                        tried: None,
                        failed: None,
                        limited_until: 0.0,
                        next: t,
                        items: 0,
                        stale_after,
                        note,
                        old: None,
                        serving_old: false,
                    },
                )
            })
            .collect();
        let mut lookups = Lookups::default();
        if let Some((b, _)) = cfg.cache.read("lookups.jsonl")
            && let Some(live) = lookups.load_live(&String::from_utf8_lossy(&b), now())
            && let Err(e) = cfg.cache.write("lookups.jsonl", live.as_bytes())
        {
            eprintln!("skyfeeds: lookups.jsonl: {e}");
        }
        let hub = Arc::new(Hub {
            view: Mutex::new(View {
                centre: cfg.centre,
                radius_nm: cfg.radius_nm.clamp(1.0, 250.0),
                home: cfg.home,
            }),
            cfg,
            books: Mutex::new(books),
            traffic: RwLock::new(Arc::new(Traffic::default())),
            lookups: Mutex::new(lookups),
            photos: Mutex::new(photo::Photos::default()),
            trails: Mutex::new(VecDeque::new()),
            airports: Slot::new(),
            airlines: Slot::new(),
            metars: Slot::new(),
            tafs: Slot::new(),
            hazards: Slot::new(),
            radar: Slot::new(),
            tiles: Mutex::new(Tiles::default()),
            clouds_ir: Slot::new(),
            clouds_true: Slot::new(),
            winds: Slot::new(),
            lightning: Slot::new(),
            quakes: Slot::new(),
            fires: Slot::new(),
            satellites: Slot::new(),
            air: air::Air::new(),
            earth: earth::Store::default(),
        });
        let w = Arc::downgrade(&hub);
        start_aircraft(
            &w,
            &hub,
            pace(Source::OpenSkyGlobal),
            pace(Source::OpenSkyLocal),
            pace(Source::AdsbLol),
            lol_mil,
        );
        start_lookups(&w);
        start_photos(&w);
        start_reference(&w);
        start_weather(&w, &hub);
        start_world(&w);
        air::start(&w, &hub);
        earth::start(&w, &hub.cfg.cache);
        Feeds { hub }
    }

    /// Follows the view: the local feeds poll round `centre` within
    /// `radius_nm` (at most 250), asked again soon when it moves far.
    pub fn set_view(&self, centre: LatLon, radius_nm: f64) {
        let moved = self.hub.view.lock().map(|mut v| {
            // Moved off, or zoomed well in (answers come more often).
            let far = geo::distance(v.centre, centre) > v.radius_nm * geo::NM / 2.0
                || radius_nm < v.radius_nm * 0.6;
            v.centre = centre;
            v.radius_nm = radius_nm.clamp(1.0, 250.0);
            far
        });
        if moved.unwrap_or(false) {
            self.hub.kick(Source::AdsbLol, 30.0);
            self.hub.kick(Source::AdsbFi, 2.0);
            self.hub.kick(Source::OpenSkyLocal, 60.0);
            self.hub.kick(Source::Tafs, 120.0);
            earth::moved(&self.hub);
        }
    }

    /// Wakes an on-demand source (polled soon) or puts it to sleep.
    pub fn want(&self, s: Source, wanted: bool) {
        self.hub.book(s, |b| {
            if b.asleep == wanted {
                b.asleep = !wanted;
                if wanted {
                    b.next = b.next.min(now());
                }
            }
        });
    }

    pub fn set_home(&self, home: LatLon) {
        if let Ok(mut v) = self.hub.view.lock() {
            v.home = home;
        }
    }

    pub fn home(&self) -> LatLon {
        self.hub.view().home
    }

    /// Every source's state, in [`Source::ALL`]'s order.
    pub fn status(&self) -> Vec<Status> {
        let t = now();
        let Ok(g) = self.hub.books.lock() else {
            return Vec::new();
        };
        Source::ALL
            .iter()
            .filter_map(|s| {
                let b = g.get(s)?;
                Some(Status {
                    source: *s,
                    state: b.state(t),
                    updated: b.updated,
                    tried: b.tried,
                    next: b.enabled.then_some(b.next.max(b.limited_until)),
                    items: b.items,
                    note: b.note.clone(),
                })
            })
            .collect()
    }

    /// Every aircraft known: call `track.at(t)` for where to draw each.
    pub fn traffic(&self) -> Arc<Traffic> {
        self.hub
            .traffic
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// The aircraft within `radius_km` of home, nearest first.
    pub fn overhead(&self, radius_km: f64, t: f64) -> Vec<Overhead> {
        self.traffic().overhead(self.home(), radius_km * 1000.0, t)
    }

    /// The interesting aircraft within `radius_km` of `centre`, best first.
    pub fn interesting(&self, centre: LatLon, radius_km: f64, t: f64) -> Vec<Interest> {
        let l = self.hub.lookups.lock().ok();
        self.traffic()
            .interesting(centre, radius_km * 1000.0, t, |h| {
                l.as_ref().and_then(|l| l.aircraft_known(h))
            })
    }

    /// Type, registration and owner of `hex` (looked up in the
    /// background on first ask).
    pub fn aircraft_info(&self, hex: u32) -> Answer<AircraftInfo> {
        self.hub
            .lookups
            .lock()
            .map(|mut l| l.aircraft(hex, now()))
            .unwrap_or(Answer::Pending)
    }

    /// The route `callsign` flies (looked up in the background).
    pub fn route(&self, callsign: &str) -> Answer<Route> {
        self.hub
            .lookups
            .lock()
            .map(|mut l| l.route(callsign, now()))
            .unwrap_or(Answer::Pending)
    }

    /// `hex`'s photo, fetched in the background on first ask. Call it every
    /// frame the photo is shown: one not asked for in
    /// [`photo::SHOWN_FOR`] seconds is dropped (Planespotters' terms).
    /// Show `credit` next to it and open `link` when it is clicked.
    pub fn photo(&self, hex: u32) -> Answer<photo::Photo> {
        if self.hub.cfg.contact.is_none() {
            return Answer::Unknown;
        }
        self.hub
            .photos
            .lock()
            .map(|mut p| p.get(hex, now()))
            .unwrap_or(Answer::Pending)
    }

    /// The board of the airport `code` (ICAO, IATA or ident): the aircraft
    /// within `radius_km` coming to it, leaving it and on the ground at it,
    /// and its METAR and TAF. Routes are looked up in the background, so
    /// it fills in over the first minutes (`board.pending`). None until
    /// the airports are in, or for an unknown code.
    pub fn board(&self, code: &str, radius_km: f64) -> Option<board::Board> {
        let airports = self.airports()?;
        let a = airports.get(code)?;
        let t = now();
        let traffic = self.traffic();
        let mut b = {
            let mut l = self.hub.lookups.lock().ok()?;
            board::board(a, &traffic, t, radius_km * 1000.0, |c| l.route(c, t))
        };
        let codes: Vec<&str> = a
            .icao
            .iter()
            .map(String::as_str)
            .chain([a.ident.as_str()])
            .collect();
        let here = |s: &str| codes.iter().any(|c| c.eq_ignore_ascii_case(s));
        b.metar = self.metars().and_then(|m| {
            m.iter()
                .filter(|m| here(&m.station) && t - m.time < 3.0 * 3600.0)
                .max_by(|x, y| x.time.total_cmp(&y.time))
                .cloned()
        });
        b.taf = self
            .tafs()
            .and_then(|v| v.iter().find(|x| here(&x.station)).cloned());
        Some(b)
    }

    /// The airline flying `callsign`.
    pub fn airline(&self, callsign: &str) -> Option<Airline> {
        self.hub.airlines.get()?.of_callsign(callsign).cloned()
    }

    /// Fetches OpenSky's track of `hex` into its trail (one at a time,
    /// within the tracks budget).
    pub fn request_trail(&self, hex: u32) {
        if let Ok(mut q) = self.hub.trails.lock()
            && !q.contains(&hex)
        {
            q.push_back(hex);
            q.truncate(16);
        }
    }

    pub fn airports(&self) -> Option<Arc<Airports>> {
        self.hub.airports.get()
    }
    pub fn metars(&self) -> Option<Arc<Vec<Metar>>> {
        self.hub.metars.get()
    }

    /// The nearest METAR to `p` observed in the last three hours, and its
    /// distance (metres).
    pub fn nearest_metar(&self, p: LatLon) -> Option<(Metar, f64)> {
        let m = self.metars()?;
        wx::nearest_metar(&m, p, now(), 3.0 * 3600.0).map(|(m, d)| (m.clone(), d))
    }

    pub fn tafs(&self) -> Option<Arc<Vec<Taf>>> {
        self.hub.tafs.get()
    }
    pub fn hazards(&self) -> Option<Arc<Vec<Hazard>>> {
        self.hub.hazards.get()
    }
    pub fn radar(&self) -> Option<Arc<Radar>> {
        self.hub.radar.get()
    }

    /// Radar tile (`z`, `x`, `y`) of frame `frame` if fetched; else asked
    /// for, and none for now.
    pub fn radar_tile(&self, frame: usize, z: u32, x: u32, y: u32) -> Option<Arc<Rgba>> {
        let url = self.radar()?.tile_url(frame, z, x, y)?;
        let mut t = self.hub.tiles.lock().ok()?;
        if let Some(have) = t.have.get(&url) {
            return have.clone();
        }
        if !t.queue.contains(&url) {
            t.queue.push_front(url);
            t.queue.truncate(64);
        }
        None
    }

    pub fn clouds_infrared(&self) -> Option<Arc<Clouds>> {
        self.hub.clouds_ir.get()
    }
    pub fn clouds_true_colour(&self) -> Option<Arc<Clouds>> {
        self.hub.clouds_true.get()
    }
    pub fn winds(&self) -> Option<Arc<gfs::Gfs>> {
        self.hub.winds.get()
    }
    pub fn lightning(&self) -> Option<Arc<Vec<glm::Flash>>> {
        self.hub.lightning.get()
    }
    pub fn quakes(&self) -> Option<Arc<Vec<world::Quake>>> {
        self.hub.quakes.get()
    }
    pub fn fires(&self) -> Option<Arc<Vec<world::Fire>>> {
        self.hub.fires.get()
    }
    pub fn satellites(&self) -> Option<Arc<Vec<Satellite>>> {
        self.hub.satellites.get()
    }

    /// The ISS, if its elements are in.
    pub fn iss(&self, t: f64) -> Option<orbit::Fix> {
        self.satellites()?
            .iter()
            .find(|s| s.norad == orbit::ISS)?
            .at(t)
    }

    /// Waits up to `secs` for every running source's first answer (or
    /// failure); for command-line tools, never a frame.
    pub fn wait_first(&self, secs: f64) {
        let t0 = now();
        while now() - t0 < secs {
            let pending = self.status().iter().any(|s| {
                s.state == State::Waiting
                    && s.tried.is_none()
                    && !matches!(s.source, Source::OpenSkyTracks | Source::Lookups)
            });
            if !pending {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

// ---------------------------------------------------------------- aircraft

fn opensky_token(id: &str, secret: &str) -> Result<(String, f64), Fail> {
    let body = net::post_form(
        OPENSKY_TOKEN,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", id),
            ("client_secret", secret),
        ],
    )?;
    let v: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| Fail::Parse(format!("opensky token: {e}")))?;
    let token = v
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .ok_or(Fail::Parse("opensky token: none".into()))?;
    let life = v
        .get("expires_in")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(1800.0);
    Ok((token.to_string(), now() + life - 60.0))
}

/// OpenSky's bearer token, kept between calls.
#[derive(Default)]
struct Token(Option<(String, f64)>);

impl Token {
    fn header(&mut self, cfg: &Config) -> Result<Option<String>, Fail> {
        let Some((id, secret)) = &cfg.opensky else {
            return Ok(None);
        };
        if self.0.as_ref().is_none_or(|t| t.1 < now()) {
            self.0 = Some(opensky_token(id, secret)?);
        }
        Ok(self.0.as_ref().map(|t| format!("Bearer {}", t.0)))
    }
}

/// A metered GET: refused out loud when the day's budget is spent.
fn metered(
    hub: &Hub,
    ledger: &Mutex<Ledger>,
    budget: f64,
    cost: f64,
    url: &str,
    headers: &[(&str, &str)],
) -> Result<Vec<u8>, Fail> {
    let t = now();
    {
        let mut l = ledger.lock().map_err(|_| Fail::Net("ledger".into()))?;
        let spent = l.day(t);
        if spent + cost > budget {
            let wait = l
                .spent
                .front()
                .map_or(3600.0, |(s, _)| s + 86_400.0 - t)
                .max(60.0);
            return Err(Fail::RateLimited { retry: Some(wait) });
        }
        l.spend(&hub.cfg.cache, t, cost);
    }
    net::get(url, headers)
}

fn start_aircraft(
    w: &Weak<Hub>,
    hub: &Hub,
    os_global: f64,
    os_local: f64,
    lol_point: f64,
    lol_mil: f64,
) {
    let cache = &hub.cfg.cache;
    let os_daily = if hub.cfg.opensky.is_none() {
        OPENSKY_ANON
    } else {
        OPENSKY_AUTH
    };
    let os_ledger = Arc::new(Mutex::new(Ledger::load(cache, "opensky-states")));
    let tr_ledger = Arc::new(Mutex::new(Ledger::load(cache, "opensky-tracks")));
    let lol_ledger = Arc::new(Mutex::new(Ledger::load(cache, "adsblol")));
    let lol_budget = hub.cfg.adsblol_daily * 0.95;
    let token = Arc::new(Mutex::new(Token::default()));

    let opensky = |name: &'static str, cost: f64, every: f64, local: bool| {
        let (l, tk) = (os_ledger.clone(), token.clone());
        move |hub: &Hub| -> Result<Got, Fail> {
            let url = if local {
                let (a, b, c, d) = opensky_box(hub.view().centre);
                format!(
                    "{OPENSKY_STATES}?lamin={a:.3}&lomin={b:.3}&lamax={c:.3}&lomax={d:.3}&extended=1"
                )
            } else {
                format!("{OPENSKY_STATES}?extended=1")
            };
            let auth = tk
                .lock()
                .map_err(|_| Fail::Net("token".into()))?
                .header(&hub.cfg)?;
            let h: Vec<(&str, &str)> = auth
                .as_deref()
                .map(|a| ("Authorization", a))
                .into_iter()
                .collect();
            let b = hub
                .cfg
                .cache
                .fresh(name, every - 1.0, || {
                    metered(hub, &l, os_daily * 0.98, cost, &url, &h)
                })?
                .0;
            let (time, list) = aircraft::parse_opensky(&b)?;
            hub.merge(&list, traffic::hold(every));
            Ok(Got {
                items: list.len(),
                updated: time,
            })
        }
    };
    run(
        w.clone(),
        Source::OpenSkyGlobal,
        os_global,
        opensky("aircraft/opensky-world.json", 4.0, os_global, false),
    );
    run(
        w.clone(),
        Source::OpenSkyLocal,
        os_local,
        opensky("aircraft/opensky-view.json", 1.0, os_local, true),
    );

    let lol = |name: &'static str, every: f64, military: bool| {
        let l = lol_ledger.clone();
        move |hub: &Hub| -> Result<Got, Fail> {
            let url = if military {
                format!("{ADSBLOL}/v2/mil")
            } else {
                let v = hub.view();
                format!(
                    "{ADSBLOL}/v2/point/{:.4}/{:.4}/{:.0}",
                    v.centre.lat, v.centre.lon, v.radius_nm
                )
            };
            let key = hub.cfg.adsblol_key.clone();
            let h: Vec<(&str, &str)> = key
                .as_deref()
                .map(|k| ("x-api-key", k))
                .into_iter()
                .collect();
            let b = hub
                .cfg
                .cache
                .fresh(name, every - 1.0, || {
                    metered(hub, &l, lol_budget, 1.0, &url, &h)
                })?
                .0;
            let (time, list) = aircraft::parse_readsb(&b, aircraft::Origin::AdsbLol)?;
            hub.merge(&list, traffic::hold(every));
            Ok(Got {
                items: list.len(),
                updated: time,
            })
        }
    };
    run(
        w.clone(),
        Source::AdsbLol,
        lol_point,
        lol("aircraft/adsblol-view.json", lol_point, false),
    );
    run(
        w.clone(),
        Source::AdsbLolMilitary,
        lol_mil,
        lol("aircraft/adsblol-mil.json", lol_mil, true),
    );

    // adsb.fi: no daily quota, one request a second at most; the cache
    // file's time keeps restarts from asking sooner.
    run(w.clone(), Source::AdsbFi, ADSBFI_EVERY, |hub: &Hub| {
        let v = hub.view();
        let url = format!(
            "{ADSBFI}/lat/{:.4}/lon/{:.4}/dist/{:.0}",
            v.centre.lat, v.centre.lon, v.radius_nm
        );
        let b = hub
            .cfg
            .cache
            .fresh("aircraft/adsbfi-view.json", ADSBFI_EVERY - 1.0, || {
                air::world::adsbfi_turn();
                net::get(&url, &[])
            })?
            .0;
        let (time, list) = aircraft::parse_readsb(&b, aircraft::Origin::AdsbFi)?;
        hub.merge(&list, traffic::hold(ADSBFI_EVERY));
        Ok(Got {
            items: list.len(),
            updated: time,
        })
    });

    // Tracks on request: polled every 30 s, quiet unless asked.
    let tk = token.clone();
    run(w.clone(), Source::OpenSkyTracks, 30.0, move |hub: &Hub| {
        let Some(hex) = hub.trails.lock().ok().and_then(|mut q| q.pop_front()) else {
            return Ok(Got {
                items: hub.book(Source::OpenSkyTracks, |b| b.items).unwrap_or(0),
                updated: hub
                    .book(Source::OpenSkyTracks, |b| b.updated)
                    .flatten()
                    .unwrap_or(now()),
            });
        };
        let auth = tk
            .lock()
            .map_err(|_| Fail::Net("token".into()))?
            .header(&hub.cfg)?;
        let h: Vec<(&str, &str)> = auth
            .as_deref()
            .map(|a| ("Authorization", a))
            .into_iter()
            .collect();
        let url = format!("{OPENSKY_TRACKS}?icao24={hex:06x}&time=0");
        let b = match metered(hub, &tr_ledger, os_daily * 0.95, 4.0, &url, &h) {
            Err(Fail::Http(404, _)) => {
                return Ok(Got {
                    items: 0,
                    updated: now(),
                });
            }
            r => r?,
        };
        let (hex, path) = aircraft::parse_opensky_track(&b)?;
        let mut next = hub
            .traffic
            .read()
            .map(|g| (**g).clone())
            .unwrap_or_default();
        next.add_trail(hex, &path);
        if let Ok(mut g) = hub.traffic.write() {
            *g = Arc::new(next);
        }
        Ok(Got {
            items: path.len(),
            updated: now(),
        })
    });
}

/// Photos: one at a time, a request every two seconds at most.
const PHOTO_EVERY: f64 = 2.0;

fn start_photos(w: &Weak<Hub>) {
    run(w.clone(), Source::Photos, PHOTO_EVERY, |hub: &Hub| {
        let t = now();
        let (hex, held) = match hub.photos.lock() {
            Ok(mut p) => {
                p.sweep(t);
                (p.queue.pop_front(), p.len())
            }
            Err(_) => (None, 0),
        };
        let Some(hex) = hex else {
            return Ok(Got {
                items: held,
                updated: t,
            });
        };
        let contact = hub.cfg.contact.as_deref().unwrap_or("");
        let ua = format!("{} (+{contact})", net::USER_AGENT);
        let h = [("User-Agent", ua.as_str())];
        let json = hub
            .cfg
            .cache
            .fresh(&format!("photos/{hex:06x}.json"), photo::JSON_LIFE, || {
                net::get(&format!("{}/{hex:06x}", photo::API), &h)
            })?
            .0;
        // The image is fetched here, by the app that shows it, and kept
        // only in memory.
        let answer = match photo::parse(&json)? {
            Some((thumb, link, who)) => photo::known(net::get(&thumb, &h)?, link, &who),
            None => Answer::Unknown,
        };
        if let Ok(mut p) = hub.photos.lock() {
            p.answer(hex, now(), answer);
        }
        Ok(Got {
            items: held + 1,
            updated: now(),
        })
    });
}

fn start_lookups(w: &Weak<Hub>) {
    run(w.clone(), Source::Lookups, 1.5, |hub: &Hub| {
        let ask = hub
            .lookups
            .lock()
            .ok()
            .and_then(|mut l| l.queue.pop_front());
        let count = |hub: &Hub| hub.book(Source::Lookups, |b| b.items).unwrap_or(0);
        let Some(ask) = ask else {
            return Ok(Got {
                items: count(hub),
                updated: now(),
            });
        };
        let v = lookup::fetch(&ask)?;
        let t = now();
        if let Ok(mut l) = hub.lookups.lock() {
            l.answer(&ask, t, &v);
        }
        let line = Lookups::line(&ask, t, &v);
        let path = hub.cfg.cache.path("lookups.jsonl");
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = f.write_all(line.as_bytes());
        }
        Ok(Got {
            items: count(hub) + 1,
            updated: t,
        })
    });
}

fn start_reference(w: &Weak<Hub>) {
    run(
        w.clone(),
        Source::Airports,
        reference::EVERY,
        |hub: &Hub| {
            let have = hub.airports.get().is_some();
            let (a, at) = hub.fresh_or_old(
                Source::Airports,
                "reference/airports.csv",
                reference::EVERY,
                || net::get(reference::AIRPORTS, &[]),
            )?;
            let (r, _) = hub.fresh_or_old(
                Source::Airports,
                "reference/runways.csv",
                reference::EVERY,
                || net::get(reference::RUNWAYS, &[]),
            )?;
            if have && now() - at > 60.0 {
                // Unchanged since it was read.
                return Ok(Got {
                    items: hub.airports.get().map_or(0, |a| a.list.len()),
                    updated: at,
                });
            }
            let parsed = reference::parse_airports(&a, &r)?;
            let n = parsed.list.len();
            hub.airports.set(parsed);
            Ok(Got {
                items: n,
                updated: at,
            })
        },
    );
    run(
        w.clone(),
        Source::Airlines,
        reference::EVERY,
        |hub: &Hub| {
            cached(
                hub,
                Source::Airlines,
                "reference/airlines.dat",
                reference::EVERY,
                || net::get(reference::AIRLINES, &[]),
                reference::parse_airlines,
                |hub, v, _| {
                    let n = v.by_icao.len();
                    hub.airlines.set(v);
                    n
                },
            )
        },
    );
}

// ---------------------------------------------------------------- weather

fn start_weather(w: &Weak<Hub>, hub: &Hub) {
    run(w.clone(), Source::Metars, 600.0, |hub: &Hub| {
        cached(
            hub,
            Source::Metars,
            "weather/metars.cache.csv.gz",
            599.0,
            || net::get(wx::METARS, &[]),
            |b| wx::parse_metars(&net::gunzip(b)?),
            |hub, v, _| {
                let n = v.len();
                hub.metars.set(v);
                n
            },
        )
    });
    run(w.clone(), Source::Tafs, 1800.0, |hub: &Hub| {
        let c = hub.view().centre;
        let url = format!(
            "{}/taf?bbox={:.2},{:.2},{:.2},{:.2}&format=json",
            wx::API,
            c.lat - 3.0,
            c.lon - 3.5,
            c.lat + 3.0,
            c.lon + 3.5
        );
        let b = net::get(&url, &[])?;
        let v = wx::parse_tafs(&b)?;
        let n = v.len();
        hub.tafs.set(v);
        Ok(Got {
            items: n,
            updated: now(),
        })
    });
    run(w.clone(), Source::Hazards, 900.0, |hub: &Hub| {
        let cache = &hub.cfg.cache;
        let mut all = Vec::new();
        let mut at = now();
        type Parser = fn(&[u8]) -> Result<Vec<Hazard>, String>;
        let parts: [(&str, &str, Parser); 3] = [
            ("airsigmet", "weather/airsigmet.json", wx::parse_airsigmets),
            ("isigmet", "weather/isigmet.json", wx::parse_isigmets),
            ("gairmet", "weather/gairmet.json", wx::parse_gairmets),
        ];
        for (path, name, parse) in parts {
            let (b, t) = cache.fresh(name, 899.0, || {
                net::get(&format!("{}/{path}?format=json", wx::API), &[])
            })?;
            at = at.min(t);
            all.extend(parse(&b)?);
        }
        let n = all.len();
        hub.hazards.set(all);
        Ok(Got {
            items: n,
            updated: at,
        })
    });
    run(w.clone(), Source::Radar, 300.0, |hub: &Hub| {
        let b = net::get(imagery::RAINVIEWER, &[])?;
        let r = imagery::parse_rainviewer(&b)?;
        let (n, at) = (r.frames.len(), r.latest().unwrap_or(now()));
        hub.radar.set(r);
        Ok(Got {
            items: n,
            updated: at,
        })
    });
    // The tiles asked for, a few a second.
    let tw = w.clone();
    let spawned = std::thread::Builder::new()
        .name("skyfeeds radar tiles".into())
        .spawn(move || {
            loop {
                let Some(hub) = tw.upgrade() else { return };
                let url = hub.tiles.lock().ok().and_then(|mut t| t.queue.pop_front());
                if let Some(url) = url {
                    let img = net::get(&url, &[])
                        .map_err(|e| e.to_string())
                        .and_then(|b| imagery::decode_png(&b));
                    if let Err(e) = &img {
                        eprintln!("skyfeeds: radar tile: {e}");
                    }
                    if let Ok(mut t) = hub.tiles.lock() {
                        t.have.insert(url.clone(), img.ok().map(Arc::new));
                        t.order.push_back(url);
                        while t.order.len() > MAX_TILES {
                            if let Some(old) = t.order.pop_front() {
                                t.have.remove(&old);
                            }
                        }
                    }
                    drop(hub);
                    std::thread::sleep(Duration::from_millis(200));
                } else {
                    drop(hub);
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("skyfeeds: cannot start radar tiles: {e}");
    }
    let width = hub.cfg.cloud_width.clamp(256, 8192);
    run(
        w.clone(),
        Source::CloudsInfrared,
        1200.0,
        move |hub: &Hub| {
            let cache = &hub.cfg.cache;
            let mut imgs = Vec::new();
            let mut at = now();
            let mut last = None;
            for (layer, lon) in imagery::GEOSTATIONARY {
                let name = format!("clouds/{layer}-{width}.png");
                match cache.fresh(&name, 1199.0, || {
                    net::get(&imagery::gibs_url(layer, width, width / 2, None), &[])
                }) {
                    Ok((b, t)) => {
                        imgs.push((imagery::decode_png(&b)?, lon));
                        at = at.min(t);
                    }
                    Err(e) => last = Some(e),
                }
            }
            if imgs.is_empty() {
                return Err(last.unwrap_or(Fail::Net("gibs: nothing".into())));
            }
            let image = imagery::composite(&imgs)?;
            hub.clouds_ir.set(Clouds { image, time: at });
            Ok(Got {
                items: imgs.len(),
                updated: at,
            })
        },
    );
    run(
        w.clone(),
        Source::CloudsTrueColour,
        3.0 * 3600.0,
        move |hub: &Hub| {
            let cache = &hub.cfg.cache;
            let t = now();
            let day = |k: f64| {
                let (y, m, d) = astro::civil(((t - k * 86_400.0) / 86_400.0).floor() as i64);
                format!("{y:04}-{m:02}-{d:02}")
            };
            let get = |date: &str, max_age: f64| {
                let name = format!("clouds/truecolour-{date}-{width}.png");
                cache
                    .fresh(&name, max_age, || {
                        net::get(
                            &imagery::gibs_url(imagery::TRUE_COLOUR, width, width / 2, Some(date)),
                            &[],
                        )
                    })
                    .and_then(|(b, _)| Ok(imagery::decode_png(&b)?))
            };
            let yesterday = get(&day(1.0), f64::INFINITY)?;
            let image = match get(&day(0.0), 3.0 * 3600.0 - 1.0) {
                Ok(today) => imagery::overlay(&today, &yesterday)?,
                Err(e) => {
                    eprintln!("skyfeeds: true colour today: {e}");
                    yesterday
                }
            };
            hub.clouds_true.set(Clouds { image, time: t });
            Ok(Got {
                items: 1,
                updated: t,
            })
        },
    );
    run(w.clone(), Source::Winds, 1800.0, |hub: &Hub| {
        let g = gfs::fetch_latest(&hub.cfg.cache, now())?;
        prune_gfs(&hub.cfg.cache, g.time);
        let at = g.time;
        hub.winds.set(g);
        Ok(Got {
            items: gfs::Level::ALL.len(),
            updated: at,
        })
    });
    let window = hub.cfg.lightning_window;
    let mut seen: HashMap<&'static str, f64> = HashMap::new();
    let mut flashes: Vec<glm::Flash> = Vec::new();
    run(w.clone(), Source::Lightning, 60.0, move |hub: &Hub| {
        let t = now();
        let mut fails = Vec::new();
        for (sat, bucket) in glm::SATELLITES {
            let since = seen.get(sat).copied().unwrap_or(t - 300.0).max(t - window);
            let mut keys = Vec::new();
            for h in [since, t] {
                let url = format!("{bucket}/?list-type=2&prefix={}", glm::hour_prefix(h));
                match net::get(&url, &[]) {
                    Ok(b) => keys.extend(glm::parse_list(&b)),
                    Err(e) => fails.push(e),
                }
            }
            keys.sort();
            keys.dedup();
            for k in keys {
                let Some(start) = glm::file_start(&k).filter(|s| *s > since) else {
                    continue;
                };
                match net::get(&format!("{bucket}/{k}"), &[])
                    .map_err(|e| e.to_string())
                    .and_then(|b| glm::parse_glm(&b, start))
                {
                    Ok(f) => {
                        flashes.extend(f);
                        seen.insert(sat, start);
                    }
                    Err(e) => eprintln!("skyfeeds: lightning {k}: {e}"),
                }
            }
        }
        flashes.retain(|f| f.time > t - window);
        hub.lightning.set(flashes.clone());
        match fails.into_iter().next() {
            Some(e) if seen.is_empty() => Err(e),
            _ => Ok(Got {
                items: flashes.len(),
                updated: seen.values().copied().fold(0.0, f64::max),
            }),
        }
    });
}

/// Drops the cached GFS fields of every cycle but `time`'s.
fn prune_gfs(cache: &Cache, time: f64) {
    let (y, m, d) = astro::civil((time / 86_400.0).floor() as i64);
    let tag = format!(
        "{y:04}{m:02}{d:02}{:02}_",
        (time.rem_euclid(86_400.0) / 3600.0) as u32
    );
    if let Ok(rd) = std::fs::read_dir(cache.path("gfs")) {
        for e in rd.flatten() {
            if !e.file_name().to_string_lossy().starts_with(&tag) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

// ---------------------------------------------------------------- the world

const CELESTRAK: &str = "https://celestrak.org/NORAD/elements/gp.php";
const SATNOGS: &str = "https://db.satnogs.org/api/tle/?format=json";
/// The CelesTrak groups fetched: the bright ones first, then every active
/// satellite (about 16,000; each kept once, in its first group).
pub const GROUPS: [&str; 4] = ["stations", "visual", "starlink", passes::ACTIVE_GROUP];

fn start_world(w: &Weak<Hub>) {
    run(w.clone(), Source::Quakes, 60.0, |hub: &Hub| {
        cached(
            hub,
            Source::Quakes,
            "world/quakes.geojson",
            59.0,
            || net::get(world::USGS, &[]),
            world::parse_usgs,
            |hub, v, _| {
                let n = v.len();
                hub.quakes.set(v);
                n
            },
        )
    });
    run(w.clone(), Source::Fires, 3600.0, |hub: &Hub| {
        cached(
            hub,
            Source::Fires,
            "world/fires.csv",
            3599.0,
            || net::get(world::FIRMS, &[]),
            world::parse_firms,
            |hub, v, _| {
                let n = v.len();
                hub.fires.set(v);
                n
            },
        )
    });
    // CelesTrak asks for each file at most once every two hours: the cache
    // keeps them six, and a refusal stops the round.
    run(w.clone(), Source::Satellites, 6.0 * 3600.0, |hub: &Hub| {
        let cache = &hub.cfg.cache;
        let mut all = Vec::new();
        let mut fail = None;
        let mut at = now();
        for g in GROUPS {
            let name = format!("satellites/{g}.tle");
            let got = if fail.is_some() {
                Err(Fail::Net("skipped".into()))
            } else {
                cache.fresh(&name, 6.0 * 3600.0, || {
                    net::get(&format!("{CELESTRAK}?GROUP={g}&FORMAT=tle"), &[])
                })
            };
            let got = got.or_else(|e| {
                if !matches!(e, Fail::Net(ref s) if s == "skipped") {
                    fail = Some(e.clone());
                }
                cache.read(&name).ok_or(e)
            });
            if let Ok((b, t)) = got
                && let Ok(s) = orbit::parse_tle(&b, g)
            {
                at = at.min(t);
                all.extend(s);
            }
        }
        if !all.iter().any(|s| s.norad == orbit::ISS)
            && let Ok((b, t)) = cache.fresh("satellites/satnogs.json", 12.0 * 3600.0, || {
                net::get(SATNOGS, &[])
            })
            && let Ok(s) = orbit::parse_satnogs(&b)
        {
            at = at.min(t);
            all.extend(s);
        }
        let mut seen = std::collections::HashSet::new();
        all.retain(|s| seen.insert(s.norad));
        let n = all.len();
        if n > 0 {
            hub.satellites.set(all);
            hub.kick(Source::Passes, 0.0);
        }
        match fail {
            Some(f) => {
                if n > 0 {
                    hub.served_old(Source::Satellites, f);
                    Ok(Got {
                        items: n,
                        updated: at,
                    })
                } else {
                    Err(f)
                }
            }
            None => Ok(Got {
                items: n,
                updated: at,
            }),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_read() {
        let mut b = Book {
            enabled: true,
            asleep: false,
            updated: None,
            tried: None,
            failed: None,
            limited_until: 0.0,
            next: 0.0,
            items: 0,
            stale_after: 100.0,
            note: String::new(),
            old: None,
            serving_old: false,
        };
        assert_eq!(b.state(0.0), State::Waiting);
        b.updated = Some(0.0);
        assert_eq!(b.state(50.0), State::Live);
        assert_eq!(b.state(150.0), State::Stale);
        b.failed = Some(Fail::Net("x".into()));
        assert_eq!(b.state(50.0), State::Live, "fresh data still live");
        assert_eq!(b.state(150.0), State::Offline);
        b.limited_until = 200.0;
        assert_eq!(b.state(150.0), State::RateLimited);
        b.enabled = false;
        assert_eq!(b.state(150.0), State::Off);
    }

    /// A weekly file whose refresh failed serves its last copy, says so,
    /// and is tried again within minutes, not a week on; the next refresh
    /// that works clears the note and waits its whole period.
    #[test]
    fn a_failed_refresh_is_tried_again_soon() {
        let week = 7.0 * 86_400.0;
        let mut b = Book {
            enabled: true,
            asleep: false,
            updated: None,
            tried: None,
            failed: None,
            limited_until: 0.0,
            next: 0.0,
            items: 0,
            stale_after: week * 2.0,
            note: String::new(),
            old: Some(Fail::Net("offline".into())),
            serving_old: false,
        };
        let got = |updated| Got { items: 5, updated };
        b.worked(Source::Airports, got(-3.0 * 86_400.0), 1000.0, week);
        assert!(b.next - 1000.0 <= 300.0, "tried again soon: {}", b.next);
        assert!(b.note.contains("offline") && b.note.contains("last copy"));
        assert_eq!(b.updated, Some(-3.0 * 86_400.0), "the copy's own age");
        b.worked(Source::Airports, got(1300.0), 1300.0, week);
        assert_eq!(b.next, 1300.0 + week);
        assert!(b.note.is_empty());
        // A failure of the fetch itself (no copy at all) waits as short.
        assert!(retry_wait(&Fail::Net("x".into()), week) <= 300.0);
    }

    /// The view's OpenSky box costs one credit (at most 25 square degrees).
    #[test]
    fn the_view_box_is_one_credit() {
        for lat in [0.0, 32.7, 60.0] {
            let (a, b, c, d) = opensky_box(LatLon::new(lat, -117.0));
            assert!((c - a) * (d - b) <= 25.0 + 1e-9, "{lat}");
        }
    }

    /// adsb.fi is asked every 4 s close up and less often for a wide view.
    #[test]
    fn adsbfi_paces_by_the_view() {
        assert_eq!(adsbfi_every(20.0), ADSBFI_EVERY);
        assert_eq!(adsbfi_every(40.0), ADSBFI_EVERY);
        assert_eq!(adsbfi_every(120.0), 12.0);
        assert_eq!(adsbfi_every(250.0), 25.0);
    }

    /// A sleeping source reads as off.
    #[test]
    fn an_asleep_source_is_off() {
        let b = Book {
            enabled: true,
            asleep: true,
            updated: Some(0.0),
            tried: None,
            failed: None,
            limited_until: 0.0,
            next: 0.0,
            items: 0,
            stale_after: 100.0,
            note: String::new(),
            old: None,
            serving_old: false,
        };
        assert_eq!(b.state(0.0), State::Off);
        assert!(Source::Lightning.on_demand() && !Source::AdsbFi.on_demand());
    }

    /// A spent budget refuses without asking the network.
    #[test]
    fn ledgers_hold_the_budget() {
        let cache = Cache {
            dir: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../target/skyfeeds-test/ledger"),
        };
        let _ = std::fs::remove_dir_all(&cache.dir);
        let mut l = Ledger::load(&cache, "t");
        l.spend(&cache, 1000.0, 3.0);
        l.spend(&cache, 2000.0, 4.0);
        let mut again = Ledger::load(&cache, "t");
        assert_eq!(again.day(2000.0), 7.0, "kept across restarts");
        assert_eq!(
            again.day(1000.0 + 86_401.0),
            4.0,
            "a day on, the first is spent off"
        );
        let hub = Feeds::start(Config {
            cache: cache.clone(),
            sources: Vec::new(),
            ..Config::default()
        });
        let led = Mutex::new(Ledger::load(&cache, "t"));
        led.lock().unwrap().spend(&cache, now(), 10.0);
        let r = metered(&hub.hub, &led, 10.0, 1.0, "http://invalid.invalid/", &[]);
        assert!(matches!(r, Err(Fail::RateLimited { .. })), "{r:?}");
        assert!(hub.status().iter().all(|s| s.state == State::Off));
        let _ = std::fs::remove_dir_all(&cache.dir);
    }
}
