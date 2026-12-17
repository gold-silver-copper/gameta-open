//! Metre-scale talus and plants on the innermost terrain ring.
use crate::plumage::{Mesh, tint};
use crate::range::{Range, WIND, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

// Sample the actual NW-SE triangle split, not the curved bed between vertices.
pub fn soil(r: Range, p: Vec2) -> (f32, Vec2) {
    let (y, slope, _) = facet(r, p);
    (y, slope)
}

/// Soil and highest water vertex on the same triangle.
pub(super) fn facet(mut r: Range, p: Vec2) -> (f32, Vec2, f32) {
    // Choose the surface by the root, not the individual corner: a
    // perimeter vertex has different heights on the two sides of the seam.
    r.reach = r.reach.filter(|reach| reach.edge(p) >= 0.);
    let q = p.floor();
    let f = p - q;
    let a = r.lattice(q);
    let c = r.lattice(q + Vec2::ONE);
    let b = r.lattice(q + if f.x > f.y { Vec2::X } else { Vec2::Y });
    let slope = if f.x > f.y {
        vec2(b.bed - a.bed, c.bed - b.bed)
    } else {
        vec2(c.bed - b.bed, b.bed - a.bed)
    };
    let water = a.water_y.max(b.water_y).max(c.water_y);
    (a.bed + f.dot(slope), slope, water)
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

struct Site {
    root: Vec3,
    slope: Vec2,
    size: f32,
    angle: f32,
    bend: Vec2,
}
impl Site {
    fn at(&self, offset: Vec2, height: f32) -> Vec3 {
        self.root + point(offset, height + offset.dot(self.slope)) * self.size
    }
    fn dir(&self, angle: f32) -> Vec2 {
        Vec2::from_angle(self.angle + angle)
    }
    fn rock(&self, m: &mut Mesh, v: f32) {
        const TALUS: f32 = 11.;
        let stone = tint(0x595362).lerp(tint(0x958777), v);
        // A broken brow above a darker skirt. Keep the same fractures
        // through each layer, tilted with the slope that exposed them.
        let height = 0.12 + v * 0.25;
        let length = 0.25 + 0.26 * (v * 17.).sin().abs();
        let width = 0.16 + 0.16 * (v * 8.).cos().abs();
        let column = |j: i32| {
            let sector = j as f32 * TAU / 6.;
            let t = sector + 0.22 * (sector * 3. + v * 15.).sin();
            let d = self.dir(t) * vec2(length, width) * (0.85 + 0.26 * (2. * t + v * 8.).cos());
            let tilt = (t + 7. * v).sin();
            let at = |radius: f32, h: f32| {
                self.at(
                    d * radius + vec2(h * 0.18, 0.),
                    h - 0.14 * height + radius * height * 0.27 * tilt,
                )
            };
            [
                at(1., -0.11),
                at(1.02, height * 0.31),
                at(0.91, height * 0.48),
                at(0.64, height * 0.84),
            ]
        };
        let top = self.at(self.dir(1.) * 0.074, height * 0.86);
        let first = column(0);
        let mut left = first;
        for (j, right) in (1..6).map(column).chain([first]).enumerate() {
            let [mut a, a1, a2, a3] = left;
            let [mut b, b1, b2, b3] = right;
            for (d, c, light) in [(a1, b1, 0.57), (a2, b2, 0.81), (a3, b3, 1.04)] {
                m.tri(a, b, c, stone * light, TALUS);
                m.tri(a, c, d, stone * (light * 0.96), TALUS);
                (a, b) = (d, c);
            }
            m.tri(
                a,
                b,
                top,
                stone.lerp(tint(0xa7aa82), 0.08 + 0.13 * (j % 2) as f32),
                TALUS,
            );
            left = right;
        }
    }
    fn flowers(&self, m: &mut Mesh, v: f32) {
        let petal = tint(if v < 0.36 {
            0x8982ed
        } else if v < 0.72 {
            0xffcc59
        } else {
            0xffe5e5
        });
        let green = tint(0x609247);
        for k in 0..3 {
            let d = self.dir(k as f32 * 2.4);
            let side = d.perp() * 0.005;
            let foot = d * 0.023;
            let tip = self.at(
                d * (0.09 + 0.021 * k as f32) + self.bend,
                0.19 + 0.05 * k as f32,
            );
            m.tri(
                self.at(foot - side, -0.016),
                self.at(foot + side, -0.016),
                tip,
                green,
                0.,
            );
            let node = self.at(foot, 0.).lerp(tip, 0.26);
            let leaf = node + point(d * 0.078, 0.046) * self.size;
            let rib = node.lerp(leaf, 0.53);
            for s in [-1., 1.] {
                m.tri(
                    node,
                    rib + point(side * (2.7 * s), -0.006) * self.size,
                    leaf,
                    green * (1. + 0.1 * s),
                    0.,
                );
            }
            for j in 0..5 {
                let ray = self.dir(j as f32 * TAU / 5. + k as f32);
                let bloom = self.size * (0.36 + 0.35 * v);
                let along = |r, w, h| {
                    tip + point(ray * r + ray.perp() * w, h + r * ray.dot(d) * 0.44) * bloom
                };
                let inner = along(0.008, 0., 0.);
                let a = along(0.036, -0.017, 0.012);
                let b = along(0.036, 0.017, 0.012);
                m.tri(inner, a, b, petal * 0.88, 0.);
                m.tri(a, along(0.054, 0., 0.015), b, petal, 0.);
                m.tri(
                    tip + Vec3::Y * (0.009 * bloom),
                    along(0.012, -0.009, 0.),
                    along(0.012, 0.009, 0.),
                    tint(0xffad36),
                    0.,
                );
            }
        }
    }
    fn fern(&self, m: &mut Mesh) {
        for j in 0..5 {
            let d = self.dir(j as f32 * 2.4);
            let frond = |t: f32| {
                self.at(
                    d * (0.31 * t) + self.bend * t * t,
                    t * (0.49 - 0.32 * t) - 0.012,
                )
            };
            let green = tint(0x39764b) * (0.91 + 0.057 * j as f32);
            m.tri(
                frond(0.),
                frond(0.53) + point(d.perp() * 0.01, 0.) * self.size,
                frond(1.),
                green,
                0.,
            );
            for k in 1..5 {
                let t = k as f32 * 0.18;
                for s in [-1., 1.] {
                    let end = frond(t + 0.18)
                        + point(d.perp() * (s * 0.087 * (1. - t)), 0.015) * self.size;
                    m.tri(
                        frond(t),
                        end,
                        frond(t + 0.13),
                        green * (1. + 0.29 * t + 0.08 * s),
                        0.,
                    );
                }
            }
        }
    }
    fn reeds(&self, m: &mut Mesh) {
        for j in 0..9 {
            let d = self.dir(j as f32 * 2.4);
            let foot = d * (0.028 + 0.008 * j as f32);
            let w = d.perp() * 0.014;
            let h = 0.34 + 0.055 * (j % 4) as f32;
            let mid = foot + d * 0.039 + self.bend * 0.26;
            let top = self.at(foot + d * 0.12 + self.bend * 1.8, h);
            let a = self.at(mid - w, h * 0.53);
            let b = self.at(mid + w, h * 0.53);
            let straw = tint(0x778944).lerp(tint(0xd9b86a), (j % 4) as f32 * 0.24);
            m.tri(self.at(foot, -0.018), a, b, straw * 0.8, 0.);
            m.tri(a, b, top, straw, 0.);
            if j % 3 == 0 {
                let shoulder = top + Vec3::Y * (0.04 * self.size);
                let edge = point(w, 0.) * self.size;
                m.tri(top, shoulder - edge, shoulder + edge, tint(0x825e37), 0.);
                m.tri(
                    shoulder - edge,
                    shoulder + edge,
                    shoulder + Vec3::Y * (0.06 * self.size),
                    tint(0xb4945b),
                    0.,
                );
            }
        }
    }
}

pub fn draw(mesh: &mut Mesh, land: Range, viewer: Vec3, travel: f32) {
    let agl = viewer.y - land.floor(viewer.xz());
    if agl >= 16. {
        return;
    }
    let cell = (viewer.xz() / 2.).floor();
    for z in -5..=5 {
        for x in -5..=5 {
            let q = cell + vec2(x as f32, z as f32);
            let hash = |k| land.scatter(q + vec2(37., 91.) * k);
            let p = (q + vec2(hash(1.), hash(2.))) * 2.;
            let dist = p.distance(viewer.xz());
            if dist >= 10. {
                continue;
            }
            let (y, slope) = soil(land, p);
            let above = y - land.surface(p).water_y;
            let grade = slope.length();
            if slope.length_squared() > 1.44 || above < 0.17 + 0.65 * grade {
                continue;
            }
            let v = hash(3.);
            let reeds = above < 3.5 && slope.length_squared() < 0.44 && v < 0.85;
            let rock = !reeds && (y > 340. || v < (0.14 + grade * 0.37 + y * 0.0008).min(0.92));
            // Only vegetation gives way underfoot. Talus keeps its shadow geometry.
            if !rock && dist <= 0.8 {
                continue;
            }
            let near = if rock { 1. } else { ease((dist - 0.8) / 0.7) };
            let fade = ease((10. - dist) / 3.) * near * ease((16. - agl) / 6.);
            let mut site = Site {
                root: point(p, y),
                slope,
                size: fade * (0.68 + hash(4.) * 0.6),
                angle: v * TAU,
                bend: Vec2::ZERO,
            };
            if rock {
                site.rock(mesh, hash(6.));
                continue;
            }
            let wave = (p - WIND.normalize() * travel).dot(vec2(0.39, 0.23)).sin();
            site.bend = land.prevailing() * (0.008 + wave * 0.005);
            let moist =
                (p.x * 0.17 + (p.y * 0.083).sin()).cos() * 0.22 + 0.49 - 0.22 * grade - y * 0.0007;
            if reeds {
                site.reeds(mesh);
            } else if moist + 0.23 * hash(5.) > 0.66 && y < 235. {
                site.fern(mesh);
            } else {
                site.flowers(mesh, hash(7.));
            }
        }
    }
}

#[test]
fn talus_keeps_its_world_geometry_underfoot() {
    let land = Range::new(1);
    let triangles = |eye: Vec2| {
        let mut mesh = Mesh::default();
        draw(&mut mesh, land, point(eye, land.floor(eye) + 1.), 0.);
        let (faces, _) = mesh.0.as_chunks::<3>();
        faces
            .iter()
            .filter(|[[_, _, _, _, _, _, material], ..]| *material == 11.)
            .map(|tri| tri.map(|[x, y, z, ..]| Vec3::new(x, y, z)))
            .collect::<Vec<_>>()
    };
    // Walk over a real face, not a guessed scatter site or a plant.
    let target = [Vec2::ZERO, Vec2::X * 16., Vec2::Y * 16.]
        .into_iter()
        .find_map(|eye| {
            triangles(eye).into_iter().find_map(|[a, b, c]| {
                let p = (a + b + c).xz() / 3.;
                let area = (b - a).cross(c - a).y.abs();
                ((3.0..6.0).contains(&p.distance(eye)) && area > 0.0001).then_some(p)
            })
        })
        .expect("a full-size talus face on the dry shelf");
    // Compare the local patch only: distant cells can enter or leave the draw.
    let patch = |offset: f32| {
        triangles(target + Vec2::X * offset)
            .into_iter()
            .filter(|tri| tri.iter().all(|v| v.xz().distance(target) < 1.6))
            .collect::<Vec<_>>()
    };
    let full = patch(-3.);
    assert!(!full.is_empty());
    for offset in [-1.2, -0.6, 0., 0.6, 1.2] {
        assert_eq!(patch(offset), full, "walk offset {offset}");
    }
}
