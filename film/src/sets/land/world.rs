//! The mountains: one height function of (x, z) in metres, and everything
//! derived from it (surface, forests, cairns). The game's physics and the
//! GPU's meshes both read it, so what you see is what you stand on.

use crate::sets::land::drainage::{AROUND, Level, Reach};
use glam::{Vec2, Vec3};
use seed::num::smoothstep;
use seed::{Fractal, Noise, cell, unit};

/// Below this the fjords and lakes are frozen flat.
pub const SEA: f32 = 0.0;
/// Spacing of the forest grid, metres.
pub const TREE_CELL: f32 = 7.0;
/// The big rivers' grid, and the side streams'.
const MAJOR: f32 = 2600.0;
const MINOR: f32 = 760.0;

#[derive(Clone, Copy, Debug)]
pub struct Terrain {
    pub seed: u32,
    /// How a shot reshapes the world (flattened plains, a town's pad).
    pub shape: Shape,
    /// The broad land's fields at the world's middle (`LAND`'s, in order).
    middle: [f32; 3],
}

/// How a shot reshapes a world: the mountains scaled about `level`, a
/// plain pressed flat round a point, a pad levelled for a town.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Times the land's height above (or below) `level`.
    pub relief: f32,
    pub level: f32,
    /// A plain at `level`: centre x, z, the radius it is flat to, the radius it rises from. 0: none.
    pub flat: [f32; 4],
    /// A town's pad: centre x, z, radius, height. 0: none.
    pub pad: [f32; 4],
    /// Times the forests.
    pub trees: f32,
}

impl Shape {
    pub const NONE: Shape = Shape { relief: 1.0, level: 0.0, flat: [0.0; 4], pad: [0.0; 4], trees: 1.0 };
}

/// The broad land's fields, anchored at the world's middle: (salt, layers).
const LAND: [(u64, u32); 3] = [(0x11, 3), (0x12, 2), (0x13, 3)];

/// What a point of ground is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// 0 bare rock .. 1 deep snow.
    pub snow: f32,
    /// 0 .. 1 blue ice (frozen rivers and lakes, ice falls; climbable, slick).
    pub ice: f32,
    /// 0 .. 1 loose scree below the cliffs.
    pub scree: f32,
    /// 0 .. 1 of the snow is deep powder (shaded faces up high): skis sink in
    /// it slow and float on it fast. (Where it is neither powder nor ice the
    /// snow is packed.)
    pub powder: f32,
    pub normal: Vec3,
}

/// The way the low arctic sun shines from through the day, flat: faces
/// turned to it are sun-crusted, faces turned from it keep their powder.
const SUNWARD: Vec2 = Vec2::new(0.6, 0.8);

/// The ground at a point, with what the rivers made of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Height (under the sea where a fjord goes below it).
    pub h: f32,
    /// 0..1: on a frozen river or lake.
    pub river: f32,
    /// 0..1: how wet the ground is (near water, in valley floors).
    pub wet: f32,
    /// 0..1: on a valley floor (smooth ground, no moguls).
    pub floor: f32,
}

/// What can grow at a point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Growth {
    /// 0..1: room for a tree at all (low enough, gentle enough, dry land).
    pub room: f32,
    /// 0..1: how thick the forest stands here.
    pub forest: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub pos: Vec3,
    pub height: f32,
    pub yaw: f32,
    /// Colour variation 0..1.
    pub tint: f32,
    /// Snow on the branches 0..1.
    pub snow: f32,
}

/// A spruce one unit tall, the shape both the mesh and the collisions use.
pub mod spruce {
    /// The trunk's radius at the ground.
    pub const TRUNK: f32 = 0.035;
    /// Tiers of branches, bottom to top.
    pub const TIERS: usize = 7;
    /// How far a branch tip droops below its tier's base, at most.
    pub const DROOP: f32 = 0.04;

    /// Tier `t`'s cone: (base height, tip height, radius at the base).
    pub fn tier(t: usize) -> (f32, f32, f32) {
        let f = t as f32 / TIERS as f32;
        let y0 = 0.12 + f * 0.78;
        (y0, y0 + 0.3 - f * 0.12, 0.36 * (1.0 - f * 0.85))
    }
}

/// A smooth minimum: valleys meet mountains in rounded banks, not creases.
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Half the width of a big river's flat valley floor.
fn valley_floor(acc: f32) -> f32 {
    25.0 + 30.0 * acc.sqrt()
}

/// A big river's U-shaped glacial valley: a flat floor as wide as the
/// river is big, walls steepening away from it. Height above the bed at
/// `dist` from the river.
fn major_valley(dist: f32, acc: f32) -> f32 {
    let d = (dist - valley_floor(acc)).max(0.0) / (1.0 + 0.25 * acc.sqrt());
    0.07 * d + 0.0011 * d * d
}

/// A side stream's gully: narrow, with walls that open out.
fn minor_valley(dist: f32, acc: f32) -> f32 {
    let d = (dist - (4.0 + 5.0 * acc.sqrt())).max(0.0);
    0.12 * d + 0.0022 * d * d
}

/// The land as the rivers carve it: every stretch cuts its valley, and the
/// ground is the lowest of them, so where two valleys meet the land
/// between them is a ridge, never a step.
fn valley(reaches: &[Reach], profile: fn(f32, f32) -> f32) -> f32 {
    reaches
        .iter()
        .map(|r| r.bed + profile(r.dist, r.acc))
        .fold(f32::MAX, f32::min)
}

/// A lake in a basin: its surface and how far it spreads.
struct Lake {
    dist: f32,
    level: f32,
    radius: f32,
}

fn lake(r: &Reach) -> Option<Lake> {
    (r.sink && r.bed > SEA + 5.0).then(|| Lake {
        dist: r.dist,
        level: r.bed + 10.0 + 2.0 * r.acc,
        radius: 350.0 + 120.0 * r.acc.sqrt(),
    })
}

impl Terrain {
    pub fn new(seed: u32) -> Terrain {
        let field = |salt| Noise::gradient(u64::from(seed), salt);
        let middle = LAND.map(|(salt, layers)| Fractal::new(layers).fbm(&field(salt), 0.0, 0.0));
        Terrain { seed, middle, shape: Shape::NONE }
    }

    /// The same world reshaped.
    pub fn shaped(mut self, shape: Shape) -> Terrain {
        self.shape = shape;
        self
    }

    /// `h` at `p` as the shape has it, and how much of it is pressed flat (0..1).
    fn reshape(&self, p: Vec2, h: f32) -> (f32, f32) {
        let s = &self.shape;
        let mut h = s.level + (h - s.level) * s.relief;
        let mut flat = 0.0;
        if s.flat[3] > 0.0 {
            let d = p.distance(Vec2::new(s.flat[0], s.flat[1]));
            let m = smoothstep(s.flat[3], s.flat[2], d);
            h += (s.level + (h - s.level) * 0.035 - h) * m;
            flat = m;
        }
        if s.pad[2] > 0.0 {
            let d = p.distance(Vec2::new(s.pad[0], s.pad[1]));
            let m = smoothstep(s.pad[2] * 1.8, s.pad[2], d);
            h += (s.pad[3] - h) * m;
            flat = flat.max(m);
        }
        (h, flat)
    }

    /// Whether (x, z) is on the town's pad.
    pub fn on_pad(&self, x: f32, z: f32) -> bool {
        let s = &self.shape;
        s.pad[2] > 0.0 && Vec2::new(x, z).distance(Vec2::new(s.pad[0], s.pad[1])) < s.pad[2] * 1.3
    }

    /// One of the world's noise fields, named by `salt`.
    fn field(&self, salt: u64) -> Noise {
        Noise::gradient(u64::from(self.seed), salt)
    }

    /// What the world draws for cell (i, j) of a grid, for the purpose
    /// named by `salt`: 0..1.
    fn draw(&self, salt: u64, i: i32, j: i32) -> f32 {
        unit(cell(u64::from(self.seed), salt, i, j))
    }

    /// The broad land's field `LAND[k]` at `p` (in units of its features),
    /// less its value at the world's middle: 0 there whatever the seed.
    /// Fjell's world is built round a massif at its middle: the title circles
    /// it, the skier first stands there, and a run's start is searched for
    /// among its summits. So every world's middle is middling land (massifs
    /// a third high, a level tilt) with mountains standing on it: a design
    /// property, not a threshold. (Found in stack plan F2: unanchored, many
    /// worlds' middles were low ground, and 30 of worlds 1 to 200 had no
    /// summit to ski from, against 3 of main's, whose old noise happened to
    /// be 0 there. Searching elsewhere instead was measured: from the nearest
    /// ring of cells with a line, 29 of worlds 1 to 200 had too little of one
    /// kind of snow round the start; from the highest summits within 13.4 km,
    /// 42; anchored, 9; main, 3.)
    fn anchored(&self, k: usize, p: Vec2) -> f32 {
        let (Some(&(salt, layers)), Some(middle)) = (LAND.get(k), self.middle.get(k)) else {
            return 0.0;
        };
        Fractal::new(layers).fbm(&self.field(salt), p.x, p.y) - middle
    }

    fn massif(&self, p: Vec2) -> f32 {
        smoothstep(-0.3, 0.45, self.anchored(0, p / 16000.0))
    }

    /// The broad lie of the land that the water follows: high massifs,
    /// lower coast, the sea.
    fn base(&self, p: Vec2) -> f32 {
        let m = self.massif(p);
        let tilt = self.anchored(1, p / 40000.0) * 0.5 + 0.5;
        -260.0 + 520.0 * tilt + 950.0 * m + 260.0 * self.anchored(2, p / 6000.0)
    }

    /// The mountains standing on the base: ridgelines and arêtes, rounded
    /// shoulders lower down. Never below the base.
    fn relief(&self, p: Vec2) -> f32 {
        let m = self.massif(p);
        let q = p / 2300.0;
        let warp = Fractal::new(3);
        let q = q + Vec2::new(
            warp.fbm(&self.field(0x21), q.x * 0.8, q.y * 0.8),
            warp.fbm(&self.field(0x22), q.x * 0.8, q.y * 0.8),
        ) * 0.45;
        // (the ridges' layers are a touch more than twice as fine each, as they were)
        let ridges = Fractal {
            lacunarity: 2.025,
            ..Fractal::new(6)
        };
        let ridge = ridges.ridged(&self.field(0x31), q.x * 1.2, q.y * 1.2);
        let body = Fractal::new(6).eroded(&self.field(0x41), q.x, q.y) * 0.5 + 0.5;
        let peaks = (ridge * 0.55 + body * 0.5).max(0.0).powf(1.7);
        // (a fifth taller than they were; runs now begin on the highest summits, which
        // were always far taller and steeper than the nearby tops runs used to begin under)
        peaks * (264.0 + 1860.0 * m)
    }

    fn mountain(&self, p: Vec2) -> f32 {
        self.base(p) + self.relief(p)
    }

    /// The land carved by the big rivers only (what the side streams
    /// follow), and the big rivers around.
    fn carved_major(&self, p: Vec2) -> (f32, [Reach; AROUND]) {
        let base = |q: Vec2| self.base(q);
        let major = Level {
            seed: self.seed,
            id: 0,
            cell: MAJOR,
            height: &base,
        };
        let reaches = major.around(p);
        let m = self.mountain(p);
        let mut h = smin(m, valley(&reaches, major_valley), 60.0);
        // lakes fill the basins the water can't leave
        let dry = h;
        for r in reaches.iter().filter_map(lake) {
            if dry < r.level {
                h = h.max(dry + (r.level - dry) * smoothstep(r.radius, r.radius * 0.6, r.dist));
            }
        }
        (h, reaches)
    }

    /// The ground and its water at (x, z).
    pub fn sample(&self, x: f32, z: f32) -> Sample {
        let p = Vec2::new(x, z);
        let (h1, big) = self.carved_major(p);
        // side streams cut gullies and couloirs into the slopes and feed the rivers
        let carved = |q: Vec2| self.carved_major(q).0;
        let minor = Level {
            seed: self.seed,
            id: 1,
            cell: MINOR,
            height: &carved,
        };
        let small = minor.around(p);
        let mut h = smin(h1, valley(&small, minor_valley), 18.0);

        // where the water is: the most of what any stretch nearby says
        let mut river = 0.0f32;
        let mut floor = 0.0f32;
        let mut wet = 0.0f32;
        for r in &big {
            let wr = 3.0 + 2.5 * r.acc.sqrt();
            river = river.max(smoothstep(wr, wr * 0.5, r.dist) * smoothstep(r.bed + 4.0, r.bed, h));
            let w = valley_floor(r.acc);
            floor = floor.max(smoothstep(w + 80.0, w, r.dist));
            wet = wet.max(smoothstep(400.0, 0.0, r.dist));
        }
        for r in &small {
            let wr = 1.0 + 0.9 * r.acc.sqrt();
            // only streams with a catchment run (springs are dry gullies)
            let flows = smoothstep(2.5, 3.5, r.acc);
            river = river
                .max(flows * smoothstep(wr, wr * 0.4, r.dist) * smoothstep(r.bed + 2.0, r.bed, h));
            wet = wet.max(smoothstep(90.0, 0.0, r.dist) * 0.7);
        }
        // the lake's ice, fading out up its shore (a hard edge here would
        // step the ground, since ice and floors are smooth)
        for l in big.iter().filter_map(lake) {
            let ice = smoothstep(l.radius, l.radius * 0.9, l.dist)
                * smoothstep(l.level + 1.0, l.level, h);
            river = river.max(ice);
            floor = floor.max(ice);
            wet = wet.max(ice);
        }

        // rolling detail for the skis, but valley floors and ice stay smooth
        let rough = (1.0 - floor) * (1.0 - river);
        let d1 = Fractal::new(3).fbm(&self.field(0x61), x / 55.0, z / 55.0) * 4.5;
        let d2 = self.field(0x62).at(x / 11.0, z / 11.0) * 0.6;
        h += (d1 + d2) * rough * (0.35 + 0.65 * smoothstep(-40.0, 300.0, h));
        let (h, flat) = self.reshape(p, h);
        let river = river * (1.0 - flat);
        let floor = floor.max(flat);
        Sample {
            h,
            river,
            wet,
            floor,
        }
    }

    /// The ground's raw height (fjords below the sea included).
    pub fn raw(&self, x: f32, z: f32) -> f32 {
        self.sample(x, z).h
    }

    /// The height you stand on: frozen sea where the ground dips under it.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.raw(x, z).max(SEA)
    }

    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.6;
        let hx = self.height(x + e, z) - self.height(x - e, z);
        let hz = self.height(x, z + e) - self.height(x, z - e);
        Vec3::new(-hx, 2.0 * e, -hz).normalize_or(Vec3::Y)
    }

    /// The surface where the ground has this sample and normal.
    pub fn surface_of(&self, x: f32, z: f32, s: &Sample, normal: Vec3) -> Surface {
        let ny = normal.y;
        let h = s.h;
        if h <= SEA + 0.01 {
            return Surface {
                snow: 0.35,
                ice: 0.0,
                scree: 0.0,
                powder: 0.0,
                normal: Vec3::Y,
            };
        }
        let n = Fractal::new(3).fbm(&self.field(0x71), x / 40.0, z / 40.0);
        // snow sticks to anything not too steep; snowfields up high
        let lo = 0.6 - 0.08 * smoothstep(600.0, 1400.0, h);
        let hold = smoothstep(lo + 0.06 * n, lo + 0.2 + 0.06 * n, ny);
        let alt = smoothstep(-200.0, 400.0, h + n * 150.0);
        let snow = (hold * (0.45 + 0.55 * alt)).clamp(0.0, 1.0);
        // ice: frozen rivers and lakes; ice falls on steep faces up high
        let streak = self.field(0x72).at(x / 30.0, z / 240.0) * 0.5 + 0.5;
        let falls = smoothstep(0.75, 0.45, ny)
            * smoothstep(500.0, 900.0, h)
            * smoothstep(0.5, 0.78, streak);
        // Snow kinds, by aspect, height and steepness: how much a face turns to
        // the sun or away from it (nothing on the flat)
        let aspect = Vec2::new(normal.x, normal.z).dot(SUNWARD);
        let patch = Fractal::new(2).fbm(&self.field(0x73), x / 160.0, z / 160.0);
        // powder keeps on medium faces (about 18 to 40 degrees) turned from the sun, up high
        let powder = (snow
            * smoothstep(0.03, 0.15, -aspect)
            * smoothstep(450.0, 800.0, h + n * 120.0)
            * smoothstep(0.72, 0.78, ny)
            * smoothstep(0.97, 0.93, ny)
            * smoothstep(-0.3, -0.05, patch))
        .clamp(0.0, 1.0);
        // steep sunny faces lower down melt by day and freeze: a crust of ice
        let crust = snow
            * smoothstep(0.03, 0.15, aspect)
            * smoothstep(0.93, 0.86, ny)
            * smoothstep(1300.0, 900.0, h + n * 120.0)
            * smoothstep(-0.15, 0.1, patch)
            * 0.6;
        let ice = falls.max(s.river * 0.9).max(crust).clamp(0.0, 1.0);
        // scree: loose stone on the medium slopes under the cliffs
        let scree = (smoothstep(0.6, 0.7, ny)
            * smoothstep(0.88, 0.78, ny)
            * (1.0 - snow)
            * (1.0 - s.river))
            .clamp(0.0, 1.0);
        Surface {
            snow,
            ice,
            scree,
            powder,
            normal,
        }
    }

    pub fn treeline(&self, x: f32, z: f32) -> f32 {
        560.0 + 140.0 * Fractal::new(2).fbm(&self.field(0x81), x / 3000.0, z / 3000.0)
    }

    /// Stands of forest with open fell between them: 0..1.
    fn stands(&self, x: f32, z: f32) -> f32 {
        let forests = Fractal::new(2).fbm(&self.field(0x9000), x / 1100.0, z / 1100.0);
        smoothstep(-0.25, 0.25, forests + 0.1)
    }

    /// What can grow at (x, z), where the ground has this sample and
    /// normal. The trees grow from it, and far off, where no trees are
    /// drawn, the ground is tinted by it.
    pub fn growth(&self, x: f32, z: f32, sample: &Sample, n: Vec3) -> Growth {
        if sample.h < SEA + 2.0 || sample.river > 0.02 {
            return Growth::default();
        }
        // thinning toward the treeline and on slopes; none on cliffs
        let line = self.treeline(x, z);
        let room = smoothstep(line, line - 260.0, sample.h) * smoothstep(0.86, 0.97, n.y);
        // sun-facing slopes grow more; the wet ground most
        let aspect = (0.75 + (n.z * 0.8 - n.x * 0.6).clamp(-1.0, 1.0)).clamp(0.5, 1.0);
        let moist = 0.35 + 0.65 * sample.wet;
        Growth {
            room,
            forest: self.stands(x, z) * room * moist * aspect,
        }
    }

    /// The tree in forest cell (i, j), if one grows there: in the stands of
    /// `growth`, in groups with glades between them, and a lone tree here
    /// and there; never on cliffs, ice or riverbeds.
    pub fn tree(&self, i: i32, j: i32) -> Option<Tree> {
        // each of the tree's draws its own, so none follows another
        let jx = self.draw(0x9001, i, j) - 0.5;
        let jz = self.draw(0x9002, i, j) - 0.5;
        let x = (i as f32 + 0.5 + jx * 0.9) * TREE_CELL;
        let z = (j as f32 + 0.5 + jz * 0.9) * TREE_CELL;
        // trees stand in groups, with glades between them: where the
        // forest is thick the groups are wide and merge, where it thins
        // only their hearts are left
        let group = Fractal::new(3).fbm(&self.field(0x9031), x / 90.0, z / 90.0);
        let grouped = |forest: f32| {
            let edge = 0.52 - 0.4 * forest;
            0.95 * smoothstep(edge, edge + 0.04, group)
        };
        let roll = self.draw(0x9077, i, j) / self.shape.trees.max(1e-3);
        if self.on_pad(x, z) {
            return None;
        }
        let lone = 0.005;
        // cheap rejections first: the forests' outlines
        if roll > grouped(self.stands(x, z)).max(lone) {
            return None;
        }
        let sample = self.sample(x, z);
        let g = self.growth(x, z, &sample, self.normal(x, z));
        if roll >= grouped(g.forest) * g.room.sqrt() && roll >= lone * g.room {
            return None;
        }
        let h = sample.h;
        let line = self.treeline(x, z);
        let alt = smoothstep(line, line - 260.0, h);
        let size = self.draw(0x9099, i, j);
        Some(Tree {
            pos: Vec3::new(x, h - 0.3, z),
            height: (5.0 + 13.0 * size * size) * (0.4 + 0.6 * alt),
            yaw: self.draw(0x90aa, i, j) * std::f32::consts::TAU,
            tint: self.draw(0x90bb, i, j),
            snow: smoothstep(0.0, 400.0, h) * 0.7 + 0.3 * self.draw(0x90cc, i, j),
        })
    }

    /// Trees whose cells fall inside the square [min, max).
    pub fn trees_in(&self, min: Vec2, max: Vec2, out: &mut Vec<Tree>) {
        let (i0, j0) = (
            (min.x / TREE_CELL).floor() as i32,
            (min.y / TREE_CELL).floor() as i32,
        );
        let (i1, j1) = (
            (max.x / TREE_CELL).ceil() as i32,
            (max.y / TREE_CELL).ceil() as i32,
        );
        for j in j0..j1 {
            for i in i0..i1 {
                if let Some(t) = self.tree(i, j) {
                    out.push(t);
                }
            }
        }
    }
}
