//! Two views of the Vale's recruitment model. Keep actual individuals until
//! they are a few pixels wide; integrate stands on the existing bed beyond.
use super::{Bank, Mesh, tint};
use crate::ecology::{Family, Habit};
use crate::range::{Range, TREE_CELL, Tree, WIND, point};
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles, Vec4, vec2};

fn deciduous(family: Family) -> bool {
    matches!(family, Family::Larch | Family::Birch | Family::Oak)
}

// Same autumn palette and stress response as canopy::look. Keep the dead
// silver leaders distinct from the low green regeneration around them.
fn color(h: Habit, roll: f32) -> Vec3 {
    let rgb = match h.family {
        Family::Larch => 0xf4b422,
        Family::Birch => 0xa9c466,
        Family::Spire => 0x173d33,
        Family::Flag => 0x34492d,
        Family::Rain => 0x2c6a3c,
        Family::Snag => 0xa7a39b,
        Family::Oak => 0x56802d,
    };
    let tired = (0.35 * h.damage + 0.2 * (1. - h.vigor)).clamp(0., 0.5);
    tint(rgb).lerp(tint(0x8a7a48), tired) * (0.88 + 0.24 * roll)
}

// Nested prefixes of a permutation of each 8x8 parcel. Walk the same
// candidates from any approach, including west/south of the origin. Thin
// first by square distance to match forest(), then radially. Fade
// several ranks together so a 32 m shift doesn't fell a row of trees.
const TILE: f32 = TREE_CELL * 8.;

struct Stem {
    tree: Tree,
    habit: Habit,
    scale: f32,
}

pub(super) struct Stand(Vec<Stem>, Range);

impl Stand {
    pub(super) fn sample(r: Range, center: Vec2) -> Self {
        let local = (center / TREE_CELL).floor();
        let home = (center / TILE).floor();
        let mut stems = Vec::new();
        for z in -48..=48 {
            for x in -48..=48 {
                let tile = home + vec2(x as f32, z as f32);
                let delta = ((tile + 0.5) * TILE - center).abs();
                let edge = delta.max_element();
                let d = delta.length();
                if edge < 388. || d >= 2300. {
                    continue;
                }
                let slots = 50. * (1. - edge.smoothstep(450., 650.))
                    + 11. * (1. - d.smoothstep(650., 1210.))
                    + 3. * (1. - d.smoothstep(1400., 2300.));
                let start = (r.scatter(tile + 71.) * 64.) as i32;
                let stride = 2 * (r.scatter(tile - 93.) * 32.) as i32 + 1;
                // Cap each prefix separately: even a saturated parcel has
                // at most 1 / 4 / 16 representatives, in that order.
                let mut count = 0;
                for i in 0..slots.ceil() as i32 {
                    if count == 16 {
                        break;
                    }
                    if (i < 3 && count >= 1) || (i < 14 && count >= 4) {
                        continue;
                    }
                    let k = (start + stride * i) % 64;
                    let cell = tile * 8. + vec2((k % 8) as f32, (k / 8) as f32);
                    let offset = cell - local;
                    if offset.min_element() >= -70. && offset.max_element() < 70. {
                        continue;
                    }
                    let Some(tree) = r.tree(cell) else { continue };
                    let Some(habit) = tree.habit else { continue };
                    count += 1;
                    let ramp: f32 = if i >= 14 { 18. } else { 3. };
                    stems.push(Stem {
                        tree,
                        habit,
                        scale: ((slots - i as f32) / ramp.min(64. - i as f32)).min(1.),
                    });
                }
            }
        }
        Self(stems, r)
    }

    // Match the installed triangles, not just the physical bed. Reject
    // drowned sites and let a ridge hide a crown instead of lifting it.
    pub(super) fn draw(
        &self,
        mesh: &mut Mesh,
        grid: &[Vec<Vec4>],
        anchor: Vec2,
        step: f32,
        cut: glam::IVec2,
        center: Vec2,
    ) {
        for stem in &self.0 {
            let t = stem.tree;
            let p = (t.base.xz() - anchor) / step;
            let q = p.floor();
            let inner = q - cut.as_vec2();
            if q.min_element() < -40.
                || q.max_element() >= 40.
                || (inner.min_element() >= -20. && inner.max_element() < 20.)
            {
                continue;
            }
            let x = (q.x + 41.) as usize;
            let z = (q.y + 41.) as usize;
            let at = |u: usize, v: usize| grid.get(v).and_then(|row| row.get(u));
            let f = p - q;
            let (b, u, v) = if f.x > f.y {
                (at(x + 1, z), f.x, f.y)
            } else {
                (at(x, z + 1), f.y, f.x)
            };
            let (Some(a), Some(b), Some(c)) = (at(x, z), b, at(x + 1, z + 1)) else {
                continue;
            };
            let ground = *a * (1. - u) + *b * (u - v) + *c * v;
            if ground.y <= ground.w.max(0.) + 0.6 {
                continue;
            }
            // Stagger the hand-off to the simplified shape outside the
            // square. Keep the exact growth skeleton and grip in the fringe.
            let edge = (t.base.xz() - center).abs().max_element();
            if edge < 433. + 54. * (t.n * 13.).fract() {
                mesh.grown(self.1, t, stem.habit, center);
                continue;
            }
            let error = t.base.y + 1.5 - ground.y;
            let scale = stem.scale * (1. - error.abs().smoothstep(3., 12.));
            if scale > 0. {
                crown(mesh, t, stem.habit, scale, error.max(0.));
            }
        }
    }
}

fn profile(h: Habit) -> (f32, f32, Vec2) {
    use Family::*;
    match h.family {
        Spire => (3.4, 0.31, h.light),
        Larch => (4.4, 0.46, h.light),
        Oak => (6.1, 0.69, h.light),
        Rain => (5.7, 0.55, h.light),
        Birch => (3.4, 0.61, h.light * 2.7),
        Flag => (3.7, 0.46, WIND.normalize() * (1.3 + h.wind)),
        Snag => (1.6, 0.58, h.light),
    }
}

// Species-distinct distant silhouettes matching canopy.rs at the ~450 m
// hand-off: broad multi-lobed oak domes, luminous-stemmed weeping birches,
// three-tier alpine spires, open airy larches, leeward flag banners, tiered
// rainforest umbrellas, and jagged silver snags.
fn crown(mesh: &mut Mesh, t: Tree, h: Habit, scale: f32, sink: f32) {
    use Family::*;
    let (width, skirt, drift) = profile(h);
    let tone = color(h, t.n);
    let top = t.base + point(drift, t.height);
    let axis = point(Vec2::from_angle(t.n * 43.), 0.);
    let foot = t.base - Vec3::Y * sink;
    let w = axis * t.radius() * scale;
    let dead = h.family == Snag;
    let bark = match h.family {
        Snag => tone,
        Birch => tint(0xdcd6c6),
        Larch => tint(0x6f5a48),
        Spire => tint(0x47352b),
        Flag => tint(0x5d5148),
        Rain => tint(0x3f4a2b),
        Oak => tint(0x4a3a2e),
    };
    let stem_top = match h.family {
        Oak => t.base.lerp(top, 0.74),
        Rain => t.base.lerp(top, 0.84),
        Birch => t.base.lerp(top, 0.94),
        _ => top,
    };
    mesh.tri(foot - w, foot + w, stem_top, bark, 4.);
    if dead {
        let fork_a = t.base.lerp(top, 0.54);
        let fork_b = t.base.lerp(top, 0.72);
        let side = axis.cross(Vec3::Y);
        mesh.tri(
            top - w,
            fork_a,
            top + scale * (axis * 1.9 + side * 0.4) - Vec3::Y * 0.9,
            tone,
            4.,
        );
        mesh.tri(
            fork_b - w * 0.6,
            fork_b + w * 0.6,
            fork_b + scale * (-axis * 1.35 + side * 0.9) + Vec3::Y * 1.1,
            tone * 0.88,
            4.,
        );
        if h.vigor > 0.2 {
            let sprout = tint(0x86c63e);
            let base = t.base + Vec3::Y * 1.5;
            mesh.paint([
                (base - w * 1.6, sprout * 0.58),
                (base + w * 1.6, sprout * 0.92),
                (
                    base + Vec3::Y * (1.8 * scale) + axis * (0.9 * scale),
                    sprout * 1.24,
                ),
            ]);
        }
        return;
    }
    let basin = crate::ecology::cedar_basin(t.base.xz());
    let spread = if basin { 1. + 0.22 * h.vigor } else { 1. };
    let width = (width * spread).min(crate::growth::REACH - drift.length());
    let radius = width * scale * (0.52 + 0.48 * h.vigor) * (t.height * 0.086).min(1.);
    // Stagger whole faces from the tree's stable roll, independent of scale and sink.
    let seasonal = deciduous(h.family);
    let mut rank = t.n;
    let ragged = (t.n * 57.).fract();
    let paint = |mesh: &mut Mesh, rank: &mut f32, face: [(Vec3, Vec3); 3]| {
        if seasonal {
            // Keep even the highest rank below 23 after f32 rounding.
            let mat = 22. + rank.clamp(0., 1. - 1. / 65536.);
            mesh.0
                .extend(face.map(|(p, c)| [p.x, p.y, p.z, c.x, c.y, c.z, mat]));
            *rank = (*rank + 0.618_034).fract();
        } else {
            mesh.paint(face);
        }
    };
    let tier = |mesh: &mut Mesh,
                rank: &mut f32,
                tip: Vec3,
                center: Vec3,
                ray: Vec3,
                shade: f32,
                split_shoulder: bool| {
        let side = ray.cross(Vec3::Y) * super::HEX_SIDE;
        let col = tone * shade;
        let r_len = ray.length();
        let a = (center + ray - Vec3::Y * (r_len * 0.28 * ragged), col * 0.68);
        let b = (
            center + (side - ray * 0.5) * (1. - 0.22 * ragged),
            col * 0.88,
        );
        let c = (
            center - (ray * 0.5 + side) * (0.76 + 0.22 * ragged) + Vec3::Y * (r_len * 0.24),
            col * 0.52,
        );
        let peak = (tip, col * 1.2);
        if split_shoulder {
            paint(mesh, rank, [b, c, peak]);
            let shoulder = tip.lerp(center, 0.29 + 0.22 * t.n) + ray * 0.67;
            let lit = (shoulder, col * 1.07);
            paint(mesh, rank, [a, b, lit]);
            paint(mesh, rank, [lit, b, peak]);
            paint(mesh, rank, [c, a, lit]);
            paint(mesh, rank, [c, lit, peak]);
        } else {
            paint(mesh, rank, [a, b, peak]);
            paint(mesh, rank, [b, c, peak]);
            paint(mesh, rank, [c, a, peak]);
        }
    };
    let skirt = if basin { skirt - 0.09 * h.vigor } else { skirt };
    let rim = t.base.lerp(top, skirt);
    let side = axis.cross(Vec3::Y);

    match h.family {
        Spire => {
            // Three narrow, crisp, stepped steeple tiers with rhythmic notches.
            tier(
                mesh,
                &mut rank,
                rim.lerp(top, 0.54),
                rim,
                axis * (radius * 0.98),
                0.88,
                basin,
            );
            tier(
                mesh,
                &mut rank,
                rim.lerp(top, 0.82),
                rim.lerp(top, 0.34),
                (side * 0.78 - axis * 0.62) * (radius * 0.72),
                0.98,
                false,
            );
            tier(
                mesh,
                &mut rank,
                top,
                rim.lerp(top, 0.64),
                (-axis * 0.7 - side * 0.71) * (radius * 0.44),
                1.08,
                false,
            );
        }
        Larch => {
            // Airy, open two-tier golden crown with a light gap between whorls.
            tier(
                mesh,
                &mut rank,
                rim.lerp(top, 0.58),
                rim,
                axis * (radius * 1.04),
                0.92,
                basin,
            );
            tier(
                mesh,
                &mut rank,
                top,
                rim.lerp(top, 0.48),
                (-axis * 0.82 + side * 0.57) * (radius * 0.74),
                1.08,
                false,
            );
        }
        Oak => {
            // Broad, flat-domed multi-lobed parkland crown over a visible fork.
            let fork_root = t.base.lerp(top, skirt * 0.78);
            let lobe_a = rim + axis * (radius * 0.46) + Vec3::Y * ((top.y - rim.y) * 0.22);
            let lobe_b =
                rim - (axis * 0.38 - side * 0.42) * radius + Vec3::Y * ((top.y - rim.y) * 0.3);
            mesh.tri(
                fork_root - w * 0.5,
                fork_root + w * 0.5,
                lobe_a,
                bark * 0.82,
                4.,
            );
            // Broad central flattened dome.
            tier(
                mesh,
                &mut rank,
                top,
                rim + Vec3::Y * ((top.y - rim.y) * 0.14),
                axis * (radius * 0.86),
                1.04,
                basin,
            );
            // Offset asymmetric shoulder clouds creating a wide rounded skyline.
            let rise = (top.y - rim.y) * 0.68;
            tier(
                mesh,
                &mut rank,
                lobe_a + Vec3::Y * rise,
                lobe_a - Vec3::Y * (rise * 0.16),
                (axis * 0.6 + side * 0.8) * (radius * 0.62),
                0.92,
                false,
            );
            tier(
                mesh,
                &mut rank,
                lobe_b + Vec3::Y * (rise * 0.88),
                lobe_b - Vec3::Y * (rise * 0.14),
                (-side * 0.75 - axis * 0.66) * (radius * 0.58),
                0.84,
                false,
            );
        }
        Rain => {
            // Two broad, overhanging horizontal rainforest pagoda terraces.
            let mid = rim.lerp(top, 0.52);
            tier(
                mesh,
                &mut rank,
                rim.lerp(top, 0.58),
                rim,
                axis * (radius * 1.06),
                0.86,
                basin,
            );
            tier(
                mesh,
                &mut rank,
                top,
                mid + side * (radius * 0.14),
                (side * 0.85 - axis * 0.52) * (radius * 0.82),
                1.04,
                false,
            );
        }
        Birch => {
            // Slender, tall, pendulous two-veil silhouette revealing the pale stem.
            let lean = point(drift.normalize_or(Vec2::X) * (radius * 0.18), 0.);
            tier(
                mesh,
                &mut rank,
                rim.lerp(top, 0.66) + lean * 0.5,
                rim - Vec3::Y * (radius * 0.25),
                axis * (radius * 0.78),
                0.92,
                basin,
            );
            tier(
                mesh,
                &mut rank,
                top + lean,
                rim.lerp(top, 0.44) + lean * 0.6,
                (-axis * 0.65 + side * 0.76) * (radius * 0.58),
                1.06,
                false,
            );
        }
        Flag => {
            // Wind-sheared horizontal leeward banners streaming purely downwind.
            let lee = point(WIND.normalize_or(Vec2::X), 0.);
            let cross = lee.cross(Vec3::Y);
            for (u, len_k, shade) in [(0.62, 1.05, 0.88), (0.86, 0.92, 1.06)] {
                let root = t.base.lerp(top, u);
                let len = radius * 1.38 * len_k;
                let half_w = radius * (0.46 * len_k);
                let thick = (top.y - rim.y) * 0.26 * len_k;
                let col = tone * shade;
                let tail = root + lee * len - Vec3::Y * (thick * 0.35 * ragged);
                let crest = root + lee * (0.34 * len) + Vec3::Y * (thick * 0.72);
                let left = root + lee * (0.42 * len) + cross * half_w;
                let right = root + lee * (0.38 * len)
                    - cross * (half_w * (0.8 + 0.2 * ragged))
                    - Vec3::Y * (thick * 0.25);
                paint(
                    mesh,
                    &mut rank,
                    [(root, col * 0.52), (left, col * 0.94), (crest, col * 1.18)],
                );
                paint(
                    mesh,
                    &mut rank,
                    [(root, col * 0.52), (crest, col * 1.18), (right, col * 0.68)],
                );
                paint(
                    mesh,
                    &mut rank,
                    [(crest, col * 1.18), (left, col * 0.94), (tail, col * 1.28)],
                );
                paint(
                    mesh,
                    &mut rank,
                    [(crest, col * 1.18), (tail, col * 1.28), (right, col * 0.68)],
                );
            }
        }
        Snag => {}
    }
}

// A separate opaque skin on the same diagonal as the bed. Every margin
// dives under the slope, so no cut edge is left standing in the air;
// never alter a terrain vertex, water height or normal.
const SUNK: f32 = 7.;

#[derive(Clone, Copy)]
pub(super) struct Cover {
    bed: Vec3,
    // Metres above the bed; negative is buried.
    rise: f32,
    // Tone and deciduousness. None where nothing grows: the buried hem
    // borrows the stand it borders.
    stand: Option<(Vec3, bool)>,
}

impl Cover {
    fn raised(self) -> bool {
        self.rise >= 0.5 // light.wgsl's minimum visible depth
    }

    // 23 evergreen, 24 deciduous. The fraction carries the rise over
    // -128..128 m; light.wgsl interpolates it to fray the thin hem.
    fn vertex(self, host: (Vec3, bool)) -> [f32; 7] {
        let (tone, bare) = self.stand.unwrap_or(host);
        let base = if bare { 24. } else { 23. };
        let depth = ((self.rise + 128.) / 256.).clamp(0., 0.999);
        let Vec3 { x, y, z } = self.bed;
        [x, y + self.rise, z, tone.x, tone.y, tone.z, base + depth]
    }

    pub(super) fn sample(r: Range, center: Vec2, (v, water): Bank) -> Option<Self> {
        let [x, y, z, nx, ny, nz, _] = v;
        let p = vec2(x, z);
        let delta = (p - center).abs();
        let d = delta.length();
        let edge = delta.max_element();
        let limit = 1.5 * super::BLOCK;
        // Keep one full outer cell for triangles crossing the fade boundary.
        if d < 520. || edge >= limit + 256. {
            return None;
        }
        let vale = r.vale?;
        // Unfit ground still gets a buried vertex. Dropping it would shed
        // every triangle around it and leave their raised edges hovering.
        // Both surfaces use the same diagonal. Bound rise by dry clearance
        // at *every* corner so positive interpolated rise implies dry bed.
        let dry = y - water.max(0.) - 1.;
        let hem = Self {
            bed: Vec3::new(x, y, z),
            rise: dry.min(-SUNK),
            stand: None,
        };
        // The intersection over all block snaps is a square, not a disc:
        // 10240 - 2560 = 7680 m per axis (10861 m diagonally). Never
        // follow the block snap or drop a neighbour needed to close the hem.
        if edge >= limit || !(5. ..610.).contains(&y) || dry < 1. || ny < 0.77 {
            return Some(hem);
        }
        let slope = -vec2(nx, nz) / ny;
        let Some((h, probability)) = r.cohort(vale, p, (y, slope, water)) else {
            return Some(hem);
        };
        let fade = d.smoothstep(520., 1050.) * (1. - edge.smoothstep(limit - 1400., limit));
        // Thin toward each limit, reaching nothing exactly at its cutoff.
        let fit = ny.smoothstep(0.77, 0.84)
            * (y - water).min(6.).smoothstep(2., 6.)
            * y.smoothstep(5., 11.)
            * (1. - y.smoothstep(575., 610.));
        // At grazing incidence closure depends on crown diameter across
        // the sightline. Three rows of sites; broad oaks need fewer stems
        // than spires, and broken forks shouldn't become a solid roof.
        let width = 2. * profile(h).0 * (0.52 + 0.48 * h.vigor);
        let closure = (3. * probability * width / TREE_CELL).min(1.);
        let mass = closure.sqrt() * fade * fit;
        let rise = ((h.height() - 1.5 + SUNK) * mass - SUNK).min(dry);
        let tone = color(h, h.age) * (0.52 + 0.41 * mass);
        // Continuous relief changes colour per vertex, never sheds triangles.
        Some(Self {
            bed: hem.bed,
            rise,
            stand: Some((tone, deciduous(h.family))),
        })
    }

    pub(super) fn emit(
        mesh: &mut Mesh,
        [a, b, c, d]: [Option<Self>; 4],
        seam: Option<&std::collections::HashMap<glam::IVec2, Self>>,
    ) {
        let (Some(u), Some(w)) = (a, c) else { return };
        let span = w.bed.x - u.bed.x;
        for v in [b, d].into_iter().flatten() {
            // Test the installed bed triangle before splitting its rim.
            let change = vec2(u.bed.y - v.bed.y, w.bed.y - v.bed.y);
            let steep = change.length_squared() > (0.84 * span).powi(2);
            if let Some(rim) = seam {
                let mid = |a: Self| rim.get(&((a.bed + v.bed).xz() * 0.5).as_ivec2());
                if let Some(&m) = mid(u) {
                    Self::face(mesh, [u, m, w], steep);
                    Self::face(mesh, [m, v, w], steep);
                    continue;
                }
                if let Some(&m) = mid(w) {
                    Self::face(mesh, [u, v, m], steep);
                    Self::face(mesh, [u, m, w], steep);
                    continue;
                }
            }
            Self::face(mesh, [u, v, w], steep);
        }
    }

    fn face(mesh: &mut Mesh, face @ [u, v, w]: [Self; 3], steep: bool) {
        if !face.iter().any(|k| k.raised()) {
            return;
        }
        let Some(host) = face.iter().find_map(|k| k.stand) else {
            return;
        };
        let [i, j, k] = face.map(|k| k.vertex(host));
        if !steep {
            mesh.0.extend([i, j, k]);
            return;
        }
        // Fold the middle of cliffs under the bed without losing shared edges.
        let top = u.rise.max(v.rise).max(w.rise);
        let pit = Self {
            bed: (u.bed + v.bed + w.bed) / 3.,
            rise: (-(4. * top + SUNK)).min((u.rise + v.rise + w.rise) / 3.),
            stand: Some(host),
        }
        .vertex(host);
        mesh.0.extend([i, j, pit, j, k, pit, k, i, pit]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parcels_never_repeat_a_tree_or_borrow_from_the_near_square() {
        let center = vec2(-352., -768.);
        let r = Range::highlands(17);
        let origin = (center / TREE_CELL).floor() * TREE_CELL;
        let mut seen = std::collections::HashSet::new();
        for stem in Stand::sample(r, center).0 {
            let p = stem.tree.base.xz();
            assert!((p - origin).abs().max_element() >= 70. * TREE_CELL);
            assert!(seen.insert(p.to_array().map(f32::to_bits)));
            assert!(!r.surface(p).wet());
        }
        assert!(!seen.is_empty());
    }

    #[test]
    fn stand_skin_buries_flooded_cliff_and_gate_samples() {
        let r = Range::highlands(17);
        let gate = r.vale.expect("highlands").gate;
        let sample = |p: Vec2, up, water| {
            let bank = ([p.x, 80., p.y, 0., up, 0., 1.], water);
            Cover::sample(r, p - Vec2::X * 1500., bank)
        };
        let p = vec2(-1800., -2200.);
        let raised = |p, up, water| sample(p, up, water).is_some_and(Cover::raised);
        assert!(sample(p, 1., 0.).is_some());
        assert!(!raised(p, 1., 81.));
        assert!(!raised(p, 0.3, 0.));
        assert!(!raised(gate + Vec2::X, 1., 0.));
        // In range, an unfit sample is a buried vertex, never a hole.
        assert!(sample(p, 0.3, 0.).is_some());
    }
}
