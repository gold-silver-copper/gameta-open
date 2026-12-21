//! Crucible: Outpost Kestrel — cohesive combined-arms alpine dusk raid unifying
//! Gameta's core crates around one continuous mission:
//!   - `world` (`alpine::world::Terrain`, `alpine::solar`)
//!   - `xpbd` + `vehicles` (300 Hz soft-body recon vehicle)
//!   - `voxphys` + `voxphys-matter` + `gunfight-sim` (bespoke destructible
//!     checkpoint, tactical courtyard, OPFOR garrison, and Command Bunker)
//!   - `surf` (responsive FPS locomotion)
//!   - `gunfight-sound` + `door::sfx::Engine` + `dsp` (shared `play::Out` acoustics)
//!   - `tui` (`ratatui` recessed Command Bunker CRT + compact Field Tablet)

mod audio;
mod bridge;
mod outpost;
mod pda;
mod render;
mod voxmesh;

use audio::AudioHub;
use bridge::{MilsimSolid, RadioNet, SectorFrame, TerrainField, couple_vehicle_with_voxphys};
use glam::{DVec3, Vec2, Vec3, vec3};
use gunfight_sim::{
    Event as CombatEvent, World as CombatWorld,
    intent::{Act, Intent as CombatIntent, Pace, Stance as CombatStance},
};
use outpost::{BUNKER_FRONT_Z, CRT_WORLD_POS, GATE_Z};
use pda::PdaSnapshot;
use std::sync::Arc;
use surf::body::{Body as SurfBody, Convars, Intent as SurfIntent, metres, units};
use vehicles::{Controls, Kind as VehicleKind, Vehicle};
use voxmesh::VehicleSkins;
use window::{Button, Capture, Ctx, Input, KeyCode as Key, MouseButton};
use world::alpine::solar;
use xpbd::{Settings, Sim};

const MASTER_DT: f32 = 1.0 / 60.0;
const VEH_SUBSTEPS: usize = 5;
const VEH_DT: f64 = 1.0 / 300.0;

pub struct Game {
    draw: Option<render::Draw>,
    audio: Option<AudioHub>,
    pub terrain: TerrainField,
    pub sector: SectorFrame,
    pub combat: CombatWorld,
    pub xpbd: Sim,
    pub vehicle: Vehicle,
    pub vehicle_skins: VehicleSkins,
    pub surf: SurfBody,
    pub convars: Convars,
    pub in_vehicle: bool,
    pub cockpit_view: bool,
    pub radio_on: bool,
    pub pda_open: bool,
    pub eye: view::Eye,
    pub ads: f32,
    pub recoil_kick: f32,
    pub muzzle_flash: f32,
    pub vox_version: u64,
    pub broken_beams: usize,
    pub total_voxels_breached: usize,
    pub gate_breached: bool,
    pub bunker_reached: bool,
    pub opfor_total: usize,
    pub shots_fired: usize,
    pub radio_net: RadioNet,
    pub log_lines: Vec<String>,
    pub time: f32,
    solar_unix: f64,
    last_combat_gen: u64,
    pending_act: Option<Act>,
    veh_controls: Controls,
    handbrake: bool,
}

impl Game {
    fn new() -> Result<Self, String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../gunfight/assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&dir).map_err(|e| e.to_string())?);
        let combat = outpost::build_world(content, 11)?;
        let opfor_total = combat
            .people
            .iter()
            .filter(|&(pid, p)| Some(pid) != combat.player && p.health.alive())
            .count();

        let sector = SectorFrame::centered_on(Vec2::ZERO);
        let terrain = TerrainField::new(42);

        // Spawn soft-body recon buggy on the straight dusk approach highway (`z = 46`)
        // facing north directly down into the amber-lit Outpost Kestrel checkpoint gate.
        let mut xpbd = Sim::new(Settings {
            substeps: 8,
            ..Settings::default()
        });
        let spawn_z = 46.0f64;
        let spawn_x = TerrainField::road_x(spawn_z as f32) as f64;
        let spawn_y = terrain.height_f32(spawn_x as f32, spawn_z as f32) as f64;
        let mut vehicle = Vehicle::spawn(
            &mut xpbd,
            VehicleKind::Buggy,
            DVec3::new(spawn_x, spawn_y + 0.15, spawn_z),
            0.0,
            VEH_DT,
            1,
        )
        .map_err(|e| format!("vehicle spawn: {e:?}"))?;
        let vehicle_skins = VehicleSkins::bind(&vehicle, &xpbd);
        vehicle.place(&mut xpbd, &terrain, (spawn_x, spawn_z), 0.0);
        vehicle.in_gear(&xpbd);

        // Settle suspension cleanly on the tarmac before first frame
        for _ in 0..75 {
            let _ = vehicle.drive(&mut xpbd, &terrain, &Controls::default(), VEH_DT);
            let _ = xpbd.step(VEH_DT, Some(&terrain));
        }

        let start_pos = vec3(spawn_x as f32, spawn_y as f32 + 0.05, spawn_z as f32);
        let surf = SurfBody::at(units(start_pos));
        let convars = Convars::stock();
        let eye = view::Eye::looking(start_pos + vec3(0.0, 2.5, 6.2), vec3(0.0, -0.14, -1.0));

        // Low late-afternoon / alpine dusk sun (long crisp courtyard shadows)
        let solar_unix = solar::unix_of(2026, 10, 14, 15, 25);

        Ok(Self {
            draw: None,
            audio: None,
            terrain,
            sector,
            combat,
            xpbd,
            vehicle,
            vehicle_skins,
            surf,
            convars,
            in_vehicle: true,
            cockpit_view: false,
            radio_on: true,
            pda_open: false,
            eye,
            ads: 0.0,
            recoil_kick: 0.0,
            muzzle_flash: 0.0,
            vox_version: 1,
            broken_beams: 0,
            total_voxels_breached: 0,
            gate_breached: false,
            bunker_reached: false,
            opfor_total,
            shots_fired: 0,
            radio_net: RadioNet::outpost_kestrel(),
            log_lines: vec![
                "04:12 OVERWATCH: RECON-01 ON FINAL APPROACH TO KESTREL.".to_owned(),
                "04:12 INTEL: TIMBER ROADBLOCK AT SOUTH GATE — PUNCH THROUGH.".to_owned(),
                "04:12 TASK: CLEAR COURTYARD & ACCESS COMMAND BUNKER CONSOLE.".to_owned(),
            ],
            time: 0.0,
            solar_unix,
            last_combat_gen: 0,
            pending_act: None,
            veh_controls: Controls::default(),
            handbrake: false,
        })
    }

    fn log(&mut self, line: String) {
        self.log_lines.push(line);
        if self.log_lines.len() > 12 {
            self.log_lines.remove(0);
        }
    }

    pub fn sun_dir(&self) -> Vec3 {
        let p = solar::sun(self.solar_unix, 51.39, 30.09);
        let [e, n, u] = solar::vector(p);
        vec3(e as f32, (u as f32).clamp(0.24, 0.42), -(n as f32))
            .normalize_or(vec3(-0.68, 0.28, -0.68).normalize())
    }

    pub fn player_blood_pct(&self) -> f32 {
        self.combat
            .me()
            .map_or(100.0, |p| p.health.hp.clamp(0.0, 100.0))
    }

    pub fn vehicle_pos(&self) -> DVec3 {
        self.vehicle
            .frame(&self.xpbd)
            .map_or(DVec3::ZERO, |(p, _)| p)
    }

    pub fn player_world_pos(&self) -> Vec3 {
        if self.in_vehicle {
            self.vehicle_pos().as_vec3()
        } else {
            metres(self.surf.pos)
        }
    }

    pub fn camera_eye(&self) -> view::Eye {
        if self.in_vehicle
            && let Some((pos, rot)) = self.vehicle.frame(&self.xpbd)
        {
            let p = pos.as_vec3();
            let q = rot.as_quat();
            let fwd = (q * Vec3::NEG_Z).normalize_or(Vec3::NEG_Z);
            if self.cockpit_view {
                let seat = p + q * vec3(0.0, 1.24, 0.12);
                return view::Eye::looking(seat, fwd + Vec3::Y * -0.04);
            }
            // Grounded tactical chase cam framing the recon buggy AND the checkpoint ahead
            let flat_fwd = vec3(fwd.x, 0.0, fwd.z).normalize_or(Vec3::NEG_Z);
            let cam_p = p - flat_fwd * 5.9 + Vec3::Y * 2.38;
            let ground = self.terrain.height_f32(cam_p.x, cam_p.z) + 0.65;
            let safe_p = vec3(cam_p.x, cam_p.y.max(ground), cam_p.z);
            let look_at = p + flat_fwd * 5.5 + Vec3::Y * 1.15;
            return view::Eye::looking(safe_p, (look_at - safe_p).normalize_or(flat_fwd));
        }
        let mut e = self.eye;
        let eye_h = if self.surf.ducked { 1.12 } else { 1.64 };
        e.pos = metres(self.surf.pos) + Vec3::Y * eye_h;
        e.pitch = (e.pitch + self.recoil_kick * 0.045).clamp(-view::PITCH_LIMIT, view::PITCH_LIMIT);
        e
    }

    pub fn pda_snapshot(&self) -> PdaSnapshot {
        let tel = self.vehicle.telemetry();
        let p_pos = self.player_world_pos();
        let gx = (((p_pos.x + 150.0) / 50.0).clamp(0.0, 5.99) as u32) + 1;
        let gz = (((p_pos.z + 150.0) / 50.0).clamp(0.0, 5.99) as u32) + 1;

        let opfor_alive = self
            .combat
            .people
            .iter()
            .filter(|&(pid, p)| Some(pid) != self.combat.player && p.health.alive())
            .count();

        let (bleeding, weapon_label) = if let Some(me) = self.combat.me() {
            let bl = me
                .health
                .wounds
                .iter()
                .any(|w| !w.stopped && w.bleed_hp_s > 0.0);
            let wep = me
                .held
                .and_then(|h| self.combat.items.get(h.item))
                .and_then(|it| self.combat.content.item(it.def))
                .map_or_else(|| "UNARMED".to_owned(), |d| d.name.clone());
            (bl, wep)
        } else {
            (false, "KIA".to_owned())
        };

        PdaSnapshot::from_telemetry(
            tel,
            self.in_vehicle,
            self.broken_beams,
            self.gate_breached,
            self.bunker_reached,
            self.player_blood_pct(),
            bleeding,
            opfor_alive,
            self.opfor_total,
            weapon_label,
            self.radio_on,
            format!("0{gx}-0{gz}"),
            self.radio_net.clone(),
            self.log_lines.clone(),
        )
    }

    fn toggle_vehicle_mount(&mut self) {
        if self.in_vehicle {
            let vpos = self.vehicle_pos().as_vec3();
            // Step out toward courtyard centerline so the operator has an immediate,
            // unobstructed firing lane and direct path into the Command Bunker doorway.
            let side_sign = if vpos.x >= 0.0 { -1.0 } else { 1.0 };
            let ex = (vpos.x + side_sign * 1.55).clamp(-16.0, 16.0);
            let ez = vpos.z;
            let ey = self.terrain.height_f32(ex, ez) + 0.05;
            self.vehicle.dismount(&mut self.xpbd);
            self.surf = SurfBody::at(units(vec3(ex, ey, ez)));
            let to_bunker = (vec3(0.0, 1.55, BUNKER_FRONT_Z - 4.0) - vec3(ex, ey + 1.64, ez))
                .normalize_or(Vec3::NEG_Z);
            self.eye = view::Eye::looking(vec3(ex, ey + 1.64, ez), to_bunker);
            self.in_vehicle = false;
            self.veh_controls = Controls::default();
            self.log("RECON-01: DISMOUNTED INSIDE CHECKPOINT COURTYARD.".to_owned());
        } else {
            let dist = self
                .player_world_pos()
                .distance(self.vehicle_pos().as_vec3());
            if dist < 5.5 {
                let _ = self.vehicle.mount(&mut self.xpbd);
                self.in_vehicle = true;
                self.log("RECON-01: MOUNTED VEHICLE.".to_owned());
            }
        }
    }

    pub fn step_world(&mut self, surf_intent: SurfIntent, trigger: bool) {
        self.time += MASTER_DT;
        self.recoil_kick = (self.recoil_kick - MASTER_DT * 6.5).max(0.0);
        self.muzzle_flash = (self.muzzle_flash - MASTER_DT * 13.0).max(0.0);

        // 1. 300 Hz XPBD soft-body vehicle sub-loop
        self.vehicle
            .set_handbrake(if self.handbrake || !self.in_vehicle {
                1.0
            } else {
                0.0
            });
        for _ in 0..VEH_SUBSTEPS {
            let _ = self
                .vehicle
                .drive(&mut self.xpbd, &self.terrain, &self.veh_controls, VEH_DT);
            let _ = self.xpbd.step(VEH_DT, Some(&self.terrain));
            let snapped = self.vehicle.telemetry().broken;
            if snapped > 0 {
                self.broken_beams += snapped;
            }
        }

        // 2. Localized vehicle <-> voxphys barricade breaching
        if let Some(vframe) = self.vehicle.frame(&self.xpbd)
            && let Some(breach) = couple_vehicle_with_voxphys(
                &mut self.xpbd,
                self.vehicle.focus_body(),
                self.vehicle.bodies(),
                vframe,
                &self.sector,
                &mut self.combat,
            )
        {
            self.vox_version = self.vox_version.wrapping_add(1);
            self.total_voxels_breached += breach.voxels_crushed;
            if !self.gate_breached && breach.world_pos.z <= (GATE_Z as f64 + 1.5) {
                self.gate_breached = true;
                self.log(format!(
                    "BREACH: SOUTH CHECKPOINT BARRICADE CLEARED ({:.0} KM/H).",
                    breach.impact_speed * 3.6
                ));
            }
            if let Some(a) = &self.audio {
                a.crash((breach.impact_speed as f32 / 14.0).clamp(0.3, 1.0));
            }
        }

        // Also mark gate breached if the vehicle crossed the checkpoint threshold
        if !self.gate_breached && self.vehicle_pos().z < (GATE_Z as f64 - 0.8) {
            self.gate_breached = true;
        }

        // 3. 120 Hz on-foot `surf` movement when dismounted
        if !self.in_vehicle {
            let vpos = self.vehicle_pos().as_vec3();
            let v_box = Some((vpos - vec3(1.05, 0.1, 1.8), vpos + vec3(1.05, 1.45, 1.8)));
            let solid = MilsimSolid {
                terrain: &self.terrain,
                frame: self.sector,
                combat: &self.combat,
                vehicle_box: v_box,
            };
            let hp_scale = (self.player_blood_pct() / 100.0).clamp(0.50, 1.0);
            self.convars.run = 235.0 * hp_scale;
            for _ in 0..2 {
                self.surf.step(&solid, surf_intent, &self.convars);
            }
        }

        // Check mission arrival inside Command Bunker
        let p_world = self.player_world_pos();
        if !self.bunker_reached && p_world.z < (BUNKER_FRONT_Z - 2.0) && p_world.x.abs() < 6.5 {
            self.bunker_reached = true;
            self.log("BUNKER: INSIDE COMMAND ROOM — SIGNAL CONSOLE LIVE.".to_owned());
        }

        // 4. Synchronize `gunfight-sim` player pose & intent -> 60 Hz combat step
        let cam = self.camera_eye();
        let act = self.pending_act.take();
        if let Some(pid) = self.combat.player {
            let p_sim = self.sector.world_to_sim_pos(p_world.as_dvec3());
            let aim_origin_sim = self.sector.world_to_sim_pos(cam.pos.as_dvec3());
            let aim_dir_sim = self
                .sector
                .world_to_sim_dir(cam.forward())
                .normalize_or(Vec3::Y);
            let aim_pt = aim_origin_sim + aim_dir_sim * 35.0;
            let vel_m = if self.in_vehicle {
                Vec3::ZERO
            } else {
                metres(self.surf.vel)
            };
            let vel_sim = self.sector.world_to_sim_dir(vel_m).truncate();

            if let Some(me) = self.combat.people.get_mut(pid) {
                me.at = vec3(p_sim.x, p_sim.y, p_sim.z.max(0.0));
                me.velocity = vel_sim;
                me.facing = self.sector.yaw_to_sim_facing(cam.yaw);
                me.intent = CombatIntent {
                    walk: Vec2::ZERO,
                    aim: aim_pt.truncate(),
                    aim_z: Some(aim_pt.z),
                    pace: Pace::Walk,
                    stance: if self.surf.ducked {
                        CombatStance::Crouch
                    } else {
                        CombatStance::Stand
                    },
                    trigger: !self.in_vehicle && trigger,
                    lean: 0.0,
                    vault: false,
                    use_held: false,
                    act,
                };
            }
        }

        let rounds_before = self.combat.rounds.len();
        self.combat.step();
        let shot_events = self
            .combat
            .events
            .iter()
            .filter(
                |e| matches!(e, CombatEvent::Shot { by, .. } if Some(*by) == self.combat.player),
            )
            .count();
        if (shot_events > 0 || self.combat.rounds.len() > rounds_before) && !self.in_vehicle {
            self.shots_fired += shot_events.max(1);
            self.muzzle_flash = 1.0;
            self.recoil_kick = (self.recoil_kick + 0.42).min(1.25);
        }
        let change_gen = self.combat.changes.generation();
        if change_gen != self.last_combat_gen {
            self.last_combat_gen = change_gen;
            self.vox_version = self.vox_version.wrapping_add(1);
        }

        // 5. Shared audio mix
        if let Some(a) = &self.audio {
            let dist = p_world.distance(self.vehicle_pos().as_vec3());
            a.step(
                &self.combat,
                self.vehicle.telemetry(),
                dist,
                self.in_vehicle,
                self.radio_on,
            );
        }
    }
}

impl window::Game for Game {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        self.draw = Some(render::Draw::new(ctx, self)?);
        self.audio = Some(AudioHub::start());
        ctx.capture(Capture::Locked);
        Ok(())
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if input.pressed(Button::Key(Key::Escape)) {
            ctx.exit();
            return;
        }
        if input.pressed(Button::Key(Key::Tab)) {
            self.pda_open = !self.pda_open;
        }
        if input.pressed(Button::Key(Key::KeyV)) {
            self.cockpit_view = !self.cockpit_view;
        }
        if input.pressed(Button::Key(Key::KeyK)) {
            self.radio_on = !self.radio_on;
            self.log(format!(
                "COMMS: CHANNEL 04 {}",
                if self.radio_on { "ACTIVE" } else { "MUTED" }
            ));
        }
        if input.pressed(Button::Key(Key::KeyF)) {
            self.toggle_vehicle_mount();
        }
        if input.pressed(Button::Key(Key::KeyE)) {
            if self.player_world_pos().distance(CRT_WORLD_POS) < 5.5 || self.pda_open {
                self.radio_net.toggle_node(2);
                let state = if self.radio_net.nodes.get(2).is_some_and(|n| n.online) {
                    "RESTORED"
                } else {
                    "SEVERED — OVERWATCH RELAY OFFLINE"
                };
                self.log(format!("SIGNAL: KESTREL-MAST -> {state}"));
            } else {
                self.pending_act = Some(Act::Interact);
            }
        }

        if !self.in_vehicle {
            if input.pressed(Button::Key(Key::KeyR)) {
                self.pending_act = Some(Act::Reload { emergency: false });
            }
            if input.pressed(Button::Key(Key::KeyB)) {
                self.pending_act = Some(Act::FireMode);
            }
            if input.pressed(Button::Key(Key::KeyG)) {
                self.pending_act = Some(Act::Throw);
            }
            if input.pressed(Button::Key(Key::Digit1)) {
                self.pending_act = Some(Act::Slot(1));
            }
            if input.pressed(Button::Key(Key::Digit2)) {
                self.pending_act = Some(Act::Slot(2));
            }
            if input.pressed(Button::Key(Key::Digit3)) {
                self.pending_act = Some(Act::Slot(3));
            }
            if input.pressed(Button::Key(Key::Digit4)) {
                self.pending_act = Some(Act::Slot(4));
            }
        }

        if !self.pda_open {
            let sens = 1.0 - 0.55 * self.ads;
            self.eye.turn(view::Look::default().turn(input) * sens);
        }
        let ads_goal = if !self.in_vehicle && input.held(Button::Mouse(MouseButton::Right)) {
            1.0
        } else {
            0.0
        };
        self.ads += (ads_goal - self.ads) * (1.0 - (-14.0 * dt).exp());

        let mut surf_intent = SurfIntent::default();
        if self.in_vehicle && !self.pda_open {
            let throttle = if input.held(Button::Key(Key::KeyW)) {
                1.0
            } else {
                0.0
            };
            let brake = if input.held(Button::Key(Key::KeyS)) {
                1.0
            } else {
                0.0
            };
            let steer = (if input.held(Button::Key(Key::KeyD)) {
                1.0
            } else {
                0.0
            }) - (if input.held(Button::Key(Key::KeyA)) {
                1.0
            } else {
                0.0
            });
            self.handbrake = input.held(Button::Key(Key::Space));
            self.veh_controls = Controls {
                throttle,
                brake,
                steer,
                lean: 0.0,
                start: throttle > 0.0,
            };
        } else if !self.pda_open {
            self.veh_controls = Controls::default();
            self.handbrake = false;
            surf_intent = SurfIntent {
                yaw: self.eye.yaw,
                fwd: (if input.held(Button::Key(Key::KeyW)) {
                    1.0
                } else {
                    0.0
                }) - (if input.held(Button::Key(Key::KeyS)) {
                    1.0
                } else {
                    0.0
                }),
                side: (if input.held(Button::Key(Key::KeyD)) {
                    1.0
                } else {
                    0.0
                }) - (if input.held(Button::Key(Key::KeyA)) {
                    1.0
                } else {
                    0.0
                }),
                jump: input.held(Button::Key(Key::Space)),
                duck: input.held(Button::Key(Key::KeyC))
                    || input.held(Button::Key(Key::ControlLeft)),
                pitch: self.eye.pitch,
                throw: false,
                let_go: false,
            };
        }

        let trigger = input.held(Button::Mouse(MouseButton::Left)) && !self.pda_open;
        self.step_world(surf_intent, trigger);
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
        let p = self.player_world_pos();
        let tel = self.vehicle.telemetry();
        format!(
            "pos=[{:.1},{:.1},{:.1}] in_veh={} speed={:.1}kmh rpm={:.0} gate={} bunker={} breached={} shots={} pda={} rounds={}",
            p.x,
            p.y,
            p.z,
            self.in_vehicle,
            tel.speed.abs() * 3.6,
            tel.rpm,
            self.gate_breached,
            self.bunker_reached,
            self.total_voxels_breached,
            self.shots_fired,
            self.pda_open,
            self.combat.rounds.len()
        )
    }
}

fn main() -> Result<(), String> {
    let launch = window::Launch::from_env(window::Seeded::No)?;
    let config = window::Config {
        fixed: Some(window::Clock::new(60, 8)),
        ..window::Config::new("Crucible — Outpost Kestrel")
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
    Err("crucible [--script WxH [--preview]]".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_mile_drives_soft_body_vehicle_breaches_voxphys_and_dismounts_into_surf_combat() {
        let mut g = Game::new().unwrap();
        let start_z = g.vehicle_pos().z;

        // 1. Accelerate north down the straight alpine approach road through the timber checkpoint gate
        g.veh_controls = Controls {
            throttle: 1.0,
            brake: 0.0,
            steer: 0.0,
            lean: 0.0,
            start: true,
        };
        let mut max_speed_kmh = 0.0f64;
        for _ in 0..220 {
            g.step_world(SurfIntent::default(), false);
            max_speed_kmh = max_speed_kmh.max(g.vehicle.telemetry().speed.abs() * 3.6);
        }
        let after_z = g.vehicle_pos().z;
        assert!(
            after_z < GATE_Z as f64,
            "recon vehicle must drive north through checkpoint gate (start_z={start_z:.1}, after_z={after_z:.1})"
        );
        assert!(
            g.gate_breached && g.total_voxels_breached > 0,
            "vehicle must breach timber checkpoint barricade (breached={})",
            g.total_voxels_breached
        );
        assert!(
            g.total_voxels_breached < 45_000,
            "checkpoint breach must stay localized instead of obliterating the compound (breached={})",
            g.total_voxels_breached
        );
        assert!(
            max_speed_kmh < 140.0,
            "breach impact must stay energy-dissipative without velocity blowup (max_speed={max_speed_kmh:.1}kmh)"
        );

        // 2. Verify soft-body VehicleSkins stay co-located with the moved chassis
        let mut veh_mesh = voxmesh::Mesh::default();
        veh_mesh.vehicle(&g.vehicle, &g.vehicle_skins, &g.xpbd, false);
        let vp = g.vehicle_pos().as_vec3();
        let max_dist = veh_mesh
            .0
            .iter()
            .map(|v| vec3(v.pos[0], v.pos[1], v.pos[2]).distance(vp))
            .fold(0.0f32, f32::max);
        assert!(
            max_dist < 6.5,
            "skinned vehicle body panels must stay within 6.5m of live chassis (max_dist={max_dist:.2})"
        );

        // 3. Brake smoothly into the open courtyard, dismount, fire, and walk into Command Bunker
        g.veh_controls = Controls::default();
        g.handbrake = true;
        for _ in 0..35 {
            g.step_world(SurfIntent::default(), false);
        }
        g.toggle_vehicle_mount();
        assert!(!g.in_vehicle);

        // Fire real `gunfight-sim` round on foot
        for _ in 0..15 {
            g.step_world(SurfIntent::default(), true);
            if g.shots_fired > 0 {
                break;
            }
        }
        assert!(
            g.shots_fired > 0,
            "dismounted operator must fire real gunfight-sim ballistic rounds"
        );

        // Advance cleanly through the courtyard straight into the Command Bunker interior
        let walk_fwd = SurfIntent {
            yaw: g.eye.yaw,
            fwd: 1.0,
            ..SurfIntent::default()
        };
        for _ in 0..360 {
            g.step_world(walk_fwd, false);
            if g.player_world_pos().z < -12.5 {
                break;
            }
        }
        let end_p = g.player_world_pos();
        assert!(
            g.bunker_reached && end_p.z < -10.5,
            "operator must advance cleanly through courtyard into Command Bunker (end_p={end_p})"
        );
    }
}
