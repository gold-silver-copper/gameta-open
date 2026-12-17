//! Chance meetings among counted things, beside their rate equations: the
//! same events, once as a dice game (who meets whom next, and when) and once
//! as smooth rates stepped in small steps. With many things the two agree;
//! with few, the dice wander around the smooth curve.

use super::{Events, Reaction};
use super::{Method, Stepper, thrown};
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::kit::{self, LawPlot};
use crate::math::counted;
use crate::math::differential::{euler_step, solved_first_order};
use crate::math::number::square_root_of;
use crate::math::probability::ensemble::columns_of;
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Molecules;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Rgb, Series, Stage, Tape, Trace, ink};

const KIND: Letter<Pure> = Letter::new("kind");
const PARTNER: Letter<Pure> = Letter::new("partner");
const PARTNERS_KIND: Letter<Pure> = Letter::new("partner's kind");
const AN_A_MEETS_A_B: Letter<Pure> = Letter::new("an A meets a B");
const U: Letter<Pure> = Letter::new("U");
const U_LT_P: Letter<Pure> = Letter::new("U < p");
const JOINS: Letter<Pure> = Letter::new("joins");
const A: Letter<Pure> = Letter::new("A");
const A_BY_RATES: Letter<Pure> = Letter::new("A by rates");
const B_BY_RATES: Letter<Pure> = Letter::new("B by rates");
const K_A_B: Letter<Pure> = Letter::new("k·A·B");
const K: Letter<Pure> = Letter::new("k");

/// Counted things meeting by chance, and their rate equations.
#[derive(Clone)]
pub struct MassAction {
    pub e: Events,
    /// The rate equations' counts, stepped.
    pub ode: Stepper,
    pub smooth: Vec<Tape>,
}

impl MassAction {
    pub fn new(
        seed: u64,
        names: &[(&'static str, Rgb)],
        counts: &[u64],
        reactions: Vec<Reaction>,
    ) -> Self {
        let e = Events::new(seed, names, counts, reactions);
        let y: Vec<f64> = counts.iter().map(|c| *c as f64).collect();
        let mut m = Self {
            e,
            ode: Stepper::new(y, crate::step!(0.002), Method::Euler),
            smooth: names.iter().map(|_| Tape::new(600)).collect(),
        };
        m.record();
        m
    }
    /// The rates of the rate equations: each event at its constant times the ways to meet.
    pub fn rates(reactions: &[Reaction], y: &[f64], d: &mut [f64]) {
        d.iter_mut().for_each(|v| *v = 0.);
        for r in reactions {
            let a = r.rate_at(|s| y.get(s).copied().unwrap_or(0.));
            for s in &r.uses {
                if let Some(v) = d.get_mut(*s) {
                    *v -= a;
                }
            }
            for s in &r.makes {
                if let Some(v) = d.get_mut(*s) {
                    *v += a;
                }
            }
        }
    }
    pub fn record(&mut self) {
        for (i, t) in self.smooth.iter_mut().enumerate() {
            t.push_timed([self.ode.t, self.ode.y.get(i).copied().unwrap_or(0.)]);
        }
    }
    /// Run both `dt` of the model's time (the rate equations at most 100,000 steps of it, the
    /// advances after it running the rest).
    pub fn advance(&mut self, dt: crate::Dt) {
        self.e.advance(dt, 2_000_000);
        // A step short against the fastest rate.
        let mut d = vec![0.; self.ode.y.len()];
        Self::rates(&self.e.reactions, &self.ode.y, &mut d);
        let fastest = d
            .iter()
            .zip(&self.ode.y)
            .map(|(r, y)| r.abs() / y.max(1.))
            .fold(1e-9, f64::max);
        self.ode.h = crate::Step::new((0.02 / fastest).clamp(1e-5, 0.01)).unwrap_or(self.ode.h);
        let rs = self.e.reactions.clone();
        let end = self.e.time;
        for _ in 0..100_000 {
            let keep = self.ode.h;
            let Some(h) = crate::Step::new(keep.s().min(end - self.ode.t)) else {
                break;
            };
            self.ode.h = h;
            self.ode.once(&|_, y, d| Self::rates(&rs, y, d));
            self.ode.h = keep;
        }
        self.record();
    }
    /// Both back to these counts, from time zero.
    pub fn refill(&mut self, counts: &[u64]) {
        self.e.refill(counts);
        self.ode.restart(counts.iter().map(|c| *c as f64).collect());
        self.smooth.iter_mut().for_each(Tape::clear);
        self.record();
    }
    /// Add (or take away) things of one kind in both: a count from none to the most it holds
    /// (more than it holds refused in both).
    pub fn add(&mut self, kind: usize, n: i64) {
        if let Some(c) = self.e.counts.get_mut(kind) {
            if n > 0 && c.checked_add_signed(n).is_none() {
                return;
            }
            *c = c.saturating_add_signed(n);
        }
        if let Some(y) = self.ode.y.get_mut(kind) {
            *y = (*y + n as f64).max(0.);
        }
    }
    pub fn count(&self, i: usize) -> u64 {
        self.e.count(i)
    }
    pub fn smooth(&self, i: usize) -> f64 {
        self.ode.y.get(i).copied().unwrap_or(0.)
    }
    pub fn counts_plot(&self) -> Plot {
        let mut p = self.e.counts_plot();
        for (i, (name, _)) in self.e.names.iter().enumerate() {
            if let Some(t) = self.smooth.get(i) {
                p.series.push(Series::theory(name, Trace::Line, t.to_vec()));
            }
        }
        let top = p
            .series
            .iter()
            .flat_map(|s| s.points.iter().map(|q| q[1]))
            .fold(1., f64::max);
        p.y = Axis::new("count", 0., top * 1.1);
        p
    }
}

/// Held by another lens, which sets its kinds, counts and rates: the sliders of the
/// mass-action lens (its own ensemble's) are not this model's.
impl Model for MassAction {
    fn set(&mut self, _: &[f64]) {}
    /// Its rates and kinds are its holder's: held, it takes no sliders.
    fn settable(&self) -> bool {
        false
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out: Vec<Observable> = self
            .e
            .names
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                Row::new(name, pure(self.count(i) as f64))
                    .against(pure(self.smooth(i)))
                    .row()
            })
            .collect();
        out.push(Row::new("time", pure(self.e.time)).row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.e.draw_things(stage, [0.1, 0.14], [1.5, 0.92]);
        stage.tag(
            [0.1, 0.07],
            "each dot a thing; each event drawn by chance",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        self.counts_plot()
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.ode)]
    }
}

/// The seconds between the meetings of the formed lens.
const TICK: f64 = 0.1;
/// The seconds it runs before it fills again.
const END: f64 = 24.;

const CHANCE_A_MEETING_JOINS: Slider<Pure> = Slider::new(
    0,
    Range::new("chance a meeting joins", 0.02, 0.2, 0.1).sym("p"),
);
const OF_EACH_AT_THE_START_2: Slider<Molecules> = Slider::new(
    1,
    Range::new("of each at the start", 20., 400., 150.)
        .whole()
        .sym("N₀"),
);

const MEET_PARAMS: &[Param] = &[CHANCE_A_MEETING_JOINS.param, OF_EACH_AT_THE_START_2.param];

/// One thing's formulas, run as an ensemble of 2·N₀ things, the first N₀ A and the rest B:
/// every tick each meets one other by chance, and an A meeting a B joins it when the pair's
/// one throw falls under p, kind ← kind + joins·(2 − kind) (0 A, 1 B, 2
/// joined); over all things the count of A. Beside them the rate equations, dA/dt = dB/dt =
/// −k·A·B, with k = p / ((2·N₀ − 1)·τ): the chance an A's partner is a B, times p, a tick.
pub fn meetings_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(CHANCE_A_MEETING_JOINS, Letter::new("p"));
    let n0 = b.slider(OF_EACH_AT_THE_START_2, Letter::new("N₀"));
    b.many(300, crate::step!(TICK));
    let j = b.site();
    let first = b.number(1.) - b.less(j, n0);
    let kind = b.hold::<Pure>(Some(first), KIND.name);
    let partner = b.partner();
    let theirs = b.other(kind, partner, PARTNERS_KIND.name);
    let both = kind + theirs;
    let (half, one_half, two) = (b.number(0.5), b.number(1.5), b.number(2.));
    let a_and_b = b.name::<Pure>(
        b.less(half, both) * b.less(both, one_half),
        AN_A_MEETS_A_B.name,
    );
    b.factor(a_and_b, "an A meets a B");
    // The pair's one throw (the coin's own), named by both of them alike: (j + 1)·(partner + 1).
    let one = b.number(1.);
    let pair = (j + one) * (partner + one);
    let u = thrown(&b, Some(pair), U.name);
    let lucky = b.named(b.less(u, p), U_LT_P);
    b.factor(lucky, "U < p");
    let joins = b.named(a_and_b * lucky, JOINS);
    let next = kind + joins * (two - kind);
    b.next(kind, next);
    let is_a = b.name::<Pure>(b.less(kind, half), "[kind is A]");
    let count = b.gather(Stat::Sum, is_a, A.name);
    // The rate equations.
    let tau = b.constant::<Pure>(TICK, "τ");
    let k = b.named(p / ((two * n0 - one) * tau), K);
    let a = b.named(b.integral::<Pure>(Some(n0)), A_BY_RATES);
    let bb = b.named(b.integral::<Pure>(Some(n0)), B_BY_RATES);
    let rate = b.named(k * a * bb, K_A_B);
    b.mark(rate, "k·A·B", 0., None);
    let fall = -rate;
    b.feed(a, fall);
    b.feed(bb, fall);
    b.root(count);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("mass-action");

/// Mass action's own law, as a law called: the rate of a meeting of kinds at the
/// `concentrations`, k times their product.
pub fn meeting_rate(k: f64, concentrations: &[f64]) -> f64 {
    LAW.gives(k * concentrations.iter().product::<f64>())
}

/// A now from N₀ by Euler's own law, in steps of a tick along dA/dt = −k·A² (A and B alike).
fn by_euler(run: &Run) -> f64 {
    let k = meet_k(run);
    let n = (run.t() / TICK).round().max(0.) as usize;
    (0..n).fold(run.get_param(1).max(1.), |a, _| {
        euler_step(a, -k * a * a, TICK)
    })
}

/// 1/A now: d(1/A)/dt = k, a first-order linear equation with no pull back, from 1/N₀ (its own
/// law).
fn reciprocal(run: &Run) -> f64 {
    solved_first_order(0., meet_k(run), 1. / run.get_param(1).max(1.), run.t())
}

/// The rate constant k = p / ((2·N₀ − 1)·τ), from the sliders.
fn meet_k(run: &Run) -> f64 {
    let (p, n0) = (run.get_param(0), run.get_param(1));
    p / ((2. * n0 - 1.).max(1.) * TICK)
}

/// The law: 1/A = 1/N₀ + k·t.
fn meet_law(run: &Run, t: f64) -> f64 {
    1. / (1. / run.get_param(1).max(1.) + meet_k(run) * t)
}

/// The things sized to the slider, filled again when the time is up; A by the dice kept
/// at each tick.
fn meet_after(run: &mut Run) {
    run.resize(2 * run.get_param(1).round().max(1.) as usize);
    if run.t() > END {
        run.again();
    }
    let t = run.t();
    if run.log.last().is_some_and(|q| q[0] > t) || t == 0. {
        run.log.clear();
    }
    if run.log.last().is_none_or(|q| q[0] < t) {
        let a = run.get(A.name);
        run.log.push([t, a]);
    }
    run.spots = (0..run.members()).map(|m| thing_at(run, m)).collect();
}

fn meet_rows(run: &Run) -> Vec<Observable> {
    let t = run.t();
    let law = meet_law(run, t);
    let n0 = run.get_param(1).max(1.);
    let spread = (law * (1. - law / n0)).max(0.).sqrt() + 0.5;
    vec![
        Row::new("A by the dice", counted::<Molecules>(run.get(A.name)))
            .against(counted(law))
            .spread(counted(spread))
            .row(),
        Row::new("A by the rate equations", run.q(A_BY_RATES))
            .against(pure(law))
            .row(),
        Row::new("A by Euler's steps", pure(by_euler(run)))
            .against(pure(law))
            .row(),
        Row::new("1/A, a straight line in time", pure(reciprocal(run)))
            .against(pure(1. / law))
            .row(),
        Row::new("time", pure(t)).row(),
    ]
}

/// Where thing m stands: the things in rows and columns, as square as they go.
fn thing_at(run: &Run, m: usize) -> [f32; 2] {
    let n = run.members().max(1);
    let cols = square_root_of(n as f64).ceil().max(1.) as usize;
    let rows = n.div_ceil(cols).max(1);
    let (w, h) = (0.62, 0.62);
    let step = (w / cols as f32).min(h / rows as f32);
    let (c, r) = (m % cols, m / cols);
    [
        0.5 - step * cols as f32 / 2. + step * (c as f32 + 0.5),
        0.2 + step * (r as f32 + 0.5),
    ]
}

fn meet_draw(run: &Run, stage: &mut Stage) {
    let [kinds] = columns_of(run, [KIND.name]);
    let n = run.members().max(1);
    let size = (0.24 / (n as f32).sqrt()).min(0.02);
    let watched = run.watched();
    for (m, kind) in kinds.iter().enumerate() {
        let at = thing_at(run, m);
        let color = if *kind < 0.5 {
            ink::COOL
        } else if *kind < 1.5 {
            ink::WARM
        } else {
            kit::shade(ink::GREEN, 0.6)
        };
        if m == watched {
            stage.ring(at, size * 1.6, 0.0022, ink::GOLD, 1., 0.4);
        }
        stage.disc(at, size, color, 0.95, 0.4);
    }
    let a = run.get(A.name);
    let b = kinds.iter().filter(|k| (0.5..1.5).contains(*k)).count();
    let joined = kinds.iter().filter(|k| **k >= 1.5).count();
    let y = 0.87;
    stage.tag(
        [0.19, y],
        format!("A {a}", a = crate::short(a)),
        ink::COOL,
        Anchor::Start,
    );
    stage.tag([0.37, y], format!("B {b}"), ink::WARM, Anchor::Start);
    stage.tag(
        [0.55, y],
        format!("joined {joined}"),
        ink::GREEN,
        Anchor::Start,
    );
    stage.tag(
        [0.5, 0.93],
        format!("{} s · a meeting each {TICK} s", crate::short(run.t())),
        ink::MUTED,
        Anchor::Middle,
    );
}

fn meet_plot(run: &Run) -> Plot {
    let n0 = run.get_param(1);
    LawPlot::new(
        Axis::new("time", 0., END).word("s"),
        Axis::new("A", 0., n0 * 1.1),
    )
    .law(|t| meet_law(run, t))
    .measured("A by the dice", Trace::Line, run.log.clone(), ink::COOL)
    .measured(
        "A by the rate equations",
        Trace::Line,
        run.history_of(A_BY_RATES),
        ink::GOLD,
    )
    .done()
}

/// The watched thing's formulas at it, the count over the A's tag, the rate equations to
/// the right.
fn meet_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.5, 0.5]);
    algebra::places(
        run,
        &[
            KIND.at(me),
            PARTNER.at(me),
            PARTNERS_KIND.at(me),
            AN_A_MEETS_A_B.at(me),
            U.at(me),
            U_LT_P.at(me),
            JOINS.at(me),
            A.at([0.2, 0.87]),
            A_BY_RATES.at([0.85, 0.5]),
            B_BY_RATES.at([0.85, 0.4]),
            K_A_B.at([0.85, 0.6]),
            K.at([0.85, 0.7]),
        ],
    )
}

pub static MEET_SPEC: Spec = Spec {
    after: Some(meet_after),
    ..Spec::new(meetings_form, meet_rows, meet_draw, meet_plot, meet_places)
};

pub const MASS_ACTION: crate::Lens = crate::Lens {
    formula: Some("second-order-rate"),
    params: MEET_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Fill again"),
    ..crate::math::spine::lens_of("mass-action", |seed| {
        Box::new(Algebra::seeded(&MEET_SPEC, MEET_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A2: things added or taken away stay a count: from one, the most a signed number adds;
    /// from the most a count holds, none added leaves it there.
    #[test]
    fn things_added_stay_a_count() {
        let make = |n| MassAction::new(1, &[("a", ink::DIM)], &[n], Vec::new());
        let mut m = make(1);
        m.add(0, i64::MAX);
        assert_eq!(m.count(0), 1 + i64::MAX as u64);
        let mut m = make(u64::MAX);
        m.add(0, 0);
        assert_eq!(m.count(0), u64::MAX);
        m.add(0, i64::MIN);
        assert_eq!(m.count(0), u64::MAX - i64::MAX as u64 - 1);
    }

    /// B6: things a count cannot hold are refused in both: the counted and the smooth stay as
    /// they were.
    #[test]
    fn things_a_count_cannot_hold_change_neither() {
        let mut m = MassAction::new(1, &[("a", ink::DIM)], &[u64::MAX], Vec::new());
        m.add(0, i64::MAX);
        assert_eq!((m.count(0), m.smooth(0)), (u64::MAX, u64::MAX as f64));
    }

    #[test]
    fn many_chance_meetings_follow_the_rate_equations() {
        let mut m = MassAction::new(
            1,
            &[("A", ink::COOL), ("B", ink::WARM), ("C", ink::GREEN)],
            &[1500, 1500, 0],
            vec![Reaction::new(&[0, 1], &[2], 0.001)],
        );
        for _ in 0..30 {
            m.advance(crate::dt!(0.1));
            // A + B -> C with equal starts: 1/A rises as k t.
            let law = 1. / (1. / 1500. + 0.001 * m.e.time);
            assert!(
                (m.smooth(0) / law - 1.).abs() < 0.01,
                "{} {law}",
                m.smooth(0)
            );
            assert!((m.count(0) as f64 - m.smooth(0)).abs() < 60.);
        }
    }

    /// A mass action held by another lens, set from inside with the mass-action lens's sliders
    /// (a chance and the N₀ of its own ensemble, not this model's) and run past 8 s, keeps its
    /// holder's kinds, counts and rates: no [n, n, 0] of A + B → C put in their place.
    #[test]
    fn a_held_mass_action_keeps_its_holder_s_kinds_when_set_and_run() {
        let mut m = MassAction::new(
            1,
            &[("A", ink::COOL), ("B", ink::WARM)],
            &[100, 0],
            vec![Reaction::new(&[0], &[1], 0.01)],
        );
        m.set(&MASS_ACTION.defaults());
        assert_eq!(
            (m.e.counts.as_slice(), m.e.reactions[0].k.per()),
            (&[100, 0][..], 0.01)
        );
        for _ in 0..100 {
            m.step(crate::dt!(0.1));
        }
        assert_eq!(m.e.counts.len(), 2);
        assert_eq!(m.count(0) + m.count(1), 100);
        assert!(m.e.time > 9.9, "{}", m.e.time);
    }

    /// The formed lens at p = 0.1 and N₀ = 400, run 10 s with the parts `off` taken away:
    /// A by the dice, A by the rate equations, and the law.
    fn met(seed: u64, off: &[usize]) -> (f64, f64, f64, f64) {
        let mut m = Algebra::seeded(&MEET_SPEC, MEET_PARAMS, seed);
        m.set(&[0.1, 400.]);
        for &k in off {
            m.switch(k, false);
        }
        for _ in 0..200 {
            m.step(crate::dt!(0.05));
        }
        let law = meet_law(&m.run, m.run.t());
        let spread = (law * (1. - law / 400.)).sqrt();
        assert_eq!(m.run.members(), 800);
        (m.run.get("A"), m.run.get("A by rates"), law, spread)
    }

    #[test]
    fn the_formed_meetings_follow_the_rate_equations_and_miss_without_each_part() {
        let (dice, rates, law, spread) = met(3, &[]);
        assert!(
            (dice - law).abs() < 4. * spread,
            "{dice} vs {law} ± {spread}"
        );
        assert!((rates / law - 1.).abs() < 1e-4, "{rates} vs {law}");
        // A tenth of the start is left about 9·(2·N₀ − 1)·τ/(p·N₀) = 18 s on: here far from it.
        assert!(law < 0.2 * 400. && law > 0.1 * 400., "{law}");
        // The same seed meets the same way; another seed does not.
        assert_eq!(met(3, &[]).0, dice);
        assert_ne!(met(4, &[]).0, dice);
        // Any two that meet join, A with A too: A falls far below the law.
        let (anyone, ..) = met(3, &[0]);
        assert!(law - anyone > 6. * spread, "{anyone} vs {law}");
        // Every A meeting a B joins, with no throw or no test of it: below it too.
        for off in [1, 2] {
            let (sure, ..) = met(3, &[off]);
            assert!(law - sure > 6. * spread, "{off}: {sure} vs {law}");
        }
        // Without the rate, the rate equations stand still.
        let (_, still, ..) = met(3, &[3]);
        assert_eq!(still, 400.);
    }

    /// Z1: an advance runs at most 100,000 steps of the rate equations, however long it is
    /// asked to run (the advances after it run the rest).
    #[test]
    fn an_advance_runs_a_bounded_count_of_smooth_steps() {
        let slow = vec![Reaction::new(&[0], &[], 0.01)];
        let mut m = MassAction::new(1, &[("A", ink::COOL)], &[100], slow);
        m.advance(crate::dt!(1e4));
        assert!(m.ode.t <= 100_000. * 0.01 + 1e-6, "{}", m.ode.t);
    }
}
