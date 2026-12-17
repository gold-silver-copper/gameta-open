//! What the death page says, from the run's own record of the end
//! (`gunfight_sim::run::Ending::Lost`: the cause, the step, the last round or blow
//! that struck the player, whose, with which gun, from how far) and the
//! player's wounds.

use glam::Vec3;
use gunfight_sim::{
    DefId, Event, PersonId, World,
    body::{Death, Part},
    run::{Ending, Line},
};

/// A grenade (`Event::Blast`) or fuel drum (`Event::FuelBlast`) gone off,
/// as the screen remembers it: who threw it (if a grenade), what it was,
/// where and when. The run's last hit names the thrower and the step; a hit
/// this soon after a blast was its fragments or overpressure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    pub by: Option<PersonId>,
    pub item: Option<DefId>,
    pub at: Vec3,
    pub step: u64,
    pub fuel: bool,
}

/// A fragment or overpressure wave acts under this long (steps).
const FRAGMENT_STEPS: u64 = 30;

/// The step just taken's last blast, if one went off.
pub fn blast(world: &World) -> Option<Blast> {
    world.events.iter().rev().find_map(|e| match *e {
        Event::Blast { by, item, at } => {
            let item = world.items.get(item).map(|i| i.def);
            Some(Blast {
                by: Some(by),
                item,
                at,
                step: world.steps,
                fuel: false,
            })
        }
        Event::FuelBlast { at, .. } => Some(Blast {
            by: None,
            item: None,
            at,
            step: world.steps,
            fuel: true,
        }),
        _ => None,
    })
}

/// The page's lines: the cause, how long, what hit, how far, where it bled.
pub fn lines(world: &World, line: &Line, blast: Option<Blast>) -> Vec<String> {
    let Some(Ending::Lost { step, death, hit }) = line.ended else {
        return Vec::new();
    };
    // The life has ended and its control binding may already be vacant.
    let subject = world
        .player
        .or_else(|| world.settlement.lives.last().copied());
    let player = subject.and_then(|id| world.people.get(id));
    let cause = match death {
        Some(Death::Hit) => "Killed",
        Some(Death::Blood) => "Bled out",
        None => "Dead",
    };
    let mut lines = vec![cause.to_owned(), format!("Alive {}", clock(line.clock_s))];
    let player_at = player.map(|p| p.at);
    let fuel_blast = blast.filter(|b| {
        b.fuel
            && step >= b.step
            && step - b.step <= FRAGMENT_STEPS
            && hit.is_none_or(|h| h.step <= b.step)
    });
    if let Some(b) = fuel_blast {
        let away = player_at.map_or(0.0, |at| at.distance(b.at));
        lines.push(format!("Caught in a fuel blast, {away:.0} m away"));
    } else if let Some(hit) = hit {
        let whose = if Some(hit.by) == subject {
            "your own"
        } else if world.bots.mind(hit.by).is_some_and(|m| m.hostile) {
            "a hostile's"
        } else if world
            .people
            .get(hit.by)
            .is_some_and(|p| p.team == gunfight_sim::body::Team::Hostile)
        {
            if gunfight_sim::residents::outbreak(world) {
                "an infected's"
            } else {
                "a hostile's"
            }
        } else {
            "a friend's"
        };
        let name = |d: gunfight_sim::DefId| world.content.item(d).map(|d| d.name.clone());
        // The hurter's grenade gone off just before: its fragments.
        let grenade = blast.filter(|b| {
            !b.fuel
                && b.by == Some(hit.by)
                && hit.step >= b.step
                && hit.step - b.step <= FRAGMENT_STEPS
        });
        lines.push(match (grenade, hit.gun.and_then(name)) {
            (Some(b), _) => {
                let away = player_at.map_or(0.0, |at| at.distance(b.at));
                let what = b
                    .item
                    .and_then(name)
                    .unwrap_or_else(|| "grenade".to_owned());
                format!("Last hit by {whose} grenade, {what}, {away:.0} m away")
            }
            (None, Some(gun)) => {
                format!("Last hit by {whose} round, {gun}, from {:.0} m", hit.from_m)
            }
            (None, None) => format!("Last hit by {whose} blow, from {:.0} m", hit.from_m),
        });
    }
    if let Some(health) = player.map(|p| &p.health) {
        let mut bled: Vec<(Part, f32)> = health
            .wounds
            .iter()
            .map(|w| (w.part, w.bleed_hp_s))
            .collect();
        bled.sort_by(|a, b| b.1.total_cmp(&a.1));
        bled.dedup_by_key(|w| w.0);
        if !bled.is_empty() {
            let at: Vec<String> = bled
                .iter()
                .take(3)
                .map(|(p, _)| p.name().to_lowercase())
                .collect();
            lines.push(format!("Bled from the {}", at.join(", ")));
        }
    }
    lines
}

/// `s` seconds as minutes and seconds ("1:07").
pub fn clock(s: f32) -> String {
    let whole = s.max(0.0) as u32;
    format!("{}:{:02}", whole / 60, whole % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::Arc};

    #[test]
    fn fuel_blast_death_is_attributed_cleanly() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let mut world = gunfight_sim::map::world(content, 6, Some("office")).unwrap();
        let player_at = world.me().unwrap().at;
        let blast_at = player_at + Vec3::new(2.0, 0.0, 0.0);
        world.steps = 120;
        world.events.push(Event::FuelBlast {
            at: blast_at,
            radius_m: 4.0,
        });
        let captured = blast(&world).expect("fuel blast should be captured");
        assert!(captured.fuel);
        let line = Line {
            room: 1,
            rooms: 1,
            left: 1,
            down: 0,
            clock_s: 2.0,
            seed: 6,
            ended: Some(Ending::Lost {
                step: 120,
                death: Some(Death::Hit),
                hit: None,
            }),
        };
        let out = lines(&world, &line, Some(captured));
        assert!(
            out.iter().any(|l| l.contains("fuel blast") && l.contains("2 m away")),
            "expected fuel blast attribution, got: {out:?}"
        );
    }

    #[test]
    fn outbreak_resident_kill_is_never_blamed_on_a_friend() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data");
        let content = Arc::new(gunfight_sim::Content::load(&data).unwrap());
        let world = gunfight_sim::map::neighborhood(content, 19).unwrap();
        let player = world.player.unwrap();
        let zombie = world
            .people
            .iter()
            .find(|(id, p)| {
                *id != player
                    && p.team == gunfight_sim::body::Team::Hostile
                    && world.bots.mind(*id).is_none()
            })
            .map(|(id, _)| id)
            .expect("outbreak should contain an infected resident");
        let line = Line {
            room: 0,
            rooms: 0,
            left: 1,
            down: 0,
            clock_s: 5.0,
            seed: 19,
            ended: Some(Ending::Lost {
                step: 300,
                death: Some(Death::Hit),
                hit: Some(gunfight_sim::run::Hit {
                    by: zombie,
                    gun: None,
                    from_m: 1.0,
                    step: 300,
                }),
            }),
        };
        let out = lines(&world, &line, None);
        assert!(
            out.iter().any(|l| l.contains("an infected's blow")),
            "expected infected attribution, got: {out:?}"
        );
        assert!(
            !out.iter().any(|l| l.contains("friend")),
            "must never blame an infected kill on a friend: {out:?}"
        );
    }
}
