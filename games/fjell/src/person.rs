//! The skier's own body, seen from its eyes: a coat, legs in wool, leather
//! boots, upper arms down to the sleeves the mittens come out of. While
//! skiing it is posed from where the skiing puts the feet, the eyes and the
//! hands (the skiing moves the body; the body never moves the skiing). In a
//! fall it is drawn from the ragdoll's limbs. Built each frame with the
//! gear's own surfaces and materials.

use crate::body;
use crate::ragdoll::Ragdoll;
use crate::render::gear::{Builder, Mat};
use glam::{Vec2, Vec3};

/// Where a ski lies so that no part of it is under the snow as it is drawn
/// (`chunks::drawn_height`): its binding's
/// place and the way it points, for a ski whose binding is over (x, z) and
/// which heads along `heading` (level, unit). A straight ski on curved
/// ground touches at its highest points and bridges the hollows.
pub fn ski_seat(drawn: &impl Fn(f32, f32) -> f32, at: Vec3, heading: Vec3) -> (Vec3, Vec3) {
    // From the tail to where the tip begins to curl up, every 7.5 cm.
    const POINTS: usize = 25;
    let mut along = [0f32; POINTS];
    for (i, s) in along.iter_mut().enumerate() {
        *s = -0.95 + 1.8 * i as f32 / (POINTS - 1) as f32;
    }
    let heights = along.map(|s| {
        let p = at + heading * s;
        drawn(p.x, p.z)
    });
    // The line through them by least squares, then lifted until it clears them all.
    let n = POINTS as f32;
    let (ms, mh) = (
        along.iter().sum::<f32>() / n,
        heights.iter().sum::<f32>() / n,
    );
    let (mut num, mut den) = (0.0, 0.0);
    for (s, h) in along.iter().zip(heights) {
        num += (s - ms) * (h - mh);
        den += (s - ms) * (s - ms);
    }
    let rise = num / den.max(1e-6);
    let mut level = mh - rise * ms;
    for (s, h) in along.iter().zip(heights) {
        level = level.max(h - rise * s);
    }
    (
        Vec3::new(at.x, level, at.z),
        (heading + Vec3::Y * rise).normalize_or(heading),
    )
}

/// `eye`, lifted if need be so that it and the near edge of its view stay
/// over the snow as it is drawn.
pub fn eye_above(drawn: &impl Fn(f32, f32) -> f32, eye: Vec3) -> Vec3 {
    let mut ground = f32::MIN;
    for (dx, dz) in [(0.0, 0.0), (0.2, 0.0), (-0.2, 0.0), (0.0, 0.2), (0.0, -0.2)] {
        ground = ground.max(drawn(eye.x + dx, eye.z + dz));
    }
    Vec3::new(eye.x, eye.y.max(ground + 0.22), eye.z)
}

/// A round limb from `a` to `b`, `ra` and `rb` thick, its ends rounded off.
pub fn limb(out: &mut Builder, a: Vec3, b: Vec3, ra: f32, rb: f32, mat: Mat) {
    let axis = (b - a).normalize_or(Vec3::Y);
    let guide = axis.any_orthonormal_vector();
    let len = a.distance(b);
    out.sweep(
        (8, 12),
        mat,
        Vec2::new(len.max(0.05) * 2.0, 0.4),
        guide,
        |t| a - axis * ra * 0.5 + (b - a + axis * (ra + rb) * 0.5) * t,
        |t, ang| {
            let round = (t * 7.0).min((1.0 - t) * 7.0).clamp(0.0, 1.0).sqrt();
            let r = (ra + (rb - ra) * t) * (0.25 + 0.75 * round);
            Vec2::new(ang.cos() * r, ang.sin() * r)
        },
    );
}

/// A ball, for a joint under cloth. (Clearly bigger than the limbs that meet in it: two
/// surfaces a millimetre apart flicker.)
fn ball(out: &mut Builder, at: Vec3, r: f32, mat: Mat) {
    out.blob(at, Vec3::splat(r), 1.0, mat, Vec2::new(0.3, 0.3));
}

/// The value at `t` of a line drawn through `points` (t rising).
fn through(points: &[(f32, f32)], t: f32) -> f32 {
    let mut last = points.first().copied().unwrap_or((0.0, 0.0));
    for &(at, v) in points {
        if t <= at {
            let span = (at - last.0).max(1e-4);
            return last.1 + (v - last.1) * ((t - last.0) / span).clamp(0.0, 1.0);
        }
        last = (at, v);
    }
    last.1
}

/// Where a person's joints are. Index 0 is the left side, 1 the right.
pub struct Skeleton {
    /// The middle of the hips and the base of the neck; the way the chest faces.
    pub pelvis: Vec3,
    pub neck: Vec3,
    pub ahead: Vec3,
    /// The head's middle and its up, when it is to be drawn (not from its own eyes).
    pub head: Option<(Vec3, Vec3)>,
    pub shoulders: [Vec3; 2],
    pub elbows: [Vec3; 2],
    /// The wrists; None where the mitten and its sleeve are drawn as gear.
    pub wrists: [Option<Vec3>; 2],
    pub hips: [Vec3; 2],
    pub knees: [Vec3; 2],
    pub ankles: [Vec3; 2],
    /// The way each foot points.
    pub toes: [Vec3; 2],
    /// The boots stand in skis' bindings (the skis carry the boots' feet).
    pub on_skis: bool,
}

/// A person in old winter kit over `sk`: a belted loden coat with a
/// knitted scarf at the neck and a hood, wool breeches, leather boots,
/// knitted mittens.
pub fn figure(out: &mut Builder, sk: &Skeleton) {
    let trunk = (sk.neck - sk.pelvis).normalize_or(Vec3::Y);
    let ahead = (sk.ahead - trunk * sk.ahead.dot(trunk)).normalize_or(Vec3::NEG_Z);
    // The coat, hem to collar: its skirt flares below the belt, it narrows
    // at the waist, is widest across the shoulders and closes at the neck.
    // (how far up, half width, half depth)
    const WIDE: [(f32, f32); 7] = [
        (0.0, 0.215),
        (0.2, 0.19),
        (0.33, 0.158),
        (0.6, 0.185),
        (0.84, 0.205),
        (0.94, 0.15),
        (1.0, 0.07),
    ];
    const DEEP: [(f32, f32); 6] = [
        (0.0, 0.15),
        (0.33, 0.118),
        (0.62, 0.135),
        (0.86, 0.12),
        (0.95, 0.095),
        (1.0, 0.065),
    ];
    let hem = sk.pelvis - trunk * 0.2;
    let top = sk.neck + trunk * 0.03;
    out.sweep(
        (20, 18),
        Mat::Wool,
        Vec2::new(1.6, 1.1),
        ahead,
        |t| hem + (top - hem) * t,
        |t, ang| {
            // a little fuller in front and behind than a plain oval
            let (c, s) = (ang.cos(), ang.sin());
            Vec2::new(
                c * through(&WIDE, t),
                s * through(&DEEP, t) * (1.0 + 0.08 * s),
            )
        },
    );
    // The belt at the waist, with its iron buckle.
    let waist = hem + (top - hem) * 0.33;
    out.sweep(
        (3, 18),
        Mat::Leather,
        Vec2::new(0.1, 1.0),
        ahead,
        |t| waist + trunk * (0.045 * (t - 0.5)),
        |_, ang| Vec2::new(ang.cos() * 0.172, ang.sin() * 0.133),
    );
    out.blob(
        waist + ahead * 0.136,
        Vec3::new(0.026, 0.022, 0.008),
        0.4,
        Mat::Steel,
        Vec2::new(0.05, 0.05),
    );
    // A knitted scarf wound round the neck.
    out.sweep(
        (5, 14),
        Mat::Mitten,
        Vec2::new(0.25, 0.5),
        ahead,
        |t| sk.neck + trunk * (-0.03 + 0.09 * t),
        |t, ang| {
            let r = 0.085 + 0.012 * (t * std::f32::consts::PI).sin();
            Vec2::new(ang.cos() * r, ang.sin() * r * 0.95)
        },
    );
    if let Some((at, up)) = sk.head {
        head(out, at, up, ahead);
    }
    for i in 0..2 {
        let get = |a: &[Vec3; 2]| a.get(i).copied().unwrap_or(sk.pelvis);
        let (shoulder, elbow) = (get(&sk.shoulders), get(&sk.elbows));
        // The sleeve: full at the shoulder, gathered to the elbow.
        ball(out, shoulder, 0.076, Mat::Wool);
        limb(out, shoulder, elbow, 0.066, 0.054, Mat::Wool);
        ball(out, elbow, 0.061, Mat::Wool);
        if let Some(wrist) = sk.wrists.get(i).copied().flatten() {
            limb(out, elbow, wrist, 0.052, 0.044, Mat::Wool);
            // The mitten: a ribbed cuff, the bag round the fingers, the thumb.
            let along = (wrist - elbow).normalize_or(Vec3::NEG_Y);
            let side = along
                .cross(ahead)
                .normalize_or(along.any_orthonormal_vector());
            limb(
                out,
                wrist - along * 0.02,
                wrist + along * 0.035,
                0.047,
                0.047,
                Mat::Mitten,
            );
            limb(
                out,
                wrist + along * 0.02,
                wrist + along * 0.125,
                0.046,
                0.04,
                Mat::Mitten,
            );
            limb(
                out,
                wrist + along * 0.04 + side * 0.03,
                wrist + along * 0.085 + side * 0.058,
                0.017,
                0.015,
                Mat::Mitten,
            );
        }
        let (hip, knee, ankle) = (get(&sk.hips), get(&sk.knees), get(&sk.ankles));
        // Breeches: full in the thigh, the knee showing, buckled under it.
        limb(out, hip, knee, 0.092, 0.068, Mat::Wool);
        ball(
            out,
            knee + (knee - hip)
                .cross(ankle - knee)
                .cross(ankle - hip)
                .normalize_or_zero()
                * 0.012,
            0.075,
            Mat::Wool,
        );
        let shin = ankle - knee;
        limb(out, knee, knee + shin * 0.36, 0.064, 0.059, Mat::Wool);
        // Knitted stockings from under the knee into the boot.
        limb(
            out,
            knee + shin * 0.3,
            knee + shin * 0.72,
            0.056,
            0.05,
            Mat::Mitten,
        );
        // The boot: its leg laced to the shin, its foot along the ski, the toe turned up.
        limb(
            out,
            knee + shin * 0.66,
            ankle + shin.normalize_or_zero() * 0.03,
            0.058,
            0.056,
            Mat::Leather,
        );
        // (On skis the ski's own boot in its toe iron is the foot: a second one in the same
        // place would fight it for every pixel.)
        if sk.on_skis {
            continue;
        }
        let toes = get(&sk.toes).normalize_or(ahead);
        let up = (-shin - toes * (-shin).dot(toes)).normalize_or(Vec3::Y);
        let (heel, toe) = (
            ankle - toes * 0.085 - up * 0.065,
            ankle + toes * 0.2 - up * 0.065,
        );
        out.sweep(
            (10, 12),
            Mat::Leather,
            Vec2::new(0.3, 0.25),
            up,
            |t| heel + (toe - heel) * t + up * (0.035 * ((t - 0.75) / 0.25).max(0.0).powi(2)),
            |t, ang| {
                let round = (t * 6.0).min((1.0 - t) * 5.0).clamp(0.0, 1.0).sqrt();
                let wide = (0.05 - 0.008 * t) * (0.3 + 0.7 * round);
                let high = (0.05 - 0.016 * t) * (0.3 + 0.7 * round);
                Vec2::new(ang.cos() * wide, ang.sin() * high)
            },
        );
    }
}

/// The head: a hood over the crown and down the neck, the face in its
/// opening. `head` is its middle, `up` its up, `ahead` the way it faces.
pub fn head(out: &mut Builder, head: Vec3, up: Vec3, ahead: Vec3) {
    let up = up.normalize_or(Vec3::Y);
    let face = (ahead - up * ahead.dot(up)).normalize_or(ahead);
    // The hood: over the crown and down the back of the neck, open at the face.
    out.sweep(
        (10, 16),
        Mat::Wool,
        Vec2::new(0.5, 0.6),
        face,
        |t| head + up * (-0.13 + 0.27 * t) - face * 0.012,
        |t, ang| {
            let r = 0.118 * (1.0 - (2.0 * t - 1.0).powi(2) * 0.72).max(0.0).sqrt();
            Vec2::new(ang.cos() * r * 0.95, ang.sin() * r * 1.08)
        },
    );
    // The face in the hood's opening, and the nose.
    out.blob(
        head + face * 0.062 - up * 0.01,
        Vec3::new(0.068, 0.09, 0.062),
        1.0,
        Mat::Leather,
        Vec2::new(0.1, 0.1),
    );
    limb(
        out,
        head + face * 0.115 + up * 0.012,
        head + face * 0.135 - up * 0.02,
        0.012,
        0.014,
        Mat::Leather,
    );
}

/// The joints of the ragdoll's body. `head`: whether the head is to be drawn.
pub(crate) fn fallen(ragdoll: &Ragdoll, head: bool) -> Skeleton {
    let mut ends = [(Vec3::ZERO, Vec3::Y); body::BONES];
    for l in ragdoll.limbs() {
        if let Some(slot) = ends.get_mut(l.bone) {
            *slot = (l.from.as_vec3(), l.to.as_vec3());
        }
    }
    let at = |bone: usize| ends.get(bone).copied().unwrap_or((Vec3::ZERO, Vec3::Y));
    // (a pelvis is drawn from the left hip to the right)
    let (hip_l, hip_r) = at(body::PELVIS);
    let (spine, chest) = at(body::TORSO);
    let (skull, crown) = at(body::HEAD);
    let trunk = (chest - spine).normalize_or(Vec3::Y);
    // the body's left is from its right hip to its left; its front is across that and its trunk
    let left = (hip_l - hip_r).normalize_or(Vec3::X);
    let ahead = left.cross(trunk).normalize_or(Vec3::Z);
    let side = |i: usize, bone: usize| at(bone + 2 * i);
    let toes = [0, 1].map(|i| ragdoll.ski(i).map_or(ahead, |(_, _, along)| along));
    Skeleton {
        pelvis: (hip_l + hip_r) * 0.5,
        neck: chest,
        ahead,
        head: head.then_some((skull, (crown - skull).normalize_or(trunk))),
        shoulders: [0, 1].map(|i| side(i, body::UPPER_ARM).0),
        elbows: [0, 1].map(|i| side(i, body::UPPER_ARM).1),
        wrists: [0, 1].map(|i| Some(side(i, body::FOREARM).1)),
        hips: [0, 1].map(|i| side(i, body::THIGH).0),
        knees: [0, 1].map(|i| side(i, body::THIGH).1),
        ankles: [0, 1].map(|i| side(i, body::SHIN).1),
        toes,
        on_skis: [0, 1].iter().all(|i| ragdoll.ski(*i).is_some()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Terrain;
    use ::world::terrain::Ground as _;

    /// Over five worlds, at a thousand places and headings each round a
    /// face, on ground a ski can stand on, no point of a seated ski's running length is more
    /// than two centimetres under the snow, and it rests on it somewhere.
    #[test]
    fn a_seated_ski_is_never_under_the_snow() -> Result<(), String> {
        for seed in [1, 4, 7, 42, 232] {
            let t = Terrain::new(seed);
            let Some(slope) = crate::route::Slope::of(&t, false) else {
                return Err(format!("no face in world {seed}"));
            };
            let top = slope.top;
            let mut places = seed::Rng::new(u64::from(seed));
            for _ in 0..1000 {
                let (u, v) = (places.unit(), places.unit());
                let at = top + Vec3::new((u - 0.5) * 1600.0, 0.0, (v - 0.5) * 1600.0);
                if t.normal(at.x, at.z).y < 0.6 {
                    continue;
                }
                let turn = u * std::f32::consts::TAU * 7.0;
                let heading = Vec3::new(turn.sin(), 0.0, -turn.cos());
                let (seat, along) =
                    ski_seat(&|x, z| crate::chunks::drawn_height(&t, x, z), at, heading);
                let mut nearest = f32::MAX;
                for i in 0..=36 {
                    let s = -0.95 + 1.8 * i as f32 / 36.0;
                    // (Along the level heading: the ski's own length is within a hair of it.)
                    let p = seat + along * (s / along.dot(heading).max(0.3));
                    let over = p.y - crate::chunks::drawn_height(&t, p.x, p.z);
                    if over < -0.02 {
                        return Err(format!(
                            "world {seed}: a ski at {at} heading {heading} is {over:.3} m under the snow {s:.2} m along it"
                        ));
                    }
                    nearest = nearest.min(over);
                }
                if nearest > 0.03 {
                    return Err(format!("world {seed}: a ski at {at} floats {nearest:.3} m"));
                }
            }
        }
        Ok(())
    }
}
