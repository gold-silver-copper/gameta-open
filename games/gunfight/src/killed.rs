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

/// A grenade gone off (`Event::Blast`), as the screen remembers it: who
/// threw it, what it was, where and when. The run's last hit names the
/// thrower and the step; a hit this soon after the thrower's blast was its
/// fragments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    pub by: PersonId,
    pub item: Option<DefId>,
    pub at: Vec3,
    pub step: u64,
}

/// A fragment flies under this long (steps).
const FRAGMENT_STEPS: u64 = 30;

/// The step just taken's last blast, if one went off.
pub fn blast(world: &World) -> Option<Blast> {
    world.events.iter().rev().find_map(|e| match *e {
        Event::Blast { by, item, at } => {
            let item = world.items.get(item).map(|i| i.def);
            Some(Blast {
                by,
                item,
                at,
                step: world.steps,
            })
        }
        _ => None,
    })
}

/// The page's lines: the cause, how long, what hit, how far, where it bled.
pub fn lines(world: &World, line: &Line, blast: Option<Blast>) -> Vec<String> {
    let Some(Ending::Lost { death, hit, .. }) = line.ended else {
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
    if let Some(hit) = hit {
        let whose = if Some(hit.by) == subject {
            "your own"
        } else if world.bots.mind(hit.by).is_some_and(|m| m.hostile) {
            "a hostile's"
        } else {
            "a friend's"
        };
        let name = |d: gunfight_sim::DefId| world.content.item(d).map(|d| d.name.clone());
        let player_at = player.map(|p| p.at);
        // The hurter's grenade gone off just before: its fragments.
        let grenade = blast.filter(|b| {
            b.by == hit.by && hit.step >= b.step && hit.step - b.step <= FRAGMENT_STEPS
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
