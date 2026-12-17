//! Vale crowns drawn from the shared growth skeleton. Every distance walks
//! the same branches: range only changes facet and leaf counts, never where
//! a limb or a spray is. The landing bough stays with Mesh::bough.
use super::{Mesh, tint};
use crate::ecology::{Family, Habit};
use crate::growth::{Branch, REACH, bury, planted};
use crate::range::{Range, Tree, WIND, point};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;

/// How a family lays its foliage shelves around a spray, in spray radii.
/// Every crown at every range is built from this one shelf; only the
/// numbers differ between a spruce bough and a birch curtain.
struct Form {
    /// Shelves per spray at each detail tier.
    count: [usize; 4],
    /// Ridge height over the shelf, per unit of its length.
    rise: f32,
    /// Fall of the tip and hems below the twig.
    droop: f32,
    /// Half-width per unit length.
    breadth: f32,
    /// Angle between successive shelves, alternating about the limb.
    splay: f32,
    /// How far side shelves stand off the twig's end.
    offset: f32,
    lift: f32,
    /// Height change per pair of shelves: terraces fall, clouds climb.
    step: f32,
    far: f32,
    upturn: f32,
    /// The leader carries stacked whorls instead of a terminal spray.
    whorled: bool,
}

struct Look {
    family: Family,
    bark: Vec3,
    leaf: Vec3,
    deciduous: bool,
    form: Form,
    /// Horizontal streaming of the foliage, downwind.
    lee: Vec2,
    damage: f32,
}

fn look(h: Habit, roll: f32) -> Look {
    let form =
        |count, [rise, droop, breadth, splay, offset, lift, step, far, upturn]: [f32; 9]| Form {
            count,
            rise,
            droop,
            breadth,
            splay,
            offset,
            lift,
            step,
            far,
            upturn,
            whorled: matches!(h.family, Family::Larch | Family::Spire),
        };
    let (bark, leaf, flag, form) = match h.family {
        // Deep gold airy feathers, flat and wide apart.
        Family::Larch => (
            0x6f5a48,
            0xf4b422,
            0.1,
            form(
                [5, 3, 2, 1],
                [0.27, 0.52, 0.72, 0.69, 0., 0.1, -0.08, 1.07, 0.34],
            ),
        ),
        // Narrow pale curtains hanging well below luminous twigs.
        Family::Birch => (
            0xdcd6c6,
            0xa9c466,
            0.14,
            form(
                [6, 4, 3, 2],
                [0.15, 1.25, 0.34, 1., 0.34, 0.22, -0.05, 0.6, 0.],
            ),
        ),
        // Dark drooping boughs with upturned tips.
        Family::Spire => (
            0x47352b,
            0x173d33,
            0.08,
            form(
                [5, 3, 2, 1],
                [0.28, 0.78, 0.52, 0.52, 0., 0.14, -0.09, 0.95, 0.38],
            ),
        ),
        // Flat banners streaming off the lee of exposed trunks.
        Family::Flag => (
            0x5d5148,
            0x34492d,
            0.55,
            form(
                [4, 3, 2, 1],
                [0.16, 0.26, 0.38, 0.14, 0.1, 0.12, -0.12, 0.98, 0.],
            ),
        ),
        // Broad terraces stepping down around the twig, with sky between.
        Family::Rain => (
            0x3f4a2b,
            0x2c6a3c,
            0.06,
            form(
                [5, 3, 2, 1],
                [0.26, 0.42, 0.66, 1.25, 0.12, 0.24, -0.14, 0.9, 0.16],
            ),
        ),
        // Upright vivid regrowth on weathered silver wood.
        Family::Snag => (
            0xa7a39b,
            0x86c63e,
            0.1,
            form(
                [4, 2, 2, 2],
                [0.8, 0.12, 0.56, 1.2, 0.1, 0.22, 0., 0.75, 0.],
            ),
        ),
        // Domed clouds climbing around open dark boughs.
        Family::Oak => (
            0x4a3a2e,
            0x56802d,
            0.06,
            form(
                [4, 3, 2, 1],
                [0.62, 0.2, 0.9, 1.3, 0.4, 0.16, 0.13, 0.58, 0.],
            ),
        ),
    };
    let tired = (0.35 * h.damage + 0.2 * (1. - h.vigor)).clamp(0., 0.5);
    Look {
        family: h.family,
        bark: tint(bark),
        deciduous: matches!(h.family, Family::Larch | Family::Birch | Family::Oak),
        leaf: tint(leaf).lerp(tint(0x8a7a48), tired) * (0.88 + 0.24 * roll),
        form,
        lee: WIND.normalize_or(Vec2::X) * (flag * h.wind.clamp(0., 1.)),
        damage: h.damage,
    }
}

// Rotate a golden-ratio sequence by the stem's world position. Consecutive
// sprays spread across the year even on a small crown. Sixteen fractional
// bits survive adding 22 exactly, so the last rank cannot round up to 23.
fn shed_rank(base: Vec3, spray: u32) -> f32 {
    let seed = base.x.to_bits() ^ base.z.to_bits().rotate_left(16);
    let phase = (seed ^ (seed >> 16)).wrapping_mul(0x85eb_ca6b);
    let rank = phase.wrapping_add(spray.wrapping_mul(0x9e37_79b9));
    (rank >> 16) as f32 / 65536.
}

impl Mesh {
    pub(crate) fn grown(&mut self, land: Range, t: Tree, h: Habit, center: Vec2) {
        // Pure per-tree hash: each tree keeps its own detail radii, so a
        // rebuild never swaps a whole ring of crowns at once.
        let hash = |k: f32| ((t.n * 91.7 + k * 12.99).sin() * 43758.55).rem_euclid(1.);
        let d = t.base.xz().distance(center);
        let tier = [
            26. + 10. * hash(3.),
            80. + 30. * hash(4.),
            150. + 50. * hash(5.),
        ]
        .into_iter()
        .filter(|&edge| d >= edge)
        .count();
        let look = look(h, hash(6.));
        if let Some(p) = t.perch {
            self.bough(p, look.bark);
        }
        // Keep soft foliage out of the grip's sightlines at every range.
        let clear = |p: Vec3, r: f32| {
            !t.perch
                .is_some_and(|q| p.distance(q.joint.lerp(q.tip, 0.5)) < r + 1.6)
        };
        let open = |b: &Branch| clear(b.b, b.spray);
        // The shelves hung back along a limb need its whole length clear.
        let fill = |b: &Branch| clear(b.a.lerp(b.b, 0.5), b.spray + 0.25 * b.a.distance(b.b));
        // Count sprays in skeleton order, independent of detail and visibility.
        let mut spray = 0;
        planted(land, t, h, |b| {
            self.wood(&b, t.base, tier, &look, clear(b.b, 0.9));
            if b.spray > 0. {
                if open(&b) {
                    let mat = if look.deciduous {
                        22. + shed_rank(t.base, spray)
                    } else {
                        4.
                    };
                    self.leaves(&b, t.base, tier, &look, mat, fill(&b));
                }
                spray += 1;
            } else if tier == 0 && b.order == 1 && h.family == Family::Rain {
                self.moss(&b);
            }
        });
        if tier == 0 {
            self.roots(land, t, h.family, &look, hash(7.));
        }
    }

    // Bark prisms up close; beyond that a limb is one or two blades that
    // keep its endpoints and width.
    fn wood(&mut self, b: &Branch, base: Vec3, tier: usize, look: &Look, open_twig: bool) {
        let sides: i32 = match (tier, b.order) {
            (0, 0) => 7,
            (0, 1) => 5,
            (0, _) | (1, 0) => 4,
            (1, 1) | (2, 0) => 3,
            (3, 0) => 2,
            (1, _) | (2, 1) => 1,
            (3, 1) if b.spray == 0. => 1,
            // A leaf roof cannot stand in for its support in winter.
            _ if look.deciduous => 1,
            _ => 0,
        };
        let axis = (b.b - b.a).normalize_or(Vec3::Y);
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let seed = (b.a.y * 1.71 + b.b.x + b.b.z * 0.43).rem_euclid(16.);
        let col = look.bark * (0.9 + 0.012 * seed);
        let foot = b.order == 0 && b.a.y <= base.y + 0.5;
        let base_col = if foot {
            match look.family {
                // Dark rough fissure collar at the base of white birch trunks.
                Family::Birch => tint(0x3b352f),
                // Fire-charred lower stem fading up into bleached silver wood.
                Family::Snag => tint(0x2d2926),
                _ => col.lerp(tint(0x3a4824), 0.38) * 0.82,
            }
        } else if b.order > 0 {
            // Dark branch-collar shadow (and birch lenticel scar) at every fork.
            if look.family == Family::Birch {
                tint(0x4a433b)
            } else {
                col * 0.72
            }
        } else {
            col * 0.94
        };
        if sides < 3 {
            for (dir, need) in [(u, 1), (v, 2)] {
                if sides >= need {
                    let w = dir * b.start;
                    let end = (b.b + dir * b.end, col * 1.1);
                    self.paint([(b.a - w, base_col * 0.85), (b.a + w, base_col), end]);
                }
            }
            return;
        }
        let length = b.a.distance(b.b);
        let ray = |i: i32| {
            let (s, c) = (i as f32 * TAU / sides as f32).sin_cos();
            u * c + v * s
        };
        for j in 0..sides {
            let facet_shade = if j % 2 == 0 { 1.12 } else { 0.82 };
            let corner = |i: i32, s: f32| {
                let p = b.a.lerp(b.b, s) + ray(i) * (b.start + (b.end - b.start) * s);
                let shade = base_col.lerp(col, s) * facet_shade;
                if tier < 2 {
                    Self::bark_vertex(p, shade, i, (seed + length * s).min(63.5))
                } else {
                    (p, shade, 4.)
                }
            };
            let (c, e) = (corner(j, 1.), corner(j + 1, 1.));
            self.shaded([corner(j, 0.), corner(j + 1, 0.), e, c]);
            if tier == 0 {
                // A blunt knuckle closes every elbow and broken end.
                let cap = b.b + axis * (0.6 * b.end);
                self.paint([(cap, col * 0.7), (c.0, c.1), (e.0, e.1)]);
            }
        }
        // Sculptural fine deadwood splinters on snags/stripped limbs, and bare
        // windward stubs on timberline flag trunks, kept strictly inside REACH.
        if tier <= 1 && open_twig {
            let clamp_reach = |p: Vec3| {
                let d = (p - base).xz();
                let len = d.length();
                if len > REACH - 0.05 {
                    point(base.xz() + d * ((REACH - 0.05) / len), p.y)
                } else {
                    p
                }
            };
            if b.spray == 0. && b.order > 0 && length > 0.6 {
                let count = if look.family == Family::Snag { 2 } else { 1 };
                for k in 0..count {
                    let t = 0.52 + 0.34 * k as f32;
                    let origin = b.a.lerp(b.b, t);
                    let ang = seed * 1.7 + k as f32 * 2.5;
                    let (sa, ca) = ang.sin_cos();
                    let shoot = (axis * 0.65 + (u * ca + v * sa) * 0.76 + Vec3::Y * 0.25)
                        .normalize_or(Vec3::Y);
                    let len = (0.35 + 0.35 * (k as f32 + 0.5)).min(length * 0.45);
                    let tip = clamp_reach(origin + shoot * len);
                    let w = (0.45 * (b.start + (b.end - b.start) * t)).max(0.025);
                    let side = shoot.cross(Vec3::Y).normalize_or(u) * w;
                    self.paint([
                        (origin - side, col * 0.65),
                        (origin + side, col * 0.95),
                        (tip, col * 1.18),
                    ]);
                }
            } else if look.family == Family::Flag && b.order == 0 && !foot && length > 1.2 {
                let upwind = -look.lee.normalize_or(Vec2::X);
                for k in 0..2 {
                    let origin = b.a.lerp(b.b, 0.35 + 0.38 * k as f32);
                    let yaw = upwind.rotate(Vec2::from_angle(if k == 0 { 0.45 } else { -0.5 }));
                    let tip = clamp_reach(origin + point(yaw * (0.48 + 0.16 * k as f32), 0.18));
                    let w = Vec3::Y * (b.end.max(0.04) * 0.55);
                    self.paint([
                        (origin - w, col * 0.62),
                        (origin + w, col * 0.95),
                        (tip, col * 1.15),
                    ]);
                }
            }
        }
    }

    // Foliage is light-seeking shelves, never a hull around the crown. The
    // first shelf of a spray is folded back to its limb's socket, so leaves
    // always hang from wood; the rest fan or spiral off the twig, shrink
    // and darken where they face their own stem, and are lost to storms
    // one whole shelf at a time. Range changes how many, never which.
    // Every vertex stays inside the shared REACH envelope and above ground.
    fn leaves(&mut self, b: &Branch, base: Vec3, tier: usize, look: &Look, mat: f32, fill: bool) {
        let f = &look.form;
        let ground = (base.y + 2.1).min(b.b.y);
        let safe = |p: Vec3| {
            let d = (p - base).xz().clamp_length_max(REACH - 0.01);
            point(base.xz() + d, p.y.max(ground))
        };
        // Only soft faces share the spray's material. Twigs keep Mesh::paint.
        let leaf = |mesh: &mut Mesh, face: [(Vec3, Vec3); 3]| {
            mesh.0
                .extend(face.map(|(p, c)| [p.x, p.y, p.z, c.x, c.y, c.z, mat]));
        };
        let s = b.spray;
        let phase = b.b.y * 0.91 + b.b.x * 0.37 + b.b.z * 0.53;
        let roll0 = phase.sin();
        let tone = look.leaf * (0.9 + 0.14 * roll0);
        let heart = b.b + point(look.lee * (0.3 * s), 0.);
        let reach = s * (1. - 0.3 * look.lee.length()) * if f.whorled && fill { 1.23 } else { 1. };
        let out = (b.b - base).xz().normalize_or(Vec2::X);
        let out = if look.family == Family::Flag {
            look.lee.normalize_or(out)
        } else {
            (out + look.lee).normalize_or(out)
        };
        // A shaded fold at the root, a lit ridge, two uneven hems and a
        // bright tip; up close a dark belly closes the underside.
        let shelf = |mesh: &mut Mesh,
                     root: Vec3,
                     c: Vec3,
                     dir: Vec2,
                     far: f32,
                     shade: f32,
                     roll: f32,
                     belly: bool| {
            let side = dir.perp() * (far * f.breadth);
            let col = tone * shade;
            let drop = f.droop * s * (0.8 + 0.16 * roll);
            let mid = c + point(dir * (0.46 * far), 0.);
            let ridge = (
                safe(mid + point(dir * (-0.2 * far), f.rise * far)),
                col * 1.2,
            );
            let left = (
                safe(mid + point(side * (0.9 - 0.15 * roll), -0.3 * drop)),
                col * 1.02,
            );
            let right = (
                safe(mid - point(side * (0.85 + 0.15 * roll), 0.42 * drop)),
                col * 0.72,
            );
            let end = dir * (far * (0.96 - 0.08 * roll.abs())) + look.lee * (0.4 * drop);
            let tip = (
                safe(c + point(end, f.upturn * far * 0.24 - drop)),
                col * 1.3,
            );
            let root = (root, col * 0.48);
            leaf(mesh, [root, left, ridge]);
            leaf(mesh, [root, ridge, right]);
            leaf(mesh, [ridge, left, tip]);
            leaf(mesh, [ridge, tip, right]);
            if belly {
                let under = (safe(mid - Vec3::Y * (0.5 * drop + 0.14 * far)), col * 0.4);
                leaf(mesh, [under, right, tip]);
                leaf(mesh, [under, tip, left]);
            }
        };
        let length = b.a.distance(b.b);

        if f.whorled && b.order == 0 {
            // A conifer top is a short cap over separate whorls widening
            // down the leader, each turned off the last: sky shows between
            // the tiers, and the stem shows through the sky.
            let depth = if fill {
                (0.6 * length).min(3.4 * s)
            } else {
                1.1 * s
            };
            let low = b.b.lerp(b.a, (depth / length.max(0.01)).min(1.));
            let rings = [4usize, 3, 2, 2].get(tier).copied().unwrap_or(1);
            let third = Vec2::from_angle(TAU / 3.);
            let mut dir = Vec2::from_angle(phase);
            let apex = (safe(b.b + Vec3::Y * (0.55 * s)), tone * 1.3);
            let hem = b.b.lerp(low, 0.5 / rings as f32);
            let rim = |d: Vec2| safe(hem + point(d * (0.5 * reach * (0.6 + f.breadth)), 0.));
            for shade in [1.1, 0.9, 0.66] {
                let next = dir.rotate(third);
                leaf(
                    self,
                    [
                        apex,
                        (rim(dir), tone * shade),
                        (rim(next), tone * shade * 0.85),
                    ],
                );
                dir = next;
            }
            for k in 0..rings {
                let u = (k as f32 + 1.) / (rings as f32 + 0.25);
                let c = b.b.lerp(low, u);
                dir = dir.rotate(Vec2::from_angle(1.05));
                for i in 0..3 {
                    let roll = (phase + k as f32 * 3.7 + i as f32 * 1.9).sin();
                    let far = reach * (0.62 + 0.98 * u) * (1. + 0.12 * roll);
                    let root = c + Vec3::Y * (0.3 * far);
                    let shade = 1.02 - 0.2 * u - 0.09 * i as f32;
                    shelf(self, root, c, dir, far, shade, roll, tier == 0 && i == 0);
                    dir = dir.rotate(third);
                }
            }
            return;
        }

        let socket = if b.order == 0 {
            b.b.lerp(b.a, 0.45)
        } else {
            b.a
        };
        if fill && tier < 3 && b.order > 0 {
            // One shelf hung back along the limb, on its brighter flank.
            let c = b.a.lerp(heart, 0.56 + 0.08 * (phase * 2.3).sin());
            let flank = out.perp() * roll0.signum();
            let dir = (out * 0.4 + flank).normalize_or(flank);
            shelf(
                self,
                b.a.lerp(c, 0.7),
                c,
                dir,
                reach * 0.7,
                0.66,
                roll0,
                false,
            );
        }
        let count = f.count.get(tier).copied().unwrap_or(1);
        for j in 0..count {
            let pair = j.div_ceil(2) as f32;
            let roll = (phase + j as f32 * 4.1).sin();
            if j > 0 && 0.5 + 0.5 * roll < 0.6 * look.damage {
                continue;
            }
            let sign = if j % 2 == 1 { 1. } else { -1. };
            let turn = if j == 0 {
                0.
            } else {
                sign * pair * f.splay + 0.18 * roll
            };
            let dir = out.rotate(Vec2::from_angle(turn));
            let inward = 0.5 - 0.5 * dir.dot(out);
            let far = reach * (f.far - 0.06 * pair) * (1. - 0.25 * inward);
            let stand = f.offset * reach * if j == 0 { 0.3 } else { 1. };
            let climb = s * (f.lift + f.step * pair + 0.08 * roll);
            let c = safe(heart + point(dir * stand, climb));
            let root = if j == 0 && fill {
                socket
            } else {
                safe(c + point(dir * (-0.22 * far), 0.3 * f.rise * far))
            };
            if tier <= 1 && j < 3 && (j > 0 || tier == 0) {
                let to = safe(c + point(dir * (0.35 * far), -0.08 * s));
                let w = Vec3::Y * (0.03 + 0.45 * b.end);
                self.paint([
                    (b.b - w * 0.4, look.bark * 0.65),
                    (b.b + w, look.bark * 0.96),
                    (to, look.bark * 1.12),
                ]);
            }
            let shade = (0.98 - 0.05 * j as f32) * (1. - 0.3 * inward);
            let belly = tier == 0 || (tier == 1 && j == 0);
            shelf(self, root, c, dir, far, shade, roll, belly);
        }
    }

    // A moss cushion riding the upper side of a rainforest limb.
    fn moss(&mut self, b: &Branch) {
        let moss = tint(0x5f8a2e);
        let axis = (b.b - b.a).normalize_or(Vec3::X);
        let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let top = |s: f32, lift: f32| {
            b.a.lerp(b.b, s) + Vec3::Y * ((b.start + (b.end - b.start) * s) * lift)
        };
        let girth = 0.5 * (b.start + b.end);
        let ridge = (top(0.5, 1.) + Vec3::Y * 0.16, moss * 1.3);
        for sign in [-1., 1.] {
            let flank = (top(0.5, 0.5) + side * (sign * girth), moss * 0.7);
            self.paint([(top(0.15, 1.), moss * 0.6), flank, ridge]);
            self.paint([ridge, flank, (top(0.85, 1.), moss)]);
        }
    }

    // Near-only decoration: one toe and two shoulders per flare, up to five skirt feet.
    fn roots(&mut self, land: Range, tree: Tree, family: Family, look: &Look, turn: f32) {
        let base = tree.base;
        let girth = tree.radius();
        let plant = |p| bury(land, base, p);
        let (count, spread) = match family {
            Family::Oak | Family::Rain => (6, 1.9),
            Family::Birch | Family::Larch | Family::Snag => (3, 0.7),
            Family::Spire | Family::Flag => (4, 1.1),
        };
        let moss = look.bark.lerp(tint(0x4a5a26), 0.45) * 0.8;
        for j in 0..count {
            let a = (j as f32 + turn) * TAU / count as f32;
            let at = |da: f32, d: f32, y: f32| base + point(Vec2::from_angle(a + da) * d, 1.5 + y);
            let toe = (
                plant(at(0., girth * (1. + spread) + 0.3, -0.12)),
                moss * 0.8,
            );
            let top = (at(0., girth * 0.9, 0.3 + 1.5 * girth), look.bark);
            for da in [-0.5, 0.5] {
                self.paint([(plant(at(da, girth, -0.1)), moss), top, toe]);
            }
        }
        let skirt = match family {
            Family::Rain => tint(0x4f6b2a),
            Family::Snag => tint(0x8fd03c),
            _ => return,
        };
        for j in 0..5 {
            let v = Vec2::from_angle(j as f32 * 2.4 + turn * TAU);
            let foot = (plant(base + point(v * girth, 1.25)), skirt * 0.45);
            let tip = base + point(v * (girth + 1.1), 1.7);
            let mid = foot.0.lerp(tip, 0.5) + Vec3::Y * 0.3;
            let w = point(v.perp(), 0.) * 0.18;
            self.paint([foot, (mid + w, skirt), (tip, skirt * 1.2)]);
            self.paint([foot, (tip, skirt * 1.2), (mid - w, skirt * 0.8)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn woven_fan_keeps_its_socket_and_reach_at_every_detail() {
        let base = Vec3::new(15., 88., -740.);
        let mut mesh = Mesh::default();
        for family in [Family::Spire, Family::Oak, Family::Birch, Family::Flag] {
            let h = Habit {
                family,
                age: 0.95,
                damage: 0.,
                vigor: 1.,
                light: Vec2::X,
                wind: 1.,
            };
            let tree = Tree {
                base,
                height: h.height(),
                habit: Some(h),
                n: 0.64,
                perch: None,
            };
            let paint = look(h, tree.n);
            crate::growth::grow(tree, h, |b| {
                if b.spray <= 0. || b.order == 0 {
                    return;
                }
                for tier in 0..=3 {
                    mesh.0.clear();
                    mesh.leaves(&b, base, tier, &paint, 4., true);
                    let mut attached = false;
                    for &[x, y, z, ..] in &mesh.0 {
                        let p = Vec3::new(x, y, z);
                        assert!(p.is_finite());
                        assert!(p.xz().distance(base.xz()) <= REACH);
                        attached |= p == b.a;
                    }
                    assert!(attached);
                }
            });
        }
    }
}
