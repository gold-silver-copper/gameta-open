//! The mountains: `fjell`'s alpine heightfield reshaped for each shot
//! (scaled relief, flattened plains, a town's levelled pad, scaled forests).

use glam::{Vec2, Vec3};
use seed::num::smoothstep;
use seed::{Fractal, Noise, cell, unit};

pub use fjell::world::{Growth, SEA, Sample, Surface, TREE_CELL, Tree};

#[derive(Clone, Copy, Debug)]
pub struct Terrain {
    base: fjell::world::Terrain,
    /// How a shot reshapes the world (flattened plains, a town's pad).
    pub shape: Shape,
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

impl Terrain {
    pub fn new(seed: u32) -> Terrain {
        Terrain {
            base: fjell::world::Terrain::new(seed),
            shape: Shape::NONE,
        }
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

    fn field(&self, salt: u64) -> Noise {
        Noise::gradient(u64::from(self.base.seed), salt)
    }

    fn draw(&self, salt: u64, i: i32, j: i32) -> f32 {
        unit(cell(u64::from(self.base.seed), salt, i, j))
    }

    /// The ground and its water at (x, z).
    pub fn sample(&self, x: f32, z: f32) -> Sample {
        let mut s = self.base.sample(x, z);
        let (h, flat) = self.reshape(Vec2::new(x, z), s.h);
        s.h = h;
        s.river *= 1.0 - flat;
        s.floor = s.floor.max(flat);
        s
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
        fjell::Ground::normal(self, x, z)
    }

    /// The surface where the ground has this sample and normal.
    pub fn surface_of(&self, x: f32, z: f32, s: &Sample, normal: Vec3) -> Surface {
        self.base.surface_of(x, z, s, normal)
    }

    pub fn treeline(&self, x: f32, z: f32) -> f32 {
        self.base.treeline(x, z)
    }

    /// Stands of forest with open fell between them: 0..1.
    fn stands(&self, x: f32, z: f32) -> f32 {
        let forests = Fractal::new(2).fbm(&self.field(0x9000), x / 1100.0, z / 1100.0);
        smoothstep(-0.25, 0.25, forests + 0.1)
    }

    /// What can grow at (x, z), where the ground has this sample and normal.
    pub fn growth(&self, x: f32, z: f32, sample: &Sample, n: Vec3) -> Growth {
        self.base.growth(x, z, sample, n)
    }

    /// The tree in forest cell (i, j), if one grows there: scaled by `shape.trees`
    /// and kept off the town's pad, placed on the reshaped ground.
    pub fn tree(&self, i: i32, j: i32) -> Option<Tree> {
        if self.shape.trees <= 0.0 {
            return None;
        }
        let roll = self.draw(0x9077, i, j) / self.shape.trees;
        if roll > 0.95 {
            return None;
        }
        let jx = self.draw(0x9001, i, j) - 0.5;
        let jz = self.draw(0x9002, i, j) - 0.5;
        let x = (i as f32 + 0.5 + jx * 0.9) * TREE_CELL;
        let z = (j as f32 + 0.5 + jz * 0.9) * TREE_CELL;
        if self.on_pad(x, z) {
            return None;
        }
        let group = Fractal::new(3).fbm(&self.field(0x9031), x / 90.0, z / 90.0);
        let grouped = |forest: f32| {
            let edge = 0.52 - 0.4 * forest;
            0.95 * smoothstep(edge, edge + 0.04, group)
        };
        let lone = 0.005;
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
        if self.shape.trees <= 0.0 {
            return;
        }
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

impl fjell::Ground for Terrain {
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
    use crate::sets::land::chunks;

    #[test]
    fn reshaped_terrain_and_chunks() {
        let base = Terrain::new(2);
        let level = base.raw(0.0, 0.0);
        let shaped = base.shaped(Shape {
            relief: 0.75,
            level,
            flat: [0.0, 0.0, 50.0, 120.0],
            pad: [0.0, 0.0, 40.0, level + 5.0],
            trees: 1.0,
        });
        assert!((shaped.raw(0.0, 0.0) - (level + 5.0)).abs() < 1e-3);
        assert!(shaped.on_pad(0.0, 0.0));
        let mut trees = Vec::new();
        shaped.trees_in(Vec2::splat(-30.0), Vec2::splat(30.0), &mut trees);
        assert!(trees.is_empty(), "town pad must stay clear of trees");
        let built = chunks::build(&shaped, chunks::Key { level: 0, i: 0, j: 0 });
        assert_eq!(built.vertices.len(), chunks::VERTS);
        assert!(built.vertices.iter().all(|v| v.pos[1].is_finite()));
    }
}
