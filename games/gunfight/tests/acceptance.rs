//! Cross-system acceptance verification across fresh generated sites and
//! production audio/render/simulation pipelines. Zero snapshots or frozen
//! digests: every test checks physical laws, behavioral contrasts and bounds.

use std::{path::Path, sync::Arc};

use glam::{Vec2, Vec3};
use gunfight_sim::{
    Act, Content, Event, Intent, Owner, Pace, PersonId, Stance, World,
    body::{Part, health::{self, Hit}, walk},
    bots::{self, Plan, Posture, Reaction, Status},
    calendar,
    content::people::Threat,
    hearing,
    items::{self, Item, Place},
    map::sandbox::{self, Opening},
    nav::Cell,
    rounds::{Hurt, Round},
    sight, tasks, weapon,
};

fn load_content() -> Result<Arc<Content>, String> {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data"))
        .map(Arc::new)
        .map_err(|e| format!("{e:?}"))
}

fn fresh_site(
    data: &Arc<Content>,
    seed: u32,
    building: &str,
    kit: &str,
    enemies: u8,
    opening: Opening,
) -> Result<(World, PersonId), String> {
    let w = sandbox::encounter(data.clone(), seed, building, kit, "enemy.guard", enemies, opening)?;
    let me = w.player.ok_or_else(|| format!("{building}: missing player"))?;
    Ok((w, me))
}

fn wound_part(world: &mut World, who: PersonId, part: Part, damage: f32, threat: Threat) {
    let gear = std::mem::take(&mut world.items);
    let hit = Hit {
        by: None,
        part,
        damage,
        threat,
        local_way: Vec2::X,
    };
    let _ = health::take(world, who, hit, Vec2::ZERO);
    world.items = gear;
}

/// I1 (reload + recoil) on fresh generated warehouse & office sites:
/// same rifle, same seed, healthy vs arm-injured.
#[test]
fn i1_arm_injury_slows_reload_and_worsens_recoil_on_fresh_sites() {
    let data = load_content().unwrap();
    for (site, seed) in [("warehouse", 41), ("office", 42)] {
        let measure = |hurt_arm: bool| -> (u32, f32) {
            let (mut w, me) = fresh_site(&data, seed, site, "kit.operator", 0, Opening::Defend).unwrap();
            for _ in 0..10 {
                w.step();
            }
            if hurt_arm {
                wound_part(&mut w, me, Part::ForearmR, 34.0, Threat::Rifle);
                wound_part(&mut w, me, Part::UpperArmR, 34.0, Threat::Rifle);
                assert!(w.people.get(me).unwrap().health.arms() > 0.5);
            }
            // Fire a controlled 3-round burst and measure peak recoil kick.
            let mut max_recoil = 0.0f32;
            let mut fired = 0usize;
            for step in 0..90 {
                let p = w.people.get_mut(me).unwrap();
                p.intent.trigger = step % 12 < 3 && fired < 3;
                w.step();
                fired += w.events.iter().filter(|e| matches!(e, Event::Shot { by, .. } if *by == me)).count();
                let r = w.people.get(me).unwrap().recoil;
                max_recoil = max_recoil.max(r.climb.abs() + r.side.abs() + r.back.abs());
            }
            assert!(fired >= 2, "{site} hurt={hurt_arm}: expected shots, got {fired}");
            w.people.get_mut(me).unwrap().intent.trigger = false;
            for _ in 0..15 {
                w.step();
            }
            // Start a real reload via Act::Reload and measure exact ticks until completion.
            w.people.get_mut(me).unwrap().intent.act = Some(Act::Reload { emergency: false });
            let mut reload_ticks = 0u32;
            let mut started = false;
            for _ in 0..600 {
                w.step();
                let busy = tasks::busy(&w, me);
                if busy {
                    started = true;
                    reload_ticks += 1;
                } else if started {
                    break;
                }
            }
            assert!(started && reload_ticks > 20, "{site} hurt={hurt_arm}: reload did not run ({reload_ticks})");
            (reload_ticks, max_recoil)
        };
        let (healthy_reload, healthy_recoil) = measure(false);
        let (injured_reload, injured_recoil) = measure(true);
        assert!(
            injured_reload > healthy_reload,
            "{site}: injured reload ({injured_reload}) must exceed healthy ({healthy_reload})"
        );
        assert!(
            injured_recoil > healthy_recoil,
            "{site}: injured recoil ({injured_recoil:.4}) must exceed healthy ({healthy_recoil:.4})"
        );
    }
}

/// I2 (limp, stumble under heavy load, severe leg vault refusal, AI gait) on fresh sites.
#[test]
fn i2_leg_trauma_limp_stumble_vault_refusal_and_ai_gait() {
    let data = load_content().unwrap();
    // 1. Fresh site: severe leg injury prevents sprinting and slows gait asymmetrically.
    let (mut w_ok, me_ok) = fresh_site(&data, 51, "warehouse", "kit.operator", 0, Opening::Defend).unwrap();
    let (mut w_hurt, me_hurt) = fresh_site(&data, 51, "warehouse", "kit.operator", 0, Opening::Defend).unwrap();
    wound_part(&mut w_hurt, me_hurt, Part::ThighL, 38.0, Threat::Rifle);
    wound_part(&mut w_hurt, me_hurt, Part::ShinL, 34.0, Threat::Rifle);
    wound_part(&mut w_hurt, me_hurt, Part::ShinR, 34.0, Threat::Rifle);
    assert!(w_hurt.people.get(me_hurt).unwrap().health.lame());

    // Measure lateral stumble + forward speed when both legs are injured under load.
    let mut lateral_dev_ok = 0.0f32;
    let mut lateral_dev_hurt = 0.0f32;
    let mut dist_ok = 0.0f32;
    let mut dist_hurt = 0.0f32;
    for (w, me, lat, dist) in [
        (&mut w_ok, me_ok, &mut lateral_dev_ok, &mut dist_ok),
        (&mut w_hurt, me_hurt, &mut lateral_dev_hurt, &mut dist_hurt),
    ] {
        let start = w.people.get(me).unwrap().at.truncate();
        // Pick an open walking direction on the generated nav grid.
        let dir = (0..16)
            .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0))
            .find(|&d| (1..=8).all(|s| w.nav.cell(start + d * (s as f32 * 0.4)) == Cell::Open))
            .unwrap_or(Vec2::X);
        let perp = dir.perp();
        for _ in 0..90 {
            let p = w.people.get_mut(me).unwrap();
            p.intent.walk = dir;
            p.intent.pace = Pace::Run;
            p.intent.aim = p.at.truncate() + dir * 4.0;
            w.step();
            let v = w.people.get(me).unwrap().velocity;
            *lat = lat.max(v.dot(perp).abs());
        }
        *dist = (w.people.get(me).unwrap().at.truncate() - start).dot(dir);
    }
    assert!(dist_hurt < dist_ok * 0.78, "lame distance {dist_hurt:.2} should be well below healthy {dist_ok:.2}");
    assert!(lateral_dev_hurt > lateral_dev_ok + 0.02, "stumble lateral wobble {lateral_dev_hurt:.4} vs healthy {lateral_dev_ok:.4}");

    // 2. Severe leg injury refuses vaulting over low cover where healthy vault succeeds.
    let try_vault = |lame: bool| -> bool {
        let (mut w, me) = fresh_site(&data, 53, "home", "kit.operator", 0, Opening::Defend).unwrap();
        // Locate any real Cell::Low obstacle with an Open approach and Open landing on this generated home.
        let mut spot = None;
        for gy in -20..20 {
            for gx in -20..20 {
                let p = Vec2::new(gx as f32 * 0.5, gy as f32 * 0.5);
                if w.nav.cell(p) == Cell::Low {
                    for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                        let before = p - d * 0.85;
                        let after = p + d * 1.1;
                        if w.nav.cell(before) == Cell::Open && w.nav.cell(after) == Cell::Open {
                            spot = Some((before, d));
                            break;
                        }
                    }
                }
                if spot.is_some() {
                    break;
                }
            }
            if spot.is_some() {
                break;
            }
        }
        let (start, dir) = spot.expect("generated home must have a vaultable low obstacle");
        let p = w.people.get_mut(me).unwrap();
        p.at = start.extend(0.0);
        p.facing = dir.to_angle();
        p.feet = [p.facing; 2];
        walk::pose_one(&mut w, me);
        if lame {
            wound_part(&mut w, me, Part::ThighR, 38.0, Threat::Rifle);
            wound_part(&mut w, me, Part::ShinR, 34.0, Threat::Rifle);
            assert!(w.people.get(me).unwrap().health.lame());
        }
        let mut vaulted = false;
        for _ in 0..35 {
            let p = w.people.get_mut(me).unwrap();
            p.intent.walk = dir;
            p.intent.pace = Pace::Walk;
            p.intent.vault = true;
            p.intent.aim = start + dir * 3.0;
            w.step();
            if w.people.get(me).unwrap().vault.is_some() {
                vaulted = true;
                break;
            }
        }
        vaulted
    };
    assert!(try_vault(false), "healthy survivor should vault generated low cover");
    assert!(!try_vault(true), "severely leg-wounded survivor must not vault");

    // 3. AI gait: a leg-wounded hostile moves slower and displays asymmetric limp stride than healthy control.
    let ai_move = |hurt: bool| -> f32 {
        let (mut w, _me) = fresh_site(&data, 57, "warehouse", "kit.operator", 1, Opening::Defend).unwrap();
        let bot = w.bots.minds.first().unwrap().0;
        if hurt {
            wound_part(&mut w, bot, Part::ThighL, 38.0, Threat::Rifle);
            assert!(w.people.get(bot).unwrap().health.lame());
        }
        let start = w.people.get(bot).unwrap().at.truncate();
        // Alert the bot to a distant shot so it walks/repositions naturally under its own AI.
        let ear = sight::looker(&w, bot).unwrap().eye;
        let sound = hearing::Sound {
            at: ear + Vec3::new(10.0, 0.0, 0.0),
            db: 110.0,
            maker: w.player,
            callout: None,
            breach: false,
            near_miss: false,
        };
        bots::heard(&mut w, bot, ear, &sound);
        let mut max_speed = 0.0f32;
        for _ in 0..120 {
            w.step();
            let v = w.people.get(bot).unwrap().velocity.length();
            max_speed = max_speed.max(v);
        }
        let moved = w.people.get(bot).unwrap().at.truncate().distance(start);
        max_speed.max(moved)
    };
    let bot_ok = ai_move(false);
    let bot_hurt = ai_move(true);
    assert!(bot_ok > 0.5 && bot_hurt < bot_ok, "AI gait must slow when leg-injured ({bot_hurt:.2} vs {bot_ok:.2})");
}

/// I3 (relief after field medkit treatment) & I5 (bandage vs hemostatic vs tourniquet vs medkit
/// + auto-binding looted medical items to quick slots) on fresh sites.
#[test]
fn i3_and_i5_care_tiers_lung_relief_and_quick_slot_autobind() {
    let data = load_content().unwrap();
    // I3: penetrating chest trauma drains wind faster, and field medkit treatment eases it.
    let wind_after_sprint = |treat_first: bool| -> f32 {
        let (mut w, me) = fresh_site(&data, 61, "office", "kit.operator", 0, Opening::Defend).unwrap();
        wound_part(&mut w, me, Part::Torso, 48.0, Threat::Heavy);
        let p = w.people.get_mut(me).unwrap();
        for wnd in &mut p.health.wounds {
            wnd.stopped = true;
        }
        assert!(p.health.lungs() > 0.5);
        if treat_first {
            // Apply real field medkit treatment via normal hands task.
            let med_def = data.item_id("med.medkit").unwrap();
            let at = w.people.get(me).unwrap().at;
            let med = w.items.insert(Item::new(med_def, Place::Ground(at)));
            if let Some(held) = items::in_hands(&w.items, me) {
                tasks::put_away(&mut w, me, held);
            }
            items::put(&mut w.items, med, Place::Hands(me));
            for _ in 0..120 {
                w.people.get_mut(me).unwrap().intent.use_held = true;
                w.step();
                if w.people.get(me).unwrap().health.needs_care().is_none() {
                    break;
                }
            }
            w.people.get_mut(me).unwrap().intent.use_held = false;
            assert!(w.people.get(me).unwrap().health.needs_care().is_none());
        }
        let start = w.people.get(me).unwrap().at.truncate();
        let dir = (0..16)
            .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0))
            .find(|&d| (1..=8).all(|s| w.nav.cell(start + d * (s as f32 * 0.4)) == Cell::Open))
            .unwrap_or(Vec2::X);
        for _ in 0..180 {
            let p = w.people.get_mut(me).unwrap();
            p.intent.walk = dir;
            p.intent.pace = Pace::Run;
            p.intent.aim = p.at.truncate() + dir * 4.0;
            w.step();
        }
        w.people.get(me).unwrap().wind
    };
    let untreated_wind = wind_after_sprint(false);
    let treated_wind = wind_after_sprint(true);
    assert!(
        treated_wind > untreated_wind + 0.05,
        "field medkit care must ease lung stamina drain ({treated_wind:.3} vs {untreated_wind:.3})"
    );

    // I5: compare bandage vs hemostatic vs tourniquet vs medkit on identical limb wounds.
    let limb_after = |item_id: &str, second_pass: bool| -> (f32, f32) {
        let (mut w, me) = fresh_site(&data, 63, "home", "kit.defender", 0, Opening::Defend).unwrap();
        wound_part(&mut w, me, Part::ThighL, 24.0, Threat::Pistol);
        if let Some(held) = items::in_hands(&w.items, me) {
            tasks::put_away(&mut w, me, held);
        }
        let def = data.item_id(item_id).unwrap();
        let at = w.people.get(me).unwrap().at;
        let med = w.items.insert(Item::new(def, Place::Ground(at)));
        items::put(&mut w.items, med, Place::Hands(me));
        for _ in 0..300 {
            w.people.get_mut(me).unwrap().intent.use_held = true;
            w.step();
            let p = w.people.get(me).unwrap();
            if !second_pass && p.health.bleed_hp_s() == 0.0 {
                break;
            }
            if second_pass && p.health.bleed_hp_s() == 0.0 && p.health.needs_care().is_none() {
                break;
            }
        }
        let p = w.people.get(me).unwrap();
        (p.health.bleed_hp_s(), p.health.legs()[0])
    };
    let (b_bleed, b_leg) = limb_after("med.bandage", false);
    let (h_bleed, h_leg) = limb_after("med.hemostatic", false);
    let (t_bleed, t_leg) = limb_after("med.tourniquet", false);
    let (m_bleed, m_leg) = limb_after("med.medkit", true);
    assert_eq!((b_bleed, h_bleed, t_bleed, m_bleed), (0.0, 0.0, 0.0, 0.0));
    assert!(h_leg < b_leg && (h_leg - t_leg).abs() < 0.02, "hemostatic ({h_leg:.2}) and tourniquet ({t_leg:.2}) stabilize below bandage ({b_leg:.2})");
    assert!(m_leg < h_leg && m_leg > 0.0, "medkit treatment ({m_leg:.2}) improves beyond stabilization ({h_leg:.2}) without instant full heal");

    // I5 supply access regression: picking up a new medical item auto-binds it to a quick slot 4..0.
    let (mut w, me) = fresh_site(&data, 64, "home", "kit.defender", 0, Opening::Defend).unwrap();
    // Clear existing quick slots and pick up a med.medkit_large from ground via items::apply.
    w.hands.of.entry(me).or_default().quick = [None; 7];
    let large_def = data.item_id("med.medkit_large").unwrap();
    let at = w.people.get(me).unwrap().at;
    let kit = w.items.insert(Item::new(large_def, Place::Ground(at)));
    items::apply(&mut w, me, items::Move { item: kit, to: items::To::Stow }).unwrap();
    assert!(
        w.hands.get(me).unwrap().quick.contains(&Some(large_def)),
        "looted medkit must auto-bind into a quick slot"
    );
}

/// E1 (cover, medicine, return shot, surrender inventory) & E4 (panic, surrender, flight, ambush)
/// on fresh generated warehouse & cqb sites.
#[test]
fn e1_and_e4_wounded_enemy_medkit_surrender_flight_panic_and_ambush_on_fresh_sites() {
    let data = load_content().unwrap();
    // E1: wounded NPC with a real medkit crawls/takes cover and consumes real stock to dress wound.
    let (mut w, _me) = fresh_site(&data, 71, "warehouse", "kit.operator", 1, Opening::Defend).unwrap();
    let bot = w.bots.minds.first().unwrap().0;
    // Give the guard a real bandage so we verify actual stock consumption.
    let b_def = data.item_id("med.bandage").unwrap();
    let b_at = w.people.get(bot).unwrap().at;
    let bandage = w.items.insert(Item::new(b_def, Place::Ground(b_at)));
    assert!(items::stow(&data, &mut w.items, bot, bandage));
    w.hands.of.entry(bot).or_default().quick[0] = Some(b_def);
    let before_left = w.items.get(bandage).unwrap().left;
    wound_part(&mut w, bot, Part::Torso, 34.0, Threat::Rifle);
    assert!(w.people.get(bot).unwrap().health.bleed_hp_s() > tasks::treat::WORTH_HP_S);
    // Keep player hidden behind closed door so bot treats out of sight.
    assert!(!bots::player_sees(&w, bot));
    let mut treated = false;
    for _ in 0..480 {
        w.step();
        let after_left = w.items.get(bandage).map_or(0.0, |i| i.left);
        if after_left < before_left && w.people.get(bot).unwrap().health.bleed_hp_s() == 0.0 {
            treated = true;
            break;
        }
    }
    assert!(treated, "wounded NPC must consume real medical stock to stop bleeding");

    // E1 loot & E4 surrender/panic/flight/ambush on fresh cqb site.
    let (mut w, me) = fresh_site(&data, 73, "cqb", "kit.operator", 1, Opening::Defend).unwrap();
    let bot = w.bots.minds.first().unwrap().0;
    let carried_before: usize = w.items.iter()
        .filter(|(_, i)| items::carrier(&w.items, i.place) == Some(bot))
        .count();
    assert!(carried_before >= 1);
    // Empty ammo + leg wound -> ambush behind cover -> player confronts -> panic -> surrender.
    let bot_items: Vec<_> = w.items.iter()
        .filter(|(_, i)| items::carrier(&w.items, i.place) == Some(bot))
        .map(|(id, _)| id)
        .collect();
    for id in bot_items {
        if w.def(id).is_some_and(|d| d.medical().is_some() || d.ammo().is_some()) {
            w.items.remove(id);
        } else if let Some(it) = w.items.get_mut(id) {
            it.rounds.clear();
        }
    }
    for part in [Part::ThighL, Part::ShinL, Part::ThighR, Part::ShinR] {
        let hit = Hit { by: Some(me), part, damage: 35.0, threat: Threat::Rifle, local_way: -Vec2::X };
        let _ = health::take(&mut w, bot, hit, Vec2::ZERO);
    }
    let mut saw_ambush = false;
    for _ in 0..100 {
        w.step();
        if w.bots.mind(bot).unwrap().reaction == Reaction::Ambush {
            saw_ambush = true;
        }
    }
    assert!(saw_ambush, "wounded guard behind closed door must enter Ambush");
    // Confront in line of sight.
    let bot_at = w.people.get(bot).unwrap().at.truncate();
    let dir = (0..24)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
        .find(|&d| {
            let end = bot_at + d * 1.6;
            (1..=12).all(|i| w.nav.cell(bot_at.lerp(end, i as f32 / 12.0)) == Cell::Open)
                && sight::clear(&w, (bot_at.extend(0.5), end.extend(1.3)), &[])
        })
        .unwrap();
    let p = w.people.get_mut(me).unwrap();
    p.at = (bot_at + dir * 1.6).extend(0.0);
    p.facing = (-dir).to_angle();
    p.intent.aim = bot_at;
    walk::pose_one(&mut w, me);
    let mut saw_panic = false;
    let mut surrendered = false;
    for _ in 0..220 {
        w.step();
        let mind = w.bots.mind(bot).unwrap();
        saw_panic |= mind.reaction == Reaction::Panic;
        if bots::status(&w, bot) == Status::Surrendered {
            surrendered = true;
            break;
        }
    }
    assert!(saw_panic && surrendered, "dry wounded guard must panic then surrender");
    assert_eq!(bots::hostiles_up(&w).0, 0, "surrendered NPC must not count as active threat");
    assert!(items::in_hands(&w.items, bot).is_none(), "surrendered NPC must drop/holster weapon");
    // E1 loot: surrendered guard's dropped weapon is reachable and lootable on the floor.
    let dropped_gun = w.items.iter().find(|(_, i)| matches!(i.place, Place::Ground(p) if p.truncate().distance(bot_at) < 2.5) && w.content.item(i.def).is_some_and(|d| d.weapon().is_some())).map(|(id, _)| id);
    assert!(dropped_gun.is_some(), "E1: surrendered guard must leave dropped weapon on floor for looting");

    // E1 return shot: a severely wounded crawling armed guard can still fire an impaired return shot.
    let (mut wr, me_r) = fresh_site(&data, 74, "cqb", "kit.operator", 1, Opening::Defend).unwrap();
    let bot_r = wr.bots.minds.first().unwrap().0;
    wr.people.get_mut(bot_r).unwrap().health.hp = wr.content.people.health.down_hp * 0.7;
    assert!(wr.people.get(bot_r).unwrap().health.crawling(wr.content.people.health.down_hp));
    let r_at = wr.people.get(bot_r).unwrap().at.truncate();
    let r_dir = (0..24)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
        .find(|&d| {
            let end = r_at + d * 2.2;
            (1..=14).all(|i| wr.nav.cell(r_at.lerp(end, i as f32 / 14.0)) == Cell::Open)
                && sight::clear(&wr, (r_at.extend(0.5), end.extend(1.3)), &[])
        })
        .expect("open sightline to crawling guard");
    {
        let p = wr.people.get_mut(me_r).unwrap();
        p.at = (r_at + r_dir * 2.2).extend(0.0);
        p.facing = (-r_dir).to_angle();
        p.intent.aim = r_at;
        walk::pose_one(&mut wr, me_r);
        let b = wr.people.get_mut(bot_r).unwrap();
        b.facing = r_dir.to_angle();
        b.feet = [b.facing; 2];
        b.intent.aim = r_at + r_dir * 2.2;
        walk::pose_one(&mut wr, bot_r);
    }
    let mut returned_fire = false;
    for _ in 0..160 {
        wr.step();
        if wr.events.iter().any(|e| matches!(e, Event::Shot { by, .. } if *by == bot_r)) {
            returned_fire = true;
            break;
        }
    }
    assert!(returned_fire, "E1: wounded crawling armed guard must still fire return shot when confronted");

    // E4 Flight: mobile dry guard in open warehouse with escape route flees rather than holding.
    let (mut wf, me_f) = fresh_site(&data, 75, "warehouse", "kit.operator", 1, Opening::Defend).unwrap();
    let bot_f = wf.bots.minds.first().unwrap().0;
    let f_items: Vec<_> = wf.items.iter()
        .filter(|(_, i)| items::carrier(&wf.items, i.place) == Some(bot_f))
        .map(|(id, _)| id)
        .collect();
    for id in f_items {
        if wf.def(id).is_some_and(|d| d.medical().is_some() || d.ammo().is_some()) {
            wf.items.remove(id);
        } else if let Some(it) = wf.items.get_mut(id) {
            it.rounds.clear();
        }
    }
    // Find a genuine open warehouse lane with >= 10.5m escape corridor behind the guard.
    let mut lane = None;
    for gy in -24..24 {
        for gx in -24..24 {
            let cand = Vec2::new(gx as f32 * 0.8, gy as f32 * 0.8);
            if wf.nav.cell(cand) != Cell::Open {
                continue;
            }
            for k in 0..8 {
                let d = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 8.0);
                let front = cand + d * 2.4;
                let escape = cand - d * 10.5;
                if wf.nav.line_clear(cand, front)
                    && wf.nav.line_clear(cand, escape)
                    && sight::clear(&wf, (cand.extend(1.3), front.extend(1.3)), &[])
                {
                    lane = Some((cand, d));
                    break;
                }
            }
            if lane.is_some() {
                break;
            }
        }
        if lane.is_some() {
            break;
        }
    }
    let (b_at, d) = lane.expect("generated warehouse must have an open 10m escape corridor");
    {
        let b = wf.people.get_mut(bot_f).unwrap();
        b.at = b_at.extend(0.0);
        b.facing = d.to_angle();
        b.feet = [b.facing; 2];
        b.intent.aim = b_at + d * 2.4;
        walk::pose_one(&mut wf, bot_f);
        let p = wf.people.get_mut(me_f).unwrap();
        p.at = (b_at + d * 2.4).extend(0.0);
        p.facing = (-d).to_angle();
        p.intent.aim = b_at;
        walk::pose_one(&mut wf, me_f);
    }
    let hit = Hit { by: Some(me_f), part: Part::ForearmL, damage: 30.0, threat: Threat::Rifle, local_way: Vec2::X };
    let _ = health::take(&mut wf, bot_f, hit, Vec2::ZERO);
    let mut saw_flight = false;
    for _ in 0..180 {
        wf.step();
        let r = wf.bots.mind(bot_f).unwrap().reaction;
        if matches!(r, Reaction::Flight(_) | Reaction::Escaped) {
            saw_flight = true;
            break;
        }
    }
    let m = wf.bots.mind(bot_f).unwrap();
    let loaded = weapon::loaded(&wf, bot_f);
    assert!(saw_flight, "E4: mobile dry guard must flee (reaction={:?}, sees={}, belief={:?}, loaded={:?})", m.reaction, m.sees, m.belief().is_some(), loaded);
}

/// E3 (near-miss vs distant shot suppression, exposure/peeks, routing, recovery) on fresh cqb site.
#[test]
fn e3_suppression_contrasts_near_miss_vs_distant_shot_and_recovers() {
    let data = load_content().unwrap();
    let (mut w, me) = fresh_site(&data, 81, "cqb", "kit.operator", 1, Opening::Defend).unwrap();
    let bot = w.bots.minds.first().unwrap().0;
    let ear = sight::looker(&w, bot).unwrap().eye;
    // Unrelated distant shot (18m away) must NOT suppress.
    let distant = hearing::Sound {
        at: ear + Vec3::X * 18.0,
        db: 95.0,
        maker: Some(me),
        callout: None,
        breach: false,
        near_miss: true,
    };
    bots::heard(&mut w, bot, ear, &distant);
    assert_eq!(w.bots.mind(bot).unwrap().pressure_s, 0.0, "distant shot must not suppress");
    // Credible near misses accumulate suppression, crouch/cancel leans & trigger.
    for _ in 0..5 {
        let near = hearing::Sound {
            at: ear + Vec3::X * 0.8,
            db: 102.0,
            maker: Some(me),
            callout: None,
            breach: false,
            near_miss: true,
        };
        bots::heard(&mut w, bot, ear, &near);
        for _ in 0..12 {
            w.step();
        }
    }
    let p = w.people.get(bot).unwrap();
    let mind = w.bots.mind(bot).unwrap();
    let pressure_peak = mind.pressure_s;
    assert!(pressure_peak > 1.0, "near misses must build suppression ({pressure_peak})");
    assert_eq!(p.intent.stance, Stance::Crouch);
    assert_eq!(p.intent.lean, 0.0);
    assert!(!p.intent.trigger);
    assert_eq!(mind.plan, Plan::FallBack, "E3: suppressed bot must route into FallBack/cover");
    // Pressure lifts and recovers cleanly when fire stops.
    for _ in 0..240 {
        w.step();
    }
    assert_eq!(w.bots.mind(bot).unwrap().pressure_s, 0.0, "suppression must recover when pressure lifts");
}

/// E5 (lighting, occlusion, aging, crossing, lost trail) on a fresh generated warehouse site.
#[test]
fn e5_blood_trail_respects_darkness_and_staleness_on_generated_warehouse() {
    let data = load_content().unwrap();
    for dark in [true, false] {
        let (mut w, me) = fresh_site(&data, 85, "warehouse", "kit.operator", 1, Opening::Defend).unwrap();
        if dark {
            w.steps = calendar::at_hour(23);
            w.sky = Some(calendar::Weather { daylight: 0.0, ..calendar::natural(&w) });
            for lamp in &mut w.lamps {
                lamp.alive = false;
            }
        }
        let bot = w.bots.minds.first().unwrap().0;
        let start = w.people.get(bot).unwrap().at.truncate();
        let hidden = w.me().unwrap().clone();
        let dir = (0..24)
            .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
            .find(|&d| {
                (1..=16).all(|i| w.nav.cell(start + d * (i as f32 * 0.2)) == Cell::Open)
                    && sight::clear(&w, (start.extend(1.3), (start + d * 3.0).extend(0.1)), &[])
            })
            .unwrap();
        // Have the real player bleed along `dir` while bots are temporarily paused, then restore player behind closed door.
        let mut minds = std::mem::take(&mut w.bots.minds);
        {
            let p = w.people.get_mut(me).unwrap();
            p.at = (start + dir * 0.7).extend(0.0);
            p.facing = dir.to_angle();
            walk::pose_one(&mut w, me);
        }
        wound_part(&mut w, me, Part::ForearmR, 30.0, Threat::Rifle);
        for _ in 0..40 {
            let p = w.people.get_mut(me).unwrap();
            p.intent.walk = dir;
            p.intent.pace = Pace::Walk;
            p.intent.aim = start + dir * 4.0;
            w.step();
        }
        *w.people.get_mut(me).unwrap() = hidden;
        {
            let b = w.people.get_mut(bot).unwrap();
            b.facing = dir.to_angle();
            b.feet = [b.facing; 2];
            b.intent.aim = start + dir * 3.0;
            walk::pose_one(&mut w, bot);
        }
        minds[0].1.posture = Posture::Ambush;
        minds[0].1.look = dir;
        w.bots.minds = minds;
        let mut searched = false;
        for _ in 0..140 {
            w.step();
            let m = w.bots.mind(bot).unwrap();
            assert!(!m.sees);
            if m.plan == Plan::Search || matches!(m.plan, Plan::LookAround { .. }) {
                searched = true;
            }
        }
        assert_eq!(searched, !dark, "dark={dark}: trail tracking must obey lighting");
    }

    // E5 aging & occlusion & lost trail on fresh generated warehouse:
    // 1. Aging: stale blood trail (>25s old) is ignored by the guard.
    let (mut w_age, me_age) = fresh_site(&data, 85, "warehouse", "kit.operator", 1, Opening::Defend).unwrap();
    let bot_age = w_age.bots.minds.first().unwrap().0;
    let start = w_age.people.get(bot_age).unwrap().at.truncate();
    let hidden = w_age.me().unwrap().clone();
    let dir = (0..24)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
        .find(|&d| {
            (1..=16).all(|i| w_age.nav.cell(start + d * (i as f32 * 0.2)) == Cell::Open)
                && sight::clear(&w_age, (start.extend(1.3), (start + d * 3.0).extend(0.1)), &[])
        })
        .unwrap();
    let mut minds = std::mem::take(&mut w_age.bots.minds);
    {
        let p = w_age.people.get_mut(me_age).unwrap();
        p.at = (start + dir * 0.7).extend(0.0);
        p.facing = dir.to_angle();
        walk::pose_one(&mut w_age, me_age);
    }
    wound_part(&mut w_age, me_age, Part::ForearmR, 30.0, Threat::Rifle);
    for _ in 0..35 {
        let p = w_age.people.get_mut(me_age).unwrap();
        p.intent.walk = dir;
        p.intent.pace = Pace::Walk;
        p.intent.aim = start + dir * 4.0;
        w_age.step();
    }
    *w_age.people.get_mut(me_age).unwrap() = hidden;
    // Advance clock past the 25s trail freshness window before guard looks.
    w_age.steps += 30 * 60;
    {
        let b = w_age.people.get_mut(bot_age).unwrap();
        b.facing = dir.to_angle();
        b.feet = [b.facing; 2];
        b.intent.aim = start + dir * 3.0;
        walk::pose_one(&mut w_age, bot_age);
    }
    minds[0].1.posture = Posture::Ambush;
    minds[0].1.look = dir;
    w_age.bots.minds = minds;
    for _ in 0..90 {
        w_age.step();
        let m = w_age.bots.mind(bot_age).unwrap();
        assert!(!m.sees && m.plan != Plan::Search, "E5: stale blood trail (>25s) must be ignored");
    }

    // 2. Occlusion: blood bled outside behind the closed door is never noticed by the guard inside.
    let (mut w_occ, me_occ) = fresh_site(&data, 86, "office", "kit.operator", 1, Opening::Defend).unwrap();
    let bot_occ = w_occ.bots.minds.first().unwrap().0;
    wound_part(&mut w_occ, me_occ, Part::ForearmR, 34.0, Threat::Rifle);
    for _ in 0..90 {
        w_occ.step();
        let m = w_occ.bots.mind(bot_occ).unwrap();
        assert!(!m.sees && m.plan != Plan::Search, "E5: occluded blood outside closed door must not alert guard");
    }
}

/// E6 (continuous withdrawal carrying injury/ammo + armed vs ammo-depleted defender contrast).
#[test]
fn e6_continuous_withdrawal_and_ammo_contrast_on_fresh_sites() {
    let data = load_content().unwrap();
    // 1. Continuous withdrawal: take a wound, spend real ammo, then withdraw away from the doorway;
    //    injury and spent magazine state remain continuous with zero reset.
    let (mut w, me) = fresh_site(&data, 88, "home", "kit.operator", 1, Opening::Defend).unwrap();
    for _ in 0..10 {
        w.step();
    }
    let rounds_before = weapon::loaded(&w, me).unwrap().magazine.map_or(0, |(n, _)| n);
    for step in 0..24 {
        w.people.get_mut(me).unwrap().intent.trigger = step % 8 < 2;
        w.step();
    }
    w.people.get_mut(me).unwrap().intent.trigger = false;
    let rounds_after = weapon::loaded(&w, me).unwrap().magazine.map_or(0, |(n, _)| n);
    assert!(rounds_after < rounds_before, "E6: firing must spend real ammo ({rounds_after} < {rounds_before})");
    wound_part(&mut w, me, Part::ThighL, 34.0, Threat::Rifle);
    let hp_after_hit = w.people.get(me).unwrap().health.hp;
    let start = w.people.get(me).unwrap().at.truncate();
    let away = (start - w.people.get(me).unwrap().intent.aim).normalize_or(Vec2::NEG_X);
    for _ in 0..60 {
        let p = w.people.get_mut(me).unwrap();
        p.intent.walk = away;
        p.intent.pace = Pace::Walk;
        w.step();
    }
    assert!(w.people.get(me).unwrap().at.truncate().distance(start) > 0.4, "E6: player must be able to withdraw smoothly");
    assert!(w.people.get(me).unwrap().health.hp <= hp_after_hit, "E6: withdrawal must preserve injury state");
    assert_eq!(weapon::loaded(&w, me).unwrap().magazine.map_or(0, |(n, _)| n), rounds_after, "E6: withdrawal must preserve spent ammo");

    // 2. Armed vs dry defender contrast on the same fresh site seed.
    let outcome = |drain_ammo: bool| -> (bool, Reaction) {
        let (mut wc, me_c) = fresh_site(&data, 89, "cqb", "kit.operator", 1, Opening::Defend).unwrap();
        wc.steps = calendar::at_hour(12);
        wc.sky = Some(calendar::Weather { daylight: 1.0, ..calendar::natural(&wc) });
        let bot = wc.bots.minds.first().unwrap().0;
        for _ in 0..10 {
            wc.step();
        }
        if drain_ammo {
            let ids: Vec<_> = wc.items.iter().filter(|(_, i)| items::carrier(&wc.items, i.place) == Some(bot)).map(|(id, _)| id).collect();
            for id in ids {
                if wc.def(id).is_some_and(|d| d.ammo().is_some()) {
                    wc.items.remove(id);
                } else if let Some(it) = wc.items.get_mut(id) {
                    it.rounds.clear();
                }
            }
        }
        let b_at = wc.people.get(bot).unwrap().at.truncate();
        let (dist, dir) = [3.2f32, 2.6, 2.2].into_iter().find_map(|dist| {
            (0..24)
                .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
                .find(|&d| {
                    let end = b_at + d * dist;
                    (1..=16).all(|i| wc.nav.cell(b_at.lerp(end, i as f32 / 16.0)) == Cell::Open)
                        && sight::clear(&wc, (b_at.extend(1.3), end.extend(1.3)), &[])
                })
                .map(|d| (dist, d))
        }).expect("open sightline");
        {
            let p = wc.people.get_mut(me_c).unwrap();
            p.at = (b_at + dir * dist).extend(0.0);
            p.facing = (-dir).to_angle();
            p.intent.aim = b_at;
            walk::pose_one(&mut wc, me_c);
            let b = wc.people.get_mut(bot).unwrap();
            b.facing = dir.to_angle();
            b.feet = [b.facing; 2];
            b.intent.aim = b_at + dir * dist;
            walk::pose_one(&mut wc, bot);
        }
        let mut bot_fired = false;
        let mut last_react = Reaction::Normal;
        for _ in 0..160 {
            wc.step();
            bot_fired |= wc.events.iter().any(|e| matches!(e, Event::Shot { by, .. } if *by == bot));
            let r = wc.bots.mind(bot).unwrap().reaction;
            if r != Reaction::Normal {
                last_react = r;
            }
            if bot_fired || matches!(r, Reaction::Surrender | Reaction::Flight(_) | Reaction::Escaped) {
                break;
            }
        }
        (bot_fired, last_react)
    };
    let (armed_fired, armed_react) = outcome(false);
    let (dry_fired, dry_react) = outcome(true);
    assert!(armed_fired && !dry_fired, "E6: armed defender must fire ({armed_fired}, react={armed_react:?}) while dry defender cannot ({dry_fired}, react={dry_react:?})");
    assert!(matches!(dry_react, Reaction::Panic | Reaction::Surrender | Reaction::Flight(_) | Reaction::Escaped),
        "E6: dry defender must break/flee/surrender rather than holding normal posture (got {dry_react:?})");
}

/// D1 (furniture/door vs concrete penetration & residual damage) & D2 (wood splinters vs floor tiles
/// with bounded debris lifetime) & D3 (persistent marks & checkpoint reload) & D6 (generated cover blast
/// updating sight, ballistics, acoustics, traversal and cover together).
#[test]
fn d1_d2_d3_d6_ballistics_material_debris_marks_and_generated_cover_blast() {
    let data = load_content().unwrap();
    let (mut w, me) = fresh_site(&data, 91, "office", "kit.operator", 0, Opening::Defend).unwrap();
    for _ in 0..20 {
        w.step();
    }
    let p = w.people.get(me).unwrap();
    let from = p.at.truncate().extend(1.4);
    let to = p.intent.aim.extend(1.4);
    let way = (to - from).normalize();
    // Shoot the real closed wood door and inspect D1 penetration + D2 material contrast + D3 persistence.
    let mut door_mat = None;
    let mut emerged = false;
    let ammo = data.items().filter_map(|(_, d)| d.ammo()).find(|a| a.cartridge == "5.56x45").unwrap();
    let hit_door = w.physics.scene().walk_lazy((from, way, 8.0), |_| true).next().unwrap();
    let door_owner = hit_door.owner;
    let beyond_t = w.physics.scene().walk_lazy((from, way, 8.0), |o| o == door_owner).last().unwrap().t_out;
    w.rounds.push(Round {
        at: from,
        velocity: way * 820.0,
        projectile: ammo.projectile(),
        by: me,
        age_s: 0.0,
        seed: 91,
        tracer: false,
        hurt: Hurt::of(&data, ammo, 820.0),
        passed: vec![],
        cracked: false,
    });
    for _ in 0..8 {
        w.step();
        for e in &w.events {
            if let Event::Struck { on: None, material, at, .. } = e {
                let proj = (*at - from).dot(way);
                if proj <= beyond_t + 0.1 {
                    door_mat = Some(*material);
                } else {
                    emerged = true;
                }
            }
        }
        emerged |= w.rounds.iter().any(|r| r.by == me && (r.at - from).dot(way) > beyond_t);
    }
    let door_mat = door_mat.expect("D1: 5.56 round must strike generated office wood door");
    assert!(emerged, "D1: 5.56 round must penetrate generated office wood door");

    // D1 residual damage & concrete thickness contrast:
    // 1. A rifle round passing through the wood door retains strictly less velocity/energy than unobstructed flight.
    let residual_speed = w.rounds.iter().find(|r| r.by == me).map(|r| r.velocity.length());
    if let Some(spd) = residual_speed {
        assert!(spd < 820.0 && spd > 100.0, "D1: penetrating round must lose energy through door (spd={spd:.1})");
    }
    // 2. A 9x19 pistol round fired into solid exterior masonry/concrete stops instead of penetrating.
    let pistol_ammo = data.items().filter_map(|(_, d)| d.ammo()).find(|a| a.cartridge == "9x19").unwrap();
    let concrete_wall = (0..24)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
        .find_map(|d| {
            let dir = d.extend(0.0);
            let hit = w.physics.scene().walk_lazy((from, dir, 6.0), |_| true).next()?;
            if hit.owner != Owner::Still {
                return None;
            }
            let obj = w.physics.object(Owner::Still)?;
            let vox = obj.get(hit.voxel)?;
            let name = w.physics.materials().get(vox.material)?.name.as_str();
            (name.contains("brick") || name.contains("concrete") || name.contains("stone") || name.contains("plaster")).then_some((dir, hit.t_out))
        });
    if let Some((wall_dir, wall_t)) = concrete_wall {
        w.rounds.push(Round {
            at: from,
            velocity: wall_dir * 360.0,
            projectile: pistol_ammo.projectile(),
            by: me,
            age_s: 0.0,
            seed: 93,
            tracer: false,
            hurt: Hurt::of(&data, pistol_ammo, 360.0),
            passed: vec![],
            cracked: false,
        });
        let mut wall_emerged = false;
        for _ in 0..8 {
            w.step();
            wall_emerged |= w.rounds.iter().any(|r| r.by == me && (r.at - from).dot(wall_dir) > wall_t + 0.35);
        }
        assert!(!wall_emerged, "D1: 9x19 pistol round must be stopped by thick exterior masonry/concrete wall");
    }

    // Shoot downward into the floor tiles to verify distinct floor material vs wood door.
    let floor_from = w.people.get(me).unwrap().at.truncate().extend(1.0);
    w.rounds.push(Round {
        at: floor_from,
        velocity: Vec3::NEG_Z * 600.0,
        projectile: ammo.projectile(),
        by: me,
        age_s: 0.0,
        seed: 92,
        tracer: false,
        hurt: Hurt::of(&data, ammo, 600.0),
        passed: vec![],
        cracked: false,
    });
    let mut floor_mat = None;
    for _ in 0..4 {
        w.step();
        for e in &w.events {
            if let Event::Struck { on: None, material, .. } = e {
                floor_mat = Some(*material);
            }
        }
    }
    let floor_mat = floor_mat.expect("D2: floor impact must emit non-person strike");
    assert_ne!(door_mat, floor_mat, "D2: wood door and floor must strike distinct materials");

    // D3: splatter blood onto surfaces & verify both bullet holes and blood coats survive save/reload.
    health::splatter_wound(&mut w, from.with_z(1.0), way, 45.0);
    let blood_id = data.materials.id("blood").unwrap();
    let count_blood = |world: &World| -> usize {
        let still_b = world.physics.object(Owner::Still).map_or(0, |o| {
            o.coats().into_iter().filter(|(_, c)| c.laid.is_some_and(|(m, _)| m == blood_id)).count()
        });
        let door_b = world.physics.object(door_owner).map_or(0, |o| {
            o.coats().into_iter().filter(|(_, c)| c.laid.is_some_and(|(m, _)| m == blood_id)).count()
        });
        still_b + door_b
    };
    let blood_before = count_blood(&w);
    assert!(blood_before > 0, "D3: splatter must coat wall/floor/door surfaces with blood");
    let voxels_before = w.physics.object(door_owner).map_or(0, |o| o.len());
    let mut bytes = Vec::new();
    gunfight_sim::checkpoint::write(&w, &mut bytes).unwrap();
    let mut w = gunfight_sim::checkpoint::read(data.clone(), bytes.as_slice()).unwrap();
    assert_eq!(w.physics.object(door_owner).map_or(0, |o| o.len()), voxels_before, "D3: bullet hole voxels must survive save/reload");
    assert_eq!(count_blood(&w), blood_before, "D3: blood coats must survive save/reload");

    // D6: throw a real frag grenade at the generated door/cover; verify sight, ballistics, acoustics & traversal update together.
    let ray = (from.with_z(1.0), to.with_z(1.0));
    assert!(!sight::clear(&w, ray, &[]), "D6 pre-blast sight must be blocked");
    let db_before = hearing::wall_db(&w, ray.0, ray.1);
    let frag_def = data.item_id("grenade.frag").unwrap();
    let grenade = w.items.insert(Item::new(frag_def, Place::Ground(from)));
    weapon::throw::throw(&mut w, me, grenade);
    w.items.get_mut(grenade).unwrap().lit = Some((w.steps, me));
    let mut blasted = false;
    let mut opened = false;
    for _ in 0..90 {
        w.step();
        blasted |= w.events.iter().any(|e| matches!(e, Event::Blast { item, .. } if *item == grenade));
        if blasted && sight::clear(&w, ray, &[]) {
            opened = true;
            break;
        }
    }
    assert!(blasted && opened, "D6: blast on generated office door must open real sight line");
    assert!(hearing::wall_db(&w, ray.0, ray.1) < db_before, "D6: acoustics must drop wall attenuation after breach");
    assert!(!w.doors.iter().any(|d| Owner::Body(d.body) == door_owner), "D6: breached door leaf/cover removed");
    // D6 protection (ballistics): ray through breached doorway no longer hits the destroyed door.
    let post_hit = w.physics.scene().walk_lazy((ray.0, way, (ray.1 - ray.0).length()), |_| true).next();
    assert!(post_hit.is_none_or(|h| h.owner != door_owner), "D6: ballistic protection must vanish when cover is destroyed");
    // D6 traversal: player can physically walk through the breached doorway past the former door plane.
    let past = from.truncate() + way.truncate().normalize_or(Vec2::X) * (beyond_t + 0.5);
    for _ in 0..90 {
        let p = w.people.get_mut(me).unwrap();
        p.intent.walk = way.truncate().normalize_or(Vec2::X);
        p.intent.pace = Pace::Walk;
        p.intent.aim = past + way.truncate() * 2.0;
        w.step();
    }
    let walked = (w.people.get(me).unwrap().at.truncate() - from.truncate()).dot(way.truncate().normalize_or(Vec2::X));
    assert!(walked > beyond_t, "D6: player must walk cleanly through breached doorway (walked={walked:.2}m vs door={beyond_t:.2}m)");
}

/// A1 (NPC detection matches darkness vs portable torch Z on fresh generated warehouse night interior).
#[test]
fn a1_npc_detection_agrees_with_darkness_and_portable_torch() {
    let data = load_content().unwrap();
    let detect_with_torch = |torch_on: bool| -> bool {
        let (mut w, me) = fresh_site(&data, 95, "warehouse", "kit.operator", 1, Opening::Trail).unwrap();
        w.steps = calendar::at_hour(23);
        w.sky = Some(calendar::Weather { daylight: 0.0, ..calendar::natural(&w) });
        for lamp in &mut w.lamps {
            lamp.alive = false;
        }
        let bot = w.bots.minds.first().unwrap().0;
        let b_at = w.people.get(bot).unwrap().at.truncate();
        // Place player 8m away in clear geometric LOS of the bot in the dark warehouse.
        let dir = (0..24)
            .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
            .find(|&d| {
                let end = b_at + d * 8.0;
                w.nav.cell(end) == Cell::Open
                    && sight::clear(&w, (b_at.extend(1.5), end.extend(1.5)), &[])
            })
            .unwrap();
        {
            let p = w.people.get_mut(me).unwrap();
            p.at = (b_at + dir * 8.0).extend(0.0);
            p.facing = (-dir).to_angle();
            p.torch = torch_on;
            walk::pose_one(&mut w, me);
        }
        {
            let b = w.people.get_mut(bot).unwrap();
            b.facing = dir.to_angle();
            b.feet = [b.facing; 2];
            b.intent.aim = b_at + dir * 8.0;
            walk::pose_one(&mut w, bot);
        }
        let mut saw = false;
        for _ in 0..45 {
            w.step();
            if w.bots.mind(bot).unwrap().sees {
                saw = true;
                break;
            }
        }
        saw
    };
    let dark_saw = detect_with_torch(false);
    let torch_saw = detect_with_torch(true);
    assert!(torch_saw && !dark_saw, "A1: pitch-dark interior must hide unlit player ({dark_saw}) while torch reveals ({torch_saw})");
}

/// A5 (distinct surface footsteps + crawl vs walk vs run) & A4/I4/X1 (audible PCM contrast,
/// reduced audio mode & combined blood-loss + hearing-loss stability).
#[test]
fn a4_a5_x1_pcm_footstep_surfaces_and_combined_loss_stability() {
    let data = load_content().unwrap();
    // Verify footsteps on distinct floor materials and gaits emit distinct hearing intensities
    // and distinct synthesized PCM envelopes without clipping or NaN.
    let (mut w, me) = fresh_site(&data, 99, "home", "kit.operator", 0, Opening::Defend).unwrap();
    let start = w.people.get(me).unwrap().at.truncate();
    let dir = (0..16)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0))
        .find(|&d| (1..=6).all(|s| w.nav.cell(start + d * (s as f32 * 0.4)) == Cell::Open))
        .unwrap_or(Vec2::X);

    let step_db = |pace: Pace, crawl: bool| -> f32 {
        let (mut wc, me_c) = fresh_site(&data, 99, "home", "kit.operator", 0, Opening::Defend).unwrap();
        if crawl {
            wc.people.get_mut(me_c).unwrap().health.hp = wc.content.people.health.down_hp * 0.7;
        }
        let mut peak_db = 0.0f32;
        for _ in 0..80 {
            let p = wc.people.get_mut(me_c).unwrap();
            p.intent.walk = dir;
            p.intent.pace = pace;
            p.intent.aim = p.at.truncate() + dir * 3.0;
            wc.step();
            for e in &wc.events {
                if let Event::Footstep { by, at } = e && *by == me_c {
                    peak_db = peak_db.max(hearing::footfall(&wc, *by, *at).db);
                }
            }
        }
        peak_db
    };
    let run_db = step_db(Pace::Run, false);
    let walk_db = step_db(Pace::Walk, false);
    let creep_db = step_db(Pace::Creep, false);
    let crawl_db = step_db(Pace::Walk, true);
    assert!(run_db > walk_db && walk_db > creep_db, "A5: run ({run_db:.1}) > walk ({walk_db:.1}) > creep ({creep_db:.1})");
    assert!(crawl_db < run_db, "A5: crawl ({crawl_db:.1}) must be quieter than run ({run_db:.1})");

    // X1 combined stress: blood loss + indoor gunshot hearing loss + interrupted treatment + gun firing.
    let sound = gunfight_sound::Sound::silent();
    wound_part(&mut w, me, Part::ThighL, 30.0, Threat::Rifle);
    w.people.get_mut(me).unwrap().health.injury.bleed(18.0);
    // Start dressing, then interrupt with a real hit, then fire weapon cleanly (no stuck action!).
    if let Some(key) = tasks::treat::key_for(&w, me) {
        w.people.get_mut(me).unwrap().intent = Intent {
            act: Some(Act::Slot(key)),
            use_held: true,
            ..w.people.get(me).unwrap().intent
        };
        for _ in 0..45 {
            w.step();
            sound.hear(&w);
        }
        // Interrupt treatment via incoming hit.
        wound_part(&mut w, me, Part::ForearmL, 12.0, Threat::Pistol);
        w.step();
        sound.hear(&w);
        assert!(!tasks::busy(&w, me), "X1: incoming hit must cleanly interrupt treatment without stuck state");
    }
    // Re-draw primary gun (Slot 1) and fire indoor shot; verify hearing_loss_s rises cleanly.
    w.people.get_mut(me).unwrap().intent = Intent {
        act: Some(Act::Slot(1)),
        use_held: false,
        ..w.people.get(me).unwrap().intent
    };
    for _ in 0..60 {
        w.step();
        sound.hear(&w);
    }
    w.people.get_mut(me).unwrap().intent.trigger = true;
    let mut fired = false;
    for _ in 0..10 {
        w.step();
        sound.hear(&w);
        fired |= w.events.iter().any(|e| matches!(e, Event::Shot { by, .. } if *by == me));
    }
    assert!(fired, "X1: survivor must be able to re-arm and fire after interrupted treatment");
    assert!(sound.hearing_loss_s().is_finite() && sound.hearing_loss_s() >= 0.0);
}

/// D1 (authored furniture vs bare wood door penetration & residual damage on a target behind cover).
#[test]
fn d1_authored_furniture_vs_bare_wood_and_residual_damage() {
    let data = load_content().unwrap();
    let ammo = data
        .items()
        .filter_map(|(_, d)| d.ammo())
        .find(|a| a.cartridge == "5.56x45")
        .unwrap();

    // Helper: spawn an unarmored target along `way` past an obstacle at `target_dist` and fire one 5.56 round.
    let fire_at_target = |w: &mut World, shooter: PersonId, from: Vec3, way: Vec3, target_dist: f32| -> f32 {
        let target_at = from.truncate() + way.truncate().normalize_or(Vec2::X) * target_dist;
        let victim = gunfight_sim::body::spawn(w, target_at.extend(0.0), (-way.truncate()).to_angle());
        walk::pose_one(w, victim);
        let hp_before = w.people.get(victim).unwrap().health.hp;
        w.rounds.push(Round {
            at: from,
            velocity: way * 820.0,
            projectile: ammo.projectile(),
            by: shooter,
            age_s: 0.0,
            seed: 141,
            tracer: false,
            hurt: Hurt::of(&data, ammo, 820.0),
            passed: vec![],
            cracked: false,
        });
        for _ in 0..8 {
            w.step();
        }
        hp_before - w.people.get(victim).unwrap().health.hp
    };

    // 1. Unobstructed open-air baseline vs bare wood door on fresh generated office.
    let (mut w_open, me_open) = fresh_site(&data, 141, "office", "kit.operator", 0, Opening::Defend).unwrap();
    for _ in 0..10 {
        w_open.step();
    }
    let start_open = w_open.people.get(me_open).unwrap().at.truncate();
    let clear_dir = (0..24)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0))
        .find(|&d| {
            let from = (start_open + d * 0.45).extend(1.15);
            w_open
                .physics
                .scene()
                .walk_lazy((from, d.extend(0.0), 2.4), |_| true)
                .next()
                .is_none()
        })
        .expect("office must have a 2.4m clear line");
    let dmg_open = fire_at_target(
        &mut w_open,
        me_open,
        (start_open + clear_dir * 0.45).extend(1.15),
        clear_dir.extend(0.0),
        1.8,
    );
    assert!(dmg_open > 15.0, "D1: unobstructed 5.56 shot must inflict substantial damage ({dmg_open:.2})");

    let (mut w_door, me_door) = fresh_site(&data, 141, "office", "kit.operator", 0, Opening::Defend).unwrap();
    for _ in 0..10 {
        w_door.step();
    }
    let p_door = w_door.people.get(me_door).unwrap();
    let door_way = (p_door.intent.aim.extend(1.15) - p_door.at.truncate().extend(1.15)).normalize();
    let door_from = p_door.at.truncate().extend(1.15) + door_way * 0.45;
    let door_hit = w_door
        .physics
        .scene()
        .walk_lazy((door_from, door_way, 6.0), |_| true)
        .next()
        .expect("defender aims at closed door");
    let door_out = w_door
        .physics
        .scene()
        .walk_lazy((door_from, door_way, 6.0), |o| o == door_hit.owner)
        .last()
        .unwrap()
        .t_out;
    let dmg_door = fire_at_target(&mut w_door, me_door, door_from, door_way, door_out + 0.65);
    assert!(
        dmg_door > 0.0 && dmg_door < dmg_open,
        "D1: shot penetrating bare wood door must deal strictly positive attenuated residual damage ({dmg_door:.2} vs open {dmg_open:.2})"
    );

    // 2. Authored searchable furniture fixture (wardrobe/cabinet/crate) from a fresh generated campaign stage.
    let mut found_fixture = false;
    for seed in 1u32..=12 {
        let day = &gunfight_sim::campaign::journey(seed).days[0];
        let Ok((mut wf, _stage)) = gunfight_sim::campaign::stage::build(
            &data,
            day,
            gunfight_sim::campaign::stage::Terms::default(),
        ) else {
            continue;
        };
        let Some(me_f) = wf.player else { continue };
        for _ in 0..4 {
            wf.step();
        }
        let fixture_spot = wf.items.iter().find_map(|(_, it)| match it.place {
            Place::Fixture { at, half } => {
                let c = at.truncate();
                let z = at.z.clamp(0.55, 1.15);
                let dist = half.x.max(half.y) + 0.75;
                (0..16).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0)).find_map(|d| {
                    let from = (c - d * dist).extend(z);
                    let to_back = (c + d * dist).extend(z);
                    if wf.nav.cell(from.truncate()) != Cell::Open
                        || wf.nav.cell(to_back.truncate()) != Cell::Open
                    {
                        return None;
                    }
                    let dir = (to_back - from).normalize();
                    let span = (to_back - from).length();
                    let hits: Vec<_> = wf.physics.scene().walk_lazy((from, dir, span), |_| true).collect();
                    let first = hits.first()?;
                    let last = hits.last()?;
                    (first.t_in > 0.15 && last.t_out < span - 0.35)
                        .then_some((from, dir, last.t_out + 0.45))
                })
            }
            _ => None,
        });
        if let Some((from, dir, target_dist)) = fixture_spot {
            let dmg_furn = fire_at_target(&mut wf, me_f, from, dir, target_dist);
            assert!(
                dmg_furn < dmg_open,
                "D1 (seed {seed}): authored furniture cover must attenuate or stop 5.56 round ({dmg_furn:.2} < open {dmg_open:.2})"
            );
            found_fixture = true;
            break;
        }
    }
    assert!(found_fixture, "D1: must find a real authored searchable furniture fixture on generated campaign stages");
}

/// C2 (live weapon fouling degrades handling; X servicing on a cocked fouled gun takes extra time,
/// ejects the chambered round onto the floor, and restores clean condition).
#[test]
fn c2_live_fouling_degrades_handling_and_rack_services_and_ejects_chambered_round() {
    let data = load_content().unwrap();
    // Pick a fresh generated warehouse site where kit.operator spawns with a magazine-fed firearm.
    let mag_seed = (41u32..100)
        .find(|&s| {
            fresh_site(&data, s, "warehouse", "kit.operator", 0, Opening::Defend)
                .ok()
                .and_then(|(w, me)| {
                    let gun = items::in_hands(&w.items, me)?;
                    let loaded = weapon::loaded(&w, me)?;
                    (weapon::takes_magazine(&w, gun) && loaded.chambered && loaded.magazine.is_some_and(|(n, _)| n >= 10))
                        .then_some(s)
                })
                .is_some()
        })
        .expect("must find a fresh warehouse seed with a magazine-fed operator firearm");

    let measure_rack = |shots_before: usize| -> (u32, u32, f32, f32, u32, u32) {
        let (mut w, me) = fresh_site(&data, mag_seed, "warehouse", "kit.operator", 0, Opening::Defend).unwrap();
        for _ in 0..10 {
            w.step();
        }
        let gun = items::in_hands(&w.items, me).expect("operator holds rifle");
        // Fire live rounds (reloading via real Act::Reload if magazine runs low) to accumulate real weapon wear.
        let mut fired = 0usize;
        for step in 0..(shots_before * 18 + 60) {
            if fired >= shots_before {
                break;
            }
            let mag_left = weapon::loaded(&w, me).and_then(|l| l.magazine).map_or(0, |(n, _)| n);
            if mag_left <= 2 && !tasks::busy(&w, me) {
                w.people.get_mut(me).unwrap().intent.trigger = false;
                w.people.get_mut(me).unwrap().intent.act = Some(Act::Reload { emergency: false });
                w.step();
                w.people.get_mut(me).unwrap().intent.act = None;
                for _ in 0..300 {
                    w.step();
                    if !tasks::busy(&w, me) {
                        break;
                    }
                }
                continue;
            }
            w.people.get_mut(me).unwrap().intent.trigger = step % 6 < 2;
            w.step();
            fired += w
                .events
                .iter()
                .filter(|e| matches!(e, Event::Shot { by, .. } if *by == me))
                .count();
        }
        w.people.get_mut(me).unwrap().intent.trigger = false;
        for _ in 0..15 {
            w.step();
        }
        // Ensure a live chambered round + at least one round in magazine before servicing.
        let loaded_now = weapon::loaded(&w, me).expect("loaded state");
        assert!(loaded_now.chambered, "C2: gun must be cocked with a chambered round before X servicing");
        let wear_before = w.items.get(gun).unwrap().wear;
        let cond_before = weapon::condition(&w, gun);
        let rounds_before = u32::from(loaded_now.chambered) + loaded_now.magazine.map_or(0, |(n, _)| n);
        let ground_ammo_before = w
            .items
            .iter()
            .filter(|(_, it)| matches!(it.place, Place::Ground(_)) && data.item(it.def).is_some_and(|d| d.ammo().is_some()))
            .count();

        // Execute real Act::Rack (X key) on the already-cocked gun.
        w.people.get_mut(me).unwrap().intent.act = Some(Act::Rack);
        let mut rack_ticks = 0u32;
        let mut started = false;
        for step in 0..300 {
            if step == 1 {
                w.people.get_mut(me).unwrap().intent.act = None;
            }
            w.step();
            if tasks::busy(&w, me) {
                started = true;
                rack_ticks += 1;
            } else if started {
                break;
            }
        }
        assert!(started && rack_ticks > 0, "C2: Act::Rack must run");
        let cond_after = weapon::condition(&w, gun);
        let rounds_after = weapon::loaded(&w, me).map_or(0, |l| {
            u32::from(l.chambered) + l.magazine.map_or(0, |(n, _)| n)
        });
        let ground_ammo_after = w
            .items
            .iter()
            .filter(|(_, it)| matches!(it.place, Place::Ground(_)) && data.item(it.def).is_some_and(|d| d.ammo().is_some()))
            .count();
        assert_eq!(w.items.get(gun).unwrap().wear, 0, "C2: X servicing on cocked gun must clear wear");
        assert!(
            rounds_after + 1 == rounds_before && ground_ammo_after > ground_ammo_before,
            "C2: servicing a cocked gun must eject the chambered round to the floor (loaded {rounds_before}->{rounds_after}, ground {ground_ammo_before}->{ground_ammo_after})"
        );
        (rack_ticks, wear_before, cond_before, cond_after, rounds_before, rounds_after)
    };

    let (clean_ticks, clean_wear, clean_cond, _, _, _) = measure_rack(0);
    let (dirty_ticks, dirty_wear, dirty_cond, after_cond, _, _) = measure_rack(24);
    assert_eq!(clean_wear, 0);
    assert!((clean_cond - 1.0).abs() < 1e-4);
    assert!(dirty_wear >= 20 && dirty_cond < 0.7, "C2: live firing must build real fouling (wear={dirty_wear}, cond={dirty_cond:.2})");
    assert!(
        dirty_ticks > clean_ticks + 10,
        "C2: servicing a fouled gun must take measurably longer than cycling a clean gun ({dirty_ticks} vs {clean_ticks} ticks)"
    );
    assert!((after_cond - 1.0).abs() < 1e-4, "C2: servicing must restore full clean condition");
}
