//! External, terminal and acoustic ballistics.
//!
//! Every rifle bullet, MG tracer, hand grenade, smoke canister and 81 mm mortar
//! shell flies under gravity, quadratic aerodynamic drag and crosswind.
//! Muzzle reports and blast booms travel at 343 m/s, arriving *after* the
//! supersonic ballistic snap of an incoming Mach > 1 projectile.

use glam::{Vec2, Vec3, vec3};

pub const GRAVITY: f32 = 9.80665;
pub const AIR_DENSITY: f32 = 1.225;
pub const SPEED_OF_SOUND: f32 = 343.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Blufor,
    Opfor,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cartridge {
    Nato556,
    Nato762,
    R762x54,
    M67Frag,
    M18Smoke,
    Mortar81,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub mass_kg: f32,
    pub muzzle_mps: f32,
    pub area_m2: f32,
    pub cd: f32,
    pub tracer_rgb: u32,
    pub tnt_kg: f32,
    pub breach_radius: f32,
    pub fuse_s: f32,
    pub is_bullet: bool,
}

impl Cartridge {
    pub fn spec(self) -> Spec {
        match self {
            // 5.56x45mm NATO M855 (62 gr)
            Self::Nato556 => Spec {
                mass_kg: 0.00402,
                muzzle_mps: 922.0,
                area_m2: 2.55e-5,
                cd: 0.255,
                tracer_rgb: 0x6bff78, // BLUFOR green tracer
                tnt_kg: 0.0,
                breach_radius: 0.06,
                fuse_s: 0.0,
                is_bullet: true,
            },
            // 7.62x51mm NATO M80 (147 gr)
            Self::Nato762 => Spec {
                mass_kg: 0.00953,
                muzzle_mps: 838.0,
                area_m2: 4.81e-5,
                cd: 0.245,
                tracer_rgb: 0x9cff68,
                tnt_kg: 0.0,
                breach_radius: 0.11,
                fuse_s: 0.0,
                is_bullet: true,
            },
            // 7.62x54mmR PKM / SVD
            Self::R762x54 => Spec {
                mass_kg: 0.0096,
                muzzle_mps: 825.0,
                area_m2: 4.93e-5,
                cd: 0.255,
                tracer_rgb: 0xff5438, // OPFOR red tracer
                tnt_kg: 0.0,
                breach_radius: 0.11,
                fuse_s: 0.0,
                is_bullet: true,
            },
            // M67 Frag Grenade
            Self::M67Frag => Spec {
                mass_kg: 0.40,
                muzzle_mps: 23.0,
                area_m2: 3.2e-3,
                cd: 0.47,
                tracer_rgb: 0xffbb55,
                tnt_kg: 0.18,
                breach_radius: 1.35,
                fuse_s: 3.4,
                is_bullet: false,
            },
            // M18 Smoke Canister
            Self::M18Smoke => Spec {
                mass_kg: 0.54,
                muzzle_mps: 21.0,
                area_m2: 3.8e-3,
                cd: 0.55,
                tracer_rgb: 0xd8dfe3,
                tnt_kg: 0.0,
                breach_radius: 0.0,
                fuse_s: 1.8,
                is_bullet: false,
            },
            // 81mm M821 High-Explosive Mortar Shell
            Self::Mortar81 => Spec {
                mass_kg: 4.2,
                muzzle_mps: 110.0,
                area_m2: 5.15e-3,
                cd: 0.22,
                tracer_rgb: 0xff9944,
                tnt_kg: 0.72,
                breach_radius: 2.35,
                fuse_s: 0.0,
                is_bullet: false,
            },
        }
    }

    /// Quadratic drag deceleration factor `k` where `a_drag = -k * |v_rel| * v_rel`.
    pub fn drag_k(self) -> f32 {
        let s = self.spec();
        0.5 * AIR_DENSITY * s.cd * s.area_m2 / s.mass_kg
    }
}

/// Integrate one RK2 substep of gravity + aerodynamic drag against crosswind.
pub fn rk2_step(pos: Vec3, vel: Vec3, drag_k: f32, wind: Vec2, dt: f32) -> (Vec3, Vec3) {
    let wind3 = vec3(wind.x, 0.0, wind.y);
    let accel = |v: Vec3| {
        let rel = v - wind3;
        let speed = rel.length();
        vec3(0.0, -GRAVITY, 0.0) - rel * (drag_k * speed)
    };
    let a1 = accel(vel);
    let mid_v = vel + a1 * (0.5 * dt);
    let a2 = accel(mid_v);
    (pos + mid_v * dt, vel + a2 * dt)
}

/// Solve the exact upward pitch angle (radians) required to zero `cartridge`
/// at `range_m` metres (assuming bore offset ~0.06 m below optic centerline).
pub fn zero_elevation_rad(cartridge: Cartridge, range_m: f32) -> f32 {
    let spec = cartridge.spec();
    if !spec.is_bullet || range_m <= 1.0 {
        return 0.0;
    }
    let k = cartridge.drag_k();
    let v0 = spec.muzzle_mps;
    let bore_offset = -0.055; // optic sits 5.5 cm over bore axis

    let simulate_y_at_range = |pitch: f32| -> f32 {
        let (sp, cp) = pitch.sin_cos();
        let mut p = vec3(0.0, bore_offset, 0.0);
        let mut v = vec3(0.0, v0 * sp, -v0 * cp);
        let dt = 0.002;
        for _ in 0..2500 {
            let prev = p;
            let (np, nv) = rk2_step(p, v, k, Vec2::ZERO, dt);
            p = np;
            v = nv;
            if -p.z >= range_m {
                let frac = ((range_m - (-prev.z)) / (-p.z - (-prev.z)).max(1e-6)).clamp(0.0, 1.0);
                return prev.y + (p.y - prev.y) * frac;
            }
        }
        p.y
    };

    let mut lo = -0.01f32;
    let mut hi = 0.06f32;
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        if simulate_y_at_range(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub pos: Vec3,
    pub prev_pos: Vec3,
    pub vel: Vec3,
    pub cartridge: Cartridge,
    pub side: Side,
    pub shooter_id: Option<usize>,
    pub tracer: bool,
    pub age: f32,
    pub snapped_player: bool,
    pub alive: bool,
}

impl Projectile {
    pub fn spawn(
        pos: Vec3,
        dir: Vec3,
        cartridge: Cartridge,
        side: Side,
        shooter_id: Option<usize>,
        tracer: bool,
    ) -> Self {
        let spec = cartridge.spec();
        Self {
            pos,
            prev_pos: pos,
            vel: dir.normalize_or(Vec3::NEG_Z) * spec.muzzle_mps,
            cartridge,
            side,
            shooter_id,
            tracer,
            age: 0.0,
            snapped_player: false,
            alive: true,
        }
    }

    pub fn kinetic_energy_j(&self) -> f32 {
        0.5 * self.cartridge.spec().mass_kg * self.vel.length_squared()
    }

    pub fn step(&mut self, wind: Vec2, dt: f32) {
        self.prev_pos = self.pos;
        let k = self.cartridge.drag_k();
        // Substep bullets at <= 4 ms for crisp ballistic trajectories & ray sweeps
        let substeps = if self.cartridge.spec().is_bullet {
            4
        } else {
            2
        };
        let sub_dt = dt / substeps as f32;
        for _ in 0..substeps {
            let (np, nv) = rk2_step(self.pos, self.vel, k, wind, sub_dt);
            self.pos = np;
            self.vel = nv;
        }
        self.age += dt;
        if self.age > 9.0 || self.pos.y < -30.0 {
            self.alive = false;
        }
    }

    /// Closest point of approach distance from `listener` to this frame's segment.
    /// Returns `Some(distance)` if the projectile is supersonic and passes within `max_dist`.
    pub fn supersonic_pass(&self, listener: Vec3, max_dist: f32) -> Option<f32> {
        if !self.cartridge.spec().is_bullet || self.vel.length() <= SPEED_OF_SOUND {
            return None;
        }
        let ab = self.pos - self.prev_pos;
        let len2 = ab.length_squared();
        if len2 < 1e-6 {
            return None;
        }
        let t = ((listener - self.prev_pos).dot(ab) / len2).clamp(0.0, 1.0);
        // Only trigger on the segment that crosses closest approach (not far behind/ahead)
        let closest = self.prev_pos + ab * t;
        let dist = closest.distance(listener);
        (dist <= max_dist && t > 0.0 && t < 1.0).then_some(dist)
    }
}

/// Compute remaining velocity fraction after penetrating a slab of thickness `thick_m`
/// with material stopping power `stop_j_per_m`. Returns `Some(exit_speed_ratio)` if the
/// projectile punches through, or `None` if stopped inside the cover.
pub fn penetrate(energy_j: f32, thick_m: f32, stop_j_per_m: f32) -> Option<f32> {
    let required = thick_m * stop_j_per_m;
    if energy_j <= required + 40.0 {
        return None;
    }
    let rem_ratio = ((energy_j - required) / energy_j).clamp(0.0, 1.0);
    Some(rem_ratio.sqrt())
}

/// Hopkinson-Cranz blast damage (0..180 scale) at distance `dist_m` from `tnt_kg` TNT equivalent.
/// Account for defilade / hard cover via `occluded`.
pub fn blast_injury(dist_m: f32, tnt_kg: f32, occluded: bool) -> f32 {
    if tnt_kg <= 0.0 {
        return 0.0;
    }
    let z = dist_m.max(0.4) / tnt_kg.cbrt();
    // Free-air lethal/injury envelope: scaled distance Z < 10 m/kg^(1/3)
    if z > 12.0 {
        return 0.0;
    }
    let raw = 190.0 / (1.0 + 0.22 * z * z);
    if occluded { raw * 0.28 } else { raw }
}

#[derive(Clone, Copy, Debug)]
pub enum WaveKind {
    RifleShot,
    HeavyMg,
    Explosion,
}

/// An expanding acoustic wavefront traveling at `SPEED_OF_SOUND` (343 m/s).
#[derive(Clone, Copy, Debug)]
pub struct AcousticWave {
    pub origin: Vec3,
    pub age: f32,
    pub kind: WaveKind,
    pub power: f32,
}

impl AcousticWave {
    pub fn new(origin: Vec3, kind: WaveKind, power: f32) -> Self {
        Self {
            origin,
            age: 0.0,
            kind,
            power,
        }
    }

    /// Advance wavefront by `dt`. Returns `Some((gain, pan))` on the exact frame it reaches `ear`.
    pub fn advance(&mut self, dt: f32, ear: Vec3, ear_right: Vec3) -> Option<(f32, f32)> {
        let dist = self.origin.distance(ear);
        let prev_r = self.age * SPEED_OF_SOUND;
        self.age += dt;
        let next_r = self.age * SPEED_OF_SOUND;
        if dist >= prev_r && dist < next_r {
            let dir = (self.origin - ear).normalize_or(Vec3::NEG_Z);
            let pan = dir.dot(ear_right).clamp(-1.0, 1.0);
            let gain = (self.power / (1.0 + dist * 0.018)).clamp(0.04, 1.0);
            Some((gain, pan))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeroing_hits_point_of_aim_at_300_metres() {
        let pitch = zero_elevation_rad(Cartridge::Nato762, 300.0);
        assert!(
            pitch > 0.001 && pitch < 0.02,
            "unexpected zero pitch {pitch}"
        );
        let (sp, cp) = pitch.sin_cos();
        let mut p = Projectile::spawn(
            vec3(0.0, -0.055, 0.0),
            vec3(0.0, sp, -cp),
            Cartridge::Nato762,
            Side::Blufor,
            None,
            true,
        );
        let mut y_at_300 = None;
        for _ in 0..400 {
            p.step(Vec2::ZERO, 1.0 / 60.0);
            if -p.pos.z >= 300.0 {
                let frac = (300.0 - (-p.prev_pos.z)) / (-p.pos.z - (-p.prev_pos.z));
                y_at_300 = Some(p.prev_pos.y + (p.pos.y - p.prev_pos.y) * frac);
                break;
            }
        }
        let y = y_at_300.expect("round must reach 300 m");
        assert!(
            y.abs() < 0.03,
            "300 m zero should hit within 3 cm of line of sight, got {y} m"
        );
    }

    #[test]
    fn crosswind_deflects_bullet_downwind() {
        let wind = Vec2::new(6.0, 0.0); // 6 m/s crosswind toward +X
        let mut p = Projectile::spawn(
            Vec3::ZERO,
            Vec3::NEG_Z,
            Cartridge::Nato556,
            Side::Blufor,
            None,
            false,
        );
        for _ in 0..35 {
            p.step(wind, 1.0 / 60.0);
        }
        assert!(
            p.pos.x > 0.15,
            "6 m/s +X wind must push 5.56 round measurably toward +X, got {} m",
            p.pos.x
        );
    }

    #[test]
    fn supersonic_snap_arrives_before_delayed_muzzle_report() {
        let ear = vec3(1.5, 1.6, 0.0);
        let muzzle = vec3(0.0, 1.6, -200.0);
        let mut p = Projectile::spawn(muzzle, Vec3::Z, Cartridge::R762x54, Side::Opfor, None, true);
        let mut wave = AcousticWave::new(muzzle, WaveKind::HeavyMg, 1.0);
        let mut snap_t = None;
        let mut report_t = None;
        let dt = 1.0 / 120.0;
        for step in 1..200 {
            let t = step as f32 * dt;
            p.step(Vec2::ZERO, dt);
            if snap_t.is_none() && p.supersonic_pass(ear, 5.0).is_some() {
                snap_t = Some(t);
            }
            if report_t.is_none() && wave.advance(dt, ear, Vec3::X).is_some() {
                report_t = Some(t);
            }
        }
        let s = snap_t.expect("supersonic snap must fire");
        let r = report_t.expect("delayed muzzle report must arrive");
        assert!(
            s + 0.25 < r,
            "crack ({s:.3}s) must arrive well before muzzle report ({r:.3}s) at 200 m"
        );
    }

    #[test]
    fn nato762_punches_timber_but_stops_in_thick_concrete() {
        let e =
            0.5 * Cartridge::Nato762.spec().mass_kg * Cartridge::Nato762.spec().muzzle_mps.powi(2);
        assert!(
            penetrate(e, 0.16, 6_200.0).is_some(),
            "7.62 NATO must penetrate 16 cm timber"
        );
        assert!(
            penetrate(e, 0.32, 32_000.0).is_none(),
            "7.62 NATO must be stopped by 32 cm reinforced concrete"
        );
    }
}
