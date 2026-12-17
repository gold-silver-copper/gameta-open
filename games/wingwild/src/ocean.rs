//! Travelling deep-water swell. Both the vertex shader and the floating
//! bird use the same phase, in radians, at the same simulation time.
#[path = "sea_state.rs"]
mod sea_state;

use crate::{
    flight::Bird,
    plumage::Mesh,
    range::{Range, WIND, point},
};
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

// Mean level and its time derivative before exposure. Match light.wgsl::seas.
// Leave clearance within save::valid_support's half-metre tolerance.
pub(crate) const TIDE: f32 = 0.45;
const PERIOD: f32 = 480.;

fn tide(land: Range) -> (f32, f32) {
    if land.vale.is_none() {
        return (0., 0.);
    }
    let omega = TAU / PERIOD;
    let (s, c) = (omega * land.sea_time).sin_cos();
    (TIDE * s, TIDE * omega * c)
}

pub fn waves(land: Range, time: f32) -> [[f32; 4]; 3] {
    [(145., 1.55, 0.12), (71., 0.6, -0.52), (34., 0.21, 0.71)].map(|(length, amp, angle)| {
        let k = TAU / length;
        let direction = Vec2::from_angle(angle).rotate(WIND.normalize());
        let start = TAU * land.scatter(vec2(length, 831.));
        [
            direction.x * k,
            direction.y * k,
            amp,
            start - (9.81 * k).sqrt() * time,
        ]
    })
}

// Elevation, vertical rate, gradient and angular wavenumber of each mode.
fn modes(land: Range, p: Vec2) -> [(f32, f32, Vec2, f32); 3] {
    waves(land, land.sea_time).map(|[x, z, amp, phase]| {
        let k = vec2(x, z);
        let (s, c) = (k.dot(p) + phase).sin_cos();
        let n = k.length();
        (amp * s, -amp * (9.81 * n).sqrt() * c, amp * c * k, n)
    })
}

/// Full-exposure surface including the Vale tide. Its slope here is swell
/// alone; the spatial variation of mean level enters through the envelope.
pub fn swell(land: Range, p: Vec2) -> (f32, f32, Vec2) {
    let (mut y, mut rate, mut slope) = (0., 0., Vec2::ZERO);
    for (height, velocity, gradient, _) in modes(land, p) {
        y += height;
        rate += velocity;
        slope += gradient;
    }
    let (level, rise) = tide(land);
    (y + level, rate + rise, slope)
}

// Differentiate the same fetch envelope used by Range::surface. The
// mask is fixed in space, so only the slope needs the product rule.
fn envelope(land: Range, p: Vec2) -> (f32, Vec2) {
    let fetch = land.marine(p);
    let gradient = if fetch > 0. && fetch < 1. {
        let rise = |v: Vec2| land.marine(p + v * 0.5) - land.marine(p - v * 0.5);
        vec2(rise(Vec2::X), rise(Vec2::Y))
    } else {
        Vec2::ZERO
    };
    (fetch, gradient)
}

pub fn motion(land: Range, p: Vec2) -> (f32, Vec2) {
    let (y, rate, slope) = swell(land, p);
    let (fetch, gradient) = envelope(land, p);
    (fetch * rate, fetch * slope + y * gradient)
}

/// At the waterline the air follows the moving wave, including motion
/// across its slope. Short waves lose their influence fastest aloft.
pub fn wave_air(land: Range, pos: Vec3, bed: f32, wind: Vec2) -> f32 {
    let components = modes(land, pos.xz());
    let (fetch, gradient) = envelope(land, pos.xz());
    let (level, rate) = tide(land);
    let eta = fetch * (components.iter().map(|m| m.0).sum::<f32>() + level);
    let shore = (eta - bed).smoothstep(0., 2.);
    let h = (pos.y - eta).max(0.);
    let waves = components
        .into_iter()
        .map(|(y, rate, slope, k)| {
            let rise = fetch * rate + wind.dot(fetch * slope + y * gradient);
            rise * (-k * h).exp()
        })
        .sum::<f32>();
    // Keep the slow displacement local to the marine boundary layer.
    let drift = fetch * rate + wind.dot(level * gradient);
    shore * (waves + drift * (-h / 23.).exp())
}

/// The tips are flexible. Immersion costs forward speed relative to the
/// moving wave crest; it never forces a level bank, moves the body upwards,
/// or catches a landing.
pub fn skim(b: &mut Bird, land: Range, dt: f32) {
    let ceiling = 2.36 + if land.vale.is_some() { TIDE } else { 0. };
    if b.pos.y > ceiling + b.kind.span() || b.fold > 0.8 {
        return;
    }
    let pose = crate::motion::Pose::new(*b, land.sea_time);
    let mut dips = [0f32; 2];
    for (slot, sign) in dips.iter_mut().zip([-1., 1.]) {
        let tip = pose.tip(*b, sign);
        let s = land.surface(tip.xz());
        if s.wet() {
            *slot = (s.water_y - tip.y).max(0.);
        }
    }
    let [left, right] = dips;
    let depth = (left.max(right) + 0.35 * left.min(right)).min(0.24);
    if depth <= 0. {
        return;
    }
    let p = b.pos.xz();
    let active = waves(land, land.sea_time);
    let fetch = land.marine(p);
    let water_vel = fetch * sea_state::orbital_velocity(active, p);
    let crest = 1. + 0.4 * fetch * sea_state::crest_steepness(active, p).max(0.);
    let drag = (-3. * dt * crest * (depth / 0.24).min(1.)).exp();
    let next = water_vel + (b.v.xz() - water_vel) * drag;
    b.v.x = next.x;
    b.v.z = next.y;
}

#[cfg(test)]
pub fn launch(land: Range) -> Bird {
    let mut b = Bird::new(land);
    b.kind = crate::flight::Kind::Albatross;
    b.pos = glam::vec3(0., 10., 0.);
    b.yaw = (-WIND.x).atan2(WIND.y);
    let glide = b.forward() * b.kind.trim() - Vec3::Y;
    b.v = land.wind(b.pos, 0.) + glide;
    b.speed = glide.length();
    b
}

/// A test pilot for the wind-gradient energy law.
#[cfg(test)]
pub fn cycle(b: Bird, side: f32) -> crate::flight::Stick {
    let upwind = -WIND.normalize();
    let heading = b.forward().xz();
    let height = 11.5 + 7. * side * upwind.perp_dot(heading);
    let turn_rate = 9.81 * b.bank.tan().abs() / b.speed.max(5.);
    let rise = (height - b.pos.y) * 1.5 + 7. * upwind.dot(heading) * turn_rate;
    crate::flight::Stick {
        roll: side * 0.73,
        pull: ((rise - b.v.y) * 0.16).clamp(-1., 1.),
        ..Default::default()
    }
}

pub fn draw(mesh: &mut Mesh) {
    rings(mesh, 11);
}

pub fn draw_vale(mesh: &mut Mesh) {
    // Cover the full 128 km horizon even when looking along an axis.
    rings(mesh, 14);
}

/// Eye-relative grid. The outer edge of each square skips the odd
/// vertices so the next coarser ring shares the exact same wave samples.
fn rings(mesh: &mut Mesh, levels: i32) {
    const N: i32 = 32;
    for level in 0..levels {
        let scale = (1 << level) as f32 * 0.75;
        let at = |mut x: i32, mut z: i32| {
            if x.abs() == N {
                z -= z.rem_euclid(2);
            }
            if z.abs() == N {
                x -= x.rem_euclid(2);
            }
            point(vec2(x as f32, z as f32) * scale, 0.)
        };
        for z in -N..N {
            for x in -N..N {
                if level > 0 && (-N / 2..N / 2).contains(&x) && (-N / 2..N / 2).contains(&z) {
                    continue;
                }
                let (a, b, c, d) = (at(x, z), at(x + 1, z), at(x + 1, z + 1), at(x, z + 1));
                let rim = x == -N || x == N - 1 || z == -N || z == N - 1;
                if rim || (x + z).rem_euclid(2) == 0 {
                    mesh.tri(a, b, c, Vec3::ONE, 2.);
                    mesh.tri(a, c, d, Vec3::ONE, 2.);
                } else {
                    mesh.tri(a, b, d, Vec3::ONE, 2.);
                    mesh.tri(b, c, d, Vec3::ONE, 2.);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_shingle_drains_and_floats_a_bird_between_crests() {
        let mut land = Range::highlands(47);
        let crown = land.vale.expect("highlands").rookery_anchor();
        // Bisect the actual beach, not a remembered shoreline coordinate.
        let (mut dry, mut wet) = (crown, crown - Vec2::X * 180.);
        for _ in 0..16 {
            let mid = dry.lerp(wet, 0.5);
            if land.bed(mid) > 0. {
                dry = mid;
            } else {
                wet = mid;
            }
        }
        // Sample close to a swell zero in each window so the waves alone
        // cannot explain either the exposed bed or the floating depth.
        for high in [true, false] {
            let peak = PERIOD * if high { 0.25 } else { 0.75 };
            assert!((-200..=200).any(|i| {
                land.sea_time = peak + i as f32 * 0.05;
                let wave = modes(land, dry).iter().map(|m| m.0).sum::<f32>();
                let s = land.surface(dry);
                let shift = s.water_y - wave;
                wave.abs() < 0.08
                    && s.bed.abs() < 0.02
                    && shift.abs() > 0.95 * TIDE
                    && s.wet() == high
                    && crate::flight::Kind::Albatross.floats(&s) == high
            }));
        }
    }

    #[test]
    fn gate_air_follows_the_local_surface_not_just_the_wave_phase() {
        let mut land = Range::highlands(47);
        let vale = land.vale.expect("highlands");
        let wind = vec2(11., -7.);
        for offset in [vec2(210., 0.), vec2(385., -155.), vec2(980., 0.)] {
            let p = vale.gate + offset;
            for i in 0..32 {
                land.sea_time = i as f32 * 0.5;
                let y = land.surface(p).water_y;
                let (wave, rate, slope) = swell(land, p);
                // Difference only the slow mean: subtract the travelling modes
                // analytically rather than aliasing their short periods.
                let mean = |dt| {
                    let mut at = land;
                    at.sea_time += dt;
                    swell(at, p).0 - modes(at, p).iter().map(|m| m.0).sum::<f32>()
                };
                let fast = modes(land, p).iter().map(|m| m.1).sum::<f32>();
                assert!((rate - fast - (mean(1.) - mean(-1.)) * 0.5).abs() < 1e-5);
                let fetch = vale.sea_exposure(p);
                assert!((y - fetch * wave).abs() < 1e-6);
                let change = |v| (vale.sea_exposure(p + v) - vale.sea_exposure(p - v)) * 0.5;
                let grad = vec2(change(Vec2::X), change(Vec2::Y));
                let expected = fetch * (rate + wind.dot(slope)) + wave * wind.dot(grad);
                let air = wave_air(land, point(p, y), y - 3., wind);
                assert!((air - expected).abs() < 3e-5);
            }
        }
    }

    #[test]
    fn air_cannot_flow_through_the_open_sea() {
        let mut sea = Range::ocean(47);
        for i in 0..120 {
            sea.sea_time = i as f32 * 0.25;
            let (y, rate, slope) = swell(sea, Vec2::ZERO);
            let pos = Vec3::Y * y;
            let air = sea.wind(pos, sea.sea_time);
            assert!((air.y - rate - air.xz().dot(slope)).abs() < 1e-5);
            // The same swell over a shoal should couple less strongly;
            // a dry outcrop cannot pump air at all.
            let shoal = wave_air(sea, pos, y - 1., air.xz());
            assert!((shoal - 0.5 * air.y).abs() < 1e-5);
            let island = crate::coast::rookery(sea);
            assert_eq!(sea.wind(island, sea.sea_time).y, 0.);
            assert!(sea.wind(pos + Vec3::Y * 200., sea.sea_time).y.abs() < 0.001);
        }
    }

    #[test]
    fn wave_speed_tracks_the_moving_surface() {
        let mut sea = Range::ocean(47);
        for p in [Vec2::ZERO, vec2(-23., 450.), vec2(722., 45.)] {
            for i in 0..80 {
                sea.sea_time = i as f32 * 0.3;
                let (y, v, _) = swell(sea, p);
                let offset = |dt| {
                    let mut r = sea;
                    r.sea_time += dt;
                    swell(r, p).0
                };
                assert!(
                    y.abs() < 2.37 && ((offset(0.01) - offset(-0.01)) / 0.02 - v).abs() < 0.002
                );
            }
        }
    }

    #[test]
    fn orbital_kinematics_peak_forward_on_crests_and_reverse_in_troughs() {
        let mut sea = Range::ocean(47);
        let active = waves(sea, 0.);
        let cap = sea_state::max_orbital_speed(active);
        let dir = WIND.normalize();
        let (mut saw_forward, mut saw_reverse) = (false, false);
        for i in 0..160 {
            sea.sea_time = i as f32 * 0.4;
            let now = waves(sea, sea.sea_time);
            let p = vec2(i as f32 * 3.7, -i as f32 * 2.1);
            let u = sea_state::orbital_velocity(now, p);
            let u_again = sea_state::orbital_velocity(now, p);
            assert_eq!(u, u_again);
            assert!(u.is_finite() && u.length() <= cap + 1e-4);
            let steep = sea_state::crest_steepness(now, p);
            assert!(steep.is_finite() && steep.abs() < 0.25);
            let along = u.dot(dir);
            if steep > 0.08 && along > 0.3 {
                saw_forward = true;
            }
            if steep < -0.08 && along < -0.3 {
                saw_reverse = true;
            }
        }
        assert!(saw_forward && saw_reverse);
    }

    #[test]
    fn ocean_rings_remain_finite_and_preserve_material_contract() {
        let mut mesh = Mesh::default();
        draw(&mut mesh);
        assert!(!mesh.0.is_empty() && mesh.0.len().is_multiple_of(3));
        for &[x, y, z, r, g, b, mat] in &mesh.0 {
            assert!(x.is_finite() && y == 0. && z.is_finite());
            assert_eq!([r, g, b, mat], [1., 1., 1., 2.]);
        }
    }
}
