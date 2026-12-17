//! Hearing, one rule for every pair of ears (`senses.ron`): a sound's
//! level at 1 m (a shot's report from what its propellant gave the air, a
//! strike from what the round handed over, a footfall from how fast the
//! foot came down) falls 6 dB a doubling of distance, loses what the air
//! takes along the way and what the matter crossed takes by the mass law,
//! and is heard where it is still over the day's own noise. The hearing
//! stage hands what each bot hears to its mind; the sound crate may ask
//! the same of the player's ears.

use glam::{Vec2, Vec3};
use rayon::prelude::*;
use serde::Deserialize;
use voxphys::Owner;

use crate::{
    event::{CalloutKind, Event},
    ids::PersonId,
    world::World,
};

fn default_callout_db() -> f32 {
    88.0
}

#[derive(Debug, Clone, Deserialize)]
pub struct HearingMeasures {
    /// A walking footfall's level at 1 m (dB), at the walking speed (m/s).
    pub footfall_walk_db: f32,
    pub walk_mps: f32,
    /// 1 kJ released into the air at a point as a level at 1 m (dB): 10 dB
    /// more for each tenfold.
    pub report_db_kj: f32,
    /// What the air takes along the way (dB/m).
    pub absorption_db_m: f32,
    /// The frequency the mass law is read at (Hz).
    pub mass_law_hz: f32,
    /// The day's own noise (dB).
    pub noise_db: f32,
    /// A shouted vocal callout's level at 1 m (dB).
    #[serde(default = "default_callout_db")]
    pub callout_db: f32,
}

impl HearingMeasures {
    /// A footfall's level at 1 m at `speed` (m/s).
    pub fn footfall_db(&self, speed: f32) -> f32 {
        self.footfall_walk_db + 20.0 * (speed.max(0.05) / self.walk_mps).log10()
    }

    /// The level at 1 m (dB) of `j` J released into the air at a point.
    pub fn released_db(&self, j: f32) -> f32 {
        self.report_db_kj + 10.0 * (j.max(1e-3) / 1000.0).log10()
    }
}

/// A sound: where, how loud at 1 m (dB), who made it (none for impacts),
/// and optional vocal callout payload (kind and rough facing direction).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sound {
    pub at: Vec3,
    pub db: f32,
    pub maker: Option<PersonId>,
    pub callout: Option<(CalloutKind, Vec2)>,
}

/// The sound an event makes, if it makes one.
pub fn sound(world: &World, event: &Event) -> Option<Sound> {
    let hearing = &world.content.senses.hearing;
    let (db, maker, callout) = match *event {
        Event::Shot { by, gun, .. } => (hearing.released_db(report_j(world, gun)?), Some(by), None),
        Event::Struck { energy_j, .. } => (hearing.released_db(energy_j), None, None),
        Event::Footstep { by, .. } => {
            let speed = world.people.get(by).map_or(0.0, |p| p.velocity.length());
            (hearing.footfall_db(speed), Some(by), None)
        }
        Event::Blast { by, item, .. } => {
            (hearing.released_db(blast_j(world, item)?), Some(by), None)
        }
        Event::Kicked { by, on, .. } => {
            let k = &world.content.people.kick;
            (
                if on.is_some() { k.thud_db } else { k.bang_db },
                Some(by),
                None,
            )
        }
        Event::Callout {
            by, kind, toward, ..
        } => (hearing.callout_db, Some(by), Some((kind, toward))),
        Event::Broke { .. }
        | Event::Wounded { .. }
        | Event::Died { .. }
        | Event::Handled { .. } => return None,
    };
    let at = event.at();
    Some(Sound {
        at,
        db,
        maker,
        callout,
    })
}

/// What a shot of `gun` gives the air (J): its round's propellant less
/// what the projectile takes away. The round is its cartridge's first in
/// the data (the one fired has left the gun).
fn report_j(world: &World, gun: crate::ids::ItemId) -> Option<f32> {
    let content = &world.content;
    let def = content.item(world.items.get(gun)?.def)?.weapon()?;
    let ammo = content
        .items()
        .filter_map(|(_, d)| d.ammo())
        .find(|a| a.cartridge == def.cartridge)?;
    let barrel = crate::weapon::assembly(world, gun)?.barrel_length_m;
    let speed = crate::weapon::muzzle_velocity(content, ammo, barrel);
    let pellets = ammo.pellets.max(1) as f32;
    Some((ammo.propellant_j - 0.5 * ammo.mass_kg * pellets * speed * speed).max(0.0))
}

/// The level (dB) `sound` reaches the ears at `ear` with: 6 dB less a
/// doubling of distance past 1 m, the air's toll, and the mass law's for
/// the still matter crossed (its mass per area, as one wall).
pub fn level(world: &World, sound: &Sound, ear: Vec3) -> f32 {
    level_over(world, sound, ear, f32::NEG_INFINITY)
}

/// `level`, its walk through the still matter given up once what it has
/// crossed takes the sound to `floor` or under (a wall's toll only grows
/// with what is crossed): `floor` or less, then.
pub(crate) fn level_over(world: &World, sound: &Sound, ear: Vec3, floor: f32) -> f32 {
    let hearing = &world.content.senses.hearing;
    let d = ear - sound.at;
    let distance = d.length();
    let spread = 20.0 * distance.max(1.0).log10();
    let air = hearing.absorption_db_m * distance;
    // The mass law: 20 log10(m f) - 47 dB, nothing below 0.
    let wall = |kg_m2: f32| {
        if kg_m2 > 0.0 {
            (20.0 * (kg_m2 * hearing.mass_law_hz).log10() - 47.0).max(0.0)
        } else {
            0.0
        }
    };
    let open = sound.db - spread - air;
    let mut kg_m2 = 0.0;
    if distance > 1e-3
        && open > floor
        && let Some(still) = world.physics.object(Owner::Still)
    {
        let materials = world.physics.materials();
        still.walk_with(sound.at, d / distance, distance, |c| {
            let density = materials
                .get(c.matter.material)
                .map_or(0.0, |m| m.density_kg_m3);
            kg_m2 += density * c.length();
            open - wall(kg_m2) > floor
        });
    }
    open - wall(kg_m2)
}

/// Whether `sound` is heard at `ear`: over the day's noise. (A frag
/// grenade's 400 fragments each strike the ground with a sound: walked
/// whole through the ground to every ear, 18 ms.)
pub fn hears(world: &World, sound: &Sound, ear: Vec3) -> bool {
    let noise = world.content.senses.hearing.noise_db;
    level_over(world, sound, ear, noise) > noise
}

/// The hearing stage: each bot's ears take this step's sounds (but its
/// own), and its mind has news of each it hears.
pub fn hearing(world: &mut World) {
    let sounds: Vec<Sound> = world
        .events
        .iter()
        .filter_map(|e| sound(world, e))
        .collect();
    if sounds.is_empty() {
        return;
    }
    // Residents have their own controllers, not entries in bots.minds.
    // Let them hear this tick before its events are cleared.
    crate::residents::hear(world, &sounds);
    let mut ears = Vec::new();
    for (person, _) in &world.bots.minds {
        let alive = world
            .people
            .get(*person)
            .is_some_and(|p| p.condition() != crate::body::Condition::Dead);
        if !alive {
            continue;
        }
        let Some(ear) = crate::sight::looker(world, *person).map(|l| l.eye) else {
            continue;
        };
        ears.extend(
            sounds
                .iter()
                .filter(|s| s.maker != Some(*person))
                .map(|s| (*person, ear, *s)),
        );
    }
    // Each walked to each ear at once, kept in their order (a frag
    // grenade's 400 fragments each strike with a sound: one by one, 18 ms).
    let world_ref = &*world;
    let heard: Vec<(PersonId, Vec3, Sound)> = ears
        .into_par_iter()
        .filter(|(_, ear, s)| hears(world_ref, s, *ear))
        .collect();
    for (person, ear, s) in heard {
        crate::bots::heard(world, person, ear, &s);
    }
}

/// What a grenade going off gives the air (J): its charge's, as TNT's.
fn blast_j(world: &World, item: crate::ids::ItemId) -> Option<f32> {
    let def = world.def(item)?.grenade()?;
    Some(def.blast.charge_kg * TNT_J_KG)
}

/// TNT's energy (J/kg), the measure blasts are given in.
const TNT_J_KG: f32 = 4.184e6;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{content::Content, event::CalloutKind};

    #[test]
    fn callout_sound_attenuates_through_wall() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let concrete = content.materials.id("concrete").unwrap();
        // Build a concrete partition wall at x = 0 between caller (-3, 0) and listener (+3, 0).
        let mut still = voxphys_matter::Object::new(crate::map::VOXEL_M);
        for y in -40..=40 {
            for z in 0..50 {
                for x in -2..=2 {
                    still.set(
                        glam::IVec3::new(x, y, z),
                        Some(voxphys_matter::Voxel::new(concrete, 0)),
                    );
                }
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let p = crate::body::spawn(&mut world, Vec3::new(-3.0, 0.0, 0.0), 0.0);
        let ev = Event::Callout {
            by: p,
            at: Vec3::new(-3.0, 0.0, 1.4),
            kind: CalloutKind::Spotted,
            toward: Vec2::X,
        };
        let snd = sound(&world, &ev).expect("callout maps to sound");
        assert_eq!(snd.callout, Some((CalloutKind::Spotted, Vec2::X)));
        let open_db = level(&world, &snd, Vec3::new(-3.0, 6.0, 1.4));
        let walled_db = level(&world, &snd, Vec3::new(3.0, 0.0, 1.4));
        assert!(
            walled_db + 10.0 < open_db,
            "concrete wall must strongly attenuate callout ({walled_db:.1} dB vs open {open_db:.1} dB)"
        );
    }
}
