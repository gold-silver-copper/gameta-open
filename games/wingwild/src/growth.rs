//! A tree owns its wood, not its LOD. Both bark and swept contacts replay
//! these same buds; only the terminal sprays are soft.
use crate::ecology::{Family, Habit};
use crate::range::{Range, Tree, WIND, point};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};

pub(crate) const REACH: f32 = 7.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Branch {
    pub a: Vec3,
    pub b: Vec3,
    pub start: f32,
    pub end: f32,
    pub spray: f32,
    pub order: u8,
}

// Only sink exposed supports; never lift buried wood into a flight path.
// On a sheer drop tuck the support back into the known buried tree base.
pub(crate) const ROOT_DROP: f32 = 2.;

pub(crate) fn bury(land: Range, base: Vec3, mut p: Vec3) -> Vec3 {
    p.y = p.y.min(crate::botany::soil(land, p.xz()).0 - 0.12);
    if p.y < base.y - ROOT_DROP { base } else { p }
}

pub(crate) fn planted(land: Range, tree: Tree, h: Habit, emit: impl FnMut(Branch)) {
    skeleton(tree, h, |toe| bury(land, tree.base, toe), emit);
}

pub(crate) fn grow(tree: Tree, h: Habit, emit: impl FnMut(Branch)) {
    skeleton(tree, h, std::convert::identity, emit);
}

/// Two stem sections, a splinter, up to two root spurs, six limbs, five
/// fork daughters and one reiterated leader: at most 17 solid sections.
fn skeleton(tree: Tree, h: Habit, plant: impl Fn(Vec3) -> Vec3, mut emit: impl FnMut(Branch)) {
    use Family::{Birch, Flag, Larch, Oak, Rain, Snag, Spire};
    let height = tree.height;
    let r = tree.radius();
    let phase = tree.n * 43.;
    let wind = WIND.normalize();
    let dead = h.family == Snag;
    let broken = dead || h.damage > 0.68 + 0.21 * tree.n;
    let tiered = matches!(h.family, Spire | Larch);
    // Crown insertion, maximum run, fraction of remaining headroom taken
    // by a lateral, spray breadth, persistence of the main leader and the
    // share of overhead shade a bud can live under.
    let (skirt, width, rise, fan, dominance, tolerance) = match h.family {
        Larch => (0.39, 4.3, 0.13, 1.45, 0.79, 0.2),
        Birch => (0.38, 3.6, 0.83, 1.95, 0.26, 0.15),
        Spire => (0.24, 2.9, -0.11, 1.85, 0.95, 0.75),
        Flag => (0.31, 4.1, 0.16, 1.65, 0.46, 0.5),
        Rain => (0.44, 5.1, 0.37, 2.65, 0.39, 0.7),
        Snag => (0.32, 3.1, 0.36, 0., 0.6, 0.),
        Oak => (0.23, 6.3, 0.65, 2.45, 0.08, 0.35),
    };
    let force = if h.family == Flag {
        1.3 + h.wind
    } else {
        h.wind * 0.46
    };
    let lean = if h.family == Birch { 1.85 } else { 0.58 };
    let drift = h.light * lean + wind * force;
    let grip = tree
        .perch
        .map_or(Vec2::ZERO, |p| (p.joint - p.root).xz().normalize_or_zero());
    // Stay in a convex envelope, leaving a clear half-plane beyond the
    // collar of a perch. Endpoints inside it imply the entire axis is in it.
    let place = |offset: Vec2, y: f32| {
        let d = offset - grip * (offset.dot(grip) - 1.25).max(0.);
        tree.base + point(d.clamp_length_max(6.65), y.clamp(0., height))
    };
    let foliage = fan * (height * 0.105).min(1.22) * (0.65 + 0.5 * h.vigor);
    let mut add = |a, b: Vec3, start, end, size: f32, order| {
        let room = REACH - 0.05 - b.xz().distance(tree.base.xz());
        emit(Branch {
            a,
            b,
            start,
            end,
            spray: size.min(room).max(0.),
            order,
        });
    };

    // Lean from the foot in a gallery, bend high on a ridge. A perch
    // replaces the knee exactly, not a projection onto a sloping stem.
    let bend = 0.42 + 0.16 * tree.n;
    let knee = tree.perch.map_or_else(
        || place(drift * (bend * height * 0.085).min(0.8), height * bend),
        |p| p.root,
    );
    let tip = place(drift * (height * 0.13).min(1.6), height);
    let collar = r * (0.69 + dominance * 0.09);
    let spike = if broken { 0.31 } else { 0.07 } * r;
    add(tree.base, knee, r, collar, 0., 0);
    add(
        knee,
        tip,
        collar,
        spike,
        if broken { 0. } else { foliage },
        0,
    );
    let hinge = (knee.y - tree.base.y) / height;
    let stem = |u: f32| {
        if u <= hinge {
            let t = u / hinge;
            (tree.base.lerp(knee, t), r + (collar - r) * t)
        } else {
            let t = (u - hinge) / (1. - hinge);
            (knee.lerp(tip, t), collar + (spike - collar) * t)
        }
    };
    if broken {
        let (split, girth) = stem(0.84 + 0.07 * tree.n);
        let peel = wind + Vec2::from_angle(phase) * 0.67;
        let shard = place(split.xz() - tree.base.xz() + peel * r * 2.5, height * 0.96);
        add(split, shard, girth * 0.57, r * 0.05, 0., 1);
    }
    if h.age > 0.68 && height > 7. {
        let (foot, girth) = stem((1.95 + r) / height);
        for angle in [phase, phase + 2.75] {
            let toe = place(Vec2::from_angle(angle) * (0.55 + r * 2.4), 0.25);
            add(foot, plant(toe), girth * 0.62, r * 0.13, 0., 1);
        }
    }

    // Light is a ring of eight sky sectors. Buds open from the top down;
    // each leafy limb darkens the sectors it overhangs, so lower buds
    // must find a gap, reach past the shade, or be shed. Crowns hollow out
    // under their own roof and lean into openings without any per-tree
    // state beyond this ring.
    let maturity = h.age * (0.7 + 0.3 * h.vigor);
    let limbs = (3 + (3.5 * maturity + 0.6 * dominance) as u8).min(6);
    let mut forks = (5.5 * maturity.powf(1.5)) as u8;
    let floor = skirt + (1. - h.vigor) * 0.17 + 0.06 * h.age;
    let mut shade = [0f32; 8];
    let lobe = |k: usize, angle: f32| (angle - k as f32 * (TAU / 8.)).cos().max(0.).powi(2);
    let cast = |shade: &[f32; 8], angle: f32| {
        let sum: f32 = shade
            .iter()
            .enumerate()
            .map(|(k, s)| s * lobe(k, angle))
            .sum();
        (0.5 * sum).min(1.)
    };
    let mut u = 0.87;
    let mut step = 0.;
    let mut left = limbs;
    // A live stem that lost its top is owed one reiterated leader.
    let mut crowned = dead || !broken;
    for i in 0..limbs + 3 {
        u -= step;
        if left == 0 || u <= floor {
            break;
        }
        // Opposed pairs on successive conifer whorls; otherwise a spiral.
        // Lost buds leave half a gap and their share of trunk to the rest.
        let j = f32::from(i);
        let roll = (phase * 3.73 + j * 0.618).fract();
        let (turn, pace) = if tiered {
            let whorls = f32::from(left.div_ceil(2));
            (f32::from(i / 2) * 1.7 + j * PI, f32::from(i % 2) / whorls)
        } else {
            (j * 2.4, 1. / f32::from(left))
        };
        step = (u - floor) * pace * (0.7 + 0.3 * roll);
        let rank = (u - floor) / (0.87 - floor);
        let (socket, support) = stem(u);
        let ray = Vec2::from_angle(phase + turn + roll * 0.51);
        let mut dir = (ray + drift * 0.29 + wind * force * 0.62).normalize_or(ray);
        if dir.dot(grip) > 0.48 {
            if i > 0 {
                continue;
            }
            dir = grip.perp() * grip.perp().dot(dir).signum();
        }
        let angle = dir.to_angle();
        let over = cast(&shade, angle);
        let sky = 1. - over * (1. - tolerance);
        let gap = 0.5 + 0.5 * ray.dot(h.light);
        let blast = 1. - 0.55 * h.wind * (-ray.dot(wind)).max(0.);
        let light = sky * (0.4 + 0.6 * gap) * blast;
        let energy = 0.45 * h.vigor + 0.4 * light + 0.15 * rank;
        // Starved wood is shed outright. Exposed, storm-stripped spurs
        // stay on the stem, but neither divide nor carry foliage.
        if !dead && i > 0 && light < 0.2 + 0.25 * (1. - h.vigor) {
            step *= 0.5;
            continue;
        }
        left -= 1;
        let stripped = dead || roll < h.damage * (0.46 - ray.dot(wind) * 0.23);
        // Shaded limbs run long and flat to reach the crown's edge.
        let length = (width * (0.5 + 0.55 * light + 0.3 * over) * (1. - dominance * rank * 0.72))
            .min(height * (0.19 + 0.32 * (1. - dominance)));
        let run = length * if stripped { 0.21 + roll * 0.63 } else { 1. };
        let lift = (height * (1. - u) * rise * (1. - 0.4 * over)).max(-0.38 * run);
        let start = support * (0.41 + 0.34 * (1. - dominance)) * (0.82 + 0.18 * energy);
        let origin = socket.xz() - tree.base.xz();
        let y = socket.y - tree.base.y;
        if stripped {
            let end = place(origin + dir * run, y + lift * 0.32);
            add(socket, end, start, start * 0.59, 0., 1);
            continue;
        }
        let amount = 0.9 * run / width;
        for (k, s) in shade.iter_mut().enumerate() {
            *s += amount * lobe(k, angle);
        }
        let leaves = foliage * (0.58 + 0.53 * energy);
        let heir = !crowned;
        let rich = forks > 0 && 0.6 * light + maturity - dominance * 0.4 > 0.72 + roll * 0.4;
        if !heir && !rich {
            add(
                socket,
                place(origin + dir * run, y + lift),
                start,
                start * 0.23,
                leaves,
                1,
            );
            continue;
        }
        // Sag under the outer crown's load, then turn back up toward the
        // gap. Split the elbow's conducting area between unequal daughters.
        let sag = run * h.age * if h.family == Oak { 0.18 } else { 0.08 };
        let elbow = place(origin + dir * run * 0.56, y + lift * 0.47 - sag);
        let joint = start * 0.74;
        add(socket, elbow, start, joint, 0., 1);
        let crook = elbow.xz() - tree.base.xz();
        if heir {
            // The highest live limb turns up through the break: a bayonet
            // top beside the snapped spike, not a second symmetrical crown.
            crowned = true;
            let top = place(
                crook + (h.light - dir) * (0.14 * run),
                height * (0.9 + 0.08 * roll),
            );
            add(elbow, top, joint * 0.92, joint * 0.2, leaves, 2);
            continue;
        }
        // The stronger daughter takes the brighter flank.
        let bright = if cast(&shade, angle + 0.7) <= cast(&shade, angle - 0.7) {
            1.
        } else {
            -1.
        };
        for side in [1., -1.] {
            if forks == 0 || (side < 0. && light + maturity < 1.2) {
                break;
            }
            forks -= 1;
            let spread = dir.perp() * (bright * side * (0.24 + 0.2 * roll));
            let shoot = dir * 0.42 + spread + h.light * 0.12;
            let end = place(crook + shoot * run, y + lift + run * (0.13 + side * 0.11));
            let wood = joint * (0.69 + side * 0.09);
            add(elbow, end, wood, wood * 0.26, leaves * 0.83, 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::range::Perch;

    #[test]
    fn wood_stays_in_the_sweep_envelope() {
        use Family::{Birch, Flag, Larch, Oak, Rain, Snag, Spire};
        let base = Vec3::new(-3012., 588., 7500.);
        let mut total = 0;
        let mut trees = 0;
        for family in [Larch, Birch, Spire, Flag, Rain, Snag, Oak] {
            for i in 0..=100 {
                let n = i as f32 / 100.;
                let height = 5. + n * 27.;
                let h = Habit {
                    family,
                    age: n,
                    vigor: (n * 7.7).fract(),
                    damage: (n * 3.1).fract(),
                    wind: 1. - n,
                    light: Vec2::from_angle(n * 31.),
                };
                let root = base + Vec3::Y * (0.58 * height);
                let perch = (i % 4 == 0).then_some(Perch {
                    root,
                    joint: root + Vec3::new(5.1, 0.85, 0.),
                    tip: root + Vec3::new(7.45, 0.85, 0.),
                    radius: 0.13,
                });
                let tree = Tree {
                    base,
                    height,
                    n,
                    perch,
                    habit: Some(h),
                };
                let skeleton = || {
                    let mut branches = Vec::new();
                    grow(tree, h, |b| branches.push(b));
                    branches
                };
                let branches = skeleton();
                assert_eq!(branches, skeleton());
                assert!((2..=24).contains(&branches.len()));
                total += branches.len();
                trees += 1;
                assert!(perch.is_none() || branches.iter().any(|b| b.order == 0 && b.b == root));
                for b in branches {
                    assert!(b.start >= b.end && b.end > 0. && b.start <= tree.radius());
                    assert!(b.spray.is_finite() && b.spray >= 0.);
                    for (p, radius) in [(b.a, b.start), (b.b, b.end.max(b.spray))] {
                        assert!(p.is_finite() && p.y >= base.y && p.y <= base.y + height + 0.01);
                        assert!(p.xz().distance(base.xz()) + radius <= REACH);
                        assert!(perch.is_none() || p.x - base.x <= 1.26);
                    }
                }
            }
        }
        assert!(total <= trees * 10);
    }
}
