//! Unified 3D triangle mesh builder bridging:
//! - `world::alpine` mountain valley + graded highway + conifers
//! - `voxphys` destructible masonry/doors/rubble (brick-accelerated face-culled mesher)
//! - `vehicles::Look` live soft-body deforming vehicle & ragdoll meshes from `xpbd::Sim`
//! - `gunfight-sim` articulated combatants, rounds/tracers, smokes and 1st-person viewmodel

use crate::bridge::{SectorFrame, TerrainField};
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

pub const PIGMENT_SKY: u32 = 0x000000;
pub const PIGMENT_GRASS: u32 = 0x566941;
pub const PIGMENT_ROAD: u32 = 0x3b3d3f;
pub const PIGMENT_GLASS: u32 = 0x7a969c;
pub const PIGMENT_SMOKE: u32 = 0xcfd5d8;
pub const PIGMENT_TRACER: u32 = 0xffbb52;
pub const PIGMENT_FLASH: u32 = 0xffe488;

/// Per-vertex binding to up to 3 nearest live XPBD chassis nodes recorded at
/// `Vehicle::spawn` time so `Look::Skinned` body panels deform smoothly with
/// BeamNG crumple zones without drifting from the vehicle frame.
#[derive(Clone, Copy)]
struct SkinVert {
    nodes: [usize; 3],
    weights: [f32; 3],
    local: [Vec3; 3],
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
    /// Must be called immediately after `Vehicle::spawn` (while nodes sit at the
    /// exact spawn coordinates used to place `Look::Skinned` meshes).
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
                // Pick the 3 nearest chassis nodes at spawn and bind in each node's local frame
                let mut ranked: Vec<(usize, f32)> = rest
                    .iter()
                    .enumerate()
                    .map(|(i, &(rp, _))| (i, v.p.distance_squared(rp)))
                    .collect();
                ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
                let mut n_idx = [0usize; 3];
                let mut w_raw = [0.0f32; 3];
                let mut local = [Vec3::ZERO; 3];
                let mut w_sum = 0.0f32;
                for (slot, ((ni_out, w_out), loc_out)) in n_idx
                    .iter_mut()
                    .zip(w_raw.iter_mut())
                    .zip(local.iter_mut())
                    .enumerate()
                {
                    if let Some(&(ni, d2)) = ranked.get(slot)
                        && let Some(&(rp, rr)) = rest.get(ni)
                    {
                        let w = 1.0 / (d2 + 0.04);
                        *ni_out = ni;
                        *w_out = w;
                        *loc_out = rr.inverse() * (v.p - rp);
                        w_sum += w;
                    }
                }
                let inv = if w_sum > 1e-6 { 1.0 / w_sum } else { 1.0 };
                let [w0, w1, w2] = w_raw;
                verts.push(SkinVert {
                    nodes: n_idx,
                    weights: [w0 * inv, w1 * inv, w2 * inv],
                    local,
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
pub struct Mesh(pub Vec<[f32; 4]>);

impl Mesh {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, colour: u32) {
        let code = colour as f32;
        self.0.push([a.x, a.y, a.z, code]);
        self.0.push([b.x, b.y, b.z, code]);
        self.0.push([c.x, c.y, c.z, code]);
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, colour: u32) {
        self.tri(a, b, c, colour);
        self.tri(a, c, d, colour);
    }

    pub fn cuboid(&mut self, frame: Affine3A, center: Vec3, size: Vec3, colour: u32) {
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

        self.quad(c001, c101, c111, c011, colour);
        self.quad(c100, c000, c010, c110, colour);
        self.quad(c101, c100, c110, c111, colour);
        self.quad(c000, c001, c011, c010, colour);
        self.quad(c011, c111, c110, c010, colour);
        self.quad(c000, c100, c101, c001, colour);
    }

    pub fn block(&mut self, center: Vec3, size: Vec3, colour: u32) {
        self.cuboid(Affine3A::IDENTITY, center, size, colour);
    }

    fn conifer(&mut self, base: Vec3, h: f32) {
        self.block(
            base + Vec3::Y * (h * 0.24),
            vec3(h * 0.055, h * 0.48, h * 0.055),
            0x4b3828,
        );
        for tier in 0..3u32 {
            let tf = tier as f32;
            let r = h * (0.28 - tf * 0.065);
            let y0 = base.y + h * (0.22 + tf * 0.23);
            let peak = vec3(base.x, y0 + h * (0.38 - tf * 0.04), base.z);
            let col = 0x203727 + tier * 0x050904;
            for i in 0..7 {
                let a0 = i as f32 * std::f32::consts::TAU / 7.0;
                let a1 = (i + 1) as f32 * std::f32::consts::TAU / 7.0;
                let p0 = vec3(base.x + a0.cos() * r, y0, base.z + a0.sin() * r);
                let p1 = vec3(base.x + a1.cos() * r, y0, base.z + a1.sin() * r);
                self.tri(peak, p0, p1, col);
            }
        }
    }

    /// Static terrain mesh from `TerrainField` (`world::alpine` + graded highway + conifers).
    pub fn terrain(tf: &TerrainField) -> Self {
        let mut m = Self::default();
        m.block(Vec3::ZERO, Vec3::splat(1600.0), PIGMENT_SKY);

        let coord = |i: i32| -> f32 {
            let a = i.abs() as f32;
            let v = if a <= 42.0 {
                a * 3.5
            } else {
                42.0 * 3.5 + (a - 42.0) * 10.0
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
                let col = if TerrainField::is_road(cx, cz) {
                    PIGMENT_ROAD
                } else {
                    PIGMENT_GRASS
                };
                let p00 = vec3(x0, tf.height_f32(x0, z0), z0);
                let p10 = vec3(x1, tf.height_f32(x1, z0), z0);
                let p11 = vec3(x1, tf.height_f32(x1, z1), z1);
                let p01 = vec3(x0, tf.height_f32(x0, z1), z1);
                m.quad(p00, p10, p11, p01, col);
            }
        }

        // Pull real alpine conifers from `world::alpine::world::Terrain::trees_in`
        let mut trees = Vec::new();
        tf.alpine.trees_in(
            Vec2::new(-160.0, -140.0),
            Vec2::new(160.0, 160.0),
            &mut trees,
        );
        for t in trees.iter().take(360) {
            let x = t.pos.x;
            let z = t.pos.z;
            if x * x + z * z < 44.0 * 44.0 || TerrainField::is_road(x, z) {
                continue;
            }
            if (x - TerrainField::road_x(z)).abs() < 11.0 && (20.0..=145.0).contains(&z) {
                continue;
            }
            let h = t.height.clamp(6.0, 15.0);
            m.conifer(vec3(x, tf.height_f32(x, z) - 0.35, z), h);
        }

        // Road-edge guard posts along the south approach highway for speed sensation
        for step in 0..16 {
            let z = 34.0 + step as f32 * 5.8;
            let rx = TerrainField::road_x(z);
            for side in [-1.0f32, 1.0] {
                let px = rx + side * 4.8;
                let py = tf.height_f32(px, z);
                m.block(vec3(px, py + 0.45, z), vec3(0.16, 0.9, 0.16), 0xded9c8);
            }
        }

        m
    }

    fn voxel_rgb(combat: &CombatWorld, v: Voxel) -> (u32, bool) {
        let mats = combat.physics.materials();
        if let Some(look) = combat.content.material_look(mats, v.material) {
            if look.clear {
                return (PIGMENT_GLASS, true);
            }
            let [r, g, b] = look
                .tones
                .get(v.tone as usize)
                .or_else(|| look.tones.first())
                .copied()
                .unwrap_or([138, 134, 124]);
            let hex = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            return (hex, false);
        }
        (0x8a867c, false)
    }

    /// Brick-accelerated face-culled mesher for `gunfight-sim`'s live `voxphys` scene!
    /// Uniform interior bricks skip in O(1); partial/breached bricks mesh at 2x2x2
    /// sub-brick resolution (~6.25 cm) so bullet holes, doors, and vehicle breaches
    /// look razor-sharp while keeping triangle count blazingly fast.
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
            // Skip flat underground foundation slabs below z = 0 (already drawn by terrain)
            if bk.z < 0 {
                continue;
            }
            let origin = bk.as_vec3() * bsize;

            if let Some(uni) = reader.uniform() {
                let (col, is_clear) = Self::voxel_rgb(combat, uni);
                let target: &mut Mesh = if is_clear {
                    &mut *glass_out
                } else {
                    &mut *self
                };
                // Emit only exposed brick faces against the 6 neighboring bricks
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
                for (dn, corners) in dirs {
                    if obj.brick_filled(bk + dn) {
                        continue;
                    }
                    let [a, b, c, d] = corners.map(|k| to_world(origin + k * bsize));
                    target.quad(a, b, c, d, col);
                }
                continue;
            }

            // Partial/breached brick: evaluate 4x4x4 sub-cells (2x2x2 voxels each = 6.25 cm)
            let mut grid = [None::<Voxel>; 64];
            for sx in 0..4usize {
                for sy in 0..4usize {
                    for sz in 0..4usize {
                        let mut found = None;
                        'cell: for dx in 0..2 {
                            for dy in 0..2 {
                                for dz in 0..2 {
                                    let vx = sx * 2 + dx;
                                    let vy = sy * 2 + dy;
                                    let vz = sz * 2 + dz;
                                    let idx = vx + vy * 8 + vz * 64;
                                    if let Some(v) = reader.get(idx) {
                                        found = Some(v);
                                        break 'cell;
                                    }
                                }
                            }
                        }
                        if let Some(slot) = grid.get_mut(sx + sy * 4 + sz * 16) {
                            *slot = found;
                        }
                    }
                }
            }

            let cell_m = vm * 2.0;
            let sample = |x: i32, y: i32, z: i32| -> bool {
                if (0..4).contains(&x) && (0..4).contains(&y) && (0..4).contains(&z) {
                    return grid
                        .get((x + y * 4 + z * 16) as usize)
                        .and_then(|v| *v)
                        .is_some();
                }
                let wp = bk * BRICK + IVec3::new(x * 2, y * 2, z * 2);
                obj.get(wp).is_some()
            };

            for sx in 0..4i32 {
                for sy in 0..4i32 {
                    for sz in 0..4i32 {
                        let Some(vox) = grid.get((sx + sy * 4 + sz * 16) as usize).and_then(|v| *v)
                        else {
                            continue;
                        };
                        let (col, is_clear) = Self::voxel_rgb(combat, vox);
                        let target: &mut Mesh = if is_clear {
                            &mut *glass_out
                        } else {
                            &mut *self
                        };
                        let base = origin + vec3(sx as f32, sy as f32, sz as f32) * cell_m;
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
                            target.quad(a, b, c, d, col);
                        }
                    }
                }
            }
        }
    }

    fn emit_painted_mesh(
        &mut self,
        mesh: &vehicles::Mesh,
        xform: impl Fn(usize, &Painted) -> Vec3,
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
            let [r, g, b, _] = v0.colour;
            let hex = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            self.tri(
                xform(*i0 as usize, v0),
                xform(*i1 as usize, v1),
                xform(*i2 as usize, v2),
                hex,
            );
        }
    }

    /// Render the live soft-body deforming `vehicles::Vehicle` directly from `xpbd::Sim`!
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
                    self.emit_painted_mesh(mesh, |_, v| at + rot * v.p);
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
                            return v.p;
                        };
                        let mut acc = Vec3::ZERO;
                        let mut w_tot = 0.0f32;
                        for ((&ni, &w), &loc) in
                            sv.nodes.iter().zip(sv.weights.iter()).zip(sv.local.iter())
                        {
                            if w > 0.0
                                && let Some(Some((lp, lr))) = live.get(ni)
                            {
                                acc += (*lp + *lr * loc) * w;
                                w_tot += w;
                            }
                        }
                        if w_tot > 1e-5 { acc / w_tot } else { v.p }
                    });
                }
                Look::Rods {
                    beams,
                    radius,
                    colour,
                } => {
                    let [r, g, b, _] = *colour;
                    let base_hex = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                    for &bid in beams {
                        let Some(beam) = sim.beam(bid) else { continue };
                        let (ba, bb) = beam.bodies();
                        let (Some(a), Some(c)) = (sim.body(ba), sim.body(bb)) else {
                            continue;
                        };
                        let (la, lb) = beam.anchors();
                        let pa = (a.position + a.rotation * la).as_vec3();
                        let pb = (c.position + c.rotation * lb).as_vec3();
                        let seg = pb - pa;
                        let len = seg.length();
                        if len < 1e-4 {
                            continue;
                        }
                        let dir = seg / len;
                        let rot = Quat::from_rotation_arc(Vec3::Z, dir);
                        let frame = Affine3A::from_rotation_translation(rot, 0.5 * (pa + pb));
                        // Visibly highlight plastically bent crumple-zone tubes in warm steel!
                        let col = if beam.plastic_strain().abs() > 0.015 {
                            0xc86432
                        } else {
                            base_hex
                        };
                        let d = (*radius * 2.1).max(0.035);
                        self.cuboid(frame, Vec3::ZERO, vec3(d, d, len), col);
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
                        posed.get(idx).map_or(v.p, |(p, _)| *p)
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
                    self.emit_painted_mesh(mesh, |idx, v| posed.get(idx).map_or(v.p, |(p, _)| *p));
                }
                Look::Chain(_) => {}
            }
        }
    }

    /// Render `gunfight-sim` articulated combatants, flying ballistic rounds/shrapnel, and smoke clouds.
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
            let (uniform, vest, helmet, pants) = if is_player {
                (0x4b593e, 0x6f6448, 0x525d42, 0x454e39)
            } else {
                (0x3a3f3c, 0x2c2f2c, 0x2c3330, 0x333634)
            };
            let skin = 0xd29772;
            let to_world_rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);

            for part in Part::ALL {
                let p_aff = person.rig.part(part);
                let sim_pos = p_aff.translation.into();
                let w_pos = sector.sim_to_world_pos(sim_pos).as_vec3();
                let (_, sim_rot, _) = p_aff.to_scale_rotation_translation();
                let frame = Affine3A::from_rotation_translation(to_world_rot * sim_rot, w_pos);
                let mut layer = |c: Vec3, sz: Vec3, col: u32| self.cuboid(frame, c, sz, col);
                match part {
                    Part::Head => {
                        layer(vec3(0.0, 0.0, -0.01), vec3(0.18, 0.17, 0.20), skin);
                        layer(vec3(-0.01, 0.0, 0.05), vec3(0.225, 0.215, 0.135), helmet);
                    }
                    Part::Torso => {
                        layer(Vec3::ZERO, vec3(0.25, 0.40, 0.50), uniform);
                        layer(vec3(0.01, 0.0, 0.02), vec3(0.31, 0.36, 0.38), vest);
                    }
                    Part::Pelvis => layer(Vec3::ZERO, vec3(0.25, 0.36, 0.19), pants),
                    Part::UpperArmL | Part::UpperArmR | Part::ForearmL | Part::ForearmR => {
                        layer(Vec3::ZERO, vec3(0.135, 0.135, 0.31), uniform);
                    }
                    Part::HandL | Part::HandR => {
                        layer(Vec3::ZERO, vec3(0.09, 0.08, 0.13), 0x35322c);
                    }
                    Part::ThighL | Part::ThighR | Part::ShinL | Part::ShinR => {
                        layer(Vec3::ZERO, vec3(0.155, 0.145, 0.45), pants);
                    }
                    Part::FootL | Part::FootR => {
                        layer(Vec3::ZERO, vec3(0.27, 0.135, 0.14), 0x2d241e);
                    }
                }
            }

            // Held firearm silhouette
            if let Some(held) = &person.held {
                let gun_w = sector
                    .sim_to_world_pos(held.at.translation.into())
                    .as_vec3();
                let dir_w = sector
                    .sim_to_world_dir(vec3(person.facing.cos(), person.facing.sin(), 0.0))
                    .normalize_or(Vec3::NEG_Z);
                let rot = Quat::from_rotation_arc(Vec3::NEG_Z, dir_w);
                let frame = Affine3A::from_rotation_translation(rot, gun_w);
                self.cuboid(frame, Vec3::ZERO, vec3(0.055, 0.085, 0.78), 0x242729);
            }
        }

        // Real flying `gunfight-sim` ballistic rounds, tracers & Mott-Gurney fragments!
        for r in &combat.rounds {
            let pos = sector.sim_to_world_pos(r.at).as_vec3();
            let spd = r.velocity.length();
            let dir = sector
                .sim_to_world_dir(r.velocity)
                .normalize_or(Vec3::NEG_Z);
            let len = (spd * 0.0055).clamp(0.45, 3.8);
            let rot = Quat::from_rotation_arc(Vec3::Z, dir);
            let frame = Affine3A::from_rotation_translation(rot, pos - dir * (len * 0.4));
            self.cuboid(frame, Vec3::ZERO, vec3(0.045, 0.045, len), PIGMENT_TRACER);
        }

        // Active `gunfight-sim` smoke clouds
        for s in &combat.smokes {
            let p = sector.sim_to_world_pos(s.at).as_vec3();
            let rad = s.active_radius(combat.steps, 0.0).max(1.2);
            smoke_out.block(p, Vec3::splat(rad * 1.4), PIGMENT_SMOKE);
        }
    }

    /// Detailed 1st-person carbine viewmodel when dismounted on foot.
    pub fn viewmodel(&mut self, eye_pos: Vec3, eye_rot: Quat, ads: f32, recoil: f32, flash: f32) {
        let hip = vec3(0.18, -0.18, -0.42);
        let aim = vec3(0.0, -0.105, -0.32);
        let local = hip.lerp(aim, ads) + vec3(0.0, 0.0, recoil * 0.12);
        let rot = eye_rot * Quat::from_rotation_x(recoil * 0.28);
        let frame = Affine3A::from_rotation_translation(rot, eye_pos + eye_rot * local);

        let dark = 0x282b2d;
        let tan = 0x7c6f54;
        self.cuboid(frame, vec3(0.0, 0.0, 0.0), vec3(0.052, 0.078, 0.26), dark);
        self.cuboid(
            frame,
            vec3(0.0, 0.004, -0.25),
            vec3(0.056, 0.062, 0.25),
            tan,
        );
        self.cuboid(
            frame,
            vec3(0.0, 0.006, -0.46),
            vec3(0.022, 0.022, 0.22),
            0x1d2022,
        );
        self.cuboid(
            frame,
            vec3(0.0, -0.092, -0.06),
            vec3(0.032, 0.15, 0.064),
            tan,
        );
        self.cuboid(
            frame,
            vec3(0.0, 0.058, 0.01),
            vec3(0.042, 0.042, 0.14),
            dark,
        );
        self.cuboid(
            frame,
            vec3(0.0, 0.084, 0.01),
            vec3(0.014, 0.012, 0.08),
            0xd43b24,
        );
        if flash > 0.15 {
            let tip = frame.transform_point3(vec3(0.0, 0.006, -0.60));
            self.block(tip, Vec3::splat(0.11 + flash * 0.12), PIGMENT_FLASH);
        }
    }
}
