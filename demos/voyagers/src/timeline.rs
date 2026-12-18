//! The timeline: what each scene shows at each moment (the date, the
//! camera, the tracks lit so far, the ships and probes at their heads),
//! its titles and numbers, the credits, and the explore mode.
//!
//! Every scene runs a clock of its own through real dates: the years of
//! the settlement of the Pacific, the days of a voyage, the hours of
//! Apollo 11, the decades of the Voyagers. What is real comes from the
//! data (CLIWOC's logbooks, JPL Horizons, the radiocarbon dates and the
//! journals' waypoints); what is modelled is labelled on screen (the
//! great-circle legs, Apollo's computed path, the planets' looks).

use crate::apollo::{self, Path};
use crate::data::{self, Ephem, Log, Nation, civil, jd, jd_of_year};
use crate::gfx::{Body, FrameDesc, Group, LogoU, Pt, Skin, Sprite, TrailU};
use crate::history::{COOK, MAGELLAN, SETTLEMENTS, Waypoint};
use crate::music::{self, Pulse};
use crate::solar::{PLANETS, Solar};
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud};
use engine::layers::{GlobeU, SkyU};
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::{DMat3, DVec3};

/// The demo's length, seconds (the score's).
pub const LENGTH: f64 = 232.0;
const EARTH_KM: f64 = 6_371.0;
const MOON_KM: f64 = 1_737.4;
const JUPITER_KM: f64 = 71_492.0;
const SATURN_KM: f64 = 60_268.0;
const AU_KM: f64 = 149_597_870.7;
/// Where the logbooks' clock starts, and the Voyagers'.
fn epoch_logs() -> f64 {
    jd(1750, 1, 1, 0.0)
}
fn epoch_probes() -> f64 {
    jd(1977, 1, 1, 0.0)
}
fn epoch_magellan() -> f64 {
    jd(1519, 9, 1, 0.0)
}
fn epoch_cook() -> f64 {
    jd(1768, 1, 1, 0.0)
}
fn epoch_jupiter() -> f64 {
    jd(1979, 3, 2, 0.0)
}
fn epoch_saturn() -> f64 {
    jd(1980, 11, 9, 0.0)
}
/// The Polynesian clock is in years from 1500 BC.
const YEAR0: f64 = -1500.0;

// ---------------------------------------------------------------- the world

/// A logbook as the timeline needs it: its fixes (Julian date, place on
/// the globe) for finding the ship on a date.
pub struct Ship {
    pub nation: Nation,
    pub fixes: Vec<(f64, DVec3)>,
}

/// What the timeline knows of the data.
pub struct World {
    pub solar: Solar,
    pub moon: Ephem,
    pub path: Path,
    pub ships: Vec<Ship>,
    /// Every logbook fix's date, sorted (for the count logged so far).
    pub fix_dates: Vec<f64>,
    /// Logbooks by nation: Britain, the Netherlands, Spain, France.
    pub nations: [usize; 4],
    pub positions: usize,
}

impl World {
    pub fn new(solar: Solar, moon: Ephem, path: Path, logs: &[Log]) -> World {
        let ships: Vec<Ship> = logs
            .iter()
            .map(|l| Ship {
                nation: l.nation,
                fixes: l
                    .fixes
                    .iter()
                    .map(|&(j, lat, lon)| (j, dir(f64::from(lat), f64::from(lon))))
                    .collect(),
            })
            .collect();
        let mut fix_dates: Vec<f64> = logs
            .iter()
            .flat_map(|l| l.fixes.iter().map(|f| f.0))
            .collect();
        fix_dates.sort_by(f64::total_cmp);
        let count = |n: Nation| logs.iter().filter(|l| l.nation == n).count();
        World {
            solar,
            moon,
            path,
            positions: fix_dates.len(),
            fix_dates,
            nations: [
                count(Nation::Britain),
                count(Nation::Netherlands),
                count(Nation::Spain),
                count(Nation::France),
            ],
            ships,
        }
    }

    fn planet(&self, i: usize, jd: f64) -> DVec3 {
        self.solar
            .planets
            .get(i)
            .map(|e| e.at(jd))
            .unwrap_or(DVec3::ZERO)
    }

    fn probe(&self, i: usize, jd: f64) -> DVec3 {
        self.solar
            .probes
            .get(i)
            .map(|e| e.at(jd))
            .unwrap_or(DVec3::ZERO)
    }
}

// ---------------------------------------------------------------- geometry

fn dir(lat: f64, lon: f64) -> DVec3 {
    DVec3::from_array(Geodetic::new(lat, lon, 0.0).to_globe())
}

/// Points along the great circle from `a` to `b` (unit vectors), one
/// every degree or so, `u` 0..1 with each.
fn arc(a: DVec3, b: DVec3) -> Vec<(f64, DVec3)> {
    let ang = a.dot(b).clamp(-1.0, 1.0).acos();
    let n = (ang.to_degrees().ceil() as usize).max(2);
    let s = ang.sin();
    (0..=n)
        .map(|i| {
            let u = i as f64 / n as f64;
            let p = if s < 1e-9 {
                a.lerp(b, u)
            } else {
                (a * ((1.0 - u) * ang).sin() + b * (u * ang).sin()) / s
            };
            (u, p.normalize_or(a))
        })
        .collect()
}

fn great_km(a: DVec3, b: DVec3) -> f64 {
    a.dot(b).clamp(-1.0, 1.0).acos() * EARTH_KM
}

fn pt(p: DVec3, t: f64, c: [f32; 3], track: usize) -> Pt {
    Pt {
        p: p.as_vec3().to_array(),
        t: t as f32,
        c: [c[0], c[1], c[2], track as f32],
    }
}

/// The waypoints of a voyage as (Julian date, place).
fn stops(w: &[Waypoint]) -> Vec<(f64, DVec3)> {
    w.iter()
        .map(|&((y, m, d), lat, lon, _)| (jd(y, m, d, 12.0), dir(lat, lon)))
        .collect()
}

/// A voyage sailed leg by leg along great circles: points (date, place).
fn sail(w: &[Waypoint]) -> Vec<(f64, DVec3)> {
    let s = stops(w);
    let mut out = Vec::new();
    for leg in s.windows(2) {
        if let [(ja, a), (jb, b)] = leg {
            for (u, p) in arc(*a, *b) {
                if u > 0.0 || out.is_empty() {
                    out.push((ja + (jb - ja) * u, p));
                }
            }
        }
    }
    out
}

/// Where a voyage is at `j`, and how far it has sailed (km).
fn sailed(track: &[(f64, DVec3)], j: f64) -> (DVec3, f64) {
    let mut km = 0.0;
    let mut at = track.first().map(|s| s.1).unwrap_or(DVec3::Z);
    for w in track.windows(2) {
        if let [(ja, a), (jb, b)] = w {
            if j <= *ja {
                break;
            }
            let u = ((j - ja) / (jb - ja).max(1e-9)).clamp(0.0, 1.0);
            let p = a.lerp(*b, u).normalize_or(*a);
            km += great_km(*a, p);
            at = p;
        }
    }
    (at, km)
}

const LIFT: f64 = 1.003;
const GOLD: [f32; 3] = [1.0, 0.75, 0.35];
const CANOE: [f32; 3] = [0.2, 1.0, 0.75];
const COOK_COLOURS: [[f32; 3]; 3] = [[1.0, 0.45, 0.35], [0.95, 0.95, 1.0], [0.45, 0.7, 1.0]];
const V1: [f32; 3] = [0.45, 0.9, 1.0];
const V2: [f32; 3] = [1.0, 0.65, 0.3];

fn nation_colour(n: Nation) -> [f32; 3] {
    match n {
        Nation::Britain => [1.0, 0.35, 0.3],
        Nation::Netherlands => [1.0, 0.62, 0.2],
        Nation::Spain => [1.0, 0.9, 0.35],
        Nation::France => [0.4, 0.6, 1.0],
        Nation::Other => [0.8, 0.8, 0.8],
    }
}

/// Apollo's frame: Earth-centred ecliptic, Earth radii.
fn apollo_space(jd: f64) -> Space {
    Space::Ecliptic {
        era: apollo::era(jd),
    }
}

fn to_planet(space: Space) -> [[f32; 4]; 4] {
    let o = space.to_globe(DVec3::ZERO);
    let col = |v: DVec3| (space.to_globe(v) - o).as_vec3().extend(0.0);
    glam::Mat4::from_cols(col(DVec3::X), col(DVec3::Y), col(DVec3::Z), glam::Vec4::W)
        .to_cols_array_2d()
}

/// The ecliptic direction of a pole given in equatorial RA and Dec.
fn pole(ra: f64, dec: f64) -> DVec3 {
    let (a, d) = (ra.to_radians(), dec.to_radians());
    let [x, y, z] =
        engine::world::equatorial_to_ecliptic([d.cos() * a.cos(), d.cos() * a.sin(), d.sin()]);
    data::ecl(x, y, z)
}

fn jupiter_pole() -> DVec3 {
    pole(268.057, 64.495)
}

fn saturn_pole() -> DVec3 {
    pole(40.589, 83.537)
}

/// A meridian for a body turning about `pole` with `period_h` hours.
fn spin(pole: DVec3, jd: f64, period_h: f64) -> DVec3 {
    let base = pole.cross(DVec3::Z).normalize_or(DVec3::X);
    glam::DQuat::from_axis_angle(
        pole.normalize_or(DVec3::Y),
        (jd * 24.0 / period_h).fract() * std::f64::consts::TAU,
    ) * base
}

// ---------------------------------------------------------------- tracks

/// The track points of every [`Group`], in its order.
pub fn groups(w: &World) -> Vec<Vec<Pt>> {
    let mut out = vec![Vec::new(); crate::gfx::GROUPS];
    let mut put = |g: Group, v: Vec<Pt>| {
        if let Some(slot) = out.get_mut(g as usize) {
            *slot = v;
        }
    };
    // The canoes: each crossing over the generation before landfall.
    let mut v = Vec::new();
    for (i, s) in SETTLEMENTS.iter().enumerate() {
        let Some(from) = s.from.and_then(|f| SETTLEMENTS.get(f)) else {
            continue;
        };
        let (a, b) = (dir(from.lat, from.lon), dir(s.lat, s.lon));
        let span = 60.0;
        for (u, p) in arc(a, b) {
            let bump = 1.0 + 0.012 * (u * std::f64::consts::PI).sin();
            v.push(pt(
                p * LIFT * bump,
                s.year - span * (1.0 - u) - YEAR0,
                CANOE,
                i,
            ));
        }
    }
    put(Group::Polynesia, v);
    let m: Vec<Pt> = sail(&MAGELLAN)
        .into_iter()
        .map(|(j, p)| pt(p * LIFT, j - epoch_magellan(), GOLD, 0))
        .collect();
    put(Group::Magellan, m);
    let mut v = Vec::new();
    for (i, voyage) in COOK.iter().enumerate() {
        let c = COOK_COLOURS.get(i).copied().unwrap_or(GOLD);
        v.extend(
            sail(voyage)
                .into_iter()
                .map(|(j, p)| pt(p * LIFT, j - epoch_cook(), c, i)),
        );
    }
    put(Group::Cook, v);
    let mut v = Vec::with_capacity(w.positions);
    for (i, s) in w.ships.iter().enumerate() {
        let c = nation_colour(s.nation);
        v.extend(
            s.fixes
                .iter()
                .map(|&(j, p)| pt(p * 1.002, j - epoch_logs(), c, i)),
        );
    }
    put(Group::Logbooks, v);
    let t0 = apollo::times().launch;
    let c = [0.9, 0.95, 1.0];
    put(
        Group::ApolloEarth,
        w.path
            .geo
            .iter()
            .map(|&(j, p)| pt(p / EARTH_KM, (j - t0) * 24.0, c, 0))
            .collect(),
    );
    put(
        Group::ApolloMoon,
        w.path
            .selene
            .iter()
            .map(|&(j, p)| pt(p / MOON_KM, (j - t0) * 24.0, c, 0))
            .collect(),
    );
    let mut v = Vec::new();
    for (i, e) in w.solar.probes.iter().enumerate() {
        let c = if i == 0 { V1 } else { V2 };
        v.extend(
            e.jd.iter()
                .zip(&e.pos)
                .map(|(j, p)| pt(*p, j - epoch_probes(), c, i)),
        );
    }
    put(Group::Probes, v);
    let mut v = Vec::new();
    for (i, e) in w.solar.planets.iter().enumerate() {
        let c = PLANETS.get(i).map(|p| p.3).unwrap_or([1.0; 3]);
        v.extend(
            e.jd.iter()
                .zip(&e.pos)
                .map(|(j, p)| pt(*p, j - epoch_probes(), c, i)),
        );
    }
    put(Group::Orbits, v);
    let flyby = |f: &crate::solar::Flyby, km: f64, e0: f64| {
        let mut v = Vec::new();
        let mut add = |e: &Ephem, c: [f32; 3], i: usize| {
            v.extend(
                e.jd.iter()
                    .zip(&e.pos)
                    .map(|(j, p)| pt(*p / km, (j - e0) * 24.0, c, i)),
            )
        };
        add(&f.probe, V1, 0);
        for (i, (_, e, _)) in f.moons.iter().enumerate() {
            add(e, [0.7, 0.75, 0.8], i + 1);
        }
        v
    };
    put(
        Group::Jupiter,
        flyby(&w.solar.jupiter, JUPITER_KM, epoch_jupiter()),
    );
    put(
        Group::Saturn,
        flyby(&w.solar.saturn, SATURN_KM, epoch_saturn()),
    );
    out
}

// ---------------------------------------------------------------- scenes

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Title,
    Lapita,
    East,
    Triangle,
    Magellan,
    Cook,
    Logbooks,
    Winds,
    Liftoff,
    Translunar,
    Tranquility,
    Home,
    Launch,
    Jupiter,
    Saturn,
    Tour,
    Dot,
    Out,
    Outro,
}

struct SceneDef {
    start: f64,
    kind: Kind,
    title: &'static str,
    sub: &'static str,
    act: &'static str,
}

const I: &str = "I / CANOES";
const II: &str = "II / SAIL";
const III: &str = "III / UP";
const IV: &str = "IV / OUT";

const SCENES: [SceneDef; 19] = [
    SceneDef {
        start: 0.0,
        kind: Kind::Title,
        title: "",
        sub: "",
        act: "",
    },
    SceneDef {
        start: 10.0,
        kind: Kind::Lapita,
        title: "LAPITA",
        sub: "OUT OF THE BISMARCKS, INTO THE OPEN OCEAN",
        act: I,
    },
    SceneDef {
        start: 26.0,
        kind: Kind::East,
        title: "EAST POLYNESIA",
        sub: "AFTER A PAUSE OF TWO THOUSAND YEARS, THE LONG CROSSINGS",
        act: I,
    },
    SceneDef {
        start: 44.0,
        kind: Kind::Triangle,
        title: "THE TRIANGLE",
        sub: "HAWAI'I, RAPA NUI, AOTEAROA: FOUND BY CANOE",
        act: I,
    },
    SceneDef {
        start: 56.0,
        kind: Kind::Magellan,
        title: "MAGELLAN AND ELCANO",
        sub: "THE FIRST TIME ROUND THE WORLD",
        act: II,
    },
    SceneDef {
        start: 72.0,
        kind: Kind::Cook,
        title: "COOK",
        sub: "THREE VOYAGES, ICE TO ICE",
        act: II,
    },
    SceneDef {
        start: 88.0,
        kind: Kind::Logbooks,
        title: "THE LOGBOOKS",
        sub: "EVERY NOON POSITION OF 1,973 SHIPS",
        act: II,
    },
    SceneDef {
        start: 104.0,
        kind: Kind::Winds,
        title: "THE TRADE WINDS",
        sub: "THE ROUTES THE WIND MADE, DRAWN BY SHIPS",
        act: II,
    },
    SceneDef {
        start: 116.0,
        kind: Kind::Liftoff,
        title: "APOLLO 11",
        sub: "LIFTOFF, 16 JULY 1969",
        act: III,
    },
    SceneDef {
        start: 124.0,
        kind: Kind::Translunar,
        title: "TRANSLUNAR",
        sub: "THREE DAYS FALLING TOWARDS THE MOON",
        act: III,
    },
    SceneDef {
        start: 140.0,
        kind: Kind::Tranquility,
        title: "TRANQUILITY BASE",
        sub: "THIRTY ORBITS AND A LANDING",
        act: III,
    },
    SceneDef {
        start: 150.0,
        kind: Kind::Home,
        title: "HOME",
        sub: "BACK TO THE PACIFIC",
        act: III,
    },
    SceneDef {
        start: 156.0,
        kind: Kind::Launch,
        title: "TWO VOYAGERS",
        sub: "AUGUST AND SEPTEMBER 1977",
        act: IV,
    },
    SceneDef {
        start: 166.0,
        kind: Kind::Jupiter,
        title: "JUPITER",
        sub: "VOYAGER 1, MARCH 1979",
        act: IV,
    },
    SceneDef {
        start: 178.0,
        kind: Kind::Saturn,
        title: "SATURN",
        sub: "VOYAGER 1, NOVEMBER 1980",
        act: IV,
    },
    SceneDef {
        start: 190.0,
        kind: Kind::Tour,
        title: "THE GRAND TOUR",
        sub: "VOYAGER 2 TO URANUS AND NEPTUNE",
        act: IV,
    },
    SceneDef {
        start: 200.0,
        kind: Kind::Dot,
        title: "A PALE BLUE DOT",
        sub: "VOYAGER 1 LOOKS BACK, 14 FEBRUARY 1990",
        act: IV,
    },
    SceneDef {
        start: 212.0,
        kind: Kind::Out,
        title: "INTERSTELLAR",
        sub: "PAST THE EDGE OF THE SUN'S WIND",
        act: IV,
    },
    SceneDef {
        start: 220.0,
        kind: Kind::Outro,
        title: "",
        sub: "",
        act: "",
    },
];

pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.start).collect()
}

fn scene_at(t: f64) -> (usize, &'static SceneDef, f64) {
    let i = SCENES.iter().rposition(|s| s.start <= t).unwrap_or(0);
    let s = SCENES.get(i).unwrap_or(&SCENES[0]);
    let end = SCENES.get(i + 1).map_or(LENGTH, |n| n.start);
    (i, s, end - s.start)
}

// ---------------------------------------------------------------- helpers

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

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

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// The date as the HUD says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Date {
    /// A year (astronomical: 0 is 1 BC).
    Year(f64),
    /// A day.
    Day(f64),
    /// A moment, to the minute (UTC).
    Moment(f64),
}

impl Date {
    pub fn text(self) -> String {
        match self {
            Date::Year(y) => {
                let y = y.round() as i64;
                if y <= 0 {
                    format!("{} BC", 1 - y)
                } else {
                    format!("AD {y}")
                }
            }
            Date::Day(j) => {
                let (y, m, d, _) = civil(j);
                format!(
                    "{d} {} {y}",
                    MONTHS.get((m - 1) as usize).copied().unwrap_or("")
                )
            }
            Date::Moment(j) => {
                let (y, m, d, h) = civil(j);
                let mins = (h * 60.0).floor() as i64;
                format!(
                    "{d} {} {y} {:02}:{:02} UTC",
                    MONTHS.get((m - 1) as usize).copied().unwrap_or(""),
                    mins / 60,
                    mins % 60
                )
            }
        }
    }
}

/// Mission elapsed time as "MET 102:45:40".
fn met(hours: f64) -> String {
    let s = (hours * 3600.0).max(0.0) as i64;
    format!("MET {:03}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// A camera on the globe over (lat, lon) at `dist` Earth radii from the
/// centre, looking at the centre, north up.
fn orbit(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
    let eye = dir(lat, lon) * dist;
    Camera::look(
        Space::Globe,
        eye,
        DVec3::ZERO,
        DVec3::Y,
        fov,
        (dist - 1.0).max(0.01) * 0.2,
        None,
    )
}

/// The Sun for a globe camera over (lat, lon): from over the viewer's
/// shoulder (a lit face), or `night` turning it away.
fn sun_for(lat: f64, lon: f64, night: f64) -> DVec3 {
    let day = dir((lat + 25.0).clamp(-60.0, 60.0), lon + 35.0);
    let dark = dir(lat * 0.3 - 10.0, lon + 140.0);
    day.lerp(dark, night).normalize_or(DVec3::Y)
}

/// A globe without today's city lights (the past).
fn past_globe() -> GlobeU {
    GlobeU {
        look: [1.0, 0.0, 0.3, 1.0],
        look2: [0.25, 0.004, 0.025, 0.0],
        ..GlobeU::default()
    }
}

fn look_at(space: Space, eye: DVec3, target: DVec3, fov: f64) -> Camera {
    let d = (target - eye).length();
    Camera::look(
        space,
        eye,
        target,
        DVec3::Y,
        fov,
        (d * 1e-4).max(1e-6),
        None,
    )
}

/// The heliocentric frame (AU; the engine's units are only nominal there).
const SUN_SPACE: Space = Space::Ecliptic { era: 0.0 };

/// The galactic plane in the ecliptic frame: the sky turned so the Milky
/// Way lies where it really does (its north pole at ecliptic longitude
/// 180, latitude 29.8).
fn sky() -> SkyU {
    let pole = data::ecl(
        (29.81f64.to_radians()).cos() * (180.02f64.to_radians()).cos(),
        (29.81f64.to_radians()).cos() * (180.02f64.to_radians()).sin(),
        (29.81f64.to_radians()).sin(),
    );
    let x = pole.cross(DVec3::Y).normalize_or(DVec3::X);
    let z = x.cross(pole);
    // Rows: the sky's axes in the view's frame.
    let m = DMat3::from_cols(x, pole, z).transpose().as_mat3();
    SkyU {
        to_sky: glam::Mat4::from_mat3(m).to_cols_array_2d(),
        look: [0.5, 0.45, 0.45, 0.0],
    }
}

// ---------------------------------------------------------------- shots

/// What a moment of a scene shows, before the titles.
struct Shot {
    camera: Camera,
    /// The direction to the Sun in the camera's space.
    sun: DVec3,
    globe: Option<GlobeU>,
    stars: Option<SkyU>,
    trails: Vec<(Group, TrailU)>,
    sprites: Vec<Sprite>,
    bodies: Vec<Body>,
    date: Option<Date>,
    numbers: Vec<String>,
    /// Labels on the picture: text and where (in the camera's space).
    labels: Vec<(String, DVec3)>,
    /// A line of what just happened, shown big under the date.
    event: Option<String>,
    credit: &'static str,
    /// The sunbeam's screen direction (the Pale Blue Dot).
    flare: f32,
}

impl Shot {
    fn new(camera: Camera, sun: DVec3) -> Shot {
        Shot {
            camera,
            sun,
            globe: None,
            stars: Some(SkyU {
                look: [0.5, 0.45, 0.8, 0.0],
                ..SkyU::default()
            }),
            trails: Vec::new(),
            sprites: Vec::new(),
            bodies: Vec::new(),
            date: None,
            numbers: Vec::new(),
            labels: Vec::new(),
            event: None,
            credit: "",
            flare: 0.0,
        }
    }
}

const POLY_CREDIT: &str = "DATES: RADIOCARBON RECONSTRUCTIONS (WILMSHURST ET AL. 2011, BURLEY ET AL. 2012) / ROUTES DRAWN AS GREAT CIRCLES";
const SAIL_CREDIT: &str =
    "WAYPOINTS FROM THE JOURNALS / LEGS DRAWN AS GREAT CIRCLES / EARTH: NASA BLUE MARBLE";
const CLIWOC_CREDIT: &str =
    "CLIWOC 2.1 SHIPS' LOGBOOKS (CC BY 3.0) VIA CLIWOC SLIM, ARRIBAS-BEL 2020 (CC BY 4.0)";
const APOLLO_CREDIT: &str =
    "MOON: JPL HORIZONS / PATH: COMPUTED IN EARTH-MOON GRAVITY BETWEEN THE MISSION'S REAL TIMES";
const PROBE_CREDIT: &str = "VOYAGERS AND PLANETS: JPL HORIZONS";

/// The settlements reached by `year`, their canoes in flight, labels.
fn canoes(year: f64, s: &mut Shot, label_new: bool) -> usize {
    let mut reached = 0;
    for (i, st) in SETTLEMENTS.iter().enumerate() {
        let p = dir(st.lat, st.lon) * LIFT;
        if year >= st.year {
            reached += 1;
            let fresh = ((year - st.year) / 80.0).clamp(0.0, 1.0) as f32;
            s.sprites.push(Sprite::ring(
                p,
                14.0 + 10.0 * (1.0 - fresh),
                [0.4, 1.0, 0.9, 1.0],
            ));
            if label_new || i == 0 {
                let when = if st.year <= 0.0 {
                    format!("{} BC", 1.0 - st.year)
                } else {
                    format!("AD {}", st.year)
                };
                s.labels.push((format!("{} {when}", st.name), p));
            }
        } else if let Some(from) = st.from.and_then(|f| SETTLEMENTS.get(f)) {
            // On the way: the canoe's place along its crossing.
            let u = 1.0 - (st.year - year) / 60.0;
            if (0.0..1.0).contains(&u) {
                let a = dir(from.lat, from.lon);
                let b = dir(st.lat, st.lon);
                let at = arc(a, b);
                let k = ((u * (at.len() - 1) as f64) as usize).min(at.len().saturating_sub(1));
                if let Some((_, q)) = at.get(k) {
                    s.sprites
                        .push(Sprite::glow(*q * LIFT * 1.01, 22.0, [0.6, 1.4, 1.2, 1.0]));
                }
            }
        }
    }
    reached
}

/// The last waypoint event of `w` reached by `j`, if it was recent.
fn event_of(w: &[Waypoint], j: f64, within_days: f64) -> Option<(&'static str, DVec3)> {
    w.iter()
        .rev()
        .find(|((y, m, d), _, _, text)| !text.is_empty() && jd(*y, *m, *d, 12.0) <= j)
        .filter(|((y, m, d), ..)| j - jd(*y, *m, *d, 12.0) < within_days)
        .map(|(_, lat, lon, text)| (*text, dir(*lat, *lon) * LIFT))
}

/// Ships at sea on `j` (a fix within 6 days either side) and where.
fn at_sea(w: &World, j: f64) -> Vec<(Nation, DVec3)> {
    let mut out = Vec::new();
    for s in &w.ships {
        let i = s.fixes.partition_point(|f| f.0 <= j);
        if let (Some(a), Some(b)) = (
            i.checked_sub(1).and_then(|k| s.fixes.get(k)),
            s.fixes.get(i),
        ) && b.0 - a.0 < 6.0
        {
            let u = ((j - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0);
            out.push((s.nation, a.1.lerp(b.1, u).normalize_or(a.1)));
        }
    }
    out
}

fn shot(w: &World, kind: Kind, u: f64, local: f64, p: &Pulse) -> Shot {
    match kind {
        Kind::Title => {
            let lon = -175.0 + local * 1.2;
            let eye = dir(-12.0, lon) * 3.3;
            let east = DVec3::Y.cross(eye).normalize_or(DVec3::X);
            let camera = Camera::look(Space::Globe, eye, -east * 0.4, DVec3::Y, 30.0, 0.4, None);
            let mut s = Shot::new(camera, sun_for(-12.0, lon, 0.3));
            s.globe = Some(past_globe());
            s.stars = Some(SkyU {
                look: [0.9, 0.8, 1.0, 0.3],
                ..SkyU::default()
            });
            s
        }
        Kind::Lapita | Kind::East | Kind::Triangle => {
            let (year, lat, lon, dist) = match kind {
                Kind::Lapita => (
                    lerp(-1420.0, -760.0, smooth(0.05, 0.95, u)),
                    lerp(-8.0, -16.0, u),
                    lerp(156.0, 176.0, u),
                    lerp(2.5, 2.25, u),
                ),
                Kind::East => {
                    // The long pause flies by, then the crossings.
                    let y = if u < 0.22 {
                        lerp(-760.0, 1000.0, smooth(0.0, 0.22, u))
                    } else {
                        lerp(1000.0, 1300.0, smooth(0.22, 0.95, u))
                    };
                    (
                        y,
                        lerp(-16.0, -10.0, u),
                        lerp(-172.0, -150.0, u),
                        lerp(2.4, 2.8, u),
                    )
                }
                _ => (
                    lerp(1300.0, 1500.0, u),
                    lerp(-12.0, -6.0, u),
                    lerp(-160.0, -165.0, u),
                    lerp(2.9, 3.5, smooth(0.0, 1.0, u)),
                ),
            };
            let mut s = Shot::new(orbit(lat, lon, dist, 34.0), sun_for(lat, lon, 0.15));
            s.globe = Some(past_globe());
            s.trails.push((
                Group::Polynesia,
                TrailU::new((year - YEAR0) as f32, 120.0, 0.55, 2.6)
                    .gain(1.0 + p.bell * 0.5)
                    .head(2.0)
                    .limb(),
            ));
            let n = canoes(year, &mut s, true);
            s.date = Some(Date::Year(year));
            s.numbers = vec![
                format!("{n} ISLAND GROUPS SETTLED"),
                "DATES ARE RADIOCARBON RECONSTRUCTIONS".into(),
            ];
            if kind == Kind::Triangle {
                let corner = |i: usize| {
                    SETTLEMENTS
                        .get(i)
                        .map(|s| dir(s.lat, s.lon))
                        .unwrap_or(DVec3::Z)
                };
                let (h, r, a) = (corner(11), corner(12), corner(13));
                // The triangle's area on the sphere: its spherical excess.
                let ang = |x: DVec3, y: DVec3, z: DVec3| {
                    let (b, c) = (
                        (y - x * x.dot(y)).normalize(),
                        (z - x * x.dot(z)).normalize(),
                    );
                    b.dot(c).clamp(-1.0, 1.0).acos()
                };
                let excess = ang(h, r, a) + ang(r, a, h) + ang(a, h, r) - std::f64::consts::PI;
                let area = excess * EARTH_KM * EARTH_KM / 1e6;
                s.numbers = vec![
                    format!(
                        "HAWAI'I TO AOTEAROA {} KM",
                        thousands(great_km(h, a).round() as i64)
                    ),
                    format!("TRIANGLE: {area:.0} MILLION SQ KM OF OCEAN"),
                    "BY STARS, SWELLS AND BIRDS".into(),
                ];
                for (x, y) in [(h, r), (r, a), (a, h)] {
                    for (k, (_, q)) in arc(x, y).iter().enumerate() {
                        if k % 3 == 0 && smooth(0.1, 0.5, u) * 60.0 > k as f64 * 0.5 {
                            s.sprites
                                .push(Sprite::glow(*q * LIFT, 4.0, [1.0, 0.8, 0.5, 0.6]));
                        }
                    }
                }
            }
            s.credit = POLY_CREDIT;
            s
        }
        Kind::Magellan => {
            let track = sail(&MAGELLAN);
            let (j0, j1) = (
                track.first().map_or(0.0, |f| f.0),
                track.last().map_or(0.0, |f| f.0),
            );
            let j = lerp(j0, j1, smooth(0.02, 0.97, u));
            let (at, km) = sailed(&track, j);
            let (lag, _) = sailed(&track, j - 40.0);
            let g = Geodetic::from_globe(lag.to_array());
            let mut s = Shot::new(
                orbit(g.lat.clamp(-40.0, 40.0), g.lon, 2.7, 36.0),
                sun_for(g.lat, g.lon, 0.1),
            );
            s.globe = Some(past_globe());
            s.trails.push((
                Group::Magellan,
                TrailU::new((j - epoch_magellan()) as f32, 60.0, 0.6, 2.6)
                    .gain(1.3)
                    .head(2.5)
                    .limb(),
            ));
            s.sprites.push(Sprite::star(
                at * 1.004,
                40.0 + 16.0 * p.bell,
                [2.0, 1.5, 0.8, 1.0],
            ));
            // The ships: Santiago wrecked, San Antonio turned home, Concepcion
            // burnt, Trinidad left at Tidore.
            let lost = [(1520, 5, 22), (1520, 11, 8), (1521, 5, 2), (1521, 12, 21)];
            let ships = 5 - lost
                .iter()
                .filter(|&&(y, m, d)| jd(y, m, d, 0.0) <= j)
                .count();
            s.date = Some(Date::Day(j));
            s.numbers = vec![
                format!("{ships} SHIP{}", if ships == 1 { "" } else { "S" }),
                format!("{} KM SAILED", thousands(km.round() as i64)),
            ];
            if let Some((text, where_)) = event_of(&MAGELLAN, j, 80.0) {
                s.event = Some(text.into());
                s.labels.push((String::new(), where_));
            }
            s.credit = SAIL_CREDIT;
            s
        }
        Kind::Cook => {
            let j0 = jd(1768, 8, 26, 0.0);
            let j1 = jd(1780, 10, 4, 0.0);
            let j = lerp(j0, j1, smooth(0.02, 0.97, u));
            let lon = lerp(140.0, 250.0, u);
            let lat = lerp(-38.0, -20.0, smooth(0.5, 1.0, u));
            let mut s = Shot::new(orbit(lat, lon, 3.1, 36.0), sun_for(lat, lon, 0.1));
            s.globe = Some(past_globe());
            s.trails.push((
                Group::Cook,
                TrailU::new((j - epoch_cook()) as f32, 120.0, 0.55, 2.4)
                    .gain(1.2)
                    .head(2.0)
                    .limb(),
            ));
            let mut km = 0.0;
            let mut voyage = 0;
            for (i, v) in COOK.iter().enumerate() {
                let track = sail(v);
                let (start, end) = (
                    track.first().map_or(0.0, |f| f.0),
                    track.last().map_or(0.0, |f| f.0),
                );
                let (at, k) = sailed(&track, j);
                km += k;
                if j >= start {
                    voyage = i + 1;
                }
                if j >= start && j <= end {
                    let c = COOK_COLOURS.get(i).copied().unwrap_or(GOLD);
                    s.sprites.push(Sprite::star(
                        at * 1.004,
                        34.0 + 12.0 * p.bell,
                        [c[0] * 2.0, c[1] * 2.0, c[2] * 2.0, 1.0],
                    ));
                }
                if let Some((text, where_)) = event_of(v, j, 150.0) {
                    s.event = Some(text.into());
                    s.labels.push((String::new(), where_));
                }
            }
            s.date = Some(Date::Day(j));
            s.numbers = vec![
                format!("VOYAGE {voyage} OF 3"),
                format!("{} KM SAILED", thousands(km.round() as i64)),
            ];
            s.credit = SAIL_CREDIT;
            s
        }
        Kind::Logbooks | Kind::Winds => {
            let (j, lat, lon, dist) = if kind == Kind::Logbooks {
                (
                    lerp(
                        jd(1750, 1, 1, 0.0),
                        jd(1855, 12, 31, 0.0),
                        smooth(0.0, 0.98, u),
                    ),
                    lerp(20.0, 5.0, u),
                    lerp(-40.0, -15.0, u),
                    lerp(2.5, 2.8, u),
                )
            } else {
                (
                    jd(1856, 1, 1, 0.0),
                    lerp(0.0, -20.0, u),
                    lerp(-20.0, 90.0, smooth(0.0, 1.0, u)),
                    2.9,
                )
            };
            let mut s = Shot::new(orbit(lat, lon, dist, 36.0), sun_for(lat, lon, 0.1));
            s.globe = Some(past_globe());
            let now = (j - epoch_logs()) as f32;
            let trail = if kind == Kind::Logbooks {
                TrailU::new(now, 90.0, 0.06 * smooth(0.3, 1.0, u) as f32, 1.4)
                    .gain(0.8)
                    .gap(8.0)
                    .head(1.5)
                    .limb()
            } else {
                TrailU::new(now, 1e6, 0.5, 1.0)
                    .gain(0.045 + 0.015 * p.bell)
                    .gap(8.0)
                    .limb()
            };
            s.trails.push((Group::Logbooks, trail));
            let ships = at_sea(w, j);
            if kind == Kind::Logbooks {
                for (n, q) in &ships {
                    let c = nation_colour(*n);
                    s.sprites.push(Sprite::glow(
                        *q * 1.004,
                        9.0,
                        [c[0] * 1.6, c[1] * 1.6, c[2] * 1.6, 1.0],
                    ));
                }
            }
            let logged = w.fix_dates.partition_point(|&d| d <= j);
            s.date = Some(Date::Year(civil(j).0 as f64));
            s.numbers = if kind == Kind::Logbooks {
                vec![
                    format!("{} SHIPS AT SEA", ships.len()),
                    format!("{} POSITIONS LOGGED", thousands(logged as i64)),
                ]
            } else {
                let [b, n, e, f] = w.nations;
                vec![
                    format!(
                        "{} LOGBOOKS, {} NOON POSITIONS",
                        thousands(w.ships.len() as i64),
                        thousands(w.positions as i64)
                    ),
                    format!("BRITISH {b} / DUTCH {n} / SPANISH {e} / FRENCH {f}"),
                ]
            };
            s.labels = vec![
                ("CAPE OF GOOD HOPE".into(), dir(-34.4, 18.5) * LIFT),
                ("CAPE HORN".into(), dir(-56.0, -67.3) * LIFT),
                ("THE DOLDRUMS".into(), dir(4.0, -25.0) * LIFT),
                ("BATAVIA".into(), dir(-6.1, 106.8) * LIFT),
                ("THE ROARING FORTIES".into(), dir(-39.0, 62.0) * LIFT),
            ];
            s.credit = CLIWOC_CREDIT;
            s
        }
        Kind::Liftoff | Kind::Translunar | Kind::Home => apollo_shot(w, kind, u, p),
        Kind::Tranquility => moon_shot(w, u, p),
        Kind::Launch | Kind::Tour | Kind::Out | Kind::Outro => sun_shot(w, kind, u, p),
        Kind::Jupiter | Kind::Saturn => flyby_shot(w, kind, u, p),
        Kind::Dot => dot_shot(w, u),
    }
}

/// The Earth in Apollo's frame at `jd`, as the engine's globe draws it,
/// centred at `centre` with `radius` (view units).
fn earth_in(space: Space, centre: DVec3, radius: f64) -> GlobeU {
    GlobeU {
        centre: [
            centre.x as f32,
            centre.y as f32,
            centre.z as f32,
            radius as f32,
        ],
        to_planet: to_planet(space),
        // No city lights: the engine's are from 1994.
        look: [1.0, 0.0, 0.5, 1.0],
        ..GlobeU::default()
    }
}

fn apollo_shot(w: &World, kind: Kind, u: f64, p: &Pulse) -> Shot {
    let t = apollo::times();
    let j = match kind {
        Kind::Liftoff => lerp(
            t.launch - 4.0 / 86_400.0,
            t.orbit + 0.03,
            smooth(0.0, 1.0, u).powf(1.6),
        ),
        Kind::Translunar => lerp(t.tli - 0.01, t.loi + 0.02, smooth(0.0, 1.0, u)),
        _ => lerp(t.tei, t.splash, smooth(0.0, 0.92, u)),
    };
    let space = apollo_space(j);
    let craft = w.path.at(j) / EARTH_KM;
    let moon = w.moon.at(j) / EARTH_KM;
    let sun = apollo::sun_dir(j);
    let camera = match kind {
        Kind::Liftoff => {
            let pad = apollo::on_earth(apollo::PAD.0, apollo::PAD.1, 0.0, j) / EARTH_KM;
            let up = pad.normalize();
            let east = DVec3::Y.cross(up).normalize_or(DVec3::X);
            let eye = up * lerp(1.06, 1.5, smooth(0.0, 1.0, u)) - east * lerp(0.05, 0.35, u)
                + up.cross(east) * 0.08;
            look_at(space, eye, craft.lerp(up, 0.3), 50.0)
        }
        Kind::Translunar => {
            // Out from the Earth to the whole arc, then in on the Moon.
            let wide = smooth(0.0, 0.55, u);
            let close = smooth(0.7, 1.0, u);
            let mid = moon * lerp(0.05, 0.5, wide);
            let side = moon.cross(DVec3::Y).normalize_or(DVec3::X);
            let far = mid + DVec3::Y * lerp(6.0, 45.0, wide) + side * lerp(3.0, 30.0, wide)
                - moon.normalize() * lerp(4.0, 10.0, wide);
            let near = moon + DVec3::Y * 1.2 + side * 1.5 - moon.normalize() * 2.0;
            look_at(space, far.lerp(near, close), mid.lerp(moon, close), 45.0)
        }
        _ => {
            // By the Earth, the path coming in from behind the camera.
            let out = craft.normalize_or(DVec3::X);
            let side = out.cross(DVec3::Y).normalize_or(DVec3::Z);
            let eye = out * lerp(5.0, 3.0, u) + side * 1.6 + DVec3::Y * 0.9;
            look_at(space, eye, out * 0.6, 45.0)
        }
    };
    let mut s = Shot::new(camera, sun);
    s.globe = Some(earth_in(space, DVec3::ZERO, 1.0));
    let hours = (j - t.launch) * 24.0;
    s.trails.push((
        Group::ApolloEarth,
        TrailU::new(hours as f32, 400.0, 0.6, 2.0)
            .gain(1.4)
            .head(1.5),
    ));
    s.sprites.push(Sprite::star(
        craft,
        26.0 + 10.0 * p.kick,
        [1.6, 1.8, 2.2, 1.0],
    ));
    let moon_dir = (moon - DVec3::from_array([0.0; 3])).normalize_or(DVec3::X);
    s.bodies.push(Body::new(
        moon,
        MOON_KM / EARTH_KM,
        DVec3::Y,
        -moon_dir,
        sun,
        Skin::Moon,
        [1.0; 3],
    ));
    s.sprites
        .push(Sprite::glow(moon, 16.0, [1.0, 1.0, 0.95, 1.0]));
    s.labels.push(("THE MOON".into(), moon));
    let alt = w.path.at(j).length() - EARTH_KM;
    s.date = Some(Date::Moment(j));
    s.numbers = vec![
        met(hours),
        format!("{} KM FROM EARTH", thousands(alt.max(0.0).round() as i64)),
        format!("{:.2} KM/S", w.path.speed(j)),
    ];
    if kind == Kind::Translunar {
        s.numbers.push(format!(
            "TLI {:.2} KM/S, PERISELENE {:.0} KM (COMPUTED)",
            w.path.tli_speed, w.path.periselene_km
        ));
    }
    s.event = match kind {
        Kind::Liftoff if j > t.launch => Some("LIFTOFF 13:32 UTC".into()),
        Kind::Translunar if j < t.tli + 0.3 => Some("TRANSLUNAR INJECTION".into()),
        Kind::Translunar if j > t.loi - 0.2 => Some("BEHIND THE MOON".into()),
        Kind::Home if u > 0.9 => Some(format!(
            "SPLASHDOWN: {} HOURS AFTER LIFTOFF",
            ((t.splash - t.launch) * 24.0).round()
        )),
        _ => None,
    };
    s.credit = APOLLO_CREDIT;
    s
}

fn moon_shot(w: &World, u: f64, p: &Pulse) -> Shot {
    let t = apollo::times();
    let j = lerp(t.loi - 0.01, t.tei + 0.04, smooth(0.0, 1.0, u));
    let space = apollo_space(j);
    let geo = w.moon.at(j);
    let earth = -geo / MOON_KM;
    let sun = apollo::sun_dir(j);
    let to_earth = earth.normalize_or(DVec3::X);
    let craft = w.path.at(j);
    let rel = (craft - geo) / MOON_KM;
    // Tranquility Base on the Moon, its near side to the Earth.
    let east = DVec3::Y.cross(to_earth).normalize_or(DVec3::Z);
    let (la, lo) = (
        apollo::TRANQUILITY.0.to_radians(),
        apollo::TRANQUILITY.1.to_radians(),
    );
    let base =
        (to_earth * la.cos() * lo.cos() + east * la.cos() * lo.sin() + DVec3::Y * la.sin()) * 1.002;
    // Over the near side's sunlit half, where Tranquility Base is.
    let lit = (sun - to_earth * sun.dot(to_earth)).normalize_or(east);
    let yaw = lerp(-0.3, 0.3, u);
    let back = glam::DQuat::from_axis_angle(DVec3::Y, yaw)
        * (to_earth * 0.6 + lit * 0.7 + DVec3::Y * 0.3).normalize();
    let eye = back * lerp(4.0, 3.2, smooth(0.0, 1.0, u));
    let mut s = Shot::new(look_at(space, eye, DVec3::ZERO, 38.0), sun);
    s.globe = Some(earth_in(space, earth, EARTH_KM / MOON_KM));
    s.bodies.push(Body::new(
        DVec3::ZERO,
        1.0,
        DVec3::Y,
        to_earth,
        sun,
        Skin::Moon,
        [1.0; 3],
    ));
    let hours = (j - t.launch) * 24.0;
    s.trails.push((
        Group::ApolloMoon,
        TrailU::new(hours as f32, 2.0, 0.18, 1.8)
            .gain(1.5)
            .head(2.0),
    ));
    s.sprites
        .push(Sprite::star(rel, 24.0 + 8.0 * p.kick, [1.6, 1.8, 2.2, 1.0]));
    let orbits = ((j - t.loi) * 24.0 / 2.0).floor().max(0.0) as i64 + 1;
    s.date = Some(Date::Moment(j));
    s.numbers = vec![
        met(hours),
        format!("LUNAR ORBIT {}", orbits.min(30)),
        format!(
            "{:.0} KM ABOVE THE MOON (COMPUTED)",
            rel.length() * MOON_KM - MOON_KM
        ),
    ];
    if j > t.landing {
        s.sprites
            .push(Sprite::ring(base, 18.0, [1.0, 0.85, 0.5, 1.0]));
        if base.dot(eye - base) > 0.0 {
            s.labels.push(("TRANQUILITY BASE".into(), base));
        }
    }
    s.event = if j > t.landing && j < t.step + 0.05 {
        Some(
            if j < t.step {
                "THE EAGLE HAS LANDED 20:17 UTC"
            } else {
                "FIRST STEP 02:56 UTC"
            }
            .into(),
        )
    } else if j > t.liftoff && j < t.liftoff + 0.3 {
        Some("LIFTOFF FROM THE MOON".into())
    } else if j > t.tei {
        Some("TRANSEARTH INJECTION".into())
    } else {
        None
    };
    s.labels.push(("EARTH".into(), earth * 1.0));
    s.credit = "MOON: NASA LRO LROC / JPL HORIZONS / ORBIT: COMPUTED (CIRCULAR, 111 KM)";
    s
}

/// The Sun as a star sprite, the planets as points on their orbits.
fn solar_system(w: &World, j: f64, s: &mut Shot, scale: f64, labels: bool) {
    s.sprites
        .push(Sprite::star(DVec3::ZERO, 70.0, [3.0, 2.6, 2.0, 1.0]));
    s.trails.push((
        Group::Orbits,
        TrailU::new((j - epoch_probes()) as f32, 1e7, 1.0, 1.2).gain(0.25),
    ));
    for (i, (name, _, _, c)) in PLANETS.iter().enumerate() {
        let q = w.planet(i, j);
        s.sprites.push(Sprite::glow(
            q,
            12.0,
            [c[0] * 1.5, c[1] * 1.5, c[2] * 1.5, 1.0],
        ));
        if labels && (i > 0 || scale < 15.0) {
            s.labels.push(((*name).into(), q));
        }
    }
}

fn probes(w: &World, j: f64, s: &mut Shot, p: &Pulse) {
    s.trails.push((
        Group::Probes,
        TrailU::new((j - epoch_probes()) as f32, 1e6, 1.0, 2.2)
            .gain(1.3)
            .head(2.0),
    ));
    for (i, c) in [V1, V2].iter().enumerate() {
        let e = &w.solar.probes;
        if e.get(i).is_some_and(|e| j >= e.first_jd()) {
            let q = w.probe(i, j);
            s.sprites.push(Sprite::star(
                q,
                30.0 + 10.0 * p.lead,
                [c[0] * 2.0, c[1] * 2.0, c[2] * 2.0, 1.0],
            ));
            s.labels.push((format!("VOYAGER {}", i + 1), q));
        }
    }
}

fn speed(e: &Ephem, j: f64) -> f64 {
    (e.at(j + 0.5) - e.at(j - 0.5)).length() * AU_KM / 86_400.0
}

fn sun_shot(w: &World, kind: Kind, u: f64, p: &Pulse) -> Shot {
    let now = |e: &Ephem| e.last_jd();
    let v1 = w.solar.probes.first();
    let (j, eye, target) = match kind {
        Kind::Launch => {
            let j = lerp(
                jd(1977, 8, 15, 0.0),
                jd(1979, 3, 5, 0.0),
                smooth(0.0, 1.0, u),
            );
            let jup = w.planet(1, jd(1979, 3, 5, 0.0));
            let mid = jup * 0.45;
            (
                j,
                mid + DVec3::Y * lerp(7.0, 8.5, u) - jup.normalize() * 2.0
                    + jup.cross(DVec3::Y).normalize() * lerp(-1.5, 1.5, u),
                mid,
            )
        }
        Kind::Tour => {
            let j = lerp(
                jd(1979, 7, 1, 0.0),
                jd(1989, 9, 1, 0.0),
                smooth(0.0, 1.0, u),
            );
            let nep = w.planet(4, jd(1989, 8, 25, 0.0));
            let mid = nep * 0.45;
            (
                j,
                mid + DVec3::Y * lerp(48.0, 56.0, u) - nep.normalize() * 22.0
                    + nep.cross(DVec3::Y).normalize() * lerp(-10.0, 10.0, u),
                mid,
            )
        }
        Kind::Out => {
            let end = v1.map_or(jd(2026, 11, 1, 0.0), now);
            let j = lerp(jd(1990, 2, 14, 0.0), end, smooth(0.0, 0.9, u));
            let d = glide(60.0, 520.0, smooth(0.0, 1.0, u));
            let target = w.probe(0, end) * 0.35;
            (
                j,
                target + DVec3::new(0.4, 0.7, 0.6).normalize() * d,
                target,
            )
        }
        _ => {
            let end = v1.map_or(jd(2026, 11, 1, 0.0), now);
            let a = u * 0.6;
            // Far out: the Sun a star, the probes two sparks.
            (
                end,
                DVec3::new(a.cos(), 0.4, a.sin()) * 2500.0 + DVec3::new(0.0, -600.0, 0.0),
                DVec3::new(0.0, 1400.0, 0.0),
            )
        }
    };
    let mut s = Shot::new(look_at(SUN_SPACE, eye, target, 42.0), DVec3::Y);
    s.stars = Some(SkyU {
        look: [
            if kind == Kind::Out {
                0.5 + 0.4 * u as f32
            } else {
                0.5
            },
            0.45,
            0.45,
            0.0,
        ],
        ..sky()
    });
    let scale = (eye - target).length();
    solar_system(w, j, &mut s, scale, kind != Kind::Outro);
    probes(w, j, &mut s, p);
    s.date = Some(Date::Day(j));
    let dist = |i: usize| w.probe(i, j).length();
    s.numbers = vec![
        format!("VOYAGER 1 {:.1} AU", dist(0)),
        format!("VOYAGER 2 {:.1} AU", dist(1)),
    ];
    match kind {
        Kind::Launch => {
            if let Some(e) = v1 {
                s.numbers.push(format!("VOYAGER 1 {:.1} KM/S", speed(e, j)));
            }
        }
        Kind::Tour => {
            let enc = [
                ((1979, 7, 9), "JUPITER"),
                ((1981, 8, 25), "SATURN"),
                ((1986, 1, 24), "URANUS"),
                ((1989, 8, 25), "NEPTUNE"),
            ];
            if let Some((_, n)) = enc
                .iter()
                .rev()
                .find(|((y, m, d), _)| jd(*y, *m, *d, 0.0) <= j)
            {
                s.event = Some(format!("VOYAGER 2 AT {n}"));
            }
            s.numbers
                .push("THE ONLY VISITOR URANUS AND NEPTUNE HAVE HAD".into());
        }
        Kind::Out => {
            // Where each crossed the heliopause, from their tracks.
            for (i, (y, m, d)) in [(2012, 8, 25), (2018, 11, 5)].iter().enumerate() {
                let jc = jd(*y, *m, *d, 0.0);
                if j >= jc {
                    let q = w.probe(i, jc);
                    s.sprites.push(Sprite::ring(q, 22.0, [1.0, 0.6, 0.9, 1.0]));
                    s.labels
                        .push((format!("HELIOPAUSE {y} {:.0} AU", q.length()), q));
                }
            }
            let lh = dist(0) * AU_KM / 299_792.458 / 3600.0;
            s.numbers
                .push(format!("LIGHT FROM VOYAGER 1: {lh:.1} HOURS"));
        }
        _ => {}
    }
    s.credit = PROBE_CREDIT;
    s
}

fn flyby_shot(w: &World, kind: Kind, u: f64, p: &Pulse) -> Shot {
    let jup = kind == Kind::Jupiter;
    let (f, km, e0) = if jup {
        (&w.solar.jupiter, JUPITER_KM, epoch_jupiter())
    } else {
        (&w.solar.saturn, SATURN_KM, epoch_saturn())
    };
    let closest = f
        .probe
        .jd
        .iter()
        .zip(&f.probe.pos)
        .min_by(|a, b| a.1.length().total_cmp(&b.1.length()))
        .map(|(j, q)| (*j, q.length()))
        .unwrap_or((e0, 0.0));
    let j = closest.0 + lerp(-1.6, 1.4, smooth(0.0, 1.0, u));
    let craft = f.probe.at(j) / km;
    let helio = w.planet(if jup { 1 } else { 2 }, j);
    let sun = -helio.normalize_or(DVec3::X);
    let pole = if jup { jupiter_pole() } else { saturn_pole() };
    // Behind the probe, looking at the planet, swinging round as it passes.
    let out = craft.normalize_or(DVec3::X);
    let eye = craft
        + out * lerp(10.0, 6.0, smooth(0.3, 0.6, u))
        + pole * lerp(5.0, 2.5, u)
        + out.cross(pole).normalize_or(DVec3::Z) * 3.0;
    let mut s = Shot::new(look_at(SUN_SPACE, eye, craft * 0.25, 48.0), sun);
    s.stars = Some(sky());
    let meridian = spin(pole, j, if jup { 9.925 } else { 10.56 });
    let body = if jup {
        Body::new(
            DVec3::ZERO,
            1.0,
            pole,
            meridian,
            sun,
            Skin::Jupiter,
            [1.0; 3],
        )
    } else {
        Body::new(
            DVec3::ZERO,
            1.0,
            pole,
            meridian,
            sun,
            Skin::Saturn,
            [1.0; 3],
        )
        .ringed(1.24, 2.33)
    };
    s.bodies.push(body.exposure(1.1));
    let colours: [[f32; 3]; 5] = if jup {
        [
            [1.0, 0.9, 0.45],
            [0.95, 0.92, 0.85],
            [0.7, 0.65, 0.6],
            [0.45, 0.42, 0.4],
            [1.0; 3],
        ]
    } else {
        [
            [0.95, 0.75, 0.4],
            [0.85, 0.85, 0.85],
            [0.9, 0.9, 0.9],
            [0.92, 0.92, 0.95],
            [0.8, 0.8, 0.8],
        ]
    };
    let mut nearest_moon: Option<(&str, f64)> = None;
    for (i, (name, e, r)) in f.moons.iter().enumerate() {
        let q = e.at(j) / km;
        let c = colours.get(i).copied().unwrap_or([0.8; 3]);
        s.bodies.push(Body::new(
            q,
            *r / km,
            pole,
            sun.cross(pole),
            sun,
            Skin::Plain,
            c,
        ));
        s.sprites.push(Sprite::glow(
            q,
            6.0,
            [c[0] * 0.8, c[1] * 0.8, c[2] * 0.8, 1.0],
        ));
        s.labels.push(((*name).into(), q));
        let near =
            e.jd.iter()
                .zip(&e.pos)
                .zip(f.probe.pos.iter())
                .map(|((_, m), v)| (*m - *v).length())
                .fold(f64::MAX, f64::min);
        if i == 0 && !jup {
            nearest_moon = Some((name, near - r));
        }
    }
    let hours = (j - e0) * 24.0;
    s.trails.push((
        if jup { Group::Jupiter } else { Group::Saturn },
        TrailU::new(hours as f32, 30.0, 0.5, 2.0)
            .gain(1.2)
            .head(2.0),
    ));
    s.sprites.push(Sprite::star(
        craft,
        30.0 + 10.0 * p.lead,
        [V1[0] * 2.0, V1[1] * 2.0, V1[2] * 2.0, 1.0],
    ));
    s.labels.push(("VOYAGER 1".into(), craft));
    let dist = f.probe.at(j).length();
    let v = (f.probe.at(j + 1.0 / 1440.0) - f.probe.at(j - 1.0 / 1440.0)).length() / 120.0;
    s.date = Some(Date::Moment(j));
    s.numbers = vec![
        format!("{} KM FROM THE CENTRE", thousands(dist.round() as i64)),
        format!("{v:.1} KM/S"),
    ];
    s.numbers.push(format!(
        "CLOSEST {} KM",
        thousands(closest.1.round() as i64)
    ));
    if let Some((n, d)) = nearest_moon {
        s.numbers
            .push(format!("{n}: {} KM ABOVE IT", thousands(d.round() as i64)));
    }
    if (j - closest.0).abs() < 0.25 {
        s.event = Some("CLOSEST APPROACH".into());
    }
    s.credit = if jup {
        "TRACKS: JPL HORIZONS / JUPITER: NASA/JPL/SSI CASSINI MAP PIA07782"
    } else {
        "TRACKS: JPL HORIZONS / SATURN: BANDS AND RINGS DRAWN FROM THEIR RADII"
    };
    s
}

/// Voyager 1 on 14 February 1990: the planets from 40 AU, then the
/// narrow-angle camera's field round the Earth.
fn dot_shot(w: &World, u: f64) -> Shot {
    let j = jd(1990, 2, 14, 4.8);
    let v1 = w.probe(0, j);
    let earth = w.planet(0, j);
    let to_earth = earth - v1;
    let to_sun = -v1;
    let fov = glide(40.0, 0.42, smooth(0.25, 0.85, u));
    // From just behind the probe at first, then from its own camera.
    let back = smooth(0.0, 0.3, u);
    let eye = v1 - to_earth.normalize() * lerp(2.0, 0.0, back) + DVec3::Y * lerp(0.6, 0.0, back);
    let mut s = Shot::new(look_at(SUN_SPACE, eye, earth, fov), DVec3::Y);
    s.stars = Some(sky());
    s.sprites
        .push(Sprite::star(DVec3::ZERO, 60.0, [3.0, 2.6, 2.0, 1.0]));
    for (i, (name, _, _, c)) in PLANETS.iter().enumerate() {
        let q = w.planet(i, j);
        let size = if i == 0 { 3.0 } else { 8.0 };
        let gain = if i == 0 { 4.0 } else { 1.3 };
        s.sprites.push(Sprite::glow(
            q,
            size,
            [c[0] * gain, c[1] * gain, c[2] * gain, 1.0],
        ));
        if i > 0 && u < 0.4 {
            s.labels.push(((*name).into(), q));
        }
    }
    // The scattered sunlight the frame caught, as a beam across the Earth.
    if u > 0.55 {
        s.sprites.push(Sprite {
            k: [3.0, 0.75, 0.66, 0.0],
            ..Sprite::glow(
                earth,
                4000.0,
                [0.9, 0.8, 0.65, 0.3 * smooth(0.55, 0.8, u) as f32],
            )
        });
    }
    if u > 0.75 {
        s.labels.push(("EARTH".into(), earth));
    }
    let km = to_earth.length() * AU_KM;
    let arcsec = (12_742.0 / km).to_degrees() * 3600.0;
    let sun_angle = to_earth
        .normalize()
        .dot(to_sun.normalize())
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees();
    let up = (v1.y / v1.length()).asin().to_degrees();
    s.date = Some(Date::Moment(j));
    s.numbers = vec![
        format!("{:.2} BILLION KM", km / 1e9),
        format!("{up:.0} DEG ABOVE THE PLANE OF THE PLANETS"),
        format!("EARTH {arcsec:.3} ARCSEC ACROSS, {sun_angle:.1} DEG FROM THE SUN"),
    ];
    s.event = if u > 0.8 {
        Some("THAT'S US".into())
    } else {
        None
    };
    s.credit = "POSITIONS: JPL HORIZONS / VIEW COMPUTED FOR VOYAGER 1'S NARROW-ANGLE CAMERA";
    s
}

/// Where `p` (in the camera's space) falls on a `size` frame, if in front.
fn project(camera: &Camera, p: DVec3, size: [u32; 2]) -> Option<(f32, f32)> {
    let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
    let c = camera.view_proj(aspect) * p.as_vec3().extend(1.0);
    if c.w <= 0.0 {
        return None;
    }
    let (x, y) = (c.x / c.w, c.y / c.w);
    ((-1.0..1.0).contains(&x) && (-1.0..1.0).contains(&y)).then(|| {
        (
            (x * 0.5 + 0.5) * size[0] as f32,
            (0.5 - y * 0.5) * size[1] as f32,
        )
    })
}

/// Is `p` on the globe's near side from `camera` (globe scenes only)?
fn facing(camera: &Camera, p: DVec3) -> bool {
    !matches!(camera.space, Space::Globe) || p.normalize_or(DVec3::Y).dot(camera.eye - p) > 0.0
}

const CREDITS: [&str; 10] = [
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO",
    "SHIPS' LOGBOOKS: CLIWOC 2.1, GARCIA-HERRERA ET AL. (CC BY 3.0) / CLIWOC SLIM, D. ARRIBAS-BEL (CC BY 4.0)",
    "VOYAGERS, PLANETS, MOONS, THE MOON: NASA JPL HORIZONS",
    "PACIFIC DATES: WILMSHURST ET AL. 2008, 2011; BURLEY ET AL. 2012; DENHAM ET AL. 2012; PETCHEY 2001, 2014",
    "WAYPOINTS: PIGAFETTA'S ACCOUNT, COOK'S JOURNALS / APOLLO 11 TIMES: NASA MISSION REPORT",
    "EARTH: NASA BLUE MARBLE, DMSP LIGHTS / MOON: NASA LRO LROC / JUPITER: NASA/JPL/SSI CASSINI",
    "MODELLED: GREAT-CIRCLE LEGS, APOLLO'S COMPUTED PATH, SATURN'S LOOK",
    "",
    "VOYAGER 1 IS STILL TALKING TO US. ITS SIGNAL TAKES ALMOST A DAY TO ARRIVE.",
    "",
];

const GREETINGS: &str = "GREETINGS TO THE NAVIGATORS OF THE LAPITA CANOES, MAU PIAILUG AND THE CREW OF HOKULE'A, ANTONIO PIGAFETTA WHO KEPT THE DIARY, EVERY MIDSHIPMAN WHO WROTE DOWN NOON, THE CLIWOC TRANSCRIBERS, MARGARET HAMILTON, LINDA MORABITO, CANDY HANSEN, THE DEEP SPACE NETWORK STILL LISTENING AT CANBERRA, MADRID AND GOLDSTONE ... AND YOU, ON THE PALE BLUE DOT ...      ";

/// The frame at `clock`.
pub fn frame(w: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t.clamp(0.0, LENGTH);
    let (index, sc, dur) = scene_at(t);
    let local = t - sc.start;
    let u = (local / dur).clamp(0.0, 1.0);
    let p = music::pulse(t);
    let mut s = shot(w, sc.kind, u, local, &p);
    // The air breathes with the held notes.
    if let Some(g) = &mut s.globe {
        g.look[3] *= 1.0 + 0.3 * p.drone;
    }
    let (wd, ht) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.0).min(1.0) * ((LENGTH - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if index > 0 && local < 0.9 {
        (local / 0.9) as f32
    } else {
        0.0
    };
    let launch = if sc.kind == Kind::Liftoff {
        0.5 * (-(local - 1.0).max(0.0) * 2.5).exp() * smooth(0.9, 1.0, local)
    } else {
        0.0
    } as f32;
    let flash = launch + p.kick * 0.03;
    let flare = s.flare;
    let post = PostU {
        a: [
            fade as f32,
            flash,
            0.04 + p.kick * 0.08 + p.lead * 0.05,
            0.07,
        ],
        b: [t as f32, 0.22, 0.8, 0.0],
        c: [1.0 / wd, 1.0 / ht, 0.0, 0.0],
        d: [wipe, 0.0, 0.0, flare],
    };
    let mut glyphs = Vec::new();
    titles(
        &mut glyphs,
        sc,
        index,
        &s,
        t as f32,
        local as f32,
        dur as f32,
        size,
        levels,
    );
    let logo = match sc.kind {
        Kind::Title => Some(LogoU {
            a: [
                smooth(0.5, 7.5, local) as f32 * (1.0 - smooth(dur - 1.2, dur, local) as f32),
                p.kick,
                (0.3 * (local * 0.3).sin()) as f32,
                1.0,
            ],
            b: [3.5, 0.0, 0.0, 0.0],
        }),
        Kind::Outro => Some(LogoU {
            a: [
                smooth(0.2, 3.0, local) as f32,
                p.lead,
                (0.25 * (local * 0.3).sin()) as f32,
                0.8,
            ],
            b: [10.0, 0.0, 0.0, 0.0],
        }),
        _ => None,
    };
    FrameDesc {
        stage: Stage {
            clock,
            sun: (Stage::sun_from(s.camera.space, s.sun), 1.0),
            views: vec![View::full(s.camera)],
        },
        stars: s.stars,
        globe: s.globe,
        bodies: s.bodies,
        trails: s.trails,
        sprites: s.sprites,
        logo,
        glyphs,
        post,
    }
}

/// The titles, the date and numbers, the labels, the credit line and the
/// analyser; the credits and greetings at the end.
#[allow(clippy::too_many_arguments)]
fn titles(
    glyphs: &mut Vec<Glyph>,
    sc: &SceneDef,
    index: usize,
    s: &Shot,
    t: f32,
    local: f32,
    dur: f32,
    size: [u32; 2],
    levels: &Levels,
) {
    let mut hud = Hud::new(glyphs, t, size);
    let u = hud.unit;
    let st = t - local;
    let out = 1.0 - ((local - (dur - 0.8)) / 0.8).clamp(0.0, 1.0);
    let white = [0.95, 0.93, 0.88, out];
    let amber = [1.0, 0.76, 0.4, out];
    let pale = [0.7, 0.82, 0.9, 0.85 * out];
    match sc.kind {
        Kind::Title => {
            hud.centred(
                "HOW WE LEFT HOME",
                hud.h * 0.7,
                3.0,
                [1.0, 0.82, 0.5, out],
                st + 4.5,
                0.8,
            );
            hud.centred(
                "CANOES, SAILS, ROCKETS, PROBES: ON THEIR REAL ROUTES",
                hud.h * 0.7 + 46.0 * u,
                1.8,
                pale,
                st + 6.0,
                0.5,
            );
        }
        Kind::Outro => {
            let mut y = hud.h * 0.58;
            for (i, line) in CREDITS.iter().enumerate() {
                if line.is_empty() {
                    y += 12.0 * u;
                    continue;
                }
                hud.centred(
                    line,
                    y,
                    1.35,
                    [0.85, 0.88, 0.9, 1.0],
                    st + 0.5 + i as f32 * 0.3,
                    0.5,
                );
                y += 24.0 * u;
            }
            hud.scroller(
                GREETINGS,
                hud.h - 70.0 * u,
                3.0,
                st + 1.0,
                300.0,
                hud::rainbow,
            );
        }
        _ => {
            hud.text_at(
                sc.title,
                60.0 * u,
                hud.h - 190.0 * u,
                5.0,
                white,
                st + 0.3,
                1.0,
            );
            hud.text_at(
                sc.sub,
                62.0 * u,
                hud.h - 140.0 * u,
                2.0,
                pale,
                st + 0.8,
                0.5,
            );
            hud.text_at(
                sc.act,
                60.0 * u,
                50.0 * u,
                2.0,
                [0.6, 0.7, 0.8, 0.8 * out],
                st + 0.2,
                0.4,
            );
            let count = format!("{:02}/{:02}", index, SCENES.len() - 2);
            hud.text_at(
                &count,
                60.0 * u,
                80.0 * u,
                1.6,
                [0.5, 0.55, 0.6, 0.7 * out],
                -100.0,
                0.3,
            );
            if let Some(d) = s.date {
                let date = d.text();
                let dw = hud.width(&date, 4.0);
                hud.text_at(
                    &date,
                    hud.w - dw - 60.0 * u,
                    50.0 * u,
                    4.0,
                    amber,
                    -100.0,
                    0.9,
                );
            }
            for (i, n) in s.numbers.iter().enumerate() {
                hud.right(
                    n,
                    (110.0 + 30.0 * i as f32) * u,
                    2.0,
                    pale,
                    st + 1.0 + i as f32 * 0.3,
                );
            }
            if let Some(e) = &s.event {
                hud.right(
                    e,
                    (110.0 + 30.0 * s.numbers.len() as f32 + 20.0) * u,
                    2.4,
                    [1.0, 0.9, 0.6, out],
                    -100.0,
                );
            }
            hud.text_at(
                s.credit,
                62.0 * u,
                hud.h - 60.0 * u,
                1.3,
                [0.5, 0.55, 0.6, 0.7 * out],
                st + 1.5,
                0.2,
            );
            for (text, p) in &s.labels {
                if !facing(&s.camera, *p) {
                    continue;
                }
                if let Some((x, y)) = project(&s.camera, *p, size) {
                    if text.is_empty() {
                        continue;
                    }
                    hud.text_at(
                        text,
                        x + 14.0 * u,
                        y - 6.0 * u,
                        1.5,
                        [1.0, 0.92, 0.8, 0.9 * out],
                        st + 0.8,
                        0.6,
                    );
                }
            }
        }
    }
    hud.spectrum(levels, 0.8, 60.0, hud::heat);
}

// ---------------------------------------------------------------- explore

/// The free mode: the Earth with every route and logbook (drag to turn,
/// wheel to zoom, a/d to scrub through the centuries), or (S) the solar
/// system with the Voyagers (a/d scrub 1977 to today).
pub struct Explore {
    lat: f64,
    lon: f64,
    dist: f64,
    /// 0..1 through the centuries (the Earth) or the Voyagers' years.
    when: f64,
    scrub: f64,
    space: bool,
    last: f32,
}

impl engine::Explore for Explore {
    fn new(_t: f32) -> Explore {
        Explore {
            lat: 25.0,
            lon: 30.0,
            dist: 1.0,
            when: 1.0,
            scrub: 0.0,
            space: true,
            last: 0.0,
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        match key {
            "a" | "," => self.scrub = if self.scrub < 0.0 { 0.0 } else { -1.0 },
            "d" | "." => self.scrub = if self.scrub > 0.0 { 0.0 } else { 1.0 },
            " " => self.scrub = 0.0,
            "s" => self.space = !self.space,
            "1" => (self.space, self.when) = (false, 0.3),
            "2" => (self.space, self.when) = (false, 0.9),
            "3" => (self.space, self.when) = (true, 0.3),
            "4" => (self.space, self.when) = (true, 1.0),
            _ => {}
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 180.0 / f64::from(h.max(1.0));
        self.lon -= f64::from(dx) * k;
        self.lat = (self.lat + f64::from(dy) * k).clamp(-85.0, 85.0);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (self.dist * 0.85f64.powf(f64::from(steps))).clamp(0.08, 8.0);
    }
}

pub fn explore(
    e: &mut Explore,
    w: &World,
    clock: Clock,
    song: Clock,
    size: [u32; 2],
    levels: &Levels,
) -> FrameDesc {
    let t = clock.t as f32;
    let dt = f64::from((t - e.last).clamp(0.0, 0.1));
    e.last = t;
    e.when = (e.when + e.scrub * dt * 0.03).clamp(0.0, 1.0);
    let p = music::pulse(song.t);
    let mut s = if e.space {
        let j = lerp(
            jd(1977, 8, 21, 0.0),
            w.solar
                .probes
                .first()
                .map_or(jd(2026, 11, 1, 0.0), Ephem::last_jd),
            e.when,
        );
        let d = 60.0 * e.dist;
        let eye = dir(e.lat, e.lon).normalize() * d;
        let eye = DVec3::new(eye.x, eye.y.abs().max(d * 0.1), eye.z);
        let mut s = Shot::new(look_at(SUN_SPACE, eye, DVec3::ZERO, 42.0), DVec3::Y);
        s.stars = Some(sky());
        solar_system(w, j, &mut s, d, true);
        probes(w, j, &mut s, &p);
        s.date = Some(Date::Day(j));
        s
    } else {
        let year = lerp(-1500.0, 1856.0, e.when);
        let j = jd_of_year(year);
        let dist = 1.0 + 2.0 * e.dist;
        let mut s = Shot::new(orbit(e.lat, e.lon, dist, 36.0), sun_for(e.lat, e.lon, 0.1));
        s.globe = Some(past_globe());
        s.trails.push((
            Group::Polynesia,
            TrailU::new((year - YEAR0) as f32, 1e5, 0.6, 2.0),
        ));
        s.trails.push((
            Group::Magellan,
            TrailU::new((j - epoch_magellan()) as f32, 1e7, 0.6, 2.0),
        ));
        s.trails.push((
            Group::Cook,
            TrailU::new((j - epoch_cook()) as f32, 1e7, 0.6, 2.0),
        ));
        s.trails.push((
            Group::Logbooks,
            TrailU::new((j - epoch_logs()) as f32, 1e7, 0.5, 1.1)
                .gain(0.1)
                .gap(8.0)
                .limb(),
        ));
        canoes(year, &mut s, false);
        s.date = Some(Date::Year(year));
        s
    };
    s.credit = "";
    let (wd, ht) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let u = hud.unit;
        if let Some(d) = s.date {
            let text = d.text();
            let dw = hud.width(&text, 4.0);
            hud.text_at(
                &text,
                hud.w - dw - 60.0 * u,
                50.0 * u,
                4.0,
                [1.0, 0.76, 0.4, 1.0],
                -100.0,
                0.9,
            );
        }
        hud.text_at(
            "EXPLORE",
            60.0 * u,
            hud.h - 150.0 * u,
            3.0,
            [0.95, 0.93, 0.88, 1.0],
            -100.0,
            0.8,
        );
        hud.text_at(
            "DRAG TURN / WHEEL ZOOM / A D SCRUB TIME / S EARTH OR SPACE / 1-4 ERAS / R REPLAY",
            62.0 * u,
            hud.h - 110.0 * u,
            1.6,
            [0.7, 0.8, 0.9, 0.8],
            -100.0,
            0.4,
        );
        for (text, q) in &s.labels {
            if facing(&s.camera, *q)
                && let Some((x, y)) = project(&s.camera, *q, size)
            {
                hud.text_at(
                    text,
                    x + 14.0 * u,
                    y - 6.0 * u,
                    1.4,
                    [1.0, 0.92, 0.8, 0.8],
                    -100.0,
                    0.5,
                );
            }
        }
        hud.spectrum(levels, 0.8, 60.0, hud::heat);
    }
    FrameDesc {
        stage: Stage {
            clock,
            sun: (Stage::sun_from(s.camera.space, s.sun), 1.0),
            views: vec![View::full(s.camera)],
        },
        stars: s.stars,
        globe: s.globe,
        bodies: s.bodies,
        trails: s.trails,
        sprites: s.sprites,
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.04 + p.kick * 0.06, 0.07],
            b: [t, 0.22, 0.8, 0.0],
            c: [1.0 / wd, 1.0 / ht, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_fill_the_song() {
        let mut last = -1.0;
        for s in SCENES {
            assert!(s.start > last, "{:?} starts after the one before", s.kind);
            last = s.start;
        }
        assert!(last < LENGTH);
        assert!(
            (engine::music::length(&music::Music) - LENGTH).abs() < 0.05,
            "the score lasts as long: {}",
            engine::music::length(&music::Music)
        );
    }

    #[test]
    fn dates_read_right() {
        assert_eq!(Date::Year(-887.0).text(), "888 BC");
        assert_eq!(Date::Year(1250.0).text(), "AD 1250");
        assert_eq!(Date::Day(jd(1519, 9, 20, 12.0)).text(), "20 SEP 1519");
        assert_eq!(
            Date::Moment(jd(1969, 7, 20, 20.0 + 17.0 / 60.0 + 0.001)).text(),
            "20 JUL 1969 20:17 UTC"
        );
        assert_eq!(met(102.7611), "MET 102:45:39");
        assert_eq!(thousands(-1234567), "-1,234,567");
    }

    #[test]
    fn voyages_sail_in_order() {
        let m = sail(&MAGELLAN);
        assert!(m.windows(2).all(|w| matches!(w, [a, b] if b.0 >= a.0)));
        let (_, km) = sailed(&m, f64::MAX);
        // Round the world and then some: the real voyage was about 60,000 km.
        assert!((45_000.0..80_000.0).contains(&km), "{km}");
    }

    #[test]
    fn arcs_stay_on_the_sphere() {
        let a = arc(dir(0.0, 170.0), dir(0.0, -170.0));
        assert!(a.iter().all(|(_, p)| (p.length() - 1.0).abs() < 1e-9));
        assert!(
            a.len() < 30,
            "the short way across the antimeridian: {}",
            a.len()
        );
    }
}
