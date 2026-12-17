use crate::algebra::{self, Build, Complex, Form, Letter, Run, Spec};
use crate::math::algebra::quadratic_roots;
use crate::math::differential::restoring;
use crate::math::number::{formed, size_of, square_root, squared};
use crate::math::series::e_to_the;
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const PULL: Slider<Pure> = Slider::new(0, Range::new("pull", 1., 4., 2.5).sym("ω"));
const DAMPING: Slider<Pure> = Slider::new(1, Range::new("damping", 0., 2., 0.25).sym("ζ"));

pub(crate) const CHAR_PARAMS: &[Param] = &[PULL.param, DAMPING.param];

const LAMBDA_1: Letter<Pure> = Letter::new("λ₁");
const LAMBDA_2: Letter<Pure> = Letter::new("λ₂");
const M: Letter<Pure> = Letter::new("m");
const Y: Letter<Pure> = Letter::new("y");
const Y_PRIME2: Letter<Pure> = Letter::new("y″");
const MINUS_2_ZETA_OMEGA_Y_PRIME: Letter<Pure> = Letter::new("−2ζω·y′");
const MINUS_OMEGA_2_Y: Letter<Pure> = Letter::new("−ω²·y");

/// How fast a swing held back by `drag` on a mass `m` dies, b/(2m): the characteristic
/// equation's lens and its entry both compute through it.
fn half_drag<'b, T: crate::units::Unit, A, B>(
    b: &'b Build<T>,
    drag: crate::algebra::N<'b, A>,
    m: crate::algebra::N<'b, B>,
) -> crate::algebra::N<'b, <A as crate::units::Per<B>>::Out>
where
    A: crate::units::Per<B>,
    <A as crate::units::Per<B>>::Out:
        crate::units::Times<crate::units::One, Out = <A as crate::units::Per<B>>::Out>,
{
    drag / m * b.number(0.5)
}

/// The characteristic equation as a form: y'' + 2ζω·y' + ω²·y = 0 from y = 1 at rest, the
/// pull −ω²·y the oscillator's own law (ω² the power's), by small steps of v = ∫a dt and
/// y = ∫v dt; and the roots of λ² + 2ζω·λ + ω² = 0, m ± √(m² − ω²) with m = −ζω, a typed
/// complex pair: real apart when m² > ω², a turning pair m ± i·√(ω² − m²) when it is less (the
/// size by order's own law, the root by the roots').
pub fn characteristic_form() -> Form {
    let b = Build::<Pure>::new();
    let w = b.param::<Pure>(0, "ω");
    let z = b.param::<Pure>(1, "ζ");
    let one = b.number(1.);
    let y = b.named(b.integral::<Pure>(Some(one)), Y);
    let v = b.name::<Pure>(b.integral::<Pure>(None), "y′");
    let two = b.number(2.);
    let w2 = b.name::<Pure>(squared(&b, w), "ω²");
    let drag = b.named(-(two * z * w * v), MINUS_2_ZETA_OMEGA_Y_PRIME);
    b.mark(drag, "the damping", 0., None);
    let pull = b.named(restoring(&b, w2, y), MINUS_OMEGA_2_Y);
    let a = b.named(drag + pull, Y_PRIME2);
    b.feed(v, a);
    b.feed(y, v);
    // The roots: √|m² − ω²| apart along the real line when m² > ω², else across it.
    let m = b.named(-half_drag(&b, two * z * w, one), M);
    let d = b.name::<Pure>(m * m - w2, "m² − ω²");
    let r = b.name::<Pure>(square_root(&b, size_of(&b, d)), "√|m² − ω²|");
    let real = b.name::<Pure>(b.less(w2, m * m), "[ω² < m²]");
    let apart = b.name::<Pure>(r * real, "√(m² − ω²)");
    let turn = b.name::<Pure>(r * (one - real), "√(ω² − m²)");
    Complex::new(m + apart, turn).shown::<Pure, Pure>(&b, "λ₁");
    Complex::new(m - apart, -turn).shown::<Pure, Pure>(&b, "λ₂");
    b.root(y);
    b.finish()
}

/// y(t) by the closed form from the roots, worked out apart for each kind: turning (ζ < 1),
/// critical (ζ = 1) and apart (ζ > 1), from y = 1 at rest; apart from every law.
fn exact(run: &Run, t: f64) -> f64 {
    let (w, z) = (run.get_param(0), run.get_param(1));
    let m = -z * w;
    let d = m * m - w * w;
    if d.abs() < 1e-12 {
        (1. - m * t) * (m * t).exp()
    } else if d < 0. {
        let wd = (-d).sqrt();
        (m * t).exp() * ((wd * t).cos() - m / wd * (wd * t).sin())
    } else {
        let r = d.sqrt();
        let (l1, l2) = (m + r, m - r);
        // c₁ + c₂ = 1, c₁λ₁ + c₂λ₂ = 0.
        let c1 = -l2 / (l1 - l2);
        c1 * (l1 * t).exp() + (1. - c1) * (l2 * t).exp()
    }
}

fn char_after(run: &mut Run) {
    run.steps.method = Method::Rk4;
    run.steps.h = crate::step!(0.01);
    run.steps.what = ("y", crate::units::Measure::PURE);
}

/// y now as the real part of e^(λt) mixed to start at 1 at rest, e^(λt) by Euler's formula (its
/// own law) while the roots turn; the closed form otherwise.
fn by_euler_formula(run: &Run) -> f64 {
    let (w, z, t) = (run.get_param(0), run.get_param(1), run.t());
    let m = -z * w;
    let d = m * m - w * w;
    if d < 0. {
        let wd = (-d).sqrt();
        let [re, im] = e_to_the([m * t, wd * t]);
        re - m / wd * im
    } else {
        exact(run, t)
    }
}

/// The larger root's real part of λ² + 2ζω·λ + ω² = 0, by the quadratic's own law.
fn by_quadratic(run: &Run) -> f64 {
    let (w, z) = (run.get_param(0), run.get_param(1));
    quadratic_roots(1., 2. * z * w, w * w)[0][0]
}

fn char_rows(run: &Run) -> Vec<Observable> {
    let w = run.get_param(0);
    let (m, apart, turn) = (
        val(run, "m"),
        val(run, "√(m² − ω²)"),
        val(run, "√(ω² − m²)"),
    );
    // λ₁·λ₂ and λ₁ + λ₂ from the pair, against the equation's own numbers.
    let product = (m + apart) * (m - apart) + turn * turn;
    vec![
        Row::new(
            "λ₁'s real part, the quadratic's root",
            pure(by_quadratic(run)),
        )
        .against(pure(val(run, "m") + val(run, "√(m² − ω²)")))
        .row(),
        Row::new("y by e to the λt", pure(by_euler_formula(run)))
            .against(pure(val(run, "y")))
            .row(),
        Row::new("y", run.q(Y))
            .against(pure(exact(run, run.steps.t)))
            .row(),
        Row::new("λ₁·λ₂", pure(product)).against(pure(w * w)).row(),
        Row::new("λ₁ + λ₂", pure(2. * m)).row(),
    ]
}

/// The window of time shown, and the roots' plane beside it.
fn to(t0: f64, t: f64, y: f64) -> [f32; 2] {
    [(0.5 + 1.0 * (t - t0) / 8.) as f32, (0.5 - 0.3 * y) as f32]
}

const ROOTS: ([f32; 2], f32) = ([0.25, 0.5], 0.05);

fn char_draw(run: &Run, stage: &mut Stage) {
    // The roots in their plane: on the circle of radius ω while they turn.
    let (mid, k) = ROOTS;
    let w = run.get_param(0);
    stage.line(
        [mid[0] - 0.22, mid[1]],
        [mid[0] + 0.08, mid[1]],
        0.0013,
        ink::DIM,
        1.,
        0.,
    );
    stage.line(
        [mid[0], mid[1] - 0.24],
        [mid[0], mid[1] + 0.24],
        0.0013,
        ink::DIM,
        1.,
        0.,
    );
    stage.ring(mid, k * w as f32, 0.0012, ink::WALL, 1., 0.);
    let (m, apart, turn) = (
        val(run, "m"),
        val(run, "√(m² − ω²)"),
        val(run, "√(ω² − m²)"),
    );
    for (re, im, c) in [(m + apart, turn, ink::GOLD), (m - apart, -turn, ink::COOL)] {
        let at = [(mid[0] + k * re as f32).max(0.02), mid[1] - k * im as f32];
        stage.disc(at, 0.011, c, 1., 0.8);
    }
    stage.tag(
        [mid[0], mid[1] + 0.28],
        "λ₁, λ₂",
        ink::MUTED,
        Anchor::Middle,
    );
    // y in time, and the closed form.
    let t0 = (run.t() - 7.).max(0.);
    stage.line(
        to(t0, t0, 0.),
        to(t0, t0 + 8., 0.),
        0.0015,
        ink::DIM,
        1.,
        0.,
    );
    let law: Vec<[f32; 2]> = crate::curve(t0, run.t(), 160, |t| exact(run, t))
        .iter()
        .map(|p| to(t0, p[0], p[1]))
        .collect();
    stage.path(&law, 0.0016, ink::INK, 0.55, 0.);
    let y: Vec<[f32; 2]> = run
        .history_of(Y)
        .iter()
        .filter(|p| p[0] >= t0)
        .map(|p| to(t0, p[0], p[1]))
        .collect();
    stage.path(&y, 0.0035, ink::GOLD, 0.95, 0.4);
    stage.disc(to(t0, run.t(), val(run, "y")), 0.012, ink::GOLD, 1., 0.8);
}

fn char_plot(run: &Run) -> Plot {
    let mut p = run.steps.plot_first();
    p.y = Axis::new("y", -1.2, 1.2);
    let law = run.steps.trace().into_iter();
    let law = law.map(|[t, _]| [t, exact(run, t)]).collect();
    p.series.push(Series::theory("law", Trace::Line, law));
    p.series
        .push(Series::theory("rest", Trace::Level, vec![[0., 0.]]));
    p
}

fn char_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (mid, k) = ROOTS;
    let (m, apart, turn) = (
        val(run, "m"),
        val(run, "√(m² − ω²)"),
        val(run, "√(ω² − m²)"),
    );
    let t0 = (run.t() - 7.).max(0.);
    let y = val(run, "y");
    algebra::places(
        run,
        &[
            LAMBDA_1.at([mid[0] + k * (m + apart) as f32, mid[1] - k * turn as f32]),
            LAMBDA_2.at([mid[0] + k * (m - apart) as f32, mid[1] + k * turn as f32]),
            M.at([mid[0] + k * m as f32, mid[1]]),
            Y.at(to(t0, run.t(), y)),
            Y_PRIME2.at(to(t0, run.t() - 0.3, y)),
            MINUS_2_ZETA_OMEGA_Y_PRIME.at(to(t0, run.t(), 0.9)),
            MINUS_OMEGA_2_Y.at(to(t0, run.t(), -0.9)),
        ],
    )
}

pub static CHARACTERISTIC_SPEC: Spec = Spec {
    after: Some(char_after),
    ..Spec::new(
        characteristic_form,
        char_rows,
        char_draw,
        char_plot,
        char_places,
    )
};

pub const CHARACTERISTIC: Lens = Lens {
    formula: Some("characteristic-equation"),
    params: CHAR_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Let go again"),
    ..crate::math::spine::lens_of("characteristic", |_| {
        formed(&CHARACTERISTIC_SPEC, CHAR_PARAMS)
    })
};

/// The characteristic equation's own law, as a part of another lens's form: how fast a swing
/// held back by `drag` on a mass `m` dies away, the real part b/(2m) of the roots of
/// m·λ² + b·λ + k = 0, marked there as this lens.
pub fn decay_rate<'b, T: crate::units::Unit, A, B>(
    b: &'b Build<T>,
    drag: crate::algebra::N<'b, A>,
    m: crate::algebra::N<'b, B>,
) -> crate::algebra::N<'b, <A as crate::units::Per<B>>::Out>
where
    A: crate::units::Per<B>,
    <A as crate::units::Per<B>>::Out:
        crate::units::Times<crate::units::One, Out = <A as crate::units::Per<B>>::Out>,
{
    b.part("characteristic", "how fast the swing dies", 0., || {
        half_drag(b, drag, m)
    })
}

/// [`decay_rate`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    decay_rate(&b, b.number(0.4), b.number(2.));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("characteristic");

/// The characteristic equation's own law, as a law called: the two roots of a·r² + b·r + c = 0
/// as (re, im), the larger real part (or the positive imaginary part) first (the quadratic's own
/// law).
pub fn characteristic_roots(a: f64, b: f64, c: f64) -> [[f64; 2]; 2] {
    LAW.gives(quadratic_roots(a, b, c))
}
