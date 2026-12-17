//! Many independent units that each may end at any moment with the same
//! chance a unit of time, whatever their age: the exponential is what their
//! count does. And events that come one at a time at a steady rate: counted
//! in equal windows, they make the Poisson distribution.

use super::{mean_of, thrown};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::math::calculus::{grow, grown_in, to_infinity};
use crate::math::counted;
use crate::math::functions::ln_of;
use crate::math::probability::ensemble::columns_of;
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Members;
use crate::units::{One, Unit};
use crate::{
    Anchor, Axis, Dice, Model, Observable, Param, Plot, Rgb, Series, Stage, Tape, Trace, ink, ticks,
};

const L: Letter<Pure> = Letter::new("L");
const U: Letter<Pure> = Letter::new("U");
const ENDS_NOW: Letter<Pure> = Letter::new("ends now");
const A: Letter<Pure> = Letter::new("a");
const Q: Letter<Pure> = Letter::new("q");
const H: Letter<Pure> = Letter::new("h");
const NO_MEMORY: Letter<Pure> = Letter::new("no memory");
const LEFT: Letter<Pure> = Letter::new("left");
const MEAN_AGE: Letter<Pure> = Letter::new("mean age");

/// Units that end one by one. Its counts agree (those left never more than the count, each
/// unit's age beside its flash) because only its methods change them: a count cannot be
/// written from outside.
///
/// ```compile_fail
/// let mut d = universe_math::math::Decays::new(1, 1, universe_math::rate!(1.));
/// d.left = usize::MAX;
/// ```
///
/// ```compile_fail
/// let mut d = universe_math::math::Decays::new(1, 1, universe_math::rate!(1.));
/// d.time = 0.;
/// ```
#[derive(Clone)]
pub struct Decays {
    /// Chance a unit of time of ending.
    pub rate: crate::Rate,
    count: usize,
    /// The age each unit has, or none once it has ended.
    units: Vec<Option<f64>>,
    /// How long ago each ended unit ended (for its flash).
    ended: Vec<f64>,
    left: usize,
    time: f64,
    /// Without memory, every unit's chance is the same at every age; with it off,
    /// the chance grows with age (a unit wears out).
    pub memoryless: bool,
    halved: Option<f64>,
    trace: Tape,
    pub dice: Dice,
    /// Ended since the last [`Decays::take`].
    fresh_ends: usize,
    /// The unit its time is counted in (a holder may count in hours).
    pub unit: crate::units::Given,
    /// Units added along the way by a holder: the count from the start no longer follows
    /// the exponential, so it is not measured against it.
    fed: bool,
}

impl Decays {
    pub fn new(seed: u64, count: usize, rate: crate::Rate) -> Self {
        let mut d = Self {
            rate,
            count,
            units: Vec::new(),
            ended: Vec::new(),
            left: 0,
            time: 0.,
            memoryless: true,
            halved: None,
            trace: Tape::new(900),
            dice: Dice::new(seed),
            fresh_ends: 0,
            unit: crate::units::Given::of::<Pure>(),
            fed: false,
        };
        d.fresh();
        d
    }
    /// Every unit back, at age zero (none, where no memory holds them).
    pub fn fresh(&mut self) {
        self.fed = false;
        (self.units, self.ended) = (Vec::new(), Vec::new());
        self.count = if self.room(self.count) { self.count } else { 0 };
        self.units.resize(self.count, Some(0.));
        self.ended.resize(self.count, f64::INFINITY);
        self.left = self.count;
        self.time = 0.;
        self.halved = None;
        self.fresh_ends = 0;
        self.trace.clear();
        self.trace.push([0., self.count as f64]);
    }
    /// Room for `n` more units, made: false (and no unit changed) where no memory holds them.
    fn room(&mut self, n: usize) -> bool {
        self.units.try_reserve(n).is_ok() && self.ended.try_reserve(n).is_ok()
    }
    /// More units, each at age zero (none feeds nothing; more than memory holds is refused).
    pub fn add(&mut self, n: usize) {
        if n == 0 || self.count.checked_add(n).is_none() || !self.room(n) {
            return;
        }
        self.fed = true;
        self.units.extend(std::iter::repeat_n(Some(0.), n));
        self.ended.extend(std::iter::repeat_n(f64::INFINITY, n));
        self.count += n;
        self.left += n;
    }
    /// Ended units let go, but for those that ended less than `kept_for` ago (still
    /// flashing), so a fed sample's list does not grow without end. A sample never fed keeps
    /// every unit: its count is where its law starts.
    pub fn compact(&mut self, kept_for: crate::Dt) {
        if !self.fed {
            return;
        }
        let (units, ended): (Vec<_>, Vec<_>) = (self.units.iter().copied())
            .zip(self.ended.iter().copied())
            .filter(|(u, e)| u.is_some() || *e < kept_for.s())
            .unzip();
        self.count -= (self.units.len() - units.len()).min(self.count);
        (self.units, self.ended) = (units, ended);
    }
    pub fn left(&self) -> usize {
        self.left
    }
    /// The units started with, and any added (less those let go).
    pub fn count(&self) -> usize {
        self.count
    }
    /// Whether units were added along the way.
    pub fn fed(&self) -> bool {
        self.fed
    }
    /// The age each unit has, or none once it has ended.
    pub fn units(&self) -> &[Option<f64>] {
        &self.units
    }
    /// How long ago each ended unit ended.
    pub fn ended(&self) -> &[f64] {
        &self.ended
    }
    /// `n` units, every one back at age zero (none, where no memory holds them).
    pub fn restart(&mut self, n: usize) {
        self.count = n;
        self.fresh();
    }
    /// The units left kept at their ages, every ended one let go, the clock started over: a
    /// fed sample (its count from now no longer the one it started with). In the lists it
    /// holds, so nothing is made anew (nothing to fail half way).
    pub fn start_over(&mut self) {
        self.units.retain(Option::is_some);
        self.ended.truncate(self.units.len());
        self.ended.fill(f64::INFINITY);
        self.count = self.units.len();
        self.left = self.count;
        self.fed = true;
        self.restart_clock();
        self.fresh_ends = 0;
    }
    /// The time run since the start (or the clock's last start).
    pub fn time(&self) -> f64 {
        self.time
    }
    /// `dt` of time gone by with no unit ending (a sample whose chance is taken away), every
    /// unit older by it, ended or left.
    pub fn wait(&mut self, dt: crate::Dt) {
        self.time += dt.s();
        for e in &mut self.ended {
            *e += dt.s();
        }
        for age in self.units.iter_mut().flatten() {
            *age += dt.s();
        }
    }
    /// The clock started again now, its trace from the units left (as a reaction refilled).
    pub fn restart_clock(&mut self) {
        self.time = 0.;
        self.halved = None;
        self.trace.clear();
        self.trace.push([0., self.left as f64]);
    }
    /// Unit `i` ended now by a holder, if it had not; whether it was.
    pub fn end(&mut self, i: usize) -> bool {
        match self.units.get_mut(i) {
            Some(u @ Some(_)) => {
                *u = None;
                if let Some(e) = self.ended.get_mut(i) {
                    *e = 0.;
                }
                self.left = self.left.saturating_sub(1);
                self.fresh_ends += 1;
                self.mark_half();
                true
            }
            _ => false,
        }
    }
    /// The time half the count had gone kept, the first time it has.
    fn mark_half(&mut self) {
        if self.halved.is_none() && self.left * 2 <= self.count {
            self.halved = Some(self.time);
        }
    }
    /// Whether unit `i` has not ended.
    pub fn is_left(&self, i: usize) -> bool {
        matches!(self.units.get(i), Some(Some(_)))
    }
    /// The law's count at the present time.
    pub fn law(&self) -> f64 {
        self.count as f64 * (-self.rate.per() * self.time).exp()
    }
    /// The chance a unit of this age ends in the next instant, a unit of time.
    pub fn hazard(&self, age: f64) -> f64 {
        if self.memoryless {
            self.rate.per()
        } else {
            // Worn out: no chance at birth, rising with age, with the same mean life
            // (1 / rate) as a Rayleigh lifetime of this slope has.
            std::f64::consts::PI / 2. * self.rate.per() * self.rate.per() * age
        }
    }
    /// Run `dt` units of time in small steps; how many ended.
    pub fn advance(&mut self, dt: crate::Dt) -> usize {
        let tick = crate::Step::new((0.02 / self.rate.per().max(1e-9)).max(1e-6));
        let gap = 0.02 / self.rate.per().max(1e-9);
        let mut total = 0;
        let mut ran = 0.;
        for h in ticks(dt, tick.unwrap_or(crate::Step::ONE)) {
            if self.left == 0 {
                // None left to end: the rest of the time passes at once.
                self.wait(crate::Dt::new(dt.s() - ran).unwrap_or_default());
                self.trace.push([self.time, 0.]);
                break;
            }
            ran += h.s();
            let mut ended = 0;
            for e in &mut self.ended {
                *e += h.s();
            }
            for i in 0..self.units.len() {
                let Some(Some(age)) = self.units.get(i).copied() else {
                    continue;
                };
                let p = ends_within(self.hazard(age + h.s() / 2.), h.s());
                let gone = self.dice.chance(p);
                if let Some(u) = self.units.get_mut(i) {
                    *u = if gone { None } else { Some(age + h.s()) };
                }
                if gone {
                    ended += 1;
                    if let Some(e) = self.ended.get_mut(i) {
                        *e = 0.;
                    }
                }
            }
            self.left -= ended.min(self.left);
            self.time += h.s();
            total += ended;
            self.mark_half();
            if self.time - self.trace.last().map_or(-1., |p| p[0]) >= gap {
                self.trace.push([self.time, self.left as f64]);
            }
        }
        self.fresh_ends += total;
        total
    }
    /// Ended since the last call.
    pub fn take(&mut self) -> usize {
        std::mem::take(&mut self.fresh_ends)
    }
    pub fn halved(&self) -> Option<f64> {
        self.halved
    }
    pub fn trace(&self) -> Vec<[f64; 2]> {
        self.trace.to_vec()
    }
    /// The units filling `min`..`max`: those left lit, ended ones dim, fresh ends flashing.
    pub fn draw_units(
        &self,
        stage: &mut Stage,
        min: [f32; 2],
        max: [f32; 2],
        [live, gone]: [Rgb; 2],
    ) {
        let flash = 0.15 / self.rate.per().max(1e-9);
        stage.grid(min, max, self.units.len(), |i| {
            match (self.units.get(i), self.ended.get(i)) {
                (Some(Some(_)), _) => Some((live, 0.95, 0.5)),
                (Some(None), Some(e)) if *e < flash => {
                    let k = (1. - e / flash) as f32;
                    Some((ink::mix(gone, ink::INK, k), 0.9, 2.5 * k))
                }
                _ => Some((gone, 0.35, 0.)),
            }
        });
    }
    /// The count against the law, over the time run so far (and a little more).
    pub fn survival_plot(&self, unit: crate::units::Measure) -> Plot {
        let end = (self.time.max(1. / self.rate.per().max(1e-9))).max(1e-9) * 1.05;
        let mut series = vec![Series::measured(
            "left",
            Trace::Line,
            self.trace(),
            ink::VIOLET,
        )];
        if !self.fed {
            let (n, k) = (self.count as f64, self.rate.per());
            series.push(Series::law("the law", 0., end, 80, |t| n * (-k * t).exp()));
        }
        Plot {
            x: Axis::new("time", 0., end).unit(unit),
            y: Axis::new("left", 0., self.count.max(1) as f64 * 1.05),
            series,
        }
    }
}

impl Model for Decays {
    fn set(&mut self, values: &[f64]) {
        let rate = crate::Rate::or_none(CHANCE_A_SECOND.read(values).value());
        let count = UNITS.read(values).value() as usize;
        if count != self.count {
            self.count = count;
            self.fresh();
        }
        if rate != self.rate {
            self.rate = rate;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.memoryless {
            self.memoryless = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
        if self.left == 0 && self.time > 8. / self.rate.per().max(1e-9) {
            self.fresh();
        }
    }
    /// The times in the unit its holder keeps time in, known only as it runs.
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            if self.fed {
                Count::new("units left", self.left as u64, "members").row()
            } else {
                Row::new("units left", counted::<Members>(self.left as f64))
                    .against(counted(self.law()))
                    .row()
            },
            Observable::given("time", self.time, self.unit),
        ];
        // Not fed: the half-life its units show, or until half are gone the time waited, a
        // bound below it (a miss once the law's half-life is long past). An empty sample has
        // no half to lose.
        if !self.fed && self.count > 0 {
            let law = std::f64::consts::LN_2 / self.rate.per();
            let at = self.halved.unwrap_or(self.time);
            let row = Observable::given_against("half gone at", at, law, self.unit);
            out.push(if self.halved.is_some() {
                row
            } else {
                row.not_by()
            });
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The units as seeds of a sunflower, unit i at the golden angle times i and as far
        // out as √i: lit while it lasts, dark once it has ended, a fresh end flashing and
        // throwing a ring.
        let n = self.units.len();
        let flash = 0.15 / self.rate.per().max(1e-9);
        for (i, (unit, e)) in self.units.iter().zip(&self.ended).enumerate() {
            let (at, seed) = seed_at(i, n);
            match unit {
                Some(_) => stage.disc(at, seed, ink::VIOLET, 0.95, 0.45),
                None if *e < flash => {
                    let k = (1. - e / flash) as f32;
                    stage.disc(at, seed, ink::mix(ink::DIM, ink::INK, k), 1., 2.5 * k);
                    stage.ring(
                        at,
                        seed * (1. + 5. * (1. - k)),
                        0.0015,
                        ink::INK,
                        k,
                        0.5 * k,
                    );
                }
                _ => stage.disc(at, seed * 0.8, ink::DIM, 0.4, 0.),
            }
        }
        stage.tag(
            [0.1, 0.07],
            format!("{} of {} left", self.left, self.count),
            ink::INK,
            Anchor::Start,
        );
        if let Some(t) = self.halved {
            stage.tag(
                [0.1, 0.13],
                format!("half gone at {} {}", crate::short(t), self.unit.measure()),
                ink::MUTED,
                Anchor::Start,
            );
        }
    }
    fn plot(&self) -> Plot {
        self.survival_plot(self.unit.measure())
    }
    fn poke(&mut self) {
        self.fresh();
    }
}

const CHANCE_A_SECOND: Slider<Pure> = Slider::new(
    0,
    Range::new("chance a second", 0.05, 2., 0.35).log().sym("k"),
);
const UNITS: Slider<Members> = Slider::new(1, Range::new("units", 100., 1600., 900.).whole());

pub const END_PARAMS: &[Param] = &[CHANCE_A_SECOND.param, UNITS.param];
/// The time between the units' throws, s.
const END_TICK: f64 = 0.02;

/// The chance a unit of steady chance `rate` a second ends within `tau`: 1 − e^(−rate·τ).
fn ending<'b, T: Unit>(b: &'b Build<T>, rate: N<'b, One>, tau: N<'b, One>) -> N<'b, One> {
    let one = b.number(1.);
    let lasts = grown_in(b, one, -rate, tau);
    b.hush(lasts);
    one - lasts
}

/// The exponential's own law, as a part of another lens's form: the chance a unit of steady
/// chance `rate` a second ends within the time `tau`, 1 − e^(−rate·τ), marked there as this
/// lens.
pub fn chance_to_end<'b, T: Unit>(
    b: &'b Build<T>,
    rate: N<'b, One>,
    tau: N<'b, One>,
) -> N<'b, One> {
    b.entry("exponential", || {
        let q = ending(b, rate, tau);
        b.mark(q, "the chance to end", 0., Some("exponential"));
        q
    })
}

/// The wait till a unit of steady chance `rate` a second ends, from a throw `u` even in
/// 0..1: −ln(1 − U)/rate (its chance to last longer than t is e^(−rate·t)).
fn waiting<'b, T: Unit>(b: &'b Build<T>, u: N<'b, One>, rate: N<'b, One>) -> N<'b, One> {
    -ln_of(b, b.number(1.) - u) / rate
}

/// The exponential's own law, as a part of another lens's form: the wait till a unit of
/// steady chance `rate` ends, drawn from the throw `u`, −ln(1 − U)/rate, marked there as this
/// lens.
pub fn wait_of<'b, T: Unit>(b: &'b Build<T>, u: N<'b, One>, rate: N<'b, One>) -> N<'b, One> {
    b.entry("exponential", || {
        let w = waiting(b, u, rate);
        b.mark(w, "a wait drawn", 0., Some("exponential"));
        w
    })
}

static LAW: crate::law::Law = crate::law::Law::new("exponential");

/// The exponential's own law, as a law called: the chance a unit of steady chance `rate` a
/// second ends within `t`, 1 − e^(−rate·t).
pub fn ends_within(rate: f64, t: f64) -> f64 {
    LAW.gives(1. - grow(1., -rate, t))
}

/// [`chance_to_end`] and [`wait_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let rate = b.number(0.5);
    chance_to_end(&b, rate, b.number(0.1));
    wait_of(&b, b.draw(None, "u"), rate);
    b.finish()
}

const K: Letter<Pure> = Letter::new("k");

/// One unit's formulas, run as an ensemble of units: each tick a coin ends it if it is left
/// (L ← L − L·[U < q]), q = 1 − e^(−hτ) from its hazard h, the same k at every age (no memory);
/// taken away, a hazard that grows with the unit's age a, (π/2)·k·(k·a), k·a its age in mean
/// lives, with the same mean life (the units wear out). Its age grows while it is left (a ← a + τ·L); over all units the count
/// left and the mean age. Beside it, a wait drawn afresh each tick from another throw W,
/// −ln(1 − W)/k, and its mean over the units.
pub fn end_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(CHANCE_A_SECOND, K);
    b.many(900, crate::step!(END_TICK));
    let tau = b.constant::<Pure>(END_TICK, "τ");
    let one = b.number(1.);
    let age = b.hold::<Pure>(None, A.name);
    let same = b.named(b.number(1.), NO_MEMORY);
    b.mark(same, "no memory: the same coin at every age", 0., None);
    let who = b.site();
    b.hush(who);
    let u = thrown(&b, Some(who), U.name);
    b.hush(u);
    let middle_age = age + b.number(0.5) * tau;
    let lives = b.name::<Pure>(k * middle_age, "age in mean lives");
    b.hush(lives);
    let wear = b.number(std::f64::consts::FRAC_PI_2) * k * lives;
    let hazard = b.named(same * k + (one - same) * wear, H);
    let q = b.named(ending(&b, hazard, tau), Q);
    let throw = b.name::<Pure>(b.less(u, q), "a coin");
    let left = b.hold::<Pure>(Some(one), L.name);
    let ends = b.named(left * throw, ENDS_NOW);
    b.next(left, left - ends);
    b.next(age, age + tau * left);
    let all = b.gather(Stat::Sum, left, LEFT.name);
    let w = thrown(&b, Some(who), "W");
    b.join(w, u);
    b.hush(w);
    let wait = b.name::<Pure>(waiting(&b, w, k), "a wait");
    let mean_wait = mean_of(&b, wait, "mean wait");
    let mean_age = mean_of(&b, age, MEAN_AGE.name);
    b.join(mean_age, mean_wait);
    b.root(all);
    b.finish()
}

/// The share of the units left at time `t`, read off the run's log (0 past its end).
fn left_at(run: &Run, t: f64) -> f64 {
    let n = run.members().max(1) as f64;
    let i = run.log.partition_point(|q| q[0] < t);
    match (
        i.checked_sub(1).and_then(|j| run.log.get(j)),
        run.log.get(i),
    ) {
        (Some(a), Some(b)) if b[0] > a[0] => {
            (a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0])) / n
        }
        (_, Some(b)) => b[1] / n,
        _ => 0.,
    }
}

pub fn end_law(k: f64, n: f64, t: f64) -> (f64, f64) {
    (n * (-k * t).exp(), (1. - (-k * t).exp()) / k)
}

fn end_after(run: &mut Run) {
    run.resize(run.get_param(1).round() as usize);
    let k = run.get_param(0).max(1e-6);
    if run.t() > 8. / k {
        run.again();
    }
    let t = run.t();
    if t < 1e-9 {
        run.log.clear();
    }
    if run.log.last().is_none_or(|q| q[0] < t) {
        run.log.push([t, run.get(LEFT.name)]);
    }
}

/// When the count first came to half, read from the run's log.
fn half_gone(run: &Run) -> Option<f64> {
    let n = run.members() as f64;
    run.log.iter().find(|q| q[1] * 2. <= n).map(|q| q[0])
}

fn end_rows(run: &Run) -> Vec<Observable> {
    let (k, t) = (run.get_param(0), run.t());
    let n = run.members() as f64;
    let (left, age) = end_law(k, n, t);
    let p = (-k * t).exp();
    let mut out = vec![
        Row::new("units left", counted::<Members>(run.get(LEFT.name)))
            .against(counted(left))
            .spread(counted((n * p * (1. - p)).sqrt()))
            .row(),
        // Ages are counted a tick at a time: before the first tick none is counted yet.
        Row::new("mean age", run.q(MEAN_AGE))
            .against(pure(age))
            .row()
            .waiting_if(run.tick == 0),
        Row::new(
            "a wait drawn, on average",
            run.q(Letter::<Pure>::new("mean wait")),
        )
        .against(pure(1. / k))
        .spread(pure(1. / (k * n.max(1.).sqrt())))
        .row(),
        Row::new("time", pure(t)).row(),
    ];
    // Once nearly all have ended, the mean life is the area under the share left, out to
    // where none is.
    let life = Row::new(
        "mean life, the area under the share left",
        pure(to_infinity(|s| left_at(run, s), 0.)),
    );
    out.push(if t * k >= 6. {
        life.against(pure(1. / k))
            .spread(pure(1. / (k * n.max(1.).sqrt())))
            .row()
    } else {
        life.row()
    });
    if let Some(h) = half_gone(run) {
        out.push(
            Row::new("half gone at", pure(h))
                .against(pure(std::f64::consts::LN_2 / k))
                .row(),
        );
    }
    out
}

/// The units as seeds of a sunflower, unit i at the golden angle times i and as far out as
/// √i: lit while left, dark once ended, an end this tick ringed.
const FLOWER: ([f32; 2], f32) = ([0.8, 0.53], 0.43);

fn seed_at(i: usize, n: usize) -> ([f32; 2], f32) {
    let (c, outer) = FLOWER;
    let spacing = outer / (n.max(1) as f32).sqrt();
    let golden = std::f32::consts::PI * (3. - 5f32.sqrt());
    let (r, a) = (spacing * (i as f32 + 0.5).sqrt(), golden * i as f32);
    ([c[0] + r * a.cos(), c[1] + r * a.sin()], spacing * 0.36)
}

fn end_draw(run: &Run, stage: &mut Stage) {
    let [left, ends] = columns_of(run, [L.name, ENDS_NOW.name]);
    let n = left.len();
    for (i, l) in left.iter().enumerate() {
        let (at, seed) = seed_at(i, n);
        if *l > 0.5 {
            stage.disc(at, seed, ink::VIOLET, 0.95, 0.45);
        } else if ends.get(i).is_some_and(|e| *e > 0.5) {
            stage.disc(at, seed, ink::INK, 1., 2.);
            stage.ring(at, seed * 3., 0.0015, ink::INK, 0.8, 0.4);
        } else {
            stage.disc(at, seed * 0.8, ink::DIM, 0.4, 0.);
        }
    }
    stage.tag(
        [0.1, 0.07],
        format!("{} of {} left", run.get(LEFT.name), n),
        ink::INK,
        Anchor::Start,
    );
    if let Some(h) = half_gone(run) {
        stage.tag(
            [0.1, 0.13],
            format!("half gone at {} s", crate::short(h)),
            ink::MUTED,
            Anchor::Start,
        );
    }
}

fn end_plot(run: &Run) -> Plot {
    let k = run.get_param(0).max(1e-6);
    let n = run.members() as f64;
    let end = run.t().max(1. / k) * 1.05;
    Plot {
        x: Axis::new("time", 0., end).word("s"),
        y: Axis::new("left", 0., n * 1.05),
        series: vec![
            Series::measured("left", Trace::Line, run.log.clone(), ink::VIOLET),
            Series::law("N e^(−kt)", 0., end, 80, |t| end_law(k, n, t).0),
        ],
    }
}

fn end_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let n = run.members();
    let watched = run.watched();
    let (me, _) = seed_at(watched, n);
    let (c, outer) = FLOWER;
    algebra::places(
        run,
        &[
            L.at(me),
            U.at([me[0] + 0.03, me[1]]),
            ENDS_NOW.at([me[0], me[1] + 0.03]),
            A.at([me[0] - 0.03, me[1]]),
            Q.at([c[0] + outer, c[1] - outer * 0.6]),
            H.at([c[0] + outer, c[1] - outer * 0.3]),
            NO_MEMORY.at([c[0] - outer, c[1] - outer * 0.6]),
            K.at([c[0] + outer, c[1] - outer]),
            LEFT.at([c[0], c[1] - outer]),
            MEAN_AGE.at([c[0] - outer, c[1] + outer * 0.6]),
        ],
    )
}

pub static END_SPEC: Spec = Spec {
    after: Some(end_after),
    ..Spec::new(end_form, end_rows, end_draw, end_plot, end_places)
};

pub const EXPONENTIAL: crate::Lens = crate::Lens {
    formula: Some("half-life"),
    params: END_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("All back"),
    ..crate::math::spine::lens_of("exponential", |seed| {
        Box::new(Algebra::seeded(&END_SPEC, END_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    /// A unit a holder ends ends now: it flashes (a fed sample keeps it while it does) and the
    /// next take counts it, once (W5).
    #[test]
    fn a_unit_ended_by_its_holder_ends_now() {
        let mut d = super::Decays::new(1, 1, crate::rate!(1.));
        d.add(1);
        assert!(d.end(0));
        assert!(!d.end(0));
        assert_eq!(d.ended().first(), Some(&0.));
        d.compact(crate::dt!(0.5));
        assert_eq!((d.count(), d.units().len()), (2, 2));
        assert_eq!(d.take(), 1);
        assert_eq!(d.take(), 0);
    }

    /// X5: time waited ages the units that ended as it ages the clock: one ended a second ago
    /// no longer flashes.
    #[test]
    fn a_wait_ages_the_units_that_ended() {
        let mut d = super::Decays::new(1, 1, crate::rate!(1.));
        d.add(1);
        assert!(d.end(0));
        d.wait(crate::dt!(1.));
        d.compact(crate::dt!(0.5));
        assert_eq!((d.count(), d.left()), (1, 1));
    }

    /// X6: a unit a holder ends counts toward the half gone: two units, one ended at time 1,
    /// half are gone at 1.
    #[test]
    fn a_unit_ended_by_its_holder_counts_toward_half() {
        let mut d = super::Decays::new(1, 2, crate::rate!(1.));
        d.wait(crate::dt!(1.));
        assert!(d.end(0));
        d.wait(crate::dt!(1.));
        assert_eq!(d.halved(), Some(1.));
    }

    /// W6 and Z1, by the range of a time: the clock, and a survivor's age though the clock
    /// starts over between waits, stay numbers through the largest times, waited or run with
    /// none left.
    #[test]
    fn a_clock_and_an_age_of_the_largest_times_stay_finite() {
        let most = crate::math::probability::checked::largest(crate::Dt::new);
        let mut d = super::Decays::new(1, 1, crate::Rate::NONE);
        d.wait(most);
        d.start_over();
        d.wait(most);
        assert!(
            d.units().iter().flatten().all(|a| a.is_finite()),
            "{:?}",
            d.units()
        );
        let mut d = super::Decays::new(1, 0, crate::rate!(1.));
        d.wait(most);
        d.wait(most);
        d.advance(most);
        assert!(d.time().is_finite(), "{}", d.time());
    }

    /// A count no memory can hold is refused whole: a sample made of it has none, and adding it
    /// to a sample leaves the sample as it was (its count, what is left, whether it is fed).
    #[test]
    fn an_impossible_decay_count_is_refused() {
        let d = super::Decays::new(1, usize::MAX, crate::rate!(1.));
        assert_eq!((d.count, d.left()), (0, 0));
        let mut d = super::Decays::new(1, 3, crate::rate!(1.));
        d.add(usize::MAX);
        assert_eq!((d.count, d.left(), d.fed), (3, 3, false));
    }

    /// A sample started (not fed) keeps its half-life row before half its units have gone: the
    /// time waited so far as a bound below it, a miss once the law's half-life is long past.
    #[test]
    fn the_half_life_row_is_there_before_half_are_gone() {
        use crate::Model;
        let mut d = super::Decays::new(1, 1200, crate::rate!(0.01));
        d.advance(crate::dt!(1.));
        let row = d
            .observables()
            .into_iter()
            .find(|o| o.name() == "half gone at");
        assert!(row.is_some_and(|o| o.seen() == crate::Seen::NotBy && o.off().is_none()));
    }

    /// An empty sample (a ward's stays before anyone comes) shows no half-life: no unit of it
    /// can end, so no time waited is a bound on one.
    #[test]
    fn an_empty_sample_shows_no_half_life() {
        use crate::Model;
        let mut d = super::Decays::new(1, 0, crate::rate!(1.));
        d.advance(crate::dt!(10.));
        assert!(!d.observables().iter().any(|o| o.name() == "half gone at"));
    }

    /// A sample never fed keeps its start when compacted: its law and its fresh start are
    /// those of the count it began with.
    #[test]
    fn compacting_a_sample_never_fed_keeps_its_start() {
        let mut d = super::Decays::new(3, 600, crate::rate!(0.5));
        d.advance(crate::dt!(2.));
        let law = d.law();
        d.compact(crate::dt!(0.));
        assert_eq!((d.count, d.law()), (600, law));
        d.fresh();
        assert_eq!(d.left(), 600);
    }

    /// Adding no units feeds nothing: a sample given none is still never fed, so compacting
    /// it keeps its start and its fresh start has every unit it began with.
    #[test]
    fn adding_no_units_feeds_nothing() {
        let mut d = super::Decays::new(3, 600, crate::rate!(0.5));
        d.add(0);
        d.advance(crate::dt!(2.));
        d.compact(crate::dt!(0.));
        d.fresh();
        assert_eq!((d.count, d.left()), (600, 600));
    }

    /// Started over, a sample keeps its units left at their ages in the very lists it held
    /// (nothing made anew, so nothing can fail half way and leave its counts apart from its
    /// units): its count and those left are the units kept, every one of them left (U8).
    #[test]
    fn a_sample_started_over_keeps_its_units_in_place() {
        let mut d = super::Decays::new(3, 400, crate::rate!(0.5));
        d.advance(crate::dt!(1.));
        let (units, left) = (d.units().as_ptr(), d.left());
        let ages: Vec<f64> = d.units().iter().flatten().copied().collect();
        assert!(left < 400 && left > 0, "{left}");
        d.start_over();
        assert_eq!(d.units().as_ptr(), units);
        assert_eq!((d.count(), d.left(), d.units().len()), (left, left, left));
        assert_eq!(
            d.units().iter().flatten().copied().collect::<Vec<_>>(),
            ages
        );
        assert!(d.ended().iter().all(|e| e.is_infinite()) && d.ended().len() == left);
        assert_eq!(
            (d.time(), d.halved(), d.take(), d.fed()),
            (0., None, 0, true)
        );
    }

    /// A sample whose every unit has ended passes the rest of its time at once (the gate asks
    /// the radioactive-decay lens's binding wrong, its polonium then decays in a blink, and
    /// its frames ticked through 1200 empty places a hundred thousand times each).
    #[test]
    fn a_sample_all_gone_passes_the_rest_of_its_time_at_once() {
        let mut d = super::Decays::new(1, 1200, crate::rate!(1e9));
        let before = crate::ticks_taken();
        for _ in 0..10 {
            d.advance(crate::dt!(1.));
        }
        // Counted, not timed: a step to find none left, then the rest at once, each second.
        let steps = crate::ticks_taken() - before;
        assert_eq!(d.left(), 0);
        assert!((d.time - 10.).abs() < 1e-9, "{}", d.time);
        assert!(steps <= 20, "{steps} steps");
    }

    use super::*;

    #[test]
    fn the_formed_units_leave_the_exponential_and_their_mean_age_comes_to_one_over_k() {
        for (s, &(k, n)) in [(0.35, 900.), (1.5, 1600.), (0.1, 400.)].iter().enumerate() {
            let mut m = Algebra::seeded(&END_SPEC, END_PARAMS, 7 + s as u64);
            m.set(&[k, n]);
            for _ in 0..(1.2 / k / 0.05).round() as usize {
                m.step(crate::dt!(0.05));
            }
            let t = m.run.t();
            let (left, age) = end_law(k, n, t);
            let p = (-k * t).exp();
            let sd = (n * p * (1. - p)).sqrt();
            let got = m.run.get("left");
            assert!((got - left).abs() < 4. * sd + 1., "{k}: {got} vs {left}");
            // The mean age, by a tick's coin, to the integral within its own spread.
            let got = m.run.get("mean age");
            assert!((got - age).abs() < 0.06 / k, "{k}: {got} vs {age}");
            // Half gone near ln 2/k.
            let h = half_gone(&m.run).unwrap_or(0.);
            assert!((h * k - std::f64::consts::LN_2).abs() < 0.12, "{k}: {h}");
        }
    }

    #[test]
    fn taking_a_part_away_breaks_the_ending() {
        // Without the same coin at every age the units wear out: early on far fewer end
        // than the exponential's count says.
        let mut m = Algebra::seeded(&END_SPEC, END_PARAMS, 3);
        m.switch(0, false);
        for _ in 0..20 {
            m.step(crate::dt!(0.05));
        }
        let (law, _) = end_law(0.35, 900., m.run.t());
        let got = m.run.get("left");
        assert!(got > law + 100., "{got} against {law}");
    }

    #[test]
    fn a_seed_is_lit_for_every_unit_left() {
        let mut d = Decays::new(4, 900, crate::rate!(0.35));
        for _ in 0..30 {
            d.advance(crate::dt!(0.1));
            let mut stage = Stage::default();
            d.draw(&mut stage);
            let lit = stage
                .sprites
                .iter()
                .filter(|s| s.shape == crate::Shape::Disc && s.color == ink::VIOLET)
                .count();
            assert_eq!(lit, d.left());
        }
    }

    #[test]
    fn independent_units_leave_the_exponential() {
        let mut d = Decays::new(1, 1600, crate::rate!(0.5));
        d.advance(crate::dt!(2.));
        let law = 1600. * (-1f64).exp();
        // Binomial spread: about 19 units.
        assert!(
            (d.left() as f64 - law).abs() < 80.,
            "{} against {law}",
            d.left()
        );
        // Half gone near ln 2 / k.
        let h = d.halved().unwrap_or(0.);
        assert!((h - std::f64::consts::LN_2 / 0.5).abs() < 0.15, "{h}");
    }

    /// The plot draws the law where the rows measure against it: not once a holder has fed
    /// in units along the way (the count from the start no longer follows it).
    #[test]
    fn the_plot_claims_the_law_only_where_the_rows_do() {
        let agree = |d: &Decays| {
            d.plot().series.iter().any(|s| s.name == "the law")
                == d.observables().iter().any(|o| o.predicted().is_some())
        };
        let mut d = Decays::new(2, 400, crate::rate!(0.5));
        d.advance(crate::dt!(0.5));
        assert!(agree(&d));
        d.add(50);
        d.advance(crate::dt!(0.5));
        assert!(agree(&d));
    }

    /// Compacting lets go only the units ended longer ago than asked, and keeps the count the
    /// list's length with every unit left still there.
    #[test]
    fn compacting_keeps_the_left_and_the_flashing() {
        let mut d = Decays::new(3, 600, crate::rate!(0.5));
        d.advance(crate::dt!(1.));
        d.add(40);
        d.advance(crate::dt!(0.2));
        let left = d.left();
        let kept = left + d.ended.iter().filter(|e| **e < 0.3).count();
        d.compact(crate::dt!(0.3));
        assert_eq!((d.left(), d.count, d.units.len()), (left, kept, kept));
        d.compact(crate::dt!(0.));
        assert!(d.count == left && d.units.iter().all(Option::is_some));
    }

    #[test]
    fn units_that_wear_out_do_not_leave_the_exponential() {
        let mut d = Decays::new(2, 1600, crate::rate!(0.5));
        d.memoryless = false;
        d.fresh();
        // Early on almost none end: far above the exponential's count.
        d.advance(crate::dt!(0.5));
        let law = 1600. * (-0.25f64).exp();
        assert!(d.left() as f64 > law + 150., "{} against {law}", d.left());
    }

    /// Y8: time waited ages every unit, those left too: a unit left a second later is a
    /// second old.
    #[test]
    fn a_wait_ages_the_units_left() {
        let mut d = super::Decays::new(1, 1, crate::rate!(1.));
        d.wait(crate::dt!(1.));
        assert_eq!(d.units(), [Some(1.)]);
    }

    /// Y4: a retention age is a time: one of no number is none, so a unit just ended is kept
    /// while it flashes.
    #[test]
    fn a_retention_of_no_number_lets_no_unit_go() {
        let mut d = super::Decays::new(1, 1, crate::rate!(1.));
        d.add(1);
        assert!(d.end(0));
        for kept in [f64::NAN, 0.5] {
            if let Some(kept) = crate::Dt::new(kept) {
                d.compact(kept);
            }
        }
        assert_eq!(d.units().len(), 2);
    }
}
