//! A network: five vertices round a ring and the edges between them, the first k of the ten a
//! complete network has. Its matrix holds a 1 where two vertices meet; acting on all ones it
//! gives each vertex's degree, and the degrees add up to twice the edges, each edge counted at
//! both its ends.

use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::counted;
use crate::math::linear::acting;
use crate::math::number::{count_of, formed};
use crate::units::count::{EdgeEnds, Edges};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Rgb, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

/// The vertices.
pub const VERTICES: usize = 5;

/// The ten edges of the complete network on five vertices, in the order they are laid: the ring
/// first, then the chords.
pub const EDGES: [(usize, usize); 10] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (4, 0),
    (0, 2),
    (1, 3),
    (2, 4),
    (3, 0),
    (4, 1),
];

const EDGE_COUNT: Slider<Edges> = Slider::new(0, Range::new("edges", 0., 10., 6.).whole().sym("E"));

pub const NETWORK_PARAMS: &[Param] = &[EDGE_COUNT.param];

/// The network's matrix with the first `k` edges laid: a 1 where vertices i and j meet, 0
/// elsewhere (an edge e is laid while e < k). The network's lens and its entry both compute
/// through it.
fn laid<'b, T: Unit>(b: &'b Build<T>, k: N<'b, One>) -> Matrix<'b, One, VERTICES, VERTICES> {
    let zero = b.zero::<One>();
    let mut rows = [[zero; VERTICES]; VERTICES];
    for (e, (i, j)) in EDGES.iter().enumerate() {
        let on = b.less(b.number(e as f64), k);
        if let Some(cell) = rows.get_mut(*i).and_then(|r| r.get_mut(*j)) {
            *cell = on;
        }
        if let Some(cell) = rows.get_mut(*j).and_then(|r| r.get_mut(*i)) {
            *cell = on;
        }
    }
    Matrix::new(b, rows)
}

/// The network's own law, as a part of another lens's form: the matrix of the network of five
/// vertices with the first `k` of its ten edges laid, marked there as this lens: every edge's
/// cell, taken away together (the whole network; a cell whose edge is not laid, 0, is asked
/// wrong as a number not 0, so a row reads it).
pub fn network_matrix<'b, T: Unit>(
    b: &'b Build<T>,
    k: N<'b, One>,
) -> Matrix<'b, One, VERTICES, VERTICES> {
    let rows = b.entry("network", || {
        let m = laid(b, k);
        // The cells off the diagonal (the diagonal is no edge: 0 always); each edge stands in
        // two cells, one node: each joined once.
        let mut cells = m
            .rows
            .iter()
            .enumerate()
            .flat_map(|(i, r)| r.iter().enumerate().filter(move |(j, _)| *j != i))
            .map(|(_, c)| *c);
        if let Some(first) = cells.next() {
            b.mark(first, "the network's matrix", 0., Some("network"));
            let mut seen = vec![first.id];
            for c in cells {
                if !seen.contains(&c.id) {
                    seen.push(c.id);
                    b.join(c, first);
                    b.hush(c);
                }
            }
        }
        m.rows
    });
    Matrix::new(b, rows)
}

/// [`network_matrix`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    network_matrix(&b, b.number(6.));
    b.finish()
}

/// The names of the degrees' cards.
const DEGREES: [&str; VERTICES] = ["deg 1", "deg 2", "deg 3", "deg 4", "deg 5"];
const DEGREES_ADDED: Letter<Pure> = Letter::new("degrees added");
const EDGES_COUNTED: Letter<Pure> = Letter::new("edges, counted");

/// A network as a form: the first k edges laid, its matrix, each vertex's degree as the matrix
/// acting on all ones (the matrix's own law), the degrees added, and the edges counted one at
/// a time (counting's own law).
pub fn network_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(EDGE_COUNT, algebra::Letter::new("E"));
    let m = laid(&b, k);
    let ones = Vector::new(&b, [b.number(1.); VERTICES]);
    let degrees = acting(&b, m, ones);
    for (d, name) in degrees.xs.iter().zip(DEGREES) {
        b.name::<Pure>(*d, name);
    }
    let total = b.named(b.sum(&degrees.xs), DEGREES_ADDED);
    b.named(count_of(&b, k), EDGES_COUNTED);
    b.root(total);
    b.finish()
}

/// The edges laid, from the slider.
pub(super) fn edges(run: &Run) -> usize {
    (run.get_param(0).round().max(0.) as usize).min(EDGES.len())
}

/// Each vertex's degree apart from the form: the edges laid that end at it.
pub(super) fn degrees(run: &Run) -> [f64; VERTICES] {
    let laid = || EDGES.iter().take(edges(run));
    std::array::from_fn(|v| laid().filter(|(i, j)| *i == v || *j == v).count() as f64)
}

fn network_rows(run: &Run) -> Vec<Observable> {
    let k = edges(run) as f64;
    let law = degrees(run);
    let mut out = vec![
        // A degree counts the edges' ends at a vertex; each edge has two.
        Row::new(
            "degrees added",
            counted::<EdgeEnds>(run.get(DEGREES_ADDED.name)),
        )
        .against(counted(2. * k))
        .row(),
        Row::new(
            "edges, counted one at a time",
            counted::<Edges>(run.get(EDGES_COUNTED.name)),
        )
        .against(counted(run.get(DEGREES_ADDED.name) / 2.))
        .row(),
    ];
    // Each vertex's degree, the matrix acting on all ones, against the edges laid that end
    // at it.
    out.extend(
        DEGREES
            .iter()
            .zip(DEGREE_ROWS)
            .zip(law)
            .map(|((d, name), l)| {
                Row::new(name, counted::<EdgeEnds>(run.get(d)))
                    .against(counted(l))
                    .row()
            }),
    );
    out
}

/// The degrees' rows.
const DEGREE_ROWS: [&str; VERTICES] = [
    "degree of vertex 1",
    "degree of vertex 2",
    "degree of vertex 3",
    "degree of vertex 4",
    "degree of vertex 5",
];

/// Where vertex `v` stands on the stage: round a ring.
pub(super) fn vertex(v: usize) -> [f32; 2] {
    let a = TAU * v as f64 / VERTICES as f64 - TAU / 4.;
    [
        (0.75 + 0.32 * a.cos()) as f32,
        (0.5 + 0.32 * a.sin()) as f32,
    ]
}

/// The ten edges, those laid in `laid` and the rest faint: none laid while the network's
/// matrix is taken away.
pub(super) fn draw_edges(run: &Run, stage: &mut Stage, laid: Rgb) {
    let taken = run.form.parts().into_iter().any(|i| {
        !run.present(i)
            && run
                .form
                .nodes
                .get(i)
                .and_then(|n| n.part)
                .is_some_and(|p| p.lens == Some("network"))
    });
    let k = if taken { 0 } else { edges(run) };
    for (e, (i, j)) in EDGES.iter().enumerate() {
        let (alpha, color) = if e < k {
            (0.95, laid)
        } else {
            (0.15, ink::DIM)
        };
        stage.line(vertex(*i), vertex(*j), 0.003, color, alpha, 0.3);
    }
}

fn network_draw(run: &Run, stage: &mut Stage) {
    draw_edges(run, stage, ink::GOLD);
    for v in 0..VERTICES {
        stage.disc(vertex(v), 0.02, ink::VIOLET, 1., 0.6);
        let d = run.get(DEGREES.get(v).copied().unwrap_or(""));
        let p = vertex(v);
        stage.tag(
            [p[0], p[1] - 0.04],
            format!("{}", d.round() as i64),
            ink::INK,
            Anchor::Middle,
        );
    }
}

fn network_plot(run: &Run) -> Plot {
    let pts: Vec<[f64; 2]> = DEGREES
        .iter()
        .enumerate()
        .map(|(v, n)| [(v + 1) as f64, run.get(n)])
        .collect();
    let law: Vec<[f64; 2]> = degrees(run)
        .iter()
        .enumerate()
        .map(|(v, d)| [(v + 1) as f64, *d])
        .collect();
    Plot {
        x: Axis::new("vertex", 0.5, VERTICES as f64 + 0.5),
        y: Axis::new("degree", 0., VERTICES as f64),
        series: vec![
            Series::measured("degree", Trace::Dots, pts, ink::GOLD),
            Series::theory("edges ending there", Trace::Dots, law),
        ],
    }
}

fn network_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let degrees = DEGREES.iter().enumerate().map(|(v, n)| {
        let p = vertex(v);
        Letter::<Pure>::new(n).at([p[0] + 0.06, p[1]])
    });
    let spots: Vec<_> = degrees
        .chain([DEGREES_ADDED.at([1.3, 0.2]), EDGES_COUNTED.at([1.3, 0.3])])
        .collect();
    algebra::places(run, &spots)
}

pub static NETWORK_SPEC: Spec = Spec::new(
    network_form,
    network_rows,
    network_draw,
    network_plot,
    network_places,
);

pub const NETWORK: Lens = Lens {
    formula: Some("handshaking"),
    params: NETWORK_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("network", |_| formed(&NETWORK_SPEC, NETWORK_PARAMS))
};

#[cfg(test)]
mod tests {
    use super::super::network_paths::{PATHS_PARAMS, PATHS_SPEC};
    use super::super::network_walk::{WALK_PARAMS, WALK_SPEC};
    use super::super::shortest_path::{SHORTEST_PARAMS, SHORTEST_SPEC};
    use super::*;
    use crate::Model;
    use crate::algebra::Algebra;

    /// "The network's matrix" taken away is the whole network taken away: in every lens that
    /// calls it, each edge's cell is marked as the network (one part, one switch) and, with
    /// every edge laid and the switch off, every cell is 0.
    #[test]
    fn taking_the_networks_matrix_away_empties_every_edge() {
        for (spec, params) in [
            (&PATHS_SPEC, PATHS_PARAMS),
            (&SHORTEST_SPEC, SHORTEST_PARAMS),
            (&WALK_SPEC, WALK_PARAMS),
        ] {
            let mut m = Algebra::seeded(spec, params, 1);
            let mut v: Vec<f64> = params.iter().map(|p| p.start()).collect();
            if let Some(e) = v.first_mut() {
                *e = EDGES.len() as f64;
            }
            m.set(&v);
            let form = m.run.form.clone();
            let cells: Vec<usize> = (0..form.nodes.len())
                .filter(|&i| {
                    form.nodes
                        .get(i)
                        .and_then(|n| n.part)
                        .is_some_and(|p| p.lens == Some("network"))
                })
                .collect();
            assert_eq!(cells.len(), EDGES.len());
            let at = form.parts().iter().position(|i| cells.contains(i));
            let Some(at) = at else {
                panic!("no switch for the network")
            };
            m.step(crate::dt!(1. / 60.));
            assert!(cells.iter().all(|&i| m.run.value(i) == 1.));
            m.switch(at, false);
            m.step(crate::dt!(1. / 60.));
            let left: Vec<f64> = cells.iter().map(|&i| m.run.value(i)).collect();
            assert!(left.iter().all(|v| *v == 0.), "{left:?}");
            // And the picture lays none of them.
            let mut stage = Stage::default();
            draw_edges(&m.run, &mut stage, ink::GOLD);
            assert!(stage.sprites.iter().all(|s| s.color != ink::GOLD));
        }
    }
}
