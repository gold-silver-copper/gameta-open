//! What a promise is worth to a court, and what the coming year looks like from inside one. The
//! bots decide by this and the player's screen shows it, so the reasons given are the reasons.

use super::{Good, Goods, Load, Pact, Seat, Seats, World};

/// What a load is worth when nobody is short of it.
pub fn plain(good: Good) -> f32 {
    match good {
        Good::Grain => 1.0,
        Good::Copper => 1.2,
        Good::Tin => 2.4,
        Good::Finery => 1.5,
        Good::Water => 2.0,
    }
}

/// Every court's needs, income and stores, worked out once for all the questions of a year.
#[derive(Clone, Debug)]
pub struct Ledger {
    pub needs: Seats<Goods<f32>>,
    /// Made in an ordinary year, with every live promise kept.
    pub income: Seats<Goods<f32>>,
    pub stock: Seats<Goods<f32>>,
}

impl Ledger {
    pub fn of(w: &World) -> Ledger {
        let needs = Seats::from_fn(|s| {
            if w.palaces[s].standing() {
                w.needs(s)
            } else {
                Goods::default()
            }
        });
        let income = Seats::from_fn(|s| {
            if !w.palaces[s].standing() {
                return Goods::default();
            }
            let mut made = w.yields(s);
            // Two years of omens, and an ordinary one after them.
            let region = s.site().region;
            let sky = (w.omens.now[region] + w.omens.next[region] + 1.0) / 3.0;
            made[Good::Grain] = w.harvest(s, sky);
            made
        });
        let mut l = Ledger {
            needs,
            income,
            stock: Seats::from_fn(|s| w.palaces[s].store),
        };
        for t in w.tablets.iter().filter(|t| t.sealed()) {
            l.enter(t);
        }
        l
    }

    /// Writes a promise into both courts' books, so that the next is weighed after it.
    pub fn enter(&mut self, t: &super::Tablet) {
        for giver in [t.from, t.to] {
            if let Some(l) = t.gives(giver) {
                self.income[giver][l.good] -= f32::from(l.amount);
                self.income[t.other(giver)][l.good] += f32::from(l.amount) * 0.9;
            }
        }
    }

    /// How dear one more load is to a court that already has `more`: from almost nothing to
    /// two and a half times the plain price.
    pub fn price(&self, seat: Seat, good: Good, more: f32) -> f32 {
        if good == Good::Water {
            return plain(good);
        }
        // Nobody has enough gold: a court goes on wanting finery long after it has what it uses.
        let greed = if good == Good::Finery { 3.5 } else { 1.0 };
        let need = self.needs[seat][good].max(0.8) * greed;
        let (income, stock) = (self.income[seat][good], self.stock[seat][good]);
        let ease = (income + more + 0.15 * stock) / need;
        plain(good) * (2.3 - 1.5 * ease).clamp(0.1, 2.5)
    }

    /// The worth of so much more (or less) of it every year.
    pub fn worth(&self, seat: Seat, load: Load, gets: bool) -> f32 {
        let amount = f32::from(load.amount);
        if load.good == Good::Water {
            // The river, in loads of grain.
            let share = if gets { 0.12 } else { 0.07 };
            let grain = self.needs[seat][Good::Grain] * share;
            return if amount > 0.0 {
                grain * self.price(seat, Good::Grain, 0.0)
            } else {
                0.0
            };
        }
        let half = if gets { amount * 0.45 } else { -amount * 0.5 };
        amount * if gets { 0.9 } else { 1.0 } * self.price(seat, load.good, half)
    }

    /// Spare above need, or lack below it, in a year.
    pub fn spare(&self, seat: Seat, good: Good) -> f32 {
        self.income[seat][good] + 0.1 * self.stock[seat][good] - self.needs[seat][good]
    }
}

impl World {
    /// How far a court leans towards a pact with `other`: above 0 it gains. Trust in the other
    /// weighs what it is to receive, never what it must give.
    pub fn leaning(&self, l: &Ledger, seat: Seat, other: Seat, pact: &Pact, writer: bool) -> f32 {
        let trust = self.trust[other][seat];
        match pact {
            Pact::Trade { give, take } => {
                let (gives, gets) = if writer { (give, take) } else { (take, give) };
                let size = 0.05 * l.needs[seat][Good::Grain].max(1.0);
                (l.worth(seat, *gets, true) * (0.45 + 0.55 * trust) - l.worth(seat, *gives, false))
                    / size.max(0.3)
            }
            Pact::Brothers => {
                let help = self.fighters(other) / self.fighters(seat).max(0.1);
                let bread = l.spare(other, Good::Grain) / l.needs[seat][Good::Grain].max(1.0);
                let load =
                    -(l.spare(other, Good::Grain).min(0.0)) / l.needs[seat][Good::Grain].max(1.0);
                2.2 * trust - 1.3 + 0.35 * help.min(2.0) + 0.5 * bread.clamp(-0.5, 1.0) - 0.8 * load
            }
        }
    }

    /// The best trade `seat` could write to `other`: what it lacks most of what the other can
    /// spare, for the least the other would take. None when there is nothing in it for both.
    pub fn suggest(&self, l: &Ledger, seat: Seat, other: Seat) -> Option<(Pact, f32)> {
        self.suggest_for(l, seat, other, 0.35)
    }

    /// As [`World::suggest`], where the other must lean towards it by `margin`: what one court
    /// guesses of another's books may be wrong by as much.
    pub fn suggest_for(
        &self,
        l: &Ledger,
        seat: Seat,
        other: Seat,
        margin: f32,
    ) -> Option<(Pact, f32)> {
        let mut best: Option<(Pact, f32)> = None;
        for want in Good::ALL {
            let (spare, lack) = (l.spare(other, want), -l.spare(seat, want));
            let amount = match want {
                Good::Water => {
                    if other.upstream_of(seat) {
                        1.0
                    } else {
                        0.0
                    }
                }
                // A year's lack, or half a year's use to put by when nothing is lacking.
                _ => lack.max(0.25 * l.needs[seat][want]).min(spare).min(16.0),
            };
            // (Loads are whole: a small court's need of most of one is a need of one.)
            if amount < 0.6 || spare.max(amount) < 1.0 || self.has_water(seat, other, want) {
                continue;
            }
            let take = Load {
                good: want,
                amount: (amount + 0.6).min(spare.max(1.0)) as u8,
            };
            for pay in Good::ALL {
                let water = pay == Good::Water;
                if pay == want
                    || (water && (!seat.upstream_of(other) || self.has_water(other, seat, pay)))
                {
                    continue;
                }
                let most = if water {
                    1
                } else {
                    l.spare(seat, pay).clamp(0.0, 16.0) as u8
                };
                for amount in 1..=most {
                    let pact = Pact::Trade {
                        give: Load { good: pay, amount },
                        take,
                    };
                    if self.leaning(l, other, seat, &pact, false) < margin {
                        continue;
                    }
                    let mine = self.leaning(l, seat, other, &pact, true);
                    if mine > best.map_or(0.0, |(_, v)| v) {
                        best = Some((pact, mine));
                    }
                    break;
                }
            }
        }
        best
    }

    /// Whether `taker` already has the river promised by `giver`.
    fn has_water(&self, taker: Seat, giver: Seat, good: Good) -> bool {
        good == Good::Water
            && self.tablets.iter().any(|t| {
                t.has(taker)
                    && t.gives(giver).is_some_and(|l| l.good == Good::Water)
                    && t.has(giver)
            })
    }

    /// The coming year for one court, by the rules that will decide it and the omens' word for
    /// the rain.
    pub fn forecast(&self, seat: Seat) -> Forecast {
        let p = &self.palaces[seat];
        let mut f = Forecast {
            need: p.people()
                * if p.rationing {
                    1.0 - self.rules.ration
                } else {
                    1.0
                },
            ..Forecast::default()
        };
        if !p.standing() {
            return f;
        }
        f.harvest = self.harvest(seat, self.omens.now[seat.site().region]);
        f.stored = p.store[Good::Grain];
        for t in self.desk(seat).filter(|t| t.sealed()) {
            for giver in [t.from, t.to] {
                let Some(l) = t.gives(giver).filter(|l| l.good == Good::Grain) else {
                    continue;
                };
                let held =
                    *t.withheld.side(t.from == giver) || p.shut || self.palaces[t.other(seat)].shut;
                let amount = if held { 0.0 } else { f32::from(l.amount) };
                if giver == seat {
                    f.owed += amount;
                } else {
                    f.due += amount * self.arrives(giver, seat);
                }
            }
        }
        let left = f.stored + f.harvest + f.due - f.owed - f.need;
        f.left = left.max(0.0);
        f.hunger = (-left / f.need.max(0.01)).clamp(0.0, 1.0);
        for b in self.bands.iter().filter(|b| b.to == seat) {
            let (plundered, burned) = self.danger(b, seat);
            f.plundered = f.plundered.max(plundered);
            f.burned = f.burned.max(burned);
        }
        f
    }
}

/// A court's year ahead, in loads of grain.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Forecast {
    pub stored: f32,
    pub harvest: f32,
    pub due: f32,
    pub owed: f32,
    pub need: f32,
    pub left: f32,
    /// Share of the people who will find nothing.
    pub hunger: f32,
    /// Chances against the largest band that comes, if it is refused and attacks.
    pub plundered: f32,
    pub burned: f32,
}
