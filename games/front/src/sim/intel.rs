//! What a power believes of the others: counted by blocks of cells, older
//! the further it lies behind their front, and wrong by a share that no one
//! is told. Player, bots and staff officers all read this and nothing else.

use super::land::{BH, BW};
use super::{AIR, GREAT, POWERS, Sim, get};
use std::sync::Arc;

/// One look at the whole land.
#[derive(Clone, Debug)]
pub struct Look {
    pub day: u32,
    /// Divisions by power, then block.
    pub mass: Vec<f32>,
    /// Blocks from each power's own land, by power, then block.
    pub away: Vec<u8>,
}

/// The last looks, newest first.
#[derive(Clone, Debug, Default)]
pub struct Sight(pub Vec<Arc<Look>>);

const KEPT: usize = 7;
pub const BLOCKS: usize = BW * BH;

/// How an officer bends what he is told.
#[derive(Clone, Copy, Debug)]
pub struct Bias {
    pub name: &'static str,
    pub about: &'static str,
    /// He counts the enemy so many times.
    pub enemy: f32,
    /// He expects the enemy to strike where we are weakest.
    pub struck: bool,
}

pub const OFFICERS: [Bias; 3] = [
    Bias { name: "Col. Brandt", about: "sees the enemy weaker than reported", enemy: 0.75, struck: false },
    Bias { name: "Gen. Moreau", about: "sees the enemy stronger than reported", enemy: 1.3, struck: false },
    Bias { name: "Maj. Ilyin", about: "plays the enemy, who strikes back", enemy: 1.0, struck: true },
];

impl Sim {
    pub(crate) fn look(&mut self) {
        let land = &self.land;
        let mut mass = vec![0.0f32; POWERS * BLOCKS];
        let mut away = vec![200u8; POWERS * BLOCKS];
        for i in 0..land.len() {
            let at = usize::from(self.owner.at(i)) * BLOCKS + land.block(i);
            if let Some(m) = mass.get_mut(at) {
                *m += self.mass.at(i) + self.armour.at(i);
            }
            if let Some(a) = away.get_mut(at) {
                *a = 0;
            }
        }
        for field in away.chunks_mut(BLOCKS) {
            // Two sweeps give every block its distance.
            for back in [false, true] {
                for k in 0..BLOCKS {
                    let k = if back { BLOCKS - 1 - k } else { k };
                    let (x, y) = (k % BW, k / BW);
                    let mut best = get(field, k);
                    let mut from = |on: bool, j: usize| {
                        if on {
                            best = best.min(get(field, j).saturating_add(1));
                        }
                    };
                    if back {
                        from(x + 1 < BW, k + 1);
                        from(y + 1 < BH, k + BW);
                    } else {
                        from(x > 0, k.wrapping_sub(1));
                        from(y > 0, k.wrapping_sub(BW));
                    }
                    if let Some(f) = field.get_mut(k) {
                        *f = best;
                    }
                }
            }
        }
        self.sight.0.insert(0, Arc::new(Look { day: self.day, mass, away }));
        self.sight.0.truncate(KEPT);
    }

    /// How old and how wrong a power's knowledge of a block is: days, and the
    /// share it may be off by.
    pub fn doubt(&self, viewer: u8, block: usize) -> (u32, f32) {
        let Some(last) = self.sight.0.first() else { return (0, 1.0) };
        let away = f32::from(get(&last.away, usize::from(viewer) * BLOCKS + block));
        let air = self.power(viewer).map_or(0.0, |w| get(&w.works, AIR) / w.born.max(1.0));
        let see = 1.35 - 1.5 * air.min(0.5);
        let looks = (away * 1.2 * see).min(6.0);
        ((looks as u32) * 5, (self.rules.fog * (0.6 + 0.4 * away) * see).min(0.9))
    }

    /// Divisions `viewer` believes `of` has in a block.
    pub fn believed(&self, viewer: u8, of: u8, block: usize) -> f32 {
        let at = usize::from(of) * BLOCKS + block;
        if viewer == of {
            return self.sight.0.first().map_or(0.0, |l| get(&l.mass, at));
        }
        let (age, off) = self.doubt(viewer, block);
        let look = self.sight.0.get(age as usize / 5).or(self.sight.0.last());
        let truth = look.map_or(0.0, |l| get(&l.mass, at));
        // The error is one for a neighbourhood and a month, so it cannot be
        // averaged away by looking again.
        let (x, y) = ((block % BW) as i64 / 2, (block / BW) as i64 / 2);
        let salt = seed::mix(u64::from(viewer) * 16 + u64::from(of), u64::from(self.day / 30));
        let wrong = seed::unit(seed::cell(self.seed, salt, x, y)) * 2.0 - 1.0;
        truth * (1.0 + off * wrong)
    }

    /// Divisions a cell `viewer` believes face him at an enemy cell.
    pub fn facing(&self, viewer: u8, cell: usize) -> f32 {
        // An army lies mostly along the two or three rows nearest its enemy:
        // about five cells of a block of sixteen.
        self.believed(viewer, self.owner.at(cell), self.land.block(cell)) / 5.0
    }

    /// What the map shows `viewer` of another's army at a cell: the true lie
    /// of it within its block, the block as reported.
    pub fn reported(&self, viewer: u8, cell: usize) -> f32 {
        let (of, block) = (self.owner.at(cell), self.land.block(cell));
        let at = usize::from(of) * BLOCKS + block;
        let truth = self.sight.0.first().map_or(0.0, |l| get(&l.mass, at));
        let part = (self.mass.at(cell) + self.armour.at(cell) + 0.02) / (truth + 0.3);
        self.believed(viewer, of, block) * part.min(1.0)
    }

    /// The whole army `viewer` believes another has.
    pub fn believed_army(&self, viewer: u8, of: u8) -> f32 {
        (0..BLOCKS).map(|b| self.believed(viewer, of, b)).sum()
    }

    /// The war as a power sees it, to be run forward: the others' armies are
    /// what it believes, their plans are unknown, and battle's luck is new.
    pub fn imagined(&self, viewer: u8, bias: Bias, luck: u64) -> Sim {
        let mut fork = self.clone();
        fork.luck = seed::mix(self.seed ^ 0x5eed, luck);
        fork.news.clear();
        let now = self.sight.0.first();
        let mut scale = vec![1.0f32; POWERS * BLOCKS];
        for of in 0..POWERS as u8 {
            if of == viewer {
                continue;
            }
            for b in 0..BLOCKS {
                let at = usize::from(of) * BLOCKS + b;
                let truth = now.map_or(0.0, |l| get(&l.mass, at));
                if let Some(s) = scale.get_mut(at) {
                    *s = ((self.believed(viewer, of, b) + 0.05) / (truth + 0.05)).clamp(0.2, 5.0) * bias.enemy;
                }
            }
        }
        for i in 0..self.land.len() {
            let p = self.owner.at(i);
            if p != viewer {
                let by = get(&scale, usize::from(p) * BLOCKS + self.land.block(i));
                fork.mass.change(i, |m| m * by);
                fork.armour.change(i, |m| m * by);
            }
        }
        fork.ops.retain(|o| o.power == viewer);
        fork.marks.retain(|m| m.power == viewer);
        fork.trains.retain(|t| t.power == viewer);
        fork.offers.clear();
        if bias.struck {
            let blows: Vec<_> = fork
                .enemies(viewer)
                .filter(|q| usize::from(*q) < GREAT)
                .filter_map(|q| crate::bots::counterblow(&fork, q, viewer).map(|o| (q, o)))
                .collect();
            for (q, order) in blows {
                let _ = fork.order(q, &order);
            }
        }
        fork
    }
}
