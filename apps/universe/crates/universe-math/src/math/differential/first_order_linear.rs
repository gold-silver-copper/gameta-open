use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::calculus::grown_in;
use crate::math::differential::separated;
use crate::math::number::formed;
use crate::math::trigonometry::cosine;
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const DECAY: Slider<Pure> = Slider::new(0, Range::new("decay", 0.1, 0.8, 0.4).sym("p"));
const PUSH: Slider<Pure> = Slider::new(1, Range::new("push", 0.5, 2., 1.2).sym("q"));
const BEAT_OF_THE_PUSH: Slider<Pure> =
    Slider::new(2, Range::new("beat of the push", 0.3, 2., 1.).sym("ω"));

pub(crate) const FOL_PARAMS: &[Param] = &[DECAY.param, PUSH.param, BEAT_OF_THE_PUSH.param];

const Y: Letter<Pure> = Letter::new("y");
const DY_OVER_DT: Letter<Pure> = Letter::new("dy/dt");
const Q_COS_OMEGA_T: Letter<Pure> = Letter::new("q·cos ωt");
const MINUS_P_Y: Letter<Pure> = Letter::new("−p·y");
const MU: Letter<Pure> = Letter::new("μ");
const MU_Y: Letter<Pure> = Letter::new("μ·y");
const Y0_PLUS_INT_MU_Q_COS_OMEGA_T_DT: Letter<Pure> = Letter::new("y₀ + ∫μ·q·cos ωt dt");

/// Where y starts.
const Y0: f64 = 1.5;

/// The pull back −p·y on `y`, and the rate q − p·y it leaves of the push `q`: the first-order
/// linear equation's lens and its entry both compute through it.
fn driven<'b, P, D, Q>(p: N<'b, P>, q: N<'b, Q>, y: N<'b, D>) -> (N<'b, Q>, N<'b, Q>)
where
    P: crate::units::Times<D, Out = Q>,
    Q: crate::units::Dimension,
{
    let decay = -(p * y);
    (decay, q + decay)
}

/// A first-order linear equation as a form: dy/dt + p·y = q·cos ωt (the cosine's own law), from
/// y₀; and its integrating factor μ = e^(pt) (growth's own law), with which μ·y is the start and the push times μ
/// added up: μ·y = y₀ + ∫μ·q·cos ωt dt; μ is also the separable μ′ = p·μ separated (its own
/// law, a row).
pub fn first_order_linear_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.param::<Pure>(0, "p");
    let q = b.param::<Pure>(1, "q");
    let w = b.param::<Pure>(2, "ω");
    let y0 = b.constant::<Pure>(Y0, "y₀");
    let t = b.t();
    let y = b.named(b.integral::<Pure>(Some(y0)), Y);
    let push = b.named(q * cosine(&b, w * t), Q_COS_OMEGA_T);
    let (decay, rate) = driven(p, push, y);
    b.named(decay, MINUS_P_Y);
    b.mark(decay, "the decay", 0., None);
    let rate = b.named(rate, DY_OVER_DT);
    b.feed(y, rate);
    let mu = b.named(grown_in(&b, b.number(1.), p, t), MU);
    let gathered = b.named(
        b.integral::<Pure>(Some(y0)),
        Y0_PLUS_INT_MU_Q_COS_OMEGA_T_DT,
    );
    b.feed(gathered, mu * push);
    b.named(mu * y, MU_Y);
    b.root(y);
    b.finish()
}

/// y(t) by the closed form, worked apart from every law: q·(p·cos ωt + ω·sin ωt)/(p² + ω²) +
/// (y₀ − q·p/(p² + ω²))·e^(−pt).
fn exact(run: &Run, t: f64) -> f64 {
    let (p, q, w) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let d = p * p + w * w;
    q * (p * (w * t).cos() + w * (w * t).sin()) / d + (Y0 - q * p / d) * (-p * t).exp()
}

fn fol_after(run: &mut Run) {
    run.steps.method = Method::Rk4;
    run.steps.h = crate::step!(0.02);
    run.steps.what = ("y", crate::units::Measure::PURE);
}

/// The integrating factor as the separable μ′ = p·μ from 1, by the separable equation's own
/// law.
fn separated_mu(run: &Run) -> f64 {
    let p = run.get_param(0);
    separated(|_| p, |m| m, 1., 0., run.t())
}

fn fol_rows(run: &Run) -> Vec<Observable> {
    vec![
        Row::new("y", run.q(Y))
            .against(pure(exact(run, run.steps.t)))
            .row(),
        Row::new("μ·y", run.q(MU_Y))
            .against(pure(val(run, "y₀ + ∫μ·q·cos ωt dt")))
            .row(),
        Row::new("μ by separating μ′ = p·μ", pure(separated_mu(run)))
            .against(pure(val(run, "μ")))
            .row(),
        Row::new("μ", run.q(MU))
            .against(pure((run.get_param(0) * run.t()).exp()))
            .row(),
    ]
}

fn to(t0: f64, t: f64, y: f64) -> [f32; 2] {
    [
        (0.12 + 1.36 * (t - t0) / 12.) as f32,
        (0.5 - 0.38 * y / 2.5) as f32,
    ]
}

fn fol_draw(run: &Run, stage: &mut Stage) {
    let t0 = (run.t() - 10.).max(0.);
    stage.line(
        to(t0, t0, 0.),
        to(t0, t0 + 12., 0.),
        0.0015,
        ink::DIM,
        1.,
        0.,
    );
    stage.line(to(t0, t0, -2.5), to(t0, t0, 2.5), 0.0015, ink::DIM, 1., 0.);
    let push: Vec<[f32; 2]> = run
        .history_of(Q_COS_OMEGA_T)
        .iter()
        .map(|p| to(t0, p[0], p[1]))
        .collect();
    stage.path(&push, 0.0018, ink::COOL, 0.6, 0.);
    let law: Vec<[f32; 2]> = crate::curve(t0, run.t(), 120, |t| exact(run, t))
        .iter()
        .map(|p| to(t0, p[0], p[1]))
        .collect();
    stage.path(&law, 0.0016, ink::INK, 0.55, 0.);
    let y: Vec<[f32; 2]> = run
        .history_of(Y)
        .iter()
        .map(|p| to(t0, p[0], p[1]))
        .collect();
    stage.path(&y, 0.0035, ink::GOLD, 0.95, 0.4);
    let t = run.t();
    stage.disc(to(t0, t, val(run, "y")), 0.012, ink::GOLD, 1., 0.8);
    stage.tag(
        [0.12, to(t0, t0, -2.3)[1]],
        format!("μ = {}", crate::short(val(run, "μ"))),
        ink::VIOLET,
        Anchor::Start,
    );
}

fn fol_plot(run: &Run) -> Plot {
    let mut p = run.steps.plot_first();
    p.y = Axis::new("y", -2.5, 2.5);
    let law = run.steps.trace().into_iter();
    let law = law.map(|[t, _]| [t, exact(run, t)]).collect();
    p.series.push(Series::theory("law", Trace::Line, law));
    p.series
        .push(Series::theory("rest", Trace::Level, vec![[0., 0.]]));
    p
}

fn fol_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let t0 = (run.t() - 10.).max(0.);
    let t = run.t();
    let y = val(run, "y");
    algebra::places(
        run,
        &[
            Y.at(to(t0, t, y)),
            DY_OVER_DT.at(to(t0, t - 0.4, y)),
            Q_COS_OMEGA_T.at(to(t0, t, val(run, "q·cos ωt"))),
            MINUS_P_Y.at(to(t0, t, -y * 0.5)),
            MU.at(to(t0, t0 + 1., -2.2)),
            MU_Y.at(to(t0, t0 + 3., -2.2)),
            Y0_PLUS_INT_MU_Q_COS_OMEGA_T_DT.at(to(t0, t0 + 5., -2.2)),
        ],
    )
}

pub static FIRST_ORDER_LINEAR_SPEC: Spec = Spec {
    h: crate::step!(0.02),
    after: Some(fol_after),
    ..Spec::new(
        first_order_linear_form,
        fol_rows,
        fol_draw,
        fol_plot,
        fol_places,
    )
};

pub const FIRST_ORDER_LINEAR: Lens = Lens {
    formula: Some("first-order-linear"),
    params: FOL_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("first-order-linear", |_| {
        formed(&FIRST_ORDER_LINEAR_SPEC, FOL_PARAMS)
    })
};

/// The first-order linear equation's own law, as a part of another lens's form: the rate
/// y′ = q − p·y of a quantity `y` driven by `q` and pulled back at the rate `p`, marked there
/// as this lens.
pub fn first_order<'b, T: crate::units::Unit, P, D, Q>(
    b: &'b Build<T>,
    p: crate::algebra::N<'b, P>,
    q: crate::algebra::N<'b, Q>,
    y: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, Q>
where
    P: crate::units::Times<D, Out = Q>,
    Q: crate::units::Dimension,
{
    b.part("first-order-linear", "driven, and pulled back", 0., || {
        driven(p, q, y).1
    })
}

/// [`first_order`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    first_order(&b, k(0.5), k(1.), k(0.2));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("first-order-linear");

/// The first-order linear equation's own law, as a law called: y at `t` of y′ = q − p·y from
/// y₀ (p and q steady), q/p + (y₀ − q/p)·e^(−p·t) (the exponential's own law); y₀ + q·t when
/// p is 0.
pub fn solved_first_order(p: f64, q: f64, y0: f64, t: f64) -> f64 {
    if p == 0. {
        // No pull back: the push only adds up.
        return LAW.gives(y0 + q * t);
    }
    let target = q / p;
    LAW.gives(target + (y0 - target) * crate::math::functions::exp(-p * t))
}

/// The same law, said as relaxing: from `y0` toward `target` at the rate `rate`,
/// target + (y₀ − target)·e^(−rate·t).
pub fn relaxed_to(y0: f64, target: f64, rate: f64, t: f64) -> f64 {
    LAW.gives(target + (y0 - target) * crate::math::functions::exp(-rate * t))
}
