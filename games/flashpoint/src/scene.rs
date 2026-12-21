//! Dynamic and static triangle meshes for the theater, destructible compound,
//! articulated soldiers, 1st-person rifles, ballistic tracers and smoke/blast FX.

use crate::ballistics::{Projectile, Side};
use crate::combat::{Effect, FxKind, SmokeCloud, Soldier, WeaponKind};
use crate::terrain::{Fortress, Material, height, is_road};
use glam::{Affine3A, Mat3, Quat, Vec3, vec3};
use gunfight_sim::{
    body::rig::{Part, pose},
    content::people::RigDef,
};

/// Special pigment markers read by `theater.wgsl`:
/// - `0x000000` => procedural atmospheric sky dome
/// - `0x5e6d44` => terrain meadow / slope-blended shale
/// - `0x3b3d3f` => weathered asphalt road
/// - `0xfe....` / `0xff....` high-bit emissives => tracers, muzzle flashes, fireballs
/// - `0x7a969c` => transparent glass pane
/// - `0xcfd5d8` => translucent billowing smoke cloud
pub const PIGMENT_SKY: u32 = 0x000000;
pub const PIGMENT_GRASS: u32 = 0x5e6d44;
pub const PIGMENT_ROAD: u32 = 0x3b3d3f;
pub const PIGMENT_SMOKE: u32 = 0xcfd5d8;
pub const PIGMENT_FLASH: u32 = 0xffe488;
pub const PIGMENT_FIRE: u32 = 0xff6e28;
pub const PIGMENT_TRACER_BLU: u32 = 0x8eff7a;
pub const PIGMENT_TRACER_OP: u32 = 0xff5232;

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

        self.quad(c001, c101, c111, c011, colour); // +Z
        self.quad(c100, c000, c010, c110, colour); // -Z
        self.quad(c101, c100, c110, c111, colour); // +X
        self.quad(c000, c001, c011, c010, colour); // -X
        self.quad(c011, c111, c110, c010, colour); // +Y
        self.quad(c000, c100, c101, c001, colour); // -Y
    }

    pub fn block(&mut self, center: Vec3, size: Vec3, colour: u32) {
        self.cuboid(Affine3A::IDENTITY, center, size, colour);
    }

    fn conifer(&mut self, base: Vec3, h: f32) {
        // Trunk
        self.block(
            base + Vec3::Y * (h * 0.25),
            vec3(h * 0.055, h * 0.5, h * 0.055),
            0x4b3828,
        );
        // Three tiered bough cones (octagonal for crisp mountain silhouette)
        for tier in 0..3u32 {
            let tf = tier as f32;
            let r = h * (0.28 - tf * 0.065);
            let y0 = base.y + h * (0.22 + tf * 0.23);
            let peak = vec3(base.x, y0 + h * (0.38 - tf * 0.04), base.z);
            let col = 0x223828 + tier * 0x050904;
            for i in 0..8 {
                let a0 = i as f32 * std::f32::consts::TAU / 8.0;
                let a1 = (i + 1) as f32 * std::f32::consts::TAU / 8.0;
                let p0 = vec3(base.x + a0.cos() * r, y0, base.z + a0.sin() * r);
                let p1 = vec3(base.x + a1.cos() * r, y0, base.z + a1.sin() * r);
                self.tri(peak, p0, p1, col);
            }
        }
    }

    /// Static terrain mesh + sky dome + flanking treeline forests.
    pub fn terrain() -> Self {
        let mut m = Self::default();
        // Large skybox cube (pigment 0 => procedural atmospheric sky & clouds)
        m.block(Vec3::ZERO, Vec3::splat(1600.0), PIGMENT_SKY);

        // Non-uniform heightfield grid: 3.5 m cells in combat zone, wider on far mountains
        let coord = |i: i32| -> f32 {
            let a = i.abs() as f32;
            let v = if a <= 42.0 {
                a * 3.5
            } else {
                42.0 * 3.5 + (a - 42.0) * 10.0
            };
            v * i.signum() as f32
        };

        for i in -68..68 {
            for j in -68..68 {
                let x0 = coord(i);
                let x1 = coord(i + 1);
                let z0 = coord(j);
                let z1 = coord(j + 1);
                let cx = 0.5 * (x0 + x1);
                let cz = 0.5 * (z0 + z1);
                let col = if is_road(cx, cz) {
                    PIGMENT_ROAD
                } else {
                    PIGMENT_GRASS
                };
                let p00 = vec3(x0, height(x0, z0), z0);
                let p10 = vec3(x1, height(x1, z0), z0);
                let p11 = vec3(x1, height(x1, z1), z1);
                let p01 = vec3(x0, height(x0, z1), z1);
                m.quad(p00, p10, p11, p01, col);
            }
        }

        // Flanking pine forests and north escarpment woods (clear central engagement corridor)
        let mut seed = 0x77b1_1337u32;
        let mut rand = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16_777_216.0
        };
        for _ in 0..420 {
            let x = rand() * 340.0 - 170.0;
            let z = rand() * 310.0 - 150.0;
            // Keep central valley firing lane, overwatch crest, and road clear
            if x.abs() < 38.0 && (-32.0..122.0).contains(&z) {
                continue;
            }
            if is_road(x, z) {
                continue;
            }
            if (x.abs() < 18.0 && (92.0..118.0).contains(&z)) {
                continue;
            }
            let h = 6.5 + rand() * 9.5;
            m.conifer(vec3(x, height(x, z) - 0.35, z), h);
        }

        // Tactical boulders along flanking spurs for visual scale and landmarks
        for _ in 0..95 {
            let x = rand() * 240.0 - 120.0;
            let z = rand() * 210.0 - 80.0;
            if x.abs() < 14.0 && (-20.0..48.0).contains(&z) || is_road(x, z) {
                continue;
            }
            let y = height(x, z);
            let s = 1.1 + rand() * 2.2;
            m.block(
                vec3(x, y + s * 0.25, z),
                vec3(s * 1.3, s * 0.65, s),
                0x6c6a63,
            );
        }

        m
    }

    /// Opaque destructible compound & structures.
    pub fn fortress_opaque(&mut self, f: &Fortress) {
        for b in &f.blocks {
            if b.mat != Material::Glass {
                self.block(b.centre(), b.size(), b.colour);
            }
        }
    }

    /// Transparent glass panes (drawn after opaque pass).
    pub fn fortress_glass(&mut self, f: &Fortress) {
        for b in f.blocks.iter().filter(|b| b.mat == Material::Glass) {
            let z = b.centre().z;
            self.quad(
                vec3(b.lo.x, b.lo.y, z),
                vec3(b.hi.x, b.lo.y, z),
                vec3(b.hi.x, b.hi.y, z),
                vec3(b.lo.x, b.hi.y, z),
                b.colour,
            );
        }
    }

    /// Articulated combatant posed via `gunfight_sim::body::rig::pose`.
    pub fn soldier(&mut self, rig_def: &RigDef, s: &Soldier) {
        use Part::*;
        let rig = pose(rig_def, &s.stand());
        let to_world = Affine3A::from_rotation_x(-std::f32::consts::FRAC_PI_2);

        let (uniform, vest, helmet, trousers) = match s.side {
            Side::Blufor => (0x4c583e, 0x6c6349, 0x525d42, 0x454d38), // Olive / coyote plate carrier
            Side::Opfor => (0x393f3b, 0x2d302c, 0x2f3430, 0x333734),  // Dark slate/flora OPFOR kit
        };
        let skin = 0xd29772;
        let boots = 0x2d241e;

        for part in Part::ALL {
            let frame = to_world * rig.part(part);
            let mut layer = |c: Vec3, sz: Vec3, col: u32| self.cuboid(frame, c, sz, col);
            match part {
                Head => {
                    layer(vec3(0.0, 0.0, -0.01), vec3(0.18, 0.17, 0.20), skin);
                    // High-cut ballistic helmet
                    layer(vec3(-0.01, 0.0, 0.05), vec3(0.225, 0.215, 0.135), helmet);
                    layer(vec3(0.08, 0.0, 0.03), vec3(0.06, 0.16, 0.045), 0x242829); // goggles/NVG mount
                }
                Torso => {
                    layer(Vec3::ZERO, vec3(0.25, 0.40, 0.50), uniform);
                    // Ballistic plate carrier + front mag pouches + rear pack
                    layer(vec3(0.01, 0.0, 0.02), vec3(0.31, 0.36, 0.38), vest);
                    layer(vec3(0.16, 0.0, -0.05), vec3(0.06, 0.28, 0.16), 0x58523d);
                    layer(vec3(-0.18, 0.0, 0.04), vec3(0.13, 0.28, 0.34), vest);
                }
                Pelvis => layer(Vec3::ZERO, vec3(0.25, 0.36, 0.19), trousers),
                UpperArmL | UpperArmR | ForearmL | ForearmR => {
                    layer(Vec3::ZERO, vec3(0.135, 0.135, 0.31), uniform);
                }
                HandL | HandR => layer(Vec3::ZERO, vec3(0.09, 0.08, 0.13), 0x35322c),
                ThighL | ThighR | ShinL | ShinR => {
                    layer(Vec3::ZERO, vec3(0.155, 0.145, 0.45), trousers);
                }
                FootL | FootR => layer(Vec3::ZERO, vec3(0.27, 0.135, 0.14), boots),
            }
        }

        // Held rifle / PKM attached near shoulder/chest facing soldier yaw
        if s.alive() {
            let dir = vec3(s.yaw.sin(), 0.0, -s.yaw.cos());
            let right = vec3(s.yaw.cos(), 0.0, s.yaw.sin());
            let gun_pos = s.eye() + dir * 0.34 + right * 0.14 - Vec3::Y * 0.22;
            let rot = Quat::from_rotation_y(-s.yaw);
            let frame = Affine3A::from_rotation_translation(rot, gun_pos);
            let len = if matches!(s.weapon, WeaponKind::Pkm | WeaponKind::M110) {
                1.05
            } else {
                0.82
            };
            self.cuboid(frame, Vec3::ZERO, vec3(0.055, 0.085, len), 0x26292b);
            self.cuboid(
                frame,
                vec3(0.0, -0.075, -0.06),
                vec3(0.045, 0.15, 0.09),
                0x3a362e,
            );
            if s.muzzle_flash > 0.25 {
                let tip = gun_pos + dir * (len * 0.55);
                self.block(
                    tip,
                    Vec3::splat(0.22 + s.muzzle_flash * 0.18),
                    PIGMENT_FLASH,
                );
            }
        }
    }

    /// Detailed 1st-person rifle viewmodel (M4A1 SOPMOD or M110 SASS DMR).
    #[allow(clippy::too_many_arguments)]
    pub fn viewmodel(
        &mut self,
        eye_pos: Vec3,
        eye_rot: Quat,
        weapon: WeaponKind,
        ads: f32,
        recoil: f32,
        sway: Vec3,
        reload_t: f32,
        muzzle_flash: f32,
    ) {
        // Hide 3D viewmodel when fully inside magnified optic lens
        if ads > 0.82 {
            return;
        }
        let hip = vec3(0.19, -0.19, -0.44);
        let aim = vec3(0.0, -0.115, -0.34);
        let base = hip.lerp(aim, ads);
        let reload_drop = if reload_t > 0.0 {
            (reload_t * 2.5).sin().abs() * -0.16
        } else {
            0.0
        };
        let local_pos = base + sway + vec3(0.0, reload_drop, recoil * 0.14);
        let pitch_kick = recoil * 0.35 + if reload_t > 0.0 { -0.38 } else { 0.0 };
        let rot = eye_rot * Quat::from_rotation_x(pitch_kick);
        let frame = Affine3A::from_rotation_translation(rot, eye_pos + eye_rot * local_pos);

        let receiver = 0x2b2f31;
        let rail = 0x3b403c;
        let tan = 0x7c6f54;
        let barrel = 0x1f2224;

        match weapon {
            WeaponKind::M4A1 => {
                // Upper/lower receiver
                self.cuboid(
                    frame,
                    vec3(0.0, 0.0, 0.0),
                    vec3(0.052, 0.078, 0.26),
                    receiver,
                );
                // Handguard / quad rail (FDE tan)
                self.cuboid(
                    frame,
                    vec3(0.0, 0.005, -0.25),
                    vec3(0.056, 0.062, 0.25),
                    tan,
                );
                // Barrel & flash hider
                self.cuboid(
                    frame,
                    vec3(0.0, 0.006, -0.46),
                    vec3(0.022, 0.022, 0.22),
                    barrel,
                );
                self.cuboid(
                    frame,
                    vec3(0.0, 0.006, -0.58),
                    vec3(0.032, 0.032, 0.06),
                    rail,
                );
                // STANAG 30-rd curved mag
                self.cuboid(
                    frame,
                    vec3(0.0, -0.095, -0.06),
                    vec3(0.032, 0.16, 0.065),
                    tan,
                );
                // ACOG 4x optic on top rail
                self.cuboid(
                    frame,
                    vec3(0.0, 0.058, 0.01),
                    vec3(0.044, 0.044, 0.15),
                    receiver,
                );
                self.cuboid(
                    frame,
                    vec3(0.0, 0.085, 0.01),
                    vec3(0.014, 0.014, 0.09),
                    0xcc3824,
                ); // fiber strip
                // Front iron sight post
                self.cuboid(
                    frame,
                    vec3(0.0, 0.052, -0.36),
                    vec3(0.014, 0.045, 0.018),
                    barrel,
                );
                // Stock buffer tube
                self.cuboid(
                    frame,
                    vec3(0.0, -0.008, 0.22),
                    vec3(0.046, 0.088, 0.20),
                    tan,
                );
            }
            _ => {
                // M110 SASS 7.62 DMR — tan chassis, long fluted barrel, magnified Mil-Dot scope
                self.cuboid(frame, vec3(0.0, 0.0, 0.0), vec3(0.056, 0.082, 0.30), tan);
                self.cuboid(
                    frame,
                    vec3(0.0, 0.004, -0.30),
                    vec3(0.058, 0.064, 0.32),
                    tan,
                );
                self.cuboid(
                    frame,
                    vec3(0.0, 0.006, -0.58),
                    vec3(0.026, 0.026, 0.30),
                    barrel,
                );
                self.cuboid(
                    frame,
                    vec3(0.0, -0.082, -0.05),
                    vec3(0.036, 0.135, 0.075),
                    receiver,
                );
                // Long-range variable scope + elevation turret
                self.cuboid(
                    frame,
                    vec3(0.0, 0.068, -0.03),
                    vec3(0.046, 0.046, 0.28),
                    receiver,
                );
                self.cuboid(
                    frame,
                    vec3(0.0, 0.068, -0.18),
                    vec3(0.058, 0.058, 0.08),
                    rail,
                );
                self.cuboid(
                    frame,
                    vec3(0.0, 0.096, -0.03),
                    vec3(0.022, 0.022, 0.022),
                    rail,
                );
                // Folded bipod legs under rail
                for &sx in &[-0.036f32, 0.036] {
                    self.cuboid(
                        frame,
                        vec3(sx, -0.035, -0.34),
                        vec3(0.016, 0.018, 0.22),
                        barrel,
                    );
                }
            }
        }

        if muzzle_flash > 0.15 {
            let tip_z = if matches!(weapon, WeaponKind::M4A1) {
                -0.64
            } else {
                -0.78
            };
            let tip = frame.transform_point3(vec3(0.0, 0.006, tip_z));
            let sz = 0.09 + muzzle_flash * 0.14;
            self.block(tip, vec3(sz, sz, sz * 1.8), PIGMENT_FLASH);
        }
    }

    /// Ballistic tracers, grenade bodies, impact plumes, explosions and drifting smoke clouds.
    pub fn combat_opaque(&mut self, projectiles: &[Projectile], fx: &[Effect]) {
        for p in projectiles {
            if !p.alive {
                continue;
            }
            if p.cartridge.spec().is_bullet {
                if !p.tracer {
                    continue;
                }
                let dir = p.vel.normalize_or(Vec3::NEG_Z);
                let len = (p.vel.length() * 0.0065).clamp(1.2, 5.5);
                let basis = Mat3::from_rotation_arc(Vec3::Z, dir);
                let frame = Affine3A::from_mat3_translation(basis, p.pos - dir * (len * 0.45));
                let col = match p.side {
                    Side::Blufor => PIGMENT_TRACER_BLU,
                    Side::Opfor => PIGMENT_TRACER_OP,
                };
                self.cuboid(frame, Vec3::ZERO, vec3(0.055, 0.055, len), col);
            } else {
                // Grenade / smoke canister / 81mm mortar body
                let sz = if matches!(p.cartridge, crate::ballistics::Cartridge::Mortar81) {
                    vec3(0.14, 0.42, 0.14)
                } else {
                    vec3(0.11, 0.14, 0.11)
                };
                self.block(p.pos, sz, p.cartridge.spec().tracer_rgb);
            }
        }

        for e in fx {
            if !e.alive() {
                continue;
            }
            let frac = 1.0 - (e.age / e.life).clamp(0.0, 1.0);
            let s = e.size * (0.45 + 0.9 * (1.0 - frac));
            let col = match e.kind {
                FxKind::MuzzleFlash => PIGMENT_FLASH,
                FxKind::Fireball => {
                    if frac > 0.45 {
                        PIGMENT_FLASH
                    } else {
                        PIGMENT_FIRE
                    }
                }
                FxKind::Sparks => PIGMENT_FLASH,
                FxKind::Dust => 0x8d816c,
                FxKind::Blood => 0x7c1f1a,
            };
            self.block(e.pos, Vec3::splat(s * frac.max(0.25)), col);
        }
    }

    /// Translucent drifting smoke clouds (drawn after opaque pass).
    pub fn smoke_clouds(&mut self, clouds: &[SmokeCloud]) {
        for c in clouds {
            let r = c.radius();
            if r < 0.3 {
                continue;
            }
            // Cluster of 5 overlapping puffs for volumetric smoke feel
            let offsets = [
                vec3(0.0, 0.0, 0.0),
                vec3(r * 0.42, r * 0.18, r * 0.25),
                vec3(-r * 0.38, r * 0.12, -r * 0.28),
                vec3(r * 0.18, r * 0.35, -r * 0.35),
                vec3(-r * 0.22, -r * 0.1, r * 0.38),
            ];
            for (idx, off) in offsets.iter().enumerate() {
                let puff = r * if idx == 0 { 1.05 } else { 0.78 };
                self.block(c.pos + *off, Vec3::splat(puff), PIGMENT_SMOKE);
            }
        }
    }
}
