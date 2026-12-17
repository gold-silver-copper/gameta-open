use crate::algebra::{self, Build, Form, Letter, Limit, N, Run, Spec, Toward};
use crate::kit::Frame;
use crate::math::algebra::term_of;
use crate::math::calculus::approach_far;
use crate::math::functions::exp;
use crate::math::number::{formed, to_the_real, whole};
use crate::math::{counted, finite, pure};
use crate::units::count::Steps;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const RATE: Slider<Pure> = Slider::new(0, Range::new("rate", 0.2, 2., 1.).sym("r"));
const TOLERANCE: Slider<Pure> =
    Slider::new(1, Range::new("tolerance", 0.001, 0.1, 0.01).log().sym("ε"));

pub(crate) const E_PARAMS: &[Param] = &[RATE.param, TOLERANCE.param];

const COMPOUNDED: Letter<Pure> = Letter::new("(1 + r/n)ⁿ");
const ONE_PLUS_R_OVER_N: Letter<Pure> = Letter::new("1 + r/n");
const R_OVER_N: Letter<Pure> = Letter::new("r/n");
const N: Letter<Pure> = Letter::new("n");
const AS_N_GROWS: Letter<Pure> = Letter::new("as n grows");

/// n doubles this many times, once every half second, from 1.
const DOUBLINGS: usize = 12;
const MEASURED: usize = 50;

/// The number e as a form: growth at rate r through one unit of time, taken in n equal steps,
/// each multiplying by 1 + r/n, is (1 + r/n)ⁿ; as n grows it comes to eʳ (e itself at r = 1).
pub fn number_e_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(RATE, Letter::new("r"));
    let _eps = b.slider(TOLERANCE, Letter::new("ε"));
    let n = b.named(b.axis::<Pure>(0), N);
    let [share, ratio, grown, far] = compounding(&b, r, n);
    b.named(share, R_OVER_N);
    b.named(ratio, ONE_PLUS_R_OVER_N);
    let grown = b.named(grown, COMPOUNDED);
    b.named(far, AS_N_GROWS);
    b.root(grown);
    b.finish()
}

/// Growth at rate `r` through one unit of time in `n` (an axis) equal steps, each multiplying
/// by 1 + r/n (the power's): [r/n, 1 + r/n, (1 + r/n)ⁿ, its limit as n grows (the limit's)].
fn compounding<'b, T: Unit>(b: &'b Build<T>, r: N<'b, One>, n: N<'b, One>) -> [N<'b, One>; 4] {
    let share = r / n;
    let ratio = b.number(1.) + share;
    let grown = to_the_real(b, ratio, n);
    [share, ratio, grown, approach_far(b, grown, n, b.number(1.))]
}

/// The number e's own law, as a part of another lens's form: eʳ as growth at rate `r` through
/// one unit of time in ever more steps, (1 + r/n)ⁿ as `n` (an axis of that form) grows, marked
/// there as this lens.
pub fn compounded<'b, T: Unit>(b: &'b Build<T>, r: N<'b, One>, n: N<'b, One>) -> N<'b, One> {
    b.part("number-e", "compounded in ever more steps", 0., || {
        let [.., far] = compounding(b, r, n);
        far
    })
}

/// [`compounded`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    compounded(&b, b.number(1.), b.axis::<Pure>(0));
    b.finish()
}

fn grown_at(run: &Run, n: f64) -> f64 {
    run.value_of(COMPOUNDED, [n, 0., 0.])
}

/// The number of steps now: 1, doubled every half second.
fn n_now(run: &Run) -> f64 {
    let k = ((run.t() * 2.).floor().max(0.) as usize).min(DOUBLINGS);
    (0..k).fold(1., |n, _| n * 2.)
}

/// What the approach measured for the settings it was made at, in the run's log:
/// [r, ε], [present, 0], [what it comes to, N].
fn measure(run: &mut Run) {
    let present = run.form.named("(1 + r/n)ⁿ").is_some_and(|i| run.present(i));
    let key = [
        [run.slider(RATE).value(), run.slider(TOLERANCE).value()],
        [f64::from(u8::from(present)), 0.],
    ];
    if run.log.get(..2) == Some(&key[..]) {
        return;
    }
    let (r, eps) = (run.slider(RATE).value(), run.slider(TOLERANCE).value());
    let f = |n: f64| grown_at(run, n);
    let lim = Limit::of(f, Toward::Infinity, 1., MEASURED);
    let l = lim
        .value()
        .unwrap_or_else(|| lim.above.last().map_or(0., |p| p[1]));
    // The first n of the approach within ε of eʳ, the exponential's own value (before rounding
    // spoils the largest n).
    let to = exp(r);
    let from = lim.above.iter().find(|p| (p[1] - to).abs() < eps);
    let big_n = from.map_or(0., |p| least_n(f, to, eps, p[0]));
    run.log = vec![key[0], key[1], [l, big_n]];
}

/// The least whole N from which every n is within `eps` of `l`, below `from` (one that holds):
/// the values climb toward the limit, so halving between finds where they first come within.
fn least_n(f: impl Fn(f64) -> f64, l: f64, eps: f64, from: f64) -> f64 {
    let within = |n: f64| (f(n) - l).abs() < eps;
    let (mut lo, mut hi) = (1., from.ceil());
    if within(lo) {
        return lo;
    }
    while hi - lo > 1. {
        let mid = ((lo + hi) / 2.).floor();
        if within(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

fn e_after(run: &mut Run) {
    measure(run);
    run.here = [n_now(run), 0., 0.];
}

fn measured(run: &Run) -> (f64, f64) {
    run.log.get(2).map_or((0., 0.), |p| (p[0], p[1]))
}

/// The N from which (1 + r/n)ⁿ stays within ε of eʳ, worked out apart from the closed form.
fn n_apart(run: &Run) -> f64 {
    let (r, eps) = (run.slider(RATE).value(), run.slider(TOLERANCE).value());
    least_n(|n| (1. + r / n).powf(n), r.exp(), eps, 1e7)
}

fn e_rows(run: &Run) -> Vec<Observable> {
    let r = run.slider(RATE).value();
    let (_, big_n) = measured(run);
    let n = n_now(run);
    vec![
        Row::new(
            "what (1 + r/n)ⁿ comes to",
            pure(finite(run.get("as n grows"))),
        )
        .against(pure(r.exp()))
        .row(),
        Row::new(
            "from which n it stays within ε",
            counted::<Steps>(whole(big_n, usize::MAX) as f64),
        )
        .against(counted::<Steps>(whole(n_apart(run), usize::MAX) as f64))
        .row(),
        Row::new("steps n", counted::<Steps>(whole(n, usize::MAX) as f64)).row(),
        // n steps of 1 + r/n, the geometric sequence's own law, against the closed form.
        Row::new(
            "(1 + r/n)ⁿ, step by step",
            pure(term_of(1., 1. + r / n, n as u32)),
        )
        .against(pure((1. + r / n).powf(n)))
        .row(),
    ]
}

fn frame(run: &Run) -> Frame {
    let (l, _) = measured(run);
    Frame::new((0., 1.), (0.9, l.max(1.) * 1.08))
}

fn e_draw(run: &Run, stage: &mut Stage) {
    let r = run.slider(RATE).value();
    let eps = run.slider(TOLERANCE).value();
    let (l, _) = measured(run);
    let fr = frame(run);
    fr.level_band(stage, l - eps, l + eps, ink::GOLD, 0.2);
    fr.axes(stage);
    // The smooth growth the steps come to.
    let law: Vec<[f64; 2]> = (0..=100)
        .map(|i| {
            let t = f64::from(i) / 100.;
            [t, (r * t).exp()]
        })
        .collect();
    fr.curve(stage, &law, 0.002, ink::INK, 0.7);
    // n steps through the unit of time, each multiplying by 1 + r/n (the form's value).
    let n = n_now(run);
    let ratio = run.value_of(ONE_PLUS_R_OVER_N, [n, 0., 0.]);
    // The fewer steps tried before, faint.
    let k = ((run.t() * 2.).floor().max(0.) as usize).min(DOUBLINGS);
    for j in 0..k.min(5) {
        let nj = 2f64.powi(j as i32);
        let rj = run.value_of(ONE_PLUS_R_OVER_N, [nj, 0., 0.]);
        let mut y = 1.;
        let mut stairs = vec![fr.at([0., y])];
        for s in 0..nj as usize {
            let t = (s + 1) as f64 / nj;
            stairs.push(fr.at([t, y]));
            y *= rj;
            stairs.push(fr.at([t, y]));
        }
        stage.path(&stairs, 0.002, ink::VIOLET, 0.3, 0.);
    }
    let steps = n.min(512.) as usize;
    let mut y = 1.;
    let mut stairs = Vec::with_capacity(2 * steps + 1);
    stairs.push(fr.at([0., y]));
    for k in 0..steps {
        let t = (k + 1) as f64 / steps as f64;
        stairs.push(fr.at([t, y]));
        y *= ratio.powf(n / steps as f64);
        stairs.push(fr.at([t, y]));
    }
    stage.path(&stairs, 0.003, ink::VIOLET, 0.95, 0.3);
    stage.disc(fr.at([1., y]), 0.012, ink::VIOLET, 1., 0.8);
    // Every n so far, its value at the end of the unit of time.
    for j in 0..=k {
        let nj = 2f64.powi(j as i32);
        let v = grown_at(run, nj);
        let p = fr.at([1., v]);
        stage.disc(
            [p[0] + 0.03 + 0.012 * j as f32, p[1]],
            0.006,
            ink::WARM,
            0.9,
            0.2,
        );
    }
    let end = fr.at([1., l]);
    stage.tag(
        [end[0] + 0.03, end[1] - 0.04],
        format!("eʳ ± {}", crate::short(eps)),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag(
        [fr.min[0], fr.min[1] - 0.02],
        format!(
            "n = {}, each step × {}",
            crate::short(n),
            crate::short(ratio)
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn e_plot(run: &Run) -> Plot {
    let r = run.slider(RATE).value();
    let pts: Vec<[f64; 2]> = (0..=DOUBLINGS)
        .map(|j| [j as f64, grown_at(run, 2f64.powi(j as i32))])
        .collect();
    Plot {
        x: Axis::new("doublings of n", 0., DOUBLINGS as f64),
        y: Axis::around("(1 + r/n)ⁿ", pts.iter().map(|p| p[1]).chain([r.exp()])),
        series: vec![
            Series::measured("(1 + r/n)ⁿ", Trace::Dots, pts, ink::WARM),
            Series::theory("eʳ", Trace::Level, vec![[0., r.exp()]]),
        ],
    }
}

fn e_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame(run);
    let n = n_now(run);
    let v = grown_at(run, n);
    let first = run.value_of(ONE_PLUS_R_OVER_N, [n, 0., 0.]);
    algebra::places(
        run,
        &[
            COMPOUNDED.at(fr.at([1., v])),
            ONE_PLUS_R_OVER_N.at(fr.at([0.5 / n, first])),
            R_OVER_N.at(fr.at([0.5 / n, 1.])),
            N.at(fr.at([0.5, fr.y.0])),
            AS_N_GROWS.at(fr.at([1., measured(run).0])),
        ],
    )
}

pub static NUMBER_E_SPEC: Spec = Spec {
    after: Some(e_after),
    ..Spec::new(number_e_form, e_rows, e_draw, e_plot, e_places)
};

pub const NUMBER_E: Lens = Lens {
    formula: Some("number-e-limit"),
    params: E_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From one step again"),
    ..crate::math::spine::lens_of("number-e", |_| formed(&NUMBER_E_SPEC, E_PARAMS))
};
