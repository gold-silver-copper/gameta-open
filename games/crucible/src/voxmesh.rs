//! Unified 3D triangle mesh builder with smooth/baked normals, material IDs,
//! and vertex ambient occlusion:
//! - Cold alpine dusk terrain + straight approach highway + conifers + road posts
//! - Grounded Outpost Kestrel architecture (roofs, floodlights, gate arm, radio mast, bunker interior)
//! - Brick-accelerated `voxphys` destructible masonry/barricade/props mesher
//! - Live soft-body deforming `vehicles::Vehicle` re-tinted to tactical recon spec
//! - Readable `gunfight-sim` OPFOR silhouettes, tracers, smoke, and sleek carbine viewmodel

use crate::bridge::{SectorFrame, TerrainField};
use crate::outpost::{
    BUNKER_BACK_Z, BUNKER_FRONT_Z, CRT_WORLD_POS, GATE_Z, LIGHT_GATE_POS, LIGHT_TOWER_POS,
    MAST_BASE_WORLD,
};
use glam::{Affine3A, IVec3, Quat, Vec2, Vec3, vec3};
use gunfight_sim::{World as CombatWorld, body::rig::Part};
use vehicles::{
    Look, Vehicle,
    body::Frame as VehFrame,
    look::{Dual, Painted, blend},
};
use voxphys::Owner;
use voxphys_matter::{BRICK, Object, Pose, Voxel};
use xpbd::Sim;

pub const MAT_SKY: u32 = 0;
pub const MAT_TERRAIN: u32 = 1;
pub const MAT_ASPHALT: u32 = 2;
pub const MAT_CONCRETE: u32 = 3;
pub const MAT_METAL: u32 = 4;
pub const MAT_WOOD: u32 = 5;
pub const MAT_EMISSIVE: u32 = 6;
pub const MAT_GLASS: u32 = 7;
pub const MAT_SMOKE: u32 = 8;
pub const MAT_FABRIC: u32 = 9;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vert {
    pub pos: [f32; 3],
    pub norm: [f32; 3],
    pub rgb_mat: u32,
    pub ao_rough: u32,
}

#[inline]
fn pack_rgb_mat(rgb: u32, mat: u32) -> u32 {
    ((mat & 0xff) << 24) | (rgb & 0x00ff_ffff)
}

#[inline]
fn pack_ao_rough(ao: f32, rough: f32) -> u32 {
    let a = (ao.clamp(0.0, 1.0) * 255.0) as u32;
    let r = (rough.clamp(0.0, 1.0) * 255.0) as u32;
    (r << 8) | a
}

/// Per-vertex binding to up to 3 nearest live XPBD chassis nodes recorded at
/// `Vehicle::spawn` time so `Look::Skinned` body panels deform cleanly with
/// soft-body crumple zones without drifting from the vehicle frame.
#[derive(Clone, Copy)]
struct SkinVert {
    nodes: [usize; 3],
    weights: [f32; 3],
    local: [Vec3; 3],
    local_n: [Vec3; 3],
}

#[derive(Clone)]
struct SkinnedEntry {
    look_index: usize,
    verts: Vec<SkinVert>,
}

/// Precomputed rest-pose skin bindings for all `Look::Skinned` panels on a vehicle.
#[derive(Clone, Default)]
pub struct VehicleSkins {
    entries: Vec<SkinnedEntry>,
}

impl VehicleSkins {
    pub fn bind(vehicle: &Vehicle, sim: &Sim) -> Self {
        let mut entries = Vec::new();
        for (look_index, look) in vehicle.looks().iter().enumerate() {
            let Look::Skinned { nodes, mesh } = look else {
                continue;
            };
            let rest: Vec<(Vec3, Quat)> = nodes
                .iter()
                .map(|&nid| {
                    sim.body(nid).map_or((Vec3::ZERO, Quat::IDENTITY), |b| {
                        (b.position.as_vec3(), b.rotation.as_quat())
                    })
                })
                .collect();
            if rest.is_empty() {
                continue;
            }
            let mut verts = Vec::with_capacity(mesh.vertices.len());
            for v in &mesh.vertices {
                let mut ranked: Vec<(usize, f32)> = rest
                    .iter()
                    .enumerate()
                    .map(|(i, &(rp, _))| (i, v.p.distance_squared(rp)))
                    .collect();
                ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
                let mut n_idx = [0usize; 3];
                let mut w_raw = [0.0f32; 3];
                let mut local = [Vec3::ZERO; 3];
                let mut local_n = [Vec3::Y; 3];
                let mut w_sum = 0.0f32;
                let vn = v.n.normalize_or(Vec3::Y);
                for (slot, (((ni_out, w_out), loc_out), ln_out)) in n_idx
                    .iter_mut()
                    .zip(w_raw.iter_mut())
                    .zip(local.iter_mut())
                    .zip(local_n.iter_mut())
                    .enumerate()
                {
                    if let Some(&(ni, d2)) = ranked.get(slot)
                        && let Some(&(rp, rr)) = rest.get(ni)
                    {
                        let w = 1.0 / (d2 + 0.04);
                        let inv_r = rr.inverse();
                        *ni_out = ni;
                        *w_out = w;
                        *loc_out = inv_r * (v.p - rp);
                        *ln_out = inv_r * vn;
                        w_sum += w;
                    }
                }
                let inv = if w_sum > 1e-6 { 1.0 / w_sum } else { 1.0 };
                let [w0, w1, w2] = w_raw;
                verts.push(SkinVert {
                    nodes: n_idx,
                    weights: [w0 * inv, w1 * inv, w2 * inv],
                    local,
                    local_n,
                });
            }
            entries.push(SkinnedEntry { look_index, verts });
        }
        Self { entries }
    }

    fn entry(&self, look_index: usize) -> Option<&SkinnedEntry> {
        self.entries.iter().find(|e| e.look_index == look_index)
    }
}

#[derive(Default)]
pub struct Mesh(pub Vec<Vert>);

impl Mesh {
    #[allow(clippy::too_many_arguments)]
    pub fn tri_smooth(
        &mut self,
        a: (Vec3, Vec3),
        b: (Vec3, Vec3),
        c: (Vec3, Vec3),
        rgb: u32,
        mat: u32,
        ao: f32,
        rough: f32,
    ) {
        let rm = pack_rgb_mat(rgb, mat);
        let ar = pack_ao_rough(ao, rough);
        for (p, n) in [a, b, c] {
            self.0.push(Vert {
                pos: p.to_array(),
                norm: n.to_array(),
                rgb_mat: rm,
                ao_rough: ar,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tri_flat(&mut self, a: Vec3, b: Vec3, c: Vec3, rgb: u32, mat: u32, ao: f32, rough: f32) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        self.tri_smooth((a, n), (b, n), (c, n), rgb, mat, ao, rough);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn quad_flat(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        rgb: u32,
        mat: u32,
        ao: f32,
        rough: f32,
    ) {
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        self.tri_smooth((a, n), (b, n), (c, n), rgb, mat, ao, rough);
        self.tri_smooth((a, n), (c, n), (d, n), rgb, mat, ao, rough);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cuboid_mat(
        &mut self,
        frame: Affine3A,
        center: Vec3,
        size: Vec3,
        rgb: u32,
        mat: u32,
        ao: f32,
        rough: f32,
    ) {
        let h = size * 0.5;
        let pt = |sx: f32, sy: f32, sz: f32| {
            frame.transform_point3(center + vec3(sx * h.x, sy * h.y, sz * h.z))
        };
        let c000 = pt(-1.0, -1.0, -1.0);
        let c100 = pt(1.0, -1.0, -1.0);
        let c010 = pt(-1.0, 1.0, -1.0);
        let c110 = pt(1.0, 1.0, -1.0);
        let c001 = pt(-1.0, -1.0, 1.0);
        let c101 = pt(1.0, -1.0, 1.0);
        let c011 = pt(-1.0, 1.0, 1.0);
        let c111 = pt(1.0, 1.0, 1.0);

        self.quad_flat(c001, c101, c111, c011, rgb, mat, ao, rough);
        self.quad_flat(c100, c000, c010, c110, rgb, mat, ao, rough);
        self.quad_flat(c101, c100, c110, c111, rgb, mat, ao, rough);
        self.quad_flat(c000, c001, c011, c010, rgb, mat, ao, rough);
        self.quad_flat(c011, c111, c110, c010, rgb, mat, ao, rough);
        self.quad_flat(c000, c100, c101, c001, rgb, mat, ao * 0.78, rough);
    }

    pub fn block_mat(&mut self, center: Vec3, size: Vec3, rgb: u32, mat: u32, ao: f32, rough: f32) {
        self.cuboid_mat(Affine3A::IDENTITY, center, size, rgb, mat, ao, rough);
    }

    #[allow(clippy::too_many_arguments)]
    fn box_bounds(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, rgb: u32, mat: u32, ao: f32, rough: f32) {
        let c = vec3(0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1));
        let s = vec3((x1 - x0).abs(), (y1 - y0).abs(), (z1 - z0).abs());
        self.block_mat(c, s, rgb, mat, ao, rough);
    }

    #[allow(clippy::too_many_arguments)]
    fn rod_between(&mut self, pa: Vec3, pb: Vec3, diameter: f32, rgb: u32, mat: u32, ao: f32, rough: f32) {
        let seg = pb - pa;
        let len = seg.length();
        if len < 1e-4 {
            return;
        }
        let rot = Quat::from_rotation_arc(Vec3::Z, seg / len);
        let frame = Affine3A::from_rotation_translation(rot, 0.5 * (pa + pb));
        self.cuboid_mat(frame, Vec3::ZERO, vec3(diameter, diameter, len), rgb, mat, ao, rough);
    }

    fn conifer(&mut self, base: Vec3, h: f32) {
        self.block_mat(
            base + Vec3::Y * (h * 0.24),
            vec3(h * 0.055, h * 0.48, h * 0.055),
            0x362a20,
            MAT_WOOD,
            0.78,
            0.90,
        );
        for tier in 0..4u32 {
            let tf = tier as f32;
            let r = h * (0.29 - tf * 0.052);
            let y0 = base.y + h * (0.18 + tf * 0.19);
            let peak = vec3(base.x, y0 + h * (0.34 - tf * 0.03), base.z);
            let col = 0x1b2b22 + tier * 0x030503;
            let ao = 0.72 + tf * 0.08;
            for i in 0..7 {
                let a0 = i as f32 * std::f32::consts::TAU / 7.0;
                let a1 = (i + 1) as f32 * std::f32::consts::TAU / 7.0;
                let p0 = vec3(base.x + a0.cos() * r, y0, base.z + a0.sin() * r);
                let p1 = vec3(base.x + a1.cos() * r, y0, base.z + a1.sin() * r);
                self.tri_flat(peak, p0, p1, col, MAT_WOOD, ao, 0.92);
            }
        }
    }

    /// Static terrain mesh from `TerrainField` with smooth analytic vertex normals,
    /// graded tarmac highway, paved courtyard apron, bunker floor, grounded dark
    /// alpine conifers, and roadside reflector guide poles.
    pub fn terrain(tf: &TerrainField) -> Self {
        let mut m = Self::default();
        // Sky dome cube (inverted inward visually by depth/far placement)
        m.block_mat(Vec3::ZERO, Vec3::splat(1600.0), 0x000000, MAT_SKY, 1.0, 1.0);

        let coord = |i: i32| -> f32 {
            let a = i.abs() as f32;
            let v = if a <= 24.0 {
                a * 1.8
            } else if a <= 44.0 {
                24.0 * 1.8 + (a - 24.0) * 3.8
            } else {
                24.0 * 1.8 + 20.0 * 3.8 + (a - 44.0) * 11.0
            };
            v * i.signum() as f32
        };

        for i in -64..64 {
            for j in -64..64 {
                let x0 = coord(i);
                let x1 = coord(i + 1);
                let z0 = coord(j);
                let z1 = coord(j + 1);
                let cx = 0.5 * (x0 + x1);
                let cz = 0.5 * (z0 + z1);
                let (rgb, mat, rough) = if TerrainField::is_bunker_floor(cx, cz) {
                    (0x4b4f4e, MAT_CONCRETE, 0.85)
                } else if TerrainField::is_road(cx, cz) {
                    (0x2d3135, MAT_ASPHALT, 0.55)
                } else {
                    (0x3a4434, MAT_TERRAIN, 0.92)
                };
                let p00 = vec3(x0, tf.height_f32(x0, z0), z0);
                let p10 = vec3(x1, tf.height_f32(x1, z0), z0);
                let p11 = vec3(x1, tf.height_f32(x1, z1), z1);
                let p01 = vec3(x0, tf.height_f32(x0, z1), z1);
                let n00 = tf.normal_f32(x0, z0);
                let n10 = tf.normal_f32(x1, z0);
                let n11 = tf.normal_f32(x1, z1);
                let n01 = tf.normal_f32(x0, z1);
                m.tri_smooth((p00, n00), (p10, n10), (p11, n11), rgb, mat, 1.0, rough);
                m.tri_smooth((p00, n00), (p11, n11), (p01, n01), rgb, mat, 1.0, rough);
            }
        }

        // Grounded alpine conifers from `world::alpine::world::Terrain::trees_in`
        let mut trees = Vec::new();
        tf.alpine.trees_in(
            Vec2::new(-145.0, -130.0),
            Vec2::new(145.0, 145.0),
            &mut trees,
        );
        for t in trees.iter().take(420) {
            let x = t.pos.x;
            let z = t.pos.z;
            // Stay cleanly outside Outpost Kestrel plateau and approach highway corridor
            if x.abs() < 25.0 && (-23.0..=24.0).contains(&z) {
                continue;
            }
            if TerrainField::is_road(x, z) {
                continue;
            }
            if (x - TerrainField::road_x(z)).abs() < 9.5 && (18.0..=145.0).contains(&z) {
                continue;
            }
            let h = t.height.clamp(6.5, 16.0);
            m.conifer(vec3(x, tf.height_f32(x, z) - 0.38, z), h);
        }

        // Weathered dark-steel alpine road-edge snow posts with subtle amber reflectors
        for step in 0..14 {
            let z = 25.0 + step as f32 * 5.2;
            let rx = TerrainField::road_x(z);
            for side in [-1.0f32, 1.0] {
                let px = rx + side * 4.35;
                let py = tf.height_f32(px, z);
                m.block_mat(
                    vec3(px, py + 0.42, z),
                    vec3(0.09, 0.84, 0.09),
                    0x363d42,
                    MAT_METAL,
                    0.85,
                    0.45,
                );
                m.block_mat(
                    vec3(px, py + 0.76, z),
                    vec3(0.105, 0.11, 0.105),
                    0xd98a2b,
                    MAT_EMISSIVE,
                    1.0,
                    0.2,
                );
            }
        }

        m
    }

    /// Grounded architectural roofs, floodlight masts, checkpoint lift-gate arm,
    /// roof-mounted steel communications tower, and Command Bunker interior desk/CRT
    /// console — aligned millimeter-perfectly with `outpost.rs`.
    pub fn outpost_dressing(&mut self, gate_breached: bool, mast_online: bool) {
        let concrete = 0x626766;
        let dark_concrete = 0x4c5150;
        let steel = 0x2e3438;
        let dark_steel = 0x222629;
        let lamp_warm = 0xffc773;

        // 1. Guard Booth cantilevered concrete roof & steel fascia (`x=-8.7..-3.5, z=16.0..20.4`)
        self.box_bounds(-8.75, -3.45, 2.72, 3.06, 16.0, 20.45, concrete, MAT_CONCRETE, 0.92, 0.88);
        self.box_bounds(-8.82, -3.38, 2.98, 3.12, 15.94, 20.52, dark_steel, MAT_METAL, 0.95, 0.45);

        // Guard Booth floodlight pole rising to `LIGHT_GATE_POS` (`-4.1, 4.35, 19.2`)
        self.rod_between(
            vec3(LIGHT_GATE_POS.x, 3.05, LIGHT_GATE_POS.z),
            vec3(LIGHT_GATE_POS.x, LIGHT_GATE_POS.y + 0.35, LIGHT_GATE_POS.z),
            0.11,
            steel,
            MAT_METAL,
            0.9,
            0.42,
        );
        self.block_mat(
            LIGHT_GATE_POS + vec3(0.28, 0.18, 0.0),
            vec3(0.58, 0.14, 0.30),
            dark_steel,
            MAT_METAL,
            0.9,
            0.38,
        );
        self.block_mat(
            LIGHT_GATE_POS + vec3(0.28, 0.08, 0.0),
            vec3(0.46, 0.06, 0.22),
            lamp_warm,
            MAT_EMISSIVE,
            1.0,
            0.1,
        );

        // 2. Checkpoint Lift-Gate Stanchion & Striped Boom Arm (`z = GATE_Z + 0.52`)
        let pivot = vec3(-3.68, 1.48, GATE_Z + 0.52);
        self.block_mat(
            vec3(pivot.x, 0.78, pivot.z),
            vec3(0.32, 1.56, 0.32),
            0x3d4347,
            MAT_METAL,
            0.85,
            0.45,
        );
        let arm_rot = if gate_breached {
            // Knocked upward and twisted slightly northward after vehicle punch-through
            Quat::from_rotation_y(0.42) * Quat::from_rotation_z(0.68)
        } else {
            Quat::IDENTITY
        };
        let arm_frame = Affine3A::from_rotation_translation(arm_rot, pivot);
        for seg in 0..8 {
            let x_mid = 0.45 + seg as f32 * 0.90;
            let col = if seg % 2 == 0 { 0xb8382c } else { 0xd4d2c8 };
            self.cuboid_mat(
                arm_frame,
                vec3(x_mid, 0.0, 0.0),
                vec3(0.88, 0.11, 0.07),
                col,
                MAT_METAL,
                0.95,
                0.42,
            );
        }

        // 3. East Watchtower canopy roof & sodium worklight (`x=9.2..13.6, z=13.4..17.8`)
        for (cx, cz) in [(9.4, 13.6), (13.4, 13.6), (9.4, 17.6), (13.4, 17.6)] {
            self.block_mat(
                vec3(cx, 5.55, cz),
                vec3(0.14, 1.65, 0.14),
                steel,
                MAT_METAL,
                0.88,
                0.48,
            );
        }
        self.box_bounds(8.9, 13.9, 6.32, 6.56, 13.1, 18.1, dark_steel, MAT_METAL, 0.94, 0.46);
        self.block_mat(
            LIGHT_TOWER_POS + vec3(-0.1, 0.25, 0.0),
            vec3(0.44, 0.16, 0.28),
            dark_steel,
            MAT_METAL,
            0.9,
            0.4,
        );
        self.block_mat(
            LIGHT_TOWER_POS + vec3(-0.1, 0.14, 0.0),
            vec3(0.36, 0.06, 0.20),
            lamp_warm,
            MAT_EMISSIVE,
            1.0,
            0.1,
        );

        // 4. Command Bunker Reinforced Concrete Roof, Doorway Brow & Roof Trim
        self.box_bounds(
            -7.85,
            7.85,
            3.22,
            3.66,
            BUNKER_BACK_Z - 0.55,
            BUNKER_FRONT_Z + 0.30,
            concrete,
            MAT_CONCRETE,
            0.92,
            0.88,
        );
        // Parapet fascia trim along bunker roof edge
        self.box_bounds(
            -7.92,
            7.92,
            3.66,
            3.86,
            BUNKER_FRONT_Z + 0.05,
            BUNKER_FRONT_Z + 0.34,
            dark_concrete,
            MAT_CONCRETE,
            0.95,
            0.88,
        );
        // Armored concrete entrance portal brow & lintel (`x = -2.35..2.35, y = 2.55..3.26`)
        self.box_bounds(
            -2.35,
            2.35,
            2.55,
            3.26,
            BUNKER_FRONT_Z - 0.45,
            BUNKER_FRONT_Z + 1.35,
            dark_concrete,
            MAT_CONCRETE,
            0.86,
            0.88,
        );
        // Warm overhead doorway light under bunker entrance brow
        self.block_mat(
            vec3(0.0, 2.50, BUNKER_FRONT_Z + 0.58),
            vec3(0.92, 0.08, 0.20),
            dark_steel,
            MAT_METAL,
            0.85,
            0.4,
        );
        self.block_mat(
            vec3(0.0, 2.45, BUNKER_FRONT_Z + 0.58),
            vec3(0.76, 0.04, 0.12),
            lamp_warm,
            MAT_EMISSIVE,
            1.0,
            0.1,
        );

        // 5. Roof-Mounted Steel Lattice Communications Mast + Red Aviation Beacon
        let mb = MAST_BASE_WORLD;
        let top_h = 9.4f32;
        let base_r = 0.85f32;
        let top_r = 0.24f32;
        let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for &(sx, sz) in &corners {
            let p0 = mb + vec3(sx * base_r, 0.0, sz * base_r);
            let p1 = mb + vec3(sx * top_r, top_h, sz * top_r);
            self.rod_between(p0, p1, 0.09, steel, MAT_METAL, 0.92, 0.42);
        }
        // Horizontal cross-bracing rings
        let edges = [
            ((-1.0f32, -1.0f32), (1.0, -1.0)),
            ((1.0, -1.0), (1.0, 1.0)),
            ((1.0, 1.0), (-1.0, 1.0)),
            ((-1.0, 1.0), (-1.0, -1.0)),
        ];
        for lvl in 1..=4 {
            let frac = lvl as f32 / 4.5;
            let r = base_r + (top_r - base_r) * frac;
            let y = mb.y + top_h * frac;
            for &((ax, az), (bx, bz)) in &edges {
                self.rod_between(
                    vec3(mb.x + ax * r, y, mb.z + az * r),
                    vec3(mb.x + bx * r, y, mb.z + bz * r),
                    0.055,
                    steel,
                    MAT_METAL,
                    0.9,
                    0.45,
                );
            }
        }
        // Microwave relay dish drum & glowing red warning beacon at peak
        self.block_mat(
            mb + vec3(0.0, top_h * 0.72, 0.42),
            vec3(0.95, 0.95, 0.34),
            0x4e5559,
            MAT_METAL,
            0.94,
            0.38,
        );
        self.rod_between(
            mb + vec3(0.0, top_h, 0.0),
            mb + vec3(0.0, top_h + 1.35, 0.0),
            0.055,
            steel,
            MAT_METAL,
            0.95,
            0.4,
        );
        let (beacon_col, beacon_mat) = if mast_online {
            (0xee3a2c, MAT_EMISSIVE)
        } else {
            (0x463a38, MAT_METAL)
        };
        self.block_mat(
            mb + vec3(0.0, top_h + 1.42, 0.0),
            vec3(0.24, 0.24, 0.24),
            beacon_col,
            beacon_mat,
            1.0,
            0.2,
        );

        // 6. Command Bunker Interior: Grounded Steel Console Desk, Equipment Racks, Ceiling Lights
        let c = CRT_WORLD_POS;
        // Heavy steel command desk grounded on concrete floor (`y = 0.0..0.90`)
        self.box_bounds(c.x - 1.75, c.x + 1.75, 0.80, 0.92, c.z - 0.75, c.z + 0.42, steel, MAT_METAL, 0.82, 0.42);
        // Desk side pedestals
        self.box_bounds(c.x - 1.68, c.x - 1.12, 0.0, 0.80, c.z - 0.68, c.z + 0.32, dark_steel, MAT_METAL, 0.68, 0.48);
        self.box_bounds(c.x + 1.12, c.x + 1.68, 0.0, 0.80, c.z - 0.68, c.z + 0.32, dark_steel, MAT_METAL, 0.68, 0.48);
        // Angled keyboard/control panel deck
        self.box_bounds(c.x - 0.85, c.x + 0.85, 0.92, 0.99, c.z - 0.05, c.z + 0.34, 0x1e2225, MAT_METAL, 0.85, 0.38);

        // Armored CRT Monitor Housing & Glare Hood framing the live `crt_quad` (`z = c.z`)
        // Back chassis sits cleanly behind `c.z` (`z = c.z - 0.56 .. c.z - 0.02`)
        self.box_bounds(c.x - 0.78, c.x + 0.78, c.y - 0.56, c.y + 0.56, c.z - 0.56, c.z - 0.02, dark_steel, MAT_METAL, 0.84, 0.42);
        // Top, bottom, and side glare bezel frame protruding slightly forward of the screen
        self.box_bounds(c.x - 0.80, c.x + 0.80, c.y + 0.48, c.y + 0.58, c.z - 0.04, c.z + 0.14, steel, MAT_METAL, 0.88, 0.40);
        self.box_bounds(c.x - 0.80, c.x + 0.80, c.y - 0.58, c.y - 0.48, c.z - 0.04, c.z + 0.10, steel, MAT_METAL, 0.84, 0.40);
        self.box_bounds(c.x - 0.80, c.x - 0.68, c.y - 0.52, c.y + 0.52, c.z - 0.04, c.z + 0.12, steel, MAT_METAL, 0.86, 0.40);
        self.box_bounds(c.x + 0.68, c.x + 0.80, c.y - 0.52, c.y + 0.52, c.z - 0.04, c.z + 0.12, steel, MAT_METAL, 0.86, 0.40);
        // Tiny console status LEDs
        self.block_mat(vec3(c.x + 0.74, c.y - 0.36, c.z + 0.125), vec3(0.035, 0.035, 0.02), 0x76e088, MAT_EMISSIVE, 1.0, 0.1);
        self.block_mat(vec3(c.x + 0.74, c.y - 0.28, c.z + 0.125), vec3(0.035, 0.035, 0.02), 0xe6a642, MAT_EMISSIVE, 1.0, 0.1);

        // Flanking steel radio/signal server racks inside the bunker
        for side in [-1.0f32, 1.0] {
            let rx = side * 3.15;
            let rz = -17.35;
            self.box_bounds(rx - 0.55, rx + 0.55, 0.0, 2.35, rz - 0.48, rz + 0.48, dark_steel, MAT_METAL, 0.72, 0.46);
            self.box_bounds(rx - 0.46, rx + 0.46, 1.55, 1.62, rz + 0.47, rz + 0.51, 0x72c882, MAT_EMISSIVE, 1.0, 0.1);
            self.box_bounds(rx - 0.46, rx + 0.10, 1.18, 1.24, rz + 0.47, rz + 0.51, 0xdba048, MAT_EMISSIVE, 1.0, 0.1);
        }

        // Bunker entrance steel threshold plate & interior concrete structural ribs
        self.box_bounds(-1.75, 1.75, 0.0, 0.035, BUNKER_FRONT_Z - 0.55, BUNKER_FRONT_Z + 0.15, dark_steel, MAT_METAL, 0.86, 0.42);
        for rib_z in [-10.4f32, -14.6, -17.8] {
            self.box_bounds(-7.05, -6.72, 0.0, 3.22, rib_z - 0.18, rib_z + 0.18, dark_concrete, MAT_CONCRETE, 0.78, 0.88);
            self.box_bounds(6.72, 7.05, 0.0, 3.22, rib_z - 0.18, rib_z + 0.18, dark_concrete, MAT_CONCRETE, 0.78, 0.88);
            self.box_bounds(-7.05, 7.05, 3.04, 3.22, rib_z - 0.18, rib_z + 0.18, dark_concrete, MAT_CONCRETE, 0.82, 0.88);
        }

        // Overhead bunker ceiling tungsten light bars (`y = 3.12`)
        for lz in [-10.8f32, -14.4] {
            self.block_mat(vec3(0.0, 3.18, lz), vec3(1.85, 0.09, 0.24), dark_steel, MAT_METAL, 0.88, 0.4);
            self.block_mat(vec3(0.0, 3.12, lz), vec3(1.65, 0.04, 0.14), 0xffe0a6, MAT_EMISSIVE, 1.0, 0.1);
        }
    }

    fn voxel_look(combat: &CombatWorld, v: Voxel) -> (u32, u32, bool) {
        let mats = combat.physics.materials();
        let name = mats.get(v.material).map_or("", |m| m.name.as_str());
        if let Some(look) = combat.content.material_look(mats, v.material) {
            if look.clear {
                return (0x6e858c, MAT_GLASS, true);
            }
            let [r, g, b] = look
                .tones
                .get(v.tone as usize)
                .or_else(|| look.tones.first())
                .copied()
                .unwrap_or([106, 110, 108]);
            // Gently cool & ground masonry tones so every `voxphys` block harmonizes
            // with Outpost Kestrel's Cold Alpine Dusk palette.
            let (mat_id, hex) = if name.contains("wood") {
                let rr = ((r as f32) * 0.76) as u32;
                let gg = ((g as f32) * 0.72) as u32;
                let bb = ((b as f32) * 0.68) as u32;
                (MAT_WOOD, (rr << 16) | (gg << 8) | bb)
            } else if name.contains("steel") || name.contains("iron") {
                let rr = ((r as f32) * 0.72) as u32;
                let gg = ((g as f32) * 0.75) as u32;
                let bb = ((b as f32) * 0.78) as u32;
                (MAT_METAL, (rr << 16) | (gg << 8) | bb)
            } else {
                let rr = ((r as f32) * 0.80) as u32;
                let gg = ((g as f32) * 0.82) as u32;
                let bb = ((b as f32) * 0.84) as u32;
                (MAT_CONCRETE, (rr << 16) | (gg << 8) | bb)
            };
            return (hex, mat_id, false);
        }
        (0x646866, MAT_CONCRETE, false)
    }

    /// Brick-accelerated face-culled mesher for `gunfight-sim`'s live `voxphys` scene.
    pub fn voxphys_scene(
        &mut self,
        glass_out: &mut Mesh,
        combat: &CombatWorld,
        sector: &SectorFrame,
        still_only: bool,
    ) {
        for (key, obj, pose) in combat.physics.scene().each() {
            let is_still = combat.physics.owner(key) == Some(Owner::Still);
            if is_still != still_only {
                continue;
            }
            self.voxphys_object(glass_out, combat, obj, pose, sector);
        }
    }

    fn voxphys_object(
        &mut self,
        glass_out: &mut Mesh,
        combat: &CombatWorld,
        obj: &Object,
        pose: Pose,
        sector: &SectorFrame,
    ) {
        let vm = obj.voxel_m();
        let bsize = vm * BRICK as f32;
        let to_world = |local_sim: Vec3| -> Vec3 {
            let sim_w = pose.to_world(local_sim);
            sector.sim_to_world_pos(sim_w).as_vec3()
        };

        for bk in obj.brick_keys() {
            let Some(reader) = obj.brick_reader(bk) else {
                continue;
            };
            if bk.z < 0 {
                continue;
            }
            let origin = bk.as_vec3() * bsize;
            // Subtle vertical grounding AO (darker near floor contact `z = 0`, brighter above)
            let base_ao = (0.76 + (origin.z * 0.14)).clamp(0.76, 1.0);

            if let Some(uni) = reader.uniform() {
                let (col, mat_id, is_clear) = Self::voxel_look(combat, uni);
                let target: &mut Mesh = if is_clear {
                    &mut *glass_out
                } else {
                    &mut *self
                };
                let dirs = [
                    (
                        IVec3::X,
                        [
                            vec3(1., 0., 0.),
                            vec3(1., 1., 0.),
                            vec3(1., 1., 1.),
                            vec3(1., 0., 1.),
                        ],
                    ),
                    (
                        IVec3::NEG_X,
                        [
                            vec3(0., 1., 0.),
                            vec3(0., 0., 0.),
                            vec3(0., 0., 1.),
                            vec3(0., 1., 1.),
                        ],
                    ),
                    (
                        IVec3::Y,
                        [
                            vec3(1., 1., 0.),
                            vec3(0., 1., 0.),
                            vec3(0., 1., 1.),
                            vec3(1., 1., 1.),
                        ],
                    ),
                    (
                        IVec3::NEG_Y,
                        [
                            vec3(0., 0., 0.),
                            vec3(1., 0., 0.),
                            vec3(1., 0., 1.),
                            vec3(0., 0., 1.),
                        ],
                    ),
                    (
                        IVec3::Z,
                        [
                            vec3(0., 0., 1.),
                            vec3(1., 0., 1.),
                            vec3(1., 1., 1.),
                            vec3(0., 1., 1.),
                        ],
                    ),
                    (
                        IVec3::NEG_Z,
                        [
                            vec3(0., 1., 0.),
                            vec3(1., 1., 0.),
                            vec3(1., 0., 0.),
                            vec3(0., 0., 0.),
                        ],
                    ),
                ];
                for (delta, corners) in dirs {
                    if obj
                        .brick_reader(bk + delta)
                        .and_then(|r| r.uniform())
                        .is_some()
                    {
                        continue;
                    }
                    let [a, b, c, d] = corners.map(|k| to_world(origin + k * bsize));
                    target.quad_flat(a, b, c, d, col, mat_id, base_ao, 0.85);
                }
                continue;
            }

            // Sub-brick 2x2x2 mesher for detailed/breached bricks
            const SUB: i32 = 2;
            const DIM: i32 = BRICK / SUB;
            let cell_m = vm * SUB as f32;
            let mut occ = [Option::<Voxel>::None; (DIM * DIM * DIM) as usize];
            for sz in 0..DIM {
                for sy in 0..DIM {
                    for sx in 0..DIM {
                        let mut found = None;
                        'cell: for dz in 0..SUB {
                            for dy in 0..SUB {
                                for dx in 0..SUB {
                                    let vx = sx * SUB + dx;
                                    let vy = sy * SUB + dy;
                                    let vz = sz * SUB + dz;
                                    let idx = (vx + vy * BRICK + vz * BRICK * BRICK) as usize;
                                    if let Some(v) = reader.get(idx) {
                                        found = Some(v);
                                        break 'cell;
                                    }
                                }
                            }
                        }
                        if let Some(slot) = occ.get_mut((sz * DIM * DIM + sy * DIM + sx) as usize) {
                            *slot = found;
                        }
                    }
                }
            }

            let sample = |sx: i32, sy: i32, sz: i32| -> bool {
                if (0..DIM).contains(&sx) && (0..DIM).contains(&sy) && (0..DIM).contains(&sz) {
                    occ.get((sz * DIM * DIM + sy * DIM + sx) as usize)
                        .is_some_and(Option::is_some)
                } else {
                    let gv = bk * BRICK + IVec3::new(sx * SUB, sy * SUB, sz * SUB);
                    obj.get(gv).is_some()
                }
            };

            for sz in 0..DIM {
                for sy in 0..DIM {
                    for sx in 0..DIM {
                        let Some(vox) = occ
                            .get((sz * DIM * DIM + sy * DIM + sx) as usize)
                            .copied()
                            .flatten()
                        else {
                            continue;
                        };
                        let (col, mat_id, is_clear) = Self::voxel_look(combat, vox);
                        let target: &mut Mesh = if is_clear {
                            &mut *glass_out
                        } else {
                            &mut *self
                        };
                        let base = origin + vec3(sx as f32, sy as f32, sz as f32) * cell_m;
                        let cell_ao = (0.74 + base.z * 0.14).clamp(0.74, 1.0);
                        let faces = [
                            (
                                (1, 0, 0),
                                [
                                    vec3(1., 0., 0.),
                                    vec3(1., 1., 0.),
                                    vec3(1., 1., 1.),
                                    vec3(1., 0., 1.),
                                ],
                            ),
                            (
                                (-1, 0, 0),
                                [
                                    vec3(0., 1., 0.),
                                    vec3(0., 0., 0.),
                                    vec3(0., 0., 1.),
                                    vec3(0., 1., 1.),
                                ],
                            ),
                            (
                                (0, 1, 0),
                                [
                                    vec3(1., 1., 0.),
                                    vec3(0., 1., 0.),
                                    vec3(0., 1., 1.),
                                    vec3(1., 1., 1.),
                                ],
                            ),
                            (
                                (0, -1, 0),
                                [
                                    vec3(0., 0., 0.),
                                    vec3(1., 0., 0.),
                                    vec3(1., 0., 1.),
                                    vec3(0., 0., 1.),
                                ],
                            ),
                            (
                                (0, 0, 1),
                                [
                                    vec3(0., 0., 1.),
                                    vec3(1., 0., 1.),
                                    vec3(1., 1., 1.),
                                    vec3(0., 1., 1.),
                                ],
                            ),
                            (
                                (0, 0, -1),
                                [
                                    vec3(0., 1., 0.),
                                    vec3(1., 1., 0.),
                                    vec3(1., 0., 0.),
                                    vec3(0., 0., 0.),
                                ],
                            ),
                        ];
                        for ((dx, dy, dz), corners) in faces {
                            if sample(sx + dx, sy + dy, sz + dz) {
                                continue;
                            }
                            let [a, b, c, d] = corners.map(|k| to_world(base + k * cell_m));
                            target.quad_flat(a, b, c, d, col, mat_id, cell_ao, 0.85);
                        }
                    }
                }
            }
        }
    }

    /// Remap stock buggy paint colors into cohesive matte tactical olive/charcoal
    /// recon livery while preserving dark rubber tyres, alloy rims, and emissive lenses.
    fn remap_vehicle_colour(rgba: [u8; 4]) -> (u32, u32, f32) {
        let [r, g, b, _a] = rgba;
        // Bright headlight white/yellow lens -> emissive warm headlight
        if r > 220 && g > 205 && b > 150 {
            return (0xfff0cc, MAT_EMISSIVE, 0.15);
        }
        // Bright red taillight lens -> emissive crimson taillight
        if r > 185 && g < 65 && b < 65 {
            return (0xe02e24, MAT_EMISSIVE, 0.2);
        }
        // Stock toy-orange / desert-red body panels -> grounded tactical matte olive-drab
        if r > 140 && (r as i32 - b as i32) > 55 && g < 165 {
            return (0x46523e, MAT_METAL, 0.44);
        }
        // Dark rubber tyres & trim -> low-roughness vulcanized charcoal
        if r < 65 && g < 65 && b < 65 {
            let hex = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            return (hex, MAT_METAL, 0.72);
        }
        // General metallic/chassis parts
        let rr = ((r as f32) * 0.82) as u32;
        let gg = ((g as f32) * 0.84) as u32;
        let bb = ((b as f32) * 0.86) as u32;
        ((rr << 16) | (gg << 8) | bb, MAT_METAL, 0.36)
    }

    fn emit_painted_mesh(
        &mut self,
        mesh: &vehicles::Mesh,
        xform: impl Fn(usize, &Painted) -> (Vec3, Vec3),
    ) {
        for [i0, i1, i2] in mesh.indices.as_chunks::<3>().0 {
            let Some(v0) = mesh.vertices.get(*i0 as usize) else {
                continue;
            };
            let Some(v1) = mesh.vertices.get(*i1 as usize) else {
                continue;
            };
            let Some(v2) = mesh.vertices.get(*i2 as usize) else {
                continue;
            };
            let (hex, mat, rough) = Self::remap_vehicle_colour(v0.colour);
            let a = xform(*i0 as usize, v0);
            let b = xform(*i1 as usize, v1);
            let c = xform(*i2 as usize, v2);
            self.tri_smooth(a, b, c, hex, mat, 0.96, rough);
        }
    }

    /// Render the live soft-body deforming `vehicles::Vehicle` directly from `xpbd::Sim`,
    /// with smooth normals, tactical matte livery, and working emissive headlights/taillights.
    pub fn vehicle(
        &mut self,
        vehicle: &Vehicle,
        skins: &VehicleSkins,
        sim: &Sim,
        hide_rider: bool,
    ) {
        let body_frame = |id| -> Option<VehFrame> {
            let b = sim.body(id)?;
            Some(VehFrame {
                at: b.position,
                turn: b.rotation,
            })
        };

        for (look_idx, look) in vehicle.looks().iter().enumerate() {
            match look {
                Look::Rigid { body, mesh } => {
                    let Some(b) = sim.body(*body) else { continue };
                    let at = b.position.as_vec3();
                    let rot = b.rotation.as_quat();
                    self.emit_painted_mesh(mesh, |_, v| {
                        (at + rot * v.p, (rot * v.n).normalize_or(Vec3::Y))
                    });
                }
                Look::Skinned { nodes, mesh } => {
                    let Some(binding) = skins.entry(look_idx) else {
                        continue;
                    };
                    let live: Vec<Option<(Vec3, Quat)>> = nodes
                        .iter()
                        .map(|&nid| {
                            sim.body(nid)
                                .map(|b| (b.position.as_vec3(), b.rotation.as_quat()))
                        })
                        .collect();
                    self.emit_painted_mesh(mesh, |idx, v| {
                        let Some(sv) = binding.verts.get(idx) else {
                            return (v.p, v.n);
                        };
                        let mut acc = Vec3::ZERO;
                        let mut n_acc = Vec3::ZERO;
                        let mut w_tot = 0.0f32;
                        for (((&ni, &w), &loc), &ln) in sv
                            .nodes
                            .iter()
                            .zip(sv.weights.iter())
                            .zip(sv.local.iter())
                            .zip(sv.local_n.iter())
                        {
                            if w > 0.0
                                && let Some(Some((lp, lr))) = live.get(ni)
                            {
                                acc += (*lp + *lr * loc) * w;
                                n_acc += (*lr * ln) * w;
                                w_tot += w;
                            }
                        }
                        if w_tot > 1e-5 {
                            (acc / w_tot, n_acc.normalize_or(Vec3::Y))
                        } else {
                            (v.p, v.n)
                        }
                    });
                }
                Look::Rods {
                    beams,
                    radius,
                    colour,
                } => {
                    let (base_hex, _, rough) = Self::remap_vehicle_colour(*colour);
                    for &bid in beams {
                        let Some(beam) = sim.beam(bid) else { continue };
                        let (ba, bb) = beam.bodies();
                        let (Some(a), Some(c)) = (sim.body(ba), sim.body(bb)) else {
                            continue;
                        };
                        let (la, lb) = beam.anchors();
                        let pa = (a.position + a.rotation * la).as_vec3();
                        let pb = (c.position + c.rotation * lb).as_vec3();
                        let col = if beam.plastic_strain().abs() > 0.03 {
                            0x483c34
                        } else {
                            base_hex
                        };
                        let d = (*radius * 2.1).max(0.034);
                        self.rod_between(pa, pb, d, col, MAT_METAL, 0.9, rough);
                    }
                }
                Look::Strut(s) => {
                    let [ea, eb] = s.ends;
                    let (Some(fa), Some(fb)) = (body_frame(ea.body), body_frame(eb.body)) else {
                        continue;
                    };
                    let whole = !s.torn(&fa, &fb);
                    let moves = s.moves(&fa, &fb, whole);
                    let weights = s.weights();
                    let posed = blend(&s.mesh, &weights, &moves);
                    self.emit_painted_mesh(&s.mesh, |idx, v| {
                        posed.get(idx).copied().unwrap_or((v.p, v.n))
                    });
                }
                Look::Blended {
                    bones,
                    mesh,
                    weights,
                } => {
                    if hide_rider {
                        continue;
                    }
                    let mut moves = Vec::with_capacity(bones.len());
                    let mut ok = true;
                    for &(bid, place) in bones {
                        let Some(f) = body_frame(bid) else {
                            ok = false;
                            break;
                        };
                        moves.push(Dual::new(&f.after(&place)));
                    }
                    if !ok {
                        continue;
                    }
                    let posed = blend(mesh, weights, &moves);
                    self.emit_painted_mesh(mesh, |idx, v| {
                        posed.get(idx).copied().unwrap_or((v.p, v.n))
                    });
                }
                Look::Chain(_) => {}
            }
        }

        // Emissive twin headlights & taillights tucked snugly onto live buggy chassis frame
        if let Some((vp, vq)) = vehicle.frame(sim) {
            let vf = Affine3A::from_rotation_translation(vq.as_quat(), vp.as_vec3());
            for side in [-0.36f32, 0.36] {
                self.cuboid_mat(
                    vf,
                    vec3(side, 0.56, -1.32),
                    vec3(0.14, 0.09, 0.05),
                    0xfff2cc,
                    MAT_EMISSIVE,
                    1.0,
                    0.1,
                );
            }
            for side in [-0.38f32, 0.38] {
                self.cuboid_mat(
                    vf,
                    vec3(side, 0.74, 1.14),
                    vec3(0.15, 0.075, 0.04),
                    0xdc2e24,
                    MAT_EMISSIVE,
                    1.0,
                    0.15,
                );
            }
        }
    }

    /// Render `gunfight-sim` articulated combatants, glowing ballistic tracers, and smoke.
    pub fn combatants(
        &mut self,
        smoke_out: &mut Mesh,
        combat: &CombatWorld,
        sector: &SectorFrame,
        hide_player: bool,
    ) {
        let player_id = combat.player;
        for (pid, person) in combat.people.iter() {
            if hide_player && Some(pid) == player_id {
                continue;
            }
            let is_player = Some(pid) == player_id;
            // High-contrast readable tactical silhouettes against the floodlit concrete courtyard
            let (uniform, vest, helmet, pants) = if is_player {
                (0x45523d, 0x6d654d, 0x3f4a39, 0x3b4236)
            } else {
                (0x2e353a, 0x7a725e, 0x30373c, 0x282d32)
            };
            let skin = 0xb88668;
            let to_world_rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);

            for part in Part::ALL {
                let p_aff = person.rig.part(part);
                let sim_pos = p_aff.translation.into();
                let w_pos = sector.sim_to_world_pos(sim_pos).as_vec3();
                let (_, sim_rot, _) = p_aff.to_scale_rotation_translation();
                let frame = Affine3A::from_rotation_translation(to_world_rot * sim_rot, w_pos);
                let mut layer = |c: Vec3, sz: Vec3, col: u32, mat: u32| {
                    self.cuboid_mat(frame, c, sz, col, mat, 0.92, 0.76);
                };
                match part {
                    Part::Head => {
                        layer(vec3(0.0, 0.0, -0.01), vec3(0.18, 0.17, 0.20), skin, MAT_FABRIC);
                        layer(vec3(0.0, 0.0, 0.045), vec3(0.22, 0.22, 0.15), helmet, MAT_METAL);
                        // Dark tactical goggles / visor across brow
                        layer(vec3(0.085, 0.0, 0.015), vec3(0.05, 0.16, 0.055), 0x171b1e, MAT_METAL);
                    }
                    Part::Torso => {
                        layer(Vec3::ZERO, vec3(0.25, 0.42, 0.50), uniform, MAT_FABRIC);
                        layer(vec3(0.015, 0.0, 0.02), vec3(0.30, 0.36, 0.38), vest, MAT_FABRIC);
                        // Subtle shoulder pads for strong human silhouette
                        layer(vec3(0.0, 0.21, 0.16), vec3(0.16, 0.09, 0.12), uniform, MAT_FABRIC);
                        layer(vec3(0.0, -0.21, 0.16), vec3(0.16, 0.09, 0.12), uniform, MAT_FABRIC);
                    }
                    Part::Pelvis => layer(Vec3::ZERO, vec3(0.25, 0.36, 0.19), pants, MAT_FABRIC),
                    Part::UpperArmL | Part::UpperArmR | Part::ForearmL | Part::ForearmR => {
                        layer(Vec3::ZERO, vec3(0.13, 0.13, 0.31), uniform, MAT_FABRIC);
                    }
                    Part::HandL | Part::HandR => {
                        layer(Vec3::ZERO, vec3(0.085, 0.08, 0.12), 0x26282a, MAT_FABRIC);
                    }
                    Part::ThighL | Part::ThighR | Part::ShinL | Part::ShinR => {
                        layer(Vec3::ZERO, vec3(0.15, 0.145, 0.45), pants, MAT_FABRIC);
                    }
                    Part::FootL | Part::FootR => {
                        layer(Vec3::ZERO, vec3(0.26, 0.13, 0.14), 0x1d1a18, MAT_METAL);
                    }
                }
            }

            if let Some(held) = &person.held {
                let gun_w = sector
                    .sim_to_world_pos(held.at.translation.into())
                    .as_vec3();
                let dir_w = sector
                    .sim_to_world_dir(vec3(person.facing.cos(), person.facing.sin(), 0.0))
                    .normalize_or(Vec3::NEG_Z);
                let rot = Quat::from_rotation_arc(Vec3::NEG_Z, dir_w);
                let frame = Affine3A::from_rotation_translation(rot, gun_w);
                self.cuboid_mat(frame, Vec3::ZERO, vec3(0.048, 0.075, 0.76), 0x1c2023, MAT_METAL, 0.9, 0.38);
            }
        }

        // Crisp glowing ballistic tracers
        for r in &combat.rounds {
            let pos = sector.sim_to_world_pos(r.at).as_vec3();
            let spd = r.velocity.length();
            let dir = sector
                .sim_to_world_dir(r.velocity)
                .normalize_or(Vec3::NEG_Z);
            let len = (spd * 0.0045).clamp(0.42, 3.2);
            let rot = Quat::from_rotation_arc(Vec3::Z, dir);
            let frame = Affine3A::from_rotation_translation(rot, pos - dir * (len * 0.45));
            self.cuboid_mat(
                frame,
                Vec3::ZERO,
                vec3(0.024, 0.024, len),
                0xffc462,
                MAT_EMISSIVE,
                1.0,
                0.1,
            );
        }

        for s in &combat.smokes {
            let p = sector.sim_to_world_pos(s.at).as_vec3();
            let rad = s.active_radius(combat.steps, 0.0).max(1.2);
            smoke_out.block_mat(p, Vec3::splat(rad * 1.4), 0x9aa4ac, MAT_SMOKE, 0.9, 0.95);
        }
    }

    /// Proportioned, sleek 1st-person tactical carbine viewmodel with low-profile
    /// reflex optic, glowing red dot reticle, and compact star muzzle flash.
    pub fn viewmodel(&mut self, eye_pos: Vec3, eye_rot: Quat, ads: f32, recoil: f32, flash: f32) {
        let hip = vec3(0.19, -0.175, -0.44);
        let aim = vec3(0.0, -0.068, -0.33);
        let local = hip.lerp(aim, ads) + vec3(0.0, recoil * 0.015, recoil * 0.085);
        let rot = eye_rot * Quat::from_rotation_x(recoil * 0.16);
        let frame = Affine3A::from_rotation_translation(rot, eye_pos + eye_rot * local);

        let receiver = 0x202428;
        let polymer = 0x2d3236;
        let barrel = 0x16191c;
        let bolt = 0x52483a;

        // Upper & lower receiver
        self.cuboid_mat(frame, vec3(0.0, 0.008, -0.02), vec3(0.038, 0.052, 0.22), receiver, MAT_METAL, 0.95, 0.34);
        self.cuboid_mat(frame, vec3(0.0, -0.022, -0.03), vec3(0.034, 0.032, 0.18), polymer, MAT_METAL, 0.92, 0.55);
        // Subtle bronze ejection port / bolt carrier accent on right side
        self.cuboid_mat(frame, vec3(0.018, 0.014, -0.04), vec3(0.006, 0.016, 0.068), bolt, MAT_METAL, 0.95, 0.28);
        // Stock tube behind receiver
        self.cuboid_mat(frame, vec3(0.0, 0.004, 0.16), vec3(0.030, 0.036, 0.16), polymer, MAT_METAL, 0.9, 0.58);
        // Slim free-float M-LOK rail handguard
        self.cuboid_mat(frame, vec3(0.0, 0.012, -0.25), vec3(0.040, 0.044, 0.24), polymer, MAT_METAL, 0.95, 0.48);
        // Top Picatinny rail spine
        self.cuboid_mat(frame, vec3(0.0, 0.037, -0.14), vec3(0.022, 0.008, 0.42), receiver, MAT_METAL, 0.98, 0.32);
        // Tapered barrel + ribbed muzzle flash hider
        self.cuboid_mat(frame, vec3(0.0, 0.012, -0.45), vec3(0.017, 0.017, 0.18), barrel, MAT_METAL, 0.95, 0.26);
        self.cuboid_mat(frame, vec3(0.0, 0.012, -0.555), vec3(0.022, 0.022, 0.045), barrel, MAT_METAL, 0.96, 0.24);
        // Curved 30-rd magazine & angled foregrip
        self.cuboid_mat(frame, vec3(0.0, -0.088, -0.09), vec3(0.024, 0.125, 0.054), polymer, MAT_METAL, 0.88, 0.62);
        self.cuboid_mat(frame, vec3(0.0, -0.024, -0.26), vec3(0.024, 0.034, 0.075), polymer, MAT_METAL, 0.88, 0.60);
        // Pistol grip
        self.cuboid_mat(frame, vec3(0.0, -0.068, 0.048), vec3(0.028, 0.088, 0.036), polymer, MAT_METAL, 0.86, 0.62);

        // Low-profile open-frame reflex optic housing (left/right walls + top hood, open center!)
        self.cuboid_mat(frame, vec3(0.0, 0.046, -0.01), vec3(0.034, 0.010, 0.062), receiver, MAT_METAL, 0.96, 0.32);
        self.cuboid_mat(frame, vec3(-0.016, 0.068, -0.01), vec3(0.006, 0.036, 0.056), receiver, MAT_METAL, 0.96, 0.32);
        self.cuboid_mat(frame, vec3(0.016, 0.068, -0.01), vec3(0.006, 0.036, 0.056), receiver, MAT_METAL, 0.96, 0.32);
        self.cuboid_mat(frame, vec3(0.0, 0.086, -0.01), vec3(0.036, 0.006, 0.056), receiver, MAT_METAL, 0.98, 0.32);
        // Crisp glowing red reflex dot reticle suspended inside the optic window
        self.cuboid_mat(
            frame,
            vec3(0.0, 0.068, -0.01),
            vec3(0.0032, 0.0032, 0.0032),
            0xff3224,
            MAT_EMISSIVE,
            1.0,
            0.1,
        );

        // Compact 3-vane star muzzle flash (crisp HDR burst, never a blocky cube!)
        if flash > 0.22 {
            let s = 0.045 + flash * 0.095;
            let tip = vec3(0.0, 0.012, -0.595 - s * 0.25);
            self.cuboid_mat(frame, tip, vec3(s * 1.45, s * 0.16, s * 0.16), 0xffe49e, MAT_EMISSIVE, 1.0, 0.1);
            self.cuboid_mat(frame, tip, vec3(s * 0.16, s * 1.45, s * 0.16), 0xffd274, MAT_EMISSIVE, 1.0, 0.1);
            self.cuboid_mat(frame, tip + vec3(0.0, 0.0, -s * 0.35), vec3(s * 0.24, s * 0.24, s * 1.35), 0xffbb54, MAT_EMISSIVE, 1.0, 0.1);
        }
    }
}
