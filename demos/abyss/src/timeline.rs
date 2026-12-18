//! The demo as scenes on the music's bars: what each one shows, where
//! its camera goes, how deep it is, and the text and HUD over it.

use crate::gfx::{FrameDesc, Kind, Params, SimU};
use crate::music as audio;
use crate::ocean::{self, Ocean};
use engine::clock::Clock;
use engine::gfx::{PostU, Stage, View};
use engine::hud::Hud;
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space};
use glam::{DVec3, Vec3};

/// What a scene builds each frame: its camera (in the scene's units, see
/// [`space`]) and the parameters its shaders read beside it.
#[derive(Default)]
struct Shot {
    eye: Vec3,
    target: Vec3,
    /// Vertical field of view, degrees.
    fov: f32,
    near: f32,
    far: f32,
    /// Depth below the surface (m) shown on the HUD.
    depth: f32,
    /// The site whose temperature and position the HUD shows.
    site: usize,
    /// The Sun's direction in the scene's space, and its strength.
    sun: [f32; 4],
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
    site_u: [f32; 4],
    site2: [f32; 4],
    layers: [f32; 4],
    e: [f32; 4],
    f: [f32; 4],
    g: [f32; 4],
    hud: f32,
    sim: SimU,
    /// Underwater wobble in the composite.
    wobble: f32,
    /// Lens flare from the sun, if it is in view.
    flare: bool,
}

pub struct Ctx<'a> {
    /// Seconds since the scene began, and progress 0..1.
    local: f32,
    u: f32,
    t: f32,
    pulse: audio::Pulse,
    ocean: &'a Ocean,
}

struct Scene {
    bar: f32,
    bars: f32,
    kind: Kind,
    act: u8,
    title: &'static str,
    sub: &'static str,
    code: &'static str,
    wipe: bool,
    shot: fn(&Ctx, f32) -> Shot,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn dir(lat: f32, lon: f32) -> Vec3 {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    Vec3::new(la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos())
}

const SUN: [f32; 4] = [0.35, 0.42, -0.84, 1.0];

const GREETINGS: &str = "GREETINGS TO JACQUES PICCARD AND DON WALSH, JAMES CAMERON, VICTOR VESCOVO, WILLIAM BEEBE, \
MARIE THARP AND BRUCE HEEZEN, THE ALVIN CREW OF 1977, THE ARGO FLOATS, GEBCO, NOAA, IFREMER ... \
AND EVERYTHING THAT GLOWS DOWN THERE IN THE DARK  ***  ";

// ---------------------------------------------------------------- scenes

/// Depth in metres along a scene from `a` to `b`, eased.
fn sink(c: &Ctx, a: f32, b: f32) -> f32 {
    lerp(a, b, smooth(0.0, 1.0, c.u))
}

fn surface_base(depth_floor: f32, waves: f32, rays: f32, caustics: f32) -> Shot {
    Shot {
        fov: 55.0,
        near: 0.05,
        far: 6000.0,
        sun: SUN,
        a: [depth_floor, waves, rays, caustics],
        b: [0.35, 0.0, 0.0, 0.0],
        site: ocean::TRENCH,
        ..Shot::default()
    }
}

/// The title over the swell.
fn title(c: &Ctx, _aspect: f32) -> Shot {
    let mut s = surface_base(30.0, 1.0, 0.0, 0.0);
    let z = -c.local * 3.0;
    s.eye = Vec3::new(0.0, 3.2 + (c.t * 0.7).sin() * 0.25, z);
    s.target = s.eye + Vec3::new(0.25, -0.03 + 0.02 * (c.t * 0.5).sin(), -1.0);
    s.layers = [0.0, 0.0, 0.0, smooth(0.3, 5.0, c.local) * (1.0 - smooth(14.0, 15.8, c.local))];
    s.flare = true;
    s
}

/// Through the surface.
fn breach(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let mut s = surface_base(14.0, 1.0, 1.0, 1.0);
    let down = smooth(0.0, 2.6, l);
    let y = lerp(1.6, -4.5, down) - smooth(6.0, 16.0, l) * 3.0;
    let z = -48.0 - l * 2.2;
    s.eye = Vec3::new(1.0, y, z);
    // Level at the line, then look up into Snell's window, then down to the sand.
    let up = smooth(5.0, 8.0, l) * (1.0 - smooth(10.5, 13.0, l));
    let pitch = lerp(-0.12 - down * 0.15, 1.1, up) - smooth(12.0, 15.0, l) * 0.3;
    s.target = s.eye + Vec3::new(0.35 * up, pitch, -1.0);
    s.depth = (-y).max(0.0);
    s.layers = [smooth(1.0, 3.0, l) * 0.35, 0.3, 0.0, 0.0];
    s.b[1] = 1.0 - smooth(1.5, 6.0, l);
    s.d = [0.12, 0.0, 0.0, 0.0];
    s.sim = SimU {
        a: [0.0, 0.0, c.pulse.kick, 0.0],
        centre: [8.0, -8.0, z - 24.0, 7.0],
        b: [1.5, c.pulse.pluck, c.pulse.crash, 0.0],
        threat: [0.0; 4],
    };
    s.wobble = smooth(1.0, 2.0, l) * 0.6;
    s.hud = smooth(2.0, 3.5, l);
    s.flare = y > 0.0;
    s
}

/// The sunlit zone: open blue, a school, rays fading with depth.
fn sunlit(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let depth = sink(c, 8.0, 190.0);
    let mut s = surface_base(1000.0, 1.0, 1.0 - smooth(0.4, 1.0, c.u) * 0.6, 0.0);
    let z = -90.0 - l * 3.0;
    s.eye = Vec3::new((l * 0.2).sin() * 3.0, -depth, z);
    // Up first, into the shafts and the school against the light; then
    // level, as the light goes.
    let look_up = lerp(1.1, 0.7, smooth(0.25, 0.7, c.u));
    s.target = s.eye + Vec3::new(0.2 * (l * 0.15).cos(), look_up, -1.0);
    s.depth = depth;
    s.layers = [0.7, 0.35, 0.0, 0.0];
    s.d = [0.14, 0.0, 0.0, 0.0];
    let orbit = l * 0.35;
    s.sim = SimU {
        a: [0.0, 0.0, c.pulse.kick, 0.0],
        centre: [orbit.sin() * 6.0, -depth + 9.0 * (1.0 - smooth(0.25, 0.7, c.u)) + orbit.cos() * 2.0, z - 20.0, 9.0 + 2.0 * c.pulse.crash],
        b: [2.5, c.pulse.pluck, c.pulse.crash, 0.0],
        threat: [0.0; 4],
    };
    s.wobble = 0.35;
    s.hud = 1.0;
    // The second half: a sperm whale crosses in front, nose down, diving.
    // (Sperm whales dive from the surface to 1000 m and more to hunt.)
    let w = (l - 5.0) / 11.5;
    if (0.0..=1.0).contains(&w) {
        let fwd = (s.target - s.eye).normalize_or_zero();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let upv = right.cross(fwd);
        let path = |w: f32| s.eye + fwd * lerp(19.0, 15.0, w) + right * lerp(22.0, -20.0, w) + upv * lerp(3.0, -1.0, w) + Vec3::Y * lerp(0.0, -6.0, w * w);
        let at = path(w);
        let heading = (path(w + 0.01) - at).normalize_or_zero();
        s.e = [at.x, at.y, at.z, smooth(0.0, 0.08, w) * (1.0 - smooth(0.92, 1.0, w))];
        // A tail beat every three seconds or so.
        s.f = [heading.x, heading.y, heading.z, l * 2.1];
        s.sim.threat = [at.x, at.y, at.z, 14.0 * s.e[3]];
    }
    s
}

/// The ocean from orbit: sea-surface temperature and the Argo floats.
fn globe(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let lon = lerp(-40.0, 150.0, smooth(0.0, 1.0, c.u));
    let lat = 18.0 + 6.0 * (l * 0.3).sin();
    let dist = lerp(3.6, 2.6, smooth(0.0, 1.0, c.u));
    let d = dir(lat, lon);
    let [t0, t1] = [&ocean::SITES[ocean::RIDGE], &ocean::SITES[ocean::TRENCH]];
    Shot {
        eye: d * dist,
        target: Vec3::new(0.0, 0.0, 0.0) + Vec3::Y * 0.05,
        fov: 35.0,
        near: 0.01,
        far: 100.0,
        depth: 0.0,
        site: ocean::TRENCH,
        sun: SUN,
        a: [smooth(0.0, 2.0, l), smooth(2.0, 5.0, l), 0.0, 0.0],
        c: [t0.lat, t0.lon, smooth(4.0, 6.0, l), 0.0],
        d: [t1.lat, t1.lon, smooth(10.0, 12.0, l), 0.0],
        layers: [0.0, 0.0, smooth(2.0, 5.0, l), 0.0],
        hud: 0.0,
        ..Shot::default()
    }
}

fn deep_base(depth: f32) -> Shot {
    Shot {
        fov: 60.0,
        near: 0.05,
        far: 2000.0,
        depth,
        site: ocean::TRENCH,
        hud: 1.0,
        wobble: 0.2,
        ..Shot::default()
    }
}

/// The twilight zone: the last blue fades, the first lights.
fn twilight(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let depth = sink(c, 200.0, 1000.0);
    let mut s = deep_base(depth);
    s.eye = Vec3::new(0.0, -depth, -l * 1.6);
    s.target = s.eye + Vec3::new(0.3 * (l * 0.2).sin(), 0.15 - 0.3 * c.u, -1.0);
    // a: residual daylight, jellyfish, swarm glow, midnight.
    s.a = [ocean::light(depth).powf(0.12), smooth(3.0, 8.0, l), smooth(0.5, 1.0, c.u) * 0.5, 0.0];
    s.layers = [1.0, 0.0, 0.0, 0.0];
    s
}

/// The midnight zone: a swarm of light that answers the music.
fn midnight(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let depth = sink(c, 1000.0, 3000.0);
    let mut s = deep_base(depth);
    let z = -l * 1.2;
    let yaw = l * 0.12;
    s.eye = Vec3::new(yaw.sin() * 3.0, -depth, z);
    s.target = s.eye + Vec3::new(yaw.sin() * 0.6, -0.05, -1.0);
    s.a = [0.0, 1.0, 1.0, 1.0];
    s.layers = [0.8, 1.0, 0.0, 0.0];
    let centre = [s.eye.x + (l * 0.5).sin() * 3.0, -depth + (l * 0.3).cos(), z - 22.0];
    s.c = [centre[0], centre[1], centre[2], 0.0];
    s.sim = SimU {
        a: [0.0, 1.0, c.pulse.kick, 0.0],
        centre: [centre[0], centre[1], centre[2], 8.0 + 3.0 * c.pulse.crash],
        b: [smooth(6.0, 10.0, l), c.pulse.pluck, c.pulse.crash, 0.0],
        threat: [0.0; 4],
    };
    s
}

/// A site's seafloor: Bathy uniforms for `site` with vertical exaggeration
/// `exag`, origin at its point of interest or its deepest point.
fn bathy_base(c: &Ctx, site: usize, exag: f32, deepest: bool) -> Shot {
    let o = c.ocean.sites.get(site);
    let origin = o.map(|s| if deepest { s.deepest } else { s.poi }).unwrap_or([0.0; 2]);
    let kpp = o.map(|s| s.km_per_px).unwrap_or(0.6);
    Shot {
        fov: 55.0,
        near: 0.003,
        far: 600.0,
        site,
        site_u: [site as f32, kpp, origin[0], origin[1]],
        site2: [exag, 0.001, 0.0, 0.0],
        g: [1.0, 0.0, 0.0, 0.0],
        hud: 1.0,
        ..Shot::default()
    }
}

/// A camera's depth (m) from its height in a bathy scene.
fn bathy_depth(s: &Shot) -> f32 {
    (-s.eye.y / s.site2[0].max(0.01) * 1000.0).max(0.0)
}

/// The seafloor's height in a bathy scene's units under `xz` (km from the
/// scene's origin), bilinear like the shader's.
fn floor_at(c: &Ctx, s: &Shot, xz: [f32; 2]) -> f32 {
    let Some(site) = c.ocean.sites.get(s.site) else {
        return -30.0;
    };
    let px = [s.site_u[2] + xz[0] / s.site_u[1] - 0.5, s.site_u[3] + xz[1] / s.site_u[1] - 0.5];
    let (x0, y0) = (px[0].floor(), px[1].floor());
    let (fx, fy) = (px[0] - x0, px[1] - y0);
    let at = |dx: f32, dy: f32| sample_site(site, [x0 + dx, y0 + dy]);
    let km = (at(0.0, 0.0) * (1.0 - fx) + at(1.0, 0.0) * fx) * (1.0 - fy) + (at(0.0, 1.0) * (1.0 - fx) + at(1.0, 1.0) * fx) * fy;
    km * s.site2[0]
}

/// Keeps a bathy camera at least `clear` (scene units) over the floor, and
/// over everything a little ahead of it.
fn above_floor(c: &Ctx, s: &mut Shot, clear: f32) {
    let ahead = (s.target - s.eye).normalize_or_zero();
    let mut lowest = s.eye.y;
    for k in 0..4 {
        let p = s.eye + ahead * (k as f32 * 0.6);
        lowest = lowest.max(floor_at(c, s, [p.x, p.z]) + clear);
    }
    let lift = lowest - s.eye.y;
    s.eye.y += lift;
    s.target.y += lift;
}

/// The Mid-Atlantic Ridge by multibeam sonar: a survey ship steams up the
/// rift valley towards TAG, pinging on every beat; each ping maps a
/// stripe across its track, so the valley is drawn in behind it.
fn ridge(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let exag = 3.0;
    let mut s = bathy_base(c, ocean::RIDGE, exag, false);
    // North up the rift valley towards TAG (the scene's origin).
    let axis = Vec3::new(0.40, 0.0, -0.92).normalize();
    let side = Vec3::new(0.92, 0.0, 0.40);
    let ship = lerp(-30.0, 3.0, c.u);
    let along = ship - lerp(15.0, 9.0, smooth(0.0, 1.0, c.u));
    let p = axis * along + side * ((l * 0.21).sin() * 1.5 + 2.0);
    // High over the valley first, so the swath can be seen growing; then
    // down into it, towards the vents.
    let depth_km = lerp(1.2, 2.9, smooth(0.15, 1.0, c.u));
    s.eye = Vec3::new(p.x, -depth_km * exag, p.z);
    let down = lerp(3.4, 1.6, smooth(0.0, 1.0, c.u));
    s.target = s.eye + axis * 6.0 - side * 0.8 + side * (l * 0.17).cos() * 0.8 - Vec3::Y * down;
    above_floor(c, &mut s, 0.6);
    s.depth = bathy_depth(&s);
    // a: sonar, contours, depth colouring, floodlights
    s.a = [1.0, 1.0, 1.0, 0.0];
    // b: singer, swath reveal, fan, sea level
    s.b = [0.0, 1.0, 1.0, 0.0];
    s.c = [1.8, 4.6, ship, -44.0];
    s.g = [1.0, 0.015, 0.0, 0.0];
    s.d = [axis.x, axis.z, 0.0, 0.0];
    s
}

/// Where the bathyscaphe touches down: just ahead of where the bottom
/// scene's camera starts, a little to its right (km from the deepest point).
const TRIESTE_XZ: [f32; 2] = [-0.27, 0.085];
/// Published: the Trieste left the surface at 08:23 on 23 January 1960 and
/// reached the bottom 4 h 47 min later, at a reported 10,916 m.
const TRIESTE_START_MIN: f32 = 8.0 * 60.0 + 23.0;
const TRIESTE_DESCENT_MIN: f32 = 4.0 * 60.0 + 47.0;
pub const TRIESTE_DEPTH_M: f32 = 10_916.0;

/// The Trieste's clock (minutes after midnight) at `depth_m` on its way
/// down, between the published start and touchdown at its average rate.
pub fn trieste_clock(depth_m: f32) -> f32 {
    TRIESTE_START_MIN + (depth_m / TRIESTE_DEPTH_M).clamp(0.0, 1.0) * TRIESTE_DESCENT_MIN
}

/// Its average rate of descent, metres a second.
pub fn trieste_rate() -> f32 {
    TRIESTE_DEPTH_M / (TRIESTE_DESCENT_MIN * 60.0)
}

/// Down the Mariana Trench to Challenger Deep, with the Trieste: first the
/// whole trench from above the sea with Everest stood on its floor for
/// scale; then down beside the bathyscaphe as it sinks, its clock running;
/// then its landing.
fn trench(c: &Ctx, _aspect: f32) -> Shot {
    let exag = 2.5;
    let mut s = bathy_base(c, ocean::TRENCH, exag, true);
    let axis = Vec3::new(0.944, 0.0, -0.33);
    let north = Vec3::new(-0.33, 0.0, -0.944);
    let sub_floor = floor_at(c, &s, TRIESTE_XZ);
    // The descent runs from u 0.28 to 0.94 at a steady rate, as the real
    // one did on average, slowing over the last stretch.
    let v = ((c.u - 0.28) / 0.66).clamp(0.0, 1.0);
    let frac = if v < 0.9 { v / 0.9 * 0.96 } else { 0.96 + 0.04 * smooth(0.9, 1.0, v) };
    let land_y = sub_floor + 0.012;
    let sub = Vec3::new(TRIESTE_XZ[0], lerp(-0.004, land_y, frac), TRIESTE_XZ[1]);
    let sub_depth = (-sub.y / exag * 1000.0).max(0.0);
    // The camera: a slow pass high over the sea, then a spiral down round
    // the bathyscaphe, closing in.
    let over = smooth(0.0, 0.28, c.u);
    let high = axis * lerp(-42.0, -24.0, over) + north * lerp(34.0, 20.0, over) + Vec3::Y * lerp(14.0, 4.0, over);
    let ang = 2.3 + frac * 2.6;
    let r = lerp(9.0, 0.045, frac.powf(0.45));
    let follow = sub + Vec3::new(ang.cos() * r, r * 0.55 + 0.004, ang.sin() * r);
    let blend = smooth(0.24, 0.34, c.u);
    s.eye = high.lerp(follow, blend);
    let high_look = Vec3::new(0.0, -14.0, 0.0);
    s.target = high_look.lerp(sub, smooth(0.22, 0.32, c.u));
    // Looking down at the bathyscaphe, only the floor under the camera
    // itself matters.
    s.eye.y = s.eye.y.max(floor_at(c, &s, [s.eye.x, s.eye.z]) + 0.01);
    s.depth = if blend > 0.5 { sub_depth } else { 0.0 };
    // a: sonar, contours, colour, floodlights; the ship pings over the deep.
    s.a = [1.0, 1.0, 1.0, 0.0];
    s.b = [0.0, 0.0, 1.0 - smooth(0.22, 0.3, c.u), 1.0 - smooth(0.3, 0.45, c.u)];
    s.c = [3.0, 11.0, 0.0, 0.0];
    s.d = [axis.x, axis.z, 0.0, 0.0];
    s.e = [sub.x, sub.y, sub.z, smooth(0.2, 0.3, c.u)];
    // f: lamps (on for the last part of the dive), Everest, the deep ruler.
    // Under the sea the chart dims and the dark closes in round the lamps.
    let under = smooth(0.3, 0.5, c.u);
    let landing = smooth(0.8, 0.95, c.u);
    s.g = [lerp(lerp(1.0, 0.35, under), 0.1, landing), under * 0.08 + landing * 0.2, landing, 0.0];
    s.f = [smooth(0.7, 0.8, c.u), smooth(0.04, 0.12, c.u) * (1.0 - smooth(0.3, 0.4, c.u)), smooth(0.02, 0.1, c.u) * (1.0 - smooth(0.3, 0.4, c.u)), 1.2];
    s.layers = [smooth(0.85, 1.0, c.u) * 0.5, 0.0, 0.0, 0.0];
    s
}

/// The bottom of the world, the Trieste beside it, and one light singing.
fn bottom(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let mut s = bathy_base(c, ocean::TRENCH, 2.5, true);
    let yaw = 1.25 + l * 0.025;
    let xz = Vec3::new(-0.4 + l * 0.008, 0.0, 0.1 - l * 0.003);
    s.eye = Vec3::new(xz.x, floor_at(c, &s, [xz.x, xz.z]) + 0.05, xz.z);
    s.target = s.eye + Vec3::new(yaw.sin(), -0.12, -yaw.cos());
    s.depth = bathy_depth(&s);
    s.a = [0.25, 0.3, 0.4, 0.45];
    s.b = [1.0, 0.0, 0.0, 0.0];
    s.c = [3.0, 11.0, 0.0, 0.0];
    let sub_y = floor_at(c, &s, TRIESTE_XZ) + 0.012;
    s.e = [TRIESTE_XZ[0], sub_y, TRIESTE_XZ[1], 1.0];
    s.f = [1.0, 0.0, 0.0, 0.0];
    s.g = [0.12, 0.3, 0.0, 0.0];
    s.layers = [0.4, 0.0, 0.0, 0.0];
    s.near = 0.0005;
    s
}

/// The outro: the light at the bottom, the credits.
fn outro(c: &Ctx, aspect: f32) -> Shot {
    let mut s = bottom(
        &Ctx {
            local: c.local + 16.0,
            u: 1.0,
            t: c.t,
            pulse: c.pulse,
            ocean: c.ocean,
        },
        aspect,
    );
    s.hud = 1.0 - smooth(0.0, 2.0, c.local);
    s
}

/// The black smokers of the TAG field.
fn vents(c: &Ctx, _aspect: f32) -> Shot {
    let l = c.local;
    let depth = vents_depth(c.ocean) as f32;
    // Metres around the main chimney; circle it, rising past its plume.
    let ang = 0.8 + l * 0.11;
    let r = lerp(11.0, 5.5, smooth(0.0, 1.0, c.u));
    let y = lerp(5.5, 11.0, smooth(0.2, 1.0, c.u)) + 0.4 * (l * 0.5).sin();
    let eye = Vec3::new(ang.sin() * r, y, ang.cos() * r);
    Shot {
        eye,
        target: Vec3::new(0.0, lerp(3.0, 10.0, smooth(0.2, 1.0, c.u)), 0.0),
        fov: 58.0,
        near: 0.02,
        far: 400.0,
        depth: depth - y,
        site: ocean::RIDGE,
        a: [1.0, 1.0, 1.0, 1.0],
        layers: [0.9, 1.0, 0.0, 0.0],
        sim: SimU {
            a: [0.0, 3.0, c.pulse.kick, 0.0],
            centre: [0.0; 4],
            b: [0.0, c.pulse.pluck, c.pulse.crash, 0.0],
            threat: [0.0; 4],
        },
        hud: 1.0,
        wobble: 0.5,
        ..Shot::default()
    }
}

/// The depth of the TAG mound's foot (m): the ridge's seafloor at TAG.
fn vents_depth(ocean: &Ocean) -> f64 {
    ocean.sites.get(ocean::RIDGE).map(|s| f64::from(-sample_site(s, s.poi)) * 1000.0).unwrap_or(3650.0)
}

fn sample_site(s: &ocean::Site, px: [f32; 2]) -> f32 {
    let (x, y) = (px[0].clamp(0.0, ocean::SITE_W as f32 - 1.0) as usize, px[1].clamp(0.0, ocean::SITE_H as f32 - 1.0) as usize);
    s.km.get(y * ocean::SITE_W + x).map(|v| crate::gfx::half_round(*v)).unwrap_or(-3.6)
}

const SCENES: &[Scene] = &[
    Scene {
        bar: 0.0,
        bars: 8.0,
        kind: Kind::Surface,
        act: 1,
        title: "",
        sub: "",
        code: "",
        wipe: false,
        shot: title,
    },
    Scene {
        bar: 8.0,
        bars: 8.0,
        kind: Kind::Surface,
        act: 1,
        title: "THE BREACH",
        sub: "THROUGH THE SURFACE AND INTO SNELL'S WINDOW",
        code: "I / SURFACE",
        wipe: false,
        shot: breach,
    },
    Scene {
        bar: 16.0,
        bars: 8.0,
        kind: Kind::Surface,
        act: 1,
        title: "SUNLIT ZONE",
        sub: "RED IS GONE IN TEN METRES, GREEN IN A HUNDRED",
        code: "I / 0 - 200 M",
        wipe: false,
        shot: sunlit,
    },
    Scene {
        bar: 24.0,
        bars: 8.0,
        kind: Kind::Globe,
        act: 2,
        title: "THE WARM SKIN",
        sub: "",
        code: "II / FROM ORBIT",
        wipe: true,
        shot: globe,
    },
    Scene {
        bar: 32.0,
        bars: 8.0,
        kind: Kind::Deep,
        act: 2,
        title: "TWILIGHT ZONE",
        sub: "THE LAST BLUE LIGHT, AND THE FIRST LIVING ONES",
        code: "II / 200 - 1000 M",
        wipe: true,
        shot: twilight,
    },
    Scene {
        bar: 40.0,
        bars: 8.0,
        kind: Kind::Deep,
        act: 2,
        title: "MIDNIGHT ZONE",
        sub: "NO SUNLIGHT EVER. ONLY WHAT MAKES ITS OWN",
        code: "II / 1000 - 3000 M",
        wipe: false,
        shot: midnight,
    },
    Scene {
        bar: 48.0,
        bars: 12.0,
        kind: Kind::Bathy,
        act: 3,
        title: "THE RIDGE",
        sub: "WHERE THE ATLANTIC IS BORN, 2.5 CM A YEAR",
        code: "III / MULTIBEAM SONAR",
        wipe: true,
        shot: ridge,
    },
    Scene {
        bar: 60.0,
        bars: 12.0,
        kind: Kind::Vents,
        act: 3,
        title: "BLACK SMOKERS",
        sub: "WATER AT 360 C THAT CANNOT BOIL",
        code: "III / TAG HYDROTHERMAL FIELD",
        wipe: true,
        shot: vents,
    },
    Scene {
        bar: 72.0,
        bars: 16.0,
        kind: Kind::Bathy,
        act: 4,
        title: "THE TRENCH",
        sub: "THE PACIFIC PLATE DIVES UNDER THE MARIANA PLATE",
        code: "IV / HADAL ZONE",
        wipe: true,
        shot: trench,
    },
    Scene {
        bar: 88.0,
        bars: 8.0,
        kind: Kind::Bathy,
        act: 4,
        title: "CHALLENGER DEEP",
        sub: "THE BOTTOM OF THE WORLD",
        code: "IV / DEEPEST KNOWN POINT",
        wipe: false,
        shot: bottom,
    },
    Scene {
        bar: 96.0,
        bars: 8.0,
        kind: Kind::Bathy,
        act: 4,
        title: "",
        sub: "",
        code: "",
        wipe: false,
        shot: outro,
    },
];

/// Scenes' start times (seconds), for skipping.
pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| f64::from(s.bar) * audio::BAR_SECONDS).collect()
}

pub fn length() -> f64 {
    audio::SONG_BARS * audio::BAR_SECONDS
}

fn scene_at(bar: f32) -> Option<(usize, &'static Scene)> {
    let i = SCENES.iter().rposition(|s| s.bar <= bar).unwrap_or(0);
    SCENES.get(i).map(|s| (i, s))
}

/// The sea surface over a site.
fn sea(site: usize) -> Geodetic {
    let (lat, lon) = ocean::SITES.get(site).map(|d| (f64::from(d.lat), f64::from(d.lon))).unwrap_or((0.0, 0.0));
    Geodetic::new(lat, lon, 0.0)
}

/// The space a kind of scene is drawn in: metres round the sea surface
/// over its site (the surface, the open water), metres round the vents'
/// mound, the globe's Earth radii, or a seafloor chart's own units round
/// the site at sea level (x and z in km, y in km times the vertical
/// exaggeration: not metres, see the report's engine wishes).
fn space(kind: Kind, site: usize, ocean: &Ocean) -> Space {
    match kind {
        Kind::Surface | Kind::Deep | Kind::Bathy => Space::Local(sea(site)),
        Kind::Vents => Space::Local(Geodetic { alt_m: -vents_depth(ocean), ..sea(ocean::RIDGE) }),
        Kind::Globe => Space::Globe,
    }
}

/// A shot's camera in `space`.
fn camera(s: &Shot, space: Space) -> Camera {
    // Looking (nearly) straight up or down, the screen's up is north.
    let up = if (s.target - s.eye).normalize_or_zero().y.abs() > 0.98 { DVec3::Z } else { DVec3::Y };
    Camera::look(space, s.eye.as_dvec3(), s.target.as_dvec3(), up, f64::from(s.fov), f64::from(s.near.max(1e-5)), Some(f64::from(s.far.max(1.0))))
}

/// The shot's parameters beside the engine's view: `scene` is (seconds
/// into the scene, progress, act, swarm mode).
fn params(s: &Shot, scene: [f32; 4], pulse: &audio::Pulse, t: f32) -> Params {
    // The melody's last eight notes: (seconds since, MIDI), newest first;
    // unused pairs lie far in the past.
    let mut flat = [0.0f32; 16];
    for (i, pair) in flat.chunks_mut(2).enumerate() {
        if let [age, _] = pair {
            *age = 99.0 + i as f32;
        }
    }
    for (pair, (at, midi)) in flat.chunks_mut(2).zip(audio::lead_notes(f64::from(t) - 12.0, f64::from(t)).iter().rev()) {
        if let [age, m] = pair {
            *age = t - *at as f32;
            *m = *midi;
        }
    }
    Params {
        hits: [s.depth, 0.0, pulse.kick, pulse.snare],
        pulse: [pulse.crash, pulse.lead, pulse.ping_age, pulse.pluck],
        scene,
        a: s.a,
        b: s.b,
        c: s.c,
        d: s.d,
        site: s.site_u,
        site2: [s.site2[0], s.site2[1], 0.0, 0.0],
        layers: s.layers,
        hud: [s.hud, s.depth, 0.0, 0.0],
        e: s.e,
        f: s.f,
        g: s.g,
        notes: bytemuck::cast(flat),
    }
}

/// The engine's stage for `cam` at `clock`, lit by the shot's sun.
fn stage(s: &Shot, cam: Camera, clock: Clock) -> Stage {
    let sun = Vec3::new(s.sun[0], s.sun[1], s.sun[2]).as_dvec3();
    Stage {
        clock,
        sun: (Stage::sun_from(cam.space, sun), s.sun[3]),
        views: vec![View::full(cam)],
    }
}

/// The sun's place on screen (uv) and how much flare, if it is in view.
fn flare(s: &Shot, cam: &Camera, aspect: f32) -> Option<[f32; 3]> {
    let sun = Vec3::new(s.sun[0], s.sun[1], s.sun[2]).normalize_or_zero();
    let clip = cam.view_proj(f64::from(aspect)) * (s.eye + sun * 1000.0).extend(1.0);
    if clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    let fade = 1.0 - smooth(0.9, 1.4, ndc.x.abs().max(ndc.y.abs()));
    (fade > 0.0).then_some([ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, fade * 0.8])
}

/// The shot's swarm, switched off when no swarm is shown; its mode goes to
/// the shaders too.
fn swarm_of(s: &Shot) -> SimU {
    let mut sim = s.sim;
    if s.layers[1] <= 0.0 {
        sim.a[1] = 2.0;
    }
    sim
}

/// Everything to draw at `clock` into a `size` frame.
pub fn frame(clock: Clock, size: [u32; 2], ocean: &Ocean, levels: &Levels) -> FrameDesc {
    let t = clock.t;
    let tf = t as f32;
    let bar = (t / audio::BAR_SECONDS) as f32;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let aspect = w / h;
    let Some((index, scene)) = scene_at(bar) else {
        return FrameDesc {
            kind: Kind::Deep,
            stage: Stage { clock, ..Stage::default() },
            params: Params::default(),
            sim: SimU::default(),
            glyphs: Vec::new(),
            post: PostU::default(),
        };
    };
    let start = scene.bar * audio::BAR_SECONDS as f32;
    let dur = scene.bars * audio::BAR_SECONDS as f32;
    let local = tf - start;
    let pulse = audio::pulse(t);
    let c = Ctx {
        local,
        u: (local / dur).clamp(0.0, 1.0),
        t: tf,
        pulse,
        ocean,
    };
    let shot = (scene.shot)(&c, aspect);
    let cam = camera(&shot, space(scene.kind, shot.site, ocean));
    let sim = swarm_of(&shot);
    let params = params(&shot, [local, c.u, f32::from(scene.act), sim.a[1]], &pulse, tf);

    let mut glyphs = Vec::new();
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit: h / 1080.0,
        t: tf,
        w,
        h,
    };
    let mut post = PostU {
        a: [1.0, 0.0, 0.05 + pulse.kick * 0.25, 0.0],
        b: [tf, 0.35, 0.8, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, shot.wobble],
        d: [0.0; 4],
    };
    // Hits: snares tear the picture a little, crashes flash it.
    post.c[2] += pulse.snare * 0.08;
    post.a[1] += pulse.crash * 0.08;
    if index == 1 {
        // The breach: a white flash and a tear as the lens goes under.
        let k = (-(local - 1.2).abs() * 6.0).exp();
        post.a[1] += k * 0.35;
        post.c[2] += k * 0.6;
    }

    // Text.
    let text_alpha = (local / 0.3).min(1.0) * ((dur - local) / 0.4).clamp(0.0, 1.0);
    match index {
        0 => intro_text(&mut hud, &c),
        i if i + 1 == SCENES.len() => {
            outro_text(&mut hud, &c, ocean);
            hud.scroller(GREETINGS, hud.h * 0.88, 4.0, start + 3.0, 230.0, abyssal);
        }
        _ => scene_text(&mut hud, scene, start, text_alpha, index),
    }
    if scene.kind == Kind::Globe {
        globe_text(&mut hud, &c, ocean, text_alpha);
    } else if shot.hud > 0.0 {
        readout(&mut hud, &shot, &c, ocean, shot.hud * text_alpha.max(0.5));
        gauge_labels(&mut hud, shot.hud);
        if scene.kind == Kind::Surface && index == 2 {
            colour_left(&mut hud, shot.depth, text_alpha);
        }
        if scene.kind == Kind::Bathy && shot.e[3] > 0.0 {
            trieste_text(&mut hud, &shot, text_alpha.max(0.5) * shot.e[3]);
        }
        if scene.kind == Kind::Bathy && (shot.f[1] > 0.0 || shot.f[2] > 0.0) {
            ruler_labels(&mut hud, &shot, &c, &cam, aspect);
        }
    }
    if index > 0 && index + 1 < SCENES.len() {
        hud.spectrum(levels, text_alpha.max(0.4), 110.0, glow);
    }

    if scene.wipe && local < 1.2 {
        post.d[0] = smooth(0.0, 1.2, local).max(0.001);
    }
    if shot.flare
        && let Some(f) = flare(&shot, &cam, aspect)
    {
        post.d[1] = f[0];
        post.d[2] = f[1];
        post.d[3] = f[2];
    }
    // The music drives the glow: the low bands swell the bloom.
    let bass = levels.iter().take(3).sum::<f32>() / 3.0;
    post.b[2] += bass * 0.3;
    if index == 0 {
        // Under the logo the sky's glare would wash out its dark halo.
        post.b[2] *= 0.5;
    }

    // Fades.
    let total = length() as f32;
    let fade_in = (tf / 2.5).min(1.0);
    let fade_out = ((total - tf) / 4.0).clamp(0.0, 1.0);
    post.a[0] = fade_in * fade_out;
    if pulse.breath {
        post.a[0] *= 0.3;
        post.c[2] = post.c[2].max(0.4);
    }
    FrameDesc {
        kind: scene.kind,
        stage: stage(&shot, cam, clock),
        params,
        sim,
        glyphs,
        post,
    }
}

// ---------------------------------------------------------------- text

/// From abyssal blue to bioluminescent cyan and green, by hue 0..1.
fn abyssal(hue: f32) -> [f32; 3] {
    let c = |shift: f32| 0.5 + 0.5 * (std::f32::consts::TAU * (hue - shift)).cos();
    [0.2 + 0.6 * c(0.0), 0.9 + 0.8 * c(0.33), 1.2 + 0.6 * c(0.67)]
}

/// The analyser's blocks, deep blue to glowing cyan.
fn glow(f: f32) -> [f32; 3] {
    [0.2 + 0.5 * f, 0.8 + 0.8 * f, 1.4 - 0.4 * f]
}

fn intro_text(hud: &mut Hud, c: &Ctx) {
    let a = ((c.local - 1.2) / 0.5).clamp(0.0, 1.0) * ((15.0 - c.local) / 0.6).clamp(0.0, 1.0);
    let y = hud.h * 0.5 + 150.0 * hud.unit;
    let lines = ["A DESCENT IN FOUR ACTS", "FROM THE SUNLIT SWELL TO THE BOTTOM OF THE MARIANA TRENCH"];
    for (i, l) in lines.iter().enumerate() {
        let lw = hud.width(l, 3.0);
        hud.text_at(
            l,
            (hud.w - lw) * 0.5,
            y + i as f32 * 36.0 * hud.unit,
            3.0,
            [1.3, 1.4, 1.5, a],
            hud.t - c.local + 3.0 + i as f32 * 0.9,
            1.0,
        );
    }
}

/// Stack-allocated text buffer for zero-allocation per-frame HUD formatting.
struct Line {
    buf: [u8; 128],
    len: usize,
}

impl Line {
    fn new() -> Self {
        Self { buf: [0; 128], len: 0 }
    }

    fn fmt(&mut self, args: std::fmt::Arguments<'_>) -> &str {
        use std::fmt::Write as _;
        self.len = 0;
        let _ = self.write_fmt(args);
        self.buf.get(..self.len).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("")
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

/// Formats `12345.0` as `"12,345"` without allocating.
struct Grouped(f32);

impl std::fmt::Display for Grouped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut n = self.0.round().max(0.0) as u64;
        let mut digits = [b'0'; 20];
        let mut len = 0usize;
        if n == 0 {
            return f.write_str("0");
        }
        while n > 0 {
            if let Some(slot) = digits.get_mut(len) {
                *slot = b'0' + (n % 10) as u8;
                len += 1;
            }
            n /= 10;
        }
        for i in (0..len).rev() {
            if i + 1 < len && (i + 1).is_multiple_of(3) {
                f.write_str(",")?;
            }
            if let Some(&b) = digits.get(i) {
                write!(f, "{}", b as char)?;
            }
        }
        Ok(())
    }
}

struct Lat(f32);
impl std::fmt::Display for Lat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:05.2}{}", self.0.abs(), if self.0 >= 0.0 { 'N' } else { 'S' })
    }
}

struct Lon(f32);
impl std::fmt::Display for Lon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:06.2}{}", self.0.abs(), if self.0 >= 0.0 { 'E' } else { 'W' })
    }
}

/// Light as a power of ten.
struct Light(f32);
impl std::fmt::Display for Light {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 >= 0.01 {
            write!(f, "{:.1}%", self.0 * 100.0)
        } else if self.0 <= 1e-30 {
            f.write_str("NONE")
        } else {
            write!(f, "1E{}", self.0.log10().floor() as i32)
        }
    }
}

fn outro_text(hud: &mut Hud, c: &Ctx, ocean: &Ocean) {
    let a = ((c.local - 0.5) / 0.6).clamp(0.0, 1.0);
    let deepest = ocean.sites.get(ocean::TRENCH).map(|s| s.deepest_m).unwrap_or(0.0);
    let mut deep_line = Line::new();
    let deep_str = deep_line.fmt(format_args!(
        "DEEPEST SAMPLE IN THE DATA {} M. MEASURED BY SONAR AND SUB: ABOUT 10,935 M",
        Grouped(deepest)
    ));
    let lines: [(&str, f32, [f32; 4]); 6] = [
        ("ABYSS", 9.0, [1.2, 1.7, 2.0, a]),
        ("CODE  SHADERS  SYNTH  IN RUST  /  WGPU  WINIT  GAMETA AUDIO", 2.2, [1.1, 1.2, 1.3, a]),
        ("BATHYMETRY  AWS TERRAIN TILES (GEBCO  ETOPO  SRTM15+)", 1.8, [0.8, 0.95, 1.1, a]),
        ("SST  NOAA OISST V2.1   FLOATS AND PROFILES  ARGO GDAC (CC BY 4.0)", 1.8, [0.8, 0.95, 1.1, a]),
        (deep_str, 1.8, [0.8, 0.95, 1.1, a]),
        ("NOBODY HAS SEEN MOST OF IT.", 2.6, [1.5, 1.2, 0.6, a]),
    ];
    let mut y = hud.h * 0.3;
    for (i, &(l, size, col)) in lines.iter().enumerate() {
        let lw = hud.width(l, size);
        hud.text_at(l, (hud.w - lw) * 0.5, y, size, col, hud.t - c.local + 0.6 + i as f32 * 0.8, 1.2);
        y += (size * 7.0 + 26.0) * hud.unit;
    }
}

fn scene_text(hud: &mut Hud, scene: &Scene, start: f32, alpha: f32, index: usize) {
    let u = hud.unit;
    let x = 60.0 * u;
    let base = hud.h - 150.0 * u;
    hud.text_at(scene.title, x, base, 7.0, [1.4, 1.6, 1.75, alpha], start + 0.15, 1.4);
    hud.text_at(scene.sub, x, base + 70.0 * u, 2.4, [0.85, 1.1, 1.3, alpha * 0.9], start + 0.5, 0.8);
    hud.text_at(scene.code, x, 50.0 * u, 3.0, [0.5, 1.3, 1.5, alpha], start + 0.3, 1.0);
    let mut line = Line::new();
    let n = line.fmt(format_args!("{:02}/{:02}", index, SCENES.len() - 2));
    let nw = hud.width(n, 2.4);
    hud.text_at(n, hud.w - nw - 60.0 * u, hud.h - 80.0 * u, 2.4, [0.8, 0.85, 0.9, alpha], start, 0.6);
}

fn readout(hud: &mut Hud, shot: &Shot, c: &Ctx, ocean: &Ocean, alpha: f32) {
    let u = hud.unit;
    let def = ocean::SITES.get(shot.site);
    let (lat, lon) = def.map(|d| (d.lat, d.lon)).unwrap_or((0.0, 0.0));
    let (temp, measured) = ocean.sites.get(shot.site).map(|s| s.temperature(shot.depth)).unwrap_or((0.0, false));
    let mut line = Line::new();
    let mut y = 50.0 * u;
    let mut draw = |s: &str| {
        let lw = hud.width(s, 2.0);
        hud.text_at(s, hud.w - lw - 110.0 * u, y, 2.0, [0.6, 1.1, 1.3, alpha * 0.9], 0.0, 0.6);
        y += 22.0 * u;
    };
    draw(line.fmt(format_args!("DEPTH {} M", Grouped(shot.depth))));
    draw(line.fmt(format_args!("PRESSURE {:.1} BAR", ocean::pressure_bar(shot.depth, lat))));
    draw(line.fmt(format_args!("TEMP {:.1} C {}", temp, if measured { "ARGO" } else { "EST" })));
    draw(line.fmt(format_args!("SUNLIGHT {}", Light(ocean::light(shot.depth)))));
    draw(line.fmt(format_args!("{} {}", Lat(lat), Lon(lon))));
    draw(line.fmt(format_args!("T+{:06.2}", c.t)));
}

/// The ocean's zones beside the depth gauge (drawn by hud.wgsl, its scale
/// kept in step with `gauge_y` there).
fn gauge_labels(hud: &mut Hud, alpha: f32) {
    let u = hud.unit;
    let zones = [
        (0.0, "SUNLIT"),
        (200.0, "TWILIGHT"),
        (1000.0, "MIDNIGHT"),
        (4000.0, "ABYSSAL"),
        (6000.0, "HADAL"),
        (11000.0, "11 KM"),
    ];
    for (d, name) in zones {
        let y = gauge_y(d) * hud.h;
        let lw = hud.width(name, 1.4);
        hud.text_at(name, hud.w - 62.0 * u - lw, y - 4.0 * u, 1.4, [0.4, 0.8, 1.0, alpha * 0.7], 0.0, 0.4);
    }
}

/// Where depth `d` (m) sits on the gauge, as a fraction of the screen
/// height: a square-root scale so the thin bright zones get room.
pub fn gauge_y(d: f32) -> f32 {
    0.22 + 0.56 * (d.max(0.0) / 11000.0).sqrt()
}

/// Where world point `p` lands on screen, in pixels, if in front.
fn project(cam: &Camera, aspect: f32, p: Vec3, w: f32, h: f32) -> Option<[f32; 2]> {
    let clip = cam.view_proj(f64::from(aspect)) * p.extend(1.0);
    if clip.w <= 1e-4 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    (ndc.x.abs() < 1.1 && ndc.y.abs() < 1.1).then_some([(ndc.x * 0.5 + 0.5) * w, (0.5 - ndc.y * 0.5) * h])
}

/// The labels on the trench's rulers: sea level, the deepest point's depth
/// and Everest stood on the floor beside it.
fn ruler_labels(hud: &mut Hud, s: &Shot, c: &Ctx, cam: &Camera, aspect: f32) {
    let exag = s.site2[0];
    let dir = Vec3::new(s.d[0], 0.0, s.d[1]).normalize_or_zero();
    let across = Vec3::new(-dir.z, 0.0, dir.x);
    let origin = Vec3::new(s.d[2], 0.0, s.d[3]);
    let deep_floor = floor_at(c, s, [origin.x, origin.z]);
    let ev = origin + across * s.f[3];
    let ev_floor = floor_at(c, s, [ev.x, ev.z]);
    let deep_m = -deep_floor / exag * 1000.0;
    let (w, h, u) = (hud.w, hud.h, hud.unit);
    let mut deep_line = Line::new();
    let deep_str = deep_line.fmt(format_args!("{} M", Grouped(deep_m)));
    let labels = [
        (origin, "SEA LEVEL", s.f[2], [0.6, 1.3, 1.6]),
        (origin + Vec3::Y * deep_floor, deep_str, s.f[2], [0.6, 1.3, 1.6]),
        (ev + Vec3::Y * (ev_floor + 8.849 * exag), "EVEREST 8,849 M", s.f[1], [1.7, 1.2, 0.5]),
    ];
    for (p, text, a, col) in labels {
        if let Some([x, y]) = project(cam, aspect, p, w, h) {
            hud.text_at(text, x + 14.0 * u, y - 8.0 * u, 2.0, [col[0], col[1], col[2], a], 0.0, 0.8);
        }
    }
}

/// The Trieste's dive: its clock from the published start and touchdown.
fn trieste_text(hud: &mut Hud, s: &Shot, alpha: f32) {
    let u = hud.unit;
    let depth = s.depth.min(TRIESTE_DEPTH_M);
    let clock = trieste_clock(depth);
    let landed = depth >= TRIESTE_DEPTH_M * 0.985 || s.f[1] <= 0.0 && s.f[0] >= 1.0 && s.layers[0] > 0.3;
    let hm = |m: f32| ((m / 60.0).floor() as u32, (m % 60.0).floor() as u32);
    let mut line = Line::new();
    let mut put = |i: usize, s: &str| {
        hud.text_at(s, 60.0 * u, 120.0 * u + i as f32 * 26.0 * u, 2.2, [1.6, 1.3, 0.7, alpha], 0.0, 0.8);
    };
    put(0, "TRIESTE  23 JAN 1960");
    put(1, "JACQUES PICCARD AND DON WALSH");
    if landed {
        let (h, m) = hm(trieste_clock(TRIESTE_DEPTH_M));
        put(2, line.fmt(format_args!("ON THE BOTTOM {h:02}:{m:02}")));
    } else {
        let (h, m) = hm(clock);
        let (h0, m0) = hm(trieste_clock(0.0));
        put(2, line.fmt(format_args!("CLOCK {h:02}:{m:02}  (LEFT THE SURFACE {h0:02}:{m0:02})")));
    }
    put(3, line.fmt(format_args!("AVERAGE DESCENT {:.2} M/S", trieste_rate())));
}

/// What is left of red, green and blue sunlight (base.wgsl's ATTEN).
fn colour_left(hud: &mut Hud, depth: f32, alpha: f32) {
    let u = hud.unit;
    let atten: [f32; 3] = [0.36, 0.07, 0.022];
    let names = ["RED", "GREEN", "BLUE"];
    let cols = [[1.6, 0.3, 0.2], [0.3, 1.5, 0.4], [0.3, 0.6, 1.8]];
    let mut line = Line::new();
    for (i, ((a, n), c)) in atten.iter().zip(names).zip(cols).enumerate() {
        let left = (-a * depth).exp();
        let l = line.fmt(format_args!("{n:<6}{}", Light(left)));
        hud.text_at(l, 60.0 * u, 120.0 * u + i as f32 * 26.0 * u, 2.2, [c[0], c[1], c[2], alpha], 0.0, 0.8);
    }
}

fn globe_text(hud: &mut Hud, c: &Ctx, ocean: &Ocean, alpha: f32) {
    let u = hud.unit;
    let mut line = Line::new();
    let mut put = |i: usize, s: &str| {
        hud.text_at(s, 60.0 * u, 120.0 * u + i as f32 * 28.0 * u, 2.2, [0.9, 1.2, 1.4, alpha], hud.t - c.local + 1.0 + i as f32 * 1.5, 0.8);
    };
    put(0, line.fmt(format_args!("SEA SURFACE TEMPERATURE  NOAA OISST  {}", ocean.sst_date)));
    put(1, line.fmt(format_args!("{} ARGO FLOAT PROFILES THIS WEEK", Grouped(ocean.floats.len() as f32))));
    put(2, "EACH ONE DRIFTS AT 1000 M, DIVES TO 2000 M, RISES MEASURING");
    // The colour key.
    let key = ["-2 C", "10 C", "20 C", "30 C"];
    for (i, k) in key.iter().enumerate() {
        let f = i as f32 / 3.0;
        hud.text_at(
            k,
            60.0 * u + i as f32 * 110.0 * u,
            240.0 * u,
            2.0,
            [0.3 + 1.6 * f, 0.6 + 0.6 * (1.0 - (2.0 * f - 1.0).abs()), 1.6 - 1.4 * f, alpha],
            hud.t - c.local + 2.0,
            0.8,
        );
    }
    // The two dive sites.
    for (k, d) in ocean::SITES.iter().enumerate() {
        let show = if k == ocean::RIDGE { smooth(4.0, 6.0, c.local) } else { smooth(10.0, 12.0, c.local) };
        let l = line.fmt(format_args!("{}  {} {}", d.name, Lat(d.lat), Lon(d.lon)));
        hud.text_at(l, 60.0 * u, 300.0 * u + k as f32 * 26.0 * u, 2.0, [1.6, 1.2, 0.5, alpha * show], 0.0, 0.8);
    }
}

// ---------------------------------------------------------------- explore

/// The free dive after the demo: swim over a site by sonar.
pub struct Explore {
    site: usize,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    speed: f32,
    ping_at: f32,
    last_t: f32,
    since: f32,
}

/// The places to explore: the trench, the ridge, the vents, the surface.
const PLACES: [&str; 4] = ["CHALLENGER DEEP", "MID-ATLANTIC RIDGE", "TAG BLACK SMOKERS", "THE SURFACE"];

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        let mut e = Explore {
            site: 0,
            pos: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            speed: 1.0,
            ping_at: t,
            last_t: t,
            since: t,
        };
        e.place(0, t);
        e
    }

    /// A key: 1-4 place, space a sonar ping, w/s faster/slower.
    fn key(&mut self, key: &str, t: f32) {
        match key.to_lowercase().as_str() {
            "1" => self.place(0, t),
            "2" => self.place(1, t),
            "3" => self.place(2, t),
            "4" => self.place(3, t),
            " " => self.ping_at = t,
            "w" => self.speed = (self.speed + 0.25).min(4.0),
            "s" => self.speed = (self.speed - 0.25).max(-1.0),
            _ => {}
        }
    }

    /// Dragging by (dx, dy) pixels of a `h`-pixel-tall view turns the view.
    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let k = 2.5 / h.max(1.0);
        self.yaw += dx * k;
        self.pitch = (self.pitch - dy * k).clamp(-1.4, 1.4);
    }

    fn wheel(&mut self, steps: f32) {
        self.speed = (self.speed + steps * 0.25).clamp(-1.0, 4.0);
    }
}

pub fn explore(e: &mut Explore, clock: Clock, song: Clock, size: [u32; 2], ocean: &Ocean, levels: &Levels) -> FrameDesc {
    let (t, song_t) = (clock.t, song.t);
    let tf = t as f32;
    let dt = (tf - e.last_t).clamp(0.0, 0.1);
    e.last_t = tf;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let aspect = w / h;
    let mut pulse = audio::pulse(song_t);
    // Automatic pings on the music's beat, plus the viewer's own.
    pulse.ping_age = pulse.ping_age.min(tf - e.ping_at).min((song_t as f32 * 2.0).fract() * 0.5);
    let c = Ctx {
        local: tf - e.since,
        u: 0.5,
        t: tf,
        pulse,
        ocean,
    };
    // Kilometres a second over the seafloor, metres a second elsewhere.
    let units = match e.site {
        0 | 1 => 0.8,
        _ => 3.0,
    };
    if e.site != 2 {
        e.pos += e.forward() * e.speed * units * dt;
    }
    let (kind, mut shot) = match e.site {
        0 | 1 => {
            let site = if e.site == 0 { ocean::TRENCH } else { ocean::RIDGE };
            let trench = site == ocean::TRENCH;
            let mut s = bathy_base(&c, site, if trench { 2.5 } else { 2.0 }, trench);
            s.a = [1.0, 1.0, 1.0, 0.3];
            s.c = if trench { [3.0, 11.0, 0.0, 0.0] } else { [2.4, 4.6, 0.0, 0.0] };
            // The survey ship pings over the deepest point (or TAG), its
            // fan and the sea level drawn; under the sea the chart dims.
            let axis = if trench { Vec3::new(0.944, 0.0, -0.33) } else { Vec3::new(0.40, 0.0, -0.92).normalize() };
            s.d = [axis.x, axis.z, 0.0, 0.0];
            s.b = [0.0, 0.0, 1.0, 1.0];
            let under = smooth(0.0, -3.0, e.pos.y);
            s.g = [lerp(1.0, 0.45, under), under * 0.05, 0.0, 0.0];
            (Kind::Bathy, s)
        }
        2 => {
            let mut s = vents(&c, aspect);
            e.yaw += dt * 0.08 * e.speed;
            s.wobble = 0.4;
            (Kind::Vents, s)
        }
        _ => {
            let mut s = surface_base(14.0, 1.0, 1.0, 1.0);
            s.flare = true;
            s.layers = [0.0, 0.0, 0.0, 0.0];
            (Kind::Surface, s)
        }
    };
    if e.site == 2 {
        let r = 14.0;
        e.pos = Vec3::new(e.yaw.sin() * r, e.pos.y.clamp(0.5, 25.0), e.yaw.cos() * r);
        shot.eye = e.pos;
        shot.target = Vec3::new(0.0, 4.0 + e.pitch * 8.0, 0.0);
    } else {
        shot.eye = e.pos;
        shot.target = e.pos + e.forward();
        if kind == Kind::Bathy {
            // Swim over the seafloor, never into it.
            above_floor(&c, &mut shot, 0.3);
            e.pos = shot.eye;
        }
    }
    shot.depth = match kind {
        Kind::Bathy => bathy_depth(&shot),
        Kind::Vents => shot.depth,
        _ => (-e.pos.y).max(0.0),
    };
    let cam = camera(&shot, space(kind, shot.site, ocean));
    let mut glyphs = Vec::new();
    let mut hud = Hud {
        glyphs: &mut glyphs,
        unit: h / 1080.0,
        t: tf,
        w,
        h,
    };
    let u = hud.unit;
    let name = PLACES.get(e.site).copied().unwrap_or("");
    hud.text_at(name, 60.0 * u, h - 150.0 * u, 7.0, [1.4, 1.6, 1.75, 1.0], e.since, 1.4);
    let mut line = Line::new();
    hud.text_at(line.fmt(format_args!("SPEED {:+.2}", e.speed)), 60.0 * u, h - 80.0 * u, 2.4, [0.85, 1.1, 1.3, 0.9], e.since, 0.8);
    hud.text_at(
        "EXPLORE   DRAG LOOK   W/S OR WHEEL SPEED   1 TRENCH  2 RIDGE  3 VENTS  4 SURFACE   SPACE PING   R REPLAY   ESC QUIT",
        60.0 * u,
        50.0 * u,
        1.7,
        [0.7, 1.0, 1.2, 0.85],
        0.0,
        0.5,
    );
    if shot.hud > 0.0 {
        readout(&mut hud, &shot, &c, ocean, 0.9);
        gauge_labels(&mut hud, 1.0);
    }
    hud.spectrum(levels, 0.8, 110.0, glow);
    let mut post = PostU {
        a: [1.0, 0.0, 0.05 + pulse.kick * 0.2, 0.0],
        b: [tf, 0.3, 0.8, 0.0],
        c: [1.0 / w, 1.0 / h, 0.0, shot.wobble],
        d: [0.0; 4],
    };
    if shot.flare
        && let Some(f) = flare(&shot, &cam, aspect)
    {
        post.d = [0.0, f[0], f[1], f[2]];
    }
    let mut sim = shot.sim;
    if kind != Kind::Vents {
        sim.a[1] = 2.0;
    }
    FrameDesc {
        kind,
        stage: stage(&shot, cam, clock),
        params: params(&shot, [c.local, 0.5, 4.0, sim.a[1]], &pulse, tf),
        sim,
        glyphs,
        post,
    }
}

// ---------------------------------------------------------------- layer

/// The sea the layer shows: New York harbour, where JOURNEY goes under.
const HARBOUR: Geodetic = Geodetic::new(40.70, -74.02, 0.0);

/// The sea alone from any camera, for JOURNEY: above the surface the swell
/// and the sky, crossing it the breach, below it the sunlit zone with its
/// marine snow and a school; set by the camera's depth alone. The sea
/// writes its depth; the sky writes none, so what lies over the water
/// shows through it.
pub fn layer(camera: &Camera, clock: Clock, size: [u32; 2]) -> FrameDesc {
    let tf = clock.t as f32;
    let [w, h] = [size[0].max(1) as f32, size[1].max(1) as f32];
    let pulse = audio::pulse(clock.t);
    let seen = camera.to_space(Space::Local(HARBOUR));
    let eye = seen.eye.as_vec3();
    let depth = -eye.y;
    let under = smooth(0.5, 3.0, depth);
    let mut s = surface_base(1000.0, 1.0, 1.0 - smooth(60.0, 190.0, depth) * 0.6, 1.0);
    s.eye = eye;
    s.target = seen.target.as_vec3();
    s.depth = depth.max(0.0);
    s.b[1] = 1.0 - smooth(1.5, 6.0, depth);
    s.d = [0.14, 0.0, 0.0, 0.0];
    s.layers = [under * lerp(0.35, 0.7, smooth(8.0, 60.0, depth)), 0.35 * smooth(0.5, 3.0, depth), 0.0, 0.0];
    // The school mills ahead of the camera, a little above it against the
    // light of the surface, and always under it (from above it shows
    // through the water).
    let ahead = Vec3::new(s.target.x - eye.x, 0.0, s.target.z - eye.z).normalize_or(Vec3::NEG_Z);
    let mut centre = eye + ahead * 26.0 + Vec3::Y * 3.0;
    centre.y = centre.y.min(-4.0);
    s.sim = SimU {
        a: [0.0, 0.0, pulse.kick, 0.0],
        centre: [centre.x, centre.y, centre.z, 9.0],
        b: [2.5, pulse.pluck, pulse.crash, 0.0],
        threat: [0.0; 4],
    };
    // Its own planes: near enough for the lens at the waterline, far
    // enough for the sea from a few kilometres up.
    let cam = Camera {
        near: f64::from((eye.y.abs() * 0.001).clamp(0.05, 2.0)),
        far: Some(20_000.0),
        ..seen
    };
    let sim = swarm_of(&s);
    FrameDesc {
        kind: Kind::Surface,
        stage: stage(&s, cam, clock),
        params: params(&s, [0.0, 0.0, 1.0, sim.a[1]], &pulse, tf),
        sim,
        glyphs: Vec::new(),
        post: PostU {
            a: [1.0, 0.0, 0.05, 0.0],
            b: [tf, 0.35, 0.8, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, under * 0.35],
            d: [0.0; 4],
        },
    }
}

impl Explore {
    fn place(&mut self, site: usize, t: f32) {
        self.site = site;
        self.since = t;
        // Over the trench as the demo first shows it, looking at the deep.
        let over = Vec3::new(0.944, 0.0, -0.33) * -36.0 + Vec3::new(-0.33, 0.0, -0.944) * 28.0 + Vec3::Y * 9.0;
        let to_deep = (Vec3::new(0.0, -14.0, 0.0) - over).normalize_or_zero();
        let (yaw0, pitch0) = (to_deep.x.atan2(-to_deep.z), to_deep.y.asin());
        let (pos, yaw, pitch, speed) = match site {
            0 => (over, yaw0, pitch0, 1.0),
            1 => (Vec3::new(-10.0, -5.0, 20.0), -0.3, -0.3, 0.6),
            2 => (Vec3::new(0.0, 4.0, 16.0), 0.0, -0.05, 0.0),
            _ => (Vec3::new(0.0, 3.0, 0.0), 0.3, -0.05, 2.0),
        };
        self.pos = pos;
        self.yaw = yaw;
        self.pitch = pitch;
        self.speed = speed;
    }

    fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_tile_the_song() {
        let mut end = 0.0;
        for s in SCENES {
            assert_eq!(s.bar, end, "scene {} starts at bar {} not {end}", s.title, s.bar);
            end = s.bar + s.bars;
        }
        assert_eq!(f64::from(end), audio::SONG_BARS);
    }

    #[test]
    fn the_gauge_runs_down_the_screen() {
        assert!(gauge_y(0.0) < gauge_y(200.0));
        assert!(gauge_y(200.0) < gauge_y(11000.0));
        assert!(gauge_y(11000.0) <= 0.8);
    }

    /// The Trieste's clock runs from the published start to the published
    /// touchdown, at the dive's average rate.
    #[test]
    fn the_trieste_clock_spans_the_real_dive() {
        assert_eq!(trieste_clock(0.0), 8.0 * 60.0 + 23.0);
        assert!((trieste_clock(TRIESTE_DEPTH_M) - (13.0 * 60.0 + 10.0)).abs() < 1e-3);
        assert!((trieste_clock(TRIESTE_DEPTH_M / 2.0) - (10.0 * 60.0 + 46.5)).abs() < 1e-3);
        assert!((trieste_rate() - 0.634).abs() < 0.001, "{}", trieste_rate());
    }

    #[test]
    fn numbers_read_like_numbers() {
        assert_eq!(Grouped(10935.4).to_string(), "10,935");
        assert_eq!(Grouped(200.0).to_string(), "200");
        assert_eq!(Light(0.5).to_string(), "50.0%");
        assert_eq!(Light(2e-7).to_string(), "1E-7");
    }
}
