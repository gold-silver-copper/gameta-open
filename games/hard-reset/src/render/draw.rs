//! Instanced primitives for the room, equipment and details. The deforming
//! character surfaces use the same looks and visibility in tailor.rs.

use crate::api::{Block, Mat};
use glam::{Mat4, Quat, Vec3};

/// One instance as the shaders read it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Inst {
    pub model: [[f32; 4]; 4],
    /// Linear albedo, and how strongly it glows.
    pub color: [f32; 4],
    /// Material (or effect kind), bevel radius (m), wear 0..1, flag
    /// (0 world-space texture, 1 object-space, 2 ghost).
    pub params: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    Cube,
    Ball,
    Rod,
    Limb,
    Ring,
    Cone,
    Card,
}

impl Shape {
    pub const ALL: [Shape; 7] = [
        Shape::Cube,
        Shape::Ball,
        Shape::Rod,
        Shape::Limb,
        Shape::Ring,
        Shape::Cone,
        Shape::Card,
    ];
}

/// Which passes an item is in: the view only, the view and the sun's
/// shadow maps, or the shadow maps only (the player's own head).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Vis {
    Main,
    Both,
    Shade,
}

#[derive(Clone, Copy)]
pub struct Item {
    pub shape: Shape,
    pub vis: Vis,
    pub inst: Inst,
}

/// A packed sRGB colour as linear light.
pub fn lin(c: u32) -> Vec3 {
    let ch = |shift: u32| {
        let v = ((c >> shift) & 0xff) as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(ch(16), ch(8), ch(0))
}

/// How a surface looks.
#[derive(Clone, Copy)]
pub struct Look {
    pub color: Vec3,
    pub mat: u8,
    pub glow: f32,
    pub wear: f32,
}

impl Look {
    pub fn new(mat: Mat, color: u32) -> Look {
        Look {
            color: lin(color),
            mat: mat as u8,
            glow: 0.0,
            wear: 0.0,
        }
    }

    pub fn glow(self, glow: f32) -> Look {
        Look { glow, ..self }
    }

    pub fn wear(self, wear: f32) -> Look {
        Look { wear, ..self }
    }

    /// The same look, its colour pulled toward `to` by `t`.
    pub fn toward(self, to: Vec3, t: f32) -> Look {
        Look {
            color: self.color.lerp(to, t.clamp(0.0, 1.0)),
            ..self
        }
    }
}

/// A block's rotation (a zeroed one is no rotation).
pub fn turn(b: &Block) -> Quat {
    if b.rot.length_squared() < 0.5 {
        Quat::IDENTITY
    } else {
        b.rot.normalize()
    }
}

/// A box's softened edge: a part of its thinnest side, 12 mm at most.
fn bevel(half: Vec3) -> f32 {
    (half.min_element() * 0.45).clamp(0.0, 0.012)
}

/// A block as an instance; `flag` 0 for the fixed room (textured in world
/// space, so neighbours join), 1 for what moves.
pub fn block(b: &Block, flag: f32) -> Inst {
    let half = b.half.abs().max(Vec3::splat(1e-4));
    let model = Mat4::from_scale_rotation_translation(half, turn(b), b.center);
    let c = lin(b.color);
    Inst {
        model: model.to_cols_array_2d(),
        color: [c.x, c.y, c.z, 0.0],
        params: [f32::from(b.mat as u8), bevel(half), 0.0, flag],
    }
}

/// Draws shapes into a list, in the frame of `base`.
pub struct Pen<'a> {
    pub out: &'a mut Vec<Item>,
    pub base: Mat4,
    pub vis: Vis,
    pub flag: f32,
}

impl Pen<'_> {
    fn put(&mut self, shape: Shape, local: Mat4, look: Look, bevel: f32) {
        let model = self.base * local;
        self.out.push(Item {
            shape,
            vis: self.vis,
            inst: Inst {
                model: model.to_cols_array_2d(),
                color: [look.color.x, look.color.y, look.color.z, look.glow],
                params: [f32::from(look.mat), bevel, look.wear, self.flag],
            },
        });
    }

    /// A box of half-extents `half` round `c`, turned by `rot`.
    pub fn cube(&mut self, c: Vec3, half: Vec3, rot: Quat, look: Look) {
        let m = Mat4::from_scale_rotation_translation(half, rot, c);
        self.put(Shape::Cube, m, look, bevel(half));
    }

    /// An ellipsoid of `radii` round `c`.
    pub fn ball(&mut self, c: Vec3, radii: Vec3, rot: Quat, look: Look) {
        let m = Mat4::from_scale_rotation_translation(radii, rot, c);
        self.put(Shape::Ball, m, look, 0.0);
    }

    /// A shape whose axis runs from `a` to `b`, `r` thick.
    fn along(&mut self, shape: Shape, a: Vec3, b: Vec3, r: f32, look: Look) {
        let d = b - a;
        let len = d.length().max(1e-4);
        let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
        let scale = Vec3::new(r, len * 0.5, r);
        let m = Mat4::from_scale_rotation_translation(scale, rot, (a + b) * 0.5);
        self.put(shape, m, look, 0.0);
    }

    /// A capped cylinder from `a` to `b`.
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, look: Look) {
        self.along(Shape::Rod, a, b, r, look);
    }

    /// A rounded limb from `a` (its thick end) to `b`.
    pub fn limb(&mut self, a: Vec3, b: Vec3, r: f32, look: Look) {
        self.along(Shape::Limb, a, b, r, look);
    }

    /// A cone with its base at `a` and its point at `b`.
    pub fn cone(&mut self, a: Vec3, b: Vec3, r: f32, look: Look) {
        self.along(Shape::Cone, a, b, r, look);
    }

    /// A ring round `axis` at `c`: `radius` to its tube's middle, the tube
    /// a quarter of that across and `thick` deep along the axis.
    pub fn ring(&mut self, c: Vec3, axis: Vec3, radius: f32, thick: f32, look: Look) {
        let rot = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y));
        let scale = Vec3::new(radius, thick * 4.0, radius);
        let m = Mat4::from_scale_rotation_translation(scale, rot, c);
        self.put(Shape::Ring, m, look, 0.0);
    }

    /// A flat card facing along `rot`'s +Z, for effects.
    pub fn card(&mut self, c: Vec3, half: f32, rot: Quat, look: Look) {
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(half), rot, c);
        self.put(Shape::Card, m, look, 0.0);
    }
}

/// The middle joint of a two-bone limb from `root` toward `goal`, bones
/// `a` then `b` long, bending toward `pole`; and where its end comes to
/// (the goal, or as near as the limb reaches).
pub fn two_bone(root: Vec3, goal: Vec3, a: f32, b: f32, pole: Vec3) -> (Vec3, Vec3) {
    let to = goal - root;
    let low = (a - b).abs() + 1e-3;
    let reach = ((a + b) * 0.999).max(low);
    let d = to.length().clamp(low, reach);
    let dir = to.normalize_or(Vec3::NEG_Y);
    let along = (a * a - b * b + d * d) / (2.0 * d);
    let out = (a * a - along * along).max(0.0).sqrt();
    let side = (pole - dir * pole.dot(dir)).normalize_or(dir.any_orthonormal_vector());
    (root + dir * along + side * out, root + dir * d)
}
