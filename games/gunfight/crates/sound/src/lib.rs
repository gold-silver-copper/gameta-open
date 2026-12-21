//! Physically-based stereo sound engine for Gunfight (`gunfight-sound`).
//!
//! Each step's `gunfight_sim::Event`s are mapped on the game thread into
//! copy-only acoustic voice commands (distance attenuation, ISO 9613-1 air
//! absorption cutoff, frequency-dependent mass-law wall transmission cutoff,
//! muzzle directivity, stereo panning, speed-of-sound delay, and room sends)
//! pushed over a lock-free `rtrb` ring buffer into [`engine::AcousticEngine`],
//! which runs inside `synth::play::Out` with zero audio-thread allocations.

#![deny(clippy::or_fun_call)]

mod bank;
mod engine;

use std::{
    cell::{Cell, RefCell},
    f32::consts::SQRT_2,
    sync::Arc,
};

use glam::Vec3;
use gunfight_sim::{
    BreakKind, Event, LampKind, World, calendar, event::break_kind, hearing::{self, step_surface},
};
use synth::play::Out;
use rtrb::{Producer, RingBuffer};

use crate::{
    bank::{Bank, ClipId},
    engine::{AcousticEngine, AmbienceKnobs, EngineCmd, RoomState, VoiceSpec},
};

/// Distance at full loudness (m); beyond it, pressure falls 6 dB per doubling.
const NEAR_M: f32 = 2.0;
/// Speed of sound in dry air (m/s).
const SOUND_M_S: f32 = 343.0;
/// Seconds to recover from full acoustic exposure, even after repeated blasts.
const RECOVERY_S: f32 = 2.5;
/// Master effect gain scaling (equal-power center is `1/sqrt(2)` per ear).
const VOLUME: f32 = 0.85 * SQRT_2;
/// Material stiffness threshold (Young's modulus, MPa) for ringing metallic hits.
const RINGS_MPA: f32 = 100_000.0;
/// Cap broadband wall attenuation (dB) on player's mix; frequency-dependent
/// low-pass handles realistic concrete muffling without erasing threats.
const MAX_WALL_LOSS_DB: f32 = 16.0;
/// Cap breakage voices per simulation step.
const MOST_BREAKS_A_STEP: u32 = 3;
/// Cap ambient bullet/shrapnel impact strikes per step (prevents frag/buckshot voice floods).
const MOST_STRIKES_A_STEP: u32 = 4;
/// Cap ambient ricochet zings per step.
const MOST_RICOCHETS_A_STEP: u32 = 3;
/// Lock-free command ring buffer capacity (game thread -> audio callback).
const CMD_RING: usize = 512;

/// The game's acoustic sound output and event router.
pub struct Sound {
    out: Out,
    bank: Arc<Bank>,
    tx: RefCell<Producer<EngineCmd>>,
    knobs: AmbienceKnobs,
    _engine: Option<synth::play::Sound>,
    probe_step: Cell<u64>,
    enclosed: Cell<f32>,
    ring_level: Cell<f32>,
    reduced: bool,
    seq: Cell<u32>,
    /// Bounded pending ejected casing floor-clinks `(due_step, at, shotgun)`.
    casings: RefCell<Vec<(u64, Vec3, bool)>>,
    /// Bounded pending body-fall thuds `(due_step, at)` after `Event::Died`.
    falls: RefCell<Vec<(u64, Vec3)>>,
    /// Bounded pending mechanical slide/bolt-lock and low-mag cues `(due_step, at, empty_lock)`.
    locks: RefCell<Vec<(u64, Vec3, bool)>>,
}

impl Sound {
    /// Silent output for scripted/headless runs.
    pub fn silent() -> Self {
        Self::with_output(Out::silent())
    }

    /// System audio output (falls back cleanly to silence with `GAMETA_MUTE` or no device).
    pub fn start() -> Self {
        Self::with_output(Out::start())
    }

    /// Share the host game's output with its score.
    pub fn with_output(out: Out) -> Self {
        let active = out.state().is_some();
        if !active {
            eprintln!("sound: silent (GAMETA_MUTE, or no output device)");
        }
        let bank = Arc::new(Bank::new(synth::play::SR));
        let (tx, rx) = RingBuffer::new(CMD_RING);
        let knobs = AmbienceKnobs::new();
        let engine = active.then(|| {
            out.add(AcousticEngine::new(
                synth::play::SR,
                Arc::clone(&bank),
                rx,
                knobs.clone(),
            ))
        });
        Self {
            out,
            bank,
            tx: RefCell::new(tx),
            knobs,
            _engine: engine,
            probe_step: Cell::new(u64::MAX),
            enclosed: Cell::new(0.0),
            ring_level: Cell::new(0.0),
            reduced: std::env::var("GUNFIGHT_REDUCED_AUDIO").is_ok_and(|v| v == "1"),
            seq: Cell::new(0),
            casings: RefCell::new(Vec::new()),
            falls: RefCell::new(Vec::new()),
            locks: RefCell::new(Vec::new()),
        }
    }

    /// Time to clear ears in simulation seconds, including in reduced audio
    /// mode (GUNFIGHT_REDUCED_AUDIO=1), which leaves only the visual cue.
    pub fn hearing_loss_s(&self) -> f32 {
        self.ring_level.get() * RECOVERY_S
    }

    /// Master output volume (1.0 as rendered).
    pub fn volume(&self, volume: f32) {
        self.out.volume(volume);
    }

    /// Silence active voices, pending foley queues, tinnitus, and ambience (e.g. on title screen or world swap).
    pub fn silence(&self) {
        self.knobs.silence();
        if self.probe_step.get() == u64::MAX && self.ring_level.get() == 0.0 {
            return;
        }
        self.probe_step.set(u64::MAX);
        self.ring_level.set(0.0);
        self.casings.borrow_mut().clear();
        self.falls.borrow_mut().clear();
        self.locks.borrow_mut().clear();
        self.send(EngineCmd::Clear);
    }

    /// Smoothly fades out continuous ambient/tinnitus/heartbeat beds while paused or on briefing cards,
    /// re-arming the 10 Hz acoustic room probe so resuming restores ambience on the first step.
    pub fn pause_ambience(&self) {
        self.knobs.silence();
        self.probe_step.set(u64::MAX);
    }

    fn send(&self, cmd: EngineCmd) {
        let _ = self.tx.borrow_mut().push(cmd);
    }

    /// Route this simulation step's events into the real-time acoustic engine.
    pub fn hear(&self, world: &World) {
        let bank = &self.bank;
        let player = world.player;
        let Some(ears) = player
            .and_then(|p| world.people.get(p))
            .map(|p| p.head())
        else {
            self.knobs.silence();
            self.ring_level.set(0.0);
            return;
        };

        // Amortize the 8-ray acoustic geometry probe to 10 Hz on the game thread.
        let last = self.probe_step.get();
        if last == u64::MAX || world.steps < last || world.steps.saturating_sub(last) >= 6 {
            let room = hearing::acoustic_room(world, ears);
            self.enclosed.set(room.enclosed);
            self.probe_step.set(world.steps);
            self.send(EngineCmd::Room(RoomState {
                enclosed: room.enclosed,
                mean_dist_m: room.mean_dist_m,
                reflectivity: room.reflectivity,
                open_sky: room.open_sky,
                rays: room.rays.map(|r| (r.dist_m, r.pan, r.reflect)),
            }));
            let w = calendar::weather(world);
            let open = 1.0 - room.enclosed;
            self.knobs.rain.set(hearing::rain_bed(w.rain, room.open_sky));
            self.knobs.wind.set((0.18 + 0.55 * w.cloud) * open);
            self.knobs.room.set(room.enclosed);
            let patient = player.and_then(|id| world.people.get(id))
                .filter(|p| !self.reduced && p.health.alive());
            self.knobs.strain.set(patient.map_or(0.0, |p| p.health.blood_loss()));
            self.knobs.breath.set(patient.map_or(0.0, |p| p.health.lungs()));
            let mut hum = 0.0f32;
            for lamp in &world.lamps {
                if !lamp.alive || lamp.kind != LampKind::Cool {
                    continue;
                }
                let d = lamp.at.distance(ears);
                if d > 7.5 {
                    continue;
                }
                let prox = (1.0 - d / 7.5).clamp(0.0, 1.0);
                let loss = hearing::wall_db(world, lamp.at, ears);
                let atten = 10.0_f32.powf(-loss.clamp(0.0, MAX_WALL_LOSS_DB) / 20.0);
                hum = hum.max(prox * prox * atten);
            }
            self.knobs.hum.set(hum);
        }
        if world.steps < last && last != u64::MAX {
            self.casings.borrow_mut().clear();
            self.falls.borrow_mut().clear();
            self.locks.borrow_mut().clear();
            self.ring_level.set(0.0);
            self.send(EngineCmd::Clear);
        }

        // Acoustic ear-ringing recovery and ear-protection check.
        let ear_pro = player.is_some_and(|pid| has_ear_pro(world, pid));
        let mut ring = (self.ring_level.get() - gunfight_sim::STEP_S / RECOVERY_S).max(0.0);
        for event in &world.events {
            match *event {
                Event::Shot { gun, at, .. } => {
                    if !gunfight_sim::weapon::is_suppressed(world, gun)
                        && !ear_pro
                    {
                        let d = at.distance(ears);
                        if d < 5.5 {
                            let prox = (1.0 - d / 5.5).clamp(0.0, 1.0);
                            let dose = prox * (0.16 + 0.32 * self.enclosed.get());
                            ring = (ring + dose * transmission(world, at, ears)).min(1.0);
                        }
                    }
                }
                Event::Blast { at, .. } | Event::FuelBlast { at, .. } => {
                    let d = at.distance(ears);
                    if d < 9.0 {
                        let prox = (1.0 - d / 9.0).clamp(0.0, 1.0);
                        let scale = if ear_pro { 0.25 } else { 0.90 };
                        ring = (ring + scale * prox * transmission(world, at, ears)).min(1.0);
                    }
                }
                _ => {}
            }
        }
        self.ring_level.set(ring);
        self.knobs.ring.set(if self.reduced { 0.0 } else { ring });

        // Drain due delayed casing floor-clinks.
        let due_casings: Vec<(Vec3, bool)> = {
            let mut q = self.casings.borrow_mut();
            let mut ready = Vec::new();
            let mut i = 0;
            while i < q.len() {
                if q.get(i).is_some_and(|c| world.steps >= c.0) {
                    let (_, at, shotgun) = q.swap_remove(i);
                    ready.push((at, shotgun));
                } else {
                    i += 1;
                }
            }
            ready
        };
        for (at, shotgun) in due_casings {
            let surface = step_surface(world, at);
            let wall_db = hearing::wall_db(world, at, ears);
            let seq = self.seq.get().wrapping_add(1);
            self.seq.set(seq);
            let jitter = ((seq.wrapping_mul(13) % 11) as f32 / 10.0) - 0.5;
            let mut spec = build_voice(
                bank.casing(surface, shotgun, seq),
                if shotgun { 0.24 } else { 0.18 },
                at,
                ears,
                false,
                wall_db,
                0.18,
                0.14,
            );
            spec.pitch = 1.0 + jitter * 0.12;
            self.send(EngineCmd::Play(spec));
        }

        // Drain due delayed body-fall floor impacts.
        let due_falls: Vec<Vec3> = {
            let mut q = self.falls.borrow_mut();
            let mut ready = Vec::new();
            let mut i = 0;
            while i < q.len() {
                if q.get(i).is_some_and(|f| world.steps >= f.0) {
                    ready.push(q.swap_remove(i).1);
                } else {
                    i += 1;
                }
            }
            ready
        };
        for at in due_falls {
            let wall_db = hearing::wall_db(world, at, ears);
            let seq = self.seq.get().wrapping_add(1);
            self.seq.set(seq);
            let jitter = ((seq.wrapping_mul(17) % 11) as f32 / 10.0) - 0.5;
            let mut spec = build_voice(bank.body_fall, 0.56, at, ears, false, wall_db, 0.25, 0.22);
            spec.pitch = 1.0 + jitter * 0.10;
            self.send(EngineCmd::Play(spec));
        }

        // Drain due mechanical bolt-lock / low-magazine cues for the player's own gun.
        let due_locks: Vec<(Vec3, bool)> = {
            let mut q = self.locks.borrow_mut();
            let mut ready = Vec::new();
            let mut i = 0;
            while i < q.len() {
                if q.get(i).is_some_and(|l| world.steps >= l.0) {
                    let (_, at, empty_lock) = q.swap_remove(i);
                    ready.push((at, empty_lock));
                } else {
                    i += 1;
                }
            }
            ready
        };
        for (at, empty_lock) in due_locks {
            let (clip, share, pitch) = if empty_lock {
                (bank.handled(gunfight_sim::event::Handling::Bolt), 0.30, 1.35)
            } else {
                (bank.handled(gunfight_sim::event::Handling::Selector), 0.15, 1.22)
            };
            let mut spec = build_voice(clip, share, at, ears, true, 0.0, 0.12, 0.08);
            spec.pitch = pitch;
            self.send(EngineCmd::Play(spec));
        }

        let materials = world.physics.materials();
        let rings = |m| materials.get(m).is_some_and(|m| m.modulus_mpa >= RINGS_MPA);
        let top_breaks = selected_break_indices(&world.events, ears);
        let mut thudded = false;
        let mut breaks = 0u32;
        let mut strikes = 0u32;
        let mut ricochets = 0u32;

        for (ev_idx, event) in world.events.iter().enumerate() {
            let own_hit = matches!(*event, Event::Struck { by, on: Some(on), .. }
                if Some(by) == player && Some(on) != player);
            if own_hit && std::mem::replace(&mut thudded, true) {
                continue;
            }
            let mut directivity_lp = 1.0f32;
            let mut early_send = 0.22f32;
            let mut reverb_send = 0.20f32;
            let mut duck = 0.0f32;
            let mut pitch = 1.0f32;
            let mut extra_delay_frames = 0u32;
            let mut step_margin_db = None;

            let (clip, share) = match *event {
                Event::Shot { by, gun, at, toward } => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    let weapon_def = world.def(gun).and_then(|d| d.weapon());
                    let class = weapon_def
                        .map_or(gunfight_sim::content::items::GunClass::Rifle, |w| w.class);
                    if Some(by) == player
                        && weapon_def.is_some_and(|w| !w.action.by_hand() && w.magazine_family.is_some())
                        && let Some(loaded) = gunfight_sim::weapon::loaded(world, by)
                        && loaded.gun == gun
                    {
                        let (mag_left, mag_cap) = loaded.magazine.unwrap_or((0, 0));
                        let empty_lock = !loaded.chambered && mag_left == 0;
                        let low_mag = !empty_lock && mag_cap >= 8 && (1..=3).contains(&mag_left);
                        if empty_lock || low_mag {
                            let mut q = self.locks.borrow_mut();
                            if q.len() < 4 {
                                let delay = if empty_lock { 3 } else { 2 };
                                q.push((world.steps + delay, at, empty_lock));
                            }
                        }
                    }
                    if weapon_def.is_some_and(|w| !w.action.by_hand())
                        && !matches!(class, gunfight_sim::content::items::GunClass::Revolver)
                        && at.distance_squared(ears) <= 14.0 * 14.0
                    {
                        let mut q = self.casings.borrow_mut();
                        if q.len() < 16 {
                            let delay = 22 + u64::from(self.seq.get() % 11);
                            let shotgun =
                                matches!(class, gunfight_sim::content::items::GunClass::Shotgun);
                            q.push((world.steps + delay, at, shotgun));
                        }
                    }
                    let asm = gunfight_sim::weapon::assembly(world, gun);
                    let suppressed = asm.is_some_and(|a| a.suppressed);
                    // Physical cartridge & barrel acoustic scaling: distinguishes .22 vs 9mm vs .45
                    // and short carbines vs long .308/.338 rifles without multiplying clip memory.
                    let (cart_pitch, cart_gain, barrel_bright, subsonic) =
                        weapon_acoustic_scale(world, gun, class, asm);
                    let micro_jit = (((seq.wrapping_mul(37) % 19) as f32 / 18.0) - 0.5) * 0.044;
                    pitch = (cart_pitch * (1.0 + micro_jit)).clamp(0.72, 1.42);
                    // Muzzle directivity (Beck et al. 2011): shots aimed toward the listener
                    // project higher pressure AND brighter high-frequency shock fronts.
                    let directivity = if Some(by) == player {
                        directivity_lp = barrel_bright;
                        1.0
                    } else {
                        let to_ears = (ears - at).normalize_or_zero();
                        let cos_a = toward.normalize_or_zero().dot(to_ears).clamp(-1.0, 1.0);
                        directivity_lp = barrel_bright * (0.72 + 0.36 * (0.5 * (cos_a + 1.0)));
                        0.82 + 0.28 * (0.5 * (cos_a + 1.0))
                    };
                    if suppressed {
                        if subsonic {
                            // True subsonic + suppressed stealth load: whisper-quiet baffle thup + bolt.
                            early_send = 0.16;
                            reverb_send = 0.12;
                            directivity_lp *= 0.78;
                            duck = 0.0;
                            (bank.suppressed_report(class, seq), 0.36 * directivity * (0.85 + 0.15 * cart_gain))
                        } else {
                            early_send = 0.34;
                            reverb_send = 0.28;
                            duck = if at.distance(ears) < 4.0 { 0.22 } else { 0.0 };
                            (bank.suppressed_report(class, seq), 0.52 * directivity * (0.85 + 0.15 * cart_gain))
                        }
                    } else {
                        let boost = if asm.is_some_and(|a| a.report_db > 0.5) {
                            1.14
                        } else {
                            1.0
                        };
                        early_send = 0.85;
                        reverb_send = 0.90;
                        let d = at.distance(ears);
                        if d < 12.0 {
                            duck = (1.0 - d / 12.0).clamp(0.0, 1.0) * 0.75;
                        } else if d > 16.0 {
                            // Nonlinear atmospheric shock-stretching deepens distant gunfire reports.
                            let stretch = 1.0 - ((d - 16.0) / 140.0).clamp(0.0, 0.14);
                            pitch = (pitch * stretch).clamp(0.68, 1.42);
                        }
                        (bank.report(class, seq), boost * directivity * cart_gain)
                    }
                }
                Event::Blast { at, .. } => {
                    early_send = 1.1;
                    reverb_send = 1.25;
                    duck = 0.95;
                    pitch = 1.06;
                    if at.distance(ears) > 16.0 {
                        (bank.roar_far, 2.0)
                    } else {
                        (bank.roar, 1.9)
                    }
                }
                Event::FuelBlast { at, .. } => {
                    early_send = 1.15;
                    reverb_send = 1.40;
                    duck = 0.95;
                    // Fuel drum deflagrations rumble deeper and longer than HE frag detonations.
                    pitch = 0.80;
                    if at.distance(ears) > 16.0 {
                        (bank.roar_far, 2.1)
                    } else {
                        (bank.roar, 2.0)
                    }
                }
                Event::SmokePop { .. } => {
                    early_send = 0.45;
                    reverb_send = 0.45;
                    (bank.smoke_pop, 0.82)
                }
                Event::Struck { material, .. } if own_hit => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    let jit = (((seq.wrapping_mul(19) % 15) as f32 / 14.0) - 0.5) * 0.14;
                    pitch = (1.0 + jit).clamp(0.92, 1.08);
                    early_send = 0.10;
                    reverb_send = 0.10;
                    let mat_name = materials.get(material).map(|m| m.name.as_str());
                    person_hit_clip(bank, &world.content.people.flesh, mat_name, rings(material), false)
                }
                Event::Struck { on: Some(on), material, .. } if Some(on) == player => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    let jit = (((seq.wrapping_mul(23) % 15) as f32 / 14.0) - 0.5) * 0.14;
                    pitch = (1.0 + jit).clamp(0.92, 1.08);
                    early_send = 0.15;
                    reverb_send = 0.15;
                    duck = 0.6;
                    let mat_name = materials.get(material).map(|m| m.name.as_str());
                    person_hit_clip(bank, &world.content.people.flesh, mat_name, rings(material), true)
                }
                Event::Struck { on: Some(_), material, .. } => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    let jit = (((seq.wrapping_mul(29) % 15) as f32 / 14.0) - 0.5) * 0.16;
                    pitch = (1.0 + jit).clamp(0.90, 1.10);
                    early_send = 0.25;
                    reverb_send = 0.20;
                    let mat_name = materials.get(material).map(|m| m.name.as_str());
                    let (clip, share) = person_hit_clip(bank, &world.content.people.flesh, mat_name, rings(material), false);
                    (clip, share * 0.82)
                }
                Event::Struck { material, energy_j, .. } => {
                    if strikes >= MOST_STRIKES_A_STEP {
                        continue;
                    }
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    if strikes > 0 {
                        extra_delay_frames = strikes * 230 + (seq % 150);
                    }
                    strikes += 1;
                    let kind = break_kind(world, material);
                    early_send = 0.42;
                    reverb_send = 0.35;
                    let jit = (((seq.wrapping_mul(29) % 17) as f32 / 16.0) - 0.5) * 0.16;
                    let mass_shift = (1.08 - (energy_j / 2200.0).clamp(0.0, 1.0) * 0.20).clamp(0.84, 1.14);
                    pitch = (mass_shift + jit).clamp(0.76, 1.28);
                    let share = match kind {
                        BreakKind::Metal | BreakKind::Glass => 0.48,
                        BreakKind::Masonry | BreakKind::Wood | BreakKind::Plaster => 0.42,
                        BreakKind::Soft => 0.34,
                    };
                    (bank.struck(kind, seq), share)
                }
                Event::Kicked { on: Some(on), .. } if Some(on) == player => (bank.hurt, 0.7),
                Event::Kicked { on: Some(_), .. } => (bank.thud, 0.5),
                Event::Kicked { material, .. } if material.is_some_and(rings) => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    (bank.ping(seq), 0.8)
                }
                Event::Kicked { .. } => (bank.thud, 0.9),
                Event::Footstep { by, at } => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    early_send = 0.22;
                    reverb_send = 0.16;
                    let step = hearing::footfall(world, by, at);
                    if Some(by) != player {
                        step_margin_db = Some(hearing::free_field_db(world, step.db, at.distance(ears))
                            - hearing::noise_db(world, ears));
                    }
                    let speed = step.speed;
                    let jit = (((seq.wrapping_mul(23) % 15) as f32 / 14.0) - 0.5) * 0.14;
                    let pace_lift = ((speed - 2.0) * 0.025).clamp(-0.04, 0.07);
                    pitch = (1.0 + pace_lift + jit).clamp(0.86, 1.18);
                    // Compress the physical level range for quiet self-foley.
                    let relative = step.db - world.content.senses.hearing.footfall_walk_db;
                    let share = (0.24 * 10.0_f32.powf(relative / 40.0)).clamp(0.09, 0.48);
                    if step.crawling {
                        pitch = 0.92 + jit;
                        (bank.drag, share * 0.7)
                    } else {
                        (bank.footstep(step.surface, seq), share)
                    }
                }
                Event::Handled { by, what, at } => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    let jit = (((seq.wrapping_mul(19) % 13) as f32 / 12.0) - 0.5) * 0.10;
                    pitch = (1.0 + jit).clamp(0.92, 1.08);
                    early_send = 0.14;
                    reverb_send = 0.10;
                    let weapon_def = gunfight_sim::items::in_hands(&world.items, by)
                        .and_then(|g| world.def(g)?.weapon());
                    let class = weapon_def.map(|w| w.class);
                    if matches!(what, gunfight_sim::event::Handling::Bolt)
                        && weapon_def.is_some_and(|w| w.action.by_hand())
                        && !matches!(class, Some(gunfight_sim::content::items::GunClass::Revolver))
                        && at.distance_squared(ears) <= 14.0 * 14.0
                    {
                        let mut q = self.casings.borrow_mut();
                        if q.len() < 16 {
                            let delay = 18 + u64::from(seq % 11);
                            let shotgun = matches!(
                                class,
                                Some(gunfight_sim::content::items::GunClass::Shotgun)
                            );
                            q.push((world.steps + delay, at, shotgun));
                        }
                    }
                    (bank.handled_for(what, class), 0.48)
                }
                Event::Callout { kind, .. } => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    let jit = (((seq.wrapping_mul(17) % 11) as f32 / 10.0) - 0.5) * 0.12;
                    pitch = (1.0 + jit).clamp(0.92, 1.08);
                    early_send = 0.45;
                    reverb_send = 0.45;
                    (bank.callout(kind, seq), 0.45)
                }
                Event::Door { slam, .. } => {
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    let jit = (((seq.wrapping_mul(29) % 13) as f32 / 12.0) - 0.5) * 0.16;
                    pitch = (1.0 + jit).clamp(0.90, 1.10);
                    early_send = if slam { 0.65 } else { 0.25 };
                    reverb_send = if slam { 0.60 } else { 0.20 };
                    if slam {
                        (bank.door_slam, 0.85)
                    } else {
                        (bank.door_open, 0.42)
                    }
                }
                Event::Broke { material, voxels, .. } => {
                    if voxels == 0 || !top_breaks.contains(&Some(ev_idx)) {
                        continue;
                    }
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    if breaks > 0 {
                        extra_delay_frames = breaks * 240 + (seq % 160);
                    }
                    breaks += 1;
                    early_send = 0.55;
                    reverb_send = 0.52;
                    let jit = (((seq.wrapping_mul(31) % 17) as f32 / 16.0) - 0.5) * 0.14;
                    let chunk_shift = (1.14 - 0.08 * (voxels as f32).ln_1p()).clamp(0.78, 1.16);
                    pitch = (chunk_shift + jit).clamp(0.74, 1.26);
                    let kind = break_kind(world, material);
                    let scale = (0.42 + 0.17 * (voxels as f32).ln_1p()).min(1.18);
                    (bank.broke(kind, seq), scale)
                }
                Event::NearMiss { near, speed_mps, .. } => {
                    if Some(near) != player {
                        continue;
                    }
                    early_send = 0.45;
                    reverb_send = 0.32;
                    if speed_mps >= 343.0 {
                        let seq = self.seq.get().wrapping_add(1);
                        self.seq.set(seq);
                        duck = 0.45;
                        pitch = (0.88 + (speed_mps - 343.0) / 1400.0).clamp(0.86, 1.24);
                        (bank.crack_super(seq), 0.95)
                    } else {
                        pitch = (0.85 + speed_mps / 1100.0).clamp(0.84, 1.15);
                        (bank.whiz_sub, 0.58)
                    }
                }
                Event::Ricochet { speed_mps, .. } => {
                    if ricochets >= MOST_RICOCHETS_A_STEP {
                        continue;
                    }
                    let seq = self.seq.get().wrapping_add(1);
                    self.seq.set(seq);
                    if ricochets > 0 {
                        extra_delay_frames = ricochets * 260 + (seq % 140);
                    }
                    ricochets += 1;
                    let jit = (((seq.wrapping_mul(23) % 15) as f32 / 14.0) - 0.5) * 0.14;
                    let spd_shift = (0.86 + (speed_mps / 550.0) * 0.26).clamp(0.84, 1.18);
                    pitch = (spd_shift + jit).clamp(0.78, 1.24);
                    early_send = 0.55;
                    reverb_send = 0.50;
                    let scale = (0.40 + (speed_mps / 450.0) * 0.34).clamp(0.36, 0.78);
                    (bank.ricochet(seq), scale)
                }
                Event::Died { at, .. } => {
                    if at.distance_squared(ears) <= 28.0 * 28.0 {
                        let mut q = self.falls.borrow_mut();
                        if q.len() < 8 {
                            q.push((world.steps + 22, at));
                        }
                    }
                    continue;
                }
                Event::Wounded { .. } => continue,
            };

            let own = own_hit
                || matches!(*event,
                    Event::Shot { by, .. }
                    | Event::Footstep { by, .. }
                    | Event::Handled { by, .. }
                    | Event::Kicked { by, .. }
                    | Event::Callout { by, .. }
                    | Event::Door { by: Some(by), .. }
                    if Some(by) == player)
                || matches!(*event,
                    Event::Struck { on: Some(on), .. }
                    | Event::Kicked { on: Some(on), .. }
                    if Some(on) == player);
            let at = event.at();
            let (wall_db, hear_at) = if own || matches!(*event, Event::NearMiss { .. }) {
                (0.0, at)
            } else {
                hearing::diffracted_wall_path(world, at, ears)
            };
            if step_margin_db.is_some_and(|margin| margin <= wall_db) {
                continue;
            }
            if !own && matches!(*event, Event::Shot { .. }) {
                // A report coming out through a window carries the source
                // room's reflections even if the listener is in the open.
                let source = hearing::acoustic_room(world, at);
                let bloom = 0.75 + 0.65 * source.enclosed;
                early_send *= bloom;
                reverb_send *= bloom;
            }
            let mut spec = build_voice(
                clip,
                share,
                hear_at,
                ears,
                own,
                wall_db,
                early_send,
                reverb_send,
            );
            spec.pitch = pitch;
            spec.lp_hz = (spec.lp_hz * directivity_lp).clamp(200.0, 19_000.0);
            spec.duck = duck;
            spec.delay_frames = spec.delay_frames.saturating_add(extra_delay_frames);
            if matches!(*event, Event::NearMiss { .. }) {
                // Razor-sharp left/right stereo crack localization as the shock cone passes the ear.
                spec.pan = near_miss_pan(at, ears);
                spec.delay_frames = 0;
            }
            if ear_pro {
                // Active electronic earmuffs clamp impulsive gunshots/blasts while passing footsteps clearly.
                let loud_impulse = match *event {
                    Event::Shot { gun, .. } => !gunfight_sim::weapon::is_suppressed(world, gun),
                    Event::Blast { .. } | Event::FuelBlast { .. } => true,
                    _ => false,
                };
                if loud_impulse {
                    apply_ear_pro_compression(&mut spec);
                }
            }
            self.send(EngineCmd::Play(spec));
        }
    }
}

/// Derives continuous per-weapon acoustic pitch, blast gain, and brightness scaling
/// from the gun's actual cartridge propellant energy and assembled barrel length.
fn weapon_acoustic_scale(
    world: &World,
    gun: gunfight_sim::ItemId,
    class: gunfight_sim::content::items::GunClass,
    asm: Option<gunfight_sim::weapon::Assembly>,
) -> (f32, f32, f32, bool) {
    use gunfight_sim::content::items::GunClass;
    let ref_j = match class {
        GunClass::Pistol | GunClass::Smg => 1450.0,
        GunClass::Revolver => 2600.0,
        GunClass::Carbine => 4600.0,
        GunClass::Rifle | GunClass::Lmg => 5200.0,
        GunClass::Battle | GunClass::Dmr => 8800.0,
        GunClass::Bolt => 9500.0,
        GunClass::Shotgun => 7800.0,
    };
    let ref_barrel = match class {
        GunClass::Pistol => 0.115,
        GunClass::Revolver => 0.14,
        GunClass::Smg => 0.21,
        GunClass::Carbine => 0.34,
        GunClass::Rifle => 0.45,
        GunClass::Battle | GunClass::Dmr | GunClass::Lmg => 0.50,
        GunClass::Bolt => 0.58,
        GunClass::Shotgun => 0.50,
    };
    let loaded_ammo = world.items.get(gun).and_then(|item| {
        item.rounds
            .last()
            .copied()
            .or_else(|| {
                gunfight_sim::items::fed(&world.items, gun)
                    .and_then(|m| world.items.get(m))
                    .and_then(|m| m.rounds.last().copied())
            })
            .and_then(|id| world.content.item(id)?.ammo())
    });
    let ammo = loaded_ammo.or_else(|| {
        let w = world.def(gun)?.weapon()?;
        world
            .content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == w.cartridge)
    });
    let prop_j = ammo.map_or(ref_j, |a| a.propellant_j);
    let subsonic = ammo.is_some_and(|a| a.load == gunfight_sim::content::items::Load::Subsonic);
    let ratio = (prop_j / ref_j).clamp(0.12, 3.0);
    // Smaller propellant charges (e.g. .22 LR) pitch higher and quieter;
    // magnum cartridges (.338, .44, 7.62x54) pitch deeper and hit harder.
    let energy_pitch = ratio.powf(-0.14).clamp(0.80, 1.32);
    let mut energy_gain = ratio.powf(0.16).clamp(0.74, 1.18);
    let barrel = asm.map_or(ref_barrel, |a| a.barrel_length_m.max(0.06));
    let barrel_ratio = (barrel / ref_barrel).clamp(0.55, 1.6);
    // Shorter barrels exit higher-pressure unburned gas: slightly sharper, brighter bark.
    let barrel_pitch = barrel_ratio.powf(-0.08).clamp(0.93, 1.08);
    let mut barrel_bright = barrel_ratio.powf(-0.14).clamp(0.88, 1.12);
    if subsonic {
        // Subsonic loads eliminate supersonic crack and soften muzzle pressure.
        energy_gain *= 0.78;
        barrel_bright *= 0.80;
    }
    (energy_pitch * barrel_pitch, energy_gain, barrel_bright, subsonic)
}

/// Computes physical propagation parameters for a sound at `at` heard at `ears`:
/// - Inverse-distance gain attenuation + bounded broadband wall loss
/// - **ISO 9613-1 distance air absorption** low-pass cutoff (steep HF rolloff with range)
/// - **Frequency-dependent mass-law wall transmission** low-pass cutoff (concrete strips highs,
///   passing visceral low-end thump)
/// - Equal-power stereo pan & speed-of-sound arrival delay
#[allow(clippy::too_many_arguments)]
fn build_voice(
    clip: ClipId,
    share: f32,
    at: Vec3,
    ears: Vec3,
    own: bool,
    wall_db: f32,
    early_send: f32,
    reverb_send: f32,
) -> VoiceSpec {
    if own {
        return VoiceSpec {
            clip,
            gain: VOLUME * share,
            pan: 0.0,
            pitch: 1.0,
            delay_frames: 0,
            lp_hz: 19_000.0,
            early_send,
            reverb_send,
            duck: 0.0,
        };
    }
    let off = at - ears;
    let distance = off.length();
    let spread = (NEAR_M / distance.max(NEAR_M)).min(1.0);
    let wall_gain = if wall_db > 0.0 {
        10.0_f32.powf(-wall_db.min(MAX_WALL_LOSS_DB) / 20.0)
    } else {
        1.0
    };
    // ISO 9613-1 high-frequency air rolloff (~19 kHz close -> ~3.6 kHz at 30 m -> ~2.4 kHz far).
    let air_hz = (19_000.0 / (1.0 + 0.14 * distance)).clamp(2200.0, 19_000.0);
    // Mass-law wall transmission (+6 dB/oct): 24 dB concrete rolls off around ~340 Hz!
    let wall_hz = if wall_db > 0.5 {
        (18_000.0 * 10.0_f32.powf(-wall_db / 14.0)).clamp(240.0, 18_000.0)
    } else {
        19_000.0
    };
    let lp_hz = air_hz.min(wall_hz);
    let delay_s = (distance / SOUND_M_S).min(0.45);
    VoiceSpec {
        clip,
        gain: VOLUME * share * spread * wall_gain,
        pan: (off.x / distance.max(NEAR_M)).clamp(-1.0, 1.0),
        pitch: 1.0,
        delay_frames: (delay_s * synth::play::SR) as u32,
        lp_hz,
        // Direct sound falls as 1/r while diffuse reverb falls slower (~1/sqrt(r)),
        // giving distant gunshots authentic atmospheric echo depth (D/R distance cue).
        early_send: early_send * spread.powf(0.75) * (0.4 + 0.6 * wall_gain),
        reverb_send: reverb_send * spread.sqrt() * (0.45 + 0.55 * wall_gain),
        duck: 0.0,
    }
}

/// Picks the top `MOST_BREAKS_A_STEP` most salient `Event::Broke` indices for this step
/// (weighted by chunk size over listener distance) so major wall breaches and window
/// blowouts are never dropped behind tiny 1–3 voxel slivers.
fn selected_break_indices(events: &[Event], ears: Vec3) -> [Option<usize>; MOST_BREAKS_A_STEP as usize] {
    const CAP: usize = MOST_BREAKS_A_STEP as usize;
    let mut best: [(Option<usize>, f32); CAP] = [(None, 0.0); CAP];
    for (idx, event) in events.iter().enumerate() {
        let Event::Broke { at, voxels, .. } = *event else {
            continue;
        };
        if voxels == 0 {
            continue;
        }
        let score = (voxels as f32).sqrt() / (1.0 + at.distance(ears) * 0.25);
        if let Some(entry) = best.iter_mut().min_by(|a, b| a.1.total_cmp(&b.1))
            && score > entry.1
        {
            *entry = (Some(idx), score);
        }
    }
    best.map(|(i, _)| i)
}

/// Maps an impact on a person's flesh, hard trauma plate, or soft aramid vest to its foley clip.
fn person_hit_clip(
    bank: &Bank,
    flesh_name: &str,
    mat_name: Option<&str>,
    stiff_ring: bool,
    victim_is_player: bool,
) -> (ClipId, f32) {
    if mat_name == Some(flesh_name) {
        if victim_is_player {
            (bank.hurt, 0.88)
        } else {
            (bank.tick, 0.58)
        }
    } else if stiff_ring
        || matches!(
            mat_name,
            Some("ceramic" | "armour steel" | "mild steel" | "polyethylene")
        )
    {
        (bank.armor_plate, if victim_is_player { 0.78 } else { 0.72 })
    } else {
        (bank.armor_vest, if victim_is_player { 0.80 } else { 0.62 })
    }
}

/// Sharp left/right stereo pan for a bullet passing right beside the player's ears.
fn near_miss_pan(at: Vec3, ears: Vec3) -> f32 {
    let off = at - ears;
    let horiz = off.truncate().length().max(0.20);
    (off.x / horiz).clamp(-0.96, 0.96)
}

/// Active electronic hearing-protection impulse compression for loud shots and blasts.
fn apply_ear_pro_compression(spec: &mut VoiceSpec) {
    spec.gain *= 0.68;
    spec.lp_hz = spec.lp_hz.min(6200.0);
}

/// Whether `person` currently wears hearing protection (`utility.ear_pro`).
fn has_ear_pro(world: &World, person: gunfight_sim::PersonId) -> bool {
    world.items.iter().any(|(_, item)| {
        matches!(item.place, gunfight_sim::items::Place::Worn { person: p, .. } if p == person)
            && world
                .content
                .item(item.def)
                .is_some_and(|d| matches!(d.kind, gunfight_sim::content::items::ItemKind::HearingProtection))
    })
}

fn transmission(world: &World, at: Vec3, ears: Vec3) -> f32 {
    10.0_f32.powf(-hearing::diffracted_wall_path(world, at, ears).0 / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dsp::{Biquad, Part};
    use synth::play::Source;
    use assert_no_alloc::{AllocDisabler, assert_no_alloc, violation_count};

    #[global_allocator]
    static ALLOCATOR: AllocDisabler = AllocDisabler;

    fn band_rms_mono(stereo: &[f32], highpass_hz: Option<f32>, lowpass_hz: Option<f32>) -> f32 {
        let mut hp = highpass_hz.map(|f| Biquad::highpass(synth::play::SR, f, 0.707));
        let mut lp = lowpass_hz.map(|f| Biquad::lowpass(synth::play::SR, f, 0.707));
        let mut sum = 0.0f64;
        let mut count = 0usize;
        for frame in stereo.as_chunks::<2>().0 {
            let mut y = 0.5 * (frame[0] + frame[1]);
            if let Some(f) = hp.as_mut() {
                y = f.run(y);
            }
            if let Some(f) = lp.as_mut() {
                y = f.run(y);
            }
            sum += f64::from(y) * f64::from(y);
            count += 1;
        }
        (sum / count.max(1) as f64).sqrt() as f32
    }

    fn render_engine_with(cmds: &[EngineCmd], seconds: f32) -> Vec<f32> {
        let bank = Arc::new(Bank::new(synth::play::SR));
        let (mut tx, rx) = RingBuffer::new(128);
        let knobs = AmbienceKnobs::new();
        let mut eng = AcousticEngine::new(synth::play::SR, bank, rx, knobs);
        for &c in cmds {
            let _ = tx.push(c);
        }
        let frames = (seconds * synth::play::SR) as usize;
        let mut buf = vec![0.0f32; frames * 2];
        for chunk in buf.chunks_mut(512) {
            eng.add(chunk);
        }
        buf
    }

    #[test]
    fn wall_transmission_low_passes_highs_far_more_than_lows() {
        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let at = Vec3::new(6.0, 0.0, 1.6);
        let open_spec = build_voice(clip, 1.0, at, ears, false, 0.0, 0.0, 0.0);
        let wall_spec = build_voice(clip, 1.0, at, ears, false, 24.0, 0.0, 0.0);

        let open_wav = render_engine_with(&[EngineCmd::Play(open_spec)], 0.35);
        let wall_wav = render_engine_with(&[EngineCmd::Play(wall_spec)], 0.35);

        let open_hi_lo = band_rms_mono(&open_wav, Some(2200.0), None)
            / band_rms_mono(&open_wav, None, Some(250.0)).max(1e-6);
        let wall_hi_lo = band_rms_mono(&wall_wav, Some(2200.0), None)
            / band_rms_mono(&wall_wav, None, Some(250.0)).max(1e-6);
        assert!(
            wall_hi_lo < open_hi_lo * 0.25,
            "concrete wall must strip >2.2 kHz highs far more than <250 Hz lows (open ratio={open_hi_lo:.3}, wall ratio={wall_hi_lo:.3})"
        );
    }

    #[test]
    fn distance_rolls_off_high_frequencies_per_iso_9613() {
        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Battle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let near_spec = build_voice(clip, 1.0, Vec3::new(2.0, 0.0, 1.6), ears, false, 0.0, 0.0, 0.0);
        let far_spec = build_voice(clip, 1.0, Vec3::new(35.0, 0.0, 1.6), ears, false, 0.0, 0.0, 0.0);

        let near_wav = render_engine_with(&[EngineCmd::Play(near_spec)], 0.45);
        let far_wav = render_engine_with(&[EngineCmd::Play(far_spec)], 0.55);

        let near_ratio = band_rms_mono(&near_wav, Some(3500.0), None)
            / band_rms_mono(&near_wav, None, Some(350.0)).max(1e-6);
        let far_ratio = band_rms_mono(&far_wav, Some(3500.0), None)
            / band_rms_mono(&far_wav, None, Some(350.0)).max(1e-6);
        assert!(
            far_ratio < near_ratio * 0.60,
            "35 m distant shot must lose high-frequency air brightness vs 2 m (near={near_ratio:.3}, far={far_ratio:.3})"
        );
    }

    #[test]
    fn enclosed_reflective_room_produces_stronger_tail_than_open_sky() {
        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let spec = build_voice(clip, 1.0, Vec3::ZERO, Vec3::ZERO, true, 0.0, 0.9, 0.95);

        let open_room = RoomState::default();
        let corridor = RoomState {
            enclosed: 0.92,
            mean_dist_m: 3.2,
            reflectivity: 0.88,
            open_sky: false,
            rays: [
                (2.2, 1.0, 0.88),
                (3.4, 0.707, 0.88),
                (8.5, 0.0, 0.88),
                (3.4, -0.707, 0.88),
                (2.2, -1.0, 0.88),
                (3.4, -0.707, 0.88),
                (8.5, 0.0, 0.88),
                (3.4, 0.707, 0.88),
            ],
        };

        let open_wav = render_engine_with(&[EngineCmd::Room(open_room), EngineCmd::Play(spec)], 0.9);
        let indoor_wav = render_engine_with(&[EngineCmd::Room(corridor), EngineCmd::Play(spec)], 0.9);

        // Compare late tail energy after dry clip finishes (0.35s..0.85s).
        let start = (0.35 * synth::play::SR) as usize * 2;
        let tail_open = band_rms_mono(&open_wav[start..], None, None);
        let tail_indoor = band_rms_mono(&indoor_wav[start..], None, None);
        assert!(
            tail_indoor > tail_open * 2.2,
            "enclosed reflective corridor must ring much longer than open sky (indoor={tail_indoor:.5}, open={tail_open:.5})"
        );
    }

    #[test]
    fn simultaneous_firefight_burst_stays_finite_and_bounded_under_limiter() {
        let bank = Bank::new(synth::play::SR);
        let mut cmds = Vec::new();
        for k in 0..8u32 {
            let clip = bank.report(gunfight_sim::content::items::GunClass::Lmg, k);
            cmds.push(EngineCmd::Play(build_voice(
                clip,
                1.2,
                Vec3::ZERO,
                Vec3::ZERO,
                true,
                0.0,
                0.9,
                0.9,
            )));
        }
        cmds.push(EngineCmd::Play(build_voice(
            bank.roar,
            2.0,
            Vec3::ZERO,
            Vec3::ZERO,
            true,
            0.0,
            1.0,
            1.0,
        )));
        let wav = render_engine_with(&cmds, 0.5);
        assert!(wav.iter().all(|s| s.is_finite()));
        let peak = wav.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.5 && peak <= 1.001, "soft limiter must keep heavy firefight bounded <= 1.0 (peak={peak:.4})");
    }

    #[test]
    fn ambience_source_stays_finite_and_bounded() {
        let bank = Arc::new(Bank::new(synth::play::SR));
        let (_tx, rx) = RingBuffer::new(32);
        let knobs = AmbienceKnobs::new();
        knobs.rain.set(0.8);
        knobs.wind.set(0.6);
        knobs.room.set(0.5);
        knobs.strain.set(0.7);
        knobs.hum.set(0.5);
        knobs.ring.set(0.4);
        let mut eng = AcousticEngine::new(synth::play::SR, bank, rx, knobs);
        let mut buf = vec![0.0f32; 4096];
        eng.add(&mut buf);
        assert!(buf.iter().all(|s| s.is_finite()));
        let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.001 && peak < 0.5, "ambience peak out of range: {peak}");
    }

    #[test]
    fn routing_uses_the_same_step_threshold_as_npcs_and_separate_injury_signals() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::world(content, 4, Some("cqb")).unwrap();
        let me = world.player.unwrap();
        let at = world.people.get(me).unwrap().at;
        let ear = world.people.get(me).unwrap().head();
        let by = gunfight_sim::body::spawn(&mut world, at, 0.0);
        let mut snd = Sound::silent();
        snd.reduced = false;
        let (tx, mut rx) = RingBuffer::new(32);
        snd.tx = RefCell::new(tx);
        let mut route = |world: &mut World, point, speed| {
            world.steps += 6;
            world.events.clear();
            world.people.get_mut(by).unwrap().velocity = glam::Vec2::X * speed;
            let ev = Event::Footstep { by, at: point };
            let heard = hearing::hears(world, &hearing::sound(world, &ev).unwrap(), ear);
            world.events.push(ev);
            snd.hear(world);
            let mut played = None;
            while let Ok(command) = rx.pop() {
                if let EngineCmd::Play(spec) = command { played = Some(spec); }
            }
            assert_eq!(played.is_some(), heard);
            played
        };
        let mut sky = calendar::weather(&world);
        sky.rain = 0.0;
        sky.snow = 0.0;
        world.sky = Some(sky);
        let patient = &mut world.people.get_mut(me).unwrap().health;
        patient.hp *= 0.3;
        patient.injury.hit(gunfight_sim::body::Part::Torso, 32.0, false);
        let near = route(&mut world, at, 4.0).unwrap();
        assert!(snd.knobs.strain.get() == 0.0 && snd.knobs.breath.get() == 0.0);
        world.people.get_mut(me).unwrap().health.injury.hit(gunfight_sim::body::Part::Torso, 32.0, true);
        assert!(route(&mut world, at + Vec3::X * 2.2, 1.4).is_none());
        assert!(snd.knobs.strain.get() == 0.0 && snd.knobs.breath.get() > 0.0);
        world.people.get_mut(me).unwrap().health.injury.bleed(15.0);
        assert!(route(&mut world, at - Vec3::X * 80.0, 4.0).is_none());
        assert!(snd.knobs.strain.get() > 0.0);
        world.people.get_mut(by).unwrap().health.hp = world.content.people.health.down_hp;
        let drag = route(&mut world, at, 4.0).unwrap();
        assert!(drag.clip == snd.bank.drag && drag.gain < near.gain);
        sky.rain = 1.0;
        world.sky = Some(sky);
        route(&mut world, at, 0.65);
    }

    /// Feed the real sandbox, room and event router into the same audio
    /// callback as a window. No audio device or frozen waveform required.
    #[test]
    fn sandbox_shot_reaches_the_mix_and_the_ears_recover() {
        use gunfight_sim::map::sandbox::{Opening, encounter};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).unwrap());
        for (site, seed) in [("home", 21), ("warehouse", 56)] {
            let mut world = encounter(content.clone(), seed, site, "kit.defender",
                "enemy.guard", 0, Opening::Defend).unwrap();
            let player = world.player.unwrap();
            world.sky = Some(calendar::Weather { rain: 0.8, ..calendar::natural(&world) });
            let mut snd = Sound::silent();
            let (tx, rx) = RingBuffer::new(CMD_RING);
            snd.tx = RefCell::new(tx);
            snd.reduced = false;
            let mut engine = AcousticEngine::new(synth::play::SR, snd.bank.clone(), rx, snd.knobs.clone());
            let mut buffer = vec![0.0; 2 * synth::play::SR as usize / gunfight_sim::STEPS_PER_S as usize];
            let mut peak = [0.0_f32; 2];
            let mut ringing = false;
            let before = violation_count();
            for tick in 0..220 {
                world.people.get_mut(player).unwrap().intent.trigger = tick == 30;
                world.step();
                snd.hear(&world);
                if tick == 30 {
                    assert!(world.events.iter().any(|e| matches!(e, Event::Shot { .. })));
                }
                ringing |= snd.hearing_loss_s() > 0.0;
                buffer.fill(0.0);
                assert_no_alloc(|| engine.add(&mut buffer));
                assert!(buffer.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
                let band = &mut peak[usize::from(tick >= 30)];
                *band = band.max(band_rms_mono(&buffer, None, None));
            }
            assert!(peak[1] > peak[0] * 2.0, "{site}: {peak:?}");
            assert!(ringing && snd.hearing_loss_s() == 0.0, "{site}");
            assert_eq!(violation_count(), before);
        }
    }

    #[test]
    fn combined_losses_muffle_without_erasing_cues_or_allocating() {
        let bank = Arc::new(Bank::new(synth::play::SR));
        let click = build_voice(bank.ping(0), 0.48, Vec3::ZERO, Vec3::ZERO, true, 0.0, 0.0, 0.0);
        let render = |blood, ring, breath, cue| {
            let knobs = AmbienceKnobs::new();
            knobs.strain.set(blood);
            knobs.ring.set(ring);
            knobs.breath.set(breath);
            let (mut tx, rx) = RingBuffer::new(4);
            let mut engine = AcousticEngine::new(synth::play::SR, bank.clone(), rx, knobs);
            let mut out = vec![0.0; synth::play::SR as usize];
            let mut lead = [0.0; 8192];
            tx.push(EngineCmd::Room(RoomState::default())).unwrap();
            let before = violation_count();
            assert_no_alloc(|| engine.add(&mut lead));
            if cue {
                tx.push(EngineCmd::Play(click)).unwrap();
            }
            assert_no_alloc(|| engine.add(&mut out));
            assert_eq!(violation_count(), before);
            assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            out
        };
        let dry = render(0.0, 0.0, 0.0, true);
        let reference = band_rms_mono(&dry, Some(3000.0), None);
        for (blood, ring) in [(0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
            let bed = render(blood, ring, 1.0, false);
            let mut mixed = render(blood, ring, 1.0, true);
            for (sample, background) in mixed.iter_mut().zip(bed) {
                *sample -= background;
            }
            let ratio = band_rms_mono(&mixed, Some(3000.0), None) / reference;
            assert!((0.2..0.75).contains(&ratio), "cue treble ratio {ratio}");
        }
        let breath = render(0.0, 0.0, 1.0, false);
        let pulse = render(1.0, 0.0, 0.0, false);
        assert!(band_rms_mono(&breath, Some(400.0), None) > 0.001);
        assert!(band_rms_mono(&pulse, None, Some(120.0)) > 0.001);
    }

    #[test]
    fn ear_protection_prevents_indoor_shot_ringing() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::world(content.clone(), 6, Some("office")).unwrap();
        let me = world.player.unwrap();
        let rifle_def = content
            .items()
            .find(|(_, d)| {
                d.weapon().is_some_and(|w| {
                    matches!(w.class, gunfight_sim::content::items::GunClass::Rifle)
                        && !w.suppressed
                })
            })
            .expect("unsuppressed rifle")
            .0;
        let gun = world.items.insert(gunfight_sim::items::Item::new(
            rifle_def,
            gunfight_sim::items::Place::Hands(me),
        ));
        let mut snd = Sound::silent();
        snd.reduced = false;
        snd.enclosed.set(0.85);
        snd.probe_step.set(world.steps);
        let at = world.people.get(me).unwrap().at + Vec3::Z * 1.4;
        world.events.push(Event::Shot {
            by: me,
            gun,
            at,
            toward: Vec3::X,
        });
        snd.hear(&world);
        assert!(snd.ring_level.get() > 0.1, "unprotected indoor rifle shot rings ears");

        let shot = world.events.pop().unwrap();
        for _ in 0..(RECOVERY_S / gunfight_sim::STEP_S).ceil() as u32 + 1 {
            let before = snd.hearing_loss_s();
            world.steps += 1;
            snd.hear(&world);
            assert!(snd.hearing_loss_s() <= before);
        }
        assert!(snd.hearing_loss_s() <= f32::EPSILON);
        snd.reduced = true;
        world.events.push(shot);
        snd.hear(&world);
        assert!(snd.hearing_loss_s() > 0.0 && snd.knobs.ring.get() == 0.0);

        let ear_def = content.item_id("utility.ear_pro").expect("ear_pro");
        world.items.insert(gunfight_sim::items::Item::new(
            ear_def,
            gunfight_sim::items::Place::worn(me, gunfight_sim::items::Wear::Dressed),
        ));
        let snd_pro = Sound::silent();
        snd_pro.enclosed.set(0.85);
        snd_pro.probe_step.set(world.steps);
        snd_pro.hear(&world);
        assert_eq!(snd_pro.ring_level.get(), 0.0, "ear protection prevents indoor shot ringing");
    }

    #[test]
    fn wall_attenuation_reduces_non_own_gain_without_silencing() {
        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let at = Vec3::new(6.0, 0.0, 1.6);
        let open = build_voice(clip, 1.0, at, ears, false, 0.0, 0.5, 0.5);
        let behind_wall = build_voice(clip, 1.0, at, ears, false, 18.0, 0.5, 0.5);
        let deep_wall = build_voice(clip, 1.0, at, ears, false, 60.0, 0.5, 0.5);
        assert!(behind_wall.gain < open.gain * 0.25);
        assert!(behind_wall.gain > 0.0);
        assert!((behind_wall.gain - deep_wall.gain).abs() < 1e-6);
        assert!(behind_wall.lp_hz < 1200.0 && deep_wall.lp_hz < 400.0);
    }

    #[test]
    fn last_round_and_low_mag_queue_distinct_mechanical_cues() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::world(content.clone(), 6, Some("open")).unwrap();
        let me = world.player.unwrap();
        if let Some(old) = gunfight_sim::items::in_hands(&world.items, me) {
            world.items.remove(old);
        }
        let rifle_def = content
            .items()
            .find_map(|(id, d)| {
                let w = d.weapon()?;
                (!w.action.by_hand() && w.magazine_family.is_some()).then_some(id)
            })
            .expect("autoloader rifle");
        let mag_fam = content.item(rifle_def).unwrap().weapon().unwrap().magazine_family.clone().unwrap();
        let cart = content.item(rifle_def).unwrap().weapon().unwrap().cartridge.clone();
        let mag_def = content
            .items()
            .find_map(|(id, d)| {
                let m = d.magazine()?;
                (m.family == mag_fam && m.cartridge == cart && m.capacity >= 10).then_some(id)
            })
            .expect("matching magazine");
        let ammo_def = content
            .items()
            .find_map(|(id, d)| (d.ammo()?.cartridge == cart).then_some(id))
            .expect("matching ammo");
        let gun = world.items.insert(gunfight_sim::items::Item::new(
            rifle_def,
            gunfight_sim::items::Place::Hands(me),
        ));
        let mut mag_item = gunfight_sim::items::Item::new(mag_def, gunfight_sim::items::Place::Fed(gun));
        mag_item.rounds = vec![ammo_def; 2];
        let mag = world.items.insert(mag_item);
        world.items.get_mut(gun).unwrap().rounds = vec![ammo_def];
        world.events.push(Event::Shot {
            by: me,
            gun,
            at: Vec3::Z * 1.4,
            toward: Vec3::X,
        });
        let snd = Sound::silent();
        snd.hear(&world);
        assert_eq!(snd.locks.borrow().len(), 1, "2 rounds left queues low-mag tick");
        assert!(!snd.locks.borrow()[0].2, "low-mag cue should not be empty lock");

        snd.locks.borrow_mut().clear();
        world.items.get_mut(gun).unwrap().rounds.clear();
        world.items.get_mut(mag).unwrap().rounds.clear();
        world.steps += 1;
        snd.hear(&world);
        assert_eq!(snd.locks.borrow().len(), 1, "empty mag queues bolt-lock cue");
        assert!(snd.locks.borrow()[0].2, "empty-mag cue must flag empty_lock");
    }

    #[test]
    fn room_state_updates_during_ringout_produce_no_discontinuity_clicks() {
        let bank = Arc::new(Bank::new(synth::play::SR));
        let (mut tx, rx) = RingBuffer::new(128);
        let knobs = AmbienceKnobs::new();
        let mut eng = AcousticEngine::new(synth::play::SR, Arc::clone(&bank), rx, knobs);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let shot = build_voice(clip, 1.0, ears, ears, true, 0.0, 0.90, 0.90);
        let room_a = RoomState {
            enclosed: 0.90,
            mean_dist_m: 3.0,
            reflectivity: 0.85,
            open_sky: false,
            rays: [(3.0, -0.7, 0.85), (3.2, 0.7, 0.85), (2.6, -0.4, 0.8), (2.8, 0.4, 0.8), (4.0, -0.9, 0.85), (4.0, 0.9, 0.85), (3.5, 0.0, 0.85), (3.5, 0.0, 0.85)],
        };
        let room_b = RoomState {
            enclosed: 0.55,
            mean_dist_m: 6.5,
            reflectivity: 0.35,
            open_sky: false,
            rays: [(6.0, -0.6, 0.35), (6.5, 0.6, 0.35), (5.0, -0.3, 0.35), (5.5, 0.3, 0.35), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (4.8, 0.0, 0.35), (4.8, 0.0, 0.35)],
        };
        let _ = tx.push(EngineCmd::Room(room_a));
        let _ = tx.push(EngineCmd::Play(shot));
        // Render 0.45 s while alternating RoomState at 10 Hz during tail ringout.
        let block = (synth::play::SR * 0.05) as usize;
        let mut out = vec![0.0f32; block * 9 * 2];
        for i in 0..9 {
            if i >= 2 {
                let _ = tx.push(EngineCmd::Room(if i % 2 == 0 { room_a } else { room_b }));
            }
            eng.add(&mut out[i * block * 2..(i + 1) * block * 2]);
        }
        // Check late tail (past 100 ms): no click jump > 0.08 between adjacent samples.
        let tail_start = (synth::play::SR * 0.10) as usize * 2;
        let mut max_jump = 0.0f32;
        for i in (tail_start + 2..out.len()).step_by(2) {
            let dl = (out[i] - out[i - 2]).abs();
            let dr = (out[i + 1] - out[i - 1]).abs();
            max_jump = max_jump.max(dl).max(dr);
        }
        assert!(
            max_jump < 0.08,
            "10 Hz room updates must stay click-free (max tail sample jump {max_jump:.4})"
        );
    }

    #[test]
    fn open_sky_gunshot_produces_distant_outdoor_slapback_tail() {
        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Battle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let shot = build_voice(clip, 1.0, ears, ears, true, 0.0, 0.85, 0.90);
        let open_room = RoomState {
            enclosed: 0.0,
            mean_dist_m: 14.0,
            reflectivity: 0.25,
            open_sky: true,
            rays: [(0.0, 0.0, 0.0); 8],
        };
        let dry_shot = build_voice(clip, 1.0, ears, ears, true, 0.0, 0.0, 0.0);
        let wav = render_engine_with(&[EngineCmd::Room(open_room), EngineCmd::Play(shot)], 0.50);
        let dry = render_engine_with(&[EngineCmd::Room(open_room), EngineCmd::Play(dry_shot)], 0.50);
        let slap_lo = (synth::play::SR * 0.165) as usize * 2;
        let slap_hi = (synth::play::SR * 0.36) as usize * 2;
        let slap_rms = band_rms_mono(&wav[slap_lo..slap_hi], Some(120.0), Some(1400.0));
        let dry_rms = band_rms_mono(&dry[slap_lo..slap_hi], Some(120.0), Some(1400.0));
        assert!(
            slap_rms > 0.005 && slap_rms > dry_rms * 2.5,
            "open-sky rifle shot must produce clear 165-360 ms outdoor terrain slapback (slap={slap_rms:.5}, dry={dry_rms:.5})"
        );
    }

    #[test]
    fn heavy_calibers_carry_stronger_sub_bass_body_than_smg_and_suppressed_cuts_blast() {
        let bank = Bank::new(synth::play::SR);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let dry_room = RoomState::default();
        let render = |clip, gain| {
            let spec = build_voice(clip, gain, ears, ears, true, 0.0, 0.0, 0.0);
            render_engine_with(&[EngineCmd::Room(dry_room), EngineCmd::Play(spec)], 0.25)
        };
        let smg = render(bank.report(gunfight_sim::content::items::GunClass::Smg, 0), 1.0);
        let shotgun = render(bank.report(gunfight_sim::content::items::GunClass::Shotgun, 0), 1.0);
        let rifle = render(bank.report(gunfight_sim::content::items::GunClass::Rifle, 0), 1.0);
        let supp = render(bank.suppressed_report(gunfight_sim::content::items::GunClass::Rifle, 0), 0.52);

        let sub_smg = band_rms_mono(&smg, Some(35.0), Some(170.0));
        let sub_shotgun = band_rms_mono(&shotgun, Some(35.0), Some(170.0));
        let low_rifle = band_rms_mono(&rifle, Some(40.0), Some(500.0));
        let low_supp = band_rms_mono(&supp, Some(40.0), Some(500.0));

        assert!(
            sub_shotgun > sub_smg * 1.35,
            "shotgun sub-bass ({sub_shotgun:.4}) must clearly exceed SMG ({sub_smg:.4})"
        );
        assert!(
            low_supp < low_rifle * 0.45,
            "suppressed rifle low-band blast ({low_supp:.4}) must drop >55% vs unsuppressed ({low_rifle:.4})"
        );
    }

    #[test]
    fn blowing_wall_breach_immediately_drops_wall_db_and_brightens_transmitted_audio() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).expect("load content"));
        let mut world = gunfight_sim::map::world(content.clone(), 4, Some("cqb")).expect("cqb world");
        let player = world.player.expect("player");
        let pat = world.people.get(player).expect("player body").at;
        // Quick-play maps always place the 30 cm concrete blind wall 1.5 m east of spawn.
        let ears = pat + Vec3::new(0.0, 0.0, 1.235);
        let source = pat + Vec3::new(2.2, 0.0, 1.235);

        let db_intact = hearing::wall_db(&world, source, ears);
        assert!(
            db_intact > 20.0,
            "intact concrete blind wall must heavily attenuate sound (got {db_intact:.1} dB)"
        );

        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let spec_intact = build_voice(clip, 1.0, source, ears, false, db_intact, 0.0, 0.0);
        let wav_intact = render_engine_with(&[EngineCmd::Play(spec_intact)], 0.30);
        let hi_intact = band_rms_mono(&wav_intact, Some(2000.0), None);

        // Chew a breach right through the 30 cm reinforced concrete blind wall with sustained 7.62x51 fire.
        let ammo = content
            .items()
            .filter_map(|(_, d)| d.ammo())
            .find(|a| a.cartridge == "7.62x51" && a.pellets == 1)
            .expect("7.62x51 ammo");
        for i in 0..32u32 {
            let dy = ((i % 3) as f32 - 1.0) * 0.012;
            world.rounds.push(gunfight_sim::rounds::Round {
                at: ears + Vec3::new(0.2, dy, 0.0),
                velocity: Vec3::new(830.0, 0.0, 0.0),
                projectile: ammo.projectile(),
                by: player,
                age_s: 0.0,
                seed: 900 + i,
                tracer: false,
                hurt: gunfight_sim::rounds::Hurt::of(&content, ammo, 830.0),
                passed: Vec::new(),
                cracked: false,
            });
            world.step();
        }

        let db_breached = hearing::wall_db(&world, source, ears);
        assert!(
            db_breached < 1.0,
            "breached concrete wall must transmit sound cleanly (intact={db_intact:.1} dB, breached={db_breached:.1} dB)"
        );
        let spec_breached = build_voice(clip, 1.0, source, ears, false, db_breached, 0.0, 0.0);
        let wav_breached = render_engine_with(&[EngineCmd::Play(spec_breached)], 0.30);
        let hi_breached = band_rms_mono(&wav_breached, Some(2000.0), None);
        assert!(
            hi_breached > hi_intact * 4.0,
            "sound through breached wall must flood bright highs (breached={hi_breached:.5}, intact={hi_intact:.5})"
        );
    }

    #[test]
    fn distant_shot_has_higher_reverb_to_direct_ratio_than_close_shot() {
        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let near = build_voice(clip, 1.0, Vec3::new(3.0, 0.0, 1.6), ears, false, 0.0, 0.85, 0.90);
        let far = build_voice(clip, 1.0, Vec3::new(28.0, 0.0, 1.6), ears, false, 0.0, 0.85, 0.90);
        let near_dr = near.reverb_send / near.gain.max(1e-6);
        let far_dr = far.reverb_send / far.gain.max(1e-6);
        assert!(
            far_dr > near_dr * 2.2,
            "distant shot must carry a much stronger diffuse reverb-to-direct ratio (far={far_dr:.3}, near={near_dr:.3})"
        );
    }

    #[test]
    fn near_miss_pans_sharply_left_or_right_and_ear_pro_compresses_impulses() {
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let pan_l = near_miss_pan(Vec3::new(-0.45, 0.10, 1.55), ears);
        let pan_r = near_miss_pan(Vec3::new(0.45, -0.10, 1.55), ears);
        assert!(pan_l < -0.85, "bullet passing left of ear must pan hard left (got {pan_l:.2})");
        assert!(pan_r > 0.85, "bullet passing right of ear must pan hard right (got {pan_r:.2})");

        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let mut shot = build_voice(clip, 1.0, ears, ears, true, 0.0, 0.8, 0.8);
        let raw_gain = shot.gain;
        let raw_lp = shot.lp_hz;
        apply_ear_pro_compression(&mut shot);
        assert!(shot.gain < raw_gain * 0.75, "active ear-pro must attenuate impulsive shot gain");
        assert!(shot.lp_hz <= 6200.0 && shot.lp_hz < raw_lp, "active ear-pro must roll off harsh blast HF");
    }

    #[test]
    fn early_reflection_delay_jumps_mid_ringout_produce_no_clicks() {
        let bank = Arc::new(Bank::new(synth::play::SR));
        let (mut tx, rx) = RingBuffer::new(64);
        let knobs = AmbienceKnobs::new();
        let mut eng = AcousticEngine::new(synth::play::SR, Arc::clone(&bank), rx, knobs);
        let close_room = RoomState {
            enclosed: 0.90,
            mean_dist_m: 1.8,
            reflectivity: 0.85,
            open_sky: false,
            rays: [(1.6, -0.8, 0.85); 8],
        };
        let wide_room = RoomState {
            enclosed: 0.85,
            mean_dist_m: 8.0,
            reflectivity: 0.85,
            open_sky: false,
            rays: [(8.5, -0.8, 0.85); 8],
        };
        let _ = tx.push(EngineCmd::Room(close_room));
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let spec = build_voice(clip, 1.0, ears, ears, true, 0.0, 0.95, 0.0);
        let _ = tx.push(EngineCmd::Play(spec));
        // Render 90 ms so the initial dry shockwave has passed and smooth room tail rings.
        let mut warm = vec![0.0f32; (synth::play::SR * 0.09) as usize * 2];
        eng.add(&mut warm);
        let prev_l = warm[warm.len() - 2];
        let prev_r = warm[warm.len() - 1];
        // Abruptly jump all 8 early-reflection ray distances from 1.6 m -> 8.5 m mid-ringout.
        let _ = tx.push(EngineCmd::Room(wide_room));
        let mut after = vec![0.0f32; 2048 * 2];
        eng.add(&mut after);
        let mut max_delta = (after[0] - prev_l).abs().max((after[1] - prev_r).abs());
        for i in 1..2048 {
            let dl = (after[i * 2] - after[(i - 1) * 2]).abs();
            let dr = (after[i * 2 + 1] - after[(i - 1) * 2 + 1]).abs();
            max_delta = max_delta.max(dl).max(dr);
        }
        assert!(
            max_delta < 0.08,
            "early reflection delay jump must fade-swap without click (max_delta={max_delta:.4})"
        );
    }

    #[test]
    fn panned_voice_delivers_physical_interaural_time_difference() {
        let bank = Bank::new(synth::play::SR);
        let clip = bank.report(gunfight_sim::content::items::GunClass::Rifle, 0);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        // Hard-left source (-5 m X): left ear must detect onset before right ear by ~0.5..0.65 ms.
        let mut spec_l = build_voice(clip, 1.0, Vec3::new(-5.0, 0.0, 1.6), ears, false, 0.0, 0.0, 0.0);
        spec_l.delay_frames = 0;
        let wav_l = render_engine_with(&[EngineCmd::Play(spec_l)], 0.05);
        let first_onset = |wav: &[f32], ch: usize| -> usize {
            let peak = wav.iter().skip(ch).step_by(2).fold(0.0f32, |m, x| m.max(x.abs()));
            let thresh = peak * 0.20;
            wav.iter()
                .skip(ch)
                .step_by(2)
                .position(|x| x.abs() >= thresh)
                .unwrap_or(usize::MAX)
        };
        let l_on = first_onset(&wav_l, 0);
        let r_on = first_onset(&wav_l, 1);
        assert!(
            r_on > l_on + 15 && r_on < l_on + 34,
            "hard-left shot must arrive at left ear ~0.6 ms before right ear (left={l_on}, right={r_on})"
        );

        // Hard-right source (+5 m X): right ear must detect onset first.
        let mut spec_r = build_voice(clip, 1.0, Vec3::new(5.0, 0.0, 1.6), ears, false, 0.0, 0.0, 0.0);
        spec_r.delay_frames = 0;
        let wav_r = render_engine_with(&[EngineCmd::Play(spec_r)], 0.05);
        let l_on_r = first_onset(&wav_r, 0);
        let r_on_r = first_onset(&wav_r, 1);
        assert!(
            l_on_r > r_on_r + 15 && l_on_r < r_on_r + 34,
            "hard-right shot must arrive at right ear ~0.6 ms before left ear (left={l_on_r}, right={r_on_r})"
        );
    }

    #[test]
    fn silence_and_pause_ambience_zero_continuous_beds_and_rearm_probe() {
        let sound = Sound::silent();
        sound.knobs.rain.set(0.8);
        sound.knobs.ring.set(0.6);
        sound.knobs.strain.set(0.5);
        sound.probe_step.set(42);
        sound.ring_level.set(0.6);

        sound.pause_ambience();
        assert_eq!(sound.knobs.rain.get(), 0.0);
        assert_eq!(sound.knobs.ring.get(), 0.0);
        assert_eq!(sound.knobs.strain.get(), 0.0);
        assert_eq!(sound.probe_step.get(), u64::MAX);

        sound.knobs.hum.set(0.7);
        sound.probe_step.set(99);
        sound.silence();
        assert_eq!(sound.knobs.hum.get(), 0.0);
        assert_eq!(sound.ring_level.get(), 0.0);
        assert_eq!(sound.probe_step.get(), u64::MAX);
    }

    #[test]
    fn full_acoustic_mix_maintains_headroom_zero_dc_and_scene_contrast() {
        use gunfight_sim::content::items::GunClass;
        let bank = Bank::new(synth::play::SR);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let corridor = RoomState {
            enclosed: 0.92,
            mean_dist_m: 3.4,
            reflectivity: 0.86,
            open_sky: false,
            rays: [
                (2.2, 1.0, 0.88),
                (3.6, 0.7, 0.88),
                (4.8, 0.0, 0.88),
                (3.6, -0.7, 0.88),
                (2.2, -1.0, 0.88),
                (4.0, -0.7, 0.85),
                (5.2, 0.0, 0.85),
                (4.0, 0.7, 0.85),
            ],
        };
        let outdoor = RoomState::default();
        let rifle = build_voice(bank.report(GunClass::Battle, 0), 1.05, ears, ears, true, 0.0, 0.85, 0.90);
        let indoor_wav = render_engine_with(&[EngineCmd::Room(corridor), EngineCmd::Play(rifle)], 0.75);
        let outdoor_wav = render_engine_with(&[EngineCmd::Room(outdoor), EngineCmd::Play(rifle)], 0.75);

        let mut combat_cmds = vec![EngineCmd::Room(corridor)];
        combat_cmds.push(EngineCmd::Play(build_voice(bank.report(GunClass::Rifle, 0), 1.0, Vec3::new(-4.0, 2.0, 1.5), ears, false, 0.0, 0.85, 0.90)));
        combat_cmds.push(EngineCmd::Play(build_voice(bank.report(GunClass::Shotgun, 1), 1.1, Vec3::new(3.5, 1.0, 1.5), ears, false, 0.0, 0.85, 0.90)));
        combat_cmds.push(EngineCmd::Play(build_voice(bank.roar, 1.9, Vec3::new(6.0, -2.0, 0.6), ears, false, 0.0, 1.1, 1.25)));
        combat_cmds.push(EngineCmd::Play(build_voice(bank.broke(BreakKind::Masonry, 0), 0.9, Vec3::new(3.2, 0.8, 1.2), ears, false, 0.0, 0.55, 0.52)));
        combat_cmds.push(EngineCmd::Play(build_voice(bank.broke(BreakKind::Glass, 1), 0.8, Vec3::new(-2.8, 1.2, 1.4), ears, false, 0.0, 0.55, 0.52)));
        let combat_wav = render_engine_with(&combat_cmds, 0.85);

        for (label, wav) in [("indoor", &indoor_wav), ("outdoor", &outdoor_wav), ("combat", &combat_wav)] {
            let peak = wav.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let dc = (wav.iter().copied().map(f64::from).sum::<f64>() / wav.len().max(1) as f64).abs() as f32;
            let diff_rms = {
                let mut sum = 0.0f64;
                let mut n = 0usize;
                for lr in wav.as_chunks::<2>().0 {
                    let d = f64::from(lr[0] - lr[1]);
                    sum += d * d;
                    n += 1;
                }
                (sum / n.max(1) as f64).sqrt() as f32
            };
            let sub = band_rms_mono(wav, Some(30.0), Some(160.0));
            let mid = band_rms_mono(wav, Some(600.0), Some(2500.0));
            let bite = band_rms_mono(wav, Some(2500.0), Some(8000.0));
            eprintln!("MIX {label:8} peak={peak:.3} dc={dc:.5} stereo_diff={diff_rms:.4} | sub={sub:.3} mid={mid:.3} bite={bite:.3}");
            assert!(wav.iter().all(|s| s.is_finite()), "{label} mix must be finite");
            assert!(peak <= 1.001, "{label} mix must stay cleanly below digital clip (peak={peak:.4})");
            assert!(dc < 0.004, "{label} mix DC offset too high ({dc:.5})");
            assert!(diff_rms > 0.008, "{label} mix must preserve genuine stereo decorrelation ({diff_rms:.4})");
        }
        let tail_lo = (synth::play::SR * 0.14) as usize * 2;
        let tail_hi = (synth::play::SR * 0.65) as usize * 2;
        let indoor_tail = band_rms_mono(&indoor_wav[tail_lo..tail_hi], Some(80.0), Some(6000.0));
        let outdoor_tail = band_rms_mono(&outdoor_wav[tail_lo..tail_hi], Some(80.0), Some(6000.0));
        assert!(
            indoor_tail > outdoor_tail * 1.8,
            "reflective indoor corridor tail ({indoor_tail:.4}) must strongly exceed open-sky tail ({outdoor_tail:.4})"
        );
    }

    #[test]
    fn frag_shrapnel_flood_never_steals_blast_roar_and_staggers_impacts() {
        let bank = Bank::new(synth::play::SR);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let mut cmds = Vec::new();
        let mut blast_spec = build_voice(bank.roar, 2.0, Vec3::new(4.0, 0.0, 1.0), ears, false, 0.0, 1.1, 1.25);
        blast_spec.duck = 0.95;
        cmds.push(EngineCmd::Play(blast_spec));
        for i in 0..47 {
            let mut shot = build_voice(
                bank.report(gunfight_sim::content::items::GunClass::Rifle, i),
                1.1,
                Vec3::new(5.0, (i as f32) * 0.2, 1.5),
                ears,
                false,
                0.0,
                0.85,
                0.90,
            );
            shot.duck = 0.6;
            cmds.push(EngineCmd::Play(shot));
        }
        let baseline_wav = render_engine_with(&cmds, 0.9);
        for i in 0..60 {
            let thud = build_voice(bank.thud, 0.25, Vec3::new(6.0, (i as f32) * 0.1, 0.5), ears, false, 0.0, 0.2, 0.15);
            cmds.push(EngineCmd::Play(thud));
        }
        let flooded_wav = render_engine_with(&cmds, 0.9);
        let lo = (synth::play::SR * 0.45) as usize * 2;
        let hi = (synth::play::SR * 0.85) as usize * 2;
        let base_tail = band_rms_mono(&baseline_wav[lo..hi], Some(30.0), Some(180.0));
        let flood_tail = band_rms_mono(&flooded_wav[lo..hi], Some(30.0), Some(180.0));
        assert!(
            base_tail > 0.01 && flood_tail >= base_tail * 0.95,
            "blast roar sub-bass tail must never be stolen by quiet shrapnel flood (flood={flood_tail:.4}, base={base_tail:.4})"
        );
    }

    #[test]
    fn large_wall_breach_outranks_tiny_slivers_in_break_selection() {
        let content = gunfight_sim::content::Content::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/data"),
        )
        .expect("load content");
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let mat = content.materials.id("brick").expect("brick");
        // Five tiny 1-2 voxel slivers appear BEFORE two major wall/glass breaches in world.events.
        let events = vec![
            Event::Broke { at: Vec3::new(2.0, 0.0, 1.0), material: mat, voxels: 1, impulse: Vec3::ZERO },
            Event::Broke { at: Vec3::new(2.2, 0.0, 1.0), material: mat, voxels: 2, impulse: Vec3::ZERO },
            Event::Broke { at: Vec3::new(2.4, 0.0, 1.0), material: mat, voxels: 1, impulse: Vec3::ZERO },
            Event::Broke { at: Vec3::new(2.6, 0.0, 1.0), material: mat, voxels: 2, impulse: Vec3::ZERO },
            Event::Broke { at: Vec3::new(3.0, 0.5, 1.2), material: mat, voxels: 95, impulse: Vec3::ZERO },
            Event::Broke { at: Vec3::new(4.0, -0.5, 1.4), material: mat, voxels: 180, impulse: Vec3::ZERO },
            Event::Broke { at: Vec3::new(2.8, 0.0, 1.0), material: mat, voxels: 28, impulse: Vec3::ZERO },
        ];
        let picked = selected_break_indices(&events, ears);
        assert!(picked.contains(&Some(4)), "95-voxel brick breach must be selected: {picked:?}");
        assert!(picked.contains(&Some(5)), "180-voxel window blowout must be selected: {picked:?}");
        assert!(picked.contains(&Some(6)), "28-voxel third breach must outrank 1-2 voxel slivers: {picked:?}");
    }

    #[test]
    fn manual_action_ejects_casing_on_bolt_cycle_not_shot() {
        let content = std::sync::Arc::new(
            gunfight_sim::content::Content::load(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/data"),
            )
            .expect("load content"),
        );
        let mut world = gunfight_sim::map::world(content.clone(), 3, Some("office")).expect("world");
        let player = world.player.expect("player");
        let at = world.people.get(player).expect("person").at;
        let pump_def = content
            .items()
            .find(|(_, d)| {
                d.weapon()
                    .is_some_and(|w| w.action.by_hand() && w.class == gunfight_sim::content::items::GunClass::Shotgun)
            })
            .map(|(id, _)| id)
            .expect("pump shotgun def");
        for (_, item) in world.items.iter_mut() {
            if item.place == gunfight_sim::items::Place::Hands(player) {
                item.place = gunfight_sim::items::Place::Ground(at);
            }
        }
        let pump = world.items.insert(gunfight_sim::items::Item::new(
            pump_def,
            gunfight_sim::items::Place::Hands(player),
        ));

        let sound = Sound::silent();
        world.events.clear();
        world.events.push(Event::Shot {
            by: player,
            gun: pump,
            at,
            toward: Vec3::X,
        });
        sound.hear(&world);
        assert!(
            sound.casings.borrow().is_empty(),
            "pump shotgun shot must NOT drop a spent hull before the pump is cycled"
        );

        world.events.clear();
        world.events.push(Event::Handled {
            by: player,
            at,
            what: gunfight_sim::event::Handling::Bolt,
        });
        sound.hear(&world);
        let casings = sound.casings.borrow();
        assert_eq!(
            casings.len(),
            1,
            "cycling pump shotgun action (Handling::Bolt) must queue the spent shotgun hull floor-clink"
        );
        assert!(casings[0].2, "queued casing for pump shotgun must be flagged as shotgun hull");
    }

    #[test]
    fn person_hit_clip_separates_flesh_plate_and_soft_vest_for_all_combatants() {
        let content = std::sync::Arc::new(
            gunfight_sim::content::Content::load(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/data"),
            )
            .expect("load content"),
        );
        let bank = Bank::new(synth::play::SR);
        let flesh = content.people.flesh.as_str();
        assert_eq!(person_hit_clip(&bank, flesh, Some(flesh), false, false).0, bank.tick);
        assert_eq!(person_hit_clip(&bank, flesh, Some(flesh), false, true).0, bank.hurt);
        assert_eq!(person_hit_clip(&bank, flesh, Some("ceramic"), false, false).0, bank.armor_plate);
        assert_eq!(person_hit_clip(&bank, flesh, Some("armour steel"), true, false).0, bank.armor_plate);
        assert_eq!(person_hit_clip(&bank, flesh, Some("aramid"), false, false).0, bank.armor_vest);
    }

    #[test]
    fn a4_reduced_audio_suppresses_tinnitus_muffling_and_heartbeat_while_keeping_visual_cue() {
        let content = std::sync::Arc::new(
            gunfight_sim::content::Content::load(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/data"),
            )
            .expect("load content"),
        );
        let mut world = gunfight_sim::map::world(content.clone(), 11, Some("office")).expect("world");
        let player = world.player.expect("player");
        // Induce severe chest + blood-loss trauma so heartbeat/breath beds would normally engage.
        let p = world.people.get_mut(player).expect("player");
        p.health.injury.hit(gunfight_sim::body::Part::Torso, 42.0, true);
        p.health.injury.bleed(25.0);
        p.health.hp = 45.0;
        let ears = p.head();
        let gun = gunfight_sim::items::in_hands(&world.items, player).expect("held gun");

        let run_mode = |reduced: bool| -> (f32, f32, f32, f32, Vec<f32>) {
            let mut sound = Sound::silent();
            sound.reduced = reduced;
            let mut w = gunfight_sim::map::world(content.clone(), 11, Some("office")).expect("world");
            let pl = w.player.expect("player");
            {
                let p = w.people.get_mut(pl).expect("player");
                p.health.injury.hit(gunfight_sim::body::Part::Torso, 42.0, true);
                p.health.injury.bleed(25.0);
                p.health.hp = 45.0;
            }
            let g = gunfight_sim::items::in_hands(&w.items, pl).expect("held gun");
            let at = w.people.get(pl).expect("player").at;
            w.events.clear();
            // Three loud indoor rifle shots + close grenade blast to drive acute hearing shock.
            for _ in 0..3 {
                w.events.push(Event::Shot { by: pl, gun: g, at, toward: Vec3::X });
            }
            w.events.push(Event::FuelBlast { at: at + Vec3::X * 2.0, radius_m: 4.0 });
            sound.hear(&w);
            let loss_s = sound.hearing_loss_s();
            let ring_k = sound.knobs.ring.get();
            let strain_k = sound.knobs.strain.get();
            let breath_k = sound.knobs.breath.get();

            // Render PCM through AcousticEngine using the exact knobs produced by Sound::hear
            // plus a subsequent sharp dry click so we can measure both tinnitus bed and HF muffling.
            let bank = Arc::new(Bank::new(synth::play::SR));
            let (mut tx, rx) = RingBuffer::new(32);
            let knobs = AmbienceKnobs::new();
            knobs.ring.set(ring_k);
            knobs.strain.set(strain_k);
            knobs.breath.set(breath_k);
            let mut eng = AcousticEngine::new(synth::play::SR, Arc::clone(&bank), rx, knobs);
            let _ = tx.push(EngineCmd::Room(RoomState::default()));
            // First 0.35s: steady bed (tinnitus + heartbeat + breath); next 0.15s: bright metallic click.
            let mut buf = vec![0.0f32; (synth::play::SR * 0.50) as usize * 2];
            let split = (synth::play::SR * 0.35) as usize * 2;
            eng.add(&mut buf[..split]);
            let click = build_voice(bank.casing(gunfight_sim::hearing::StepSurface::Hard, false, 0), 1.0, ears + Vec3::X * 0.5, ears, false, 0.0, 0.0, 0.0);
            let _ = tx.push(EngineCmd::Play(click));
            eng.add(&mut buf[split..]);
            (loss_s, ring_k, strain_k, breath_k, buf)
        };
        let _ = (ears, gun);
        let (loss_norm, ring_norm, strain_norm, breath_norm, wav_norm) = run_mode(false);
        let (loss_red, ring_red, strain_red, breath_red, wav_red) = run_mode(true);
        assert!(loss_norm > 1.0 && (loss_norm - loss_red).abs() < 0.01,
            "A4: visual hearing_loss_s must remain active in reduced audio (norm={loss_norm:.2}, red={loss_red:.2})");
        assert!(ring_norm > 0.25 && strain_norm > 0.4 && breath_norm > 0.4,
            "A4: normal mode must drive ring/strain/breath knobs ({ring_norm:.2}, {strain_norm:.2}, {breath_norm:.2})");
        assert_eq!((ring_red, strain_red, breath_red), (0.0, 0.0, 0.0),
            "A4: reduced mode must silence tinnitus, heartbeat and gasping knobs");
        let split = (synth::play::SR * 0.35) as usize * 2;
        let bed_norm = band_rms_mono(&wav_norm[..split], Some(20.0), Some(12000.0));
        let bed_red = band_rms_mono(&wav_red[..split], Some(20.0), Some(12000.0));
        assert!(bed_norm > 0.005 && bed_red < bed_norm * 0.05,
            "A4: reduced PCM bed must be silent vs normal tinnitus/heartbeat bed (norm={bed_norm:.5}, red={bed_red:.5})");
        let hf_norm = band_rms_mono(&wav_norm[split..], Some(2500.0), Some(12000.0));
        let hf_red = band_rms_mono(&wav_red[split..], Some(2500.0), Some(12000.0));
        assert!(hf_red > hf_norm * 1.15,
            "A4: reduced mode must avoid muffling HF detail on subsequent sounds (red={hf_red:.5}, norm={hf_norm:.5})");
        assert!(wav_norm.iter().chain(&wav_red).all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn a5_footstep_surfaces_and_crawl_produce_distinct_audible_pcm_signatures() {
        use gunfight_sim::hearing::StepSurface;
        let bank = Bank::new(synth::play::SR);
        let ears = Vec3::new(0.0, 0.0, 1.6);
        let render_clip = |clip: ClipId, gain: f32| -> (f32, f32, f32) {
            let spec = build_voice(clip, gain, ears + Vec3::X * 0.6, ears, false, 0.0, 0.0, 0.0);
            let wav = render_engine_with(&[EngineCmd::Room(RoomState::default()), EngineCmd::Play(spec)], 0.25);
            assert!(wav.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            let total = band_rms_mono(&wav, Some(20.0), Some(14000.0));
            let lo = band_rms_mono(&wav, Some(40.0), Some(450.0));
            let hi = band_rms_mono(&wav, Some(2000.0), Some(12000.0));
            (total, lo / total.max(1e-6), hi / total.max(1e-6))
        };
        let (hard_rms, _hard_lo, hard_hi) = render_clip(bank.footstep(StepSurface::Hard, 0), 0.35);
        let (wood_rms, wood_lo, wood_hi) = render_clip(bank.footstep(StepSurface::Wood, 0), 0.35);
        let (soft_rms, _soft_lo, soft_hi) = render_clip(bank.footstep(StepSurface::Soft, 0), 0.35);
        let (gravel_rms, _gravel_lo, gravel_hi) = render_clip(bank.footstep(StepSurface::Gravel, 0), 0.35);
        let (glass_rms, _glass_lo, glass_hi) = render_clip(bank.footstep(StepSurface::Glass, 0), 0.35);
        let (metal_rms, _metal_lo, metal_hi) = render_clip(bank.footstep(StepSurface::Metal, 0), 0.35);
        let (snow_rms, _snow_lo, _snow_hi) = render_clip(bank.footstep(StepSurface::Snow, 0), 0.35);
        let (drag_rms, _drag_lo, _drag_hi) = render_clip(bank.drag, 0.24);
        for (name, rms) in [
            ("hard", hard_rms), ("wood", wood_rms), ("soft", soft_rms), ("gravel", gravel_rms),
            ("glass", glass_rms), ("metal", metal_rms), ("snow", snow_rms), ("drag", drag_rms),
        ] {
            assert!(rms > 1e-4, "A5: {name} footstep must produce audible non-silent PCM (rms={rms:.6})");
        }
        assert!(glass_hi > soft_hi * 1.4 && gravel_hi > soft_hi * 1.2,
            "A5: broken glass ({glass_hi:.3}) and rubble/gravel ({gravel_hi:.3}) must carry sharper HF crunch than soft ({soft_hi:.3})");
        assert!(metal_hi > wood_hi,
            "A5: metal ({metal_hi:.3}) must ring brighter than wood ({wood_hi:.3})");
        assert!(wood_lo > 0.15 && (wood_hi - hard_hi).abs() + (gravel_hi - hard_hi).abs() > 0.05,
            "A5: floor surfaces must separate cleanly in spectral balance (wood_lo={wood_lo:.3}, wood_hi={wood_hi:.3}, hard_hi={hard_hi:.3}, gravel_hi={gravel_hi:.3})");
    }
}
