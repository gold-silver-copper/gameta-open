//! Rays against the region's own triangles, on the CPU: what the probes
//! (probe.rs) are traced with when a region is built. A tree of boxes
//! over the triangles; no GPU and no ray-tracing hardware is asked for.

use glam::Vec3;

pub struct Tri {
    a: Vec3,
    ab: Vec3,
    ac: Vec3,
    /// Glass lets light through in this colour; stone stops it.
    pub tint: Option<Vec3>,
}

impl Tri {
    pub fn new([a, b, c]: [Vec3; 3], tint: Option<Vec3>) -> Tri {
        Tri {
            a,
            ab: b - a,
            ac: c - a,
            tint,
        }
    }

    fn middle(&self) -> Vec3 {
        self.a + (self.ab + self.ac) / 3.0
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let (b, c) = (self.a + self.ab, self.a + self.ac);
        (self.a.min(b).min(c), self.a.max(b).max(c))
    }
}

struct Node {
    lo: Vec3,
    hi: Vec3,
    /// A leaf (`count > 0`): its first triangle. Else its first child (the other is next).
    first: u32,
    count: u32,
}

#[derive(Default)]
pub struct Tracer {
    nodes: Vec<Node>,
    tris: Vec<Tri>,
}

pub struct Hit {
    /// How far along the ray.
    pub far: f32,
    /// Met from behind (from inside the stone).
    pub back: bool,
    pub tint: Option<Vec3>,
}

fn build(nodes: &mut Vec<Node>, tris: &mut [Tri], first: u32, at: usize) {
    let (lo, hi) = tris.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), t| {
            let (tl, th) = t.bounds();
            (lo.min(tl), hi.max(th))
        },
    );
    let mut node = Node {
        lo,
        hi,
        first,
        count: tris.len() as u32,
    };
    if tris.len() > 4 {
        // Halved across the longest side of where the triangles' middles are.
        let (ml, mh) = tris.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), t| (lo.min(t.middle()), hi.max(t.middle())),
        );
        let wide = (mh - ml).to_array();
        let axis = (0..3usize)
            .max_by(|&a, &b| {
                let side = |i: usize| wide.get(i).copied().unwrap_or(0.0);
                side(a).total_cmp(&side(b))
            })
            .unwrap_or(0);
        let key = |t: &Tri| t.middle().to_array().get(axis).copied().unwrap_or(0.0);
        let mid = tris.len() / 2;
        tris.select_nth_unstable_by(mid, |a, b| key(a).total_cmp(&key(b)));
        let kids = nodes.len();
        for _ in 0..2 {
            nodes.push(Node {
                lo,
                hi,
                first: 0,
                count: 0,
            });
        }
        node.first = kids as u32;
        node.count = 0;
        let (left, right) = tris.split_at_mut(mid);
        build(nodes, left, first, kids);
        build(nodes, right, first + mid as u32, kids + 1);
    }
    if let Some(slot) = nodes.get_mut(at) {
        *slot = node;
    }
}

impl Tracer {
    pub fn new(mut tris: Vec<Tri>) -> Tracer {
        let mut nodes = vec![Node {
            lo: Vec3::ZERO,
            hi: Vec3::ZERO,
            first: 0,
            count: 0,
        }];
        build(&mut nodes, &mut tris, 0, 0);
        Tracer { nodes, tris }
    }

    pub fn triangles(&self) -> usize {
        self.tris.len()
    }

    /// The first thing the ray from `from` along `dir` (a unit vector)
    /// meets within `reach`. `stack` is scratch, kept by the caller.
    pub fn hit(&self, from: Vec3, dir: Vec3, reach: f32, stack: &mut Vec<u32>) -> Option<Hit> {
        // (With no triangles the first node is no leaf and has no children.)
        if self.tris.is_empty() {
            return None;
        }
        let inv = dir.recip();
        let mut best = reach;
        let mut found = None;
        stack.clear();
        stack.push(0);
        while let Some(i) = stack.pop() {
            let Some(node) = self.nodes.get(i as usize) else {
                continue;
            };
            let (t0, t1) = ((node.lo - from) * inv, (node.hi - from) * inv);
            let (near, far) = (t0.min(t1).max_element(), t0.max(t1).min_element());
            if !(near <= far && far >= 0.0 && near <= best) {
                continue;
            }
            if node.count == 0 {
                // The nearer child first, so the farther is often not looked into at all.
                let enters = |n: u32| {
                    self.nodes.get(n as usize).map_or(f32::MAX, |c| {
                        let (t0, t1) = ((c.lo - from) * inv, (c.hi - from) * inv);
                        t0.min(t1).max_element()
                    })
                };
                let (a, b) = (node.first, node.first + 1);
                if enters(a) <= enters(b) {
                    stack.extend([b, a]);
                } else {
                    stack.extend([a, b]);
                }
                continue;
            }
            let range = node.first as usize..(node.first + node.count) as usize;
            for t in self.tris.get(range).unwrap_or(&[]) {
                let p = dir.cross(t.ac);
                let det = t.ab.dot(p);
                if det.abs() < 1e-9 {
                    continue;
                }
                let to = from - t.a;
                let u = to.dot(p) / det;
                let q = to.cross(t.ab);
                let v = dir.dot(q) / det;
                let far = t.ac.dot(q) / det;
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 1e-4 && far < best {
                    best = far;
                    found = Some(Hit {
                        far,
                        back: det < 0.0,
                        tint: t.tint,
                    });
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ray meets the nearer of two walls, from the right side, and misses what is beside it.
    #[test]
    fn a_ray_meets_the_nearest_wall() {
        // Nothing there: nothing met (and an answer at all).
        assert!(
            Tracer::new(Vec::new())
                .hit(Vec3::ZERO, Vec3::X, 10.0, &mut Vec::new())
                .is_none()
        );
        let wall = |x: f32| {
            let (a, b, c, d) = (
                Vec3::new(x, -1.0, -1.0),
                Vec3::new(x, -1.0, 1.0),
                Vec3::new(x, 1.0, 1.0),
                Vec3::new(x, 1.0, -1.0),
            );
            [Tri::new([a, b, c], None), Tri::new([a, c, d], None)]
        };
        let tris: Vec<Tri> = (1..40).flat_map(|i| wall(i as f32)).collect();
        let tracer = Tracer::new(tris);
        let mut stack = Vec::new();
        let hit = tracer
            .hit(Vec3::new(0.5, 0.2, 0.1), Vec3::X, 100.0, &mut stack)
            .map(|h| (h.far, h.back));
        assert_eq!(hit, Some((0.5, false)));
        let back = tracer
            .hit(Vec3::new(39.5, 0.2, 0.1), -Vec3::X, 100.0, &mut stack)
            .map(|h| (h.far, h.back));
        assert_eq!(back, Some((0.5, true)));
        assert!(
            tracer
                .hit(Vec3::new(0.5, 3.0, 0.0), Vec3::X, 100.0, &mut stack)
                .is_none()
        );
        assert!(
            tracer
                .hit(Vec3::new(0.5, 0.0, 0.0), Vec3::X, 0.25, &mut stack)
                .is_none()
        );
    }
}
