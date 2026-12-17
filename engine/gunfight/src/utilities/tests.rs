use super::*;
use crate::{Content, body::Person, items::Item};
use std::{path::Path, sync::Arc};

fn setup(fixture: Fixture) -> (World, PersonId) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets/data");
    let content = Arc::new(Content::load(&path).unwrap());
    let physics = voxphys::Physics::new(
        content.materials.clone(),
        content.surfaces.clone(),
        (
            voxphys::Owner::Still,
            voxphys_matter::Object::new(crate::map::VOXEL_M),
        ),
    );
    let mut world = World::new(content, physics);
    let who = world.people.insert(Person::default());
    world.player = Some(who);
    world.settlement.utilities.stations.push(Station {
        at: Vec2::ZERO,
        fixture,
    });
    (world, who)
}

fn provision(world: &mut World, name: &str, empty: bool) -> ItemId {
    let def = world.content.item_id(name).unwrap();
    let mut item = Item::new(def, Place::Ground(Vec3::ZERO));
    if empty {
        item.consumed = item.portions(&world.content).unwrap();
    }
    world.items.insert(item)
}

fn portions(world: &World, id: ItemId) -> u8 {
    world
        .items
        .get(id)
        .unwrap()
        .portions(&world.content)
        .unwrap()
}

#[test]
fn last_water_is_conserved_and_reserved_bottle_cannot_be_filled() {
    let initial = UNIT + UNIT / 2;
    let (mut world, who) = setup(Fixture::Tap { stored: initial });
    let bottle = provision(&mut world, "provision.water", true);
    let other = world.people.insert(Person::default());
    world
        .hands
        .of
        .entry(other)
        .or_default()
        .next
        .push(tasks::Task::Move(items::Move {
            item: bottle,
            to: items::To::Stow,
        }));
    assert!(use_near(&mut world, who).is_err());
    assert_eq!(portions(&world, bottle), 0);
    world.hands.of.remove(&other);
    world.people.get_mut(who).unwrap().at = Vec3::X * 10.0;
    assert!(hint(&world).is_none());
    assert!(use_near(&mut world, who).is_err());
    world.people.get_mut(who).unwrap().at = Vec3::ZERO;
    use_near(&mut world, who).unwrap();
    assert!(use_near(&mut world, who).is_err());
    let Fixture::Tap { stored } = world.settlement.utilities.stations.first().unwrap().fixture
    else {
        panic!("tap missing")
    };
    assert_eq!(portions(&world, bottle), 1);
    assert_eq!(stored + UNIT * u16::from(portions(&world, bottle)), initial);
}

#[test]
fn a_top_up_draws_only_the_missing_servings() {
    let (mut world, who) = setup(Fixture::Tap { stored: 3 * UNIT });
    let id = provision(&mut world, "provision.water", false);
    let full = portions(&world, id);
    world.items.get_mut(id).unwrap().consumed = 1;
    use_near(&mut world, who).unwrap();
    assert_eq!(portions(&world, id), full);
    assert!(
        matches!(world.settlement.utilities.stations[0].fixture,Fixture::Tap{stored} if stored==2*UNIT)
    );
    assert!(use_near(&mut world, who).is_err());
}

#[test]
fn food_ages_even_if_issued_into_a_world_without_fixtures() {
    let (mut world, who) = setup(Fixture::Tap { stored: 0 });
    world.settlement.utilities.stations.clear();
    let id = provision(&mut world, "provision.trail_mix", false);
    world.items.get_mut(id).unwrap().place = Place::Hands(who);
    world.steps = PERIOD - 1;
    step(&mut world);
    assert!(world.settlement.utilities.life[&id] < PANTRY);
    world.settlement.utilities.life.insert(id, 1);
    world.steps += PERIOD;
    step(&mut world);
    assert_eq!(portions(&world, id), 0);
}

#[test]
fn sealed_cans_keep_until_someone_opens_them() {
    let (mut world, _) = setup(Fixture::Tap { stored: 0 });
    let id = provision(&mut world, needs::CANNED, false);
    world.steps = PERIOD - 1;
    step(&mut world);
    assert!(!world.settlement.utilities.life.contains_key(&id));
    world.items.get_mut(id).unwrap().consumed = 1;
    world.steps += PERIOD;
    step(&mut world);
    assert!(world.settlement.utilities.life[&id] < PANTRY);
}

#[test]
fn growing_requires_light_and_water_and_stops_in_winter() {
    let mut crop = Crop::Growing {
        light: 0,
        wet: SOAK,
    };
    for _ in 0..GROWTH {
        crop = crop.advance(true, true, 1);
        crop = crop.advance(false, false, 0);
    }
    assert!(matches!(
        crop,
        Crop::Growing {
            light: 0,
            wet: SOAK
        }
    ));
    for _ in 0..GROWTH {
        crop = crop.advance(false, true, 0);
    }
    assert!(matches!(
        crop,
        Crop::Growing {
            light: SOAK,
            wet: 0
        }
    ));
    for _ in SOAK..GROWTH {
        crop = crop.advance(false, true, 1);
    }
    assert!(matches!(crop, Crop::Ripe { .. }));
    for _ in 0..24 * HOUR {
        crop = crop.advance(false, true, 1);
    }
    assert!(matches!(crop, Crop::Seed));
}

#[test]
fn planting_and_harvest_reuse_the_same_packages_once() {
    let (mut world, who) = setup(Fixture::Bed(Crop::Seed));
    let water = provision(&mut world, "provision.water", false);
    let start = portions(&world, water);
    use_near(&mut world, who).unwrap();
    assert!(use_near(&mut world, who).is_err());
    assert_eq!(portions(&world, water), start - 1);
    let station = world.settlement.utilities.stations.first_mut().unwrap();
    let Fixture::Bed(crop) = &mut station.fixture else {
        panic!("bed missing")
    };
    for _ in 0..GROWTH {
        *crop = crop.advance(false, true, 1);
    }
    assert!(use_near(&mut world, who).is_err());
    let bag = provision(&mut world, "provision.trail_mix", true);
    let count = world.items.len();
    use_near(&mut world, who).unwrap();
    assert_eq!(world.items.len(), count);
    assert!(portions(&world, bag) > 0);
    assert_eq!(world.settlement.utilities.life.get(&bag), Some(&FRESH));
    assert!(matches!(
        world.settlement.utilities.stations.first().unwrap().fixture,
        Fixture::Bed(Crop::Seed)
    ));
}

#[test]
fn cold_slows_but_does_not_reverse_spoilage_and_switch_saves_charge() {
    let (mut world, who) = setup(Fixture::Fridge(Solar {
        charge: 2,
        enabled: true,
    }));
    let bag = provision(&mut world, "provision.trail_mix", false);
    world.settlement.utilities.life.insert(bag, 4);
    // Sample two pulses well after dark, with a checkpoint between.
    world.steps = 16 * 3600 - 1;
    step(&mut world);
    assert_eq!(world.settlement.utilities.life.get(&bag), Some(&3));
    let bytes = bincode::serialize(&world.settlement.utilities).unwrap();
    world.settlement.utilities = bincode::deserialize(&bytes).unwrap();
    use_near(&mut world, who).unwrap();
    world.steps += PERIOD;
    step(&mut world);
    assert_eq!(portions(&world, bag), 0);
    assert!(!world.settlement.utilities.life.contains_key(&bag));
    let Fixture::Fridge(mut power) = world.settlement.utilities.stations.first().unwrap().fixture
    else {
        panic!("fridge missing")
    };
    power.enabled = true;
    assert!(power.advance(0));
    assert!(!power.advance(0));
    assert!(power.advance(2));
}

fn cooperative(world: &mut World) {
    let mut utilities = Utilities::default();
    orchard::install(world, &mut utilities).unwrap();
    world.settlement.utilities = utilities;
}

fn reserve_shelf(world: &mut World, by: PersonId) {
    let ids: Vec<_> = world
        .items
        .iter()
        .filter_map(|(id, _)| at_stand(world, id).then_some(id))
        .collect();
    for item in ids {
        world
            .hands
            .of
            .entry(by)
            .or_default()
            .next
            .push(tasks::Task::Move(items::Move {
                item,
                to: items::To::Stow,
            }));
    }
}

#[test]
fn orchard_meal_cue_tracks_the_reachable_meal_not_personal_rations() {
    let (mut world, who) = setup(Fixture::Bed(Crop::Seed));
    cooperative(&mut world);
    let ration = provision(&mut world, "provision.trail_mix", false);
    world.items.get_mut(ration).unwrap().place = Place::Hands(who);
    needs::step(&mut world);
    assert!(hint(&world).unwrap().contains("K eat"));
    let at = orchard(&world).unwrap().at;
    world.people.get_mut(who).unwrap().at = (at + Vec2::Y * 1.4).extend(0.0);
    needs::act(&mut world, who, needs::Action::Eat).unwrap();
    assert!(needs::reserved(&world, ration));
    needs::act(&mut world, who, needs::Action::Eat).unwrap();
    assert!(
        !hint(&world).unwrap().contains("K eat"),
        "K would spend personal food here"
    );
}

#[test]
fn orchard_meal_cue_excludes_outgoing_bags() {
    let (mut world, who) = setup(Fixture::Bed(Crop::Seed));
    cooperative(&mut world);
    needs::step(&mut world);
    let other = world.people.insert(Person::default());
    reserve_shelf(&mut world, other);
    assert!(needs::act(&mut world, who, needs::Action::Eat).is_err());
    assert!(!hint(&world).unwrap().contains("K eat"));
    world.hands.of.remove(&other);
    assert!(hint(&world).unwrap().contains("K eat"));
}

#[test]
fn orchard_drop_cue_requires_a_drop_inside_the_stand() {
    let (mut world, who) = setup(Fixture::Bed(Crop::Seed));
    cooperative(&mut world);
    for (_, item) in world.items.iter_mut() {
        if let Some(body) = item.body.take() {
            world.physics.remove(body);
        }
        item.place = Place::Ground(Vec3::X * 10.0);
    }
    let at = orchard(&world).unwrap().at;
    assert!(
        !hint(&world).unwrap().contains("Drop empty"),
        "arrival is outside the bins"
    );
    let person = world.people.get_mut(who).unwrap();
    person.at = (at - Vec2::X * 0.6).extend(0.0);
    person.facing = std::f32::consts::PI;
    assert!(
        !hint(&world).unwrap().contains("Drop empty"),
        "facing away misses the shelf"
    );
    world.people.get_mut(who).unwrap().facing = 0.0;
    assert!(hint(&world).unwrap().contains("Drop empty"));
}

#[test]
fn orchard_neighbor_retries_after_a_reservation_clears_this_watch() {
    let (mut world, host, guest) = crate::residents::traders();
    cooperative(&mut world);
    let initial = orchard(&world).unwrap().food;
    reserve_shelf(&mut world, guest);
    visit(&mut world, host);
    assert_eq!(orchard(&world).unwrap().food, initial);
    world.hands.of.remove(&guest);
    for _ in 0..50 {
        world.steps += 6;
        visit(&mut world, host);
    }
    assert!(orchard(&world).unwrap().food > initial);
}

#[test]
fn neighbor_shares_once_and_can_live_on_the_same_shelf_later() {
    let (mut world, host, _) = crate::residents::traders();
    cooperative(&mut world);
    let carried = |world: &World| {
        items::stowed(&world.items, host)
            .filter_map(|(id, _)| (world.def(id)?.provision()?.kind == Serving::Food).then_some(id))
            .collect::<Vec<_>>()
    };
    let total = |world: &World| {
        carried(world)
            .into_iter()
            .map(|id| u32::from(portions(world, id)))
            .sum::<u32>()
            + orchard(world).unwrap().food
    };
    let first = orchard(&world).unwrap();
    let before = total(&world);
    for id in carried(&world) {
        world.settlement.utilities.life.insert(id, 10);
    }
    visit(&mut world, host);
    let shared = orchard(&world).unwrap();
    assert!(shared.food > first.food);
    assert!(shared.warm_hours < first.warm_hours);
    assert_eq!(total(&world), before);
    let bytes = bincode::serialize(&world.settlement.utilities).unwrap();
    world.settlement.utilities = bincode::deserialize(&bytes).unwrap();
    visit(&mut world, host);
    assert_eq!(orchard(&world).unwrap(), shared);
    for id in carried(&world) {
        let left = portions(&world, id);
        world.items.get_mut(id).unwrap().consumed += left;
    }
    visit(&mut world, host);
    assert_eq!(
        orchard(&world).unwrap(),
        shared,
        "no second exchange this watch"
    );
    world.steps += 8 * 3600;
    visit(&mut world, host);
    assert!(orchard(&world).unwrap().food < shared.food);
    assert_eq!(total(&world), shared.food);
}

#[test]
fn the_same_harvest_keeps_cold_or_spoils_when_power_is_diverted() {
    let run = |pump| {
        let (mut world, who) = setup(Fixture::Bed(Crop::Seed));
        cooperative(&mut world);
        if pump {
            use_near(&mut world, who).unwrap();
        }
        let initial = orchard(&world).unwrap();
        // Night: no solar generation and no growth, even in the rain.
        world.steps = 13 * 3600 - 1;
        for _ in 0..(6 * HOUR) {
            step(&mut world);
            world.steps += PERIOD;
        }
        let after = orchard(&world).unwrap();
        assert_eq!(after.growth, initial.growth);
        after
    };
    let cool = run(false);
    let grow = run(true);
    assert!(cool.food > grow.food);
    assert!(cool.charge < grow.charge);
    assert!(grow.litter && !cool.litter);
    assert_eq!(run(true), grow);
}

#[test]
fn a_harvest_reuses_a_real_bag_and_never_overwrites_an_outgoing_one() {
    let (mut world, who) = setup(Fixture::Bed(Crop::Seed));
    cooperative(&mut world);
    use_near(&mut world, who).unwrap();
    let count = world.items.len();
    let empty: Vec<_> = world
        .items
        .iter()
        .filter_map(|(id, item)| (item.portions(&world.content) == Some(0)).then_some(id))
        .collect();
    for &item in &empty {
        world
            .hands
            .of
            .entry(who)
            .or_default()
            .next
            .push(tasks::Task::Move(items::Move {
                item,
                to: items::To::Stow,
            }));
    }
    for tick in 1..=3 * HOUR {
        world.steps = u64::from(tick) * PERIOD - 1;
        step(&mut world);
    }
    assert!(empty.iter().all(|&id| portions(&world, id) == 0));
    assert_eq!(orchard(&world).unwrap().growth, 100);
    world.hands.of.remove(&who);
    world.steps += PERIOD;
    step(&mut world);
    assert_eq!(world.items.len(), count);
    assert_eq!(
        empty.iter().filter(|&&id| portions(&world, id) > 0).count(),
        1
    );
    assert!(orchard(&world).unwrap().growth < 100);
}
