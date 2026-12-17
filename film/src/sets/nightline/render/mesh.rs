//! Meshes built from the city: the ground in squares (a metre grid where
//! there is road or sidewalk, its vertices moved onto each kerb's foot and
//! top so the kerb is drawn as sharp as the wheels feel it; big plain quads
//! elsewhere), the buildings, the lamps.

use crate::sets::nightline::buildings::Mass;
use crate::sets::nightline::city::{
    City, DECK_THICK, EL, EL_THICK, EXTENT, FACE, LANE, SIDEWALK, Span, TOLL_THICK, WATER_DROP,
};
use bytemuck::{Pod, Zeroable};
use glam::{DVec2, Vec3};
use gpu::pack::{half, snorm8};
use xpbd::DVec3;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Ground: the lamps' light. Plain things: their colour. Glowing things: their glow.
    pub light: [f32; 3],
    /// Ground: across and along its road, the road's half width and median.
    /// Buildings: metres along the wall and above the street, a seed, how
    /// high above the street the mass ends. Plain: the light on it.
    pub a: [f32; 4],
    /// The kind (0 ground, 1 building, 2 plain, 3 glowing, 4 a mirror's
    /// glass, with its place in the mirrors' picture in `a`, 5 a car's
    /// surface, 6 water, 7 a lamp seen from afar), then for the ground its lanes, how far onto a kerb,
    /// how far from a crossing road; for a building its skin, its flags and
    /// how high above the street the mass begins; for plain and glowing
    /// things and cars 1 when inside the car; for a car's surface how open
    /// to the street's lamps.
    pub b: [f32; 4],
    /// Ground: the way its road runs (x, z), the road's lamp ink (0 sodium,
    /// 1 cyan), and 1 where lamps stand along it (their streaks are drawn).
    /// Buildings: its district's
    /// two inks, the wall's length and where along it the wall began.
    /// Water: its district's two inks.
    /// Glowing things: which of its car's lamps it is (see [`Lamp`]). A
    /// car's surface: 1 where it is painted its car's colour, then which
    /// glass it is (see [`Glass`]).
    pub c: [f32; 4],
}

/// A [`Vertex`] of a far version, smaller (48 bytes for 84): the same
/// fields, its normal in bytes and the rest in half floats (a far thing's
/// measures need no finer than a quarter metre).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FarVertex {
    pub pos: [f32; 3],
    pub normal: [i8; 4],
    pub light: [u16; 4],
    pub a: [u16; 4],
    pub b: [u16; 4],
    pub c: [u16; 4],
}

impl From<&Vertex> for FarVertex {
    fn from(v: &Vertex) -> FarVertex {
        let halves = |x: &[f32]| {
            let mut out = [0; 4];
            for (o, x) in out.iter_mut().zip(x) {
                *o = half(*x);
            }
            out
        };
        let mut normal = [0; 4];
        for (o, x) in normal.iter_mut().zip(v.normal) {
            *o = snorm8(x);
        }
        FarVertex {
            pos: v.pos,
            normal,
            light: halves(&v.light),
            a: halves(&v.a),
            b: halves(&v.b),
            c: halves(&v.c),
        }
    }
}

/// One thing drawn at a place: the top three rows of its transform, its
/// paint, how bright its lamps are (tail and brake, left and right
/// indicators, headlights), and the street's light on it where the lamps
/// near the driver do not reach (w: how much those lamps count, 0..1).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Instance {
    pub rows: [[f32; 4]; 3],
    pub paint: [f32; 4],
    pub lit: [f32; 4],
    pub ambient: [f32; 4],
}

impl Instance {
    /// At `model`, unpainted, every lamp on, lit by the lamps near the driver.
    pub fn at(model: glam::Mat4) -> Instance {
        let t = model.transpose().to_cols_array_2d();
        Instance {
            rows: [t[0], t[1], t[2]],
            paint: [0.0; 4],
            lit: [1.0; 4],
            ambient: [0.0, 0.0, 0.0, 1.0],
        }
    }
}

pub const GROUND: f32 = 0.0;
pub const BUILDING: f32 = 1.0;
pub const PLAIN: f32 = 2.0;
pub const GLOW: f32 = 3.0;
pub const WATER: f32 = 6.0;
/// A lamp seen from afar (`far.rs`): a point of light turned to the eye.
pub const FAR_LIGHT: f32 = 7.0;

#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {

    /// `other` added to this, moved by `by`.
    pub fn add(&mut self, other: &Mesh, by: glam::Mat4) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(other.vertices.iter().map(|v| Vertex {
            pos: by.transform_point3(v.pos.into()).into(),
            normal: by.transform_vector3(v.normal.into()).into(),
            ..*v
        }));
        self.indices.extend(other.indices.iter().map(|i| base + i));
    }

    /// A triangle, counter-clockwise seen from its front.
    pub fn triangle(&mut self, corners: [Vertex; 3]) {
        let i = self.vertices.len() as u32;
        self.vertices.extend(corners);
        self.indices.extend([i, i + 1, i + 2]);
    }

    /// A quad from four corners in order round it (counter-clockwise seen from its front).
    pub fn quad(&mut self, corners: [Vertex; 4]) {
        let i = self.vertices.len() as u32;
        self.vertices.extend(corners);
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// A box: `centre`, and its three half-edges (a right-handed set).
    /// `make` turns a corner's place and its face's normal into a vertex.
    pub fn cuboid(
        &mut self,
        centre: Vec3,
        [x, y, z]: [Vec3; 3],
        make: impl Fn(Vec3, Vec3) -> Vertex,
    ) {
        for (n, u, v) in [
            (x, y, z),
            (-x, z, y),
            (y, z, x),
            (-y, x, z),
            (z, x, y),
            (-z, y, x),
        ] {
            let normal = n.normalize_or_zero();
            let c = centre + n;
            self.quad([
                make(c - u - v, normal),
                make(c + u - v, normal),
                make(c + u + v, normal),
                make(c - u + v, normal),
            ]);
        }
    }

    /// A bar of square section `thick` from `a` to `b`.
    pub fn bar(&mut self, a: Vec3, b: Vec3, thick: f32, make: impl Fn(Vec3, Vec3) -> Vertex) {
        let along = (b - a) * 0.5;
        let dir = along.normalize_or(Vec3::Y);
        let side = dir
            .cross(if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
            .normalize_or(Vec3::X);
        let other = side.cross(dir);
        self.cuboid(
            (a + b) * 0.5,
            [side * thick * 0.5, along, other * thick * 0.5],
            make,
        );
    }
}

/// A plain lit vertex: `colour`, with `light` falling on it.
pub fn plain(pos: Vec3, normal: Vec3, colour: Vec3, light: Vec3, inside: bool) -> Vertex {
    Vertex {
        pos: pos.into(),
        normal: normal.into(),
        light: colour.into(),
        a: light.extend(0.0).into(),
        b: [PLAIN, if inside { 1.0 } else { 0.0 }, 0.0, 0.0],
        c: [0.0; 4],
    }
}

pub fn glow(pos: Vec3, normal: Vec3, colour: Vec3, inside: bool) -> Vertex {
    Vertex {
        pos: pos.into(),
        normal: normal.into(),
        light: colour.into(),
        a: [0.0; 4],
        b: [GLOW, if inside { 1.0 } else { 0.0 }, 0.0, 0.0],
        c: [0.0; 4],
    }
}

/// A square of ground, `SQUARE` metres a side.
pub const SQUARE: f64 = 64.0;
/// Squares along one side of the city.
pub const SQUARES: usize = (2.0 * EXTENT / SQUARE) as usize;
/// A square's plain parts are quads this many metres a side.
const COARSE: usize = 8;
const N: usize = SQUARE as usize;

/// Where a ground vertex goes: a grid point, moved onto the foot or the top
/// of a kerb within a metre and a half of it (so that whichever way the
/// kerb runs across the grid, no triangle spans it from road to paving:
/// both ends of every edge that crosses it are on it).
fn settle(city: &City, p: DVec2) -> DVec2 {
    let kerb = |q: DVec2| city.kerb_at(q);
    let k = kerb(p);
    if k.abs() >= 1.5 {
        return p;
    }
    let e = 0.05;
    let grad = DVec2::new(
        kerb(p + DVec2::X * e) - kerb(p - DVec2::X * e),
        kerb(p + DVec2::Y * e) - kerb(p - DVec2::Y * e),
    ) / (2.0 * e);
    if grad.length_squared() < 0.25 {
        return p;
    }
    let target = if k < 0.0 { 0.0 } else { FACE };
    let moved = p - grad * ((k - target) / grad.length_squared());
    // Corners bend the measure: one more step lands on the line.
    let k2 = kerb(moved);
    let moved = moved - grad * ((k2 - target) / grad.length_squared());
    if moved.distance(p) < 1.75 { moved } else { p }
}

fn ground_vertex(city: &City, p: DVec2) -> Vertex {
    let s = city.spot(p);
    let h = city.height(p.x, p.y);
    let e = 1.0;
    let normal = DVec3::new(
        city.land(p.x - e, p.y) - city.land(p.x + e, p.y),
        2.0 * e,
        city.land(p.x, p.y - e) - city.land(p.x, p.y + e),
    )
    .normalize_or(DVec3::Y);
    let pos = DVec3::new(p.x, h, p.y);
    let light = city.lamp_light(pos, normal);
    let road = s.road.and_then(|i| city.roads.get(i));
    Vertex {
        pos: pos.as_vec3().into(),
        normal: normal.as_vec3().into(),
        light: light.into(),
        a: [
            s.across as f32,
            s.along as f32,
            road.map_or(0.0, |r| r.half() as f32),
            road.map_or(0.0, |r| r.median as f32),
        ],
        b: [
            GROUND,
            // (An alley's edge lines are drawn where its one way's would end.)
            road.map_or(0.0, |r| {
                if r.alley {
                    ((r.half() - 0.45) / LANE) as f32
                } else {
                    r.lanes as f32
                }
            }),
            city.kerb_at(p) as f32,
            s.other.min(100.0) as f32,
        ],
        c: {
            let t = road.map_or(DVec2::X, |r| r.line.tangent(s.along));
            // Lamps stand along every road: their streaks are drawn (1); an
            // alley has no line down its middle (2).
            let kind = if road.is_some_and(|r| r.alley) {
                2.0
            } else {
                1.0
            };
            [t.x as f32, t.y as f32, road.map_or(0.0, |r| r.ink()), kind]
        },
    }
}

/// The ground of square (`sx`, `sz`), counted from the city's -x, -z corner.
pub fn ground(city: &City, sx: usize, sz: usize) -> Mesh {
    let origin = DVec2::new(-EXTENT + sx as f64 * SQUARE, -EXTENT + sz as f64 * SQUARE);
    let at = |i: usize, j: usize| origin + DVec2::new(i as f64, j as f64);
    let side = N + 1;
    // Which grid points are far from any road and from the water's edge;
    // and which are on level ground: further from any kerb than a vertex
    // is ever moved onto one, and clear of the water's edge and the kicker.
    let (far, level): (Vec<bool>, Vec<bool>) = (0..side * side)
        .map(|k| {
            let p = at(k % side, k / side);
            let dry = city.water(p).abs() > 4.0;
            let far = city.spot(p).edge > SIDEWALK + 2.5 && dry;
            let level = far
                || (dry
                    && city.kerb_at(p).abs() > 1.6
                    && city
                        .kicker
                        .is_none_or(|k| k.centre.distance(p) > k.length + 4.0));
            (far, level)
        })
        .unzip();
    let mut mesh = Mesh::default();
    let mut made = vec![u32::MAX; side * side];
    for cj in 0..N / COARSE {
        for ci in 0..N / COARSE {
            let (i0, j0) = (ci * COARSE, cj * COARSE);
            let plain = (0..=COARSE).all(|dj| {
                (0..=COARSE).all(|di| {
                    far.get((j0 + dj) * side + i0 + di)
                        .copied()
                        .unwrap_or(false)
                })
            });
            if plain {
                mesh.quad([
                    ground_vertex(city, at(i0, j0)),
                    ground_vertex(city, at(i0, j0 + COARSE)),
                    ground_vertex(city, at(i0 + COARSE, j0 + COARSE)),
                    ground_vertex(city, at(i0 + COARSE, j0)),
                ]);
                continue;
            }
            // Two metres at a time: one quad where all of it is level,
            // four where a kerb or the quay runs through or beside it.
            for dj in (0..COARSE).step_by(2) {
                for di in (0..COARSE).step_by(2) {
                    let (i, j) = (i0 + di, j0 + dj);
                    let calm = (0..=2).all(|b| {
                        (0..=2).all(|a| level.get((j + b) * side + i + a).copied().unwrap_or(false))
                    });
                    let mut corner = |i: usize, j: usize| -> u32 {
                        let Some(slot) = made.get_mut(j * side + i) else {
                            return 0;
                        };
                        if *slot == u32::MAX {
                            *slot = mesh.vertices.len() as u32;
                            mesh.vertices
                                .push(ground_vertex(city, settle(city, at(i, j))));
                        }
                        *slot
                    };
                    let (step, cells) = if calm { (2, 1) } else { (1, 2) };
                    for cj in 0..cells {
                        for ci in 0..cells {
                            let (i, j) = (i + ci * step, j + cj * step);
                            let (a, b, c, d) = (
                                corner(i, j),
                                corner(i, j + step),
                                corner(i + step, j + step),
                                corner(i + step, j),
                            );
                            mesh.indices.extend([a, b, c, a, c, d]);
                        }
                    }
                }
            }
        }
    }
    mesh
}

/// One mass of a building: its walls, each measured along itself (a
/// drum's all the way round), its top, and its underside where it stands
/// clear of the ground.
pub fn mass(mesh: &mut Mesh, m: &Mass) {
    let seed = (m.seed % 4096) as f32 / 4096.0;
    let vertex = |p: DVec2, y: f64, normal: Vec3, (u, start, len): (f32, f32, f32)| Vertex {
        pos: [p.x as f32, y as f32, p.y as f32],
        normal: normal.into(),
        light: [0.0; 3],
        a: [u, (y - m.street) as f32, seed, (m.top - m.street) as f32],
        b: [
            BUILDING,
            f32::from(m.skin as u8),
            f32::from(m.flags),
            (m.bottom - m.street) as f32,
        ],
        c: [f32::from(m.inks[0]), f32::from(m.inks[1]), len, start],
    };
    let (foot, top) = (m.outline(0.0), m.outline(1.0));
    let n = foot.len();
    let round: f32 = foot
        .iter()
        .zip(foot.iter().cycle().skip(1))
        .map(|(a, b)| a.distance(*b) as f32)
        .sum();
    let mut run = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let (Some(&a), Some(&b), Some(&c), Some(&d)) =
            (foot.get(i), foot.get(j), top.get(j), top.get(i))
        else {
            continue;
        };
        let wide = a.distance(b) as f32;
        let along = DVec3::new(b.x - a.x, 0.0, b.y - a.y);
        let rise = DVec3::new(d.x - a.x, m.top - m.bottom, d.y - a.y);
        let normal = along.cross(rise).normalize_or(DVec3::Y).as_vec3();
        // A drum is one wall all the way round; a box has four, each its own.
        let (u0, start, len) = if m.round {
            (run, 0.0, round)
        } else {
            (i as f32 * 100.0, i as f32 * 100.0, wide)
        };
        run += wide;
        mesh.quad([
            vertex(a, m.bottom, normal, (u0, start, len)),
            vertex(b, m.bottom, normal, (u0 + wide, start, len)),
            vertex(c, m.top, normal, (u0 + wide, start, len)),
            vertex(d, m.top, normal, (u0, start, len)),
        ]);
    }
    // The top and the underside as fans of quads from the first corner.
    let fan = |mesh: &mut Mesh, ring: &[DVec2], y: f64, normal: Vec3| {
        let Some(&first) = ring.first() else { return };
        for k in (1..n.saturating_sub(2)).step_by(2) {
            if let (Some(&a), Some(&b), Some(&c)) = (ring.get(k), ring.get(k + 1), ring.get(k + 2))
            {
                let v = |p: DVec2| vertex(p, y, normal, (0.0, 0.0, 0.0));
                mesh.quad(if normal.y > 0.0 {
                    [v(first), v(a), v(b), v(c)]
                } else {
                    [v(first), v(c), v(b), v(a)]
                });
            }
        }
    };
    fan(mesh, &top, m.top, Vec3::Y);
    if m.bottom > m.street {
        fan(mesh, &foot, m.bottom, Vec3::NEG_Y);
    }
}

/// The water, the freeways and the railway.
pub fn works(city: &City, mesh: &mut Mesh) {
    water(city, mesh);
    structures(city, mesh);
}

/// The buildings whose middles and the lamps whose feet `keep` keeps.
pub fn standing(city: &City, keep: impl Fn(DVec2) -> bool, mesh: &mut Mesh) {
    for m in city.masses.iter().filter(|m| keep(m.centre)) {
        mass(mesh, m);
    }
    let steel = Vec3::splat(0.06);
    for l in city
        .lamps
        .iter()
        .filter(|l| keep(DVec2::new(l.foot.x, l.foot.z)))
    {
        let (foot, top, half) = l.post();
        let (foot, top, head) = (foot.as_vec3(), top.as_vec3(), l.head.as_vec3());
        let lit = l.colour * 0.25;
        mesh.bar(foot, top, 2.0 * half as f32, |p, n| {
            plain(p, n, steel, lit, false)
        });
        mesh.bar(top, head + Vec3::Y * 0.15, 0.1, |p, n| {
            plain(p, n, steel, lit, false)
        });
        let out = (head - top).with_y(0.0).normalize_or(Vec3::X);
        mesh.cuboid(
            head,
            [out * 0.45, Vec3::Y * 0.07, out.cross(Vec3::Y) * 0.16],
            |p, n| glow(p, n, l.colour * if n.y < -0.5 { 16.0 } else { 1.2 }, false),
        );
    }
}

/// The river's water: a level sheet from bank to bank, a little below the
/// quays (the ground under it is the river's bed; a bridge's ground stands
/// through it).
fn water(city: &City, mesh: &mut Mesh) {
    let Some(river) = &city.river else { return };
    let step = 16.0;
    let n = (2.0 * EXTENT / step) as usize;
    let y = (0.55 - WATER_DROP) as f32;
    let vertex = |x: f64, side: f64| {
        let z = river.middle(x) + side * river.half_at(x);
        let [a, b] = city.inks(DVec2::new(x, z));
        Vertex {
            pos: [x as f32, y, z as f32],
            normal: [0.0, 1.0, 0.0],
            light: [0.0; 3],
            a: [0.0; 4],
            b: [WATER, 0.0, 0.0, 0.0],
            c: [f32::from(a), f32::from(b), 0.0, 0.0],
        }
    };
    for i in 0..n {
        let (x0, x1) = (-EXTENT + i as f64 * step, -EXTENT + (i + 1) as f64 * step);
        mesh.quad([
            vertex(x0, -1.0),
            vertex(x0, 1.0),
            vertex(x1, 1.0),
            vertex(x1, -1.0),
        ]);
    }
}

/// A vertex of road surface on a deck: `span`'s own measure in the
/// ground's terms, so the same paint, kerb and wet shine are drawn on it.
fn deck_vertex(
    city: &City,
    span: &Span,
    p: DVec2,
    y: f64,
    (along, across): (f64, f64),
    (kerb, other): (f64, f64),
    lanes: f32,
) -> Vertex {
    let e = 1.0;
    let slope = (span.lift(along + e) - span.lift(along - e)) / (2.0 * e);
    let t = span.line.tangent(along);
    let normal = DVec3::new(
        city.land(p.x - e, p.y) - city.land(p.x + e, p.y) - 2.0 * e * slope * t.x,
        2.0 * e,
        city.land(p.x, p.y - e) - city.land(p.x, p.y + e) - 2.0 * e * slope * t.y,
    )
    .normalize_or(DVec3::Y);
    let pos = DVec3::new(p.x, y, p.y);
    Vertex {
        pos: pos.as_vec3().into(),
        normal: normal.as_vec3().into(),
        light: city.lamp_light(pos, normal).into(),
        // (A one-way deck is painted as lanes all one way: a lane line
        // down its middle, none of a road's middle; told so by a strip down
        // the middle that is less than none, half its lanes wide.)
        a: [
            (across - span.middle_at(along)) as f32,
            along as f32,
            span.half_at(along) as f32,
            if span.one_way() {
                -lanes * LANE as f32 * 0.5
            } else {
                0.0
            },
        ],
        b: [GROUND, lanes, kerb as f32, other.min(100.0) as f32],
        c: [t.x as f32, t.y as f32, 1.0, 1.0],
    }
}

/// The freeways: every deck's road and underside, the rails
/// with the structures' sides under them, the piers.
fn structures(city: &City, mesh: &mut Mesh) {
    let concrete = Vec3::new(0.05, 0.05, 0.06);
    let dim = Vec3::new(0.05, 0.035, 0.03);
    // Rows every two metres along; columns at the lip, the edge, and
    // between (where it flares, the same columns spread wider).
    let columns = |span: &Span, along: f64| -> Vec<f64> {
        let [c0, c1] = span.edges(along);
        let [w0, w1] = span.edges(span.along[0]);
        let [v0, v1] = span.edges(span.along[1]);
        let widest = (w1 - w0).max(v1 - v0);
        let inner = (widest / LANE).ceil().max(1.0) as usize;
        let mut v = vec![c0 - FACE];
        v.extend((0..=inner).map(|i| c0 + (c1 - c0) * i as f64 / inner as f64));
        v.push(c1 + FACE);
        v
    };
    for (index, span) in city.decks.iter().enumerate() {
        let [a0, a1] = span.along;
        let rows = ((a1 - a0) / 2.0).ceil().max(1.0) as usize;
        let at = |i: usize| a0 + (a1 - a0) * i as f64 / rows as f64;
        // (Its lanes each way as a measure, or a one-way deck's all told:
        // fewer where a lane narrows away.)
        let lanes = |along: f64| {
            let wide = if span.one_way() {
                2.0 * span.half_at(along)
            } else {
                span.half_at(along)
            };
            ((wide - 0.6) / LANE) as f32
        };
        let vertex = |along: f64, across: f64, under: bool| -> Option<Vertex> {
            let p = span.line.point(along, across);
            let lift = span.lift(along);
            let d = city.on_level(p, Some(lift))?;
            let land = city.land(p.x, p.y);
            let lip = if d.edge > 0.0 {
                city.surface(p.x, p.y, land + lift + 0.5) - land - lift
            } else {
                0.0
            };
            let y = land + lift + lip.clamp(0.0, crate::sets::nightline::city::KERB);
            if under {
                let pos = Vec3::new(p.x as f32, (land + lift - DECK_THICK) as f32, p.y as f32);
                return Some(plain(pos, Vec3::NEG_Y, concrete, dim, false));
            }
            // How far outside the other pieces: under 0 in a fork, where no paint is drawn.
            let other = if d.span == index { d.other } else { d.edge };
            Some(deck_vertex(
                city,
                span,
                p,
                y,
                (along, across),
                (d.edge, other),
                lanes(along),
            ))
        };
        for i in 0..rows {
            // (Where it has come down level with the street the street is drawn.)
            if span.lift(at(i)).max(span.lift(at(i + 1))) < 0.01 {
                continue;
            }
            let (near, far) = (columns(span, at(i)), columns(span, at(i + 1)));
            for (pair, next) in near.windows(2).zip(far.windows(2)) {
                let (&[c0, c1], &[d0, d1]) = (pair, next) else {
                    continue;
                };
                // Each piece draws what is nearest to it; where two overlap
                // (a fork) the nearer draws, so nothing is drawn twice but a seam's width.
                let mid = span
                    .line
                    .point((at(i) + at(i + 1)) * 0.5, (c0 + c1 + d0 + d1) * 0.25);
                let own = [(at(i), c0), (at(i + 1), d0), (at(i + 1), d1), (at(i), c1)]
                    .into_iter()
                    .chain([span.line.locate(mid)])
                    .any(|(s, c)| {
                        city.on_level(span.line.point(s, c), Some(span.lift(s)))
                            .is_some_and(|d| d.span == index)
                    });
                if !own {
                    continue;
                }
                for under in [false, true] {
                    let corners = [
                        vertex(at(i), c0, under),
                        vertex(at(i), c1, under),
                        vertex(at(i + 1), d1, under),
                        vertex(at(i + 1), d0, under),
                    ];
                    if let [Some(a), Some(b), Some(c), Some(d)] = corners {
                        mesh.quad(if under { [a, d, c, b] } else { [a, b, c, d] });
                    }
                }
            }
        }
    }
    // The covered stretch: a roof on its walls, a row of lights along the
    // middle of its ceiling and a lit band where each lane's edge is.
    if let Some((index, [a, b])) = city.covered
        && let Some(span) = city.decks.get(index)
    {
        let n = ((b - a) / 4.0).ceil().max(1.0) as usize;
        let roof = crate::sets::nightline::city::TUNNEL_WALL;
        for i in 0..n {
            let (s0, s1) = (
                a + (b - a) * i as f64 / n as f64,
                a + (b - a) * (i + 1) as f64 / n as f64,
            );
            let at = |s: f64, c: f64, up: f64| {
                let p = span.line.point(s, c);
                Vec3::new(
                    p.x as f32,
                    (city.land(p.x, p.y) + span.lift(s) + up) as f32,
                    p.y as f32,
                )
            };
            let half = span.half() + 0.3;
            let (lo, hi) = (roof + crate::sets::nightline::city::KERB, roof + crate::sets::nightline::city::KERB + 0.5);
            // (Each face drawn both ways round: seen from under and from over.)
            for (y, n) in [(lo, Vec3::NEG_Y), (hi, Vec3::Y)] {
                let v = |s: f64, c: f64| plain(at(s, c, y), n, concrete, dim, false);
                mesh.quad([v(s0, -half), v(s1, -half), v(s1, half), v(s0, half)]);
                mesh.quad([v(s0, -half), v(s0, half), v(s1, half), v(s1, -half)]);
            }
            if i % 2 == 0 {
                let light = Vec3::new(1.0, 0.86, 0.6) * 3.0;
                let mid = (s0 + s1) * 0.5;
                for c in [-span.half() + 0.8, 0.0, span.half() - 0.8] {
                    let centre = at(mid, c, lo - 0.05);
                    let t = span.line.tangent(mid);
                    let way = Vec3::new(t.x as f32, 0.0, t.y as f32);
                    let side = way.cross(Vec3::Y);
                    mesh.cuboid(centre, [side * 0.15, Vec3::Y * 0.04, -way * 1.2], |p, n| {
                        glow(p, n, light, false)
                    });
                }
            }
        }
    }
    // Rails: the structure's side from its foot up to the rail's top, and a
    // line of cyan light along the top (LOOK.md: the rails of freeways).
    for r in &city.rails {
        let (a, b) = (r.a.as_vec3(), r.b.as_vec3());
        let (top, drop) = (r.top as f32, r.drop as f32);
        let along = (b - a) * 0.5;
        let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
        let middle = (a + b) * 0.5;
        let height = top + drop;
        if r.open {
            // A low kerb, a post at each end and in the middle, a bar half way up.
            mesh.cuboid(
                middle + Vec3::Y * (0.075 - drop * 0.5),
                [side * 0.12, Vec3::Y * (0.075 + drop * 0.5), along],
                |p, n| plain(p, n, concrete, dim, false),
            );
            for at in [a, middle] {
                mesh.bar(
                    at + Vec3::Y * 0.15,
                    at + Vec3::Y * (top - 0.05),
                    0.07,
                    |p, n| plain(p, n, concrete, dim, false),
                );
            }
            mesh.cuboid(
                middle + Vec3::Y * 0.5,
                [side * 0.02, Vec3::Y * 0.02, along],
                |p, n| plain(p, n, concrete, dim, false),
            );
        } else {
            mesh.cuboid(
                middle + Vec3::Y * (top - 0.05 - height * 0.5),
                [side * 0.12, Vec3::Y * (height * 0.5 - 0.025), along],
                |p, n| plain(p, n, concrete, dim, false),
            );
        }
        let wide = if r.open { 0.04 } else { 0.12 };
        mesh.cuboid(
            middle + Vec3::Y * (top - 0.025),
            [side * wide, Vec3::Y * 0.025, along],
            |p, n| glow(p, n, r.glow, false),
        );
    }
    // The railway: its deck piece by piece over the land, a line of light
    // along each edge (its trains are drawn where they run: `citycars.rs`).
    for span in &city.tracks {
        let [a0, a1] = span.along;
        let n = ((a1 - a0) / 16.0).ceil().max(1.0) as usize;
        let at = |i: usize, across: f64, lift: f64| {
            let p = span
                .line
                .point(a0 + (a1 - a0) * i as f64 / n as f64, across);
            DVec3::new(p.x, city.land(p.x, p.y) + lift, p.y).as_vec3()
        };
        let half = span.half();
        for i in 0..n {
            let (a, b) = (at(i, 0.0, EL), at(i + 1, 0.0, EL));
            let along = (b - a) * 0.5;
            let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
            let up = side.cross(along).normalize_or(Vec3::Y);
            let middle = (a + b) * 0.5;
            let thick = EL_THICK as f32 * 0.5;
            mesh.cuboid(
                middle - up * thick,
                [side * half as f32, up * thick, along],
                |p, n| plain(p, n, concrete, dim, false),
            );
            for s in [-1.0, 1.0] {
                mesh.cuboid(
                    middle + side * (s * half as f32) + up * 0.1,
                    [side * 0.06, up * 0.06, along],
                    |p, n| glow(p, n, Vec3::new(1.0, 0.54, 0.16) * 0.9, false),
                );
            }
        }
    }
    // The station: a platform each side of the tracks, a lit edge along
    // each, columns, and one canopy over it all, lit from under.
    for st in &city.stations {
        let [a0, a1] = st.along;
        let n = ((a1 - a0) / 10.0).ceil().max(1.0) as usize;
        let at = |s: f64, c: f64, up: f64| {
            let p = st.line.point(s, c);
            Vec3::new(
                p.x as f32,
                (city.land(p.x, p.y) + EL + up) as f32,
                p.y as f32,
            )
        };
        let inner = crate::sets::nightline::city::EL_HALF + 0.1;
        let outer = st.across[1];
        for i in 0..n {
            let (s0, s1) = (
                a0 + (a1 - a0) * i as f64 / n as f64,
                a0 + (a1 - a0) * (i + 1) as f64 / n as f64,
            );
            let mid = (s0 + s1) * 0.5;
            let t = st.line.tangent(mid);
            let way = Vec3::new(t.x as f32, 0.0, t.y as f32);
            let side = way.cross(Vec3::Y);
            let len = (s1 - s0) as f32 * 0.5;
            for sign in [-1.0f64, 1.0] {
                let c = sign * (inner + outer) * 0.5;
                let w = ((outer - inner) * 0.5) as f32;
                mesh.cuboid(
                    at(mid, c, -0.6),
                    [side * w, Vec3::Y * 0.6, -way * len],
                    |p, n| plain(p, n, concrete, dim, false),
                );
                mesh.cuboid(
                    at(mid, sign * (inner + 0.15), 0.03),
                    [side * 0.08, Vec3::Y * 0.03, -way * len],
                    |p, n| glow(p, n, Vec3::new(1.0, 0.85, 0.5) * 2.0, false),
                );
                if i % 2 == 0 {
                    mesh.bar(at(mid, c, 0.0), at(mid, c, 4.8), 0.3, |p, n| {
                        plain(p, n, concrete, dim, false)
                    });
                }
            }
            let roof = outer as f32 + 0.3;
            mesh.cuboid(
                at(mid, 0.0, 5.0),
                [side * roof, Vec3::Y * 0.2, -way * len],
                |p, n| plain(p, n, concrete, dim, false),
            );
            for c in [-(inner + outer) * 0.5, (inner + outer) * 0.5] {
                mesh.cuboid(
                    at(mid, c, 4.77),
                    [side * 0.2, Vec3::Y * 0.03, -way * (len - 0.6)],
                    |p, n| glow(p, n, crate::sets::nightline::city::CYAN * 1.2, false),
                );
            }
        }
    }
    // Footbridges: a deck between the stair towers, a line of light along
    // each of its rails.
    for b in &city.footbridges {
        let len = b.line.length();
        let n = (len / 4.0).ceil().max(1.0) as usize;
        for i in 0..n {
            let (s0, s1) = (len * i as f64 / n as f64, len * (i + 1) as f64 / n as f64);
            let mid = (s0 + s1) * 0.5;
            let p = b.line.point(mid, 0.0);
            let y = city.height(p.x, p.y) + crate::sets::nightline::city::FOOTBRIDGE;
            let t = b.line.tangent(mid);
            let way = Vec3::new(t.x as f32, 0.0, t.y as f32);
            let side = way.cross(Vec3::Y);
            let centre = Vec3::new(p.x as f32, y as f32 + 0.25, p.y as f32);
            let l = (s1 - s0) as f32 * 0.5;
            mesh.cuboid(centre, [side * 1.5, Vec3::Y * 0.25, -way * l], |p, n| {
                plain(p, n, concrete, dim, false)
            });
            for sign in [-1.0f32, 1.0] {
                mesh.cuboid(
                    centre + side * (sign * 1.45) + Vec3::Y * 1.3,
                    [side * 0.04, Vec3::Y * 0.04, -way * l],
                    |p, n| glow(p, n, crate::sets::nightline::city::CYAN * 1.8, false),
                );
                mesh.cuboid(
                    centre + side * (sign * 1.45) + Vec3::Y * 0.65,
                    [side * 0.03, Vec3::Y * 0.4, -way * l],
                    |p, n| plain(p, n, concrete, dim, false),
                );
            }
        }
    }
    // The portals' beams under the decks that climb over others.
    for [a, b] in &city.portals {
        let (a, b) = (a.as_vec3(), b.as_vec3());
        mesh.bar(a - Vec3::Y * 0.6, b - Vec3::Y * 0.6, 1.2, |p, n| {
            plain(p, n, concrete, dim, false)
        });
    }
    // A bridge's cables: lines of light.
    for w in &city.wires {
        mesh.bar(w.a.as_vec3(), w.b.as_vec3(), 0.14, |p, n| {
            glow(p, n, w.glow, false)
        });
    }
    // Zebra crossings: paint a hand's breadth over the asphalt, lit by the
    // lamps there and by headlights as the lane paint is.
    for q in &city.stripes {
        let paint = Vec3::new(0.5, 0.5, 0.52);
        let corner = |p: DVec2| {
            let pos = DVec3::new(p.x, city.height(p.x, p.y) + 0.012, p.y);
            plain(
                pos.as_vec3(),
                Vec3::Y,
                paint,
                city.lamp_light(pos, DVec3::Y),
                false,
            )
        };
        let [a, b, c, d] = *q;
        // (Counter-clockwise seen from above.)
        if (b - a).perp_dot(c - a) < 0.0 {
            mesh.quad([corner(a), corner(b), corner(c), corner(d)]);
        } else {
            mesh.quad([corner(a), corner(d), corner(c), corner(b)]);
        }
    }
    // Toll gates: a canopy across the deck, lit from under, a band of light
    // along each face over the lanes.
    for t in &city.tolls {
        let flat = |p: DVec2, y: f64| Vec3::new(p.x as f32, y as f32, p.y as f32);
        let across = flat(t.outer - t.inner, 0.0) * 0.5;
        let way = flat(t.way, 0.0) * t.half as f32;
        let middle = flat((t.inner + t.outer) * 0.5, t.under + TOLL_THICK * 0.5);
        let up = Vec3::Y * (TOLL_THICK as f32 * 0.5);
        // (A right-handed set of half-edges whichever way the deck runs.)
        let side = if across.cross(up).dot(way) > 0.0 {
            way
        } else {
            -way
        };
        mesh.cuboid(middle, [across, up, side], |p, n| {
            plain(p, n, concrete, dim, false)
        });
        for k in [-0.6, 0.0, 0.6] {
            mesh.cuboid(
                middle + across * k - up * 1.05,
                [across * 0.12, Vec3::Y * 0.03, side * 0.7],
                |p, n| glow(p, n, Vec3::new(0.9, 1.0, 1.0) * 3.0, false),
            );
        }
        for s in [-1.0, 1.0] {
            mesh.cuboid(
                middle + side * (s * 1.02) + up * 0.2,
                [across * 0.9, Vec3::Y * 0.09, side * 0.02],
                |p, n| glow(p, n, crate::sets::nightline::city::CYAN * 2.4, false),
            );
        }
    }
    // Overhead wires: dark lines against the sky's glow, catching the
    // light of the street's lamps under them.
    let wire = Vec3::splat(0.1);
    for (a, b) in &city.cables {
        let mid = (*a + *b) * 0.5;
        let light = city.lamp_light(mid - DVec3::Y * 4.0, DVec3::Y) * 0.6;
        // Two crossed strips, one upright and one flat: a line from any side
        // (16 vertices where a box was 24).
        let (a, b) = (a.as_vec3(), b.as_vec3());
        let side = (b - a).cross(Vec3::Y).normalize_or(Vec3::X) * 0.02;
        for (off, n) in [
            (Vec3::Y * 0.02, side.normalize_or(Vec3::X)),
            (side, Vec3::Y),
        ] {
            let v = |p: Vec3| plain(p, n, wire, light, false);
            // (Both faces: it is seen from under and from either side.)
            mesh.quad([v(a - off), v(b - off), v(b + off), v(a + off)]);
            mesh.quad([v(a - off), v(a + off), v(b + off), v(b - off)]);
        }
    }
    for pier in &city.piers {
        if pier.half < 0.3 {
            // A pole: its cross-arms the wires hang from, and on some a
            // transformer's can.
            let top = Vec3::new(pier.at.x as f32, pier.top as f32, pier.at.y as f32);
            for (drop, arm) in [(0.5, Vec3::X), (1.1, Vec3::Z)] {
                mesh.cuboid(
                    top - Vec3::Y * drop,
                    [arm * 0.7, Vec3::Y * 0.05, arm.cross(Vec3::Y) * 0.05],
                    |p, n| plain(p, n, concrete, dim, false),
                );
            }
            if (pier.at.x * 7.1 + pier.at.y * 3.3).sin() > 0.5 {
                mesh.cuboid(
                    top - Vec3::new(0.0, 2.9, 0.0) + Vec3::X * 0.35,
                    [Vec3::X * 0.22, Vec3::Y * 0.4, Vec3::Z * 0.22],
                    |p, n| plain(p, n, concrete, dim, false),
                );
            }
        }
        // (The box the solver has for it too.)
        let (centre, half) = pier.shape();
        let half = half.as_vec3();
        mesh.cuboid(
            centre.as_vec3(),
            [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z],
            |p, n| plain(p, n, concrete, dim, false),
        );
    }
}
