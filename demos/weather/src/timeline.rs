//! The timeline: what each scene shows at each moment (the date and time
//! UTC, the camera, the Sun where it really was, the clouds, winds, rain
//! and pressure of the GFS analyses, Ian on its best track, the lightning),
//! its titles and numbers, the credits, and the explore mode.
//!
//! Real: the GFS fields (clouds, rain, pressure, winds), Ian's track,
//! wind, pressure and radius of maximum wind (IBTrACS), the lightning's
//! climatology (LIS/OTD), the Sun's place, Manhattan's buildings
//! (OpenStreetMap via METROPOLIS). Modelled, and labelled so: Ian's cloud
//! structure and eye, the thunderstorm over New York and its bolts, the
//! cloud heights.

use crate::data::Fix;
use crate::gfx::{BoltU, EyeU, FrameDesc, LogoU, SEGS, Seg, Show, StormU, WxU};
use crate::music::{self, Pulse};
use crate::story::{self, ASHORE, CITY, END, EYE, FLASHES, IAN, JET, LANDFALL, OUTRO, RAIN, SILENCE, TRADES, WHOLE};
use engine::clock::Clock;
use engine::gfx::{Glyph, PostU, Stage, View};
use engine::hud::{self, Hud};
use engine::layers::SkyU;
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::DVec3;

/// What the timeline knows of the data.
pub struct World {
    pub track: Vec<Fix>,
    /// Flashes a second worldwide (LIS/OTD), and the rate at New York.
    pub flashes: f64,
    pub nyc_rate: f32,
    pub maracaibo: f32,
    /// Per wind time: the fastest jet (m/s) and where (lat, lon).
    pub jets: Vec<(f32, f64, f64)>,
    /// Per sky time: the heaviest rain (mm/h) and the lowest pressure
    /// (hPa) and where (lat, lon).
    pub rain: Vec<f32>,
    pub lows: Vec<(f32, f64, f64)>,
    /// Highs and lows of sea-level pressure on 28 September 12 UTC.
    pub centres: Vec<(bool, f32, f64, f64)>,
}

/// METROPOLIS's New York: its city's origin.
pub const NEW_YORK: (f64, f64) = (40.756, -73.985);

// ---------------------------------------------------------------- scenes

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Title,
    Jet,
    Trades,
    Rain,
    Ian,
    Eye,
    Landfall,
    City,
    Flashes,
    Whole,
    Outro,
}

struct SceneDef {
    start: f64,
    kind: Kind,
    title: &'static str,
    sub: &'static str,
    act: &'static str,
    wipe: bool,
}

const SCENES: [SceneDef; 11] = [
    SceneDef { start: story::TITLE, kind: Kind::Title, title: "", sub: "", act: "", wipe: false },
    SceneDef { start: JET, kind: Kind::Jet, title: "THE JET STREAMS", sub: "RIVERS OF AIR TEN KILOMETRES UP", act: "I / THE CIRCULATION", wipe: true },
    SceneDef { start: TRADES, kind: Kind::Trades, title: "THE TRADE WINDS", sub: "THE STEADY EASTERLIES OF THE TROPICS", act: "I / THE CIRCULATION", wipe: true },
    SceneDef { start: RAIN, kind: Kind::Rain, title: "RAIN AND PRESSURE", sub: "THE RAIN BELT, THE HIGHS AND THE LOWS", act: "I / THE CIRCULATION", wipe: true },
    SceneDef { start: IAN, kind: Kind::Ian, title: "HURRICANE IAN", sub: "SIX DAYS FROM A TROPICAL WAVE TO CATEGORY 5", act: "II / THE HURRICANE", wipe: true },
    SceneDef { start: EYE, kind: Kind::Eye, title: "THE EYE", sub: "THE STADIUM: A WALL OF CLOUD LEANING OUT", act: "II / THE HURRICANE", wipe: true },
    SceneDef { start: LANDFALL, kind: Kind::Landfall, title: "LANDFALL", sub: "CAYO COSTA, FLORIDA", act: "II / THE HURRICANE", wipe: true },
    SceneDef { start: CITY, kind: Kind::City, title: "THE THUNDERSTORM", sub: "A SUMMER NIGHT OVER MANHATTAN", act: "III / THE STORM", wipe: true },
    SceneDef { start: FLASHES, kind: Kind::Flashes, title: "LIGHTNING", sub: "WHERE IT STRIKES, AND HOW OFTEN", act: "III / THE STORM", wipe: true },
    SceneDef { start: WHOLE, kind: Kind::Whole, title: "ONE ATMOSPHERE", sub: "ALL OF IT AT ONCE, ALL THE TIME", act: "IV / THE WHOLE", wipe: true },
    SceneDef { start: OUTRO, kind: Kind::Outro, title: "", sub: "", act: "", wipe: true },
];

pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.start).collect()
}

fn scene_at(t: f64) -> (usize, &'static SceneDef, f64) {
    let i = SCENES.iter().rposition(|s| s.start <= t).unwrap_or(0);
    let sc = SCENES.get(i).unwrap_or(&SCENES[0]);
    let end = SCENES.get(i + 1).map_or(END, |n| n.start);
    (i, sc, end - sc.start)
}

// ---------------------------------------------------------------- helpers

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

fn dir(lat: f64, lon: f64) -> DVec3 {
    DVec3::from_array(Geodetic::new(lat, lon, 0.0).to_globe())
}

/// A camera at `dist` Earth radii from the centre over (lat, lon),
/// looking at the point `look` (on the globe), north up.
fn orbit_at(lat: f64, lon: f64, dist: f64, look: DVec3, fov: f64) -> Camera {
    let eye = dir(lat, lon) * dist;
    Camera::look(Space::Globe, eye, look, DVec3::Y, fov, (dist - 1.0).max(0.002) * 0.2, None)
}

fn orbit(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
    orbit_at(lat, lon, dist, DVec3::ZERO, fov)
}

/// The date: hours since 23 September 2022 00 UTC as the HUD says it.
pub fn date_text(hours: f64) -> String {
    let h = hours.max(0.0);
    let day = 23 + (h / 24.0).floor() as i64;
    let (month, day) = if day > 30 { ("OCT", day - 30) } else { ("SEP", day) };
    let mins = ((h % 24.0) * 60.0).round() as i64;
    let (hh, mm) = ((mins / 60) % 24, mins % 60);
    format!("{day} {month} 2022  {hh:02}:{mm:02} UTC")
}

/// The Sun's direction on the globe at `hours` since 23 Sep 2022 00 UTC:
/// its declination for the day and the hour angle with the equation of
/// time (about nine minutes fast in late September).
pub fn sun_at(hours: f64) -> DVec3 {
    let doy = 266.0 + hours / 24.0;
    let dec = 23.44 * ((360.0 / 365.0) * (doy + 284.0)).to_radians().sin();
    let lon = -((hours % 24.0) - 12.0) * 15.0 - 9.0 / 4.0;
    dir(dec, lon)
}

/// The sky layers and blend for `hours` (six-hourly analyses).
fn sky_layers(hours: f64) -> [f32; 3] {
    let x = (hours / 6.0).clamp(0.0, (crate::data::SKY_TIMES - 1) as f64);
    let a = x.floor();
    let b = (a + 1.0).min((crate::data::SKY_TIMES - 1) as f64);
    [a as f32, b as f32, (x - a) as f32]
}

/// The wind layers for `hours` (28 September 00 UTC to the 29th 00 UTC).
fn wind_layers(hours: f64) -> [f32; 3] {
    let x = ((hours - 120.0) / 6.0).clamp(0.0, 4.0);
    let a = x.floor();
    let b = (a + 1.0).min(4.0);
    [a as f32, b as f32, (x - a) as f32]
}

/// Ian's fix at `hours`, between the track's points.
pub fn fix_at(track: &[Fix], hours: f64) -> Fix {
    let first = track.first().copied().unwrap_or(Fix {
        hours: 0.0,
        lat: 13.0,
        lon: -67.0,
        wind: 30.0,
        pres: 1006.0,
        cat: -1,
        rmw: 70.0,
        landfall: false,
    });
    let mut prev = first;
    for f in track {
        if hours <= f.hours {
            let u = ((hours - prev.hours) / (f.hours - prev.hours).max(1e-9)).clamp(0.0, 1.0);
            return Fix {
                hours,
                lat: lerp(prev.lat, f.lat, u),
                lon: lerp(prev.lon, f.lon, u),
                wind: lerp(prev.wind, f.wind, u),
                pres: lerp(prev.pres, f.pres, u),
                cat: if u < 0.5 { prev.cat } else { f.cat },
                rmw: lerp(prev.rmw, f.rmw, u),
                landfall: false,
            };
        }
        prev = *f;
    }
    prev
}

fn category(f: &Fix) -> String {
    match f.wind {
        w if w >= 137.0 => "CATEGORY 5 HURRICANE".into(),
        w if w >= 113.0 => "CATEGORY 4 HURRICANE".into(),
        w if w >= 96.0 => "CATEGORY 3 HURRICANE".into(),
        w if w >= 83.0 => "CATEGORY 2 HURRICANE".into(),
        w if w >= 64.0 => "CATEGORY 1 HURRICANE".into(),
        w if w >= 34.0 => "TROPICAL STORM".into(),
        _ => "TROPICAL DEPRESSION".into(),
    }
}

/// The globe's settings for Ian at `hours`.
fn with_ian(u: &mut WxU, world: &World, hours: f64, t: f64) {
    let f = fix_at(&world.track, hours);
    let rmw_km = f.rmw * 1.852;
    u.storm = [f.lat as f32, f.lon as f32, rmw_km as f32, f.wind as f32];
    // A storm takes shape as it strengthens; the eye clears from 64 kt.
    let shown = smooth(25.0, 70.0, f.wind);
    let eye = if f.wind >= 64.0 { (rmw_km * 0.55).clamp(10.0, 40.0) } else { 0.0 };
    u.storm2 = [shown as f32, eye as f32, t as f32, u.storm2[3]];
    // The track, every other fix, as far as `hours`.
    for (slot, fx) in u.track.iter_mut().zip(world.track.iter().step_by(2)) {
        *slot = [fx.lat as f32, fx.lon as f32, fx.wind as f32, fx.hours as f32];
    }
    u.flash[3] = hours as f32;
}

// ---------------------------------------------------------------- shots

/// What a moment of a scene shows, before titles.
struct Shot {
    camera: Camera,
    sun: DVec3,
    show: Shown,
    wx: WxU,
    stars: bool,
    date: String,
    numbers: Vec<String>,
    labels: Vec<(String, DVec3)>,
    credit: &'static str,
}

enum Shown {
    Globe(bool),
    Eye(EyeU),
    City(StormU, Box<BoltU>),
}

const GFS: &str = "NOAA GFS 0.5 DEGREE ANALYSES, 2022 (NOAA OPEN DATA ON AWS)";
const IBT: &str = "TRACK: IBTRACS V04R01 (NOAA NCEI) / CLOUDS: GFS / IAN STRUCTURE MODELLED, HEIGHTS X3";
const LIS: &str = "LIGHTNING: NASA LIS/OTD 0.5 DEGREE FLASH CLIMATOLOGY V2.3.2015";

fn globe_wx(hours: f64) -> WxU {
    let [a, b, k] = sky_layers(hours);
    let [wa, wb, wk] = wind_layers(hours);
    WxU {
        sky: [a, b, k, 3.0],
        wind: [wa, wb, wk, 0.0],
        ..WxU::default()
    }
}

fn shot(world: &World, kind: Kind, u: f64, t: f64, local: f64, p: &Pulse) -> Shot {
    let globe = |camera: Camera, hours: f64, wx: WxU, date: String| Shot {
        camera,
        sun: sun_at(hours),
        show: Shown::Globe(false),
        wx,
        stars: true,
        date,
        numbers: Vec::new(),
        labels: Vec::new(),
        credit: GFS,
    };
    match kind {
        Kind::Title => {
            let hours = 132.0;
            let lon = -50.0 + local * 1.5;
            // The planet low in the frame, the title in space above it.
            let mut s = globe(orbit_at(8.0, lon, 3.3, DVec3::Y * 0.72, 34.0), hours, globe_wx(hours), date_text(hours));
            s.wx.look[1] = 0.8;
            s
        }
        Kind::Jet => {
            // 28 September, through the day: the jet at 250 hPa.
            let hours = lerp(120.0, 144.0, u);
            let (lat, lon) = (lerp(58.0, 48.0, u), lerp(-110.0, 10.0, smooth(0.0, 1.0, u)));
            let mut wx = globe_wx(hours);
            wx.look[2] = 0.45;
            wx.show[3] = 0.65;
            wx.part = [0.0, 4000.0, 1.0, smooth(0.0, 0.06, u) as f32];
            let mut s = globe(orbit(lat, lon, lerp(3.0, 2.7, u), 34.0), hours, wx, date_text(hours));
            s.show = Shown::Globe(true);
            let i = (((hours - 120.0) / 6.0).round() as usize).min(world.jets.len().saturating_sub(1));
            if let Some(&(v, la, lo)) = world.jets.get(i) {
                s.numbers = vec![format!("FASTEST {:.0} KM/H", v * 3.6), "250 HPA, ABOUT 10 KM UP".into(), "WINDS SPED UP 4000 TIMES".into()];
                s.labels.push((format!("{:.0} M/S", v), dir(la, lo) * 1.01));
            }
            s
        }
        Kind::Trades => {
            let hours = lerp(126.0, 138.0, u);
            let (lat, lon) = (lerp(12.0, 20.0, u), lerp(-35.0, -78.0, smooth(0.0, 1.0, u)));
            let mut wx = globe_wx(hours);
            wx.wind[3] = 1.0;
            wx.look[2] = 0.5;
            wx.show[3] = 0.55;
            wx.part = [0.0, 9000.0, 1.3, smooth(0.0, 0.08, u) as f32];
            let mut s = globe(orbit(lat, lon, lerp(2.6, 2.3, u), 34.0), hours, wx, date_text(hours));
            s.show = Shown::Globe(true);
            s.numbers = vec!["SURFACE WINDS, 10 M ABOVE THE SEA".into(), "SPED UP 9000 TIMES".into()];
            s.labels = vec![("NORTH-EAST TRADES".into(), dir(18.0, -40.0) * 1.01), ("SOUTH-EAST TRADES".into(), dir(-12.0, -25.0) * 1.01), ("IAN".into(), dir(25.5, -83.0) * 1.01)];
            s
        }
        Kind::Rain => {
            let hours = lerp(132.0, 144.0, u);
            let (lat, lon) = (lerp(5.0, 15.0, u), lerp(-20.0, -75.0, smooth(0.0, 1.0, u)));
            let mut wx = globe_wx(hours);
            wx.show = [smooth(0.0, 0.15, u) as f32, smooth(0.35, 0.55, u) as f32, 0.0, 0.0];
            let mut s = globe(orbit(lat, lon, lerp(2.5, 2.7, u), 36.0), hours, wx, date_text(hours));
            let i = ((hours / 6.0).round() as usize).min(world.rain.len().saturating_sub(1));
            let rain = world.rain.get(i).copied().unwrap_or(0.0);
            s.numbers = vec![format!("HEAVIEST RAIN {rain:.0} MM AN HOUR"), "ISOBARS EVERY 4 HPA".into()];
            if let Some(&(low, la, lo)) = world.lows.get(i) {
                s.numbers.push(format!("LOWEST {low:.0} HPA: IAN, AS THE GFS SAW IT"));
                if u > 0.35 {
                    s.labels.push(("IAN".into(), dir(la, lo) * 1.004));
                }
            }
            if u > 0.35 {
                for &(high, hpa, la, lo) in &world.centres {
                    s.labels.push((format!("{} {hpa:.0}", if high { "H" } else { "L" }), dir(la, lo) * 1.004));
                }
            }
            s
        }
        Kind::Ian => {
            let hours = story::ian_hours(t);
            let f = fix_at(&world.track, hours);
            let mut wx = globe_wx(hours);
            with_ian(&mut wx, world, hours, t);
            let dist = lerp(2.3, 1.42, smooth(0.0, 1.0, u));
            let look = dir(f.lat, f.lon);
            let camera = orbit_at(f.lat - lerp(14.0, 7.0, u), f.lon + lerp(10.0, 3.0, u), dist, look * 0.98, 34.0);
            let mut s = globe(camera, hours, wx, date_text(hours));
            s.numbers = vec![
                category(&f),
                format!("WIND {:.0} KT / {:.0} KM/H", f.wind, f.wind * 1.852),
                format!("PRESSURE {:.0} HPA", f.pres),
            ];
            s.labels = vec![("CUBA".into(), dir(21.8, -79.5)), ("FLORIDA".into(), dir(28.0, -81.6)), ("JAMAICA".into(), dir(18.1, -77.3))];
            s.credit = IBT;
            s
        }
        Kind::Eye => {
            let hours = story::ian_hours(t);
            let f = fix_at(&world.track, hours);
            let rmw = f.rmw * 1852.0;
            let eye_r = (rmw * 0.4).clamp(9000.0, 22000.0);
            let alt = lerp(15500.0, 2600.0, smooth(0.0, 0.85, u));
            let yaw = (lerp(20.0, 300.0, u)).to_radians();
            let radius = eye_r * lerp(0.15, 0.55, u);
            let eye_pos = DVec3::new(yaw.cos() * radius, alt, yaw.sin() * radius);
            let target = DVec3::new(-yaw.cos() * eye_r * 1.6, lerp(-6000.0, 4500.0, smooth(0.0, 1.0, u)), -yaw.sin() * eye_r * 1.6);
            let camera = Camera::look(Space::Local(Geodetic::new(f.lat, f.lon, 0.0)), eye_pos, target, DVec3::Y, 70.0, 5.0, None);
            let fl = if (SILENCE.0..SILENCE.1).contains(&t) { 0.0 } else { p.thunder };
            let e = EyeU {
                a: [eye_r as f32, 1.1, 15000.0, t as f32],
                b: [(f.wind * 0.5144) as f32, rmw as f32, 2.6, 1.0],
                c: [fl, (t * 0.7) as f32, 0.5, 1.0],
            };
            Shot {
                camera,
                // Noon at Ian: the Sun high in the south.
                sun: DVec3::new(0.05, 0.86, 0.5).normalize(),
                show: Shown::Eye(e),
                wx: WxU::default(),
                stars: false,
                date: date_text(hours),
                numbers: vec![format!("EYE ABOUT {:.0} KM ACROSS AT THE SEA (MODELLED)", eye_r * 2.0 / 1000.0), format!("PRESSURE {:.0} HPA, THE STORM AT ITS LOWEST", f.pres), "INSIDE: CALM AIR, SUNLIGHT".into()],
                labels: Vec::new(),
                credit: "EYEWALL MODELLED FROM IBTRACS: RADIUS OF MAXIMUM WIND, MAXIMUM WIND",
            }
        }
        Kind::Landfall => {
            let hours = story::ian_hours(t);
            let f = fix_at(&world.track, hours);
            let mut wx = globe_wx(hours);
            with_ian(&mut wx, world, hours, t);
            wx.look[1] = 0.7;
            // Over the Gulf, pulling up and back as Ian comes ashore and
            // the whole peninsula comes into view.
            let k = smooth(0.0, 1.0, u);
            let (clat, clon) = (lerp(f.lat, 27.5, 0.5), lerp(f.lon, -81.5, 0.5));
            let camera = orbit_at(clat - lerp(7.0, 9.0, k), clon - lerp(4.0, 2.0, k), lerp(1.3, 1.42, k), dir(clat, clon), 36.0);
            let mut s = globe(camera, hours, wx, date_text(hours));
            s.numbers = vec![category(&f), format!("WIND {:.0} KT / {:.0} KM/H", f.wind, f.wind * 1.852), format!("PRESSURE {:.0} HPA", f.pres)];
            if t >= ASHORE {
                s.numbers.insert(0, "ASHORE 19:05 UTC, 130 KT".into());
            }
            s.labels = vec![("CAYO COSTA".into(), dir(26.69, -82.26)), ("ORLANDO".into(), dir(28.54, -81.38))];
            s.credit = IBT;
            s
        }
        Kind::City => {
            let strikes = story::strikes();
            let (flash, strike) = flash_now(&strikes, t);
            let yaw = lerp(208.0, 248.0, u).to_radians();
            let pitch = lerp(14.0, 9.0, u).to_radians();
            let at = DVec3::new(-1100.0, 120.0, 500.0);
            let back = DVec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            let dist = lerp(2100.0, 1500.0, u);
            let camera = Camera::look(Space::Local(Geodetic::new(NEW_YORK.0, NEW_YORK.1, 0.0)), at + back * dist, at, DVec3::Y, 52.0, 2.0, None);
            let (fx, fz) = strike.map_or((0.0, 0.0), |s| (s.x as f32, s.z as f32));
            let sheet = (p.thunder * 0.4).min(0.6);
            let storm = StormU {
                a: [flash, fx, fz, 0.85 + 0.25 * p.rain],
                b: [t as f32, -0.18, 0.55, 1.2],
                c: [1400.0, 1.0, sheet, (fx + 3000.0 * (t * 0.3).sin() as f32)],
            };
            let bolt = strike.map(|s| bolt_for(s, flash)).unwrap_or_default();
            let mut numbers = vec![format!("{:.1} FLASHES PER KM2 A YEAR HERE (LIS/OTD)", world.nyc_rate), "THE STORM IS MODELLED".into()];
            if let Some(s) = strike.filter(|s| t < s.thunder + 1.5) {
                numbers.push(format!("FLASH TO THUNDER {:.1} S: {:.1} KM", s.dist / story::SOUND, s.dist / 1000.0));
            }
            Shot {
                camera,
                sun: DVec3::new(0.0, -1.0, 0.0),
                show: Shown::City(storm, Box::new(bolt)),
                wx: WxU::default(),
                stars: false,
                date: "NEW YORK, A SUMMER NIGHT".into(),
                numbers,
                labels: Vec::new(),
                credit: "BUILDINGS: OPENSTREETMAP VIA METROPOLIS (ODBL) / FLASH RATE: NASA LIS/OTD",
            }
        }
        Kind::Flashes => {
            // A night: 03 UTC, the Americas and Africa in the dark.
            let hours = 123.0 + u * 2.0;
            let (lat, lon) = (lerp(8.0, 2.0, u), lerp(-75.0, 20.0, smooth(0.0, 1.0, u)));
            let mut wx = globe_wx(hours);
            wx.look[2] = 0.6;
            wx.show[2] = 1.0;
            wx.flash = [120.0, 1.0 + 0.6 * p.thunder, t as f32, 0.0];
            let mut s = globe(orbit(lat, lon, lerp(2.4, 2.2, u), 38.0), hours, wx, date_text(hours));
            s.numbers = vec![format!("{:.0} FLASHES EVERY SECOND ON EARTH", world.flashes), "SHOWN 120 TIMES FASTER, WHERE THEY FALL".into()];
            s.labels = vec![(format!("LAKE MARACAIBO {:.0} A KM2 A YEAR", world.maracaibo), dir(9.75, -71.6)), ("CONGO BASIN".into(), dir(-1.0, 25.0)), ("SAHARA: ALMOST NONE".into(), dir(23.0, 8.0))];
            s.credit = LIS;
            s
        }
        Kind::Whole => {
            let hours = lerp(132.0, 140.0, u);
            let mut wx = globe_wx(hours);
            with_ian(&mut wx, world, hours, t);
            wx.storm2[0] *= 0.8;
            wx.show = [0.0, 0.0, 1.0, 0.25];
            wx.flash = [40.0, 1.0, t as f32, 140.0];
            wx.part = [0.0, 4000.0, 0.55, 1.0];
            let lon = lerp(-40.0, -120.0, u);
            let mut s = globe(orbit(lerp(25.0, 30.0, u), lon, lerp(2.4, 4.0, smooth(0.0, 1.0, u)), 32.0), hours, wx, date_text(hours));
            s.show = Shown::Globe(true);
            let jet = world.jets.get(2).map_or(0.0, |j| j.0);
            s.numbers = vec![format!("JET {:.0} KM/H", jet * 3.6), "IAN 140 KT, 937 HPA".into(), format!("{:.0} FLASHES A SECOND", world.flashes)];
            s
        }
        Kind::Outro => {
            let hours = 144.0 + local;
            let lon = -20.0 + local * 3.0;
            let mut wx = globe_wx(hours.min(160.0));
            wx.look[1] = 1.0;
            globe(orbit(15.0, lon, 3.6, 30.0), hours, wx, String::new())
        }
    }
}

/// The light of the strikes at `t`: each a few return strokes in half a
/// second, the last brightest that has struck.
fn flash_now(strikes: &[story::Strike], t: f64) -> (f32, Option<story::Strike>) {
    let strokes = [(0.0, 1.0), (0.065, 0.55), (0.14, 0.85), (0.33, 0.4)];
    let mut best = (0.0f32, None);
    for s in strikes {
        let dt = t - s.flash();
        if !(-0.05..4.0).contains(&dt) {
            continue;
        }
        let mut v = 0.0;
        for (at, amp) in strokes {
            let d = dt - at;
            if d >= 0.0 {
                v += amp * (-d * 22.0).exp();
            }
        }
        // The last strike stays chosen (its numbers), even when dark.
        if dt >= -0.05 {
            best = (v as f32, Some(*s));
        }
    }
    best
}

/// A bolt from the cloud base to the ground at the strike: a channel by
/// midpoint displacement, and branches, all lit by `flash`.
fn bolt_for(s: story::Strike, flash: f32) -> BoltU {
    let seed = (s.thunder * 1000.0) as u32;
    let r = |k: u32| (hud::hash(seed, k) & 0xffff) as f64 / 65535.0 - 0.5;
    let top = DVec3::new(s.x + r(1) * 500.0, 1400.0, s.z + r(2) * 500.0);
    let foot = DVec3::new(s.x, 0.0, s.z);
    let mut pts = vec![top, foot];
    let mut k = 10u32;
    for level in 0..6 {
        let mut next = Vec::with_capacity(pts.len() * 2);
        let amp = 260.0 * 0.55f64.powi(level);
        for w in pts.windows(2) {
            let &[a, b] = w else { continue };
            let mid = (a + b) * 0.5 + DVec3::new(r(k), r(k + 1) * 0.3, r(k + 2)) * amp;
            k += 3;
            next.push(a);
            next.push(mid);
        }
        if let Some(&l) = pts.last() {
            next.push(l);
        }
        pts = next;
    }
    let mut segs: Vec<Seg> = Vec::new();
    let push = |segs: &mut Vec<Seg>, a: DVec3, b: DVec3, width: f32, bright: f32| {
        if segs.len() < SEGS {
            segs.push(Seg {
                a: [a.x as f32, a.y as f32, a.z as f32, width],
                b: [b.x as f32, b.y as f32, b.z as f32, bright],
            });
        }
    };
    for w in pts.windows(2) {
        if let &[a, b] = w {
            push(&mut segs, a, b, 2.5, 1.0);
        }
    }
    // Branches off the upper channel, forking down and away.
    for bi in 0..5u32 {
        let from = pts.get(((0.1 + 0.5 * (r(100 + bi) + 0.5)) * pts.len() as f64) as usize).copied().unwrap_or(top);
        let mut a = from;
        let heading = DVec3::new(r(200 + bi), -0.8, r(300 + bi)).normalize();
        let len = 90.0 + 60.0 * (r(400 + bi) + 0.5);
        for j in 0..18u32 {
            let jitter = DVec3::new(r(500 + bi * 31 + j), r(600 + bi * 31 + j) * 0.5, r(700 + bi * 31 + j)) * 0.9;
            let b = a + (heading + jitter).normalize() * len;
            push(&mut segs, a, b, 1.2, 0.55 * (1.0 - j as f32 / 20.0));
            a = b;
        }
    }
    let mut u = BoltU {
        k: [flash, segs.len() as f32, 0.0, 0.0],
        ..BoltU::default()
    };
    for (slot, s) in u.segs.iter_mut().zip(segs) {
        *slot = s;
    }
    u
}

// ---------------------------------------------------------------- frames

fn project(camera: &Camera, p: DVec3, size: [u32; 2]) -> Option<(f32, f32)> {
    let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
    let c = camera.view_proj(aspect) * p.as_vec3().extend(1.0);
    if c.w <= 0.0 {
        return None;
    }
    let (x, y) = (c.x / c.w, c.y / c.w);
    ((-0.95..0.95).contains(&x) && (-0.95..0.95).contains(&y)).then(|| ((x * 0.5 + 0.5) * size[0] as f32, (0.5 - y * 0.5) * size[1] as f32))
}

fn facing(camera: &Camera, p: DVec3) -> bool {
    !matches!(camera.space, Space::Globe) || p.normalize_or(DVec3::Y).dot(camera.eye - p) > 0.0
}

const CREDITS: [&str; 9] = [
    "CODE, SHADERS, SCORE: RUST / WGPU / GAMETA AUDIO",
    "WEATHER: NOAA GFS 0.5 DEGREE ANALYSES, 23-29 SEPTEMBER 2022 (NOAA OPEN DATA DISSEMINATION, AWS)",
    "HURRICANE IAN: IBTRACS V04R01, NOAA NCEI (KNAPP ET AL. 2010)",
    "LIGHTNING: NASA LIS/OTD 0.5 DEGREE HIGH RESOLUTION FLASH CLIMATOLOGY V2.3.2015 (CECIL ET AL. 2014)",
    "IMAGERY: NASA BLUE MARBLE / CITY LIGHTS: NASA, NOAA DMSP",
    "MANHATTAN: OPENSTREETMAP CONTRIBUTORS (ODBL), VIA METROPOLIS",
    "MODELLED: IAN CLOUD STRUCTURE AND EYE, THE NEW YORK STORM AND ITS BOLTS, CLOUD HEIGHTS",
    "THE SCORE: WIND IS TEMPO, PRESSURE IS HARMONY, RAIN IS GRAIN, THUNDER IS THE DROP",
    "",
];

const GREETINGS: &str = "GREETINGS TO EVERY WEATHER BALLOON LAUNCHED AT 00 AND 12 UTC, THE HURRICANE HUNTERS, THE GFS AND IBTRACS TEAMS AT NOAA, THE LIS/OTD TEAM AT NASA MARSHALL, VILHELM BJERKNES, LEWIS FRY RICHARDSON AND HIS FORECAST FACTORY, AND EVERYONE WHO EVER LOOKED UP BEFORE GOING OUT ...      ";

/// The frame at `clock`, and for the city storm the camera METROPOLIS's
/// layer should draw from.
pub fn frame(world: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let (index, sc, dur) = scene_at(t);
    let local = t - sc.start;
    let u = (local / dur).clamp(0.0, 1.0);
    let p = music::pulse(t);
    let s = shot(world, sc.kind, u, t, local, &p);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let fade = (t / 2.0).min(1.0) * ((END - t) / 3.0).clamp(0.0, 1.0);
    let wipe = if sc.wipe && local < 0.9 { (local / 0.9) as f32 } else { 0.0 };
    // Thunder flashes the frame a little; the storm's own flash lifts it.
    let city_flash = match &s.show {
        Shown::City(st, _) => st.a[0] * 0.25,
        _ => 0.0,
    };
    let flash = p.thunder * 0.06 + city_flash + if sc.kind == Kind::Landfall && (ASHORE..ASHORE + 1.0).contains(&t) { (0.6 * (-(t - ASHORE) * 4.0).exp()) as f32 } else { 0.0 };
    let post = PostU {
        a: [fade as f32, flash, 0.05 + p.thunder * 0.12, 0.07],
        b: [t as f32, 0.22, 0.8, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [wipe, 0.0, 0.0, 0.0],
    };
    let mut glyphs = Vec::new();
    titles(&mut glyphs, sc, index, &s, t as f32, local as f32, dur as f32, size, levels);
    let logo = match sc.kind {
        Kind::Title => Some(LogoU {
            a: [smooth(0.5, 7.0, local) as f32 * (1.0 - smooth(dur - 1.2, dur, local) as f32), p.thunder, (0.3 * (local * 0.25).sin()) as f32, 1.25],
            b: [7.5, 0.0, 0.0, 0.0],
        }),
        Kind::Outro => Some(LogoU {
            a: [smooth(0.2, 3.0, local) as f32, p.thunder, (0.25 * (local * 0.3).sin()) as f32, 1.1],
            b: [13.0, 0.0, 0.0, 0.0],
        }),
        _ => None,
    };
    let stage = Stage {
        clock,
        sun: (Stage::sun_from(s.camera.space, s.sun), 1.0),
        views: vec![View::full(s.camera)],
    };
    let show = match s.show {
        Shown::Globe(particles) => Show::Globe { particles },
        Shown::Eye(e) => Show::Eye(e),
        Shown::City(st, b) => Show::Pending(st, b),
    };
    let mut wx = s.wx;
    wx.flash[2] = t as f32;
    // The particles brighten with the kanun's gusts, the air with the
    // melody.
    wx.part[2] *= 1.0 + 0.35 * p.wind;
    wx.look[3] *= 1.0 + 0.25 * p.lead;
    FrameDesc {
        stage,
        show,
        wx,
        stars: s.stars.then(SkyU::default),
        logo,
        glyphs,
        post,
    }
}

#[allow(clippy::too_many_arguments)]
fn titles(glyphs: &mut Vec<Glyph>, sc: &SceneDef, index: usize, s: &Shot, t: f32, local: f32, dur: f32, size: [u32; 2], levels: &Levels) {
    let mut hud = Hud::new(glyphs, t, size);
    let u = hud.unit;
    let st = t - local;
    let out = 1.0 - ((local - (dur - 0.8)) / 0.8).clamp(0.0, 1.0);
    let white = [0.95, 0.96, 1.0, out];
    let cyan = [0.55, 0.9, 1.0, out];
    let pale = [0.72, 0.8, 0.9, 0.85 * out];
    match sc.kind {
        Kind::Title => {
            hud.centred("ONE WEEK OF THE ATMOSPHERE AT WORK", hud.h * 0.72, 2.6, [0.75, 0.92, 1.0, out], st + 4.5, 0.8);
            hud.centred("23-29 SEPTEMBER 2022, ON REAL DATA", hud.h * 0.72 + 40.0 * u, 1.8, pale, st + 6.5, 0.5);
        }
        Kind::Outro => {
            let mut y = hud.h * 0.56;
            for (i, line) in CREDITS.iter().enumerate() {
                if line.is_empty() {
                    continue;
                }
                hud.centred(line, y, 1.3, [0.85, 0.9, 0.95, 1.0], st + 0.5 + i as f32 * 0.35, 0.5);
                y += 23.0 * u;
            }
            hud.scroller(GREETINGS, hud.h - 70.0 * u, 3.0, st + 1.0, 260.0, hud::rainbow);
        }
        _ => {
            hud.text_at(sc.title, 60.0 * u, hud.h - 190.0 * u, 5.0, white, st + 0.3, 1.0);
            hud.text_at(sc.sub, 62.0 * u, hud.h - 140.0 * u, 2.0, pale, st + 0.8, 0.5);
            hud.text_at(sc.act, 60.0 * u, 50.0 * u, 2.0, [0.6, 0.75, 0.85, 0.8 * out], st + 0.2, 0.4);
            let dw = hud.width(&s.date, 3.2);
            hud.text_at(&s.date, hud.w - dw - 60.0 * u, 50.0 * u, 3.2, cyan, -100.0, 0.9);
            for (i, n) in s.numbers.iter().enumerate() {
                hud.right(n, (100.0 + 30.0 * i as f32) * u, 2.0, pale, st + 1.0 + i as f32 * 0.3);
            }
            hud.text_at(s.credit, 62.0 * u, hud.h - 60.0 * u, 1.3, [0.5, 0.58, 0.65, 0.7 * out], st + 1.5, 0.2);
            let count = format!("{:02}/{:02}", index, SCENES.len() - 2);
            hud.text_at(&count, 60.0 * u, 80.0 * u, 1.6, [0.5, 0.58, 0.65, 0.7 * out], -100.0, 0.3);
            for (text, p) in &s.labels {
                if !facing(&s.camera, *p) {
                    continue;
                }
                if let Some((x, y)) = project(&s.camera, *p, size) {
                    hud.text_at("+", x - 5.0 * u, y - 7.0 * u, 1.6, [1.0, 0.9, 0.6, out], st + 1.0, 0.8);
                    hud.text_at(text, x + 10.0 * u, y - 6.0 * u, 1.6, [1.0, 0.95, 0.85, out], st + 1.2, 0.6);
                }
            }
        }
    }
    hud.spectrum(levels, 0.8, 60.0, hud::heat);
}

// ---------------------------------------------------------------- explore

/// What the explore mode shows over the globe.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Layer {
    Jets,
    Surface,
    Rain,
    Lightning,
}

/// The free mode: drag the globe, wheel to zoom, a/d to scrub through
/// the week, 1-4 for the jets, the surface winds, rain and pressure, and
/// lightning.
pub struct Explore {
    lat: f64,
    lon: f64,
    dist: f64,
    hours: f64,
    scrub: f64,
    layer: Layer,
    last: f32,
}

impl engine::Explore for Explore {
    fn new(_t: f32) -> Explore {
        Explore {
            lat: 25.0,
            lon: -70.0,
            dist: 2.8,
            hours: 132.0,
            scrub: 0.0,
            layer: Layer::Jets,
            last: 0.0,
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        match key {
            "a" | "," => self.scrub = if self.scrub < 0.0 { 0.0 } else { -1.0 },
            "d" | "." => self.scrub = if self.scrub > 0.0 { 0.0 } else { 1.0 },
            " " => self.scrub = 0.0,
            "1" => self.layer = Layer::Jets,
            "2" => self.layer = Layer::Surface,
            "3" => self.layer = Layer::Rain,
            "4" => self.layer = Layer::Lightning,
            _ => {}
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 180.0 / f64::from(h.max(1.0)) * (self.dist - 1.0).max(0.1);
        self.lon -= f64::from(dx) * k;
        self.lat = (self.lat + f64::from(dy) * k).clamp(-85.0, 85.0);
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (1.0 + (self.dist - 1.0) * 0.85f64.powf(f64::from(steps))).clamp(1.08, 8.0);
    }
}

pub fn explore(e: &mut Explore, world: &World, clock: Clock, song: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t as f32;
    let dt = f64::from((t - e.last).clamp(0.0, 0.1));
    e.last = t;
    // The winds exist for 28 September; the sky for the whole week.
    let (lo, hi) = if matches!(e.layer, Layer::Jets | Layer::Surface) { (120.0, 144.0) } else { (0.0, 162.0) };
    e.hours = (e.hours + e.scrub * dt * 3.0).clamp(lo, hi);
    let mut wx = globe_wx(e.hours);
    with_ian(&mut wx, world, e.hours.min(156.0), clock.t);
    wx.storm2[3] = if e.dist < 1.2 { 1.0 } else { 0.0 };
    let particles = matches!(e.layer, Layer::Jets | Layer::Surface);
    match e.layer {
        Layer::Jets => {
            wx.part = [0.0, 4000.0, 1.0, 1.0];
            wx.show[3] = 0.6;
            wx.look[2] = 0.45;
        }
        Layer::Surface => {
            wx.wind[3] = 1.0;
            wx.part = [0.0, 9000.0, 1.3, 1.0];
            wx.show[3] = 0.5;
            wx.look[2] = 0.5;
        }
        Layer::Rain => wx.show = [1.0, 1.0, 0.0, 0.0],
        Layer::Lightning => {
            wx.show = [0.0, 0.0, 1.0, 0.0];
            wx.flash = [60.0, 1.0, clock.t as f32, wx.flash[3]];
        }
    }
    wx.flash[2] = clock.t as f32;
    let camera = orbit(e.lat, e.lon, e.dist, 34.0);
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let p = music::pulse(song.t);
    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let u = hud.unit;
        let text = date_text(e.hours);
        let dw = hud.width(&text, 3.2);
        hud.text_at(&text, hud.w - dw - 60.0 * u, 50.0 * u, 3.2, [0.55, 0.9, 1.0, 1.0], -100.0, 0.9);
        let what = match e.layer {
            Layer::Jets => "THE JET AT 250 HPA",
            Layer::Surface => "WINDS AT 10 M",
            Layer::Rain => "RAIN AND ISOBARS",
            Layer::Lightning => "LIGHTNING (LIS/OTD), 60X",
        };
        hud.right(what, 100.0 * u, 2.0, [0.72, 0.8, 0.9, 0.85], -100.0);
        hud.text_at("EXPLORE", 60.0 * u, hud.h - 150.0 * u, 3.0, [0.95, 0.96, 1.0, 1.0], -100.0, 0.8);
        hud.text_at("DRAG TURN / WHEEL ZOOM / A D SCRUB TIME / 1 JET 2 SURFACE 3 RAIN 4 LIGHTNING / R REPLAY", 62.0 * u, hud.h - 110.0 * u, 1.5, [0.72, 0.8, 0.9, 0.8], -100.0, 0.4);
        hud.spectrum(levels, 0.8, 60.0, hud::heat);
    }
    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun_at(e.hours), 1.0),
            views: vec![View::full(camera)],
        },
        show: Show::Globe { particles },
        wx,
        stars: Some(SkyU::default()),
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, p.thunder * 0.05, 0.05 + p.thunder * 0.1, 0.07],
            b: [t, 0.22, 0.8, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let track = (0..74)
            .map(|i| Fix {
                hours: f64::from(i) * 3.0,
                lat: 12.0 + f64::from(i) * 0.2,
                lon: -66.0 - f64::from(i) * 0.2,
                wind: 30.0 + f64::from(i),
                pres: 1006.0 - f64::from(i),
                cat: 0,
                rmw: 20.0,
                landfall: false,
            })
            .collect();
        World {
            track,
            flashes: 46.0,
            nyc_rate: 5.8,
            maracaibo: 159.0,
            jets: vec![(100.0, 50.0, -60.0); 5],
            rain: vec![50.0; 28],
            lows: vec![(967.0, 26.0, -82.0); 28],
            centres: vec![(true, 1030.0, 40.0, -30.0)],
        }
    }

    #[test]
    fn dates_and_the_sun() {
        assert_eq!(date_text(0.0), "23 SEP 2022  00:00 UTC");
        assert_eq!(date_text(139.0 + 5.0 / 60.0), "28 SEP 2022  19:05 UTC");
        assert_eq!(date_text(192.0), "1 OCT 2022  00:00 UTC");
        // At 12 UTC the Sun is near the Greenwich meridian, a little south
        // of the equator a few days after the equinox.
        let s = Geodetic::from_globe(sun_at(132.0).to_array());
        assert!(s.lat < 0.0 && s.lat > -4.0, "{}", s.lat);
        assert!(s.lon.abs() < 4.0, "{}", s.lon);
        let n = Geodetic::from_globe(sun_at(138.0).to_array());
        assert!((n.lon + 90.0).abs() < 4.0, "18 UTC over 90 W: {}", n.lon);
    }

    #[test]
    fn every_scene_frames() {
        let w = world();
        assert!(w.track.iter().step_by(2).count() <= crate::gfx::TRACK + 1);
        let tempo = engine::music::Score::tempo(&music::Music);
        let mut t = 0.0;
        while t < END {
            let f = frame(&w, tempo.clock(t), [640, 400], &[0.0; engine::music::BANDS]);
            assert_eq!(f.stage.views.len(), 1);
            assert!(f.wx.sky[0] <= f.wx.sky[1] && f.wx.sky[1] < crate::data::SKY_TIMES as f32);
            t += 0.5;
        }
    }

    #[test]
    fn strikes_flash_and_bolts_fit() {
        let s = story::strikes();
        let first = s.first().copied();
        let Some(k) = first else { panic!("no strikes") };
        let (f, chosen) = flash_now(&s, k.flash() + 0.01);
        assert!(f > 0.5 && chosen.is_some());
        let (dark, _) = flash_now(&s, k.flash() + 1.5);
        assert!(dark < 0.01);
        let b = bolt_for(k, 1.0);
        assert!(b.k[1] > 60.0 && b.k[1] <= SEGS as f32);
        // The channel reaches the ground at the strike.
        let n = b.k[1] as usize;
        assert!(b.segs[..n].iter().any(|s| s.b[1].abs() < 1.0));
    }
}
