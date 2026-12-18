//! The demo's script as data: a table of scenes, each a camera path with
//! the parameters of its view (city, hour, data view, weather) as keys
//! over the scene's progress, evaluated by one small function ([`place`]
//! for the camera, [`look`] for the view); the transitions and the
//! on-screen text. `frame(clock)` turns a moment into everything the
//! renderer draws; it reads the world and changes nothing (the traffic
//! moves on in the scene's `advance`).

use crate::gfx::{FrameDesc, Kind, LookU, OverlayU, Rose, ViewDesc};
use crate::music as audio;
use crate::osm::{City, ROSE_BINS, SPECS};
use crate::sun::{self, Utc};
use engine::clock::Clock;
use engine::gfx::PostU;
use engine::hud::{self, Hud};
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::{DVec3, Vec2, Vec3};
use std::fmt::Write as _;
use std::sync::Arc;

// ---------------------------------------------------------------- the world

/// Pre-formatted static labels for one city (invariant across frames).
struct CityLabels {
    stats: [String; 5],
    order: String,
    quad_order: String,
    rail_order: String,
}

pub struct World {
    pub cities: Arc<[City]>,
    /// Pre-formatted static HUD strings per city.
    labels: Vec<CityLabels>,
    /// Sunset on 12 July in New York, local hours (for Manhattanhenge).
    ny_sunset: f64,
}

impl World {
    pub fn new(cities: Arc<[City]>) -> World {
        let labels = cities
            .iter()
            .map(|c| {
                let (cars, walkers) = crate::sim::census(c);
                CityLabels {
                    stats: [
                        format!("{} BUILDINGS", thousands(c.stats.buildings)),
                        format!(
                            "{:.0}% WITH A MAPPED HEIGHT",
                            100.0 * c.stats.tagged as f32 / c.stats.buildings.max(1) as f32
                        ),
                        format!(
                            "{:.0} KM OF STREETS  {} LIGHTS",
                            c.stats.street_km, c.stats.signals
                        ),
                        format!(
                            "{:.0} KM OF TRACK  {} TREES",
                            c.stats.rail_km,
                            thousands(c.stats.trees)
                        ),
                        format!("{} CARS  {} WALKING", thousands(cars), thousands(walkers)),
                    ],
                    order: format!("ORDER {:.2}", c.phi),
                    quad_order: format!("ORDER  {:.2}", c.phi),
                    rail_order: format!("STREETS: ORDER {:.2}", c.phi),
                }
            })
            .collect();
        let ny = SPECS
            .get(NEW_YORK)
            .map(|s| (s.origin, s.utc))
            .unwrap_or(((40.756, -73.985), -4.0));
        // The minute the sun's elevation crosses zero.
        let mut ny_sunset = 20.4;
        for m in 0..300 {
            let local = 18.5 + f64::from(m) / 60.0;
            let (_, el) = sun::position(ny.0.0, ny.0.1, utc_of(local, ny.1));
            if el < 0.0 {
                ny_sunset = local;
                break;
            }
        }
        World {
            cities,
            labels,
            ny_sunset,
        }
    }

    fn city(&self, i: usize) -> Option<&City> {
        self.cities.get(i)
    }

    fn labels(&self, i: usize) -> Option<&CityLabels> {
        self.labels.get(i)
    }
}

const NEW_YORK: usize = 2;
/// The title's index among the cities' meshes.
const LOGO: usize = 4;

/// 12 July 2026 at `local` hours in a zone `offset` hours ahead of UTC.
fn utc_of(local: f64, offset: f64) -> Utc {
    Utc {
        year: 2026,
        month: 7,
        day: 12,
        hour: local - offset,
    }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where city `city`'s views stand: metres round its origin (the title
/// stands nowhere: at 0 N 0 E).
fn space(city: usize) -> Space {
    let (lat, lon) = SPECS.get(city).map(|s| s.origin).unwrap_or((0.0, 0.0));
    Space::Local(Geodetic::new(lat, lon, 0.0))
}

/// A city camera's near plane: closer to the ground, closer to the eye.
fn near(height: f32) -> f64 {
    f64::from((height * 0.02).clamp(0.3, 4.0))
}

/// A camera in city `city` from `eye` to `at`, punched in a little by a
/// `crash`; infinite reversed Z.
fn city_camera(city: usize, eye: Vec3, at: Vec3, fov: f32, crash: f32) -> Camera {
    let eye = at + (eye - at) * (1.0 - crash * 0.02);
    Camera::look(
        space(city),
        eye.as_dvec3(),
        at.as_dvec3(),
        DVec3::Y,
        fov.into(),
        near(eye.y),
        None,
    )
}

// ---------------------------------------------------------------- keys and paths

#[derive(Clone, Copy)]
enum Ease {
    Linear,
    /// A smoothstep over that span of the scene's progress.
    Smooth(f32, f32),
    /// Up over the first span, down over the second.
    Window(f32, f32, f32, f32),
}

impl Ease {
    fn at(self, u: f32) -> f32 {
        match self {
            Ease::Linear => u,
            Ease::Smooth(a, b) => smooth(a, b, u),
            Ease::Window(a, b, c, d) => smooth(a, b, u) * (1.0 - smooth(c, d, u)),
        }
    }
}

/// A number over a scene: `from` to `to` as its progress runs through `ease`.
#[derive(Clone, Copy)]
struct Key {
    from: f32,
    to: f32,
    ease: Ease,
}

const fn key(from: f32, to: f32) -> Key {
    Key {
        from,
        to,
        ease: Ease::Linear,
    }
}

const fn eased(from: f32, to: f32, ease: Ease) -> Key {
    Key { from, to, ease }
}

const fn fixed(v: f32) -> Key {
    key(v, v)
}

impl Key {
    fn at(self, u: f32) -> f32 {
        lerp(self.from, self.to, self.ease.at(u))
    }
}

/// A point over a scene, as [`Key`].
#[derive(Clone, Copy)]
struct VKey {
    from: Vec3,
    to: Vec3,
    ease: Ease,
}

const fn vfixed(x: f32, y: f32, z: f32) -> VKey {
    let v = Vec3::new(x, y, z);
    VKey {
        from: v,
        to: v,
        ease: Ease::Linear,
    }
}

impl VKey {
    fn at(self, u: f32) -> Vec3 {
        let e = self.ease.at(u);
        Vec3::new(
            lerp(self.from.x, self.to.x, e),
            lerp(self.from.y, self.to.y, e),
            lerp(self.from.z, self.to.z, e),
        )
    }
}

/// A place in a city.
#[derive(Clone, Copy)]
enum Spot {
    /// A landmark's latitude and longitude.
    At(f64, f64),
    /// Where the walking isochrone starts.
    Hub,
}

/// How a camera moves through a scene.
#[derive(Clone, Copy)]
enum Path {
    /// Round `centre`: at angle `angle` turning `spin` radians a second,
    /// `radius` out and `height` up, looking at `centre` + `at`.
    Orbit {
        centre: Spot,
        angle: Key,
        spin: f32,
        radius: Key,
        height: Key,
        at: VKey,
    },
    /// From `from` towards `to` (`along` of the way), `side` metres to the
    /// right and `up` metres up, looking at `to` raised by `look_up`.
    Approach {
        from: Spot,
        to: Spot,
        along: Key,
        side: Key,
        up: Key,
        look_up: Key,
    },
    /// Along the open rail route nearest `near`, from `start` metres past
    /// it at `speed` metres a second, `lift` from low along the track (0)
    /// to up and over it (1).
    Rail {
        near: Spot,
        start: f32,
        speed: f32,
        lift: Key,
    },
    /// On the street by `near` that runs closest to the Sun's bearing,
    /// `back` metres down it and `up` metres up, looking `ahead` metres
    /// further down it raised by `look_up`.
    Sunward {
        near: Spot,
        back: Key,
        up: Key,
        ahead: f32,
        look_up: Key,
    },
    /// Eye and target on keys of their own.
    Dolly { eye: VKey, at: VKey },
}

/// The local hour of a scene: `from` plus `span` over it, after New
/// York's sunset or after midnight.
#[derive(Clone, Copy)]
struct Hours {
    from: f64,
    span: f64,
    after_sunset: bool,
}

const fn hours(from: f64, span: f64) -> Hours {
    Hours {
        from,
        span,
        after_sunset: false,
    }
}

const fn after_sunset(from: f64, span: f64) -> Hours {
    Hours {
        from,
        span,
        after_sunset: true,
    }
}

/// A data view (1 heights, 2 walking time, 3 x-ray) and how much of it.
#[derive(Clone, Copy)]
struct Data {
    mode: f32,
    amount: Key,
    minutes: Key,
}

/// What a city scene adds over its view.
#[derive(Clone, Copy, PartialEq)]
enum Extra {
    None,
    /// Tokyo's street-orientation rose beside the tracks.
    RailRose,
    /// Paris's rose, big, while the heights wait.
    ParisRose,
    /// The walking time reached.
    Minutes,
}

/// A city view over a scene.
#[derive(Clone, Copy)]
struct Shot {
    city: usize,
    path: Path,
    fov: Key,
    hours: Hours,
    /// The data view's phases, each from a progress on.
    data: &'static [(f32, Data)],
    wet: f32,
    fog: f32,
    clouds: f32,
    /// The Sun's lens flare, when it is in view.
    flare: bool,
    extra: Extra,
}

/// Where a scene's spot `s` is in city `city`.
fn spot_of(world: &World, city: usize, s: Spot) -> Option<Vec3> {
    match s {
        Spot::At(lat, lon) => Some(spot(city, lat, lon)),
        Spot::Hub => world.city(city).map(|c| c.hub),
    }
}

/// The eye and target of `path` in city `city` at progress `u`, `local`
/// seconds into the scene, at local `hours`.
fn place(
    world: &World,
    city: usize,
    path: Path,
    u: f32,
    local: f32,
    hours: f64,
) -> Option<(Vec3, Vec3)> {
    Some(match path {
        Path::Orbit {
            centre,
            angle,
            spin,
            radius,
            height,
            at,
        } => {
            let c = spot_of(world, city, centre)?;
            let a = angle.at(u) + spin * local;
            let r = radius.at(u);
            (
                c + Vec3::new(a.cos() * r, height.at(u), a.sin() * r),
                c + at.at(u),
            )
        }
        Path::Approach {
            from,
            to,
            along,
            side,
            up,
            look_up,
        } => {
            let (a, b) = (spot_of(world, city, from)?, spot_of(world, city, to)?);
            let dir = (b - a).normalize_or(Vec3::X);
            let right = Vec3::new(-dir.z, 0.0, dir.x);
            (
                a.lerp(b, along.at(u)) + right * side.at(u) + Vec3::Y * up.at(u),
                b + Vec3::Y * look_up.at(u),
            )
        }
        Path::Rail {
            near,
            start,
            speed,
            lift,
        } => {
            let station = spot_of(world, city, near)?;
            let (route, _) = world
                .city(city)?
                .routes
                .iter()
                // The camera rides one of the long main lines (the routes
                // come longest first).
                .take(24)
                .filter(|r| !r.tunnel && r.len > 700.0)
                .map(|r| {
                    let d2 = r
                        .pts
                        .iter()
                        .map(|p| p.distance_squared(station))
                        .fold(f32::MAX, f32::min);
                    (r, d2)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            let s0 = route
                .cum
                .iter()
                .zip(&route.pts)
                .min_by(|a, b| {
                    a.1.distance_squared(station)
                        .total_cmp(&b.1.distance_squared(station))
                })
                .map(|(s, _)| *s)
                .unwrap_or(0.0);
            let s = s0 + start + local * speed;
            let (p, d) = route.at(s);
            let side = Vec3::new(-d.z, 0.0, d.x);
            let lift = lift.at(u);
            (
                p + side * lerp(28.0, 160.0, lift) + Vec3::Y * lerp(14.0, 520.0, lift)
                    - d * lerp(0.0, 250.0, lift),
                route.at(s + lerp(120.0, 350.0, lift)).0 + Vec3::Y * lerp(6.0, -40.0, lift),
            )
        }
        Path::Sunward {
            near,
            back,
            up,
            ahead,
            look_up,
        } => {
            let bearing = sun_now(city, hours).az as f32;
            let (p, d) = street_point(world.city(city)?, spot_of(world, city, near)?, bearing);
            let fwd = Vec3::new(d.x, 0.0, d.z);
            let back = back.at(u);
            (
                p + fwd * back + Vec3::Y * up.at(u),
                p + fwd * (back + ahead) + Vec3::Y * look_up.at(u),
            )
        }
        Path::Dolly { eye, at } => (eye.at(u), at.at(u)),
    })
}

/// The view `shot` gives at progress `u`, `local` seconds into its scene.
fn look(world: &World, shot: &Shot, u: f32, local: f32, crash: f32) -> Option<Look> {
    let h = shot.hours;
    let base = if h.after_sunset { world.ny_sunset } else { 0.0 };
    let hours = base + h.from + h.span * f64::from(u);
    let (eye, at) = place(world, shot.city, shot.path, u, local, hours)?;
    let data = shot
        .data
        .iter()
        .rev()
        .find(|(from, _)| u >= *from)
        .map_or([0.0; 4], |(_, d)| {
            [d.mode, d.amount.at(u), d.minutes.at(u), 0.0]
        });
    Some(Look {
        city: shot.city,
        camera: city_camera(shot.city, eye, at, shot.fov.at(u), crash),
        hours,
        data,
        wet: shot.wet,
        fog: shot.fog,
        clouds: shot.clouds,
        bare: false,
    })
}

// ---------------------------------------------------------------- scenes

enum Show {
    /// The title as a city at dawn.
    Logo,
    /// The flight over the globe to city `n`.
    Flight(usize),
    City(&'static Shot),
    /// The four cities at once.
    Quad,
    /// The credits beside the globe.
    Outro,
}

struct Scene {
    bar: f32,
    bars: f32,
    show: Show,
    title: &'static str,
    sub: &'static str,
    /// Enter through a hexagon wipe from the previous scene's last frame.
    wipe: bool,
}

const NO_DATA: &[(f32, Data)] = &[];

const fn shot(
    city: usize,
    path: Path,
    fov: f32,
    hours: Hours,
    wet: f32,
    fog: f32,
    clouds: f32,
) -> Shot {
    Shot {
        city,
        path,
        fov: fixed(fov),
        hours,
        data: NO_DATA,
        wet,
        fog,
        clouds,
        flare: false,
        extra: Extra::None,
    }
}

const SHINJUKU: Shot = Shot {
    flare: true,
    // A slow arc past the towers of Nishi-Shinjuku towards the sunrise.
    ..shot(
        0,
        Path::Orbit {
            centre: Spot::At(35.6894, 139.6917),
            angle: eased(-2.4, -1.2, Ease::Smooth(0.0, 1.0)),
            spin: 0.0,
            radius: key(1500.0, 1050.0),
            height: key(520.0, 300.0),
            at: vfixed(250.0, 80.0, -60.0),
        },
        42.0,
        hours(4.25, 0.95),
        0.0,
        0.0006,
        0.45,
    )
};

const RAILS: Shot = Shot {
    // Low along the tracks south of Shinjuku station, then up and over.
    fov: eased(52.5, 45.0, Ease::Smooth(0.3, 0.9)),
    data: &[(
        0.0,
        Data {
            mode: 3.0,
            amount: eased(0.0, 1.0, Ease::Smooth(0.5, 0.6)),
            minutes: fixed(0.0),
        },
    )],
    extra: Extra::RailRose,
    ..shot(
        0,
        Path::Rail {
            near: Spot::At(35.6896, 139.7006),
            start: -500.0,
            speed: 22.0,
            lift: eased(0.25, 1.0, Ease::Smooth(0.3, 0.9)),
        },
        0.0,
        hours(6.2, 0.6),
        0.0,
        0.0005,
        0.35,
    )
};

const EIFFEL: Shot = Shot {
    flare: true,
    // From the Trocadero over the Seine to the tower.
    ..shot(
        1,
        Path::Approach {
            from: Spot::At(48.8625, 2.2875),
            to: Spot::At(48.85826, 2.2945),
            along: eased(-0.15, 0.55, Ease::Smooth(0.0, 1.0)),
            side: key(-120.0, 220.0),
            up: key(90.0, 210.0),
            look_up: key(150.0, 120.0),
        },
        50.0,
        hours(13.6, 0.4),
        0.0,
        0.00025,
        0.3,
    )
};

const ETOILE: Shot = Shot {
    data: &[(
        0.0,
        Data {
            mode: 1.0,
            amount: eased(0.0, 1.0, Ease::Smooth(0.5, 0.6)),
            minutes: fixed(0.0),
        },
    )],
    extra: Extra::ParisRose,
    ..shot(
        1,
        Path::Orbit {
            centre: Spot::At(48.8738, 2.29504),
            angle: fixed(0.4),
            spin: 0.06,
            radius: eased(700.0, 420.0, Ease::Smooth(0.0, 0.5)),
            height: eased(900.0, 560.0, Ease::Smooth(0.0, 0.5)),
            at: vfixed(0.0, 0.0, 0.0),
        },
        50.0,
        hours(14.5, 0.5),
        0.0,
        0.0002,
        0.3,
    )
};

const WALK: Shot = Shot {
    data: &[(
        0.0,
        Data {
            mode: 2.0,
            amount: eased(0.0, 1.0, Ease::Smooth(0.0, 0.08)),
            minutes: eased(0.0, 20.0, Ease::Smooth(0.05, 0.9)),
        },
    )],
    extra: Extra::Minutes,
    ..shot(
        1,
        Path::Orbit {
            centre: Spot::Hub,
            angle: fixed(2.2),
            spin: 0.03,
            radius: key(900.0, 1500.0),
            height: key(900.0, 1600.0),
            at: vfixed(0.0, 0.0, -150.0),
        },
        50.0,
        hours(16.0, 0.5),
        0.0,
        0.00018,
        0.35,
    )
};

const HENGE: Shot = Shot {
    flare: true,
    // On 42nd Street by Tudor City, looking west to where the sun is.
    ..shot(
        NEW_YORK,
        Path::Sunward {
            near: Spot::At(40.7495, -73.9707),
            back: key(0.0, 400.0),
            up: key(9.0, 22.0),
            ahead: 2000.0,
            look_up: key(70.0, 40.0),
        },
        38.0,
        after_sunset(-0.36, 0.33),
        0.2,
        0.00035,
        0.25,
    )
};

const NIGHTFALL: Shot = shot(
    NEW_YORK,
    Path::Orbit {
        centre: Spot::At(40.74844, -73.98566),
        angle: fixed(-0.9),
        spin: 0.05,
        radius: key(1300.0, 900.0),
        height: key(420.0, 330.0),
        at: vfixed(0.0, 180.0, -300.0),
    },
    48.0,
    after_sunset(0.05, 1.1),
    0.25,
    0.0003,
    0.0,
);

const HEIGHTS: Shot = Shot {
    data: &[
        (
            0.0,
            Data {
                mode: 1.0,
                amount: eased(0.0, 1.0, Ease::Window(0.0, 0.06, 0.46, 0.52)),
                minutes: fixed(0.0),
            },
        ),
        (
            0.5,
            Data {
                mode: 3.0,
                amount: eased(0.0, 1.0, Ease::Smooth(0.5, 0.56)),
                minutes: fixed(0.0),
            },
        ),
    ],
    ..shot(
        NEW_YORK,
        Path::Orbit {
            centre: Spot::At(40.7580, -73.9855),
            angle: fixed(1.9),
            spin: 0.04,
            radius: key(2100.0, 1700.0),
            height: key(1300.0, 1100.0),
            at: vfixed(0.0, 60.0, 400.0),
        },
        48.0,
        after_sunset(2.0, 0.0),
        0.25,
        0.00022,
        0.0,
    )
};

/// A spiral up the Burj Khalifa, from the lake to above the spire.
const BURJ: Shot = shot(
    3,
    Path::Orbit {
        centre: Spot::At(25.1972, 55.2744),
        angle: fixed(3.6),
        spin: 0.12,
        radius: eased(520.0, 900.0, Ease::Smooth(0.0, 1.0)),
        height: eased(30.0, 1050.0, Ease::Smooth(0.0, 1.0)),
        at: VKey {
            from: Vec3::new(0.0, 300.0, 0.0),
            to: Vec3::new(0.0, 520.0, 0.0),
            ease: Ease::Smooth(0.0, 1.0),
        },
    },
    52.0,
    hours(22.0, 0.3),
    0.0,
    0.00045,
    0.0,
);

/// One of the quad's four: an orbit round (`lat`, `lon`) `r` out and `h` up.
#[allow(clippy::too_many_arguments)]
const fn quad(
    city: usize,
    lat: f64,
    lon: f64,
    r: f32,
    h: f32,
    a0: f32,
    hours: Hours,
    fog: f32,
) -> Shot {
    let path = Path::Orbit {
        centre: Spot::At(lat, lon),
        angle: fixed(a0),
        spin: 0.07,
        radius: fixed(r),
        height: fixed(h),
        at: vfixed(0.0, h * 0.15, 0.0),
    };
    shot(
        city,
        path,
        50.0,
        hours,
        if city == NEW_YORK { 0.25 } else { 0.0 },
        fog,
        0.3,
    )
}

/// The quad's four views, one per city, each at its own hour.
const QUAD: [Shot; 4] = [
    quad(
        0,
        35.6900,
        139.6935,
        1200.0,
        500.0,
        -2.0,
        hours(4.9, 0.0),
        0.0006,
    ),
    quad(
        1,
        48.85826,
        2.2945,
        900.0,
        380.0,
        0.5,
        hours(13.9, 0.0),
        0.00025,
    ),
    quad(
        NEW_YORK,
        40.7527,
        -73.9800,
        1100.0,
        460.0,
        2.6,
        after_sunset(0.6, 0.0),
        0.0003,
    ),
    quad(
        3,
        25.1972,
        55.2744,
        1300.0,
        600.0,
        4.0,
        hours(22.1, 0.0),
        0.00045,
    ),
];

/// The title's camera: from low on its left up over it.
const LOGO_PATH: Path = Path::Dolly {
    eye: VKey {
        from: Vec3::new(-crate::logo::WIDTH * 0.75, 40.0, 220.0),
        to: Vec3::new(0.0, 560.0, 250.0),
        ease: Ease::Smooth(0.0, 1.0),
    },
    at: VKey {
        from: Vec3::new(-crate::logo::WIDTH * 0.2, 30.0, -20.0),
        to: Vec3::new(0.0, 0.0, -20.0),
        ease: Ease::Smooth(0.0, 1.0),
    },
};

const SCENES: &[Scene] = &[
    Scene {
        bar: 0.0,
        bars: 8.0,
        show: Show::Logo,
        title: "",
        sub: "",
        wipe: false,
    },
    Scene {
        bar: 8.0,
        bars: 4.0,
        show: Show::Flight(0),
        title: "I. DAWN",
        sub: "TOKYO  35.69N 139.70E",
        wipe: true,
    },
    Scene {
        bar: 12.0,
        bars: 8.0,
        show: Show::City(&SHINJUKU),
        title: "TOKYO",
        sub: "SHINJUKU AT SUNRISE",
        wipe: true,
    },
    Scene {
        bar: 20.0,
        bars: 8.0,
        show: Show::City(&RAILS),
        title: "THE RAILWAYS",
        sub: "EVERY MAPPED TRACK, TRAINS ON THEM",
        wipe: true,
    },
    Scene {
        bar: 28.0,
        bars: 4.0,
        show: Show::Flight(1),
        title: "II. DAY",
        sub: "TOKYO TO PARIS  9,700 KM",
        wipe: true,
    },
    Scene {
        bar: 32.0,
        bars: 8.0,
        show: Show::City(&EIFFEL),
        title: "PARIS",
        sub: "TOUR EIFFEL AT MIDDAY",
        wipe: true,
    },
    Scene {
        bar: 40.0,
        bars: 8.0,
        show: Show::City(&ETOILE),
        title: "L'ETOILE",
        sub: "TWELVE AVENUES, ONE ROUNDABOUT",
        wipe: true,
    },
    Scene {
        bar: 48.0,
        bars: 8.0,
        show: Show::City(&WALK),
        title: "FIFTEEN MINUTES",
        sub: "HOW FAR YOU WALK FROM THE TOWER",
        wipe: true,
    },
    Scene {
        bar: 56.0,
        bars: 4.0,
        show: Show::Flight(2),
        title: "III. DUSK",
        sub: "PARIS TO NEW YORK  5,840 KM",
        wipe: true,
    },
    Scene {
        bar: 60.0,
        bars: 8.0,
        show: Show::City(&HENGE),
        title: "MANHATTANHENGE",
        sub: "THE SUN SETS DOWN 42ND STREET",
        wipe: true,
    },
    Scene {
        bar: 68.0,
        bars: 8.0,
        show: Show::City(&NIGHTFALL),
        title: "NEW YORK",
        sub: "MIDTOWN AS THE LIGHTS COME ON",
        wipe: true,
    },
    Scene {
        bar: 76.0,
        bars: 8.0,
        show: Show::City(&HEIGHTS),
        title: "MAPPED HEIGHTS",
        sub: "AND THE SUBWAY BENEATH",
        wipe: true,
    },
    Scene {
        bar: 84.0,
        bars: 4.0,
        show: Show::Flight(3),
        title: "IV. NIGHT",
        sub: "NEW YORK TO DUBAI  11,020 KM",
        wipe: true,
    },
    Scene {
        bar: 88.0,
        bars: 8.0,
        show: Show::City(&BURJ),
        title: "DUBAI",
        sub: "BURJ KHALIFA  828 M",
        wipe: true,
    },
    Scene {
        bar: 96.0,
        bars: 8.0,
        show: Show::Quad,
        title: "FOUR CITIES",
        sub: "ONE DAY  12 JULY 2026",
        wipe: true,
    },
    Scene {
        bar: 104.0,
        bars: 8.0,
        show: Show::Outro,
        title: "",
        sub: "",
        wipe: true,
    },
];

const GREETINGS: &str = "GREETINGS TO EVERY OPENSTREETMAP MAPPER WHO EVER TAGGED A HEIGHT, TO GEOFF BOEING FOR THE ORIENTATION ROSES, \
TO THE NOAA SOLAR CALCULATOR, TO NASA'S BLUE MARBLE AND BLACK MARBLE, TO THE OVERPASS API, AND TO EVERYONE STUCK AT A RED LIGHT \
ON SIXTH AVENUE RIGHT NOW ... TOKYO, PARIS, NEW YORK, DUBAI: GOOD NIGHT  ***  ";

/// Scenes' start times (seconds), for skipping.
pub fn scene_starts() -> Vec<f64> {
    SCENES
        .iter()
        .map(|s| f64::from(s.bar) * audio::BAR_SECONDS)
        .collect()
}

pub fn length() -> f64 {
    audio::SONG_BARS * audio::BAR_SECONDS
}

fn scene_at(bar: f32) -> Option<(usize, &'static Scene)> {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    SCENES.get(i).map(|s| (i, s))
}

/// The music's hits a frame's pictures follow.
struct Common {
    kick: f32,
    lead: f32,
    crash: f32,
}

// ---------------------------------------------------------------- city views

/// What a city view shows.
struct Look {
    city: usize,
    /// In the city's space.
    camera: Camera,
    /// Local hours on 12 July.
    hours: f64,
    data: [f32; 4],
    wet: f32,
    fog: f32,
    clouds: f32,
    /// No ground past the mapped square (a layer over another world).
    bare: bool,
}

struct SunNow {
    az: f64,
    el: f64,
    dir: Vec3,
}

fn sun_now(city: usize, hours: f64) -> SunNow {
    let s = SPECS.get(city).unwrap_or(&SPECS[0]);
    let (az, el) = sun::position(s.origin.0, s.origin.1, utc_of(hours, s.utc));
    SunNow {
        az,
        el,
        dir: sun::direction(az, el),
    }
}

fn city_view(world: &World, look: &Look, k: &Common) -> (ViewDesc, SunNow) {
    let s = SPECS.get(look.city).unwrap_or(&SPECS[0]);
    let sn = sun_now(look.city, look.hours);
    (
        view_with_sun(world, look, k, &sn, s.lamp, s.wall, s.roof),
        sn,
    )
}

fn view_with_sun(
    world: &World,
    look: &Look,
    k: &Common,
    sn: &SunNow,
    lamp: [f32; 3],
    wall: [f32; 3],
    roof: [f32; 3],
) -> ViewDesc {
    let eye = look.camera.eye.as_vec3();
    let at = look.camera.target.as_vec3();
    let el = sn.el as f32;
    let night = smooth(4.0, -7.0, el);
    let focus = Vec3::new(at.x, 0.0, at.z).lerp(Vec3::new(eye.x, 0.0, eye.z), 0.3);
    let radius = (eye.distance(at) * 1.3).clamp(300.0, 2600.0);
    let light = crate::gfx::light_matrix(sn.dir, focus, radius);
    let half = world.city(look.city).map(|c| c.half).unwrap_or(1000.0);
    let exposure = lerp(1.0, 1.25, night);
    // The Eiffel Tower sparkles for five minutes on the hour after dark.
    let sparkle = if look.city == 1 && night > 0.5 && look.hours.fract() < 5.0 / 60.0 {
        1.0
    } else {
        0.0
    };
    let [d0, d1, d2, _] = look.data;
    let u = LookU {
        light_vp: light.to_cols_array_2d(),
        // Below the horizon the Sun casts nothing: no shadow pass.
        sun: [
            sn.dir.x,
            sn.dir.y,
            sn.dir.z,
            if sn.dir.y > -0.05 { 1.0 } else { 0.0 },
        ],
        sky: [night, look.fog, look.wet, exposure],
        data: [d0, d1, d2, look.clouds],
        city: [half, k.kick, 0.0, 0.0],
        fx: [0.0, 0.0, look.city as f32, k.lead],
        wall: [
            wall[0],
            wall[1],
            wall[2],
            if look.city == 1 { 3.0 } else { 3.4 },
        ],
        roof: [roof[0], roof[1], roof[2], 0.0],
        lamp: [lamp[0], lamp[1], lamp[2], sparkle],
        misc: [
            smooth(1.0, -4.0, el),
            if look.bare { 1.0 } else { 0.0 },
            0.0,
            0.0,
        ],
        ..LookU::default()
    };
    ViewDesc {
        camera: look.camera,
        rect: [0.0, 0.0, 1.0, 1.0],
        kind: Kind::City(look.city),
        u,
    }
}

/// A landmark's ground position in a city's frame.
fn spot(city: usize, lat: f64, lon: f64) -> Vec3 {
    let p = SPECS
        .get(city)
        .map(|s| s.local(lat, lon))
        .unwrap_or(Vec2::ZERO);
    Vec3::new(p.x, 0.0, p.y)
}

/// The point on a street near `near` whose direction is closest to
/// `bearing` (degrees from north), and that direction.
fn street_point(city: &City, near: Vec3, bearing: f32) -> (Vec3, Vec3) {
    let want = Vec3::new(bearing.to_radians().sin(), 0.0, -bearing.to_radians().cos());
    let mut best = (f32::MAX, near, want);
    for e in &city.drive.edges {
        if e.class < 1 {
            continue;
        }
        for w in e.pts.windows(2) {
            let [a, b] = w else { continue };
            let d = (*b - *a).normalize_or_zero();
            let along = (near - *a).dot(d).clamp(0.0, a.distance(*b));
            let p = *a + d * along;
            let dist = p.distance(near);
            if dist > 120.0 {
                continue;
            }
            let score = dist + (1.0 - d.dot(want).abs()) * 2000.0;
            if score < best.0 {
                best = (score, p, if d.dot(want) >= 0.0 { d } else { -d });
            }
        }
    }
    (best.1, best.2)
}

// ---------------------------------------------------------------- the globe

fn gdir(lat: f32, lon: f32) -> Vec3 {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    Vec3::new(la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos())
}

fn slerp(a: Vec3, b: Vec3, s: f32) -> Vec3 {
    let d = a.dot(b).clamp(-1.0, 1.0);
    let th = d.acos();
    if th < 1e-4 {
        return a;
    }
    (a * ((1.0 - s) * th).sin() + b * (s * th).sin()) / th.sin()
}

/// The Sun over the globe at `utc`: towards the subsolar point.
fn globe_sun(utc: Utc) -> [f32; 4] {
    let (slat, slon) = sun::subsolar(utc);
    let d = gdir(slat as f32, slon as f32);
    [d.x, d.y, d.z, 1.0]
}

/// A globe view: the camera flies from above `from` to dive into `to`
/// (both (lat, lon)), the route drawn as it goes; `utc` sets the Sun.
fn flight_view(
    from: (f32, f32),
    to: (f32, f32),
    s: f32,
    dive: f32,
    utc: Utc,
    k: &Common,
    markers: f32,
) -> ViewDesc {
    let a = gdir(from.0, from.1);
    let b = gdir(to.0, to.1);
    let e = smooth(0.0, 1.0, s);
    let here = slerp(a, b, e).normalize();
    let alt =
        lerp(1.8, 0.9, e) + 0.8 * (std::f32::consts::PI * e).sin() * a.dot(b).acos().min(1.5) / 1.5;
    let alt = lerp(alt, 0.012, dive);
    let eye = here * (1.0 + alt);
    let ahead = slerp(a, b, (e + 0.2).min(1.0)).normalize();
    let look = here.lerp(ahead, 0.5 * (1.0 - dive)) * lerp(0.4, 1.0, dive);
    let north = Vec3::Y - eye.normalize() * eye.normalize().dot(Vec3::Y);
    let up = if dive > 0.5 {
        north.normalize_or(Vec3::Z)
    } else {
        Vec3::Y
    };
    let target = if dive > 0.0 {
        look.lerp(here, dive)
    } else {
        look
    };
    ViewDesc {
        camera: Camera::look(
            Space::Globe,
            eye.as_dvec3(),
            target.as_dvec3(),
            up.as_dvec3(),
            40.0,
            0.001,
            None,
        ),
        rect: [0.0, 0.0, 1.0, 1.0],
        kind: Kind::Globe,
        u: LookU {
            sun: globe_sun(utc),
            arc: [
                from.0.to_radians(),
                from.1.to_radians(),
                to.0.to_radians(),
                to.1.to_radians(),
            ],
            globe: [smooth(0.05, 0.85, s), 0.0, 0.0, markers],
            city: [1.0, k.kick, 0.0, 0.0],
            ..LookU::default()
        },
    }
}

fn origin(i: usize) -> (f32, f32) {
    SPECS
        .get(i)
        .map(|s| (s.origin.0 as f32, s.origin.1 as f32))
        .unwrap_or((0.0, 0.0))
}

// ---------------------------------------------------------------- text

/// Stack-allocated text buffer for zero-allocation per-frame HUD formatting.
struct Line {
    buf: [u8; 128],
    len: usize,
}

impl Line {
    fn new() -> Self {
        Self {
            buf: [0; 128],
            len: 0,
        }
    }

    fn fmt(&mut self, args: std::fmt::Arguments<'_>) -> &str {
        self.len = 0;
        let _ = self.write_fmt(args);
        self.buf
            .get(..self.len)
            .and_then(|b| std::str::from_utf8(b).ok())
            .unwrap_or("")
    }
}

impl std::fmt::Write for Line {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let bytes = s.as_bytes();
        let n = bytes.len().min(self.buf.len().saturating_sub(self.len));
        if let (Some(dst), Some(src)) = (self.buf.get_mut(self.len..self.len + n), bytes.get(..n)) {
            dst.copy_from_slice(src);
            self.len += n;
        }
        Ok(())
    }
}

struct Hhmm(f64);

impl std::fmt::Display for Hhmm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let m = (self.0.rem_euclid(24.0) * 60.0).round() as u32 % 1440;
        write!(f, "{:02}:{:02}", m / 60, m % 60)
    }
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

const ZONES: [&str; 4] = ["JST", "CEST", "EDT", "GST"];

/// The scene's title and the city's facts, all of them read from the data.
#[allow(clippy::too_many_arguments)]
fn city_text(
    hud: &mut Hud,
    world: &World,
    scene: &Scene,
    start: f32,
    alpha: f32,
    city: usize,
    hours: f64,
    sn: &SunNow,
) {
    let u = hud.unit;
    let x = 60.0 * u;
    let base = hud.h - 150.0 * u;
    hud.text_at(
        scene.title,
        x,
        base,
        7.0,
        [1.5, 1.55, 1.6, alpha],
        start + 0.15,
        1.4,
    );
    hud.text_at(
        scene.sub,
        x,
        base + 70.0 * u,
        2.4,
        [0.9, 1.1, 1.25, alpha * 0.9],
        start + 0.5,
        0.8,
    );
    let Some(c) = world.city(city) else { return };
    let spec = c.spec();
    let zone = ZONES.get(city).copied().unwrap_or("");
    let mut line = Line::new();
    hud.text_at(
        line.fmt(format_args!("{}  {}  {}", spec.name, Hhmm(hours), zone)),
        x,
        50.0 * u,
        3.0,
        [1.4, 1.0, 0.45, alpha],
        start + 0.3,
        1.0,
    );
    hud.text_at(
        line.fmt(format_args!(
            "12 JULY 2026   SUN AZ {:05.1}  EL {:+05.1}",
            sn.az, sn.el
        )),
        x,
        84.0 * u,
        2.0,
        [0.8, 0.9, 1.0, alpha * 0.85],
        start + 0.5,
        0.5,
    );
    let Some(labels) = world.labels(city) else {
        return;
    };
    let mut y = 50.0 * u;
    for (i, l) in labels.stats.iter().enumerate() {
        hud.right(
            l,
            y,
            2.0,
            [0.75, 0.85, 0.95, alpha * 0.85],
            start + 0.6 + i as f32 * 0.15,
        );
        y += 22.0 * u;
    }
}

fn legend(hud: &mut Hud, mode: f32, amount: f32, iso_max: f32) {
    if amount <= 0.02 {
        return;
    }
    let u = hud.unit;
    let x = 60.0 * u;
    let y = hud.h * 0.42;
    let a = amount;
    if mode == 1.0 {
        hud.text_at(
            "HEIGHT AS MAPPED",
            x,
            y,
            2.2,
            [1.0, 1.0, 1.0, a],
            -10.0,
            0.6,
        );
        for (i, &(m, label)) in [
            (0.0f32, "0 M"),
            (25.0, "25 M"),
            (60.0, "60 M"),
            (120.0, "120 M"),
            (250.0, "250 M"),
            (480.0, "480 M"),
        ]
        .iter()
        .enumerate()
        {
            let k = ((1.0 + m / 8.0).log2() / (1.0 + 480.0f32 / 8.0).log2()).clamp(0.0, 1.0);
            let c = turbo(k);
            let yy = y + (34.0 + i as f32 * 26.0) * u;
            hud.text_at(
                "@@",
                x,
                yy,
                2.4,
                [c[0] * 1.5, c[1] * 1.5, c[2] * 1.5, a],
                -10.0,
                0.8,
            );
            hud.text_at(
                label,
                x + 40.0 * u,
                yy,
                2.0,
                [0.9, 0.9, 0.9, a],
                -10.0,
                0.5,
            );
        }
        hud.text_at(
            "@@",
            x,
            y + 200.0 * u,
            2.4,
            [0.25, 0.25, 0.25, a],
            -10.0,
            0.4,
        );
        hud.text_at(
            "NOT MAPPED",
            x + 40.0 * u,
            y + 200.0 * u,
            2.0,
            [0.9, 0.9, 0.9, a],
            -10.0,
            0.5,
        );
    } else if mode == 2.0 {
        hud.text_at(
            "WALKING AT 5 KM/H",
            x,
            y,
            2.2,
            [1.0, 1.0, 1.0, a],
            -10.0,
            0.6,
        );
        let bands = [
            ("0-5 MIN", [0.1, 1.0, 1.6]),
            ("5-10 MIN", [0.4, 1.6, 0.3]),
            ("10-15 MIN", [1.8, 0.9, 0.1]),
            ("15+ MIN", [1.6, 0.15, 0.9]),
        ];
        for (i, (l, c)) in bands.iter().enumerate() {
            let yy = y + (34.0 + i as f32 * 26.0) * u;
            hud.text_at("@@", x, yy, 2.4, [c[0], c[1], c[2], a], -10.0, 0.8);
            hud.text_at(l, x + 40.0 * u, yy, 2.0, [0.9, 0.9, 0.9, a], -10.0, 0.5);
        }
        let _ = iso_max;
    } else if mode == 3.0 {
        hud.text_at("X-RAY: TUNNELS", x, y, 2.2, [1.0, 1.0, 1.0, a], -10.0, 0.6);
        hud.text_at("@@", x, y + 34.0 * u, 2.4, [1.6, 0.5, 0.2, a], -10.0, 0.8);
        hud.text_at(
            "RAIL AND SUBWAY",
            x + 40.0 * u,
            y + 34.0 * u,
            2.0,
            [0.9, 0.9, 0.9, a],
            -10.0,
            0.5,
        );
        hud.text_at("@@", x, y + 60.0 * u, 2.4, [0.15, 0.5, 1.4, a], -10.0, 0.8);
        hud.text_at(
            "ROAD TUNNELS",
            x + 40.0 * u,
            y + 60.0 * u,
            2.0,
            [0.9, 0.9, 0.9, a],
            -10.0,
            0.5,
        );
    }
}

/// Turbo (as the shader has it) for the legend.
#[allow(clippy::excessive_precision)]
fn turbo(x: f32) -> [f32; 3] {
    let t = x.clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    let (t4, t5) = (t3 * t, t3 * t2);
    [
        0.13572138 + 4.6153926 * t - 42.66032258 * t2 + 132.13108234 * t3 - 152.94239396 * t4
            + 59.28637943 * t5,
        0.09140261 + 2.19418839 * t + 4.84296658 * t2 - 14.18503333 * t3
            + 4.27729857 * t4
            + 2.82956604 * t5,
        0.1066733 + 12.64194608 * t - 60.58204836 * t2 + 110.36276771 * t3 - 89.90310912 * t4
            + 27.34824973 * t5,
    ]
}

fn rose(city: &City, x: f32, y: f32, r: f32, alpha: f32, grow: f32, colour: [f32; 3]) -> Rose {
    let mut bins = [[0.0f32; 4]; 9];
    for i in 0..ROSE_BINS {
        if let Some(slot) = bins.get_mut(i / 4).and_then(|b| b.get_mut(i % 4)) {
            *slot = city.rose.get(i).copied().unwrap_or(0.0);
        }
    }
    Rose {
        at: [x, y, r, alpha],
        colour: [colour[0], colour[1], colour[2], grow],
        bins,
    }
}

const ROSE_COLOURS: [[f32; 3]; 4] = [
    [1.6, 0.4, 0.6],
    [0.4, 0.9, 1.6],
    [1.7, 1.0, 0.25],
    [0.6, 1.6, 0.6],
];

/// Where the sun's flare goes in a `aspect` frame: (u, v, strength), or
/// none off screen.
fn flare(v: &ViewDesc, aspect: f32) -> Option<[f32; 3]> {
    let sun = Vec3::new(v.u.sun[0], v.u.sun[1], v.u.sun[2]);
    if sun.y < -0.02 {
        return None;
    }
    let eye = v.camera.eye.as_vec3();
    let clip = v.camera.view_proj(f64::from(aspect)) * (eye + sun * 1000.0).extend(1.0);
    if clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    let fade = 1.0 - smooth(0.9, 1.4, ndc.x.abs().max(ndc.y.abs()));
    (fade > 0.0).then_some([
        ndc.x * 0.5 + 0.5,
        0.5 - ndc.y * 0.5,
        fade * smooth(-0.02, 0.04, sun.y),
    ])
}

// ---------------------------------------------------------------- the frame

/// Where in its scene a frame is.
struct Ctx {
    /// Seconds since the scene began.
    local: f32,
    /// Progress through the scene, 0..1.
    u: f32,
}

/// Everything to draw at `clock` into a `size` frame.
pub fn frame(world: &World, clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let tf = t as f32;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let Some((index, scene)) = scene_at(clock.bar as f32) else {
        return FrameDesc::new(
            clock,
            Vec::new(),
            Vec::new(),
            PostU::default(),
            OverlayU::default(),
        );
    };
    let bs = audio::BAR_SECONDS as f32;
    let start = scene.bar * bs;
    let dur = scene.bars * bs;
    let local = tf - start;
    let c = Ctx {
        local,
        u: (local / dur).clamp(0.0, 1.0),
    };
    let pulse = audio::pulse(t);
    let k = Common {
        kick: pulse.kick,
        lead: pulse.lead,
        crash: pulse.crash,
    };
    let aspect = w / h;
    let mut views = Vec::with_capacity(4);
    let mut glyphs = Vec::with_capacity(512);
    let mut line = Line::new();
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit: h / 1080.0,
        t: tf,
        w,
        h,
    };
    let mut post = PostU {
        a: [1.0, 0.0, 0.05 + pulse.kick * 0.25, 0.0],
        b: [tf, 0.3, 0.8, 0.0],
        c: [1.0 / w, 1.0 / h, pulse.snare * 0.08, 0.0],
        d: [0.0; 4],
    };
    post.a[1] += pulse.crash * 0.08;
    let mut overlay = OverlayU::default();
    let text_alpha = ((local - 0.2) / 0.3).clamp(0.0, 1.0) * ((dur - local) / 0.4).clamp(0.0, 1.0);
    let mut flare_ok = false;
    match &scene.show {
        Show::Logo => logo_scene(&mut views, &mut hud, &c, &k, world),
        Show::Flight(to) => {
            let to = *to;
            let from = if to == 0 {
                (20.0, 100.0)
            } else {
                origin(to - 1)
            };
            let dest = SPECS.get(to).unwrap_or(&SPECS[0]);
            let hours = match to {
                0 => 4.2,
                1 => 13.6,
                2 => world.ny_sunset - 0.36,
                _ => 22.0,
            };
            let dive = smooth(0.72, 1.0, c.u);
            views.push(flight_view(
                from,
                origin(to),
                smooth(0.0, 0.8, c.u),
                dive,
                utc_of(hours, dest.utc),
                &k,
                1.0,
            ));
            hud.text_at(
                scene.title,
                60.0 * hud.unit,
                hud.h - 150.0 * hud.unit,
                7.0,
                [1.5, 1.55, 1.6, text_alpha],
                start + 0.15,
                1.4,
            );
            hud.text_at(
                scene.sub,
                60.0 * hud.unit,
                hud.h - 80.0 * hud.unit,
                2.4,
                [0.9, 1.1, 1.25, text_alpha * 0.9],
                start + 0.5,
                0.8,
            );
            hud.text_at(
                line.fmt(format_args!(
                    "{} {} {}",
                    dest.name,
                    Hhmm(hours),
                    ZONES.get(to).copied().unwrap_or("")
                )),
                60.0 * hud.unit,
                50.0 * hud.unit,
                3.0,
                [1.4, 1.0, 0.45, text_alpha],
                start + 0.3,
                1.0,
            );
            post.a[2] += dive * 0.4;
        }
        Show::Quad => {
            let rects = [
                [0.0, 0.0, 0.5, 0.5],
                [0.5, 0.0, 0.5, 0.5],
                [0.0, 0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5, 0.5],
            ];
            let roses_on = smooth(0.5, 0.6, c.u);
            for (i, (s, r)) in QUAD.iter().zip(rects).enumerate() {
                let Some(l) = look(world, s, c.u, local, k.crash) else {
                    continue;
                };
                let (mut v, sn) = city_view(world, &l, &k);
                v.rect = r;
                // Under the roses the cities dim.
                v.u.sky[3] *= 1.0 - 0.6 * roses_on;
                views.push(v);
                let u = hud.unit;
                let (x, y) = (r[0] * w + 30.0 * u, r[1] * h + 30.0 * u);
                if let Some(cty) = world.city(i) {
                    let spec = cty.spec();
                    hud.text_at(
                        spec.name,
                        x,
                        y,
                        4.0,
                        [1.5, 1.5, 1.55, text_alpha],
                        start + 0.2 + i as f32 * 0.3,
                        1.2,
                    );
                    hud.text_at(
                        line.fmt(format_args!(
                            "{} {}  SUN {:+.0}",
                            Hhmm(l.hours),
                            ZONES.get(i).copied().unwrap_or(""),
                            sn.el
                        )),
                        x,
                        y + 40.0 * u,
                        2.0,
                        [1.3, 1.0, 0.5, text_alpha],
                        start + 0.4 + i as f32 * 0.3,
                        0.6,
                    );
                    let rr = r[3] * h * 0.36;
                    let (cx, cy) = ((r[0] + r[2] * 0.5) * w, (r[1] + r[3] * 0.55) * h);
                    if let Some(slot) = overlay.roses.get_mut(i) {
                        *slot = rose(
                            cty,
                            cx,
                            cy,
                            rr,
                            roses_on,
                            smooth(0.5, 0.75, c.u),
                            ROSE_COLOURS.get(i).copied().unwrap_or([1.0; 3]),
                        );
                    }
                    if let Some(labels) = world.labels(i) {
                        hud.text_at(
                            &labels.quad_order,
                            x,
                            r[1] * h + r[3] * h - 50.0 * u,
                            3.0,
                            [1.5, 1.5, 1.5, roses_on * text_alpha],
                            start + dur * 0.5 + i as f32 * 0.2,
                            1.0,
                        );
                    }
                }
            }
            overlay.res[2] = 4.0;
            hud.centred(
                "STREET ORIENTATION: WHICH WAY THE STREETS RUN, AND HOW ORDERED (1 = A PERFECT GRID)",
                h * 0.5 - 8.0 * hud.unit,
                1.7,
                [1.0, 1.0, 1.0, roses_on * text_alpha],
                start + dur * 0.5,
                0.6,
            );
        }
        Show::Outro => {
            views.push(outro_view(&c, &k));
            outro_text(&mut hud, &c, start);
            hud.scroller(
                GREETINGS,
                hud.h * 0.88,
                4.0,
                start + 3.0,
                280.0,
                hud::rainbow,
            );
        }
        Show::City(shot) => {
            if let Some(look) = look(world, shot, c.u, local, k.crash) {
                let (v, sn) = city_view(world, &look, &k);
                flare_ok = shot.flare;
                city_text(
                    &mut hud, world, scene, start, text_alpha, look.city, look.hours, &sn,
                );
                let iso_max = world.city(look.city).map(|c| c.iso_max).unwrap_or(0.0);
                legend(&mut hud, look.data[0], look.data[1] * text_alpha, iso_max);
                match shot.extra {
                    Extra::None => {}
                    Extra::Minutes => {
                        hud.text_at(
                            line.fmt(format_args!("{:04.1} MIN FROM THE TOWER", look.data[2])),
                            60.0 * hud.unit,
                            hud.h * 0.42 - 40.0 * hud.unit,
                            3.0,
                            [1.5, 1.5, 1.5, text_alpha],
                            start + 1.0,
                            1.0,
                        );
                    }
                    Extra::ParisRose => {
                        let ra = smooth(0.06, 0.14, c.u) * (1.0 - smooth(0.42, 0.5, c.u));
                        if let Some(cty) = world.city(1) {
                            overlay.roses[0] = rose(
                                cty,
                                w * 0.75,
                                h * 0.5,
                                h * 0.27,
                                ra,
                                smooth(0.08, 0.3, c.u),
                                [0.4, 0.9, 1.6],
                            );
                            overlay.res[2] = 1.0;
                            hud.text_at(
                                "STREET ORIENTATION",
                                w * 0.75 - hud.width("STREET ORIENTATION", 2.4) * 0.5,
                                h * 0.18,
                                2.4,
                                [1.2, 1.3, 1.4, ra],
                                start + 1.0,
                                0.8,
                            );
                            if let Some(labels) = world.labels(1) {
                                hud.text_at(
                                    &labels.order,
                                    w * 0.75 - hud.width(&labels.order, 2.4) * 0.5,
                                    h * 0.8,
                                    2.4,
                                    [1.2, 1.3, 1.4, ra],
                                    start + 1.5,
                                    0.8,
                                );
                            }
                        }
                    }
                    Extra::RailRose => {
                        if let Some(cty) = world.city(0) {
                            let ra = smooth(0.62, 0.7, c.u) * text_alpha;
                            overlay.roses[0] = rose(
                                cty,
                                w * 0.82,
                                h * 0.5,
                                h * 0.17,
                                ra,
                                smooth(0.62, 0.8, c.u),
                                [1.6, 0.4, 0.6],
                            );
                            overlay.res[2] = 1.0;
                            if let Some(labels) = world.labels(0) {
                                hud.text_at(
                                    &labels.rail_order,
                                    w * 0.82 - hud.width(&labels.rail_order, 2.0) * 0.5,
                                    h * 0.71,
                                    2.0,
                                    [1.2, 1.3, 1.4, ra],
                                    start + dur * 0.62,
                                    0.8,
                                );
                            }
                        }
                    }
                }
                views.push(v);
            }
        }
    }
    if index > 0 && index + 1 < SCENES.len() {
        hud.spectrum(levels, text_alpha.max(0.4), 60.0, hud::heat);
    }
    if scene.wipe && local < 1.1 {
        post.d[0] = smooth(0.0, 1.1, local).max(0.001);
    }
    if flare_ok && let Some(f) = views.first().and_then(|v| flare(v, aspect)) {
        post.d[1] = f[0];
        post.d[2] = f[1];
        post.d[3] = f[2];
    }
    let bass = levels.iter().take(3).sum::<f32>() / 3.0;
    post.b[2] += bass * 0.25;
    let total = length() as f32;
    post.a[0] = (tf / 2.0).min(1.0) * ((total - tf) / 4.0).clamp(0.0, 1.0);
    if pulse.breath {
        post.a[0] *= 0.3;
        post.c[2] = post.c[2].max(0.5);
    }
    FrameDesc::new(clock, views, glyphs, post, overlay)
}

/// The title: METROPOLIS as a city of chrome towers rising at dawn.
fn logo_scene(views: &mut Vec<ViewDesc>, hud: &mut Hud, c: &Ctx, k: &Common, world: &World) {
    let l = c.local;
    let u = c.u;
    // A sun of its own, rising behind the title.
    let el = f64::from(lerp(-3.0, 9.0, smooth(0.0, 1.0, u)));
    let az = 20.0;
    let sn = SunNow {
        az,
        el,
        dir: sun::direction(az, el),
    };
    let Some((eye, at)) = place(world, LOGO, LOGO_PATH, u, l, 5.0) else {
        return;
    };
    let look = Look {
        city: LOGO,
        camera: city_camera(LOGO, eye, at, 45.0, k.crash),
        hours: 5.0,
        data: [0.0; 4],
        wet: 1.0,
        fog: 0.0004,
        clouds: 0.5,
        bare: false,
    };
    let mut v = view_with_sun(world, &look, k, &sn, [1.0, 0.75, 0.5], [0.5; 3], [0.4; 3]);
    v.u.fx[0] = smooth(0.4, 7.5, l);
    v.u.city[0] = 2000.0;
    v.u.sky[0] = 0.0;
    v.u.sky[3] = 0.9;
    views.push(v);
    let a = ((l - 9.0) / 0.6).clamp(0.0, 1.0) * ((dur_logo() - l) / 0.6).clamp(0.0, 1.0);
    let y = hud.h * 0.74;
    hud.centred(
        "FOUR CITIES FROM OPENSTREETMAP, ALIVE FOR A DAY",
        y,
        2.8,
        [1.3, 1.2, 1.0, a],
        hud.t - l + 9.0,
        1.0,
    );
    hud.centred(
        "TOKYO  PARIS  NEW YORK  DUBAI     12 JULY 2026",
        y + 44.0 * hud.unit,
        2.2,
        [0.9, 1.0, 1.2, a],
        hud.t - l + 10.2,
        0.8,
    );
}

fn dur_logo() -> f32 {
    SCENES.first().map(|s| s.bars).unwrap_or(8.0) * audio::BAR_SECONDS as f32
}

/// The globe turning beside the credits, the day going by on it.
fn outro_view(c: &Ctx, k: &Common) -> ViewDesc {
    let a = c.local * 0.05;
    let utc = Utc {
        year: 2026,
        month: 7,
        day: 12,
        hour: 18.0 + f64::from(c.local) * 0.05,
    };
    let eye = Vec3::new(a.sin(), 0.35, a.cos()).normalize() * lerp(2.4, 3.4, c.u);
    // The globe sits to the left of the credits.
    let side = Vec3::new(a.cos(), 0.0, -a.sin()) * 0.9;
    ViewDesc {
        camera: Camera::look(
            Space::Globe,
            eye.as_dvec3(),
            side.as_dvec3(),
            DVec3::Y,
            40.0,
            0.001,
            None,
        ),
        rect: [0.0, 0.0, 1.0, 1.0],
        kind: Kind::Globe,
        u: LookU {
            sun: globe_sun(utc),
            globe: [0.0, 0.0, 0.0, 1.0],
            city: [1.0, k.kick, 0.0, 0.0],
            ..LookU::default()
        },
    }
}

fn outro_text(hud: &mut Hud, c: &Ctx, start: f32) {
    let a = ((c.local - 0.8) / 0.6).clamp(0.0, 1.0);
    let lines: [(&str, f32, [f32; 4]); 6] = [
        ("METROPOLIS", 9.0, [1.6, 1.6, 1.7, a]),
        (
            "CODE  SHADERS  SIMULATION  SCORE  IN RUST",
            2.4,
            [1.1, 1.2, 1.3, a],
        ),
        ("WGPU / WINIT / GAMETA AUDIO", 2.4, [1.1, 1.2, 1.3, a]),
        (
            "MAP DATA (C) OPENSTREETMAP CONTRIBUTORS, ODBL",
            1.9,
            [0.9, 1.0, 1.1, a],
        ),
        (
            "EARTH: NASA BLUE MARBLE, DMSP CITY LIGHTS",
            1.7,
            [0.8, 0.9, 1.0, a],
        ),
        (
            "EVERY BUILDING AS TALL AS SOMEONE MAPPED IT",
            2.4,
            [1.4, 1.0, 0.5, a],
        ),
    ];
    let mut y = hud.h * 0.2;
    for (i, (l, size, col)) in lines.iter().enumerate() {
        let x = hud.w * 0.66 - hud.width(l, *size) * 0.5;
        hud.text_at(
            l,
            x,
            y,
            *size,
            *col,
            start + 0.8 + i as f32 * 0.7,
            if i == 0 { 1.6 } else { 1.0 },
        );
        y += (size * 7.0 + 26.0) * hud.unit;
    }
}

// ---------------------------------------------------------------- explore

const MODES: [&str; 4] = ["", "HEIGHTS", "WALKING TIME", "X-RAY"];

/// The free mode after the demo: the viewer flies over any city at any hour.
pub struct Explore {
    city: usize,
    yaw: f32,
    pitch: f32,
    dist: f32,
    centre: Vec3,
    hours: f64,
    mode: usize,
    spin: bool,
    last_t: f32,
    changed: f32,
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        Explore {
            city: NEW_YORK,
            yaw: 0.6,
            pitch: 0.45,
            dist: 1600.0,
            centre: spot(NEW_YORK, 40.7527, -73.9800),
            hours: 20.6,
            mode: 0,
            spin: true,
            last_t: t,
            changed: t,
        }
    }

    /// 1-4 city, t/T hour, v data view, w/a/s/d pan, space spin.
    fn key(&mut self, key: &str, t: f32) {
        let back = key.chars().all(|c| c.is_uppercase());
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let fwd = Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        let step = self.dist * 0.15;
        match key.to_lowercase().as_str() {
            k @ ("1" | "2" | "3" | "4") => {
                let i = k.parse::<usize>().unwrap_or(1) - 1;
                self.city = i;
                self.centre = match i {
                    0 => spot(0, 35.6900, 139.6960),
                    1 => spot(1, 48.8600, 2.2950),
                    2 => spot(2, 40.7527, -73.9800),
                    _ => spot(3, 25.1972, 55.2744),
                };
                self.changed = t;
            }
            "t" => self.hours = (self.hours + if back { -1.0 } else { 1.0 }).rem_euclid(24.0),
            "v" => self.mode = (self.mode + 1) % MODES.len(),
            "w" => self.centre += fwd * step,
            "s" => self.centre -= fwd * step,
            "a" => self.centre -= right * step,
            "d" => self.centre += right * step,
            " " => self.spin = !self.spin,
            _ => {}
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 3.0 / h.max(1.0);
        self.yaw -= dx * k;
        self.pitch = (self.pitch + dy * k).clamp(0.02, 1.5);
        self.spin = false;
    }

    fn wheel(&mut self, steps: f32) {
        self.dist = (self.dist * 0.88f32.powf(steps)).clamp(40.0, 6000.0);
    }
}

pub fn explore(
    e: &mut Explore,
    world: &World,
    clock: Clock,
    song: Clock,
    size: [u32; 2],
    levels: &Levels,
) -> FrameDesc {
    let tf = clock.t as f32;
    if e.spin {
        e.yaw += (tf - e.last_t).clamp(0.0, 0.1) * 0.05;
    }
    e.last_t = tf;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let pulse = audio::pulse(song.t);
    let k = Common {
        kick: pulse.kick,
        lead: pulse.lead,
        crash: 0.0,
    };
    let dir = Vec3::new(
        e.pitch.cos() * e.yaw.sin(),
        e.pitch.sin(),
        e.pitch.cos() * e.yaw.cos(),
    );
    let look = Look {
        city: e.city,
        camera: city_camera(e.city, e.centre + dir * e.dist, e.centre, 50.0, 0.0),
        hours: e.hours,
        data: [e.mode as f32, if e.mode > 0 { 1.0 } else { 0.0 }, 20.0, 0.0],
        wet: if e.city == NEW_YORK { 0.25 } else { 0.0 },
        fog: 0.0003,
        clouds: 0.3,
        bare: false,
    };
    let (v, sn) = city_view(world, &look, &k);
    let mut glyphs = Vec::new();
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit: h / 1080.0,
        t: tf,
        w,
        h,
    };
    let un = hud.unit;
    let spec = SPECS.get(e.city).unwrap_or(&SPECS[0]);
    hud.text_at(
        spec.name,
        60.0 * un,
        h - 150.0 * un,
        7.0,
        [1.5, 1.55, 1.6, 1.0],
        e.changed,
        1.4,
    );
    let mut line = Line::new();
    let sub = line.fmt(format_args!(
        "{}  {} {}   SUN EL {:+.1}  {}",
        spec.district,
        Hhmm(e.hours),
        ZONES.get(e.city).copied().unwrap_or(""),
        sn.el,
        MODES.get(e.mode).copied().unwrap_or("")
    ));
    hud.text_at(
        sub,
        60.0 * un,
        h - 80.0 * un,
        2.4,
        [0.9, 1.1, 1.25, 0.9],
        e.changed,
        0.8,
    );
    hud.text_at(
        "EXPLORE   1-4 CITY   DRAG TURN   WHEEL ZOOM   WASD MOVE   T/SHIFT-T HOUR   V DATA VIEW   SPACE SPIN   R REPLAY   ESC QUIT",
        60.0 * un,
        50.0 * un,
        1.6,
        [0.8, 0.9, 1.0, 0.85],
        0.0,
        0.5,
    );
    legend(
        &mut hud,
        e.mode as f32,
        if e.mode > 0 { 1.0 } else { 0.0 },
        0.0,
    );
    hud.spectrum(levels, 0.8, 60.0, hud::heat);
    let post = PostU {
        a: [1.0, 0.0, 0.05 + k.kick * 0.2, 0.0],
        b: [tf, 0.3, 0.8, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [0.0; 4],
    };
    FrameDesc::new(clock, vec![v], glyphs, post, OverlayU::default())
}

// ---------------------------------------------------------------- layer

/// Midtown Manhattan at dusk seen from `camera` (in any space), the world
/// alone: no text, no fades, the ground ending with the map (another
/// layer's world goes on round it), real depth for everything but the sky.
pub fn layer(world: &World, camera: &Camera, clock: Clock, size: [u32; 2]) -> FrameDesc {
    let c = camera.to_space(space(NEW_YORK));
    // The gaze's point on the ground (a kilometre on, looking up): the
    // shadow map's focus. The near plane is the city's own, for its depth.
    let gaze = (c.target - c.eye).normalize_or(DVec3::NEG_Z);
    let target = if gaze.y < -0.05 {
        c.eye + gaze * (c.eye.y.max(1.0) / -gaze.y)
    } else {
        c.eye + gaze * 1000.0
    };
    let height = c.eye.y as f32;
    let camera = Camera {
        target,
        near: near(height),
        far: None,
        ..c
    };
    let tf = clock.t as f32;
    let pulse = audio::pulse(clock.t);
    let k = Common {
        kick: pulse.kick,
        lead: pulse.lead,
        crash: 0.0,
    };
    let look = Look {
        city: NEW_YORK,
        camera,
        // Late afternoon: a low, warm Sun for the buildings (the other
        // layers show 15:00, 20:00 UT).
        hours: 16.5,
        data: [0.0; 4],
        wet: 0.25,
        // The ground haze thins as the eye rises above it.
        fog: 0.00004 * 1500.0 / height.max(1500.0),
        clouds: 0.0,
        bare: true,
    };
    let (v, _) = city_view(world, &look, &k);
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let post = PostU {
        a: [1.0, 0.0, 0.05, 0.0],
        b: [tf, 0.3, 0.8, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, 0.0],
        d: [0.0; 4],
    };
    FrameDesc::new(clock, vec![v], Vec::new(), post, OverlayU::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_fill_the_song_in_order() {
        let mut end = 0.0;
        for s in SCENES {
            assert_eq!(s.bar, end, "scene {} starts where the last ended", s.title);
            end = s.bar + s.bars;
        }
        assert_eq!(f64::from(end), audio::SONG_BARS);
    }

    #[test]
    fn clock_reads_hours() {
        assert_eq!(Hhmm(20.5).to_string(), "20:30");
        assert_eq!(Hhmm(-0.25).to_string(), "23:45");
        assert_eq!(thousands(16137), "16,137");
    }
}
