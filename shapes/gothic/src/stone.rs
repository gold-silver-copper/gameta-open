//! Cut stone as triangles. Everything a building is made of is emitted
//! here as flat-faced closed pieces (a slab with an opening, a prism, a
//! bar bent along a curve), so that what is drawn and what is walked on
//! are the same triangles.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

/// A unit number as a signed byte (-127 to 127; 0 for NaN).
fn snorm8(v: f32) -> i8 {
    if v.is_nan() {
        return 0;
    }
    (v.clamp(-1.0, 1.0) * 127.0).round() as i8
}

/// What a face is made of (the shader's `kind`).
pub mod mat {
    /// Walls: coursed ashlar.
    pub const STONE: u8 = 0;
    /// Church floors: large tiles.
    pub const FLOOR: u8 = 1;
    /// Roofs: lead sheets with standing seams.
    pub const ROOF: u8 = 2;
    /// Stained glass (the glass pipeline's only kind).
    pub const GLASS: u8 = 3;
    /// The town's ground: setts.
    pub const PAVING: u8 = 4;
    /// A flame or a lamp's pane: it shines.
    pub const GLOW: u8 = 5;
    /// Iron and dark wood.
    pub const IRON: u8 = 7;
    /// Turf.
    pub const GRASS: u8 = 8;
    /// Timber: beams, doors, furniture.
    pub const WOOD: u8 = 9;
    /// Roofs of clay tiles.
    pub const TILE: u8 = 10;
    /// Lime plaster between timbers.
    pub const PLASTER: u8 = 11;
    /// Gilding.
    pub const GOLD: u8 = 12;
    /// A vault's ribs, mouldings.
    pub const RIB: u8 = 13;
    /// Standing water.
    pub const WATER: u8 = 14;
    /// Leaves.
    pub const LEAF: u8 = 15;
    /// A window painted on a wall (lit from inside at dusk).
    pub const WINDOW: u8 = 16;
    /// Cloth: hangings, banners, altar cloths.
    pub const CLOTH: u8 = 17;
    /// Trodden earth, gravel.
    pub const DIRT: u8 = 18;
    /// Candle wax.
    pub const WAX: u8 = 19;
    /// Brick in English bond with pale mortar.
    pub const BRICK: u8 = 20;
    /// Bare rock: crags, cliffs, scree.
    pub const ROCK: u8 = 21;
    /// A castle's yard: rounded cobbles.
    pub const COBBLES: u8 = 22;
    /// Roofs of blue-grey slate: a keep's, a castle's towers', a hall's.
    pub const SLATE: u8 = 23;
    /// A door's or a shutter's leaf: studded planks.
    pub const DOOR: u8 = 24;
    /// Half-timbering: a frame of posts and braces with plaster between.
    pub const TIMBER: u8 = 25;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// The face's normal, each part -127..127.
    pub normal: [i8; 4],
    /// Glass: metres from the window's middle and its sill. Houses: metres
    /// along the wall and up it.
    pub uv: [f32; 2],
    /// The kind, a seed, and two numbers the kind reads (glass: 0 a lancet,
    /// 1 a rose; then the window's half width in units of 5 cm).
    pub mat: [u8; 4],
    /// The surface's own colour over its kind's (sRGB; white leaves the
    /// kind's as it is). Glass: the pane's palette number (255: clear
    /// quarries), then its light's width in units of 10 cm.
    pub tint: [u8; 4],
}

impl mesh::Vertex for Vertex {
    fn corner(&self) -> mesh::Corner {
        let [x, y, z, _] = self.normal.map(|c| f32::from(c) / 127.0);
        mesh::Corner {
            p: Vec3::from(self.pos),
            n: Vec3::new(x, y, z),
        }
    }

    fn at(self, c: mesh::Corner) -> Vertex {
        let n = c.n.normalize_or(Vec3::Y);
        Vertex {
            pos: c.p.into(),
            normal: [snorm8(n.x), snorm8(n.y), snorm8(n.z), self.normal[3]],
            ..self
        }
    }
}

pub type Mesh = mesh::Mesh<Vertex>;

/// A light that stays where it is: a candle stand, a lantern.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub pos: Vec3,
    pub colour: Vec3,
    /// Nothing is lit further away than this.
    pub radius: f32,
}

/// A place to build in: `o` and three unit axes, right-handed
/// (`z = x × y`). A wall's frame runs along `x`, stands along `y` and faces `z`.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub o: Vec3,
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}

impl Frame {
    /// A wall from `a` towards `b` (level; only x and z of `b` are read), standing up.
    pub fn wall(a: Vec3, b: Vec3) -> Frame {
        let x = (b - a).with_y(0.0).normalize_or(Vec3::X);
        Frame {
            o: a,
            x,
            y: Vec3::Y,
            z: x.cross(Vec3::Y),
        }
    }

    pub fn at(&self, p: Vec2, depth: f32) -> Vec3 {
        self.o + self.x * p.x + self.y * p.y + self.z * depth
    }

    /// The same frame moved by `(x, y, z)` in its own axes.
    pub fn moved(&self, x: f32, y: f32, z: f32) -> Frame {
        Frame {
            o: self.at(Vec2::new(x, y), z),
            ..*self
        }
    }
}

/// A pointed arch's curve: from its right springing `(hw, 0)` over the
/// apex `(0, rise)` to the left one, `n` pieces a side. `rise >= hw`.
pub fn arch(hw: f32, rise: f32, n: usize) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(2 * n + 1);
    for i in 0..=n {
        let x = hw * (1.0 - i as f32 / n as f32);
        out.push(Vec2::new(x, arch_height(hw, rise, x)));
    }
    for i in (0..n).rev() {
        if let Some(&p) = out.get(i) {
            out.push(Vec2::new(-p.x, p.y));
        }
    }
    out
}

/// How high a pointed arch of half width `hw` and height `rise` stands
/// `x` from its middle: two arcs of one radius that meet at the apex.
pub fn arch_height(hw: f32, rise: f32, x: f32) -> f32 {
    let rise = rise.max(hw);
    let r = (hw * hw + rise * rise) / (2.0 * hw);
    let dx = x.abs().min(hw) + r - hw;
    (r * r - dx * dx).max(0.0).sqrt()
}

/// An opening with upright sides under a pointed arch: counter-clockwise
/// from its lower right corner. `x` is its middle, `sill` its foot,
/// `spring` where the arch starts.
pub fn lancet(x: f32, hw: f32, sill: f32, spring: f32, rise: f32, n: usize) -> Vec<Vec2> {
    let mut pts = Vec::with_capacity(2 * n + 3);
    pts.push(Vec2::new(x + hw, sill));
    for i in 0..=n {
        let dx = hw * (1.0 - i as f32 / n as f32);
        pts.push(Vec2::new(x + dx, spring + arch_height(hw, rise, dx)));
    }
    for i in (1..=n).rev() {
        if let Some(&p) = pts.get(i) {
            pts.push(Vec2::new(2.0 * x - p.x, p.y));
        }
    }
    pts.push(Vec2::new(x - hw, sill));
    pts
}

/// A round opening: counter-clockwise, `n` sides.
pub fn circle(centre: Vec2, r: f32, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            centre + Vec2::new(a.cos(), a.sin()) * r
        })
        .collect()
}

/// Each corner with the next, round the polygon.
fn edges<T: Copy>(pts: &[T]) -> impl Iterator<Item = (T, T)> + '_ {
    pts.iter().copied().zip(pts.iter().copied().cycle().skip(1))
}

fn normal_of(pts: &[Vec3]) -> Vec3 {
    edges(pts).fold(Vec3::ZERO, |n, (a, b)| n + a.cross(b))
}

pub struct Builder {
    /// Drawn and solid.
    pub stone: Mesh,
    /// Drawn only: bars of tracery, ribs, mouldings out of reach.
    pub trim: Mesh,
    /// Drawn as glass, and solid.
    pub glass: Mesh,
    pub lights: Vec<Light>,
    /// Where what is built next stands: added to every point given.
    pub origin: Vec3,
    /// Where each closed piece of `stone` begins in its indices.
    pub pieces: Vec<u32>,
    /// Where each open sheet of `stone` begins and ends (vault webs).
    pub sheets: Vec<std::ops::Range<u32>>,
    /// What is built of the building's inside (see [`Builder::inner`]):
    /// while the inside is being built these are the shell's instead.
    pub inside: Layer,
    within: bool,
    mat: [u8; 4],
    tint: [u8; 4],
    fine: bool,
    uv: Option<Frame>,
}

/// One of the two parts a building is built in, its shell or its inside:
/// meshes, lights, and where the pieces and sheets of `stone` begin.
#[derive(Default, Clone)]
pub struct Layer {
    pub stone: Mesh,
    pub trim: Mesh,
    pub glass: Mesh,
    pub lights: Vec<Light>,
    pub pieces: Vec<u32>,
    pub sheets: Vec<std::ops::Range<u32>>,
}

impl Default for Builder {
    fn default() -> Builder {
        Builder {
            stone: Mesh::default(),
            trim: Mesh::default(),
            glass: Mesh::default(),
            lights: Vec::new(),
            origin: Vec3::ZERO,
            pieces: Vec::new(),
            sheets: Vec::new(),
            inside: Layer::default(),
            within: false,
            mat: [mat::STONE, 0, 0, 0],
            tint: [255; 4],
            fine: false,
            uv: None,
        }
    }
}

impl Builder {
    /// What follows is made of `kind`.
    pub fn of(&mut self, kind: u8) -> &mut Builder {
        self.mat = [kind, 0, 0, 0];
        self
    }

    /// What follows is made of this, with its seed and numbers.
    pub fn of_all(&mut self, mat: [u8; 4]) -> &mut Builder {
        self.mat = mat;
        self
    }

    /// What follows has this colour over its kind's (white: none).
    pub fn tinted(&mut self, tint: [u8; 3]) -> &mut Builder {
        self.tint = [tint[0], tint[1], tint[2], 255];
        self
    }

    /// What follows is the building's inside (`true`: floors, partitions,
    /// stairs, furniture, the lights indoors) or its shell again (`false`:
    /// all that is seen or touched from outside, and what keeps it closed).
    pub fn inner(&mut self, on: bool) {
        if on != self.within {
            self.within = on;
            let l = &mut self.inside;
            std::mem::swap(&mut self.stone, &mut l.stone);
            std::mem::swap(&mut self.trim, &mut l.trim);
            std::mem::swap(&mut self.glass, &mut l.glass);
            std::mem::swap(&mut self.lights, &mut l.lights);
            std::mem::swap(&mut self.pieces, &mut l.pieces);
            std::mem::swap(&mut self.sheets, &mut l.sheets);
        }
    }

    /// Whether the inside is being built.
    pub fn inner_now(&self) -> bool {
        self.within
    }

    /// Runs `f` with its pieces drawn but not solid.
    pub fn fine(&mut self, f: impl FnOnce(&mut Builder)) {
        let was = std::mem::replace(&mut self.fine, true);
        f(self);
        self.fine = was;
    }

    /// Runs `f` with every vertex given its place in `frame` as `uv`.
    pub fn mapped(&mut self, frame: Frame, f: impl FnOnce(&mut Builder)) {
        let was = self.uv.replace(frame);
        f(self);
        self.uv = was;
    }

    fn mesh(&mut self) -> &mut Mesh {
        if self.mat[0] == mat::GLASS {
            &mut self.glass
        } else if self.fine {
            &mut self.trim
        } else {
            &mut self.stone
        }
    }

    /// Begins a closed piece.
    fn piece(&mut self) {
        if !self.fine && self.mat[0] != mat::GLASS {
            self.pieces.push(self.stone.indices.len() as u32);
        }
    }

    /// Runs `f`, whose faces together are one closed piece (a roof's body
    /// under its slopes: faces of more than one material).
    pub fn closed(&mut self, f: impl FnOnce(&mut Builder)) {
        self.piece();
        f(self);
    }

    /// Runs `f`, whose faces are an open sheet (seen from one side only).
    pub fn sheet(&mut self, f: impl FnOnce(&mut Builder)) {
        let from = self.stone.indices.len() as u32;
        f(self);
        let to = self.stone.indices.len() as u32;
        if to > from {
            self.sheets.push(from..to);
        }
    }

    /// A light at `pos` that reaches `radius`.
    pub fn light(&mut self, pos: Vec3, colour: Vec3, radius: f32) {
        self.lights.push(Light {
            pos: pos + self.origin,
            colour,
            radius,
        });
    }

    /// A flat face: its corners counter-clockwise seen from its front.
    pub fn face(&mut self, pts: &[Vec3]) {
        self.emit_face(pts, false);
    }

    fn emit_face(&mut self, pts: &[Vec3], rev: bool) {
        let n = normal_of(pts).normalize_or_zero();
        if n == Vec3::ZERO || pts.len() < 3 {
            return;
        }
        let n = if rev { -n } else { n };
        let normal = [snorm8(n.x), snorm8(n.y), snorm8(n.z), 0];
        let (mat, tint, uv, origin) = (self.mat, self.tint, self.uv, self.origin);
        let mesh = self.mesh();
        let first = mesh.vertices.len() as u32;
        let vertex = |p: Vec3| Vertex {
            pos: (p + origin).into(),
            normal,
            uv: uv.map_or([0.0; 2], |f| {
                let d = p - f.o;
                [d.dot(f.x), d.dot(f.y)]
            }),
            mat,
            tint,
        };
        if rev {
            mesh.vertices.extend(pts.iter().rev().copied().map(vertex));
        } else {
            mesh.vertices.extend(pts.iter().copied().map(vertex));
        }
        for i in 1..pts.len() as u32 - 1 {
            mesh.indices.extend([first, first + i, first + i + 1]);
        }
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        // Two faces, so a quad that is not flat still has true normals.
        if (b - a).cross(c - a).dot(d - a).abs() < 1e-4 {
            self.face(&[a, b, c, d]);
        } else {
            self.face(&[a, b, c]);
            self.face(&[a, c, d]);
        }
    }

    /// A flat polygon `base` pushed out by `offset` into a closed piece.
    pub fn prism(&mut self, base: &[Vec3], offset: Vec3) {
        if base.len() <= 16 {
            let mut top = [Vec3::ZERO; 16];
            for (&p, dst) in base.iter().zip(&mut top) {
                *dst = p + offset;
            }
            if let Some(top) = top.get(..base.len()) {
                self.taper(base, top);
            }
        } else {
            let top: Vec<Vec3> = base.iter().map(|&p| p + offset).collect();
            self.taper(base, &top);
        }
    }

    /// A closed piece between two flat polygons of as many corners (a
    /// pier's splayed foot, a spire's lower stage).
    pub fn taper(&mut self, base: &[Vec3], top: &[Vec3]) {
        if base.len() < 3 || base.len() != top.len() {
            return;
        }
        self.piece();
        let up = top.iter().sum::<Vec3>() - base.iter().sum::<Vec3>();
        let flip = normal_of(base).dot(up) < 0.0;
        self.emit_face(top, flip);
        self.emit_face(base, !flip);
        for ((a, b), (ta, tb)) in edges(base).zip(edges(top)) {
            if flip {
                self.quad(b, a, ta, tb);
            } else {
                self.quad(a, b, tb, ta);
            }
        }
    }

    /// A closed piece from a flat polygon to a point (a spire, a pinnacle).
    pub fn cone(&mut self, base: &[Vec3], apex: Vec3) {
        if base.len() < 3 {
            return;
        }
        self.piece();
        let centre = base.iter().sum::<Vec3>() / base.len() as f32;
        let flip = normal_of(base).dot(apex - centre) < 0.0;
        self.emit_face(base, !flip);
        for (a, b) in edges(base) {
            if flip {
                self.face(&[b, a, apex]);
            } else {
                self.face(&[a, b, apex]);
            }
        }
    }

    /// A box between two corners.
    pub fn block(&mut self, lo: Vec3, hi: Vec3) {
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        let base = [
            Vec3::new(lo.x, lo.y, lo.z),
            Vec3::new(lo.x, lo.y, hi.z),
            Vec3::new(hi.x, lo.y, hi.z),
            Vec3::new(hi.x, lo.y, lo.z),
        ];
        let off = Vec3::Y * (hi.y - lo.y);
        self.taper(&base, &base.map(|p| p + off));
    }

    /// A box in a frame: between `(x0, y0, z0)` and `(x1, y1, z1)` in its axes.
    pub fn block_in(&mut self, f: &Frame, lo: Vec3, hi: Vec3) {
        let base = [
            f.at(Vec2::new(lo.x, lo.y), lo.z),
            f.at(Vec2::new(hi.x, lo.y), lo.z),
            f.at(Vec2::new(hi.x, hi.y), lo.z),
            f.at(Vec2::new(lo.x, hi.y), lo.z),
        ];
        let off = f.z * (hi.z - lo.z);
        self.taper(&base, &base.map(|p| p + off));
    }

    /// An upright prism on a regular polygon: `n` sides, a corner `r`
    /// from `centre` (at its foot), the first corner turned by `turn`.
    pub fn column(&mut self, centre: Vec3, r: f32, height: f32, n: usize, turn: f32) {
        if n <= 16 {
            let mut base = [Vec3::ZERO; 16];
            let mut top = [Vec3::ZERO; 16];
            let off = Vec3::Y * height;
            for i in 0..n {
                let a = turn + i as f32 / n as f32 * std::f32::consts::TAU;
                let p = centre + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
                if let (Some(b), Some(t)) = (base.get_mut(i), top.get_mut(i)) {
                    *b = p;
                    *t = p + off;
                }
            }
            if let (Some(base), Some(top)) = (base.get(..n), top.get(..n)) {
                self.taper(base, top);
            }
        } else {
            self.prism(&ring(centre, r, n, turn), Vec3::Y * height);
        }
    }

    /// A slab of wall in `f`: the rectangle `lo..hi`, from depth `z0` to
    /// `z1`, with a convex `hole` (counter-clockwise) cut through it.
    pub fn panel(&mut self, f: &Frame, lo: Vec2, hi: Vec2, hole: &[Vec2], z0: f32, z1: f32) {
        if hole.len() < 3 {
            self.block_in(f, lo.extend(z0), hi.extend(z1));
            return;
        }
        self.piece();
        let corners = [
            Vec2::new(hi.x, hi.y),
            Vec2::new(lo.x, hi.y),
            Vec2::new(lo.x, lo.y),
            Vec2::new(hi.x, lo.y),
        ];
        // The hole's corners furthest right, up, left and down: each of the
        // rectangle's corners sees the hole's edge between two of them.
        let far = |key: fn(Vec2) -> f32| {
            hole.iter()
                .enumerate()
                .max_by(|a, b| key(*a.1).total_cmp(&key(*b.1)))
                .map_or(0, |(i, _)| i)
        };
        let turns = [far(|p| p.x), far(|p| p.y), far(|p| -p.x), far(|p| -p.y)];
        let mut emit_tri = |a: Vec2, b: Vec2, c: Vec2| {
            if (b - a).perp_dot(c - a) >= 1e-6 {
                self.face(&[f.at(a, z1), f.at(b, z1), f.at(c, z1)]);
                self.face(&[f.at(c, z0), f.at(b, z0), f.at(a, z0)]);
            }
        };
        let n = hole.len();
        for (k, corner) in corners.into_iter().enumerate() {
            let (Some(&from), Some(&to)) = (turns.get(k), turns.get((k + 1) % 4)) else {
                continue;
            };
            let mut i = from;
            while i != to {
                let next = (i + 1) % n;
                if let (Some(&a), Some(&b)) = (hole.get(i), hole.get(next)) {
                    emit_tri(b, a, corner);
                }
                i = next;
            }
            // Between this corner's fan and the last one's.
            let before = corners.get((k + 3) % 4).copied().unwrap_or(corner);
            if let Some(&h) = hole.get(from) {
                emit_tri(before, corner, h);
            }
        }
        for (a, b) in edges(hole) {
            self.quad(f.at(a, z1), f.at(b, z1), f.at(b, z0), f.at(a, z0));
        }
        let outline = [corners[2], corners[3], corners[0], corners[1]];
        for (a, b) in edges(&outline) {
            self.quad(f.at(a, z1), f.at(a, z0), f.at(b, z0), f.at(b, z1));
        }
    }

    /// A bar of stone along `path`: `w` wide along `side` (which the bar
    /// keeps facing) and `d` deep the other way. `closed` joins its end to
    /// its start (a ring).
    pub fn bar(&mut self, path: &[Vec3], side: Vec3, w: f32, d: f32, closed: bool) {
        let n = path.len();
        if n < 2 {
            return;
        }
        self.piece();
        let at = |i: usize| path.get(i % n).copied().unwrap_or(Vec3::ZERO);
        let section = |i: usize| -> [Vec3; 4] {
            let before = if closed || i > 0 {
                at(i + n - 1)
            } else {
                at(i)
            };
            let after = if closed || i + 1 < n {
                at(i + 1)
            } else {
                at(i)
            };
            let dir = (after - before).normalize_or(Vec3::Y);
            let other = dir.cross(side).normalize_or(Vec3::Y);
            let side = other.cross(dir);
            let (s, o, p) = (side * w * 0.5, other * d * 0.5, at(i));
            [p + s + o, p - s + o, p - s - o, p + s - o]
        };
        let last = if closed { n } else { n - 1 };
        for i in 0..last {
            let (a, b) = (section(i), section((i + 1) % n));
            for ((a0, a1), (b0, b1)) in edges(&a).zip(edges(&b)) {
                self.quad(a0, a1, b1, b0);
            }
        }
        if !closed {
            let (first, end) = (section(0), section(n - 1));
            self.face(&[first[3], first[2], first[1], first[0]]);
            self.face(&end);
        }
    }

    /// One web of a rib vault: the triangle from the keystone over `key`
    /// to the springings over `a` and `b`. Its ridge runs level from the
    /// keystone to the middle of `a`-`b`, and it falls either way to the
    /// ribs as a pointed arch does. `spring` is the height the ribs start
    /// at and `rise` how far they climb; `n` pieces along the ridge. Seen
    /// from below only.
    pub fn web(&mut self, key: Vec2, a: Vec2, b: Vec2, spring: f32, rise: f32, n: usize) {
        let mid = (a + b) * 0.5;
        let point = |u: f32, v: f32| {
            let p = key + (mid - key) * v + (b - a) * 0.5 * u;
            Vec3::new(p.x, spring + rise * vault_height(u), p.y)
        };
        self.sheet(|s| {
            // Each half apart, so the crease of the ridge is an edge.
            for side in [-1.0f32, 1.0] {
                let at = |j: usize, i: usize| {
                    let v = j as f32 / n as f32;
                    let across = if j == 0 {
                        0.0
                    } else {
                        1.0 - i as f32 / j as f32
                    };
                    point(side * v * across, v)
                };
                let mut tri = |a: Vec3, b: Vec3, c: Vec3| {
                    if (b - a).cross(c - a).y > 0.0 {
                        s.face(&[c, b, a]);
                    } else {
                        s.face(&[a, b, c]);
                    }
                };
                for j in 0..n {
                    for i in 0..=j {
                        tri(at(j, i), at(j + 1, i), at(j + 1, i + 1));
                        if i < j {
                            tri(at(j, i), at(j + 1, i + 1), at(j, i + 1));
                        }
                    }
                }
            }
        });
    }

    /// The rib under a web's edge, from the springing over `from` to the
    /// keystone over `key`, `w` wide and `d` deep (a diagonal; an arch
    /// across a bay is two ribs, from its ends to its middle).
    pub fn rib(&mut self, from: Vec2, key: Vec2, spring: f32, rise: f32, w: f32, d: f32) {
        const N: usize = 10;
        let path: [Vec3; N + 1] = std::array::from_fn(|i| {
            let t = i as f32 / N as f32;
            let p = from.lerp(key, t);
            Vec3::new(p.x, spring + rise * vault_height(1.0 - t) - d * 0.4, p.y)
        });
        let across = (key - from).perp().normalize_or(Vec2::X);
        self.bar(&path, Vec3::new(across.x, 0.0, across.y), w, d, false);
    }
}

/// The one curve every vault follows: how high (0..1) a web or rib stands
/// `r` (0..1) from its ridge towards its springing. A pointed arch a third
/// taller than half its span, stretched to each web's own size, so webs
/// that share a rib meet along it.
pub fn vault_height(r: f32) -> f32 {
    const POINT: f32 = 1.3;
    arch_height(1.0, POINT, r) / POINT
}

/// A regular polygon's corners, level, counter-clockwise seen from above.
pub fn ring(centre: Vec3, r: f32, n: usize, turn: f32) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let a = turn - i as f32 / n as f32 * std::f32::consts::TAU;
            centre + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
        })
        .collect()
}
