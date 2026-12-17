use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, sample};
use crate::math::algebra::summed;
use crate::math::calculus::{area_under, by_antiderivative, limit_far_of, nears};
use crate::math::number::{formed, to_the_real};
use crate::math::{counted, finite, pure};
use crate::units::Pure;
use crate::units::count::Pieces;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POWER: Slider<Pure> = Slider::new(0, Range::new("power", 0.5, 3., 2.).sym("p"));

pub(crate) const IMP_INT_PARAMS: &[Param] = &[POWER.param];

const AREA_FROM_1_TO_R: Letter<Pure> = Letter::new("area from 1 to R");
const PIECE_K: Letter<Pure> = Letter::new("piece k");
const T_MINUS_P: Letter<Pure> = Letter::new("t^(−p)");
const T_MINUS_P_AS_T_NEARS_1: Letter<Pure> = Letter::new("t^(−p) as t nears 1");
const TWO_TO_K_MINUS_1: Letter<Pure> = Letter::new("2^(k−1)");
const K: Letter<Pure> = Letter::new("K");

/// Pieces the picture adds, one every 0.4 s.
const SHOWN: usize = 12;
/// The far end the far row reads: R = 2^FAR.
const FAR: f64 = 40.;
/// Doublings of the count of pieces the limit is read over (up to 2^STEPS pieces).
const STEPS: usize = 9;

/// An improper integral as a form: ∫₁ᴿ t⁻ᵖ dt as R grows without end, added piece by piece,
/// each piece the area from 2ᵏ⁻¹ to 2ᵏ (a definite integral over a span it can read well).
/// Each piece is 2^(1−p) times the one before, so the pieces shrink, and their sum settles,
/// only when p > 1.
pub fn improper_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(POWER, Letter::new("p"));
    let count = b.named(b.axis::<Pure>(0), K);
    let t = b.name::<Pure>(b.axis::<Pure>(1), "t");
    let body = b.named(to_the_real(&b, t, -p), T_MINUS_P);
    let (k, two) = (b.index(), b.number(2.));
    let lo = b.named(to_the_real(&b, two, k - b.number(1.)), TWO_TO_K_MINUS_1);
    let hi = b.name::<Pure>(to_the_real(&b, two, k), "2^k");
    b.join(hi, lo);
    // Each piece's area by the integral's own law, all of them added by the sums'.
    let piece = b.named(area_under(&b, body, t, lo, hi), PIECE_K);
    let total = b.named(summed(&b, count, piece), AREA_FROM_1_TO_R);
    // No jump where the area starts: near t = 1 (the second axis read at 1), t^(−p) comes to
    // its value there, continuity's own law.
    b.named(nears(&b, body, t, b.number(0.5)), T_MINUS_P_AS_T_NEARS_1);
    b.root(total);
    b.finish()
}

/// The area from 1 to 2ᴷ, from the form.
fn total_at(run: &Run, k: f64) -> f64 {
    run.value_of(AREA_FROM_1_TO_R, [k.round(), 0., 0.])
}

/// The piece from 2ᵏ⁻¹ to 2ᵏ: the area to 2ᵏ less the area to 2ᵏ⁻¹.
fn piece(run: &Run, k: usize) -> f64 {
    total_at(run, k as f64) - total_at(run, k as f64 - 1.)
}

/// What the pieces come to, kept for the settings it was read at: [p, parts], [value,
/// settled (1) or not (0)].
fn imp_after(run: &mut Run) {
    let present = run.parts_mask();
    let key = [run.slider(POWER).value(), present];
    if run.log.first() != Some(&key) {
        // What the areas come to as R grows, by the limit's own law.
        let found = match limit_far_of(|k| total_at(run, k), 1., STEPS) {
            Some(v) => [v, 1.],
            None => [total_at(run, (0..STEPS).fold(1., |k, _| k * 2.)), 0.],
        };
        run.log = vec![key, found];
    }
    run.here = [pieces_now(run) as f64, 1., 0.];
}

fn pieces_now(run: &Run) -> usize {
    ((run.t() / 0.4).floor().max(0.) as usize).min(SHOWN)
}

/// The area from 1 to R worked out apart: (R^(1−p) − 1)/(1 − p), or ln R at p = 1.
pub(crate) fn imp_area_law(p: f64, r_log2: f64) -> f64 {
    let ln_r = r_log2 * std::f64::consts::LN_2;
    if (p - 1.).abs() < 1e-12 {
        ln_r
    } else {
        (((1. - p) * ln_r).exp() - 1.) / (1. - p)
    }
}

fn imp_rows(run: &Run) -> Vec<Observable> {
    let p = run.slider(POWER).value();
    let [v, settled] = run.log.get(1).copied().unwrap_or([0., 0.]);
    let mut out = vec![
        Row::new("area from 1 to R = 2⁴⁰", pure(total_at(run, FAR)))
            .against(pure(imp_area_law(p, FAR)))
            .row(),
    ];
    // A limit only where the areas settled; a last area that did not is not what it comes to.
    out.push(match (p > 1., settled > 0.5) {
        (true, true) => Row::new("what it comes to as R grows", pure(v))
            .against(pure(1. / (p - 1.)))
            .row(),
        // The limit's code found none by R = 2⁵¹². Its law leaves a tail past R of
        // R^(1−p) of the whole: under a thousandth it should have settled (none found);
        // more, not yet (waiting, as at p = 1.001, still 70 % short).
        (true, false) => {
            let row = Row::new("what it comes to as R grows", pure(v))
                .against(pure(1. / (p - 1.)))
                .row();
            let far = (0..STEPS).fold(1., |k: f64, _| k * 2.);
            if 2f64.powf(-far * (p - 1.)) < 1e-3 {
                row.found_none()
            } else {
                row.waiting()
            }
        }
        (false, _) => Row::new("the area to R = 2⁵¹², no limit", pure(v)).row(),
    });
    // Read where the row means it, t near 1, whatever the picture's place now.
    let near = run.value_of(T_MINUS_P_AS_T_NEARS_1, [0., 1., 0.]);
    out.push(
        Row::new("t^(−p) as t nears 1", pure(finite(near)))
            .against(pure(1.))
            .row(),
    );
    // The first piece, ∫₁² t^(−p) dt, by the fundamental theorem's own code (F(2) − F(1), F
    // the antiderivative t^(1−p)/(1 − p), or ln t at p = 1), against the area worked out
    // apart.
    let big_f = |t: f64| {
        if (p - 1.).abs() < 1e-12 {
            t.ln()
        } else {
            t.powf(1. - p) / (1. - p)
        }
    };
    out.push(
        match by_antiderivative(|t| run.value_of(T_MINUS_P, [0., t, 0.]), big_f, 1., 2.) {
            Some(a) => Row::new("∫₁² t^(−p) dt, by the fundamental theorem", pure(a))
                .against(pure(imp_area_law(p, 1.)))
                .checks("fundamental-theorem")
                .row(),
            None => Row::new("∫₁² t^(−p) dt, by the fundamental theorem", pure(0.))
                .against(pure(imp_area_law(p, 1.)))
                .checks("fundamental-theorem")
                .row()
                .found_none(),
        },
    );
    let k = pieces_now(run);
    out.push(Row::new("pieces so far", counted::<Pieces>(k as f64)).row());
    out.push(Row::new("area to R now", pure(total_at(run, k as f64))).row());
    out
}

/// The curve and the area so far, on the left.
const CURVE: Frame = Frame::in_box([0.12, 0.15], [0.8, 0.85], (0.8, 8.5), (0., 1.1));

/// The tower of pieces on the right, as tall as the most it reaches.
fn tower_frame(run: &Run) -> Frame {
    let p = run.slider(POWER).value();
    let top = total_at(run, SHOWN as f64).max(if p > 1. { 1. / (p - 1.) } else { 0. });
    Frame::in_box(
        [1.0, 0.15],
        [1.3, 0.85],
        (0., 1.),
        (0., top.min(40.) * 1.08),
    )
}

fn imp_draw(run: &Run, stage: &mut Stage) {
    let p = run.slider(POWER).value();
    let k = pieces_now(run);
    let fr = CURVE;
    let body = |t: f64| run.value_of(T_MINUS_P, [0., t, 0.]);
    // The area under t⁻ᵖ from 1 to R = 2ᵏ (as far as the window shows), each piece its own shade.
    let r = 2f64.powi(k as i32);
    for j in 0..120 {
        let t = 1. + (fr.x.1 - 1.) * (f64::from(j) + 0.5) / 120.;
        if t > r {
            break;
        }
        let shade = if (t.log2().floor() as i64) % 2 == 0 {
            ink::GREEN
        } else {
            ink::COOL
        };
        stage.line(fr.at([t, 0.]), fr.at([t, body(t)]), 0.003, shade, 0.4, 0.);
    }
    fr.axes(stage);
    let pts = sample(0.85, fr.x.1, 160, body);
    fr.curve(stage, &pts, 0.003, ink::VIOLET, 0.95);
    // The tower: each piece stacked on the ones before, toward the limit when there is one.
    let tw = tower_frame(run);
    let mut base = 0.;
    for j in 1..=k {
        let h = piece(run, j);
        let shade = if j % 2 == 1 { ink::GREEN } else { ink::COOL };
        if base + h > tw.y.1 {
            break;
        }
        stage.rect(
            tw.at([0.15, base + h]),
            tw.at([0.85, base]),
            0.002,
            shade,
            0.55,
            0.2,
        );
        base += h;
    }
    stage.line(tw.at([0., 0.]), tw.at([1., 0.]), 0.002, ink::MUTED, 0.9, 0.);
    if p > 1. {
        let l = 1. / (p - 1.);
        stage.line(tw.at([0., l]), tw.at([1., l]), 0.002, ink::GOLD, 0.9, 0.3);
        let q = tw.at([1., l]);
        stage.tag(
            [q[0] + 0.01, q[1]],
            format!("1/(p − 1) = {}", crate::short(l)),
            ink::GOLD,
            Anchor::Start,
        );
    }
    let q = tw.at([0.5, base]);
    stage.tag(
        [q[0], q[1] - 0.03],
        crate::short(base),
        ink::INK,
        Anchor::Middle,
    );
    stage.tag(
        [fr.min[0], fr.min[1] - 0.04],
        format!("R = 2^{k} = {}", crate::short(r)),
        ink::INK,
        Anchor::Start,
    );
}

/// The area to R = 2ᴷ for each K, against (R^(1−p) − 1)/(1 − p).
fn imp_plot(run: &Run) -> Plot {
    let p = run.slider(POWER).value();
    let measured: Vec<[f64; 2]> = (0..=24)
        .map(|k| [f64::from(k), total_at(run, f64::from(k))])
        .collect();
    let law: Vec<[f64; 2]> = (0..=96)
        .map(|j| {
            let k = f64::from(j) / 4.;
            [k, imp_area_law(p, k)]
        })
        .collect();
    Plot {
        x: Axis::new("doublings of R", 0., 24.),
        y: Axis::fit("area from 1 to R", law.iter().map(|q| q[1])),
        series: vec![
            Series::measured("pieces added", Trace::Dots, measured, ink::GREEN),
            Series::theory("(R^(1−p) − 1)/(1 − p)", Trace::Line, law),
        ],
    }
}

fn imp_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = CURVE;
    let tw = tower_frame(run);
    let k = pieces_now(run).max(1);
    let base = total_at(run, k as f64);
    let lo = 2f64.powi(k as i32 - 1).min(fr.x.1);
    let body = |t: f64| run.value_of(T_MINUS_P, [0., t, 0.]);
    algebra::places(
        run,
        &[
            AREA_FROM_1_TO_R.at(tw.at([0.5, base.min(tw.y.1)])),
            PIECE_K.at(tw.at([0.5, (base - piece(run, k) / 2.).min(tw.y.1)])),
            T_MINUS_P.at(fr.at([1.5, body(1.5)])),
            T_MINUS_P_AS_T_NEARS_1.at(fr.at([1., body(1.)])),
            TWO_TO_K_MINUS_1.at(fr.at([lo, 0.])),
            K.at(fr.at([fr.x.1, 0.])),
        ],
    )
}

pub static IMPROPER_SPEC: Spec = Spec {
    after: Some(imp_after),
    ..Spec::new(improper_form, imp_rows, imp_draw, imp_plot, imp_places)
};

pub const IMPROPER: Lens = Lens {
    formula: Some("improper-integral"),
    params: IMP_INT_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From one piece again"),
    ..crate::math::spine::lens_of("improper", |_| formed(&IMPROPER_SPEC, IMP_INT_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("improper");

/// The improper integral's own law, as a law called: ∫ₐ^∞ f, the integral's own law over
/// [a, a + L] as L doubles, until what the next doubling adds is too small to see (at most
/// 2⁴⁰ along).
pub fn to_infinity(f: impl Fn(f64) -> f64, a: f64) -> f64 {
    let area_of = crate::math::calculus::area_of;
    let mut total = area_of(&f, a, a + 1., 400);
    let mut reach = 1.;
    for _ in 0..40 {
        let more = area_of(&f, a + reach, a + 2. * reach, 400);
        total += more;
        reach *= 2.;
        if crate::math::number::size(more) <= 1e-10 * crate::math::number::size(total).max(1e-300) {
            break;
        }
    }
    LAW.gives(total)
}
