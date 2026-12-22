//! A swing and a toss share a single close-contact rule. Loose matter is
//! already simulated against scenery, but not against walking people. While
//! the arm follows through we give that missing contact to the nearest
//! person once, then leave the item to the ordinary loose-item solver.

use glam::{Vec2, Vec3};

use crate::{
    Event, ItemId, Owner, PersonId, World, items,
    tasks::{Doing, Task},
};

/// Share of a swing's clock at full extension.
pub(crate) const CONTACT: f32 = 0.4;
pub(crate) const RELEASE_S: f32 = 0.12;
pub(crate) const TOSS_S: f32 = RELEASE_S + 0.55;

/// A full bottle has more heft than an empty one; big items get a little
/// more reach. Cap both bonuses even for a whole stack.
fn bonus(world: &World, held: Option<ItemId>) -> (f32, f32) {
    let Some(item) = held.and_then(|id| world.items.get(id)) else {
        return (0.0, 0.0);
    };
    let reach = world
        .content
        .item(item.def)
        .map_or(0.0, |d| d.size_m.0.max(d.size_m.1).min(0.45));
    (reach, item.mass_kg(&world.content).sqrt().min(1.4))
}

/// A person in front, within `reach` of the swing or flying item. Test
/// cover to the candidate, not just straight down the cursor line.
fn first(
    world: &World,
    by: PersonId,
    from: Vec3,
    way: Vec2,
    reach: f32,
    skip: Option<voxphys::BodyId>,
) -> Option<PersonId> {
    world
        .people
        .iter()
        .filter_map(|(id, p)| {
            let to = p.at.with_z(from.z);
            let delta = to - from;
            let d = delta.length();
            if id == by
                || !world.up(id)
                || d > reach
                || d < 1e-4
                || delta.truncate().dot(way) < d * 0.55
                || !(p.at.z + 0.1..=p.at.z + 1.85 - p.drop).contains(&from.z)
            {
                return None;
            }
            let among = |owner| !matches!(owner, Owner::Body(b) if Some(b) == skip);
            world
                .physics
                .ray_stops(from, delta / d, d, among, |_| true)
                .is_none()
                .then_some((id, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

fn shove(world: &mut World, by: PersonId, on: PersonId, way: Vec2, strength: f32) {
    let rule = world.content.people.kick.clone();
    let Some(p) = world.people.get_mut(on) else {
        return;
    };
    p.shove = way * (rule.shove_mps * strength);
    // One arcade hit per action. The ordinary end-of-step health rules
    // own knockdowns and remove incapacitated zombies from the tally.
    p.health.hp = (p.health.hp - 20.0 * strength).max(0.0);
    p.health.hit_at = Some(world.steps);
    p.health.push = Some((
        crate::body::Part::Torso,
        (way * (rule.shove_mps * strength * 4.0)).extend(0.0),
    ));
    let hit_at = p.at;
    let point = p.at + Vec3::Z * (1.0 - p.drop);
    p.health.flinch_s = rule.stagger_s * strength.min(1.0);
    p.health.flinch = Vec2::new(1.0, 0.5) * rule.stagger_rad;
    world.events.push(Event::Wounded {
        person: on,
        by: Some(by),
        at: hit_at,
    });
    world.events.push(Event::Kicked {
        by,
        at: point,
        on: Some(on),
        material: None,
    });
    if strength >= 1.1 {
        crate::body::health::splatter_wound(
            world,
            point,
            way.extend(0.0),
            (14.0 * strength).min(24.0),
        );
    }
}

fn strike_matter(world: &mut World, by: PersonId, from: Vec3, way: Vec2, reach: f32, heft: f32) {
    let hit = world
        .physics
        .scene()
        .walk_lazy((from, way.extend(0.0), reach), |_| true)
        .next();
    let Some(hit) = hit else {
        return;
    };
    let t = hit.t_in.max(0.0);
    let point = from + way.extend(0.0) * t;
    let owner = hit.owner;
    let material = hit.matter.material;
    let rule = world.content.people.kick.clone();
    let scale = (0.55 + 0.45 * heft).clamp(0.55, 1.25);
    let momentum = rule.mass_kg * rule.speed_mps * scale * 0.7;
    let energy = 0.5 * rule.mass_kg * rule.speed_mps * rule.speed_mps * scale;
    let push = way.extend(0.0) * momentum;
    let radius = (rule.sole_m * 0.85).clamp(0.08, 0.25);
    let voxels = crate::matter::within(&world.physics, owner, point, radius);
    let voxel_m = world
        .physics
        .object(owner)
        .map_or(crate::map::VOXEL_M, |o| o.voxel_m());
    let need = world.physics.knocks_at(material, voxel_m);
    let each = energy / voxels.len().max(1) as f32;
    let left = if each >= need * rule.springs {
        energy
    } else {
        0.0
    };
    let crater_m = world
        .content
        .material(world.physics.materials(), material)
        .map_or(0.0, |m| m.crater_m);
    let share = 1.0 / voxels.len().max(1) as f32;
    world.strain.pending.push(crate::matter::Deposit {
        owner,
        voxels: voxels.into_iter().map(|v| (v, share)).collect(),
        energy_j: left,
        entry: point,
        exit: None,
        crater_m: if left > 0.0 { crater_m } else { 0.0 },
        spall_m: 0.0,
        momentum: push,
    });
    if let Owner::Body(body) = owner {
        crate::doors::kick_door(world, by, body, push.truncate());
    }
    world.events.push(Event::Kicked {
        by,
        at: point,
        on: None,
        material: Some(material),
    });
}

pub(crate) fn swing(world: &mut World, by: PersonId) {
    let Some(p) = world.people.get(by) else {
        return;
    };
    let from = p.at + Vec3::Z * (1.0 - p.drop).max(0.2);
    let way = (p.intent.aim - from.truncate()).normalize_or(Vec2::from_angle(p.facing));
    let (reach, heft) = bonus(world, items::in_hands(&world.items, by));
    if let Some(on) = first(world, by, from, way, 1.05 + reach, None) {
        shove(world, by, on, way, 0.9 + 0.55 * heft);
    } else {
        strike_matter(world, by, from, way, 1.05 + reach, heft);
    }
}

/// `done`: 0 winding up, 1 flying, 2 spent. A flying item isn't available
/// to a pickup (or a move out of a thrown container) yet.
pub(crate) fn flying(world: &World, item: ItemId) -> bool {
    world.hands.of.values().any(|k| {
        k.doing
            .is_some_and(|d| d.task == Task::Toss(item) && d.done == 1)
    })
}

fn launch(world: &mut World, by: PersonId, item: ItemId) -> Option<()> {
    if items::in_hands(&world.items, by) != Some(item) || crate::needs::reserved(world, item) {
        return None;
    }
    let p = world.people.get(by)?;
    let from = p.at + Vec3::Z * (1.15 - p.drop).max(0.25);
    let aim = p.intent.aim - from.truncate();
    let way = aim.normalize_or(Vec2::from_angle(p.facing));
    let speed = (aim.length() / 0.55).clamp(4.0, 12.0);
    items::ops::lay_at(world, by, item, from);
    let body = world.items.get(item)?.body?;
    world.physics.set_velocity(
        body,
        (way * speed).extend(0.85),
        way.perp().extend(0.5) * 8.0,
    );
    world.events.push(Event::Handled {
        by,
        at: from,
        what: crate::event::Handling::Selector,
    });
    Some(())
}

pub(crate) fn toss(world: &mut World, by: PersonId, item: ItemId, d: &mut Doing) -> bool {
    if d.done == 0 && d.elapsed_s >= RELEASE_S {
        if launch(world, by, item).is_none() {
            return true;
        }
        d.done = 1;
    }
    if d.done == 1 {
        let Some(id) = world.items.get(item).and_then(|i| i.body) else {
            return true;
        };
        let Some(body) = world.physics.body(id) else {
            return true;
        };
        let from = body.middle();
        let velocity = body.linear().truncate();
        let way = velocity.normalize_or_zero();
        if velocity.length() < 2.0 {
            d.done = 2;
        } else if let Some(on) = first(world, by, from, way, 0.42, Some(id)) {
            let (_, heft) = bonus(world, Some(item));
            shove(world, by, on, way, 1.0 + 0.45 * heft);
            world
                .physics
                .set_velocity(id, (-way * 0.75).extend(0.5), Vec3::Z * 4.0);
            d.done = 2;
        }
    }
    (d.done >= 2 && d.elapsed_s >= RELEASE_S + 0.08) || d.elapsed_s >= d.duration_s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Act, Content, STEP_S,
        body::Person,
        items::{Item, Place},
        tasks,
    };
    use std::{path::Path, sync::Arc};

    fn setup(wall: bool) -> (World, PersonId, PersonId) {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let mut still = voxphys::matter::Object::new(0.1);
        if wall {
            let m = content.materials.id("plastic").unwrap();
            for y in -2..=2 {
                for z in 0..20 {
                    still.set(
                        glam::IVec3::new(4, y, z),
                        Some(voxphys::matter::Voxel::new(m, 0)),
                    );
                }
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let by = world.people.insert(Person::default());
        world.people.get_mut(by).unwrap().intent.aim = Vec2::X * 5.0;
        let on = world.people.insert(Person {
            at: Vec3::X * 0.85,
            ..Person::default()
        });
        (world, by, on)
    }

    fn hold(world: &mut World, by: PersonId) -> ItemId {
        let def = world.content.item_id("provision.water").unwrap();
        world.items.insert(Item::new(def, Place::Hands(by)))
    }

    fn perform(world: &mut World, by: PersonId, act: Act) {
        world.people.get_mut(by).unwrap().intent.act = Some(act);
        for _ in 0..120 {
            tasks::hands(world);
            world.physics.step(STEP_S);
            world.steps += 1;
            if !tasks::busy(world, by) {
                return;
            }
        }
        panic!("hands never freed");
    }

    #[test]
    fn toss_moves_one_item_and_shoves_once_then_allows_recovery() {
        let (mut world, by, on) = setup(false);
        world.people.get_mut(on).unwrap().at = Vec3::X * 3.0;
        let item = hold(&mut world, by);
        world.items.get_mut(item).unwrap().consumed = 1;
        perform(&mut world, by, Act::Throw);
        assert!(items::in_hands(&world.items, by).is_none());
        assert!(world.people.get(on).unwrap().shove.x > 0.0);
        assert_eq!(
            world
                .events
                .iter()
                .filter(|e| matches!(e, Event::Kicked { .. }))
                .count(),
            1
        );
        let at = items::ops::position(&world, item).unwrap();
        assert!(at.x > 1.0);
        world.people.get_mut(by).unwrap().at = at.with_z(0.0);
        assert_eq!(items::under_hand(&world, by), Some(item));
        perform(&mut world, by, Act::Interact);
        assert_eq!(items::in_hands(&world.items, by), Some(item));
        assert!(world.items.get(item).unwrap().body.is_none());
        assert_eq!(world.items.get(item).unwrap().consumed, 1);
    }

    #[test]
    fn improvised_swings_can_clear_an_encounter_without_spending_the_item() {
        for name in ["salvage.bat", "salvage.iron"] {
            let (mut world, by, on) = setup(false);
            let hp = world.content.people.health.hp;
            world.people.get_mut(on).unwrap().health = crate::body::Health::new(hp);
            let held = world.items.insert(Item::new(
                world.content.item_id(name).unwrap(),
                Place::Hands(by),
            ));
            perform(&mut world, by, Act::Melee);
            let after = world.people.get(on).unwrap().health.hp;
            assert!(
                after > 0. && after < hp,
                "swing did not affect health: {after}"
            );
            for _ in 0..3 {
                perform(&mut world, by, Act::Melee);
            }
            assert!(world.people.get(on).unwrap().health.hp <= world.content.people.health.down_hp);
            assert_eq!(items::in_hands(&world.items, by), Some(held));
        }
    }

    #[test]
    fn swing_respects_cover_and_uses_held_loot_without_consuming_it() {
        let (mut blocked, by, on) = setup(true);
        perform(&mut blocked, by, Act::Melee);
        assert!(blocked.people.get(on).unwrap().health.hit_at.is_none());

        let (mut world, by, on) = setup(false);
        perform(&mut world, by, Act::Melee);
        let bare = world.people.get(on).unwrap().shove.x;
        assert!(bare > 0.0);
        let item = hold(&mut world, by);
        perform(&mut world, by, Act::Melee);
        assert!(world.people.get(on).unwrap().shove.x > bare);
        assert_eq!(items::in_hands(&world.items, by), Some(item));
    }

    #[test]
    fn swing_into_glass_pane_shatters_matter_and_emits_material_contact() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let mut still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        let glass = content.materials.id("glass").unwrap();
        for y in -4..=4 {
            for z in 16..48 {
                still.set(
                    glam::IVec3::new(20, y, z),
                    Some(voxphys::matter::Voxel::new(glass, 0)),
                );
            }
        }
        let before_voxels = still.len();
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        let by = world.people.insert(Person::default());
        world.people.get_mut(by).unwrap().intent.aim = Vec2::X * 5.0;
        let bat = world.content.item_id("salvage.bat").unwrap();
        world.items.insert(Item::new(bat, Place::Hands(by)));
        perform(&mut world, by, Act::Melee);
        crate::matter::damage(&mut world);
        let after_voxels = world.physics.object(Owner::Still).unwrap().len();
        assert!(
            after_voxels < before_voxels,
            "swinging a bat into a glass pane should shatter voxels ({after_voxels} vs {before_voxels})"
        );
        assert!(
            world.events.iter().any(|e| matches!(
                e,
                Event::Kicked {
                    on: None,
                    material: Some(m),
                    ..
                } if *m == glass
            )),
            "melee impact on glass should emit material-specific Event::Kicked"
        );
    }

    #[test]
    fn throwing_held_gun_clears_slot_preserves_mag_and_allows_immediate_swap() {
        let (mut world, by, _on) = setup(false);
        let gun = crate::loadout::issue(&mut world, by, "kit.operator", 11).unwrap();
        let fed_before = items::fed(&world.items, gun);
        assert_eq!(items::in_hands(&world.items, by), Some(gun));
        let slung = world.hands.get(by).unwrap().weapons[1];
        assert!(slung.is_some(), "operator carries a sidearm in slot 2");

        world.people.get_mut(by).unwrap().intent.act = Some(Act::Throw);
        // Step just past RELEASE_S (0.12s -> ~9 steps at 60 Hz).
        for _ in 0..10 {
            tasks::hands(&mut world);
            world.physics.step(STEP_S);
            world.steps += 1;
            world.people.get_mut(by).unwrap().intent.act = None;
        }
        assert!(items::in_hands(&world.items, by).is_none(), "thrown gun must leave hands quickly");
        assert_eq!(world.hands.get(by).unwrap().weapons[0], None, "thrown gun must vacate its weapon slot");
        assert_eq!(items::fed(&world.items, gun), fed_before, "thrown gun keeps its seated magazine");
        assert!(matches!(world.items.get(gun).unwrap().place, Place::Ground(_)));
        assert!(world.items.get(gun).unwrap().body.is_some(), "thrown gun becomes a loose physics body");

        // Immediately pressing slot 2 interrupts the post-release flight follow-through without lag.
        world.people.get_mut(by).unwrap().intent.act = Some(Act::Slot(2));
        tasks::hands(&mut world);
        let doing = tasks::doing(&world, by).expect("drawing slot 2 immediately");
        assert!(
            matches!(doing.task, Task::Take(id) if Some(id) == slung),
            "pressing slot 2 right after throw must draw sidearm immediately instead of waiting on toss flight: {doing:?}"
        );
    }
}
