//! Shortest paths: each edge laid of the network has a length (the ring's edges 1, the chords
//! `w`), and the distance from the first vertex to every other is found by going round and
//! round: each vertex keeps the shorter of what it has and what a neighbour has plus the edge
//! between them. Four rounds settle five vertices.

use super::network::{EDGES, VERTICES, draw_edges, edges, network_matrix, vertex};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::number::{formed, less_than};
use crate::math::{counted, pure};
use crate::units::count::{Edges, Vertices};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const EDGE_COUNT: Slider<Edges> = Slider::new(0, Range::new("edges", 0., 10., 7.).whole().sym("k"));
const CHORD_LENGTH: Slider<Pure> =
    Slider::new(1, Range::new("a chord's length", 0.5, 3., 1.6).sym("w"));

pub const SHORTEST_PARAMS: &[Param] = &[EDGE_COUNT.param, CHORD_LENGTH.param];

/// Far: further than any path of the network.
const FAR: f64 = 100.;

/// The distances' cards.
const DISTANCES: [&str; VERTICES] = ["d₁", "d₂", "d₃", "d₄", "d₅"];

/// Shortest paths as a form: the network's matrix with the first k edges laid (the network's
/// own law); each edge's length 1 round the ring, w across; from d = (0, far, …), four rounds
/// of d(v) ← the least of d(v) and d(u) + length(u, v) over v's neighbours u. The first
/// round's first choice, the second vertex's path through the first along the first edge,
/// is order's own law; the rest are the same choice again, most of them 0 once the
/// distances settle (no path through u is shorter), which no row could tell from a wrong law.
pub fn shortest_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(EDGE_COUNT, algebra::Letter::new("k"));
    let w = b.slider(CHORD_LENGTH, algebra::Letter::new("w"));
    let a = network_matrix(&b, k);
    let far = b.constant::<Pure>(FAR, "far");
    let one = b.number(1.);
    let mut d: [N<'_, One>; VERTICES] =
        std::array::from_fn(|v| if v == 0 { b.zero() } else { far });
    for round in 1..VERTICES {
        let before = d;
        for (v, dv) in d.iter_mut().enumerate() {
            for (e, &(i, j)) in EDGES.iter().enumerate() {
                let u = if i == v {
                    j
                } else if j == v {
                    i
                } else {
                    continue;
                };
                let length = if e < VERTICES { one } else { w };
                let (Some(&du), Some(&laid)) =
                    (before.get(u), a.rows.get(u).and_then(|r| r.get(v)))
                else {
                    continue;
                };
                // Through u, when the edge is laid; far when it is not.
                let through = du + length + far * (one - laid);
                let shorter = if (round, v, e) == (1, 1, 0) {
                    less_than(&b, through, *dv)
                } else {
                    b.less(through, *dv)
                };
                *dv = *dv + (through - *dv) * shorter;
            }
        }
    }
    // The distances are read on the picture, each vertex's or "far": a card would show the
    // search's own far (100) as a distance.
    for (dv, name) in d.iter().zip(DISTANCES) {
        b.hush(b.name::<Pure>(*dv, name));
    }
    if let Some(last) = d.get(2) {
        b.root(*last);
    }
    b.finish()
}

/// The distances from the first vertex apart from the form, by Dijkstra's way: the nearest
/// vertex not yet settled is settled next, its neighbours offered a path through it.
fn dijkstra(run: &Run) -> [f64; VERTICES] {
    let w = run.get_param(1);
    let mut d = [FAR; VERTICES];
    if let Some(first) = d.first_mut() {
        *first = 0.;
    }
    let mut done = [false; VERTICES];
    for _ in 0..VERTICES {
        let Some(u) = (0..VERTICES)
            .filter(|&v| !done.get(v).copied().unwrap_or(true))
            .min_by(|&x, &y| {
                d.get(x)
                    .copied()
                    .unwrap_or(FAR)
                    .total_cmp(&d.get(y).copied().unwrap_or(FAR))
            })
        else {
            break;
        };
        if let Some(x) = done.get_mut(u) {
            *x = true;
        }
        let du = d.get(u).copied().unwrap_or(FAR);
        for (e, &(i, j)) in EDGES.iter().enumerate().take(edges(run)) {
            let length = if e < VERTICES { 1. } else { w };
            for (from, to) in [(i, j), (j, i)] {
                if from == u
                    && let Some(dv) = d.get_mut(to)
                    && du + length < *dv
                {
                    *dv = du + length;
                }
            }
        }
    }
    d
}

/// A distance's row while a path reaches the vertex (against Dijkstra's where it says one
/// does), and how many of those vertices no path reaches, measured against Dijkstra's: the
/// sentinel [`FAR`] stays inside the searches, never shown as a distance.
fn shortest_rows(run: &Run) -> Vec<Observable> {
    let law = dijkstra(run);
    let mut out = Vec::new();
    let (mut unreached, mut unreached_law) = (0., 0.);
    for (name, l) in DISTANCES.iter().zip(law).skip(1).take(3) {
        let d = run.get(name);
        if l >= FAR {
            unreached_law += 1.;
        }
        if d >= FAR {
            unreached += 1.;
            continue;
        }
        let row = Row::new(name, pure(d));
        out.push(if l < FAR { row.against(pure(l)) } else { row }.row());
    }
    out.push(
        Row::new("vertices no path reaches", counted::<Vertices>(unreached))
            .against(counted(unreached_law))
            .row(),
    );
    out
}

fn shortest_draw(run: &Run, stage: &mut Stage) {
    draw_edges(run, stage, ink::GOLD);
    for (v, name) in DISTANCES.iter().enumerate() {
        let color = if v == 0 { ink::HOT } else { ink::VIOLET };
        stage.disc(vertex(v), 0.02, color, 1., 0.6);
        let d = run.get(name);
        let p = vertex(v);
        let label = if d >= FAR {
            "far".to_owned()
        } else {
            crate::short(d)
        };
        stage.tag([p[0], p[1] - 0.04], label, ink::INK, Anchor::Middle);
    }
}

fn shortest_plot(run: &Run) -> Plot {
    let measured: Vec<[f64; 2]> = DISTANCES
        .iter()
        .enumerate()
        .map(|(v, n)| [(v + 1) as f64, run.get(n).min(10.)])
        .collect();
    let law: Vec<[f64; 2]> = dijkstra(run)
        .iter()
        .enumerate()
        .map(|(v, d)| [(v + 1) as f64, d.min(10.)])
        .collect();
    Plot {
        x: Axis::new("vertex", 0.5, VERTICES as f64 + 0.5),
        y: Axis::new("distance", 0., 6.),
        series: vec![
            Series::measured("rounds", Trace::Dots, measured, ink::GOLD),
            Series::theory("nearest first", Trace::Dots, law),
        ],
    }
}

fn shortest_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let spots: Vec<_> = DISTANCES
        .iter()
        .enumerate()
        .map(|(v, n)| {
            let p = vertex(v);
            Letter::<Pure>::new(n).at([p[0] + 0.07, p[1]])
        })
        .collect();
    algebra::places(run, &spots)
}

pub static SHORTEST_SPEC: Spec = Spec::new(
    shortest_form,
    shortest_rows,
    shortest_draw,
    shortest_plot,
    shortest_places,
);

pub const SHORTEST_PATH: Lens = Lens {
    params: SHORTEST_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("shortest-path", |_| formed(&SHORTEST_SPEC, SHORTEST_PARAMS))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The edges slider counts edges, as its siblings' do: a count, not a pure number.
    #[test]
    fn the_edges_slider_counts_edges() {
        let p = SHORTEST_PARAMS.first().map(|p| p.measure());
        assert_eq!(p, Some(crate::units::measure::<Edges>()));
    }

    /// With no edge laid no path leaves the first vertex: no distance is shown, and the count
    /// of vertices no path reaches is three, as Dijkstra's says.
    #[test]
    fn an_unreachable_vertex_shows_no_distance() {
        let mut m = formed(&SHORTEST_SPEC, SHORTEST_PARAMS);
        m.set(&[0., 1.6]);
        m.step(crate::dt!(1. / 60.));
        let rows = m.observables();
        assert!(
            rows.iter().all(|o| !DISTANCES.contains(&o.name())),
            "{rows:?}"
        );
        let count = rows.iter().find(|o| o.name() == "vertices no path reaches");
        assert!(
            count.is_some_and(|o| o.value() == 3. && o.predicted() == Some(3.)),
            "{count:?}"
        );
    }
}
