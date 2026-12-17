use super::plane::Plane;
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::algebra::summed;
use crate::math::linear::{acting, inverse, projection_of};
use crate::math::number::{formed, squared};
use crate::math::trigonometry::sine;
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::count::Points;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const SLOPE_OF_THE_POINTS: Slider<Pure> =
    Slider::new(0, Range::new("slope of the points", -1., 1., 0.6).sym("β₁"));
const LEVEL_OF_THE_POINTS: Slider<Pure> =
    Slider::new(1, Range::new("level of the points", -1., 1., 0.3).sym("β₀"));
const SCATTER: Slider<Pure> = Slider::new(2, Range::new("scatter", 0., 1.2, 0.5).sym("σ"));
const POINTS: Slider<Points> = Slider::new(3, Range::new("points", 4., 20., 10.).whole().sym("n"));

pub(crate) const LSQ_PARAMS: &[Param] = &[
    SLOPE_OF_THE_POINTS.param,
    LEVEL_OF_THE_POINTS.param,
    SCATTER.param,
    POINTS.param,
];

const C0: Letter<Pure> = Letter::new("c₀");
const C1: Letter<Pure> = Letter::new("c₁");
const Y_K: Letter<Pure> = Letter::new("y(k)");
const X_K: Letter<Pure> = Letter::new("x(k)");
const SCATTER_K: Letter<Pure> = Letter::new("scatter(k)");
const SUM_XY: Letter<Pure> = Letter::new("Σxy");
const SUM_X2: Letter<Pure> = Letter::new("Σx²");
const SUM_Y: Letter<Pure> = Letter::new("Σy");
const SUM_X: Letter<Pure> = Letter::new("Σx");
const N: Letter<Pure> = Letter::new("N");

/// How fast the scatter moves, and how it differs from point to point.
const DRIFT: f64 = 0.5;
const SPREAD: f64 = 2.7;
/// Where the points start along x, and how far they reach.
const X_FROM: f64 = -1.5;
const X_REACH: f64 = 4.;
const SCATTER_SQUARED: Letter<Pure> = Letter::new("Σ scatter²");

/// The line c₀ + c₁·x nearest `n` points from their sums: the normal equations N·c = (Σy,
/// Σxy) with N = AᵀA = [[n, Σx], [Σx, Σx²]], solved by the inverse's own law, acting by the
/// matrix's. N and c. The lens and its entry both compute through it.
fn solve_normal<'b, T: Unit>(
    b: &'b Build<T>,
    n: N<'b, One>,
    [sx, sxx, sy, sxy]: [N<'b, One>; 4],
) -> (Matrix<'b, One, 2, 2>, [N<'b, One>; 2]) {
    let ata = Matrix::new(b, [[n, sx], [sx, sxx]]);
    let c = acting(b, inverse(b, ata), Vector::new(b, [sy, sxy]));
    (ata, c.xs)
}

/// Least squares' own law, as a part of another lens's form: the slope and the intercept of
/// the line nearest `n` points, from their sums Σx, Σy, Σx², Σxy, by the normal equations,
/// marked there as this lens (both taken away together).
pub fn fitted<'b, T: Unit>(
    b: &'b Build<T>,
    sx: N<'b, One>,
    sy: N<'b, One>,
    sxx: N<'b, One>,
    sxy: N<'b, One>,
    n: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let [slope, intercept] = b.entry("least-squares", || {
        let (_, [c0, c1]) = solve_normal(b, n, [sx, sxx, sy, sxy]);
        marked_as_one(b, &[c1, c0], "the nearest line", "least-squares");
        [c1, c0]
    });
    (slope, intercept)
}

/// [`fitted`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    fitted(&b, k(6.), k(12.), k(14.), k(28.), k(3.));
    b.finish()
}

/// Least squares as a form: n points, the k-th at x(k) = −1.5 + 4(k − 1)/(n − 1) and y(k) =
/// β₀ + β₁·x(k) + σ·sin(2.7k + 0.5t) (the sine's own law); the line c₀ + c₁·x nearest them
/// all, from the normal equations N·c = (Σy, Σxy) with N = AᵀA = [[n, Σx], [Σx, Σx²]] (a
/// typed 2 by 2; the board's font has no ᵀ, so it is named N), solved by the inverse.
pub fn least_squares_form() -> Form {
    let b = Build::<Pure>::new();
    let slope = b.param::<Pure>(0, "β₁");
    let level = b.param::<Pure>(1, "β₀");
    let sigma = b.param::<Pure>(2, "σ");
    let n = b.param::<Pure>(3, "n");
    let t = b.t();
    let k = b.index();
    let one = b.number(1.);
    let xk = b.number(X_FROM) + b.number(X_REACH) * ((k - one) / (n - one));
    b.named(xk, X_K);
    let arg = b.number(SPREAD) * k + b.number(DRIFT) * t;
    let ek = b.named(sigma * sine(&b, arg), SCATTER_K);
    let yk = b.named(level + slope * xk + ek, Y_K);
    // How far the points scatter off their line, a check read as a row: no card of its own.
    let ee = squared(&b, ek);
    let see = summed(&b, n, ee);
    b.hush(b.named(see, SCATTER_SQUARED));
    // The sums, by the sum's own law (x² by the power's), one part.
    let xx = squared(&b, xk);
    let sx = summed(&b, n, xk);
    let sxx = summed(&b, n, xx);
    let sy = summed(&b, n, yk);
    let sxy = summed(&b, n, xk * yk);
    for s in [sxx, sy, sxy, see] {
        b.join(s, sx);
    }
    b.join(ee, xx);
    let (ata, [c0, c1]) = solve_normal(&b, n, [sx, sxx, sy, sxy]);
    b.named(sx, SUM_X);
    b.named(sxx, SUM_X2);
    b.named(sy, SUM_Y);
    b.named(sxy, SUM_XY);
    ata.shown::<Pure, Pure>(&b, "N");
    b.named(c0, C0);
    b.named(c1, C1);
    b.root(c1);
    b.finish()
}

/// The points now, apart from the form.
fn points(run: &Run) -> Vec<[f64; 2]> {
    let p = |i: usize| run.get_param(i);
    let (slope, level, sigma) = (p(0), p(1), p(2));
    let n = p(3).round().max(2.);
    (1..=n as usize)
        .map(|k| {
            let k = k as f64;
            let x = X_FROM + X_REACH * (k - 1.) / (n - 1.);
            [
                x,
                level + slope * x + sigma * (SPREAD * k + DRIFT * run.t()).sin(),
            ]
        })
        .collect()
}

/// The nearest line by the means: its slope Σ(x − x̄)(y − ȳ)/Σ(x − x̄)², through (x̄, ȳ).
fn by_means(run: &Run) -> [f64; 2] {
    let pts = points(run);
    let m = pts.len().max(1) as f64;
    let (xb, yb) = (
        pts.iter().map(|q| q[0]).sum::<f64>() / m,
        pts.iter().map(|q| q[1]).sum::<f64>() / m,
    );
    let sxy: f64 = pts.iter().map(|q| (q[0] - xb) * (q[1] - yb)).sum();
    let sxx: f64 = pts.iter().map(|q| (q[0] - xb).powi(2)).sum();
    let slope = sxy / sxx;
    [yb - slope * xb, slope]
}

/// The points' scatter off the line they are drawn from, squared and added, apart from the
/// form.
fn scatter_squared(run: &Run) -> f64 {
    let (slope, level) = (run.get_param(0), run.get_param(1));
    points(run)
        .iter()
        .map(|q| (q[1] - level - slope * q[0]).powi(2))
        .sum()
}

/// The most points the slider allows: the length of the vectors y is projected in.
const MOST: usize = 20;

/// The nearest line at the last point, as y projected on the plane of the ones and of x less
/// its mean (two lines square to each other), by the projection's own law, each shadow's last
/// entry.
fn projected_last(run: &Run) -> f64 {
    let pts = points(run);
    let n = pts.len();
    let m = n.max(1) as f64;
    let xb = pts.iter().map(|q| q[0]).sum::<f64>() / m;
    let pad = |f: &dyn Fn(&[f64; 2]) -> f64| -> [f64; MOST] {
        std::array::from_fn(|i| pts.get(i).map_or(0., f))
    };
    let (y, ones, dx) = (pad(&|q| q[1]), pad(&|_| 1.), pad(&|q| q[0] - xb));
    let (a, c) = (projection_of(y, ones), projection_of(y, dx));
    let at = n.saturating_sub(1);
    a.get(at).copied().unwrap_or(0.) + c.get(at).copied().unwrap_or(0.)
}

/// The line by the means at the last point.
fn fitted_last(run: &Run, w0: f64, w1: f64) -> f64 {
    points(run).last().map_or(0., |q| w0 + w1 * q[0])
}

fn lsq_rows(run: &Run) -> Vec<Observable> {
    let [w0, w1] = by_means(run);
    let (c0, c1) = (val(run, "c₀"), val(run, "c₁"));
    let misses: f64 = points(run)
        .iter()
        .map(|q| (q[1] - c0 - c1 * q[0]).powi(2))
        .sum();
    vec![
        Row::new("c₀", pure(c0)).against(pure(w0)).row(),
        Row::new("c₁", pure(c1)).against(pure(w1)).row(),
        Row::new(
            "the line at the last point, by projection",
            pure(projected_last(run)),
        )
        .against(pure(fitted_last(run, w0, w1)))
        .row(),
        Row::new("sum of squared misses", pure(misses)).row(),
        Row::new(
            "the points' scatter, squared and added",
            run.q(SCATTER_SQUARED),
        )
        .against(pure(scatter_squared(run)))
        .row(),
    ]
}

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 3.);

fn lsq_draw(run: &Run, stage: &mut Stage) {
    let pl = PLANE;
    pl.grid(stage);
    let (c0, c1) = (val(run, "c₀"), val(run, "c₁"));
    let line = |x: f64| [x, c0 + c1 * x];
    pl.line(stage, line(-2.1), line(3.), ink::VIOLET, 0.95);
    for q in points(run) {
        let on = line(q[0]);
        let color = if q[1] >= on[1] { ink::COOL } else { ink::HOT };
        pl.line(stage, q, on, color, 0.85);
        stage.disc(pl.to(q), 0.011, ink::GOLD, 1., 0.7);
    }
    stage.tag(
        pl.to([1.6, c0 + c1 * 1.6 + 0.5]),
        format!("{} + {}·x", crate::short(c0), crate::short(c1)),
        ink::VIOLET,
        Anchor::Middle,
    );
}

fn lsq_plot(run: &Run) -> Plot {
    let [w0, w1] = by_means(run);
    let (c0, c1) = (val(run, "c₀"), val(run, "c₁"));
    Plot {
        x: Axis::new("x", -2., 3.),
        y: Axis::new("y", -3.5, 3.5),
        series: vec![
            Series::measured("points", Trace::Dots, points(run), ink::GOLD),
            Series::measured(
                "c₀ + c₁x",
                Trace::Line,
                vec![[-2., c0 - 2. * c1], [3., c0 + 3. * c1]],
                ink::VIOLET,
            ),
            Series::theory(
                "by the means",
                Trace::Line,
                vec![[-2., w0 - 2. * w1], [3., w0 + 3. * w1]],
            ),
        ],
    }
}

fn lsq_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let pl = PLANE;
    let (c0, c1) = (val(run, "c₀"), val(run, "c₁"));
    let pts = points(run);
    let first = pts.first().copied().unwrap_or([0.; 2]);
    let last = pts.last().copied().unwrap_or([0.; 2]);
    algebra::places(
        run,
        &[
            C0.at(pl.to([0., c0])),
            C1.at(pl.to([1.2, c0 + 1.2 * c1])),
            Y_K.at(pl.to(last)),
            X_K.at(pl.to([first[0], -2.8])),
            SCATTER_K.at(pl.to(first)),
            SUM_XY.at(pl.to([2.4, 2.4])),
            SUM_X2.at(pl.to([2.4, -2.4])),
            SUM_Y.at(pl.to([-2.4, 2.4])),
            SUM_X.at(pl.to([-2.4, -2.4])),
            N.at(pl.to([-2.8, 0.])),
        ],
    )
}

pub static LEAST_SQUARES_SPEC: Spec =
    Spec::new(least_squares_form, lsq_rows, lsq_draw, lsq_plot, lsq_places);

pub const LEAST_SQUARES: Lens = Lens {
    params: LSQ_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("least-squares", |_| formed(&LEAST_SQUARES_SPEC, LSQ_PARAMS))
};
