//! Living air: sparse motes shed by real surfaces and carried by `Range::wind`.
use crate::flight::Bird;
use crate::plumage::{Mesh, tint};
use crate::range::{Range, WIND, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec3};
use std::f32::consts::TAU;

#[path = "streamer.rs"]
mod streamer;

const MOTES: usize = 192;
/// Each step refreshes one mote in sixteen: twelve wind samples at 120 Hz.
const STAGGER: usize = 16;
/// Surfaces are probed this far from the bird; motes retire at twice that.
const REACH: f32 = 190.;

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    Snow,
    Seed,
    Insect,
    Spray,
}
impl Kind {
    // Fall speed, flutter, lifetime, launch speed, half width, tint, material.
    fn traits(self) -> (f32, f32, f32, f32, f32, u32, f32) {
        match self {
            Self::Snow => (0.12, 0.16, 6., 2.8, 0.011, 0xf4f8ff, 0.),
            Self::Seed => (0.16, 0.22, 10., 0.5, 0.018, 0xfff3d2, 0.),
            // Insects climb a little and glow at night (material 6).
            Self::Insect => (-0.1, 0.75, 8., 0.3, 0.009, 0xffe59a, 6.),
            Self::Spray => (1.5, 0.1, 1.6, 1.3, 0.014, 0xe6f5ff, 0.),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Mote {
    pos: Vec3,
    vel: Vec3,
    wind: Vec3,
    ground: f32,
    age: f32,
    life: f32,
    size: f32,
    phase: f32,
    kind: Kind,
}

/// A patch of ground or water that is shedding motes for `left` seconds.
#[derive(Clone, Copy, Default)]
struct Source {
    at: Vec2,
    kind: Kind,
    left: f32,
}

pub struct Drift {
    motes: Vec<Mote>,
    sources: [Source; 6],
    rng: u32,
    tick: usize,
    /// Far, terrain-owned streamers; they never touch the mote generator.
    plumes: streamer::Plumes,
}

fn roll(rng: &mut u32) -> f32 {
    *rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*rng >> 8) as f32 / 16_777_216.
}

/// What the surface at `p` can shed right now, if anything.
fn shed(land: Range, p: Vec2, time: f32) -> Option<Kind> {
    let s = land.surface(p);
    // The same travelling gust that `Range::wind` adds to the breeze.
    let gust = crate::range::gust(p, time);
    if s.wet() {
        return (gust > 0.35).then_some(Kind::Spray);
    }
    let slope = land.slope(p);
    let steep = 1. - 1. / (1. + slope.length_squared()).sqrt();
    if !land.canyon && s.bed - 138. * steep > 300. {
        // Only a convex lip across the wind is exposed enough to lose snow.
        let d = WIND.normalize_or_zero() * 5.;
        let crest = s.bed - 0.5 * (land.floor(p + d) + land.floor(p - d));
        (crest > 0.2 && gust > -0.3).then_some(Kind::Snow)
    } else if s.bed < 235. && steep < 0.2 && s.bed - s.water_y > 0.4 {
        // Insects keep to seeded meadow patches; seed heads let go in gusts.
        if land.scatter(p / 18.) > 0.55 {
            Some(Kind::Insect)
        } else {
            (gust > 0.).then_some(Kind::Seed)
        }
    } else {
        None
    }
}

impl Drift {
    pub fn new(land: Range, b: Bird, time: f32) -> Self {
        // Default motes are spent and sizeless; default sources are expired.
        let mut drift = Self {
            motes: vec![Mote::default(); MOTES],
            sources: [Source::default(); 6],
            rng: land.seed ^ 0x9e37_79b9,
            tick: 0,
            plumes: streamer::Plumes::new(land),
        };
        // Run five seconds up to time zero, so the first frame is already alive.
        for i in 0..600 {
            drift.step(land, b, time + (i - 600) as f32 / 120., 1. / 120.);
        }
        drift
    }
    pub fn step(&mut self, land: Range, b: Bird, time: f32, dt: f32) {
        self.plumes.step(land, b.pos, time, dt);
        let Self {
            motes,
            sources,
            rng,
            tick,
            ..
        } = self;
        *tick = (*tick + 1) % STAGGER;
        for s in sources.iter_mut() {
            s.left -= dt;
        }
        // One terrain probe per step, led a little along the flight path.
        let p = if *tick % 3 == 0 && b.pos.y > 300. {
            // Search the upwind edge of our ledge, including the last few
            // metres before the drop. The source stays on that patch of snow.
            let upwind = -WIND.normalize_or_zero();
            b.pos.xz() + upwind * (1. + 4. * roll(rng)) + upwind.perp() * (roll(rng) - 0.5) * 14.
        } else {
            let r = 5. + REACH * roll(rng).powi(2);
            b.pos.xz() + b.v.xz() * 1.5 + Vec2::from_angle(roll(rng) * TAU) * r
        };
        let stale = sources.iter_mut().min_by(|x, y| x.left.total_cmp(&y.left));
        if let Some(s) = stale.filter(|s| s.left < 2.)
            && let Some(kind) = shed(land, p, time)
        {
            let left = 1.5 + f32::from(kind != Kind::Spray) * (1.5 + 5. * roll(rng));
            *s = Source { at: p, kind, left };
        }
        for (i, m) in motes.iter_mut().enumerate() {
            if i % STAGGER == *tick {
                let pick = sources.get((roll(rng) * sources.len() as f32) as usize);
                if let Some(s) = pick.filter(|s| s.left > 0.)
                    && m.age >= m.life
                    && m.size < 0.01
                {
                    let (_, _, life, launch, ..) = s.kind.traits();
                    let radius = if s.kind == Kind::Snow { 1.6 } else { 2.5 };
                    let at = s.at + Vec2::from_angle(roll(rng) * TAU) * (radius * roll(rng));
                    // Sample a column of blown snow, not just the surface:
                    // windward slopes can lift powder above the rock lip.
                    let floor = land.floor(at);
                    let loft = if s.kind == Kind::Snow {
                        land.wind(point(at, floor + 3.), time).y.clamp(0., 3.) * 1.8
                    } else {
                        0.
                    };
                    *m = Mote {
                        pos: point(at, floor + 0.05 + (0.5 + loft) * roll(rng)),
                        vel: Vec3::Y * (launch * roll(rng)),
                        age: 0.,
                        life: life * (0.5 + 0.5 * roll(rng)),
                        phase: roll(rng) * TAU,
                        kind: s.kind,
                        ..*m
                    };
                }
                if m.age < m.life {
                    m.wind = land.wind(m.pos, time);
                    m.ground = land.floor(m.pos.xz());
                    if m.pos.distance_squared(b.pos) > 4. * REACH * REACH {
                        m.age = m.life;
                    }
                }
            }
            if m.age >= m.life {
                // Airborne streaks coast while fading; settled motes stay put.
                m.size *= (1. - 6. * dt).max(0.);
                if m.size >= 0.01 && m.vel != Vec3::ZERO {
                    m.pos += m.vel * dt;
                    if m.pos.y <= land.floor(m.pos.xz()) {
                        m.vel = Vec3::ZERO;
                    }
                }
                continue;
            }
            m.age += dt;
            let (fall, flutter, ..) = m.kind.traits();
            let t = m.age + m.phase;
            let whirl = vec3((1.7 * t).sin(), 0.6 * (2.3 * t).sin(), (1.3 * t).cos()) * flutter;
            // Insects hold station against the breeze but ride every updraft.
            let hold = Vec3::ONE - vec3(0.7, 0., 0.7) * f32::from(m.kind == Kind::Insect);
            let carried = m.wind * hold + whirl - Vec3::Y * fall;
            m.vel += (carried - m.vel) * (2.5 * dt).min(1.);
            m.pos += m.vel * dt;
            // Near touchdown a steep slope can rise between wind samples.
            if m.pos.y < m.ground + 0.45 {
                m.ground = land.floor(m.pos.xz());
            }
            if m.pos.y < m.ground + 0.02 {
                // Settle where it lands and shrink away instead of popping.
                m.pos.y = m.ground + 0.02;
                m.age = m.life;
                m.vel = Vec3::ZERO;
            }
            m.size += (1. - m.size) * (2. * dt).min(1.);
        }
    }
    pub fn draw(&self, mesh: &mut Mesh, eye: Vec3, blend: f32) {
        self.plumes.draw(mesh, eye, blend);
        for m in &self.motes {
            let (.., half, color, material) = m.kind.traits();
            let p = m.pos - m.vel * ((1. - blend) / 120.);
            let to = p - eye;
            let dist = to.length();
            // Grow with range to hold about a pixel; vanish before the lens.
            let near = ((dist - 1.) / 3.).clamp(0., 1.);
            let w = half * m.size * near * near * (1. + 0.03 * dist.min(170.));
            if m.size < 0.01 || w < 0.002 {
                continue;
            }
            let speed = m.vel.length();
            let stretch = if m.kind == Kind::Insect {
                1.3 + 0.5 * (m.age * 70.).sin()
            } else {
                1.4 + speed.min(5.)
            };
            let along = m.vel / speed.max(0.01) * (w * stretch);
            let side = along.cross(to).normalize_or(Vec3::X) * w;
            let c = tint(color);
            mesh.tri(p - along, p + side, p + along, c, material);
            mesh.tri(p - along, p + along, p - side, c * 0.9, material);
        }
    }
}

/// Periodic world-space drops. Only the sampling window follows the eye;
/// fading out before the edges hides the wrap as the bird overtakes rain.
pub fn shower(mesh: &mut Mesh, land: Range, view: &crate::render::View) {
    let eye = view.eye;
    let rain = land.rain(eye, view.time);
    if rain < 0.001 {
        return;
    }
    let wind = point(WIND.normalize(), 0.);
    let [spring, _, autumn, winter] = view.seasons;
    let frost = crate::climate::at(land, eye.xz()).is_some_and(|c| {
        c.warmth - 0.0009 * eye.y < 0.06 + winter * 0.54 + (spring + autumn) * 0.15
    });
    let mut rng = land.seed ^ 0x6d38_1f07;
    for _ in 0..1400 {
        let original = vec3(roll(&mut rng), roll(&mut rng), roll(&mut rng)) * 24.;
        let fall = if frost {
            1. + roll(&mut rng)
        } else {
            6. + 3. * roll(&mut rng)
        };
        let size = (rain * 1.3 - roll(&mut rng)).clamp(0., 0.3);
        if size == 0. {
            continue;
        }
        let delta = original - eye + wind * view.travel - Vec3::Y * (fall * view.time);
        let to = delta - ((delta / 24.).round() * 24.);
        let d = to.length();
        let fade = ((12. - d) * 0.4).min((d - 1.) * 0.5).clamp(0., 1.);
        if fade <= 0. {
            continue;
        }
        let p = eye + to;
        if p.y >= crate::range::CLOUD_BASE {
            continue;
        }
        // A rock ceiling keeps the river sheltered beneath a span.
        if land.canyon && crate::arch::hit(land, p, p + Vec3::Y * 200., 0.).is_some() {
            continue;
        }
        if frost {
            let radius = (0.026 + 0.006 * d) * size * fade;
            let edge = to.cross(Vec3::Y).normalize_or(Vec3::X) * radius;
            let top = edge.cross(to).normalize_or(Vec3::Y) * radius;
            mesh.tri(p - edge, p + top, p + edge, tint(0xebfaff), 8.);
            continue;
        }
        let along = point(land.prevailing(), -fall) * (0.045 * size * fade);
        let width = along.cross(to).normalize_or_zero() * (0.0038 * d * size * fade);
        mesh.tri(p - along, p + width, p + along, tint(0xb7d4e8), 8.);
    }
}
