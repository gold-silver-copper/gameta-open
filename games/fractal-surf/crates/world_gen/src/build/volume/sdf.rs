//! What a world's numbers are built from, on the CPU: the cells of a
//! lattice a point falls in, a cell's stable hash and turn, and the shapes
//! whose numbers the GPU's fields read (a honeycomb's mirrors, a tree's
//! growth, a labyrinth's surface). The fields themselves, every bound and
//! fold, are `sdf.wgsl`'s (`docs/gpu-fields.md`).

use glam::{IVec3, Vec3, Vec4};
use crate::num::Portable;

/// A stable turn for a cell: about a hashed axis by a hashed angle (a
/// rotation keeps distances).
pub fn turn_of(cell: IVec3, salt: u32) -> glam::Quat {
    let axis = Vec3::new(
        hash_cell(cell, salt) - 0.5,
        hash_cell(cell, salt ^ 0x51) - 0.5,
        hash_cell(cell, salt ^ 0xA2) - 0.5,
    )
    .normalize_or(Vec3::Y);
    glam::Quat::from_axis_angle(axis, hash_cell(cell, salt ^ 0xF3) * std::f32::consts::TAU)
}

/// A stable hash of a cell to `[0, 1)`, salted.
pub fn hash_cell(cell: IVec3, salt: u32) -> f32 {
    crate::num::count32(hash_bits(cell, salt) >> 8) / crate::num::count32(1u32 << 24)
}

/// A stable hash of a cell, salted: the bits [`hash_cell`] rolls from, and
/// a salt for what the cell holds.
/// `sdf.wgsl`'s `hash_bits` is its twin, bit for bit.
pub fn hash_bits(cell: IVec3, salt: u32) -> u32 {
    let mut h = crate::num::bits32(cell.x).wrapping_mul(0x8DA6_B343)
        ^ crate::num::bits32(cell.y).wrapping_mul(0xD816_3841)
        ^ crate::num::bits32(cell.z).wrapping_mul(0xCB1A_B31F)
        ^ salt.wrapping_mul(0x27D4_EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// The triply periodic surfaces a labyrinth is walled by (`tpms` in
/// `sdf.wgsl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tpms {
    /// Schoen's gyroid: no straight line on it, no mirror in it.
    Gyroid,
    /// Schwarz's P: round tunnels meeting six ways at every node.
    Primitive,
    /// Schwarz's D: tunnels meeting four ways, as a diamond's bonds.
    Diamond,
}

impl Tpms {
    /// Its number in WGSL (`TPMS_*` in `sdf.wgsl`).
    pub const fn code(self) -> u32 {
        match self {
            Self::Gyroid => 0,
            Self::Primitive => 1,
            Self::Diamond => 2,
        }
    }
}

/// How a tree grows (`tree` in `sdf.wgsl`).
#[derive(Clone, Copy, Debug)]
pub struct Growth {
    /// How far each limb turns from its parent, radians.
    pub spread: f32,
    /// Each limb's length to its parent's.
    pub ratio: f32,
    /// A limb's radius to its length.
    pub girth: f32,
    /// How far each generation turns about its parent, radians.
    pub twist: f32,
    /// Four limbs from each tip (folded on both axes), or two.
    pub four: bool,
    /// Square limbs (a Pythagoras tree) rather than round.
    pub square: bool,
}

/// A regular hyperbolic honeycomb `{p, q, r}` in the Poincaré ball: cells
/// that are `{p, q}` polyhedra, `r` about each edge, all equal in the
/// hyperbolic metric -- so seen from inside, equal cells on every side
/// recede to the ball's rim. Built by folding: three mirror planes through
/// the centre (the `{p, q}` polyhedron's symmetry) and one mirror sphere
/// orthogonal to the ball, the fundamental domain the side of each holding
/// the centre (Nelson, Segerman; Coxeter's construction).
#[derive(Clone, Copy, Debug)]
pub struct Honeycomb {
    planes: [Vec3; 3],
    /// The mirror sphere's centre and radius.
    centre: Vec3,
    radius: f32,
    /// The circle of a cell's edge (the sphere and the third plane): its
    /// centre and radius.
    edge_centre: Vec3,
    edge_radius: f32,
    /// A cell's face's middle, and one of its vertices.
    face: Vec3,
    vertex: Vec3,
}

impl Honeycomb {
    pub fn new(p: f32, q: f32, r: f32) -> Self {
        use std::f32::consts::PI;
        let n0 = Vec3::X;
        let n1 = Vec3::new(-(PI / p).pcos(), (PI / p).psin(), 0.0);
        let a = -(PI / q).pcos() / (PI / p).psin();
        let n2 = Vec3::new(0.0, a, (1.0 - a * a).max(0.0).sqrt());
        // The sphere is square to the first two planes, its centre on
        // their line, square to the ball, and meets the third at pi / r.
        let mut u = n0.cross(n1).normalize();
        if u.dot(n2) < 0.0 {
            u = -u;
        }
        let k = u.dot(n2) / (PI / r).pcos();
        let t = 1.0 / (1.0 - k * k).max(1e-6).sqrt();
        let centre = u * t;
        let radius = (t * t - 1.0).sqrt();
        let h = centre.dot(n2);
        let edge_centre = centre - n2 * h;
        let edge_radius = (radius * radius - h * h).max(0.0).sqrt();
        let mut w = n1.cross(n2).normalize();
        if w.dot(n0) < 0.0 {
            w = -w;
        }
        let wc = w.dot(centre);
        let vertex = w * (wc - (wc * wc - 1.0).max(0.0).sqrt());
        Self {
            planes: [n0, n1, n2],
            centre,
            radius,
            edge_centre,
            edge_radius,
            face: u * (t - radius),
            vertex,
        }
    }

    /// Its numbers as the GPU reads them (`honeycomb_at_slot` in
    /// `sdf.wgsl`): the three planes, the sphere's centre and radius, the
    /// edge's circle, the face and the vertex, a vec4 each.
    pub fn gpu(&self) -> [f32; 28] {
        let [a, b, c] = self.planes;
        let mut out = [0.0; 28];
        let rows = [
            a.extend(0.0),
            b.extend(0.0),
            c.extend(0.0),
            self.centre.extend(self.radius),
            self.edge_centre.extend(self.edge_radius),
            self.face.extend(0.0),
            self.vertex.extend(0.0),
        ];
        for (slot, value) in out.iter_mut().zip(rows.iter().flat_map(Vec4::to_array)) {
            *slot = value;
        }
        out
    }
}
