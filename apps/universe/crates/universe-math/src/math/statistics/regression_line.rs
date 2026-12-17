//! Pairs (x, y) scattered about a straight line y = a + b·x: the line of least squares
//! through all the pairs so far finds a and b; its slope is the covariance of x and y over
//! the variance of x; and it predicts ŷ at any x.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Stat};
use crate::math::functions::along;
use crate::math::linear::fitted;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds};
use crate::math::probability::{covariance_of, spread_of, thrown};
use crate::math::pure;
use crate::units::count::People;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const PAIRS_SO_FAR: Letter<Pure> = Letter::new("pairs so far");
const S: Letter<Pure> = Letter::new("s");

const SLOPE: Slider<Pure> = Slider::new(0, Range::new("the line's slope", -2., 2., 0.8).sym("b"));
const INTERCEPT: Slider<Pure> = Slider::new(
    1,
    Range::new("where it crosses x = 0", -1., 1., 0.3).sym("a"),
);
const SCATTER: Slider<Pure> = Slider::new(2, Range::new("scatter about it", 0.1, 1.5, 0.6));
const PAIRS: Slider<People> = Slider::new(3, Range::new("pairs a round", 50., 600., 200.).whole());

pub const LINE_PARAMS: &[Param] = &[SLOPE.param, INTERCEPT.param, SCATTER.param, PAIRS.param];
/// The time between rounds, s.
const LINE_TICK: f64 = 0.25;
/// The rounds before all start again.
const LINE_ROUNDS: f64 = 120.;

const B: Letter<Pure> = Letter::new("b");
const A: Letter<Pure> = Letter::new("a");
const Y_HAT: Letter<Pure> = Letter::new("ŷ at x = 1");
const BY_COV: Letter<Pure> = Letter::new("cov(x, y)/var(x)");
const SCATTER_ROW: Letter<Pure> = Letter::new("scatter about the line");

/// The line of least squares through every pair (`x`, `y`) of every member and round so far
/// (`rounds` each member's rounds): each member's sums held, gathered, and the line from them.
fn line_through<'b, T: Unit>(
    b: &'b Build<T>,
    x: N<'b, One>,
    y: N<'b, One>,
    rounds: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let kept = |of: N<'b, One>, name: &'static str| {
        let h = b.hold::<Pure>(None, name);
        b.next(h, h + of);
        b.hush(h);
        let g = b.gather(Stat::Sum, h, name);
        b.hush(g);
        g
    };
    let n = b.gather(Stat::Sum, rounds, PAIRS_SO_FAR.name);
    b.hush(n);
    let sx = kept(x, "Σx");
    let sy = kept(y, "Σy");
    let sxx = kept(x * x, "Σx²");
    let sxy = kept(x * y, "Σxy");
    fitted(b, sx, sy, sxx, sxy, n)
}

/// The regression line's own law, as a part of another lens's form (an ensemble whose
/// members draw a pair (`x`, `y`) each round, `rounds` each member's rounds so far): the
/// slope and intercept of the line of least squares through every pair so far, the slope
/// marked there as this lens.
pub fn regression_line_of<'b, T: Unit>(
    b: &'b Build<T>,
    x: N<'b, One>,
    y: N<'b, One>,
    rounds: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let (slope, intercept) = b.entry("regression-line", || {
        let (s, i) = line_through(b, x, y, rounds);
        b.mark(
            s,
            "the regression line's slope",
            0.,
            Some("regression-line"),
        );
        b.join(i, s);
        (s, i)
    });
    (slope, intercept)
}

static LAW: crate::law::Law = crate::law::Law::new("regression-line");

/// The regression line's own law, as a law called: the slope b = r·s_y/s_x of the line of
/// least squares through `points`, and its intercept a = ȳ − b·x̄.
pub fn regression_line(points: &[(f64, f64)]) -> (f64, f64) {
    let n = points.len().max(1) as f64;
    let (mx, my) = points
        .iter()
        .fold((0., 0.), |(a, b), (x, y)| (a + x / n, b + y / n));
    let (sxy, sxx) = points.iter().fold((0., 0.), |(a, b), (x, y)| {
        (a + (x - mx) * (y - my), b + (x - mx) * (x - mx))
    });
    let slope = if sxx > 0. { sxy / sxx } else { 0. };
    LAW.gives((slope, my - slope * mx))
}

/// [`regression_line_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    b.many(4, crate::step!(1.));
    let rounds = b.hold::<Pure>(None, "rounds");
    b.next(rounds, rounds + b.number(1.));
    let (x, y) = (b.draw(None, "u"), b.draw(None, "v"));
    regression_line_of(&b, x, y, rounds);
    b.finish()
}

/// One pair's formulas, run as an ensemble of pairs drawn each round: x = 2U − 1, and
/// y = a + b·x + s·(2V − 1). Over every pair so far: the line of least squares, its slope
/// and intercept; the slope again as cov(x, y)/var(x); and ŷ a step of 1 along it from x = 0.
pub fn line_form() -> Form {
    let b = Build::<Pure>::new();
    let slope = b.slider(SLOPE, Letter::new("b, the truth's"));
    let intercept = b.slider(INTERCEPT, Letter::new("a, the truth's"));
    let s = b.slider(SCATTER, S);
    b.many(200, crate::step!(LINE_TICK));
    let who = b.site();
    let one = b.number(1.);
    let two = b.number(2.);
    let u = thrown(&b, Some(who), "U");
    let v = thrown(&b, Some(who), "V");
    b.join(v, u);
    b.hush(u);
    b.hush(v);
    let x = b.named(two * u - one, X);
    let y = b.named(intercept + slope * x + s * (two * v - one), Y);
    let rounds = count_rounds(&b);
    let (fit_b, fit_a) = line_through(&b, x, y, rounds);
    let fit_b = b.named(fit_b, B);
    let fit_a = b.named(fit_a, A);
    let cov = covariance_of(&b, x, y);
    let var = covariance_of(&b, x, x);
    b.join(var, cov);
    b.hush(cov);
    b.hush(var);
    b.named(cov / var, BY_COV);
    b.named(along(&b, fit_a, fit_b, one), Y_HAT);
    let off = y - (intercept + slope * x);
    b.hush(off);
    b.named(spread_of(&b, off, SCATTER_ROW.name), SCATTER_ROW);
    b.root(fit_b);
    b.finish()
}

fn line_after(run: &mut Run) {
    run.resize(run.get_param(3).round().max(2.) as usize);
    again_at(run, "rounds", LINE_ROUNDS);
}

/// x even on −1..1 has variance ⅓; the scatter s·(2V − 1) variance s²/3. With N pairs the
/// slope spreads √(s²/3 / (N/3)) = s/√N, the intercept √(s²/3 / N), ŷ at 1 by both.
fn line_rows(run: &Run) -> Vec<Observable> {
    let (b, a, s) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let n = run.get(PAIRS_SO_FAR.name).max(2.);
    let slope_sd = s / n.sqrt();
    let intercept_sd = s / (3. * n).sqrt();
    vec![
        Row::new("slope b, by least squares", run.q(B))
            .against(pure(b))
            .spread(pure(slope_sd))
            .row(),
        Row::new("intercept a, by least squares", run.q(A))
            .against(pure(a))
            .spread(pure(intercept_sd))
            .row(),
        Row::new("slope, cov(x, y)/var(x)", run.q(BY_COV))
            .against(pure(b))
            .spread(pure(slope_sd))
            .row(),
        Row::new("ŷ at x = 1, along the line", run.q(Y_HAT))
            .against(pure(a + b))
            .spread(pure(
                (slope_sd * slope_sd + intercept_sd * intercept_sd).sqrt(),
            ))
            .row(),
        Row::new(
            "scatter about the truth's line, this round",
            run.q(SCATTER_ROW),
        )
        .against(pure(s / 3f64.sqrt()))
        .spread(pure(
            s / 3f64.sqrt() * (0.4 / run.members().max(2) as f64).sqrt(),
        ))
        .row(),
        Count::new("pairs", n.round() as u64, "pairs").row(),
    ]
}

/// The box the pairs are drawn in: x from −1 to 1 across, y from −3 to 3 up.
const BOX: ([f32; 2], [f32; 2]) = ([0.3, 0.1], [1.2, 0.9]);

fn at_xy(x: f64, y: f64) -> [f32; 2] {
    let (min, max) = BOX;
    [
        min[0] + (max[0] - min[0]) * ((x + 1.) / 2.).clamp(0., 1.) as f32,
        max[1] - (max[1] - min[1]) * ((y + 3.) / 6.).clamp(0., 1.) as f32,
    ]
}

fn line_draw(run: &Run, stage: &mut Stage) {
    let (min, max) = BOX;
    stage.rect(min, max, 0.002, ink::WALL, 0.05, 0.);
    let [xs, ys] = columns_of(run, [X.name, Y.name]);
    for (x, y) in xs.iter().zip(&ys).take(300) {
        stage.disc(at_xy(*x, *y), 0.004, ink::VIOLET, 0.7, 0.2);
    }
    let (b, a) = (run.get(B.name), run.get(A.name));
    stage.line(
        at_xy(-1., a - b),
        at_xy(1., a + b),
        0.003,
        ink::GOLD,
        1.,
        0.5,
    );
    let (tb, ta) = (run.get_param(0), run.get_param(1));
    stage.line(
        at_xy(-1., ta - tb),
        at_xy(1., ta + tb),
        0.0015,
        ink::INK,
        0.5,
        0.,
    );
    stage.tag(
        [min[0], max[1] + 0.05],
        "gold: the line of least squares; white: the truth's",
        ink::MUTED,
        Anchor::Start,
    );
}

fn line_plot(run: &Run) -> Plot {
    let (b, a) = (run.get(B.name), run.get(A.name));
    Plot {
        x: Axis::new("x", -1., 1.),
        y: Axis::new("y", -3., 3.),
        series: vec![
            Series::measured(
                "the line of least squares",
                Trace::Line,
                vec![[-1., a - b], [1., a + b]],
                ink::GOLD,
            ),
            Series::theory(
                "the truth's line",
                Trace::Line,
                vec![
                    [-1., run.get_param(1) - run.get_param(0)],
                    [1., run.get_param(1) + run.get_param(0)],
                ],
            ),
        ],
    }
}

fn line_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (b, a) = (run.get(B.name), run.get(A.name));
    algebra::places(
        run,
        &[
            X.at(at_xy(0.8, -2.6)),
            Y.at(at_xy(-0.9, 2.6)),
            B.at(at_xy(0.6, a + 0.6 * b + 0.4)),
            A.at(at_xy(0., a - 0.4)),
            BY_COV.at(at_xy(-0.6, a - 0.6 * b - 0.4)),
            Y_HAT.at(at_xy(1., a + b)),
            PAIRS_SO_FAR.at(at_xy(-0.9, -2.6)),
            S.at(at_xy(0.9, 2.6)),
        ],
    )
}

pub static LINE_SPEC: Spec = Spec {
    after: Some(line_after),
    ..Spec::new(line_form, line_rows, line_draw, line_plot, line_places)
};

pub const REGRESSION_LINE: Lens = Lens {
    formula: Some("regression-line"),
    params: LINE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("regression-line", |seed| {
        Box::new(Algebra::seeded(&LINE_SPEC, LINE_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn least_squares_and_covariance_over_variance_find_the_truth_s_line() {
        for (k, v) in [[0.8, 0.3, 0.6], [-1.5, -0.7, 1.2], [0., 0., 0.2]]
            .into_iter()
            .enumerate()
        {
            let mut m = Algebra::seeded(&LINE_SPEC, LINE_PARAMS, 91 + k as u64);
            m.set(&[v[0], v[1], v[2], 200.]);
            m.run.step(crate::dt!(40. * LINE_TICK + 1e-9));
            for o in line_rows(&m.run) {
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
        let (b, a) = regression_line(&[(0., 1.), (1., 3.), (2., 5.)]);
        assert!((b - 2.).abs() < 1e-12 && (a - 1.).abs() < 1e-12);
    }
}
