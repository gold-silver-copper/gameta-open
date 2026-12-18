//! The timeline: what each scene shows at each moment (the date, the
//! camera, the sea, the ice, the lights), its titles and numbers, the
//! credits, and the explore mode after the end.
//!
//! Time runs on two clocks: the demo's seconds, and the date shown, which
//! each scene sweeps through. Everything shown as real comes from the data
//! (the PaleoDEMs, the ice margins, the sea-level stack, today's elevation
//! and imagery, METROPOLIS's OpenStreetMap city); what is modelled is
//! labelled on screen (the ice's thickness, the Himalaya's rise, the
//! bathtub flooding, the projections' scenarios).

use crate::gfx::{FrameDesc, GlobeU, LandU, LogoU, MARKS, Show};
use crate::music::{self, Pulse};

/// The pictures' unit of time: scenes start on multiples of it (the score
/// runs on its own accelerating tempo, meeting these at the act changes).
const BAR_SECONDS: f64 = 2.5;
/// The demo's length in those units (220 s).
const LENGTH_BARS: f64 = 88.0;
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud};
use engine::layers::SkyU;
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::DVec3;

/// What the timeline needs to know of the data.
pub struct World {
    /// Sea level (ka, m), ascending in age.
    pub sea: Vec<[f32; 2]>,
    /// The PaleoDEM frames' ages (Ma) and the ice slices' (ka).
    pub paleo_ages: Vec<f32>,
    pub ice_ages: Vec<f32>,
    /// The Himalaya's height in each PaleoDEM frame over today's (0..1).
    pub himalaya: Vec<f32>,
    /// The close-up regions: their ground size (m) and centre.
    pub regions: Vec<([f32; 2], (f64, f64))>,
    /// Manhattan's elevation under the flood: size (m) and centre.
    pub flood: ([f32; 2], (f64, f64)),
}

/// The close-ups, in [`World::regions`] order.
pub const HIMALAYA: usize = 0;
pub const NORTH_SEA: usize = 1;
pub const NETHERLANDS: usize = 2;
pub const SHANGHAI: usize = 3;
/// Where a close-up is: centre, Terrarium zoom, tiles a side, drape zoom.
pub type RegionSpec = ((f64, f64), u32, u32, Option<u32>);
pub const REGIONS: [RegionSpec; 4] = [
    ((27.99, 86.93), 9, 4, None),
    ((53.5, 2.5), 6, 4, Some(7)),
    ((52.2, 4.9), 9, 3, Some(11)),
    ((31.25, 121.5), 9, 3, Some(11)),
];
/// METROPOLIS's New York: its city's origin, and the flood's elevation.
pub const NEW_YORK: (f64, f64) = (40.756, -73.985);
pub const FLOOD: ((f64, f64), u32, u32) = ((40.756, -73.985), 14, 4);

/// The first cities, approximately when they were founded (thousands of
/// years ago; archaeology's rough dates).
const CITIES: [(&str, f32, f32, f32); 30] = [
    ("JERICHO", 31.87, 35.44, 11.0),
    ("CATALHOYUK", 37.67, 32.83, 9.4),
    ("MEHRGARH", 29.4, 67.6, 9.0),
    ("JIAHU", 33.6, 113.7, 9.0),
    ("ERIDU", 30.82, 45.99, 7.4),
    ("URUK", 31.32, 45.64, 6.0),
    ("MEMPHIS", 29.85, 31.25, 5.1),
    ("CARAL", -10.89, -77.52, 4.6),
    ("HARAPPA", 30.63, 72.86, 4.6),
    ("MOHENJO-DARO", 27.33, 68.14, 4.5),
    ("BABYLON", 32.54, 44.42, 3.9),
    ("ERLITOU", 34.7, 112.7, 3.9),
    ("KNOSSOS", 35.3, 25.16, 3.9),
    ("ANYANG", 36.1, 114.3, 3.3),
    ("CARTHAGE", 36.85, 10.32, 2.8),
    ("ROME", 41.9, 12.5, 2.75),
    ("PATALIPUTRA", 25.6, 85.1, 2.5),
    ("ALEXANDRIA", 31.2, 29.92, 2.35),
    ("CHANG'AN", 34.27, 108.9, 2.2),
    ("TEOTIHUACAN", 19.69, -98.84, 2.1),
    ("LONDON", 51.51, -0.13, 1.97),
    ("BAGHDAD", 33.31, 44.36, 1.26),
    ("KYOTO", 35.01, 135.77, 1.23),
    ("ANGKOR", 13.41, 103.87, 1.2),
    ("CAHOKIA", 38.66, -90.06, 1.0),
    ("GREAT ZIMBABWE", -20.27, 30.93, 0.9),
    ("TIMBUKTU", 16.77, -3.0, 0.9),
    ("TENOCHTITLAN", 19.43, -99.13, 0.7),
    ("SAMARKAND", 39.65, 66.96, 2.7),
    ("MEROE", 16.94, 33.75, 2.6),
];

// ---------------------------------------------------------------- scenes

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Title,
    Pangaea,
    Atlantic,
    India,
    Himalaya,
    Ice,
    Doggerland,
    Beringia,
    Thaw,
    Drowning,
    Cities,
    Manhattan,
    Netherlands,
    Shanghai,
    AllIce,
    Outro,
}

struct SceneDef {
    bar: f64,
    bars: f64,
    kind: Kind,
    title: &'static str,
    sub: &'static str,
    act: &'static str,
    /// A hexagon wipe in from the scene before.
    wipe: bool,
}

const SCENES: [SceneDef; 16] = [
    SceneDef { bar: 0.0, bars: 6.0, kind: Kind::Title, title: "", sub: "", act: "", wipe: false },
    SceneDef { bar: 6.0, bars: 6.0, kind: Kind::Pangaea, title: "PANGAEA", sub: "ONE CONTINENT, ONE OCEAN", act: "I / THE DRIFT", wipe: false },
    SceneDef { bar: 12.0, bars: 8.0, kind: Kind::Atlantic, title: "THE ATLANTIC OPENS", sub: "THE AMERICAS PULL AWAY FROM EUROPE AND AFRICA", act: "I / THE DRIFT", wipe: true },
    SceneDef { bar: 20.0, bars: 4.0, kind: Kind::India, title: "INDIA", sub: "AN ISLAND CONTINENT RACING NORTH", act: "I / THE DRIFT", wipe: true },
    SceneDef { bar: 24.0, bars: 4.0, kind: Kind::Himalaya, title: "THE HIMALAYA", sub: "INDIA HITS ASIA AND THE GROUND RISES", act: "I / THE DRIFT", wipe: true },
    SceneDef { bar: 28.0, bars: 8.0, kind: Kind::Ice, title: "THE ICE", sub: "THE LAST GLACIAL MAXIMUM", act: "II / THE ICE", wipe: true },
    SceneDef { bar: 36.0, bars: 8.0, kind: Kind::Doggerland, title: "DOGGERLAND", sub: "WALK FROM BRITAIN TO FRANCE", act: "II / THE ICE", wipe: true },
    SceneDef { bar: 44.0, bars: 4.0, kind: Kind::Beringia, title: "BERINGIA", sub: "ASIA TO AMERICA ON FOOT", act: "II / THE ICE", wipe: true },
    SceneDef { bar: 48.0, bars: 4.0, kind: Kind::Thaw, title: "THE THAW", sub: "THE ICE SHEETS COLLAPSE", act: "III / THE THAW", wipe: true },
    SceneDef { bar: 52.0, bars: 4.0, kind: Kind::Drowning, title: "THE NORTH SEA", sub: "DOGGERLAND GOES UNDER", act: "III / THE THAW", wipe: true },
    SceneDef { bar: 56.0, bars: 8.0, kind: Kind::Cities, title: "THE FIRST CITIES", sub: "LIGHTS IN THE DARK", act: "III / THE THAW", wipe: true },
    SceneDef { bar: 64.0, bars: 8.0, kind: Kind::Manhattan, title: "MANHATTAN", sub: "THE SEA COMES BACK UP", act: "IV / TOMORROW", wipe: true },
    SceneDef { bar: 72.0, bars: 4.0, kind: Kind::Netherlands, title: "THE NETHERLANDS", sub: "A QUARTER OF IT BELOW THE SEA ALREADY", act: "IV / TOMORROW", wipe: true },
    SceneDef { bar: 76.0, bars: 4.0, kind: Kind::Shanghai, title: "SHANGHAI", sub: "TWENTY-FIVE MILLION PEOPLE ON A DELTA", act: "IV / TOMORROW", wipe: true },
    SceneDef { bar: 80.0, bars: 4.0, kind: Kind::AllIce, title: "ALL THE ICE", sub: "IF EVERY GLACIER ON EARTH MELTED", act: "IV / TOMORROW", wipe: true },
    SceneDef { bar: 84.0, bars: 4.0, kind: Kind::Outro, title: "", sub: "", act: "", wipe: true },
];

pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.bar * BAR_SECONDS).collect()
}

fn scene_at(bar: f64) -> (usize, &'static SceneDef) {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    (i, SCENES.get(i).unwrap_or(&SCENES[0]))
}

// ---------------------------------------------------------------- helpers

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

/// A geometric sweep from `a` to `b` (both > 0) over `u`.
fn glide(a: f64, b: f64, u: f64) -> f64 {
    (a.ln() + (b.ln() - a.ln()) * u.clamp(0.0, 1.0)).exp()
}

/// Thousands separators: 21000 -> "21,000".
pub fn thousands(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// The date as the HUD says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Date {
    /// Millions of years ago.
    Ma(f64),
    /// Thousands of years ago.
    Ka(f64),
    /// A calendar year (AD).
    Year(f64),
}

impl Date {
    pub fn text(self) -> String {
        match self {
            Date::Ma(m) if m >= 0.5 => format!("{} MILLION YEARS AGO", thousands(m.round() as i64)),
            Date::Ma(_) => "TODAY".into(),
            Date::Ka(k) if k >= 1.0 => format!("{} YEARS AGO", thousands((k * 10.0).round() as i64 * 100)),
            Date::Ka(k) => {
                let year = 2025.0 - k * 1000.0;
                if year < 0.0 { format!("{} BC", thousands((-year).round() as i64)) } else { format!("AD {}", year.round() as i64) }
            }
            Date::Year(y) => format!("AD {}", y.round() as i64),
        }
    }
}

/// Sea level (m) at `ka` thousand years ago.
fn sea_at(world: &World, ka: f64) -> f64 {
    let s = &world.sea;
    let ka = ka as f32;
    for w in s.windows(2) {
        if let [a, b] = w
            && ka <= b[0]
        {
            let u = ((ka - a[0]) / (b[0] - a[0]).max(1e-6)).clamp(0.0, 1.0);
            return f64::from(a[1] + (b[1] - a[1]) * u);
        }
    }
    s.last().map(|v| f64::from(v[1])).unwrap_or(0.0)
}

/// The index and blend of `x` in ascending `ages`.
fn frames(ages: &[f32], x: f64) -> (f32, f32, f32) {
    let x = x as f32;
    let n = ages.len();
    for i in 0..n.saturating_sub(1) {
        if let (Some(&a), Some(&b)) = (ages.get(i), ages.get(i + 1))
            && x <= b
        {
            let u = ((x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
            return (i as f32, (i + 1) as f32, u);
        }
    }
    let last = n.saturating_sub(1) as f32;
    (last, last, 0.0)
}

/// The globe in deep time: PaleoDEM frames at `ma`.
fn deep_globe(world: &World, ma: f64) -> GlobeU {
    let (a, b, u) = frames(&world.paleo_ages, ma);
    GlobeU {
        paleo: [a, b, u, 1.0],
        look: [1.0, 1.0, 1.0, 0.0],
        ..GlobeU::default()
    }
}

/// Today's globe with the sea and ice of `ka` thousand years ago (or a
/// sea `extra` metres higher than today's).
fn recent_globe(world: &World, ka: f64, extra: f64) -> GlobeU {
    let (a, b, u) = frames(&world.ice_ages, ka);
    let ice = if ka > 0.05 { 1.0 } else { 0.0 };
    GlobeU {
        paleo: [0.0; 4],
        sea: [(sea_at(world, ka) + extra) as f32, a, b, u],
        life: [ice, 0.0, 0.0, ka as f32],
        look: [1.0, 1.0, 1.0, 0.0],
        ..GlobeU::default()
    }
}

/// The marks of the first cities.
fn marks() -> [[f32; 4]; MARKS] {
    let mut m = [[0.0; 4]; MARKS];
    for (slot, c) in m.iter_mut().zip(CITIES.iter()) {
        *slot = [c.1, c.2, c.3, 1.0];
    }
    m
}

fn dir(lat: f64, lon: f64) -> DVec3 {
    DVec3::from_array(Geodetic::new(lat, lon, 0.0).to_globe())
}

/// A camera on the globe over (lat, lon) at `dist` Earth radii from the
/// centre, looking at the centre, north up.
fn orbit(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
    let eye = dir(lat, lon) * dist;
    Camera::look(Space::Globe, eye, DVec3::ZERO, DVec3::Y, fov, (dist - 1.0).max(0.01) * 0.2, None)
}

/// The Sun for a globe camera over (lat, lon): from behind the viewer's
/// shoulder, up and to the east (a lit face), or `night` turning it away.
fn sun_for(lat: f64, lon: f64, night: f64) -> DVec3 {
    let day = dir((lat + 25.0).clamp(-60.0, 60.0), lon + 35.0);
    let dark = dir(lat * 0.3 - 10.0, lon + 140.0);
    day.lerp(dark, night).normalize_or(DVec3::Y)
}

/// A camera over a close-up region: in its local space, circling `at`
/// (x, z metres) at `dist` metres, `pitch` degrees down, `yaw` degrees.
fn local_cam(centre: (f64, f64), at: DVec3, dist: f64, pitch: f64, yaw: f64, fov: f64) -> Camera {
    let (p, y) = (pitch.to_radians(), yaw.to_radians());
    let back = DVec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos());
    let eye = at + back * dist;
    Camera::look(Space::Local(Geodetic::new(centre.0, centre.1, 0.0)), eye, at, DVec3::Y, fov, (dist * 0.002).max(0.5), None)
}

/// A region's rect in its own local space (centred on its centre).
fn region_rect(extent: [f32; 2]) -> [f32; 4] {
    [-extent[0] * 0.5, -extent[1] * 0.5, extent[0], extent[1]]
}

/// Metres east and south of `origin` to (lat, lon) (equirectangular, for
/// a few kilometres).
fn enu(origin: (f64, f64), lat: f64, lon: f64) -> (f64, f64) {
    let e = (lon - origin.1) * origin.0.to_radians().cos() * 111_320.0;
    let n = (lat - origin.0) * 110_574.0;
    (e, -n)
}

// ---------------------------------------------------------------- frames

/// What a moment of a scene shows, before titles.
struct Shot {
    camera: Camera,
    sun: DVec3,
    show: Show,
    stars: bool,
    date: Date,
    /// Lines of numbers under the date.
    numbers: Vec<String>,
    /// Labels on the picture: text and where (in the camera's space).
    labels: Vec<(&'static str, DVec3)>,
    /// The data's credit for the scene.
    credit: &'static str,
    /// The water rising (Act IV): over METROPOLIS's city.
    city: bool,
}

impl Shot {
    fn globe(camera: Camera, sun: DVec3, g: GlobeU, date: Date) -> Shot {
        Shot {
            camera,
            sun,
            show: Show::Globe(Box::new(g)),
            stars: true,
            date,
            numbers: Vec::new(),
            labels: Vec::new(),
            credit: "",
            city: false,
        }
    }
}

const PALEO_CREDIT: &str = "PALEOMAP PALEODEMS: SCOTESE AND WRIGHT 2018, CC BY 4.0";
const ICE_CREDIT: &str = "ICE: GOWAN ET AL. 2021, CC BY 4.0 / SEA LEVEL: SPRATT AND LISIECKI 2016";
const TODAY_CREDIT: &str = "ELEVATION: MAPZEN TERRARIUM / IMAGERY: NASA BLUE MARBLE";
const AR6: &str = "PROJECTIONS: IPCC AR6 WG1 / BATHTUB MODEL: NO DEFENCES, NO TIDES";

/// The flood's sea level over Act IV's dates: years and metres, by
/// scenario where it is one (IPCC AR6 WG1, medians unless said).
const RISE: [(f64, f64, &str); 6] = [
    (2025.0, 0.0, "TODAY"),
    (2050.0, 0.2, "ALL SCENARIOS, AR6"),
    (2100.0, 0.8, "SSP5-8.5 MEDIAN, AR6"),
    (2150.0, 1.3, "SSP5-8.5 MEDIAN, AR6"),
    (2300.0, 5.0, "SSP5-8.5 LIKELY RANGE 1.7-6.8 M, AR6"),
    (4000.0, 20.0, "5 C OF WARMING HELD 2000 YEARS: 19-22 M, AR6"),
];

/// Act IV's date, sea rise and its label at `u` 0..1 through a scene:
/// stepping from date to date, holding each a moment.
fn rise_at(u: f64, last: usize) -> (f64, f64, &'static str) {
    let steps = last.min(RISE.len() - 1);
    let f = u * steps as f64;
    let i = (f.floor() as usize).min(steps.saturating_sub(1));
    let k = smooth(0.15, 0.75, f - i as f64);
    let (Some(a), Some(b)) = (RISE.get(i), RISE.get((i + 1).min(steps))) else {
        return (2025.0, 0.0, "TODAY");
    };
    let label = if k > 0.5 { b.2 } else { a.2 };
    (lerp(a.0, b.0, k), lerp(a.1, b.1, k), label)
}

fn shot(world: &World, kind: Kind, u: f64, local: f64, p: &Pulse) -> Shot {
    match kind {
        Kind::Title => {
            let lon = 20.0 + local * 2.0;
            let mut s = Shot::globe(orbit(10.0, lon, 4.2, 30.0), sun_for(10.0, lon, 0.0), deep_globe(world, 250.0), Date::Ma(250.0));
            s.credit = PALEO_CREDIT;
            s
        }
        Kind::Pangaea => {
            let ma = lerp(250.0, 200.0, u);
            let lon = 30.0 + local * 2.0;
            let mut s = Shot::globe(orbit(5.0, lon, lerp(3.6, 3.0, u), 32.0), sun_for(5.0, lon, 0.0), deep_globe(world, ma), Date::Ma(ma));
            s.numbers = vec!["SUPERCONTINENT FROM POLE TO POLE".into(), "PANTHALASSA: ONE OCEAN".into()];
            s.credit = PALEO_CREDIT;
            s
        }
        Kind::Atlantic => {
            let ma = lerp(200.0, 66.0, u);
            let (lat, lon) = (lerp(10.0, 25.0, u), lerp(-5.0, -25.0, u));
            let mut s = Shot::globe(orbit(lat, lon, 2.8, 34.0), sun_for(lat, lon, 0.0), deep_globe(world, ma), Date::Ma(ma));
            s.numbers = vec!["WIDENING ABOUT 2.5 CM A YEAR".into()];
            s.credit = PALEO_CREDIT;
            s
        }
        Kind::India => {
            let ma = lerp(70.0, 40.0, u);
            let (lat, lon) = (lerp(-5.0, 15.0, u), lerp(70.0, 80.0, u));
            let mut s = Shot::globe(orbit(lat, lon, 2.6, 34.0), sun_for(lat, lon, 0.0), deep_globe(world, ma), Date::Ma(ma));
            s.numbers = vec!["UP TO 15 CM A YEAR".into(), "THE FASTEST PLATE ON RECORD".into()];
            s.credit = PALEO_CREDIT;
            s
        }
        Kind::Himalaya => {
            // The PaleoDEM raises the Tibet region between 45 and 40 Ma
            // (from about 2 km to more than today's): most of the scene is
            // spent there, then on to today.
            let ma = if u < 0.8 { lerp(50.0, 40.0, smooth(0.0, 0.8, u)) } else { lerp(40.0, 0.0, smooth(0.8, 1.0, u)) };
            let (a, b, k) = frames(&world.paleo_ages, ma);
            let h = |i: f32| world.himalaya.get(i as usize).copied().unwrap_or(1.0);
            let scale = (h(a) + (h(b) - h(a)) * k).clamp(0.05, 1.0);
            let (extent, centre) = world.regions.get(HIMALAYA).copied().unwrap_or(([2e5, 2e5], (28.0, 87.0)));
            let at = DVec3::new(0.0, 3000.0 * f64::from(scale), 0.0);
            let camera = local_cam(centre, at, lerp(80_000.0, 55_000.0, u), lerp(20.0, 15.0, u), lerp(200.0, 165.0, u), 50.0);
            let land = LandU {
                rect: region_rect(extent),
                shape: [scale, -12_000.0, 0.0, 0.0],
                mode: [0.0, 1.0, 900_000.0, 0.0],
                haze: [0.55, 0.65, 0.82, 1.0],
                clip: [0.0; 4],
            };
            Shot {
                camera,
                sun: DVec3::new(0.5, 0.55, -0.6).normalize(),
                show: Show::Land(HIMALAYA, land),
                stars: false,
                date: Date::Ma(ma),
                numbers: vec![
                    format!("EVEREST {} M", thousands((8849.0 * f64::from(scale)).round() as i64)),
                    "TODAY'S RELIEF SCALED TO THE PALEODEM'S HEIGHT (MODEL)".into(),
                ],
                labels: vec![("EVEREST", DVec3::new(0.0, 8849.0 * f64::from(scale), 0.0))],
                credit: "RELIEF: MAPZEN TERRARIUM / HEIGHTS THROUGH TIME: PALEOMAP",
                city: false,
            }
        }
        Kind::Ice => {
            let ka = lerp(30.0, 21.0, smooth(0.0, 0.8, u));
            let (lat, lon) = (lerp(40.0, 58.0, u), lerp(-60.0, -20.0, u));
            let g = recent_globe(world, ka, 0.0);
            let mut s = Shot::globe(orbit(lat, lon, lerp(3.4, 2.7, u), 34.0), sun_for(lat, lon, 0.0), g, Date::Ka(ka));
            s.numbers = vec![
                format!("SEA LEVEL {:.0} M", sea_at(world, ka)),
                "ICE UP TO 4 KM THICK (THICKNESS MODELLED FROM THE MARGINS)".into(),
            ];
            s.credit = ICE_CREDIT;
            s
        }
        Kind::Doggerland | Kind::Drowning => {
            let ka = if kind == Kind::Doggerland { lerp(21.0, 14.0, u) } else { lerp(11.0, 7.0, u) };
            let level = sea_at(world, ka);
            let (extent, centre) = world.regions.get(NORTH_SEA).copied().unwrap_or(([1.5e6, 1.5e6], (53.5, 2.5)));
            let (yaw, dist, pitch) = if kind == Kind::Doggerland {
                (lerp(170.0, 200.0, u), lerp(1_300_000.0, 900_000.0, u), lerp(55.0, 42.0, u))
            } else {
                (lerp(200.0, 230.0, u), lerp(900_000.0, 1_050_000.0, u), lerp(42.0, 50.0, u))
            };
            let camera = local_cam(centre, DVec3::new(0.0, 0.0, 50_000.0), dist, pitch, yaw, 42.0);
            let land = LandU {
                rect: region_rect(extent),
                shape: [12.0, level as f32, 0.0, 1.0],
                mode: [0.0, 1.0, 12_000_000.0, if kind == Kind::Drowning { 0.6 } else { 0.0 }],
                haze: [0.6, 0.68, 0.8, 1.0],
                clip: [0.0; 4],
            };
            let at = |lat: f64, lon: f64, h: f64| {
                let (e, s) = enu(centre, lat, lon);
                DVec3::new(e, h * 12.0, s)
            };
            Shot {
                camera,
                sun: DVec3::new(-0.3, 0.6, 0.7).normalize(),
                show: Show::Land(NORTH_SEA, land),
                stars: false,
                date: Date::Ka(ka),
                numbers: vec![format!("SEA LEVEL {level:.0} M"), "HEIGHTS EXAGGERATED 12 TIMES".into()],
                labels: vec![
                    ("LONDON", at(51.51, -0.13, 50.0)),
                    ("PARIS", at(48.86, 2.35, 50.0)),
                    ("DOGGER BANK", at(54.75, 2.0, 0.0)),
                    ("AMSTERDAM", at(52.37, 4.9, 0.0)),
                ],
                credit: "ELEVATION: MAPZEN TERRARIUM / IMAGERY: EOX SENTINEL-2 CLOUDLESS / SEA: SPRATT AND LISIECKI 2016",
                city: false,
            }
        }
        Kind::Beringia => {
            let ka = lerp(20.0, 15.0, u);
            let (lat, lon) = (lerp(62.0, 64.0, u), lerp(-178.0, -168.0, u));
            let mut s = Shot::globe(orbit(lat, lon, lerp(1.9, 1.6, u), 34.0), sun_for(lat, lon, 0.0), recent_globe(world, ka, 0.0), Date::Ka(ka));
            s.numbers = vec![format!("SEA LEVEL {:.0} M", sea_at(world, ka)), "A LAND BRIDGE 1000 KM WIDE".into()];
            s.labels = vec![("SIBERIA", dir(66.0, 170.0)), ("ALASKA", dir(65.0, -155.0))];
            s.credit = ICE_CREDIT;
            s
        }
        Kind::Thaw => {
            let ka = lerp(15.0, 10.0, u);
            let (lat, lon) = (lerp(55.0, 58.0, u), lerp(-85.0, -45.0, u));
            let mut s = Shot::globe(orbit(lat, lon, 2.6, 34.0), sun_for(lat, lon, 0.0), recent_globe(world, ka, 0.0), Date::Ka(ka));
            s.numbers = vec![format!("SEA LEVEL {:.0} M", sea_at(world, ka)), "RISING UP TO 4 CM A YEAR IN MELTWATER PULSES".into()];
            s.credit = ICE_CREDIT;
            s
        }
        Kind::Cities => {
            let ka = glide(11.0, 0.02, smooth(0.0, 0.85, u));
            let (lat, lon) = (lerp(30.0, 32.0, u), lerp(30.0, 75.0, u));
            let mut g = recent_globe(world, ka, 0.0);
            g.life = [0.0, smooth(0.8, 1.0, u) as f32, 1.0, ka as f32];
            g.marks = marks();
            g.look[0] = 1.0 + 0.3 * p.bell;
            let mut s = Shot::globe(orbit(lat, lon, 2.5, 36.0), sun_for(lat, lon, 1.0), g, Date::Ka(ka));
            let lit = CITIES.iter().filter(|c| f64::from(c.3) >= ka).count();
            s.numbers = vec![format!("{lit} CITIES"), "APPROXIMATE FOUNDING DATES".into()];
            if let Some(newest) = CITIES.iter().filter(|c| f64::from(c.3) >= ka).min_by(|a, b| a.3.total_cmp(&b.3)) {
                s.labels = vec![(newest.0, dir(f64::from(newest.1), f64::from(newest.2)) * 1.01)];
            }
            s.credit = "CITY LIGHTS: NASA DMSP 1994-95 / DATES: ARCHAEOLOGY, ROUNDED";
            s
        }
        Kind::Manhattan => {
            let (year, rise, label) = rise_at(u, 5);
            let (extent, centre) = world.flood;
            let (ox, oz) = enu(NEW_YORK, centre.0, centre.1);
            let rect = [(ox - f64::from(extent[0]) * 0.5) as f32, (oz - f64::from(extent[1]) * 0.5) as f32, extent[0], extent[1]];
            let yaw = lerp(215.0, 250.0, u);
            let camera = local_cam(NEW_YORK, DVec3::new(-1100.0, 0.0, 500.0), lerp(2300.0, 1700.0, u), lerp(32.0, 24.0, u), yaw, 50.0);
            // METROPOLIS's mapped square (its bounding box), where its
            // ground is.
            let (x0, z1) = enu(NEW_YORK, 40.742, -74.008);
            let (x1, z0) = enu(NEW_YORK, 40.770, -73.962);
            let land = LandU {
                rect,
                shape: [1.0, rise as f32, 0.0, 0.0],
                mode: [1.0, 1.0, 30_000.0, 1.0],
                haze: [0.62, 0.68, 0.78, 1.0],
                clip: [x0 as f32, z0 as f32, x1 as f32, z1 as f32],
            };
            Shot {
                camera,
                sun: DVec3::new(-0.4, 0.45, 0.6).normalize(),
                show: Show::Flood(land),
                stars: false,
                date: Date::Year(year),
                numbers: vec![format!("SEA +{rise:.1} M"), label.into()],
                labels: Vec::new(),
                credit: AR6,
                city: true,
            }
        }
        Kind::Netherlands | Kind::Shanghai => {
            let (year, rise, label) = rise_at(u, 4);
            let (i, yaw0) = if kind == Kind::Netherlands { (NETHERLANDS, 250.0) } else { (SHANGHAI, 120.0) };
            let (extent, centre) = world.regions.get(i).copied().unwrap_or(([1.4e5, 1.4e5], (52.2, 4.9)));
            let camera = local_cam(centre, DVec3::ZERO, lerp(120_000.0, 95_000.0, u), lerp(48.0, 40.0, u), yaw0 + 25.0 * u, 45.0);
            let land = LandU {
                rect: region_rect(extent),
                shape: [8.0, rise as f32, 0.0, 1.0],
                mode: [0.0, 1.0, 1_500_000.0, 1.0],
                haze: [0.62, 0.68, 0.78, 1.0],
                clip: [0.0; 4],
            };
            Shot {
                camera,
                sun: DVec3::new(0.3, 0.6, 0.6).normalize(),
                show: Show::Land(i, land),
                stars: false,
                date: Date::Year(year),
                numbers: vec![format!("SEA +{rise:.1} M"), label.into(), "HEIGHTS EXAGGERATED 8 TIMES".into()],
                labels: Vec::new(),
                credit: AR6,
                city: false,
            }
        }
        Kind::AllIce => {
            let rise = 70.0 * smooth(0.05, 0.9, u);
            // Over the North European plain, where +70 m reaches far inland.
            let (lat, lon) = (lerp(50.0, 47.0, u), lerp(2.0, 18.0, u));
            let mut g = recent_globe(world, 0.0, rise);
            g.look[3] = 1.0;
            let mut s = Shot::globe(orbit(lat, lon, lerp(1.75, 1.95, u), 34.0), sun_for(lat, lon, 0.0), g, Date::Year(lerp(4000.0, 7000.0, u)));
            s.numbers = vec![format!("SEA +{rise:.0} M"), "NOT A PROJECTION: ALL THE ICE THERE IS (BATHTUB MODEL)".into()];
            s.credit = TODAY_CREDIT;
            s
        }
        Kind::Outro => {
            let lon = -40.0 + local * 4.0;
            let mut g = recent_globe(world, 0.0, 0.0);
            g.life[1] = 1.0;
            Shot::globe(orbit(20.0, lon, 3.4, 30.0), sun_for(20.0, lon, 0.35), g, Date::Year(2025.0))
        }
    }
}

/// Where `p` (in the camera's space) falls on a `size` frame, if in front.
fn project(camera: &Camera, p: DVec3, size: [u32; 2]) -> Option<(f32, f32)> {
    let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
    let c = camera.view_proj(aspect) * p.as_vec3().extend(1.0);
    if c.w <= 0.0 {
        return None;
    }
    let (x, y) = (c.x / c.w, c.y / c.w);
    ((-1.0..1.0).contains(&x) && (-1.0..1.0).contains(&y)).then(|| ((x * 0.5 + 0.5) * size[0] as f32, (0.5 - y * 0.5) * size[1] as f32))
}

/// Is `p` on the globe's near side from `camera`?
fn facing(camera: &Camera, p: DVec3) -> bool {
    !matches!(camera.space, Space::Globe) || p.normalize_or(DVec3::Y).dot(camera.eye - p) > 0.0
}

const CREDITS: [&str; 12] = [
    "DEEP TIME",
    "CODE, SHADERS, SCORE: IN RUST / WGPU / GAMETA AUDIO",
    "PALEOGEOGRAPHY: PALEOMAP PALEODEMS, C. R. SCOTESE AND N. M. WRIGHT 2018 (CC BY 4.0)",
    "ICE MARGINS: E. J. GOWAN ET AL. 2021, PALEOMIST (CC BY 4.0) / THICKNESS: NYE PROFILE MODEL",
    "SEA LEVEL: R. M. SPRATT AND L. E. LISIECKI 2016 (CC BY 3.0)",
    "ELEVATION: MAPZEN TERRARIUM ON AWS OPEN DATA",
    "IMAGERY: EOX SENTINEL-2 CLOUDLESS (CC BY-NC-SA 4.0) / NASA BLUE MARBLE",
    "NIGHT LIGHTS: NASA / NOAA DMSP / MANHATTAN: OPENSTREETMAP (ODBL)",
    "PROJECTIONS: IPCC AR6 WG1 (2021) / FLOODING: BATHTUB MODEL",
    "THE EARTH IS 4.5 BILLION YEARS OLD. WE HAVE BEEN HERE FOR THE LAST 0.007 PERCENT.",
    "",
    "",
];

const GREETINGS: &str = "GREETINGS TO ALFRED WEGENER, MARIE THARP, CHRISTOPHER SCOTESE, EVAN GOWAN AND THE GPLATES TEAM, THE DOGGERLAND DIVERS, EVERY ICE CORE DRILLER IN THE ANTARCTIC, AND YOU, ON THE THIN LAYER OF NOW ...      ";

/// The frame at `clock`.
pub fn frame(world: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> (FrameDesc, bool) {
    let t = clock.t;
    let bar = t / BAR_SECONDS;
    let (index, sc) = scene_at(bar);
    let u = ((bar - sc.bar) / sc.bars).clamp(0.0, 1.0);
    let local = t - sc.bar * BAR_SECONDS;
    let dur = sc.bars * BAR_SECONDS;
    let p = music::pulse(t);
    let mut s = shot(world, sc.kind, u, local, &p);
    // The air breathes with the drones.
    if let Show::Globe(g) = &mut s.show {
        g.look[1] *= 1.0 + 0.35 * p.drone;
    }
    let length = LENGTH_BARS * BAR_SECONDS;
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.0).min(1.0) * ((length - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if sc.wipe && local < 0.9 { (local / 0.9) as f32 } else { 0.0 };
    let flash = (if sc.kind == Kind::Himalaya { 0.6 * (-local * 3.0).exp() } else { 0.0 }) as f32 + p.kick * 0.04;
    let post = PostU {
        a: [fade as f32, flash, 0.05 + p.kick * 0.12 + p.lead * 0.08, 0.08],
        b: [t as f32, 0.25, 0.75, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [wipe, 0.0, 0.0, 0.0],
    };
    let mut glyphs = Vec::new();
    titles(&mut glyphs, world, sc, index, &s, t as f32, local as f32, dur as f32, size, levels);
    let logo = match sc.kind {
        Kind::Title => Some(LogoU {
            a: [smooth(0.5, 9.0, local) as f32 * (1.0 - smooth(dur - 1.5, dur, local) as f32), p.kick, (0.35 * (local * 0.25).sin()) as f32, 1.2],
            b: [2.0, 0.0, 0.0, 0.0],
        }),
        Kind::Outro => Some(LogoU {
            a: [smooth(0.2, 3.0, local) as f32, p.kick, (0.3 * (local * 0.3).sin()) as f32, 1.1],
            b: [14.0, 0.0, 0.0, 0.0],
        }),
        _ => None,
    };
    let stage = Stage {
        clock,
        sun: (Stage::sun_from(s.camera.space, s.sun), 1.0),
        views: vec![View::full(s.camera)],
    };
    (
        FrameDesc {
            stage,
            show: s.show,
            stars: s.stars.then(SkyU::default),
            logo,
            glyphs,
            post,
        },
        s.city,
    )
}

/// The titles, the date and numbers, the labels, the credit line and the
/// analyser; the credits and greetings at the end.
#[allow(clippy::too_many_arguments)]
fn titles(glyphs: &mut Vec<Glyph>, _world: &World, sc: &SceneDef, index: usize, s: &Shot, t: f32, local: f32, dur: f32, size: [u32; 2], levels: &Levels) {
    let mut hud = Hud::new(glyphs, t, size);
    let u = hud.unit;
    let st = t - local;
    let out = 1.0 - ((local - (dur - 0.8)) / 0.8).clamp(0.0, 1.0);
    let white = [0.95, 0.93, 0.88, out];
    let amber = [1.0, 0.72, 0.38, out];
    let pale = [0.7, 0.8, 0.9, 0.85 * out];
    match sc.kind {
        Kind::Title => {
            hud.centred("250 MILLION YEARS IN UNDER FOUR MINUTES", hud.h * 0.72, 2.6, [1.0, 0.8, 0.55, out], st + 5.0, 0.8);
            hud.centred("PANGAEA TO TOMORROW, ON REAL DATA", hud.h * 0.72 + 40.0 * u, 1.8, pale, st + 7.0, 0.5);
        }
        Kind::Outro => {
            let mut y = hud.h * 0.56;
            for (i, line) in CREDITS.iter().enumerate().skip(1) {
                if line.is_empty() {
                    continue;
                }
                hud.centred(line, y, 1.4, [0.85, 0.88, 0.9, 1.0], st + 0.5 + i as f32 * 0.35, 0.5);
                y += 24.0 * u;
            }
            hud.scroller(GREETINGS, hud.h - 70.0 * u, 3.0, st + 1.0, 260.0, hud::rainbow);
        }
        _ => {
            // The scene's name and what it is, bottom left.
            hud.text_at(sc.title, 60.0 * u, hud.h - 190.0 * u, 5.0, white, st + 0.3, 1.0);
            hud.text_at(sc.sub, 62.0 * u, hud.h - 140.0 * u, 2.0, pale, st + 0.8, 0.5);
            hud.text_at(sc.act, 60.0 * u, 50.0 * u, 2.0, [0.6, 0.7, 0.8, 0.8 * out], st + 0.2, 0.4);
            // The date, big, top right, and the numbers under it.
            let date = s.date.text();
            let dw = hud.width(&date, 4.0);
            hud.text_at(&date, hud.w - dw - 60.0 * u, 50.0 * u, 4.0, amber, -100.0, 0.9);
            for (i, n) in s.numbers.iter().enumerate() {
                hud.right(n, (110.0 + 30.0 * i as f32) * u, 2.0, pale, st + 1.0 + i as f32 * 0.3);
            }
            hud.text_at(s.credit, 62.0 * u, hud.h - 60.0 * u, 1.3, [0.5, 0.55, 0.6, 0.7 * out], st + 1.5, 0.2);
            let count = format!("{:02}/{:02}", index, SCENES.len() - 2);
            hud.text_at(&count, 60.0 * u, 80.0 * u, 1.6, [0.5, 0.55, 0.6, 0.7 * out], -100.0, 0.3);
            // Labels on the picture.
            for (text, p) in &s.labels {
                if !facing(&s.camera, *p) {
                    continue;
                }
                if let Some((x, y)) = project(&s.camera, *p, size) {
                    hud.text_at("+", x - 5.0 * u, y - 7.0 * u, 1.6, [1.0, 0.85, 0.5, out], st + 1.0, 0.8);
                    hud.text_at(text, x + 10.0 * u, y - 6.0 * u, 1.6, [1.0, 0.92, 0.8, out], st + 1.2, 0.6);
                }
            }
        }
    }
    hud.spectrum(levels, 0.8, 60.0, hud::heat);
}

// ---------------------------------------------------------------- explore

/// The free mode: drag the globe, wheel to zoom, a/d (or , .) to scrub
/// time from Pangaea to all the ice gone, 1-4 to jump between eras.
pub struct Explore {
    lat: f64,
    lon: f64,
    dist: f64,
    /// Where on the time axis, 0..1 (see [`explore_time`]).
    when: f64,
    /// Scrubbing: -1, 0, 1.
    scrub: f64,
    last: f32,
}

impl engine::Explore for Explore {
    fn new(_t: f32) -> Explore {
        Explore {
            lat: 25.0,
            lon: -20.0,
            dist: 3.0,
            when: 0.75,
            scrub: 0.0,
            last: 0.0,
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        match key {
            "a" | "," => self.scrub = if self.scrub < 0.0 { 0.0 } else { -1.0 },
            "d" | "." => self.scrub = if self.scrub > 0.0 { 0.0 } else { 1.0 },
            " " => self.scrub = 0.0,
            "1" => self.when = 0.0,
            "2" => self.when = 0.5,
            "3" => self.when = 0.75,
            "4" => self.when = 0.9,
            _ => {}
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 180.0 / f64::from(h.max(1.0)) * (self.dist - 1.0).max(0.2);
        self.lon -= f64::from(dx) * k;
        self.lat = (self.lat + f64::from(dy) * k).clamp(-85.0, 85.0);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (1.0 + (self.dist - 1.0) * 0.85f64.powf(f64::from(steps))).clamp(1.15, 8.0);
    }
}

/// The explore mode's time axis: 0..0.5 deep time (250 Ma to today),
/// 0.5..0.75 the last 30,000 years, 0.75..1 the sea rising to +70 m.
fn explore_time(world: &World, when: f64) -> (GlobeU, Date) {
    if when < 0.5 {
        let ma = 250.0 * (1.0 - when / 0.5);
        (deep_globe(world, ma), Date::Ma(ma))
    } else if when < 0.75 {
        let ka = 30.0 * (1.0 - (when - 0.5) / 0.25);
        let mut g = recent_globe(world, ka, 0.0);
        g.life[1] = if ka < 0.3 { 1.0 } else { 0.0 };
        (g, Date::Ka(ka))
    } else {
        let rise = 70.0 * (when - 0.75) / 0.25;
        let mut g = recent_globe(world, 0.0, rise);
        g.look[3] = 1.0;
        (g, Date::Year(2025.0))
    }
}

pub fn explore(e: &mut Explore, world: &World, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t as f32;
    let dt = f64::from((t - e.last).clamp(0.0, 0.1));
    e.last = t;
    e.when = (e.when + e.scrub * dt * 0.04).clamp(0.0, 1.0);
    let (g, date) = explore_time(world, e.when);
    let camera = orbit(e.lat, e.lon, e.dist, 34.0);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let p = music::pulse(song.t);
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let u = hud.unit;
        let text = date.text();
        let dw = hud.width(&text, 4.0);
        hud.text_at(&text, hud.w - dw - 60.0 * u, 50.0 * u, 4.0, [1.0, 0.72, 0.38, 1.0], -100.0, 0.9);
        if e.when >= 0.75 {
            hud.right(&format!("SEA +{:.0} M (BATHTUB MODEL)", 70.0 * (e.when - 0.75) / 0.25), 110.0 * u, 2.0, [0.7, 0.8, 0.9, 0.85], -100.0);
        }
        hud.text_at("EXPLORE", 60.0 * u, hud.h - 150.0 * u, 3.0, [0.95, 0.93, 0.88, 1.0], -100.0, 0.8);
        hud.text_at(
            "DRAG TURN / WHEEL ZOOM / A D SCRUB TIME / 1-4 ERAS / R REPLAY",
            62.0 * u,
            hud.h - 110.0 * u,
            1.6,
            [0.7, 0.8, 0.9, 0.8],
            -100.0,
            0.4,
        );
        hud.spectrum(levels, 0.8, 60.0, hud::heat);
    }
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun_for(e.lat, e.lon, 0.0), 1.0),
            views: vec![View::full(camera)],
        },
        show: Show::Globe(Box::new(g)),
        stars: Some(SkyU::default()),
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.05 + p.kick * 0.1, 0.08],
            b: [t, 0.25, 0.75, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_tile_the_song() {
        let mut end = 0.0;
        for s in SCENES {
            assert_eq!(s.bar, end, "{:?} starts where the last ended", s.kind);
            end = s.bar + s.bars;
        }
        assert_eq!(end, LENGTH_BARS);
        assert!((engine::music::length(&music::Music) - LENGTH_BARS * BAR_SECONDS).abs() < 0.05, "the score lasts as long");
    }

    #[test]
    fn dates_read_right() {
        assert_eq!(Date::Ma(250.0).text(), "250 MILLION YEARS AGO");
        assert_eq!(Date::Ka(21.0).text(), "21,000 YEARS AGO");
        assert_eq!(Date::Ka(0.5).text(), "AD 1525");
        assert_eq!(Date::Ka(0.9).text(), "AD 1125");
        assert_eq!(Date::Year(2100.0).text(), "AD 2100");
        assert_eq!(thousands(-1234567), "-1,234,567");
    }

    #[test]
    fn the_sea_rises_in_steps_through_act_iv() {
        let (y0, r0, _) = rise_at(0.0, 5);
        let (y1, r1, _) = rise_at(1.0, 5);
        assert_eq!((y0, r0), (2025.0, 0.0));
        assert!((y1 - 4000.0).abs() < 1e-6 && (r1 - 20.0).abs() < 1e-6);
        let (y4, r4, _) = rise_at(1.0, 4);
        assert!((y4 - 2300.0).abs() < 1e-6 && (r4 - 5.0).abs() < 1e-6);
        let mut last = -1.0;
        for i in 0..=100 {
            let (_, r, _) = rise_at(f64::from(i) / 100.0, 5);
            assert!(r >= last);
            last = r;
        }
    }

    #[test]
    fn frames_blend_between_neighbours() {
        let ages = [0.0, 5.0, 10.0];
        assert_eq!(frames(&ages, 7.5), (1.0, 2.0, 0.5));
        assert_eq!(frames(&ages, 0.0), (0.0, 1.0, 0.0));
        assert_eq!(frames(&ages, 99.0), (2.0, 2.0, 0.0));
    }
}
