//! War and peace between powers. A treaty is a border: a stroke cuts the land
//! two enemies hold between them, and what it cuts off changes hands.

use super::{GREAT, Kind, NAMES, Offer, POWERS, SHORT, Sim, get};

/// Which cells would change hands, each with its new owner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deal {
    pub swaps: Vec<(u16, u8)>,
}

/// How a power weighs an offer, in city points. The game shows this list.
#[derive(Clone, Copy, Debug, Default)]
pub struct Verdict {
    /// What the border itself gives or takes.
    pub land: f32,
    /// What fighting on seems to promise.
    pub hope: f32,
    /// What weariness would pay for quiet.
    pub weary: f32,
    /// What it would pay to be free against someone it fears more.
    pub other: f32,
    /// What it will not grant to one it fears.
    pub dread: f32,
    pub total: f32,
}

impl Sim {
    /// The border `p` would sign with `q`. The stroke and the front together
    /// cut the land of the two into pieces; pieces cut off from the main body
    /// of their holder go to the other.
    pub fn deal(&self, p: u8, q: u8, border: &[(f32, f32)]) -> Deal {
        let land = &self.land;
        let line = land.stroke(border);
        if line.len() < 3 {
            return Deal::default();
        }
        let n = land.len();
        let mut wall = super::Field::new(n, false);
        for c in &line {
            wall.set(usize::from(*c), true);
        }
        // An end that stops short of the front is carried on to it.
        for end in [line.first(), line.last()].into_iter().flatten() {
            let end = usize::from(*end);
            let near = (0..n)
                .filter(|i| {
                    let a = self.owner.at(*i);
                    (a == p || a == q) && land.near(*i).any(|(_, j)| self.owner.at(j) != a) || land.near(*i).count() < 6
                })
                .min_by(|a, b| land.far(*a, end).total_cmp(&land.far(*b, end)));
            if let Some(near) = near {
                for c in land.stroke(&[land.latlon(end), land.latlon(near)]) {
                    wall.set(usize::from(c), true);
                }
            }
        }
        // Pieces: a step may not enter the wall nor cross the front.
        let mut piece = super::Field::new(n, u16::MAX);
        let mut worth: Vec<(u8, f32)> = Vec::new();
        let mut queue = Vec::new();
        for start in 0..n {
            let o = self.owner.at(start);
            if (o != p && o != q) || piece.at(start) != u16::MAX || wall.at(start) {
                continue;
            }
            let id = worth.len() as u16;
            let mut size = 0.0;
            piece.set(start, id);
            queue.push(start);
            while let Some(i) = queue.pop() {
                size += 1.0 + if land.capitals.contains(&(i as u16)) { 1e4 } else { 0.0 };
                for (d, j) in land.near(i) {
                    if d < 6 && self.owner.at(j) == o && piece.at(j) == u16::MAX && !wall.at(j) {
                        piece.set(j, id);
                        queue.push(j);
                    }
                }
            }
            worth.push((o, size));
        }
        let main = |o: u8| worth.iter().enumerate().filter(|(_, w)| w.0 == o).max_by(|a, b| a.1.1.total_cmp(&b.1.1)).map(|(k, _)| k as u16);
        let mains = [main(p), main(q)];
        // Only pieces the stroke touches move: an island far away does not.
        let mut touched = vec![false; worth.len()];
        for i in (0..n).filter(|i| wall.at(*i)) {
            for (_, j) in land.near(i) {
                if let Some(t) = touched.get_mut(usize::from(piece.at(j))) {
                    *t = true;
                }
            }
        }
        let mut swaps = Vec::new();
        for i in 0..n {
            let (k, o) = (piece.at(i), self.owner.at(i));
            if k != u16::MAX && get(&touched, k) && !mains.contains(&Some(k)) {
                swaps.push((i as u16, if o == p { q } else { p }));
            }
        }
        // The wall itself goes with whichever side it lies against.
        let moved: Vec<u16> = swaps.iter().map(|s| s.0).collect();
        for i in (0..n).filter(|i| wall.at(*i)) {
            let o = self.owner.at(i);
            if o != p && o != q {
                continue;
            }
            let gone = land.near(i).filter(|(_, j)| moved.binary_search(&(*j as u16)).is_ok()).count();
            let kept = land.near(i).filter(|(_, j)| self.owner.at(*j) == o && !wall.at(*j)).count() - gone.min(land.near(i).count());
            if gone > kept {
                swaps.push((i as u16, if o == p { q } else { p }));
            }
        }
        swaps.sort_unstable();
        Deal { swaps }
    }

    /// Land's worth to `q` if the war with `p` ended so, against now.
    fn worth(&self, q: u8, p: u8, deal: &Deal) -> f32 {
        let mut sum = 0.0;
        for c in &self.land.cities {
            let i = usize::from(c.cell);
            let (own, title) = (self.owner.at(i), self.title.at(i));
            let after = deal.swaps.binary_search_by_key(&c.cell, |s| s.0).ok().and_then(|k| deal.swaps.get(k)).map_or(own, |s| s.1);
            if (own != p && own != q) || (title != p && title != q) {
                continue;
            }
            let now = match (own == q, title == q) {
                (true, true) => 1.0,
                (true, false) => 0.5,
                (false, true) => 0.25,
                _ => 0.0,
            };
            let then = if after == q { 1.0 } else { 0.0 };
            sum += c.points * (then - now);
        }
        sum
    }

    /// How `q` takes an offer from `p`. It judges by what it believes, not by
    /// what is so.
    pub fn verdict(&self, q: u8, p: u8, deal: &Deal) -> Verdict {
        let Some(own) = self.power(q) else { return Verdict::default() };
        let fronts = |a: u8| self.enemies(a).count().max(1) as f32;
        let us = self.army(q) / fronts(q).sqrt();
        let them = self.believed_army(q, p) / fronts(p).sqrt();
        let tide = |a: u8, b: u8| self.tide.get(usize::from(a)).map_or(0.0, |r| get(r, b));
        let flow = ((tide(q, p) - tide(p, q)) / 40.0).clamp(-1.0, 1.0);
        let force = ((us - them) / (us + them).max(1.0) * 2.5).clamp(-1.0, 1.0);
        let left = ((self.rules.days - self.day as f32) / 300.0).clamp(0.0, 1.0);
        let hope = 7.0 * (0.6 * flow + 0.6 * force) * left;
        let pride = self.rules.pride;
        let young = (pride - (self.day - self.war_since(p, q).min(self.day)) as f32).max(0.0) / pride;
        let weary = 6.0 * (own.tired / 60.0) * (own.tired / 60.0) - 8.0 * young + 0.8;
        // Someone else grows too large: better to be free for him.
        let third = (0..GREAT as u8).filter(|r| *r != p && *r != q).map(|r| self.fear(r)).fold(0.0f32, f32::max);
        let ours = if self.enemies(q).count() > 1 { 2.5 } else { 0.0 };
        let other = ours + (third - self.rules.fear + 0.1).clamp(0.0, 0.5) * 14.0;
        let grown: f32 = -self.worth(q, p, deal).min(0.0);
        let dread = -((self.fear(p) - self.rules.fear + 0.02 * grown).max(0.0) * 25.0).min(15.0) * left;
        let land = self.worth(q, p, deal);
        Verdict { land, hope: -hope, weary, other, dread, total: land - hope + weary + other + dread }
    }

    pub(crate) fn propose(&mut self, p: u8, q: u8, border: &[(f32, f32)]) {
        let deal = self.deal(p, q, border);
        self.offers.retain(|o| !(o.from == p && o.to == q));
        self.offers.push(Offer { from: p, to: q, deal, until: self.day + 20 });
    }

    pub(crate) fn refuse(&mut self, offer: &Offer) {
        let (p, q) = (offer.from, offer.to);
        self.tell(Kind::Refused, q, p, usize::from(get(&self.land.capitals, q)), 0.0, format!("{} refuses {}'s border", get(&NAMES, q), get(&SHORT, p)));
    }

    pub(crate) fn keep_truce(&mut self, p: u8, q: u8) {
        let until = self.day + self.rules.truce as u32;
        for (a, b) in [(p, q), (q, p)] {
            if let Some(t) = self.truce.get_mut(usize::from(a)).and_then(|r| r.get_mut(usize::from(b))) {
                *t = until;
            }
        }
    }

    pub(crate) fn sign(&mut self, offer: &Offer) {
        let (p, q) = (offer.from, offer.to);
        if !self.at_war(p, q) {
            return;
        }
        // The front may have moved since the pen did: a swap needs a holder
        // on one of the two sides.
        let mut homeless: Vec<(u8, usize, f32, f32, f32)> = Vec::new();
        for (i, to) in &offer.deal.swaps {
            let i = usize::from(*i);
            let from = self.owner.at(i);
            if from == *to || (from != p && from != q) {
                continue;
            }
            homeless.push((from, i, self.mass.at(i), self.armour.at(i), self.ready.at(i)));
            self.owner.set(i, *to);
            self.mass.set(i, 0.0);
            self.armour.set(i, 0.0);
            self.hold.set(i, 1.0);
            self.dig.set(i, 0.0);
        }
        for i in 0..self.land.len() {
            let (o, t) = (self.owner.at(i), self.title.at(i));
            if (o == p || o == q) && (t == p || t == q) {
                self.title.set(i, o);
            }
        }
        self.set_war(p, q, false);
        self.keep_truce(p, q);
        self.supply_lines();
        for (who, at, mass, armour, ready) in homeless {
            self.detrain(who, at, mass, armour, ready);
        }
        self.offers.retain(|o| !((o.from == p && o.to == q) || (o.from == q && o.to == p)));
        for k in 0..self.ops.len() {
            let aim = self.ops.get(k).map(|o| (o.power, o.path.get(o.cross).map_or(0, |c| usize::from(*c)), o.phase));
            if let Some((who, at, phase)) = aim
                && (who == p || who == q)
                && !matches!(phase, super::Phase::Done { .. })
                && !self.at_war(who, self.owner.at(at))
            {
                self.finish(k, false, "ends with the war");
            }
        }
        for w in [p, q] {
            if let Some(w) = self.power_mut(w) {
                w.tired = (w.tired - 5.0).max(0.0);
                w.lately *= 0.7;
            }
        }
        let at = offer.deal.swaps.first().map_or(get(&self.land.capitals, p), |s| s.0);
        self.tell(Kind::Peace, p, q, usize::from(at), 12.0, format!("Peace between {} and {}", get(&NAMES, p), get(&NAMES, q)));
    }

    /// Begins a war. False if a truce or a fall forbids it.
    pub(crate) fn declare(&mut self, p: u8, q: u8) -> bool {
        if p == q || self.at_war(p, q) || self.fallen(p) || self.fallen(q) || self.truce_until(p, q) > self.day {
            return false;
        }
        self.set_war(p, q, true);
        if let Some(w) = self.power_mut(p) {
            // Whoever starts wars is feared for it.
            w.lately += 3.0;
        }
        let at = usize::from(get(&self.land.capitals, q));
        self.tell(Kind::War, p, q, at, 12.0, format!("{} goes to war with {}", get(&NAMES, p), get(&NAMES, q)));
        self.fronts();
        true
    }

    /// Whether `q` has had enough of `p`'s growth and will act on it.
    pub fn alarmed(&self, q: u8, p: u8) -> bool {
        if p == q || usize::from(p) >= GREAT || self.at_war(p, q) || self.fallen(q) || self.fallen(p) {
            return false;
        }
        let small = usize::from(q) >= GREAT;
        let weary = self.power(q).map_or(0.0, |w| w.tired) / 100.0;
        self.truce_until(p, q) <= self.day && self.fear(p) > self.rules.fear + 0.35 * weary + if small { 0.12 } else { 0.0 } && self.touches(p, q)
    }

    pub fn touches(&self, p: u8, q: u8) -> bool {
        (0..self.land.len()).any(|i| self.owner.at(i) == p && self.land.near(i).any(|(_, j)| self.owner.at(j) == q))
    }

    /// Offers run out; the neutrals answer theirs and act on their fears.
    pub(crate) fn courts(&mut self) {
        let day = self.day;
        let (dead, live): (Vec<Offer>, Vec<Offer>) = std::mem::take(&mut self.offers).into_iter().partition(|o| o.until <= day);
        self.offers = live;
        for o in dead {
            self.refuse(&o);
        }
        let small: Vec<Offer> = self.offers.iter().filter(|o| usize::from(o.to) >= GREAT).cloned().collect();
        for o in small {
            let yes = self.verdict(o.to, o.from, &o.deal).total >= 0.0;
            self.offers.retain(|x| *x != o);
            if yes {
                self.sign(&o);
            } else {
                self.refuse(&o);
            }
        }
        for q in GREAT as u8..POWERS as u8 {
            for p in 0..GREAT as u8 {
                if self.alarmed(q, p) && seed::unit(seed::cell(self.luck, 0xfea2, i64::from(day / 5), i64::from(q))) < 0.12 {
                    self.declare(q, p);
                }
            }
        }
    }
}
