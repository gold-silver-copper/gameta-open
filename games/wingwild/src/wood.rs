use crate::flight::Bird;
use crate::motion::Pose;
use crate::range::{BOUGH_REACH, Range, TREE_CELL};
use glam::{DVec3, Vec3, Vec3Swizzles, vec2};

type Contact = Option<(f32, Vec3)>;

/// First descending zero of A*t² + 2*B*t + C (including a double root).
fn entry(a: f64, b: f64, c: f64) -> Option<f64> {
    let disc = b.mul_add(b, -a * c);
    if disc < 0. {
        return None;
    }
    if b < 0. {
        Some(c / (-b + disc.sqrt()))
    } else if a != 0. {
        Some((-b - disc.sqrt()) / a)
    } else {
        None
    }
}

/// The expanded wood is the union of balls with centres p + u*axis and
/// radii r + u*dr. Minimise |offset - u*axis|² - (r + u*dr)² over [0,1].
/// Its unconstrained minimiser is affine in time: only three quadratics
/// (two fixed caps and the moving minimiser) can contribute an entry.
fn section(a: Vec3, v: DVec3, p: Vec3, q: Vec3, r: f64, dr: f64, best: &mut Contact) {
    let axis = q.as_dvec3() - p.as_dvec3();
    let offset = a.as_dvec3() - p.as_dvec3();
    let denom = axis.length_squared() - dr * dr;
    // If one end ball contains the other the entire section is that ball.
    let nested = denom <= 0.;
    let (u, du) = if nested {
        (if dr > 0. { 1. } else { 0. }, 0.)
    } else {
        ((offset.dot(axis) + r * dr) / denom, v.dot(axis) / denom)
    };
    let start = u.clamp(0., 1.);
    let delta = offset - start * axis;
    let normal = |d: DVec3| d.normalize_or((-v).normalize_or(DVec3::Y)).as_vec3();
    if delta.length_squared() <= (r + start * dr).powi(2) {
        let n = normal(delta);
        if v.dot(n.as_dvec3()) < 0. || v == DVec3::ZERO {
            *best = Some((0., n));
        }
        return; // Convex: a separating launch cannot re-enter this section.
    }
    for (s, ds, side) in [(0., 0., false), (1., 0., false), (u, du, true)] {
        if side && nested {
            continue;
        }
        let d = offset - axis * s;
        let w = v - axis * ds;
        let rr = r + s * dr;
        let growth = ds * dr;
        let Some(t) = entry(
            w.length_squared() - growth * growth,
            d.dot(w) - rr * growth,
            d.length_squared() - rr * rr,
        ) else {
            continue;
        };
        if !(0. ..=1.).contains(&t) || best.is_some_and(|(old, _)| old <= t as f32) {
            continue;
        }
        let at = s + ds * t;
        if !side || (0. ..=1.).contains(&at) {
            *best = Some((t as f32, normal(d + w * t)));
        }
    }
}

pub fn hit(land: Range, a: Vec3, b: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    sweep(land, a, b, radius, &[], Passage::Free).map(|(t, n, _)| (t, n))
}

#[derive(PartialEq)]
enum Passage {
    Free,
    Feet,
    Spread,
}

/// Reserve room to flare and spread into the first stroke. Seven overlapping
/// tracks across the full span, rising out from the breast plane. This is a
/// local clearance test, not a prediction of wind drift or the next beat.
/// Unlike flying primaries, no part of this envelope yields through wood.
pub(crate) fn perch_clear(land: Range, bird: Bird) -> bool {
    let span = bird.kind.span();
    let radius = 0.10 * span;
    let ahead = bird.forward() * span;
    let side = ahead.cross(Vec3::Y);
    let rise = Vec3::Y * (0.35 * span);
    let paths: [_; 14] = std::array::from_fn(|i| {
        let at = bird.pos + side * ((i / 2) as f32 / 6. - 0.5);
        let end = if i % 2 == 0 {
            at - ahead * 0.5 + rise * 0.5
        } else {
            at + ahead + rise
        };
        (at, end)
    });
    paths
        .iter()
        .all(|&(_, end)| end.y - radius > land.floor(end.xz()))
        && sweep(land, bird.pos, bird.pos, radius, &paths, Passage::Spread).is_none()
}

fn ceiling(land: Range) -> f32 {
    // Vale tops reach 620 m; allow for the rounded end of a broken leader.
    if land.vale.is_some() { 621. } else { 259. }
}

/// The last field distinguishes a yielding wing from a breast strike.
pub(crate) fn flight(
    land: Range,
    before: Bird,
    after: Bird,
    time: f32,
    dt: f32,
    flare: bool,
) -> Option<(f32, Vec3, bool)> {
    let radius = 0.10 * after.kind.span();
    let (a, b) = (before.pos, after.pos);
    if land.ocean || land.canyon || a.y.min(b.y) > ceiling(land) + after.kind.span() {
        return None;
    }
    if after.walking {
        return sweep(land, a, b, radius, &[], Passage::Free);
    }
    let start = Pose::new(before, time - dt);
    let end = Pose::new(after, time);
    let tips = [-1., 1.].map(|side| (start.tip(before, side), end.tip(after, side)));
    let slow = after.v.xz().length() <= 1.2 * after.kind.trim();
    let approach = flare && after.bank.abs() <= 0.35 && (-6. ..=0.).contains(&after.v.y);
    let feet = before.perch.is_some() || (slow && (approach || b.y > a.y));
    let passage = if feet { Passage::Feet } else { Passage::Free };
    sweep(land, a, b, radius, &tips, passage)
}

fn sweep(
    land: Range,
    a: Vec3,
    b: Vec3,
    body: f32,
    tips: &[(Vec3, Vec3)],
    passage: Passage,
) -> Option<(f32, Vec3, bool)> {
    // A linear tip path never departs farther from the breast segment
    // than its larger endpoint offset. Grow only the shared site query.
    let spread = passage == Passage::Spread;
    let tip = if spread { body } else { body * 0.25 };
    let mut radius = body;
    for &(p, q) in tips {
        radius = radius.max(tip + p.distance(a).max(q.distance(b)));
    }
    let vale = land.vale.is_some();
    if land.ocean
        || land.canyon
        || a.y.min(b.y) > ceiling(land) + radius
        || !radius.is_finite()
        || radius < 0.
        || !a.is_finite()
        || !b.is_finite()
    {
        return None;
    }
    let v = b.as_dvec3() - a.as_dvec3();
    let travel = b.xz() - a.xz();
    let len2 = travel.length_squared();
    let reach = BOUGH_REACH + radius;
    // Every Vale site can carry sprawling wood. Only the separate perch
    // and veteran cedar checks need the last half metre of BOUGH_REACH.
    let common = radius + if vale { crate::growth::REACH } else { 0.331 };
    let low = a.y.min(b.y) - radius;
    let high = a.y.max(b.y) + radius;
    // Include a site on the upper edge of the preceding cell (scatter can be 1).
    let lo = ((a.xz().min(b.xz()) - reach) / TREE_CELL).ceil().as_ivec2();
    let hi = ((a.xz().max(b.xz()) + reach) / TREE_CELL)
        .floor()
        .as_ivec2();
    // The longest camera boom fits easily. Reject malformed sweeps
    // rather than scanning an unbounded number of cells.
    if hi.x.saturating_sub(lo.x) > 24 || hi.y.saturating_sub(lo.y) > 24 {
        return None;
    }
    let mut best = None;
    let mut wing = None;
    let mut test = |p: Vec3, q: Vec3, start: f64, taper: f64, grip: bool| {
        section(a, v, p, q, f64::from(body) + start, taper, &mut best);
        if !grip {
            for &(x, y) in tips {
                let delta = y.as_dvec3() - x.as_dvec3();
                if delta != DVec3::ZERO && delta.is_finite() {
                    let r = f64::from(tip) + start;
                    if spread {
                        // Even a separating stroke must start clear.
                        section(x, DVec3::ZERO, p, q, r, taper, &mut wing);
                    }
                    section(x, delta, p, q, r, taper, &mut wing);
                }
            }
        }
    };
    for z in lo.y.saturating_sub(1)..=hi.y {
        for x in lo.x.saturating_sub(1)..=hi.x {
            let cell = vec2(x as f32, z as f32);
            let (site, n) = land.tree_site(cell);
            if !vale && (n < 0.27 || site.length_squared() < 52. * 52.) {
                continue;
            }
            let rel = site - a.xz();
            let t = if len2 > 0. {
                (rel.dot(travel) / len2).clamp(0., 1.)
            } else {
                0.
            };
            let d2 = (rel - travel * t).length_squared();
            if d2 > reach * reach
                || (d2 > common * common && !land.bears_bough(cell) && !land.old_site(cell))
            {
                continue;
            }
            let Some(tree) = land.tree(cell) else {
                continue;
            };
            let trunk = tree.radius() as f64;
            let top = tree.base + Vec3::Y * tree.height;
            if let Some(h) = tree.habit {
                use crate::growth::{Branch, ROOT_DROP, grow, planted};
                // Roots alone can descend below the base. With r <= 0.704,
                // reach <= 0.55 + 3.4r and collar height <= 1.95 + 2r.
                let roots = low <= tree.base.y + 3.5 && d2 <= (radius + 3.).powi(2);
                let bottom = tree.base.y - if roots { ROOT_DROP } else { 0. };
                if low > top.y + tree.radius() || high < bottom - tree.radius() {
                    continue;
                }
                let check = |limb: Branch| {
                    if low <= limb.a.y.max(limb.b.y) + limb.start
                        && high >= limb.a.y.min(limb.b.y) - limb.start
                    {
                        let start = f64::from(limb.start);
                        let taper = f64::from(limb.end) - start;
                        test(limb.a, limb.b, start, taper, false);
                    }
                };
                if roots {
                    planted(land, tree, h, check);
                } else {
                    grow(tree, h, check);
                }
            } else if tree.ancient() {
                land.scaffold(cell, tree, |limb| {
                    let start = f64::from(limb.start);
                    let taper = f64::from(limb.end) - start;
                    test(limb.a, limb.b, start, taper, false);
                });
            } else {
                test(tree.base, top, trunk, -trunk, false);
            }
            if let Some(p) = tree.perch {
                let root = (1.8 * p.radius) as f64;
                let thin = p.radius as f64;
                // Primaries yield over the foot's approach/launch corridor,
                // never through the trunk, neighbouring branches or breast.
                let axis = (p.tip - p.joint).xz();
                let along = axis.normalize_or_zero();
                let over = |pos: Vec3| {
                    let d = (pos - p.joint).xz();
                    let near = along * d.dot(along).clamp(0., axis.length());
                    pos.y >= p.joint.y + p.radius && d.distance(near) <= p.radius + radius
                };
                let grip = passage == Passage::Feet && (over(a) || over(b));
                test(p.root, p.joint, root, thin - root, grip);
                test(p.joint, p.tip, thin, 0., grip);
            }
        }
    }
    if let Some((t, n)) = wing
        && best.is_none_or(|(old, _)| t < old)
    {
        return Some((t, n, true));
    }
    best.map(|(t, n)| (t, n, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_open_hand_clips_the_trunk_in_flight_and_forecast() {
        use crate::flight::{HZ, Stick, TUCK};
        let land = Range::new(0);
        let dt = 1. / HZ as f32;
        let mut bird = Bird::new(land);
        // Half a metre in one tick: both endpoints clear the tapered
        // stem at mid-height. Leave a clear lane for breast and tuck.
        bird.v = Vec3::NEG_Z * 60. + Vec3::Y;
        for z in -24..24 {
            for x in -24..24 {
                let Some(tree) = land.tree(vec2(x as f32, z as f32)) else {
                    continue;
                };
                bird.pos = tree.base + glam::vec3(-0.61, 0.5 * tree.height, 0.25);
                if bird.clearance(land) < 1.
                    || hit(land, bird.pos, bird.pos + bird.v * dt, 0.3).is_some()
                {
                    continue;
                }
                // The same lane clears the breast but cannot accommodate
                // an open spread at the start of a launch.
                assert!(!perch_clear(land, bird));
                let pull = Stick {
                    pull: 1.,
                    ..Stick::default()
                };
                for (fold, strike) in [(0., true), (TUCK, false)] {
                    let mut b = Bird { fold, ..bird };
                    let margin = b.pullout(land, Default::default(), false, 0., dt);
                    assert_eq!(margin.is_none(), strike);
                    assert_eq!(b.tick(land, dt, pull, dt), strike);
                    if strike {
                        assert!(b.v.length() < bird.v.length() && b.v.z > -30.);
                    }
                }
                return;
            }
        }
        panic!("no clear lane beside a trunk");
    }

    #[test]
    fn sweep_along_support_normal_recovers_surface_and_time() {
        let end = Vec3::Y * 8.;
        // Radius falls by one over eight metres: the side normal's Y is 1/8.
        let side = Vec3::new((1_f32 - 0.125_f32.powi(2)).sqrt(), 0.125, 0.);
        for (u, n) in [(0., -Vec3::Y), (0.5, side), (1., Vec3::Y)] {
            let surface = end * u + n * (1.5 - u);
            let mut best = None;
            section(
                surface + n * 20.,
                -30. * n.as_dvec3(),
                Vec3::ZERO,
                end,
                1.5,
                -1.,
                &mut best,
            );
            let (t, normal) = best.expect("sweep crosses supporting plane");
            assert!((t - 2. / 3.).abs() < 1e-5 && normal.distance(n) < 1e-5);
        }
    }

    #[test]
    fn side_wood_without_a_perch_survives_the_site_filter() {
        let land = Range::highlands(0);
        for z in -48..48 {
            for x in -48..48 {
                let cell = vec2(x as f32, z as f32);
                if land.bears_bough(cell) || land.old_site(cell) {
                    continue;
                }
                let Some(tree) = land.tree(cell) else {
                    continue;
                };
                let Some(h) = tree.habit else { continue };
                let mut tested = false;
                crate::growth::planted(land, tree, h, |limb| {
                    if limb.order > 0 && limb.b.xz().distance(tree.base.xz()) > 1.5 {
                        assert!(hit(land, limb.b, limb.b, 0.).is_some());
                        tested = true;
                    }
                });
                if tested {
                    return;
                }
            }
        }
        panic!("no lateral wood found in the valley");
    }

    #[test]
    fn resting_on_grip_blocks_inward_motion_only() {
        for (v, blocked) in [(DVec3::Y, false), (DVec3::X, false), (-DVec3::Y, true)] {
            let mut best = None;
            section(Vec3::Y * 0.25, v, -Vec3::X, Vec3::X, 0.25, 0., &mut best);
            assert_eq!(best, blocked.then_some((0., Vec3::Y)));
        }
    }
}
