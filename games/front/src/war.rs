//! A campaign as it is played: the table, who the player is, every order
//! given, and the film of the front that the ending shows.

use crate::bots::{Bot, Style, Table};
use crate::sim::{Field, GREAT, Land, News, Order, Rules, Sim};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Days between two frames of the film.
pub const FRAME: u32 = 4;

/// The film of a war: who held what every few days.
#[derive(Clone, Debug, Default)]
pub struct Film {
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug)]
pub struct Frame {
    pub day: u32,
    pub owner: Arc<Field<u8>>,
    pub standing: [f32; GREAT],
}

impl Film {
    fn shoot(&mut self, sim: &Sim) {
        self.frames.push(Frame {
            day: sim.day,
            owner: Arc::new(sim.owner.clone()),
            standing: std::array::from_fn(|p| sim.standing(p as u8)),
        });
    }

    /// The moments that decided the war: the news after which the standings
    /// moved most in the forty days that followed, in the order they came.
    pub fn moments(&self, news: &[News], most: usize) -> Vec<(News, f32)> {
        use crate::sim::Kind;
        let at = |day: u32| self.frames.iter().rev().find(|f| f.day <= day).map_or([0.0; GREAT], |f| f.standing);
        let mut found: Vec<(News, f32)> = news
            .iter()
            .filter(|n| matches!(n.kind, Kind::War | Kind::Peace | Kind::City | Kind::Pocket | Kind::Fallen | Kind::Launch))
            .map(|n| {
                let (a, b) = (at(n.day), at(n.day + 40));
                let swing: f32 = a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum();
                // An event explains a swing only if it was large itself.
                (n.clone(), swing * (0.3 + n.size.min(12.0) / 12.0))
            })
            .collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut kept: Vec<(News, f32)> = Vec::new();
        for (n, w) in found {
            if kept.len() < most && kept.iter().all(|(k, _)| k.day.abs_diff(n.day) > 25) {
                kept.push((n, w));
            }
        }
        kept.sort_by_key(|k| k.0.day);
        kept
    }
}

#[derive(Clone)]
pub struct War {
    pub table: Table,
    pub me: u8,
    pub styles: [Style; GREAT],
    /// Every order taken, by day: with the seed, the whole war.
    pub log: Vec<(u32, u8, Order)>,
    pub film: Film,
}

/// What a save keeps. The war is played again from it, not stored.
#[derive(Serialize, Deserialize)]
struct Saved {
    seed: u64,
    me: u8,
    days: f32,
    styles: [Style; GREAT],
    day: u32,
    log: Vec<(u32, u8, Order)>,
    bots: Vec<Option<Bot>>,
}

impl War {
    pub fn new(land: Arc<Land>, rules: Rules, seed: u64, me: u8, styles: [Style; GREAT]) -> War {
        let sim = Sim::new(land, Arc::new(rules), seed);
        let seats = std::array::from_fn(|p| if p == usize::from(me) { None } else { styles.get(p).copied() });
        let mut film = Film::default();
        film.shoot(&sim);
        War { table: Table::new(sim, seats), me, styles, log: Vec::new(), film }
    }

    /// Who commands the others: three ways of war, dealt by the seed.
    pub fn rivals(seed: u64) -> [Style; GREAT] {
        let mut all = [Style::Hammer, Style::Spear, Style::Jackal, Style::Planner, Style::Wall];
        seed::Rng::stream(seed, 0x51, 0).shuffle(&mut all);
        std::array::from_fn(|p| crate::sim::get2(&all, p, Style::Hammer))
    }

    pub fn sim(&self) -> &Sim {
        &self.table.sim
    }

    /// The player's order, taken or refused at once.
    pub fn order(&mut self, order: Order) -> Result<(), String> {
        self.table.sim.order(self.me, &order)?;
        self.log.push((self.table.sim.day, self.me, order));
        Ok(())
    }

    pub fn day(&mut self) {
        let today = self.table.sim.day;
        for (p, o) in self.table.day() {
            self.log.push((today, p, o));
        }
        self.film_day();
    }

    fn film_day(&mut self) {
        let sim = &self.table.sim;
        let last = self.film.frames.last().map_or(0, |f| f.day);
        if sim.day >= last + FRAME || (sim.over.is_some() && last != sim.day) {
            self.film.shoot(sim);
        }
    }

    pub fn save(&self) -> Result<String, String> {
        serde_json::to_string(&Saved {
            seed: self.table.sim.seed,
            me: self.me,
            days: self.table.sim.rules.days,
            styles: self.styles,
            day: self.table.sim.day,
            log: self.log.clone(),
            bots: self.table.bots.clone(),
        })
        .map_err(|e| e.to_string())
    }

    /// Plays a saved war again up to its last day.
    pub fn load(land: Arc<Land>, text: &str) -> Result<War, String> {
        let saved: Saved = serde_json::from_str(text).map_err(|e| format!("this save cannot be read: {e}"))?;
        if usize::from(saved.me) >= GREAT || saved.day > 5000 {
            return Err("this save cannot be read".into());
        }
        let rules = Rules { days: saved.days, ..Rules::default() };
        let mut war = War::new(land, rules, saved.seed, saved.me, saved.styles);
        let mut orders = saved.log.iter().peekable();
        loop {
            let today = war.table.sim.day;
            while let Some((_, p, o)) = orders.next_if(|o| o.0 <= today) {
                war.table.sim.order(*p, o)?;
            }
            if today >= saved.day || war.table.sim.over.is_some() {
                break;
            }
            war.table.sim.tick();
            war.film_day();
        }
        war.log = saved.log;
        war.table.bots = saved.bots;
        Ok(war)
    }
}
