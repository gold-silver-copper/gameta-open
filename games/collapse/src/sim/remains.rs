//! Thirty-two centuries later: what is still in the ground, what it meant, and what is made of it.
//!
//! Two measures come out of a century. *Lived* counts people. *Remembered* counts what can still
//! be read. A town that lives on is built over and forgets; a palace that burned remembers
//! everything.

use super::{Clay, Deed, End, Fate, Monument, Pact, Seat, Tablet, World};
use serde::{Deserialize, Serialize};

/// What became of a place, for the ground's purposes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ground {
    /// Fire baked the archive and the roof fell on it.
    Burned,
    /// Left to the wind.
    Empty,
    /// Lived in ever since: dug through, built over, its stones reused.
    LivedOn,
}

/// One thing in the ground of a palace, or a copy in another's that names it.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Stone(Monument),
    /// Blocks of monuments, inside a wall.
    Spolia(u8),
    Tablet {
        tablet: Tablet,
        copy: Option<Seat>,
    },
    /// Soft clay that nobody fired: only a burned palace keeps it.
    Mud(u16),
    Ash(u16),
    /// A letter in another palace's archive that begs for help against this one.
    Letter(Seat),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub what: What,
    /// The year it went into the ground.
    pub year: u16,
    /// How much of it can be read, 0 to 1.
    pub whole: f32,
    /// What it adds to being remembered.
    pub weight: f32,
}

/// The two measures, each 0 to 100, and the one number that needs both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub lived: f32,
    pub remembered: f32,
}

impl Score {
    /// The geometric mean: twice as much of one makes up for half as much of the other, and
    /// nothing makes up for none.
    pub fn legacy(self) -> f32 {
        (self.lived * self.remembered).max(0.0).sqrt()
    }
}

impl World {
    pub fn ground(&self, seat: Seat) -> Ground {
        match self.palaces[seat].fate {
            None => Ground::LivedOn,
            Some((_, Fate::Burned)) => Ground::Burned,
            Some((_, Fate::Abandoned)) => Ground::Empty,
        }
    }

    /// Everything of this palace's that is still in the ground anywhere, the heaviest first.
    pub fn finds(&self, seat: Seat) -> Vec<Find> {
        let r = &self.rules;
        let p = &self.palaces[seat];
        let ground = self.ground(seat);
        let stone = match ground {
            Ground::Burned => 0.8,
            Ground::Empty => 0.9,
            Ground::LivedOn => 0.55,
        };

        let legible = |g: Ground| match g {
            Ground::Burned => 0.95,
            Ground::Empty => 0.7,
            Ground::LivedOn => 0.4,
        };
        let mut finds = Vec::new();
        // A boast is worth less than a deed, and the second time it is said half as much again.
        let mut carved: Vec<Deed> = Vec::new();
        for m in &p.monuments {
            let weight = match (m.deed, m.honest) {
                (Deed::Ancestors, _) => r.find_stone,
                (_, true) => r.find_deed * 1.3,
                (_, false) => r.find_deed * 0.7,
            };
            let before = carved
                .iter()
                .filter(|d| **d == m.deed && m.deed != Deed::Ancestors);
            let weight = before.fold(weight * stone, |w, _| w * 0.5);
            carved.push(m.deed);
            finds.push(Find {
                what: What::Stone(*m),
                year: m.year,
                whole: stone,
                weight,
            });
        }
        if p.walls > 0 {
            finds.push(Find {
                what: What::Spolia(p.walls),
                year: self.year,
                whole: 0.3,
                weight: 0.35 * f32::from(p.walls),
            });
        }
        let mut tablets: Vec<&Tablet> = self
            .archive
            .iter()
            .chain(&self.tablets)
            .filter(|t| t.has(seat) && t.sealed())
            .collect();
        tablets.sort_by_key(|t| (!t.fired(), t.written, t.id));
        // The tenth treaty with the same court says little the first did not.
        let mut said = super::Seats::from_fn(|_| 1.0_f32);
        let (mut wet, mut mud) = (0.0, 0);
        for t in tablets {
            let other = t.other(seat);
            if !t.fired() {
                // Still on the shelf the night the palace burned?
                let there = ground == Ground::Burned
                    && matches!(t.end, Some((_, End::Fell(who))) if who == seat);
                if there {
                    let weight = r.find_wet / (1.0 + 0.4 * wet);
                    wet += 1.0;
                    finds.push(Find {
                        what: What::Tablet {
                            tablet: t.clone(),
                            copy: None,
                        },
                        year: t.written,
                        whole: 0.85,
                        weight,
                    });
                } else {
                    mud += 1;
                }
                continue;
            }
            let (own, theirs) = (legible(ground), legible(self.ground(other)) * 0.8);
            let whole = 1.0 - (1.0 - own) * (1.0 - theirs);
            let kind = match (t.end, t.pact) {
                // A broken oath is remembered too, as one.
                (Some((_, End::Broken(who))), _) if who == seat => 0.25,
                (_, Pact::Brothers) => 1.4,
                _ => 1.0,
            };
            let year = if let Clay::Fired(y) = t.clay {
                y
            } else {
                t.written
            };
            let ran = t.end.map_or(self.year, |(y, _)| y).saturating_sub(year);
            let history = 0.2 + 0.8 * (f32::from(ran) / r.history.max(1.0)).min(1.0);
            let weight = r.find_fired * kind * whole * history * said[other];
            said[other] *= 0.5;
            let copy = (theirs > own).then_some(other);

            finds.push(Find {
                what: What::Tablet {
                    tablet: t.clone(),
                    copy,
                },
                year,
                whole,
                weight,
            });
        }
        for (at, victim) in self.palaces.iter().filter(|(at, _)| *at != seat) {
            let times = victim.raided.iter().filter(|by| **by == seat).count();
            if times > 0 {
                let whole = legible(self.ground(at));
                let weight = r.find_letter * whole * (1.0 + 0.3 * (times.min(4) - 1) as f32);
                finds.push(Find {
                    what: What::Letter(at),
                    year: self.year,
                    whole,
                    weight,
                });
            }
        }
        if mud > 0 {
            finds.push(Find {
                what: What::Mud(mud),
                year: self.year,
                whole: 0.0,
                weight: 0.0,
            });
        }
        if let Some((year, Fate::Burned)) = p.fate {
            finds.push(Find {
                what: What::Ash(year),
                year,
                whole: 1.0,
                weight: 1.0,
            });
        }
        finds.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        finds
    }

    /// Everyone under this palace's roof or in its villages, whoever they were, and its own
    /// people wherever they are, for each of those it began with.
    pub fn living(&self, seat: Seat) -> f32 {
        let here = self.palaces[seat].people();
        let away: f32 = Seat::ALL
            .into_iter()
            .filter(|s| *s != seat)
            .map(|s| self.palaces[s].folk[seat])
            .sum();
        let road: f32 = self.bands.iter().map(|b| b.folk[seat]).sum();
        (here + away + 0.5 * road) / seat.site().people
    }

    /// The century's result for one palace, were it to end now.
    pub fn score(&self, seat: Seat) -> Score {
        let weight: f32 = self.finds(seat).iter().map(|f| f.weight).sum();
        Score {
            lived: (100.0 * self.living(seat) / 1.3).min(100.0),
            remembered: 100.0 * weight / (weight + self.rules.find_half),
        }
    }
}
