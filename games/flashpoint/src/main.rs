//! Flashpoint: Operation Iron Ridge — native tactical milsim FPS on Gameta.
//!
//! Combined-arms infantry combat across a 520 m ridge-and-valley theater with
//! real external/terminal/acoustic ballistics, articulated Gunfight hit-zones,
//! destructible fortifications, smoke-occluded AI sightlines, fireteam orders
//! and 81 mm mortar fire support.

mod ballistics;
mod combat;
mod render;
mod scene;
mod sound;
mod terrain;

use ballistics::{AcousticWave, Cartridge, Projectile, Side, WaveKind, blast_injury, penetrate};
use combat::{
    Effect, FireMode, FxKind, MortarRound, RifleState, SmokeCloud, Soldier, SquadOrder, Stance,
    Trauma, WeaponKind, next_rand, smoke_occludes, spawn_forces, step_ai,
};
use glam::{Vec2, Vec3, vec3};
use gunfight_sim::content::people::RigDef;
use scene::Mesh;
use sound::SfxKind;
use terrain::{COMMS_POS, Fortress, Material, height};
use window::{Button, Capture, Ctx, Input, KeyCode as Key, MouseButton};

pub struct Game {
    draw: Option<render::Draw>,
    audio: Option<sound::Sound>,
    rig: RigDef,
    pub fortress: Fortress,
    pub soldiers: Vec<Soldier>,
    pub projectiles: Vec<Projectile>,
    pub waves: Vec<AcousticWave>,
    pub smokes: Vec<SmokeCloud>,
    pub fx: Vec<Effect>,
    pub mortars: Vec<MortarRound>,
    pub radio: Vec<String>,
    pub eye: view::Eye,
    pub feet: Vec3,
    pub stance: Stance,
    pub eye_h: f32,
    pub lean: f32,
    pub stamina: f32,
    pub stride: f32,
    pub speed: f32,
    pub player: Trauma,
    pub rifles: [RifleState; 2],
    pub active_slot: usize,
    pub ads: f32,
    pub recoil_kick: f32,
    pub player_flash: f32,
    pub frags: u8,
    pub smokes_left: u8,
    pub mortar_salvos: u8,
    pub mortar_cd: f32,
    pub order: SquadOrder,
    pub wind: Vec2,
    pub lased_range_m: Option<f32>,
    pub map_open: bool,
    pub time: f32,
    rng: u32,
    c4_planted: bool,
    c4_timer: f32,
}

impl Game {
    fn new() -> Result<Self, String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../gunfight/assets/data");
        let content = gunfight_sim::Content::load(&dir).map_err(|e| e.to_string())?;
        Ok(Self::with_rig(content.people.rig))
    }

    fn with_rig(rig: RigDef) -> Self {
        let start_x = 0.0;
        let start_z = 104.5;
        let feet = vec3(start_x, height(start_x, start_z), start_z);
        let eye_pos = feet + Vec3::Y * Stance::Stand.eye_height();
        // Look north down into the valley radar/comms compound
        let eye = view::Eye::looking(eye_pos, vec3(0.0, -0.11, -1.0));
        Self {
            draw: None,
            audio: None,
            rig,
            fortress: Fortress::build(),
            soldiers: spawn_forces(),
            projectiles: Vec::new(),
            waves: Vec::new(),
            smokes: Vec::new(),
            fx: Vec::new(),
            mortars: Vec::new(),
            radio: vec![
                "OVERLORD: ALPHA 1-1, YOU ARE ON SOUTH OVERWATCH RIDGE.".to_owned(),
                "OVERLORD: DESTROY COMMS ARRAY AT GRID 03 03 AND CLEAR OPFOR.".to_owned(),
                "ALPHA 1-2: SAW UP. GIVE US A TARGET [F3] OR CALL 81MM [X].".to_owned(),
            ],
            eye,
            feet,
            stance: Stance::Stand,
            eye_h: Stance::Stand.eye_height(),
            lean: 0.0,
            stamina: 1.0,
            stride: 0.0,
            speed: 0.0,
            player: Trauma::default(),
            rifles: [
                RifleState::new(WeaponKind::M4A1, 5),
                RifleState::new(WeaponKind::M110, 4),
            ],
            active_slot: 0,
            ads: 0.0,
            recoil_kick: 0.0,
            player_flash: 0.0,
            frags: 3,
            smokes_left: 3,
            mortar_salvos: 3,
            mortar_cd: 0.0,
            order: SquadOrder::Hold,
            wind: Vec2::new(3.4, 0.8),
            lased_range_m: None,
            map_open: false,
            time: 0.0,
            rng: 0x0f1a_5907,
            c4_planted: false,
            c4_timer: 0.0,
        }
    }

    fn reset(&mut self) {
        let draw = self.draw.take();
        let audio = self.audio.take();
        let rig = self.rig.clone();
        *self = Self::with_rig(rig);
        self.draw = draw;
        self.audio = audio;
    }

    pub fn active_rifle(&self) -> &RifleState {
        self.rifles.get(self.active_slot).unwrap_or(&self.rifles[0])
    }

    fn active_rifle_mut(&mut self) -> &mut RifleState {
        if self.active_slot >= self.rifles.len() {
            self.active_slot = 0;
        }
        if self.active_slot == 1 {
            &mut self.rifles[1]
        } else {
            &mut self.rifles[0]
        }
    }

    pub fn current_fov_deg(&self) -> f32 {
        let base = 68.0;
        let rifle = self.active_rifle();
        let target = rifle.kind.optic_fov_deg(rifle.optic_zoomed);
        base + (target - base) * self.ads
    }

    pub fn camera_eye(&self) -> view::Eye {
        let mut e = self.eye;
        let right = e.right();
        e.pos = self.feet + Vec3::Y * self.eye_h + right * (self.lean * 0.34);
        e.roll = self.lean * 0.14;
        // Subtle breathing sway scaled by stance, fatigue & suppression
        let sway_amp = (0.0022 + (1.0 - self.stamina) * 0.0045 + self.player.suppression * 0.005)
            * self.stance.sway_scale()
            * if self.ads > 0.5 { 0.65 } else { 1.0 };
        e.yaw += (self.time * 1.45).sin() * sway_amp;
        e.pitch += (self.time * 2.1).cos() * sway_amp + self.recoil_kick * 0.08;
        e
    }

    pub fn grid_ref(&self, p: Vec3) -> String {
        let gx = (((p.x + 150.0) / 50.0).clamp(0.0, 5.99) as u32) + 1;
        let gz = (((p.z + 150.0) / 50.0).clamp(0.0, 5.99) as u32) + 1;
        format!("0{gx} 0{gz}")
    }

    pub fn mission_complete(&self) -> bool {
        let opfor_alive = self
            .soldiers
            .iter()
            .filter(|s| s.side == Side::Opfor && s.alive())
            .count();
        self.fortress.comms_hp <= 0.0 && opfor_alive <= 2
    }

    pub fn context_prompt(&self) -> Option<String> {
        if self.c4_planted {
            return Some(format!("C4 ARMED — CLEAR AREA! {:.1}S", self.c4_timer));
        }
        if self.fortress.comms_hp > 0.0 && self.feet.distance(COMMS_POS) < 3.4 {
            return Some("[F] PLANT C4 CHARGE ON COMMS ARRAY".to_owned());
        }
        None
    }

    pub fn brightest_flash(&self) -> (Vec3, f32) {
        let mut best = (self.eye.pos, self.player_flash * 1.2);
        for e in &self.fx {
            if matches!(e.kind, FxKind::Fireball | FxKind::MuzzleFlash) && e.alive() {
                let rem = 1.0 - e.age / e.life;
                let intensity = if matches!(e.kind, FxKind::Fireball) {
                    rem * 6.5
                } else {
                    rem * 1.4
                };
                if intensity > best.1 {
                    best = (e.pos, intensity);
                }
            }
        }
        best
    }

    pub fn build_mesh(&self) -> Mesh {
        let mut m = Mesh::default();
        m.fortress_opaque(&self.fortress);
        for s in &self.soldiers {
            m.soldier(&self.rig, s);
        }
        m.combat_opaque(&self.projectiles, &self.fx);

        let cam = self.camera_eye();
        let rifle = self.active_rifle();
        let bob = vec3(
            (self.stride * 1.0).sin() * 0.008 * self.speed.min(1.0),
            (self.stride * 2.0).sin().abs() * 0.007 * self.speed.min(1.0),
            0.0,
        );
        m.viewmodel(
            cam.pos,
            cam.rotation(),
            rifle.kind,
            self.ads,
            self.recoil_kick,
            bob,
            rifle.reload_t,
            self.player_flash,
        );
        m
    }

    fn log_radio(&mut self, msg: String) {
        self.radio.push(msg);
        if self.radio.len() > 8 {
            self.radio.remove(0);
        }
    }

    fn play_sfx(&self, kind: SfxKind, gain: f32, pan: f32) {
        if let Some(snd) = &self.audio {
            snd.trigger(kind, gain, pan);
        }
    }

    fn fire_player_rifle(&mut self) {
        let cam = self.camera_eye();
        let (kind, zero_pitch, shot_num) = {
            let r = self.active_rifle_mut();
            if !r.consume_round() {
                if r.rounds() == 0 && r.reload_t <= 0.0 {
                    self.play_sfx(SfxKind::Click, 0.7, 0.0);
                }
                return;
            }
            (r.kind, r.zero_pitch(), r.shot_counter)
        };

        let fwd = cam.forward();
        let up = cam.up();
        let right = cam.right();

        // Apply calibrated zero elevation + subtle hip-fire dispersion
        let spread = if self.ads > 0.6 {
            0.00045
        } else {
            0.011 * self.stance.sway_scale()
        };
        let rx = (next_rand(&mut self.rng) - 0.5) * 2.0 * spread;
        let ry = (next_rand(&mut self.rng) - 0.5) * 2.0 * spread;
        let dir = (fwd + up * (zero_pitch + ry) + right * rx).normalize_or(fwd);

        // Bore sits 5.5 cm below optic line
        let muzzle = cam.pos + fwd * 0.65 - up * 0.055;
        let tracer = shot_num.is_multiple_of(2);
        let proj = Projectile::spawn(muzzle, dir, kind.cartridge(), Side::Blufor, None, tracer);
        self.projectiles.push(proj);

        self.player_flash = 1.0;
        let kick = kind.recoil_pitch() * self.stance.recoil_scale();
        self.recoil_kick = (self.recoil_kick + kick * 12.0).min(1.6);
        self.eye.pitch = (self.eye.pitch + kick).clamp(-view::PITCH_LIMIT, view::PITCH_LIMIT);
        self.eye.yaw += (next_rand(&mut self.rng) - 0.5) * kick * 0.55;

        self.play_sfx(
            if matches!(kind, WeaponKind::M110) {
                SfxKind::HeavyMg
            } else {
                SfxKind::Rifle
            },
            0.95,
            0.0,
        );
        // Alert nearby OPFOR acoustically
        for s in &mut self.soldiers {
            if s.side == Side::Opfor && s.alive() && s.feet.distance(self.feet) < 190.0 {
                s.alert = 1.0;
            }
        }
    }

    fn throw_ordnance(&mut self, cart: Cartridge) {
        let cam = self.camera_eye();
        let dir = (cam.forward() + Vec3::Y * 0.24).normalize_or(cam.forward());
        let origin = cam.pos + cam.forward() * 0.5;
        self.projectiles.push(Projectile::spawn(
            origin,
            dir,
            cart,
            Side::Blufor,
            None,
            true,
        ));
        self.play_sfx(SfxKind::Click, 0.65, 0.2);
    }

    pub fn call_mortar(&mut self, target: Vec3) -> bool {
        if self.mortar_salvos == 0 || self.mortar_cd > 0.0 {
            return false;
        }
        self.mortar_salvos -= 1;
        self.mortar_cd = 16.0;
        for i in 0..3u32 {
            let spread_x = (next_rand(&mut self.rng) - 0.5) * 14.0;
            let spread_z = (next_rand(&mut self.rng) - 0.5) * 14.0;
            let tx = target.x + spread_x;
            let tz = target.z + spread_z;
            self.mortars.push(MortarRound {
                target: vec3(tx, height(tx, tz), tz),
                eta: 4.0 + i as f32 * 1.45,
                whistled: false,
                spawned: false,
            });
        }
        let grid = self.grid_ref(target);
        self.log_radio(format!(
            "ALPHA 1-1: FIRE MISSION 81MM HE, GRID {grid}, 3 ROUNDS FFE!"
        ));
        self.log_radio("STEEL RAIN: SHOT, OVER — SPLASH IN 4 SECONDS.".to_owned());
        true
    }

    fn detonate(&mut self, pos: Vec3, tnt_kg: f32, breach_radius: f32) {
        // 1. Acoustic blast wave traveling at 343 m/s
        self.waves.push(AcousticWave::new(
            pos,
            WaveKind::Explosion,
            (tnt_kg * 2.2).clamp(0.65, 1.0),
        ));
        // 2. Structural breach & comms/technical destruction
        self.fortress
            .blast_damage(pos, breach_radius, tnt_kg * 135.0);

        // 3. Hopkinson-Cranz blast overpressure on soldiers & player
        for s in &mut self.soldiers {
            if !s.alive() {
                continue;
            }
            let dist = s.eye().distance(pos);
            let occluded = !self.fortress.line_of_sight(pos + Vec3::Y * 0.4, s.eye());
            let inj = blast_injury(dist, tnt_kg, occluded);
            if inj > 0.5 {
                s.trauma.apply_blast(inj);
            }
        }
        let p_dist = self.eye.pos.distance(pos);
        let p_occ = !self
            .fortress
            .line_of_sight(pos + Vec3::Y * 0.4, self.eye.pos);
        let p_inj = blast_injury(p_dist, tnt_kg, p_occ);
        if p_inj > 0.5 {
            self.player.apply_blast(p_inj);
        }

        // 4. Visual fireball & debris dust plume
        self.fx.push(Effect {
            pos: pos + Vec3::Y * 0.6,
            vel: Vec3::Y * 1.5,
            age: 0.0,
            life: 0.65,
            size: breach_radius * 1.8,
            kind: FxKind::Fireball,
        });
        for _ in 0..8 {
            let rx = (next_rand(&mut self.rng) - 0.5) * 9.0;
            let rz = (next_rand(&mut self.rng) - 0.5) * 9.0;
            let ry = 2.0 + next_rand(&mut self.rng) * 7.5;
            self.fx.push(Effect {
                pos: pos + Vec3::Y * 0.4,
                vel: vec3(rx, ry, rz),
                age: 0.0,
                life: 1.5 + next_rand(&mut self.rng) * 1.1,
                size: breach_radius * 0.9,
                kind: FxKind::Dust,
            });
        }

        // 5. High-velocity radial fragmentation shrapnel
        let frag_count = if tnt_kg > 0.4 { 14 } else { 8 };
        for i in 0..frag_count {
            let angle = (i as f32 / frag_count as f32) * std::f32::consts::TAU;
            let pitch = 0.08 + next_rand(&mut self.rng) * 0.35;
            let dir = vec3(angle.cos(), pitch, angle.sin()).normalize();
            let mut frag = Projectile::spawn(
                pos + Vec3::Y * 0.45,
                dir,
                Cartridge::Nato556,
                Side::Blufor,
                None,
                false,
            );
            frag.vel = dir * (480.0 + next_rand(&mut self.rng) * 260.0);
            self.projectiles.push(frag);
        }
    }

    pub fn step_sim(&mut self, dt: f32) {
        self.time += dt;
        self.mortar_cd = (self.mortar_cd - dt).max(0.0);
        self.recoil_kick = (self.recoil_kick - dt * 6.5).max(0.0);
        self.player_flash = (self.player_flash - dt * 15.0).max(0.0);

        for r in &mut self.rifles {
            r.cooldown = (r.cooldown - dt).max(0.0);
            r.reload_t = (r.reload_t - dt).max(0.0);
        }

        self.player.step(dt);

        // C4 countdown on Comms Array
        if self.c4_planted {
            self.c4_timer -= dt;
            if self.c4_timer <= 0.0 {
                self.c4_planted = false;
                self.detonate(COMMS_POS, 1.1, 2.6);
                self.fortress.comms_hp = 0.0;
                self.log_radio("ALPHA 1-1: COMMS ARRAY DESTROYED!".to_owned());
            }
        }

        // Step active smoke clouds
        for c in &mut self.smokes {
            c.step(self.wind, dt);
        }
        self.smokes.retain(|c| c.alive());

        // Step visual FX
        for e in &mut self.fx {
            e.step(dt);
        }
        self.fx.retain(|e| e.alive());

        // Step incoming 81 mm mortar fire missions
        let mut incoming_whistle = false;
        let mut spawn_mortars: Vec<Vec3> = Vec::new();
        for m in &mut self.mortars {
            m.eta -= dt;
            if !m.whistled && m.eta <= 1.65 {
                m.whistled = true;
                incoming_whistle = true;
            }
            if !m.spawned && m.eta <= 1.25 {
                m.spawned = true;
                spawn_mortars.push(m.target);
            }
        }
        if incoming_whistle {
            self.play_sfx(SfxKind::Whistle, 0.85, 0.0);
        }
        for target in spawn_mortars {
            // Spawn physical 81 mm shell descending steeply from 135 m altitude
            let start = target + vec3(-12.0, 138.0, 18.0);
            let dir = (target - start).normalize_or(Vec3::NEG_Y);
            self.projectiles.push(Projectile::spawn(
                start,
                dir,
                Cartridge::Mortar81,
                Side::Blufor,
                None,
                true,
            ));
        }
        self.mortars.retain(|m| m.eta > -0.5);

        // Step AI fireteams & garrison
        let mut ai_shots: Vec<(Projectile, Vec3, WeaponKind)> = Vec::new();
        let mut ai_radio: Vec<String> = Vec::new();
        let cam = self.camera_eye();
        step_ai(
            &mut self.soldiers,
            self.feet,
            cam.pos,
            self.player.alive(),
            self.order,
            &self.fortress,
            &self.smokes,
            dt,
            &mut self.rng,
            &mut ai_shots,
            &mut ai_radio,
        );
        for (proj, muzzle, wep) in ai_shots {
            let kind = if matches!(wep, WeaponKind::Pkm | WeaponKind::M110) {
                WaveKind::HeavyMg
            } else {
                WaveKind::RifleShot
            };
            self.waves.push(AcousticWave::new(muzzle, kind, 0.92));
            self.fx.push(Effect {
                pos: muzzle,
                vel: Vec3::ZERO,
                age: 0.0,
                life: 0.06,
                size: 0.25,
                kind: FxKind::MuzzleFlash,
            });
            self.projectiles.push(proj);
        }
        for msg in ai_radio {
            self.log_radio(msg);
        }

        // Step physical projectiles, penetration, articulated rig hits & supersonic snaps
        let mut detonations: Vec<(Vec3, f32, f32)> = Vec::new();
        let mut new_smokes: Vec<Vec3> = Vec::new();
        let mut pending_snaps: Vec<(f32, f32)> = Vec::new();
        let mut radio_kills: Vec<String> = Vec::new();

        for i in 0..self.projectiles.len() {
            let Some(p) = self.projectiles.get_mut(i) else {
                continue;
            };
            if !p.alive {
                continue;
            }
            p.step(self.wind, dt);
            let seg = p.pos - p.prev_pos;
            let seg_len = seg.length();
            if seg_len < 1e-5 {
                continue;
            }
            let dir = seg / seg_len;
            let spec = p.cartridge.spec();

            // Grenade / smoke fuse timer
            if !spec.is_bullet && spec.fuse_s > 0.0 && p.age >= spec.fuse_s {
                p.alive = false;
                if matches!(p.cartridge, Cartridge::M18Smoke) {
                    new_smokes.push(p.pos);
                } else {
                    detonations.push((p.pos, spec.tnt_kg, spec.breach_radius));
                }
                continue;
            }

            // Supersonic ballistic snap + suppression for incoming enemy bullets near player
            if p.side == Side::Opfor && !p.snapped_player {
                if let Some(d) = p.supersonic_pass(cam.pos, 5.2) {
                    p.snapped_player = true;
                    let pan = (p.pos - cam.pos)
                        .normalize_or(Vec3::X)
                        .dot(cam.right())
                        .clamp(-1.0, 1.0);
                    let intensity = (1.0 - d / 5.2).clamp(0.25, 1.0);
                    pending_snaps.push((intensity, pan));
                    self.player.suppression = (self.player.suppression + intensity * 0.34).min(1.0);
                }
            }

            // Suppress AI soldiers when enemy rounds crack within 4.5 m of them
            if spec.is_bullet {
                for s in &mut self.soldiers {
                    if !s.alive() || s.side == p.side {
                        continue;
                    }
                    if p.supersonic_pass(s.eye(), 4.8).is_some() {
                        s.trauma.suppression = (s.trauma.suppression + 0.32).min(1.0);
                        s.alert = 1.0;
                    }
                }
            }

            // 1. Check terrain + fortress blocks
            let env_hit = self.fortress.raycast(p.prev_pos, dir, seg_len);
            let max_t = env_hit.map_or(seg_len, |h| h.t);

            // 2. Check articulated soldiers via Gunfight's `Rig::ray`
            let mut hit_soldier: Option<(usize, gunfight_sim::body::rig::Part, f32)> = None;
            if spec.is_bullet {
                for (si, s) in self.soldiers.iter().enumerate() {
                    if p.shooter_id == Some(s.id) || !s.alive() {
                        continue;
                    }
                    if let Some((part, t)) = s.ray_hit(&self.rig, p.prev_pos, dir, max_t) {
                        if hit_soldier.is_none_or(|(_, _, bt)| t < bt) {
                            hit_soldier = Some((si, part, t));
                        }
                    }
                }
            }

            // 3. Check player body hit (for enemy rounds)
            let mut hit_player_t: Option<f32> = None;
            if spec.is_bullet && p.side == Side::Opfor && self.player.alive() {
                let p_center = self.feet + Vec3::Y * (self.stance.body_height() * 0.55);
                let to_c = p_center - p.prev_pos;
                let proj = to_c.dot(dir).clamp(0.0, max_t);
                let closest = p.prev_pos + dir * proj;
                if closest.distance(p_center) < 0.34 {
                    hit_player_t = Some(proj);
                }
            }

            if let Some(pt) = hit_player_t {
                if hit_soldier.is_none_or(|(_, _, st)| pt < st) {
                    let energy = p.kinetic_energy_j();
                    self.player
                        .apply_hit(gunfight_sim::body::rig::Part::Torso, energy);
                    p.alive = false;
                    continue;
                }
            }

            if let Some((si, part, t)) = hit_soldier {
                let hp = p.prev_pos + dir * t;
                let energy = p.kinetic_energy_j();
                if let Some(s) = self.soldiers.get_mut(si) {
                    let was_alive = s.alive();
                    s.trauma.apply_hit(part, energy);
                    s.spotted_timer = 12.0;
                    if was_alive && !s.alive() {
                        radio_kills.push(format!("TARGET DOWN: {} ({:?})", s.callsign, part));
                    }
                }
                self.fx.push(Effect {
                    pos: hp,
                    vel: -dir * 1.4 + Vec3::Y * 0.8,
                    age: 0.0,
                    life: 0.4,
                    size: 0.25,
                    kind: FxKind::Blood,
                });
                p.alive = false;
                continue;
            }

            // 4. Environment hit: bounce grenades, detonate 81mm mortars, or penetrate/chip cover!
            if let Some(h) = env_hit {
                if matches!(p.cartridge, Cartridge::Mortar81) {
                    p.alive = false;
                    detonations.push((h.point, spec.tnt_kg, spec.breach_radius));
                    continue;
                }
                if !spec.is_bullet {
                    // Hand grenade / smoke canister bounces off terrain and walls
                    p.pos = h.point + h.normal * 0.06;
                    let refl = p.vel - h.normal * (2.0 * p.vel.dot(h.normal));
                    p.vel = refl * 0.38;
                    continue;
                }
                let energy = p.kinetic_energy_j();
                let mut punched = false;
                if let (Some(mat), Some(bidx)) = (h.mat, h.block) {
                    let dmg = energy / 60.0;
                    let chip_r = if mat == Material::Glass {
                        0.2
                    } else if energy > 2_400.0
                        && matches!(mat, Material::Timber | Material::Sandbag | Material::Comms)
                    {
                        spec.breach_radius * 1.6
                    } else {
                        0.0
                    };
                    self.fortress.chip_block(bidx, h.point, dir, chip_r, dmg);

                    if let Some(speed_ratio) = penetrate(energy, h.thickness, mat.stop_j_per_m()) {
                        // Bullet punched cleanly through cover!
                        p.pos = h.point + dir * (h.thickness + 0.04);
                        p.vel *= speed_ratio;
                        punched = true;
                    }
                }
                self.fx.push(Effect {
                    pos: h.point + h.normal * 0.05,
                    vel: h.normal * 2.2 + Vec3::Y * 1.2,
                    age: 0.0,
                    life: 0.55,
                    size: 0.42,
                    kind: if h.mat.is_some_and(|m| m.ricochet_hardness() > 0.6) {
                        FxKind::Sparks
                    } else {
                        FxKind::Dust
                    },
                });
                if !punched {
                    p.alive = false;
                }
            }
        }
        self.projectiles.retain(|p| p.alive);

        for (gain, pan) in pending_snaps {
            self.play_sfx(SfxKind::Snap, gain, pan);
        }
        for msg in radio_kills {
            self.log_radio(msg);
        }
        for sp in new_smokes {
            self.smokes.push(SmokeCloud::new(sp));
            self.log_radio("SMOKE OUT — SCREENING VALLEY SIGHTLINES.".to_owned());
        }
        for (pos, tnt, br) in detonations {
            self.detonate(pos, tnt, br);
        }

        // Advance speed-of-sound acoustic wavefronts (343 m/s)
        let mut arrivals: Vec<(SfxKind, f32, f32)> = Vec::new();
        for w in &mut self.waves {
            if let Some((gain, pan)) = w.advance(dt, cam.pos, cam.right()) {
                let sfx = match w.kind {
                    WaveKind::RifleShot => SfxKind::Rifle,
                    WaveKind::HeavyMg => SfxKind::HeavyMg,
                    WaveKind::Explosion => SfxKind::Blast,
                };
                arrivals.push((sfx, gain, pan));
            }
        }
        self.waves.retain(|w| w.age < 2.2);
        for (sfx, gain, pan) in arrivals {
            self.play_sfx(sfx, gain, pan);
        }

        // Laser rangefinder under crosshair + passive OPFOR spotting
        let lrf = self.fortress.raycast(cam.pos, cam.forward(), 420.0);
        self.lased_range_m = lrf.map(|h| h.t);
        for s in &mut self.soldiers {
            if s.side == Side::Opfor && s.alive() {
                let to_s = s.eye() - cam.pos;
                let d = to_s.length();
                if d < 220.0
                    && to_s.normalize_or(Vec3::NEG_Z).dot(cam.forward()) > 0.965
                    && !smoke_occludes(&self.smokes, cam.pos, s.eye())
                    && self.fortress.line_of_sight(cam.pos, s.eye())
                {
                    s.spotted_timer = 15.0;
                }
            }
        }

        if let Some(snd) = &self.audio {
            let stress = (self.player.suppression * 0.7 + (1.0 - self.player.blood / 100.0) * 0.85)
                .clamp(0.0, 1.0);
            snd.stress.set(stress);
            snd.wind.set((self.wind.length() / 8.0).clamp(0.2, 1.0));
        }
    }
}

impl window::Game for Game {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        self.draw = Some(render::Draw::new(ctx)?);
        self.audio = Some(sound::Sound::open());
        ctx.capture(Capture::Locked);
        Ok(())
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if input.pressed(Button::Key(Key::Escape)) {
            ctx.exit();
            return;
        }
        if input.pressed(Button::Key(Key::F9)) {
            self.reset();
            return;
        }
        if input.pressed(Button::Key(Key::KeyM)) {
            self.map_open = !self.map_open;
        }

        // Mouse look (slower sensitivity under magnified optics!)
        if !self.map_open && self.player.alive() {
            let sens = 1.0 - 0.68 * self.ads;
            self.eye.turn(view::Look::default().turn(input) * sens);
        }

        // Weapon slots & firemode & optic zoom & zeroing
        if input.pressed(Button::Key(Key::Digit1)) {
            self.active_slot = 0;
            self.play_sfx(SfxKind::Click, 0.5, 0.0);
        }
        if input.pressed(Button::Key(Key::Digit2)) {
            self.active_slot = 1;
            self.play_sfx(SfxKind::Click, 0.5, 0.0);
        }
        if input.pressed(Button::Key(Key::KeyB)) {
            self.active_rifle_mut().toggle_mode();
            self.play_sfx(SfxKind::Click, 0.55, 0.0);
        }
        if input.pressed(Button::Key(Key::KeyV)) {
            let r = self.active_rifle_mut();
            r.optic_zoomed = !r.optic_zoomed;
            self.play_sfx(SfxKind::Click, 0.5, 0.0);
        }
        if input.pressed(Button::Key(Key::PageUp)) || input.pressed(Button::Key(Key::BracketRight))
        {
            self.active_rifle_mut().adjust_zero(100);
            self.play_sfx(SfxKind::Click, 0.55, 0.0);
        }
        if input.pressed(Button::Key(Key::PageDown)) || input.pressed(Button::Key(Key::BracketLeft))
        {
            self.active_rifle_mut().adjust_zero(-100);
            self.play_sfx(SfxKind::Click, 0.55, 0.0);
        }
        if input.pressed(Button::Key(Key::KeyR)) && self.active_rifle_mut().start_reload() {
            self.play_sfx(SfxKind::Click, 0.8, 0.0);
        }

        // Stance & self-aid
        if input.pressed(Button::Key(Key::KeyC)) {
            self.stance = if self.stance == Stance::Crouch {
                Stance::Stand
            } else {
                Stance::Crouch
            };
        }
        if input.pressed(Button::Key(Key::KeyZ)) {
            self.stance = if self.stance == Stance::Prone {
                Stance::Stand
            } else {
                Stance::Prone
            };
        }
        if input.pressed(Button::Key(Key::KeyH)) && self.player.start_bandage() {
            self.log_radio("ALPHA 1-1: APPLYING FIELD DRESSING...".to_owned());
        }

        // Tactical ordnance & mortar fire support & C4
        if input.pressed(Button::Key(Key::KeyG)) && self.frags > 0 && self.player.alive() {
            self.frags -= 1;
            self.throw_ordnance(Cartridge::M67Frag);
        }
        if input.pressed(Button::Key(Key::KeyT)) && self.smokes_left > 0 && self.player.alive() {
            self.smokes_left -= 1;
            self.throw_ordnance(Cartridge::M18Smoke);
        }
        if input.pressed(Button::Key(Key::KeyX)) && self.player.alive() {
            let cam = self.camera_eye();
            if let Some(hit) = self.fortress.raycast(cam.pos, cam.forward(), 360.0) {
                self.call_mortar(hit.point);
            }
        }
        if input.pressed(Button::Key(Key::KeyF))
            && !self.c4_planted
            && self.fortress.comms_hp > 0.0
            && self.feet.distance(COMMS_POS) < 3.4
        {
            self.c4_planted = true;
            self.c4_timer = 5.0;
            self.log_radio("ALPHA 1-1: C4 PLANTED ON COMMS ARRAY — 5 SECONDS!".to_owned());
        }

        // Squad Orders (`F1`–`F4`)
        if input.pressed(Button::Key(Key::F1)) {
            self.order = SquadOrder::Follow;
            self.log_radio("ALPHA 1-1: SQUAD, FORM ON ME — BOUNDING!".to_owned());
        }
        if input.pressed(Button::Key(Key::F2)) {
            self.order = SquadOrder::Hold;
            self.log_radio("ALPHA 1-1: SQUAD, HOLD OVERWATCH AND TAKE COVER!".to_owned());
        }
        if input.pressed(Button::Key(Key::F3)) {
            let cam = self.camera_eye();
            let target = self
                .fortress
                .raycast(cam.pos, cam.forward(), 320.0)
                .map_or(cam.pos + cam.forward() * 110.0, |h| h.point);
            self.order = SquadOrder::Suppress(target);
            let grid = self.grid_ref(target);
            self.log_radio(format!(
                "ALPHA 1-2: ROGER, LAYING SUPPRESSING FIRE ON GRID {grid}!"
            ));
        }
        if input.pressed(Button::Key(Key::F4)) {
            self.order = SquadOrder::Assault;
            self.log_radio("ALPHA 1-3: COPY, ASSAULTING THE VALLEY COMPOUND!".to_owned());
        }

        // Smooth ADS, lean, and stance eye height
        let ads_goal = if input.held(Button::Mouse(MouseButton::Right)) && !self.map_open {
            1.0
        } else {
            0.0
        };
        self.ads += (ads_goal - self.ads) * (1.0 - (-14.0 * dt).exp());

        let lean_goal = (if input.held(Button::Key(Key::KeyE)) {
            1.0
        } else {
            0.0
        }) - (if input.held(Button::Key(Key::KeyQ)) {
            1.0
        } else {
            0.0
        });
        self.lean += (lean_goal - self.lean) * (1.0 - (-12.0 * dt).exp());

        self.eye_h += (self.stance.eye_height() - self.eye_h) * (1.0 - (-11.0 * dt).exp());

        // Trigger fire (Semi vs Full-Auto)
        if !self.map_open && self.player.alive() {
            let fire_want = match self.active_rifle().mode {
                FireMode::Semi => input.pressed(Button::Mouse(MouseButton::Left)),
                FireMode::Auto => input.held(Button::Mouse(MouseButton::Left)),
            };
            if fire_want {
                self.fire_player_rifle();
            }
        }

        // Infantry movement & stamina
        let mut mv = Vec2::ZERO;
        if self.player.alive() && !self.map_open {
            let fwd = vec3(self.eye.yaw.sin(), 0.0, -self.eye.yaw.cos());
            let right = vec3(self.eye.yaw.cos(), 0.0, self.eye.yaw.sin());
            let mut wish = Vec3::ZERO;
            if input.held(Button::Key(Key::KeyW)) {
                wish += fwd;
            }
            if input.held(Button::Key(Key::KeyS)) {
                wish -= fwd;
            }
            if input.held(Button::Key(Key::KeyD)) {
                wish += right;
            }
            if input.held(Button::Key(Key::KeyA)) {
                wish -= right;
            }
            let sprinting = input.held(Button::Key(Key::ShiftLeft))
                && wish.length_squared() > 0.01
                && self.stance == Stance::Stand
                && self.stamina > 0.1
                && self.ads < 0.2;
            if sprinting {
                self.stamina = (self.stamina - dt * 0.14).max(0.0);
            } else {
                self.stamina = (self.stamina + dt * 0.18).min(1.0);
            }
            let spd = if sprinting {
                6.6
            } else {
                self.stance.walk_speed() * if self.ads > 0.5 { 0.58 } else { 1.0 }
            };
            if wish.length_squared() > 0.01 {
                let dir = wish.normalize();
                mv = Vec2::new(dir.x, dir.z) * spd * dt;
            }
        }
        let prev = self.feet;
        self.feet = self
            .fortress
            .move_body(self.feet, mv, self.stance.body_height());
        let dist = Vec2::new(self.feet.x - prev.x, self.feet.z - prev.z).length();
        self.speed = dist / dt.max(1e-4);
        let old_stride = self.stride;
        self.stride += dist * 3.8;
        if self.speed > 0.8
            && (old_stride / std::f32::consts::PI).floor()
                != (self.stride / std::f32::consts::PI).floor()
        {
            self.play_sfx(SfxKind::Step, 0.45, 0.0);
        }

        self.step_sim(dt);
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let Some(mut draw) = self.draw.take() else {
            return Err("missing renderer".into());
        };
        let res = draw.draw(ctx, self);
        self.draw = Some(draw);
        res
    }

    fn status(&self) -> String {
        let opfor = self
            .soldiers
            .iter()
            .filter(|s| s.side == Side::Opfor && s.alive())
            .count();
        let blufor = self
            .soldiers
            .iter()
            .filter(|s| s.side == Side::Blufor && s.alive())
            .count();
        format!(
            "feet=[{:.1},{:.1},{:.1}] stance={:?} opfor={} blufor={} comms={:.0} tech={:.0} rounds={} zero={}m projectiles={} smokes={} edits={}",
            self.feet.x,
            self.feet.y,
            self.feet.z,
            self.stance,
            opfor,
            blufor,
            self.fortress.comms_hp,
            self.fortress.tech_hp,
            self.active_rifle().rounds(),
            self.active_rifle().zero_m,
            self.projectiles.len(),
            self.smokes.len(),
            self.fortress.edits,
        )
    }
}

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::No)?;
    let config = window::Config {
        fixed: Some(window::Clock::new(60, 8)),
        ..window::Config::new("Flashpoint — Operation Iron Ridge")
    };
    if launch.args.is_empty() {
        return window::launch(config, &launch, Game::new);
    }
    if launch.args == ["--preview"]
        && let Some(size) = launch.script
    {
        return window::script(
            &config,
            Game::new,
            size,
            include_bytes!("../walk.txt").as_slice(),
            std::io::stdout(),
        );
    }
    Err("flashpoint [--script WxH [--preview]]".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mortar_fire_mission_impacts_and_destroys_comms_objective() {
        let mut g = Game::new().unwrap();
        let before = g.fortress.comms_hp;
        assert!(g.call_mortar(COMMS_POS));
        // Step 8 seconds for all 3 mortar shells to descend and detonate
        for _ in 0..480 {
            g.step_sim(1.0 / 60.0);
        }
        assert!(
            g.fortress.comms_hp < before,
            "81mm mortar salvo on comms grid must damage objective (before={before}, after={})",
            g.fortress.comms_hp
        );
        assert!(
            g.fortress.edits > 0,
            "81mm mortar impacts must carve destructible geometry"
        );
    }

    #[test]
    fn fireteam_suppress_order_fires_real_ballistic_rounds() {
        let mut g = Game::new().unwrap();
        g.order = SquadOrder::Suppress(vec3(-21.0, height(-21.0, 16.0) + 1.5, 16.0));
        let mut saw_projectiles = false;
        for _ in 0..120 {
            g.step_sim(1.0 / 60.0);
            if g.projectiles.iter().any(|p| p.side == Side::Blufor) {
                saw_projectiles = true;
                break;
            }
        }
        assert!(
            saw_projectiles,
            "F3 Suppress order must cause Fireteam Alpha to fire real ballistic rounds"
        );
    }

    #[test]
    fn zeroed_m110_dmr_shot_hits_opfor_through_gunfight_rig() {
        let mut g = Game::new().unwrap();
        g.active_slot = 1; // M110 7.62 DMR
        g.wind = Vec2::ZERO;
        // Place player 100 m south of roadblock guard with exact 100 m zero
        let target = g
            .soldiers
            .iter()
            .find(|s| s.callsign == "OPFOR CHK-W")
            .cloned()
            .expect("roadblock guard exists");
        g.feet = vec3(
            target.feet.x,
            height(target.feet.x, target.feet.z + 100.0),
            target.feet.z + 100.0,
        );
        g.eye_h = Stance::Prone.eye_height();
        g.stance = Stance::Prone;
        let aim_pt = target.feet + Vec3::Y * 0.95;
        g.eye = view::Eye::looking(
            g.feet + Vec3::Y * g.eye_h,
            aim_pt - (g.feet + Vec3::Y * g.eye_h),
        );
        g.active_rifle_mut().zero_m = 100;
        g.ads = 1.0;

        let blood_before = target.trauma.blood;
        let plate_before = target.trauma.plate;
        g.fire_player_rifle();
        for _ in 0..45 {
            g.step_sim(1.0 / 60.0);
        }
        let after = g
            .soldiers
            .iter()
            .find(|s| s.callsign == "OPFOR CHK-W")
            .expect("guard still in roster");
        assert!(
            after.trauma.blood < blood_before || after.trauma.plate < plate_before,
            "100 m zeroed M110 shot must strike roadblock guard via Gunfight capsule rig"
        );
    }
}
