//! Low regrowth under cedars and rainforest crowns. No wood or grip geometry.
use super::{ease, quad};
use crate::botany::facet;
use crate::ecology::{Family, cedar_basin};
use crate::plumage::{Mesh, tint};
use crate::range::{Range, TREE_CELL, Tree, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

struct Bed {
    root: Vec3,
    slope: Vec2,
    size: f32,
    angle: f32,
    light: f32,
}

impl Bed {
    fn at(&self, d: Vec2, h: f32) -> Vec3 {
        self.root + point(d, h + d.dot(self.slope)) * self.size
    }

    // A tuft of sword fern breaking through a cushion of dark club moss.
    fn spray(&self, m: &mut Mesh) {
        // 9.75/9.875 receive woodland light, not the bird's feather sheen.
        let crown = self.at(Vec2::ZERO, 0.18);
        let axis = Vec2::from_angle(self.angle);
        let moss = tint(0x21422f).lerp(tint(0x879943), self.light);
        let edge = |j: i32| {
            let v = Vec2::from_angle((j % 6) as f32 * TAU / 6.);
            let skirt = axis * (1.64 * v.x + 0.22) + axis.perp() * v.y;
            self.at(skirt * (1. - 0.19 * (j % 2) as f32), -0.045)
        };
        let mut a = edge(0);
        for j in 1..=6 {
            let b = edge(j);
            m.tri(a, b, crown, moss * (0.69 + 0.13 * (j % 3) as f32), 9.75);
            a = b;
        }
        let leaf = tint(0x25754d).lerp(tint(0xb7c955), self.light);
        for j in 0..5 {
            let t = j as f32 / 5.;
            let d = Vec2::from_angle(self.angle + 12. * t);
            let reach = d * (1.58 - t * 0.82);
            let side = d.perp() * (0.27 - 0.1 * t);
            let tip = self.at(reach, 0.19 + t * 0.68);
            let mid = self.at(reach * 0.54 + side, 0.54 + t * 0.32);
            let back = self.at(reach * 0.38 - side, 0.43 + t * 0.3);
            m.tri(self.root, mid, back, leaf * (0.46 + 0.4 * t), 9.875);
            m.tri(back, mid, tip, leaf * (0.85 + 0.45 * t), 9.875);
        }
    }

    // Split, drooping fans on a thin green leader, not a solid cone.
    fn sapling(&self, m: &mut Mesh) {
        let up = Vec3::Y * self.size;
        let top = self.root + up * 0.96;
        for w in [Vec3::X, Vec3::Z] {
            let w = w * (0.025 * self.size);
            m.tri(self.root - w, self.root + w, top, tint(0x69502b), 0.);
        }
        let green = tint(0x14443e).lerp(tint(0x7eac50), self.light);
        for j in 0..15 {
            let t = j as f32 / 15.;
            let d = Vec2::from_angle(self.angle + 36. * t);
            let stem = self.root + up * (0.27 + 0.68 * t);
            let size = self.size * (1. - 0.85 * t);
            let fold = stem + point(d * 0.33, 0.09) * size;
            for sign in [-1., 1.] {
                let end = d * (0.61 + 0.1 * sign) + d.perp() * (0.29 * sign);
                let tip = stem + point(end, -0.1 + 0.15 * t) * size;
                let col = green * (0.66 + 0.58 * t + 0.09 * sign);
                m.tri(stem, fold, tip, col, 9.875);
            }
        }
    }

    // Two half-buried lengths of punky bark with a ragged green spine.
    fn nurse(&self, m: &mut Mesh, land: Range) {
        let d = Vec2::from_angle(self.angle);
        let w = d.perp();
        let section = |x: f32, r: f32| {
            let mut base = self.at(d * x, 0.);
            if x != 0. {
                base.y = land.bed(vec2(base.x, base.z));
            }
            let at = |y: f32, h: f32| {
                let offset = point(w * y, h + w.dot(self.slope) * y);
                base + offset * (r * self.size)
            };
            [
                at(-0.19, -0.08),
                at(-0.13, 0.24),
                at(0.14, 0.2),
                at(0.19, -0.08),
            ]
        };
        let mid = section(0., 1.);
        for (x, r, shade) in [(-1.24, 0.91, 0.8), (1.43, 0.56, 1.1)] {
            let [a, b, c, e] = section(x, r);
            let [u, v, y, z] = mid;
            quad(m, u, v, b, a, tint(0x402d26));
            quad(m, v, y, c, b, tint(0x839433) * shade);
            quad(m, y, z, e, c, tint(0x52352a));
            quad(m, a, b, c, e, tint(0x815132));
        }
        // Amber shelves with a pale growing margin on one flank.
        for (x, h, r) in [(-0.55, 0.12, 0.16), (-0.37, 0.17, 0.12), (-0.22, 0.09, 0.1)] {
            let at = |a: f32, b: f32| self.at(d * (x + r * a) + w * (0.13 + r * b), h);
            let (a, b, c) = (at(-1., 0.6), at(0., 1.1), at(1., 0.6));
            let foot = at(0., -0.5);
            quad(m, foot, a, b, c, tint(0xc96929));
            let lip = b + point(w * 0.035, -0.02) * self.size;
            m.tri(a, lip, b, tint(0xf1c880), 0.);
        }
        let bud = self.at(d * 0.26, 0.18);
        for j in 0..7 {
            let ray = Vec2::from_angle(self.angle + j as f32 * 2.4);
            let tip = self.at(d * 0.26 + ray * 0.31, 0.47 + 0.04 * j as f32);
            let side = point(ray.perp() * 0.08, 0.) * self.size;
            m.tri(bud, tip, bud.lerp(tip, 0.6) + side, tint(0x91af43), 0.);
        }
    }
}

// Root fans reuse the trunk's sampled facet, even on birch banks where
// there's no cedar colony. Keep the long frond away from the landing arm.
pub(super) fn collar(m: &mut Mesh, tree: Tree, root: Vec3, slope: Vec2, fade: f32, moist: f32) {
    if !cedar_basin(root.xz()) || slope.length_squared() > 0.46 || fade < 0.01 {
        return;
    }
    if let Some(h) = tree.habit {
        match h.family {
            Family::Rain | Family::Birch => (),
            Family::Spire if h.wind < 0.48 && moist > 0.28 => (),
            _ => return,
        }
    }
    let mut axis = Vec2::from_angle(TAU * tree.n * 7.);
    if tree
        .perch
        .is_some_and(|p| axis.dot((p.joint - p.root).xz()) > 0.)
    {
        axis = -axis;
    }
    let offset = axis * tree.radius();
    Bed {
        root: root + point(offset, offset.dot(slope)),
        slope,
        size: fade * (0.68 + 0.31 * tree.n),
        angle: axis.to_angle(),
        light: (0.24 + 0.56 * tree.n - 0.25 * moist).clamp(0., 1.),
    }
    .spray(m);
}

// One actual canopy cell per surviving candidate. Don't infer forest from
// rainfall alone: that would fill clearings, burns and reserved flight lanes.
fn rainforest(r: Range, p: Vec2) -> bool {
    r.tree((p / TREE_CELL).floor())
        .and_then(|tree| tree.habit)
        .is_some_and(|h| h.family == Family::Rain)
}

// 81 cells x (three 48-vertex sprays OR one spray + 96 vertices) = 11,664.
pub(super) fn draw(m: &mut Mesh, r: Range, eye: Vec2, agl: f32) {
    let Some(vale) = r.vale else { return };
    if eye.x > vale.gate.x + 28. + TREE_CELL {
        return;
    }
    let home = (eye / 7.).floor();
    for i in 0..81 {
        let cell = home + vec2((i % 9 - 4) as f32, (i / 9 - 4) as f32);
        let roll = |k: f32| r.scatter(cell + vec2(491., -137.) * k);
        let p = (cell + vec2(roll(1.), roll(2.))) * 7.;
        let fade = ease((28. - p.distance(eye)) / 7.) * ease((66. - agl) / 17.);
        if fade < 0.01 || vale.bare(p) {
            continue;
        }
        let light = r.noise(p * 0.066 + 8.);
        let lush = r.noise(p * 0.125 - 37.);
        if roll(3.) > 0.58 + lush {
            continue;
        }
        let cedar = vale.stand(p) >= 0.24;
        if !cedar && !rainforest(r, p) {
            continue;
        }
        let fallen = roll(4.) < 0.15;
        let young = !fallen && roll(5.) < 0.6 * light;
        let angle = TAU * roll(6.);
        let axis = Vec2::from_angle(angle);
        let count = if fallen || young { 2 } else { 3 };
        for j in 0..count {
            let t = j as f32;
            let offset = axis * (1.8 * t - t * t) + axis.perp() * (1.3 * t);
            let q = p + offset;
            let clearance = q.distance(eye).max(agl);
            let size = fade * ease((clearance - 1.65) / 2.);
            if size < 0.01 || vale.bare(q) || (cedar && vale.stand(q) < 0.12) {
                continue;
            }
            let (y, slope, water) = facet(r, q);
            if y - water < 2. || slope.length_squared() > 0.52 {
                continue;
            }
            let bed = Bed {
                root: point(q, y),
                slope,
                size: size * (0.65 + 0.22 * lush + 0.13 * roll(7. + t)),
                angle: angle + 2.4 * t,
                light: 0.6 * light + 0.4 * roll(10. + t),
            };
            if j == 0 && fallen {
                bed.nurse(m, r);
            } else if j == 0 && young {
                bed.sapling(m);
            } else {
                bed.spray(m);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collars_stay_low_and_within_the_tree_budget() {
        let mut mesh = Mesh::default();
        let slope = vec2(0.42, -0.51);
        let root = point(vec2(0., -500.), 40.);
        let tree = Tree {
            habit: None,
            base: root - Vec3::Y * 1.5,
            height: 58.,
            n: 1.,
            perch: None,
        };
        collar(&mut mesh, tree, root, slope, 1., 0.5);
        assert!(!mesh.0.is_empty() && mesh.0.len() <= 48);
        for &[x, y, z, ..] in &mesh.0 {
            let h = y - root.y - slope.dot(vec2(x, z) - root.xz());
            assert!((-0.1..1.).contains(&h));
        }
        mesh.0.clear();
        collar(&mut mesh, tree, root, Vec2::X, 1., 0.5);
        collar(&mut mesh, tree, root, slope, 0., 0.5);
        assert!(mesh.0.is_empty());
    }

    #[test]
    fn rain_crowns_support_duff_beyond_the_cedars_but_oaks_do_not_seed_it() {
        use glam::Vec3Swizzles;
        let r = Range::highlands(47);
        let vale = r.vale.expect("highland drainage");
        let mut wet = 0;
        let mut dry = 0;
        'survey: for z in -90..40 {
            for x in -50..50 {
                let cell = vec2(x as f32, z as f32) * 9.;
                let Some(tree) = r.tree(cell) else { continue };
                let Some(h) = tree.habit else { continue };
                let p = tree.base.xz();
                if vale.stands().iter().any(|s| s.distance(p) < 190.) {
                    continue;
                }
                if h.family == Family::Oak {
                    assert!(!rainforest(r, p));
                    dry += 1;
                } else if h.family == Family::Rain {
                    let mut mesh = Mesh::default();
                    draw(&mut mesh, r, p, 2.);
                    assert!(mesh.0.len() <= 11_664);
                    wet += usize::from(!mesh.0.is_empty());
                }
                if wet >= 3 && dry >= 3 {
                    break 'survey;
                }
            }
        }
        assert!(wet >= 3 && dry >= 3, "found {wet} rain and {dry} oak sites");
    }

    #[test]
    fn elder_floor_is_bounded_and_stable_from_the_grip() {
        use glam::Vec3Swizzles;
        let mut seen = false;
        for seed in 0..4 {
            let r = Range::highlands(seed);
            let Some(grip) = r.elder() else { continue };
            let eye = grip.joint.xz();
            let make = || {
                let mut mesh = Mesh::default();
                draw(&mut mesh, r, eye, grip.joint.y - r.floor(eye));
                mesh.0
            };
            let verts = make();
            seen |= !verts.is_empty();
            assert!(verts.len() <= 12_000);
            assert!(verts.iter().flatten().all(|x| x.is_finite()));
            assert_eq!(verts, make());
        }
        assert!(seen);
    }
}
