use super::{mean_of, spread_of, thrown, wait_of};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat, ensemble};
use crate::kit;
use crate::math::number::{squared, to_the_real};
use crate::math::probability::ensemble::columns_of;
use crate::math::pure;
use crate::math::series::exp_series;
use crate::units::Pure;
use crate::{Anchor, Axis, Dice, Model, Observable, Param, Plot, Series, Stage, Trace, ink};
use crate::{Dt, Rate, Step};

const U: Letter<Pure> = Letter::new("U");
const WAIT: Letter<Pure> = Letter::new("wait");
const LAMBDA: Letter<Pure> = Letter::new("λ");
const T: Letter<Pure> = Letter::new("T");
const NEXT_EVENT: Letter<Pure> = Letter::new("next event");
const C: Letter<Pure> = Letter::new("c");
const W: Letter<Pure> = Letter::new("w");
const OPEN: Letter<Pure> = Letter::new("open");
const WINDOWS_OPEN: Letter<Pure> = Letter::new("windows open");
const MEAN_COUNT: Letter<Pure> = Letter::new("mean count");
const SIGMA: Letter<Pure> = Letter::new("σ");
const VARIANCE_OF_THE_COUNTS: Letter<Pure> = Letter::new("variance of the counts");

/// Events at a steady rate, counted in equal windows. Its state is its own: the rate and the
/// window are set by [`Counts::new`], [`Counts::set_rate`] and [`Counts::set_window`], the
/// window a [`Step`] (longer than none) and the rate a [`Rate`] (finite, none or more), and a
/// rate is not a duration:
///
/// ```compile_fail,E0616
/// use universe_math::{rate, step, math::Counts};
/// let mut c = Counts::new(1, rate!(4.), step!(1.), true);
/// c.window = 0.; // a window that never closes
/// ```
///
/// ```compile_fail,E0308
/// use universe_math::{rate, step, math::Counts};
/// let _ = Counts::new(1, step!(1.), rate!(4.), true); // the rate and the window swapped
/// ```
#[derive(Clone)]
pub struct Counts {
    /// Events a unit of time, when the counter makes its own.
    rate: Rate,
    /// The window's length.
    window: Step,
    /// Whether it makes its own events (or is fed them).
    own: bool,
    /// How far into the window it is.
    into: Dt,
    now: usize,
    /// How many windows held each count.
    tally: Vec<usize>,
    windows: usize,
    /// When each recent event came, for the strip.
    marks: Vec<f64>,
    time: Dt,
    /// The wait until its next own event (none: never, at a rate of none).
    next: Option<Dt>,
    dice: Dice,
    /// Whether it counts what comes (any of the Poisson lens's switches taken away: it hears
    /// nothing).
    on: bool,
    /// Events counted when [`Counts::take_new`] was last called.
    taken: usize,
}

impl Counts {
    /// The most events a window holds: the tally keeps a place for each count up to it.
    pub const MOST: usize = 1_000_000;
    /// A counter of events at `rate`, in windows of `window`, making its own events when `own`.
    pub fn new(seed: u64, rate: Rate, window: Step, own: bool) -> Self {
        let mut dice = Dice::new(seed);
        let next = wait(&mut dice, rate);
        Self {
            rate,
            window,
            own,
            into: Dt::ZERO,
            now: 0,
            tally: vec![0; 40],
            windows: 0,
            marks: Vec::new(),
            time: Dt::ZERO,
            next,
            dice,
            on: true,
            taken: 0,
        }
    }
    /// The rate its own events come at, or its holder's events are expected at: a rate changed,
    /// its next own event drawn at it.
    pub fn set_rate(&mut self, rate: Rate) {
        if rate != self.rate {
            self.rate = rate;
            self.next = wait(&mut self.dice, rate);
        }
    }
    /// The window's length.
    pub fn window(&self) -> Step {
        self.window
    }
    /// Count in windows of `window` from now on.
    pub fn set_window(&mut self, window: Step) {
        self.window = window;
    }
    /// How many windows held each count.
    pub fn tally(&self) -> &[usize] {
        &self.tally
    }
    /// Every event counted, in closed windows and the one open now.
    pub fn counted(&self) -> usize {
        self.tally
            .iter()
            .enumerate()
            .map(|(k, n)| k * n)
            .sum::<usize>()
            + self.now
    }
    /// Events counted since the last call (or the last clear).
    pub fn take_new(&mut self) -> usize {
        let counted = self.counted();
        counted.saturating_sub(std::mem::replace(&mut self.taken, counted))
    }
    /// A fresh run: nothing counted, no event on its strip, its next own event drawn at the
    /// rate set now.
    pub fn clear(&mut self) {
        self.taken = 0;
        self.tally.iter_mut().for_each(|t| *t = 0);
        self.windows = 0;
        self.now = 0;
        self.into = Dt::ZERO;
        self.marks.clear();
        self.time = Dt::ZERO;
        self.next = wait(&mut self.dice, self.rate);
    }
    /// `events` came at the end of `dt` (heard only while it counts): the windows it closes
    /// counted at once, the first with what the open one held, the rest with none. None (the
    /// counter unchanged) where its clock, the count of windows, or the open window's count (at
    /// most [`Counts::MOST`]) would be more than it holds.
    pub fn feed(&mut self, events: usize, dt: crate::Dt) {
        let events = if self.on { events } else { 0 };
        let (time, into, w) = (
            self.time.s() + dt.s(),
            self.into.s() + dt.s(),
            self.window.s(),
        );
        let closed = (into / w).floor();
        let windows = (closed < usize::MAX as f64)
            .then(|| self.windows.checked_add(closed as usize))
            .flatten();
        let (Some(windows), Some(time)) = (windows, Dt::new(time)) else {
            return;
        };
        let held = if windows > self.windows { 0 } else { self.now };
        let Some(now) = held.checked_add(events).filter(|n| *n <= Self::MOST) else {
            return;
        };
        if windows > self.windows {
            if self.tally.len() <= self.now {
                self.tally.resize(self.now + 1, 0);
            }
            if let Some(t) = self.tally.get_mut(self.now) {
                *t += 1;
            }
            if let Some(t) = self.tally.first_mut() {
                *t += windows - self.windows - 1;
            }
            self.now = 0;
        }
        // The time into the open window from the windows counted closed: one reckoning.
        let into = Dt::new(into - closed * w).unwrap_or_default();
        (self.time, self.into, self.windows) = (time, into, windows);
        let time = time.s();
        self.marks.extend(std::iter::repeat_n(time, events));
        self.now = now;
        self.marks.retain(|m| time - m < 4. * w);
    }
    /// Events a unit of time over the last window (those heard less than a window ago).
    pub fn recent_rate(&self) -> Rate {
        let (time, w) = (self.time.s(), self.window.s());
        let heard = self.marks.iter().filter(|m| time - **m < w).count() as f64;
        Rate::saturating(heard / w)
    }
    pub fn windows(&self) -> usize {
        self.windows
    }
    /// The mean count a window, measured.
    pub fn mean(&self) -> f64 {
        let sum: usize = self.tally.iter().enumerate().map(|(k, n)| k * n).sum();
        sum as f64 / self.windows.max(1) as f64
    }
    pub fn variance(&self) -> f64 {
        let m = self.mean();
        let sum: f64 = self
            .tally
            .iter()
            .enumerate()
            .map(|(k, n)| (k as f64 - m).powi(2) * *n as f64)
            .sum();
        sum / self.windows.max(1) as f64
    }
    /// The share of windows with each count, against Poisson's at the measured mean (at most
    /// a thousand bars).
    pub fn histogram(&self, mean: f64) -> Plot {
        let w = self.windows.max(1) as f64;
        let top = (mean + 4. * mean.sqrt() + 3.).min(1_000.) as usize;
        let bars: Vec<[f64; 2]> = (0..top)
            .map(|k| [k as f64, self.tally.get(k).copied().unwrap_or(0) as f64 / w])
            .collect();
        let law: Vec<[f64; 2]> = (0..top).map(|k| [k as f64, poisson(mean, k)]).collect();
        let peak = law.iter().map(|p| p[1]).fold(0., f64::max);
        Plot {
            x: Axis::new("count in a window", -0.5, top as f64 - 0.5),
            y: Axis::new("share of windows", 0., (peak * 1.5).max(0.05)),
            series: vec![
                Series::measured("windows", Trace::Bars, bars, ink::GOLD),
                Series::theory("Poisson", Trace::Dots, law),
            ],
        }
    }
    pub fn draw_strip(&self, stage: &mut Stage, y: f32, x0: f32, x1: f32) {
        let span = 4. * self.window.s();
        stage.line([x0, y], [x1, y], 0.002, ink::DIM, 0.8, 0.);
        for k in 0..=4 {
            let x = x1 - (x1 - x0) * k as f32 / 4. + (x1 - x0) * (self.into.s() / span) as f32;
            if x >= x0 && x <= x1 {
                stage.line([x, y - 0.03], [x, y + 0.03], 0.002, ink::WALL, 0.9, 0.);
            }
        }
        for m in &self.marks {
            let x = x1 - (x1 - x0) * ((self.time.s() - m) / span) as f32;
            let fresh = (1. - (self.time.s() - m) / (0.3 * self.window.s())).max(0.) as f32;
            stage.line(
                [x, y - 0.045],
                [x, y + 0.045],
                0.003,
                ink::GOLD,
                0.9,
                0.4 + 2. * fresh,
            );
        }
    }
}

/// The wait for the next own event at `rate`: one that comes at any rate of some events (at
/// most the most a time holds), none (never) at a rate of none.
fn wait(dice: &mut Dice, rate: Rate) -> Option<Dt> {
    let w = dice.wait(rate);
    (rate.per() > 0.).then(|| Dt::new(w).unwrap_or(Dt::MOST))
}

static LAW: crate::law::Law = crate::law::Law::new("poisson");

/// Poisson's own law, as a law called: the chance of `k` events in a window that holds `m`
/// on average, mᵏ·e^(−m)/k!.
pub fn poisson(m: f64, k: usize) -> f64 {
    LAW.gives((1..=k).fold((-m).exp(), |p, i| p * m / i as f64))
}

const EVENTS_A_SECOND: Slider<Pure> =
    Slider::new(0, Range::new("events a second", 0.5, 30., 4.).log());
const WINDOW: Slider<Pure> = Slider::new(1, Range::new("window", 0.1, 2., 1.));

pub const POISSON_PARAMS: &[Param] = &[EVENTS_A_SECOND.param, WINDOW.param];

impl Model for Counts {
    fn switch(&mut self, _: usize, on: bool) {
        self.on = on;
    }
    fn set(&mut self, values: &[f64]) {
        let (Some(rate), Some(window)) = (
            Rate::new(EVENTS_A_SECOND.read(values).value()),
            Step::new(WINDOW.read(values).value()),
        ) else {
            return;
        };
        if rate != self.rate || window != self.window {
            self.rate = rate;
            self.window = window;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        if !self.own {
            return;
        }
        // Thirty windows a second of the viewer's time (at most the most a time holds), in at
        // most 100,000 waits (a rate so high its waits cannot move the time left runs no more).
        let mut left = dt.at_most(0.1) * (30. * self.window.s());
        let mut waits = 0;
        while left > Dt::ZERO && waits < 100_000 {
            waits += 1;
            let step = self.next.map_or(left, |n| left.at_most(n.s()));
            self.next = self.next.map(|n| n - step);
            left -= step;
            let mut events = 0;
            if self.next == Some(Dt::ZERO) {
                events = 1;
                self.next = wait(&mut self.dice, self.rate);
            }
            self.feed(events, step);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let m = self.rate.per() * self.window.s();
        let (mean, var) = (
            Row::new("mean a window", pure(self.mean())),
            Row::new("variance", pure(self.variance())),
        );
        // Fed by a holder whose rate is not steady (no rate given): counted, with no law.
        let steady = self.own || self.rate.per() > 0.;
        vec![
            if steady {
                mean.against(pure(m)).row()
            } else {
                mean.row()
            },
            if steady {
                var.against(pure(m)).row()
            } else {
                var.row()
            },
            Row::new("windows", pure(self.windows as f64)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Each event a drop on still water, where its own moment puts it: a flash as it
        // lands, then a ring that spreads and fades as it grows old; below, the events on
        // their time line, counted in windows.
        let span = 4. * self.window.s();
        let (min, max) = ([0.1f32, 0.1f32], [1.5f32, 0.7f32]);
        kit::wash(stage, min, max, ink::COOL, 0.12);
        for m in &self.marks {
            let age = ((self.time.s() - m) / span).clamp(0., 1.) as f32;
            let [u, v] = kit::spread(m.to_bits() as usize % 100_003);
            let at = [
                min[0] + 0.05 + (max[0] - min[0] - 0.1) * u,
                min[1] + 0.05 + (max[1] - min[1] - 0.1) * v,
            ];
            let fresh = (1. - (self.time.s() - m) / (0.3 * self.window.s())).max(0.) as f32;
            for k in 0..3 {
                let r = 0.01 + 0.12 * age - 0.015 * k as f32;
                if r > 0.004 {
                    stage.ring(
                        at,
                        r,
                        0.0018,
                        ink::GOLD,
                        (1. - age) * (0.8 - 0.2 * k as f32),
                        0.2,
                    );
                }
            }
            if fresh > 0. {
                stage.disc(at, 0.012, kit::light(ink::GOLD, 0.5), fresh, 2. * fresh);
            }
        }
        self.draw_strip(stage, 0.82, 0.1, 1.5);
        stage.tag(
            [0.1, 0.92],
            format!("{} so far in this window", self.now),
            ink::GOLD,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        self.histogram(self.rate.per() * self.window.s())
    }
    fn poke(&mut self) {
        self.clear();
    }
}

pub const POISSON: crate::Lens = crate::Lens {
    params: POISSON_PARAMS,
    switches: COUNT_PARTS,
    poke: Some("Count again"),
    ..crate::math::spine::lens_of("poisson", |seed| {
        Box::new(Algebra::seeded(&COUNT_SPEC, POISSON_PARAMS, seed))
    })
};

/// Judged while the windows of the first round stand counted.
static COUNT_PARTS: &[crate::Switch] =
    &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(5.)];

/// The s of the counts' generating function, the mean of sᶜ.
const TILT: f64 = 1.1;

/// The counters, each a window of its own.
pub const COUNTERS: usize = 400;
/// The time between the events drawn, s of the viewer's (one event a counter a tick).
const COUNT_TICK: f64 = 0.25;
/// Ticks the counted windows stand before all count again.
const COUNT_REST: f64 = 24.;

/// One counter's formulas, run as an ensemble of counters: every tick its next event comes
/// a wait −ln(1 − U)/λ after the last, T ← T + wait, and it is counted while it falls in
/// the window, c ← c + [T + wait < w]; over all counters the mean and spread of c, and how
/// many windows are still open.
pub fn count_form() -> Form {
    let b = Build::<Pure>::new();
    let rate = b.slider(EVENTS_A_SECOND, LAMBDA);
    let w = b.slider(WINDOW, W);
    b.many(COUNTERS, crate::step!(COUNT_TICK));
    let u = thrown(&b, None, U.name);
    // The wait by the exponential's own law: the time a unit of chance λ lasts, −ln(1 − U)/λ.
    let wait = b.named(wait_of(&b, u, rate), WAIT);
    let t = b.hold::<Pure>(None, T.name);
    let next = b.named(t + wait, NEXT_EVENT);
    b.next(t, next);
    let c = b.hold::<Pure>(None, C.name);
    b.next(c, c + b.less(next, w));
    let open = b.named(b.less(t, w), OPEN);
    b.gather(Stat::Sum, open, WINDOWS_OPEN.name);
    let mean = mean_of(&b, c, MEAN_COUNT.name);
    let spread = spread_of(&b, c, SIGMA.name);
    b.join(spread, mean);
    let tilt = to_the_real(&b, b.number(TILT), c);
    b.hush(tilt);
    let tilted = mean_of(&b, tilt, "mean of 1.1ᶜ");
    b.join(tilted, mean);
    let var = b.named(squared(&b, spread), VARIANCE_OF_THE_COUNTS);
    b.root(var);
    b.finish()
}

/// Counter m's window on the stage: its left end, its length, its row height.
fn window_of(m: usize) -> ([f32; 2], f32) {
    let (cols, rows) = (10, COUNTERS / 10);
    let (c, r) = (m % cols, m / cols);
    (
        [
            0.06 + c as f32 * 0.075,
            0.1 + r as f32 * (0.82 / rows as f32),
        ],
        0.062,
    )
}

/// A time in counter m's window, on the stage.
fn in_window(run: &Run, m: usize, t: f64) -> [f32; 2] {
    let (a, len) = window_of(m);
    let w = run.get_param(1).max(1e-9);
    [a[0] + len * (t / w).clamp(0., 1.) as f32, a[1]]
}

/// The run let go again once every window has closed and stood; each counter's place.
fn count_after(run: &mut Run) {
    if run.get(WINDOWS_OPEN.name) < 0.5 {
        let t = run.tick as f64;
        match run.log.first() {
            None => run.log.push([t, 0.]),
            Some(q) if t - q[0] > COUNT_REST => {
                run.log.clear();
                run.again();
            }
            _ => {}
        }
    }
    run.spots = (0..run.members())
        .map(|m| {
            let (a, len) = window_of(m);
            [a[0] + len / 2., a[1]]
        })
        .collect();
}

/// Once every window is closed: the counts' mean and variance, both λ·w by Poisson's law,
/// with their chance spreads over this many counters.
fn count_rows(run: &Run) -> Vec<Observable> {
    let mu = run.get_param(0) * run.get_param(1);
    let m = run.members() as f64;
    let open = run.get(WINDOWS_OPEN.name);
    let mut out = vec![Count::new("windows open", open.round().max(0.) as u64, "windows").row()];
    if open < 0.5 {
        out.insert(
            0,
            Row::new("mean count", run.q(MEAN_COUNT))
                .against(pure(mu))
                .spread(pure((mu / m).sqrt()))
                .row(),
        );
        out.insert(
            1,
            Row::new("variance of the counts", run.q(VARIANCE_OF_THE_COUNTS))
                .against(pure(mu))
                .spread(pure(((mu + 2. * mu * mu) / m).sqrt()))
                .row(),
        );
    }
    // The counts' generating function: by Poisson the mean of sᶜ is e^(μ(s − 1)), here with
    // s = 1.1; e^(μ/10) added up by its Taylor series. Judged once the windows are counted.
    let e = exp_series(mu * (TILT - 1.), 60);
    let var = (mu * (TILT - 1.) * (TILT - 1.)).exp() - 1.;
    let tilted = Row::new(
        "mean of 1.1ᶜ, over e^(μ/10)",
        pure(run.get("mean of 1.1ᶜ") / e),
    );
    out.insert(
        out.len() - 1,
        if open < 0.5 {
            tilted
                .against(pure(1.))
                .spread(pure((var / m).sqrt()))
                .row()
        } else {
            tilted.row()
        },
    );
    out
}

/// Every counter a window: its events so far as marks along it, the last one bright; the
/// bars of the counts beside them against Poisson's law.
fn count_draw(run: &Run, stage: &mut Stage) {
    let [ts, cs] = columns_of(run, [T.name, C.name]);
    let watched = run.watched();
    for m in 0..run.members() {
        let (a, len) = window_of(m);
        let t = ts.get(m).copied().unwrap_or(0.);
        let c = cs.get(m).copied().unwrap_or(0.);
        let lit = if m == watched { ink::GOLD } else { ink::VIOLET };
        stage.line(a, [a[0] + len, a[1]], 0.0009, ink::DIM, 0.7, 0.);
        let shown = c as usize;
        // The count as a row of dots and the latest event's time as a tick.
        for k in 0..shown.min(14) {
            stage.disc(
                [a[0] + 0.0045 * k as f32 + 0.002, a[1] - 0.006],
                0.0018,
                lit,
                0.9,
                0.3,
            );
        }
        if t < run.get_param(1) {
            let at = in_window(run, m, t);
            stage.line(
                [at[0], at[1] - 0.004],
                [at[0], at[1] + 0.004],
                0.0012,
                ink::GOLD,
                0.9,
                0.5,
            );
        }
    }
    if let Some(p) = run.spots.get(watched) {
        let (a, len) = window_of(watched);
        stage.rect(
            [a[0] - 0.004, a[1] - 0.012],
            [a[0] + len + 0.004, a[1] + 0.008],
            0.0012,
            ink::GOLD,
            0.2,
            0.3,
        );
        let _ = p;
    }
    // The bars of the counts against Poisson's law.
    let mu = run.get_param(0) * run.get_param(1);
    let top = (mu + 4. * mu.sqrt() + 2.).ceil() as usize;
    let counts = ensemble::count(&cs, -0.5, top as f64 + 0.5, top + 1);
    let m = run.members() as f64;
    let law: Vec<f64> = (0..=top).map(|k| m * poisson(mu, k)).collect();
    ensemble::bars(stage, [0.86, 0.3], [1.5, 0.9], &counts, &law, ink::VIOLET);
    stage.tag([0.86, 0.95], "0", ink::MUTED, Anchor::Middle);
    stage.tag([1.5, 0.95], format!("{top}"), ink::MUTED, Anchor::Middle);
    stage.tag(
        [0.06, 0.06],
        format!("{COUNTERS} windows, each {} long", run.get_param(1)),
        ink::MUTED,
        Anchor::Start,
    );
}

fn count_plot(run: &Run) -> Plot {
    let mu = run.get_param(0) * run.get_param(1);
    let top = (mu + 4. * mu.sqrt() + 2.).ceil();
    let [cs] = columns_of(run, [C.name]);
    let m = cs.len().max(1) as f64;
    let counts = ensemble::count(&cs, -0.5, top + 0.5, top as usize + 1);
    let law: Vec<[f64; 2]> = (0..=top as usize)
        .map(|k| [k as f64, poisson(mu, k)])
        .collect();
    let peak = law.iter().map(|q| q[1]).fold(0., f64::max);
    Plot {
        x: Axis::new("count in a window", -0.5, top + 0.5),
        y: Axis::new("share of windows", 0., 1.5 * peak),
        series: vec![
            Series::measured(
                "windows",
                Trace::Bars,
                counts
                    .iter()
                    .enumerate()
                    .map(|(k, c)| [k as f64, c / m])
                    .collect(),
                ink::VIOLET,
            ),
            Series::theory("Poisson", Trace::Dots, law),
        ],
    }
}

fn count_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.watched();
    let (a, len) = window_of(me);
    let at = in_window(run, me, run.get(T.name));
    let bars = [1.18, 0.6];
    algebra::places(
        run,
        &[
            U.at(at),
            WAIT.at(at),
            LAMBDA.at(at),
            T.at(at),
            NEXT_EVENT.at(at),
            C.at(a),
            W.at([a[0] + len, a[1]]),
            OPEN.at(a),
            WINDOWS_OPEN.at(bars),
            MEAN_COUNT.at(bars),
            SIGMA.at(bars),
            VARIANCE_OF_THE_COUNTS.at(bars),
        ],
    )
}

pub static COUNT_SPEC: Spec = Spec {
    after: Some(count_after),
    ..Spec::new(count_form, count_rows, count_draw, count_plot, count_places)
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recent_event_is_a_drop_on_the_water() {
        let mut c = Counts::new(4, crate::rate!(4.), crate::step!(1.), true);
        for _ in 0..40 {
            c.step(crate::dt!(0.05));
            let mut stage = Stage::default();
            c.draw(&mut stage);
            let fresh = c
                .marks
                .iter()
                .filter(|m| c.time.s() - *m < 0.3 * c.window.s())
                .count();
            let flashes = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Disc && p.size == 0.012)
                .count();
            assert_eq!(flashes, fresh);
        }
    }
    #[test]
    fn what_is_taken_is_what_came_since_the_last_take() {
        let mut c = Counts::new(4, crate::rate!(1.), crate::step!(0.5), false);
        c.feed(3, crate::dt!(0.3));
        c.feed(2, crate::dt!(0.4));
        assert_eq!((c.take_new(), c.take_new()), (5, 0));
        c.clear();
        c.feed(1, crate::dt!(0.1));
        assert_eq!(c.take_new(), 1);
    }
    #[test]
    fn steady_events_count_as_poisson() {
        let mut c = Counts::new(3, crate::rate!(5.), crate::step!(1.), true);
        for _ in 0..3000 {
            c.step(crate::dt!(0.1));
        }
        assert!(c.windows() > 5000);
        assert!((c.mean() - 5.).abs() < 0.15, "{}", c.mean());
        assert!((c.variance() - 5.).abs() < 0.4, "{}", c.variance());
        let w = c.windows() as f64;
        for k in 0..12 {
            let share = c.tally.get(k).copied().unwrap_or(0) as f64 / w;
            assert!((share - poisson(5., k)).abs() < 0.015, "k {k}: {share}");
        }
        let total: f64 = (0..60).map(|k| poisson(5., k)).sum();
        assert!((total - 1.).abs() < 1e-9);
    }

    #[test]
    fn waits_drawn_by_chance_count_as_poisson_within_their_chance_spread() {
        for (rate, w) in [(4., 1.), (12., 0.5), (2., 2.)] {
            let mut m = Algebra::seeded(&COUNT_SPEC, POISSON_PARAMS, 13);
            m.set(&[rate, w]);
            m.run.step(crate::dt!(60. * COUNT_TICK + 1e-9));
            assert_eq!(m.run.get("windows open"), 0.);
            let rows = count_rows(&m.run);
            for o in &rows {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 3. * sd,
                        "{rate} {w} {}: {} vs {p} ± {sd}",
                        o.name(),
                        o.value()
                    );
                }
            }
            assert_eq!(rows.iter().filter(|o| o.predicted().is_some()).count(), 3);
        }
    }

    /// A8: one event heard in a window shorter than a rate can be is a rate, the most one holds,
    /// never none.
    #[test]
    fn one_event_in_the_shortest_window_is_a_rate() {
        let mut c = Counts::new(4, Rate::NONE, crate::step!(1e-16), false);
        c.feed(1, Dt::ZERO);
        assert_eq!(c.recent_rate(), Rate::MOST);
    }

    /// B5: an event just heard is in the recent rate at any clock, though the window is too
    /// short to move the clock's number: kept and counted by its age.
    #[test]
    fn an_event_just_heard_is_in_the_recent_rate_at_any_clock() {
        for clock in [crate::dt!(1.), crate::dt!(1000.)] {
            let mut c = Counts::new(4, Rate::NONE, crate::step!(1.), false);
            c.feed(0, clock);
            c.set_window(crate::step!(1e-16));
            c.feed(1, Dt::ZERO);
            assert_eq!(
                (c.take_new(), c.recent_rate()),
                (1, Rate::MOST),
                "{clock:?}"
            );
        }
    }

    /// B2: a step longer than a time holds is the most a time holds, never one of no time:
    /// the counter's clock moves and its windows close.
    #[test]
    fn a_step_past_the_most_time_is_the_most() {
        let mut c = Counts::new(1, Rate::NONE, crate::step!(4e11), true);
        c.step(crate::dt!(0.1));
        assert_eq!((c.time, c.windows()), (Dt::MOST, 2));
    }

    /// B2: a wait at a rate of some events, however few, is one that comes (at most the most a
    /// time holds), never "never".
    #[test]
    fn a_wait_at_any_rate_of_some_events_comes() {
        for seed in 0..8 {
            let c = Counts::new(seed, crate::rate!(1e-15), crate::step!(1.), true);
            assert!(c.next.is_some(), "{seed}");
        }
        assert_eq!(
            Counts::new(1, Rate::NONE, crate::step!(1.), true).next,
            None
        );
    }

    /// A10: clearing alone, at a rate unchanged, draws the next own event afresh: the wait
    /// pending is the dice's next draw, not what was left of the old one.
    #[test]
    fn a_clear_alone_draws_the_next_wait() {
        let mut c = Counts::new(4, crate::rate!(4.), crate::step!(1.), true);
        c.step(crate::dt!(0.001));
        let next = Dt::new(c.dice.clone().wait(c.rate));
        c.clear();
        assert_eq!(c.next, next);
    }

    /// Y9: a counter cleared is a fresh run: the old run's events are not on its strip (its
    /// recent rate none) and its next own event is drawn at the rate set now.
    #[test]
    fn a_counter_cleared_forgets_the_old_run() {
        let mut c = Counts::new(4, crate::rate!(4.), crate::step!(1.), true);
        c.feed(1, crate::dt!(0.1));
        assert!(c.recent_rate().per() > 0.);
        c.set_rate(crate::Rate::NONE);
        c.clear();
        assert_eq!(c.time, Dt::ZERO, "the old run's clock");
        assert_eq!(
            c.recent_rate().per(),
            0.,
            "the old run's events on its strip"
        );
        for _ in 0..600 {
            c.step(crate::dt!(0.1));
        }
        assert_eq!(c.counted(), 0, "an event at the old rate after the clear");
    }

    /// Y1: a time a counter's clock cannot hold, or more windows than it counts, is refused
    /// whole, the counter unchanged, so the next second closes one window; the windows a time
    /// closes are counted at once.
    #[test]
    fn a_feed_the_counter_cannot_hold_is_refused() {
        let most = crate::math::probability::checked::largest(Dt::new);
        let mut c = Counts::new(4, crate::rate!(1.), crate::step!(3.), false);
        c.feed(0, crate::dt!(2.));
        let was = (c.windows(), c.time, c.into);
        c.feed(0, most);
        c.feed(0, most);
        assert_eq!((c.windows(), c.time, c.into), was);
        c.feed(0, crate::dt!(1.));
        assert_eq!(c.windows(), 1);
        let wide = crate::math::probability::checked::largest(crate::Step::new);
        let mut wide = Counts::new(4, crate::rate!(1.), wide, false);
        wide.feed(0, most);
        wide.feed(0, most);
        assert_eq!((wide.windows(), wide.time), (1, most));
        let mut tiny = Counts::new(4, crate::rate!(1.), crate::Step::LEAST, false);
        tiny.feed(0, crate::dt!(1.));
        assert_eq!((tiny.windows(), tiny.time), (0, Dt::ZERO));
        let mut many = Counts::new(4, crate::rate!(1.), crate::step!(0.5), false);
        many.feed(3, crate::dt!(0.25));
        many.feed(0, crate::dt!(1e6));
        assert_eq!((many.windows(), many.tally.get(3)), (2_000_000, Some(&1)));
        assert_eq!(many.tally.first(), Some(&1_999_999));
    }

    /// Y2: a rate or a window that is not finite is no rate or step; at the highest rate a
    /// number holds a step runs a bounded count of waits.
    #[test]
    fn a_counter_runs_bounded_work_at_any_rate() {
        assert_eq!(crate::Rate::new(f64::INFINITY), None);
        assert_eq!(crate::Step::new(f64::INFINITY), None);
        // Z7: first a rate whose unbounded run still ends: 100,000 waits at a million a unit
        // of time cover a tenth of the first window, where 3,000,000 would close three.
        let mut c = Counts::new(4, crate::rate!(1e6), crate::step!(1.), true);
        c.switch(0, false);
        c.step(crate::dt!(0.1));
        assert_eq!(c.windows(), 0, "more than 100,000 waits in a step");
        let most = crate::math::probability::checked::largest(Rate::new);
        let mut c = Counts::new(4, most, crate::step!(1.), true);
        c.step(crate::dt!(0.1));
        assert!(c.counted() <= 100_000, "{}", c.counted());
    }

    /// Z1: a feed of more events than a window holds is refused whole, the counter unchanged,
    /// and a plot at the largest mean draws a bounded count of bars.
    #[test]
    fn a_count_past_what_a_window_holds_is_refused() {
        let mut c = Counts::new(4, crate::rate!(1.), crate::step!(1.), false);
        c.feed(usize::MAX, Dt::ZERO);
        assert_eq!((c.counted(), c.marks.len()), (0, 0));
        let plot = c.histogram(f64::MAX);
        assert!(plot.series.iter().all(|s| s.points.len() <= 1_000));
    }

    /// Z2: a counter's rate changed draws its next own event at the new rate: from none to
    /// some it counts, from some to none it counts nothing more.
    #[test]
    fn a_rate_changed_draws_the_next_event_at_it() {
        let mut c = Counts::new(4, Rate::NONE, crate::step!(1.), true);
        c.set_rate(crate::rate!(4.));
        for _ in 0..10 {
            c.step(crate::dt!(0.1));
        }
        assert!(c.counted() > 0, "none counted at the rate set");
        let mut c = Counts::new(4, crate::rate!(4.), crate::step!(1.), true);
        c.set_rate(Rate::NONE);
        for _ in 0..600 {
            c.step(crate::dt!(0.1));
        }
        assert_eq!(c.counted(), 0, "an event at the old rate");
    }

    /// Z5: the windows closed and the time into the open one are one reckoning: a second fed
    /// in windows of a tenth closes ten, and a hundredth more closes none.
    #[test]
    fn a_counters_windows_and_its_time_into_one_agree() {
        let mut c = Counts::new(4, Rate::NONE, crate::step!(0.1), false);
        c.feed(0, crate::dt!(1.));
        c.feed(0, crate::dt!(0.01));
        assert_eq!(c.windows(), 10);
    }
}
