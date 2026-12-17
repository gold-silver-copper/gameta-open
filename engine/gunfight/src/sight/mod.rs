//! Sight, one question asked the same way of every pair of eyes, the
//! player's and the bots' (`senses.ron`): does the eye see a point? As
//! much as the point lies within the view (a near circle all around and a
//! cone ahead toward the aim, joined smoothly, a soft edge past them, out
//! to as far as the light lets the eyes see), if the straight line from
//! the eye to it meets no matter first (the still world's, other bodies',
//! what they hold; the viewer's own hides nothing from it); nothing under
//! the least contrast. A body is asked by a few points of its matter (its
//! segments' middles: `seen`). The bots ask here; the renderer's sight
//! pass asks the same of every pixel on the GPU, from the same eyes and
//! measures (`looker`).

use glam::{Vec2, Vec3};
use serde::Deserialize;
use voxphys::{BodyId, Owner};

use crate::{body::Part, ids::PersonId, world::World};

/// `senses.ron`.
#[derive(Debug, Clone, Deserialize)]
pub struct Senses {
    pub sight: SightMeasures,
    pub hearing: crate::hearing::HearingMeasures,
}

impl Senses {
    /// What is wrong with it: a measure not above 0, or out of its range.
    pub(crate) fn problem(&self) -> Option<String> {
        let s = &self.sight;
        let positive = [
            ("sight.near_m", s.near_m),
            ("sight.half_angle_rad", s.half_angle_rad),
            ("sight.reach_cap_m", s.reach_cap_m),
            ("sight.edge_rad", s.edge_rad),
            ("sight.fade_m", s.fade_m),
            ("sight.join_m", s.join_m),
            ("sight.light.reach_m", s.light.reach_m),
            ("sight.light.power", s.light.power),
            ("hearing.walk_mps", self.hearing.walk_mps),
            ("hearing.mass_law_hz", self.hearing.mass_law_hz),
        ];
        if let Some((field, _)) = positive.iter().find(|(_, v)| !(v.is_finite() && *v > 0.0)) {
            return Some(format!("{field}: above 0"));
        }
        if !(s.head_turn_rad.is_finite() && s.head_turn_rad >= 0.0) {
            return Some("sight.head_turn_rad: at least 0".into());
        }
        if s.half_angle_rad > std::f32::consts::PI {
            return Some("sight.half_angle_rad: at most pi".into());
        }
        if !(0.0..1.0).contains(&s.least_contrast) {
            return Some("sight.least_contrast: 0 to 1".into());
        }
        if !(s.light.day.is_finite() && s.light.day >= 0.0) {
            return Some("sight.light.day: at least 0".into());
        }
        None
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SightMeasures {
    /// The near all-around radius (m), and the cone's half-angle (rad).
    pub near_m: f32,
    pub half_angle_rad: f32,
    /// The farthest the eyes are reckoned to see (m).
    pub reach_cap_m: f32,
    /// The soft margin past the view's edge: `edge_rad` of a point's
    /// distance wide, `fade_m` at the least; the cone's sides curve into
    /// the circle's rim over `join_m`.
    pub edge_rad: f32,
    pub fade_m: f32,
    pub join_m: f32,
    /// The least share the eyes tell from its background.
    pub least_contrast: f32,
    /// How far the head turns from the shoulders (rad).
    pub head_turn_rad: f32,
    pub light: LightNeed,
}

/// How much light sight needs: a thing lit `l` is seen out to
/// `reach_m * l^power`; until lights come back everything is lit `day`.
#[derive(Debug, Clone, Deserialize)]
pub struct LightNeed {
    pub reach_m: f32,
    pub power: f32,
    pub day: f32,
}

impl LightNeed {
    /// How far a thing lit `l` is seen (m).
    pub fn reach(&self, l: f32) -> f32 {
        self.reach_m * l.max(0.0).powf(self.power)
    }
}

/// A view: what one pair of eyes reaches. One shape: the near circle and
/// the cone (out to the reach), joined smoothly where the cone's sides
/// meet the circle's rim; its edge soft over a margin that widens with
/// distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub near_m: f32,
    pub half_angle: f32,
    /// How far the eyes see (m): the light's reach, within the cap.
    pub range_m: f32,
    /// The soft margin's width at 1 m (m: it widens with distance), no
    /// more than half the cone's half-angle.
    pub edge_rad: f32,
    /// The soft margin's least width (m).
    pub fade_m: f32,
    /// How far the cone's sides curve into the circle's rim (m).
    pub join_m: f32,
    /// The least share the eyes tell from its background: under it,
    /// nothing shows.
    pub least: f32,
}

impl View {
    /// The view of bare eyes on a clear day.
    pub fn new(sight: &SightMeasures) -> Self {
        Self {
            near_m: sight.near_m,
            half_angle: sight.half_angle_rad,
            range_m: sight.light.reach(sight.light.day).min(sight.reach_cap_m),
            edge_rad: sight.edge_rad.min(sight.half_angle_rad * 0.5),
            fade_m: sight.fade_m,
            join_m: sight.join_m,
            least: sight.least_contrast,
        }
    }

    /// How far a point `to` (m, from the eyes, on the ground) lies outside
    /// the view's edge facing `facing` (m; inside, below 0): the near
    /// circle's distance and the cone's, the nearer, smoothly within
    /// `join_m` of both (the sight pass's `view_outside` is the same).
    pub fn outside(&self, facing: Vec2, to: Vec2) -> f32 {
        let r = to.length();
        let off = facing.angle_to(to).abs() - self.half_angle;
        let side = if off < std::f32::consts::FRAC_PI_2 {
            r * off.sin()
        } else {
            r
        };
        let cone = side.max(r - self.range_m);
        let circle = r - self.near_m;
        let h = (self.join_m - (circle - cone).abs()).max(0.0) / self.join_m;
        circle.min(cone) - h * h * self.join_m * 0.25
    }

    /// How much of a point `to` (m, from the eyes, on the ground) lies
    /// within the view facing `facing`: all of it within the shape, less
    /// past its edge over the soft margin.
    pub fn share(&self, facing: Vec2, to: Vec2) -> f32 {
        let r = to.length();
        if r < 1e-3 {
            return 1.0;
        }
        let soft = self.fade_m.max(r * self.edge_rad);
        (1.0 - self.outside(facing, to) / soft).clamp(0.0, 1.0)
    }

    /// What of a share shows: none under the least contrast.
    pub fn shows(&self, share: f32) -> f32 {
        if share < self.least { 0.0 } else { share }
    }
}

/// A pair of eyes: where (m), which way they face (a unit vector on the
/// ground), and what they reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Looker {
    pub eye: Vec3,
    pub facing: Vec2,
    pub view: View,
}

/// How far over the head's middle the eyes are (m).
const EYES_UP_M: f32 = 0.02;

/// `person`'s eyes as the one sight rule takes them: in its head (where
/// the engine has it, standing or fallen), looking toward its aim as far
/// as the head turns from the shoulders.
pub fn looker(world: &World, person: PersonId) -> Option<Looker> {
    let p = world.people.get(person)?;
    let sight = &world.content.senses.sight;
    let eye = p.head() + Vec3::Z * EYES_UP_M;
    let forward = Vec2::from_angle(p.facing);
    let facing = match Some(p.intent.aim - eye.truncate()).filter(|to| to.length() > 0.3) {
        Some(to) => {
            let turn = forward
                .angle_to(to)
                .clamp(-sight.head_turn_rad, sight.head_turn_rad);
            Vec2::from_angle(turn).rotate(forward)
        }
        None => forward,
    };
    Some(Looker {
        eye,
        facing,
        view: View::new(sight),
    })
}

/// The bodies of `person`'s matter in the engine: its ragdoll's, once
/// fallen (standing, it has none).
pub fn matter(world: &World, person: PersonId) -> Vec<BodyId> {
    world
        .people
        .get(person)
        .and_then(|p| p.ragdoll.as_ref())
        .map(|r| r.bodies.to_vec())
        .unwrap_or_default()
}

/// Whether the straight line from `from` to `to` meets matter of none
/// but `skip`'s bodies' (a viewer's own, the thing looked at).
pub fn clear(world: &World, (from, to): (Vec3, Vec3), skip: &[BodyId]) -> bool {
    let d = to - from;
    let length = d.length();
    if length < 1e-4 {
        return true;
    }
    !stopped(world, (from, d / length, length), but(skip))
}

/// The owners a ray meets when `skip`'s bodies are let through: the still
/// matter and every other body.
pub fn but(skip: &[BodyId]) -> impl Fn(Owner) -> bool + '_ {
    move |o| !matches!(o, Owner::Body(b) if skip.contains(&b))
}

/// Whether the ray from `from` along the unit `dir`, as far as `length`,
/// is stopped by matter of the owners `among` takes: glass (a clear
/// material's voxel) is looked through.
pub fn stopped(
    world: &World,
    (from, dir, length): (Vec3, Vec3, f32),
    among: impl Fn(Owner) -> bool,
) -> bool {
    let materials = world.physics.materials();
    let content = &world.content;
    world
        .physics
        .ray_stops(from, dir, length, among, |v| {
            !content
                .material(materials, v.material)
                .is_some_and(|m| m.look.clear)
        })
        .is_some()
}

/// The points a body is looked at by: its segments' middles.
const LOOKED_AT: [Part; 6] = [
    Part::Head,
    Part::Torso,
    Part::ForearmL,
    Part::ForearmR,
    Part::ShinL,
    Part::ShinR,
];

/// What eyes see of a body: the share of it seen (0 to 1) and where the
/// seen part is (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glimpse {
    pub share: f32,
    pub at: Vec3,
}

/// Whether any dense active tactical smoke cloud blocks sight along `(from, to)`.
/// Point-blank contact (`< 1.1 m`) still allows dim spotting inside smoke.
pub fn smoke_blocks(world: &World, from: Vec3, to: Vec3) -> bool {
    if world.smokes.is_empty() {
        return false;
    }
    let a = from.truncate();
    let b = to.truncate();
    if a.distance_squared(b) < 1.1 * 1.1 {
        return false;
    }
    let ab = b - a;
    let ab_len2 = ab.length_squared().max(1e-6);
    for s in &world.smokes {
        if s.density(world.steps, 0.0) < 0.22 {
            continue;
        }
        let r = s.active_radius(world.steps, 0.0) * 0.85;
        let c = s.at.truncate();
        let t = ((c - a).dot(ab) / ab_len2).clamp(0.0, 1.0);
        let closest = a + ab * t;
        if closest.distance_squared(c) <= r * r {
            return true;
        }
    }
    false
}

/// What `looker` (`own`'s eyes) sees of `target`: each of its points seen
/// as much as it lies within the view, if the line to it is clear; none
/// if nothing of it shows.
pub fn seen(
    world: &World,
    (looker, own): (&Looker, PersonId),
    target: PersonId,
) -> Option<Glimpse> {
    let p = world.people.get(target)?;
    let mut skip = matter(world, own);
    skip.extend(matter(world, target));
    let (mut share, mut at) = (0.0, Vec3::ZERO);
    for part in LOOKED_AT {
        let point = p.rig.at(part);
        let within = looker
            .view
            .share(looker.facing, point.truncate() - looker.eye.truncate());
        if within <= 0.0
            || smoke_blocks(world, looker.eye, point)
            || !clear(world, (looker.eye, point), &skip)
        {
            continue;
        }
        share += within;
        at += point * within;
    }
    if share <= 0.0 {
        return None;
    }
    let shows = looker.view.shows(share / LOOKED_AT.len() as f32);
    (shows > 0.0).then(|| Glimpse {
        share: shows,
        at: at / share,
    })
}
