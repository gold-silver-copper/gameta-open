use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::number::{
    caption, formed, given, held_on, one_part, paper, real_power, root, root_of, to_the_real,
    values_with,
};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the base, and the power's top and bottom.
const BASE: Slider<Pure> = Slider::new(0, Range::new("base", 0.5, 4., 2.).sym("a"));
const TOP: Slider<Pure> = Slider::new(1, Range::new("power's top", -6., 6., 3.).whole().sym("m"));
const BOTTOM: Slider<Pure> =
    Slider::new(2, Range::new("power's bottom", 1., 4., 2.).whole().sym("n"));

pub(crate) const EXP_PARAMS: &[Param] = &[BASE.param, TOP.param, BOTTOM.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const P: Letter<Pure> = Letter::new("m");
const QL: Letter<Pure> = Letter::new("n");
const INV: Letter<Pure> = Letter::new("1/n");
const ROOT: Letter<Pure> = Letter::new("a^(1/n)");
const LADDER: Letter<Pure> = Letter::new("(a^(1/n))^m");
const PQ: Letter<Pure> = Letter::new("m/n");
const DIRECT: Letter<Pure> = Letter::new("a^(m/n)");

/// A fractional power as a form: the n-th root of a, closed in on (the root's own steps),
/// taken to the m (the power's own law), (a^(1/n))^m; and a^(m/n) in one, m/n being m times
/// one n-th part (the fractions' own law), which it is; a negative m takes the root's
/// reciprocal instead.
pub fn exponent_laws_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(BASE, A);
    let p = f.slider(TOP, P);
    let q = f.slider(BOTTOM, QL);
    let inv = f.named(one_part(&f, q), INV);
    let (root, ladder) = rungs(&f, a, p, q);
    f.named(root, ROOT);
    let ladder = f.named(ladder, LADDER);
    let pq = f.named(p * inv, PQ);
    let direct = f.named(to_the_real(&f, a, pq), DIRECT);
    f.join(direct, ladder);
    f.root(ladder);
    f.finish()
}

/// The n-th root of `a` (a > 0, n whole), closed in on (the root's own steps), and it taken
/// to the m (the power's own law, m any real), (a^(1/n))^m.
fn rungs<'b, T: Unit>(
    f: &'b Build<T>,
    a: N<'b, One>,
    m: N<'b, One>,
    n: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let r = root(f, a, n, f.number(ROOT_STEPS));
    (r, to_the_real(f, r, m))
}

/// The exponent laws' own law, as a part of another lens's form: `a` (above 0) to the m/n,
/// the n-th root of a (n whole) taken to the m, (a^(1/n))^m, marked there as this lens.
pub fn to_the_rational<'b, T: Unit>(
    f: &'b Build<T>,
    a: N<'b, One>,
    m: N<'b, One>,
    n: N<'b, One>,
) -> N<'b, One> {
    f.part("exponent-laws", "the root, to the m", 1., || {
        rungs(f, a, m, n).1
    })
}

/// [`to_the_rational`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    to_the_rational(&f, f.number(8.), f.number(2.), f.number(3.));
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("exponent-laws");

/// The exponent laws' own law, as a law called: `a` (above 0) to the m/n, the n-th root of
/// a (the root's own law) taken to the m (the power's own law).
pub fn rational_power_of(a: f64, m: f64, n: u32) -> f64 {
    LAW.gives(real_power(root_of(a, n), m))
}

/// The steps the n-th root is closed in on by: from a below 4, within a part in a billion
/// after a dozen.
const ROOT_STEPS: f64 = 40.;

/// The rungs of the root, (a^(1/q))^p, and a^(p/q) in one, each against a^(p/q) by hand; the
/// root to the q against a.
fn exp_rows(run: &Run) -> Vec<Observable> {
    let (a, p, q) = (run.slider(BASE), run.slider(TOP), run.slider(BOTTOM));
    let law = given::<Pure>(a.value().powf(p.value() / q.value()));
    vec![
        Row::new("(a^(1/n))^m", run.q(LADDER)).against(law).row(),
        Row::new("a^(m/n)", run.q(DIRECT)).against(law).row(),
        Row::new(
            "the root to the n",
            given(run.q(ROOT).value().powf(q.value())),
        )
        .against(a)
        .row(),
        Row::new("m/n", run.q(PQ)).row(),
    ]
}

/// The form's ladder value with its top set to `p`.
fn ladder_at(run: &Run, p: f64) -> f64 {
    values_with(run, 1, p)
        .get(run.form.root)
        .copied()
        .unwrap_or(f64::NAN)
}

const XS: (f64, f64) = (-3.2, 3.2);

/// The heights: from 0 to the most the curve reaches over the box.
fn top(run: &Run) -> f64 {
    let a = run.get_param(0);
    a.powf(XS.1).max(a.powf(XS.0)).clamp(2., 70.)
}

/// The graph paper: the powers across, 0 to [`top`] up.
fn frame(run: &Run) -> Frame {
    Frame::in_box([0.12, 0.14], [1.48, 0.78], XS, (0., top(run)))
}

fn g(run: &Run, p: [f64; 2]) -> [f32; 2] {
    held_on(&frame(run), p)
}

fn exp_draw(run: &Run, stage: &mut Stage) {
    let (a, p, q) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let fr = frame(run);
    paper(stage, &fr);
    // Every power with this bottom, j/q, from the form: whole powers big, the rest small.
    let qn = q.round().max(1.);
    let reach = (3. * qn) as i32;
    for j in -reach..=reach {
        let v = ladder_at(run, f64::from(j));
        let x = f64::from(j) / qn;
        let whole = j % qn as i32 == 0;
        stage.disc(
            g(run, [x, v]),
            if whole { 0.011 } else { 0.006 },
            if whole { ink::VIOLET } else { ink::DIM },
            0.95,
            if whole { 0.4 } else { 0. },
        );
        if whole && (j / qn as i32).abs() <= 3 {
            stage.tag(
                [g(run, [x, 0.])[0], fr.max[1] + 0.05],
                format!("{}", j / qn as i32),
                ink::MUTED,
                Anchor::Middle,
            );
        }
    }
    // The ladder from 1: each rung the root again (or its reciprocal), p rungs.
    let steps = p.abs().round() as i32;
    let dir = if p < 0. { -1. } else { 1. };
    for j in 0..steps {
        let (u, v) = (dir * f64::from(j), dir * f64::from(j + 1));
        let (pu, pv) = (
            g(run, [u / qn, ladder_at(run, u)]),
            g(run, [v / qn, ladder_at(run, v)]),
        );
        // A low arc above the curve from one rung to the next.
        let arc: Vec<[f32; 2]> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.;
                let lift = 0.05 * 4. * t * (1. - t);
                [
                    pu[0] + (pv[0] - pu[0]) * t,
                    pu[1] + (pv[1] - pu[1]) * t - lift,
                ]
            })
            .collect();
        stage.path(&arc, 0.0022, ink::GOLD, 0.85, 0.2);
    }
    let v = run.get("(a^(1/n))^m");
    let at_v = g(run, [p / qn, v]);
    stage.line(at_v, g(run, [p / qn, 0.]), 0.0015, ink::GOLD, 0.7, 0.);
    stage.disc(at_v, 0.015, ink::GOLD, 1., 0.9);
    caption(
        stage,
        [fr.min[0], 0.86],
        format!(
            "{}^({}/{}) = {}",
            crate::short(a),
            crate::short(p),
            crate::short(qn),
            crate::short(v)
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn exp_plot(run: &Run) -> Plot {
    let (a, q) = (run.get_param(0), run.get_param(2).round().max(1.));
    let reach = (3. * q) as i32;
    let pts: Vec<[f64; 2]> = (-reach..=reach)
        .map(|j| [f64::from(j) / q, ladder_at(run, f64::from(j))])
        .collect();
    Plot {
        x: Axis::new("power", XS.0, XS.1),
        y: Axis::new("a to the power", 0., top(run)),
        series: vec![
            Series::measured("rungs of the root", Trace::Dots, pts, ink::VIOLET),
            Series::law("a to the x", XS.0, XS.1, 80, |x| a.powf(x)),
        ],
    }
}

fn exp_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (p, q) = (run.get_param(1), run.get_param(2).round().max(1.));
    let v = run.get("(a^(1/n))^m");
    let first = ladder_at(run, if p < 0. { -1. } else { 1. });
    algebra::places(
        run,
        &[
            LADDER.at(g(run, [p / q, v])),
            ROOT.at(g(run, [p.signum() / q, first])),
            A.at(g(run, [1., run.get_param(0)])),
            PQ.at(g(run, [p / q, 0.])),
            DIRECT.at([0.22, 0.86]),
        ],
    )
}

pub static EXPONENT_LAWS_SPEC: Spec =
    Spec::new(exponent_laws_form, exp_rows, exp_draw, exp_plot, exp_places);

pub const EXPONENT_LAWS: Lens = Lens {
    formula: Some("rational-exponent"),
    params: EXP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("exponent-laws", |_| formed(&EXPONENT_LAWS_SPEC, EXP_PARAMS))
};
