//! The shared projection on the CPU: the same maths as `engine::geo`
//! (shaders/geo/geo.wgsl), for picking, labels, hit tests and the camera.
//! Change both together.
//!
//! A [`ProjView`] is the view of the Earth an app shows: two [`Side`]s and
//! the morph between them. Each side is one projection with its aspect
//! (where it is centred), zoom and pan; the globe is orbited, the maps are
//! panned. [`ProjView::set_projection`] starts a morph to another projection
//! centred on what is in the middle of the screen now, and
//! [`ProjView::step`] runs it.

use crate::world::{Camera, Space};
use glam::{DMat3, DMat4, DVec2, DVec3, DVec4};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// The Earth's radius, metres (the shaders' `EARTH_M`).
pub const EARTH_M: f64 = 6_371_000.0;
/// The flat maps' camera distance (world units).
pub const MAP_DIST: f64 = 4.6;
/// The camera's vertical field of view, degrees.
pub const FOV: f64 = 35.0;
/// The globe's camera altitude at zoom 0 (Earth radii).
const GLOBE_TOP: f64 = 2.6;
const MERC_LIMIT: f64 = 1.42;
const DEG: f64 = PI / 180.0;

/// A projection (ids as `P_*` in geo.wgsl).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Projection {
    /// The globe, in perspective.
    Globe,
    Equirect,
    /// Web Mercator, clamped at 81.4 degrees.
    Mercator,
    Robinson,
    Mollweide,
    WinkelTripel,
    EqualEarth,
    /// Azimuthal equidistant round the side's centre.
    Azimuthal,
    /// Lambert conformal conic, its standard parallels round the side's
    /// centre latitude.
    Lambert,
    /// Goode's interrupted homolosine.
    Goode,
}

impl Projection {
    pub const ALL: [Projection; 10] = [
        Projection::Globe,
        Projection::Equirect,
        Projection::Mercator,
        Projection::Robinson,
        Projection::Mollweide,
        Projection::WinkelTripel,
        Projection::EqualEarth,
        Projection::Azimuthal,
        Projection::Lambert,
        Projection::Goode,
    ];

    pub fn id(self) -> i32 {
        match self {
            Projection::Globe => 0,
            Projection::Equirect => 1,
            Projection::Mercator => 2,
            Projection::Robinson => 3,
            Projection::Mollweide => 4,
            Projection::WinkelTripel => 5,
            Projection::EqualEarth => 6,
            Projection::Azimuthal => 7,
            Projection::Lambert => 8,
            Projection::Goode => 9,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Projection::Globe => "Globe",
            Projection::Equirect => "Equirectangular",
            Projection::Mercator => "Mercator",
            Projection::Robinson => "Robinson",
            Projection::Mollweide => "Mollweide",
            Projection::WinkelTripel => "Winkel tripel",
            Projection::EqualEarth => "Equal Earth",
            Projection::Azimuthal => "Azimuthal equidistant",
            Projection::Lambert => "Lambert conformal conic",
            Projection::Goode => "Goode homolosine",
        }
    }

    /// The next one in [`Projection::ALL`] (a one-key cycle).
    pub fn next(self) -> Projection {
        let i = Projection::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Projection::ALL
            .get(i + 1)
            .copied()
            .unwrap_or(Projection::Globe)
    }

    /// Centred on a point (the globe and the azimuthal map turn to it);
    /// the others are centred on a meridian.
    fn point_centred(self) -> bool {
        matches!(self, Projection::Globe | Projection::Azimuthal)
    }

    /// Map units per radian of longitude at the equator (panning a
    /// meridian-centred map sideways turns its central meridian).
    fn x_per_radian(self) -> f64 {
        match self {
            Projection::Mercator => 0.62,
            Projection::Robinson => 0.9 * 0.8487,
            Projection::Mollweide => 0.86 * 2.0 * std::f64::consts::SQRT_2 / PI,
            Projection::WinkelTripel => 0.93 * 0.5 * (2.0 / PI + 1.0),
            Projection::EqualEarth => 0.9 * 2.0 * 3f64.sqrt() / (3.0 * 1.340264),
            Projection::Azimuthal => 0.43,
            Projection::Lambert => 0.5,
            Projection::Goode | Projection::Equirect | Projection::Globe => 0.76,
        }
    }
}

/// One side of the morph: a projection and where it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub proj: Projection,
    /// The centre (degrees): the point the globe faces and an azimuthal
    /// map is centred on; a meridian-centred map uses its longitude, the
    /// Lambert cone its latitude too.
    pub lat: f64,
    pub lon: f64,
    /// North's turn from up, degrees (the globe and the azimuthal map).
    pub roll: f64,
    /// Magnification, powers of two (0 = the whole world).
    pub zoom: f64,
    /// Where the screen's centre is, fitted map units (flat maps).
    pub pan: [f64; 2],
    /// The globe camera's tilt from straight down, degrees.
    pub tilt: f64,
}

impl Side {
    pub fn new(proj: Projection, lat: f64, lon: f64) -> Side {
        let mut s = Side {
            proj,
            lat,
            lon,
            roll: 0.0,
            zoom: 0.0,
            pan: [0.0; 2],
            tilt: 0.0,
        };
        s.pan = s
            .fitted(DVec3::from_array(geo_dir(lat, lon)))
            .map(|p| p.to_array())
            .unwrap_or([0.0; 2]);
        s
    }

    /// Aspect frame to geographic.
    pub fn rot(&self) -> DMat3 {
        match self.proj {
            Projection::Globe | Projection::Azimuthal => aspect(self.lat, self.lon, self.roll),
            _ => aspect(0.0, self.lon, 0.0),
        }
    }

    /// The Lambert cone: n, F, rho0, hemisphere.
    pub fn cone(&self) -> [f64; 4] {
        let s = if self.lat < 0.0 { -1.0 } else { 1.0 };
        let c = self.lat.abs().clamp(20.0, 70.0) * DEG;
        let (p1, p2) = (c - 10.0 * DEG, c + 10.0 * DEG);
        let t = |p: f64| (FRAC_PI_4 + p / 2.0).tan();
        let n = (p1.cos() / p2.cos()).ln() / (t(p2) / t(p1)).ln();
        let f = p1.cos() * t(p1).powf(n) / n;
        [n, f, f / t(c).powf(n), s]
    }

    /// The flat map's scale (world units per fitted unit).
    pub fn scale(&self) -> f64 {
        self.zoom.exp2()
    }

    /// The globe camera's altitude, radii: matched to the maps' scale near
    /// the centre, at most [`GLOBE_TOP`].
    pub fn altitude(&self) -> f64 {
        (MAP_DIST / (0.76 * self.scale())).min(GLOBE_TOP)
    }

    /// Puts (lat, lon) in the middle: the globe turns to it, a map pans to
    /// it (and turns its meridian, where the map is the same on any).
    pub fn centre_on(&mut self, lat: f64, lon: f64) {
        let lat = lat.clamp(-89.0, 89.0);
        if self.proj == Projection::Globe {
            (self.lat, self.lon) = (lat, lon);
            return;
        }
        if !matches!(self.proj, Projection::Azimuthal | Projection::Lambert) {
            self.lon = lon;
        }
        if let Some(p) = self.fitted(DVec3::from_array(geo_dir(lat, lon))) {
            self.pan = p.to_array();
        }
    }

    /// The fitted xy of geographic `g` (anchored on itself), before pan
    /// and scale; `None` where the map does not show it.
    fn fitted(&self, g: DVec3) -> Option<DVec2> {
        let a = self.rot().transpose() * g;
        let (phi, lam) = (a.y.clamp(-1.0, 1.0).asin(), a.x.atan2(a.z));
        (self.proj != Projection::Globe)
            .then(|| flat_xy(self.proj, phi, lam, phi, lam, self.cone(), 1.0))
    }

    /// Where geographic `g` is in the side's world, which way is up there
    /// and whether it shows (as `side` in geo.wgsl, with `anchor`; `cut`
    /// how interrupted Goode's map is).
    fn place(&self, g: DVec3, anchor: DVec3, cut: f64) -> (DVec3, DVec3, f64) {
        let rot = self.rot().transpose();
        let a = rot * g;
        if self.proj == Projection::Globe {
            return (a, a, 1.0);
        }
        let c = rot * anchor;
        let phi = a.y.clamp(-1.0, 1.0).asin();
        let mut lam = a.x.atan2(a.z);
        let (cphi, clam) = (c.y.clamp(-1.0, 1.0).asin(), c.x.atan2(c.z));
        if lam - clam > PI {
            lam -= TAU;
        } else if clam - lam > PI {
            lam += TAU;
        }
        let k = self.cone();
        let xy = (flat_xy(self.proj, phi, lam, cphi, clam, k, cut) - DVec2::from_array(self.pan))
            * self.scale();
        (
            xy.extend(0.0),
            DVec3::Z,
            flat_valid(self.proj, phi, lam, cphi, clam, k, cut),
        )
    }

    /// The side's camera (eye, target), in its world.
    fn eye(&self) -> (DVec3, DVec3) {
        if self.proj != Projection::Globe {
            return (DVec3::new(0.0, 0.0, MAP_DIST), DVec3::ZERO);
        }
        let t = self.tilt.clamp(0.0, 85.0) * DEG;
        let alt = self.altitude();
        let target = DVec3::Z;
        (target + DVec3::new(0.0, -t.sin(), t.cos()) * alt, target)
    }
}

/// The aspect frame with its origin at (lat, lon) degrees, north turned by
/// `roll` degrees: aspect to geographic.
pub fn aspect(lat: f64, lon: f64, roll: f64) -> DMat3 {
    let (la, lo, r) = (lat * DEG, lon * DEG, roll * DEG);
    let c = DVec3::new(la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos());
    let e = DVec3::new(lo.cos(), 0.0, -lo.sin());
    let n = c.cross(e);
    let e2 = e * r.cos() + n * r.sin();
    let n2 = -e * r.sin() + n * r.cos();
    DMat3::from_cols(e2, n2, c)
}

/// The geographic direction of (lat, lon) degrees (the engine's globe axes).
pub fn geo_dir(lat: f64, lon: f64) -> [f64; 3] {
    let (la, lo) = (lat * DEG, lon * DEG);
    [la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos()]
}

/// (lat, lon) degrees of a geographic direction.
pub fn geo_latlon(g: DVec3) -> (f64, f64) {
    let g = g.normalize_or(DVec3::Z);
    (g.y.clamp(-1.0, 1.0).asin() / DEG, g.x.atan2(g.z) / DEG)
}

// ---------------------------------------------------------------- the maps

fn mollweide_theta(phi: f64) -> f64 {
    let mut th = phi;
    let tgt = PI * phi.sin();
    for _ in 0..12 {
        let d = 2.0 + 2.0 * (2.0 * th).cos();
        th -= (2.0 * th + (2.0 * th).sin() - tgt) / d.max(1e-3);
        th = th.clamp(-FRAC_PI_2, FRAC_PI_2);
    }
    th
}

fn mollweide(phi: f64, lam: f64) -> DVec2 {
    let th = mollweide_theta(phi);
    let s2 = std::f64::consts::SQRT_2;
    DVec2::new(2.0 * s2 / PI * lam * th.cos(), s2 * th.sin())
}

const ROB_X: [f64; 20] = [
    1.0000, 0.9986, 0.9954, 0.9900, 0.9822, 0.9730, 0.9600, 0.9427, 0.9216, 0.8962, 0.8679, 0.8350,
    0.7986, 0.7597, 0.7186, 0.6732, 0.6213, 0.5722, 0.5322, 0.5322,
];
const ROB_Y: [f64; 20] = [
    0.0000, 0.0620, 0.1240, 0.1860, 0.2480, 0.3100, 0.3720, 0.4340, 0.4958, 0.5571, 0.6176, 0.6769,
    0.7346, 0.7903, 0.8435, 0.8936, 0.9394, 0.9761, 1.0000, 1.0000,
];

fn robinson(phi: f64, lam: f64) -> DVec2 {
    let a = (phi.abs() / DEG / 5.0).clamp(0.0, 18.0);
    let i = (a.floor() as usize).min(17);
    let f = a - i as f64;
    let at = |t: &[f64; 20], j: usize| t.get(j).copied().unwrap_or(0.0);
    let x = at(&ROB_X, i) + (at(&ROB_X, i + 1) - at(&ROB_X, i)) * f;
    let y = at(&ROB_Y, i) + (at(&ROB_Y, i + 1) - at(&ROB_Y, i)) * f;
    DVec2::new(0.8487 * x * lam, 1.3523 * y * sign(phi))
}

/// WGSL's `sign` (0 at 0).
fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn winkel(phi: f64, lam: f64) -> DVec2 {
    let a = (phi.cos() * (lam * 0.5).cos()).clamp(-1.0, 1.0).acos();
    let sinc = if a > 1e-4 { a.sin() / a } else { 1.0 };
    DVec2::new(
        0.5 * (lam * (2.0 / PI) + 2.0 * phi.cos() * (lam * 0.5).sin() / sinc),
        0.5 * (phi + phi.sin() / sinc),
    )
}

fn equal_earth(phi: f64, lam: f64) -> DVec2 {
    let (a1, a2, a3, a4) = (1.340264, -0.081106, 0.000893, 0.003796);
    let th = (0.866_025_4 * phi.sin()).asin();
    let t2 = th * th;
    let t6 = t2 * t2 * t2;
    let x = 2.0 * 1.732_050_8 * lam * th.cos()
        / (3.0 * (9.0 * a4 * t6 * t2 + 7.0 * a3 * t6 + 3.0 * a2 * t2 + a1));
    DVec2::new(x, th * (a1 + a2 * t2 + t6 * (a3 + a4 * t2)))
}

fn aeqd(phi: f64, lam: f64, cphi: f64, clam: f64) -> DVec2 {
    let c = (phi.cos() * lam.cos()).clamp(-1.0, 1.0).acos();
    let mut d = DVec2::new(phi.cos() * lam.sin(), phi.sin());
    if d.length() < 0.03 {
        d = DVec2::new(cphi.cos() * clam.sin(), cphi.sin());
    }
    d / d.length().max(1e-6) * c
}

fn lcc(phi: f64, lam: f64, k: [f64; 4]) -> DVec2 {
    let [n, f, rho0, s] = k;
    let p = (phi * s).clamp(-50.0 * DEG, 89.5 * DEG);
    let r = f / (FRAC_PI_4 + p / 2.0).tan().powf(n);
    let th = n * lam;
    DVec2::new(r * th.sin(), (rho0 - r * th.cos()) * s)
}

/// Goode's lobe for a point anchored at (cphi, clam): its central
/// meridian and its west and east edges, radians.
fn goode_lobe(cphi: f64, clam: f64) -> [f64; 3] {
    let l = |a: f64, b: f64, c: f64| [a * DEG, b * DEG, c * DEG];
    if cphi >= 0.0 {
        if clam < -40.0 * DEG {
            l(-100.0, -180.0, -40.0)
        } else {
            l(30.0, -40.0, 180.0)
        }
    } else if clam < -100.0 * DEG {
        l(-160.0, -180.0, -100.0)
    } else if clam < -20.0 * DEG {
        l(-60.0, -100.0, -20.0)
    } else if clam < 80.0 * DEG {
        l(20.0, -20.0, 80.0)
    } else {
        l(140.0, 80.0, 180.0)
    }
}

fn goode(phi: f64, lam: f64, cphi: f64, clam: f64, cut: f64) -> DVec2 {
    let l0 = goode_lobe(cphi, clam)[0] * cut;
    let dl = lam - l0;
    let xy = if phi.abs() < 40.7417 * DEG {
        DVec2::new(dl * phi.cos(), phi)
    } else {
        let m = mollweide(phi, dl);
        DVec2::new(m.x, m.y - 0.0528 * sign(phi))
    };
    DVec2::new(xy.x + l0, xy.y)
}

/// A flat map's fitted xy (`flat_xy` in geo.wgsl).
fn flat_xy(
    p: Projection,
    phi: f64,
    lam: f64,
    cphi: f64,
    clam: f64,
    k: [f64; 4],
    cut: f64,
) -> DVec2 {
    match p {
        Projection::Mercator => {
            let q = phi.clamp(-MERC_LIMIT, MERC_LIMIT);
            DVec2::new(lam, (FRAC_PI_4 + q / 2.0).tan().ln()) * 0.62
        }
        Projection::Robinson => robinson(phi, lam) * 0.9,
        Projection::Mollweide => mollweide(phi, lam) * 0.86,
        Projection::WinkelTripel => winkel(phi, lam) * 0.93,
        Projection::EqualEarth => equal_earth(phi, lam) * 0.9,
        Projection::Azimuthal => aeqd(phi, lam, cphi, clam) * 0.43,
        Projection::Lambert => lcc(phi, lam, k) * 0.5,
        Projection::Goode => goode(phi, lam, cphi, clam, cut) * 0.76,
        Projection::Equirect | Projection::Globe => DVec2::new(lam, phi) * 0.76,
    }
}

fn flat_valid(
    p: Projection,
    phi: f64,
    lam: f64,
    cphi: f64,
    clam: f64,
    k: [f64; 4],
    cut: f64,
) -> f64 {
    match p {
        Projection::Goode if cut <= 0.0 => PI - lam.abs(),
        Projection::Azimuthal | Projection::Globe => 1.0,
        Projection::Mercator => (PI - lam.abs()).min(MERC_LIMIT - phi.abs()),
        Projection::Lambert => (PI - lam.abs()).min(phi * k[3] + 50.0 * DEG),
        Projection::Goode => {
            let [_, w, e] = goode_lobe(cphi, clam);
            (lam - w).min(e - lam)
        }
        _ => PI - lam.abs(),
    }
}

// ---------------------------------------------------------------- the view

/// A camera at a place on the globe, for chase and cockpit views: where
/// the eye is and where it looks (degrees, metres above sea level).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalCam {
    pub lat: f64,
    pub lon: f64,
    pub alt_m: f64,
    /// The gaze's heading, degrees clockwise from north.
    pub heading_deg: f64,
    /// The gaze above the horizon, degrees (-90 straight down).
    pub pitch_deg: f64,
    /// Bank, degrees (+ right wing down: the horizon turns anticlockwise).
    pub roll_deg: f64,
    /// Vertical field of view, degrees.
    pub fov_deg: f64,
}

impl Default for LocalCam {
    fn default() -> LocalCam {
        LocalCam {
            lat: 0.0,
            lon: 0.0,
            alt_m: 1000.0,
            heading_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            fov_deg: 60.0,
        }
    }
}

impl LocalCam {
    /// An eye at (lat, lon, alt_m) looking along `heading_deg`, `pitch_deg`
    /// above the horizon (a cockpit).
    pub fn new(lat: f64, lon: f64, alt_m: f64, heading_deg: f64, pitch_deg: f64) -> LocalCam {
        LocalCam {
            lat,
            lon,
            alt_m,
            heading_deg,
            pitch_deg,
            ..LocalCam::default()
        }
    }

    /// A chase camera: `back_m` behind (lat, lon, alt_m) along `heading_deg`
    /// and `up_m` above it, looking at it.
    pub fn chase(
        lat: f64,
        lon: f64,
        alt_m: f64,
        heading_deg: f64,
        back_m: f64,
        up_m: f64,
    ) -> LocalCam {
        let g = DVec3::from_array(geo_dir(lat, lon));
        let (e, n) = east_north(g);
        let h = heading_deg * DEG;
        let ahead = n * h.cos() + e * h.sin();
        let d = back_m / EARTH_M;
        let eye_dir = (g * d.cos() - ahead * d.sin()).normalize();
        let (la, lo) = geo_latlon(eye_dir);
        let pitch = -(up_m).atan2(back_m.max(1e-3)) / DEG;
        LocalCam {
            lat: la,
            lon: lo,
            alt_m: alt_m + up_m,
            heading_deg,
            pitch_deg: pitch,
            ..LocalCam::default()
        }
    }

    /// The eye, gaze and camera up, geographic (the Earth's radius 1),
    /// with altitudes times `alt_scale`.
    pub fn frame(&self, alt_scale: f64) -> (DVec3, DVec3, DVec3) {
        let g = DVec3::from_array(geo_dir(self.lat, self.lon));
        let (e, n) = east_north(g);
        let (h, p, r) = (
            self.heading_deg * DEG,
            self.pitch_deg.clamp(-89.9, 89.9) * DEG,
            self.roll_deg * DEG,
        );
        let fwd = (n * h.cos() + e * h.sin()) * p.cos() + g * p.sin();
        let right = fwd.cross(g).normalize_or(e);
        let up = right.cross(fwd);
        let eye = g * (1.0 + self.alt_m.max(-500.0) / EARTH_M * alt_scale);
        (eye, fwd, up * r.cos() + right * r.sin())
    }
}

/// East and north at geographic `g` (unit, tangent).
pub fn east_north(g: DVec3) -> (DVec3, DVec3) {
    let e = DVec3::new(g.z, 0.0, -g.x).normalize_or(DVec3::X);
    (e, g.cross(e))
}

/// Spherical interpolation of unit vectors.
fn slerp(a: DVec3, b: DVec3, t: f64) -> DVec3 {
    let ang = a.angle_between(b);
    if ang < 1e-9 {
        return b;
    }
    let s = ang.sin();
    if s < 1e-6 {
        return a.lerp(b, t).normalize_or(b);
    }
    (a * ((1.0 - t) * ang).sin() + b * (t * ang).sin()) / s
}

/// The view of the Earth: side `a`, side `b` and the morph between them
/// (0 = all `a`). At rest, `mix` is 0 and `a` is what shows. A
/// [`LocalCam`] can take over the camera on the globe
/// ([`ProjView::set_local`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjView {
    pub a: Side,
    pub b: Side,
    pub mix: f64,
    /// Seconds a morph takes.
    pub morph_s: f64,
    /// Altitudes are drawn this many times higher.
    pub alt_scale: f64,
    /// The local camera (kept while it blends out).
    pub local: Option<LocalCam>,
    /// Whether the local camera is wanted (its blend runs towards it).
    pub local_on: bool,
    /// The local camera's blend, 0..1 (0 = the orbit camera).
    pub local_mix: f64,
    /// Seconds the blend in or out takes.
    pub local_s: f64,
}

/// A camera in the view's world, and the distance lifts scale with.
struct Cam {
    eye: DVec3,
    fwd: DVec3,
    up: DVec3,
    fov: f64,
    near: f64,
    lift: f64,
}

/// A point of the Earth through a [`ProjView`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// In the view's world.
    pub pos: DVec3,
    pub up: DVec3,
    /// < 0 past a seam or a lobe's edge.
    pub valid: f64,
}

impl ProjView {
    /// At rest on `side`.
    pub fn new(side: Side) -> ProjView {
        ProjView {
            a: side,
            b: side,
            mix: 0.0,
            morph_s: 2.5,
            alt_scale: 1.0,
            local: None,
            local_on: false,
            local_mix: 0.0,
            local_s: 1.6,
        }
    }

    /// The local camera for chase and cockpit views on the globe, `None`
    /// back to the orbit camera; either way it blends (`local_s`). On a map
    /// it centres the map on the point instead.
    pub fn set_local(&mut self, cam: Option<LocalCam>) {
        self.local_on = cam.is_some();
        let Some(c) = cam else { return };
        self.local = Some(c);
        let side = if self.morphing() {
            &mut self.b
        } else {
            &mut self.a
        };
        if side.proj != Projection::Globe {
            if !side.proj.point_centred() {
                side.lon = c.lon;
            }
            side.pan = side
                .fitted(DVec3::from_array(geo_dir(c.lat, c.lon)))
                .map(|p| p.to_array())
                .unwrap_or(side.pan);
        }
        if !self.morphing() {
            self.b = self.a;
        }
    }

    /// How much of the camera is the local one now, 0..1 (eased, and only
    /// on the globe).
    pub fn local_weight(&self) -> f64 {
        if self.local.is_none() {
            return 0.0;
        }
        let m = self.local_mix.clamp(0.0, 1.0);
        m * m * (3.0 - 2.0 * m) * self.globe_weight()
    }

    /// The globe side's aspect frame (aspect to geographic): the view's
    /// world on the globe.
    pub fn globe_rot(&self) -> DMat3 {
        self.globe_side().rot()
    }

    /// The side the local camera lives on (the globe one).
    fn globe_side(&self) -> &Side {
        if self.a.proj == Projection::Globe {
            &self.a
        } else {
            &self.b
        }
    }

    /// Geographic `g` at `alt_m` in the world of the globe side, in f64:
    /// layers that draw close to a local camera place things relative to
    /// [`ProjView::camera`]'s eye with it (f32 can't hold metres at the
    /// Earth's radius).
    pub fn globe_world(&self, g: DVec3, alt_m: f64) -> DVec3 {
        self.globe_side().rot().transpose() * g * (1.0 + alt_m / EARTH_M * self.alt_scale)
    }

    /// The camera, with the distance lifts scale with.
    fn cam(&self) -> Cam {
        let m = self.eased();
        let (ea, ta) = self.a.eye();
        let (eb, tb) = self.b.eye();
        let (eye, target) = (ea.lerp(eb, m), ta.lerp(tb, m));
        let near = |s: &Side| {
            if s.proj == Projection::Globe {
                (s.altitude() * 0.3).clamp(1e-7, 0.05)
            } else {
                0.05
            }
        };
        let n = if m <= 0.0 {
            near(&self.a)
        } else {
            near(&self.a).min(near(&self.b))
        };
        let orbit = Cam {
            eye,
            fwd: (target - eye).normalize_or(-DVec3::Z),
            up: DVec3::Y,
            fov: FOV,
            near: n,
            lift: (target - eye).length(),
        };
        let w = self.local_weight();
        let Some(lc) = self.local.filter(|_| w > 0.0) else {
            return orbit;
        };
        let rot = self.globe_side().rot().transpose();
        let (le, lf, lu) = lc.frame(self.alt_scale);
        let (le, lf, lu) = (rot * le, rot * lf, rot * lu);
        let height = (le.length() - 1.0).max(1e-8);
        let local_near = (lc.alt_m.abs() * 2e-3).clamp(0.3, 20.0) / EARTH_M;
        if w >= 1.0 {
            return Cam {
                eye: le,
                fwd: lf,
                up: lu,
                fov: lc.fov_deg,
                near: local_near,
                lift: height,
            };
        }
        // On a dive: the eye's direction turns, its height above the
        // surface goes geometrically, the gaze turns.
        let ho = (orbit.eye.length() - 1.0).max(1e-8);
        let lerp_ln = |a: f64, b: f64| (a.ln() + (b.ln() - a.ln()) * w).exp();
        let dir = slerp(
            orbit.eye.normalize_or(DVec3::Z),
            le.normalize_or(DVec3::Z),
            w,
        );
        let orbit_up = (orbit.up - orbit.fwd * orbit.up.dot(orbit.fwd)).normalize_or(lu);
        Cam {
            eye: dir * (1.0 + lerp_ln(ho, height)),
            fwd: slerp(orbit.fwd, lf, w),
            up: orbit_up.lerp(lu, w).normalize_or(lu),
            fov: orbit.fov + (lc.fov_deg - orbit.fov) * w,
            near: lerp_ln(orbit.near, local_near),
            lift: lerp_ln(orbit.lift, height),
        }
    }

    /// The side the view is going to (what a morph ends on).
    pub fn target(&self) -> &Side {
        if self.morphing() { &self.b } else { &self.a }
    }

    pub fn morphing(&self) -> bool {
        self.mix > 0.0
    }

    /// The morph eased (what the shaders get).
    pub fn eased(&self) -> f64 {
        let m = self.mix.clamp(0.0, 1.0);
        m * m * (3.0 - 2.0 * m)
    }

    /// How much of the view is the globe, 0..1 (3D-only layers fade by it).
    pub fn globe_weight(&self) -> f64 {
        let g = |s: &Side| {
            if s.proj == Projection::Globe {
                1.0
            } else {
                0.0
            }
        };
        let m = self.eased();
        g(&self.a) * (1.0 - m) + g(&self.b) * m
    }

    /// How interrupted each side's map is (Goode's, 1 at rest): in a morph
    /// to another map its gaps close in the third of it nearer the other map, so the morph
    /// never tears through the middle of the picture.
    pub fn cuts(&self) -> [f64; 2] {
        let m = self.eased();
        let goode = |s: &Side| s.proj == Projection::Goode;
        if !self.morphing() || goode(&self.a) == goode(&self.b) {
            return [1.0, 1.0];
        }
        let smooth = |x: f64| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        [1.0 - smooth(m * 3.0), smooth(m * 3.0 - 2.0)]
    }

    /// The surface mesh's aspect frame: the side with a seam (the globe
    /// has none) the morph is nearer.
    pub fn mesh_rot(&self) -> DMat3 {
        let m = self.eased();
        // The globe and the azimuthal map have no seam to keep cells off.
        let seamless = |s: &Side| s.proj.point_centred();
        let pick = if seamless(&self.a) {
            &self.b
        } else if seamless(&self.b) || m < 0.5 {
            &self.a
        } else {
            &self.b
        };
        pick.rot()
    }

    /// Geographic `g` through the view, on `anchor`'s side of any cut, at
    /// `alt_m` metres.
    pub fn place(&self, g: DVec3, alt_m: f64, anchor: DVec3) -> Placed {
        let m = self.eased();
        let [ca, cb] = self.cuts();
        let (pa, ua, va) = self.a.place(g, anchor, ca);
        let (mut pos, mut up, mut valid) = (pa, ua, va);
        if m > 0.0 {
            let (pb, ub, vb) = self.b.place(g, anchor, cb);
            pos = pa.lerp(pb, m);
            up = (ua.lerp(ub, m) + DVec3::new(0.0, 0.0, 1e-4)).normalize();
            // Each side's cuts hold while it has any weight (as geo.wgsl).
            valid = (if m < 1.0 { va } else { 1.0 }).min(vb);
        }
        pos += up * (alt_m / EARTH_M * self.alt_scale);
        Placed { pos, up, valid }
    }

    /// The camera (in the view's world; the engine takes it as a
    /// [`Space::Globe`] camera, which it is for the globe at aspect 0, 0).
    pub fn camera(&self) -> Camera {
        let c = self.cam();
        // The target a radius-sized step ahead: f64 keeps the gaze exact.
        Camera::look(
            Space::Globe,
            c.eye,
            c.eye + c.fwd,
            c.up,
            c.fov,
            c.near,
            None,
        )
    }

    /// The camera's view-projection with its eye at the origin (f32-safe
    /// close up: positions go in relative to the eye, from f64).
    pub fn rel_view_proj(&self, aspect_ratio: f64) -> glam::Mat4 {
        let c = self.camera();
        let mut v = c.view();
        v.w_axis = glam::DVec4::W;
        (c.proj(aspect_ratio) * v).as_mat4()
    }

    /// The distance lifts off the surface scale with: the orbit camera's
    /// to what it looks at, a local camera's height.
    pub fn view_distance(&self) -> f64 {
        self.cam().lift
    }

    /// Geographic `g` (at `alt_m`) on screen: normalised device
    /// coordinates (y up) and depth, if it is in front of the camera,
    /// faces it and is inside the map.
    pub fn ndc(&self, vp: &DMat4, eye: DVec3, g: DVec3, alt_m: f64) -> Option<DVec3> {
        let p = self.place(g, alt_m, g);
        if p.valid < 0.0 || p.up.dot(eye - p.pos) <= 0.0 {
            return None;
        }
        let c = *vp * DVec4::new(p.pos.x, p.pos.y, p.pos.z, 1.0);
        (c.w > 1e-9).then(|| DVec3::new(c.x / c.w, c.y / c.w, c.z / c.w))
    }

    /// The camera's view-projection for a `w / h` frame, and its eye.
    pub fn matrices(&self, aspect_ratio: f64) -> (DMat4, DVec3) {
        let c = self.camera();
        (c.proj(aspect_ratio) * c.view(), c.eye)
    }

    /// (lat, lon) degrees at `alt_m` on screen using precomputed
    /// [`ProjView::matrices`], avoiding redundant camera math in loops.
    pub fn screen_with(
        &self,
        vp: &DMat4,
        eye: DVec3,
        size: [u32; 2],
        lat: f64,
        lon: f64,
        alt_m: f64,
    ) -> Option<[f32; 2]> {
        let n = self.ndc(vp, eye, DVec3::from_array(geo_dir(lat, lon)), alt_m)?;
        (n.x.abs() <= 1.2 && n.y.abs() <= 1.2).then(|| ndc_px(n, size))
    }

    /// (lat, lon) degrees at `alt_m` on screen: pixels from the top-left of
    /// a `size` frame, if it shows.
    pub fn screen(&self, size: [u32; 2], lat: f64, lon: f64, alt_m: f64) -> Option<[f32; 2]> {
        let (vp, eye) = self.matrices(f64::from(size[0]) / f64::from(size[1].max(1)));
        self.screen_with(&vp, eye, size, lat, lon, alt_m)
    }

    /// The point of the Earth's surface under pixel `px` of a `size` frame
    /// (lat, lon degrees), on any projection and mid-morph: the visible
    /// point whose projection lands nearest, found on a grid and refined.
    pub fn pick(&self, size: [u32; 2], px: [f32; 2]) -> Option<(f64, f64)> {
        // From the camera's own place first: a few Newton steps find the
        // point there is (only visible points project, so it is the one
        // drawn), where a grid of 1.5 degrees can be too coarse for a
        // close-up camera and costs a few milliseconds.
        let local = self
            .local
            .filter(|_| self.local_weight() > 0.0)
            .map(|c| (c.lat, c.lon));
        let side = self.target();
        for seed in local.into_iter().chain([(side.lat, side.lon)]) {
            if let Some(found) = self.refine(size, px, seed) {
                return Some(found);
            }
        }
        let (vp, eye) = self.matrices(f64::from(size[0]) / f64::from(size[1].max(1)));
        let target = DVec2::new(
            f64::from(px[0]) / f64::from(size[0].max(1)) * 2.0 - 1.0,
            1.0 - f64::from(px[1]) / f64::from(size[1].max(1)) * 2.0,
        );
        let at = |lat: f64, lon: f64| self.ndc(&vp, eye, DVec3::from_array(geo_dir(lat, lon)), 0.0);
        // The grid: the nearest point, the nearer one to the eye on a tie.
        let mut best: Option<(f64, f64, f64, f64)> = None;
        let step = 1.5;
        let mut lat = -90.0 + step * 0.5;
        while lat < 90.0 {
            let mut lon = -180.0 + step * 0.5;
            while lon < 180.0 {
                if let Some(n) = at(lat, lon) {
                    let d = (n.truncate() - target).length();
                    let better = best
                        .is_none_or(|(bd, bz, _, _)| d < bd - 1e-3 || (d < bd + 1e-3 && n.z > bz));
                    if better {
                        best = Some((d, n.z, lat, lon));
                    }
                }
                lon += step;
            }
            lat += step;
        }
        let (_, _, lat, lon) = best?;
        self.refine(size, px, (lat, lon))
    }

    /// [`ProjView::pick`] from a nearby `seed` (lat, lon degrees): Newton on
    /// the screen position alone, cheap enough for every frame.
    pub fn refine(&self, size: [u32; 2], px: [f32; 2], seed: (f64, f64)) -> Option<(f64, f64)> {
        let (vp, eye) = self.matrices(f64::from(size[0]) / f64::from(size[1].max(1)));
        let target = DVec2::new(
            f64::from(px[0]) / f64::from(size[0].max(1)) * 2.0 - 1.0,
            1.0 - f64::from(px[1]) / f64::from(size[1].max(1)) * 2.0,
        );
        let at = |lat: f64, lon: f64| self.ndc(&vp, eye, DVec3::from_array(geo_dir(lat, lon)), 0.0);
        let (mut lat, mut lon) = seed;
        // Newton on the screen position, with a numeric Jacobian.
        let h = 1e-4;
        for _ in 0..16 {
            let n = at(lat, lon)?.truncate();
            let r = n - target;
            if r.length() < 1e-9 {
                break;
            }
            let dx = (at((lat + h).min(90.0), lon)?.truncate() - n) / h;
            let dy = (at(lat, lon + h)?.truncate() - n) / h;
            let det = dx.x * dy.y - dy.x * dx.y;
            if det.abs() < 1e-14 {
                break;
            }
            let dlat = (r.x * dy.y - dy.x * r.y) / det;
            let dlon = (dx.x * r.y - r.x * dx.y) / det;
            lat = (lat - dlat.clamp(-5.0, 5.0)).clamp(-89.9999, 89.9999);
            lon -= dlon.clamp(-5.0, 5.0);
            lon = (lon + 540.0).rem_euclid(360.0) - 180.0;
        }
        // Off the map's edge the nearest point is not under the cursor.
        let miss = (at(lat, lon)?.truncate() - target)
            * DVec2::new(f64::from(size[0]), f64::from(size[1]))
            * 0.5;
        (miss.length() < 1.5).then_some((lat, lon))
    }

    // ------------------------------------------------------------ navigating

    /// What a pixel at the centre spans in a frame `h` pixels high:
    /// radians on the globe, fitted map units on a map.
    fn per_px(s: &Side, h: f64) -> f64 {
        let span = 2.0 * (FOV * DEG * 0.5).tan() / h.max(1.0);
        if s.proj == Projection::Globe {
            span * s.altitude()
        } else {
            span * MAP_DIST / s.scale()
        }
    }

    /// Dragged by (dx, dy) pixels in a frame `h` pixels high, the picture
    /// following the pointer: the globe turns, a map pans (a
    /// meridian-centred map turns its meridian instead of panning sideways,
    /// so it scrolls round the world without end).
    pub fn drag(&mut self, dx: f64, dy: f64, h: f64) {
        for s in [&mut self.a, &mut self.b] {
            let u = Self::per_px(s, h);
            match s.proj {
                Projection::Globe => {
                    let r = s.roll * DEG;
                    let (rx, ry) = (dx * r.cos() - dy * r.sin(), dx * r.sin() + dy * r.cos());
                    s.lat = (s.lat + ry * u / DEG).clamp(-89.0, 89.0);
                    s.lon -= rx * u / DEG / (s.lat * DEG).cos().max(0.1);
                }
                Projection::Azimuthal | Projection::Lambert => {
                    s.pan[0] -= dx * u;
                    s.pan[1] += dy * u;
                }
                _ => {
                    s.lon -= dx * u / s.proj.x_per_radian() / DEG;
                    s.pan[1] += dy * u;
                }
            }
            s.lon = (s.lon + 540.0).rem_euclid(360.0) - 180.0;
        }
    }

    /// Zoomed in by `steps` (wheel notches, + in), keeping the point under
    /// pixel `px` of a `size` frame where it is on a map.
    pub fn zoom_at(&mut self, steps: f64, size: [u32; 2], px: [f32; 2]) {
        let h = f64::from(size[1].max(1));
        // On the globe at rest: the point under the cursor, to keep there.
        let held = (!self.morphing() && self.a.proj == Projection::Globe)
            .then(|| self.pick(size, px))
            .flatten();
        let off = [
            f64::from(px[0]) - f64::from(size[0]) * 0.5,
            f64::from(px[1]) - h * 0.5,
        ];
        for s in [&mut self.a, &mut self.b] {
            let before = Self::per_px(s, h);
            s.zoom = (s.zoom + steps * 0.25).clamp(-0.5, 18.0);
            if s.proj != Projection::Globe {
                let d = before - Self::per_px(s, h);
                s.pan[0] += off[0] * d;
                s.pan[1] -= off[1] * d;
            }
        }
        // The globe turns until that point is back under the cursor.
        if let Some(target) = held {
            for _ in 0..4 {
                let Some(now) = self
                    .refine(size, px, target)
                    .or_else(|| self.pick(size, px))
                else {
                    break;
                };
                let (dlat, dlon) = (
                    target.0 - now.0,
                    (target.1 - now.1 + 540.0).rem_euclid(360.0) - 180.0,
                );
                if dlat.abs() + dlon.abs() < 1e-9 {
                    break;
                }
                self.a.lat = (self.a.lat + dlat).clamp(-89.0, 89.0);
                self.a.lon = (self.a.lon + dlon + 540.0).rem_euclid(360.0) - 180.0;
                self.b = self.a;
            }
        }
    }

    /// Starts a morph to `proj` centred on what is in the middle of a
    /// `size` frame now (or on `centre`, lat lon degrees), at the same
    /// zoom.
    pub fn set_projection(&mut self, proj: Projection, size: [u32; 2], centre: Option<(f64, f64)>) {
        let here = *self.target();
        let mid = [size[0] as f32 * 0.5, size[1] as f32 * 0.5];
        let (lat, lon) = centre
            .or_else(|| self.pick(size, mid))
            .unwrap_or((here.lat, here.lon));
        let mut next = Side::new(proj, lat, lon);
        next.zoom = here.zoom;
        next.tilt = here.tilt;
        next.roll = if proj.point_centred() { here.roll } else { 0.0 };
        if !proj.point_centred() {
            // Between two meridian-centred maps the meridian stays (the
            // point goes to the middle by panning): two different seams
            // would tear the morph through the picture.
            next.lon = if here.proj.point_centred() {
                lon
            } else {
                here.lon
            };
            next.pan = next
                .fitted(DVec3::from_array(geo_dir(lat, lon)))
                .map(|p| p.to_array())
                .unwrap_or([0.0; 2]);
        }
        if self.morphing() {
            self.a = self.b;
        }
        self.b = next;
        self.mix = 1e-6;
    }

    /// Runs the morph on by `dt` seconds; at its end `b` becomes `a`.
    pub fn step(&mut self, dt: f64) {
        let k = dt / self.local_s.max(1e-3);
        self.local_mix = if self.local_on {
            (self.local_mix + k).min(1.0)
        } else {
            (self.local_mix - k).max(0.0)
        };
        if !self.local_on && self.local_mix <= 0.0 {
            self.local = None;
        }
        if !self.morphing() {
            return;
        }
        self.mix += dt / self.morph_s.max(1e-3);
        if self.mix >= 1.0 {
            self.a = self.b;
            self.mix = 0.0;
        }
    }
}

/// Normalised device coordinates to pixels from the top-left.
pub fn ndc_px(n: DVec3, size: [u32; 2]) -> [f32; 2] {
    [
        ((n.x * 0.5 + 0.5) * f64::from(size[0])) as f32,
        ((0.5 - n.y * 0.5) * f64::from(size[1])) as f32,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1600, 1000];

    #[test]
    fn a_side_centred_on_a_place_shows_it_in_the_middle() {
        for proj in Projection::ALL {
            let mut side = Side::new(proj, 40.0, 20.0);
            side.zoom = 2.0;
            side.centre_on(48.0, 31.0);
            let at = ProjView::new(side).screen(SIZE, 48.0, 31.0, 0.0).unwrap();
            let off = (at[0] - 800.0).hypot(at[1] - 500.0);
            assert!(off < 1.0, "{}: {at:?}", proj.name());
        }
    }

    /// On every projection, a point drawn on screen picks back to itself.
    #[test]
    fn picking_finds_what_is_drawn() {
        for p in Projection::ALL {
            let view = ProjView::new(Side::new(p, 32.72, -117.16));
            for (lat, lon) in [(32.72, -117.16), (40.0, -100.0), (20.0, -130.0)] {
                let Some(px) = view.screen(SIZE, lat, lon, 0.0) else {
                    panic!("{p:?}: ({lat}, {lon}) not on screen");
                };
                let (la, lo) = view
                    .pick(SIZE, px)
                    .unwrap_or_else(|| panic!("{p:?}: no pick at {px:?}"));
                assert!(
                    (la - lat).abs() < 0.05 && (lo - lon).abs() < 0.05,
                    "{p:?}: {lat},{lon} -> {la},{lo}"
                );
            }
        }
    }

    /// The globe's far side and off-map pixels pick nothing.
    #[test]
    fn nothing_to_pick_off_the_earth() {
        let globe = ProjView::new(Side::new(Projection::Globe, 0.0, 0.0));
        assert!(
            globe.pick(SIZE, [5.0, 5.0]).is_none(),
            "space round the globe"
        );
        assert!(
            globe.screen(SIZE, 0.0, 180.0, 0.0).is_none(),
            "the far side"
        );
        let merc = ProjView::new(Side::new(Projection::Mollweide, 0.0, 0.0));
        assert!(merc.pick(SIZE, [2.0, 2.0]).is_none(), "outside the ellipse");
    }

    /// Mid-morph every point still projects and picks back.
    #[test]
    fn picking_mid_morph() {
        let mut view = ProjView::new(Side::new(Projection::Globe, 32.72, -117.16));
        view.set_projection(Projection::Robinson, SIZE, None);
        view.step(view.morph_s * 0.5);
        assert!(view.morphing());
        let px = view.screen(SIZE, 35.0, -110.0, 0.0).unwrap_or_default();
        let (la, lo) = view.pick(SIZE, px).unwrap_or_default();
        assert!(
            (la - 35.0).abs() < 0.05 && (lo + 110.0).abs() < 0.05,
            "{la},{lo}"
        );
        view.step(view.morph_s);
        assert!(!view.morphing() && view.a.proj == Projection::Robinson);
        // The morph kept what was in the middle there.
        let mid = view.pick(SIZE, [800.0, 500.0]).unwrap_or_default();
        assert!(
            (mid.0 - 32.72).abs() < 0.5 && (mid.1 + 117.16).abs() < 0.5,
            "{mid:?}"
        );
    }

    /// Dragging a map moves what is under the pointer with it; zooming
    /// keeps the point under the cursor.
    #[test]
    fn panning_and_zooming_follow_the_pointer() {
        for p in [
            Projection::Mercator,
            Projection::Azimuthal,
            Projection::Globe,
        ] {
            let mut view = ProjView::new(Side::new(p, 32.72, -117.16));
            view.a.zoom = 3.0;
            view.b = view.a;
            let start = [800.0f32, 500.0];
            let here = view.pick(SIZE, start).unwrap_or_default();
            view.drag(40.0, -25.0, 1000.0);
            let moved = view.screen(SIZE, here.0, here.1, 0.0).unwrap_or_default();
            assert!(
                (moved[0] - 840.0).abs() < 2.0 && (moved[1] - 475.0).abs() < 2.0,
                "{p:?}: {moved:?}"
            );
            {
                let at = [1100.0f32, 300.0];
                let under = view.pick(SIZE, at).unwrap_or_default();
                view.zoom_at(2.0, SIZE, at);
                let still = view.screen(SIZE, under.0, under.1, 0.0).unwrap_or_default();
                assert!(
                    (still[0] - at[0]).abs() < 2.0 && (still[1] - at[1]).abs() < 2.0,
                    "{p:?}: {still:?}"
                );
            }
        }
    }

    /// Goode's lobes and the seam: a point just east of the antimeridian
    /// anchored just west of it is past the seam.
    #[test]
    fn cuts_are_not_crossed() {
        let s = Side::new(Projection::Goode, 0.0, 0.0);
        let g = |lat: f64, lon: f64| DVec3::from_array(geo_dir(lat, lon));
        assert!(
            s.place(g(10.0, -179.5), g(10.0, 179.5), 1.0).2 > 0.0
                || s.place(g(10.0, -179.5), g(10.0, 179.5), 1.0).2 < 0.0
        );
        assert!(
            s.place(g(10.0, -179.5), g(10.0, 179.5), 1.0).2 < 0.0,
            "across the seam"
        );
        assert!(
            s.place(g(-10.0, -95.0), g(-10.0, -105.0), 1.0).2 < 0.0,
            "across a southern cut"
        );
        assert!(
            s.place(g(10.0, -95.0), g(10.0, -105.0), 1.0).2 > 0.0,
            "the north is whole there"
        );
    }

    /// A local camera blends in, sits where it was put looking where it
    /// was told, keeps a near plane under a metre at the runway, and
    /// blends back out to the orbit camera.
    #[test]
    fn local_camera_blends_in_and_out() {
        let mut view = ProjView::new(Side::new(Projection::Globe, 20.0, -100.0));
        let orbit = view.camera();
        view.set_local(Some(LocalCam::new(32.73, -117.19, 5.0, 270.0, -10.0)));
        view.step(view.local_s * 0.5);
        let mid = view.camera();
        assert!(
            mid.eye.length() < orbit.eye.length() && mid.eye.length() > 1.0,
            "on the way down"
        );
        view.step(view.local_s);
        let c = view.camera();
        let alt = (c.eye.length() - 1.0) * EARTH_M;
        assert!((alt - 5.0).abs() < 0.01, "{alt}");
        assert!(
            c.near * EARTH_M <= 1.0 && c.near > 0.0,
            "near {}",
            c.near * EARTH_M
        );
        // 10 degrees down to the west: a point 1 km west and about 176 m
        // below the eye is in the middle of the screen.
        let ahead = view.screen(
            SIZE,
            32.73,
            -117.19 - 1000.0 / (EARTH_M * (32.73f64).to_radians().cos()) * 180.0 / PI,
            5.0 - 176.3,
        );
        let [x, y] = ahead.unwrap_or([0.0; 2]);
        assert!(
            (x - 800.0).abs() < 3.0 && (y - 500.0).abs() < 3.0,
            "{x},{y}"
        );
        // Lifts scale with the height, not the orbit distance.
        assert!(view.view_distance() * EARTH_M < 10.0);
        view.set_local(None);
        view.step(view.local_s * 2.0);
        assert!(view.local.is_none());
        assert!(
            (view.camera().eye - orbit.eye).length() < 1e-9,
            "back to the orbit camera"
        );
    }

    /// On a map, a local camera centres the map on its point.
    #[test]
    fn local_camera_centres_a_map() {
        let mut view = ProjView::new(Side::new(Projection::Mercator, 0.0, 0.0));
        view.set_local(Some(LocalCam::new(32.72, -117.16, 10000.0, 0.0, 0.0)));
        view.step(1.0);
        let px = view.screen(SIZE, 32.72, -117.16, 0.0).unwrap_or_default();
        assert!(
            (px[0] - 800.0).abs() < 1.0 && (px[1] - 500.0).abs() < 1.0,
            "{px:?}"
        );
    }

    /// A morph out of Goode's map closes its gaps by halfway: points
    /// either side of a lobe's edge then sit together, and both show.
    #[test]
    fn goode_closes_its_gaps_in_a_morph() {
        let mut view = ProjView::new(Side::new(Projection::Goode, 0.0, 0.0));
        let apart = |v: &ProjView| {
            let a = v.screen(SIZE, -30.0, -20.05, 0.0);
            let b = v.screen(SIZE, -30.0, -19.95, 0.0);
            a.zip(b)
                .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt())
        };
        assert!(apart(&view).unwrap_or(0.0) > 20.0, "interrupted at rest");
        view.set_projection(Projection::Mercator, SIZE, Some((0.0, 0.0)));
        view.step(view.morph_s * 0.6);
        let d = apart(&view);
        assert!(d.is_some_and(|d| d < 2.0), "{d:?}");
    }
}

#[cfg(test)]
mod chase_tests {
    use super::*;

    /// Behind a plane from the runway to the cruise, the ground under the
    /// screen's middle is found (the whole-globe grid alone missed it), and
    /// lies ahead of the plane along its heading.
    #[test]
    fn the_ground_is_picked_in_a_chase_view() {
        for alt in [10.0, 300.0, 3000.0, 10_000.0] {
            let mut v = ProjView::new(Side::new(Projection::Globe, 32.7, -117.2));
            v.a.zoom = 9.0;
            v.b = v.a;
            v.set_local(Some(LocalCam::chase(32.7, -117.2, alt, 90.0, 170.0, 47.0)));
            v.local_mix = 1.0;
            let found = v.pick([1280, 800], [640.0, 400.0]);
            let Some((lat, lon)) = found else {
                panic!("at {alt} m: nothing under the middle");
            };
            assert!(
                (lat - 32.7).abs() < 0.01 && lon > -117.2,
                "at {alt} m: {lat}, {lon}"
            );
        }
    }
}
