//! Bots play by the player's rules: the same body, gun, sight, hearing and
//! wounds, through the same `Intent`. A mind (`mind`) knows what its
//! senses told it and plans; `think` turns that into the intent; `place`
//! stands the hostiles in and around each building as `gunfight.ron`
//! says. What differs between the archetypes is their kit, their pace and
//! the ranges they fight at.

pub mod data;
pub mod mind;
pub(crate) mod place;
mod think;
mod trail;

use glam::{Vec2, Vec3};

pub(crate) use data::check;
pub use data::{Archetype, ArmourDraw, GunDraw, Kit, Minds};
pub use mind::{Mind, Plan, Posture, Reaction};
pub(crate) use place::hostile;
pub use place::place;
pub use think::{THINK_EVERY, think};

use crate::{hearing::Sound, ids::PersonId, world::World};

/// Every bot's mind, by the person it drives, in the order they were
/// placed (the order their turns to think come round in).
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Bots {
    pub minds: Vec<(PersonId, Mind)>,
    /// Anonymous floor deposits; never the bleeder's identity.
    drops: std::collections::VecDeque<(Vec2, u64)>,
    /// What the player's camera shows now, as the screen set it (none:
    /// `gunfight --sim`, the data's view round the player).
    pub shown: Option<Shown>,
}

/// What the player's camera shows of the map: its middle and half its
/// size (m), at the zoom and window it has now.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Shown {
    pub centre: Vec2,
    pub half: Vec2,
}

impl Bots {
    /// `person`'s mind, if it is a bot.
    pub fn mind(&self, person: PersonId) -> Option<&Mind> {
        self.minds
            .iter()
            .find(|(p, _)| *p == person)
            .map(|(_, m)| m)
    }
}

/// Physical incapacity takes precedence over willingness to fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Active,
    Surrendered,
    Incapacitated,
    Escaped,
    Dead,
}

pub fn status(world: &World, person: PersonId) -> Status {
    use crate::body::Condition;
    match world.people.get(person).map(|p| p.condition()) {
        None => Status::Escaped,
        Some(Condition::Dead) => Status::Dead,
        Some(Condition::Down) => Status::Incapacitated,
        Some(Condition::Up) => match world.bots.mind(person).map(|m| m.reaction) {
            Some(Reaction::Escaped) => Status::Escaped,
            Some(Reaction::Surrender) => Status::Surrendered,
            _ => Status::Active,
        },
    }
}

/// Whether `at` is on the player's screen: the camera's view (or, with no
/// screen, the data's view round the player), less the margin.
pub fn on_camera(world: &World, at: Vec2) -> bool {
    let fair = world.content.minds.fair;
    let player = world.me().map(|p| p.at.truncate());
    let (centre, half) = match world.bots.shown {
        Some(s) => (s.centre, s.half),
        None => (player.unwrap_or(at), Vec2::from(fair.view_half_m)),
    };
    let off = (at - centre).abs();
    let inside = half - Vec2::splat(fair.margin_m);
    off.x <= inside.x && off.y <= inside.y
}

/// Whether hostile `person` may fire now: nobody is shot by someone the
/// player cannot see, so it must be inside what the camera shows and the
/// player's eyes must see it. Asked at its thoughts (it holds its fire and
/// comes on) and at every step (a trigger held from its last thought lets
/// go the step the picture loses it).
pub fn may_fire(world: &World, person: PersonId) -> bool {
    if status(world, person) != Status::Active {
        return false;
    }
    let at = world.people.get(person).map(|p| p.at.truncate());
    if !at.is_some_and(|at| on_camera(world, at)) {
        return false;
    }
    let Some(player) = world.player else {
        return true;
    };
    crate::sight::looker(world, player).is_some_and(|l| {
        crate::sight::seen(world, (&l, player), person).is_some_and(|g| g.share > 0.08)
    })
}

/// Whether the player's eyes see `person` now: the picture draws it
/// (the rest is fog, where no one shows). With no player, nobody is
/// unseen.
pub fn player_sees(world: &World, person: PersonId) -> bool {
    let Some(player) = world.player else {
        return true;
    };
    crate::sight::looker(world, player)
        .is_some_and(|l| crate::sight::seen(world, (&l, player), person).is_some())
}

/// The nearest active hostile of the first room not yet clear: where
/// the mind playing the player goes next; the one it was going to
/// (`kept`) while that one still stands there, so that two about as far
/// off do not turn it back and forth.
fn next_room(world: &World, at: Vec2, kept: Option<Vec2>, resolved: &[PersonId]) -> Option<Vec2> {
    let room = world.run.rooms.iter().find(|r| r.cleared.is_none())?;
    let standing = room
        .hostiles
        .iter()
        .filter(|h| !resolved.contains(h))
        .filter_map(|h| world.people.get(*h))
        .filter(|p| p.condition() == crate::body::Condition::Up)
        .map(|p| p.at.truncate());
    // One already gone for is kept, wherever he has gone (one who ran off
    // out of the site is followed, not left for its door and back).
    let nearest_kept = kept.and_then(|k| {
        standing
            .clone()
            .min_by(|a, b| a.distance(k).total_cmp(&b.distance(k)))
            .filter(|s| s.distance(k) < 1.5)
    });
    if nearest_kept.is_some() {
        return nearest_kept;
    }
    // Far off, first to its way in: the grid's search has only so much
    // reach, and a site is usually entered by its door.
    let middle = (room.min + room.max) * 0.5;
    if at.distance(middle) > (room.max - room.min).length() * 0.5 + 4.0 {
        return room.door.or(Some(middle));
    }
    standing.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
}

/// Active threats (including armed crawlers), and all hostiles.
pub fn hostiles_up(world: &World) -> (usize, usize) {
    let hostiles = world.bots.minds.iter().filter(|(_, m)| m.hostile);
    let up = hostiles
        .clone()
        .filter(|(p, m)| world.up(*p) && !m.reaction.resolved())
        .count();
    (up, hostiles.count())
}

/// A mind of archetype `name` takes over `person` on the player's side
/// (the player, played headless: `gunfight --sim --bot`), with what it
/// holds. A test's driver, not a player: it is told where the next room's
/// hostiles are and walks there, fighting what it meets, a room at a time.
pub fn adopt(world: &mut World, person: PersonId, name: &str) -> Result<(), String> {
    let content = world.content.clone();
    let archetype = content
        .archetype(name)
        .ok_or_else(|| format!("{name}: no such archetype"))?;
    let p = world.people.get(person).ok_or("adopt: no such person")?;
    let (at, look) = (p.at.truncate(), Vec2::from_angle(p.facing));
    let to = world
        .bots
        .minds
        .iter()
        .filter(|(_, m)| m.hostile)
        .map(|(_, m)| m.home)
        .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
        .unwrap_or(at);
    let mut mind = Mind::new(archetype, Posture::Patrol { to }, at, look, 0x51ed);
    mind.hostile = false;
    mind.alert = true;
    world.bots.minds.retain(|(p, _)| *p != person);
    world.bots.minds.push((person, mind));
    Ok(())
}

/// Bot `person`, its ears at `ear`, heard `sound`: it seems to come from
/// its place turned by the listener's error (`heard_error_rad`, a roll of
/// the mind's own), and is news of the contact nearest there, or of
/// someone new. A friendly vocal callout alerts the listener and cues the
/// rough threat direction without sharing exact enemy coordinates.
pub fn heard(world: &mut World, person: PersonId, ear: Vec3, sound: &Sound) {
    let content = world.content.clone();
    let Some((at, forward, my_team)) = world
        .people
        .get(person)
        .map(|p| (p.at.truncate(), Vec2::from_angle(p.facing), p.team))
    else {
        return;
    };
    let maker_team = sound
        .maker
        .and_then(|m| world.people.get(m))
        .map(|p| p.team);
    let close_pass = sound.near_miss
        && maker_team != Some(my_team)
        && sound.at.distance(ear) <= 2.7
        && crate::sight::clear(world, (ear, sound.at), &[]);
    let Some((_, mind)) = world.bots.minds.iter_mut().find(|(p, _)| *p == person) else {
        return;
    };
    if mind.reaction.resolved() {
        return;
    }
    let alert_hold = content.minds.tactics.alert_hold_s;
    if sound.db >= 80.0 || sound.breach || sound.near_miss {
        mind.alert_s = mind.alert_s.max(alert_hold);
    }
    if sound.near_miss {
        // A crack locates the passing round, not the shooter. Keep the
        // estimated muzzle report or last sighting as the threat instead.
        if close_pass {
            mind.pressure_s = (mind.pressure_s + 0.9).min(2.8);
            mind.settle_s = mind.settle_s.max(0.4);
            mind.route = Default::default();
            mind.cover = None;
        }
        return;
    }
    let mut breach_callout: Option<Vec2> = None;
    if sound.breach && sound.at.truncate().distance(at) <= 20.0 {
        // Invalidate stale or previously blocked routes so bots exploit fresh breaches.
        mind.route.age_s = content.minds.replan_s + 1.0;
        mind.route.failed = false;
        if !mind.sees && mind.callout_s <= 0.0 {
            let toward = (sound.at.truncate() - at).normalize_or(forward);
            mind.callout_s = content.minds.tactics.callout_cooldown_s;
            breach_callout = Some(toward);
        }
    }
    if let Some((kind, toward)) = sound.callout
        && maker_team == Some(my_team)
    {
        mind.alert_s = mind.alert_s.max(alert_hold);
        if matches!(
            kind,
            crate::event::CalloutKind::ManDown | crate::event::CalloutKind::UnderFire
        ) && sound.at.truncate().distance(at) <= 18.0
        {
            mind.holds = false;
        }
        if !mind.sees
            && matches!(
                kind,
                crate::event::CalloutKind::Spotted
                    | crate::event::CalloutKind::UnderFire
                    | crate::event::CalloutKind::Flanking
                    | crate::event::CalloutKind::ManDown
            )
        {
            let dir = toward.normalize_or_zero();
            let cue = sound.at.truncate() + dir * 7.0;
            let to = cue - ear.truncate();
            let off = forward.angle_to(to.normalize_or(forward)).abs();
            let turn = (mind.roll() * 2.0 - 1.0) * 2.0 * content.minds.heard_error_rad.at(off);
            let place = ear.truncate() + Vec2::from_angle(turn).rotate(to);
            let spread = think::spread(&content, at, forward);
            mind.news(place, &spread, true);
        }
        return;
    }
    let to = sound.at.truncate() - ear.truncate();
    let off = forward.angle_to(to.normalize_or(forward)).abs();
    let turn = (mind.roll() * 2.0 - 1.0) * 2.0 * content.minds.heard_error_rad.at(off);
    let place = ear.truncate() + Vec2::from_angle(turn).rotate(to);
    let spread = think::spread(&content, at, forward);
    mind.news(place, &spread, sound.maker.is_some() || sound.breach);
    if let Some(toward) = breach_callout {
        world.events.push(crate::event::Event::Callout {
            by: person,
            at: ear,
            kind: crate::event::CalloutKind::Spotted,
            toward,
        });
    }
}

#[cfg(test)]
mod encounters;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::Vec2;

    use crate::{Content, Event, PersonId, World, body::Death};

    /// The seeds the duels below are staged on in the gate: each promise
    /// is kept over all of them, not on one seed's map.
    const DUELS: std::ops::RangeInclusive<u32> = 1..=2;

    /// `f` over every seed of `seeds`, on the process's share of the cores: (seed, what it
    /// gave), by seed.
    #[test]
    fn breach_sound_alerts_bot_invalidates_failed_route_and_calls_out() {
        let (mut world, _me, hostile, _off) = duel(1, Vec2::new(6.0, 0.0));
        {
            let (_, mind) = world
                .bots
                .minds
                .iter_mut()
                .find(|(p, _)| *p == hostile)
                .expect("hostile mind");
            mind.sees = false;
            mind.alert_s = 0.0;
            mind.callout_s = 0.0;
            mind.route.failed = true;
            mind.route.age_s = 0.0;
        }
        let ear = world.people.get(hostile).expect("hostile").at + glam::Vec3::Z * 1.5;
        let sound = crate::hearing::Sound {
            at: ear + glam::Vec3::new(4.0, 0.0, 0.0),
            db: 88.0,
            maker: None,
            callout: None,
            breach: true,
            near_miss: false,
        };
        super::heard(&mut world, hostile, ear, &sound);
        let mind = world.bots.mind(hostile).expect("hostile mind");
        assert!(mind.alert_s > 0.0, "breach alerts bot");
        assert!(!mind.route.failed, "breach clears stale failed route for replanning");
        assert!(
            world.events.iter().any(|e| matches!(e, Event::Callout { by, .. } if *by == hostile)),
            "unseen breach prompts vocal alert"
        );
    }

    #[test]
    fn sweeping_enemy_torch_beam_alerts_bot_around_corner() {
        let content = load_content();
        let concrete = content.materials.id("concrete").unwrap();
        let mut still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        // Floor covering -10..10 m.
        box_fill(&mut still, concrete, (-160, -160, -1), (160, 160, -1));
        // Partition wall blocking direct LOS between player (-2, -1) and bot (2, 1.5),
        // stopping at y = 0.5 so the player's north-east beam splashes openly at (0.5, 1.5).
        box_fill(&mut still, concrete, (-4, -60, 0), (4, 16, 64));
        let mut world = world_with(content, still);
        crate::nav::build(&mut world, Vec2::splat(10.0));

        let player = crate::body::spawn(&mut world, glam::Vec3::new(-2.0, -1.0, 0.0), 0.78);
        world.player = Some(player);
        world.people.get_mut(player).unwrap().torch = true;
        world.people.get_mut(player).unwrap().intent.aim = Vec2::new(0.5, 1.5);

        let bot = crate::body::spawn(
            &mut world,
            glam::Vec3::new(3.0, 1.5, 0.0),
            std::f32::consts::PI,
        );
        let arch = world.content.archetype("enemy.rifleman").unwrap().clone();
        crate::loadout::issue(&mut world, bot, &arch.kit, 19).unwrap();
        let mut mind = super::mind::Mind::new(
            &arch,
            super::mind::Posture::Guard { face: Vec2::new(-4.0, 1.5) },
            Vec2::new(3.0, 1.5),
            -Vec2::X,
            19,
        );
        mind.alert = false;
        mind.alert_s = 0.0;
        world.bots.minds.push((bot, mind));
        crate::body::walk::place(&mut world);
        // Ensure player is NOT directly visible to bot.
        let looker = crate::sight::looker(&world, bot).unwrap();
        assert!(
            crate::sight::seen(&world, (&looker, bot), player).is_none(),
            "wall must hide player from direct bot sight"
        );
        // Step enough ticks for bot to think.
        for _ in 0..8 {
            world.step();
        }
        let m = world.bots.mind(bot).unwrap();
        assert!(m.alert_s > 0.0, "bot should alert when enemy torch beam splashes in view");
        assert!(m.belief().is_some(), "bot should gain an uncertain contact from sweeping torch");
    }

    #[test]
    fn friendly_man_down_callout_breaks_passive_hold() {
        let (mut world, _me, hostile, _off) = duel(1, Vec2::new(6.0, 0.0));
        let team = world.people.get(hostile).unwrap().team;
        let hostile_at = world.people.get(hostile).unwrap().at;
        let ally = crate::body::spawn(&mut world, hostile_at + glam::Vec3::X * 5.0, 0.0);
        world.people.get_mut(ally).unwrap().team = team;
        {
            let (_, mind) = world
                .bots
                .minds
                .iter_mut()
                .find(|(p, _)| *p == hostile)
                .unwrap();
            mind.holds = true;
            mind.sees = false;
            mind.alert_s = 0.0;
        }
        let ear = world.people.get(hostile).unwrap().at + glam::Vec3::Z * 1.5;
        let sound = crate::hearing::Sound {
            at: ear + glam::Vec3::X * 5.0,
            db: 88.0,
            maker: Some(ally),
            callout: Some((crate::event::CalloutKind::ManDown, Vec2::Y)),
            breach: false,
            near_miss: false,
        };
        super::heard(&mut world, hostile, ear, &sound);
        let mind = world.bots.mind(hostile).unwrap();
        assert!(!mind.holds, "nearby ManDown callout breaks passive hold");
        assert!(mind.alert_s > 0.0, "nearby ManDown callout alerts squadmate");
    }

    fn over_duels<T: Send>(
        seeds: std::ops::RangeInclusive<u32>,
        f: impl Fn(u32) -> T + Sync,
    ) -> Vec<(u32, T)> {
        let seeds: Vec<u32> = seeds.collect();
        work::par_map(&seeds, &work::Budget::process(), |&k| (k, f(k)))
            .into_iter()
            .map(|made| made.expect("a duel panicked"))
            .collect()
    }

    /// `seed`'s player, and one hostile `off` (m) from them (flipped vertically
    /// if `at + off` would land past the field's berm), alert, at its post,
    /// looking at them; every other hostile laid dead; a 1920 x 1080 screen's
    /// camera (30 x 17 m each way) round the player.
    fn duel(seed: u32, off: Vec2) -> (World, PersonId, PersonId, Vec2) {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).unwrap());
        let mut world = crate::map::world(content, seed, Some("open")).unwrap();
        let me = world.player.unwrap();
        let at = world.people.get(me).unwrap().at;
        let clear_off = |o: Vec2| {
            let p = at.truncate() + o;
            world.nav.open(p) && world.nav.grid_los(at.truncate(), p)
        };
        let off = if clear_off(off) {
            off
        } else {
            Vec2::new(off.x, -off.y)
        };
        let others: Vec<PersonId> = world
            .people
            .iter()
            .map(|(id, _)| id)
            .filter(|&id| id != me)
            .collect();
        let (hostile, rest) = others.split_first().unwrap();
        for &id in rest {
            world.people.get_mut(id).unwrap().health.dead = Some(Death::Hit);
        }
        world.people.get_mut(*hostile).unwrap().at = at + off.extend(0.0);
        let (_, mind) = world
            .bots
            .minds
            .iter_mut()
            .find(|(p, _)| p == hostile)
            .unwrap();
        (mind.alert, mind.holds, mind.look) = (true, true, -off.normalize());
        mind.posture = super::Posture::Ambush;
        mind.home = (at + off.extend(0.0)).truncate();
        world.bots.shown = Some(super::Shown {
            centre: at.truncate(),
            half: Vec2::new(30.0, 17.0),
        });
        crate::body::walk::place(&mut world);
        (world, me, *hostile, off)
    }

    /// The player looking at `toward` (m from them) for `seconds`, or with
    /// `to_the_first` only until `by` first fires: the shots `by` fired,
    /// and of those, how many while the player could not see it.
    fn shots(
        world: &mut World,
        (me, by): (PersonId, PersonId),
        toward: Vec2,
        seconds: u32,
        to_the_first: bool,
    ) -> (usize, usize) {
        let (mut all, mut unseen) = (0, 0);
        for _ in 0..seconds * crate::STEPS_PER_S {
            let p = world.people.get_mut(me).unwrap();
            p.intent.aim = p.at.truncate() + toward;
            world.step();
            let fired = world
                .events
                .iter()
                .filter(|e| matches!(e, Event::Shot { by: b, .. } if *b == by))
                .count();
            all += fired;
            if !super::player_sees(world, by) {
                unseen += fired;
            }
            if to_the_first && all > 0 {
                break;
            }
        }
        (all, unseen)
    }

    /// Fair at every step, not only at a bot's thought (every
    /// `THINK_EVERY` steps): a hostile holding its trigger (a burst) when
    /// the picture changes under it (the player zooms in, the window
    /// shrinks) lets go the very step it leaves the picture. On every seed
    /// of `seeds`, a hostile 8 m off fires within 8 s while seen, then never
    /// once the picture leaves it (it leaves at the hostile's first shot).
    fn a_held_trigger_lets_go(seeds: std::ops::RangeInclusive<u32>) {
        let faults: Vec<(u32, String)> = over_duels(seeds, |seed| {
            let (mut world, me, hostile, off) = duel(seed, Vec2::new(0.0, 8.0));
            let (fired, _) = shots(&mut world, (me, hostile), off, 8, true);
            if fired == 0 {
                return Some("seen, it never fired".to_string());
            }
            // The picture zoomed in to a few metres round the player.
            let at = world.people.get(me).unwrap().at.truncate();
            world.bots.shown = Some(super::Shown {
                centre: at,
                half: Vec2::new(3.3, 1.9),
            });
            for _ in 0..super::THINK_EVERY * 3 {
                // Its last thought's burst still held, whatever step it is.
                world.people.get_mut(hostile).unwrap().intent.trigger = true;
                world.step();
                if world.people.get(hostile).unwrap().intent.trigger {
                    return Some(format!(
                        "step {}: the trigger held off the picture",
                        world.steps
                    ));
                }
                let shot = world
                    .events
                    .iter()
                    .any(|e| matches!(e, Event::Shot { by, .. } if *by == hostile));
                if shot {
                    return Some(format!("step {}: it fired off the picture", world.steps));
                }
            }
            None
        })
        .into_iter()
        .filter_map(|(seed, fault)| Some((seed, fault?)))
        .collect();
        assert!(faults.is_empty(), "{faults:?}");
    }

    #[test]
    fn a_held_trigger_lets_go_the_step_the_shooter_leaves_the_picture() {
        a_held_trigger_lets_go(DUELS);
    }

    /// Fair: nobody is shot by someone the player cannot see. A hostile on
    /// the screen but in the fog (16 m behind the player, past their near
    /// circle) holds its fire: it comes on, and fires only once it is seen.
    /// On every seed of `seeds`: it never fires from the fog in 8 s, and
    /// once the player turns to it, it fires within 8 s.
    fn a_hostile_fires_only_while_seen(seeds: std::ops::RangeInclusive<u32>) {
        let duels = over_duels(seeds, |seed| {
            let (mut world, me, hostile, off) = duel(seed, Vec2::new(0.0, -16.0));
            let (_, unseen) = shots(&mut world, (me, hostile), -off, 8, false);
            let (fired, _) = shots(&mut world, (me, hostile), off, 8, true);
            (unseen, fired)
        });
        println!("seed (shots from the fog, shots seen): {duels:?}");
        let fogged: Vec<u32> = duels
            .iter()
            .filter(|(_, (u, _))| *u > 0)
            .map(|(k, _)| *k)
            .collect();
        let held: Vec<u32> = duels
            .iter()
            .filter(|(_, (_, f))| *f == 0)
            .map(|(k, _)| *k)
            .collect();
        assert!(
            fogged.is_empty(),
            "hostiles fired from the fog on seeds: {fogged:?}"
        );
        assert!(
            held.is_empty(),
            "seen hostiles never fired on seeds: {held:?}"
        );
    }

    #[test]
    fn a_hostile_fires_only_while_the_player_sees_it() {
        a_hostile_fires_only_while_seen(DUELS);
    }

    pub(super) fn load_content() -> Arc<Content> {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        Arc::new(Content::load(&data).unwrap())
    }

    pub(super) fn box_fill(
        still: &mut voxphys::matter::Object,
        mat: voxphys::matter::MaterialId,
        lo: (i32, i32, i32),
        hi: (i32, i32, i32),
    ) {
        let v = Some(voxphys::matter::Voxel::new(mat, 0));
        for z in lo.2..=hi.2 {
            for y in lo.1..=hi.1 {
                for x in lo.0..=hi.0 {
                    still.set(glam::IVec3::new(x, y, z), v);
                }
            }
        }
    }

    pub(super) fn world_with(content: Arc<Content>, still: voxphys::matter::Object) -> World {
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        World::new(content, physics)
    }

    #[test]
    fn rifle_penetrates_drywall_but_not_thick_concrete() {
        let content = load_content();
        let drywall = content.materials.id("drywall").unwrap();
        let concrete = content.materials.id("concrete").unwrap();
        let mut still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        // Thin drywall partition at x = 0 (2 voxels = 0.1 m) at y near 0.
        box_fill(&mut still, drywall, (0, -20, 0), (1, 20, 40));
        // Thick concrete wall at x = 0 (12 voxels = 0.6 m) at y near +5 m (y = 80..120).
        box_fill(&mut still, concrete, (0, 80, 0), (11, 120, 40));
        let mut world = world_with(content, still);

        let shooter = crate::body::spawn(&mut world, glam::Vec3::new(-3.0, 0.0, 0.0), 0.0);
        let arch = world.content.archetype("enemy.rifleman").unwrap().clone();
        crate::loadout::issue(&mut world, shooter, &arch.kit, 7).unwrap();
        let gun = crate::items::in_hands(&world.items, shooter).unwrap();
        let skip = std::collections::HashSet::new();

        assert!(
            crate::rounds::can_penetrate(
                &world,
                gun,
                (glam::Vec3::new(-2.0, 0.0, 1.2), glam::Vec3::X, 6.0),
                &skip
            ),
            "rifle should penetrate thin drywall partition"
        );
        assert!(
            !crate::rounds::can_penetrate(
                &world,
                gun,
                (glam::Vec3::new(-2.0, 5.0, 1.2), glam::Vec3::X, 6.0),
                &skip
            ),
            "rifle must not penetrate 0.6 m thick concrete wall"
        );
    }

    #[test]
    fn bot_flees_live_grenade() {
        let content = load_content();
        let floor = content.materials.id("concrete").unwrap();
        let mut still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        box_fill(&mut still, floor, (-100, -100, -1), (100, 100, -1));
        let mut world = world_with(content, still);
        crate::nav::build(&mut world, Vec2::splat(15.0));

        let bot = crate::body::spawn(&mut world, glam::Vec3::new(0.0, 0.0, 0.0), 0.0);
        let arch = world.content.archetype("enemy.rifleman").unwrap().clone();
        crate::loadout::issue(&mut world, bot, &arch.kit, 11).unwrap();
        world.bots.minds.push((
            bot,
            super::mind::Mind::new(&arch, super::mind::Posture::Free, Vec2::ZERO, Vec2::X, 11),
        ));
        // Spawn a lit frag grenade 2 m east of the bot.
        let frag_def = world
            .content
            .items()
            .find_map(|(id, d)| {
                d.grenade()
                    .filter(|g| g.kind == crate::content::items::GrenadeKind::Frag)
                    .map(|_| id)
            })
            .unwrap();
        let gpos = glam::Vec3::new(2.0, 0.0, 0.2);
        let g = world.items.insert(crate::items::Item::new(
            frag_def,
            crate::items::Place::Ground(gpos),
        ));
        let steel = world.content.materials.id("mild steel").unwrap();
        let obj = crate::body::model::block(glam::Vec3::splat(0.1), steel);
        let body = world.physics.add(
            obj,
            voxphys::matter::Pose::new(gpos, glam::Quat::IDENTITY),
            voxphys::Kind::Dynamic,
        );
        if let Some(it) = world.items.get_mut(g) {
            it.body = Some(body);
            it.lit = Some((world.steps + 180, bot));
        }
        crate::body::walk::place(&mut world);
        let start = world.people.get(bot).unwrap().at.truncate();
        for _ in 0..30 {
            world.step();
        }
        let end = world.people.get(bot).unwrap().at.truncate();
        let grenade_at = Vec2::new(2.0, 0.0);
        assert!(
            end.distance(grenade_at) > start.distance(grenade_at) + 0.5,
            "bot should flee away from live grenade (start d={:.2}, end d={:.2})",
            start.distance(grenade_at),
            end.distance(grenade_at)
        );
    }

    #[test]
    fn bot_crouches_behind_low_cover_and_leans_to_open_corner_side() {
        let content = load_content();
        let concrete = content.materials.id("concrete").unwrap();
        let mut still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        // Floor
        box_fill(&mut still, concrete, (-120, -120, -1), (120, 120, -1));
        // Low wall (0.85 m = 17 voxels) at x = 0..5 across y = -20..20
        box_fill(&mut still, concrete, (0, -20, 0), (5, 20, 16));
        let mut world = world_with(content.clone(), still);
        crate::nav::build(&mut world, Vec2::splat(15.0));

        // Bot stands behind low cover at (-0.65, 0.0), facing foe at (+6.0, 0.0), shaken/reloading -> must crouch.
        let bot = crate::body::spawn(&mut world, glam::Vec3::new(-0.65, 0.0, 0.0), 0.0);
        let foe = crate::body::spawn(
            &mut world,
            glam::Vec3::new(6.0, 0.0, 0.0),
            std::f32::consts::PI,
        );
        world.player = Some(foe);
        let arch = world.content.archetype("enemy.rifleman").unwrap().clone();
        crate::loadout::issue(&mut world, bot, &arch.kit, 19).unwrap();
        let mut mind = super::mind::Mind::new(
            &arch,
            super::mind::Posture::Guard {
                face: Vec2::new(6.0, 0.0),
            },
            Vec2::new(-0.65, 0.0),
            Vec2::X,
            19,
        );
        mind.alert = true;
        mind.shaken_s = 1.0;
        mind.contacts.push(super::mind::Contact {
            person: Some(foe),
            friend: false,
            at: Vec2::new(6.0, 0.0),
            z: Some(1.1),
            seen_s: 0.0,
            heard_s: 0.0,
            sees: true,
            noticing: 1.0,
        });
        world.bots.minds.push((bot, mind));
        crate::body::walk::place(&mut world);
        for _ in 0..super::THINK_EVERY * 2 {
            world.step();
        }
        assert_eq!(
            world.people.get(bot).unwrap().intent.stance,
            crate::intent::Stance::Crouch,
            "bot taking cover behind low wall while shaken should crouch"
        );

        // Now test a tall solid corner wall (2.2 m = 44 voxels) covering y >= 0, open to the RIGHT (-Y) when facing +X.
        let mut still2 = voxphys::matter::Object::new(crate::map::VOXEL_M);
        box_fill(&mut still2, concrete, (-120, -120, -1), (120, 120, -1));
        box_fill(&mut still2, concrete, (0, 0, 0), (5, 40, 44));
        let mut world2 = world_with(content, still2);
        crate::nav::build(&mut world2, Vec2::splat(15.0));
        let bot2 = crate::body::spawn(&mut world2, glam::Vec3::new(-0.65, 0.25, 0.0), 0.0);
        let foe2 = crate::body::spawn(
            &mut world2,
            glam::Vec3::new(6.0, 0.25, 0.0),
            std::f32::consts::PI,
        );
        world2.player = Some(foe2);
        crate::loadout::issue(&mut world2, bot2, &arch.kit, 23).unwrap();
        let mut mind2 = super::mind::Mind::new(
            &arch,
            super::mind::Posture::Guard {
                face: Vec2::new(6.0, 0.25),
            },
            Vec2::new(-0.65, 0.25),
            Vec2::X,
            23,
        );
        mind2.alert = true;
        mind2.contacts.push(super::mind::Contact {
            person: Some(foe2),
            friend: false,
            at: Vec2::new(6.0, 0.25),
            z: Some(1.1),
            seen_s: 0.0,
            heard_s: 0.0,
            sees: true,
            noticing: 1.0,
        });
        world2.bots.minds.push((bot2, mind2));
        crate::body::walk::place(&mut world2);
        for _ in 0..super::THINK_EVERY * 2 {
            world2.step();
        }
        let lean = world2.people.get(bot2).unwrap().intent.lean;
        assert!(
            lean > 0.0,
            "bot at corner open on its right must lean right (+1.0), got {lean}"
        );
    }

    #[test]
    fn shattered_lamp_prompts_alert_bot_to_activate_torch() {
        let content = load_content();
        let concrete = content.materials.id("concrete").unwrap();
        let mut still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        box_fill(&mut still, concrete, (-120, -120, -1), (120, 120, -1));
        let mut world = world_with(content.clone(), still);
        crate::nav::build(&mut world, Vec2::splat(15.0));
        let bot = crate::body::spawn(&mut world, glam::Vec3::new(0.0, 0.0, 0.0), 0.0);
        let foe = crate::body::spawn(&mut world, glam::Vec3::new(10.0, 0.0, 0.0), std::f32::consts::PI);
        world.player = Some(foe);
        let arch = content.archetype("enemy.rifleman").unwrap().clone();
        crate::loadout::issue(&mut world, bot, &arch.kit, 31).unwrap();
        let mut mind = super::mind::Mind::new(
            &arch,
            super::mind::Posture::Guard { face: Vec2::new(10.0, 0.0) },
            Vec2::ZERO,
            Vec2::X,
            31,
        );
        mind.alert = true;
        mind.plan = super::Plan::Search;
        mind.contacts.push(super::mind::Contact {
            person: Some(foe),
            friend: false,
            at: Vec2::new(10.0, 0.0),
            z: Some(1.1),
            seen_s: 0.5,
            heard_s: 0.1,
            sees: false,
            noticing: 1.0,
        });
        world.bots.minds.push((bot, mind));
        world.lamps.push(crate::world::Lamp {
            at: glam::Vec3::new(2.0, 0.0, 2.25),
            kind: crate::world::LampKind::Warm,
            half_angle: 0.9,
            intensity: 1.0,
            alive: false,
        });
        world.people.get_mut(bot).unwrap().torch = false;
        crate::body::walk::place(&mut world);
        for _ in 0..super::THINK_EVERY * 2 {
            world.step();
        }
        assert!(
            world.people.get(bot).unwrap().torch,
            "alert bot near shattered overhead lamp should switch on its tactical torch"
        );
    }

    #[test]
    fn wall_breach_bumps_nav_topology_and_unblocks_bot_route() {
        let content = load_content();
        let floor = content.materials.id("concrete").unwrap();
        let drywall = content.materials.id("drywall").unwrap();
        let mut still = voxphys::matter::Object::new(crate::map::VOXEL_M);
        box_fill(&mut still, floor, (-160, -160, -1), (160, 160, -1));
        box_fill(&mut still, drywall, (0, -160, 0), (2, 160, 75));
        let mut world = world_with(content.clone(), still);
        crate::nav::build(&mut world, Vec2::splat(5.0));

        let bot = crate::body::spawn(&mut world, glam::Vec3::new(-2.5, 0.0, 0.0), 0.0);
        let foe = crate::body::spawn(&mut world, glam::Vec3::new(2.5, 0.0, 0.0), std::f32::consts::PI);
        world.player = Some(foe);
        let arch = content.archetype("enemy.rifleman").unwrap().clone();
        crate::loadout::issue(&mut world, bot, &arch.kit, 41).unwrap();
        let mut mind = super::mind::Mind::new(
            &arch,
            super::mind::Posture::Free,
            Vec2::new(-2.5, 0.0),
            Vec2::X,
            41,
        );
        mind.alert = true;
        mind.plan = super::Plan::Search;
        mind.contacts.push(super::mind::Contact {
            person: Some(foe),
            friend: false,
            at: Vec2::new(2.5, 0.0),
            z: Some(1.1),
            seen_s: 0.2,
            heard_s: 0.2,
            sees: false,
            noticing: 1.0,
        });
        world.bots.minds.push((bot, mind));
        crate::body::walk::place(&mut world);

        for _ in 0..super::THINK_EVERY {
            world.step();
        }
        let rev_before = world.nav.topology_rev();
        assert!(
            world.bots.minds[0].1.route.failed,
            "sealed wall must initially produce a failed route"
        );

        let mut breach = Vec::new();
        for x in 0..=2 {
            for y in -20..=20 {
                for z in 0..=75 {
                    breach.push(glam::IVec3::new(x, y, z));
                }
            }
        }
        world.physics.knock(voxphys::Owner::Still, &breach, voxphys::Owner::Body);
        world.changes.log(Vec2::new(-0.1, -0.7), Vec2::new(0.2, 0.7));

        for _ in 0..super::THINK_EVERY {
            world.step();
        }
        assert!(
            world.nav.topology_rev() > rev_before,
            "opening a passable wall breach must bump Nav::topology_rev"
        );
        assert!(
            !world.bots.minds[0].1.route.failed,
            "bot must immediately clear stale failed route and exploit fresh wall breach"
        );
    }
}
