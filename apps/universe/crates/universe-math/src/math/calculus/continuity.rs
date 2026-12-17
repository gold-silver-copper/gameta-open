use crate::algebra::{self, Build, Form, Letter, Limit, N, Run, Spec, Toward, Verdict};
use crate::kit::{Frame, room, sample};
use crate::math::calculus::approach;
use crate::math::functions::halved;
use crate::math::number::{at_x, formed, less_than, size, squared};
use crate::math::{pure, val};
use crate::units::{Dimension, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POINT: Slider<Pure> = Slider::new(0, Range::new("the point", 0.8, 1.6, 1.2).sym("a"));
const JUMP: Slider<Pure> = Slider::new(1, Range::new("jump", -1., 1., 0.5).sym("j"));
const TOLERANCE: Slider<Pure> =
    Slider::new(2, Range::new("tolerance", 0.02, 0.8, 0.15).log().sym("ε"));

pub(crate) const CONT_PARAMS: &[Param] = &[POINT.param, JUMP.param, TOLERANCE.param];

const F_X: Letter<Pure> = Letter::new("f(x)");
const X: Letter<Pure> = Letter::new("x");
const A: Letter<Pure> = Letter::new("a");
const X2: Letter<Pure> = Letter::new("x²");
const J_X_A: Letter<Pure> = Letter::new("j·[x > a]");
const X_A: Letter<Pure> = Letter::new("[x > a]");
const EPS: Letter<Pure> = Letter::new("ε");
const LIM_LEFT_PIECE: Letter<Pure> = Letter::new("lim, left piece");
const LIM_RIGHT_PIECE: Letter<Pure> = Letter::new("lim, right piece");

/// How far either side of a the picture and the approach reach.
const REACH: f64 = 0.6;
/// The approach's steps the picture shows, one every half second.
const SHOWN: usize = 10;
/// The approach's steps each side's value is read from.
const MEASURED: usize = 44;
/// Points the δ is checked on, either side.
const FINE: usize = 120;

/// Continuity as a form: f(x) = x² + j·[x > a], a parabola that jumps by j just past a (and
/// at a itself is a²). It is continuous at a when the values from either side come to f(a).
pub fn continuity_form() -> Form {
    let b = Build::<Pure>::new();
    let c = b.slider(POINT, A);
    let j = b.slider(JUMP, Letter::new("j"));
    let _eps = b.slider(TOLERANCE, EPS);
    let x = b.named(b.axis::<Pure>(0), X);
    let x2 = b.named(squared(&b, x), X2);
    let past = b.named(less_than(&b, c, x), X_A);
    b.hush(past);
    let jj = b.name::<Pure>(b.scaled(j, &[]), "the jump j");
    b.term(jj, "the jump");
    let jump = b.named(jj * past, J_X_A);
    b.hush(jump);
    let y = b.named(x2 + jump, F_X);
    // Left of c, f reads x²; right of c, x² + j: each side's limit is its piece's at c, both
    // the limit's own law.
    let left = b.named(approach(&b, x2, x, c, b.number(REACH / 4.)), LIM_LEFT_PIECE);
    let right = b.named(
        approach(&b, x2 + jj, x, c, b.number(REACH / 4.)),
        LIM_RIGHT_PIECE,
    );
    b.join(right, left);
    b.root(y);
    b.finish()
}

/// Continuity's own law, as a part of another lens's form: what `f` comes to as its axis `x`
/// nears its own value from either side, from `reach` away (a continuous f comes to f(x)),
/// marked there as this lens.
pub fn nears<'b, T: Unit, D: Dimension, X: Dimension>(
    b: &'b Build<T>,
    f: N<'b, D>,
    x: N<'b, X>,
    reach: N<'b, X>,
) -> N<'b, D> {
    b.part("continuity", "f as x is neared", 0., || {
        b.limit_at(f, x, x, reach)
    })
}

/// [`nears`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    nears(&b, x, x, b.number(0.1));
    b.finish()
}

fn f_at(run: &Run, x: f64) -> f64 {
    at_x(run, "f(x)", x)
}

fn step_now(run: &Run) -> usize {
    ((run.t() * 2.).floor().max(0.) as usize).min(SHOWN)
}

/// The largest δ (up to the reach) within which every value on the grid either side is within
/// `eps` of f(a); 0 when none is.
fn delta(f: impl Fn(f64) -> f64, c: f64, eps: f64) -> f64 {
    let fc = f(c);
    let holds = |d: f64| {
        (1..=FINE).all(|k| {
            let h = d * k as f64 / FINE as f64;
            size(f(c - h) - fc) < eps && size(f(c + h) - fc) < eps
        })
    };
    if holds(REACH) {
        return REACH;
    }
    if !holds(1e-9) {
        return 0.;
    }
    halved(holds, 1e-9, REACH, 50).0
}

/// What the approach measured, kept in the run's log for the settings it was made at:
/// [a, j], [ε, parts present], [from the left, from the right], [f(a), δ].
fn measure(run: &mut Run) {
    let present = run.parts_mask();
    let key = [
        [run.slider(POINT).value(), run.slider(JUMP).value()],
        [run.slider(TOLERANCE).value(), present],
    ];
    if run.log.get(..2) == Some(&key[..]) {
        return;
    }
    let (c, eps) = (run.slider(POINT).value(), run.slider(TOLERANCE).value());
    let f = |x: f64| f_at(run, x);
    let lim = Limit::of(f, Toward::At(c), REACH, MEASURED);
    let last = |s: &[[f64; 2]]| s.last().map_or(0., |p| p[1]);
    let (left, right) = match lim.verdict {
        Verdict::Settles(v) => (v, v),
        Verdict::SidesDiffer(l, r) => (l, r),
        _ => (last(&lim.below), last(&lim.above)),
    };
    let d = delta(f, c, eps);
    run.log = vec![key[0], key[1], [left, right], [f(c), d]];
}

fn cont_after(run: &mut Run) {
    measure(run);
    let k = step_now(run);
    let h = (0..k).fold(REACH, |h, _| h / 2.);
    run.here = [run.slider(POINT).value() + h, 0., 0.];
}

/// (from the left, from the right, f(a), δ).
fn measured(run: &Run) -> (f64, f64, f64, f64) {
    let g = |i: usize, k: usize| run.log.get(i).and_then(|p| p.get(k)).copied().unwrap_or(0.);
    (g(2, 0), g(2, 1), g(3, 0), g(3, 1))
}

/// The δ for `eps` worked out apart, for a − 0.6 > 0: on the left x² must stay above a² − ε,
/// on the right x² + j below a² + ε (and |j| < ε, or no δ will do).
pub(crate) fn cont_delta_law(c: f64, j: f64, eps: f64) -> f64 {
    if j.abs() >= eps {
        return 0.;
    }
    let left = c - (c * c - eps).max(0.).sqrt();
    let right = (c * c + eps - j).sqrt() - c;
    left.min(right).min(REACH)
}

fn cont_rows(run: &Run) -> Vec<Observable> {
    let (c, j, eps) = (
        run.slider(POINT).value(),
        run.slider(JUMP).value(),
        run.slider(TOLERANCE).value(),
    );
    let (_, _, fc, d) = measured(run);
    // f itself a hair right of a, its step [x > a] and all.
    let past = c + 1e-6;
    vec![
        Row::new("from the left", pure(val(run, "lim, left piece")))
            .against(pure(c * c))
            .row(),
        Row::new("from the right", pure(val(run, "lim, right piece")))
            .against(pure(c * c + j))
            .row(),
        Row::new("f just right of a", pure(f_at(run, past)))
            .against(pure(past * past + j))
            .row(),
        Row::new("f(a)", pure(fc)).against(pure(c * c)).row(),
        Row::new("δ for this ε", pure(d))
            .against(pure(cont_delta_law(c, j, eps)))
            .row(),
    ]
}

fn frame(run: &Run) -> Frame {
    let c = run.slider(POINT).value();
    let xs = (c - REACH, c + REACH);
    let pts = sample(xs.0, xs.1, 60, |x| f_at(run, x));
    Frame::new(xs, room(pts.iter().map(|p| p[1])))
}

fn cont_draw(run: &Run, stage: &mut Stage) {
    let (c, eps) = (run.slider(POINT).value(), run.slider(TOLERANCE).value());
    let (left, right, fc, d) = measured(run);
    let fr = frame(run);
    fr.level_band(stage, fc - eps, fc + eps, ink::GOLD, 0.16);
    if d > 0. {
        fr.width_band(stage, c - d, c + d, ink::COOL, 0.14);
    }
    fr.axes(stage);
    for (lo, hi) in [(c - REACH, c - 1e-4), (c + 1e-4, c + REACH)] {
        let pts = sample(lo, hi, 100, |x| f_at(run, x));
        fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    }
    // Where each side comes to, and the value at c itself.
    if (right - fc).abs() > 1e-6 {
        stage.ring(fr.at([c, right]), 0.012, 0.004, ink::WARM, 0.95, 0.2);
    }
    if (left - fc).abs() > 1e-6 {
        stage.ring(fr.at([c, left]), 0.012, 0.004, ink::COOL, 0.95, 0.2);
    }
    stage.disc(fr.at([c, fc]), 0.011, ink::INK, 1., 0.6);
    let edge = fr.at([c + REACH, fc]);
    stage.tag(
        [edge[0] + 0.01, edge[1]],
        format!("f(a) ± {}", crate::short(eps)),
        ink::GOLD,
        Anchor::Start,
    );
    let top = fr.at([c, fr.y.1]);
    stage.tag(
        [top[0], top[1] - 0.02],
        if d > 0. {
            format!("δ = {}", crate::short(d))
        } else {
            "no δ".to_owned()
        },
        ink::COOL,
        Anchor::Middle,
    );
    let k = step_now(run);
    for i in 0..=k {
        let h = REACH * 0.5f64.powi(i as i32);
        let newest = i == k;
        let r = if newest { 0.013 } else { 0.007 };
        for (x, col) in [(c - h, ink::COOL), (c + h, ink::WARM)] {
            stage.disc(
                fr.at([x, f_at(run, x)]),
                r,
                col,
                0.95,
                if newest { 0.8 } else { 0.2 },
            );
        }
    }
}

fn cont_plot(run: &Run) -> Plot {
    let c = run.slider(POINT).value();
    let (left, right, fc, _) = measured(run);
    let side = |s: f64| -> Vec<[f64; 2]> {
        (0..=SHOWN)
            .map(|i| [i as f64, f_at(run, c + s * REACH * 0.5f64.powi(i as i32))])
            .collect()
    };
    let (below, above) = (side(-1.), side(1.));
    Plot {
        x: Axis::new("steps of halving", 0., SHOWN as f64),
        y: Axis::around(
            "f(x)",
            below
                .iter()
                .chain(&above)
                .map(|p| p[1])
                .chain([left, right, fc]),
        ),
        series: vec![
            Series::measured("from the left", Trace::Dots, below, ink::COOL),
            Series::measured("from the right", Trace::Dots, above, ink::WARM),
            Series::theory("f(a)", Trace::Level, vec![[0., fc]]),
        ],
    }
}

fn cont_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let c = run.slider(POINT).value();
    let fr = frame(run);
    let x = run.here[0];
    let on = |x: f64| fr.at([x, f_at(run, x).clamp(fr.y.0, fr.y.1)]);
    let (_, right, fc, _) = measured(run);
    algebra::places(
        run,
        &[
            F_X.at(on(x)),
            X.at(fr.at([x, fr.y.0])),
            A.at(fr.at([c, fr.y.0])),
            X2.at(on(c - REACH * 0.7)),
            J_X_A.at(fr.at([c, (right + fc) / 2.])),
            X_A.at(on(c + REACH * 0.7)),
            EPS.at(fr.at([c + REACH, fc])),
            LIM_LEFT_PIECE.at(fr.at([c - REACH * 0.15, fc])),
            LIM_RIGHT_PIECE.at(fr.at([c + REACH * 0.15, right])),
        ],
    )
}

pub static CONTINUITY_SPEC: Spec = Spec {
    after: Some(cont_after),
    ..Spec::new(
        continuity_form,
        cont_rows,
        cont_draw,
        cont_plot,
        cont_places,
    )
};

pub const CONTINUITY: Lens = Lens {
    formula: Some("continuity"),
    params: CONT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Approach again"),
    ..crate::math::spine::lens_of("continuity", |_| formed(&CONTINUITY_SPEC, CONT_PARAMS))
};
