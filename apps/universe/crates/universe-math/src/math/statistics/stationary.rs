//! The chain of three states on a line run long: wherever its walkers began, their shares
//! settle on π, the row the step matrix leaves as it is, πP = π: the eigenvector of P of
//! eigenvalue 1. For this chain π goes as 1 : r : r², r = u/d, up over down.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::linear::fixed_vector;
use crate::math::probability::ensemble::{again_at, is_state};
use crate::math::probability::{hop_of, mean_of, mean_so_far, step_of, thrown};
use crate::math::pure;
use crate::math::statistics::{
    SHARE_NAMES, draw_walkers, line_matrix, line_step, state_at, time_in_law,
};
use crate::units::Pure;
use crate::units::count::Walkers;
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const X_N: Letter<Pure> = Letter::new("X_n");
const MOVING: Letter<Pure> = Letter::new("moving");
const N: Letter<Pure> = Letter::new("n");
const A: Letter<Pure> = Letter::new("a");
const F: Letter<Pure> = Letter::new("f");

const STAY: Slider<Pure> = Slider::new(0, Range::new("chance to stay", 0., 0.9, 0.4).sym("a"));
const FORWARD: Slider<Pure> = Slider::new(
    1,
    Range::new("chance a move goes forward", 0.2, 0.8, 0.65).sym("f"),
);
const WALKERS: Slider<Walkers> = Slider::new(2, Range::new("walkers", 100., 1000., 500.).whole());

pub const STATIONARY_PARAMS: &[Param] = &[STAY.param, FORWARD.param, WALKERS.param];
/// The time between steps, s.
const STATIONARY_TICK: f64 = 0.05;
/// The steps before all start again.
const STATIONARY_STEPS: f64 = 2000.;

const TIME_NAMES: [&str; 3] = ["time in 0", "time in 1", "time in 2"];

/// One walker's formulas, run as an ensemble of walkers, all starting in state 0: each tick it moves with chance 1 − a, forward with chance f,
/// by the chain's own step. Over the walkers, the share in each state, and each walker's time
/// in each state so far.
pub fn stationary_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(STAY, A);
    let f = b.slider(FORWARD, F);
    b.many(500, crate::step!(STATIONARY_TICK));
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
    let step = step_of(&b, v, f, one);
    b.hush(step);
    let x = b.hold::<Pure>(None, X_N.name);
    let next = line_step(&b, x, moving, step);
    b.hush(next);
    b.next(x, next);
    let mut first = None;
    for (j, (share, time)) in SHARE_NAMES.iter().zip(TIME_NAMES).enumerate() {
        let i = is_state(&b, x, j as f64);
        let s = mean_of(&b, i, share);
        let t = mean_so_far(&b, i, "ticks in it");
        b.hush(t);
        let m = mean_of(&b, t, time);
        match first {
            None => first = Some((s, t)),
            Some((s0, t0)) => {
                b.join(s, s0);
                b.join(t, t0);
            }
        }
        b.join(m, first.map_or(s, |p| p.0));
    }
    let steps = b.hold::<Pure>(None, N.name);
    b.next(steps, steps + one);
    b.root(steps);
    b.finish()
}

fn stationary_after(run: &mut Run) {
    run.resize(run.get_param(2).round().max(3.) as usize);
    again_at(run, N.name, STATIONARY_STEPS);
}

/// π for the line: 1 : r : r² over its sum, r = u/d = f/(1 − f) (the chance to stay cancels).
pub fn settled(f: f64) -> [f64; 3] {
    let r = f / (1. - f).max(1e-12);
    let sum = 1. + r + r * r;
    [1. / sum, r / sum, r * r / sum]
}

/// Whether the walkers, all started in 0, have mixed: the matrix's `n` steps from there,
/// worked apart, within a hundredth of π in every state. Until then their shares still relax
/// toward it, and are not yet set against it.
fn mixed(m: [[f64; 3]; 3], n: usize, pi: [f64; 3]) -> bool {
    let mut d = [1., 0., 0.];
    for _ in 0..n.min(100_000) {
        d = std::array::from_fn(|j| {
            d.iter()
                .zip(&m)
                .map(|(x, row)| x * row.get(j).copied().unwrap_or(0.))
                .sum()
        });
    }
    d.iter()
        .zip(pi)
        .all(|(x, p)| (x - p).abs() <= 0.01 * p.max(1e-12))
}

/// The walkers' shares now, each over the eigenvector's (eigen's own law, of P worked out
/// from the sliders), against 1; and the walkers' time in state 2, against π₂.
fn stationary_rows(run: &Run) -> Vec<Observable> {
    let (a, f) = (run.get_param(0), run.get_param(1));
    let walkers = run.members().max(1) as f64;
    let pi = settled(f);
    let by_eigen = fixed_vector(line_matrix(a, f));
    let n = run.get(N.name).max(1.);
    let mixing = !mixed(line_matrix(a, f), n.round() as usize, pi);
    let names = [
        "walkers in 0, over eigen's π₀",
        "walkers in 1, over eigen's π₁",
        "walkers in 2, over eigen's π₂",
    ];
    let mut out: Vec<Observable> = names
        .into_iter()
        .zip(SHARE_NAMES)
        .zip(pi.iter().zip(by_eigen))
        .map(|((name, share), (p, e))| {
            Row::new(name, pure(run.get(share) / e.max(1e-12)))
                .against(pure(1.))
                .spread(pure((p * (1. - p) / walkers).sqrt() / p.max(1e-12)))
                .row()
                .waiting_if(mixing)
        })
        .collect();
    // Each walker's time in a state so far, its start in 0 counted: the law's after these
    // steps, worked apart, and how it spreads from walker to walker; once long, it is π.
    // (n is at least 1 for the shares' spread; before the first step there is no time yet.)
    if run.get(N.name) >= 1. {
        let steps = n.round() as usize;
        for (j, (time, name)) in TIME_NAMES
            .into_iter()
            .zip([
                "time in 0, a walker's, on average",
                "time in 1, a walker's, on average",
                "time in 2, a walker's, on average",
            ])
            .enumerate()
        {
            let (mean, spread) = time_in_law(line_matrix(a, f), j, steps);
            out.push(
                Row::new(name, run.q(Letter::<Pure>::new(time)))
                    .against(pure(mean))
                    .spread(pure(spread.max(1e-6) / walkers.sqrt()))
                    .row(),
            );
        }
    }
    out.push(Count::new("steps", n.round() as u64, "steps").row());
    out
}

fn stationary_draw(run: &Run, stage: &mut Stage) {
    draw_walkers(run, stage);
    let pi = settled(run.get_param(1));
    for (j, (share, p)) in SHARE_NAMES.iter().zip(pi).enumerate() {
        let at = state_at(j);
        let share = run.get(share).clamp(0., 1.);
        stage.disc(at, 0.02 + 0.09 * share.sqrt() as f32, ink::VIOLET, 0.8, 0.3);
        stage.ring(
            at,
            0.02 + 0.09 * p.sqrt() as f32,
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
        stage.line(state_at(j), state_at(j + 1), 0.0015, ink::WALL, 0.6, 0.);
    }
    stage.tag(
        [0.1, 0.08],
        "violet: the walkers' shares; gold: π, where the chain settles; each walker a dot, gold while it moves",
        ink::MUTED,
        Anchor::Start,
    );
}

fn stationary_plot(run: &Run) -> Plot {
    Plot {
        x: Axis::new("chance a move goes forward", 0.2, 0.8),
        y: Axis::new("share in 2", 0., 1.),
        series: vec![
            Series::measured(
                "walkers",
                Trace::Dots,
                vec![[run.get_param(1), run.get(SHARE_NAMES[2])]],
                ink::VIOLET,
            ),
            Series::law("π₂", 0.2, 0.8, 60, |f| settled(f)[2]),
        ],
    }
}

fn stationary_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let states = SHARE_NAMES
        .iter()
        .zip(TIME_NAMES)
        .enumerate()
        .flat_map(|(j, (share, time))| {
            let [x, y] = state_at(j);
            [
                Letter::<Pure>::new(share).at([x, y - 0.15]),
                Letter::<Pure>::new(time).at([x, y + 0.2]),
            ]
        });
    let spots: Vec<_> = states
        .chain([
            X_N.at([0.2, 0.3]),
            MOVING.at([0.2, 0.4]),
            N.at([0.2, 0.8]),
            A.at([1.3, 0.3]),
            F.at([1.3, 0.4]),
        ])
        .collect();
    algebra::places(run, &spots)
}

pub static STATIONARY_SPEC: Spec = Spec {
    after: Some(stationary_after),
    ..Spec::new(
        stationary_form,
        stationary_rows,
        stationary_draw,
        stationary_plot,
        stationary_places,
    )
};

pub const STATIONARY: Lens = Lens {
    formula: Some("stationary-distribution"),
    params: STATIONARY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("stationary", |seed| {
        Box::new(Algebra::seeded(&STATIONARY_SPEC, STATIONARY_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_walkers_settle_on_the_matrix_s_eigenvector_of_eigenvalue_one() {
        for (k, v) in [[0.4, 0.65], [0.1, 0.3], [0.7, 0.8]]
            .into_iter()
            .enumerate()
        {
            let mut m = Algebra::seeded(&STATIONARY_SPEC, STATIONARY_PARAMS, 81 + k as u64);
            m.set(&[v[0], v[1], 500.]);
            m.run.step(crate::dt!(600. * STATIONARY_TICK + 1e-9));
            for o in stationary_rows(&m.run) {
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
        let pi = settled(0.65);
        let back = (0..3).map(|j| {
            (0..3)
                .map(|i| pi[i] * line_matrix(0.4, 0.65)[i][j])
                .sum::<f64>()
        });
        for (p, q) in pi.iter().zip(back) {
            assert!((p - q).abs() < 1e-12);
        }
    }
}
