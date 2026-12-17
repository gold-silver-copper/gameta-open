//! The energy a wave on a string carries, made of its formulas: the wave
//! y = A·sin(2π(x/λ − f·t)) runs at v = √(T/μ), so each piece moves at ∂y/∂t = −v·∂y/∂x;
//! a metre of string holds ½μ(∂y/∂t)² + ½T(∂y/∂x)², the energy of its motion and of its
//! stretch. Added up over a wavelength, E = ∫₀^λ (…) dx, and carried on a wavelength each
//! turn, P = E·f: ½μω²A²v.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::area_under;
use crate::math::number::squared;
use crate::math::vector_calculus::{partial_of, slope_along};
use crate::phys::oscillations::swing_energy;
use crate::phys::waves::{speed_on, travelling};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const FREQUENCY: Slider<Hertz> = Slider::new(0, Range::new("frequency", 2., 12., 5.));
const HEIGHT: Slider<Millimetre> = Slider::new(1, Range::new("height", 2., 15., 6.));
const MASS_A_METRE: Slider<GramPerMetre> =
    Slider::new(2, Range::new("mass a metre", 5., 100., 20.).log());

pub const WAVE_ENERGY_PARAMS: &[Param] = &[FREQUENCY.param, HEIGHT.param, MASS_A_METRE.param];

/// The string's tension, N; its length shown, m; where the power through it is watched, m.
const TENSION: f64 = 60.;
const SHOWN: f64 = 12.;
const WATCH: f64 = 3.;

/// The letters of the form, each with the unit it is read in.
const F: Letter<Hertz> = Letter::new("f");
const A: Letter<Millimetre> = Letter::new("y_max");
const MU: Letter<GramPerMetre> = Letter::new("μ");
const T: Letter<Newton> = Letter::new("T");
const V: Letter<MetrePerSecond> = Letter::new("v");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const Y: Letter<Millimetre> = Letter::new("y");
const SLOPE: Letter<Pure> = Letter::new("∂y/∂x");
const MOVING: Letter<MillimetrePerSecond> = Letter::new("∂y/∂t");
const E: Letter<Millijoule> = Letter::new("E");
const P: Letter<Milliwatt> = Letter::new("P");
const CARRIED: Letter<Milliwatt> = Letter::new("½μω²A²v");

/// The power a sine wave carries along a string: ½μω²A²v.
pub fn wave_power(
    mu: Q<GramPerMetre>,
    f: Q<Hertz>,
    a: Q<Millimetre>,
    v: Q<MetrePerSecond>,
) -> Q<Milliwatt> {
    let omega = f * TAU;
    (mu * omega * omega * a * a * v * 0.5).to()
}

/// The energy on one wavelength of it: ½μω²A²λ.
pub fn wavelength_energy(
    mu: Q<GramPerMetre>,
    f: Q<Hertz>,
    a: Q<Millimetre>,
    lambda: Q<Metre>,
) -> Q<Millijoule> {
    let omega = f * TAU;
    (mu * omega * omega * a * a * lambda * 0.5).to()
}

/// The power a wave carries at the speed `v`, its height squared `a2`, the pull back per
/// height per length `k` (μω² on a string, ε₀ for light's field): ½·k·A²·v.
fn carried_in<'b, K, A2>(
    b: &'b Build<Second>,
    k: N<'b, K>,
    a2: N<'b, A2>,
    v: N<'b, Velocity>,
) -> N<'b, <<K as Times<A2>>::Out as Times<Velocity>>::Out>
where
    K: Times<A2>,
    <K as Times<A2>>::Out: Times<Velocity>,
{
    b.mul(b.scaled(b.mul(k, a2), &[b.number(0.5)]), v)
}

/// What a wave carries: the pull back `K` times the height `A` squared, times a speed.
type Carried<K, A> = <<K as Times<<A as Times<A>>::Out>>::Out as Times<Velocity>>::Out;

/// A wave's energy's own law, as a part of another lens's form: the mean power a wave of
/// height `a` carries at the speed `v`, ½·k·A²·v, `k` its pull back per height per length (μω²
/// on a string; ε₀ for light's field, giving W/m²), marked there as this lens.
pub fn mean_carried<'b, K, A>(
    b: &'b Build<Second>,
    k: N<'b, K>,
    a: N<'b, A>,
    v: N<'b, Velocity>,
) -> N<'b, Carried<K, A>>
where
    A: Times<A>,
    K: Times<<A as Times<A>>::Out>,
    <K as Times<<A as Times<A>>::Out>>::Out: Times<Velocity>,
{
    b.entry("wave-energy", || {
        let p = carried_in(b, k, squared(b, a), v);
        b.mark(p, "the power carried, ½·k·A²·v", 0., Some("wave-energy"));
        p
    })
}

/// [`mean_carried`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let k = b.constant::<Pascal>(1e3, "μω²");
    mean_carried(
        &b,
        k,
        b.constant::<Metre>(0.01, "A"),
        b.constant::<MetrePerSecond>(50., "v"),
    );
    b.finish()
}

static LAW: Law = Law::new("wave-energy");

/// A wave's energy's own law, as a law called: the mean power carried by a wave of height `a`
/// at the speed `v`, ½·k·A²·v, `k` its pull back per height per length (SI units).
pub fn carried(k: f64, a: f64, v: f64) -> f64 {
    LAW.gives(0.5 * k * a * a * v)
}

/// v = √(T/μ) (a string wave's own), λ = v/f, y = A·sin(2π(x/λ − f·t)) (a travelling wave's);
/// E = ∫₀^λ ½μ(∂y/∂t)² + ½T(∂y/∂x)² dx (the slope the partial derivative's, its squares power's,
/// the sum the integral's); P = E·f; and the power carried, ½·μω²·A²·v.
pub fn wave_energy_form() -> Form {
    let b = Build::<Second>::new();
    let f = b.slider(FREQUENCY, F);
    let a = b.slider(HEIGHT, A);
    let mu_g = b.slider(MASS_A_METRE, MU);
    let t = b.constant_as(TENSION, T);
    // Grams a metre as kilograms a metre.
    let mu = b.mul(mu_g, b.convert(1e-3));
    let v = b.named(speed_on(&b, t, mu), V);
    let lambda = b.named(v / f, LAMBDA);
    let x = b.axis::<Metre>(0);
    let y = b.named(travelling(&b, a, x, lambda, f), Y);
    // Millimetres a metre as a pure slope.
    let slope = b.named(b.mul(partial_of(&b, y, x), b.convert(1e-3)), SLOPE);
    // Metres a second as millimetres a second.
    let moving = b.named(
        b.mul(b.mul(b.number(-1.), b.mul(v, slope)), b.convert(1e3)),
        MOVING,
    );
    let half = b.number(0.5);
    let pieces = squared(&b, slope);
    let moving2 = squared(&b, moving);
    b.join(moving2, pieces);
    // ½μ(∂y/∂t)², mm²/s² as m²/s², and ½T(∂y/∂x)²: joules a metre.
    let motion = b.mul(half, b.mul(mu, b.mul(moving2, b.convert(1e-6))));
    let stretch = b.mul(half, b.mul(t, pieces));
    let density = b.sum(&[motion, stretch]);
    let zero = b.constant::<Metre>(0., "0");
    b.hush(zero);
    let whole = area_under(&b, density, x, zero, lambda);
    // Joules as millijoules.
    let e = b.named(b.mul(whole, b.convert(1e3)), E);
    let p = b.named(b.mul(e, f), P);
    // The power carried by the law: μω² the pull back, the height in metres; W as mW.
    let omega = b.mul(b.number(TAU), f);
    let omega2 = squared(&b, omega);
    let a2 = squared(&b, b.mul(a, b.convert(1e-3)));
    b.join(omega2, pieces);
    b.join(a2, pieces);
    let carried = carried_in(&b, b.mul(mu, omega2), a2, v);
    b.named(b.mul(carried, b.convert(1e3)), CARRIED);
    b.root(p);
    b.finish()
}

/// The power through the watched place now, mW: the pull of the string's slope there times
/// how fast it moves, −T·∂y/∂x·∂y/∂t, the slope read off the wave by the partial derivative's
/// own law and the wave going the way x grows, ∂y/∂t = −v·∂y/∂x.
fn through(run: &Run) -> f64 {
    let Some(y) = run.form.named(Y.name) else {
        return 0.;
    };
    // Millimetres a metre as a pure slope.
    let s = 1e-3 * slope_along(|p| run.value_at(y, p), [WATCH, 0., 0.], 0);
    // Metres a second as millimetres a second; N · 1 · mm/s is mW.
    let moving = -run.q(V).value() * s * 1e3;
    -run.q(T).value() * s * moving
}

/// The power through the watched place each step, kept for the last two seconds.
fn after(run: &mut Run) {
    let t = run.t();
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    // A step of no time keeps nothing more.
    let now = [t, through(run)];
    crate::kit::timed(&mut run.log, now);
    run.log.retain(|p| p[0] >= t - 2.);
    // The cards are read at the watched place.
    run.here = [WATCH, 0., 0.];
}

/// The mean power through the watched place over the whole turns kept.
fn mean_through(run: &Run) -> Option<f64> {
    let period = 1. / run.q(F).value().max(1e-9);
    let (first, last) = (run.log.first()?, run.log.last()?);
    let turns = ((last[0] - first[0]) / period).floor();
    (turns >= 1.).then(|| {
        let from = last[0] - turns * period;
        let kept: Vec<f64> = run
            .log
            .iter()
            .filter(|p| p[0] > from)
            .map(|p| p[1])
            .collect();
        kept.iter().sum::<f64>() / kept.len().max(1) as f64
    })
}

/// The height the slider sets (the law reads it there, not from the form, where the wave
/// can be taken away).
fn height_set(run: &Run) -> Q<Millimetre> {
    run.slider(HEIGHT)
}

fn rows(run: &Run) -> Vec<Observable> {
    // The speed and the wavelength apart, for the law: v = √(T/μ), λ = v/f.
    let (mu, f, a) = (run.q(MU), run.q(F), height_set(run));
    let v = super::string_speed(run.q(T), mu);
    let law = wave_power(mu, f, a, v);
    // Each piece of a wavelength swings as a body on a spring: its energy ½·m·ω²·A² (a
    // swing's own), m the wavelength's mass μ·λ, against the cards' energy on a wavelength.
    let lambda: Q<Metre> = (v / f).to();
    let swinging = swing_energy(
        (mu * lambda).to::<Kilogram>().value(),
        f.value() * TAU,
        a.to::<Metre>().value(),
    );
    let mut out = vec![
        Row::new("energy on a wavelength, from the cards", run.q(E))
            .against(wavelength_energy(mu, f, a, lambda))
            .row(),
        // The law's number, in joules (SI by construction).
        Row::new(
            "energy on a wavelength, its pieces' swing",
            Q::<Joule>::from_si(swinging).to::<Millijoule>(),
        )
        .against(run.q(E))
        .row(),
        Row::new("power carried, from the cards", run.q(P))
            .against(law)
            .row(),
    ];
    if let Some(p) = mean_through(run) {
        // The power through the place is read in milliwatts (1e-3 W).
        let measured = Q::<Milliwatt>::from_si(p * 1e-3);
        out.push(
            Row::new("power through a place, measured", measured)
                .against(law)
                .row(),
        );
        // The wave energy's own law on the cards, ½·μω²·A²·v, against the power measured
        // through the place.
        out.push(
            Row::new("½·μω²·A²·v, from the cards", run.q(CARRIED))
                .against(measured)
                .row(),
        );
    }
    out
}

/// The string on the stage: its ends and middle height; stage units a metre and a mm.
const STRING: (f32, f32, f32) = (0.08, 1.52, 0.42);
const PER_MM: f32 = 0.012;

fn stage_x(x: f64) -> f32 {
    STRING.0 + (STRING.1 - STRING.0) * (x / SHOWN) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let y = STRING.2;
    let lambda = run.q(LAMBDA).value();
    algebra::places(
        run,
        &[
            F.at([0.12, y - 0.3]),
            A.at([stage_x(WATCH) - 0.12, y - 0.22]),
            MU.at([0.25, y - 0.3]),
            T.at([STRING.1 - 0.05, y - 0.3]),
            V.at([stage_x(WATCH + 1.5), y - 0.3]),
            LAMBDA.at([stage_x(lambda / 2.), y + 0.3]),
            Y.at([stage_x(WATCH + 0.5), y - 0.15]),
            SLOPE.at([stage_x(WATCH), y + 0.16]),
            MOVING.at([stage_x(WATCH) + 0.08, y + 0.22]),
            E.at([stage_x(lambda / 2.), y + 0.2]),
            P.at([stage_x(WATCH) + 0.12, y - 0.3]),
            CARRIED.at([stage_x(WATCH) + 0.3, y - 0.3]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The string as the form has it, brighter where a metre of it holds more energy; one
    // wavelength from the left end bracketed; the watched place marked with the power
    // through it now.
    let y = STRING.2;
    let Some(root) = run.form.named(Y.name) else {
        return;
    };
    let slope = run.form.named(SLOPE.name);
    let n = 600;
    let mut pts = Vec::with_capacity(n + 1);
    let mut glow = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let x = i as f64 * SHOWN / n as f64;
        pts.push([
            stage_x(x),
            y - PER_MM * run.value_at(root, [x, 0., 0.]) as f32,
        ]);
        glow.push(slope.map_or(0., |s| run.value_at(s, [x, 0., 0.]).powi(2)));
    }
    let most = glow.iter().copied().fold(1e-12, f64::max);
    kit::glow_path(stage, &pts, kit::pen::FINE, ink::COOL, 0.7);
    for (w, g) in pts.windows(2).zip(&glow) {
        if let [p, q] = w {
            let share = (g / most) as f32;
            stage.line(
                *p,
                *q,
                kit::pen::LINE,
                ink::GOLD,
                0.15 + 0.8 * share,
                share * 0.5,
            );
        }
    }
    let lambda = run.q(LAMBDA).value();
    let top = y - PER_MM * run.q(A).value() as f32 - 0.05;
    for x in [0., lambda] {
        stage.line(
            [stage_x(x), top],
            [stage_x(x), top + 0.02],
            kit::pen::HAIR,
            ink::GOLD,
            0.9,
            0.,
        );
    }
    stage.line(
        [stage_x(0.), top],
        [stage_x(lambda), top],
        kit::pen::HAIR,
        ink::GOLD,
        0.9,
        0.,
    );
    stage.tag(
        [stage_x(lambda / 2.), top - 0.02],
        format!(
            "{} mJ on {lambda} m",
            crate::short(run.q(E).value()),
            lambda = crate::short(lambda)
        ),
        ink::GOLD,
        Anchor::Middle,
    );
    let w = stage_x(WATCH);
    stage.line(
        [w, y - 0.2],
        [w, y + 0.2],
        kit::pen::HAIR,
        ink::GREEN,
        0.8,
        0.,
    );
    stage.tag(
        [w, y + 0.24],
        format!("{} mW through here now", crate::short(through(run))),
        ink::GREEN,
        Anchor::Middle,
    );
    kit::note(stage, format!("{} s", crate::short(run.t())));
}

fn plot(run: &Run) -> Plot {
    // The power carried against the frequency, by the law, and where the string is (the speed
    // apart, √(T/μ)).
    let (mu, a) = (run.q(MU), height_set(run));
    let v = super::string_speed(run.q(T), mu);
    let law = move |f: Q<Hertz>| wave_power(mu, f, a, v);
    Graph::<Hertz, Milliwatt>::new(
        Axis::new("frequency", 0., 12.),
        Axis::new("power carried", 0., law(Q::new(12.)).value() * 1.05),
    )
    .law(law)
    .measured(
        "measured",
        Trace::Dots,
        // The kernel's number is in SI by construction.
        mean_through(run).map(|p| (run.q(F), Q::from_si(p * 1e-3))),
        ink::GREEN,
    )
    .done()
}

pub static WAVE_ENERGY_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(wave_energy_form, rows, draw, plot, places)
};

pub const WAVE_ENERGY: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("intensity"),
    offer: Some(offered),
    params: WAVE_ENERGY_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("wave-energy", "4D", |_| {
        Box::new(Algebra::new(&WAVE_ENERGY_SPEC, WAVE_ENERGY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&WAVE_ENERGY_SPEC, WAVE_ENERGY_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(3 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    fn off(a: &Algebra, name: &str) -> f64 {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
            .unwrap_or(1.)
    }

    #[test]
    fn a_wavelength_holds_half_mu_omega_squared_a_squared_lambda() {
        for v in [[5., 6., 20.], [2., 15., 5.], [12., 2., 100.]] {
            let a = run(&v, None);
            // Closed forms, in SI: v = √(T/μ), ω = 2πf, E = ½μω²A²λ, P = E·f.
            let mu = v[2] / 1000.;
            let speed = (TENSION / mu).sqrt();
            let w = TAU * v[0];
            let amp = v[1] / 1000.;
            let e = 0.5 * mu * w * w * amp * amp * speed / v[0];
            let p = e * v[0];
            assert!(
                (a.run.q(E).value() / (1000. * e) - 1.).abs() < 1e-3,
                "{v:?}"
            );
            assert!(
                (a.run.q(P).value() / (1000. * p) - 1.).abs() < 1e-3,
                "{v:?}"
            );
            let measured = mean_through(&a.run).unwrap_or(0.);
            assert!(
                (measured / (1000. * p) - 1.).abs() < 0.03,
                "{v:?}: {measured}"
            );
        }
    }

    #[test]
    fn without_the_wave_the_square_or_the_sum_a_row_breaks() {
        let v = [5., 6., 20.];
        let name = "energy on a wavelength, from the cards";
        assert!(off(&run(&v, None), name) < 1e-3);
        // Marks in order: the string's speed, the wave (read through its measured power), its
        // slope, the squares, the sum.
        let through = "power through a place, measured";
        for (i, name) in [(0, name), (1, through), (2, name), (3, name), (4, name)] {
            assert!(off(&run(&v, Some(i)), name) > 0.4, "{i}");
        }
    }
}
