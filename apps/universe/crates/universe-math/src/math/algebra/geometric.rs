use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::math::algebra::spread_out;
use crate::math::number::{given, to_the};
use crate::units::count::Terms;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    curve, ink,
};

/// The sliders: the ratio, and the first term.
const RATIO: Slider<Pure> = Slider::new(0, Range::new("ratio", 0.5, 2., 1.4).sym("r"));
const FIRST: Slider<Pure> = Slider::new(1, Range::new("first term", 1., 10., 2.).sym("a_1"));

pub const GEO_PARAMS: &[Param] = &[RATIO.param, FIRST.param];

/// The letters of the form.
const R: Letter<Pure> = Letter::new("r");
const A1: Letter<Pure> = Letter::new("a₁");
const N: Letter<Pure> = Letter::new("n");
const XN: Letter<Pure> = Letter::new("x(n)");
const NEXT: Letter<Pure> = Letter::new("x(n+1)");
const XJ: Letter<Pure> = Letter::new("x(j)");
const XK: Letter<Pure> = Letter::new("x(k)");
const S: Letter<Pure> = Letter::new("S");
const TN: Letter<Pure> = Letter::new("T(n)");
const T: Letter<Pure> = Letter::new("1 + r + … + rⁿ");
const X: Letter<Pure> = Letter::new("x");
const POWERED: Letter<Pure> = Letter::new("a₁·rⁿ");

/// The sequence as a form: one step x(n+1) = r·x(n), taken n times from a₁ (n a number the run
/// moves on, two steps a second), the k-th term the step taken k − 1 times; a₁ times r to the
/// n (the power's own law), where the steps reach; and the sum S of the first n + 1 terms,
/// a₁ + a₁·(r + … + rⁿ) multiplied out (the expressions' own law), 1 + r + … + rⁿ by its own
/// steps, T(n+1) = 1 + r·T(n) from 1.
pub fn geometric_form() -> Form {
    let f = Build::<Pure>::new();
    let r = f.slider(RATIO, R);
    let a = f.slider(FIRST, A1);
    let n = f.constant_as(0., N);
    let (next, x) = steps(&f, a, r, n, XN);
    f.named(next, NEXT);
    let one = f.number(1.);
    let back = f.index() - one;
    let (_, xk) = steps(&f, a, r, back, XJ);
    f.named(xk, XK);
    let tn = f.prev(TN);
    let t = f.named(f.iterate(n, one + r * tn, one), T);
    f.named(spread_out(&f, a, one, t - one), S);
    f.named(a * to_the(&f, r, n), POWERED);
    let x = f.named(x, X);
    f.root(x);
    f.finish()
}

/// x(n+1) = `r`·x(n), taken `n` times from `first`, each step's x read as `step`: the step
/// and where it ends.
fn steps<'b, T: Unit>(
    f: &'b Build<T>,
    first: N<'b, One>,
    r: N<'b, One>,
    n: N<'b, One>,
    step: Letter<Pure>,
) -> (N<'b, One>, N<'b, One>) {
    let xn = f.prev(step);
    let next = r * xn;
    (next, f.iterate(n, next, first))
}

/// The geometric sequence's own law, as a part of another lens's form: the term `n` steps
/// (n whole) from `first`, each step times `ratio`, by its own steps, marked there as this
/// lens (taken away, it is 0).
pub fn term<'b, T: Unit>(
    f: &'b Build<T>,
    first: N<'b, One>,
    ratio: N<'b, One>,
    n: N<'b, One>,
) -> N<'b, One> {
    f.part("geometric", "times the ratio, n times", 0., || {
        steps(f, first, ratio, n, Letter::new("x(n)")).1
    })
}

/// [`term`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    term(&f, f.number(2.), f.number(1.5), f.number(3.));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("geometric");

/// The geometric sequence's own law, as a law called: the term `n` steps from `first`, each
/// step times `r`.
pub fn term_of(first: f64, r: f64, n: u32) -> f64 {
    LAW.gives((0..n).fold(first, |x, _| r * x))
}

/// Terms a second, and the most terms before it starts again.
const PACE: f64 = 2.;
const MOST: f64 = 16.;

/// The steps taken so far, from the time; from the first term again after the most.
fn geo_after(run: &mut Run) {
    if (run.t() * PACE).floor() >= MOST {
        run.restart();
    }
    run.set_const("n", (run.t() * PACE).floor());
    keep_terms(run);
}

/// What the terms are read from: the ratio, the first term, n, and which parts are there.
fn terms_key(run: &Run) -> [[f64; 2]; 2] {
    let parts = run.parts_mask();
    [[run.get_param(0), run.get_param(1)], [run.get("n"), parts]]
}

/// The terms kept in the run's log while what they are read from is unchanged (a lens holding
/// the sequence may run it to thousands of terms, each read through the form).
fn keep_terms(run: &mut Run) {
    let key = terms_key(run);
    if run.log.get(..2) == Some(&key[..]) {
        return;
    }
    let terms = read_terms(run);
    run.log = key
        .into_iter()
        .chain(terms.into_iter().map(|t| [t, 0.]))
        .collect();
}

/// The first term times the ratio to the n, and the sum of the first n + 1 terms.
fn geo_law(run: &Run) -> (f64, f64) {
    let (r, a, n) = (run.get_param(0), run.get_param(1), run.get("n"));
    let sum = if (r - 1.).abs() < 1e-12 {
        a * (n + 1.)
    } else {
        a * (r.powf(n + 1.) - 1.) / (r - 1.)
    };
    (a * r.powf(n), sum)
}

/// Each term so far, from the first: as kept, or read again.
fn geo_terms(run: &Run) -> Vec<f64> {
    match run.log.split_at_checked(2) {
        Some((key, terms)) if key == terms_key(run) => terms.iter().map(|p| p[0]).collect(),
        _ => read_terms(run),
    }
}

/// Each term so far, from the first, as the form makes it.
fn read_terms(run: &Run) -> Vec<f64> {
    let at = run.at_here(&[], [0.; 3]);
    let Some(xk) = run.form.named("x(k)") else {
        return Vec::new();
    };
    let n = run.get("n").round().max(0.) as usize;
    run.form.terms_of(xk, &at, 1..=n + 1)
}

/// The last term the steps reach against a₁·rⁿ, and their sum against a₁(rⁿ⁺¹ − 1)/(r − 1).
fn geo_rows(run: &Run) -> Vec<Observable> {
    let (last, sum) = geo_law(run);
    let n = run.q(N).value();
    let mut out = vec![
        Row::new("the last term", run.q(X))
            .against(given(last))
            .row(),
        Row::new("terms", given::<Terms>(n + 1.)).row(),
        Row::new("their sum", run.q(S)).against(given(sum)).row(),
        Row::new("a₁ times r to the n", run.q(POWERED))
            .against(given(last))
            .row(),
    ];
    let before = run.q(XN).value();
    if n >= 1. && before.abs() > 1e-300 {
        out.push(
            Row::new(
                "last over the one before",
                (run.q(NEXT) / run.q(XN)).to::<Pure>(),
            )
            .row(),
        );
    }
    out
}

/// Each bar's foot and top on the stage, and the scale's top value.
fn geo_bars(run: &Run) -> Vec<([f32; 2], [f32; 2])> {
    let terms = geo_terms(run);
    let (r, a) = (run.get_param(0), run.get_param(1));
    let top = (a * r.powf(MOST - 1.))
        .max(a)
        .max(terms.iter().copied().fold(0., f64::max))
        .max(1e-300);
    let w = 1.2 / (terms.len() as f64).max(MOST) as f32;
    terms
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let x = 0.2 + i as f32 * w;
            let h = 0.62 * (*t / top) as f32;
            ([x + w * 0.12, 0.84 - h], [x + w * 0.84, 0.84])
        })
        .collect()
}

fn geo_draw(run: &Run, stage: &mut Stage) {
    let bars = geo_bars(run);
    for (i, (a, b)) in bars.iter().enumerate() {
        let newest = i + 1 == bars.len();
        stage.rect(
            *a,
            *b,
            0.004,
            ink::VIOLET,
            if newest { 1. } else { 0.7 },
            if newest { 0.9 } else { 0.2 },
        );
    }
    stage.line([0.2, 0.84], [1.4, 0.84], 0.002, ink::WALL, 1., 0.);
    stage.tag(
        [0.2, 0.14],
        format!("each term the last times {}", crate::short(run.get("r"))),
        ink::MUTED,
        Anchor::Start,
    );
}

fn geo_plot(run: &Run) -> Plot {
    let pts: Vec<[f64; 2]> = geo_terms(run)
        .iter()
        .enumerate()
        .map(|(i, t)| [i as f64 + 1., *t])
        .collect();
    let (r, a) = (run.get_param(0), run.get_param(1));
    let most = (pts.len() as f64).max(MOST);
    let law = curve(1., most, 60, move |n| a * r.powf(n - 1.));
    Plot {
        x: Axis::new("term", 0., most + 0.5),
        y: Axis::fit("value", law.iter().chain(&pts).map(|p| p[1])),
        series: vec![
            Series::measured("terms", Trace::Dots, pts, ink::VIOLET),
            Series::theory("first term times ratio to the n − 1", Trace::Line, law),
        ],
    }
}

/// The step between the last two bars, the term it read and the one it made on their tops,
/// the k-th term at the first bar, the sum at the end of the row.
fn geo_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let bars = geo_bars(run);
    let top = |(a, b): &([f32; 2], [f32; 2])| [(a[0] + b[0]) / 2., a[1]];
    let len = bars.len();
    let last = bars.last().map_or([0.8, 0.84], top);
    let before = bars.get(len.wrapping_sub(2)).map(top);
    let first = bars.first().map_or([0.2, 0.84], top);
    let mut spots = vec![
        NEXT.at(last),
        X.at([last[0], (last[1] + 0.84) / 2.]),
        XK.at([first[0], (first[1] + 0.84) / 2.]),
        S.at([1.4, 0.84]),
    ];
    if let Some(p) = before {
        spots.extend([
            XN.at(p),
            R.at([(p[0] + last[0]) / 2., (p[1] + last[1]) / 2.]),
        ]);
    }
    algebra::places(run, &spots)
}

pub static GEOMETRIC_SPEC: Spec = Spec {
    after: Some(geo_after),
    ..Spec::new(geometric_form, geo_rows, geo_draw, geo_plot, geo_places)
};

/// The sequence as a lens that holds it keeps it: no clock of its own, its holder moves it
/// on a term at a time.
pub static HELD_SPEC: Spec = Spec {
    after: Some(keep_terms),
    ..Spec::new(geometric_form, geo_rows, geo_draw, geo_plot, geo_places)
};

/// A sequence a lens holds, from `first`, each term the last times `ratio`.
pub fn sequence(first: f64, ratio: f64) -> Algebra {
    let mut a = Algebra::new(&HELD_SPEC, GEO_PARAMS);
    a.set(&[ratio, first]);
    a
}

/// The held sequence with its first `n` + 1 terms.
pub fn set_steps(a: &mut Algebra, n: f64) {
    a.run.set_const("n", n.max(0.));
    keep_terms(&mut a.run);
}

/// What a lens holding a sequence does with it.
pub trait Sequence {
    /// One more term; the newest.
    fn grow(&mut self) -> f64;
    /// Back to the first term.
    fn restart(&mut self);
    /// The newest term.
    fn last(&self) -> f64;
    /// The law: the n-th term (counting from one), a₁ r^(n − 1).
    fn law(&self, n: usize) -> f64;
    /// The law's sum of the first n terms.
    fn law_sum(&self, n: usize) -> f64;
}

impl Sequence for Algebra {
    fn grow(&mut self) -> f64 {
        let n = self.run.get("n");
        set_steps(self, n + 1.);
        self.run.get("x")
    }
    fn restart(&mut self) {
        set_steps(self, 0.);
    }
    fn last(&self) -> f64 {
        self.run.get("x")
    }
    fn law(&self, n: usize) -> f64 {
        let (r, first) = (self.run.get_param(0), self.run.get_param(1));
        first * r.powi(n as i32 - 1)
    }
    fn law_sum(&self, n: usize) -> f64 {
        let (r, first) = (self.run.get_param(0), self.run.get_param(1));
        if (r - 1.).abs() < 1e-12 {
            first * n as f64
        } else {
            first * (r.powi(n as i32) - 1.) / (r - 1.)
        }
    }
}

pub const GEOMETRIC: Lens = Lens {
    formula: Some("geometric-sequence"),
    params: GEO_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the first term"),
    ..crate::math::spine::lens_of("geometric", |_| {
        Box::new(Algebra::new(&GEOMETRIC_SPEC, GEO_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_step_taken_n_times_is_the_closed_form_and_the_ratio_matters() {
        let mut m = Algebra::new(&GEOMETRIC_SPEC, GEO_PARAMS);
        m.set(&[1.5, 3.]);
        for _ in 0..70 {
            m.step(crate::dt!(0.05));
            let (last, sum) = geo_law(&m.run);
            assert!((m.run.get("x") / last - 1.).abs() < 1e-12);
            assert!((m.run.get("S") / sum - 1.).abs() < 1e-12);
            if m.run.get("n") >= 1. {
                assert!((m.run.get("x(n+1)") / m.run.get("x(n)") - 1.5).abs() < 1e-12);
            }
        }
        assert!(m.run.get("n") >= 5.);
        // Without multiplying out, the sum is nothing.
        m.switch(0, false);
        for _ in 0..24 {
            m.step(crate::dt!(0.05));
        }
        assert!(m.run.get("n") >= 2.);
        assert_eq!(m.run.get("S"), 0.);
    }

    #[test]
    fn a_held_sequence_moves_only_when_its_holder_grows_it() {
        let mut g = sequence(3., 1.5);
        g.step(crate::dt!(5.));
        assert_eq!(g.run.get("n"), 0.);
        for _ in 0..9 {
            g.grow();
        }
        assert!((g.last() / Sequence::law(&g, 10) - 1.).abs() < 1e-12);
        assert!((g.run.get("S") / g.law_sum(10) - 1.).abs() < 1e-12);
        Sequence::restart(&mut g);
        assert_eq!(g.last(), 3.);
    }
}
