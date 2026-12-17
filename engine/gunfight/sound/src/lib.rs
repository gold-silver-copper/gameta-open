//! Sound (`docs/rewrite-contract.md`): each step's `gunfight_sim::Event`s
//! become effect voices on gameta's one sound output (`play::Out`), heard
//! at the player's ears: quieter by 6 dB a doubling of the distance,
//! panned by where the sound is, and late by the time sound takes to get
//! there; the player's own shot, and its hit, at once and centred. Every
//! sound is synthesised once, at play's rate, as the game starts (`bank`).
//! play keeps the device: no device means silence, not a stop; one the
//! sound server suspends or resets is opened again; while it isn't playing
//! a sound is dropped, not kept to burst out later; past `play::VOICES` at
//! once, the new sound is dropped.

// One lint beyond the workspace's table, as this crate has always had: no
// call is made for a default that may not be needed.
#![deny(clippy::or_fun_call)]

mod bank;

use std::f32::consts::SQRT_2;

use glam::Vec3;
use gunfight_sim::{Event, World};
use play::{Hear, Out};

use crate::bank::Bank;

/// The distance a sound is heard at its full loudness (m); past it, half as
/// loud each doubling (6 dB).
const NEAR_M: f32 = 2.0;
/// The speed of sound in air (m/s).
const SOUND_M_S: f32 = 343.0;
/// How high the ears are over the feet (m).
const EARS_M: f32 = 1.6;
/// The whole mix's loudness: each ear's at the middle (play pans by equal
/// power, a centred sound at 1/sqrt 2 an ear).
const VOLUME: f32 = 0.8 * SQRT_2;
/// A material this stiff (Young's modulus, MPa) rings when struck: steel
/// and iron, not concrete, brick, wood or drywall.
const RINGS_MPA: f32 = 100_000.0;

/// The game's sounds and the output they go out through.
pub struct Sound {
    out: Out,
    bank: Bank,
}

impl Sound {
    /// No output: a scripted run's (the sounds are played to no device).
    pub fn silent() -> Self {
        Self {
            out: Out::silent(),
            bank: Bank::new(play::SR),
        }
    }

    /// The system's output (silent with `GAMETA_MUTE` set or no device, a
    /// line saying so).
    pub fn start() -> Self {
        Self::with_output(Out::start())
    }

    /// Share the host game’s output with its score.
    pub fn with_output(out: Out) -> Self {
        if out.state().is_none() {
            eprintln!("sound: silent (GAMETA_MUTE, or no output device)");
        }
        Self {
            out,
            bank: Bank::new(play::SR),
        }
    }

    /// The whole output's loudness, 1 as rendered (`Out::volume`): a
    /// number the audio callback reads, nothing queued or allocated.
    pub fn volume(&self, volume: f32) {
        self.out.volume(volume);
    }

    /// The step's events, as the player's ears hear them.
    pub fn hear(&self, world: &World) {
        let bank = &self.bank;
        let player = world.player;
        let Some(ears) = player
            .and_then(|p| world.people.get(p))
            .map(|p| p.at + Vec3::Z * EARS_M)
        else {
            return;
        };
        // The player's round on someone this step, heard once however many
        // of his layers it crossed.
        let materials = world.physics.materials();
        // Whether a material rings when struck: steel or as stiff.
        let rings = |m| materials.get(m).is_some_and(|m| m.modulus_mpa >= RINGS_MPA);
        let mut thudded = false;
        for event in &world.events {
            let own_hit = matches!(*event, Event::Struck { by, on: Some(on), .. }
                if Some(by) == player && Some(on) != player);
            if own_hit && std::mem::replace(&mut thudded, true) {
                continue;
            }
            let (samples, share) = match *event {
                Event::Shot { gun, .. } => {
                    let class = world
                        .def(gun)
                        .and_then(|d| d.weapon())
                        .map_or(gunfight_sim::content::items::GunClass::Rifle, |w| w.class);
                    (bank.report(class), 1.0)
                }
                Event::Blast { .. } => (&bank.roar, 2.0),
                // The player's round on someone (his plate or him): a
                // tick the player hears at once, so a stopped round is
                // not taken for a miss.
                Event::Struck { .. } if own_hit => (&bank.tick, 0.6),
                // A round on the player: a low blow.
                Event::Struck { on: Some(on), .. } if Some(on) == player => (&bank.hurt, 0.9),
                Event::Struck { material, .. } if rings(material) => (&bank.ping, 0.4),
                Event::Struck { .. } => (&bank.thud, 0.4),
                // A kick: the player kicked, a low blow; on a body, a thud; on
                // matter, a bang as loud as it rings.
                Event::Kicked { on: Some(on), .. } if Some(on) == player => (&bank.hurt, 0.7),
                Event::Kicked { on: Some(_), .. } => (&bank.thud, 0.5),
                Event::Kicked { material, .. } if material.is_some_and(rings) => (&bank.ping, 0.8),
                Event::Kicked { .. } => (&bank.thud, 0.9),
                Event::Footstep { .. } => (&bank.footfall, 0.25),
                Event::Handled { what, .. } => (bank.handled(what), 0.5),
                Event::Callout { kind, .. } => (bank.callout(kind), 0.45),
                Event::Broke { .. } | Event::Wounded { .. } | Event::Died { .. } => continue,
            };
            let hit_me = matches!(*event, Event::Struck { on: Some(on), .. } if Some(on) == player);
            let own = own_hit
                || hit_me
                || matches!(*event, Event::Shot { by, .. } | Event::Handled { by, .. } | Event::Kicked { by, .. } if Some(by) == player);
            // A sound that won't be heard (no device playing, a full
            // queue) is dropped.
            self.out.play(samples, heard(share, event.at(), ears, own));
        }
    }
}

/// A sound from `at`, heard at `ears`: its loudness by the distance, its
/// pan by how far east or west of the ears it is, its wait the time sound
/// takes to get there. The player's own shot, and its hit, at full,
/// centred, at once.
fn heard(share: f32, at: Vec3, ears: Vec3, own: bool) -> Hear {
    if own {
        return Hear {
            gain: share * VOLUME,
            ..Hear::default()
        };
    }
    let far = at.distance(ears);
    Hear {
        gain: share * VOLUME * (NEAR_M / far.max(NEAR_M)),
        // -1 all west, 1 all east.
        pan: ((at.x - ears.x) / far.max(NEAR_M)).clamp(-1.0, 1.0),
        delay: far / SOUND_M_S,
        ..Hear::default()
    }
}
