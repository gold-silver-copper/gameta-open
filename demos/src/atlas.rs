//! ATLAS: the engine's geographic layers on one test screen (`demos
//! atlas`, not in the menu). The globe over San Diego with every layer, a
//! dive to Sentinel-2 imagery, then the view morphing through the map
//! projections and back, layers fading on and off as it goes. The fields
//! (clouds, winds, temperature, pressure) and the 20,000 aircraft are
//! made up here, to show the inputs; Natural Earth's lines, the imagery
//! and the elevation are real. After its end it is explorable: drag, wheel,
//! P the next projection, 1-9 and 0 toggle layers.

use engine::Demo;
use engine::clock::Clock;
use engine::geo::aircraft::Category;
use engine::geo::labels::{self, Label};
use engine::geo::lines::{self, Line, Polylines};
use engine::geo::model::{Model, Pose};
use engine::geo::points::{self, Point, Points, Pulse, Pulses, Shape};
use engine::geo::quality::Quality;
use engine::geo::s2::Streamed;
use engine::geo::sky::Sky;
use engine::geo::surface::{Grid, Ramp, Surface};
use engine::geo::wind::Wind;
use engine::geo::{Feed, GeoFrame, GeoScene, Layers, Meta, ProjView, Projection, Side, sun};
use engine::gfx::{self, Glyph, Gpu, PostU, Stage, View, Views};
use engine::hud::Hud;
use engine::music::Levels;
use std::sync::Arc;

/// San Diego.
const HOME: (f64, f64) = (32.72, -117.16);
/// Its downtown, in 3D close up.
const DOWNTOWN: (f64, f64) = (32.7157, -117.1611);
/// The frame clock's zero: 2026-06-21 17:00 UTC (the Sun over the Atlantic,
/// San Diego in the morning); the Sun runs ten minutes a second.
const EPOCH: f64 = 1_782_061_200.0;
const SUN_RATE: f64 = 600.0;

/// The tour's clock (seconds since 1970) at `t`: ten minutes a second, and
/// two and a half hours more during the cockpit's approach, so it lands at
/// night under the stars.
fn sun_unix(t: f64) -> f64 {
    let k = ((t - COCKPIT - 3.0) / 6.0).clamp(0.0, 1.0);
    EPOCH + t * SUN_RATE + 9000.0 * k * k * (3.0 - 2.0 * k)
}

/// The tour: from each time, the projection, its zoom and its centre.
const TOUR: [(f64, Projection, f64, (f64, f64)); 21] = [
    (0.0, Projection::Globe, 0.0, HOME),
    (5.0, Projection::Globe, 7.0, HOME),
    (10.0, Projection::Globe, 0.3, HOME),
    (13.0, Projection::Azimuthal, 0.0, HOME),
    (17.0, Projection::Mollweide, 0.0, HOME),
    (21.0, Projection::WinkelTripel, 0.0, HOME),
    (25.0, Projection::Lambert, 0.6, HOME),
    (29.0, Projection::Goode, 0.0, HOME),
    (33.0, Projection::Mercator, 0.0, HOME),
    (37.0, Projection::Robinson, 0.0, HOME),
    (41.0, Projection::Globe, 0.0, HOME),
    (CHASE, Projection::Globe, 0.0, HOME),
    (COCKPIT, Projection::Globe, 0.0, HOME),
    // Every map once more: the other two, and close up on San Diego and
    // round the world.
    (66.0, Projection::Equirect, 0.0, HOME),
    (70.0, Projection::EqualEarth, 0.0, HOME),
    (74.0, Projection::Goode, 0.0, HOME),
    (78.0, Projection::Mercator, 5.0, HOME),
    (82.0, Projection::Lambert, 4.0, HOME),
    (86.0, Projection::Azimuthal, 1.0, HOME),
    (90.0, Projection::Azimuthal, 1.0, (60.0, 100.0)),
    (94.0, Projection::Globe, 0.0, (60.0, 100.0)),
];
const MOVE_S: f64 = 2.5;

/// The approach into San Diego: a chase camera from `CHASE`, the cockpit
/// from `COCKPIT`, back to the orbit camera at `LANDED`.
const CHASE: f64 = 44.0;
const COCKPIT: f64 = 53.0;
const LANDED: f64 = 62.0;
/// Runway 27's aiming point at San Diego (300 m past its threshold), its
/// true heading, and the glide slope.
const RUNWAY: (f64, f64, f64) = (32.73075, -117.17806, 286.1);
/// San Diego's airport, in 3D close up.
const KSAN: (f64, f64) = (32.7336, -117.1897);
const GLIDE_DEG: f64 = 3.0;
/// The approach's length (m) and how fast the tour flies it (m/s).
const FINAL_M: f64 = 40_000.0;
const TOUR_MPS: f64 = 40_000.0 / 18.0;

/// The airliner on its approach at `t`: lat, lon, altitude (m), heading,
/// climb (m/s at the tour's speed).
fn approach(t: f64) -> (f64, f64, f64, f64, f64) {
    let out = (FINAL_M - (t - CHASE).max(0.0) * TOUR_MPS).max(0.0);
    let back = (RUNWAY.2 + 180.0).to_radians();
    let g = glam::DVec3::from_array(engine::geo::proj::geo_dir(RUNWAY.0, RUNWAY.1));
    let (e, n) = engine::geo::proj::east_north(g);
    let d = out / engine::geo::proj::EARTH_M;
    let p = g * d.cos() + (n * back.cos() + e * back.sin()) * d.sin();
    let (lat, lon) = engine::geo::proj::geo_latlon(p);
    let slope = GLIDE_DEG.to_radians().tan();
    (lat, lon, 5.0 + out * slope, RUNWAY.2, -TOUR_MPS * slope)
}

/// The airliner on its approach, while the chase camera follows it.
fn airliner(t: f64) -> Option<Pose> {
    let (lat, lon, alt, hdg, climb) = approach(t);
    (CHASE - 2.0..COCKPIT)
        .contains(&t)
        .then(|| Pose::from_track(lat, lon, alt, hdg, TOUR_MPS, climb, 0.0))
}

/// The local camera of the tour at `t` (chase, then cockpit), if any.
fn local_cam(t: f64) -> Option<engine::geo::proj::LocalCam> {
    let (lat, lon, alt, hdg, climb) = approach(t);
    let pitch = climb.atan2(TOUR_MPS).to_degrees();
    if (CHASE..COCKPIT).contains(&t) {
        let mut c = engine::geo::proj::LocalCam::chase(
            lat,
            lon,
            alt,
            hdg + 12.0 * ((t - CHASE) * 0.3).sin(),
            70.0,
            18.0,
        );
        c.fov_deg = 55.0;
        Some(c)
    } else if (COCKPIT..LANDED).contains(&t) {
        let mut c = engine::geo::proj::LocalCam::new(lat, lon, alt + 4.0, hdg, pitch - 2.0);
        c.fov_deg = 65.0;
        Some(c)
    } else {
        None
    }
}

/// Which layers are on when (id, from, to seconds).
const ON: [(&str, f64, f64); 7] = [
    ("satellite", 77.0, 82.0),
    ("temperature", 17.0, 25.0),
    ("pressure", 21.0, 33.0),
    ("isobars", 21.0, 33.0),
    ("wind", 13.0, 29.0),
    ("rivers", 25.0, 45.0),
    ("routes", 0.0, 45.0),
];

/// The tour's view at `t`.
fn tour(t: f64) -> ProjView {
    let side = |i: usize| {
        let (_, p, z, c) = TOUR
            .get(i)
            .copied()
            .unwrap_or((0.0, Projection::Globe, 0.0, HOME));
        let mut s = Side::new(p, c.0, c.1);
        s.zoom = z;
        if p == Projection::Globe && z > 3.0 {
            s.tilt = 50.0;
        }
        s
    };
    let i = TOUR.iter().rposition(|s| s.0 <= t).unwrap_or(0);
    let mut v = ProjView::new(side(i));
    let start = TOUR.get(i).map(|s| s.0).unwrap_or(0.0);
    let k = ((t - start) / MOVE_S).clamp(0.0, 1.0);
    if i > 0 && k < 1.0 {
        let (pa, pb) = (side(i - 1), side(i));
        if pa.proj == pb.proj {
            // A move on the same projection: through the zoom and the
            // centre, eased.
            let e = k * k * (3.0 - 2.0 * k);
            let dlon = (pb.lon - pa.lon + 540.0).rem_euclid(360.0) - 180.0;
            let mut s = Side::new(pb.proj, pa.lat + (pb.lat - pa.lat) * e, pa.lon + dlon * e);
            s.zoom = pa.zoom + (pb.zoom - pa.zoom) * e;
            s.tilt = pa.tilt + (pb.tilt - pa.tilt) * e;
            v = ProjView::new(s);
        } else {
            v.a = pa;
            v.b = pb;
            v.mix = k.max(1e-6);
        }
    }
    // The approach: blends in after `CHASE` and out after `LANDED`.
    let blend = v.local_s;
    let since = |a: f64| ((t - a) / blend).clamp(0.0, 1.0);
    if let Some(c) = local_cam(t) {
        v.set_local(Some(c));
        v.local_mix = since(CHASE);
    } else if t >= LANDED {
        v.local = local_cam(LANDED - 1e-6);
        v.local_mix = 1.0 - since(LANDED);
        if v.local_mix <= 0.0 {
            v.local = None;
        }
    }
    v
}

// ---------------------------------------------------------------- made-up data

fn hash(i: u32) -> f32 {
    (engine::hud::hash(i, 0x5eed) & 0xffff) as f32 / 65535.0
}

/// Smooth noise on the sphere at `g`, `scale` cells round it, 0..1.
fn noise(g: [f64; 3], scale: f64, seed: u32) -> f64 {
    let p = g.map(|c| c * scale + 100.0);
    let i = p.map(|c| c.floor());
    let f = p.map(|c| {
        let f = c - c.floor();
        f * f * (3.0 - 2.0 * f)
    });
    let corner = |dx: f64, dy: f64, dz: f64| {
        let key = (((i[0] + dx) as i64 * 73856093)
            ^ ((i[1] + dy) as i64 * 19349663)
            ^ ((i[2] + dz) as i64 * 83492791)) as u32;
        f64::from(hash(key ^ seed))
    };
    let mut v = 0.0;
    for (dx, dy, dz) in [
        (0.0, 0.0, 0.0),
        (1.0, 0.0, 0.0),
        (0.0, 1.0, 0.0),
        (1.0, 1.0, 0.0),
        (0.0, 0.0, 1.0),
        (1.0, 0.0, 1.0),
        (0.0, 1.0, 1.0),
        (1.0, 1.0, 1.0),
    ] {
        let w = (if dx > 0.0 { f[0] } else { 1.0 - f[0] })
            * (if dy > 0.0 { f[1] } else { 1.0 - f[1] })
            * (if dz > 0.0 { f[2] } else { 1.0 - f[2] });
        v += w * corner(dx, dy, dz);
    }
    v
}

fn fbm(g: [f64; 3], seed: u32) -> f64 {
    (0..5)
        .map(|o| noise(g, 2.0 * 2f64.powi(o), seed + o as u32) * 0.5f64.powi(o + 1))
        .sum::<f64>()
        / 0.97
}

/// A field on a world grid `w` x `h` from `f(lat, lon, g)`.
fn field(w: u32, h: u32, channels: u32, f: impl Fn(f64, f64, [f64; 3]) -> Vec<f32>) -> Grid {
    let mut values = Vec::with_capacity((w * h * channels) as usize);
    for y in 0..h {
        let lat = 90.0 - (f64::from(y) + 0.5) * 180.0 / f64::from(h);
        for x in 0..w {
            let lon = -180.0 + (f64::from(x) + 0.5) * 360.0 / f64::from(w);
            values.extend(f(lat, lon, engine::geo::proj::geo_dir(lat, lon)));
        }
    }
    Grid::world([w, h], channels, values)
}

struct Fields {
    clouds: Arc<Grid>,
    /// Cumulus over San Diego with their base and top, for the approach.
    deck: Arc<Grid>,
    wind: Arc<Grid>,
    temperature: Arc<Grid>,
    pressure: Arc<Grid>,
}

fn fields() -> Fields {
    let clouds = field(512, 256, 1, |lat, _, g| {
        let band = (1.0 - (lat / 12.0).powi(2)).max(0.0) * 0.25
            + ((lat.abs() - 50.0) / 15.0).cos().max(0.0) * 0.2;
        vec![((fbm(g, 1) - 0.55 + band) * 2.5).clamp(0.0, 1.0) as f32]
    });
    // Pressure: highs and lows over a zonal pattern; the wind blows along
    // its isobars (geostrophic, turned to the hemisphere).
    let psl = |lat: f64, g: [f64; 3]| {
        1013.0 + 8.0 * (lat.to_radians() * 3.0).cos() + 28.0 * (fbm(g, 7) - 0.5)
    };
    let pressure = field(360, 180, 1, |lat, _, g| vec![psl(lat, g) as f32]);
    let wind = field(360, 180, 2, |lat, lon, _| {
        let d = 0.5;
        let p = |la: f64, lo: f64| psl(la, engine::geo::proj::geo_dir(la, lo));
        let dpx = (p(lat, lon + d) - p(lat, lon - d)) / (2.0 * d * lat.to_radians().cos().max(0.2));
        let dpy = (p(lat + d, lon) - p(lat - d, lon)) / (2.0 * d);
        let s = if lat >= 0.0 { 1.0 } else { -1.0 };
        let k = 2.5;
        let jet = 25.0 * (-((lat.abs() - 40.0) / 9.0).powi(2)).exp();
        vec![(-dpy * k * s + jet) as f32, (dpx * k * s) as f32]
    });
    let temperature = field(360, 180, 1, |lat, _, g| {
        vec![
            (30.0 - 55.0 * lat.to_radians().sin().abs().powf(1.4) + 8.0 * (fbm(g, 3) - 0.5)) as f32,
        ]
    });
    // Scattered to broken cumulus round San Diego, base 1300 m, tops to
    // 2200 m: the approach passes over, through and under them.
    let (w, h) = (96u32, 96u32);
    let mut deck = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let lat = 34.0 - (f64::from(y) + 0.5) * 2.5 / f64::from(h);
        for x in 0..w {
            let lon = -119.0 + (f64::from(x) + 0.5) * 3.0 / f64::from(w);
            // Patches some tens of km across.
            let g = engine::geo::proj::geo_dir(lat, lon).map(|c| c * 60.0);
            let cover = ((fbm(g, 11) - 0.5) * 2.5 + 0.42).clamp(0.0, 1.0) as f32;
            deck.extend([cover, 1300.0, 1500.0 + 700.0 * cover, 0.0]);
        }
    }
    let deck = Grid {
        size: [w, h],
        channels: 4,
        values: deck,
        bounds: [34.0, 31.5, -119.0, -116.0],
    };
    Fields {
        deck: Arc::new(deck),
        clouds: Arc::new(clouds),
        wind: Arc::new(wind),
        temperature: Arc::new(temperature),
        pressure: Arc::new(pressure),
    }
}

/// Made-up areas round San Diego: a fire's perimeter in the hills and a
/// storm's cone offshore.
fn zones_round_home() -> Vec<engine::geo::shapes::Area> {
    use engine::geo::shapes::Area;
    let fire = vec![
        [32.86, -116.78],
        [32.90, -116.70],
        [32.88, -116.60],
        [32.80, -116.58],
        [32.76, -116.66],
        [32.79, -116.75],
    ];
    vec![
        Area::new(fire, [0.9, 0.25, 0.05, 0.35], [1.0, 0.45, 0.1, 0.9], 2.5),
        Area::circle(
            31.9,
            -118.4,
            60.0,
            [0.2, 0.4, 1.0, 0.18],
            [0.5, 0.7, 1.0, 0.8],
        ),
    ]
}

/// Made-up airspace round San Diego: a shell like its class B (two
/// tiers) and a restricted cylinder downtown.
fn airspace_round_home() -> Vec<engine::geo::shapes::Volume> {
    use engine::geo::shapes::{Volume, circle};
    let blue = [0.25, 0.45, 1.0, 0.12];
    vec![
        Volume {
            rings: vec![circle(RUNWAY.0, RUNWAY.1, 9.0)],
            floor_m: 0.0,
            ceiling_m: 3050.0,
            colour: blue,
        },
        Volume {
            rings: vec![
                circle(RUNWAY.0, RUNWAY.1, 18.0),
                circle(RUNWAY.0, RUNWAY.1, 9.0),
            ],
            floor_m: 1500.0,
            ceiling_m: 3050.0,
            colour: blue,
        },
        Volume {
            rings: vec![circle(32.70, -117.13, 1.5)],
            floor_m: 0.0,
            ceiling_m: 900.0,
            colour: [1.0, 0.15, 0.1, 0.18],
        },
    ]
}

/// Hubs the made-up traffic flies between (and the labels).
const CITIES: [(&str, f64, f64); 24] = [
    ("SAN DIEGO", 32.72, -117.16),
    ("LOS ANGELES", 34.05, -118.24),
    ("SAN FRANCISCO", 37.77, -122.42),
    ("SEATTLE", 47.61, -122.33),
    ("DENVER", 39.74, -104.99),
    ("DALLAS", 32.78, -96.80),
    ("CHICAGO", 41.88, -87.63),
    ("NEW YORK", 40.71, -74.01),
    ("MEXICO CITY", 19.43, -99.13),
    ("HONOLULU", 21.31, -157.86),
    ("LONDON", 51.51, -0.13),
    ("PARIS", 48.86, 2.35),
    ("FRANKFURT", 50.11, 8.68),
    ("DUBAI", 25.20, 55.27),
    ("DELHI", 28.61, 77.21),
    ("SINGAPORE", 1.35, 103.82),
    ("HONG KONG", 22.32, 114.17),
    ("TOKYO", 35.68, 139.69),
    ("SYDNEY", -33.87, 151.21),
    ("SAO PAULO", -23.55, -46.63),
    ("JOHANNESBURG", -26.20, 28.05),
    ("CAIRO", 30.04, 31.24),
    ("MOSCOW", 55.76, 37.62),
    ("ANCHORAGE", 61.22, -149.90),
];

fn city(i: usize) -> (f64, f64) {
    CITIES
        .get(i % CITIES.len())
        .map(|c| (c.1, c.2))
        .unwrap_or(HOME)
}

/// 20,000 aircraft on great circles between the hubs, part way along.
fn aircraft() -> Vec<Point> {
    let n = CITIES.len() as u32;
    (0..20_000u32)
        .map(|i| {
            let (a, b) = (engine::hud::hash(i, 1) % n, engine::hud::hash(i, 2) % n);
            let (a, b) = (
                city(a as usize),
                city(if a == b { (b + 1) % n } else { b } as usize),
            );
            let ga = glam::DVec3::from_array(engine::geo::proj::geo_dir(a.0, a.1));
            let gb = glam::DVec3::from_array(engine::geo::proj::geo_dir(b.0, b.1));
            let k = f64::from(hash(i * 7 + 3));
            let ang = ga.angle_between(gb).max(1e-6);
            let at = |k: f64| (ga * ((1.0 - k) * ang).sin() + gb * (k * ang).sin()) / ang.sin();
            // Spread off the line, as real traffic is.
            let jitter = glam::DVec3::new(
                f64::from(hash(i * 3)) - 0.5,
                f64::from(hash(i * 5)) - 0.5,
                f64::from(hash(i * 11)) - 0.5,
            ) * 0.06;
            let p = (at(k) + jitter).normalize();
            let q = (at((k + 0.001).min(1.0)) + jitter).normalize();
            let (lat, lon) = engine::geo::proj::geo_latlon(p);
            let east = glam::DVec3::new(p.z, 0.0, -p.x).normalize_or(glam::DVec3::X);
            let north = p.cross(east);
            let d = q - p;
            let heading = d.dot(east).atan2(d.dot(north)).to_degrees();
            let alt = 3000.0 + 9000.0 * hash(i * 13);
            let hi = alt / 12000.0;
            let colour = [1.0 - 0.7 * hi, 0.5 + 0.25 * hi, 0.15 + 0.85 * hi, 0.85];
            let mut pt = Point::new(
                lat as f32,
                lon as f32,
                alt,
                heading as f32,
                230.0,
                0.0,
                Shape::Aircraft,
                3.6,
                colour,
            );
            if i == 0 {
                pt.set_flag(points::SELECTED, true);
            }
            pt
        })
        .collect()
}

fn routes() -> Vec<Line> {
    (1..CITIES.len())
        .step_by(2)
        .map(|i| {
            let (lat, lon) = city(i);
            let mut l = Line::great_circle(
                (HOME.0 as f32, HOME.1 as f32),
                (lat as f32, lon as f32),
                0.0,
                [1.0, 0.75, 0.3, 0.8],
                1.6,
            );
            l.dash_km = 300.0;
            l.flow_kmps = 150.0;
            l
        })
        .collect()
}

fn pulses() -> Vec<Pulse> {
    [
        (32.2, -115.3),
        (35.7, -117.6),
        (19.4, -155.3),
        (38.3, 142.4),
    ]
    .iter()
    .enumerate()
    .map(|(i, (lat, lon))| {
        Pulse::new(
            *lat,
            *lon,
            i as f32 * 0.7,
            2.5,
            220.0,
            3.0,
            [1.0, 0.35, 0.15, 1.0],
        )
    })
    .collect()
}

// ---------------------------------------------------------------- the screen

pub struct Atlas {
    layers: Layers,
    labels: Vec<Label>,
    fields: Fields,
    aircraft: Arc<Vec<Point>>,
    routes: Arc<Vec<Line>>,
    pulses: Arc<Vec<Pulse>>,
    coast: Vec<Line>,
    borders: Vec<Line>,
    rivers: Vec<Line>,
    last_t: Option<f64>,
}

pub struct AtlasScene {
    geo: GeoScene,
    dt: f32,
}

pub struct AtlasFrame {
    stage: Stage,
    post: PostU,
    glyphs: Vec<Glyph>,
    geo: GeoFrame,
    /// The chased airliner.
    plane: Option<Pose>,
}

impl gfx::Frame for AtlasFrame {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

impl gfx::Scene for AtlasScene {
    type Frame = AtlasFrame;

    fn warmup(&self) -> f64 {
        2.0
    }

    fn advance(
        &mut self,
        _: &Gpu,
        _: &mut wgpu::CommandEncoder,
        _: &Views,
        _: &AtlasFrame,
        dt: f32,
    ) {
        self.dt = dt;
    }

    fn seek(&mut self, _t: f64) {
        self.dt = 0.0;
    }

    fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        frame: &AtlasFrame,
        _: [u32; 2],
    ) {
        if let Some(a) = self.geo.get_mut::<Model>("airliner") {
            a.pose = frame.plane;
        }
        // DMSP's lights hand over to Black Marble's as its tiles come in.
        let fine = self
            .geo
            .get_mut::<Streamed>("night_lights")
            .map_or(0.0, |l| l.shown());
        if let Some(n) = self.geo.get_mut::<Surface>("night") {
            n.u.p[1] = 1.0 - fine;
        }
        if let Some(sky) = self.geo.get_mut::<Sky>("stars") {
            sky.epoch_unix = sun_unix(frame.geo.time) - frame.geo.time * sky.rate;
        }
        self.geo
            .prepare(gpu, enc, views, &frame.geo, std::mem::take(&mut self.dt));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, _: &AtlasFrame, _: [u32; 2]) {
        self.geo.draw(pass, views, 0);
    }
}

/// The layers in the order they draw, and whether they start on.
fn metas() -> Vec<(Meta, bool)> {
    vec![
        (Meta::new("stars", "Stars", 0).only_3d(), true),
        (Meta::new("imagery", "Imagery", 10), true),
        (Meta::new("sentinel2", "Sentinel-2", 11), true),
        (Meta::new("relief", "Relief", 12), true),
        (Meta::new("night", "Night and city lights", 13), true),
        (Meta::new("night_lights", "City lights close up", 14), true),
        (Meta::new("temperature", "Temperature", 15), false),
        (Meta::new("terrain", "Terrain", 19).only_3d(), true),
        (Meta::new("airport3d", "Airport in 3D", 19).only_3d(), true),
        (Meta::new("clouds", "Clouds", 20), true),
        (Meta::new("pressure", "Pressure", 22), false),
        (Meta::new("isobars", "Isobars", 23), false),
        (Meta::new("satellite", "Satellite, 1 Nov", 16), false),
        (Meta::new("air", "Atmosphere", 24).only_3d(), true),
        (Meta::new("graticule", "Graticule", 25), true),
        (Meta::new("clouds3d", "Clouds close up", 29).only_3d(), true),
        (Meta::new("zones", "Areas", 27), true),
        (Meta::new("airspace", "Airspace", 28), true),
        (Meta::new("rivers", "Rivers", 30), false),
        (Meta::new("borders", "Borders", 31), true),
        (Meta::new("coast", "Coastlines", 32), true),
        (Meta::new("routes", "Routes", 40), true),
        (Meta::new("wind", "Winds", 45), false),
        (Meta::new("pulses", "Quakes", 50), true),
        (Meta::new("aircraft", "Aircraft", 60), true),
        (Meta::new("airliner", "Chased airliner", 62).only_3d(), true),
        (Meta::new("city", "City in 3D", 21).only_3d(), true),
        (Meta::new("labels", "Labels", 70), true),
    ]
}

impl Atlas {
    fn geo_frame(&mut self, view: ProjView, t: f64, size: [u32; 2]) -> GeoFrame {
        let feeds = vec![
            ("clouds", Feed::Grid(self.fields.clouds.clone())),
            ("clouds3d", Feed::Grid(self.fields.deck.clone())),
            ("temperature", Feed::Grid(self.fields.temperature.clone())),
            ("pressure", Feed::Grid(self.fields.pressure.clone())),
            ("isobars", Feed::Grid(self.fields.pressure.clone())),
            ("wind", Feed::Grid(self.fields.wind.clone())),
            ("aircraft", Feed::Points(self.aircraft.clone())),
            ("routes", Feed::Lines(self.routes.clone())),
            ("pulses", Feed::Pulses(self.pulses.clone())),
        ];
        GeoFrame {
            fades: self.layers.fades(&view),
            view,
            time: t,
            sun: sun::direction(sun_unix(t)),
            size,
            quality: Quality::fixed(engine::geo::quality::Level::High),
            feeds,
        }
    }

    fn frame_of(
        &mut self,
        view: ProjView,
        clock: Clock,
        size: [u32; 2],
        caption: bool,
    ) -> AtlasFrame {
        let t = clock.t;
        let geo = self.geo_frame(view, t, size);
        let camera = view.camera();
        let mut glyphs = Vec::new();
        let fade = self
            .layers
            .list()
            .find(|e| e.0.id == "labels")
            .map(|e| e.2)
            .unwrap_or(0.0);
        labels::glyphs(&self.labels, &view, size, fade, t as f32, &mut glyphs);
        if caption {
            let mut hud = Hud::new(&mut glyphs, t as f32, size);
            let name = view.target().proj.name().to_uppercase();
            let y = hud.h - 60.0 * hud.unit;
            hud.text_at(
                &format!("ATLAS / {name}"),
                30.0 * hud.unit,
                y,
                2.4,
                [0.9, 0.95, 1.0, 1.0],
                -10.0,
                0.8,
            );
            let on: Vec<String> = self
                .layers
                .list()
                .filter(|e| e.1)
                .map(|e| e.0.name.to_uppercase())
                .collect();
            hud.text_at(
                &on.join("  "),
                30.0 * hud.unit,
                y + 28.0 * hud.unit,
                1.1,
                [0.55, 0.7, 0.85, 1.0],
                -10.0,
                0.3,
            );
        }
        AtlasFrame {
            stage: Stage {
                clock,
                sun: (geo.sun, 1.0),
                views: vec![View::full(camera)],
            },
            post: PostU {
                a: [1.0, 0.0, 0.015, 0.0],
                b: [t as f32, 0.03, 0.15, 0.0],
                c: [
                    1.0 / size[0].max(1) as f32,
                    1.0 / size[1].max(1) as f32,
                    0.0,
                    0.0,
                ],
                d: [0.0; 4],
            },
            glyphs,
            geo,
            plane: airliner(t),
        }
    }

    /// Fades on to `t` (a jump settles them).
    fn step_layers(&mut self, t: f64) {
        let dt = self
            .last_t
            .map(|l| t - l)
            .filter(|d| (0.0..0.5).contains(d));
        self.last_t = Some(t);
        match dt {
            Some(d) => self.layers.step(d as f32),
            None => self.layers.settle(),
        }
    }
}

/// The free mode: the viewer's own view.
pub struct Explore {
    view: ProjView,
    next: bool,
    toggles: Vec<usize>,
    last: Option<f64>,
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        Explore {
            view: tour(f64::from(t)),
            next: false,
            toggles: Vec::new(),
            last: None,
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        if key.eq_ignore_ascii_case("p") {
            self.next = true;
        } else if let Some(d) = key.chars().next().and_then(|c| c.to_digit(10)) {
            self.toggles.push(if d == 0 { 10 } else { d as usize });
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        self.view.drag(f64::from(dx), f64::from(dy), f64::from(h));
    }

    fn wheel(&mut self, steps: f32) {
        let a = &mut self.view.a;
        a.zoom = (a.zoom + f64::from(steps) * 0.25).clamp(-0.5, 18.0);
        self.view.b.zoom = a.zoom;
    }
}

impl Demo for Atlas {
    const TITLE: &'static str = "ATLAS";
    const NAME: &'static str = "atlas";
    const EXPLORE_KEYS: &'static str =
        "drag pan or turn, wheel zoom, p next projection, 1-9 0 toggle layers, r replay";
    const SCORE: &'static dyn engine::music::Score = <crate::mapdemo::Meridian as Demo>::SCORE;
    type Scene = AtlasScene;
    type Explore = Explore;

    fn load() -> Result<Atlas, String> {
        let mut layers = Layers::new();
        for (m, on) in metas() {
            layers.add(m, on);
        }
        let mut labels: Vec<Label> = CITIES
            .iter()
            .enumerate()
            .map(|(i, c)| Label::new(c.1, c.2, c.0, 100.0 - i as f32))
            .collect();
        if let Some(l) = labels.first_mut() {
            l.size = 2.2;
            l.colour = [1.0, 0.85, 0.4, 1.0];
        }
        Ok(Atlas {
            layers,
            labels,
            fields: fields(),
            aircraft: Arc::new(aircraft()),
            routes: Arc::new(routes()),
            pulses: Arc::new(pulses()),
            coast: lines::coastlines()?,
            borders: lines::borders()?,
            rivers: lines::rivers()?,
            last_t: None,
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<AtlasScene, String> {
        let mut geo = GeoScene::new(gpu);
        let g = &geo.geo;
        let mut add: Vec<(Meta, Box<dyn engine::geo::GeoLayer>)> = Vec::new();
        let m = |id: &'static str| {
            metas()
                .into_iter()
                .map(|e| e.0)
                .find(|e| e.id == id)
                .unwrap_or_else(|| Meta::new(id, id, 99))
        };
        let s2 = Streamed::sentinel2(gpu, g);
        let mut sky = Sky::new(gpu, g, EPOCH)?;
        sky.rate = SUN_RATE;
        add.push((m("stars"), Box::new(sky)));
        add.push((m("imagery"), Box::new(Surface::imagery(gpu, g)?)));
        add.push((m("sentinel2"), Box::new(s2)));
        add.push((m("relief"), Box::new(Surface::relief(gpu, g)?)));
        add.push((
            m("temperature"),
            Box::new(Surface::scalar(gpu, g, &Ramp::temperature())),
        ));
        add.push((m("night"), Box::new(Surface::night(gpu, g)?)));
        add.push((m("night_lights"), Box::new(Streamed::lights(gpu, g))));
        add.push((
            m("terrain"),
            Box::new(engine::geo::terrain::Terrain::new(gpu, g)?),
        ));
        let mut airport = engine::geo::airport::Airport::new(gpu, g);
        airport.load(KSAN.0, KSAN.1, 4000.0);
        add.push((m("airport3d"), Box::new(airport)));
        add.push((
            m("clouds"),
            Box::new(Surface::clouds(gpu, g, 8000.0).far_only()),
        ));
        add.push((
            m("clouds3d"),
            Box::new(engine::geo::clouds::Clouds::new(gpu, g)?),
        ));
        let mut zones = engine::geo::shapes::Areas::new(gpu, g);
        zones.set(gpu, &zones_round_home());
        add.push((m("zones"), Box::new(zones)));
        let mut airspace = engine::geo::shapes::Volumes::new(gpu, g);
        airspace.set(gpu, &airspace_round_home());
        add.push((m("airspace"), Box::new(airspace)));
        add.push((
            m("pressure"),
            Box::new(Surface::scalar(gpu, g, &Ramp::pressure())),
        ));
        add.push((
            m("isobars"),
            Box::new(Surface::contours(
                gpu,
                g,
                4.0,
                1000.0,
                5.0,
                [1.0, 1.0, 1.0, 0.55],
            )),
        ));
        add.push((m("air"), Box::new(engine::geo::sky::Air::new(gpu, g))));
        // A day of NASA's MODIS true colour (GIBS) as a streamed XYZ layer.
        let modis = engine::assets::Pyramid::xyz(
            "gibs_modis_2026-11-01",
            "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/MODIS_Terra_CorrectedReflectance_TrueColor/default/2026-11-01/GoogleMapsCompatible_Level9/{z}/{y}/{x}.jpg",
            9,
        );
        add.push((m("satellite"), Box::new(Streamed::raster(gpu, g, modis, 0))));
        add.push((
            m("graticule"),
            Box::new(Surface::graticule(gpu, g, 10.0, 3.0)),
        ));
        add.push((m("rivers"), Box::new(Polylines::new(gpu, g, &self.rivers))));
        add.push((
            m("borders"),
            Box::new(Polylines::new(gpu, g, &self.borders)),
        ));
        add.push((m("coast"), Box::new(Polylines::new(gpu, g, &self.coast))));
        add.push((m("routes"), Box::new(Polylines::new(gpu, g, &[]))));
        add.push((m("wind"), Box::new(Wind::new(gpu, g))));
        add.push((m("pulses"), Box::new(Pulses::new(gpu, g))));
        add.push((m("aircraft"), Box::new(Points::new(gpu, g))));
        add.push((
            m("airliner"),
            Box::new(Model::aircraft(gpu, g, Category::NarrowBody)),
        ));
        add.push((
            m("city"),
            Box::new(engine::geo::city::city(
                gpu, g, DOWNTOWN.0, DOWNTOWN.1, 1600.0,
            )?),
        ));
        for (meta, layer) in add {
            geo.add(meta, layer);
        }
        Ok(AtlasScene { geo, dt: 0.0 })
    }

    fn scene_starts() -> Vec<f64> {
        TOUR.iter().map(|s| s.0).collect()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], _levels: &Levels) -> AtlasFrame {
        let t = clock.t;
        for (id, from, to) in ON {
            self.layers.set(id, (from..to).contains(&t));
        }
        self.step_layers(t);
        self.frame_of(tour(t), clock, size, true)
    }

    fn explore(
        &mut self,
        e: &mut Explore,
        clock: Clock,
        _song: Clock,
        size: [u32; 2],
        _levels: &Levels,
    ) -> AtlasFrame {
        let dt = e
            .last
            .map(|l| (clock.t - l).clamp(0.0, 0.25))
            .unwrap_or(0.0);
        e.last = Some(clock.t);
        if std::mem::take(&mut e.next) {
            let p = e.view.target().proj.next();
            e.view.set_projection(p, size, None);
        }
        let ids: Vec<&str> = self.layers.list().map(|l| l.0.id).collect();
        for k in std::mem::take(&mut e.toggles) {
            if let Some(id) = ids.get(k) {
                self.layers.toggle(id);
            }
        }
        e.view.step(dt);
        self.layers.step(dt as f32);
        self.frame_of(e.view, clock, size, true)
    }
}
