//! A campaign: one world, a cable room each, and the orders that made it.

use super::atlas::{By, Power};
use super::bots::{Bot, Style, cabinets};
use super::desk::Desk;
use super::orders::Order;
use super::rules::Rules;
use super::world::{Reveal, World};
use seed::Rng;
use serde::{Deserialize, Serialize};

/// A campaign that can be played, saved and copied. It gives out the player's
/// [`Desk`] and, when all is over, the [`Reveal`].
#[derive(Clone, Debug)]
pub struct Game {
    pub(super) world: World,
    pub(super) bots: By<Option<Bot>>,
    pub(super) seed: u64,
    player: Power,
    diary: Vec<(u32, Order)>,
}

/// A campaign on paper: played again from these it comes out the same.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Save {
    pub version: u32,
    pub seed: u64,
    pub player: Power,
    pub now: u32,
    pub orders: Vec<(u32, Order)>,
}

pub const VERSION: u32 = 1;

impl Game {
    pub fn new(seed: u64, player: Power) -> Game {
        let mut styles = By([None; 4]);
        for (p, s) in cabinets(seed, player) {
            styles[p] = Some(s);
        }
        let mut g = Game::with(seed, styles, Rules::default(), true);
        g.player = player;
        g
    }

    /// Any mixture of bots under any rules: what the evidence plays.
    pub(super) fn with(seed: u64, styles: By<Option<Style>>, rules: Rules, record: bool) -> Game {
        Game {
            world: World::new(seed, rules, record),
            bots: By::from_fn(|p| styles[p].map(Bot::new)),
            seed,
            player: Power::Britain,
            diary: Vec::new(),
        }
    }

    pub fn player(&self) -> Power {
        self.player
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// What the player's cable room knows. There is no way to ask for more.
    pub fn desk(&self) -> &Desk {
        self.world.desk(self.player)
    }

    /// Who runs the rival cabinets: told at the end.
    pub fn cabinets(&self) -> Option<Vec<(Power, Style)>> {
        self.reveal().map(|_| cabinets(self.seed, self.player))
    }

    pub fn order(&mut self, order: Order) -> bool {
        let done = self.world.order(self.player, order);
        if done {
            self.diary.push((self.world.now(), order));
        }
        done
    }

    /// Six hours pass everywhere.
    pub fn tick(&mut self) {
        self.world.tick();
        let now = u64::from(self.world.now());
        for p in Power::ALL {
            let Some(bot) = &mut self.bots[p] else {
                continue;
            };
            let mut rng = Rng::stream(self.seed ^ 0xB07, now, p as u64);
            for o in bot.act(self.world.desk(p), &mut rng) {
                self.world.order(p, o);
            }
        }
    }

    pub fn over(&self) -> bool {
        self.world.over() || self.desk().standing[self.player] <= 0
    }

    pub fn reveal(&self) -> Option<&Reveal> {
        self.world.reveal()
    }

    /// Let the other cabinets play the rest out, after ours has fallen.
    pub fn finish(&mut self) {
        while !self.world.over() {
            self.tick();
        }
    }

    pub fn save(&self) -> Save {
        Save {
            version: VERSION,
            seed: self.seed,
            player: self.player,
            now: self.world.now(),
            orders: self.diary.clone(),
        }
    }

    /// Play a saved campaign again up to where it was left.
    pub fn load(save: &Save) -> Option<Game> {
        if save.version != VERSION {
            return None;
        }
        let mut g = Game::new(save.seed, save.player);
        let mut orders = save.orders.iter().peekable();
        loop {
            while let Some((_, o)) = orders.next_if(|(t, _)| *t <= g.world.now()) {
                g.order(*o);
            }
            if g.world.now() >= save.now || g.world.over() {
                return Some(g);
            }
            g.tick();
        }
    }
}
