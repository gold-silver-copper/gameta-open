//! Light gaps on the cedar moraine. Only potential stems compete: neither
//! seedling survival nor crown growth ever calls back into Range::tree.
use crate::range::{Perch, Range, Tree, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};

const VETERAN: f32 = 0.992;

pub(crate) struct Limb {
    pub a: Vec3,
    pub b: Vec3,
    pub start: f32,
    pub end: f32,
    pub fan: f32,
    pub silver: bool,
}

impl Tree {
    pub(crate) fn ancient(self) -> bool {
        self.height > 34.
    }
}

impl Range {
    // A survivor on the front shoulder. Prefer high ground with room for
    // a full crown, not the tallest site at any cost (often on the back).
    #[cfg(test)]
    pub(crate) fn skyline(self, stand: Vec2) -> Option<Vec2> {
        let aim = stand + vec2(18., 21.);
        let origin = (aim / crate::range::TREE_CELL).floor();
        let vale = self.vale?;
        (-5..=5)
            .flat_map(|z| (-5..=5).map(move |x| origin + vec2(x as f32, z as f32)))
            .filter_map(|cell| {
                let (p, n) = self.tree_site(cell);
                if n < 0.27 || vale.stand(p) < 0.5 || vale.bare(p) {
                    return None;
                }
                let ground = self.surface(p);
                let score = ground.bed - p.distance(aim) * 0.31;
                (!ground.wet() && (5. ..201.).contains(&ground.bed)).then_some((cell, score))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(cell, _)| cell)
    }

    #[cfg(test)]
    pub fn elder(self) -> Option<Perch> {
        self.tree(self.elder_cell?)?.perch
    }

    fn age(self, cell: Vec2) -> f32 {
        self.scatter(cell + vec2(83., 113.))
    }

    // Conservative and terrain-free: also used by the swept wood query.
    pub(crate) fn old_site(self, cell: Vec2) -> bool {
        self.vale.is_some() && self.age(cell) > VETERAN
    }

    fn gap(self, site: Vec2) -> bool {
        let (Some(cell), Some(vale)) = (self.elder_cell, self.vale) else {
            return false;
        };
        let root = self.tree_site(cell).0;
        let d = site - root;
        if d.length_squared() > 84. * 84. {
            return false;
        }
        let lane = |axis: Vec2, length: f32, width: f32| {
            let along = d.dot(axis).clamp(0., length);
            (d - axis * along).length_squared() < width * width
        };
        // The broken canopy extends back past the arm: room to miss and
        // fly through, not a cul-de-sac in front of the grip.
        d.length_squared() < 23. * 23.
            || lane(-root.normalize_or(Vec2::NEG_Y), 50., 16.)
            || lane(
                (vale.river(-448.) - root).normalize_or(Vec2::NEG_X),
                64.,
                14.,
            )
            || lane(Vec2::NEG_Y, 33., 13.)
    }

    pub(crate) fn cedar(self, cell: Vec2, base: Vec3, n: f32, stand: f32) -> Option<Tree> {
        let p = base.xz();
        if self.elder_cell == Some(cell) {
            // The stripped arm points slightly towards the summit, across
            // the inbound line and nearly along the outbound one.
            let root = base + Vec3::Y * 39.;
            let axis = vec2(-1., 0.23).normalize();
            let joint = root + point(axis * 4.25, 1.9);
            let perch = Some(Perch {
                root,
                joint,
                tip: joint + point(axis * 3.32, 0.),
                radius: 0.32,
            });
            return Some(Tree {
                base,
                height: 58.,
                habit: None,
                n,
                perch,
            });
        }
        let age = self.age(cell);
        let moisture = self.noise(p * 0.008) + 0.34 * self.noise(p * 0.037);
        if self.gap(p) || moisture + 0.44 * n + 0.64 * stand < 1.02 {
            return None;
        }
        // A sapling in another stem's root plate loses. Outside it,
        // competition for the same light lifts the live crown instead.
        let veteran = age > VETERAN && stand > 0.38;
        let mut pressure = 0.;
        for z in -2..=2 {
            for x in -2..=2 {
                let other = cell + vec2(x as f32, z as f32);
                let (q, roll) = self.tree_site(other);
                if other == cell || roll < 0.27 {
                    continue;
                }
                let priority = self.age(other);
                let d = p.distance_squared(q);
                let spacing = if veteran { 16. } else { 5.6 + priority * 2. };
                if priority > age && d < spacing * spacing {
                    return None;
                }
                pressure += priority * (1. - d / 169.).max(0.);
            }
        }
        let limit = 257.5 - base.y;
        let height = if veteran && limit > 38. {
            (39. + 8. * n).min(limit)
        } else {
            (6. + stand * (5. + pressure.min(4.)) + age * (6. + 10. * stand)).min(limit)
        };
        let perch = if height <= 16. && self.bears_bough(cell) {
            self.bough(cell, base, height)
        } else {
            None
        };
        Some(Tree {
            base,
            habit: None,
            height,
            n,
            perch,
        })
    }

    // Integrate occupied sky sectors. The oldest tree samples across the
    // clearing; its neighbours compete at the spacing of individual stems.
    pub(crate) fn light_gap(self, cell: Vec2, tree: Tree) -> Vec2 {
        let mut light = Vec2::from_angle(tree.n * 17.) * 0.28;
        let stride = if self.elder_cell == Some(cell) {
            3.
        } else {
            1.
        };
        for z in -2..=2 {
            for x in -2..=2 {
                let other = cell + vec2(x as f32, z as f32) * stride;
                let (q, n) = self.tree_site(other);
                let d = tree.base.xz() - q;
                let weight = (1. - d.length_squared() / (225. * stride * stride)).max(0.);
                if n >= 0.27 && weight > 0. && !self.gap(q) {
                    light += d.normalize_or_zero() * (weight * self.age(other));
                }
            }
        }
        light.normalize_or(Vec2::X)
    }

    /// Every segment here is solid, including the buttresses. Fans denote
    /// soft sprays at the growing ends only. Perch itself owns the bare arm.
    pub(crate) fn scaffold(self, cell: Vec2, t: Tree, mut emit: impl FnMut(Limb)) {
        let h = t.height;
        let r = t.radius();
        let main = t.perch.is_some();
        let sun = self.light_gap(cell, t);
        let side = if main {
            vec2(1., -0.24 + sun.y * 0.12).normalize()
        } else {
            sun
        };
        let axis = |u: f32| t.base + Vec3::Y * (h * u);
        let mut limb = |a, b, start, end, fan, silver| {
            emit(Limb {
                a,
                b,
                start,
                end,
                fan,
                silver,
            });
        };
        for i in 0..5 {
            let ray = Vec2::from_angle(i as f32 * 2.51 + t.n * 6.);
            let mut toe = t.base + point(ray * (2.3 + t.n), -0.4);
            // On downhill slopes, tuck the shared cap centre just inside dry ground.
            let ground = self.surface(toe.xz());
            if !ground.wet() && toe.y > ground.bed {
                toe.y = ground.bed - 0.05;
            }
            limb(axis(0.105), toe, r * 0.68, 0.27, 0., false);
        }
        let fork = axis(0.735);
        let snag = axis(0.87) + point(-side * 0.7, 0.);
        limb(t.base, axis(0.16), r, r * 0.83, 0., false);
        limb(axis(0.16), fork, r * 0.83, r * 0.57, 0., false);
        limb(fork, snag, r * 0.57, r * 0.41, 0., false);
        let splinter = axis(1.) + point(-side * 1.55, 0.);
        limb(snag, splinter, r * 0.41, 0.13, 0., true);
        let spur = axis(0.941) + point(side * 1.9, 0.);
        limb(snag, spur, 0.29, 0.06, 0., true);
        if main {
            let crook = snag + point(-side * 2.4, 2.7);
            limb(snag, crook, 0.33, 0.22, 0., true);
            limb(crook, crook + point(-side * 1.2, 3.1), 0.22, 0.05, 0., true);
            limb(crook, crook + point(-side * 2.8, 1.1), 0.16, 0.04, 0., true);
        }

        // The surviving forks run out into daylight then turn up. The
        // far fork on the landmark recedes behind the open landing arm.
        let back = if main { vec2(-0.8, -0.6) } else { -side };
        let scale = h / 58.;
        for (dir, u, v, reach, spread) in [
            (side, 0.66, 0.965, 6.95, 6.6),
            (back, 0.76, 0.887, 6.6, 5.7),
            (side.perp(), 0.49, 0.59, 5.2, 4.8),
            (-side.perp(), 0.55, 0.71, 6.2, 5.3),
            (-side, 0.38, 0.49, 6.8, 5.5),
            (side, 0.34, 0.54, 5.9, 6.3),
        ] {
            let ray = (dir + 0.21 * sun).normalize_or(dir);
            let elbow = axis(u + 0.042) + point(ray * (reach * 0.7), 0.);
            let exposure = ray.dot(sun);
            let lift = if main { 0. } else { (exposure - 0.5) * 0.055 };
            let crown = axis(v + lift) + point(ray * reach, 0.);
            let radius = r * (0.2 + 0.16 * u);
            limb(axis(u), elbow, radius, radius * 0.81, 0., false);
            let fan = spread * scale * (1. + 0.17 * exposure);
            limb(elbow, crown, radius * 0.81, 0.115, fan, false);
            if v - u > 0.15 {
                let bud = elbow.lerp(crown, 0.46);
                let tip = bud + point(ray.perp() * (2.8 * scale), 1.6);
                limb(bud, tip, radius * 0.55, 0.09, 4.6 * scale, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wood::hit;

    #[test]
    fn exposed_arm_has_support_and_clear_departure() {
        for seed in 0..12 {
            let land = Range::highlands(seed);
            let p = land.elder().expect("landmark grip");
            let mid = p.joint.lerp(p.tip, 0.5);
            let (t, n) = hit(land, mid + Vec3::Y * 4., mid, 0.).expect("solid grip");
            assert!((4. * (1. - t) - p.radius).abs() < 0.001 && n.y > 0.99);
            let falls = land.vale.expect("vale").river(-448.);
            let out = (falls - mid.xz()).normalize();
            let start = mid + Vec3::Y * (p.radius + 0.28);
            assert!(hit(land, start, start + point(out * 24., 3.), 0.24).is_none());
        }
    }
}
