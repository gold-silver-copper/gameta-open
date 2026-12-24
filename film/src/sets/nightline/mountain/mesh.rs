//! The mountain land as drawn, built once: its ground in squares laid as
//! the city's are (a metre grid near the road, coarser further off, each
//! finer square's edge held to its coarser neighbour's so no crack opens
//! between them), the road's tarmac as a strip on its stations with the
//! city's paint on it, the rails, the tunnel, cat's-eyes, chevron boards
//! and the forest. Everything is put in the square it stands in, so a
//! square is one draw and is left out whole when unseen. And its plan as a
//! picture, for `--map`.

use super::*;
use crate::sets::nightline::city::{CYAN, SODIUM};
use crate::sets::nightline::render::mesh::{GROUND, Mesh, SQUARE, Vertex, glow, plain};

/// The squares' metres a side as a whole number, and its finest step's count.
const N: usize = SQUARE as usize;
/// Blocks of the ground grid: this many metres a side, each drawn at one step.
const BLOCK: usize = 8;

const CONCRETE: Vec3 = Vec3::new(0.045, 0.045, 0.055);
const STEEL: Vec3 = Vec3::new(0.12, 0.12, 0.14);

fn v3(p: DVec3) -> Vec3 {
    p.as_vec3()
}

/// A quad with the given corners, turned to face `normal`.
fn face(mesh: &mut Mesh, c: [Vec3; 4], normal: Vec3, make: &impl Fn(Vec3, Vec3) -> Vertex) {
    let [a, b, cc, d] = c;
    let n = normal.normalize_or(Vec3::Y);
    if (b - a).cross(cc - a).dot(n) >= 0.0 {
        mesh.quad([make(a, n), make(b, n), make(cc, n), make(d, n)]);
    } else {
        mesh.quad([make(a, n), make(d, n), make(cc, n), make(b, n)]);
    }
}

/// A triangle facing away from `inside`.
fn tri(mesh: &mut Mesh, [a, b, c]: [Vec3; 3], inside: Vec3, make: &impl Fn(Vec3, Vec3) -> Vertex) {
    let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
    if n.dot((a + b + c) / 3.0 - inside) >= 0.0 {
        mesh.triangle([make(a, n), make(b, n), make(c, n)]);
    } else {
        mesh.triangle([make(a, -n), make(c, -n), make(b, -n)]);
    }
}

/// The squares the land is drawn in: where its -x, -z corner is, and how many each way.
fn layout(m: &Mountain) -> (DVec2, usize, usize) {
    let corners = [
        DVec2::new(m.lo.x, 0.0_f64.max(m.lo.y)),
        DVec2::new(m.hi.x, 0.0_f64.max(m.lo.y)),
        DVec2::new(m.lo.x, m.hi.y),
        DVec2::new(m.hi.x, m.hi.y),
    ]
    .map(|l| m.frame.world(l));
    let lo = corners
        .iter()
        .fold(DVec2::splat(f64::MAX), |a, b| a.min(*b));
    let hi = corners
        .iter()
        .fold(DVec2::splat(f64::MIN), |a, b| a.max(*b));
    let lo = (lo / SQUARE).floor() * SQUARE;
    let (nx, nz) = (
        ((hi.x - lo.x) / SQUARE).ceil().max(1.0) as usize,
        ((hi.y - lo.y) / SQUARE).ceil().max(1.0) as usize,
    );
    (lo, nx, nz)
}

/// Every mesh of the land, one for each square with anything in it.
pub fn squares(city: &City) -> Vec<Mesh> {
    let Some(m) = &city.mountain else {
        return Vec::new();
    };
    let (origin, nx, nz) = layout(m);
    let jobs: Vec<(usize, usize)> = (0..nz).flat_map(|z| (0..nx).map(move |x| (x, z))).collect();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(6));
    let per = jobs.len().div_ceil(threads).max(1);
    let mut meshes: Vec<Mesh> = (0..nx * nz).map(|_| Mesh::default()).collect();
    let built: Vec<(usize, Mesh)> = std::thread::scope(|s| {
        let handles: Vec<_> = jobs
            .chunks(per)
            .map(|part| {
                s.spawn(move || {
                    part.iter()
                        .map(|&(x, z)| {
                            let corner = origin + DVec2::new(x as f64, z as f64) * SQUARE;
                            (z * nx + x, ground(city, m, corner))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    for (k, mesh) in built {
        if let Some(slot) = meshes.get_mut(k) {
            *slot = mesh;
        }
    }
    let mut things = Things {
        meshes,
        spare: Mesh::default(),
        origin,
        n: [nx, nz],
    };
    road(city, m, &mut things);
    rails(m, &mut things);
    tunnel(city, m, &mut things);
    marks(city, m, &mut things);
    forest(m, &mut things);
    things
        .meshes
        .into_iter()
        .filter(|mesh| !mesh.indices.is_empty())
        .collect()
}

/// The squares' meshes, each thing put in the one it stands in.
struct Things {
    meshes: Vec<Mesh>,
    spare: Mesh,
    origin: DVec2,
    n: [usize; 2],
}

impl Things {
    fn at(&mut self, p: Vec3) -> &mut Mesh {
        let c = |v: f64, o: f64, n: usize| {
            (((v - o) / SQUARE).floor().max(0.0) as usize).min(n.saturating_sub(1))
        };
        let k = c(f64::from(p.z), self.origin.y, self.n[1]) * self.n[0]
            + c(f64::from(p.x), self.origin.x, self.n[0]);
        // (The index is clamped to the squares, so there is always one.)
        match self.meshes.get_mut(k) {
            Some(mesh) => mesh,
            None => &mut self.spare,
        }
    }
}

/// The ground of the square whose -x, -z corner is `corner`.
fn ground(city: &City, m: &Mountain, corner: DVec2) -> Mesh {
    let mut mesh = Mesh::default();
    let local = |i: usize, j: usize| m.frame.local(corner + DVec2::new(i as f64, j as f64));
    // Inside the land drawn (from the city's edge out): the rest is the city's.
    let drawn = |l: DVec2| l.y >= -1e-6 && l.y <= DEPTH + 1e-6 && l.x.abs() <= EXTENT + 1e-6;
    let blocks = N / BLOCK;
    // Each block's step: a metre near the road, two metres within reach of
    // its banks, the whole block beyond. A ring of blocks round the square
    // is reckoned too, for its edges.
    let side = blocks + 2;
    let steps: Vec<usize> = (0..side * side)
        .map(|k| {
            let (bi, bj) = ((k % side) as f64 - 1.0, (k / side) as f64 - 1.0);
            let near = (0..=2)
                .flat_map(|a| (0..=2).map(move |b| (a, b)))
                .map(|(a, b)| {
                    let p = corner
                        + DVec2::new(bi + a as f64 * 0.5, bj + b as f64 * 0.5) * BLOCK as f64;
                    m.kerb_local(m.frame.local(p))
                })
                .fold(f64::MAX, f64::min);
            if near < 16.0 {
                1
            } else if near < 38.0 {
                2
            } else {
                BLOCK
            }
        })
        .collect();
    let step_of = |bi: i64, bj: i64| -> usize {
        steps
            .get(((bj + 1) as usize) * side + (bi + 1) as usize)
            .copied()
            .unwrap_or(BLOCK)
    };
    // How a grid point is drawn: its place, where on an edge with a coarser
    // block it is held to that block's line.
    let height = |l: DVec2| city.height(m.frame.world(l).x, m.frame.world(l).y);
    let point = |i: usize, j: usize| -> Option<Vertex> {
        let l = local(i, j);
        if !drawn(l) {
            return None;
        }
        let (bi, bj) = ((i / BLOCK) as i64, (j / BLOCK) as i64);
        let on_x = i.is_multiple_of(BLOCK);
        let on_z = j.is_multiple_of(BLOCK);
        let mut y = height(l);
        if on_x && !on_z {
            let s = step_of(bi - 1, bj).max(step_of(bi, bj));
            let r = j % s;
            if r != 0 {
                let (a, b) = (height(local(i, j - r)), height(local(i, j - r + s)));
                y = a + (b - a) * r as f64 / s as f64;
            }
        } else if on_z && !on_x {
            let s = step_of(bi, bj - 1).max(step_of(bi, bj));
            let r = i % s;
            if r != 0 {
                let (a, b) = (height(local(i - r, j)), height(local(i - r + s, j)));
                y = a + (b - a) * r as f64 / s as f64;
            }
        }
        Some(ground_vertex(city, m, l, y))
    };
    let mut made: Vec<Option<u32>> = vec![None; (N + 1) * (N + 1)];
    let portals: Vec<f64> = m
        .tunnel
        .map(|[a, b]| {
            let w0 = m.stations.first().map_or(0.0, |s| s.at.y);
            vec![a + w0, b + w0]
        })
        .unwrap_or_default();
    let u0 = m.stations.first().map_or(0.0, |s| s.at.x);
    for bj in 0..blocks {
        for bi in 0..blocks {
            let s = step_of(bi as i64, bj as i64);
            for cj in (0..BLOCK).step_by(s) {
                for ci in (0..BLOCK).step_by(s) {
                    let (i, j) = (bi * BLOCK + ci, bj * BLOCK + cj);
                    let corners = [(i, j), (i, j + s), (i + s, j + s), (i + s, j)];
                    // Not across a tunnel's mouth: its headwall is drawn there.
                    let (la, lc) = (local(i, j), local(i + s, j + s));
                    let (wl, wh) = (la.y.min(lc.y), la.y.max(lc.y));
                    let across = (la.x.min(lc.x) - u0).abs().min((la.x.max(lc.x) - u0).abs());
                    if portals.iter().any(|&w| w > wl && w < wh) && across < HEADWALL + 1.0 {
                        continue;
                    }
                    let mut ids = [0u32; 4];
                    let mut whole = true;
                    for (slot, &(ci, cj)) in ids.iter_mut().zip(&corners) {
                        let Some(cell) = made.get_mut(cj * (N + 1) + ci) else {
                            whole = false;
                            break;
                        };
                        match cell {
                            Some(id) => *slot = *id,
                            None => match point(ci, cj) {
                                Some(v) => {
                                    let id = mesh.vertices.len() as u32;
                                    mesh.vertices.push(v);
                                    *cell = Some(id);
                                    *slot = id;
                                }
                                None => {
                                    whole = false;
                                    break;
                                }
                            },
                        }
                    }
                    if whole {
                        let [a, b, c, d] = ids;
                        mesh.indices.extend([a, b, c, a, c, d]);
                    }
                }
            }
        }
    }
    mesh
}

/// A vertex of the land's ground at `l`, `y` high: rock where it is steep,
/// the forest's floor where it is not, concrete in the gutters; under the
/// tarmac (which is drawn over it) a little lower.
fn ground_vertex(city: &City, m: &Mountain, l: DVec2, y: f64) -> Vertex {
    let e = 1.0;
    let h = |d: DVec2| {
        let p = m.frame.world(l + d);
        city.height(p.x, p.y)
    };
    let (dx, dz) = (
        h(DVec2::X * e) - h(-DVec2::X * e),
        h(DVec2::Y * e) - h(-DVec2::Y * e),
    );
    // The land's slope, turned into the world's x and z.
    let gu = m.frame.way(DVec2::X);
    let gw = m.frame.way(DVec2::Y);
    let grad = (gu * dx + gw * dz) / (2.0 * e);
    let normal = DVec3::new(-grad.x, 1.0, -grad.y).normalize_or(DVec3::Y);
    let steep = smoothstep(0.0, 1.0, (grad.length() - 0.8) / 0.5) as f32;
    let kerb = m.kerb_local(l);
    let under = m
        .nearest(l)
        .is_some_and(|c| c.d < c.half - 0.05 && !m.in_tunnel(c.s));
    let colour = if (0.0..GUTTER).contains(&kerb) {
        CONCRETE
    } else if (GUTTER..SHOULDER).contains(&kerb) {
        Vec3::new(0.02, 0.022, 0.028)
    } else {
        Vec3::new(0.016, 0.018, 0.028).lerp(Vec3::new(0.036, 0.032, 0.05), steep)
    };
    let p = m.frame.world(l);
    let pos = Vec3::new(
        p.x as f32,
        (y - if under { 0.06 } else { 0.0 }) as f32,
        p.y as f32,
    );
    plain(pos, normal.as_vec3(), colour, Vec3::ZERO, false)
}

/// The tarmac: across each pair of stations from edge to edge, its own
/// measure along and across given as the city's roads give theirs, so the
/// same lines, wet shine and headlight are drawn on it.
fn road(city: &City, m: &Mountain, things: &mut Things) {
    for pair in m.stations.windows(2) {
        let [a, b] = pair else { continue };
        let tunnel = m.in_tunnel((a.s + b.s) * 0.5);
        let columns = |st: &Station| -> [f64; 3] {
            if tunnel {
                [-TUBE, 0.0, TUBE]
            } else {
                [-st.half[0], 0.0, st.half[1]]
            }
        };
        let (ca, cb) = (columns(a), columns(b));
        let vertex = |st: &Station, across: f64| -> Vertex {
            let l = st.at + perp(st.dir) * across;
            let seen = Seen {
                d: across.abs(),
                s: st.s,
                line: st.s,
                y: st.y,
                half: HALF,
            };
            let y = m.road_y(city, l, &seen);
            let p = m.frame.world(l);
            let way = m.frame.way(st.dir);
            let grade = (b.y - a.y) / STEP;
            let normal = DVec3::new(-grade * way.x, 1.0, -grade * way.y).normalize_or(DVec3::Y);
            let half = if across < 0.0 { st.half[0] } else { st.half[1] };
            Vertex {
                pos: [p.x as f32, y as f32, p.y as f32],
                normal: normal.as_vec3().into(),
                light: if tunnel {
                    (SODIUM * 0.35).into()
                } else {
                    [0.0; 3]
                },
                a: [
                    across as f32,
                    st.s as f32,
                    half as f32,
                    if st.park { 40.0 } else { 0.0 },
                ],
                b: [GROUND, 1.0, (across.abs() - HALF).min(-0.01) as f32, 100.0],
                c: [way.x as f32, way.y as f32, 0.0, 0.0],
            }
        };
        for k in 0..2 {
            let (Some(&a0), Some(&a1), Some(&b0), Some(&b1)) =
                (ca.get(k), ca.get(k + 1), cb.get(k), cb.get(k + 1))
            else {
                continue;
            };
            let quad = [vertex(a, a0), vertex(a, a1), vertex(b, b1), vertex(b, b0)];
            let pos = |v: &Vertex| Vec3::from(v.pos);
            let [q0, q1, q2, q3] = quad;
            let up = (pos(&q1) - pos(&q0)).cross(pos(&q2) - pos(&q0)).y >= 0.0;
            let mesh = things.at(pos(&q0));
            mesh.quad(if up {
                [q0, q1, q2, q3]
            } else {
                [q0, q3, q2, q1]
            });
        }
    }
}

/// The rails as they look: guard rails of steel on posts with a reflector
/// on each, concrete walls (the land's edge with a line of light along it).
fn rails(m: &Mountain, things: &mut Things) {
    for (r, look) in m.rails.iter().zip(&m.looks) {
        let (a, b) = (v3(r.a), v3(r.b));
        let along = (b - a) * 0.5;
        let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
        let middle = (a + b) * 0.5;
        let mesh = things.at(middle);
        match look {
            Look::Guard => {
                let steel = |p: Vec3, n: Vec3| plain(p, n, STEEL, Vec3::ZERO, false);
                mesh.cuboid(
                    middle + Vec3::Y * 0.6,
                    [side * 0.04, Vec3::Y * 0.15, along],
                    steel,
                );
                mesh.bar(a - Vec3::Y * 0.3, a + Vec3::Y * 0.72, 0.1, steel);
                mesh.cuboid(
                    a + Vec3::Y * 0.8 + side * 0.06,
                    [
                        side * 0.01,
                        Vec3::Y * 0.04,
                        along.normalize_or(Vec3::X) * 0.04,
                    ],
                    |p, n| plain(p, n, SODIUM * 6.0, Vec3::ZERO, false),
                );
            }
            Look::Hidden => {}
        }
    }
}

/// The tunnel: its walls and its vaulted roof lit by a line of sodium
/// lamps along each wall, and a headwall round each mouth.
fn tunnel(city: &City, m: &Mountain, things: &mut Things) {
    let Some([s0, s1]) = m.tunnel else { return };
    let Some(&first) = m.stations.first() else {
        return;
    };
    let u0 = first.at.x;
    let w0 = first.at.y;
    let at = |s: f64, across: f64, up: f64| -> Vec3 {
        let l = DVec2::new(u0 + across, s + w0);
        let p = m.frame.world(l);
        Vec3::new(p.x as f32, (m.height_along(s) + up) as f32, p.y as f32)
    };
    // The tube's section, from one wall's foot over the crown to the other's.
    let section: [(f64, f64); 7] = [
        (-TUBE, 0.0),
        (-TUBE, 4.3),
        (-TUBE * 0.65, ROOF - 0.35),
        (0.0, ROOF),
        (TUBE * 0.65, ROOF - 0.35),
        (TUBE, 4.3),
        (TUBE, 0.0),
    ];
    let lit = SODIUM * 0.3;
    let make = |p: Vec3, n: Vec3| plain(p, n, CONCRETE, lit, false);
    let n = ((s1 - s0) / 4.0).ceil().max(1.0) as usize;
    for i in 0..n {
        let (a, b) = (
            s0 + (s1 - s0) * i as f64 / n as f64,
            s0 + (s1 - s0) * (i + 1) as f64 / n as f64,
        );
        let middle = at((a + b) * 0.5, 0.0, ROOF * 0.5);
        let mesh = things.at(at(a, 0.0, 0.0));
        for pair in section.windows(2) {
            let &[(c0, h0), (c1, h1)] = pair else {
                continue;
            };
            let quad = [at(a, c0, h0), at(a, c1, h1), at(b, c1, h1), at(b, c0, h0)];
            // Facing in, towards the tube's middle.
            let mid = (quad[0] + quad[1]) * 0.5;
            let toward = Vec3::new(middle.x - mid.x, middle.y - mid.y, 0.0)
                + Vec3::new(0.0, 0.0, middle.z - mid.z);
            let along = (quad[3] - quad[0]).normalize_or(Vec3::Z);
            let inward = toward - along * toward.dot(along);
            face(mesh, quad, inward, &make);
        }
        // A lamp every six metres, each a strip of light high on each wall.
        let lamps = ((b - a) / 6.0).round().max(1.0) as usize;
        for k in 0..lamps {
            let s = a + (b - a) * (k as f64 + 0.5) / lamps as f64;
            for side in [-1.0, 1.0] {
                let c = at(s, side * (TUBE - 0.06), 4.15);
                let along = (at(s + 0.6, 0.0, 0.0) - at(s, 0.0, 0.0)).normalize_or(Vec3::Z);
                let across = (at(s, 1.0, 0.0) - at(s, 0.0, 0.0)).normalize_or(Vec3::X);
                mesh.cuboid(c, [across * 0.05, Vec3::Y * 0.06, along * 0.6], |p, n| {
                    glow(p, n, SODIUM * 5.0, false)
                });
            }
        }
    }
    // The headwalls: from the road's edge out, from below the road up to
    // over the hill, open over the tube's mouth.
    for (s, out) in [(s0, -1.0), (s1, 1.0)] {
        let toward = (at(s + out, 0.0, 0.0) - at(s, 0.0, 0.0)).normalize_or(Vec3::Z);
        let hill = |across: f64| {
            let l = DVec2::new(u0 + across, s + w0 - out * 0.7);
            let p = m.frame.world(l);
            city.height(p.x, p.y) - m.height_along(s) + 0.4
        };
        let mut columns: Vec<f64> = Vec::new();
        let mut c = -HEADWALL;
        while c < HEADWALL + 0.01 {
            columns.push(c);
            c += 2.0;
        }
        columns.extend([-TUBE, TUBE]);
        columns.sort_by(f64::total_cmp);
        columns.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        let mesh = things.at(at(s, 0.0, 0.0));
        let make = |p: Vec3, n: Vec3| plain(p, n, CONCRETE, Vec3::ZERO, false);
        for pair in columns.windows(2) {
            let &[c0, c1] = pair else { continue };
            let mouth = c0 >= -TUBE - 0.01 && c1 <= TUBE + 0.01;
            let (b0, b1) = if mouth {
                let roof = |c: f64| {
                    section
                        .windows(2)
                        .find_map(|w| {
                            let &[(x0, y0), (x1, y1)] = w else {
                                return None;
                            };
                            (x0 <= c && c <= x1 && x1 > x0)
                                .then_some(y0 + (y1 - y0) * (c - x0) / (x1 - x0))
                        })
                        .unwrap_or(ROOF)
                };
                (roof(c0), roof(c1))
            } else {
                (-0.6, -0.6)
            };
            let (t0, t1) = (hill(c0).max(b0 + 0.5), hill(c1).max(b1 + 0.5));
            face(
                mesh,
                [at(s, c0, b0), at(s, c1, b1), at(s, c1, t1), at(s, c0, t0)],
                toward,
                &make,
            );
        }
        // A line of light along its top.
        mesh.bar(
            at(s, -TUBE - 0.4, ROOF + 0.35),
            at(s, TUBE + 0.4, ROOF + 0.35),
            0.12,
            |p, n| glow(p, n, SODIUM * 2.5, false),
        );
    }
}

/// Cat's-eyes down the middle and along the edges of the bends, and a
/// chevron board on the outside of every tight bend: each a reflector,
/// bright only where the headlights fall on it.
fn marks(city: &City, m: &Mountain, things: &mut Things) {
    for (i, st) in m.stations.iter().enumerate() {
        if st.park || st.s < BRIDGE {
            continue;
        }
        let tunnel = m.in_tunnel(st.s);
        let bending = st.bend.abs() > 1.0 / 150.0;
        let (way, side) = (m.frame.way(st.dir), m.frame.way(perp(st.dir)));
        let dir = Vec3::new(way.x as f32, 0.0, way.y as f32);
        let right = Vec3::new(side.x as f32, 0.0, side.y as f32);
        let at = |across: f64, up: f64| -> Vec3 {
            let l = st.at + perp(st.dir) * across;
            let p = m.frame.world(l);
            let seen = Seen {
                d: across.abs(),
                s: st.s,
                line: st.s,
                y: st.y,
                half: HALF,
            };
            Vec3::new(
                p.x as f32,
                (m.road_y(city, l, &seen) + up) as f32,
                p.y as f32,
            )
        };
        if i % 4 == 0 && (bending || tunnel || i % 8 == 0) {
            let mut studs = vec![(0.0, SODIUM * 10.0)];
            if bending {
                let edge = LANE + 0.05;
                studs.extend([(-edge, CYAN * 8.0), (edge, CYAN * 8.0)]);
            }
            for (across, colour) in studs {
                let c = at(across, 0.012);
                let mesh = things.at(c);
                mesh.cuboid(c, [dir * 0.06, Vec3::Y * 0.012, right * 0.05], |p, n| {
                    plain(p, n, colour, Vec3::ZERO, false)
                });
            }
        }
        if i % 4 == 2 && st.bend.abs() >= 1.0 / 70.0 && !tunnel {
            let outer = -st.bend.signum();
            let k = usize::from(outer > 0.0);
            let half = st.half.get(k).copied().unwrap_or(HALF);
            let foot = at(outer * (half + RAIL_OUT + 0.6), 0.0);
            let centre = foot + Vec3::Y * 1.35;
            // The chevrons point the way the road turns, from either side.
            let tip = right * (st.bend.signum() as f32);
            let mesh = things.at(centre);
            mesh.bar(foot - Vec3::Y * 0.3, centre, 0.08, |p, n| {
                plain(p, n, STEEL, Vec3::ZERO, false)
            });
            for facing in [-dir, dir] {
                let board = |p: Vec3, n: Vec3| plain(p, n, Vec3::splat(0.02), Vec3::ZERO, false);
                let corner =
                    |x: f32, y: f32, off: f32| centre + tip * x + Vec3::Y * y + facing * off;
                face(
                    mesh,
                    [
                        corner(-0.45, -0.35, 0.0),
                        corner(0.45, -0.35, 0.0),
                        corner(0.45, 0.35, 0.0),
                        corner(-0.45, 0.35, 0.0),
                    ],
                    facing,
                    &board,
                );
                let bright = |p: Vec3, n: Vec3| plain(p, n, SODIUM * 9.0, Vec3::ZERO, false);
                for x0 in [-0.32, 0.0] {
                    for (y0, y1) in [(0.25, 0.0), (-0.25, 0.0)] {
                        face(
                            mesh,
                            [
                                corner(x0, y0, 0.01),
                                corner(x0 + 0.12, y0, 0.01),
                                corner(x0 + 0.3, y1, 0.01),
                                corner(x0 + 0.18, y1, 0.01),
                            ],
                            facing,
                            &bright,
                        );
                    }
                }
            }
        }
    }
}

/// The forest: each tree a trunk (as thick as the post the solver has for
/// it) under three tiers of dark needles.
fn forest(m: &Mountain, things: &mut Things) {
    for t in &m.trees {
        let (foot, head) = (v3(t.foot), v3(t.head));
        let tall = head.y - foot.y;
        let spot = seed::cell(0, 0x5ade, (t.foot.x * 13.0) as i64, (t.foot.z * 7.0) as i64);
        let shade = 0.8 + 0.4 * seed::unit(spot);
        let mesh = things.at(foot);
        mesh.bar(
            foot - Vec3::Y * 0.3,
            foot + Vec3::Y * (tall * 0.5),
            0.24,
            |p, n| plain(p, n, Vec3::new(0.03, 0.026, 0.025), Vec3::ZERO, false),
        );
        let needles = |p: Vec3, n: Vec3| {
            plain(
                p,
                n,
                Vec3::new(0.016, 0.026, 0.03) * shade,
                Vec3::ZERO,
                false,
            )
        };
        let turn = (spot % 628) as f32 / 100.0;
        for tier in 0..3 {
            let k = tier as f32;
            let base = foot + Vec3::Y * (tall * (0.28 + 0.22 * k));
            let apex = base + Vec3::Y * (tall * 0.42);
            let r = tall * 0.16 * (1.0 - 0.25 * k);
            let rim: Vec<Vec3> = (0..5)
                .map(|q| {
                    let a = turn + q as f32 * std::f32::consts::TAU / 5.0;
                    base + Vec3::new(a.cos(), 0.0, a.sin()) * r
                })
                .collect();
            let inside = base + Vec3::Y * (tall * 0.1);
            for q in 0..5 {
                let (Some(&a), Some(&b)) = (rim.get(q), rim.get((q + 1) % 5)) else {
                    continue;
                };
                tri(mesh, [a, b, apex], inside, &needles);
                tri(mesh, [a, b, base], base + Vec3::Y, &needles);
            }
        }
    }
}
