//! Sandbox prepares initial conditions only. Once launched, the ordinary
//! fight owns every step, including detection, treatment and the ending.

use glam::Vec2;
use gunfight_sim::{
    PersonId, World,
    body::{Part, health},
    calendar, content::people::Threat, items, map,
};

use super::{Play, Start};
use crate::title::{Ammo, Drill, Injury, Light, Setup, Sky};

impl Play {
    /// What a scripted player can already read from their kit and the HUD.
    pub fn sandbox_status(&self) -> Option<String> {
        let setup = self.sandbox?;
        let world = &self.world;
        let me = world.me()?;
        let h = &me.health;
        let who = world.player?;
        let held = items::in_hands(&world.items, who);
        let loaded = held.map_or(0, |gun| {
            let (_, chamber, magazine) = gunfight_sim::weapon::state(world, gun);
            chamber + magazine
        });
        let hand = held.and_then(|id| world.def(id)).map_or("empty", |d| d.id.as_str());
        let stance = if !h.alive() {
            "dead"
        } else if h.crawling(world.content.people.health.down_hp) {
            "crawl"
        } else {
            "up"
        };
        Some(format!(
            "{} sandbox={:?} seed={} building={} left={} state={stance} hp={:.1} bleed={:.2} shock={:.2} wind={:.2} held={hand} loaded={loaded} busy={} kit={}",
            calendar::describe(world), setup.drill, setup.seed, setup.building,
            gunfight_sim::bots::hostiles_up(world).0, h.hp, h.bleed_hp_s(), h.blood_loss(),
            me.wind, u8::from(gunfight_sim::tasks::busy(world, who)), u8::from(self.inventory.open),
        ))
    }

    pub(super) fn launch_sandbox(&mut self, setup: Setup) -> Result<(), String> {
        use map::sandbox::Opening;
        let opening = match setup.drill {
            Drill::Treatment => Opening::Exposed,
            Drill::Tracking => Opening::Trail,
            _ => Opening::Defend,
        };
        let mut world = map::sandbox::encounter(
            self.content.clone(),
            setup.seed,
            setup.building,
            &format!("kit.{}", setup.kit),
            &format!("enemy.{}", setup.enemy),
            setup.enemies,
            opening,
        )?;
        let player = world.player.ok_or("No defender")?;
        let (hour, daylight) = match setup.light {
            Light::Noon => (12, 1.0),
            Light::Dusk => (18, 0.35),
            Light::Night => (23, 0.0),
        };
        // Set the clock before recording hits or scheduling notices. The
        // run's stopwatch, unlike local time, must still start at zero.
        world.steps = calendar::at_hour(hour);
        world.run.began = world.steps;
        world.sky = Some(calendar::Weather {
            daylight,
            rain: if setup.sky == Sky::Rain { 0.9 } else { 0.0 },
            fog: if setup.sky == Sky::Fog { 0.95 } else { 0.0 },
            cloud: if setup.sky == Sky::Clear { 0.0 } else { 0.8 },
            snow: 0.0,
            ..calendar::natural(&world)
        });
        if setup.light == Light::Night {
            for lamp in &mut world.lamps {
                lamp.alive = false;
            }
        }
        ammunition(&mut world, player, setup.ammo);
        wound(&mut world, player, setup.injury);
        match setup.drill {
            Drill::Treatment => {
                // Reacquiring the defender in a firing lane. Only the
                // normal AI decides whether the shot is clear and fair.
                let at = world.me().ok_or("No defender")?.at;
                let minds = &world.content.minds;
                if let Some((_, mind)) = world.bots.minds.first_mut() {
                    mind.sighted(
                        (minds, &|_| 0.0),
                        (player, false),
                        Some((1.0, at + glam::Vec3::Z)),
                        2.0,
                    );
                    mind.unseen(minds, player, minds.notice_s);
                    mind.suppress_left_s = 1.0;
                    mind.alert = true;
                }
            }
            Drill::Tracking => {
                if let Some(&(who, _)) = world.bots.minds.first() {
                    wound(&mut world, who, Injury::Leg);
                }
            }
            _ => {}
        }
        self.start = Start {
            seed: setup.seed,
            room: None,
            theme: Some(setup.building.into()),
        };
        self.days = None;
        self.sandbox = Some(setup);
        self.session = Default::default();
        let notice = format!("Sandbox / {} / seed {}", setup.building, setup.seed);
        self.session.notice = Some((notice, world.steps + 300));
        self.replace_world(world);
        Ok(())
    }
}

fn wound(world: &mut World, person: PersonId, injury: Injury) {
    let part = match injury {
        Injury::Healthy => return,
        Injury::Arm => Part::ForearmR,
        Injury::Leg | Injury::Critical => Part::ThighL,
        Injury::Torso => Part::Torso,
    };
    let hit = health::Hit {
        by: None,
        part,
        damage: 35.0,
        threat: Threat::Pistol,
        local_way: Vec2::X,
    };
    // This wound predates the kit. Even an intact plate must not erase
    // a selected chest injury, or lose durability to a historical hit.
    let gear = std::mem::take(&mut world.items);
    health::take(world, person, hit, Vec2::ZERO);
    world.items = gear;
    if injury == Injury::Critical && let Some(p) = world.people.get_mut(person) {
        let lost = (p.health.hp - world.content.people.health.down_hp * 0.8).max(0.0);
        p.health.injury.bleed(lost);
        p.health.hp -= lost;
    }
}

fn ammunition(world: &mut World, player: PersonId, ammo: Ammo) {
    if ammo == Ammo::Full {
        return;
    }
    let spares: Vec<_> = items::stowed(&world.items, player)
        .filter_map(|(id, _)| {
            let def = world.def(id)?;
            (def.magazine().is_some() || def.ammo().is_some()).then_some(id)
        })
        .collect();
    for id in spares {
        world.items.remove(id);
    }
    if ammo == Ammo::Empty {
        let fed: Vec<_> = world.items.iter()
            .filter(|(_, item)| !item.rounds.is_empty())
            .filter(|(_, item)| items::carrier(&world.items, item.place) == Some(player))
            .map(|(id, _)| id)
            .collect();
        for id in fed {
            if let Some(item) = world.items.get_mut(id) {
                item.rounds.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::title::{Choice, Title};
    use gunfight_sim::{Content, bots, content::items::GunClass};
    use std::{path::Path, sync::Arc};
    use window::{Button, KeyCode, winit::keyboard::{Key, NamedKey}};

    const SIZE: [u32; 2] = [1280, 720];

    fn menu(play: &mut Play, keys: &[NamedKey]) {
        let mut input = window::Input::default();
        input.typed.extend(keys.iter().copied().map(Key::Named));
        play.frame(&mut input, SIZE).unwrap();
    }

    fn press(play: &mut Play, code: KeyCode) {
        let mut input = window::Input::default();
        input.press(Button::Key(code));
        play.frame(&mut input, SIZE).unwrap();
    }

    /// Hold the map and inventory fixed across injuries. The same movement
    /// and aim must pay different costs even through the real input layer.
    #[test]
    fn wounded_starts_change_the_fight_without_changing_the_kit() {
        let data = Path::new(crate::ASSETS).join("data");
        let content = Arc::new(Content::load(&data).unwrap());
        let start = Start { seed: 29, room: None, theme: None };
        let mut play = Play::new(content, start, false, None).unwrap();
        for (building, seed) in [("office", 29), ("warehouse", 83)] {
            let mut trial = |injury| {
                play.choose(Choice::Sandbox(Setup {
                    enemies: 0, injury, building, ammo: Ammo::Loaded,
                    ..Setup::preset(Drill::Practice, seed)
                })).unwrap();
                let world = &play.world;
                let who = world.player.unwrap();
                let gun = items::in_hands(&world.items, who).unwrap();
                let kit = world.items.get(gun).unwrap().def;
                let (_, chamber, mag) = gunfight_sim::weapon::state(world, gun);
                assert!(chamber + mag > 0);
                assert!(items::stowed(&world.items, who).all(|(id, _)| {
                    let item = world.def(id).unwrap();
                    item.ammo().is_none() && item.magazine().is_none()
                }));
                let origin = world.me().unwrap().at.truncate();
                let (key, _) = [(KeyCode::KeyW, Vec2::Y), (KeyCode::KeyA, -Vec2::X),
                    (KeyCode::KeyS, -Vec2::Y), (KeyCode::KeyD, Vec2::X)]
                    .into_iter().max_by_key(|(_, dir)| {
                        (1..=10).take_while(|&n| world.nav.line_clear(
                            origin, origin + *dir * (n as f32 * 0.2),
                        )).count()
                    }).unwrap();
                play.step(&mut window::Input::default(), SIZE);
                let mut input = window::Input::default();
                input.press(Button::Key(key));
                input.press(Button::Key(KeyCode::ShiftLeft));
                input.cursor = Some([930., 360.]);
                let mut peak = 0.0_f32;
                let mut shake = 0.0_f32;
                for _ in 0..18 {
                    play.frame(&mut input, SIZE).unwrap();
                    assert!(play.step(&mut input, SIZE));
                    input.seen();
                    let me = play.world.me().unwrap();
                    peak = peak.max(me.velocity.length());
                    shake += me.sway.length();
                }
                (kit, peak, shake, play.world.me().unwrap().wind)
            };
            let (kit, speed, sway, wind) = trial(Injury::Healthy);
            let arm = trial(Injury::Arm);
            let leg = trial(Injury::Leg);
            let chest = trial(Injury::Torso);
            assert_eq!((arm.0, leg.0, chest.0), (kit, kit, kit));
            assert!(arm.2 > sway, "{building}: {} vs {sway}", arm.2);
            assert!(leg.1 < speed, "{building}: {} vs {speed}", leg.1);
            assert!(chest.3 < wind, "{building}: {} vs {wind}", chest.3);
        }
    }

    #[test]
    fn sandbox_from_title_replays_then_changes_only_weather() {
        use NamedKey::{ArrowDown as Down, ArrowUp as Up, ArrowRight as Right, Enter};
        let data = Path::new(crate::ASSETS).join("data");
        let content = Arc::new(Content::load(&data).unwrap());
        let start = Start { seed: 7, room: None, theme: None };
        let mut play = Play::new(content, start, false, None).unwrap();
        play.menu = true;
        play.session.title = Some(Title::new(Vec::new(), 7));
        // Quick -> Customize -> Sandbox; preset Defender, building Office.
        menu(&mut play, &[Down, Down, Enter, Right, Down, Right, Up, Up, Up, Enter]);
        let setup = Setup { building: "office", ..Setup::preset(Drill::Defender, 7) };
        assert_eq!(play.sandbox, Some(setup));
        assert!(play.session.id.is_none() && play.running());
        let opening = |w: &World| {
            let me = w.me().unwrap();
            let gun = items::in_hands(&w.items, w.player.unwrap()).unwrap();
            assert_eq!(w.def(gun).unwrap().weapon().unwrap().class, GunClass::Pistol);
            assert!(me.health.bleed_hp_s() > 0.0);
            let (_, mind) = w.bots.minds.first().unwrap();
            assert!(w.doors.iter().any(|door| {
                let centre = door.hinge + door.shut * (door.length * 0.5);
                let at = me.at.truncate();
                (at.distance(centre) + centre.distance(mind.home) - at.distance(mind.home)).abs() < 0.01
            }));
            (me.at, me.health.clone(), mind.home, w.items.get(gun).unwrap().def)
        };
        let first = opening(&play.world);
        assert!(calendar::rain(&play.world) > 0.0);
        assert!(play.step(&mut window::Input::default(), SIZE));
        press(&mut play, KeyCode::Escape);
        assert!(!play.step(&mut window::Input::default(), SIZE));
        press(&mut play, KeyCode::KeyR);
        assert_eq!(opening(&play.world), first);
        press(&mut play, KeyCode::Escape);
        press(&mut play, KeyCode::KeyM);
        assert!(play.at_title());
        menu(&mut play, &[Down, Down, Down, Down, Right, Up, Up, Up, Up, Enter]);
        assert_eq!(play.sandbox, Some(Setup { sky: Sky::Fog, ..setup }));
        assert!(calendar::weather(&play.world).fog > 0.5);
        assert_eq!(opening(&play.world), first);

        for drill in [Drill::Practice, Drill::Treatment, Drill::Tracking] {
            let mut setup = Setup::preset(drill, 7);
            if drill == Drill::Practice {
                setup.enemies = 0;
                setup.ammo = Ammo::Empty;
                setup.injury = Injury::Critical;
                setup.building = "warehouse";
            }
            play.choose(Choice::Sandbox(setup)).unwrap();
            let world = &play.world;
            assert_eq!(gunfight_sim::run::line(world).clock_s, 0.0);
            assert_eq!(bots::hostiles_up(world).0, usize::from(setup.enemies));
            match drill {
                Drill::Practice => {
                    assert!(world.items.iter().all(|(_, i)| i.rounds.is_empty()));
                    let h = &world.me().unwrap().health;
                    assert!(h.crawling(world.content.people.health.down_hp));
                    assert!(h.blood_loss() > 0.0 && h.bleed_hp_s() > 0.0);
                }
                Drill::Treatment => {
                    assert!(world.me().unwrap().health.bleed_hp_s() > 0.0);
                    let (id, mind) = world.bots.minds.first().unwrap();
                    assert!(mind.alert && mind.suppress_left_s > 0.0);
                    assert!(bots::may_fire(world, *id), "the suppressor must be visible");
                }
                Drill::Tracking => {
                    assert!(calendar::describe(world).contains("23:00"));
                    assert!(world.lamps.iter().all(|l| !l.alive));
                    assert!(world.bots.minds.iter().any(|(id, _)| world.people.get(*id).unwrap().health.bleed_hp_s() > 0.0));
                }
                Drill::Defender => assert_eq!(opening(world), first),
            }
            assert!(play.step(&mut window::Input::default(), SIZE));
            assert!(play.world.run.ended.is_none());
            if drill == Drill::Treatment {
                let fired = (0..60).any(|_| {
                    let shot = play.world.events.iter().any(|e| matches!(e, gunfight_sim::Event::Shot { .. }));
                    if !shot {
                        play.step(&mut window::Input::default(), SIZE);
                    }
                    shot
                });
                assert!(fired, "a real shot while the defender needs care");
            }
        }
        let player = play.world.player.unwrap();
        wound(&mut play.world, player, Injury::Torso);
        assert!(play.world.me().unwrap().health.lungs() > 0.0);
    }
}
