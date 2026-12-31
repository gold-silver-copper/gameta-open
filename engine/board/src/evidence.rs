//! Whether a strategy game is one: many games side by side on the same
//! seeds, how often each plan beats each other with the doubt in that, and
//! whether single choices matter ([`probe`]), with faults planted to show
//! that the probe would see it if they did not ([`check_probe`]).
//!
//! ```
//! use board::evidence::{matches, probe};
//! // A toss each way: no plan beats another.
//! let table = matches(&["red", "blue"], 1000..1200, |_, _, seed| {
//!     f64::from(u8::from(seed::Rng::new(seed).chance(0.5)))
//! })?;
//! assert!(table.unbeaten(0.65).is_none());
//! # Ok::<(), String>(())
//! ```

use std::fmt::{self, Display, Formatter};
use std::ops::Range;
use work::{Budget, par_map};

/// How often something came out, of how many times.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Share {
    /// (A draw is half a win.)
    pub wins: f64,
    pub of: u32,
}

impl Share {
    pub fn add(&mut self, score: f64) {
        self.wins += score.clamp(0.0, 1.0);
        self.of += 1;
    }

    /// 0..1; a half when nothing is known.
    pub fn rate(&self) -> f64 {
        if self.of == 0 {
            0.5
        } else {
            self.wins / f64::from(self.of)
        }
    }

    /// The true rate is in here 95 times of 100 (Wilson's interval).
    pub fn interval(&self) -> [f64; 2] {
        if self.of == 0 {
            return [0.0, 1.0];
        }
        let (n, p, z) = (f64::from(self.of), self.rate(), 1.96);
        let d = 1.0 + z * z / n;
        let mid = (p + z * z / (2.0 * n)) / d;
        let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
        [(mid - half).max(0.0), (mid + half).min(1.0)]
    }
}

impl Display for Share {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let [lo, hi] = self.interval().map(|v| v * 100.0);
        write!(f, "{:.0}% [{lo:.0}..{hi:.0}]", self.rate() * 100.0)
    }
}

/// `f` of every item, on every core, in order; an error if one panicked.
pub fn all<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Result<Vec<U>, String> {
    let made = par_map(items, &Budget::process(), f);
    let n = made.iter().filter(|m| m.is_err()).count();
    if n > 0 {
        return Err(format!("{n} of {} runs panicked", items.len()));
    }
    Ok(made.into_iter().flatten().collect())
}

/// How often each plan (a row) beats each other (a column).
#[derive(Clone, Debug)]
pub struct Table {
    pub names: Vec<String>,
    pub cells: Vec<Vec<Share>>,
}

/// Every plan against every other on the same `seeds`: `play(row, column,
/// seed)` is what the row's plan scored, 1 for a win, 0 for a loss (let the
/// seed say who sits where, so that no seat is favoured).
pub fn matches(
    names: &[&str],
    seeds: Range<u64>,
    play: impl Fn(usize, usize, u64) -> f64 + Sync,
) -> Result<Table, String> {
    let n = names.len();
    let pairs = (0..n).flat_map(|r| (0..n).map(move |c| (r, c)));
    let games: Vec<(usize, usize, u64)> = pairs
        .filter(|(r, c)| r != c)
        .flat_map(|(r, c)| seeds.clone().map(move |s| (r, c, s)))
        .collect();
    let scores = all(&games, |(r, c, s)| play(*r, *c, *s))?;
    let mut cells = vec![vec![Share::default(); n]; n];
    for ((r, c, _), score) in games.iter().zip(scores) {
        if let Some(cell) = cells.get_mut(*r).and_then(|row| row.get_mut(*c)) {
            cell.add(score);
        }
    }
    let names = names.iter().map(|s| (*s).to_owned()).collect();
    Ok(Table { names, cells })
}

impl Table {
    /// A row's games against everybody together.
    pub fn overall(&self, row: usize) -> Share {
        let mut all = Share::default();
        for s in self.cells.get(row).into_iter().flatten() {
            all.wins += s.wins;
            all.of += s.of;
        }
        all
    }

    /// The plan that beats every other more often than `limit`, if one does:
    /// then the game has one answer.
    pub fn unbeaten(&self, limit: f64) -> Option<&str> {
        let row = self.cells.iter().position(|row| {
            let mut met = row.iter().filter(|s| s.of > 0).peekable();
            met.peek().is_some() && met.all(|s| s.rate() > limit)
        })?;
        self.names.get(row).map(String::as_str)
    }
}

impl Display for Table {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let wide = self.names.iter().map(|n| n.chars().count()).max();
        let (wide, cell) = (wide.unwrap_or(0), 15);
        write!(f, "{:wide$}", "")?;
        for n in &self.names {
            write!(f, "  {n:>cell$.cell$}")?;
        }
        writeln!(f, "  {:>cell$}", "all")?;
        for (r, (n, row)) in self.names.iter().zip(&self.cells).enumerate() {
            write!(f, "{n:wide$}")?;
            for s in row {
                let s = if s.of == 0 { "-".into() } else { s.to_string() };
                write!(f, "  {s:>cell$}")?;
            }
            writeln!(f, "  {:>cell$}", self.overall(r).to_string())?;
        }
        Ok(())
    }
}

/// How well the leader at each mark (a quarter, a half, ... of a game)
/// foretold the winner: each game's leaders at the marks, and who won it.
pub fn foretold<P: PartialEq>(games: &[(Vec<P>, P)]) -> Vec<Share> {
    let marks = games.iter().map(|g| g.0.len()).max().unwrap_or(0);
    let mut out = vec![Share::default(); marks];
    for (leaders, winner) in games {
        for (s, l) in out.iter_mut().zip(leaders) {
            s.add(f64::from(u8::from(l == winner)));
        }
    }
    out
}

// ---------------------------------------------------------------- choices

/// What came of each choice at one moment of a game.
#[derive(Clone, Debug)]
pub struct Moment {
    /// The kind chosen, and what it scored on each stream.
    pub scores: Vec<(usize, Vec<f64>)>,
    /// The kind that did best over all streams.
    pub best: usize,
    /// Better than the next best by more than chance would (two standard
    /// errors of their differences, stream by stream).
    pub clear: bool,
    /// What choosing well is worth over choosing blindly: the best on half
    /// the streams, scored on the other half, less the mean of all choices.
    pub worth: f64,
}

/// What [`probe`] found.
#[derive(Clone, Debug)]
pub struct Probe {
    pub kinds: Vec<String>,
    pub moments: Vec<Moment>,
}

/// A choice that is none.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// Best at nearly every moment: nobody would choose anything else.
    Always { kind: String, share: f64 },
    /// Comes out the same as another at nearly every moment.
    Same { kind: String, other: String },
}

impl Display for Fault {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Always { kind, share } => {
                write!(f, "{kind} is best at {:.0}% of moments", share * 100.0)
            }
            Fault::Same { kind, other } => write!(f, "{kind} comes out as {other} does"),
        }
    }
}

/// Forces every legal choice at every moment on the same random streams.
///
/// `kinds` names the choices the game has; `legal` says which are open at a
/// moment (their places in `kinds`); `play(moment, kind, stream)` clones the
/// moment, makes the choice, plays on with chance from `stream`, and scores
/// the outcome (0..1 is best read). Moments with one choice are left out.
pub fn probe<M: Sync>(
    moments: &[M],
    kinds: &[&str],
    streams: u64,
    legal: impl Fn(&M) -> Vec<usize>,
    play: impl Fn(&M, usize, u64) -> f64 + Sync,
) -> Result<Probe, String> {
    let open: Vec<(usize, Vec<usize>)> = moments
        .iter()
        .map(&legal)
        .enumerate()
        .filter(|(_, l)| l.len() > 1)
        .collect();
    let runs: Vec<(usize, usize, u64)> = open
        .iter()
        .flat_map(|(m, l)| l.iter().map(move |k| (*m, *k)))
        .flat_map(|(m, k)| (0..streams).map(move |s| (m, k, s)))
        .collect();
    let scores = all(&runs, |(m, k, s)| {
        moments.get(*m).map_or(0.0, |moment| play(moment, *k, *s))
    })?;
    let mut scores = scores.into_iter();
    let moments = open
        .into_iter()
        .map(|(_, l)| {
            let one = |k| (k, scores.by_ref().take(streams as usize).collect());
            moment(l.into_iter().map(one).collect())
        })
        .collect();
    Ok(Probe {
        kinds: kinds.iter().map(|s| (*s).to_owned()).collect(),
        moments,
    })
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = v.fold((0.0, 0.0), |(s, n), x| (s + x, n + 1.0));
    if n > 0.0 { sum / n } else { 0.0 }
}

fn moment(scores: Vec<(usize, Vec<f64>)>) -> Moment {
    let mut order: Vec<(usize, f64, &Vec<f64>)> = scores
        .iter()
        .map(|(k, s)| (*k, mean(s.iter().copied()), s))
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let clear = match order.as_slice() {
        [(_, _, a), (_, _, b), ..] => {
            let d: Vec<f64> = a.iter().zip(*b).map(|(a, b)| a - b).collect();
            let m = mean(d.iter().copied());
            let var = mean(d.iter().map(|x| (x - m) * (x - m)));
            let n = d.len() as f64;
            n > 1.0 && m > 1e-12 && m > 2.0 * (var / (n - 1.0)).sqrt()
        }
        _ => false,
    };
    let half = |s: &[f64], odd: usize| mean(s.iter().skip(odd).step_by(2).copied());
    let gain = |odd: usize| {
        let chosen = scores
            .iter()
            .max_by(|a, b| half(&a.1, odd).total_cmp(&half(&b.1, odd)));
        let blind = mean(scores.iter().map(|(_, s)| half(s, 1 - odd)));
        chosen.map_or(0.0, |(_, s)| half(s, 1 - odd)) - blind
    };
    Moment {
        best: order.first().map_or(0, |o| o.0),
        clear,
        worth: (gain(0) + gain(1)) * 0.5,
        scores,
    }
}

/// What a kind must be at to be a [`Fault`]: this share of the moments.
const NEARLY_ALL: f64 = 0.9;

impl Probe {
    /// How often `kind` was best where it was legal.
    pub fn best(&self, kind: usize) -> Share {
        let mut s = Share::default();
        for m in &self.moments {
            if m.scores.iter().any(|(k, _)| *k == kind) {
                s.add(f64::from(u8::from(m.best == kind)));
            }
        }
        s
    }

    /// What choosing well was worth on average, in the score's own units.
    pub fn worth(&self) -> f64 {
        mean(self.moments.iter().map(|m| m.worth))
    }

    /// How many moments had a choice clearly better than the rest.
    pub fn clear(&self) -> Share {
        let mut s = Share::default();
        for m in &self.moments {
            s.add(f64::from(u8::from(m.clear)));
        }
        s
    }

    /// How often the best choice was not the one that is best most often:
    /// near 0 the context does not matter.
    pub fn turns(&self) -> f64 {
        let most = (0..self.kinds.len())
            .map(|k| self.moments.iter().filter(|m| m.best == k).count())
            .max()
            .unwrap_or(0);
        1.0 - most as f64 / self.moments.len().max(1) as f64
    }

    /// The choices that are none.
    pub fn faults(&self) -> Vec<Fault> {
        let name = |k: usize| self.kinds.get(k).cloned().unwrap_or_default();
        let mut out = Vec::new();
        for k in 0..self.kinds.len() {
            let s = self.best(k);
            // (One best by a hair of chance is no answer to the game.)
            let clear = self.moments.iter().filter(|m| m.best == k && m.clear);
            let clearly = clear.count() * 2 >= self.moments.len();
            if s.of >= 5 && s.rate() >= NEARLY_ALL && clearly {
                let share = s.rate();
                out.push(Fault::Always {
                    kind: name(k),
                    share,
                });
            }
        }
        for a in 0..self.kinds.len() {
            for b in 0..a {
                let mut s = Share::default();
                for m in &self.moments {
                    let of = |k| m.scores.iter().find(|s| s.0 == k).map(|s| &s.1);
                    if let (Some(x), Some(y)) = (of(a), of(b)) {
                        let same = x.iter().zip(y).all(|(x, y)| (x - y).abs() < 1e-9);
                        s.add(f64::from(u8::from(same)));
                    }
                }
                if s.of >= 5 && s.rate() >= NEARLY_ALL {
                    out.push(Fault::Same {
                        kind: name(a),
                        other: name(b),
                    });
                }
            }
        }
        out
    }
}

impl Display for Probe {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{} moments; a clear best at {}; choosing well is worth {:+.3}; the best is another than usual at {:.0}%",
            self.moments.len(),
            self.clear(),
            self.worth(),
            self.turns() * 100.0
        )?;
        for (k, name) in self.kinds.iter().enumerate() {
            let s = self.best(k);
            if s.of > 0 {
                writeln!(f, "  {name}: best at {s} of {} moments", s.of)?;
            }
        }
        for fault in self.faults() {
            writeln!(f, "  FAULT: {fault}")?;
        }
        Ok(())
    }
}

const FREE: &str = "(planted) free win";
const IDLE: &str = "(planted) nothing";

/// Whether [`probe`] would see what is wrong in this very game: it is run
/// again with two choices planted, one always a little better than the best
/// and one that does what the first legal choice does. An error says which
/// it missed; then its silence about the game means nothing.
pub fn check_probe<M: Sync>(
    moments: &[M],
    kinds: &[&str],
    streams: u64,
    legal: impl Fn(&M) -> Vec<usize> + Sync,
    play: impl Fn(&M, usize, u64) -> f64 + Sync,
) -> Result<Probe, String> {
    let (free, idle) = (kinds.len(), kinds.len() + 1);
    let mut names = kinds.to_vec();
    names.extend([FREE, IDLE]);
    let with = |m: &M| {
        let mut l = legal(m);
        if l.len() > 1 {
            l.extend([free, idle]);
        }
        l
    };
    let found = probe(moments, &names, streams, with, |m, k, s| {
        if k == free {
            let scores = legal(m).into_iter().map(|k| play(m, k, s));
            return scores.fold(f64::MIN, f64::max) + 0.01;
        }
        let first = legal(m).first().copied().unwrap_or(0);
        play(m, if k == idle { first } else { k }, s)
    })?;
    let faults = found.faults();
    let saw_free = faults
        .iter()
        .any(|f| matches!(f, Fault::Always { kind, .. } if kind == FREE));
    let saw_idle = faults
        .iter()
        .any(|f| matches!(f, Fault::Same { kind, .. } if kind == IDLE));
    match (saw_free, saw_idle) {
        (true, true) => Ok(found),
        (false, _) => Err(format!("the probe missed a planted free win:\n{found}")),
        (_, false) => Err(format!("the probe missed a planted idle choice:\n{found}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seed::Rng;

    fn luck(a: u64, b: u64) -> f64 {
        f64::from(Rng::stream(7, a, b).unit())
    }

    #[test]
    fn an_interval_holds_the_truth_about_95_times_of_100() {
        let mut held = 0;
        for t in 0..400 {
            let mut s = Share::default();
            for g in 0..80 {
                s.add(f64::from(u8::from(luck(t, g) < 0.3)));
            }
            let [lo, hi] = s.interval();
            held += u32::from(lo <= 0.3 && 0.3 <= hi);
        }
        assert!((365..=395).contains(&held), "{held} of 400");
        assert_eq!(Share::default().interval(), [0.0, 1.0]);
    }

    /// Rock, paper and scissors have no best plan; one that wins them all has.
    #[test]
    fn a_table_tells_a_circle_from_a_king() {
        let circle = matches(&["rock", "paper", "scissors"], 0..60, |r, c, s| {
            let edge = if (r + 3 - c) % 3 == 1 { 0.9 } else { 0.1 };
            f64::from(u8::from(luck(s, 1) < edge))
        })
        .unwrap();
        assert_eq!(circle.unbeaten(0.65), None);
        assert!((circle.overall(0).rate() - 0.5).abs() < 0.1);
        let king = matches(&["king", "a", "b"], 0..60, |r, c, s| {
            let edge = [0.9, 0.5, 0.1][usize::from(r != 0) + usize::from(c == 0)];
            f64::from(u8::from(luck(s, 1) < edge))
        })
        .unwrap();
        assert_eq!(king.unbeaten(0.65), Some("king"));
        assert!(king.to_string().contains("king"));
    }

    #[test]
    fn a_panic_is_an_error() {
        let r = matches(&["a", "b"], 0..4, |_, _, s| {
            assert!(s != 3);
            1.0
        });
        assert!(r.is_err());
    }

    /// Moments are numbers; choice 0 is right when low, 1 when high.
    fn real(m: &f64, k: usize, s: u64) -> f64 {
        let fits = if k == 0 { 1.0 - m } else { *m };
        0.5 * fits + 0.3 * luck(s, k as u64)
    }

    #[test]
    fn the_probe_tells_choices_from_shams() {
        let moments: Vec<f64> = (0..40).map(|i| f64::from(i) / 39.0).collect();
        let both = |_: &f64| vec![0, 1];
        let good = probe(&moments, &["hold", "go"], 24, both, real).unwrap();
        assert_eq!(good.faults(), []);
        assert!(good.turns() > 0.3 && good.worth() > 0.05, "{good}");
        check_probe(&moments, &["hold", "go"], 24, both, real).unwrap();

        let sham = probe(&moments, &["hold", "go"], 24, both, |_, k, s| {
            0.4 * k as f64 + 0.3 * luck(s, 1)
        })
        .unwrap();
        assert!(matches!(&sham.faults()[..], [Fault::Always { kind, .. }] if kind == "go"));
        let idle = probe(&moments, &["hold", "go"], 24, both, |_, _, s| luck(s, 1)).unwrap();
        assert!(matches!(&idle.faults()[..], [Fault::Same { .. }]), "{idle}");
    }

    /// Of choices that differ by luck alone, choosing is worth nothing: the
    /// best of many noisy means must not pass for a gain.
    #[test]
    fn luck_is_not_worth_anything() {
        let moments: Vec<u64> = (0..200).collect();
        let kinds = ["a", "b", "c", "d"];
        let p = probe(
            &moments,
            &kinds,
            16,
            |_| vec![0, 1, 2, 3],
            |m, k, s| luck(m * 4 + k as u64, s),
        )
        .unwrap();
        assert!(p.worth().abs() < 0.02, "{}", p.worth());
        assert!(p.clear().rate() < 0.35);
    }

    #[test]
    fn leaders_that_change_foretell_less() {
        let games = vec![(vec![0, 1, 1], 1), (vec![1, 1, 1], 1), (vec![1, 0, 0], 0)];
        let at: Vec<f64> = foretold(&games).iter().map(Share::rate).collect();
        assert!(at[0] < at[1] && at[2] == 1.0);
    }
}
