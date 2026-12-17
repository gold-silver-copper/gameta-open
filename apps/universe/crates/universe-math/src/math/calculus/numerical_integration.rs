use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::{Frame, sample};
use crate::math::algebra::summed;
use crate::math::calculus::area_under;
use crate::math::number::{at_x, formed, squared};
use crate::math::pure;
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const UPPER_BOUND: Slider<Pure> = Slider::new(0, Range::new("upper bound", 0.5, 3., 1.).sym("b"));
const PAIRS_PIECES: Slider<Pure> = Slider::new(
    1,
    Range::new("pairs of pieces", 1., 12., 2.).whole().sym("m"),
);

pub(crate) const NUM_PARAMS: &[Param] = &[UPPER_BOUND.param, PAIRS_PIECES.param];

const TRAPEZOIDS: Letter<Pure> = Letter::new("trapezoids");
const SIMPSON: Letter<Pure> = Letter::new("Simpson");
const INNER_POINTS: Letter<Pure> = Letter::new("inner points");
const F_X: Letter<Pure> = Letter::new("f(x)");
const F_0: Letter<Pure> = Letter::new("f(0)");
const F_B: Letter<Pure> = Letter::new("f(b)");
const H: Letter<Pure> = Letter::new("h");

/// 1/(1 + x²) of the node `x`, x² by the power's own law (every use one part, joined to
/// `first` when there is one).
fn integrand<'b>(b: &'b Build<Pure>, x: N<'b, One>, first: Option<N<'b, One>>) -> N<'b, One> {
    let x2 = squared(b, x);
    if let Some(f) = first {
        b.join(x2, f);
    }
    b.hush(x2);
    b.number(1.) / (b.number(1.) + x2)
}

/// Trapezoids and Simpson's rule as a form: f(x) = 1/(1 + x²) from 0 to b cut into n = 2m
/// pieces of width h. The trapezoids add h·(f₀/2 + f₁ + … + fₙ₋₁ + fₙ/2); Simpson's rule
/// h/3·(f₀ + 4f₁ + 2f₂ + 4f₃ + … + fₙ), a parabola through each pair of pieces, each sum by
/// the sums' own law; and the area as the integral adds it up.
pub fn numerical_integration_form() -> Form {
    let f = Build::<Pure>::new();
    let b = f.slider(UPPER_BOUND, Letter::new("b"));
    let m = f.slider(PAIRS_PIECES, Letter::new("m"));
    let (one, two) = (f.number(1.), f.number(2.));
    let n = f.name::<Pure>(two * m, "n");
    let h = f.named(b / n, H);
    let x = f.name::<Pure>(f.axis::<Pure>(0), "x");
    let x2 = squared(&f, x);
    let fx = f.named(f.number(1.) / (f.number(1.) + x2), F_X);
    let first = Some(x2);
    // f(0) = 1/(1 + 0²) = 1: a power of 0 is 0 however wrong, so no law is run for it.
    let f0 = f.named(f.number(1.), F_0);
    f.hush(f0);
    let fb = f.named(integrand(&f, b, first), F_B);
    f.hush(fb);
    // The trapezoids' inner points x = k·h, k = 1 … n − 1.
    let fk = integrand(&f, f.index() * h, first);
    let inner = f.named(summed(&f, n - one, fk), INNER_POINTS);
    let heights = f.number(0.5) * (f0 + fb) + inner;
    let trap = f.named(h * heights, TRAPEZOIDS);
    // Simpson's odd points (2k − 1)·h, k = 1 … m, and even points 2k·h, k = 1 … m − 1.
    let f_odd = integrand(&f, (two * f.index() - one) * h, first);
    let odd = f.name::<Pure>(summed(&f, m, f_odd), "odd points");
    f.join(odd, inner);
    let f_even = integrand(&f, f.mul3(two, f.index(), h), first);
    let even = f.name::<Pure>(summed(&f, m - one, f_even), "even points");
    f.join(even, inner);
    let weighted = f.sum(&[f0, f.number(4.) * odd, two * even, fb]);
    f.named(h / f.number(3.) * weighted, SIMPSON);
    // The area itself, as the integral's own law adds it up.
    f.name::<Pure>(area_under(&f, fx, x, f.number(0.), b), "the area, added up");
    f.root(trap);
    f.finish()
}

/// The rules' sums for another n, from the form's own pieces: a copy at that n.
fn sums_at(run: &Run, n: f64) -> (f64, f64) {
    let mut r = run.clone();
    r.set(&[run.slider(UPPER_BOUND).value(), n / 2.]);
    (r.get("trapezoids"), r.get("Simpson"))
}

/// The area worked out apart: ∫₀ᵇ dx/(1 + x²) = arctan b.
pub(crate) fn area_law(b: f64) -> f64 {
    b.atan()
}

/// 1/(1 + x²), worked apart.
fn integrand_law(x: f64) -> f64 {
    1. / (1. + x * x)
}

/// The heights at the `n` pieces' ends k·h, k = 0 … n, each weighed by `weight(k)`, worked apart.
fn weighed(b: f64, n: f64, weight: impl Fn(usize, usize) -> f64) -> f64 {
    let n = n.round().max(1.) as usize;
    let h = b / n as f64;
    (0..=n)
        .map(|k| weight(k, n) * integrand_law(k as f64 * h))
        .sum()
}

/// The trapezoids' sum worked apart: h·(f₀/2 + f₁ + … + fₙ₋₁ + fₙ/2).
fn trap_sum_law(b: f64, n: f64) -> f64 {
    let ends = |k: usize, n: usize| if k == 0 || k == n { 0.5 } else { 1. };
    b / n.round().max(1.) * weighed(b, n, ends)
}

/// Simpson's sum worked apart: h/3·(f₀ + 4f₁ + 2f₂ + 4f₃ + … + fₙ).
fn simpson_sum_law(b: f64, n: f64) -> f64 {
    let weights = |k: usize, n: usize| match k {
        _ if k == 0 || k == n => 1.,
        _ if k % 2 == 1 => 4.,
        _ => 2.,
    };
    b / n.round().max(1.) / 3. * weighed(b, n, weights)
}

/// The trapezoids' error to its leading term, h²/12·(f′(b) − f′(0)), f′(x) = −2x/(1 + x²)².
pub(crate) fn trap_error_law(b: f64, n: f64) -> f64 {
    let h = b / n;
    h * h / 12. * (-2. * b / (1. + b * b).powi(2))
}

fn num_rows(run: &Run) -> Vec<Observable> {
    let b = run.slider(UPPER_BOUND).value();
    let (t, s) = (run.get("trapezoids"), run.get("Simpson"));
    let n = run.get("n");
    // Each rule against its own sum, worked apart: a rule misses the area by its error.
    let trap = trap_sum_law(b, n);
    // The area the rules miss, as the integral's own law adds it up.
    let area = run.get("the area, added up");
    vec![
        Row::new("trapezoids", pure(t)).against(pure(trap)).row(),
        Row::new("Simpson's rule", pure(s))
            .against(pure(simpson_sum_law(b, n)))
            .row(),
        Row::new("trapezoids' error", pure(t - area))
            .against(pure(trap - area_law(b)))
            .row(),
        Row::new("Simpson's error", pure(s - area))
            .against(pure(simpson_sum_law(b, n) - area_law(b)))
            .row(),
    ]
}

fn frame(run: &Run) -> Frame {
    Frame::new((0., run.slider(UPPER_BOUND).value()), (0., 1.08))
}

/// The integrand at `x`, from the form.
fn f_at(run: &Run, x: f64) -> f64 {
    at_x(run, "f(x)", x)
}

fn num_draw(run: &Run, stage: &mut Stage) {
    let b = run.slider(UPPER_BOUND).value();
    let n = run.get("n").round().max(2.) as usize;
    let h = run.get("h");
    let fr = frame(run);
    // Each trapezoid: its top a straight line between the curve's heights at its ends.
    let fy = |x: f64| f_at(run, x);
    for k in 0..n {
        let (x0, x1) = (k as f64 * h, (k + 1) as f64 * h);
        let (y0, y1) = (fy(x0), fy(x1));
        for j in 0..=6 {
            let x = x0 + (x1 - x0) * f64::from(j) / 6.;
            let y = y0 + (y1 - y0) * f64::from(j) / 6.;
            stage.line(fr.at([x, 0.]), fr.at([x, y]), 0.0015, ink::WARM, 0.25, 0.);
        }
        stage.path(
            &[
                fr.at([x0, 0.]),
                fr.at([x0, y0]),
                fr.at([x1, y1]),
                fr.at([x1, 0.]),
            ],
            0.002,
            ink::WARM,
            0.9,
            0.2,
        );
    }
    // Simpson's parabola through each pair of pieces.
    for k in 0..n / 2 {
        let (x0, x1, x2) = (2 * k, 2 * k + 1, 2 * k + 2);
        let (x0, x1, x2) = (x0 as f64 * h, x1 as f64 * h, x2 as f64 * h);
        let (y0, y1, y2) = (fy(x0), fy(x1), fy(x2));
        let arc: Vec<[f32; 2]> = (0..=16)
            .map(|j| {
                let x = x0 + (x2 - x0) * f64::from(j) / 16.;
                let l0 = (x - x1) * (x - x2) / ((x0 - x1) * (x0 - x2));
                let l1 = (x - x0) * (x - x2) / ((x1 - x0) * (x1 - x2));
                let l2 = (x - x0) * (x - x1) / ((x2 - x0) * (x2 - x1));
                fr.at([x, y0 * l0 + y1 * l1 + y2 * l2])
            })
            .collect();
        stage.path(&arc, 0.0025, ink::COOL, 0.95, 0.3);
    }
    let curve = sample(0., b, 120, fy);
    fr.curve(stage, &curve, 0.002, ink::INK, 0.8);
    fr.axes(stage);
    stage.tag(
        [fr.min[0], fr.min[1] - 0.02],
        format!("n = {n} pieces of h = {}", crate::short(h)),
        ink::INK,
        Anchor::Start,
    );
}

/// Each rule's error as n doubles, on a scale of tens.
fn num_plot(run: &Run) -> Plot {
    let b = run.slider(UPPER_BOUND).value();
    let exact = area_law(b);
    let ns: Vec<f64> = (1..=6).map(|j| 2f64.powi(j)).collect();
    let lg = |v: f64| v.abs().max(1e-16).log10();
    let (mut trap, mut simp, mut law) = (Vec::new(), Vec::new(), Vec::new());
    for (j, &n) in ns.iter().enumerate() {
        let (t, s) = sums_at(run, n);
        let x = (j + 1) as f64;
        trap.push([x, lg(t - exact)]);
        simp.push([x, lg(s - exact)]);
        law.push([x, lg(trap_error_law(b, n))]);
    }
    Plot {
        x: Axis::new("doublings of n", 1., 6.),
        y: Axis::around(
            "error, powers of ten",
            trap.iter().chain(&simp).chain(&law).map(|p| p[1]),
        ),
        series: vec![
            Series::measured("trapezoids", Trace::Dots, trap, ink::WARM),
            Series::measured("Simpson", Trace::Dots, simp, ink::COOL),
            Series::theory("h²/12·(f′(b) − f′(0))", Trace::Line, law),
        ],
    }
}

fn num_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let b = run.slider(UPPER_BOUND).value();
    let h = run.get("h");
    let fr = frame(run);
    let fy = |x: f64| f_at(run, x);
    algebra::places(
        run,
        &[
            TRAPEZOIDS.at(fr.at([h / 2., fy(h / 2.) / 2.])),
            SIMPSON.at(fr.at([h, fy(h)])),
            INNER_POINTS.at(fr.at([b / 2., fy(b / 2.)])),
            F_X.at(fr.at([b * 0.8, fy(b * 0.8)])),
            F_0.at(fr.at([0., fy(0.)])),
            F_B.at(fr.at([b, fy(b)])),
            H.at(fr.at([b - h / 2., 0.])),
        ],
    )
}

pub static NUMERICAL_INTEGRATION_SPEC: Spec = Spec::new(
    numerical_integration_form,
    num_rows,
    num_draw,
    num_plot,
    num_places,
);

pub const NUMERICAL_INTEGRATION: Lens = Lens {
    formula: Some("simpsons-rule"),
    params: NUM_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("numerical-integration", |_| {
        formed(&NUMERICAL_INTEGRATION_SPEC, NUM_PARAMS)
    })
};
