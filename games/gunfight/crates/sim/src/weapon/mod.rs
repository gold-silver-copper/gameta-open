//! Guns: a gun's stats derived from its parts (`Assembly`), and the
//! weapons stage: a gun in the hands fires when its trigger is pulled, its
//! sear reset and its action cycled, a round chambered; the round leaves
//! its muzzle within its precision circle at the speed its cartridge and
//! barrel give, and the next is fed from its magazine. Held, a gun is posed
//! in the hands (`hold`), and a shot kicks the aim's spring.

pub mod hold;
pub mod throw;

use glam::{Quat, Vec3};

use crate::{
    content::{
        Content,
        ballistics::precision_deviation,
        items::{FireMode, PartKind, ProfilePart},
    },
    event::Event,
    ids::{ItemId, PersonId},
    items::{self, Item},
    map::dice::Rng,
    rounds::Round,
    world::{STEP_S, World},
};

/// A gun's stats, from it and its parts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assembly {
    /// The barrel's length (m): what the round is driven along.
    pub barrel_length_m: f32,
    /// The share of its gas's momentum that recoils (a muzzle device
    /// turns some of it aside).
    pub gas_recoil: f32,
    /// Its mass and its parts' (kg).
    pub mass_kg: f32,
    pub hold: Hold,
    /// Every socket it must have filled is (a gun with no barrel or bolt
    /// does not fire).
    pub complete: bool,
    /// True if integrally suppressed or fitted with a mounted suppressor.
    pub suppressed: bool,
    /// Aim sway multiplier from mounted optics, foregrips, and lasers (<= 1.0).
    pub sway_factor: f32,
    /// Recoil climb multiplier from mounted foregrips (<= 1.0).
    pub grip_recoil: f32,
    /// True if a bipod is mounted (stabilizes crouched stationary fire).
    pub has_bipod: bool,
    /// True if a visible laser sight is mounted.
    pub has_laser: bool,
    /// Additive gunshot report change in dB from muzzle devices (e.g. +3 compensator, -20 suppressor).
    pub report_db: f32,
    /// Muzzle flash visual intensity multiplier (flash hiders dampen, compensators flare).
    pub flash_factor: f32,
}

/// Gun `gun`'s assembly: kept since its parts last changed, or worked out
/// afresh.
pub fn assembly(world: &World, gun: ItemId) -> Option<Assembly> {
    world
        .items
        .get(gun)?
        .assembly
        .or_else(|| assemble(world, gun))
}

/// Gun `gun`'s assembly kept again from its parts as they are now (after
/// any of them moved).
pub fn reassemble(world: &mut World, gun: ItemId) {
    let a = assemble(world, gun);
    let parked = world.items.get_mut(gun).and_then(|item| {
        item.assembly = a;
        item.parked.take()
    });
    // Its parked body is of the parts it had.
    if let Some(body) = parked {
        world.physics.remove(body);
    }
}

/// A gun shorter than this (m) with no stock is a handgun, held out in the
/// hands.
const HANDGUN_M: f32 = 0.45;

/// A gun as the hands hold it: its whole length (m, butt to muzzle), how
/// far past its muzzle its tip reaches, and its places in its own frame
/// (m: about its middle, the bore along x, up z): where the trigger hand
/// grips, where the support hand holds, its magazine's well, its handle
/// (or slide, or pump) and how far that racks back, how high its sights
/// stand over its bore, and where its stock bears on the shoulder (none:
/// a handgun).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub length_m: f32,
    pub tip_m: f32,
    pub grip: Vec3,
    pub support: Vec3,
    pub well: Vec3,
    pub handle: Vec3,
    pub stroke_m: f32,
    pub sight_m: f32,
    pub stock: Option<Vec3>,
}

/// The first rectangle of `kind` among `parts`.
fn part(parts: &[ProfilePart], kind: PartKind) -> Option<&ProfilePart> {
    parts.iter().find(|p| p.part == kind)
}

/// Gun `gun`'s assembly from its definition and every part mounted on it,
/// however deep; none for a gun with no grip to hold it by.
fn assemble(world: &World, gun: ItemId) -> Option<Assembly> {
    let content = &world.content;
    let item = world.items.get(gun)?;
    let item_def = content.item(item.def)?;
    let def = item_def.weapon()?;
    let mut a = Assembly {
        barrel_length_m: def.barrel_length_m,
        gas_recoil: 1.0,
        mass_kg: item_def.mass_kg,
        hold: Hold {
            length_m: def.length_m,
            tip_m: def.tip_length_m,
            grip: Vec3::ZERO,
            support: Vec3::ZERO,
            well: Vec3::ZERO,
            handle: Vec3::ZERO,
            stroke_m: def.stroke_m,
            sight_m: 0.0,
            stock: None,
        },
        complete: true,
        suppressed: def.suppressed,
        sway_factor: 1.0,
        grip_recoil: 1.0,
        has_bipod: false,
        has_laser: false,
        report_db: 0.0,
        flash_factor: 1.0,
    };
    let filled =
        |parent: ItemId, slot: u16| items::mounted(&world.items, parent).any(|(s, ..)| s == slot);
    a.complete = (0u16..)
        .zip(&def.sockets)
        .all(|(slot, s)| !s.required || filled(gun, slot));
    // The stock the shoulder bears on: the gun's own, or a part's (its
    // height off the bore).
    let mut stock = part(&def.profile, PartKind::Stock).map(|p| p.at_m.1);
    for (id, mounted) in world.items.iter() {
        if !matches!(mounted.place, items::Place::Mounted { .. })
            || !items::holds(&world.items, gun, id)
        {
            continue;
        }
        let Some(part_def) = content.item(mounted.def) else {
            continue;
        };
        let Some(att) = part_def.attachment() else {
            continue;
        };
        let e = &att.effects;
        a.barrel_length_m += e.barrel_length_m;
        a.gas_recoil *= e.recoil_factor;
        a.mass_kg += part_def.mass_kg;
        // A stock reaches back past the gun's rear by its length, a
        // barrel out past its front (`items::model`).
        a.hold.length_m += e.length_m;
        a.hold.tip_m += e.tip_length_m;
        a.suppressed |= e.suppressed;
        a.report_db += e.report_db;
        if part_def.id.contains("compensator") {
            if e.report_db == 0.0 {
                a.report_db += 3.0;
            }
            a.flash_factor *= 1.25;
        }
        if part_def.id.contains("flash_hider") {
            a.flash_factor *= 0.45;
        }
        if let Some(sight) = att.sight {
            a.sway_factor *= if sight.magnification > 1.5 { 0.74 } else { 0.86 };
        }
        let is_bipod = part_def.id.contains("bipod");
        if att.category == crate::content::items::AttachmentCategory::Grip && !is_bipod {
            a.sway_factor *= 0.90;
            a.grip_recoil *= 0.86;
        }
        if part_def.id.contains("laser") {
            a.sway_factor *= 0.88;
            a.has_laser = true;
        }
        if is_bipod {
            a.has_bipod = true;
        }
        a.complete &= (0u16..)
            .zip(&att.provides)
            .all(|(slot, s)| !s.required || filled(id, slot));
        stock = stock.or_else(|| part(part_def.profile(), PartKind::Stock).map(|p| p.at_m.1));
    }
    // Its places, from its own middle to the middle of the whole (its
    // stocks reaching back, its barrels out ahead).
    let (stocks, barrels) = items::model::reach(content, &world.items, gun);
    let shift = (stocks - barrels) * 0.5;
    let at = |(x, up): (f32, f32)| Vec3::new(x + shift, 0.0, up);
    let grip = at(part(&def.profile, PartKind::Grip)?.at_m);
    let h = &mut a.hold;
    h.grip = grip;
    h.support = at((def.support_x_m, -def.support_below_m));
    // The well's mouth: the magazine's top; loaded by hand, at the grip.
    h.well = part(&def.profile, PartKind::Magazine)
        .map_or(grip, |m| at((m.at_m.0, m.at_m.1 + m.size_m.1 * 0.5)));
    h.handle = [PartKind::Handle, PartKind::Slide, PartKind::Pump]
        .into_iter()
        .find_map(|k| part(&def.profile, k))
        .map_or(grip, |p| at(p.at_m));
    // A long gun with no stock is set in the shoulder by its receiver's
    // rear, on the bore's line; a handgun is held out in the hands.
    let long = h.length_m >= HANDGUN_M;
    let stock = stock.or_else(|| long.then_some(0.0));
    h.stock = stock.map(|up| Vec3::new(-h.length_m * 0.5, 0.0, up));
    // The eye over its highest sight (none: along the bore).
    a.sway_factor = a.sway_factor.clamp(0.55, 1.0);
    a.grip_recoil = a.grip_recoil.clamp(0.65, 1.0);
    a.flash_factor = a.flash_factor.clamp(0.25, 1.5);
    h.sight_m = def
        .profile
        .iter()
        .filter(|p| p.part == PartKind::Sight)
        .map(|p| p.at_m.1)
        .fold(0.0, f32::max);
    Some(a)
}

/// The gun in `person`'s hands and how it is held, with its mass (kg).
pub fn held(world: &World, person: PersonId) -> Option<(ItemId, Hold, f32)> {
    let gun = items::in_hands(&world.items, person)?;
    let a = assembly(world, gun)?;
    Some((gun, a.hold, a.mass_kg))
}

/// Whether `person` holds a handgun.
pub fn held_handgun(world: &World, person: PersonId) -> bool {
    held(world, person).is_some_and(|(_, hold, _)| hold.stock.is_none())
}

/// The weapons stage: every gun in a person's hands, its hands free of a
/// task, fires as its trigger and its selector say: semi once a pull for
/// bots (or continuously at max cycle rate while held by the player), a
/// burst its rounds a pull, automatic while the trigger is held, each no
/// sooner than its action cycles; a gun worked by hand only once worked.
pub fn weapons(world: &mut World) {
    let ids: Vec<PersonId> = world.people.iter().map(|(id, _)| id).collect();
    for person in ids {
        let Some(gun) = items::in_hands(&world.items, person) else {
            continue;
        };
        let busy = crate::tasks::busy(world, person);
        let pulled = world.people.get(person).is_some_and(|p| p.intent.trigger);
        let trigger = world.up(person) && !busy && pulled;
        // A grenade is thrown by the hands' task its trigger begins (`tasks`).
        if throw::is_grenade(world, gun) {
            continue;
        }
        let mode = mode(world, gun);
        let player = world.player == Some(person);
        let complete = assembly(world, gun).is_some_and(|a| a.complete);
        let Some(item) = world.items.get_mut(gun) else {
            continue;
        };
        if !trigger {
            item.reset = true;
            item.burst = 0;
            continue;
        }
        let pull = item.reset;
        let goes = match mode {
            Some(FireMode::Semi) => pull || player,
            Some(FireMode::Burst) => pull || item.burst > 0,
            Some(FireMode::Auto) => true,
            None => false,
        };
        if !goes || !complete || world.steps < item.ready_step {
            continue;
        }
        if item.rounds.is_empty() || !item.cocked {
            if pull {
                item.reset = false;
                let at = world
                    .people
                    .get(person)
                    .map_or(Vec3::ZERO, |p| p.at + Vec3::Z * 1.3);
                world.events.push(Event::Handled {
                    by: person,
                    at,
                    what: crate::event::Handling::DryFire,
                });
            }
            continue;
        }
        if pull && mode == Some(FireMode::Burst) {
            item.burst = world
                .content
                .item(item.def)
                .and_then(|d| d.weapon())
                .map_or(1, |w| w.burst_count.max(1));
        }
        item.burst = item.burst.saturating_sub(1);
        fire(world, person, gun);
    }
    throw::fuses(world);
}

/// The mode `gun`'s selector is at.
fn mode(world: &World, gun: ItemId) -> Option<FireMode> {
    let item = world.items.get(gun)?;
    let w = world.content.item(item.def)?.weapon()?;
    w.fire_modes
        .get(usize::from(item.mode))
        .or_else(|| w.fire_modes.first())
        .copied()
}

/// Whether `item` is a gun.
pub fn is_gun(world: &World, item: ItemId) -> bool {
    weapon_def(world, item).is_some()
}

/// Whether `gun` is integrally suppressed or has a mounted suppressor.
pub fn is_suppressed(world: &World, gun: ItemId) -> bool {
    assembly(world, gun).is_some_and(|a| a.suppressed)
}

fn weapon_def(world: &World, gun: ItemId) -> Option<&crate::content::items::WeaponDef> {
    world.def(gun)?.weapon()
}

/// Whether `gun` takes a detachable magazine (else it is loaded by hand).
pub fn takes_magazine(world: &World, gun: ItemId) -> bool {
    weapon_def(world, gun).is_some_and(|w| w.magazine_family.is_some())
}

/// Whether a magazine of `def` fits `gun`: its family and cartridge.
pub fn fits_feed(world: &World, gun: ItemId, def: crate::ids::DefId) -> bool {
    let m = world.content.item(def).and_then(|d| d.magazine());
    weapon_def(world, gun).zip(m).is_some_and(|(w, m)| {
        w.magazine_family.as_deref() == Some(&m.family) && w.cartridge == m.cartridge
    })
}

/// Fouling builds with each discharge, not each pellet or trigger pull.
fn fouling(item: &Item) -> f32 {
    (item.wear as f32 / 60.0).min(1.0)
}

/// One when clean; zero means a sluggish action, not a disabled gun.
pub fn condition(world: &World, gun: ItemId) -> f32 {
    world.items.get(gun).map_or(0.0, |i| 1.0 - fouling(i))
}

/// Working an already cocked action also services it. Normal cycling of
/// a manually operated gun neither costs extra nor removes accumulated wear.
pub(crate) fn service_s(world: &World, gun: ItemId) -> f32 {
    world.items.get(gun).filter(|i| i.cocked).map_or(0.0, |i| 2.0 * fouling(i))
}

/// `gun`'s action worked by hand: a live round in its chamber thrown out
/// of the port to the ground, the next fed and the action closed on it.
pub fn rack(world: &mut World, gun: ItemId) {
    let by_hand = !takes_magazine(world, gun);
    let at = items::ops::position(world, gun).unwrap_or(Vec3::ZERO);
    let Some(item) = world.items.get_mut(gun) else {
        return;
    };
    if item.cocked {
        item.wear = 0;
    }
    // Loaded by hand, the round on top is in the chamber once it is cocked.
    let thrown = if by_hand && !item.cocked {
        None
    } else {
        item.rounds.pop()
    };
    item.cocked = true;
    if let Some(round) = thrown {
        let mut loose = Item::new(round, items::Place::Ground(at.with_z(0.0)));
        loose.count = 1;
        world.items.insert(loose);
    }
    if !by_hand {
        feed(&mut world.items, gun);
    }
}

/// `gun`'s selector to its next mode.
pub fn next_mode(world: &mut World, gun: ItemId) {
    let modes = weapon_def(world, gun).map_or(1, |w| w.fire_modes.len().max(1));
    if let Some(item) = world.items.get_mut(gun) {
        item.mode = u8::try_from((usize::from(item.mode) + 1) % modes).unwrap_or(0);
    }
}

/// A magazine seated in `gun`: an empty chamber fed as its bolt goes home.
pub fn bolt_home(world: &mut World, gun: ItemId) {
    if world.items.get(gun).is_some_and(|i| i.rounds.is_empty()) {
        feed(&mut world.items, gun);
    }
    if let Some(item) = world.items.get_mut(gun) {
        item.cocked = true;
    }
}

/// How `gun` stands: ready to fire, the rounds in it (its chamber, or
/// its own magazine and chamber), and in its seated magazine.
pub fn state(world: &World, gun: ItemId) -> (bool, usize, usize) {
    let Some(item) = world.items.get(gun) else {
        return (false, 0, 0);
    };
    let magazine = items::fed(&world.items, gun)
        .and_then(|m| world.items.get(m))
        .map_or(0, |m| m.rounds.len());
    (
        item.cocked && !item.rounds.is_empty(),
        item.rounds.len(),
        magazine,
    )
}

/// Whether `gun` is low enough to change or top up when there is time: a
/// third of its magazine left, or half its own.
pub fn low(world: &World, gun: ItemId) -> bool {
    let (_, in_gun, magazine) = state(world, gun);
    if !takes_magazine(world, gun) {
        let capacity = weapon_def(world, gun).map_or(0, |w| w.internal_capacity);
        return (in_gun as u32) * 2 < capacity;
    }
    let seated = items::fed(&world.items, gun).and_then(|m| world.items.get(m));
    let capacity = seated
        .and_then(|m| world.content.item(m.def)?.magazine())
        .map(|m| m.capacity);
    capacity.is_none_or(|c| (magazine as u32) * 3 < c)
}

/// What a person's gun holds, as the screen draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loaded {
    /// The gun itself.
    pub gun: ItemId,
    /// A round in the chamber, the action closed on it.
    pub chambered: bool,
    /// The rounds in its magazine (seated, or its own), and how many it
    /// holds; none with no magazine seated.
    pub magazine: Option<(u32, u32)>,
    pub mode: Option<FireMode>,
    /// The magazines that fit it stowed, and their rounds; loose rounds of
    /// its cartridge stowed.
    pub spare_magazines: u32,
    pub spare_rounds: u32,
}

/// What `person`'s gun in hand holds.
pub fn loaded(world: &World, person: PersonId) -> Option<Loaded> {
    let gun = items::in_hands(&world.items, person).filter(|&g| is_gun(world, g))?;
    let w = weapon_def(world, gun)?;
    let item = world.items.get(gun)?;
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let chambered = item.cocked && !item.rounds.is_empty();
    let magazine = if takes_magazine(world, gun) {
        items::fed(&world.items, gun)
            .and_then(|m| world.items.get(m))
            .and_then(|m| {
                let capacity = world.content.item(m.def)?.magazine()?.capacity;
                Some((count(m.rounds.len()), capacity))
            })
    } else {
        let tube = count(item.rounds.len()).saturating_sub(u32::from(chambered));
        Some((tube, w.internal_capacity))
    };
    let mut spare_magazines = 0u32;
    let mut spare_rounds = 0u32;
    for (_, i) in items::stowed(&world.items, person) {
        let def = world.content.item(i.def);
        if fits_feed(world, gun, i.def) {
            spare_magazines = spare_magazines.saturating_add(1);
            spare_rounds = spare_rounds.saturating_add(count(i.rounds.len()));
        } else if def
            .and_then(|d| d.ammo())
            .is_some_and(|a| a.cartridge == w.cartridge)
        {
            spare_rounds = spare_rounds.saturating_add(i.count);
        }
    }
    Some(Loaded {
        gun,
        chambered,
        magazine,
        mode: mode(world, gun),
        spare_magazines,
        spare_rounds,
    })
}

/// `person` fires `gun`: the chambered round leaves its muzzle, the next
/// is fed, the action cycles, and the shot's momentum kicks the aim's
/// spring (the momentum that left the muzzle forward over the gun's mass).
fn fire(world: &mut World, person: PersonId, gun: ItemId) {
    let content = world.content.clone();
    let Some(a) = assembly(world, gun) else {
        return;
    };
    // The frame's pointer and click arrived together. The published hand
    // transform still describes the previous frame until the pose stage.
    let held = if world.player == Some(person) {
        crate::body::walk::sample(world, person).and_then(|pose| pose.held)
    } else {
        world.people.get(person).and_then(|p| p.held)
    };
    let Some(held) = held else { return };
    let way = held.at.matrix3 * glam::Vec3A::X;
    let way = Vec3::from(way).normalize_or(Vec3::X);
    let Some(item) = world.items.get_mut(gun) else {
        return;
    };
    let Some(round) = item.rounds.pop() else {
        return;
    };
    let item_def = item.def;
    let Some(def) = content.item(item_def).and_then(|d| d.weapon()) else {
        return;
    };
    item.reset = false;
    let grime = fouling(item);
    item.wear = item.wear.saturating_add(1);
    let cycle_s = def.fire_interval_s * (1.0 + 0.6 * grime * grime);
    item.ready_step = world.steps + (cycle_s / STEP_S).ceil() as u64;
    let more_rounds = !item.rounds.is_empty();
    let precision = def.precision_moa * (1.0 + 2.0 * grime * grime);
    // The chambered round's place in the magazine as it was loaded (the
    // first loaded, 1): fed from the top, over those still in it.
    let left = items::fed(&world.items, gun).and_then(|m| world.items.get(m));
    let nth = left.map_or(0, |m| m.rounds.len() as u32) + 1;
    if def.action.by_hand() {
        if let Some(item) = world.items.get_mut(gun) {
            item.cocked = false;
        }
        if def.action == crate::content::items::Action::PumpTube
            && more_rounds
            && world.player == Some(person)
        {
            crate::tasks::queue_rack(world, person);
        }
    } else {
        feed(&mut world.items, gun);
    }
    let Some(ammo) = content.item(round).and_then(|d| d.ammo()) else {
        return;
    };
    // The shot's own rolls: by the step and the shots before it in the step.
    let mut dice = Rng::new(seed::mix(world.steps, world.events.len() as u64));
    let speed = muzzle_velocity(&content, ammo, a.barrel_length_m);
    let pellets = ammo.pellets.max(1);
    let hurt = crate::rounds::Hurt::of(&content, ammo, speed);
    for _ in 0..pellets {
        let (side, up) = (
            precision_deviation(precision, dice.unit(), dice.unit()),
            precision_deviation(precision, dice.unit(), dice.unit()),
        );
        let turn = Quat::from_rotation_z(side)
            * Quat::from_axis_angle(way.cross(Vec3::Z).normalize_or_zero(), up);
        world.rounds.push(Round {
            at: held.muzzle,
            velocity: (turn * way).normalize_or(way) * speed,
            projectile: ammo.projectile(),
            by: person,
            age_s: 0.0,
            seed: dice.unit().to_bits(),
            tracer: ammo
                .tracer_every
                .is_some_and(|every| every > 0 && nth.is_multiple_of(every)),
            hurt,
            passed: Vec::new(),
            cracked: false,
        });
    }
    let momentum =
        (ammo.mass_kg * pellets as f32 + ammo.charge_kg * ammo.gas_share * a.gas_recoil) * speed;
    let recoil_mps = momentum / a.mass_kg.max(0.1);
    let handgun = a.hold.stock.is_none();
    hold::kick(world, person, recoil_mps, handgun, dice.unit() * 2.0 - 1.0);
    world.events.push(Event::Shot {
        by: person,
        gun,
        at: held.muzzle,
        toward: way,
    });
}

/// A gun's next round fed to its chamber from its magazine.
fn feed(items: &mut crate::ids::Arena<Item>, gun: ItemId) {
    let Some(mag) = items::fed(items, gun) else {
        return;
    };
    let Some(next) = items.get_mut(mag).and_then(|m| m.rounds.pop()) else {
        return;
    };
    if let Some(g) = items.get_mut(gun) {
        g.rounds.push(next);
    }
}

/// A round's muzzle velocity (m/s) from a barrel `barrel_m` long.
pub fn muzzle_velocity(
    content: &Content,
    ammo: &crate::content::items::AmmoDef,
    barrel_m: f32,
) -> f32 {
    let pellets = ammo.pellets.max(1) as f32;
    content
        .ballistics
        .muzzle_velocity(ammo.propellant_j / pellets, ammo.mass_kg, barrel_m)
}

/// Gun `gun`'s muzzle and the way it points, as its holder has it posed.
pub fn muzzle(world: &World, gun: ItemId) -> Option<(Vec3, Vec3)> {
    let items::Place::Hands(person) = world.items.get(gun)?.place else {
        return None;
    };
    let held = world.people.get(person)?.held?;
    let way = held.at.matrix3 * glam::Vec3A::X;
    Some((held.muzzle, Vec3::from(way).normalize_or(Vec3::X)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use voxphys::{Owner, Physics};
    use voxphys::matter::Object;

    #[test]
    fn dry_fire_emits_once_per_trigger_pull_until_released() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let who = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        let gun_def = content
            .items()
            .find(|(_, d)| d.weapon().is_some_and(|w| w.sockets.iter().all(|s| !s.required)))
            .or_else(|| content.items().find(|(_, d)| d.weapon().is_some()))
            .expect("weapon def")
            .0;
        let mut gun_item = Item::new(gun_def, items::Place::Hands(who));
        gun_item.rounds.clear();
        gun_item.cocked = true;
        gun_item.reset = true;
        let gun = world.items.insert(gun_item);
        assert!(assembly(&world, gun).is_some_and(|a| a.complete), "test weapon must be complete");
        world.people.get_mut(who).unwrap().intent.trigger = true;

        weapons(&mut world);
        let clicks = world
            .events
            .iter()
            .filter(|e| matches!(e, Event::Handled { what: crate::event::Handling::DryFire, .. }))
            .count();
        assert_eq!(clicks, 1, "first empty trigger pull emits one dry-fire click");

        // Holding trigger does not repeat dry-fire.
        world.events.clear();
        weapons(&mut world);
        assert!(world.events.is_empty(), "held trigger must not buzz dry-fire");

        // Releasing and pulling again emits one fresh click.
        world.people.get_mut(who).unwrap().intent.trigger = false;
        weapons(&mut world);
        world.people.get_mut(who).unwrap().intent.trigger = true;
        world.events.clear();
        weapons(&mut world);
        let clicks_again = world
            .events
            .iter()
            .filter(|e| matches!(e, Event::Handled { what: crate::event::Handling::DryFire, .. }))
            .count();
        assert_eq!(clicks_again, 1, "fresh trigger pull emits another dry-fire click");
    }

    #[test]
    fn mounted_suppressor_reduces_acoustic_report_over_20_db() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let who = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        let supp_def = content
            .item_id("attach.suppressor_9")
            .expect("9mm suppressor");
        let supp_iface = content
            .item(supp_def)
            .and_then(|d| d.attachment())
            .expect("suppressor attachment")
            .mount
            .as_str();
        let (gun_def, slot) = content
            .items()
            .find_map(|(id, d)| {
                let w = d.weapon()?;
                let s = w.sockets.iter().position(|s| s.interface == supp_iface)?;
                w.sockets.iter().all(|sk| !sk.required).then_some((id, s as u16))
            })
            .expect("9mm suppressor-ready gun");
        let gun = world.items.insert(Item::new(gun_def, items::Place::Hands(who)));
        let ev = Event::Shot {
            by: who,
            gun,
            at: Vec3::Z * 1.4,
            toward: Vec3::X,
        };
        assert!(!is_suppressed(&world, gun));
        let loud_db = crate::hearing::sound(&world, &ev).expect("loud sound").db;
        world.items.insert(Item::new(
            supp_def,
            items::Place::Mounted { parent: gun, slot },
        ));
        reassemble(&mut world, gun);
        assert!(is_suppressed(&world, gun), "mounted suppressor must flag assembly");
        let quiet_db = crate::hearing::sound(&world, &ev).expect("quiet sound").db;
        assert!(
            loud_db - quiet_db >= 20.0,
            "suppressor must reduce report by >= 20 dB (loud={loud_db:.1}, quiet={quiet_db:.1})"
        );
    }

    #[test]
    fn mounted_attachments_affect_sway_recoil_and_muzzle_report() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let who = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);

        // Verify .45 suppressor flags suppressed and cuts report.
        let supp45 = content.item_id("attach.suppressor_45").expect(".45 suppressor");
        let supp45_iface = content.item(supp45).and_then(|d| d.attachment()).unwrap().mount.as_str();
        let (gun45_def, slot45) = content
            .items()
            .find_map(|(id, d)| {
                let w = d.weapon()?;
                let s = w.sockets.iter().position(|sk| sk.interface == supp45_iface)?;
                Some((id, s as u16))
            })
            .expect(".45 threaded weapon");
        let gun45 = world.items.insert(Item::new(gun45_def, items::Place::Hands(who)));
        let ev45 = Event::Shot { by: who, gun: gun45, at: Vec3::Z * 1.4, toward: Vec3::X };
        let loud45 = crate::hearing::sound(&world, &ev45).expect("loud .45").db;
        world.items.insert(Item::new(supp45, items::Place::Mounted { parent: gun45, slot: slot45 }));
        reassemble(&mut world, gun45);
        assert!(is_suppressed(&world, gun45), ".45 suppressor must flag suppressed");
        let quiet45 = crate::hearing::sound(&world, &ev45).expect("quiet .45").db;
        assert!(loud45 - quiet45 >= 20.0, ".45 suppressor must cut >= 20 dB");
        world.items.remove(gun45);

        // Verify optic, foregrip, bipod, and compensator on a railed 5.56 rifle.
        let comp556 = content.item_id("attach.compensator_556").expect("5.56 compensator");
        let grip = content.item_id("attach.vertical_grip").expect("vertical grip");
        let bipod = content.item_id("attach.bipod").expect("bipod");
        let optic = content
            .items()
            .find_map(|(id, d)| d.attachment().is_some_and(|a| a.sight.is_some()).then_some(id))
            .expect("optic attachment");
        let (rifle_def, rail_top, rail_bot, muzzle_slot) = content
            .items()
            .find_map(|(id, d)| {
                let w = d.weapon()?;
                let rt = w.sockets.iter().position(|s| s.interface == "rail_top")?;
                let rb = w.sockets.iter().position(|s| s.interface == "rail_bottom")?;
                let mz = w.sockets.iter().position(|s| s.interface == "thread_556")?;
                Some((id, rt as u16, rb as u16, mz as u16))
            })
            .expect("railed 5.56 weapon");
        let rifle = world.items.insert(Item::new(rifle_def, items::Place::Hands(who)));
        let base_sway = crate::body::walk::sway_amp(&world, who, world.people.get(who).unwrap());
        let ev_rifle = Event::Shot { by: who, gun: rifle, at: Vec3::Z * 1.4, toward: Vec3::X };
        let base_db = crate::hearing::sound(&world, &ev_rifle).expect("base rifle").db;

        // Mount compensator -> louder report, flared flash.
        world.items.insert(Item::new(comp556, items::Place::Mounted { parent: rifle, slot: muzzle_slot }));
        reassemble(&mut world, rifle);
        let comp_db = crate::hearing::sound(&world, &ev_rifle).expect("comp rifle").db;
        assert!(comp_db > base_db + 2.5, "compensator should raise report by ~3 dB ({base_db:.1} -> {comp_db:.1})");
        assert!(assembly(&world, rifle).unwrap().flash_factor > 1.1);

        // Mount optic -> lower sway.
        world.items.insert(Item::new(optic, items::Place::Mounted { parent: rifle, slot: rail_top }));
        reassemble(&mut world, rifle);
        let optic_sway = crate::body::walk::sway_amp(&world, who, world.people.get(who).unwrap());
        assert!(optic_sway < base_sway * 0.9, "optic must reduce sway ({base_sway:.4} -> {optic_sway:.4})");

        // Mount foregrip -> lower sway and lower kick.
        world.people.get_mut(who).unwrap().recoil = Default::default();
        hold::kick(&mut world, who, 4.0, false, 0.0);
        let kick_no_grip = world.people.get(who).unwrap().recoil.climb_v;
        let grip_id = world.items.insert(Item::new(grip, items::Place::Mounted { parent: rifle, slot: rail_bot }));
        reassemble(&mut world, rifle);
        let grip_sway = crate::body::walk::sway_amp(&world, who, world.people.get(who).unwrap());
        assert!(grip_sway < optic_sway, "foregrip must further reduce sway");
        world.people.get_mut(who).unwrap().recoil = Default::default();
        hold::kick(&mut world, who, 4.0, false, 0.0);
        let kick_with_grip = world.people.get(who).unwrap().recoil.climb_v;
        assert!(kick_with_grip < kick_no_grip * 0.9, "foregrip must reduce climb");

        // Swap foregrip for bipod: standing does not get bipod bonus, crouched stationary does.
        world.items.remove(grip_id);
        world.items.insert(Item::new(bipod, items::Place::Mounted { parent: rifle, slot: rail_bot }));
        reassemble(&mut world, rifle);
        let standing_bipod_sway = crate::body::walk::sway_amp(&world, who, world.people.get(who).unwrap());
        assert!((standing_bipod_sway - optic_sway).abs() < 1e-4, "standing bipod should not act as foregrip");
        world.people.get_mut(who).unwrap().drop = 0.45;
        world.people.get_mut(who).unwrap().intent.stance = crate::Stance::Crouch;
        let crouched_bipod_sway = crate::body::walk::sway_amp(&world, who, world.people.get(who).unwrap());
        assert!(crouched_bipod_sway < standing_bipod_sway * 0.65, "crouched bipod must strongly steady aim ({standing_bipod_sway:.4} -> {crouched_bipod_sway:.4})");
        world.people.get_mut(who).unwrap().recoil = Default::default();
        hold::kick(&mut world, who, 4.0, false, 0.0);
        let kick_crouched_bipod = world.people.get(who).unwrap().recoil.climb_v;
        assert!(kick_crouched_bipod < kick_no_grip * 0.50, "crouched bipod must halve recoil climb");
    }

    #[test]
    fn player_held_trigger_fires_semi_auto_weapons_at_cycle_rate_without_dry_buzz() {
        use crate::{content::items::{Action, GunClass}, ids::DefId};
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));

        let spawn_armed = |gun_def: DefId, is_player: bool| -> (World, PersonId, ItemId, u64) {
            let still = Object::new(crate::map::VOXEL_M);
            let physics = Physics::new(
                content.materials.clone(),
                content.surfaces.clone(),
                (Owner::Still, still),
            );
            let mut world = World::new(content.clone(), physics);
            let who = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
            if is_player {
                world.player = Some(who);
            }
            world.people.get_mut(who).unwrap().intent.aim = glam::Vec2::new(6.0, 0.0);
            let wdef = content.item(gun_def).and_then(|d| d.weapon()).unwrap();
            let ammo = content
                .items()
                .find(|(_, d)| d.ammo().is_some_and(|a| a.cartridge == wdef.cartridge))
                .expect("matching ammo")
                .0;
            let mut gun_item = Item::new(gun_def, items::Place::Hands(who));
            gun_item.cocked = true;
            gun_item.reset = true;
            // Set selector explicitly to FireMode::Semi.
            let semi_idx = wdef
                .fire_modes
                .iter()
                .position(|&m| m == FireMode::Semi)
                .expect("semi mode");
            gun_item.mode = u8::try_from(semi_idx).unwrap();
            let cycle_steps = (wdef.fire_interval_s / STEP_S).ceil() as u64;
            let gun = world.items.insert(gun_item);
            if takes_magazine(&world, gun) {
                let mag_def = content
                    .items()
                    .find(|(id, _)| fits_feed(&world, gun, *id))
                    .expect("matching mag")
                    .0;
                let mut mag = Item::new(mag_def, items::Place::Fed(gun));
                mag.rounds = vec![ammo; 3];
                world.items.insert(mag);
                world.items.get_mut(gun).unwrap().rounds = vec![ammo];
            } else {
                world.items.get_mut(gun).unwrap().rounds = vec![ammo; 4];
            }
            crate::body::walk::pose_one(&mut world, who);
            (world, who, gun, cycle_steps)
        };

        let pistol_def = content
            .items()
            .find(|(_, d)| {
                d.weapon().is_some_and(|w| {
                    w.class == GunClass::Pistol
                        && !w.action.by_hand()
                        && w.fire_modes.contains(&FireMode::Semi)
                        && w.sockets.iter().all(|s| !s.required)
                })
            })
            .expect("pistol def")
            .0;
        let semi_long_def = content
            .items()
            .find(|(_, d)| {
                d.weapon().is_some_and(|w| {
                    !matches!(w.class, GunClass::Pistol | GunClass::Revolver)
                        && w.action != Action::PumpTube
                        && !w.action.by_hand()
                        && w.fire_modes.contains(&FireMode::Semi)
                        && w.sockets.iter().all(|s| !s.required)
                })
            })
            .expect("semi-auto long gun def")
            .0;

        for gun_def in [pistol_def, semi_long_def] {
            let (mut world, who, _gun, cycle_steps) = spawn_armed(gun_def, true);
            world.people.get_mut(who).unwrap().intent.trigger = true;
            let mut shot_steps = Vec::new();
            let mut dry_clicks = 0usize;
            for _ in 0..120 {
                world.step();
                for e in &world.events {
                    match e {
                        Event::Shot { by, .. } if *by == who => shot_steps.push(world.steps),
                        Event::Handled {
                            by,
                            what: crate::event::Handling::DryFire,
                            ..
                        } if *by == who => dry_clicks += 1,
                        _ => {}
                    }
                }
            }
            assert_eq!(shot_steps.len(), 4, "holding trigger must fire all 4 rounds on semi-auto");
            assert_eq!(dry_clicks, 0, "holding trigger past empty must not buzz dry-fire");
            for pair in shot_steps.windows(2) {
                let gap = pair[1] - pair[0];
                assert!(
                    gap >= cycle_steps && gap <= cycle_steps + 2,
                    "shots must fire as fast as mechanical cycle allows (gap={gap}, cycle={cycle_steps})"
                );
            }
        }

        // Bots retain single-shot-per-pull cadence on semi-auto weapons.
        let (mut bot_world, bot, _gun, _cycle) = spawn_armed(pistol_def, false);
        bot_world.people.get_mut(bot).unwrap().intent.trigger = true;
        let mut bot_shots = 0usize;
        for _ in 0..60 {
            bot_world.step();
            bot_shots += bot_world
                .events
                .iter()
                .filter(|e| matches!(e, Event::Shot { by, .. } if *by == bot))
                .count();
        }
        assert_eq!(bot_shots, 1, "bot holding trigger on semi-auto must still fire once per pull");
    }

    #[test]
    fn pump_shotgun_auto_racks_after_firing_and_hit_interrupts_requiring_manual_rack() {
        use crate::{
            Act,
            body::{Part, health::{self, Hit}},
            content::{items::Action, people::Threat},
            tasks,
        };
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content.clone(), physics);
        let who = crate::body::spawn(&mut world, Vec3::ZERO, 0.0);
        world.player = Some(who);
        world.people.get_mut(who).unwrap().intent.aim = glam::Vec2::new(6.0, 0.0);

        let pump_def = content
            .items()
            .find(|(_, d)| {
                d.weapon().is_some_and(|w| {
                    w.action == Action::PumpTube && w.sockets.iter().all(|s| !s.required)
                })
            })
            .expect("pump shotgun def")
            .0;
        let cartridge = &content.item(pump_def).unwrap().weapon().unwrap().cartridge;
        let ammo = content
            .items()
            .find(|(_, d)| d.ammo().is_some_and(|a| &a.cartridge == cartridge))
            .expect("shotgun shells")
            .0;
        let mut gun_item = Item::new(pump_def, items::Place::Hands(who));
        gun_item.cocked = true;
        gun_item.reset = true;
        gun_item.rounds = vec![ammo; 3];
        let gun = world.items.insert(gun_item);
        crate::body::walk::pose_one(&mut world, who);

        // 1. Hold trigger: Shot 1 fires, pump auto-racks, Shot 2 fires automatically.
        world.people.get_mut(who).unwrap().intent.trigger = true;
        let mut shots = 0usize;
        let mut saw_rack = false;
        for _ in 0..120 {
            world.step();
            if tasks::busy(&world, who) {
                saw_rack = true;
            }
            shots += world
                .events
                .iter()
                .filter(|e| matches!(e, Event::Shot { by, .. } if *by == who))
                .count();
            if shots == 2 {
                break;
            }
        }
        assert!(saw_rack, "pump shotgun must automatically start racking after firing");
        assert_eq!(shots, 2, "holding trigger must fire again once auto-rack completes");

        // 2. Auto-rack starts after Shot 2; taking a hit mid-rack interrupts it and leaves gun uncocked.
        world.step();
        assert!(tasks::busy(&world, who), "auto-rack must be underway after Shot 2");
        assert!(!world.items.get(gun).unwrap().cocked);

        let hit = Hit {
            by: None,
            part: Part::ForearmL,
            damage: 10.0,
            threat: Threat::Pistol,
            local_way: glam::Vec2::X,
        };
        let _ = health::take(&mut world, who, hit, glam::Vec2::ZERO);
        // `health::take` records `hit_at = world.steps`; `tasks::hands` checks `steps - 1`
        // on the step after a hit lands.
        world.step();
        world.step();
        assert!(!tasks::busy(&world, who), "getting shot must interrupt auto-rack");
        assert!(!world.items.get(gun).unwrap().cocked, "interrupted rack must leave shotgun uncocked");

        // Must NOT auto-retry or fire while held, and fresh pull dry-fires until manual X rack.
        for _ in 0..45 {
            world.step();
            assert!(!tasks::busy(&world, who), "interrupted rack must not auto-retry");
            assert!(
                !world.events.iter().any(|e| matches!(e, Event::Shot { by, .. } if *by == who)),
                "uncocked shotgun must not fire"
            );
        }
        world.people.get_mut(who).unwrap().intent.trigger = false;
        world.step();
        world.people.get_mut(who).unwrap().intent.trigger = true;
        world.step();
        assert!(
            world.events.iter().any(|e| matches!(
                e,
                Event::Handled { by, what: crate::event::Handling::DryFire, .. } if *by == who
            )),
            "clicking uncocked shotgun must dry-fire"
        );

        // 3. Manual Act::Rack (X) chambers the 3rd shell and allows Shot 3 to fire.
        world.people.get_mut(who).unwrap().intent.trigger = false;
        world.people.get_mut(who).unwrap().intent.act = Some(Act::Rack);
        let mut racked = false;
        for _ in 0..90 {
            world.step();
            if world.items.get(gun).unwrap().cocked {
                racked = true;
                break;
            }
        }
        assert!(racked, "manual X rack must chamber the shotgun after interruption");
        world.people.get_mut(who).unwrap().intent.trigger = true;
        let mut shot3 = false;
        for _ in 0..30 {
            world.step();
            shot3 |= world
                .events
                .iter()
                .any(|e| matches!(e, Event::Shot { by, .. } if *by == who));
            if shot3 {
                break;
            }
        }
        assert!(shot3, "shotgun must fire normally after manual re-rack");
    }
}
