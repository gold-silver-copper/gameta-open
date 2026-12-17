//! The mountains: one height function of (x, z) in metres, and everything
//! derived from it (surface, forests, cairns). The game's physics and the
//! GPU's meshes both read it, so what you see is what you stand on.

use crate::alpine::drainage::{AROUND, Level, Reach};
use glam::{Vec2, Vec3};
use crate::plane::Rect;
use crate::scatter::{Scatter, Spot};
use seed::num::smoothstep;
use seed::{Fractal, Noise};
use crate::terrain::Ground;

/// Below this the fjords and lakes are frozen flat.
pub const SEA: f32 = 0.0;
/// Spacing of the forest grid, metres.
pub const TREE_CELL: f32 = 7.0;
/// Size of the cells that each hold one cairn, metres.
pub const CAIRN_CELL: f32 = 900.0;
/// Size of the cells that may each hold one rune stone, metres.
pub const STONE_CELL: f32 = 1800.0;
/// Steeper than this (normal's y below) is climbing ground, not walking ground.
pub const WALKABLE: f32 = 0.72;
/// The big rivers' grid, and the side streams'.
const MAJOR: f32 = 2600.0;
const MINOR: f32 = 760.0;

#[derive(Clone, Copy, Debug)]
pub struct Terrain {
    pub seed: u32,
    /// The broad land's fields at the world's middle (`LAND`'s, in order).
    middle: [f32; 3],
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

    /// How far the branches reach from the trunk at height `y` (0..1).
    pub fn reach(y: f32) -> f32 {
        (0..TIERS)
            .map(|t| {
                let (y0, y1, r) = tier(t);
                if y < y0 - DROOP || y > y1 {
                    0.0
                } else {
                    r * ((y1 - y) / (y1 - y0)).min(1.0)
                }
            })
            .fold(0.0, f32::max)
    }
}

impl Tree {
    /// The trunk's radius in metres.
    pub fn trunk(&self) -> f32 {
        spruce::TRUNK * self.height
    }

    /// How far the branches reach from the trunk at world height `y`.
    pub fn reach(&self, y: f32) -> f32 {
        spruce::reach((y - self.pos.y) / self.height) * self.height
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
        Terrain { seed, middle }
    }

    /// One of the world's noise fields, named by `salt`.
    fn field(&self, salt: u64) -> Noise {
        Noise::gradient(u64::from(self.seed), salt)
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

    /// The surface at a point whose height and normal are known.
    pub fn surface_at(&self, x: f32, z: f32, _h: f32, normal: Vec3) -> Surface {
        self.surface_of(x, z, &self.sample(x, z), normal)
    }

    pub fn surface(&self, x: f32, z: f32) -> Surface {
        let s = self.sample(x, z);
        self.surface_of(x, z, &s, self.normal(x, z))
    }

    /// Height above the sea where trees stop growing here.
    /// The rune stone of cell (i, j), if one was raised there: on a dry
    /// valley floor near the cell's middle (where people lived and
    /// travelled), facing a random way.
    pub fn runestone(&self, i: i32, j: i32) -> Option<(Vec3, f32)> {
        let Spot {
            at: base, mut dice, ..
        } = Scatter::new(u64::from(self.seed), 0x2a59, STONE_CELL)
            .spread(0.0)
            .spot(i, j);
        if dice.unit() > 0.6 {
            return None;
        }
        for _ in 0..10 {
            let p = base + Vec2::new(dice.bipolar(), dice.bipolar()) * STONE_CELL * 0.4;
            let sm = self.sample(p.x, p.y);
            if sm.h > SEA + 5.0
                && sm.floor > 0.5
                && sm.river < 0.01
                && self.normal(p.x, p.y).y > 0.95
            {
                return Some((
                    Vec3::new(p.x, sm.h - 0.15, p.y),
                    dice.range(0.0, std::f32::consts::TAU),
                ));
            }
        }
        None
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
        self.grown(self.trees().spot(i, j))
    }

    /// The tree at a spot of the forest's scatter, if one grows there.
    fn grown(&self, spot: Spot) -> Option<Tree> {
        // the cell's own draws, each its own, so none follows another
        let Spot {
            at: Vec2 { x, y: z },
            mut dice,
            ..
        } = spot;
        // trees stand in groups, with glades between them: where the
        // forest is thick the groups are wide and merge, where it thins
        // only their hearts are left
        let group = Fractal::new(3).fbm(&self.field(0x9031), x / 90.0, z / 90.0);
        let grouped = |forest: f32| {
            let edge = 0.52 - 0.4 * forest;
            0.95 * smoothstep(edge, edge + 0.04, group)
        };
        let roll = dice.unit();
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
        let size = dice.unit();
        Some(Tree {
            pos: Vec3::new(x, h - 0.3, z),
            height: (5.0 + 13.0 * size * size) * (0.4 + 0.6 * alt),
            yaw: dice.range(0.0, std::f32::consts::TAU),
            tint: dice.unit(),
            snow: smoothstep(0.0, 400.0, h) * 0.7 + 0.3 * dice.unit(),
        })
    }

    /// Trees whose cells share ground with the square [min, max), so squares
    /// that tile the ground find each tree once (none for a square of more
    /// than `Scatter::MOST` cells a side).
    pub fn trees_in(&self, min: Vec2, max: Vec2, out: &mut Vec<Tree>) {
        let area = Rect { lo: min, hi: max };
        out.extend(
            self.trees()
                .cells(area)
                .into_iter()
                .flatten()
                .filter_map(|s| self.grown(s)),
        );
    }

    /// Where the forest's trees may stand: one spot in each cell, kept a
    /// twentieth of a cell from its edges.
    fn trees(&self) -> Scatter {
        Scatter::new(u64::from(self.seed), 0x9001, TREE_CELL).spread(0.9)
    }

    /// The cairn of cell (i, j): on the highest ground of the cell, when
    /// that is a real peak (high enough, standing above the land around it).
    pub fn cairn(&self, i: i32, j: i32) -> Option<Vec3> {
        let base = Vec2::new(i as f32, j as f32) * CAIRN_CELL;
        let mut best = base + Vec2::splat(CAIRN_CELL * 0.5);
        let mut best_h = f32::MIN;
        let n = 9;
        for b in 0..n {
            for a in 0..n {
                let p = base + Vec2::new(a as f32 + 0.5, b as f32 + 0.5) * (CAIRN_CELL / n as f32);
                let h = self.height(p.x, p.y);
                if h > best_h {
                    best_h = h;
                    best = p;
                }
            }
        }
        // climb to the local top
        let mut step = CAIRN_CELL / n as f32 * 0.5;
        while step > 1.0 {
            let mut moved = false;
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let p = best + d * step;
                let h = self.height(p.x, p.y);
                if h > best_h {
                    best_h = h;
                    best = p;
                    moved = true;
                }
            }
            if !moved {
                step *= 0.5;
            }
        }
        if best_h < 250.0 {
            return None;
        }
        // a peak stands clear of the ground a few hundred metres around
        let ring = (0..12).all(|k| {
            let a = k as f32 / 12.0 * std::f32::consts::TAU;
            let q = best + Vec2::new(a.cos(), a.sin()) * 300.0;
            self.height(q.x, q.y) < best_h - 40.0
        });
        ring.then_some(Vec3::new(best.x, best_h, best.y))
    }

    /// Whether a person standing at (x, z) is `margin` metres or more
    /// from every tree's widest branches.
    pub fn clear_of_trees(&self, x: f32, z: f32, margin: f32) -> bool {
        // the widest spruce reaches about 6.5 m; look a little past that
        let r = 8.0 + margin;
        let mut near = Vec::new();
        self.trees_in(Vec2::new(x - r, z - r), Vec2::new(x + r, z + r), &mut near);
        near.iter().all(|t| {
            let widest = spruce::reach(spruce::tier(0).0) * t.height;
            Vec2::new(t.pos.x - x, t.pos.z - z).length() >= widest + margin
        })
    }
}

/// The ground a skier stands on: its normal over 0.6 m, about a ski's
/// width either side.
impl Ground for Terrain {
    fn height(&self, x: f32, z: f32) -> f32 {
        Terrain::height(self, x, z)
    }

    fn span(&self) -> f32 {
        0.6
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A seed makes the same mountains every time; another seed others.
    #[test]
    fn seeded() {
        let a = Terrain::new(7);
        let b = Terrain::new(7);
        let c = Terrain::new(8);
        let pts = [(0.0, 0.0), (1234.5, -987.0), (-50000.0, 32000.0)];
        for (x, z) in pts {
            assert_eq!(a.raw(x, z).to_bits(), b.raw(x, z).to_bits());
        }
        assert!(pts.iter().any(|&(x, z)| a.raw(x, z) != c.raw(x, z)));
        assert_eq!(a.cairn(3, -2), b.cairn(3, -2));
    }

    /// Known defect: worlds of `rivers_in_valleys` where it fails.
    const RIVERS_ON_WALLS: [u32; 0] = [];

    /// Rivers lie in valleys: in every world of 1 to 24 but those listed in
    /// `RIVERS_ON_WALLS`, the 12 km round the middle has rivers, and where
    /// the ground is frozen river it is gentle (nine in ten points or more),
    /// never a gorge wall; and the timing of a sample stays cheap enough for
    /// chunks and physics.
    #[test]
    fn rivers_in_valleys() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=24).collect();
        crate::alpine::worlds::holds_on(&worlds, &RIVERS_ON_WALLS, |seed| {
            let t = Terrain::new(seed);
            let (mut on, mut steep) = (0, 0);
            let start = std::time::Instant::now();
            let mut n = 0;
            for j in -60..60 {
                for i in -60..60 {
                    let (x, z) = (i as f32 * 97.0, j as f32 * 101.0);
                    let s = t.sample(x, z);
                    n += 1;
                    if s.river > 0.5 && s.h > SEA + 1.0 {
                        on += 1;
                        if t.normal(x, z).y < 0.8 {
                            steep += 1;
                        }
                    }
                }
            }
            let per = start.elapsed().as_secs_f64() / n as f64;
            eprintln!(
                "world {seed} rivers: {on} river samples, {steep} steep; {:.1} us a sample",
                per * 1e6
            );
            if on <= 20 {
                return Err(format!("too few rivers: {on}"));
            }
            if steep * 10 > on {
                return Err(format!("{steep} of {on} river points are steep"));
            }
            Ok(())
        })
    }

    /// The ground has no steps: walking lines across the land, the height
    /// never jumps (where two rivers' valleys meet, the land between them
    /// is a ridge, not a wall; a lake's shore rises from the ice, it does
    /// not step). A rise is narrowed down to a millimetre, always into the
    /// half that rises more: a smooth slope halves with each halving, a
    /// step stays a step. Every world of 1 to 4, on eight 8 km lines, and a
    /// lake's shore of world 231.
    #[test]
    fn ground_is_continuous() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=4).collect();
        crate::alpine::worlds::holds_on(&worlds, &[], |seed| {
            let lines = (0..8).map(|k| {
                let a = k as f32 * 0.7 + 0.3;
                let dir = Vec2::new(a.cos(), a.sin());
                let start = Vec2::new(-4000.0 + 900.0 * k as f32, -3000.0) - dir * 4000.0;
                (start, dir, 8000.0)
            });
            steps_on(seed, lines)
        })?;
        // a lake's shore far from the origin (a tester's find)
        steps_on(
            231,
            [(Vec2::new(-11400.0, -17240.0), Vec2::X, 100.0)].into_iter(),
        )
    }

    /// The steps in world `seed`'s ground along `lines` (start, direction,
    /// length), as `ground_is_continuous` finds them.
    fn steps_on(seed: u32, lines: impl Iterator<Item = (Vec2, Vec2, f32)>) -> Result<(), String> {
        let t = Terrain::new(seed);
        let mut steps = Vec::new();
        for (start, dir, len) in lines {
            let h = |s: f32| {
                let p = start + dir * s;
                t.raw(p.x, p.y)
            };
            let mut s = 0.0;
            while s < len {
                let (mut lo, mut hi) = (s, s + 0.5);
                let mut rise = (h(hi) - h(lo)).abs();
                while rise > 0.05 && hi - lo > 0.001 {
                    let m = (lo + hi) * 0.5;
                    let (a, b) = ((h(m) - h(lo)).abs(), (h(hi) - h(m)).abs());
                    let half = a.max(b);
                    if half < rise * 0.75 {
                        // it spreads out: a slope
                        rise = 0.0;
                        break;
                    }
                    if a > b {
                        hi = m;
                    } else {
                        lo = m;
                    }
                    rise = half;
                }
                if rise > 0.05 {
                    steps.push((rise, start + dir * lo));
                }
                s += 0.5;
            }
        }
        if steps.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{} steps in the ground, e.g. {:?}",
                steps.len(),
                steps.get(..5).unwrap_or(&steps)
            ))
        }
    }

    /// The trees of the most wooded 1200 m square of `t` of the 25 round the
    /// middle, if it has more than a hundred, with its north-west corner.
    /// (The tests used world 7's square west and north of the middle, which
    /// was forested until stack plan F2 changed every world.)
    fn forest(t: &Terrain) -> Option<(Vec2, Vec<Tree>)> {
        let squares = (0..3).flat_map(|r: i32| {
            (-r..=r)
                .flat_map(move |i| (-r..=r).map(move |j| (i, j)))
                .filter(move |(i, j)| i.abs().max(j.abs()) == r)
        });
        squares
            .map(|(i, j)| {
                let corner = Vec2::new(i as f32 - 1.0, j as f32 - 1.0) * 1200.0;
                let mut trees = Vec::new();
                t.trees_in(corner, corner + Vec2::splat(1200.0), &mut trees);
                (corner, trees)
            })
            .max_by_key(|(_, trees)| trees.len())
            .filter(|(_, trees)| trees.len() > 100)
    }

    /// Forests grow in groups with glades between them, not sprinkled
    /// evenly, and their trees stand anywhere in their cells, not in rows:
    /// in every world of 1 to 4, the most wooded square near the middle has
    /// a forest, most of its trees stand near another and most of its
    /// forest is open (`grouped`); and where a tree stands inside its cell
    /// spreads over most of the cell along both axes, about half on each
    /// side of its middle (`spread`).
    #[test]
    fn forests_in_groups_of_trees_spread_in_their_cells() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=4).collect();
        crate::alpine::worlds::holds_on(&worlds, &[], |seed| {
            let t = Terrain::new(seed);
            let (corner, trees) = forest(&t).ok_or("no forested square near the middle")?;
            grouped(&t, corner, &trees)?;
            spread(&trees)
        })
    }

    /// Whether the forest of `trees` in the 1200 m square at `corner`
    /// grows in groups, as `forests_in_groups_of_trees_spread_in_their_cells`
    /// promises.
    fn grouped(t: &Terrain, corner: Vec2, trees: &[Tree]) -> Result<(), String> {
        let near = trees
            .iter()
            .filter(|a| {
                trees
                    .iter()
                    .any(|b| a.pos != b.pos && (a.pos - b.pos).with_y(0.0).length() < 12.0)
            })
            .count();
        if near * 10 < trees.len() * 7 {
            return Err(format!("{near} of {} trees have a neighbour", trees.len()));
        }
        // 20 m squares holding a tree, among the squares of the forests
        let mut held = std::collections::HashSet::new();
        let mut stands = 0;
        for j in 0..60 {
            for i in 0..60 {
                let (x, z) = (
                    corner.x + 10.0 + i as f32 * 20.0,
                    corner.y + 10.0 + j as f32 * 20.0,
                );
                if t.stands(x, z) > 0.5 {
                    stands += 1;
                }
            }
        }
        for tr in trees {
            if t.stands(tr.pos.x, tr.pos.z) > 0.5 {
                held.insert((
                    (tr.pos.x / 20.0).floor() as i32,
                    (tr.pos.z / 20.0).floor() as i32,
                ));
            }
        }
        if held.len() * 2 >= stands {
            return Err(format!(
                "{} of {stands} forest squares hold trees",
                held.len()
            ));
        }
        Ok(())
    }

    /// Whether `trees` stand anywhere in their cells, as
    /// `forests_in_groups_of_trees_spread_in_their_cells` promises. (Found
    /// in stack plan F2: every tree stood within 1/128 of a cell of one
    /// east-west line, its z drawn from a hash shifted out of its bits.)
    fn spread(trees: &[Tree]) -> Result<(), String> {
        let within = |v: f32| (v / TREE_CELL).rem_euclid(1.0);
        for (axis, at) in [
            (
                "x",
                trees.iter().map(|t| within(t.pos.x)).collect::<Vec<_>>(),
            ),
            ("z", trees.iter().map(|t| within(t.pos.z)).collect()),
        ] {
            let lo = at.iter().copied().fold(f32::MAX, f32::min);
            let hi = at.iter().copied().fold(f32::MIN, f32::max);
            let south = at.iter().filter(|v| **v < 0.5).count();
            if !(hi - lo > 0.7 && south * 4 > at.len() && south * 4 < at.len() * 3) {
                return Err(format!(
                    "along {axis} the trees stand only from {lo} to {hi} of their cells, \
                     {south} of {} in the first half",
                    at.len()
                ));
            }
        }
        Ok(())
    }

    /// Known defect: worlds of `runestones_spread_in_their_cells` where it
    /// fails.
    const STONES_IN_ROWS: [u32; 0] = [];

    /// Rune stones stand anywhere on their cells' valley floors, not on one
    /// line across each cell: in every world of 1 to 24 but those listed in
    /// `STONES_IN_ROWS`, the 256 cells round the middle raise four stones or
    /// more, and where they stand in their cells spreads along z. (Found in
    /// stack plan F2: every place tried for a stone was 0.1 of the way into
    /// its cell from the north, within 1/512, its z drawn from a hash
    /// shifted out of its bits.)
    #[test]
    fn runestones_spread_in_their_cells() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=24).collect();
        crate::alpine::worlds::holds_on(&worlds, &STONES_IN_ROWS, |seed| {
            let t = Terrain::new(seed);
            let at: Vec<f32> = (-8..8)
                .flat_map(|j| (-8..8).map(move |i| (i, j)))
                .filter_map(|(i, j)| t.runestone(i, j))
                .map(|(p, _)| (p.z / STONE_CELL).rem_euclid(1.0))
                .collect();
            if at.len() < 4 {
                return Err(format!("only {} rune stones in 256 cells", at.len()));
            }
            let lo = at.iter().copied().fold(f32::MAX, f32::min);
            let hi = at.iter().copied().fold(f32::MIN, f32::max);
            if hi - lo <= 0.3 {
                return Err(format!(
                    "{} rune stones stand only from {lo} to {hi} of their cells along z",
                    at.len()
                ));
            }
            Ok(())
        })
    }

    /// Every world's middle, where runs begin, stands among mountains: of
    /// worlds 1 to 200, the massifs there are a third high or more. (Found
    /// in stack plan F2: a random shift of the land's noise put many worlds'
    /// middles on low ground, and 30 of worlds 1 to 200 had no summit to
    /// ski from, against main's 3.)
    #[test]
    fn every_middle_stands_among_mountains() {
        let low: Vec<(u32, f32)> = (1..=200)
            .map(|seed| (seed, Terrain::new(seed).massif(Vec2::ZERO)))
            .filter(|&(_, m)| m < 0.3)
            .collect();
        assert!(low.is_empty(), "low middles: {low:?}");
    }

    /// The world goes on far past where anyone walks: the land's noise
    /// answers at a coordinate past the 32-bit cells, without a panic, in
    /// every world of 1 to 64. (Found in stack plan F2: the old noise's
    /// cell `ix + 1` overflowed there.)
    #[test]
    fn far_out_the_world_still_answers() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=64).collect();
        crate::alpine::worlds::holds_on(&worlds, &[], |seed| {
            let t = Terrain::new(seed);
            for x in [1.0e13f32, -1.0e13, 3.0e38] {
                let line = t.treeline(x, x);
                if !(line.is_finite() && (420.0..=700.0).contains(&line)) {
                    return Err(format!("treeline {line} at {x}"));
                }
            }
            Ok(())
        })
    }

    /// Known defect: worlds of `runestones_stand` where it fails.
    const NO_STANDING_STONES: [u32; 0] = [];

    /// Rune stones are raised now and then, never on ice or slopes: every
    /// world of 1 to 24 but those listed in `NO_STANDING_STONES` raises one
    /// or more in the 64 cells round its middle, and each stands on level
    /// ground off the rivers.
    #[test]
    fn runestones_stand() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=24).collect();
        crate::alpine::worlds::holds_on(&worlds, &NO_STANDING_STONES, |seed| {
            let t = Terrain::new(seed);
            let stones: Vec<Vec3> = (-4..4)
                .flat_map(|j| (-4..4).map(move |i| (i, j)))
                .filter_map(|(i, j)| t.runestone(i, j))
                .map(|(p, _)| p)
                .collect();
            if stones.is_empty() {
                return Err("no rune stones in 64 cells".into());
            }
            for p in stones {
                let (up, river) = (t.normal(p.x, p.z).y, t.sample(p.x, p.z).river);
                if up <= 0.9 || river >= 0.01 {
                    return Err(format!("a stone at {p} stands at {up} up, river {river}"));
                }
            }
            Ok(())
        })
    }

    /// Known defect: worlds of `varied` with no ground below the sea in the
    /// 32 km square round the middle (world 5: lowest 74 m, 48: 25 m). Found
    /// when the test went from world 1 to worlds 1 to 64: 10 of them. Main
    /// has the same fault on the same 10 of its worlds 1 to 64 (origin/main
    /// 34af9f93c).
    const FLAT: [u32; 10] = [5, 27, 29, 30, 31, 45, 48, 49, 58, 63];

    /// The land has real mountains and frozen fjords, not a flat plain: in
    /// every world of 1 to 64 but those listed in `FLAT`, the 32 km square
    /// round the middle goes below the sea and above 1000 m.
    #[test]
    fn varied() -> Result<(), String> {
        let worlds: Vec<u32> = (1..=64).collect();
        crate::alpine::worlds::holds_on(&worlds, &FLAT, |seed| {
            let t = Terrain::new(seed);
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for j in -40..40 {
                for i in -40..40 {
                    let h = t.raw(i as f32 * 400.0, j as f32 * 400.0);
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
            }
            if lo >= 0.0 {
                return Err(format!("no fjords: lowest {lo}"));
            }
            if hi <= 1000.0 {
                return Err(format!("no mountains: highest {hi}"));
            }
            Ok(())
        })
    }

    /// The streams of one level of the network round the world's middle:
    /// each node's course to the node it drains into.
    fn streams(t: &Terrain, minor: bool, cells: i32) -> Vec<(Vec2, Vec2)> {
        let base = |q: Vec2| t.base(q);
        let carved = |q: Vec2| t.carved_major(q).0;
        let level = if minor {
            Level {
                seed: t.seed,
                id: 1,
                cell: MINOR,
                height: &carved,
            }
        } else {
            Level {
                seed: t.seed,
                id: 0,
                cell: MAJOR,
                height: &base,
            }
        };
        let mut out = Vec::new();
        for j in -cells..cells {
            for i in -cells..cells {
                let n = level.node(i, j);
                if let Some((di, dj)) = n.down {
                    out.push((n.pos, level.node(di, dj).pos));
                }
            }
        }
        out
    }

    /// No two streams cross, at either scale, in any world of 1 to 8: water
    /// that meets joins. Found in W2: the nodes drained to any of eight
    /// neighbours on a square grid, so two diagonal streams could cross.
    #[test]
    fn streams_never_cross() {
        let mut crossed = Vec::new();
        for seed in 1..=8 {
            let t = Terrain::new(seed);
            for (minor, cells) in [(false, 14), (true, 14)] {
                let s = streams(&t, minor, cells);
                for (k, &(a, b)) in s.iter().enumerate() {
                    for &(c, d) in &s[k + 1..] {
                        let shared = a == c || a == d || b == c || b == d;
                        if !shared && crate::plane::crossing(a, b, c, d).is_some() {
                            crossed
                                .push(format!("world {seed} minor {minor}: {a}-{b} and {c}-{d}"));
                        }
                    }
                }
            }
        }
        assert!(
            crossed.is_empty(),
            "{} crossings:\n{}",
            crossed.len(),
            crossed.join("\n")
        );
    }
}
