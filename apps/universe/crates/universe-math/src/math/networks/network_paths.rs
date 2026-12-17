//! Walks on a network: the network's matrix times itself counts the walks of two steps between
//! each pair of vertices, times itself again those of three. A walk of two steps from a vertex
//! back home goes out along an edge and back, so there are as many as its degree.

use super::network::{EDGES, VERTICES, draw_edges, edges, network_matrix, vertex};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::counted;
use crate::math::linear::row_times;
use crate::math::number::formed;
use crate::units::Pure;
use crate::units::count::{Edges, Ways};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const EDGE_COUNT: Slider<Edges> = Slider::new(0, Range::new("edges", 0., 10., 9.).whole().sym("k"));

pub const PATHS_PARAMS: &[Param] = &[EDGE_COUNT.param];

/// The entries of vertex 1's rows of A² and A³, by the vertex each walk ends at.
const A2_ROW: [&str; VERTICES] = ["(A²)₁₁", "(A²)₁₂", "(A²)₁₃", "(A²)₁₄", "(A²)₁₅"];
const A3_ROW: [&str; VERTICES] = ["(A³)₁₁", "(A³)₁₂", "(A³)₁₃", "(A³)₁₄", "(A³)₁₅"];

/// Walks on a network as a form: the network's matrix A with the first k edges laid (the
/// network's own law), and vertex 1's rows of A² = A·A and A³ = A²·A, its row carried by A
/// once and again (the matrix product's own law, one part).
pub fn paths_form() -> Form {
    let b = Build::<Pure>::new();
    let k = b.slider(EDGE_COUNT, algebra::Letter::new("k"));
    let a = network_matrix(&b, k);
    let [first, ..] = a.rows;
    let a2 = row_times(&b, first, a.rows);
    let a3 = row_times(&b, a2, a.rows);
    b.join(a3[0], a2[0]);
    for (row, names) in [(a2, A2_ROW), (a3, A3_ROW)] {
        for (n, name) in row.into_iter().zip(names) {
            b.name::<Pure>(n, name);
        }
    }
    // The cards of the walks home and of the first walk of three; the rest read as rows.
    for (row, keep) in [(a2, 0), (a3, 1)] {
        for (j, n) in row.into_iter().enumerate() {
            if j != keep {
                b.hush(n);
            }
        }
    }
    b.root(a2[0]);
    b.finish()
}

/// Whether vertices `i` and `j` are joined by a laid edge.
fn joined(run: &Run, i: usize, j: usize) -> bool {
    EDGES
        .iter()
        .take(edges(run))
        .any(|&(a, b)| (a, b) == (i, j) || (b, a) == (i, j))
}

/// The walks of `steps` steps from `from` to `to`, counted one walk at a time, apart from the
/// matrix.
fn walks(run: &Run, from: usize, to: usize, steps: usize) -> f64 {
    if steps == 0 {
        return if from == to { 1. } else { 0. };
    }
    (0..VERTICES)
        .filter(|&v| joined(run, from, v))
        .map(|v| walks(run, v, to, steps - 1))
        .sum()
}

/// What each entry counts, as its row says it.
const A2_SAYS: [&str; VERTICES] = [
    "(A²)₁₁, two steps out and home",
    "(A²)₁₂, two steps from 1 to 2",
    "(A²)₁₃, two steps from 1 to 3",
    "(A²)₁₄, two steps from 1 to 4",
    "(A²)₁₅, two steps from 1 to 5",
];
const A3_SAYS: [&str; VERTICES] = [
    "(A³)₁₁, three steps out and home",
    "(A³)₁₂, three steps from 1 to 2",
    "(A³)₁₃, three steps from 1 to 3",
    "(A³)₁₄, three steps from 1 to 4",
    "(A³)₁₅, three steps from 1 to 5",
];

fn paths_rows(run: &Run) -> Vec<Observable> {
    [(A2_ROW, A2_SAYS, 2), (A3_ROW, A3_SAYS, 3)]
        .into_iter()
        .flat_map(|(names, says, steps)| {
            names
                .into_iter()
                .zip(says)
                .enumerate()
                .map(move |(j, (n, say))| {
                    Row::new(say, counted::<Ways>(run.get(n)))
                        .against(counted(walks(run, 0, j, steps)))
                        .row()
                })
        })
        .collect()
}

fn paths_draw(run: &Run, stage: &mut Stage) {
    draw_edges(run, stage, ink::GOLD);
    for v in 0..VERTICES {
        let color = if v == 0 { ink::HOT } else { ink::VIOLET };
        stage.disc(vertex(v), 0.02, color, 1., 0.6);
        let p = vertex(v);
        stage.tag(
            [p[0], p[1] - 0.04],
            format!("{}", v + 1),
            ink::INK,
            Anchor::Middle,
        );
    }
}

fn paths_plot(run: &Run) -> Plot {
    let measured: Vec<[f64; 2]> = (1..=4).map(|s| [s as f64, walks(run, 0, 0, s)]).collect();
    Plot {
        x: Axis::new("steps", 0.5, 4.5),
        y: Axis::new(
            "walks home",
            0.,
            measured.iter().map(|p| p[1]).fold(1., f64::max),
        ),
        series: vec![Series::theory(
            "walks home from vertex 1",
            Trace::Dots,
            measured,
        )],
    }
}

fn paths_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            Letter::<Pure>::new(A2_ROW[0]).at([1.3, 0.2]),
            Letter::<Pure>::new(A3_ROW[1]).at([1.3, 0.4]),
        ],
    )
}

pub static PATHS_SPEC: Spec =
    Spec::new(paths_form, paths_rows, paths_draw, paths_plot, paths_places);

pub const NETWORK_PATHS: Lens = Lens {
    params: PATHS_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("network-paths", |_| formed(&PATHS_SPEC, PATHS_PARAMS))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The edges slider counts edges, as the network's does: a count, not a pure number.
    #[test]
    fn the_edges_slider_counts_edges() {
        let p = PATHS_PARAMS.first().map(|p| p.measure());
        assert_eq!(p, Some(crate::units::measure::<Edges>()));
    }
}
