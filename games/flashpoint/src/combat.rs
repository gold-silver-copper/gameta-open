//! Infantry weapons, magazine management, stances, ballistic trauma,
//! smoke-occluded sightlines, mortar fire missions and fireteam AI.

use crate::ballistics::{Cartridge, Projectile, Side, zero_elevation_rad};
use crate::terrain::{Fortress, height};
use glam::{Vec2, Vec3, vec3};
use gunfight_sim::{
    body::rig::{Part, Stand, pose},
    content::people::RigDef,
};

/// Coordinate bridge: Gameta Y-up (`x, y, z`) -> Gunfight Z-up (`x, -z, y`).
pub fn to_sim(p: Vec3) -> Vec3 {
    vec3(p.x, -p.z, p.y)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stance {
    Stand,
    Crouch,
    Prone,
}

impl Stance {
    pub fn eye_height(self) -> f32 {
        match self {
            Self::Stand => 1.65,
            Self::Crouch => 1.12,
            Self::Prone => 0.38,
        }
    }

    pub fn body_height(self) -> f32 {
        match self {
            Self::Stand => 1.75,
            Self::Crouch => 1.24,
            Self::Prone => 0.52,
        }
    }

    pub fn walk_speed(self) -> f32 {
        match self {
            Self::Stand => 4.4,
            Self::Crouch => 2.6,
            Self::Prone => 1.25,
        }
    }

    pub fn recoil_scale(self) -> f32 {
        match self {
            Self::Stand => 1.0,
            Self::Crouch => 0.62,
            Self::Prone => 0.28,
        }
    }

    pub fn sway_scale(self) -> f32 {
        match self {
            Self::Stand => 1.0,
            Self::Crouch => 0.55,
            Self::Prone => 0.22,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stand => "STAND",
            Self::Crouch => "CROUCH",
            Self::Prone => "PRONE",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FireMode {
    Semi,
    Auto,
}

impl FireMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Semi => "SEMI",
            Self::Auto => "AUTO",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeaponKind {
    M4A1,
    M110,
    Saw,
    Ak74,
    Pkm,
}

impl WeaponKind {
    pub fn cartridge(self) -> Cartridge {
        match self {
            Self::M4A1 | Self::Saw | Self::Ak74 => Cartridge::Nato556,
            Self::M110 => Cartridge::Nato762,
            Self::Pkm => Cartridge::R762x54,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::M4A1 => "M4A1 5.56",
            Self::M110 => "M110 DMR 7.62",
            Self::Saw => "M249 SAW",
            Self::Ak74 => "AK-74M",
            Self::Pkm => "PKM 7.62x54R",
        }
    }

    pub fn rpm(self) -> f32 {
        match self {
            Self::M4A1 => 760.0,
            Self::M110 => 280.0,
            Self::Saw => 780.0,
            Self::Ak74 => 620.0,
            Self::Pkm => 640.0,
        }
    }

    pub fn recoil_pitch(self) -> f32 {
        match self {
            Self::M4A1 => 0.017,
            Self::M110 => 0.031,
            Self::Saw => 0.014,
            Self::Ak74 => 0.020,
            Self::Pkm => 0.024,
        }
    }

    pub fn mag_cap(self) -> u8 {
        match self {
            Self::M4A1 | Self::Ak74 => 30,
            Self::M110 => 20,
            Self::Saw | Self::Pkm => 100,
        }
    }

    pub fn optic_fov_deg(self, zoomed: bool) -> f32 {
        match self {
            Self::M4A1 => {
                if zoomed {
                    19.0
                } else {
                    42.0
                }
            } // 4x ACOG vs 1x CCO
            Self::M110 => {
                if zoomed {
                    10.5
                } else {
                    22.0
                }
            } // 6x Mil-Dot vs 3x
            _ => 45.0,
        }
    }
}

/// Magazine-retained rifle state (no magical ammo pool teleportation).
#[derive(Clone, Debug)]
pub struct RifleState {
    pub kind: WeaponKind,
    pub mode: FireMode,
    pub mags: Vec<u8>,
    pub active_mag: usize,
    pub zero_m: u16,
    pub optic_zoomed: bool,
    pub cooldown: f32,
    pub reload_t: f32,
    pub shot_counter: u32,
}

impl RifleState {
    pub fn new(kind: WeaponKind, num_mags: usize) -> Self {
        let cap = kind.mag_cap();
        let mode = match kind {
            WeaponKind::M4A1 => FireMode::Semi,
            WeaponKind::M110 => FireMode::Semi,
            _ => FireMode::Auto,
        };
        Self {
            kind,
            mode,
            mags: vec![cap; num_mags.max(1)],
            active_mag: 0,
            zero_m: if matches!(kind, WeaponKind::M110) {
                200
            } else {
                100
            },
            optic_zoomed: matches!(kind, WeaponKind::M110),
            cooldown: 0.0,
            reload_t: 0.0,
            shot_counter: 0,
        }
    }

    pub fn rounds(&self) -> u8 {
        self.mags.get(self.active_mag).copied().unwrap_or(0)
    }

    pub fn reserve_mags(&self) -> usize {
        self.mags
            .iter()
            .enumerate()
            .filter(|&(i, &r)| i != self.active_mag && r > 0)
            .count()
    }

    pub fn can_fire(&self) -> bool {
        self.reload_t <= 0.0 && self.cooldown <= 0.0 && self.rounds() > 0
    }

    pub fn consume_round(&mut self) -> bool {
        if !self.can_fire() {
            return false;
        }
        if let Some(m) = self.mags.get_mut(self.active_mag) {
            *m = m.saturating_sub(1);
            self.cooldown = 60.0 / self.kind.rpm();
            self.shot_counter = self.shot_counter.wrapping_add(1);
            return true;
        }
        false
    }

    /// Start tactical/dry reload, selecting the fullest remaining magazine.
    pub fn start_reload(&mut self) -> bool {
        if self.reload_t > 0.0 {
            return false;
        }
        let best = self
            .mags
            .iter()
            .enumerate()
            .filter(|&(i, &r)| i != self.active_mag && r > 0)
            .max_by_key(|&(_, &r)| r)
            .map(|(i, _)| i);
        let Some(next) = best else {
            return false;
        };
        let dry = self.rounds() == 0;
        self.reload_t = if dry { 2.35 } else { 1.75 };
        self.active_mag = next;
        true
    }

    pub fn adjust_zero(&mut self, delta: i16) {
        let max_z: i16 = if matches!(self.kind, WeaponKind::M110) {
            500
        } else {
            400
        };
        let next = (self.zero_m as i16 + delta).clamp(100, max_z);
        self.zero_m = next as u16;
    }

    pub fn toggle_mode(&mut self) {
        if matches!(self.kind, WeaponKind::M4A1) {
            self.mode = match self.mode {
                FireMode::Semi => FireMode::Auto,
                FireMode::Auto => FireMode::Semi,
            };
        }
    }

    pub fn zero_pitch(&self) -> f32 {
        zero_elevation_rad(self.kind.cartridge(), self.zero_m as f32)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Trauma {
    pub blood: f32,
    pub bleed: f32,
    pub plate: f32,
    pub bandages: u8,
    pub bandaging: f32,
    pub suppression: f32,
}

impl Default for Trauma {
    fn default() -> Self {
        Self {
            blood: 100.0,
            bleed: 0.0,
            plate: 100.0,
            bandages: 4,
            bandaging: 0.0,
            suppression: 0.0,
        }
    }
}

impl Trauma {
    pub fn alive(self) -> bool {
        self.blood > 0.0
    }

    pub fn apply_hit(&mut self, part: Part, energy_j: f32) {
        let mult = match part {
            Part::Head => 2.8,
            Part::Torso => {
                // Level IV ceramic plate stops rifle fire while intact
                if self.plate > 10.0 && energy_j < 4_200.0 {
                    let absorb = (energy_j / 65.0).min(self.plate);
                    self.plate = (self.plate - absorb).max(0.0);
                    self.suppression = (self.suppression + 0.45).min(1.0);
                    self.blood = (self.blood - 4.5).max(0.0); // blunt back-face trauma
                    return;
                }
                1.35
            }
            Part::Pelvis => 1.1,
            _ => 0.55,
        };
        let dmg = (energy_j / 55.0) * mult;
        self.blood = (self.blood - dmg).max(0.0);
        self.bleed = (self.bleed + dmg * 0.065).min(6.0);
        self.suppression = (self.suppression + 0.55).min(1.0);
    }

    pub fn apply_blast(&mut self, injury: f32) {
        if injury <= 0.5 {
            return;
        }
        let mitigated = if self.plate > 15.0 {
            injury * 0.65
        } else {
            injury
        };
        self.plate = (self.plate - injury * 0.35).max(0.0);
        self.blood = (self.blood - mitigated).max(0.0);
        if mitigated > 12.0 {
            self.bleed = (self.bleed + mitigated * 0.05).min(5.0);
        }
        self.suppression = (self.suppression + (injury / 45.0).min(0.95)).min(1.0);
    }

    pub fn start_bandage(&mut self) -> bool {
        if self.bleed > 0.05 && self.bandages > 0 && self.bandaging <= 0.0 {
            self.bandaging = 2.2;
            return true;
        }
        false
    }

    pub fn step(&mut self, dt: f32) {
        if self.bleed > 0.0 && self.alive() {
            self.blood = (self.blood - self.bleed * dt).max(0.0);
        }
        if self.bandaging > 0.0 {
            self.bandaging = (self.bandaging - dt).max(0.0);
            if self.bandaging <= 0.0 {
                self.bleed = 0.0;
                self.bandages = self.bandages.saturating_sub(1);
                self.blood = (self.blood + 12.0).min(100.0);
            }
        }
        self.suppression = (self.suppression - dt * 0.24).max(0.0);
    }
}

/// Drifting volumetric-style smoke screen that physically occludes AI sightlines.
#[derive(Clone, Copy, Debug)]
pub struct SmokeCloud {
    pub pos: Vec3,
    pub age: f32,
    pub max_age: f32,
}

impl SmokeCloud {
    pub fn new(pos: Vec3) -> Self {
        Self {
            pos,
            age: 0.0,
            max_age: 34.0,
        }
    }

    pub fn radius(self) -> f32 {
        let grow = (self.age / 3.2).clamp(0.0, 1.0);
        let fade = ((self.max_age - self.age) / 5.0).clamp(0.0, 1.0);
        (1.0 + 6.4 * grow) * fade
    }

    pub fn step(&mut self, wind: Vec2, dt: f32) {
        self.age += dt;
        self.pos.x += wind.x * 0.14 * dt;
        self.pos.z += wind.y * 0.14 * dt;
        self.pos.y = height(self.pos.x, self.pos.z) + 1.4 + (self.age * 0.08).min(1.8);
    }

    pub fn alive(self) -> bool {
        self.age < self.max_age
    }
}

/// Returns true if segment `a -> b` passes through any active smoke cloud.
pub fn smoke_occludes(clouds: &[SmokeCloud], a: Vec3, b: Vec3) -> bool {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 < 1e-4 {
        return false;
    }
    for c in clouds {
        let r = c.radius();
        if r < 1.2 {
            continue;
        }
        let t = ((c.pos - a).dot(ab) / len2).clamp(0.0, 1.0);
        let closest = a + ab * t;
        if closest.distance_squared(c.pos) < r * r {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FxKind {
    MuzzleFlash,
    Dust,
    Sparks,
    Fireball,
    Blood,
}

#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub kind: FxKind,
}

impl Effect {
    pub fn step(&mut self, dt: f32) {
        self.age += dt;
        self.pos += self.vel * dt;
        self.vel *= (1.0 - dt * 1.8).max(0.0);
        if matches!(self.kind, FxKind::Dust | FxKind::Fireball) {
            self.pos.y += dt * 0.9;
        }
    }

    pub fn alive(self) -> bool {
        self.age < self.life
    }
}

/// Scheduled 81 mm mortar fire mission (3-round FFE salvo).
#[derive(Clone, Copy, Debug)]
pub struct MortarRound {
    pub target: Vec3,
    pub eta: f32,
    pub whistled: bool,
    pub spawned: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SquadOrder {
    Follow,
    Hold,
    Suppress(Vec3),
    Assault,
}

impl SquadOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::Follow => "F1 FOLLOW",
            Self::Hold => "F2 HOLD OVERWATCH",
            Self::Suppress(_) => "F3 SUPPRESS TARGET",
            Self::Assault => "F4 ASSAULT COMPOUND",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    SawGunner,
    Rifleman,
    Marksman,
    BunkerMg,
    TowerSniper,
    Guard,
    TechGunner,
}

#[derive(Clone, Debug)]
pub struct Soldier {
    pub id: usize,
    pub callsign: &'static str,
    pub side: Side,
    pub role: Role,
    pub weapon: WeaponKind,
    pub feet: Vec3,
    pub yaw: f32,
    pub stance: Stance,
    pub stride: f32,
    pub speed: f32,
    pub trauma: Trauma,
    pub fire_cd: f32,
    pub burst_left: u8,
    pub alert: f32,
    pub muzzle_flash: f32,
    pub last_seen_enemy: Option<Vec3>,
    pub spotted_timer: f32,
    pub shot_count: u32,
}

impl Soldier {
    pub fn alive(&self) -> bool {
        self.trauma.alive()
    }

    pub fn eye(&self) -> Vec3 {
        self.feet + Vec3::Y * self.stance.eye_height()
    }

    pub fn stand(&self) -> Stand {
        let sim_facing = std::f32::consts::FRAC_PI_2 - self.yaw;
        let (drop, crawl) = if !self.alive() {
            (0.65, 1.0)
        } else {
            match self.stance {
                Stance::Stand => (0.0, 0.0),
                Stance::Crouch => (0.48, 0.0),
                Stance::Prone => (0.62, 0.92),
            }
        };
        let (s, c) = sim_facing.sin_cos();
        Stand {
            at: to_sim(self.feet),
            facing: sim_facing,
            chest: sim_facing,
            speed: if self.alive() { self.speed } else { 0.0 },
            stride: self.stride,
            way: vec3(c, s, 0.0),
            feet: [sim_facing; 2],
            drop,
            crawl,
            lean: 0.0,
            lift: [0.0; 2],
            left: None,
            right: None,
        }
    }

    /// Exact articulated capsule raycast via Gunfight's `Rig::ray`.
    pub fn ray_hit(
        &self,
        rig_def: &RigDef,
        from: Vec3,
        dir: Vec3,
        len: f32,
    ) -> Option<(Part, f32)> {
        if !self.alive() {
            return None;
        }
        // Quick bounding-sphere reject before posing full rig
        let center = self.feet + Vec3::Y * (self.stance.body_height() * 0.5);
        let to_c = center - from;
        let proj = to_c.dot(dir).clamp(0.0, len);
        if (from + dir * proj).distance_squared(center) > 2.25 {
            return None;
        }
        let rig = pose(rig_def, &self.stand());
        rig.ray(
            rig_def,
            (to_sim(from), to_sim(dir).normalize_or(Vec3::Y), len),
        )
    }
}

/// Build the initial BLUFOR fireteam + OPFOR defended valley garrison.
pub fn spawn_forces() -> Vec<Soldier> {
    let mut list = Vec::new();
    let mut add = |callsign: &'static str,
                   side: Side,
                   role: Role,
                   weapon: WeaponKind,
                   x: f32,
                   y_off: f32,
                   z: f32,
                   yaw: f32,
                   stance: Stance| {
        let id = list.len();
        let gy = height(x, z) + y_off;
        let pos = vec3(x, gy, z);
        list.push(Soldier {
            id,
            callsign,
            side,
            role,
            weapon,
            feet: pos,
            yaw,
            stance,
            stride: 0.0,
            speed: 0.0,
            trauma: Trauma::default(),
            fire_cd: 0.35 + (id as f32 * 0.17) % 0.6,
            burst_left: 0,
            alert: if side == Side::Blufor { 1.0 } else { 0.35 },
            muzzle_flash: 0.0,
            last_seen_enemy: None,
            spotted_timer: 0.0,
            shot_count: 0,
        });
    };

    // BLUFOR Fireteam Alpha on South Overwatch Ridge (facing north, yaw = 0)
    add(
        "ALPHA 1-2",
        Side::Blufor,
        Role::SawGunner,
        WeaponKind::Saw,
        -5.2,
        0.0,
        102.2,
        0.0,
        Stance::Crouch,
    );
    add(
        "ALPHA 1-3",
        Side::Blufor,
        Role::Rifleman,
        WeaponKind::M4A1,
        4.8,
        0.0,
        102.5,
        0.0,
        Stance::Crouch,
    );
    add(
        "ALPHA 1-4",
        Side::Blufor,
        Role::Marksman,
        WeaponKind::M110,
        -10.5,
        0.0,
        103.5,
        0.12,
        Stance::Prone,
    );

    // OPFOR Garrison (facing south, yaw = PI)
    let south = std::f32::consts::PI;
    // 1-2: West & East Sandbag Bunker PKM Gunners
    add(
        "OPFOR MG-W",
        Side::Opfor,
        Role::BunkerMg,
        WeaponKind::Pkm,
        -21.0,
        0.16,
        15.6,
        south - 0.12,
        Stance::Stand,
    );
    add(
        "OPFOR MG-E",
        Side::Opfor,
        Role::BunkerMg,
        WeaponKind::Pkm,
        24.0,
        0.16,
        13.6,
        south + 0.15,
        Stance::Stand,
    );
    // 3: Concrete Watchtower Sniper (elevated y = +8.05 m)
    add(
        "OPFOR SNIPER",
        Side::Opfor,
        Role::TowerSniper,
        WeaponKind::M110,
        -32.0,
        8.05,
        -21.6,
        south - 0.18,
        Stance::Crouch,
    );
    // 4-5: Roadblock Checkpoint Guards
    add(
        "OPFOR CHK-W",
        Side::Opfor,
        Role::Guard,
        WeaponKind::Ak74,
        -6.5,
        0.0,
        36.2,
        south,
        Stance::Crouch,
    );
    add(
        "OPFOR CHK-E",
        Side::Opfor,
        Role::Guard,
        WeaponKind::Ak74,
        7.2,
        0.0,
        36.2,
        south,
        Stance::Crouch,
    );
    // 6: Timber Guard Shack Sentry (wall-bangable!)
    add(
        "OPFOR SHACK",
        Side::Opfor,
        Role::Guard,
        WeaponKind::Ak74,
        13.5,
        0.16,
        34.4,
        south,
        Stance::Stand,
    );
    // 7: Armored Technical Gunner
    add(
        "OPFOR TECH",
        Side::Opfor,
        Role::TechGunner,
        WeaponKind::Pkm,
        32.0,
        1.35,
        -7.8,
        south + 0.25,
        Stance::Stand,
    );
    // 8: Command HQ 2nd-floor window shooter
    add(
        "OPFOR HQ-2F",
        Side::Opfor,
        Role::Marksman,
        WeaponKind::Ak74,
        -2.5,
        3.35,
        -8.8,
        south,
        Stance::Stand,
    );
    // 9: Command HQ Interior Comms Guard
    add(
        "OPFOR HQ-1F",
        Side::Opfor,
        Role::Guard,
        WeaponKind::Ak74,
        2.2,
        0.2,
        -13.2,
        south,
        Stance::Stand,
    );
    // 10: North QRF Patrol
    add(
        "OPFOR QRF",
        Side::Opfor,
        Role::Rifleman,
        WeaponKind::Ak74,
        -12.0,
        0.0,
        -32.0,
        south,
        Stance::Stand,
    );

    list
}

/// Deterministic LCG helper for AI dispersion and bursts (zero external RNG dep).
pub fn next_rand(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed >> 8) as f32) / 16_777_216.0
}

/// Step all AI soldiers: sightlines (occluded by terrain/buildings/smoke),
/// suppression cover-seeking, squad orders, ballistic lead & firing.
#[allow(clippy::too_many_arguments)]
pub fn step_ai(
    soldiers: &mut [Soldier],
    player_feet: Vec3,
    player_eye: Vec3,
    player_alive: bool,
    order: SquadOrder,
    fortress: &Fortress,
    smokes: &[SmokeCloud],
    dt: f32,
    rng: &mut u32,
    out_shots: &mut Vec<(Projectile, Vec3, WeaponKind)>,
    out_radio: &mut Vec<String>,
) {
    // Snapshot alive unit eyes for target acquisition without borrow conflicts
    let mut snapshots: Vec<(usize, Side, Vec3, bool)> = Vec::with_capacity(soldiers.len() + 1);
    for s in soldiers.iter() {
        snapshots.push((s.id, s.side, s.eye(), s.alive()));
    }

    for s in soldiers.iter_mut() {
        s.trauma.step(dt);
        s.muzzle_flash = (s.muzzle_flash - dt * 12.0).max(0.0);
        s.fire_cd = (s.fire_cd - dt).max(0.0);
        s.spotted_timer = (s.spotted_timer - dt).max(0.0);

        if !s.alive() {
            s.speed = 0.0;
            continue;
        }

        // 1. Target acquisition using real terrain + block + smoke LOS
        let my_eye = s.eye();
        let mut best_target: Option<(Vec3, f32)> = None;

        // OPFOR can target player
        if s.side == Side::Opfor && player_alive {
            let d = my_eye.distance(player_eye);
            if d < 210.0
                && !smoke_occludes(smokes, my_eye, player_eye)
                && fortress.line_of_sight(my_eye, player_eye)
            {
                best_target = Some((player_eye, d));
            }
        }

        // Check enemy AI units
        for &(other_id, other_side, other_eye, other_alive) in &snapshots {
            if !other_alive || other_side == s.side || other_id == s.id {
                continue;
            }
            let d = my_eye.distance(other_eye);
            let max_vis = if matches!(s.role, Role::TowerSniper | Role::Marksman | Role::BunkerMg) {
                235.0
            } else {
                185.0
            };
            if d < max_vis
                && best_target.is_none_or(|(_, bd)| d < bd)
                && !smoke_occludes(smokes, my_eye, other_eye)
                && fortress.line_of_sight(my_eye, other_eye)
            {
                best_target = Some((other_eye, d));
            }
        }

        if let Some((tpos, _)) = best_target {
            if s.side == Side::Blufor && s.last_seen_enemy.is_none() && out_radio.len() < 4 {
                let to = tpos - my_eye;
                let bearing = ((to.x.atan2(-to.z)).to_degrees().rem_euclid(360.0)) as u32;
                let dist = to.length() as u32;
                out_radio.push(format!(
                    "{}: CONTACT! BEARING {:03}, {}M!",
                    s.callsign, bearing, dist
                ));
            }
            s.last_seen_enemy = Some(tpos);
            s.alert = 1.0;
        } else {
            s.alert = (s.alert - dt * 0.08).max(0.25);
        }

        // 2. Suppression response: drop stance when pinned by incoming fire
        let suppressed = s.trauma.suppression > 0.42;
        if suppressed {
            s.stance = match s.role {
                Role::BunkerMg | Role::TechGunner => Stance::Crouch,
                _ => Stance::Prone,
            };
        } else if s.side == Side::Blufor {
            s.stance = match order {
                SquadOrder::Hold | SquadOrder::Suppress(_) => {
                    if matches!(s.role, Role::Marksman) {
                        Stance::Prone
                    } else {
                        Stance::Crouch
                    }
                }
                SquadOrder::Follow | SquadOrder::Assault => Stance::Stand,
            };
        } else {
            s.stance = match s.role {
                Role::BunkerMg | Role::TechGunner | Role::Guard => Stance::Stand,
                Role::TowerSniper => Stance::Crouch,
                _ => Stance::Crouch,
            };
        }

        // 3. Movement goal
        let mut goal: Option<Vec3> = None;
        if s.side == Side::Blufor {
            let slot_offset = match s.role {
                Role::SawGunner => vec3(-5.0, 0.0, 1.5),
                Role::Rifleman => vec3(5.0, 0.0, 1.8),
                _ => vec3(-9.5, 0.0, 3.0),
            };
            match order {
                SquadOrder::Follow => {
                    let target = player_feet + slot_offset;
                    if s.feet.distance(target) > 3.2 {
                        goal = Some(target);
                    }
                }
                SquadOrder::Hold | SquadOrder::Suppress(_) => {}
                SquadOrder::Assault => {
                    let assault_pt = vec3(slot_offset.x * 1.4, 0.0, -4.0);
                    if s.feet.distance(assault_pt) > 4.0 && !suppressed {
                        goal = Some(assault_pt);
                    }
                }
            }
        } else if matches!(s.role, Role::Rifleman) && s.alert > 0.6 && !suppressed {
            // North QRF advances toward the compound courtyard when alerted
            let qrf_pt = vec3(-8.0, 0.0, 6.0);
            if s.feet.distance(qrf_pt) > 4.0 {
                goal = Some(qrf_pt);
            }
        }

        if let Some(g) = goal {
            let delta = Vec2::new(g.x - s.feet.x, g.z - s.feet.z);
            let dist = delta.length();
            if dist > 0.3 {
                let spd = s.stance.walk_speed() * 0.92;
                let step_xz = (delta / dist) * (spd * dt).min(dist);
                let prev = s.feet;
                s.feet = fortress.move_body(s.feet, step_xz, s.stance.body_height());
                let moved = Vec2::new(s.feet.x - prev.x, s.feet.z - prev.z).length();
                s.speed = moved / dt.max(1e-4);
                s.stride += moved * 4.2;
                if best_target.is_none() {
                    s.yaw = step_xz.x.atan2(-step_xz.y);
                }
            }
        } else {
            s.speed = 0.0;
        }

        // 4. Aiming & ballistic firing (including SquadOrder::Suppress!)
        let fire_target = if s.side == Side::Blufor {
            match order {
                SquadOrder::Suppress(pt) => Some(pt),
                _ => best_target.map(|(p, _)| p),
            }
        } else {
            best_target.map(|(p, _)| p)
        };

        if let Some(target_pos) = fire_target {
            let to = target_pos - my_eye;
            let dist = to.length().max(1.0);
            let desired_yaw = to.x.atan2(-to.z);
            s.yaw = desired_yaw;

            // Only shoot if not pinned flat behind cover (heavy suppression halves fire rate)
            let can_shoot = s.fire_cd <= 0.0 && (!suppressed || next_rand(rng) < 0.25);
            if can_shoot {
                let cart = s.weapon.cartridge();
                let elev = zero_elevation_rad(cart, dist);
                let aim_dir = (to / dist + Vec3::Y * elev).normalize_or(Vec3::NEG_Z);

                // Dispersion scales with suppression, movement, and weapon role
                let base_spread = match s.role {
                    Role::TowerSniper | Role::Marksman => 0.009,
                    Role::SawGunner | Role::BunkerMg | Role::TechGunner => 0.022,
                    _ => 0.018,
                };
                let spread =
                    base_spread * (1.0 + s.trauma.suppression * 2.8) * (1.0 + s.speed * 0.18);
                let rx = (next_rand(rng) - 0.5) * 2.0 * spread;
                let ry = (next_rand(rng) - 0.5) * 2.0 * spread;
                let right = Vec3::Y.cross(-aim_dir).normalize_or(Vec3::X);
                let shot_dir = (aim_dir + right * rx + Vec3::Y * ry).normalize_or(aim_dir);

                let muzzle = my_eye + shot_dir * 0.62 - Vec3::Y * 0.08;
                s.shot_count = s.shot_count.wrapping_add(1);
                let tracer = matches!(s.role, Role::SawGunner | Role::BunkerMg | Role::TechGunner)
                    || s.shot_count.is_multiple_of(3);

                let proj = Projectile::spawn(muzzle, shot_dir, cart, s.side, Some(s.id), tracer);
                out_shots.push((proj, muzzle, s.weapon));
                s.muzzle_flash = 1.0;

                // Manage bursts vs tactical pauses so firefights sound authentically Arma
                if s.burst_left > 0 {
                    s.burst_left -= 1;
                    s.fire_cd = 60.0 / s.weapon.rpm() * (1.05 + next_rand(rng) * 0.35);
                } else {
                    s.burst_left = match s.role {
                        Role::SawGunner | Role::BunkerMg | Role::TechGunner => {
                            3 + (next_rand(rng) * 4.0) as u8
                        }
                        Role::TowerSniper | Role::Marksman => 0,
                        _ => 1 + (next_rand(rng) * 2.0) as u8,
                    };
                    s.fire_cd = match s.role {
                        Role::SawGunner | Role::BunkerMg | Role::TechGunner => {
                            0.85 + next_rand(rng) * 0.85
                        }
                        Role::TowerSniper => 1.65 + next_rand(rng) * 1.1,
                        _ => 1.05 + next_rand(rng) * 1.15,
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magazine_cycling_retains_partial_mags_and_loads_fullest() {
        let mut r = RifleState::new(WeaponKind::M4A1, 3);
        assert_eq!(r.rounds(), 30);
        for _ in 0..10 {
            assert!(r.consume_round());
            r.cooldown = 0.0;
        }
        assert_eq!(r.rounds(), 20);
        assert!(r.start_reload());
        assert_eq!(r.rounds(), 30);
        // The partial 20-round magazine is retained in reserve
        assert!(r.mags.contains(&20));
    }

    #[test]
    fn smoke_cloud_occludes_line_of_sight() {
        let a = vec3(0.0, 1.6, 50.0);
        let b = vec3(0.0, 1.6, 0.0);
        let mut cloud = SmokeCloud::new(vec3(0.0, 1.6, 25.0));
        cloud.age = 4.0;
        assert!(
            smoke_occludes(&[cloud], a, b),
            "deployed smoke between observer and target must block LOS"
        );
        assert!(
            !smoke_occludes(&[cloud], a, vec3(30.0, 1.6, 0.0)),
            "off-axis line of sight must stay clear"
        );
    }

    #[test]
    fn trauma_plate_stops_first_556_torso_hit_and_bleed_requires_bandage() {
        let mut t = Trauma::default();
        t.apply_hit(Part::Torso, 1_750.0);
        assert!(
            t.blood > 90.0,
            "intact ceramic plate should stop 5.56 torso shot"
        );
        assert!(t.plate < 100.0, "plate must degrade when stopping a round");
        // Penetrating limb hit causes bleeding until bandaged
        t.apply_hit(Part::ThighL, 1_600.0);
        assert!(t.bleed > 0.0);
        let blood_before = t.blood;
        t.step(1.0);
        assert!(
            t.blood < blood_before,
            "active bleed must drain blood over time"
        );
        assert!(t.start_bandage());
        t.step(2.5);
        assert_eq!(t.bleed, 0.0, "completed bandage must halt bleeding");
    }
}
