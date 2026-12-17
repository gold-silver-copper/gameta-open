use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::math::calculus::{nears, power_slope, slope_at};
use crate::math::functions::halved;
use crate::math::number::{formed, to_the};
use crate::math::{finite, pure};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const SPREAD_TURNS: Slider<Pure> =
    Slider::new(0, Range::new("spread of the turns", 0.2, 2., 1.).sym("p"));
const HEIGHT: Slider<Pure> = Slider::new(1, Range::new("height", -1., 1., 0.).sym("q"));

pub(crate) const EXT_PARAMS: &[Param] = &[SPREAD_TURNS.param, HEIGHT.param];

const F_X: Letter<Pure> = Letter::new("f(x)");
const X3: Letter<Pure> = Letter::new("x³");
const MINUS_3P_X: Letter<Pure> = Letter::new("−3p·x");
const X: Letter<Pure> = Letter::new("x");
const F_AS_IT_NEARS_X: Letter<Pure> = Letter::new("f as it nears x");

/// The scan's reach either side of 0, and how long it takes to cross, s.
const REACH: f64 = 2.2;
const SCAN: f64 = 6.;
/// Points the slope is read at across the reach.
const GRID: usize = 440;

/// Maxima and minima as a form: f(x) = x³ − 3p·x + q, its slope read at every x (the form's own
/// derivative in x); where the slope changes sign the curve turns: from rising to falling a
/// maximum, from falling to rising a minimum.
pub fn extrema_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(SPREAD_TURNS, Letter::new("p"));
    let q = b.slider(HEIGHT, Letter::new("q"));
    let x = b.named(b.axis::<Pure>(0), X);
    let x3 = b.named(to_the(&b, x, b.number(3.)), X3);
    let lin = b.named(b.mul3(b.number(-3.), p, x), MINUS_3P_X);
    b.term(lin, "the falling term");
    let y = b.named(b.sum(&[x3, lin, q]), F_X);
    // The bend by the power rule, the derivative rules' own law: d(x³) = 3x², d(3x²) = 6x; the
    // linear term's slope is a constant.
    b.name::<Pure>(
        b.number(3.) * power_slope(&b, x, b.number(2.)),
        "f″(x) = 6x",
    );
    // No jump for the scan to step over: near x, f comes to f(x), continuity's own law.
    b.named(nears(&b, y, x, b.number(0.1)), F_AS_IT_NEARS_X);
    b.root(y);
    b.finish()
}

/// f and its slope at `x`, from the form (its derivative carried along with its value).
pub(crate) fn f_and_slope(run: &Run, x: f64) -> (f64, f64) {
    run.form.named("f(x)").map_or((0., 0.), |i| {
        run.field([x, 0., 0.])
            .get(i)
            .map_or((0., 0.), |(v, g)| (*v, g[0]))
    })
}

/// Where the slope changes sign across the reach, each found by halving between grid points:
/// (x, true for a maximum).
fn turns(run: &Run) -> Vec<(f64, bool)> {
    let slope = |x: f64| f_and_slope(run, x).1;
    let xs: Vec<f64> = (0..=GRID)
        .map(|i| -REACH + 2. * REACH * i as f64 / GRID as f64)
        .collect();
    let turn = |a: f64, b: f64| {
        let (sa, sb) = (slope(a), slope(b));
        (sa != 0. && sa.signum() != sb.signum()).then(|| {
            let (lo, hi) = halved(|m| slope(m).signum() == sa.signum(), a, b, 60);
            ((lo + hi) / 2., sa > 0.)
        })
    };
    xs.windows(2)
        .filter_map(|w| match w {
            [a, b] => turn(*a, *b),
            _ => None,
        })
        .collect()
}

/// The second derivative at `x`: the slope's own slope, by the derivative's own law.
fn bend_at(run: &Run, x: f64) -> f64 {
    slope_at(|x| f_and_slope(run, x).1, x, 0.1)
}

/// The turns kept in the run's log for the settings they were found at: [p, q], [parts, 0],
/// then (x, 1 for a maximum) each.
fn ext_after(run: &mut Run) {
    let present = run.parts_mask();
    let key = [
        [run.slider(SPREAD_TURNS).value(), run.slider(HEIGHT).value()],
        [present, 0.],
    ];
    if run.log.get(..2) != Some(&key[..]) {
        let found = turns(run);
        run.log = key.to_vec();
        run.log
            .extend(found.iter().map(|(x, top)| [*x, f64::from(u8::from(*top))]));
    }
    run.here = [scan_x(run), 0., 0.];
}

fn found(run: &Run) -> Vec<(f64, bool)> {
    run.log.iter().skip(2).map(|p| (p[0], p[1] > 0.5)).collect()
}

/// The scanning point: across the reach from left to right in [`SCAN`] seconds, then still.
fn scan_x(run: &Run) -> f64 {
    -REACH + 2. * REACH * (run.t() / SCAN).clamp(0., 1.)
}

/// f worked out apart: x³ − 3p·x + q.
pub(crate) fn ext_law(p: f64, q: f64, x: f64) -> f64 {
    x.powi(3) - 3. * p * x + q
}

fn ext_rows(run: &Run) -> Vec<Observable> {
    let p = run.slider(SPREAD_TURNS).value();
    let turns = found(run);
    let first = |top: bool| turns.iter().find(|t| t.1 == top).map_or(0., |t| t.0);
    let (top, bottom) = (first(true), first(false));
    let (_, slope) = f_and_slope(run, scan_x(run));
    let sx = scan_x(run);
    let near = run.value_of(F_AS_IT_NEARS_X, [sx, 0., 0.]);
    vec![
        Row::new("x of the maximum", pure(top))
            .against(pure(-p.sqrt()))
            .row(),
        Row::new("x of the minimum", pure(bottom))
            .against(pure(p.sqrt()))
            .row(),
        Row::new("f as it nears the scan", pure(finite(near)))
            .against(pure(ext_law(p, run.slider(HEIGHT).value(), sx)))
            .row(),
        Row::new("bend f″ at the minimum", pure(bend_at(run, bottom)))
            .against(pure(6. * p.sqrt()))
            .row(),
        Row::new(
            "f″ at the minimum, by the rules",
            pure(
                run.form
                    .named("f″(x) = 6x")
                    .map_or(0., |i| run.value_at(i, [bottom, 0., 0.])),
            ),
        )
        .against(pure(6. * p.sqrt()))
        .row(),
        Row::new("slope at the scan", pure(slope)).row(),
    ]
}

fn frame(run: &Run) -> Frame {
    let pts = sample(-REACH, REACH, 80, |x| f_and_slope(run, x).0);
    Frame::new((-REACH, REACH), room(pts.iter().map(|p| p[1])))
}

fn ext_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    fr.axes(stage);
    let pts = sample(-REACH, REACH, 200, |x| f_and_slope(run, x).0);
    fr.curve(stage, &pts, 0.0025, ink::DIM, 0.9);
    // The scanned part, green where it rises and red where it falls.
    let xs = scan_x(run);
    let scanned: Vec<[f64; 2]> = pts.iter().copied().filter(|p| p[0] <= xs).collect();
    for w in scanned.windows(2) {
        let [a, b] = w else { continue };
        let c = if b[1] >= a[1] { ink::GREEN } else { ink::HOT };
        stage.line(fr.at(*a), fr.at(*b), 0.004, c, 0.95, 0.4);
    }
    // The tangent at the scan, as long as a fifth of the window.
    let (y, s) = f_and_slope(run, xs);
    let d = 0.2 * REACH / (1. + s * s).sqrt();
    fr.curve(
        stage,
        &[[xs - d, y - s * d], [xs + d, y + s * d]],
        0.003,
        ink::GOLD,
        0.95,
    );
    stage.disc(fr.at([xs, y]), 0.012, ink::GOLD, 1., 0.8);
    // The turns passed so far.
    for (x, top) in found(run).into_iter().filter(|t| t.0 <= xs) {
        let (fy, _) = f_and_slope(run, x);
        let p = fr.at([x, fy]);
        stage.disc(p, 0.014, ink::INK, 1., 0.9);
        stage.tag(
            [p[0], if top { p[1] - 0.05 } else { p[1] + 0.06 }],
            if top { "maximum" } else { "minimum" },
            ink::INK,
            Anchor::Middle,
        );
    }
}

/// The slope the form read across the reach, against 3x² − 3p.
fn ext_plot(run: &Run) -> Plot {
    let p = run.slider(SPREAD_TURNS).value();
    let measured = sample(-REACH, REACH, 80, |x| f_and_slope(run, x).1);
    let law = sample(-REACH, REACH, 80, |x| 3. * x * x - 3. * p);
    Plot {
        x: Axis::new("x", -REACH, REACH),
        y: Axis::around("slope f′(x)", law.iter().map(|q| q[1])),
        series: vec![
            Series::measured("slope", Trace::Dots, measured, ink::GOLD),
            Series::theory("3x² − 3p", Trace::Line, law),
            Series::theory("zero", Trace::Level, vec![[0., 0.]]),
        ],
    }
}

fn ext_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame(run);
    let xs = scan_x(run);
    let on = |x: f64| fr.at([x, f_and_slope(run, x).0]);
    algebra::places(
        run,
        &[
            F_X.at(on(xs)),
            X3.at(on(REACH * 0.9)),
            MINUS_3P_X.at(on(-REACH * 0.4)),
            X.at(fr.at([xs, fr.y.0])),
            F_AS_IT_NEARS_X.at(on(-REACH * 0.85)),
        ],
    )
}

pub static EXTREMA_SPEC: Spec = Spec {
    after: Some(ext_after),
    ..Spec::new(extrema_form, ext_rows, ext_draw, ext_plot, ext_places)
};

pub const EXTREMA: Lens = Lens {
    params: EXT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Scan again"),
    ..crate::math::spine::lens_of("extrema", |_| formed(&EXTREMA_SPEC, EXT_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("extrema");

/// Where a curve turns, as a part of another lens's form: the x between `lo` and `hi` where
/// the slope of `g` along its axis `x` is zero, found by halving, marked there as this lens.
pub fn turning_point<'b, T, D, X>(
    b: &'b Build<T>,
    g: crate::algebra::N<'b, D>,
    x: crate::algebra::N<'b, X>,
    lo: crate::algebra::N<'b, X>,
    hi: crate::algebra::N<'b, X>,
) -> crate::algebra::N<'b, X>
where
    T: crate::units::Unit,
    D: crate::units::Per<X>,
    X: crate::units::Dimension,
{
    b.part("extrema", "where it turns", 0., || {
        b.bisect(b.partial(g, x), x, lo, hi, None)
    })
}

/// [`turning_point`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    turning_point(&b, x * x - x, x, b.number(0.), b.number(1.));
    b.finish()
}

/// Where `f` is least on [a, b], as a law called: the least of `scan` points, then closed in
/// on between its neighbours, by thirds, until too close to tell apart.
pub fn least_on(f: impl Fn(f64) -> f64, a: f64, b: f64, scan: usize) -> f64 {
    let n = scan.max(2);
    let at = |i: usize| a + (b - a) * i as f64 / n as f64;
    let best = (0..=n)
        .min_by(|&i, &j| f(at(i)).total_cmp(&f(at(j))))
        .unwrap_or(0);
    let (mut lo, mut hi) = (at(best.saturating_sub(1)), at((best + 1).min(n)));
    for _ in 0..100 {
        let (m1, m2) = (lo + (hi - lo) / 3., hi - (hi - lo) / 3.);
        if f(m1) <= f(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    LAW.gives((lo + hi) / 2.)
}
