//! Paired sandbox runs. The site, inventory, movement, contacts, damage
//! processing and objectives all come from Play; only the stimulus differs.
use std::{path::Path, sync::Arc};

use glam::Vec2;
use gunfight_sim::{
    Content, Event, Pace, PersonId, Stance, World,
    body::{Part, health::{self, Hit}, walk},
    bots::{self, Plan, Posture, Reaction, Status},
    content::people::Threat,
    items,
    map::sandbox::{self, Opening},
    run::Ending,
    sight,
};

const SITES: [(&str, u32); 2] = [("office", 7), ("home", 19)];

fn content() -> Result<Arc<Content>, String> {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data"))
        .map(Arc::new)
        .map_err(|e| format!("{e:?}"))
}

fn door(data: &Arc<Content>, (site, seed): (&str, u32)) -> Result<(World, PersonId, PersonId), String> {
    let w = sandbox::encounter(
        data.clone(), seed, site, "kit.operator", "enemy.guard", 1, Opening::Defend,
    )?;
    let player = w.player.ok_or_else(|| format!("{site}: missing player"))?;
    let guard = w.bots.minds.first().ok_or_else(|| format!("{site}: missing guard"))?.0;
    assert!(!bots::player_sees(&w, guard), "{site}: need a closed doorway");
    Ok((w, player, guard))
}

fn hit(world: &mut World, who: PersonId, by: PersonId, part: Part, damage: f32) {
    let wound = Hit { by: Some(by), part, damage, threat: Threat::Rifle, local_way: -Vec2::X };
    assert!(health::take(world, who, wound, Vec2::ZERO).is_none());
}

/// Find a nearby exposed point on the guard's side of the real door. The
/// point depends only on the generated geometry, not on any AI response.
fn lane(w: &World, start: Vec2, facing: Vec2, range: f32) -> Result<Vec2, String> {
    (0..24).map(|n| {
        let turn = (n + 1) / 2;
        let angle = turn as f32 * std::f32::consts::TAU / 24.0;
        Vec2::from_angle(if n % 2 == 0 { angle } else { -angle }).rotate(facing)
    }).find(|&way| {
        let end = start + way * range;
        // The grid is already padded by the body radius; line_clear
        // reserves an additional flank on either side of the runner,
        // excluding the very wall the guard crawled to.
        (1..=20).all(|i| w.nav.cell(start.lerp(end, i as f32 / 20.0)) == gunfight_sim::nav::Cell::Open)
            && sight::clear(w, (start.extend(1.4), end.extend(0.05)), &[])
            && sight::clear(w, (start.extend(0.45), end.extend(1.4)), &[])
    }).ok_or_else(|| format!("no approach, seed={} at {start:?} cell={:?} distance={range}", w.seed, w.nav.cell(start)))
}

fn face(w: &mut World, who: PersonId, at: Vec2, target: Vec2) -> Result<(), String> {
    let p = w.people.get_mut(who).ok_or_else(|| "missing person".to_owned())?;
    p.at = at.extend(0.0);
    p.facing = (target - at).to_angle();
    p.feet = [p.facing; 2];
    p.intent.aim = target;
    walk::pose_one(w, who);
    Ok(())
}

#[test]
fn wounded_guards_ambush_until_contact_then_ammunition_changes_the_outcome() {
    let data = content().unwrap();
    for site in SITES {
        for dry in [false, true] {
            let (mut w, player, guard) = door(&data, site).unwrap();
            // No dressings in either arm: compare only ammunition, including spares.
            let kit: Vec<_> = w.items.iter()
                .filter(|(_, i)| items::carrier(&w.items, i.place) == Some(guard))
                .map(|(id, _)| id).collect();
            for id in kit {
                let def = w.def(id).unwrap();
                if def.medical().is_some() || dry && def.ammo().is_some() {
                    w.items.remove(id);
                } else if dry {
                    w.items.get_mut(id).unwrap().rounds.clear();
                }
            }
            let before = w.people.get(guard).unwrap().at;
            // A burst to the legs, no direct edits to HP, morale, plans or rig.
            for part in [Part::ShinL, Part::ThighR, Part::ThighL, Part::ShinR] {
                hit(&mut w, guard, player, part, 35.0);
            }
            let mut waited = 0;
            for _ in 0..105 {
                w.step();
                let p = w.people.get(guard).unwrap();
                assert!(p.health.crawling(data.people.health.down_hp));
                assert!(p.ragdoll.is_none() && !walk::in_matter(&w, guard));
                assert!(w.run.ended.is_none() && !p.intent.trigger);
                if w.bots.mind(guard).unwrap().reaction == Reaction::Ambush {
                    waited += 1;
                }
            }
            let p = w.people.get(guard).unwrap();
            assert!(waited > 60, "{site:?} dry={dry} waited={waited}");
            assert_eq!(p.intent.stance, Stance::Prone);
            assert!(p.drop > data.people.rig.crouch_m && p.at.distance(before) < 1.5);
            assert!(p.health.bleed_hp_s() > 0.0);
            // The pursuer comes around the door. Don't issue the guard any commands.
            let at = p.at.truncate();
            let toward = Vec2::from_angle(p.facing);
            let approach = lane(&w, at, toward, 1.7).unwrap();
            face(&mut w, player, at + approach * 1.7, at).unwrap();
            let mut shots = 0;
            let mut panic = false;
            for _ in 0..200 {
                w.step();
                panic |= w.bots.mind(guard).unwrap().reaction == Reaction::Panic;
                shots += w.events.iter().filter(|e| matches!(e, Event::Shot { by, .. } if *by == guard)).count();
                if shots > 0 || w.run.ended.is_some() { break; }
            }
            if dry {
                assert!(panic && shots == 0, "{site:?}: dry guard never panicked");
                assert!(matches!(w.run.ended, Some(Ending::Won { .. })), "{site:?}: {:?}", w.bots.mind(guard));
                for _ in 0..60 {
                    w.step();
                    assert_eq!(bots::status(&w, guard), Status::Surrendered);
                    assert!(items::in_hands(&w.items, guard).is_none());
                    assert!(!bots::may_fire(&w, guard));
                }
            } else {
                assert!(shots > 0, "{site:?}: {:?}", w.bots.mind(guard));
                assert_eq!(bots::status(&w, guard), Status::Active);
            }
        }
    }
}

#[test]
fn a_hidden_players_prior_passage_only_draws_a_search_when_it_left_blood() {
    let data = content().unwrap();
    for site in SITES {
        for bleeding in [false, true] {
            let (mut w, player, guard) = door(&data, site).unwrap();
            let start = w.people.get(guard).unwrap().at.truncate();
            let hidden = w.me().unwrap().clone();
            let away = (start - hidden.at.truncate()).normalize();
            let way = lane(&w, start, away, 2.5).unwrap();
            // Before the searcher arrives: same crossing, no witnesses or
            // remembered footsteps. Never add marks or contacts in the test.
            let mut minds = std::mem::take(&mut w.bots.minds);
            face(&mut w, player, start + way * 0.7, start + way * 3.0).unwrap();
            hit(&mut w, player, guard, Part::ForearmR, 30.0);
            let p = w.people.get_mut(player).unwrap();
            // Equal damage and flinch; only the control's wound was closed.
            p.health.wounds.last_mut().unwrap().stopped = !bleeding;
            p.intent.walk = way;
            p.intent.pace = Pace::Walk;
            for _ in 0..36 { w.step(); }
            let end = w.me().unwrap().at.truncate();
            assert!((end - start).dot(way) > 1.5);
            // Both trials resume with the identical uninjured player behind
            // the door. Only evidence on the real floor can guide the search.
            *w.people.get_mut(player).unwrap() = hidden;
            face(&mut w, guard, start, end).unwrap();
            minds[0].1.posture = Posture::Ambush;
            minds[0].1.look = way;
            w.bots.minds = minds;
            let mut investigated = false;
            let mut scanned = false;
            for _ in 0..135 {
                w.step();
                let mind = w.bots.mind(guard).unwrap();
                assert!(!mind.sees && !w.people.get(guard).unwrap().intent.trigger);
                investigated |= mind.plan == Plan::Search && mind.belief().is_none();
                scanned |= investigated && matches!(mind.plan, Plan::LookAround { .. });
            }
            let advance = (w.people.get(guard).unwrap().at.truncate() - start).dot(way);
            assert_eq!(investigated, bleeding, "{site:?} advance={advance}");
            assert_eq!(scanned, bleeding, "{site:?} advance={advance}");
            assert_eq!(advance > 1.0, bleeding, "{site:?} advance={advance}");
        }
    }
}
