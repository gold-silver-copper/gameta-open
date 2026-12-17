use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::math::algebra::summed;
use crate::math::linear::toward;
use crate::math::pure;
use crate::math::trigonometry::cosine;
use crate::math::vector_calculus::marked_as_one;
use crate::units::count::Terms;
use crate::units::{Dimension, Pure, Unit};
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};
use std::f64::consts::{PI, TAU};

/// How many vectors are added: the terms of the sum.
const VECTORS: Slider<Terms> = Slider::new(0, Range::new("vectors", 2., 12., 6.).whole().sym("n"));

pub const VSUM_PARAMS: &[Param] = &[VECTORS.param];

const THETA_K: Letter<Pure> = Letter::new("θ(k)");
const A_K: Letter<Pure> = Letter::new("a(k)");
const X_K: Letter<Pure> = Letter::new("x(k)");
const Y_K: Letter<Pure> = Letter::new("y(k)");

const N: Letter<Terms> = Letter::new("n");
const XS: Letter<Pure> = Letter::new("X");
const YS: Letter<Pure> = Letter::new("Y");

/// The k-th turning vector as a form, i = k − 1: its rate f(k) = 0.05 + 0.07·i·cos(π·i) (every
/// other one turning back), its length a(k) = 0.7 + 0.2·cos(2.6·i), its start φ(k) = 1.3·i (the
/// cosines by the cosine's own law); its tip (a(k)·cos θ(k), a(k)·sin θ(k)), by the vector's
/// own law. The sums of n tips (by the sum's own law) are where the last head ends, (X, Y).
pub fn vector_sum_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(VECTORS, N);
    let k = b.index();
    let one = b.number(1.);
    let i = k - one;
    let pi = b.constant::<Pure>(PI, "π");
    let back = cosine(&b, pi * i);
    let fk = b.name::<Pure>(b.number(0.05) + b.mul3(b.number(0.07), i, back), "f(k)");
    let wave = cosine(&b, b.number(2.6) * i);
    // The rule's two cosines are one part.
    b.join(wave, back);
    let ak = b.named(b.number(0.7) + b.number(0.2) * wave, A_K);
    let pk = b.name::<Pure>(b.number(1.3) * i, "φ(k)");
    let tau = b.constant::<Pure>(TAU, "2π");
    let t = b.t();
    let th = b.named(b.mul3(tau, fk, t) + pk, THETA_K);
    let [xk, yk] = toward(&b, ak, th).xs;
    let xk = b.named(xk, X_K);
    let yk = b.named(yk, Y_K);
    let x = b.named(summed(&b, n, xk), XS);
    let y = b.named(summed(&b, n, yk), YS);
    // The adding itself, which the holder reads: one sum, its up taken away with its across.
    b.join(y, x);
    b.root(y);
    b.finish()
}

/// The vector sum's own law, as a part of another lens's form: `first` and the `rest` added
/// head to tail, component by component, marked there as this lens (its components taken
/// away together).
pub fn added<'b, T: Unit, D: Dimension, const K: usize>(
    b: &'b Build<T>,
    first: Vector<'b, D, K>,
    rest: &[Vector<'b, D, K>],
) -> Vector<'b, D, K> {
    b.entry("vector-sum", || {
        let sum = rest.iter().fold(first, |s, v| s + *v);
        // One card for the sum: its other components are taken away with the first.
        marked_as_one(b, &sum.xs, "the vectors added head to tail", "vector-sum");
        sum
    })
}

/// [`added`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let v = |x: f64, y: f64| Vector::new(&b, [b.number(x), b.number(y)]);
    added(&b, v(1., 2.), &[v(3., 4.)]);
    b.finish()
}

/// Each vector's tail and tip (across, up), head to tail from the origin.
fn vs_chain(run: &Run) -> Vec<([f64; 2], [f64; 2])> {
    let at = run.at_here(&[], [0.; 3]);
    let (Some(xk), Some(yk)) = (run.form.named("x(k)"), run.form.named("y(k)")) else {
        return Vec::new();
    };
    let n = run.get("n").round().max(0.) as usize;
    let mut from = [0.; 2];
    (1..=n)
        .map(|k| {
            let v = run.form.eval_term(&at, k);
            let g = |i: usize| v.get(i).copied().unwrap_or(0.);
            let to = [from[0] + g(xk), from[1] + g(yk)];
            let out = (from, to);
            from = to;
            out
        })
        .collect()
}

/// The law: the sum's across is the sum of the across of each turning vector (a cosine
/// each), and so for up, from the same rule for each vector's rate, length and start.
fn vs_law(run: &Run) -> [f64; 2] {
    let n = run.get_param(0).round().max(0.) as usize;
    let t = run.t();
    (0..n).fold([0.; 2], |s, i| {
        let i = i as f64;
        let a = 0.7 + 0.2 * (2.6 * i).cos();
        let f = 0.05 + 0.07 * i * (PI * i).cos();
        let th = TAU * f * t + 1.3 * i;
        [s[0] + a * th.cos(), s[1] + a * th.sin()]
    })
}

/// How many vectors are added.
fn vectors_row(run: &Run) -> Observable {
    let n = run.q(N).value().round().max(0.);
    Count::new("vectors", n as u64, "vectors").row()
}

/// The sums against the law: across a sum of the turning vectors' cosines, up of their
/// sines.
fn vs_rows(run: &Run) -> Vec<Observable> {
    let [ex, ey] = vs_law(run);
    vec![
        Row::new("sum, across", run.q(XS)).against(pure(ex)).row(),
        Row::new("sum, up", run.q(YS)).against(pure(ey)).row(),
    ]
}

/// The stage point of a point of the plane, fitted to the chain.
fn vs_to(chain: &[([f64; 2], [f64; 2])]) -> impl Fn([f64; 2]) -> [f32; 2] {
    let reach = chain
        .iter()
        .map(|p| p.1[0].abs().max(p.1[1].abs()))
        .fold(1e-9, f64::max);
    let k = 0.4 / reach;
    move |p: [f64; 2]| [(0.8 + p[0] * k) as f32, (0.5 - p[1] * k) as f32]
}

fn vs_draw(run: &Run, stage: &mut Stage) {
    let chain = vs_chain(run);
    let to = vs_to(&chain);
    stage.line([0.1, 0.5], [1.5, 0.5], 0.001, ink::WALL, 0.7, 0.);
    stage.line([0.8, 0.05], [0.8, 0.95], 0.001, ink::WALL, 0.7, 0.);
    let n = chain.len().max(1);
    for (i, (a, b)) in chain.iter().enumerate() {
        let c = ink::mix(ink::VIOLET, ink::COOL, i as f32 / n as f32);
        stage.arrow(to(*a), to(*b), 0.0028, c, 0.9, 0.4);
    }
    let s = [run.get("X"), run.get("Y")];
    stage.arrow(to([0.; 2]), to(s), 0.0045, ink::GOLD, 1., 1.2);
    stage.tag(
        [0.1, 0.07],
        format!("{} vectors, head to tail", chain.len()),
        ink::INK,
        Anchor::Start,
    );
}

fn vs_plot(run: &Run) -> Plot {
    sum_plot(run, Some(vs_law(run)))
}

/// Each vector's across and up, and the sum's, beside what is expected of the sum.
fn sum_plot(run: &Run, expected: Option<[f64; 2]>) -> Plot {
    let unit = run
        .form
        .named("X")
        .and_then(|i| run.form.nodes.get(i))
        .map_or(crate::units::Measure::PURE, |n| n.unit);
    let each: Vec<[f64; 2]> = vs_chain(run)
        .iter()
        .map(|(a, b)| [b[0] - a[0], b[1] - a[1]])
        .collect();
    let s = [run.get("X"), run.get("Y")];
    let reach = each
        .iter()
        .chain([&s])
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(1e-9, f64::max)
        * 1.2;
    let mut series = vec![
        Series::measured("each", Trace::Dots, each, ink::VIOLET),
        Series::measured("sum", Trace::Dots, vec![s], ink::GOLD),
    ];
    if let Some(e) = expected {
        series.push(Series::theory("expected", Trace::Rule, vec![e]));
        series.push(Series::theory("expected", Trace::Level, vec![e]));
    }
    Plot {
        x: Axis::new("across", -reach, reach).unit(unit),
        y: Axis::new("up", -reach, reach).unit(unit),
        series,
    }
}

/// The first vector's rate, length and start at its tail, its across and up on it, the sums
/// at the last head.
fn vs_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let chain = vs_chain(run);
    let to = vs_to(&chain);
    let (a, b) = chain.first().copied().unwrap_or(([0.; 2], [0.; 2]));
    let (a, b) = (to(a), to(b));
    let s = to([run.get("X"), run.get("Y")]);
    algebra::places(
        run,
        &[
            THETA_K.at(a),
            A_K.at([(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]),
            X_K.at([b[0], a[1]]),
            Y_K.at(b),
            XS.at([s[0], 0.5]),
            YS.at(s),
        ],
    )
}

pub static VECTOR_SUM_SPEC: Spec = Spec::new(vector_sum_form, vs_rows, vs_draw, vs_plot, vs_places);

/// Vectors a lens gives, added head to tail: the k-th vector's across and up the given
/// numbers at 4 + 2(k − 1) and 5 + 2(k − 1), n the first; what the holder expects of the sum
/// at 1 and 2 when 3 is 1.
pub fn given_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.param_as(0, N);
    let xk = b.item(4, 2, X_K);
    let yk = b.item(5, 2, Y_K);
    let x = b.named(b.series(n, xk), XS);
    let y = b.named(b.series(n, yk), YS);
    // The adding itself, which the holder reads: taken away inside it, there is no sum.
    b.mark(x, "the arrows added head to tail", 0., None);
    b.join(y, x);
    b.root(y);
    b.finish()
}

/// What the holder expects of the sum, if it said.
fn given_expected(run: &Run) -> Option<[f64; 2]> {
    (run.get_param(3) == 1.).then(|| [run.get_param(1), run.get_param(2)])
}

/// The sums in the holder's unit, which the holder gives the form's nodes as it runs
/// ([`arrows`]).
fn given_rows(run: &Run) -> Vec<Observable> {
    let (x, y) = match given_expected(run) {
        Some([ex, ey]) => (
            run.row_against("sum, across", "X", ex),
            run.row_against("sum, up", "Y", ey),
        ),
        None => (run.row("sum, across", "X"), run.row("sum, up", "Y")),
    };
    vec![x, y, vectors_row(run)]
}

fn given_plot(run: &Run) -> Plot {
    sum_plot(run, given_expected(run))
}

/// The vectors a lens gives, summed.
pub static GIVEN_SPEC: Spec = Spec {
    fed: true,
    ..Spec::new(given_form, given_rows, vs_draw, given_plot, vs_places)
};

/// A sum of vectors a lens gives it, in the lens's unit (mathematics names none).
pub fn arrows(unit: crate::units::Measure) -> Algebra {
    let mut a = Algebra::new(&GIVEN_SPEC, &[]);
    for n in &mut a.run.form.nodes {
        if matches!(n.name, "x(k)" | "y(k)" | "X" | "Y") {
            n.unit = unit;
        }
    }
    a
}

/// What a lens holding a sum of vectors does with it.
pub trait Arrows {
    /// The vectors to add and the sum the law expects of them.
    fn show(&mut self, vectors: Vec<[f64; 2]>, expected: Option<[f64; 2]>);
    /// Head to tail: where the last head ends.
    fn sum(&self) -> [f64; 2];
    /// The vectors added.
    fn vectors(&self) -> Vec<[f64; 2]>;
    /// The sum the law expects, when the holder said.
    fn expected(&self) -> Option<[f64; 2]>;
}

impl Arrows for Algebra {
    fn show(&mut self, vectors: Vec<[f64; 2]>, expected: Option<[f64; 2]>) {
        let [ex, ey] = expected.unwrap_or([0.; 2]);
        let has = if expected.is_some() { 1. } else { 0. };
        let mut p = vec![vectors.len() as f64, ex, ey, has];
        p.extend(vectors.iter().flatten());
        self.set(&p);
    }
    fn sum(&self) -> [f64; 2] {
        [self.run.get("X"), self.run.get("Y")]
    }
    fn vectors(&self) -> Vec<[f64; 2]> {
        vs_chain(&self.run)
            .iter()
            .map(|(a, b)| [b[0] - a[0], b[1] - a[1]])
            .collect()
    }
    fn expected(&self) -> Option<[f64; 2]> {
        given_expected(&self.run)
    }
}

pub const VECTOR_SUM: crate::Lens = crate::Lens {
    params: VSUM_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("vector-sum", |_| {
        Box::new(Algebra::new(&VECTOR_SUM_SPEC, VSUM_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("vector-sum");

/// The vector sum's own law, as a law called: the arrows added head to tail, component by
/// component.
pub fn sum_of_arrows<const K: usize>(arrows: &[[f64; K]]) -> [f64; K] {
    LAW.gives(arrows.iter().fold([0.; K], |s, v| {
        std::array::from_fn(|i| s.get(i).copied().unwrap_or(0.) + v.get(i).copied().unwrap_or(0.))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_form_of_one_vector_summed_n_times_is_the_sum_of_n_turning_vectors() {
        let mut m = Algebra::new(&VECTOR_SUM_SPEC, VSUM_PARAMS);
        for n in [2., 7., 12.] {
            m.set(&[n]);
            for _ in 0..40 {
                m.step(crate::dt!(0.05));
                let [ex, ey] = vs_law(&m.run);
                assert!((m.run.get("X") - ex).abs() < 1e-9);
                assert!((m.run.get("Y") - ey).abs() < 1e-9);
                let end = vs_chain(&m.run).last().map_or([0.; 2], |p| p.1);
                assert!((end[0] - ex).abs() < 1e-9 && (end[1] - ey).abs() < 1e-9);
            }
            assert_eq!(vs_chain(&m.run).len(), n as usize);
        }
    }

    #[test]
    fn given_vectors_add_head_to_tail_and_keep_what_is_expected() {
        let unit = crate::units::Measure {
            symbol: "u",
            ..crate::units::Measure::PURE
        };
        let mut a = arrows(unit);
        let v = vec![[1., 2.], [-3., 0.5], [0.25, -4.]];
        a.show(v.clone(), Some([-1.75, -1.5]));
        assert_eq!(a.vectors(), v);
        assert!((a.sum()[0] + 1.75).abs() < 1e-12 && (a.sum()[1] + 1.5).abs() < 1e-12);
        let rows = a.observables();
        assert!(
            rows.iter()
                .take(2)
                .all(|o| o.measure().symbol == "u" && o.off().is_some_and(|d| d < 1e-9))
        );
        a.show(vec![[2., 0.]], None);
        assert_eq!((a.sum(), a.expected()), ([2., 0.], None));
    }
}
