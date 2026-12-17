//! What comes next (N, and the song after one ends): of the next few seeds
//! not yet played, the one least like the last six songs heard, as the old
//! engine's radio did. The seeds passed over are not lost: the few looked
//! at are always the lowest not yet played, so a skipped one comes later.
//! A seed typed, the song before (P) and a kept song (Shift-N) are not
//! dealt; they are only remembered as heard.
//!
//! K leans the next few deals toward the kept song's world and lead break,
//! X away from them, for [`LEAN`] songs. Off (D), the next song is simply
//! the next seed not marked bad.

use crate::ears::Ears;
use crate::genre::{GenreId, Tune};
use std::collections::{HashSet, VecDeque};

/// Songs remembered as heard.
pub const RECENT: usize = 6;
/// Seeds looked at for each deal.
pub const WINDOW: usize = 8;
/// Deals a K or an X leans.
pub const LEAN: u32 = 3;

/// A song as drawn: what makes songs sound alike or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub genre: GenreId,
    pub seed: u64,
    pub bpm: f64,
    pub world: String,
    pub form: String,
    pub lead_break: String,
    pub other_break: String,
    pub kick: String,
    pub lead: String,
}

impl Drawn {
    pub fn of(genre: GenreId, seed: u64, bpm: f64, drawn: &[(&'static str, String)]) -> Drawn {
        let get = |k: &str| {
            (drawn.iter())
                .find(|(d, _)| *d == k)
                .map_or(String::new(), |(_, v)| v.to_lowercase())
        };
        Drawn {
            genre,
            seed,
            bpm,
            world: get("world"),
            form: get("form"),
            lead_break: get("lead break"),
            other_break: get("other break"),
            kick: get("kick"),
            lead: get("lead"),
        }
    }

    /// `tune` as drawn (nothing recorded).
    pub fn written(tune: &dyn Tune) -> Option<Drawn> {
        let (bpm, d) = tune.drawn().ok()?;
        Some(Drawn::of(tune.genre(), tune.seed(), bpm, &d))
    }

    /// How alike two songs are: the world and the lead break count twice,
    /// the other break, the form, the kick, the lead and a tempo within
    /// 12 bpm once each (0 to 9).
    pub fn likeness(&self, o: &Drawn) -> u32 {
        let eq = |a: &str, b: &str| u32::from(!a.is_empty() && a == b);
        2 * eq(&self.world, &o.world)
            + 2 * eq(&self.lead_break, &o.lead_break)
            + eq(&self.other_break, &o.other_break)
            + eq(&self.form, &o.form)
            + eq(&self.kick, &o.kick)
            + eq(&self.lead, &o.lead)
            + u32::from((self.bpm - o.bpm).abs() < 12.0)
    }

    /// One line: what he hears of it.
    pub fn line(&self) -> String {
        format!(
            "{} seed {:<5} {:>3.0} bpm  world {:<12} form {:<15} breaks {} + {}  kick {}  lead {}",
            self.genre.name(),
            self.seed,
            self.bpm,
            self.world,
            self.form,
            self.lead_break,
            self.other_break,
            self.kick,
            self.lead
        )
    }
}

/// A lean from K (toward) or X (away): the song marked, which way, and for
/// how many more deals.
#[derive(Clone, Debug)]
pub struct Lean {
    pub from: Drawn,
    pub toward: bool,
    pub left: u32,
}

pub struct Dealer {
    /// Dealing by likeness (else the next seed).
    pub on: bool,
    recent: VecDeque<Drawn>,
    played: HashSet<(GenreId, u64)>,
    /// Where the next deal's seeds begin: the lowest passed over and not
    /// played since the last song asked for by seed.
    from: Option<(GenreId, u64)>,
    /// The highest seed dealt since then: a seed passed over that falls
    /// [`BEHIND`] below it is dealt next, so none waits for ever.
    high: Option<(GenreId, u64)>,
    pub lean: Option<Lean>,
}

/// How far behind the highest seed dealt a seed passed over may fall.
pub const BEHIND: u64 = 2 * WINDOW as u64;

impl Default for Dealer {
    fn default() -> Dealer {
        Dealer {
            on: true,
            recent: VecDeque::new(),
            played: HashSet::new(),
            from: None,
            high: None,
            lean: None,
        }
    }
}

impl Dealer {
    /// A dealer with nothing heard yet: by likeness if `on`.
    pub fn new(on: bool) -> Dealer {
        Dealer {
            on,
            ..Dealer::default()
        }
    }

    /// A song heard: remembered, and its seed played; a lean spent by one
    /// if the song was dealt (not asked for by seed).
    pub fn heard(&mut self, d: Drawn, dealt: bool) {
        self.played.insert((d.genre, d.seed));
        let g = d.genre;
        let mut f = match self.from {
            Some((fg, f)) if dealt && fg == g => f,
            _ => d.seed.wrapping_add(1),
        };
        while self.played.contains(&(g, f)) {
            f = f.wrapping_add(1);
        }
        self.from = Some((g, f));
        self.high = match self.high {
            Some((hg, h)) if dealt && hg == g => Some((g, h.max(d.seed))),
            _ => Some((g, d.seed)),
        };
        if self
            .recent
            .back()
            .is_some_and(|r| r.genre == d.genre && r.seed == d.seed)
        {
            return;
        }
        if dealt && let Some(l) = &mut self.lean {
            l.left = l.left.saturating_sub(1);
        }
        if self.lean.as_ref().is_some_and(|l| l.left == 0) {
            self.lean = None;
        }
        self.recent.push_back(d);
        while self.recent.len() > RECENT {
            self.recent.pop_front();
        }
    }

    /// The next deals leaning toward (K) or away from (X) `d`.
    pub fn lean(&mut self, d: Drawn, toward: bool) {
        self.lean = Some(Lean {
            from: d,
            toward,
            left: LEAN,
        });
    }

    /// The seeds a deal after `tune` looks at: the lowest not played and not
    /// marked bad, from the lowest passed over since the last song asked
    /// for by seed (else from the seed after it).
    pub fn window(&self, tune: &dyn Tune, ears: &Ears) -> Vec<u64> {
        let g = tune.genre();
        let mut s = match self.from {
            Some((fg, f)) if fg == g => f.wrapping_sub(1),
            _ => tune.seed(),
        };
        let mut all = Vec::new();
        for _ in 0..1000 {
            s = ears.next_seed(g, s);
            if !self.played.contains(&(g, s)) && s != tune.seed() {
                all.push(s);
            }
            if all.len() == WINDOW {
                break;
            }
        }
        all
    }

    /// How much a candidate is like the songs remembered, the song just
    /// heard three times over and the one before it twice (what is next to
    /// it is heard most), the lean taken in (lower is dealt first).
    pub fn cost(&self, c: &Drawn) -> i64 {
        let n = self.recent.len();
        let like: i64 = (self.recent.iter().enumerate())
            .map(|(k, r)| {
                let near = match n - k {
                    1 => 3,
                    2 => 2,
                    _ => 1,
                };
                near * i64::from(c.likeness(r))
            })
            .sum();
        let lean = self.lean.as_ref().map_or(0, |l| {
            let near = 2 * i64::from(u32::from(!c.world.is_empty() && c.world == l.from.world))
                + 2 * i64::from(u32::from(
                    !c.lead_break.is_empty() && c.lead_break == l.from.lead_break,
                ));
            // (Worth more than the likeness of the song just heard, three
            // times over: K is pressed on it, and must still pull toward it.)
            8 * near * if l.toward { -1 } else { 1 }
        });
        like + lean
    }

    /// The song after `tune`: dealt (least like the last six, among the next
    /// few seeds not yet played), or the next seed not marked bad.
    pub fn next(&self, tune: &dyn Tune, ears: &Ears) -> Box<dyn Tune> {
        let plain = || tune.reseeded(ears.next_seed(tune.genre(), tune.seed()));
        if !self.on || self.recent.is_empty() {
            return plain();
        }
        let window = self.window(tune, ears);
        // (A seed passed over too long is dealt now.)
        if let (Some(low), Some((g, high))) = (window.first(), self.high)
            && g == tune.genre()
            && high.saturating_sub(*low) >= BEHIND
        {
            return tune.reseeded(*low);
        }
        let best = (window.into_iter())
            .filter_map(|s| {
                let t = tune.reseeded(s);
                Drawn::written(t.as_ref()).map(|d| (self.cost(&d), s, t))
            })
            .min_by_key(|(cost, s, _)| (*cost, *s));
        best.map_or_else(plain, |(_, _, t)| t)
    }

    /// What the window says of the deal.
    pub fn said(&self) -> String {
        if !self.on {
            return "next: the next seed (D: least like the last six)".into();
        }
        let lean = self.lean.as_ref().map_or(String::new(), |l| {
            format!(
                "; leaning {} {} and {} for {} more",
                if l.toward { "toward" } else { "away from" },
                l.from.world,
                l.from.lead_break,
                l.left
            )
        });
        format!("next: least like the last six{lean} (D: plain)")
    }
}
