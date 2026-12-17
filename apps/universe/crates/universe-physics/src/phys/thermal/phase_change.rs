//! A solid warmed through its melting, made of its formulas: the heat put in, Q = ∫P dt,
//! first warms the solid (its heat capacity m·cs), then melts it at one temperature while
//! m·L more goes in, then warms the liquid (m·cl):
//! T = T₀ + min(Q, Q₁)/(m·cs) + max(Q − Q₁ − m·L, 0)/(m·cl), Q₁ = m·cs·(Tm − T₀).

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::algebra::solve;
use crate::math::number::size_of;
use crate::phys::letters::{HEAT, M, P, T};
use crate::phys::thermal::capacity_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const POWER: Slider<Watt> = Slider::new(0, Range::new("heater", 50., 500., 200.));
const MASS: Slider<Kilogram> = Slider::new(1, Range::new("mass", 0.02, 0.2, 0.05));
const LATENT: Slider<JoulePerKilogram> = Slider::new(2, Range::new("latent heat", 1e5, 5e5, 3e5));

pub const PHASE_PARAMS: &[Param] = &[POWER.param, MASS.param, LATENT.param];

/// The solid's and the liquid's specific heats, J/(kg·K); where it starts, K; how far the
/// liquid is warmed past melting before the heater stops, K.
const CS: f64 = 2000.;
const CL: f64 = 4000.;
const START: f64 = 253.15;
const PAST: f64 = 30.;
/// It melts at the Celsius scale's zero.
const MELTS_AT: Q<DegreeCelsius> = Q::new(0.);

/// Where it melts.
fn melting() -> Q<Kelvin> {
    MELTS_AT.absolute()
}

/// Where it melts, K.
fn melting_point() -> f64 {
    melting().value()
}

/// Where it starts, and how far past melting the liquid is warmed.
const STARTS_AT: Q<Kelvin> = Q::new(START);
const WARMED_PAST: Q<Kelvin> = Q::new(PAST);

/// The letters of the form, each with the unit it is read in.
const L: Letter<JoulePerKilogram> = Letter::new("L_f");
const TM: Letter<Kelvin> = Letter::new("Tm");
const SOLID: Letter<JoulePerKelvin> = Letter::new("m·cs");
const LIQUID: Letter<JoulePerKelvin> = Letter::new("m·cl");
const FIRST: Letter<Joule> = Letter::new("Q₁");
const MELTS: Letter<Joule> = Letter::new("m·L_f");
const SHARE: Letter<Pure> = Letter::new("melted");

/// The heat that takes a body from `t0` to `t1` with heat capacity `c`.
pub fn heat_to_warm(c: Q<JoulePerKelvin>, t0: Q<Kelvin>, t1: Q<Kelvin>) -> Q<Joule> {
    (c * (t1 - t0)).to()
}

static LAW: Law = Law::new("phase-change");

/// The heat that melts (or boils) a mass `m` of latent heat `l`: Q = m·L, as a law called.
pub fn latent_heat(m: Q<Kilogram>, l: Q<JoulePerKilogram>) -> Q<Joule> {
    LAW.gives((m * l).to())
}

/// The temperature after heat `q`, worked out piece by piece (solid, melting, liquid).
pub fn heating_curve(q: Q<Joule>, m: Q<Kilogram>, l: Q<JoulePerKilogram>) -> Q<Kelvin> {
    let solid: Q<JoulePerKelvin> = (m * Q::<JoulePerKilogramKelvin>::new(CS)).to();
    let liquid: Q<JoulePerKelvin> = (m * Q::<JoulePerKilogramKelvin>::new(CL)).to();
    let first = heat_to_warm(solid, STARTS_AT, melting());
    let melt = latent_heat(m, l);
    if q < first {
        STARTS_AT + (q / solid).to()
    } else if q < first + melt {
        melting()
    } else {
        melting() + ((q - first - melt) / liquid).to()
    }
}

/// The heat at which the heater stops: the liquid warmed [`PAST`] past melting.
fn stop(m: Q<Kilogram>, l: Q<JoulePerKilogram>) -> Q<Joule> {
    let solid: Q<JoulePerKelvin> = (m * Q::<JoulePerKilogramKelvin>::new(CS)).to();
    let liquid: Q<JoulePerKelvin> = (m * Q::<JoulePerKilogramKelvin>::new(CL)).to();
    heat_to_warm(solid, STARTS_AT, melting())
        + latent_heat(m, l)
        + heat_to_warm(liquid, melting(), melting() + WARMED_PAST)
}

pub fn phase_form() -> Form {
    let b = Build::<Second>::new();
    let p = b.slider(POWER, P);
    let m = b.slider(MASS, M);
    let l = b.slider(LATENT, L);
    let q = b.integral_as(HEAT);
    let half = b.number(0.5);
    let cs = b.constant::<JoulePerKilogramKelvin>(CS, "cs");
    let cl = b.constant::<JoulePerKilogramKelvin>(CL, "cl");
    b.hush(cs);
    b.hush(cl);
    let t0 = b.constant::<Kelvin>(START, "T₀");
    b.hush(t0);
    let tm = b.constant_as(melting_point(), TM);
    let solid = b.named(capacity_of(&b, m, cs), SOLID);
    let liquid = b.named(capacity_of(&b, m, cl), LIQUID);
    b.join(liquid, solid);
    let first = b.named(b.mul(solid, tm - t0), FIRST);
    let melts = b.named(b.mul(m, l), MELTS);
    // How far past the start of melting: below it the solid warms, past m·L the liquid.
    let x = q - first;
    let y = x - melts;
    // How far past each threshold the heat is, either way (order's own size).
    let (ax, ay) = (size_of(&b, x), size_of(&b, y));
    b.join(ay, ax);
    // The heat the solid takes, all of it up to Q₁; past m·L, what the liquid takes.
    let below = b.sum(&[b.mul(half, x - ax), first]);
    let over = b.mul(half, b.sum(&[y, ay]));
    // How far the heat each side warms it: the x with C·x = Q (the linear equation's own).
    let (warm_solid, warm_liquid) = (
        solve(&b, solid, b.zero(), below),
        solve(&b, liquid, b.zero(), over),
    );
    b.join(warm_liquid, warm_solid);
    let t = b.named(b.sum(&[t0, warm_solid, warm_liquid]), T);
    let tiny = b.constant::<Joule>(1e-9, "ε");
    b.hush(tiny);
    let share = b.mul(half, ax - ay) / b.sum(&[melts, tiny]);
    let _ = b.named(b.sum(&[share, half]), SHARE);
    // The heater stops once the liquid is warmed past melting.
    let past = b.constant::<Kelvin>(PAST, "ΔT");
    b.hush(past);
    let end = b.sum(&[first, melts, b.mul(liquid, past)]);
    b.feed(q, b.mul(p, b.less(q, end)));
    b.root(t);
    b.finish()
}

/// The model's seconds a second of the viewer's: the whole heating in fifteen seconds.
fn pace(run: &Run) -> f64 {
    (stop(run.q(M), run.q(L)) / run.q(P)).to::<Second>().value() / 15.
}

/// The first time the temperature reached melting, and the first it rose past it.
fn times(run: &Run) -> (Option<f64>, Option<f64>) {
    let began = run
        .log
        .iter()
        .find(|p| p[1] >= melting_point() - 1e-9)
        .map(|p| p[0]);
    let ended = run
        .log
        .iter()
        .find(|p| p[1] > melting_point() + 1e-9)
        .map(|p| p[0]);
    (began, ended)
}

fn rows(run: &Run) -> Vec<Observable> {
    let (p, m, l) = (run.q(P), run.q(M), run.q(L));
    let solid: Q<JoulePerKelvin> = (m * Q::<JoulePerKilogramKelvin>::new(CS)).to();
    let (began, ended) = times(run);
    let mut out = Vec::new();
    if let Some(b) = began {
        let law: Q<Second> = (heat_to_warm(solid, STARTS_AT, melting()) / p).to();
        // The run's log holds its times in seconds.
        let began = Q::<Second>::from_si(b);
        out.push(Row::new("melting began after", began).against(law).row());
        // Still melting: how long so far; once melted, the whole melt against the law.
        out.push(match ended {
            Some(e) => Row::new("melting lasted", Q::<Second>::from_si(e) - began)
                .against((latent_heat(m, l) / p).to())
                .row(),
            // The kernel's number, in seconds (SI by construction).
            None => Row::new("melting so far", Q::<Second>::from_si(run.t()) - began).row(),
        });
    }
    out.push(Row::new("melted", run.q(SHARE)).row());
    // The heat put in: the heater's power for as long as it has been on, until the liquid is
    // warmed past melting, worked apart.
    // The run's time, in seconds (SI by construction).
    let on_for: Q<Joule> = (p * Q::<Second>::from_si(run.t())).to();
    out.push(
        Row::new("heat put in", run.q(HEAT))
            .against(on_for.min(stop(m, l)))
            .row(),
    );
    // How far it has warmed from the start, against the heating curve at the heat the heater
    // has given, worked apart, piece by piece.
    out.push(
        Row::new("warmed from the start", run.q(T) - STARTS_AT)
            .against(heating_curve(on_for.min(stop(m, l)), m, l) - STARTS_AT)
            .row(),
    );
    out.push(Row::new("temperature", run.q(T)).row());
    out
}

/// The temperature against the time, each frame.
fn after(run: &mut Run) {
    let (t, k) = (run.t(), run.q(T).value());
    if run.log.last().is_some_and(|p| p[0] > t) || t == 0. {
        run.log.clear();
    }
    if run.log.last().is_none_or(|p| p[0] < t) {
        run.log.push([t, k]);
    }
}

/// The beaker on the stage.
const BEAKER: ([f32; 2], [f32; 2]) = ([0.5, 0.3], [1.1, 0.82]);

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([x0, y0], [x1, y1]) = BEAKER;
    let mid = (x0 + x1) / 2.;
    algebra::places(
        run,
        &[
            P.at([mid, y1 + 0.07]),
            HEAT.at([mid + 0.15, y1 + 0.07]),
            M.at([mid - 0.1, y1 - 0.12]),
            SOLID.at([mid - 0.1, y1 - 0.2]),
            FIRST.at([mid - 0.2, y1 - 0.25]),
            L.at([mid + 0.1, y1 - 0.2]),
            MELTS.at([mid + 0.1, y1 - 0.12]),
            LIQUID.at([mid, y1 - 0.04]),
            SHARE.at([mid + 0.2, y1 - 0.04]),
            TM.at([x1 + 0.1, y0 + 0.1]),
            T.at([x1 + 0.1, y0 + 0.2]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A beaker on a heater: a block of the solid as big as what is left unmelted, standing
    // in the liquid already melted; both tinted by the form's temperature; a thermometer.
    let ([x0, y0], [x1, y1]) = BEAKER;
    let share = run.q(SHARE).value().clamp(0., 1.) as f32;
    let k = run.q(T).value();
    let warm = ((k - START) / (melting_point() + PAST - START)).clamp(0., 1.) as f32;
    let tint = ink::mix(ink::COOL, ink::HOT, warm);
    // The liquid's depth as the share melted; the block's side as the rest's cube root.
    let depth = 0.3 * share;
    if share > 0. {
        kit::liquid(stage, [x0 + 0.01, y1 - depth], [x1 - 0.01, y1], tint, 0.6);
    }
    let side = 0.26 * (1. - share).cbrt();
    if side > 0.005 {
        let mid = (x0 + x1) / 2.;
        kit::block(
            stage,
            [mid - side / 2., y1 - side],
            [mid + side / 2., y1],
            ink::mix(ink::INK, tint, 0.4),
            0.1,
        );
    }
    kit::glass(stage, [x0, y0], [x1, y1]);
    let on = run.q(HEAT) < stop(run.q(M), run.q(L));
    kit::block(
        stage,
        [x0 - 0.05, y1 + 0.01],
        [x1 + 0.05, y1 + 0.05],
        if on { ink::HOT } else { ink::WALL },
        if on { 0.8 } else { 0. },
    );
    kit::readout(
        stage,
        [x1 + 0.12, y0 + 0.3],
        format!("{} °C", crate::short(k - melting_point())),
        ink::INK,
    );
    stage.tag(
        [0.06, 0.07],
        format!("{} % melted", crate::short(100. * share)),
        ink::COOL,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let (p, m, l) = (run.q(P), run.q(M), run.q(L));
    let end = stop(m, l);
    Graph::<Joule, Kelvin>::new(
        Axis::new("heat put in", 0., end.value() * 1.05),
        Axis::new("temperature", START - 5., melting_point() + PAST + 5.),
    )
    .law(|q| heating_curve(q.min(end), m, l))
    .measured(
        "the thermometer",
        Trace::Line,
        run.log.iter().map(|[t, k]| {
            // The kernel's number, in seconds (SI by construction).
            let q: Q<Joule> = (p * Q::<Second>::from_si(*t)).to();
            (q.min(end), Q::from_si(*k))
        }),
        ink::HOT,
    )
    .done()
}

pub static PHASE_SPEC: Spec = Spec {
    pace,
    after: Some(after),
    ..Spec::new(phase_form, rows, draw, plot, places)
};

pub const PHASE_CHANGE: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("latent-heat"),
    params: PHASE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Freeze it again"),
    ..crate::phys::spine::lens_of("phase-change", "5E", |_| {
        Box::new(Algebra::new(&PHASE_SPEC, PHASE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&PHASE_SPEC, PHASE_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(20 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    fn row(a: &Algebra, name: &str) -> Option<crate::Observable> {
        a.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn it_warms_then_holds_at_melting_for_m_l_over_p_then_warms_again() {
        for v in [[200., 0.05, 3e5], [500., 0.2, 1e5], [50., 0.02, 5e5]] {
            let a = run(&v, None);
            let [p, m, l] = v;
            // Closed forms: 20 K of the solid, then m L, at P.
            let (before, melt) = (m * CS * 20. / p, m * l / p);
            let (b, e) = times(&a.run);
            let (b, e) = (b.unwrap_or(0.), e.unwrap_or(0.));
            assert!((b / before - 1.).abs() < 0.02, "{v:?}: {b} {before}");
            assert!(
                ((e - b) / melt - 1.).abs() < 0.02,
                "{v:?}: {} {melt}",
                e - b
            );
            assert!((a.run.q(SHARE).value() - 1.).abs() < 1e-9);
            assert!((a.run.q(T).value() - (melting_point() + PAST)).abs() < 0.5);
        }
        // The piecewise law: at Q₁ + m L / 2 it is melting, half melted.
        let (m, l) = (Q::new(0.05), Q::new(3e5));
        let q = Q::<Joule>::new(0.05 * CS * 20. + 0.05 * 3e5 / 2.);
        assert!((heating_curve(q, m, l).value() - melting_point()).abs() < 1e-9);
    }

    #[test]
    fn without_the_melting_heat_or_the_solids_capacity_a_time_breaks() {
        let off = |i: Option<usize>, name: &str| {
            let a = run(&[200., 0.05, 3e5], i);
            row(&a, name).and_then(|r| r.off()).unwrap_or(1.)
        };
        assert!(off(None, "melting lasted") < 0.02);
        assert!(off(None, "melting began after") < 0.02);
        // Switch 0: the solid's heat capacity; switch 1: the heat that melts it.
        assert!(off(Some(0), "melting began after") > 0.5);
        assert!(off(Some(1), "melting lasted") > 0.5);
    }
}
