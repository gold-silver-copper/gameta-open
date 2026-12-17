//! More kernels: a coin thrown again and again, many coins averaged, the means of samples,
//! a sequence multiplied on by a ratio, growth in steps of that ratio, and the logarithm
//! read off as the time growth takes.

use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::{self, Algebra, Form, Run, Spec};
use crate::math::number::{fraction_of, one_more};
use crate::math::pure;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, curve,
    ink,
};
use std::collections::VecDeque;

const U: Letter<Pure> = Letter::new("U");
const HEAD: Letter<Pure> = Letter::new("head");
const H: Letter<Pure> = Letter::new("h");
const N: Letter<Pure> = Letter::new("n");
const SHARE_OF_HEADS: Letter<Pure> = Letter::new("share of heads");

/// A coin thrown again and again: the share of heads so far.
#[derive(Clone)]
pub struct Coin {
    /// The chance of heads.
    pub p: f64,
    pub heads: u64,
    pub flips: u64,
    /// The last throws, newest last.
    pub recent: VecDeque<bool>,
    /// Throws a second of the viewer's time.
    pub rate: crate::Rate,
    pub clock: crate::Carry,
    pub share: Tape,
    pub dice: Dice,
    /// The lens's two parts, as a holder takes them away inside: the throws counted (without
    /// it the heads are over one throw) and the share (without it, none).
    pub counted: bool,
    pub shared: bool,
}

const THROWS_A_SECOND: Slider<Pure> =
    Slider::new(1, Range::new("throws a second", 1., 400., 30.).log());

/// How many of the last throws are drawn.
pub const COIN_SHOWN: usize = 96;

impl Coin {
    pub fn new(seed: u64) -> Self {
        Self {
            p: 0.5,
            heads: 0,
            flips: 0,
            recent: VecDeque::new(),
            rate: crate::rate!(30.),
            clock: crate::Carry::default(),
            share: Tape::new(600),
            dice: Dice::new(seed),
            counted: true,
            shared: true,
        }
    }
    /// One throw: true for heads.
    pub fn flip(&mut self) -> bool {
        let head = self.dice.chance(self.p);
        self.record(head);
        head
    }
    /// A throw whose face was settled elsewhere (a copy of another coin's).
    pub fn record(&mut self, head: bool) {
        self.flips += 1;
        self.heads += u64::from(head);
        self.recent.push_back(head);
        if self.recent.len() > COIN_SHOWN {
            self.recent.pop_front();
        }
        self.share.push([self.flips as f64, self.share_of_heads()]);
    }
    pub fn share_of_heads(&self) -> f64 {
        let throws = if self.counted { self.flips.max(1) } else { 1 };
        if self.shared {
            self.heads as f64 / throws as f64
        } else {
            0.
        }
    }
    /// The spread chance gives the share after this many throws: √(p(1 − p)/n).
    pub fn spread(&self) -> f64 {
        throw_spread(self.p, self.flips as f64)
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.heads = 0;
        self.flips = 0;
        self.recent.clear();
        self.share.clear();
    }
}

/// The last `n` throws as discs in rows filling `min`..`max`, throw i heads when `head(i)`, the
/// newest proud.
fn draw_faces(
    stage: &mut Stage,
    (min, max): ([f32; 2], [f32; 2]),
    n: usize,
    head: impl Fn(usize) -> Option<bool>,
) {
    stage.grid(min, max, COIN_SHOWN, |i| {
        let newest = i + 1 == n;
        Some(if head(i)? {
            (ink::GOLD, 1., if newest { 1.2 } else { 0.4 })
        } else {
            (ink::DIM, 0.9, if newest { 0.6 } else { 0. })
        })
    });
}

/// The share of heads so far, `shares`, against the chance `p` and two spreads either side,
/// over `n` throws.
fn share_plot(p: f64, n: f64, shares: Vec<[f64; 2]>) -> Plot {
    let band = move |sign: f64| curve(1., n, 80, move |k| p + sign * 2. * throw_spread(p, k));
    Plot {
        x: Axis::new("throws", 0., n),
        y: Axis::new("share of heads", 0., 1.),
        series: vec![
            Series::measured("share so far", Trace::Line, shares, ink::GOLD),
            Series::theory("the chance", Trace::Level, vec![[0., p]]),
            Series::theory("two spreads", Trace::Line, band(1.)),
            Series::theory("two spreads", Trace::Line, band(-1.)),
        ],
    }
}

/// The coins scene: where each coin's face is read, and the table's columns and rows for the
/// last throws.
pub const COIN_SLOTS: usize = 16;
pub const COIN_TABLE: [usize; 2] = [12, 8];

/// Coins on a table, `cols` by `rows`, coin k showing `faces[k]` (heads true; none: no
/// coin), the one at `newest` stood proud.
pub fn coin_table(
    cols: usize,
    rows: usize,
    faces: &[Option<bool>],
    newest: Option<usize>,
) -> crate::solid::Solid {
    use crate::solid::{Solid, View};
    let span = (cols.max(rows) as f32) * 0.25;
    let mut s = Solid::new(
        "coins",
        View {
            at: [0., 0., 0.15],
            distance: span * 1.1 + 0.9,
            yaw: 0.2,
            pitch: 0.85,
        },
    );
    s.put(0, 0.);
    s.put(1, cols as f32);
    s.put(2, rows as f32);
    for k in 0..cols * rows {
        let v = match faces.get(k).copied().flatten() {
            None => -1.,
            Some(h) => {
                let top = Some(k) == newest;
                match (h, top) {
                    (true, false) => 1.,
                    (false, false) => 0.,
                    (true, true) => 2.,
                    (false, true) => 3.,
                }
            }
        };
        s.put(COIN_SLOTS + k, v);
    }
    s
}

/// Stacks of coins on a grid, `cols` by `rows`, place k `coins[k]` coins tall.
pub fn coin_stacks(cols: usize, rows: usize, coins: &[u32]) -> crate::solid::Solid {
    use crate::solid::{Solid, View};
    let span = (cols.max(rows) as f32) * 0.25;
    let mut s = Solid::new(
        "coins",
        View {
            at: [0., 0.3, 0.2],
            distance: span * 1.2 + 1.2,
            yaw: 0.35,
            pitch: 0.55,
        },
    );
    s.put(0, 2.);
    s.put(1, cols as f32);
    s.put(2, rows as f32);
    s.put(5, coins.iter().copied().max().unwrap_or(0) as f32);
    for k in 0..cols * rows {
        s.put(COIN_SLOTS + k, coins.get(k).copied().unwrap_or(0) as f32);
    }
    s
}

impl Model for Coin {
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.counted = on,
            1 => self.shared = on,
            _ => {}
        }
    }
    fn set(&mut self, values: &[f64]) {
        let p = CHANCE_OF_HEADS.read(values).value();
        self.rate = crate::Rate::or_none(THROWS_A_SECOND.read(values).value());
        if p != self.p {
            self.p = p;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, self.rate) {
            self.flip();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Row::new("share of heads", pure(self.share_of_heads()))
                .against(pure(self.p))
                .spread(pure(self.spread()))
                .row(),
            Count::new("throws", self.flips, "throws").row(),
            Count::new("heads", self.heads, "heads").row(),
        ]
    }
    /// The last throws as coins on a table, each in the place its throw's number gives it
    /// (so a coin stays where it fell until a throw COIN_SHOWN later lands there), the
    /// newest proud and ringed.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let [cols, rows] = COIN_TABLE;
        let mut faces = vec![None; cols * rows];
        let first = self.flips as usize - self.recent.len();
        let mut newest = None;
        for (j, h) in self.recent.iter().enumerate() {
            let slot = (first + j) % (cols * rows);
            if let Some(f) = faces.get_mut(slot) {
                *f = Some(*h);
            }
            newest = Some(slot);
        }
        let mut s = coin_table(cols, rows, &faces, newest);
        s.flat.tag(
            [0.06, 0.07],
            format!("{} heads in {} throws", self.heads, self.flips),
            ink::INK,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.14],
            "gold: heads, silver: tails",
            ink::MUTED,
            Anchor::Start,
        );
        Some(s)
    }
    fn draw(&self, stage: &mut Stage) {
        let n = self.recent.len();
        draw_faces(stage, ([0.2, 0.16], [1.4, 0.88]), n, |i| {
            self.recent.get(i).copied()
        });
        stage.tag(
            [0.1, 0.07],
            format!("{} heads in {} throws", self.heads, self.flips),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        share_plot(self.p, (self.flips as f64).max(40.), self.share.to_vec())
    }
    fn poke(&mut self) {
        self.clear();
    }
}

const CHANCE_OF_HEADS: Slider<Pure> =
    Slider::new(0, Range::new("chance of heads", 0.1, 0.9, 0.5).sym("p"));

pub const THROW_PARAMS: &[Param] = &[CHANCE_OF_HEADS.param];
/// The time between throws, s.
const THROW_TICK: f64 = 1. / 30.;
/// The throws before all start again.
pub const THROWS: f64 = 2400.;

const P: Letter<Pure> = Letter::new("p");

/// One coin's formulas: a throw of chance p from a draw each tick, head = [U < p]; its heads
/// h ← h + head and its throws n ← n + 1 counted; the share of heads h/n.
pub fn throw_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(CHANCE_OF_HEADS, P);
    b.many(1, crate::step!(THROW_TICK));
    let u = b.draw(None, U.name);
    let head = b.named(b.less(u, p), HEAD);
    let h = b.hold::<Pure>(None, H.name);
    let more = h + head;
    b.next(h, more);
    let n = b.hold::<Pure>(None, N.name);
    let next = one_more(&b, n);
    b.next(n, next);
    let share = b.named(fraction_of(&b, h, n), SHARE_OF_HEADS);
    b.root(share);
    b.finish()
}

/// The last throws, [throw, head], kept in the run's log; all again after `THROWS` throws by
/// the clock (the throws made, not the form's count of them, so a count gone wrong is seen).
fn throw_after(run: &mut Run) {
    if (run.t() / THROW_TICK).round() >= THROWS {
        run.again();
    }
    let n = run.get(N.name);
    if n < 0.5 {
        run.log.clear();
    } else if run.log.last().is_none_or(|q| q[0] < n) {
        run.log.push([n, run.get(HEAD.name)]);
        if run.log.len() > COIN_SHOWN {
            run.log.remove(0);
        }
    }
}

/// The spread chance gives the share after n throws: √(p(1 − p)/n).
fn throw_spread(p: f64, n: f64) -> f64 {
    (p * (1. - p) / n.max(1.)).sqrt()
}

fn throw_rows(run: &Run) -> Vec<Observable> {
    // The spread of the share after the throws the clock has made (the count is the form's).
    let (p, n) = (run.get_param(0), (run.t() / THROW_TICK).round());
    vec![
        Row::new("share of heads", run.q(SHARE_OF_HEADS))
            .against(pure(p))
            .spread(pure(throw_spread(p, n)))
            .row(),
        Count::new("throws", run.get(N.name).round().max(0.) as u64, "throws").row(),
        Count::new("heads", run.get(H.name).round().max(0.) as u64, "heads").row(),
    ]
}

/// The last throws as discs in rows, the newest proud; the share so far on a line from 0 to 1
/// under them, with the chance and two spreads either side.
const TABLE: ([f32; 2], [f32; 2]) = ([0.2, 0.14], [1.4, 0.62]);
const LINE: (f32, f32, f32) = (0.2, 1.4, 0.8);

fn on_line(share: f64) -> [f32; 2] {
    let (x0, x1, y) = LINE;
    [x0 + (x1 - x0) * share.clamp(0., 1.) as f32, y]
}

fn throw_draw(run: &Run, stage: &mut Stage) {
    draw_faces(stage, TABLE, run.log.len(), |i| {
        run.log.get(i).map(|q| q[1] > 0.5)
    });
    let (p, n) = (run.get_param(0), run.get(N.name));
    let (x0, x1, y) = LINE;
    stage.line([x0, y], [x1, y], 0.002, ink::WALL, 1., 0.);
    let sd = throw_spread(p, n);
    stage.rect(
        [on_line(p - 2. * sd)[0], y - 0.03],
        [on_line(p + 2. * sd)[0], y + 0.03],
        0.,
        ink::VIOLET,
        0.35,
        0.,
    );
    let at = on_line(p);
    stage.line(
        [at[0], y - 0.05],
        [at[0], y + 0.05],
        0.002,
        ink::INK,
        0.9,
        0.2,
    );
    let share = run.get(SHARE_OF_HEADS.name);
    stage.disc(on_line(share), 0.011, ink::GOLD, 1., 0.6);
    stage.tag([x0, y + 0.06], "0", ink::MUTED, Anchor::Middle);
    stage.tag([x1, y + 0.06], "1", ink::MUTED, Anchor::Middle);
    stage.tag(
        [x0, 0.07],
        format!("{} heads in {} throws", run.get(H.name), n),
        ink::INK,
        Anchor::Start,
    );
}

fn throw_plot(run: &Run) -> Plot {
    let p = run.get_param(0);
    let n = run.get(N.name).max(40.);
    let shares: Vec<[f64; 2]> = run
        .history_of(SHARE_OF_HEADS)
        .iter()
        .map(|q| [(q[0] / THROW_TICK).floor(), q[1]])
        .filter(|q| q[0] >= 1.)
        .collect();
    share_plot(p, n, shares)
}

fn throw_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (min, max) = TABLE;
    let newest = [max[0] - 0.05, max[1] - 0.04];
    let share = on_line(run.get(SHARE_OF_HEADS.name));
    algebra::places(
        run,
        &[
            U.at([min[0] + 0.05, min[1] + 0.04]),
            HEAD.at(newest),
            H.at([(min[0] + max[0]) / 2., max[1]]),
            N.at([max[0], (min[1] + max[1]) / 2.]),
            SHARE_OF_HEADS.at(share),
            P.at(on_line(run.get_param(0))),
        ],
    )
}

/// The last throws as coins on a table, each where its throw's number puts it.
fn throw_solid(run: &Run) -> crate::solid::Solid {
    let [cols, rows] = COIN_TABLE;
    let mut faces = vec![None; cols * rows];
    let mut newest = None;
    for q in &run.log {
        let slot = (q[0] as usize).saturating_sub(1) % (cols * rows);
        if let Some(f) = faces.get_mut(slot) {
            *f = Some(q[1] > 0.5);
        }
        newest = Some(slot);
    }
    let mut s = coin_table(cols, rows, &faces, newest);
    s.flat.tag(
        [0.06, 0.07],
        format!("{} heads in {} throws", run.get(H.name), run.get(N.name)),
        ink::INK,
        Anchor::Start,
    );
    s
}

pub static THROW_SPEC: Spec = Spec {
    after: Some(throw_after),
    solid: Some(throw_solid),
    ..Spec::new(throw_form, throw_rows, throw_draw, throw_plot, throw_places)
};

pub const COIN: Lens = Lens {
    params: THROW_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("coin", |seed| {
        Box::new(Algebra::seeded(&THROW_SPEC, THROW_PARAMS, seed))
    })
};

/// The coin's own law, as a part of another lens's form: a draw uniform in 0..1 from the
/// dice of the member numbered `who` (the member evaluated when `None`), named, marked there
/// as this lens.
pub fn thrown<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    who: Option<crate::algebra::N<'b, crate::units::One>>,
    name: &'static str,
) -> crate::algebra::N<'b, crate::units::One> {
    b.entry("coin", || {
        let d = b.draw(who, name);
        b.mark(d, "a throw", 0., Some("coin"));
        d
    })
}

static LAW: crate::law::Law = crate::law::Law::new("coin");

/// The coin's own law, as a law called: a throw of `dice`, uniform in 0..1.
pub fn throw(dice: &mut crate::Dice) -> f64 {
    LAW.gives(dice.unit())
}

/// [`thrown`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    thrown(&b, None, "u");
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Coin::new(1);
        m.step(crate::dt!(1e-4));
        assert!(m.clock.part() > 0.);
        m.poke();
        assert_eq!(m.clock.part(), 0.);
    }

    #[test]
    fn the_formed_share_of_heads_comes_to_the_chance_within_its_spread() {
        for (k, p) in [0.5, 0.2, 0.85].into_iter().enumerate() {
            let mut m = Algebra::seeded(&THROW_SPEC, THROW_PARAMS, 3 + k as u64);
            m.set(&[p]);
            m.run.step(crate::dt!(2000. * THROW_TICK + 1e-9));
            let n = m.run.get("n");
            assert_eq!(n, 2000.);
            let got = m.run.get("share of heads");
            assert!((got - p).abs() < 4. * throw_spread(p, n), "{p}: {got}");
            assert_eq!(m.run.get("h"), (got * n).round());
        }
    }

    #[test]
    fn the_share_of_heads_comes_to_the_chance_within_its_spread() {
        let mut c = Coin::new(3);
        c.p = 0.3;
        for _ in 0..40_000 {
            c.flip();
        }
        assert!((c.share_of_heads() - 0.3).abs() < 4. * c.spread());
        assert!(c.spread() < 0.003);
    }

    #[test]
    fn the_table_shows_the_last_throws_where_they_fell() {
        let mut c = Coin::new(5);
        let n = COIN_TABLE[0] * COIN_TABLE[1];
        assert_eq!(n, COIN_SHOWN);
        for _ in 0..150 {
            c.flip();
            let s = c.solid().unwrap();
            let faces = &s.data[COIN_SLOTS..COIN_SLOTS + n];
            let first = c.flips as usize - c.recent.len();
            for (j, h) in c.recent.iter().enumerate() {
                let v = faces[(first + j) % n];
                let newest = j + 1 == c.recent.len();
                let want = match (*h, newest) {
                    (true, false) => 1.,
                    (false, false) => 0.,
                    (true, true) => 2.,
                    (false, true) => 3.,
                };
                assert_eq!(v, want);
            }
            let heads = faces.iter().filter(|v| **v == 1. || **v == 2.).count();
            assert_eq!(heads, c.recent.iter().filter(|h| **h).count());
        }
    }

    /// A coin at any rate, the highest too, throws at most 100,000 times a step (Z7: first at
    /// a rate whose unbounded run still ends, a million throws).
    #[test]
    fn a_coin_at_any_rate_throws_a_bounded_count_a_step() {
        let most = crate::math::probability::checked::largest(crate::Rate::new);
        for rate in [crate::rate!(1e7), most] {
            let mut c = super::Coin::new(1);
            c.rate = rate;
            c.step(crate::dt!(0.1));
            assert!(c.flips <= 100_000, "{}", c.flips);
        }
    }
}
