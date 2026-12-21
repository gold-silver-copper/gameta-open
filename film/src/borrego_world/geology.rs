//! The island's history: an ordered list of events that decides what rock lies
//! at any point and how the land was pushed up.
//!
//! Rock is read by walking the list from newest to oldest, undoing each fold
//! and asking each body whether it owns the point. The list is plain rows of
//! four floats, read by `rock_at`, so the rock that resisted erosion in the bake
//! is the rock at the surface.
//!
//! Points are given in the rock frame: world height minus the uplift the rock
//! has ridden since the story began. Where uplift was greatest erosion has cut
//! deepest, so old basement and plutons surface there with no rule saying so.

use crate::borrego_world::layered;
use seed::num::smoothstep;
use seed::{Noise, Rng};

/// Rows of `[f32; 4]` in the event table.
pub const ROWS: usize = 160;
pub type Rows = [[f32; 4]; ROWS];
/// More than a story uses; it bounds the walk.
const MAX_EVENTS: usize = 20;

const HALF: f32 = 32_768.0;
const TAU: f32 = std::f32::consts::TAU;

pub const GRANITE: u32 = 1;
pub const BASALT: u32 = 2;
pub const ANDESITE: u32 = 3;
pub const TUFF: u32 = 4;
pub const SANDSTONE: u32 = 5;
pub const SHALE: u32 = 6;
pub const LIMESTONE: u32 = 7;
pub const CONGLOMERATE: u32 = 8;
pub const SCHIST: u32 = 9;
pub const GNEISS: u32 = 10;
pub const MARBLE: u32 = 11;
pub const MUDSTONE: u32 = 12;
pub const QUARTZITE: u32 = 13;
pub const HORNFELS: u32 = 14;
pub const GABBRO: u32 = 15;
pub const MATERIALS: usize = 16;

/// Measured lab colours in linear RGB, and rock-mass strength in MPa: intact
/// crushing strength scaled by how much joints weaken the rock in the field.
struct Material {
    fresh: [f32; 3],
    iron: f32,
    mass: f32,
}

const TABLE: [Material; MATERIALS] = [
    Material {
        fresh: [0.30, 0.25, 0.20],
        iron: 0.3,
        mass: 60.0,
    },
    Material {
        fresh: [0.266, 0.235, 0.210],
        iron: 0.25,
        mass: 128.0,
    },
    Material {
        fresh: [0.103, 0.097, 0.099],
        iron: 0.5,
        mass: 82.0,
    },
    Material {
        fresh: [0.216, 0.201, 0.155],
        iron: 0.5,
        mass: 84.0,
    },
    Material {
        fresh: [0.415, 0.364, 0.287],
        iron: 0.25,
        mass: 20.0,
    },
    Material {
        fresh: [0.260, 0.187, 0.150],
        iron: 0.25,
        mass: 60.0,
    },
    Material {
        fresh: [0.200, 0.158, 0.138],
        iron: 0.5,
        mass: 19.0,
    },
    Material {
        fresh: [0.347, 0.290, 0.249],
        iron: 0.1,
        mass: 72.0,
    },
    Material {
        fresh: [0.302, 0.243, 0.203],
        iron: 0.25,
        mass: 42.0,
    },
    Material {
        fresh: [0.145, 0.126, 0.106],
        iron: 0.5,
        mass: 32.0,
    },
    Material {
        fresh: [0.321, 0.305, 0.271],
        iron: 0.25,
        mass: 91.0,
    },
    Material {
        fresh: [0.418, 0.356, 0.294],
        iron: 0.1,
        mass: 78.0,
    },
    Material {
        fresh: [0.300, 0.262, 0.205],
        iron: 0.35,
        mass: 11.0,
    },
    Material {
        fresh: [0.282, 0.258, 0.234],
        iron: 0.1,
        mass: 116.0,
    },
    Material {
        fresh: [0.103, 0.111, 0.111],
        iron: 0.5,
        mass: 104.0,
    },
    Material {
        fresh: [0.098, 0.096, 0.087],
        iron: 0.5,
        mass: 120.0,
    },
];

fn material(id: u32) -> &'static Material {
    TABLE.get(id as usize).unwrap_or(&TABLE[0])
}

/// The rock's colour after weathering stains it with iron, linear RGB.
pub fn weathered(id: u32) -> [f32; 3] {
    let m = material(id);
    let stain = [0.316, 0.174, 0.064];
    std::array::from_fn(|i| {
        let fresh = m.fresh.get(i).copied().unwrap_or(0.0);
        fresh + (stain.get(i).copied().unwrap_or(0.0) - fresh) * m.iron
    })
}

/// How fast rivers cut this rock, relative to sandstone.
pub fn erodibility(id: u32) -> f32 {
    let ratio = 60.0 / material(id).mass;
    (ratio * ratio).clamp(0.35, 3.0)
}

/// The steepest slope (rise over run) this rock holds.
pub fn critical_slope(id: u32) -> f32 {
    (0.45 + 0.016 * material(id).mass).clamp(0.6, 2.2)
}

/// How much soil creep rounds this rock: little on bare hard rock.
pub fn creep(id: u32) -> f32 {
    (14.0 / material(id).mass).clamp(0.08, 0.7)
}

/// What a point is made of, and where it sits in its layers.
#[derive(Clone, Copy, Debug)]
pub struct Rock {
    pub material: u32,
    /// Height through the rock's own layering, in metres.
    pub coord: f32,
    /// Thickness of the fine beds at this point, in metres.
    pub bed: f32,
}

const BASEMENT: f32 = 0.0;
const SEQUENCE: f32 = 1.0;
const PLUTON: f32 = 2.0;
const FOLD: f32 = 3.0;
const TILT: f32 = 4.0;
const DYKE: f32 = 5.0;
const VOLCANO: f32 = 6.0;

fn row(rows: &Rows, i: usize) -> [f32; 4] {
    rows.get(i).copied().unwrap_or([0.0; 4])
}

/// A smooth wave of period 1, used in place of `sin` so every machine agrees on
/// exactly where a fold lies.
fn wave(t: f32) -> f32 {
    let s = (t - t.floor()) * 2.0 - 1.0;
    4.0 * s * (1.0 - s.abs())
}

/// The unit at height `t` in a column: the top unit runs on upward, so a point
/// always resolves to rock.
fn column(rows: &Rows, first: usize, count: usize, t: f32, heat: f32) -> Rock {
    let mut unit = row(rows, first + count.saturating_sub(1));
    for i in 0..count {
        let candidate = row(rows, first + i);
        if t < candidate[0] {
            unit = candidate;
            break;
        }
    }
    Rock {
        material: baked(unit[2] as u32, heat),
        coord: t,
        bed: unit[1],
    }
}

/// Heat from a nearby pluton turns host rock into its metamorphic form.
fn baked(id: u32, heat: f32) -> u32 {
    if heat <= 0.0 {
        return id;
    }
    match id {
        LIMESTONE => MARBLE,
        SHALE | MUDSTONE => HORNFELS,
        SANDSTONE => QUARTZITE,
        other => other,
    }
}

/// What rock is at a point. `y` is in the rock frame (see the module docs), and
/// `lava_floor` is the height in that frame of the land lava first covered here:
/// lava lands on a surface erosion shaped, which no formula can know.
pub fn rock_at(rows: &Rows, x: f32, y: f32, z: f32, lava_floor: f32) -> Rock {
    let mut y = y;
    let mut heat = 0.0f32;
    let count = row(rows, 0)[0] as usize;
    for e in 0..count {
        let [a, b, c] = [
            row(rows, 1 + e * 3),
            row(rows, 2 + e * 3),
            row(rows, 3 + e * 3),
        ];
        let kind = c[3];
        if kind == DYKE {
            // A dyke wanders with the joints it filled, and pinches out into
            // separate lengths instead of running on as one ruled line.
            let salt = b[2] as u64;
            let wander = Noise::value(0, salt).at(x / b[1], z / b[1])
                + 0.3 * Noise::value(0, salt + 1).at(x / 640.0, z / 640.0);
            let d = a[0] * x + a[1] * z - a[2] + b[0] * wander;
            let pinch = Noise::value(0, salt + 2).at(x / 1_900.0, z / 1_900.0);
            let width = a[3] * smoothstep(-0.2, 0.3, pinch);
            let (dx, dz) = (x - c[0], z - c[1]);
            if d.abs() < width && dx * dx + dz * dz < c[2] * c[2] {
                return Rock {
                    material: b[3] as u32,
                    coord: d,
                    bed: 2.0,
                };
            }
        } else if kind == VOLCANO {
            let (dx, dz) = (x - a[0], z - a[1]);
            let r = (dx * dx + dz * dz).sqrt();
            if r < b[3] {
                return Rock {
                    material: BASALT,
                    coord: r,
                    bed: 9.0,
                };
            }
            if y > lava_floor {
                return column(
                    rows,
                    b[0] as usize,
                    b[1] as usize,
                    y - lava_floor + 0.28 * r,
                    0.0,
                );
            }
        } else if kind == SEQUENCE {
            let n = Noise::value(0, b[2] as u64).at(x / a[2], z / a[2]);
            if y >= a[0] + a[1] * n {
                return column(rows, b[0] as usize, b[1] as usize, y - a[3], heat);
            }
        } else if kind == PLUTON {
            let (qx, qy, qz) = ((x - a[0]) / b[0], (y - a[1]) / b[1], (z - a[2]) / b[2]);
            let n = Noise::value(0, c[0] as u64).at(x / 2300.0, z / 2300.0);
            let inside = ((qx * qx + qy * qy + qz * qz).sqrt() - 1.0) * b[1] + b[3] * n;
            if inside < 0.0 {
                return Rock {
                    material: c[1] as u32,
                    coord: inside,
                    bed: 40.0,
                };
            }
            heat = heat.max(1.0 - inside / a[3]);
        } else if kind == FOLD {
            let n = b[0] * Noise::value(0, b[2] as u64).at(x / b[1], z / b[1]);
            y -= a[2] * wave(a[0] * x + a[1] * z + a[3] + n);
        } else if kind == TILT {
            y -= a[0] * x + a[1] * z;
        } else {
            let (s, t) = (b[0] * x + b[1] * z, b[1] * x - b[0] * z);
            let f = Noise::value(0, a[3] as u64).at((s + y * 0.5) / a[0], t / a[1]);
            let id = if f > a[2] { SCHIST } else { GNEISS };
            return Rock {
                material: id,
                coord: s + y * 0.5,
                bed: 5.0,
            };
        }
    }
    Rock {
        material: GNEISS,
        coord: y,
        bed: 5.0,
    }
}

/// A tilted fault block. The fault faces the basin; behind it the block rises
/// steeply, then slopes gently back down, so one side of the range is a wall
/// and the other a long dip slope.
#[derive(Clone, Copy, Debug)]
struct Block {
    /// Across-axis position of the fault, metres.
    fault: f32,
    /// +1 or -1: which way the block lies from its fault.
    side: f32,
    /// Along-axis centre and half length, metres.
    centre: f32,
    half: f32,
    /// Depth of the block behind its fault, metres.
    depth: f32,
    /// Peak uplift, mm per year.
    rate: f32,
}

/// A young fold pushed up along the fault zone in the basin, late in the
/// story, lifting the basin's own fill back up to be cut.
#[derive(Clone, Copy, Debug)]
struct Fold {
    /// Along-axis and across-axis centre, and half length and half width, m.
    u: f32,
    v: f32,
    half: f32,
    width: f32,
    /// Peak uplift, mm per year.
    rate: f32,
}

/// When the young folds began to rise, thousands of years before now.
pub const FOLDING_STARTS: f32 = 1_000.0;

/// A volcano built on the land late in the story.
#[derive(Clone, Copy, Debug)]
pub struct Volcano {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    /// Lava added at the vent, mm per year while it erupts.
    pub rate: f32,
    /// When eruptions start and end, in thousands of years before now.
    pub start: f32,
    pub end: f32,
}

/// The whole history of one island.
#[derive(Clone)]
pub struct Story {
    pub seed: u32,
    rows: Rows,
    /// Unit vectors of the rift: along the island, and across it.
    along: [f32; 2],
    across: [f32; 2],
    blocks: Vec<Block>,
    /// Young folds in the basin, en echelon along its fault zone.
    folds: Vec<Fold>,
    /// Island half length and half width, metres.
    reach: [f32; 2],
    pub volcano: Option<Volcano>,
}

struct Table {
    rows: Rows,
    events: usize,
    units: usize,
}

impl Table {
    /// Units sit after every event.
    const FIRST_UNIT: usize = 1 + 3 * MAX_EVENTS;

    fn new() -> Self {
        Self {
            rows: [[0.0; 4]; ROWS],
            events: 0,
            units: Self::FIRST_UNIT,
        }
    }

    /// Adds the next event, newest first.
    fn event(&mut self, kind: f32, a: [f32; 4], b: [f32; 4], c: [f32; 3]) {
        let at = 1 + self.events * 3;
        for (i, values) in [a, b, [c[0], c[1], c[2], kind]].into_iter().enumerate() {
            if let Some(slot) = self.rows.get_mut(at + i) {
                *slot = values;
            }
        }
        self.events += 1;
    }

    /// Writes a column bottom to top; returns its first row and unit count.
    fn column(&mut self, units: &[(u32, f32, f32)]) -> (f32, f32) {
        let first = self.units;
        let mut top = 0.0;
        for &(id, thickness, bed) in units {
            top += thickness;
            if let Some(slot) = self.rows.get_mut(self.units) {
                *slot = [top, bed, id as f32, 0.0];
            }
            self.units += 1;
        }
        (first as f32, units.len() as f32)
    }

    fn finish(mut self) -> Rows {
        let materials = self.units;
        if let Some(head) = self.rows.first_mut() {
            *head = [self.events as f32, materials as f32, 0.0, 0.0];
        }
        self.rows
    }
}

impl Story {
    pub fn new(seed: u32) -> Self {
        // Seeded dice: every number in the story comes from here, in a fixed order.
        let mut dice = Rng::new(u64::from(seed));
        // One compass for the whole island: folds run along `strike`, and the
        // later rift usually cuts across them.
        let strike = dice.range(0.0, TAU * 0.5);
        let rift = if dice.chance(0.7) {
            strike + TAU * 0.25 + dice.range(-0.5, 0.5)
        } else {
            strike + dice.range(-0.35, 0.35)
        };
        let along = [rift.cos(), rift.sin()];
        let across = [-rift.sin(), rift.cos()];
        let fold = [strike.cos(), strike.sin()];

        // A central basin between two tilted blocks. Which side carries the
        // high range, and how wide the basin is, vary per seed.
        let flip = if dice.chance(0.5) { 1.0 } else { -1.0 };
        let basin = dice.range(-3_000.0, 3_000.0);
        let gap = dice.range(2_500.0, 5_500.0);
        let main = Block {
            fault: basin + flip * gap,
            side: flip,
            centre: dice.range(-5_000.0, 5_000.0),
            half: dice.range(19_000.0, 25_000.0),
            depth: dice.range(18_000.0, 23_000.0),
            rate: 1.0,
        };
        let second = Block {
            fault: basin - flip * gap,
            side: -flip,
            centre: dice.range(-9_000.0, 9_000.0),
            half: dice.range(14_000.0, 20_000.0),
            depth: dice.range(12_000.0, 16_000.0),
            rate: dice.range(0.6, 0.9),
        };

        let shale = dice.range(0.2, 0.6);
        let mut table = Table::new();

        // Newest first: the walk stops at the first body that owns a point.
        let volcano = dice.chance(0.85).then(|| {
            let u = dice.range(-15_000.0, 15_000.0);
            let v = main.fault + main.side * dice.range(-1_000.0, 5_000.0);
            Volcano {
                x: along[0] * u + across[0] * v,
                z: along[1] * u + across[1] * v,
                radius: dice.range(8_000.0, 11_000.0),
                rate: dice.range(1.8, 2.6),
                start: 1_400.0,
                end: 1_400.0 - dice.range(700.0, 1_350.0),
            }
        });
        if let Some(v) = volcano {
            for i in 0..4 {
                let angle = dice.range(0.0, TAU);
                let (nx, nz) = (angle.cos(), angle.sin());
                table.event(
                    DYKE,
                    // Wide enough that the bake's 32 m grid cannot step over it.
                    [nx, nz, nx * v.x + nz * v.z, dice.range(24.0, 34.0)],
                    [420.0, 2_600.0, 71.0 + i as f32 * 3.0, BASALT as f32],
                    [v.x, v.z, v.radius * 1.3],
                );
            }
            let pile = lava_pile(&mut dice);
            let (first, count) = table.column(&pile);
            table.event(
                VOLCANO,
                [v.x, v.z, 0.0, 0.0],
                [first, count, 0.0, dice.range(250.0, 500.0)],
                [0.0; 3],
            );
        }

        // Young flat cover laid over the planed-off older rock, thick in the
        // basin: what rivers, fans and lakes spread on land after the sea
        // left. It gives the mesas and benches of the low country, and where
        // it is soft and dry, badlands.
        let cover = land_column(&mut dice, 12, (40.0, 140.0));
        let (first, count) = table.column(&cover);
        let cover_base = dice.range(-650.0, -350.0);
        table.event(
            SEQUENCE,
            [cover_base, 240.0, 5_200.0, cover_base - 240.0],
            [first, count, 301.0, 0.0],
            [0.0; 3],
        );

        // Plutons, under the blocks so uplift unroofs them.
        let plutons = 2 + (dice.unit() * 3.99) as usize;
        for i in 0..plutons {
            let block = if i % 2 == 0 { main } else { second };
            let u = block.centre + dice.range(-0.75, 0.75) * block.half;
            let v = block.fault + block.side * dice.range(1_000.0, block.depth * 0.7);
            let size = dice.range(3_500.0, 9_000.0);
            let rock = if dice.chance(0.7) { GRANITE } else { GABBRO };
            table.event(
                PLUTON,
                [
                    along[0] * u + across[0] * v,
                    dice.range(-7_000.0, -4_500.0),
                    along[1] * u + across[1] * v,
                    dice.range(300.0, 800.0),
                ],
                [
                    size,
                    dice.range(2_500.0, 3_500.0),
                    size * dice.range(0.6, 1.3),
                    700.0,
                ],
                [77.0 + i as f32, rock as f32, 0.0],
            );
        }

        // Folds along the strike, tight then broad, then a regional tilt.
        let (fx, fz) = (-fold[1], fold[0]);
        let tight = dice.range(2_500.0, 6_000.0);
        table.event(
            FOLD,
            [
                fx / tight,
                fz / tight,
                dice.range(500.0, 1_000.0),
                dice.unit(),
            ],
            [0.22, 9_000.0, 79.0, 0.0],
            [0.0; 3],
        );
        let broad = dice.range(11_000.0, 19_000.0);
        table.event(
            FOLD,
            [
                fx / broad,
                fz / broad,
                dice.range(700.0, 1_300.0),
                dice.unit(),
            ],
            [0.15, 20_000.0, 83.0, 0.0],
            [0.0; 3],
        );
        table.event(
            TILT,
            [dice.range(-0.02, 0.02), dice.range(-0.02, 0.02), 0.0, 0.0],
            [0.0; 4],
            [0.0; 3],
        );

        // The folded marine sequence, and the old crust it was laid on.
        let old = sedimentary_column(&mut dice, 26, shale, (100.0, 340.0));
        let (first, count) = table.column(&old);
        let old_base = -5_400.0;
        table.event(
            SEQUENCE,
            [old_base, 0.0, 1_000.0, old_base],
            [first, count, 303.0, 0.0],
            [0.0; 3],
        );
        table.event(
            BASEMENT,
            [900.0, 5_000.0, 0.12, 81.0],
            [fx, fz, 0.0, 0.0],
            [0.0; 3],
        );

        let reach = [
            dice.range(27_000.0, 30_000.0),
            dice.range(20_000.0, 24_000.0),
        ];
        // Late in the story the basin floor is squeezed where its fault zone
        // bends, and short folds rise one beside the next along it, as
        // badlands rise along a desert's faults.
        let count = 3 + (dice.unit() * 2.99) as usize;
        let folds = (0..count)
            .map(|k| {
                let t = (k as f32 + 0.5) / count as f32 * 2.0 - 1.0;
                Fold {
                    u: t * reach[0] * 0.7 + dice.range(-1_500.0, 1_500.0),
                    v: basin + dice.range(-900.0, 900.0),
                    half: dice.range(5_000.0, 8_000.0),
                    width: dice.range(1_400.0, 2_400.0),
                    rate: dice.range(0.8, 1.4),
                }
            })
            .collect();
        Self {
            seed,
            rows: table.finish(),
            along,
            across,
            blocks: vec![main, second],
            folds,
            reach,
            volcano,
        }
    }

    pub fn rows(&self) -> &Rows {
        &self.rows
    }

    fn axes(&self, x: f32, z: f32) -> (f32, f32) {
        (
            self.along[0] * x + self.along[1] * z,
            self.across[0] * x + self.across[1] * z,
        )
    }

    /// Elevation of the land before uplift: a low platform with a shelf
    /// falling away to deep water. The coast grows from this and from rivers.
    pub fn crust(&self, x: f32, z: f32) -> f32 {
        let land = self.inland(x, z);
        if land > 0.0 {
            // Old low hills: on a true plane the first rivers would run dead
            // straight, and everything later is carved along them.
            let hills = layered(u64::from(self.seed), 23, 4, x / 2_600.0, z / 2_600.0);
            6.0 + land * 90.0 + 45.0 * hills * smoothstep(0.0, 0.25, land)
        } else {
            land * 900.0 - 2.0
        }
    }

    /// How far inside the coast a point is: 1 at the middle, 0 at the shore.
    /// The sea closes in before the map ends, so the island never meets its
    /// edge. The closing is round and warped, or it would draw a square coast.
    fn inland(&self, x: f32, z: f32) -> f32 {
        let (u, v) = self.axes(x, z);
        let (nu, nv) = (u / self.reach[0], v / self.reach[1]);
        let warp = layered(
            u64::from(self.seed),
            0,
            6,
            x / HALF * 2.1 + 7.0,
            z / HALF * 2.1,
        ) * 0.42;
        let edge = (x * x + z * z).sqrt() / HALF - 0.25 * warp;
        1.0 + warp - (nu * nu + nv * nv).sqrt() - 1.5 * smoothstep(0.78, 1.0, edge)
    }

    /// Fault lines wander, but stay on the story's compass: how far a point's
    /// across-axis position is moved before it meets the faults.
    fn wobble(&self, x: f32, z: f32) -> f32 {
        layered(u64::from(self.seed), 11, 4, x / 9_000.0, z / 9_000.0) * 3_000.0
    }

    /// Distance in metres to the trace of the nearest range-front fault,
    /// where it has lifted its block: crushed rock along it dams the water
    /// moving down through the ground.
    pub fn fault_distance(&self, x: f32, z: f32) -> f32 {
        let (u, v) = self.axes(x, z);
        let wobble = self.wobble(x, z);
        let swell = layered(u64::from(self.seed), 13, 4, x / 7_000.0, z / 7_000.0);
        self.blocks
            .iter()
            .filter(|b| ((u - b.centre).abs() + 5_000.0 * swell) / b.half < 0.9)
            .map(|b| (v + wobble - b.fault).abs())
            .fold(f32::MAX, f32::min)
    }

    /// Rock uplift in mm per year (metres per thousand years).
    pub fn uplift(&self, x: f32, z: f32) -> f32 {
        let (u, v) = self.axes(x, z);
        let wobble = self.wobble(x, z);
        let swell = layered(u64::from(self.seed), 13, 4, x / 7_000.0, z / 7_000.0);
        let reach = layered(u64::from(self.seed), 17, 3, x / 11_000.0, z / 11_000.0);
        let mut blocks = 0.0;
        for b in &self.blocks {
            let behind = (v + wobble - b.fault) * b.side;
            if behind <= 0.0 {
                continue;
            }
            let wall = smoothstep(0.0, 1_200.0, behind);
            let back = 1.0 - smoothstep(0.55, 1.0, behind / (b.depth * (1.0 + 0.8 * reach)));
            let along = ((u - b.centre).abs() + 5_000.0 * swell) / b.half;
            let span = 1.0 - smoothstep(0.7, 1.1, along);
            blocks += b.rate * wall * back * span * (1.0 + 0.2 * swell);
        }
        // The whole island rises slowly, more towards its middle, which lifts
        // the foothills and keeps the plains above the sea.
        let inland = self.inland(x, z);
        let arch = -0.003 + 0.22 * smoothstep(0.12, 0.8, inland + 0.25 * swell);
        (blocks.max(0.0) + arch) * smoothstep(-0.02, 0.1, inland)
    }

    /// Rock uplift of the young folds, mm per year, once they have begun to
    /// rise (`FOLDING_STARTS`).
    pub fn folding(&self, x: f32, z: f32) -> f32 {
        let (u, v) = self.axes(x, z);
        let wobble = self.wobble(x, z);
        self.folds
            .iter()
            .map(|f| {
                let a = ((u - f.u) / f.half).powi(2) + ((v + wobble - f.v) / f.width).powi(2);
                let bump = (1.0 - a).max(0.0);
                f.rate * bump * bump
            })
            .sum::<f32>()
            * smoothstep(0.05, 0.2, self.inland(x, z))
    }

    /// Lava built at a point, mm per year, while the volcano is erupting.
    pub fn cone(&self, x: f32, z: f32) -> f32 {
        let Some(v) = self.volcano else {
            return 0.0;
        };
        let (dx, dz) = (x - v.x, z - v.z);
        let r = (dx * dx + dz * dz).sqrt() / v.radius;
        let flank = (1.0 - r).max(0.0);
        v.rate * flank * flank * (1.0 + 0.1 * Noise::value(0, 309).at(x / 1_700.0, z / 1_700.0))
    }
}

fn lava_pile(dice: &mut Rng) -> Vec<(u32, f32, f32)> {
    (0..14)
        .map(|i| {
            let id = match i % 3 {
                0 => BASALT,
                1 if dice.chance(0.6) => TUFF,
                _ => ANDESITE,
            };
            (id, dice.range(70.0, 220.0), dice.range(3.0, 9.0))
        })
        .collect()
}

/// A stack laid on land of `count` units with thicknesses in `range`, bottom
/// first: lake mud, river sand and the gravel of fans, with the odd bed of
/// lake lime. Its beds are thin, as floods lay them.
fn land_column(dice: &mut Rng, count: usize, range: (f32, f32)) -> Vec<(u32, f32, f32)> {
    (0..count)
        .map(|_| {
            let roll = dice.unit();
            let id = if roll < 0.45 {
                MUDSTONE
            } else if roll < 0.8 {
                SANDSTONE
            } else if roll < 0.95 {
                CONGLOMERATE
            } else {
                LIMESTONE
            };
            (id, dice.range(range.0, range.1), dice.range(1.0, 4.0))
        })
        .collect()
}

/// A marine stack of `count` units with thicknesses in `range`, bottom first.
fn sedimentary_column(
    dice: &mut Rng,
    count: usize,
    shale: f32,
    range: (f32, f32),
) -> Vec<(u32, f32, f32)> {
    (0..count)
        .map(|_| {
            let roll = dice.unit();
            let id = if roll < shale {
                SHALE
            } else if roll < shale + (1.0 - shale) * 0.5 {
                LIMESTONE
            } else if roll < shale + (1.0 - shale) * 0.9 {
                SANDSTONE
            } else {
                CONGLOMERATE
            };
            (id, dice.range(range.0, range.1), dice.range(1.5, 7.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_point_is_a_known_rock() {
        for seed in [1, 7, 1234] {
            let story = Story::new(seed);
            for i in 0..20_000 {
                let h = seed::cell(u64::from(seed), 3, i, 0);
                let x = (h & 0xffff) as f32 - HALF;
                let z = ((h >> 16) & 0xffff) as f32 - HALF;
                let y = (seed::cell(u64::from(seed), 4, i, 0) >> 52) as f32 * 3.0 - 9_000.0;
                let rock = rock_at(story.rows(), x, y, z, y - 50.0);
                assert!((1..MATERIALS as u32).contains(&rock.material));
                assert!(rock.bed > 0.0 && rock.coord.is_finite());
            }
        }
    }

    #[test]
    fn the_sea_rings_every_island() {
        for seed in 0..400 {
            let story = Story::new(seed);
            for k in 0..256 {
                let t = (k as f32 + 0.5) / 256.0 * 2.0 * HALF - HALF;
                for (x, z) in [(t, -HALF), (t, HALF), (-HALF, t), (HALF, t)] {
                    assert!(story.crust(x, z) < 0.0, "seed {seed} has land at {x}, {z}");
                }
            }
        }
    }
}
