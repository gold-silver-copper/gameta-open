//! The timeline: what each scene shows at each moment (the clock it sets,
//! the camera, what of the feeds is lit), its titles and numbers, the
//! credits, and the explore mode after the end.
//!
//! Two clocks run: the demo's seconds, and the planet's time ("sim"),
//! seconds from the moment the feeds were taken. Sim time runs at the real
//! rate except where a scene says otherwise (the aircraft at 120 times,
//! the ISS at 40 times, and the replay of the last 24 hours of
//! earthquakes); the Sun, the Moon, the ISS and the aircraft all follow it.

use crate::gfx::{DOT_SLOTS, FrameDesc, GlobeU, PointsU};
use crate::music::{self, Pulse};
use crate::orbit::{Fix, Orbit};
use crate::places::{self, CITIES, REGIONS};
use crate::sky;
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud};
use engine::layers::SkyU;
use engine::music::Levels;
use engine::world::{Camera, Space};
use glam::DVec3;

/// The demo's length, seconds.
pub const LENGTH: f64 = 212.0;
/// The quake replay: when it runs (demo seconds).
pub const QUAKE_START: f64 = 104.0;
pub const QUAKE_LEN: f64 = 26.0;
/// The replay's window: a day.
const DAY: f64 = 86_400.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Title,
    Now,
    DayNight,
    Moon,
    Flights,
    RegionA,
    RegionB,
    Quakes,
    Fires,
    Iss,
    Night,
    Outro,
}

pub struct SceneDef {
    pub start: f64,
    pub len: f64,
    pub kind: Kind,
    /// Sim seconds a demo second (the replay sets its own).
    pub rate: f64,
    pub act: &'static str,
    pub wipe: bool,
}

const I: &str = "I / NOW";
const II: &str = "II / THE BUSY HEMISPHERES";
const III: &str = "III / THE RESTLESS EARTH";
const IV: &str = "IV / OVERHEAD";

pub const SCENES: [SceneDef; 12] = [
    SceneDef { start: 0.0, len: 14.0, kind: Kind::Title, rate: 1.0, act: "", wipe: false },
    SceneDef { start: 14.0, len: 16.0, kind: Kind::Now, rate: 1.0, act: I, wipe: false },
    SceneDef { start: 30.0, len: 14.0, kind: Kind::DayNight, rate: 1.0, act: I, wipe: true },
    SceneDef { start: 44.0, len: 12.0, kind: Kind::Moon, rate: 1.0, act: I, wipe: true },
    SceneDef { start: 56.0, len: 16.0, kind: Kind::Flights, rate: 1.0, act: II, wipe: true },
    SceneDef { start: 72.0, len: 16.0, kind: Kind::RegionA, rate: 120.0, act: II, wipe: true },
    SceneDef { start: 88.0, len: 16.0, kind: Kind::RegionB, rate: 120.0, act: II, wipe: true },
    SceneDef { start: QUAKE_START, len: QUAKE_LEN, kind: Kind::Quakes, rate: 0.0, act: III, wipe: true },
    SceneDef { start: 130.0, len: 20.0, kind: Kind::Fires, rate: 1.0, act: III, wipe: true },
    SceneDef { start: 150.0, len: 24.0, kind: Kind::Iss, rate: 40.0, act: IV, wipe: true },
    SceneDef { start: 174.0, len: 22.0, kind: Kind::Night, rate: 1.0, act: IV, wipe: true },
    SceneDef { start: 196.0, len: 16.0, kind: Kind::Outro, rate: 1.0, act: "", wipe: true },
];

pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.start).collect()
}

fn scene_at(t: f64) -> (usize, &'static SceneDef) {
    let i = SCENES.iter().rposition(|s| s.start <= t).unwrap_or(0);
    (i, SCENES.get(i).unwrap_or(&SCENES[0]))
}

/// Sim seconds (from the epoch) at demo time `t`.
pub fn sim(t: f64) -> f64 {
    let mut off = 0.0;
    for s in &SCENES {
        if t < s.start {
            break;
        }
        let inside = (t - s.start).min(s.len);
        if s.kind == Kind::Quakes {
            if t < s.start + s.len {
                return off - DAY * (1.0 - replay_u(t));
            }
        } else {
            off += inside * s.rate;
        }
    }
    off
}

/// How far through the replay's day demo time `t` is (0..1).
fn replay_u(t: f64) -> f64 {
    ((t - QUAKE_START - 1.0) / (QUAKE_LEN - 2.0)).clamp(0.0, 1.0)
}

/// When (demo seconds) a quake `dt` seconds from the epoch strikes in the
/// replay, if it falls in the replay's day.
pub fn quake_at(dt: f64) -> Option<f64> {
    let end = sim(QUAKE_START + QUAKE_LEN);
    let u = (dt - (end - DAY)) / DAY;
    (0.0..=1.0).contains(&u).then_some(QUAKE_START + 1.0 + u * (QUAKE_LEN - 2.0))
}

// ---------------------------------------------------------------- what the timeline knows

/// A region the aircraft were counted in, and its records.
#[derive(Clone, Debug, Default)]
pub struct RegionStats {
    pub region: usize,
    pub count: usize,
    pub highest: (String, f32),
    pub fastest: (String, f32),
}

pub struct QuakeInfo {
    /// When it struck, seconds from the run's origin.
    pub dt: f64,
    pub mag: f32,
    pub lat: f64,
    pub lon: f64,
    pub place: String,
}

/// What the timeline needs to know of the feeds.
/// Which feeds were live when the acts began.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sources {
    pub flights: bool,
    pub quakes: bool,
    pub fires: bool,
    pub iss: bool,
}

pub struct World {
    /// The moment the acts are set at (Unix seconds): the run's origin, or
    /// the snapshot's when the aircraft could not be fetched.
    pub epoch: f64,
    /// The run's origin: the GPU's times are from it.
    pub origin: f64,
    /// The feeds as they stream.
    pub state: crate::feeds::Shared,
    pub live: Sources,
    pub recorded: f64,
    pub flights: usize,
    pub regions: [RegionStats; 2],
    pub quakes: Vec<QuakeInfo>,
    pub fires: usize,
    pub fire_power_gw: f64,
    pub fire_region: (usize, usize),
    pub orbit: Orbit,
    pub period_min: f64,
    /// The night scene's region, and the share of light in the dark then.
    pub night_region: usize,
    pub dark_share: f64,
}

// ---------------------------------------------------------------- helpers

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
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

fn latlon_text(lat: f64, lon: f64) -> String {
    format!("{:.1} {} {:.1} {}", lat.abs(), if lat >= 0.0 { "N" } else { "S" }, lon.abs(), if lon >= 0.0 { "E" } else { "W" })
}

fn wrap(lon: f64) -> f64 {
    (lon + 540.0).rem_euclid(360.0) - 180.0
}

/// A camera at `dist` Earth radii over (lat, lon), looking at the centre.
fn orbit_cam(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
    let eye = sky::dir(lat, lon) * dist;
    Camera::look(Space::Globe, eye, DVec3::ZERO, DVec3::Y, fov, ((dist - 1.0) * 0.2).max(0.002), None)
}

/// A camera `alt` radii up over a point `back` degrees south of (lat,
/// lon), looking at (lat, lon) on the ground.
fn tilt_cam(lat: f64, lon: f64, alt: f64, back: f64, fov: f64) -> Camera {
    let eye = sky::dir(lat - back, lon) * (1.0 + alt);
    let target = sky::dir(lat, lon);
    Camera::look(Space::Globe, eye, target, DVec3::Y, fov, (alt * 0.1).max(0.002), None)
}

// ---------------------------------------------------------------- shots

/// What a moment of a scene shows, before titles.
struct Shot {
    camera: Camera,
    globe: GlobeU,
    points: PointsU,
    title: String,
    sub: String,
    numbers: Vec<String>,
    labels: Vec<(String, DVec3)>,
    credit: &'static str,
}

impl Shot {
    fn new(camera: Camera) -> Shot {
        Shot {
            camera,
            globe: GlobeU {
                look: [1.0, 1.0, 1.0, 0.0],
                moon: [0.0; 4],
                moon_look: [0.0, 1.0, 0.02, 1.0],
                extra: [1.0, 1.0, 0.0, 0.0],
            },
            points: PointsU::default(),
            title: String::new(),
            sub: String::new(),
            numbers: Vec::new(),
            labels: Vec::new(),
            credit: "",
        }
    }
}

const SKY_CREDIT: &str = "SUN AND MOON COMPUTED FOR THIS MOMENT / IMAGERY: NASA BLUE MARBLE / LIGHTS: NASA DMSP";
const FLIGHT_CREDIT: &str = "AIRCRAFT: THE OPENSKY NETWORK, OPENSKY-NETWORK.ORG / FLOWN ON FROM THEIR LAST REPORT";
const QUAKE_CREDIT: &str = "EARTHQUAKES: USGS EARTHQUAKE HAZARDS PROGRAM, ALL OF THE PAST DAY";
const FIRE_CREDIT: &str = "FIRES: NASA FIRMS, MODIS COLLECTION 6.1 NEAR REAL TIME, PAST 24 HOURS";
const ISS_CREDIT: &str = "ISS: TWO-LINE ELEMENTS FROM CELESTRAK, SGP4";
const NIGHT_CREDIT: &str = "CITY LIGHTS: NASA DMSP 1994-95, NOT LIVE / THE DARK SIDE: COMPUTED FOR THIS MOMENT";

fn moon_into(g: &mut GlobeU, unix: f64) {
    let m = sky::moon_pos(unix);
    g.moon = [m.x as f32, m.y as f32, m.z as f32, 0.2727];
    g.moon_look[0] = 1.0;
}

/// The ISS's fix at sim second `s`.
fn iss(world: &World, s: f64) -> Option<Fix> {
    world.orbit.at(world.epoch + s)
}

/// The title's dots: the 5x7 letters of `text`, centred, in dots.
pub fn title_dots(text: &str) -> (Vec<[f32; 2]>, f32) {
    let mut dots = Vec::new();
    let n = text.chars().count();
    let cols = (n * 6).saturating_sub(1) as f32;
    for (ci, c) in text.chars().enumerate() {
        let bits = engine::font::glyph(c);
        for r in 0..7 {
            for cc in 0..5 {
                if bits >> (r * 5 + cc) & 1 == 1 {
                    dots.push([(ci * 6 + cc) as f32 - (cols - 1.0) * 0.5, 3.0 - r as f32]);
                }
            }
        }
    }
    (dots, cols)
}

fn title_into(p: &mut PointsU, camera: &Camera, form: f32) {
    let (dots, _) = title_dots("LIVE");
    let fwd = (camera.target - camera.eye).normalize_or(DVec3::Z);
    let right = fwd.cross(DVec3::Y).normalize_or(DVec3::X);
    let up = right.cross(fwd);
    let o = camera.eye + fwd * 1.3;
    let step = 0.026;
    let v = |d: DVec3| [d.x as f32, d.y as f32, d.z as f32, 0.0];
    p.title = [form, dots.len().min(DOT_SLOTS * 2) as f32, 0.0, 0.55];
    p.t_o = v(o);
    p.t_x = v(right * step);
    p.t_y = v(up * step);
    for (slot, pair) in p.dots.iter_mut().zip(dots.chunks(2)) {
        let a = pair.first().copied().unwrap_or([0.0; 2]);
        let b = pair.get(1).copied().unwrap_or(a);
        *slot = [a[0], a[1], b[0], b[1]];
    }
}

fn region(i: usize) -> (&'static str, f64, f64, f64) {
    REGIONS.get(i).copied().unwrap_or(("THE WORLD", 0.0, 0.0, 90.0))
}

fn focus(r: &(&str, f64, f64, f64)) -> [f32; 4] {
    let d = sky::dir(r.1, r.2);
    [d.x as f32, d.y as f32, d.z as f32, r.3.to_radians().cos() as f32]
}

fn shot(world: &World, kind: Kind, u: f64, local: f64, s: f64, p: &Pulse) -> Shot {
    let unix = world.epoch + s;
    let (slat, slon) = sky::subsolar(unix);
    let flights_text = format!("{} AIRCRAFT IN THE AIR", thousands(world.flights as i64));
    match kind {
        Kind::Title => {
            let r = region(world.regions[0].region);
            let mut sh = Shot::new(orbit_cam(r.1 * 0.6, r.2, 3.4, 30.0));
            sh.globe.extra[0] = smooth(7.0, 13.0, local) as f32;
            sh.globe.moon_look[3] = 0.0;
            let form = (smooth(1.0, 5.5, local) * (1.0 - smooth(9.5, 13.5, local))) as f32;
            sh.points.show[0] = if local > 9.5 { 1.0 } else { 0.0 };
            sh.points.quake[3] = 1.0 + 1.5 * form + p.tick * 0.3;
            title_into(&mut sh.points, &sh.camera, form);
            sh.points.time = [s as f32, 0.0, 1.8, 6.0];
            sh
        }
        Kind::Now => {
            // Over the day side, the terminator coming round at the edge.
            let lon = wrap(slon - 55.0 + 10.0 * u);
            let lat = (slat * 0.6 + 12.0).clamp(-50.0, 50.0);
            let mut sh = Shot::new(orbit_cam(lat, lon, lerp(3.3, 2.9, u), 32.0));
            let (city, km) = places::nearest(slat, slon);
            sh.title = "THIS SECOND".into();
            sh.sub = "THE PLANET AS IT IS, NOW".into();
            sh.numbers = vec![
                format!("SUN OVERHEAD AT {}", latlon_text(slat, slon)),
                format!("NEAREST CITY: {city}, {} KM", thousands(km.round() as i64)),
                format!("SUN TIME AT GREENWICH {}", sky::hhmm(sky::solar_hours(unix, 0.0))),
            ];
            sh.labels = vec![("SUN OVERHEAD".into(), sky::dir(slat, slon) * 1.01)];
            sh.credit = SKY_CREDIT;
            sh
        }
        Kind::DayNight => {
            // Along the evening line: where the Sun is setting now, from
            // the south up to the north.
            let lon = wrap(slon + 90.0);
            let lat = lerp(-35.0, 40.0, smooth(0.0, 1.0, u));
            let mut sh = Shot::new(orbit_cam(lat, lon - 12.0, 2.5, 36.0));
            sh.globe.look[3] = 0.35 + 0.3 * p.chord;
            let sets = places::on_the_line(unix, false);
            let rises = places::on_the_line(unix, true);
            sh.title = "DAY AND NIGHT".into();
            sh.sub = "THE LINE THE SUN IS SETTING ON".into();
            sh.numbers = vec![
                format!("SUNSET NOW: {}", sets.first().copied().unwrap_or("OPEN SEA")),
                format!("SUNRISE NOW: {}", rises.first().copied().unwrap_or("OPEN SEA")),
                "THE TERMINATOR MOVES 1,670 KM AN HOUR AT THE EQUATOR".into(),
            ];
            for c in sets.iter().take(3) {
                if let Some(&(_, la, lo)) = CITIES.iter().find(|x| x.0 == *c) {
                    sh.labels.push((c.to_string(), sky::dir(la, lo) * 1.01));
                }
            }
            sh.credit = SKY_CREDIT;
            sh
        }
        Kind::Moon => {
            // From beyond the Earth's limb: the Moon rising over the air,
            // on a long lens.
            let m = sky::moon_pos(unix);
            let md = m.normalize_or(DVec3::Z);
            let up = md.cross(DVec3::Y).cross(md).normalize_or(DVec3::Y);
            let graze = up * lerp(0.998, 1.05, smooth(0.0, 0.9, u));
            let eye = graze + (graze - m).normalize_or(-md) * 2.4;
            let look = (m - eye).normalize_or(md) - up * 0.012;
            let camera = Camera::look(Space::Globe, eye, eye + look * 10.0, up, 3.2, 0.01, None);
            let mut sh = Shot::new(camera);
            moon_into(&mut sh.globe, unix);
            sh.globe.moon_look[3] = 0.0;
            let (lit, waxing) = sky::moon_phase(unix);
            let (mlat, mlon, dist) = sky::sublunar(unix);
            sh.title = "THE MOON".into();
            sh.sub = format!("{}, {:.0}% LIT", sky::phase_name(lit, waxing), lit * 100.0);
            sh.numbers = vec![
                format!("{} KM AWAY", thousands((dist * 6371.0 / 100.0).round() as i64 * 100)),
                format!("OVERHEAD AT {}", latlon_text(mlat, mlon)),
                "LIT BY THE SAME SUN AS THE EARTH".into(),
            ];
            sh.credit = "MOON: POSITION AND PHASE COMPUTED FOR THIS MOMENT (THE FACE IS NOT MAPPED)";
            sh
        }
        Kind::Flights => {
            let r = region(world.regions[0].region);
            let lon = wrap(r.2 + lerp(-25.0, 25.0, u));
            let mut sh = Shot::new(orbit_cam((r.1 * 0.7).clamp(-40.0, 40.0), lon, lerp(2.9, 2.4, u), 34.0));
            let reveal = smooth(0.05, 0.6, u);
            sh.points.show[0] = reveal as f32;
            sh.points.time = [s as f32, 0.0, 1.5, 6.0];
            sh.points.quake[3] = 1.0 + p.tick * 0.25;
            sh.title = "EVERY AIRLINER".into();
            sh.sub = "EVERY AIRCRAFT REPORTING ITS POSITION, NOW".into();
            sh.numbers = vec![
                format!("{} AIRCRAFT", thousands((world.flights as f64 * reveal).round() as i64)),
                "COLOUR BY HEIGHT: LOW AMBER, CRUISING BLUE".into(),
            ];
            sh.credit = FLIGHT_CREDIT;
            sh
        }
        Kind::RegionA | Kind::RegionB => {
            let st = if kind == Kind::RegionA { &world.regions[0] } else { &world.regions[1] };
            let r = region(st.region);
            let mut sh = Shot::new(tilt_cam(r.1 + lerp(-2.0, 2.0, u), r.2 + lerp(-6.0, 6.0, u), lerp(0.42, 0.34, u), 16.0, 44.0));
            sh.points.show[0] = 1.0;
            sh.points.time = [s as f32, 480.0, 1.6, 8.0];
            sh.points.focus = focus(&r);
            sh.points.quake[3] = 1.0 + p.tick * 0.3;
            sh.title = r.0.into();
            sh.sub = format!("{} AIRCRAFT OVER IT, THIS HOUR", thousands(st.count as i64));
            sh.numbers = vec![
                format!("SUN TIME {} AT {:.0} {}", sky::hhmm(sky::solar_hours(unix, r.2)), r.2.abs(), if r.2 >= 0.0 { "E" } else { "W" }),
                format!("HIGHEST: {} AT {} M", st.highest.0, thousands(st.highest.1.round() as i64)),
                format!("FASTEST: {} AT {} KM/H", st.fastest.0, thousands((st.fastest.1 * 3.6).round() as i64)),
                "TIME 120 TIMES FASTER".into(),
            ];
            sh.credit = FLIGHT_CREDIT;
            sh
        }
        Kind::Quakes => {
            // A turn round the planet while the day replays.
            let lon = wrap(-160.0 - 360.0 * smooth(0.0, 1.0, u) * 0.9);
            let mut sh = Shot::new(orbit_cam(lerp(15.0, -5.0, u), lon, lerp(2.6, 2.3, u), 34.0));
            sh.points.show[2] = 1.0;
            sh.points.quake = [(DAY / (QUAKE_LEN - 2.0)) as f32, 1.0, 1.0 + 0.3 * p.hit, 1.0];
            sh.points.time = [s as f32, 0.0, 1.5, 6.0];
            let shown: Vec<&QuakeInfo> = world.quakes.iter().filter(|q| q.dt <= unix - world.origin).collect();
            let since = (sim(QUAKE_START + QUAKE_LEN) - s) / 3600.0;
            sh.title = "THE RESTLESS EARTH".into();
            sh.sub = "EVERY EARTHQUAKE OF THE PAST DAY, REPLAYED".into();
            let when = if since < 0.05 { "NOW".to_string() } else { format!("{since:.0} HOURS AGO") };
            sh.numbers = vec![when, format!("{} EARTHQUAKES", shown.len())];
            if let Some(big) = shown.iter().max_by(|a, b| a.mag.total_cmp(&b.mag)) {
                sh.numbers.push(format!("LARGEST: M {:.1}", big.mag));
                sh.numbers.push(big.place.clone());
                sh.labels.push((format!("M {:.1}", big.mag), sky::dir(big.lat, big.lon) * 1.01));
            }
            sh.numbers.push("COLOUR BY DEPTH: SHALLOW RED, DEEP BLUE".into());
            sh.credit = QUAKE_CREDIT;
            sh
        }
        Kind::Fires => {
            let r = region(world.fire_region.0);
            let mut sh = Shot::new(tilt_cam(r.1, r.2 + lerp(-8.0, 8.0, u), lerp(0.7, 0.55, u), 18.0, 40.0));
            sh.points.show[1] = smooth(0.0, 0.3, u) as f32 * (1.0 + 0.3 * p.hit);
            sh.points.time = [s as f32, 0.0, 1.3, 6.0];
            sh.globe.look[0] = 0.75;
            sh.title = "FIRES".into();
            sh.sub = format!("{} SEEN FROM ORBIT IN A DAY", thousands(world.fires as i64));
            sh.numbers = vec![
                format!("{} OF THEM IN {}", thousands(world.fire_region.1 as i64), r.0),
                format!("BURNING AT {:.0} GW, SUMMED", world.fire_power_gw),
                "SAVANNA, FARMS, FORESTS, FLARES".into(),
            ];
            sh.credit = FIRE_CREDIT;
            sh
        }
        Kind::Iss => {
            let Some(now) = iss(world, s) else {
                return Shot::new(orbit_cam(slat, slon, 3.0, 34.0));
            };
            let ahead = iss(world, s + 60.0).map(|f| f.pos).unwrap_or(now.pos + DVec3::X * 0.01);
            let up = now.pos.normalize_or(DVec3::Y);
            let fwd = (ahead - now.pos).normalize_or(DVec3::X);
            let side = fwd.cross(up).normalize_or(DVec3::Z);
            let swing = lerp(-0.6, 0.6, smooth(0.0, 1.0, u));
            let eye = now.pos - fwd * 0.16 + up * 0.07 + side * (0.08 * swing);
            let target = now.pos + fwd * 0.2 - up * 0.08;
            let camera = Camera::look(Space::Globe, eye, target, up, 55.0, 0.002, None);
            let mut sh = Shot::new(camera);
            sh.points.show = [0.6, 0.0, 0.0, 1.0];
            sh.points.iss = [now.pos.x as f32, now.pos.y as f32, now.pos.z as f32, 1.0];
            sh.points.time = [s as f32, 160.0, 1.2, 4.0];
            sh.points.quake[3] = 0.8;
            let (city, km) = places::nearest(now.lat, now.lon);
            sh.title = "THE ISS".into();
            sh.sub = "THE ONE PLACE PEOPLE LIVE OFF THE PLANET".into();
            sh.numbers = vec![
                format!("{:.0} KM UP, {} KM/H", now.alt_km, thousands(now.speed_kmh.round() as i64)),
                format!("OVER {}", latlon_text(now.lat, now.lon)),
                format!("NEAREST CITY: {city}, {} KM", thousands(km.round() as i64)),
                format!("ROUND THE EARTH IN {:.0} MINUTES / TIME 40 TIMES FASTER", world.period_min),
            ];
            sh.credit = ISS_CREDIT;
            sh
        }
        Kind::Night => {
            let r = region(world.night_region);
            let lon = wrap(r.2 + lerp(-12.0, 12.0, u));
            let mut sh = Shot::new(orbit_cam(r.1 * 0.8, lon, lerp(2.2, 1.8, u), 36.0));
            sh.globe.look[2] = 1.0 + 0.25 * p.bell;
            sh.points.show[0] = 0.85;
            sh.points.time = [s as f32, 0.0, 1.1, 6.0];
            sh.points.quake[3] = 0.55;
            moon_into(&mut sh.globe, unix);
            sh.title = "THE NIGHT SIDE".into();
            sh.sub = format!("NIGHT OVER {}", r.0);
            sh.numbers = vec![
                format!("{:.0}% OF CITY LIGHTS IN THE DARK", world.dark_share * 100.0),
                flights_text,
                format!("SUN TIME {} AT {:.0} {}", sky::hhmm(sky::solar_hours(unix, r.2)), r.2.abs(), if r.2 >= 0.0 { "E" } else { "W" }),
            ];
            sh.credit = NIGHT_CREDIT;
            sh
        }
        Kind::Outro => {
            let lon = wrap(slon + 150.0 + 10.0 * u);
            let mut sh = Shot::new(orbit_cam(15.0, lon, lerp(2.6, 4.2, u), 30.0));
            sh.points.show = [1.0, 0.6, 0.5, 0.0];
            sh.points.time = [s as f32, 0.0, 1.1, 6.0];
            sh.points.quake[3] = 0.6;
            moon_into(&mut sh.globe, unix);
            sh
        }
    }
}

/// Where `p` (globe space) falls on a `size` frame, if in front.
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
    p.normalize_or(DVec3::Y).dot(camera.eye - p) > 0.0
}

/// The Sun on screen for the lens flare (uv), if it shows past the Earth.
fn flare(camera: &Camera, sun: DVec3, size: [u32; 2]) -> Option<(f32, f32)> {
    let ro = camera.eye;
    // Blocked by the Earth?
    let b = ro.dot(sun);
    let c = ro.length_squared() - 1.0;
    if b < 0.0 && b * b - c > 0.0 {
        return None;
    }
    let (x, y) = project(camera, ro + sun * 1000.0, size)?;
    Some((x / size[0] as f32, y / size[1] as f32))
}

pub const CREDITS: [&str; 9] = [
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO",
    "AIRCRAFT: THE OPENSKY NETWORK (M. SCHAFER ET AL. 2014), FOR NON-COMMERCIAL USE",
    "EARTHQUAKES: U.S. GEOLOGICAL SURVEY (PUBLIC DOMAIN)",
    "FIRES: NASA FIRMS / LANCE, MODIS C6.1 NRT (NASA OPEN DATA)",
    "ISS ELEMENTS: CELESTRAK / SGP4 / SUN AND MOON: ASTRONOMICAL ALMANAC FORMULAS",
    "BLUE MARBLE AND DMSP CITY LIGHTS: NASA (PUBLIC DOMAIN)",
    "THE AIRCRAFT FLY ON FROM THEIR LAST REPORT: A MODEL. THE CITY LIGHTS ARE FROM 1994.",
    "THE SCORE'S PULSE IS SET BY THE AIRCRAFT IN THE AIR. IT WILL NOT PLAY THE SAME AGAIN.",
    "",
];

const GREETINGS: &str = "GREETINGS TO THE OPENSKY RECEIVER HOSTS ON EVERY ROOF, THE SEISMOLOGISTS ON CALL TONIGHT, THE FIRE WATCHERS AT FIRMS, THE CREW OVERHEAD, AND YOU, ON THE PLANET, NOW ...      ";

/// The source line: LIVE, or when the snapshot was recorded.
fn source_text(world: &World) -> String {
    if world.live.flights {
        let mut missing = Vec::new();
        if !world.live.quakes {
            missing.push("QUAKES");
        }
        if !world.live.fires {
            missing.push("FIRES");
        }
        if !world.live.iss {
            missing.push("ISS");
        }
        if missing.is_empty() { "* LIVE".into() } else { format!("* LIVE / {} RECORDED {}", missing.join(", "), sky::date(world.recorded)) }
    } else {
        format!("RECORDED {} {} UTC", sky::date(world.recorded), sky::clock(world.recorded).get(..5).unwrap_or(""))
    }
}

/// The frame at `clock`.
pub fn frame(world: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let (index, sc) = scene_at(t);
    let u = ((t - sc.start) / sc.len).clamp(0.0, 1.0);
    let local = t - sc.start;
    let s = sim(t);
    let p = music::pulse(t);
    let mut sh = shot(world, sc.kind, u, local, s, &p);
    sh.globe.look[1] *= 1.0 + 0.25 * p.chord;
    let unix = world.epoch + s;
    sh.points.time[0] = (unix - world.origin) as f32;
    let sun = sky::sun_dir(unix);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.0).min(1.0) * ((LENGTH - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if sc.wipe && local < 0.9 { (local / 0.9) as f32 } else { 0.0 };
    let (fx, fy, fs) = match flare(&sh.camera, sun, size) {
        Some((x, y)) if sh.globe.moon_look[3] > 0.0 && sh.globe.extra[0] > 0.5 => (x, y, 0.8),
        _ => (0.0, 0.0, 0.0),
    };
    let post = PostU {
        a: [fade as f32, p.hit * 0.02, 0.04 + p.tick * 0.05, 0.06],
        b: [t as f32, 0.2, 0.7, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [wipe, fx, fy, fs],
    };
    let mut glyphs = Vec::new();
    titles(&mut glyphs, world, sc, index, &sh, t as f32, local as f32, unix, size, levels);
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun, 1.0),
            views: vec![View::full(sh.camera)],
        },
        globe: sh.globe,
        points: sh.points,
        stars: Some(SkyU::default()),
        glyphs,
        post,
        upload: None,
    }
}

/// The titles, the clock and numbers, the labels, the credit line and the
/// analyser; the credits and greetings at the end.
#[allow(clippy::too_many_arguments)]
fn titles(glyphs: &mut Vec<Glyph>, world: &World, sc: &SceneDef, index: usize, s: &Shot, t: f32, local: f32, unix: f64, size: [u32; 2], levels: &Levels) {
    let mut hud = Hud::new(glyphs, t, size);
    let u = hud.unit;
    let st = t - local;
    let dur = sc.len as f32;
    let out = 1.0 - ((local - (dur - 0.8)) / 0.8).clamp(0.0, 1.0);
    let white = [0.95, 0.95, 0.92, out];
    let amber = [1.0, 0.78, 0.42, 1.0];
    let pale = [0.72, 0.84, 0.95, 0.85 * out];
    let live = world.live.flights;
    let blink = if live { 0.55 + 0.45 * (t * 3.0).sin().abs() } else { 1.0 };
    let badge = if live { [1.0, 0.25, 0.2, blink] } else { [0.8, 0.82, 0.85, 0.9] };
    match sc.kind {
        Kind::Title => {
            let date = format!("{} / {} UTC", sky::date(unix), sky::clock(unix));
            hud.centred(&date, hud.h * 0.74, 2.6, [1.0, 0.85, 0.6, out], st + 4.5, 0.8);
            hud.centred(&source_text(world), hud.h * 0.74 + 44.0 * u, 2.0, badge, st + 6.0, 0.6);
            hud.centred("THE PLANET AT THE MOMENT THIS RUNS", hud.h * 0.74 + 84.0 * u, 1.7, pale, st + 7.0, 0.5);
        }
        Kind::Outro => {
            hud.centred("LIVE", hud.h * 0.2, 9.0, [0.95, 0.95, 0.92, 1.0], st + 0.3, 1.2);
            hud.centred(&source_text(world), hud.h * 0.2 + 80.0 * u, 2.0, badge, st + 0.6, 0.6);
            let mut y = hud.h * 0.56;
            for (i, line) in CREDITS.iter().enumerate() {
                if line.is_empty() {
                    continue;
                }
                hud.centred(line, y, 1.4, [0.85, 0.88, 0.9, 1.0], st + 0.8 + i as f32 * 0.35, 0.5);
                y += 24.0 * u;
            }
            hud.scroller(GREETINGS, hud.h - 70.0 * u, 3.0, st + 1.0, 260.0, hud::rainbow);
        }
        _ => {
            hud.text_at(&s.title, 60.0 * u, hud.h - 190.0 * u, 5.0, white, st + 0.3, 1.0);
            hud.text_at(&s.sub, 62.0 * u, hud.h - 140.0 * u, 2.0, pale, st + 0.8, 0.5);
            hud.text_at(&source_text(world), 60.0 * u, 50.0 * u, 2.0, badge, -100.0, 0.6);
            hud.text_at(sc.act, 60.0 * u, 84.0 * u, 1.6, [0.6, 0.7, 0.8, 0.8 * out], st + 0.2, 0.4);
            let count = format!("{:02}/{:02}", index, SCENES.len() - 2);
            hud.text_at(&count, 60.0 * u, 110.0 * u, 1.4, [0.5, 0.55, 0.6, 0.7 * out], -100.0, 0.3);
            // The planet's clock, big, top right, and the numbers under it.
            let clock = format!("{} UTC", sky::clock(unix));
            let cw = hud.width(&clock, 4.0);
            hud.text_at(&clock, hud.w - cw - 60.0 * u, 50.0 * u, 4.0, amber, -100.0, 0.9);
            hud.right(&sky::date(unix), 100.0 * u, 1.8, [1.0, 0.8, 0.5, 0.8], -100.0);
            for (i, n) in s.numbers.iter().enumerate() {
                hud.right(n, (140.0 + 30.0 * i as f32) * u, 2.0, pale, st + 1.0 + i as f32 * 0.3);
            }
            hud.text_at(s.credit, 62.0 * u, hud.h - 60.0 * u, 1.3, [0.5, 0.55, 0.6, 0.7 * out], st + 1.5, 0.2);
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

// ---------------------------------------------------------------- explore: the live view

/// The live view after the acts: the planet now, on the wall clock, as
/// the feeds stream in, for as long as it runs. Drag the globe, wheel to
/// zoom; 1-4 toggle the aircraft, quakes, fires and the ISS's track; `i`
/// rides with the ISS.
pub struct Explore {
    lat: f64,
    lon: f64,
    dist: f64,
    show: [bool; 4],
    ride: bool,
    /// The state's version the GPU's points were built from, and the
    /// moment the ISS's track was centred on (seconds from the origin).
    built: Option<(u64, f64)>,
    /// The ISS's elements, and their orbit.
    orbit: Option<([String; 2], Orbit)>,
    /// The aircraft count the score was last rewritten for, and the quakes
    /// already struck.
    scored: usize,
    struck: std::collections::HashSet<String>,
}

impl engine::Explore for Explore {
    fn new(_t: f32) -> Explore {
        Explore {
            lat: 30.0,
            lon: 10.0,
            dist: 2.8,
            show: [true, false, true, true],
            ride: false,
            built: None,
            orbit: None,
            scored: 0,
            struck: std::collections::HashSet::new(),
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        match key {
            "1" => self.show[0] = !self.show[0],
            "2" => self.show[2] = !self.show[2],
            "3" => self.show[1] = !self.show[1],
            "4" => self.show[3] = !self.show[3],
            "i" => self.ride = !self.ride,
            _ => {}
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 180.0 / f64::from(h.max(1.0)) * (self.dist - 1.0).max(0.1);
        self.lon = wrap(self.lon - f64::from(dx) * k);
        self.lat = (self.lat + f64::from(dy) * k).clamp(-85.0, 85.0);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (1.0 + (self.dist - 1.0) * 0.85f64.powf(f64::from(steps))).clamp(1.08, 70.0);
    }
}

/// A feed's line on the live view's HUD.
fn feed_line<T>(name: &str, f: &crate::feeds::Feed<T>, what: String) -> (String, bool) {
    let when = if f.live {
        format!("LIVE {}", sky::clock(f.updated))
    } else {
        format!("RECORDED {} {}", sky::date(f.updated), sky::clock(f.updated).get(..5).unwrap_or(""))
    };
    let trouble = f.trouble.as_deref().map(|t| format!(" / {t}")).unwrap_or_default();
    (format!("{name:<9}{when}  {what}{trouble}"), f.live)
}

pub fn explore(e: &mut Explore, world: &World, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t as f32;
    let unix = crate::feeds::now();
    let g = unix - world.origin;
    let mut upload = None;
    let mut lines = Vec::new();
    let mut iss_fix: Option<Fix> = None;
    let mut fresh_quakes = Vec::new();
    if let Ok(s) = world.state.read() {
        // The ISS's orbit from its latest elements, nudged to its latest
        // reported fix.
        if e.orbit.as_ref().is_none_or(|(tle, _)| *tle != s.tle.data)
            && let Ok(o) = Orbit::new(&s.tle.data)
        {
            e.orbit = Some((s.tle.data.clone(), o));
        }
        if let Some((_, o)) = &e.orbit {
            iss_fix = o.at(unix);
            if let (Some(f), Some(seen)) = (iss_fix.as_mut(), s.iss)
                && unix - seen.unix < 60.0
                && let Some(then) = o.at(seen.unix)
            {
                f.pos += sky::dir(seen.lat, seen.lon) * (1.0 + seen.alt_km / 6371.0) - then.pos;
            }
            let rebuild = match e.built {
                None => true,
                Some((v, centre)) => v != s.version || (g - centre).abs() > 600.0,
            };
            if rebuild {
                upload = Some(std::sync::Arc::new(crate::instances::build(&s, o, g, crate::instances::Mode::Live)));
                e.built = Some((s.version, g));
            }
        }
        lines.push(feed_line("AIRCRAFT", &s.flights, thousands(s.flights.data.len() as i64)));
        lines.push(feed_line("QUAKES", &s.quakes, format!("{} IN 24 H", s.quakes.data.len())));
        lines.push(feed_line("FIRES", &s.fires, thousands(s.fires.data.len() as i64)));
        let iss_text = iss_fix.map(|f| format!("{:.0} KM UP", f.alt_km)).unwrap_or_default();
        let iss_line = if s.iss.is_some() && unix - s.iss_updated < 60.0 {
            (format!("{:<9}LIVE {}  {iss_text}", "ISS", sky::clock(s.iss_updated)), true)
        } else {
            feed_line("ISS", &s.tle, format!("{iss_text} (ELEMENTS)"))
        };
        lines.push(iss_line);
        // The score follows the sky and strikes each new quake.
        if s.flights.live && s.flights.data.len() != e.scored {
            e.scored = s.flights.data.len();
            music::follow(s.flights.data.len(), s.fires.data.len());
        }
        for q in &s.quakes.data {
            let seen = s.seen.get(&q.id).copied().unwrap_or(f64::NEG_INFINITY);
            if seen > f64::NEG_INFINITY && !e.struck.contains(&q.id) {
                e.struck.insert(q.id.clone());
                fresh_quakes.push((q.mag, q.lon));
            }
        }
    }
    for (mag, lon) in fresh_quakes {
        music::strike(mag, lon);
    }
    let camera = match (e.ride, iss_fix) {
        (true, Some(f)) => {
            let up = f.pos.normalize_or(DVec3::Y);
            let ahead = e.orbit.as_ref().and_then(|(_, o)| o.at(unix + 60.0)).map(|n| n.pos).unwrap_or(f.pos + DVec3::X * 0.01);
            let fwd = (ahead - f.pos).normalize_or(DVec3::X);
            Camera::look(Space::Globe, f.pos - fwd * 0.09 + up * 0.035, f.pos + fwd * 0.25 - up * 0.09, up, 52.0, 0.002, None)
        }
        _ => orbit_cam(e.lat, e.lon, e.dist, 34.0),
    };
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let p = music::pulse(song.t);
    let mut sh = Shot::new(camera);
    moon_into(&mut sh.globe, unix);
    let f = |b: bool| if b { 1.0 } else { 0.0 };
    sh.points.show = [f(e.show[0]), f(e.show[1]), f(e.show[2]), f(e.show[3])];
    sh.points.time = [g as f32, 0.0, 1.4, 6.0];
    sh.points.quake = [1.0, 2.0, 1.0, 1.0 + p.tick * 0.2];
    if let Some(fix) = iss_fix {
        sh.points.iss = [fix.pos.x as f32, fix.pos.y as f32, fix.pos.z as f32, 1.0];
    }
    let sun = sky::sun_dir(unix);
    let (fx, fy, fs) = flare(&sh.camera, sun, size).map_or((0.0, 0.0, 0.0), |(x, y)| (x, y, 0.8));
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let u = hud.unit;
        let clock = format!("{} UTC", sky::clock(unix));
        let cw = hud.width(&clock, 4.0);
        hud.text_at(&clock, hud.w - cw - 60.0 * u, 50.0 * u, 4.0, [1.0, 0.78, 0.42, 1.0], -100.0, 0.9);
        hud.right(&sky::date(unix), 100.0 * u, 1.8, [1.0, 0.8, 0.5, 0.8], -100.0);
        let (lit, waxing) = sky::moon_phase(unix);
        hud.right(&format!("MOON {}, {:.0}% LIT", sky::phase_name(lit, waxing), lit * 100.0), 140.0 * u, 1.6, [0.72, 0.84, 0.95, 0.85], -100.0);
        let all_live = lines.iter().all(|l| l.1);
        let any_live = lines.iter().any(|l| l.1);
        let badge = match (all_live, any_live) {
            (true, _) => ("* LIVE", [1.0, 0.25, 0.2, 0.55 + 0.45 * (t * 3.0).sin().abs()]),
            (false, true) => ("* LIVE, PART RECORDED", [1.0, 0.55, 0.3, 0.9]),
            _ => ("RECORDED: OFFLINE", [0.8, 0.82, 0.85, 0.9]),
        };
        hud.text_at(badge.0, 60.0 * u, 50.0 * u, 2.2, badge.1, -100.0, 0.6);
        for (i, (text, live)) in lines.iter().enumerate() {
            let c = if *live { [0.72, 0.9, 0.8, 0.9] } else { [0.85, 0.75, 0.6, 0.9] };
            hud.text_at(text, 60.0 * u, (90.0 + 24.0 * i as f32) * u, 1.4, c, -100.0, 0.3);
        }
        hud.text_at("THE PLANET NOW", 60.0 * u, hud.h - 150.0 * u, 3.0, [0.95, 0.93, 0.88, 1.0], -100.0, 0.8);
        hud.text_at(
            "DRAG TURN / WHEEL ZOOM / 1 AIRCRAFT 2 QUAKES 3 FIRES 4 ISS TRACK / I RIDE THE ISS / R REPLAY THE ACTS",
            62.0 * u,
            hud.h - 110.0 * u,
            1.4,
            [0.7, 0.8, 0.9, 0.8],
            -100.0,
            0.4,
        );
        hud.text_at(FLIGHT_CREDIT, 62.0 * u, hud.h - 60.0 * u, 1.3, [0.5, 0.55, 0.6, 0.7], -100.0, 0.2);
        hud.spectrum(levels, 0.8, 60.0, hud::heat);
    }
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun, 1.0),
            views: vec![View::full(sh.camera)],
        },
        globe: sh.globe,
        points: sh.points,
        stars: Some(SkyU::default()),
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.04 + p.tick * 0.04, 0.06],
            b: [t, 0.2, 0.7, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0, fx, fy, fs],
        },
        upload,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_tile_the_demo() {
        let mut end = 0.0;
        for s in &SCENES {
            assert_eq!(s.start, end, "{:?} starts where the last ended", s.kind);
            end = s.start + s.len;
        }
        assert_eq!(end, LENGTH);
        assert!((engine::music::length(&music::Music) - LENGTH).abs() < 0.05, "the score lasts as long");
    }

    /// The planet's clock runs on, except in the replay, which ends where
    /// the clock stands, so nothing jumps after it.
    #[test]
    fn sim_time_runs_on_through_the_replay() {
        let before = sim(QUAKE_START - 0.01);
        assert!((sim(QUAKE_START + 0.5) - (before - DAY)).abs() < 2.0);
        let end = sim(QUAKE_START + QUAKE_LEN - 0.001);
        assert!((end - sim(QUAKE_START + QUAKE_LEN + 0.001)).abs() < 1.0, "{end}");
        assert!((before - end).abs() < 2.0);
        let mut last = -1.0;
        for i in 0..2000 {
            let t = f64::from(i) * LENGTH / 2000.0;
            if (QUAKE_START..QUAKE_START + QUAKE_LEN).contains(&t) {
                continue;
            }
            assert!(sim(t) >= last, "{t}");
            last = sim(t);
        }
        // The aircraft scenes run at 120 times.
        assert!((sim(88.0) - sim(72.0) - 16.0 * 120.0).abs() < 1e-6);
        // A quake at the replay's end strikes at its end, one a day before
        // at its start.
        assert!(quake_at(before + 5.0).is_none());
        assert!(quake_at(before - 10.0).is_some_and(|x| x > QUAKE_START + QUAKE_LEN - 1.1));
        assert!(quake_at(before - DAY + 10.0).is_some_and(|x| x < QUAKE_START + 1.1));
    }

    #[test]
    fn the_title_spells_live() {
        let (dots, cols) = title_dots("LIVE");
        assert_eq!(cols, 23.0);
        assert_eq!(dots.len(), 53);
        assert!(dots.len() <= DOT_SLOTS * 2);
    }

    #[test]
    fn numbers_read() {
        assert_eq!(thousands(6629), "6,629");
        assert_eq!(latlon_text(-18.42, 0.4), "18.4 S 0.4 E");
    }
}
