use crate::algebra::{self, Build, Complex, Form, Letter, Run, Spec};
use crate::math::differential::{characteristic_roots, restoring};
use crate::math::number::formed;
use crate::math::trigonometry::{complex_times, cosine};
use crate::math::{pure, radians, val};
use crate::units::{Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const BEAT_OF_THE_DRIVE: Slider<Pure> =
    Slider::new(0, Range::new("beat of the drive", 0.5, 4., 1.8).sym("ω"));
const DAMPING: Slider<Pure> = Slider::new(1, Range::new("damping", 0.05, 1., 0.15).sym("ζ"));
const DRIVE: Slider<Pure> = Slider::new(2, Range::new("drive", 0.5, 2., 1.).sym("F"));

pub(crate) const DD_PARAMS: &[Param] = &[BEAT_OF_THE_DRIVE.param, DAMPING.param, DRIVE.param];

const Y_F_OVER_Z: Letter<Pure> = Letter::new("Y = F/Z");
const Z: Letter<Pure> = Letter::new("Z");
const LAG: Letter<Radian> = Letter::new("lag");
const F_COS_OMEGA_T: Letter<Pure> = Letter::new("F·cos ωt");
const Y: Letter<Pure> = Letter::new("y");
const Y_PRIME2: Letter<Pure> = Letter::new("y″");
const MINUS_2_ZETA_OMEGA_0_Y_PRIME: Letter<Pure> = Letter::new("−2ζω₀·y′");
const TWO_ZETA_OMEGA0_OMEGA: Letter<Pure> = Letter::new("2ζω₀ω");

/// The pull's own beat.
const W0: f64 = 2.;

/// The drag −b·v on a swing moving at `v`: damping's lens and its entry both compute through it.
fn held_back<'b, A: crate::units::Times<V>, V>(
    drag: crate::algebra::N<'b, A>,
    v: crate::algebra::N<'b, V>,
) -> crate::algebra::N<'b, <A as crate::units::Times<V>>::Out> {
    -(drag * v)
}

/// Damping and driving as a form: y'' + 2ζω₀·y' + ω₀²·y = F·cos ωt from rest (the cosine's own
/// law; the drag damping's own, the pull the oscillator's), by small steps;
/// and the steady answer by complex numbers: Y = F/Z with Z = (ω₀² − ω²) + i·2ζω₀ω (typed),
/// its size the swing and its angle the lag behind the drive.
pub fn damped_driven_form() -> Form {
    let b = Build::<Pure>::new();
    let w = b.param::<Pure>(0, "ω");
    let z = b.param::<Pure>(1, "ζ");
    let f = b.param::<Pure>(2, "F");
    let w0 = b.constant::<Pure>(W0, "ω₀");
    let t = b.t();
    let y = b.named(b.integral::<Pure>(None), Y);
    let v = b.name::<Pure>(b.integral::<Pure>(None), "y′");
    let two = b.number(2.);
    let drive = b.named(f * cosine(&b, w * t), F_COS_OMEGA_T);
    let drag = b.named(held_back(two * z * w0, v), MINUS_2_ZETA_OMEGA_0_Y_PRIME);
    b.mark(drag, "the damping", 0., None);
    let w02 = b.constant::<Pure>(W0 * W0, "ω₀²");
    let pull = b.name::<Pure>(restoring(&b, w02, y), "−ω₀²·y");
    let a = b.named(drive + drag + pull, Y_PRIME2);
    b.feed(v, a);
    b.feed(y, v);
    let re = b.name::<Pure>(w02 - w * w, "ω₀² − ω²");
    let im = b.named(two * z * w0 * w, TWO_ZETA_OMEGA0_OMEGA);
    b.mark(im, "the damping in Z", 0., None);
    Complex::new(re, im).shown::<Pure, Pure>(&b, "Z");
    // F/Z = F·Z̄/|Z|².
    let size2 = b.name::<Pure>(re * re + im * im, "|Z|²");
    let yre = b.name::<Pure>(f * re / size2, "Re Y");
    let yim = b.name::<Pure>(-(f * im) / size2, "Im Y");
    // Y's card stands for its parts.
    for n in [re, size2, yre, yim] {
        b.hush(n);
    }
    let yc = Complex::new(yre, yim).shown::<Pure, Pure>(&b, "Y = F/Z");
    b.name::<Pure>(yc.abs(&b), "|Y|");
    b.named(-yc.arg(&b), LAG);
    b.root(y);
    b.finish()
}

/// The steady swing and lag, worked out apart: F/√((ω₀² − ω²)² + (2ζω₀ω)²) and the angle of
/// (ω₀² − ω², 2ζω₀ω).
fn steady(run: &Run) -> (f64, f64) {
    let (w, z, f) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let (re, im) = (W0 * W0 - w * w, 2. * z * W0 * w);
    (f / re.hypot(im), im.atan2(re))
}

fn dd_after(run: &mut Run) {
    run.steps.method = Method::Rk4;
    run.steps.h = crate::step!(0.01);
    run.steps.what = ("y", crate::units::Measure::PURE);
}

/// The last whole swing of y, from its run; none before one is whole.
fn swing(run: &Run) -> Option<f64> {
    run.form
        .named("y")
        .and_then(|i| run.swing(i))
        .map(|s| s.amplitude)
}

/// How fast the start's own swing dies, −Re λ of λ² + 2ζω₀·λ + ω₀² = 0, by the characteristic
/// equation's own law.
fn dying(run: &Run) -> f64 {
    let z = run.get_param(1);
    let [first, _] = characteristic_roots(1., 2. * z * W0, W0 * W0);
    -first[0]
}

/// Y times Z, back to the drive F (the complex product's own law).
fn back_to_drive(run: &Run) -> f64 {
    let y = [val(run, "Re Y"), val(run, "Im Y")];
    let z = [val(run, "ω₀² − ω²"), val(run, "2ζω₀ω")];
    complex_times(y, z)[0]
}

fn dd_rows(run: &Run) -> Vec<Observable> {
    let (amp, lag) = steady(run);
    vec![
        Row::new("Y·Z, back to the drive", pure(back_to_drive(run)))
            .against(pure(run.get_param(2)))
            .row(),
        Row::new("how fast the start's swing dies", pure(dying(run)))
            .against(pure(run.get_param(1) * W0))
            .row(),
        // The steady swing, judged once the start's own swing has died to a hundredth,
        // e^(−ζω₀t) < 1/100; waiting before (and before a whole swing is measured).
        match swing(run) {
            Some(s) if run.steps.t * run.get_param(1) * W0 > 100f64.ln() => {
                Row::new("swing of y", pure(s)).against(pure(amp)).row()
            }
            s => Row::new("swing of y", pure(s.unwrap_or(0.)))
                .against(pure(amp))
                .row()
                .waiting(),
        },
        Row::new("|Y|", run.q(Letter::<Pure>::new("|Y|")))
            .against(pure(amp))
            .row(),
        Row::new("lag", run.q(LAG)).against(radians(lag)).row(),
    ]
}

/// The turning arrows' middle and size, and the time window's place.
const WHEEL: ([f32; 2], f32) = ([0.32, 0.5], 0.13);

fn to(t0: f64, t: f64, y: f64) -> [f32; 2] {
    [(0.62 + 0.86 * (t - t0) / 8.) as f32, (0.5 - 0.3 * y) as f32]
}

fn dd_draw(run: &Run, stage: &mut Stage) {
    // The drive and the steady answer as arrows turning at ω, the answer behind by the lag.
    let (mid, k) = WHEEL;
    let w = run.get_param(0);
    let th = w * run.t();
    let f = run.get_param(2);
    let (amp, lag) = (val(run, "|Y|"), val(run, "lag"));
    stage.ring(mid, k, 0.0012, ink::WALL, 1., 0.);
    let tip = |r: f64, a: f64| {
        [
            mid[0] + k * (r * a.cos()) as f32,
            mid[1] - k * (r * a.sin()) as f32,
        ]
    };
    stage.arrow(mid, tip(f / 2., th), 0.003, ink::COOL, 0.95, 0.3);
    stage.arrow(mid, tip(amp, th - lag), 0.004, ink::GOLD, 0.95, 0.4);
    stage.tag(tip(f / 2. * 1.3, th), "drive", ink::COOL, Anchor::Middle);
    stage.tag(
        tip(amp * 1.25 + 0.1, th - lag),
        "Y",
        ink::GOLD,
        Anchor::Middle,
    );
    // y in time beside the steady answer's shadow.
    let t0 = (run.t() - 7.).max(0.);
    stage.line(
        to(t0, t0, 0.),
        to(t0, t0 + 8., 0.),
        0.0015,
        ink::DIM,
        1.,
        0.,
    );
    let law: Vec<[f32; 2]> = crate::curve(t0, run.t(), 160, |t| amp * (w * t - lag).cos())
        .iter()
        .map(|p| to(t0, p[0], p[1]))
        .collect();
    stage.path(&law, 0.0016, ink::INK, 0.5, 0.);
    let y: Vec<[f32; 2]> = run
        .history_of(Y)
        .iter()
        .filter(|p| p[0] >= t0)
        .map(|p| to(t0, p[0], p[1]))
        .collect();
    stage.path(&y, 0.0035, ink::GOLD, 0.95, 0.4);
    stage.disc(to(t0, run.t(), val(run, "y")), 0.012, ink::GOLD, 1., 0.8);
}

/// The swing against the beat: the measured one where the drive is now, and the curve.
fn dd_plot(run: &Run) -> Plot {
    let (z, f) = (run.get_param(1), run.get_param(2));
    let curve = crate::curve(0.5, 4., 140, |w| {
        f / (W0 * W0 - w * w).hypot(2. * z * W0 * w)
    });
    Plot {
        x: Axis::new("beat of the drive ω", 0.5, 4.),
        y: Axis::fit("swing", curve.iter().map(|p| p[1])),
        series: vec![
            Series::theory("F/|Z|", Trace::Line, curve),
            Series::measured(
                "swing of y",
                Trace::Dots,
                swing(run)
                    .map(|s| [run.get_param(0), s])
                    .into_iter()
                    .collect(),
                ink::GOLD,
            ),
        ],
    }
}

fn dd_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (mid, k) = WHEEL;
    let th = run.get_param(0) * run.t();
    let (amp, lag) = (val(run, "|Y|"), val(run, "lag"));
    let a = th - lag;
    let t0 = (run.t() - 7.).max(0.);
    let y = val(run, "y");
    algebra::places(
        run,
        &[
            Y_F_OVER_Z.at([
                mid[0] + k * (amp * a.cos()) as f32,
                mid[1] - k * (amp * a.sin()) as f32,
            ]),
            Z.at([mid[0], mid[1] + k]),
            LAG.at([mid[0] + k * 0.5, mid[1]]),
            F_COS_OMEGA_T.at([
                mid[0] + k * 0.5 * th.cos() as f32,
                mid[1] - k * 0.5 * th.sin() as f32,
            ]),
            Y.at(to(t0, run.t(), y)),
            Y_PRIME2.at(to(t0, run.t() - 0.3, y)),
            MINUS_2_ZETA_OMEGA_0_Y_PRIME.at(to(t0, run.t(), 1.2)),
            TWO_ZETA_OMEGA0_OMEGA.at([mid[0], mid[1] - k]),
        ],
    )
}

pub static DAMPED_DRIVEN_SPEC: Spec = Spec {
    after: Some(dd_after),
    ..Spec::new(damped_driven_form, dd_rows, dd_draw, dd_plot, dd_places)
};

pub const DAMPED_DRIVEN: Lens = Lens {
    formula: Some("damped-driven"),
    params: DD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("damped-driven", |_| formed(&DAMPED_DRIVEN_SPEC, DD_PARAMS))
};

/// Damping's own law, as a part of another lens's form: the drag −b·v on a swing moving at
/// `v`, marked there as this lens.
pub fn damping<'b, T: crate::units::Unit, A, V>(
    b: &'b Build<T>,
    drag: crate::algebra::N<'b, A>,
    v: crate::algebra::N<'b, V>,
) -> crate::algebra::N<'b, <A as crate::units::Times<V>>::Out>
where
    A: crate::units::Times<V>,
{
    b.part("damped-driven", "the drag on the swing", 0., || {
        held_back(drag, v)
    })
}

/// [`damping`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    damping(&b, b.number(0.3), b.number(2.));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("damped-driven");

/// The driven swing's own law, as a law called: once its ringing dies, how far a swing of
/// natural rate `omega0` held back at the rate `gamma` swings when driven at `omega` with
/// F/m = `f_over_m`: (F/m)/√((ω₀² − ω²)² + (γ·ω)²) (the long side by Pythagoras's own law).
pub fn steady_amplitude(f_over_m: f64, omega0: f64, omega: f64, gamma: f64) -> f64 {
    let miss = omega0 * omega0 - omega * omega;
    LAW.gives(f_over_m / crate::math::trigonometry::long_side(miss, gamma * omega))
}
