//! A random walk on a network: walkers start at the first vertex of the network of five
//! vertices with the first E of its ten edges laid, and each tick each goes to one of its
//! vertex's neighbours, each as likely. Where they are is a Markov chain whose hop matrix is
//! the network's matrix over each vertex's degree; the shares settle on each vertex's degree
//! over twice the edges.

use super::network::{EDGES, VERTICES, degrees, draw_edges, edges, network_matrix, vertex};
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::math::probability::ensemble::{again_at, is_state};
use crate::math::probability::{mean_of, thrown};
use crate::math::statistics::next_state_in;
use crate::math::{counted, pure};
use crate::units::count::{EdgeEnds, Edges};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

/// From the ring of five (the first five edges) on: every vertex has a neighbour, and the odd
/// ring keeps the walk from swinging between two halves for ever.
const EDGE_COUNT: Slider<Edges> = Slider::new(0, Range::new("edges", 5., 10., 7.).whole().sym("E"));

pub const WALK_PARAMS: &[Param] = &[EDGE_COUNT.param];

/// The walkers.
const WALKERS: usize = 2000;
/// The time between steps, s.
const WALK_TICK: f64 = 0.1;
/// The steps before all start again at the first vertex.
const WALK_STEPS: f64 = 150.;
/// The steps after which the shares are settled to well within chance.
const SETTLED: usize = 30;

/// The shares' cards.
const SHARES: [&str; VERTICES] = ["at 1", "at 2", "at 3", "at 4", "at 5"];
/// Each vertex's edges, by the network's matrix, and their rows.
const EDGES_AT: [&str; VERTICES] = [
    "edges at 1",
    "edges at 2",
    "edges at 3",
    "edges at 4",
    "edges at 5",
];
const EDGES_AT_ROWS: [&str; VERTICES] = [
    "edges at 1, by the matrix",
    "edges at 2, by the matrix",
    "edges at 3, by the matrix",
    "edges at 4, by the matrix",
    "edges at 5, by the matrix",
];
const STEPS: Letter<Pure> = Letter::new("n");

/// One walker's formulas, run as an ensemble: the network's matrix with the first E edges
/// laid (the network's own law); the row of the walker's vertex over its degree, the chances
/// of where it goes; the next vertex by a throw (the Markov chain's own law); over the
/// walkers, the share at each vertex (expectation's own law, one switch).
pub fn walk_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(EDGE_COUNT, Letter::new("E"));
    b.many(WALKERS, crate::step!(WALK_TICK));
    let who = b.site();
    let a = network_matrix(&b, k);
    let zero = b.zero::<One>();
    let start = b.constant::<Pure>(0., "X_0");
    b.hush(start);
    let x = b.hold::<Pure>(Some(start), "X_n−1");
    let here = std::array::from_fn::<_, VERTICES, _>(|v| is_state(&b, x, v as f64));
    // The row of the walker's vertex: its neighbours.
    let row: Vec<N<'_, One>> = (0..VERTICES)
        .map(|j| {
            here.iter()
                .zip(&a.rows)
                .fold(zero, |s, (i, r)| s + *i * r.get(j).copied().unwrap_or(zero))
        })
        .collect();
    let degree = row.iter().fold(zero, |s, c| s + *c);
    // Each vertex's edges, its row of the matrix added: read as rows, no card of their own.
    for (r, name) in a.rows.iter().zip(EDGES_AT) {
        b.hush(b.name::<Pure>(r.iter().fold(zero, |s, c| s + *c), name));
    }
    // A vertex with no edge (the network taken away) keeps its walkers.
    let alone = b.less(degree, b.number(0.5));
    let chances: Vec<N<'_, One>> = row
        .iter()
        .zip(&here)
        .map(|(c, h)| (*c + alone * *h) / (degree + alone))
        .collect();
    let u = thrown(&b, Some(who), "U");
    b.hush(u);
    let next = b.name::<Pure>(next_state_in(&b, &chances, u), "X_n");
    b.next(x, next);
    let mut shares: Vec<N<'_, One>> = Vec::new();
    for (h, name) in here.iter().zip(SHARES) {
        let s = mean_of(&b, *h, name);
        if let Some(first) = shares.first() {
            b.join(s, *first);
        }
        shares.push(s);
    }
    let one = b.number(1.);
    let steps = b.hold::<Pure>(None, STEPS.name);
    b.next(steps, steps + one);
    if let Some(first) = shares.first() {
        b.root(*first);
    }
    b.finish()
}

fn walk_after(run: &mut Run) {
    again_at(run, STEPS.name, WALK_STEPS);
}

/// The shares after `n` steps from the first vertex, apart from the form: all at the first,
/// each step every vertex's share handed out evenly along its edges.
fn shares_after(run: &Run, n: usize) -> [f64; VERTICES] {
    let d = degrees(run);
    let laid = EDGES.get(..edges(run)).unwrap_or(&EDGES);
    let mut pi = [0.; VERTICES];
    if let Some(first) = pi.first_mut() {
        *first = 1.;
    }
    for _ in 0..n {
        let mut next = [0.; VERTICES];
        for (i, j) in laid {
            for (from, to) in [(*i, *j), (*j, *i)] {
                let give = pi.get(from).copied().unwrap_or(0.)
                    / d.get(from).copied().unwrap_or(1.).max(1.);
                if let Some(x) = next.get_mut(to) {
                    *x += give;
                }
            }
        }
        pi = next;
    }
    pi
}

fn walk_rows(run: &Run) -> Vec<Observable> {
    let n = run.get(STEPS.name).round().max(0.) as usize;
    let pi = shares_after(run, n);
    let sd = |p: f64| (p * (1. - p) / WALKERS as f64).sqrt();
    let share = |v: usize| run.get(SHARES.get(v).copied().unwrap_or(""));
    let mut out: Vec<Observable> = [
        "walkers at 1",
        "walkers at 2",
        "walkers at 3",
        "walkers at 4",
        "walkers at 5",
    ]
    .into_iter()
    .enumerate()
    .map(|(v, name)| {
        let p = pi.get(v).copied().unwrap_or(0.);
        Row::new(name, pure(share(v)))
            .against(pure(p))
            .spread(pure(sd(p)))
            .row()
    })
    .collect();
    if n >= SETTLED {
        let d = degrees(run);
        let p = d.first().copied().unwrap_or(0.) / (2. * edges(run) as f64);
        out.push(
            Row::new("walkers at 1, settled", pure(share(0)))
                .against(pure(p))
                .spread(pure(sd(p)))
                .row(),
        );
    }
    out.extend(
        EDGES_AT
            .iter()
            .zip(EDGES_AT_ROWS)
            .zip(degrees(run))
            .map(|((n, row), d)| {
                Row::new(row, counted::<EdgeEnds>(run.get(n)))
                    .against(counted(d))
                    .row()
            }),
    );
    out.push(Count::new("steps", n as u64, "steps").row());
    out
}

fn walk_draw(run: &Run, stage: &mut Stage) {
    draw_edges(run, stage, ink::WALL);
    let d = degrees(run);
    let twice = 2. * edges(run) as f64;
    for (v, name) in SHARES.iter().enumerate() {
        let p = vertex(v);
        let share = run.get(name).clamp(0., 1.);
        let settled = d.get(v).copied().unwrap_or(0.) / twice.max(1.);
        stage.disc(p, 0.015 + 0.08 * share.sqrt() as f32, ink::VIOLET, 0.8, 0.6);
        stage.ring(
            p,
            0.015 + 0.08 * settled.sqrt() as f32,
            0.003,
            ink::GOLD,
            0.9,
            0.5,
        );
        stage.tag(
            [p[0], p[1] - 0.1],
            format!("{}", v + 1),
            ink::MUTED,
            Anchor::Middle,
        );
    }
}

fn walk_plot(run: &Run) -> Plot {
    let measured: Vec<[f64; 2]> = SHARES
        .iter()
        .enumerate()
        .map(|(v, n)| [(v + 1) as f64, run.get(n)])
        .collect();
    let d = degrees(run);
    let twice = (2. * edges(run) as f64).max(1.);
    let law: Vec<[f64; 2]> = d
        .iter()
        .enumerate()
        .map(|(v, x)| [(v + 1) as f64, x / twice])
        .collect();
    Plot {
        x: Axis::new("vertex", 0.5, VERTICES as f64 + 0.5),
        y: Axis::new("share of the walkers", 0., 1.),
        series: vec![
            Series::measured("walkers", Trace::Dots, measured, ink::VIOLET),
            Series::theory("degree over twice the edges", Trace::Dots, law),
        ],
    }
}

fn walk_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let shares = SHARES.iter().enumerate().map(|(v, n)| {
        let p = vertex(v);
        Letter::<Pure>::new(n).at([p[0] + 0.1, p[1]])
    });
    let spots: Vec<_> = shares.chain([STEPS.at([1.3, 0.2])]).collect();
    algebra::places(run, &spots)
}

pub static WALK_SPEC: Spec = Spec {
    after: Some(walk_after),
    ..Spec::new(walk_form, walk_rows, walk_draw, walk_plot, walk_places)
};

pub const NETWORK_WALK: Lens = Lens {
    params: WALK_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("All back to 1"),
    ..crate::math::spine::lens_of("network-walk", |seed| {
        Box::new(Algebra::seeded(&WALK_SPEC, WALK_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The edges slider counts edges, as the network's does: a count, not a pure number.
    #[test]
    fn the_edges_slider_counts_edges() {
        let p = WALK_PARAMS.first().map(|p| p.measure());
        assert_eq!(p, Some(crate::units::measure::<Edges>()));
    }

    #[test]
    fn the_walkers_follow_the_matrix_and_settle_on_degree_over_twice_the_edges() {
        for (s, e) in [5., 7., 10.].into_iter().enumerate() {
            let mut m = Algebra::seeded(&WALK_SPEC, WALK_PARAMS, 40 + s as u64);
            m.set(&[e]);
            for _ in 0..50 {
                m.step(crate::dt!(WALK_TICK));
            }
            let rows = walk_rows(&m.run);
            assert!(rows.iter().any(|o| o.name() == "walkers at 1, settled"));
            for o in rows {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "E = {e}, {}: {} vs {p}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
    }
}
