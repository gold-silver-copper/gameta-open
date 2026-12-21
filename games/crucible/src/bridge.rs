//! Narrow Waist bridging `world` (alpine terrain), `xpbd` + `vehicles`
//! (300 Hz soft-body f64 Y-up), `surf` (FPS locomotion), `voxphys` +
//! `gunfight-sim` (local destructible f32 Z-up outpost), and comms relay routing.

use glam::{DQuat, DVec3, Vec2, Vec3, vec3};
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
    /// Horizontal offset inside gunfight-sim so the outpost centers on world `(0, 0, 0)`.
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

    pub fn yaw_to_sim_facing(&self, yaw_yup: f32) -> f32 {
        std::f32::consts::FRAC_PI_2 - yaw_yup
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Unified alpine valley terrain (`world::alpine::world::Terrain`) graded cleanly
/// around Outpost Kestrel (`y = 0.0` plateau) with a straight mountain-pass final
/// approach road from the south and craggy alpine ridges rising behind the bunker.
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
    /// Straight final approach (`z <= 54`) into the checkpoint gate at `x = 0, z = 20`,
    /// curving gently through the pine pass farther south.
    pub fn road_x(z: f32) -> f32 {
        if z <= 54.0 {
            0.0
        } else {
            4.6 * ((z - 54.0) * 0.042).sin()
        }
    }

    /// True if `(x, z)` lies on the approach tarmac or paved outpost courtyard apron.
    pub fn is_road(x: f32, z: f32) -> bool {
        if (19.5..=145.0).contains(&z) && (x - Self::road_x(z)).abs() < 3.95 {
            return true;
        }
        (-21.2..=21.2).contains(&x) && (-8.3..=20.2).contains(&z)
    }

    /// True if `(x, z)` lies inside the reinforced concrete Command Bunker floor slab.
    pub fn is_bunker_floor(x: f32, z: f32) -> bool {
        (-7.5..=7.5).contains(&x) && (-18.7..=-8.0).contains(&z)
    }

    /// Continuous ground elevation in metres (`+Y up`).
    pub fn height_f32(&self, x: f32, z: f32) -> f32 {
        // Flat graded plateau across the entire outpost compound and bunker footprint
        let dx_pad = (x.abs() - 22.5).max(0.0);
        let dz_pad = if z < -19.2 {
            -19.2 - z
        } else if z > 22.5 {
            z - 22.5
        } else {
            0.0
        };
        let pad_dist = (dx_pad * dx_pad + dz_pad * dz_pad).sqrt();
        let plateau = smooth(0.0, 14.0, pad_dist);
        if plateau <= 1e-4 {
            return 0.0;
        }

        // Underlying real `world::alpine` ridge relief + dramatic dusk mountain backdrop
        let raw_alpine = (self.alpine.height(x * 0.32, z * 0.32) - self.base_elev) * 0.24;
        let south_ridge =
            9.5 * smooth(28.0, 118.0, z) * (1.0 - 0.30 * smooth(45.0, 120.0, x.abs()));
        // Steep alpine cirque & mountain peaks rising directly behind the Command Bunker
        let north_wall = 38.0 * smooth(-19.5, -108.0, z);
        let peak_detail = 11.0
            * smooth(-30.0, -100.0, z)
            * ((x * 0.042).sin() * (z * 0.035).cos()).abs();
        let flank_walls = 22.0 * smooth(28.0, 115.0, x.abs());

        let natural = (south_ridge + north_wall + peak_detail + flank_walls + raw_alpine * 0.65)
            .max(0.0);

        // Smoothly grade the approach road so the recon vehicle descends steadily into the gate
        if (22.0..=150.0).contains(&z) {
            let rx = Self::road_x(z);
            let road_blend = 1.0 - smooth(3.8, 11.0, (x - rx).abs());
            let road_y = 6.2 * smooth(24.0, 105.0, z);
            return (natural * (1.0 - road_blend) + road_y * road_blend) * plateau;
        }
        natural * plateau
    }

    pub fn normal_f32(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.35;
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
                rolling: 0.018,
            }
        } else if xf.abs() < 26.0 && zf.abs() < 26.0 {
            Grip::FIRM
        } else {
            Grip {
                grip: 0.84,
                firmness: 0.75,
                rolling: 0.042,
            }
        }
    }
}

/// Unified `surf::body::Solid` trace adapter across `TerrainField`, live
/// destructible `voxphys` walls/cover, and the parked recon vehicle.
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

        // 1. Continuous terrain heightfield sweep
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

        // 2. Live destructible `voxphys` structures (walls, cover, breached gate)
        let len_m = d_m.length();
        if len_m > 1e-5 {
            let dir_m = d_m / len_m;
            let dir_sim = self.frame.world_to_sim_dir(dir_m).normalize_or(Vec3::X);
            let rx = (maxs_m.x - mins_m.x) * 0.42;
            let rz = (maxs_m.z - mins_m.z) * 0.42;
            let mid_y = 0.5 * (mins_m.y + maxs_m.y);
            let hi_y = maxs_m.y - 0.16;
            let lo_y = mins_m.y + 0.46;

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

        // 3. Parked vehicle & Command Bunker steel console desk AABB obstructions
        let desk_box = (vec3(-1.78, 0.0, -16.95), vec3(1.78, 2.05, -15.65));
        for (blo, bhi) in self.vehicle_box.into_iter().chain(std::iter::once(desk_box)) {
            let elo = blo - maxs_m;
            let ehi = bhi - mins_m;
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

/// Bidirectional `xpbd` soft-body vehicle <-> `voxphys` destructible barricade coupler.
///
/// Tightly localized bumper envelope (`0.42..0.56 m`) carves clean vehicle-width
/// breaches through the timber/sandbag roadblock and courtyard cover while feeding
/// strictly energy-dissipative mass-weighted drag back into the front XPBD nodes.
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
    if speed < 2.2 {
        return None;
    }

    let (pos_w, rot_w) = vehicle_frame;
    let fwd_w = (rot_w * -DVec3::Z).normalize_or(-DVec3::Z);
    let right_w = (rot_w * DVec3::X).normalize_or(DVec3::X);

    let probes = [
        pos_w + fwd_w * 1.48 + DVec3::Y * 0.72,
        pos_w + fwd_w * 1.42 + right_w * 0.58 + DVec3::Y * 0.72,
        pos_w + fwd_w * 1.42 - right_w * 0.58 + DVec3::Y * 0.72,
    ];

    let mut total_carved = 0usize;
    let mut hit_world = pos_w + fwd_w * 1.48;
    let carve_radius = (0.42 + (speed as f32 * 0.011)).min(0.56);

    let mut keys_to_edit = Vec::new();
    for p_w in probes {
        // Never chew into the reinforced Command Bunker structure
        if p_w.z < -6.5 {
            continue;
        }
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
        if combat.physics.owner(key) != Some(Owner::Still) {
            continue;
        }
        let pose = combat.physics.scene().pose(key);
        if let Some(obj) = combat.physics.object_mut(key) {
            let mut key_carved = 0usize;
            for p_w in probes {
                if p_w.z < -6.5 {
                    continue;
                }
                let p_s = sector.world_to_sim_pos(p_w);
                let local = pose.map_or(p_s, |po| po.to_local(p_s));
                let raised = vec3(local.x, local.y, local.z.clamp(carve_radius + 0.08, 1.05));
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

    // Strictly energy-dissipative mass-weighted drag across chassis nodes so
    // impact compresses the front frame smoothly without velocity reversal.
    let vel_dir = vel / speed;
    let nose_world = pos_w + fwd_w * 1.45;
    let severity = ((total_carved as f64) / 360.0).clamp(0.08, 1.0);
    let mut impulses: Vec<(BodyId, DVec3, DVec3)> = Vec::new();
    for &bid in vehicle_bodies {
        let Some(b) = sim.body(bid) else { continue };
        let m = b.mass();
        if !m.is_finite() || m <= 0.0 {
            continue;
        }
        let v_fwd = b.velocity.dot(vel_dir);
        if v_fwd <= 0.4 {
            continue;
        }
        let dist_nose = b.position.distance(nose_world);
        let front_weight = (1.0 - (dist_nose / 3.4)).clamp(0.24, 1.0);
        let dv = (v_fwd * 0.24 * severity * front_weight).min(v_fwd * 0.28);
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

/// Tactical RF communications relay graph (Dijkstra shortest-path routing).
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
    pub fn outpost_kestrel() -> Self {
        Self {
            nodes: vec![
                RadioNode {
                    name: "RECON-01",
                    pos: vec3(0.0, 2.0, 46.0),
                    online: true,
                },
                RadioNode {
                    name: "SOUTH-GATE",
                    pos: vec3(-6.0, 3.0, 18.0),
                    online: true,
                },
                RadioNode {
                    name: "KESTREL-MAST",
                    pos: vec3(5.6, 13.0, -11.6),
                    online: true,
                },
                RadioNode {
                    name: "BUNKER-CMD",
                    pos: vec3(0.0, 2.0, -15.0),
                    online: true,
                },
                RadioNode {
                    name: "OVERWATCH-HQ",
                    pos: vec3(-60.0, 28.0, -90.0),
                    online: true,
                },
            ],
            links: vec![
                (0, 1, 1.2),
                (0, 2, 0.9),
                (1, 2, 1.1),
                (2, 3, 0.5),
                (2, 4, 2.4),
                (3, 4, 3.1),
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
        let sf = SectorFrame::centered_on(Vec2::ZERO);
        let p = DVec3::new(3.5, 4.2, -19.75);
        let back = sf.sim_to_world_pos(sf.world_to_sim_pos(p));
        assert!(back.distance(p) < 1e-4, "roundtrip mismatch: {back} vs {p}");
        let ex = sf.world_to_sim_dir(Vec3::X);
        let ey = sf.world_to_sim_dir(Vec3::Y);
        let ez = sf.world_to_sim_dir(Vec3::Z);
        assert!(ex.cross(ey).distance(ez) < 1e-5, "handedness inverted!");
    }

    #[test]
    fn terrain_plateau_is_flat_zero_and_north_peaks_rise_behind_bunker() {
        let tf = TerrainField::new(42);
        assert!(tf.height_f32(0.0, 0.0).abs() < 1e-5);
        assert!(tf.height_f32(0.0, -15.0).abs() < 1e-5);
        assert!(tf.height_f32(15.0, 15.0).abs() < 1e-5);
        assert!(
            tf.height_f32(0.0, -90.0) > 20.0,
            "alpine ridge behind Command Bunker must rise cleanly"
        );
        assert!(
            tf.height_f32(0.0, 95.0) > 4.0,
            "south approach highway must slope cleanly down toward gate"
        );
    }

    #[test]
    fn radio_net_reroutes_and_severs_when_relay_destroyed() {
        let mut net = RadioNet::outpost_kestrel();
        let initial = net.latency_ms(0, 4).expect("initial path via KESTREL-MAST");
        net.toggle_node(2);
        assert!(
            net.latency_ms(0, 4).is_none(),
            "destroying KESTREL-MAST must sever RECON-01 -> OVERWATCH-HQ link"
        );
        net.toggle_node(2);
        assert_eq!(net.latency_ms(0, 4), Some(initial));
    }
}
