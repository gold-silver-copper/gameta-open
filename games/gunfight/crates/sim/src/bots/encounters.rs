//! Small playable encounters: real rounds, hands, movement and victory.
use std::sync::Arc;
use glam::{Vec2, Vec3};
use super::{Mind, Posture, Reaction, Status, status, tests::{box_fill, load_content, world_with}};
use crate::{Event, PersonId, World, body::{self, Part}, content::items::GunClass, items,
    rounds::{Hurt, Round}, intent::{Pace, Stance}};

fn doorway(dry: bool) -> (World, PersonId, PersonId) {
    let mut content = load_content();
    let kit = Arc::get_mut(&mut content).unwrap().kits.iter_mut().find(|k| k.id == "kit.guard").unwrap();
    kit.guns[0].classes = vec![(GunClass::Pistol, 1.0)];
    kit.carried.clear();
    kit.armour.rig = 1.0;
    let concrete = content.materials.id("concrete").unwrap();
    let mut slab = voxphys::matter::Object::new(crate::map::VOXEL_M);
    box_fill(&mut slab, concrete, (-128,-128,-1), (400,128,-1));
    box_fill(&mut slab, concrete, (-3,16,0), (1,128,75));
    box_fill(&mut slab, concrete, (-3,-128,0), (1,-32,75));
    let mut world = world_with(content.clone(), slab);
    crate::nav::build(&mut world, Vec2::splat(14.0));
    let player = body::spawn(&mut world, Vec3::new(-1.5,0.0,0.0), 0.0);
    world.player = Some(player);
    let p = world.people.get_mut(player).unwrap();
    p.team = body::Team::Player;
    p.intent.aim = Vec2::X;
    let at = Vec2::new(0.85, 0.0);
    let bot = body::spawn(&mut world, at.extend(0.0), std::f32::consts::PI);
    world.people.get_mut(bot).unwrap().intent.aim = -Vec2::X;
    let arch = content.archetype("enemy.guard").unwrap();
    crate::loadout::issue(&mut world, bot, &arch.kit, 11).unwrap();
    if dry {
        for (_, i) in world.items.iter_mut() {
            i.rounds.clear();
            if content.item(i.def).is_some_and(|d| d.ammo().is_some()) { i.count = 0; }
        }
    }
    world.bots.minds.push((bot, Mind::new(arch, Posture::Free, at, -Vec2::X, 13)));
    world.run.rooms.push(crate::run::Room {
        min: Vec2::new(0.0,-4.0), max: Vec2::new(4.0,4.0), door: Some(Vec2::ZERO),
        hostiles: vec![bot], cleared: None,
    });
    body::walk::place(&mut world);
    (world, player, bot)
}

fn wound(world: &mut World, player: PersonId, bot: PersonId) {
    // Already injured but still standing. One more leg hit through the gap.
    let person = world.people.get_mut(bot).unwrap();
    person.health.hp = 34.0;
    let target = person.rig.at(Part::ThighL);
    let from = Vec3::new(-1.2, 0.0, 1.25);
    let ammo = world.content.items().filter_map(|(_, d)| d.ammo())
        .find(|a| a.cartridge == "5.56x45").unwrap();
    world.rounds.push(Round {
        at: from, velocity: (target - from).normalize() * 820.0,
        projectile: ammo.projectile(), by: player, age_s: 0.0, seed: 12, tracer: false,
        hurt: Hurt::of(&world.content, ammo, 820.0), passed: vec![], cracked: false,
    });
    world.step();
    let p = world.people.get(bot).unwrap();
    assert!(p.health.crawling(world.content.people.health.down_hp), "{:?}", p.health);
    assert!(p.ragdoll.is_none() && p.health.bleed_hp_s() > 0.0);
    assert!(world.run.ended.is_none());
}

#[test]
fn pursuit_after_a_doorway_hit() {
    for (delay, dry) in [(0, false), (300, false), (300, true)] {
        let (mut world, player, bot) = doorway(dry);
        let start = world.people.get(bot).unwrap().at;
        wound(&mut world, player, bot);
        // Break sight to the left of the jamb, then come back through it.
        for _ in 0..30 {
            let p = world.people.get_mut(player).unwrap();
            p.intent.walk = Vec2::Y;
            p.intent.pace = Pace::Run;
            world.step();
        }
        world.people.get_mut(player).unwrap().intent.walk = Vec2::ZERO;
        assert!(!super::player_sees(&world, bot));
        for _ in 0..delay {
            world.step();
            assert!(!body::walk::in_matter(&world, bot));
        }
        let p = world.people.get(bot).unwrap();
        let mind = world.bots.mind(bot).unwrap();
        let moved = p.at.distance(start);
        if delay == 0 {
            assert!(moved < 0.4);
        } else {
            assert!(moved > 0.4 && mind.cover.is_some(), "moved={moved}, {mind:?}");
            assert!(world.bots.drops.iter().any(|(at,_)| at.distance(start.truncate()) > 0.3));
            if !dry { assert_eq!(mind.reaction, Reaction::Ambush); }
        }
        let mut fired = false;
        for _ in 0..260 {
            let p = world.people.get_mut(player).unwrap();
            p.intent.walk = if p.at.y > 0.25 { -Vec2::Y } else if p.at.x < 0.45 { Vec2::X } else { Vec2::ZERO };
            p.intent.pace = Pace::Walk;
            p.intent.aim = Vec2::new(1.0,0.5);
            world.step();
            fired |= world.events.iter().any(|e| matches!(e, Event::Shot { by, .. } if *by == bot));
            if fired || status(&world, bot) == Status::Surrendered { break; }
        }
        if dry {
            assert!(!fired);
            assert_eq!(status(&world, bot), Status::Surrendered);
            assert!(items::in_hands(&world.items, bot).is_none());
            assert!(matches!(world.run.ended, Some(crate::run::Ending::Won { .. })));
            world.people.get_mut(player).unwrap().intent.walk = Vec2::ZERO;
            for _ in 0..120 {
                world.step();
                assert_eq!(status(&world, bot), Status::Surrendered);
                assert!(!super::may_fire(&world, bot));
                assert!(items::in_hands(&world.items, bot).is_none());
                assert!(!body::walk::in_matter(&world, bot));
            }
        } else {
            assert!(fired, "delay={delay}, player={:?}, guard={:?}", world.me().unwrap().at, world.bots.mind(bot));
            assert!(crate::weapon::held_handgun(&world, bot));
            assert_eq!(status(&world, bot), Status::Active);
        }
    }
}

#[test]
fn suppression_is_local_accumulates_and_releases() {
    let (mut world, player, bot) = doorway(false);
    let ear = crate::sight::looker(&world, bot).unwrap().eye;
    let mut pass = crate::hearing::Sound {
        at: ear + Vec3::X * 15.0, db: 98.0, maker: Some(player), callout: None, breach: false, near_miss: true,
    };
    super::heard(&mut world, bot, ear, &pass);
    assert_eq!(world.bots.mind(bot).unwrap().pressure_s, 0.0);
    for _ in 0..6 {
        pass.at = ear + Vec3::X;
        super::heard(&mut world, bot, ear, &pass);
        for _ in 0..16 { world.step(); }
        let p = world.people.get(bot).unwrap();
        assert!(!p.intent.trigger && p.intent.lean == 0.0);
        assert_eq!(p.intent.stance, Stance::Crouch);
    }
    assert_eq!(world.bots.mind(bot).unwrap().reaction, Reaction::Panic);
    for _ in 0..190 { world.step(); }
    let mind = world.bots.mind(bot).unwrap();
    assert_eq!(mind.pressure_s, 0.0);
    assert_ne!(mind.reaction, Reaction::Panic);
}

#[test]
fn treatment_uses_a_real_dressing_and_gets_the_pistol_back() {
    let (mut world, player, bot) = doorway(false);
    world.people.get_mut(player).unwrap().at.y = 3.0;
    let content = world.content.clone();
    let def = content.items().find_map(|(id, d)| {
        (d.medical()?.treatment == crate::content::items::Treatment::Dressing).then_some(id)
    }).unwrap();
    let dressing = world.items.insert(items::Item::new(def, items::Place::Ground(Vec3::ZERO)));
    assert!(items::stow(&content, &mut world.items, bot, dressing));
    let gun = items::in_hands(&world.items, bot).unwrap();
    crate::tasks::bind(&mut world, bot, gun, &[]);
    let p = world.people.get_mut(bot).unwrap();
    p.health.hp = 16.0;
    p.health.wounds.push(body::health::Wound { part: Part::ThighR, bleed_hp_s: 0.6, stopped: false });
    body::walk::place(&mut world);
    for _ in 0..540 {
        world.step();
        if world.people.get(bot).unwrap().health.worst().is_none() && crate::weapon::held_handgun(&world, bot) { break; }
    }
    assert!(world.people.get(bot).unwrap().health.worst().is_none());
    assert!(world.items.get(dressing).is_none_or(|d| d.left < 100.0));
    assert!(crate::weapon::held_handgun(&world, bot));
}

#[test]
fn search_follows_paint_not_a_hidden_person() {
    let (mut world, player, bot) = doorway(false);
    world.people.get_mut(player).unwrap().at.y = 3.0;
    let guard = world.people.get_mut(bot).unwrap();
    guard.at = Vec3::new(1.5, 1.0, 0.0);
    guard.facing = 0.0;
    guard.intent.aim = Vec2::new(5.0,1.0);
    body::walk::place(&mut world);
    let blood = world.content.materials.id("blood").unwrap();
    let paint = |world: &mut World, at: Vec2, stamp| {
        let still = world.physics.object_mut(voxphys::Owner::Still).unwrap();
        still.lay_coat(still.voxel_at(at.extend(-0.01)), blood, 0.01);
        world.bots.mark_blood(at, stamp);
    };
    paint(&mut world, Vec2::new(2.0,1.0), 0); // stale
    paint(&mut world, Vec2::new(-1.0,1.0), 1990); // through the wall
    world.steps = 2000;
    let mut observer = world.bots.mind(bot).unwrap().clone();
    world.sky = Some(crate::calendar::Weather { daylight: 1.0, ..crate::calendar::weather(&world) });
    super::trail::notice(&world, bot, &mut observer);
    assert!(observer.trail.is_none());
    paint(&mut world, Vec2::new(2.5,1.0), 1991);
    paint(&mut world, Vec2::new(3.0,1.0), 1992);
    paint(&mut world, Vec2::new(3.5,1.0), 1993);
    paint(&mut world, Vec2::new(3.0,1.4), 1994); // fresher crossing
    world.sky = Some(crate::calendar::Weather { daylight: 0.0, ..crate::calendar::weather(&world) });
    super::trail::notice(&world, bot, &mut observer);
    assert!(observer.trail.is_none());
    world.sky = Some(crate::calendar::Weather { daylight: 1.0, ..crate::calendar::weather(&world) });
    super::trail::notice(&world, bot, &mut observer);
    assert!(observer.trail.unwrap().at.x > 2.1);
    let mut searched = false;
    for _ in 0..190 {
        world.step();
        let mind = world.bots.mind(bot).unwrap();
        assert!(!mind.sees && !world.people.get(bot).unwrap().intent.trigger);
        searched |= matches!(mind.plan, super::Plan::LookAround { .. });
    }
    let mind = world.bots.mind(bot).unwrap();
    assert!(mind.trail.unwrap().heading.x > 0.9);
    assert!(searched && world.people.get(bot).unwrap().at.x > 3.5, "{mind:?}");
}

#[test]
fn an_empty_pistol_and_an_open_lane_allow_escape() {
    let (mut world, _, bot) = doorway(true);
    // On sentry duty rather than wandering away from the escape lane.
    let guard = &mut world.bots.minds[0].1;
    guard.holds = true;
    guard.posture = Posture::Guard { face: -Vec2::X };
    world.bots.shown = Some(super::Shown { centre: Vec2::ZERO, half: Vec2::splat(7.0) });
    let mut fled = false;
    for _ in 0..240 {
        world.step();
        assert!(!body::walk::in_matter(&world, bot));
        fled |= matches!(world.bots.mind(bot).unwrap().reaction, Reaction::Flight(_));
        if world.run.ended.is_some() { break; }
    }
    assert!(fled && status(&world, bot) == Status::Escaped, "fled={fled} at={:?} {:?}", world.people.get(bot).unwrap().at, world.bots.mind(bot));
    let at = world.people.get(bot).unwrap().at.truncate();
    assert!(!super::on_camera(&world, at));
    assert_eq!(super::hostiles_up(&world), (0,1));
    for _ in 0..120 {
        world.step();
        assert_eq!(status(&world, bot), Status::Escaped);
        assert!(!super::may_fire(&world, bot));
    }
}
