//! The Narrow Waist: bridges `world` (alpine terrain), `xpbd` + `vehicles`
//! (300 Hz soft-body f64 Y-up), `surf` (CS:S/Source FPS movement), `voxphys` +
//! `gunfight-sim` (local destructible f32 Z-up combat bubble) and Dijkstra RF
//! comms topology (`RadioNet`).

use glam::{DQuat, DVec3, Quat, Vec2, Vec3, vec3};
use gunfight_sim::World as CombatWorld;
use surf::body::{Solid, Trace, metres, units};
use vehicles::{Grip, Ground};
use voxphys::Owner;
use world::alpine::world::Terrain as AlpineTerrain;
use xpbd::{BodyId, DVec3 as XDVec3, Material as XpbdMat, Sim, Terrain as XpbdTerrain};

/// Single source of truth for `f64 Y-up (world / xpbd / vehicles / surf / view)`
/// <-> `local f32 Z-up (voxphys / gunfight-sim)`.
///
/// Chirality-preserving +90 deg rotation around +X:
///   world `(x, y, z)` -> sim `(x - ox, -(z - oz), y - oy)`
///   sim   `(sx, sy, sz)` -> world `(sx + ox, sz + oy, -sy + oz)`
#[derive(Clone, Copy, Debug)]
pub struct SectorFrame {
    /// World Y-up anchor corresponding to sim `(0, 0, 0)`.
    pub origin_world: DVec3,
    /// Horizontal offset inside gunfight-sim so the compound centers on world `(0, 0, 0)`.
    pub sim_center_xy: Vec2,
}

impl SectorFrame {
    pub fn centered_on(sim_center_xy: Vec2) -> Self {
        Self {
            origin_world: DVec3::ZERO,
            sim_center_xy,
        }
    }

    pub fn world_to_sim_pos(&self, w: DVec3) -> Vec3 {
        let rel = w - self.origin_world;
        vec3(
            rel.x as f32 + self.sim_center_xy.x,
            -(rel.z as f32) + self.sim_center_xy.y,
            rel.y as f32,
        )
    }

    pub fn sim_to_world_pos(&self, s: Vec3) -> DVec3 {
        let cx = (s.x - self.sim_center_xy.x) as f64;
        let cy = (s.y - self.sim_center_xy.y) as f64;
        DVec3::new(
            self.origin_world.x + cx,
            self.origin_world.y + s.z as f64,
            self.origin_world.z - cy,
        )
    }

    pub fn world_to_sim_dir(&self, d: Vec3) -> Vec3 {
        vec3(d.x, -d.z, d.y)
    }

    pub fn sim_to_world_dir(&self, d: Vec3) -> Vec3 {
        vec3(d.x, d.z, -d.y)
    }

    pub fn sim_to_world_rot(&self, q: Quat) -> Quat {
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) * q
    }

    pub fn yaw_to_sim_facing(&self, yaw_yup: f32) -> f32 {
        std::f32::consts::FRAC_PI_2 - yaw_yup
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Unified multi-km alpine valley terrain (`world::alpine::world::Terrain`) with
/// a graded plateau at `y = 0.0` for the destructible `gunfight-sim` compound and
/// a graded approach highway descending from the south ridge.
pub struct TerrainField {
    pub alpine: AlpineTerrain,
    base_elev: f32,
}

impl TerrainField {
    pub fn new(seed: u32) -> Self {
        let alpine = AlpineTerrain::new(seed);
        let base_elev = alpine.height(0.0, 0.0);
        Self { alpine, base_elev }
    }

    /// Center X of the south approach highway as a function of Z.
    pub fn road_x(z: f32) -> f32 {
        if z < 20.0 {
            0.0
        } else {
            5.5 * ((z - 20.0) * 0.042).sin()
        }
    }

    /// True if `(x, z)` lies on the graded tarmac approach highway or compound apron.
    pub fn is_road(x: f32, z: f32) -> bool {
        if (14.0..=145.0).contains(&z) && (x - Self::road_x(z)).abs() < 4.4 {
            return true;
        }
        // East-west highway across the valley south of the compound
        let ew_z = 36.0 + 3.0 * (x * 0.025).sin();
        (z - ew_z).abs() < 4.0 && x.abs() < 160.0
    }

    /// Continuous ground elevation in metres (`+Y up`).
    pub fn height_f32(&self, x: f32, z: f32) -> f32 {
        let dist = (x * x + z * z).sqrt();
        // Flat graded plateau over the destructible gunfight-sim compound
        let plateau = smooth(32.0, 56.0, dist);
        if plateau <= 1e-4 {
            return 0.0;
        }

        // Underlying real `world::alpine` ridge relief, damped gently near the valley
        let raw_alpine = (self.alpine.height(x * 0.35, z * 0.35) - self.base_elev) * 0.22;
        let south_ridge =
            12.5 * smooth(42.0, 118.0, z) * (1.0 - 0.35 * smooth(45.0, 120.0, x.abs()));
        let north_peak = 26.0 * smooth(-36.0, -140.0, z);
        let flank_walls = 14.0 * smooth(48.0, 130.0, x.abs());

        let natural = (south_ridge + north_peak + flank_walls + raw_alpine * 0.55).max(0.0);

        // Smoothly grade the approach road so the soft-body buggy accelerates cleanly down into town
        if (22.0..=155.0).contains(&z) {
            let rx = Self::road_x(z);
            let road_blend = 1.0 - smooth(4.0, 10.5, (x - rx).abs());
            let road_y = 11.2 * smooth(36.0, 116.0, z);
            return (natural * (1.0 - road_blend) + road_y * road_blend) * plateau;
        }
        natural * plateau
    }

    pub fn normal_f32(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.25;
        let dx = self.height_f32(x + e, z) - self.height_f32(x - e, z);
        let dz = self.height_f32(x, z + e) - self.height_f32(x, z - e);
        vec3(-dx, 2.0 * e, -dz).normalize_or(Vec3::Y)
    }
}

impl XpbdTerrain for TerrainField {
    fn height(&self, at: XDVec3) -> f64 {
        self.height_f32(at.x as f32, at.z as f32) as f64
    }

    fn material(&self, at: XDVec3) -> XpbdMat {
        if Self::is_road(at.x as f32, at.z as f32) {
            XpbdMat::new(1.05, 0.92, 0.05)
        } else {
            XpbdMat::new(0.88, 0.78, 0.08)
        }
    }
}

impl Ground for TerrainField {
    fn grip(&self, x: f64, z: f64) -> Grip {
        let (xf, zf) = (x as f32, z as f32);
        if Self::is_road(xf, zf) {
            Grip {
                grip: 1.12,
                firmness: 1.25,
                rolling: 0.016,
            }
        } else if xf * xf + zf * zf < 42.0 * 42.0 {
            Grip::FIRM
        } else {
            // Alpine dirt / gravel slope
            Grip {
                grip: 0.84,
                firmness: 0.75,
                rolling: 0.042,
            }
        }
    }
}

/// Unified `surf::body::Solid` trace adapter: lets Counter-Strike/Source movement
/// (`engine/surf`) walk, sprint, crouch-jump, and air-strafe seamlessly across
/// `TerrainField`, `gunfight-sim`'s destructible `voxphys` masonry, and parked vehicles.
pub struct MilsimSolid<'a> {
    pub terrain: &'a TerrainField,
    pub frame: SectorFrame,
    pub combat: &'a CombatWorld,
    pub vehicle_box: Option<(Vec3, Vec3)>,
}

impl Solid for MilsimSolid<'_> {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        let a_m = metres(a);
        let d_m = metres(delta);
        let mins_m = metres(mins);
        let maxs_m = metres(maxs);
        let end = a + delta;
        let mut best = Trace::clear(end);

        // 1. Continuous terrain heightfield sweep (hull bottom = y + mins.y)
        let steps = 6usize;
        let foot_offset = mins_m.y;
        let mut prev_t = 0.0f32;
        let start_gy = self.terrain.height_f32(a_m.x, a_m.z);
        if a_m.y + foot_offset < start_gy - 0.04 {
            let n = self.terrain.normal_f32(a_m.x, a_m.z);
            best = best.nearer(Trace {
                fraction: 0.0,
                end: units(vec3(a_m.x, start_gy - foot_offset + 0.004, a_m.z)),
                normal: n,
                start_solid: true,
                all_solid: false,
            });
        } else {
            for s in 1..=steps {
                let t = s as f32 / steps as f32;
                let p = a_m + d_m * t;
                let gy = self.terrain.height_f32(p.x, p.z);
                if p.y + foot_offset <= gy {
                    // Refine exact impact fraction in [prev_t, t]
                    let mut lo = prev_t;
                    let mut hi = t;
                    for _ in 0..7 {
                        let mid = 0.5 * (lo + hi);
                        let mp = a_m + d_m * mid;
                        if mp.y + foot_offset > self.terrain.height_f32(mp.x, mp.z) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let frac = (lo - 0.002).clamp(0.0, 1.0);
                    let hp = a_m + d_m * frac;
                    let n = self.terrain.normal_f32(hp.x, hp.z);
                    best = best.nearer(Trace {
                        fraction: frac,
                        end: a + delta * frac,
                        normal: n,
                        start_solid: false,
                        all_solid: false,
                    });
                    break;
                }
                prev_t = t;
            }
        }

        // 2. Live destructible `voxphys` structures (walls, doors, breached holes!)
        let len_m = d_m.length();
        if len_m > 1e-5 {
            let dir_m = d_m / len_m;
            let dir_sim = self.frame.world_to_sim_dir(dir_m).normalize_or(Vec3::X);
            let rx = (maxs_m.x - mins_m.x) * 0.44;
            let rz = (maxs_m.z - mins_m.z) * 0.44;
            let mid_y = 0.5 * (mins_m.y + maxs_m.y);
            let hi_y = maxs_m.y - 0.14;
            let lo_y = mins_m.y + 0.46; // allow stepping up low rubble/curbs

            let sample_offsets = [
                vec3(0.0, lo_y, 0.0),
                vec3(0.0, mid_y, 0.0),
                vec3(0.0, hi_y, 0.0),
                vec3(rx, mid_y, 0.0),
                vec3(-rx, mid_y, 0.0),
                vec3(0.0, mid_y, rz),
                vec3(0.0, mid_y, -rz),
            ];
            let scene = self.combat.physics.scene();
            for off in sample_offsets {
                let ray_o_w = a_m + off;
                let ray_o_sim = self.frame.world_to_sim_pos(ray_o_w.as_dvec3());
                if let Some(hit) = scene.first(
                    (ray_o_sim, dir_sim, len_m + 0.03),
                    |o| o == Owner::Still,
                    |_| true,
                ) {
                    // Ignore ground floor slab hits when moving horizontally
                    let hit_point = ray_o_sim + dir_sim * hit.t_in;
                    let n_w = self
                        .frame
                        .sim_to_world_dir(hit.normal)
                        .normalize_or(Vec3::Y);
                    if hit_point.z < 0.08 && n_w.y > 0.7 && d_m.y >= -1e-4 {
                        continue;
                    }
                    let frac = ((hit.t_in - 0.015) / len_m).clamp(0.0, 1.0);
                    best = best.nearer(Trace {
                        fraction: frac,
                        end: a + delta * frac,
                        normal: n_w,
                        start_solid: hit.t_in <= 0.002,
                        all_solid: false,
                    });
                }
            }
        }

        // 3. Parked vehicle AABB obstruction (expanded by player hull)
        if let Some((vlo, vhi)) = self.vehicle_box {
            let elo = vlo - maxs_m;
            let ehi = vhi - mins_m;
            if let Some((frac, n)) = sweep_aabb(a_m, d_m, elo, ehi) {
                best = best.nearer(Trace {
                    fraction: frac,
                    end: a + delta * frac,
                    normal: n,
                    start_solid: frac <= 0.0,
                    all_solid: false,
                });
            }
        }

        best
    }
}

fn sweep_aabb(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3) -> Option<(f32, Vec3)> {
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    let mut normal = Vec3::Y;
    let axes = [
        (o.x, d.x, lo.x, hi.x, Vec3::X),
        (o.y, d.y, lo.y, hi.y, Vec3::Y),
        (o.z, d.z, lo.z, hi.z, Vec3::Z),
    ];
    for (p, v, mn, mx, axis) in axes {
        if v.abs() < 1e-7 {
            if p < mn || p > mx {
                return None;
            }
            continue;
        }
        let inv = 1.0 / v;
        let mut a = (mn - p) * inv;
        let mut b = (mx - p) * inv;
        let mut sign = -1.0f32;
        if a > b {
            std::mem::swap(&mut a, &mut b);
            sign = 1.0;
        }
        if a > t0 {
            t0 = a;
            normal = axis * sign;
        }
        t1 = t1.min(b);
        if t0 > t1 {
            return None;
        }
    }
    Some(((t0 - 0.002).clamp(0.0, 1.0), normal))
}

#[derive(Clone, Copy, Debug)]
pub struct BreachEvent {
    pub world_pos: DVec3,
    pub voxels_crushed: usize,
    pub impact_speed: f64,
}

/// Bidirectional `xpbd` soft-body vehicle <-> `voxphys` destructible masonry coupler.
///
/// When the `physics/vehicles` car rams into `gunfight-sim`'s destructible voxel
/// walls, this carves real `voxphys` masonry along the vehicle's bumper envelope
/// and feeds a clamped stopping impulse back into `xpbd::Sim::apply_impulse` so
/// the vehicle's elasto-plastic crumple-zone beams permanently deform!
pub fn couple_vehicle_with_voxphys(
    sim: &mut Sim,
    focus_body: BodyId,
    vehicle_bodies: &[BodyId],
    vehicle_frame: (DVec3, DQuat),
    sector: &SectorFrame,
    combat: &mut CombatWorld,
) -> Option<BreachEvent> {
    let body = sim.body(focus_body)?;
    let vel = body.velocity;
    let speed = vel.length();
    if speed < 1.8 {
        return None;
    }

    let (pos_w, rot_w) = vehicle_frame;
    let fwd_w = (rot_w * -DVec3::Z).normalize_or(-DVec3::Z);
    let right_w = (rot_w * DVec3::X).normalize_or(DVec3::X);

    // Three bumper probe points across the vehicle's nose at wall height (y + 0.65..1.25 m)
    let probes = [
        pos_w + fwd_w * 1.65 + DVec3::Y * 0.85,
        pos_w + fwd_w * 1.55 + right_w * 0.72 + DVec3::Y * 0.85,
        pos_w + fwd_w * 1.55 - right_w * 0.72 + DVec3::Y * 0.85,
    ];

    let mut total_carved = 0usize;
    let mut hit_world = pos_w + fwd_w * 1.65;
    let carve_radius = (0.72 + (speed as f32 * 0.025)).min(1.15);

    // Find static/door voxphys keys overlapping the bumper AABB
    let mut keys_to_edit = Vec::new();
    for p_w in probes {
        let p_s = sector.world_to_sim_pos(p_w);
        let lo = p_s - Vec3::splat(carve_radius);
        let hi = p_s + Vec3::splat(carve_radius);
        for key in combat.physics.scene().within(lo, hi) {
            if !keys_to_edit.contains(&key) {
                keys_to_edit.push(key);
            }
        }
    }

    for key in keys_to_edit {
        // Only breach still compound walls / fixtures / doors (never carve the ground slab z <= 0.12)
        if combat.physics.owner(key) != Some(Owner::Still) {
            continue;
        }
        let pose = combat.physics.scene().pose(key);
        if let Some(obj) = combat.physics.object_mut(key) {
            let mut key_carved = 0usize;
            for p_w in probes {
                let p_s = sector.world_to_sim_pos(p_w);
                let local = pose.map_or(p_s, |po| po.to_local(p_s));
                // Keep bottom of carve above floor slab (z > 0.16 m)
                let raised = vec3(local.x, local.y, local.z.max(carve_radius + 0.12));
                let removed = obj.carve(raised, carve_radius);
                if !removed.is_empty() {
                    key_carved += removed.len();
                    hit_world = p_w;
                }
            }
            if key_carved > 0 {
                total_carved += key_carved;
                combat.physics.edited(key);
            }
        }
    }

    if total_carved == 0 {
        return None;
    }

    // Strictly energy-dissipative soft-body impact coupling:
    // distribute masonry drag across the front chassis nodes using each node's real
    // XPBD mass at its own center of mass, with Δv strictly bounded below 30% of each
    // node's forward velocity so dual-solver coupling can never reverse the vehicle or
    // inject kinetic energy while naturally compressing front crumple-zone beams.
    let vel_dir = vel / speed;
    let nose_world = pos_w + fwd_w * 1.45;
    let severity = ((total_carved as f64) / 280.0).clamp(0.05, 1.0);
    let mut impulses: Vec<(BodyId, DVec3, DVec3)> = Vec::new();
    for &bid in vehicle_bodies {
        let Some(b) = sim.body(bid) else { continue };
        let m = b.mass();
        if !m.is_finite() || m <= 0.0 {
            continue;
        }
        let v_fwd = b.velocity.dot(vel_dir);
        if v_fwd <= 0.5 {
            continue;
        }
        // Front nodes near the bumper absorb stronger deceleration than rear nodes,
        // causing realistic plastic compression in the front crumple tubes.
        let dist_nose = b.position.distance(nose_world);
        let front_weight = (1.0 - (dist_nose / 3.2)).clamp(0.18, 1.0);
        let dv = (v_fwd * 0.28 * severity * front_weight).min(v_fwd * 0.30);
        impulses.push((bid, -vel_dir * (m * dv), b.position));
    }
    for (bid, imp, at) in impulses {
        let _ = sim.apply_impulse(bid, imp, at);
    }

    Some(BreachEvent {
        world_pos: hit_world,
        voxels_crushed: total_carved,
        impact_speed: speed,
    })
}

/// Tactical RF communications relay graph (Dijkstra shortest-path routing,
/// inspired by `demos/signal/src/route.rs`).
#[derive(Clone, Debug)]
pub struct RadioNode {
    pub name: &'static str,
    pub pos: Vec3,
    pub online: bool,
}

#[derive(Clone, Debug)]
pub struct RadioNet {
    pub nodes: Vec<RadioNode>,
    /// Undirected RF edges `(a, b, base_latency_ms)`.
    pub links: Vec<(usize, usize, f32)>,
}

impl RadioNet {
    pub fn iron_valley() -> Self {
        Self {
            nodes: vec![
                RadioNode {
                    name: "ALPHA-PDA",
                    pos: vec3(0.0, 12.0, 95.0),
                    online: true,
                },
                RadioNode {
                    name: "RIDGE-RELAY",
                    pos: vec3(-42.0, 18.0, 70.0),
                    online: true,
                },
                RadioNode {
                    name: "VALLEY-MAST",
                    pos: vec3(0.0, 5.0, 0.0),
                    online: true,
                },
                RadioNode {
                    name: "OPFOR-HQ",
                    pos: vec3(14.0, 3.0, -14.0),
                    online: true,
                },
                RadioNode {
                    name: "OFFSITE-ARTY",
                    pos: vec3(-60.0, 26.0, -90.0),
                    online: true,
                },
            ],
            links: vec![
                (0, 1, 1.4),
                (0, 2, 0.9),
                (1, 2, 1.2),
                (2, 3, 0.6),
                (2, 4, 2.1),
                (3, 4, 2.8),
            ],
        }
    }

    pub fn toggle_node(&mut self, idx: usize) {
        if let Some(n) = self.nodes.get_mut(idx) {
            n.online = !n.online;
        }
    }

    /// Shortest RF path latency (ms) between `src` and `dst` across online nodes.
    pub fn latency_ms(&self, src: usize, dst: usize) -> Option<f32> {
        let n = self.nodes.len();
        if !self.nodes.get(src)?.online || !self.nodes.get(dst)?.online {
            return None;
        }
        let mut dist = vec![f32::INFINITY; n];
        let mut visited = vec![false; n];
        if let Some(slot) = dist.get_mut(src) {
            *slot = 0.0;
        }
        for _ in 0..n {
            let mut u = None;
            let mut best = f32::INFINITY;
            for i in 0..n {
                let d = dist.get(i).copied().unwrap_or(f32::INFINITY);
                let v = visited.get(i).copied().unwrap_or(true);
                if !v && d < best {
                    best = d;
                    u = Some(i);
                }
            }
            let Some(u) = u else { break };
            if u == dst {
                return Some(best);
            }
            if let Some(v) = visited.get_mut(u) {
                *v = true;
            }
            for &(a, b, w) in &self.links {
                let next = if a == u {
                    Some(b)
                } else if b == u {
                    Some(a)
                } else {
                    None
                };
                if let Some(v) = next
                    && self.nodes.get(v).is_some_and(|node| node.online)
                {
                    let alt = best + w;
                    if let Some(cur) = dist.get_mut(v)
                        && alt < *cur
                    {
                        *cur = alt;
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sector_frame_roundtrips_with_chirality_preserved() {
        let sf = SectorFrame::centered_on(Vec2::new(12.5, -8.25));
        let p = DVec3::new(3.5, 4.2, -19.75);
        let back = sf.sim_to_world_pos(sf.world_to_sim_pos(p));
        assert!(back.distance(p) < 1e-4, "roundtrip mismatch: {back} vs {p}");
        // Right-handed basis check: X cross Y == Z in both frames
        let ex = sf.world_to_sim_dir(Vec3::X);
        let ey = sf.world_to_sim_dir(Vec3::Y);
        let ez = sf.world_to_sim_dir(Vec3::Z);
        assert!(ex.cross(ey).distance(ez) < 1e-5, "handedness inverted!");
    }

    #[test]
    fn terrain_plateau_is_flat_zero_and_ridge_is_elevated() {
        let tf = TerrainField::new(42);
        assert!(tf.height_f32(0.0, 0.0).abs() < 1e-5);
        assert!(tf.height_f32(15.0, -10.0).abs() < 1e-5);
        assert!(
            tf.height_f32(0.0, 112.0) > 8.0,
            "south approach ridge must rise cleanly"
        );
    }

    #[test]
    fn radio_net_reroutes_and_severs_when_relay_destroyed() {
        let mut net = RadioNet::iron_valley();
        let initial = net.latency_ms(0, 4).expect("initial path via VALLEY-MAST");
        net.toggle_node(2); // Knock out VALLEY-MAST
        assert!(
            net.latency_ms(0, 4).is_none(),
            "destroying VALLEY-MAST must sever ALPHA-PDA -> OFFSITE-ARTY link"
        );
        net.toggle_node(2);
        assert_eq!(net.latency_ms(0, 4), Some(initial));
    }
}
