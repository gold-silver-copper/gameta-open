//! Walkers on a line of three states with walls at its ends, all starting in the first:
//! each tick a walker moves with chance 1 − a, forward with chance f, else back, and stays
//! where a wall is in the way. Where they are depends only on where they were: the shares in
//! each state are the last tick's carried by the step matrix P, and each walker's time in a
//! state settles on the share the chain settles to.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::math::linear::row_times;
use crate::math::probability::ensemble::columns_of;
use crate::math::probability::ensemble::{again_at, is_state};
use crate::math::probability::{hop_of, mean_of, mean_so_far, spread_of, step_of, thrown};
use crate::math::pure;
use crate::units::count::Walkers;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const MOVING: Letter<Pure> = Letter::new("moving");
const WHICH_WAY: Letter<Pure> = Letter::new("which way");
const TIME_IN_0_A_WALKERS: Letter<Pure> = Letter::new("time in 0, a walker's");
const N: Letter<Pure> = Letter::new("n");
const A: Letter<Pure> = Letter::new("a");
const F: Letter<Pure> = Letter::new("f");

const STAY: Slider<Pure> = Slider::new(0, Range::new("chance to stay", 0., 0.9, 0.5).sym("a"));
const FORWARD: Slider<Pure> = Slider::new(
    1,
    Range::new("chance a move goes forward", 0., 1., 0.6).sym("f"),
);
const WALKERS: Slider<Walkers> = Slider::new(2, Range::new("walkers", 100., 1000., 1000.).whole());

pub const MARKOV_PARAMS: &[Param] = &[STAY.param, FORWARD.param, WALKERS.param];
/// The time between steps, s.
const MARKOV_TICK: f64 = 0.1;
/// The steps before all start again.
const MARKOV_STEPS: f64 = 300.;

const X: Letter<Pure> = Letter::new("X_n");

/// The step matrix of the line: from i, to i + 1 with u = (1 − a)·f, to i − 1 with
/// d = (1 − a)·(1 − f), staying for the rest (and where a wall is in the way).
pub fn line_matrix(a: f64, f: f64) -> [[f64; 3]; 3] {
    let (u, d) = ((1. - a) * f, (1. - a) * (1. - f));
    [[1. - u, u, 0.], [d, 1. - u - d, u], [0., d, 1. - d]]
}

/// A walker in state `x` (0, 1 or 2) on the line after a tick: it moves when `moving` (1),
/// a step `step` (+1 or −1), and stays where a wall is in the way.
fn stepped<'b, T: Unit>(
    b: &'b Build<T>,
    x: N<'b, One>,
    moving: N<'b, One>,
    step: N<'b, One>,
) -> N<'b, One> {
    let to = x + moving * step;
    to + b.less(to, b.number(-0.5)) - b.less(b.number(2.5), to)
}

/// A Markov chain's own law, as a part of another lens's form: a walker on a line of three
/// states (`x` 0, 1 or 2) after a tick, moving when `moving` (1) a step `step` (+1 or −1)
/// unless a wall is in the way, its next state depending only on these, marked there as
/// this lens.
pub fn line_step<'b, T: Unit>(
    b: &'b Build<T>,
    x: N<'b, One>,
    moving: N<'b, One>,
    step: N<'b, One>,
) -> N<'b, One> {
    b.entry("markov-chain", || {
        let next = stepped(b, x, moving, step);
        b.mark(next, "the next state", 0., Some("markov-chain"));
        next
    })
}

/// The state a throw `u` even in 0..1 picks from the chances `row` of the present state's
/// next: the first j whose chances so far pass u (the last when none does), counted as the
/// number of chances so far, but the last, that u does not fall below.
fn picked<'b, T: Unit>(b: &'b Build<T>, row: &[N<'b, One>], u: N<'b, One>) -> N<'b, One> {
    let one = b.number(1.);
    let mut so_far = b.number(0.);
    let mut j = b.number(0.);
    for p in row.iter().take(row.len().saturating_sub(1)) {
        so_far = so_far + *p;
        j = j + (one - b.less(u, so_far));
    }
    j
}

/// A Markov chain's own law, as a part of another lens's form: the next state from the row
/// `row` of chances of the present state and a throw `u` even in 0..1, the first j whose
/// chances so far pass u, marked there as this lens.
pub fn next_state_in<'b, T: Unit>(
    b: &'b Build<T>,
    row: &[N<'b, One>],
    u: N<'b, One>,
) -> N<'b, One> {
    b.entry("markov-chain", || {
        let j = picked(b, row, u);
        b.mark(j, "the next state", 0., Some("markov-chain"));
        j
    })
}

static LAW: crate::law::Law = crate::law::Law::new("markov-chain");

/// A Markov chain's own law, as a law called: the next state from the row `row` of chances
/// of the present state and a throw `u` even in 0..1: the first j whose chances so far pass u.
pub fn next_state(row: &[f64], u: f64) -> usize {
    let mut sum = 0.;
    let last = row.len().saturating_sub(1);
    let j = row
        .iter()
        .position(|p| {
            sum += p;
            u < sum
        })
        .unwrap_or(last);
    LAW.gives([j as f64])[0] as usize
}

/// [`line_step`] and [`next_state_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    line_step(&b, b.number(1.), b.number(1.), b.number(1.));
    let row = [0.2, 0.5, 0.3].map(|p| b.number(p));
    next_state_in(&b, &row, b.number(0.65));
    b.finish()
}

/// One walker's formulas, run as an ensemble of walkers: each tick whether it moves, a hop of
/// two states (moving or not) whose chances do not remember, on with 1 − a and off with a;
/// which way, a step of the walk forward with chance f; its state X_n on the line. Beside
/// it the shares π carried a tick by the step matrix, π ← π·P; over the walkers, the share in
/// each state, and each walker's time in state 0 so far.
pub fn markov_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(STAY, A);
    let f = b.slider(FORWARD, F);
    b.many(500, crate::step!(MARKOV_TICK));
    let who = b.site();
    let one = b.number(1.);
    let u = thrown(&b, Some(who), "U");
    let v = thrown(&b, Some(who), "V");
    b.join(v, u);
    b.hush(u);
    b.hush(v);
    let was = b.hold::<Pure>(None, MOVING.name);
    let moving = hop_of(&b, was, u, one - a, a);
    b.hush(moving);
    b.next(was, moving);
    let step = b.named(step_of(&b, v, f, one), WHICH_WAY);
    let start = b.constant::<Pure>(0., "X_0");
    b.hush(start);
    let x = b.hold::<Pure>(Some(start), "X_n−1");
    let next = b.named(stepped(&b, x, moving, step), X);
    b.next(x, next);
    let ins = [0., 1., 2.].map(|j| is_state(&b, x, j));
    let mut shares = Vec::new();
    for (i, name) in ins.iter().zip(SHARE_NAMES) {
        let s = mean_of(&b, *i, name);
        if let Some(first) = shares.first() {
            b.join(s, *first);
        }
        shares.push(s);
    }
    // The shares carried by the step matrix, all in state 0 at the start.
    let (u_up, d_down) = ((one - a) * f, (one - a) * (one - f));
    let [n0, n1, n2] = PI_NAMES;
    let p0 = b.hold::<Pure>(Some(one), n0);
    let p1 = b.hold::<Pure>(Some(b.number(0.)), n1);
    let p2 = b.hold::<Pure>(Some(b.number(0.)), n2);
    let zero = b.number(0.);
    let m = [
        [one - u_up, u_up, zero],
        [d_down, one - u_up - d_down, u_up],
        [zero, d_down, one - d_down],
    ];
    let carried = row_times(&b, [p0, p1, p2], m);
    // Its twin, moved by the matrix's row of where it is and one throw of its own.
    let w = thrown(&b, Some(who), "W");
    b.join(w, u);
    b.hush(w);
    let y = b.hold::<Pure>(Some(start), "Y_n−1");
    let at = [0., 1., 2.].map(|j| is_state(&b, y, j));
    let row: Vec<N<One>> = (0..3)
        .map(|j| {
            at.iter()
                .zip(&m)
                .fold(zero, |s, (i, r)| s + *i * r.get(j).copied().unwrap_or(zero))
        })
        .collect();
    let next_y = b.name::<Pure>(picked(&b, &row, w), "Y_n");
    b.hush(next_y);
    b.next(y, next_y);
    let [at0, ..] = at;
    let twin0 = mean_of(&b, at0, "twins in 0");
    if let Some(first) = shares.first() {
        b.join(twin0, *first);
    }
    b.hush(twin0);
    let twins = b.name::<Pure>(twin0 / p0, "twins in 0 over π₀");
    b.hush(twins);
    for (p, c) in [p0, p1, p2].into_iter().zip(carried) {
        b.next(p, c);
        b.hush(c);
    }
    // No card of its own: where π₀ is near nothing (never staying, always forward) it is 0
    // over 0; the rows show it only where π₀ is not.
    if let Some(first) = shares.first() {
        b.hush(b.name::<Pure>(*first / p0, "share in 0 over π₀"));
    }
    let [in0, _, _] = ins;
    let time = mean_so_far(&b, in0, "ticks in 0");
    b.hush(time);
    let mean_time = mean_of(&b, time, TIME_IN_0_A_WALKERS.name);
    if let Some(first) = shares.first() {
        b.join(mean_time, *first);
    }
    let spread_time = spread_of(&b, time, "spread of the time in 0");
    b.join(spread_time, mean_time);
    b.hush(spread_time);
    let steps = b.hold::<Pure>(None, N.name);
    b.next(steps, steps + one);
    b.root(p0);
    b.finish()
}

pub(crate) const SHARE_NAMES: [&str; 3] = ["share in 0", "share in 1", "share in 2"];
const PI_NAMES: [&str; 3] = ["π₀", "π₁", "π₂"];

fn markov_after(run: &mut Run) {
    run.resize(run.get_param(2).round().max(2.) as usize);
    again_at(run, N.name, MARKOV_STEPS);
}

/// The shares after `n` steps from state 0, and their mean over the states 0..=n (the start
/// and the present both counted, as a walker's time so far counts them): the row (1, 0, 0)
/// carried n times by P.
fn law_after(a: f64, f: f64, n: usize) -> ([f64; 3], [f64; 3]) {
    let m = line_matrix(a, f);
    let mut pi = [1., 0., 0.];
    let mut mean = [0.; 3];
    let states = (n + 1) as f64;
    for _ in 0..n {
        for (s, p) in mean.iter_mut().zip(pi) {
            *s += p / states;
        }
        let mut next = [0.; 3];
        for (p, row) in pi.iter().zip(m) {
            for (o, q) in next.iter_mut().zip(row) {
                *o += p * q;
            }
        }
        pi = next;
    }
    for (s, p) in mean.iter_mut().zip(pi) {
        *s += p / states;
    }
    (pi, mean)
}

/// A walker's time in state `j` over the states 0..=n of a chain of step matrix `m` from state
/// 0, worked apart: its mean, and its spread from walker to walker. With pₖ the chance of j
/// at step k and r_d the chance of j again d steps after being in j, the count of visits has
/// variance Σpₖ(1 − pₖ) + 2Σₖ<ₗ(pₖ·rₗ₋ₖ − pₖpₗ).
pub(crate) fn time_in_law(m: [[f64; 3]; 3], j: usize, n: usize) -> (f64, f64) {
    let carry = |v: [f64; 3]| {
        let mut out = [0.; 3];
        for (p, row) in v.iter().zip(m) {
            for (o, q) in out.iter_mut().zip(row) {
                *o += p * q;
            }
        }
        out
    };
    let at = |v: [f64; 3]| v.get(j).copied().unwrap_or(0.);
    let (mut p, mut again) = ([1., 0., 0.], [0.; 3]);
    if let Some(x) = again.get_mut(j) {
        *x = 1.;
    }
    let (mut ps, mut rs) = (Vec::with_capacity(n + 1), vec![0.]);
    for _ in 0..=n {
        ps.push(at(p));
        p = carry(p);
        again = carry(again);
        // r₁ + … + r_d, so far.
        rs.push(rs.last().copied().unwrap_or(0.) + at(again));
    }
    let total: f64 = ps.iter().sum();
    let squares: f64 = ps.iter().map(|p| p * p).sum();
    let ahead: f64 = ps
        .iter()
        .enumerate()
        .map(|(k, p)| p * rs.get(n - k).copied().unwrap_or(0.))
        .sum();
    let var = total - squares + 2. * (ahead - (total * total - squares) / 2.);
    let states = (n + 1) as f64;
    (total / states, var.max(0.).sqrt() / states)
}

/// The least π₀ the shares in 0 are measured over (below it, the shares themselves).
const SHARE_LEAST: f64 = 0.05;

fn markov_rows(run: &Run) -> Vec<Observable> {
    let (a, f) = (run.get_param(0), run.get_param(1));
    let walkers = run.members().max(1) as f64;
    let n = run.get(N.name).round().max(0.) as usize;
    let (pi, mean) = law_after(a, f, n);
    let share_sd = |p: f64| (p * (1. - p) / walkers).sqrt();
    // Over π₀ while π₀ is a share worth dividing by; where it is (near) nothing, the shares
    // themselves against it (0 over 0 is no number).
    let mut out = if pi[0] >= SHARE_LEAST {
        vec![
            Row::new(
                "walkers in 0, over π₀ by the matrix",
                run.q(Letter::<Pure>::new("share in 0 over π₀")),
            )
            .against(pure(1.))
            .spread(pure(share_sd(pi[0]) / pi[0]))
            .row(),
            Row::new(
                "twins moved by the matrix's rows, in 0, over π₀",
                run.q(Letter::<Pure>::new("twins in 0 over π₀")),
            )
            .against(pure(1.))
            .spread(pure(share_sd(pi[0]) / pi[0]))
            .row(),
        ]
    } else {
        vec![
            Row::new("walkers in 0", run.q(Letter::<Pure>::new("share in 0")))
                .against(pure(pi[0]))
                .spread(pure(share_sd(pi[0])))
                .row(),
            Row::new(
                "twins moved by the matrix's rows, in 0",
                run.q(Letter::<Pure>::new("twins in 0")),
            )
            .against(pure(pi[0]))
            .spread(pure(share_sd(pi[0])))
            .row(),
        ]
    };
    out.extend([
        // The share the matrix carries to 0, against the law's, worked apart.
        Row::new(
            "π₀, carried by the matrix",
            run.q(Letter::<Pure>::new("π₀")),
        )
        .against(pure(pi[0]))
        .row(),
        Row::new("walkers in 1", run.q(Letter::<Pure>::new("share in 1")))
            .against(pure(pi[1]))
            .spread(pure(share_sd(pi[1])))
            .row(),
        Row::new("walkers in 2", run.q(Letter::<Pure>::new("share in 2")))
            .against(pure(pi[2]))
            .spread(pure(share_sd(pi[2])))
            .row(),
    ]);
    if n > 0 {
        // A walker's time in 0 and how it spreads from walker to walker, by the law.
        let (_, spread) = time_in_law(line_matrix(a, f), 0, n);
        out.extend([
            Row::new(
                "time in 0, a walker's, on average",
                run.q(TIME_IN_0_A_WALKERS),
            )
            .against(pure(mean[0]))
            .spread(pure(spread.max(1e-6) / walkers.sqrt()))
            .row(),
            Row::new(
                "spread of the time in 0 from walker to walker",
                run.q(Letter::<Pure>::new("spread of the time in 0")),
            )
            .against(pure(spread))
            .spread(pure(
                spread.max(1e-6) / (2. * (walkers - 1.).max(1.)).sqrt(),
            ))
            .row(),
        ]);
    }
    out.push(Count::new("steps", n as u64, "steps").row());
    out
}

/// The line: three states as circles, each as full as its share of the walkers; the
/// matrix's share as a ring round it.
pub(crate) fn state_at(j: usize) -> [f32; 2] {
    [0.4 + 0.35 * j as f32, 0.5]
}

/// Each walker as a dot under its state, gold while it moves (the first 400 walkers).
pub(crate) fn draw_walkers(run: &Run, stage: &mut Stage) {
    let [xs, moving] = columns_of(run, ["X_n", MOVING.name]);
    let mut filled = [0usize; 3];
    for (i, x) in xs.iter().enumerate().take(400) {
        let j = (x.round().clamp(0., 2.)) as usize;
        let k = filled.get(j).copied().unwrap_or(0);
        if let Some(f) = filled.get_mut(j) {
            *f += 1;
        }
        let [cx, cy] = state_at(j);
        let at = [
            cx - 0.12 + 0.012 * (k % 20) as f32,
            cy + 0.2 + 0.012 * (k / 20) as f32,
        ];
        let col = if moving.get(i).is_some_and(|m| *m > 0.5) {
            ink::GOLD
        } else {
            ink::VIOLET
        };
        stage.disc(at, 0.004, col, 0.85, 0.2);
    }
}

fn markov_draw(run: &Run, stage: &mut Stage) {
    draw_walkers(run, stage);
    for (j, (share, pi)) in SHARE_NAMES.iter().zip(PI_NAMES).enumerate() {
        let at = state_at(j);
        let share = run.get(share).clamp(0., 1.);
        let pi = run.get(pi).clamp(0., 1.);
        stage.disc(at, 0.02 + 0.09 * share.sqrt() as f32, ink::VIOLET, 0.8, 0.3);
        stage.ring(
            at,
            0.02 + 0.09 * pi.sqrt() as f32,
            0.003,
            ink::GOLD,
            0.9,
            0.2,
        );
        stage.tag(
            [at[0], at[1] + 0.14],
            format!("{j}"),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    for j in 0..2 {
        let (p, q) = (state_at(j), state_at(j + 1));
        stage.line(p, q, 0.0015, ink::WALL, 0.6, 0.);
    }
    stage.tag(
        [0.1, 0.08],
        "the walkers' shares in violet, π by the step matrix in gold; each walker a dot, gold while it moves",
        ink::MUTED,
        Anchor::Start,
    );
}

fn markov_plot(run: &Run) -> Plot {
    let (a, f) = (run.get_param(0), run.get_param(1));
    let top = MARKOV_STEPS;
    Plot {
        x: Axis::new("steps", 0., top),
        y: Axis::new("share in 0", 0., 1.),
        series: vec![
            Series::measured(
                "walkers",
                Trace::Dots,
                vec![[run.get(N.name), run.get(SHARE_NAMES[0])]],
                ink::VIOLET,
            ),
            Series::theory(
                "π₀ by the matrix",
                Trace::Line,
                (0..=60)
                    .map(|k| {
                        let n = k * 5;
                        [f64::from(n), law_after(a, f, n as usize).0[0]]
                    })
                    .collect(),
            ),
        ],
    }
}

fn markov_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let states = SHARE_NAMES
        .iter()
        .zip(PI_NAMES)
        .enumerate()
        .flat_map(|(j, (share, pi))| {
            let [x, y] = state_at(j);
            [
                Letter::<Pure>::new(share).at([x + 0.12, y]),
                Letter::<Pure>::new(pi).at([x + 0.12, y + 0.06]),
            ]
        });
    let spots: Vec<_> = states
        .chain([
            X.at([0.2, 0.3]),
            MOVING.at([0.2, 0.4]),
            WHICH_WAY.at([0.2, 0.5]),
            TIME_IN_0_A_WALKERS.at([0.2, 0.7]),
            N.at([0.2, 0.8]),
            A.at([1.3, 0.3]),
            F.at([1.3, 0.4]),
        ])
        .collect();
    algebra::places(run, &spots)
}

pub static MARKOV_SPEC: Spec = Spec {
    after: Some(markov_after),
    ..Spec::new(
        markov_form,
        markov_rows,
        markov_draw,
        markov_plot,
        markov_places,
    )
};

pub const MARKOV_CHAIN: Lens = Lens {
    formula: Some("markov-step"),
    params: MARKOV_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("All back to 0"),
    ..crate::math::spine::lens_of("markov-chain", |seed| {
        Box::new(Algebra::seeded(&MARKOV_SPEC, MARKOV_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_walkers_follow_the_matrix_and_their_time_in_a_state_its_mean() {
        for (k, v) in [[0.5, 0.8], [0.1, 0.5], [0.8, 1.]].into_iter().enumerate() {
            let mut m = Algebra::seeded(&MARKOV_SPEC, MARKOV_PARAMS, 71 + k as u64);
            m.set(&[v[0], v[1], 500.]);
            m.run.step(crate::dt!(40. * MARKOV_TICK + 1e-9));
            for o in markov_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "{v:?} {}: {} vs {p}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
        assert_eq!(next_state(&[0.2, 0.5, 0.3], 0.65), 1);
        // Never staying, always forward: after one tick every walker is in 1, none in 0, as
        // (1, 0, 0)·P = (0, 1, 0); the shares in 0 are shown as they are, never 0 over 0.
        let mut m = Algebra::seeded(&MARKOV_SPEC, MARKOV_PARAMS, 7);
        m.set(&[0., 1., 500.]);
        m.run.step(crate::dt!(MARKOV_TICK + 1e-9));
        let rows = markov_rows(&m.run);
        for (name, law) in [
            ("walkers in 0", 0.),
            ("twins moved by the matrix's rows, in 0", 0.),
            ("walkers in 1", 1.),
        ] {
            let o = rows.iter().find(|o| o.name() == name);
            assert!(
                o.is_some_and(|o| o.value() == law && o.predicted() == Some(law)),
                "{name}: {o:?}"
            );
        }
        assert!(
            rows.iter()
                .all(|o| o.value().is_finite() && !o.name().contains("over π₀"))
        );
        // Nor does any card on the board show a share over a π₀ that is near nothing (0 over
        // 0), or a value that is not a number.
        let form = &m.run.form;
        for i in (0..form.nodes.len()).filter(|&i| algebra::board::carded(form, i)) {
            let v = m.run.value(i);
            let name = form.nodes.get(i).map_or("", |n| n.name);
            assert!(
                v.is_finite() && !name.contains("over π₀"),
                "card {i} ({name}): {v}"
            );
        }
    }

    /// Never staying, always forward, every walker is in 0 only at the start: its time in 0
    /// after n ticks is the start's one tick of the n + 1 states it has been in, the law's
    /// too, tick by tick (the walk has no spread to hide a tick in).
    #[test]
    fn the_time_in_0_counts_the_ticks_the_walkers_were_in_it() {
        let mut m = Algebra::seeded(&MARKOV_SPEC, MARKOV_PARAMS, 5);
        m.set(&[0., 1., 200.]);
        for n in 1..150 {
            m.run.step(crate::dt!(MARKOV_TICK));
            let rows = markov_rows(&m.run);
            let o = rows
                .iter()
                .find(|o| o.name() == "time in 0, a walker's, on average");
            assert!(
                o.is_some_and(|o| o
                    .predicted()
                    .is_some_and(|p| (o.value() - p).abs() <= 1e-9 * p)),
                "tick {n}: {o:?}"
            );
        }
    }

    #[test]
    fn the_form_picks_the_state_the_law_does() {
        let row = [0.2, 0.5, 0.3];
        for u in [0., 0.1, 0.3, 0.65, 0.75, 0.99] {
            let b = Build::<Pure>::new();
            let ps = row.map(|p| b.number(p));
            b.name::<Pure>(next_state_in(&b, &ps, b.number(u)), "j");
            let run = Run::new(b.finish(), &[], crate::step!(0.1));
            assert_eq!(run.get("j"), next_state(&row, u) as f64, "u = {u}");
        }
    }
}
