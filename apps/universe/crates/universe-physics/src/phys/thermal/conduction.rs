//! Heat conducted along a bar between a hot end and a cold one, made of its formulas: one
//! piece of the bar and its two neighbours, run as a lattice of pieces. Heat flows from a
//! piece to the next down the difference of their temperatures (Fick's flow,
//! J = −k·Δu/Δx), and a piece warms by what flows in less what flows out,
//! ρ·c·du/dt = (J_in − J_out)/Δx: the heat equation. Settled, the temperature falls in a
//! straight line and the heat through is k·A·ΔT/L.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::cooled;
use crate::phys::thermal::{down_gradient, flow_down, heat_held};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CONDUCTIVITY: Slider<WattPerMetreKelvin> =
    Slider::new(0, Range::new("conductivity", 10., 400., 200.).log());
const LENGTH: Slider<Centimetre> = Slider::new(1, Range::new("bar's length", 5., 50., 20.));
const HOT: Slider<Kelvin> = Slider::new(2, Range::new("hot end above cold", 10., 100., 60.));

pub const CONDUCTION_PARAMS: &[Param] = &[CONDUCTIVITY.param, LENGTH.param, HOT.param];

/// The bar's pieces (the lattice runs those between the held ends), its cross-section (m²),
/// its density (kg/m³) and specific heat (J/(kg·K)); the cold end's temperature (K).
const BAR_PIECES: usize = 24;
const MOVING: usize = BAR_PIECES - 1;
const AREA: f64 = 1e-4;
const DENSITY: f64 = 8000.;
const SPECIFIC: f64 = 400.;
const COLD: f64 = 293.15;

/// The letters of the form, each with the unit it is read in.
const K: Letter<WattPerMetreKelvin> = Letter::new("k");
const L: Letter<Centimetre> = Letter::new("L");
const DT: Letter<Kelvin> = Letter::new("ΔT");
const U: Letter<Kelvin> = Letter::new("u");
const RHO: Letter<KilogramPerCubicMetre> = Letter::new("ρ");
const C: Letter<JoulePerKilogramKelvin> = Letter::new("c");
const IN: Letter<WattPerSquareMetre> = Letter::new("J in");
const OUT: Letter<WattPerSquareMetre> = Letter::new("J out");

/// Heat conducted through a bar of conductivity `k`, cross-section `a` and length `l` whose
/// ends differ by `dt`: k·A·ΔT/L.
pub fn conducted(
    k: Q<WattPerMetreKelvin>,
    a: Q<SquareMetre>,
    dt: Q<Kelvin>,
    l: Q<Centimetre>,
) -> Q<Watt> {
    (k * a * dt / l).to()
}

/// Conduction's own law, as a part of another lens's form: the heat a bar of conductance `g`
/// (k·A/L) carries between ends that differ by `drop`, P = G·ΔT, marked there as this lens.
pub fn through_bar<'b, T: Unit>(
    b: &'b Build<T>,
    g: N<'b, <Power as Per<Temperature>>::Out>,
    drop: N<'b, Temperature>,
) -> N<'b, Power> {
    b.part(
        "conduction",
        "the heat the bar conducts, G·ΔT",
        0.,
        || b.mul(g, drop),
    )
}

/// [`through_bar`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    // A conductance, W/K: a heat capacity over a time.
    let g = b.constant::<JoulePerKelvin>(4., "C") / b.constant::<Second>(2., "τ");
    through_bar(&b, g, b.constant::<Kelvin>(60., "ΔT"));
    b.finish()
}

static LAW: Law = Law::new("conduction");

/// Conduction's own law, as a law called: the heat (W) a bar of conductivity `k` (W/(m·K)),
/// cross-section `area` (m²) and length `length` (m) carries between ends that differ by
/// `drop` (K): its face times Fick's flow, A·k·ΔT/L.
pub fn heat_through(k: f64, area: f64, drop: f64, length: f64) -> f64 {
    LAW.gives(area * flow_down(k, drop, length))
}

/// One piece, its temperature above the cold end u = ∫ (J in − J out)/(ρ·c·Δx) dt, each flow
/// k·(u before − u after)/Δx (the first piece's "before" the hot end, the last's "after" the
/// cold end, 0). Its time is counted in the bar's slowest time, τ = L²·ρ·c/(π²·k), so the
/// small step is as safe for every bar (C/(π²·G), its heat capacity over its conductance).
pub fn conduction_form() -> Form {
    let b = Build::<Pure>::new();
    b.with(|f| f.lattice(MOVING));
    let k = b.slider(CONDUCTIVITY, K);
    let l = b.slider(LENGTH, L);
    let hot = b.slider(HOT, DT);
    let rho = b.constant_as(DENSITY, RHO);
    let c = b.constant_as(SPECIFIC, C);
    let hundred = b.convert(100.);
    let pieces = b.number(BAR_PIECES as f64);
    // Δx in metres: L (cm) over the pieces, over 100.
    let dx = l / b.mul(pieces, hundred);
    let j = b.site();
    let u = b.integral::<Kelvin>(None);
    let u = b.named(u, U);
    // The first piece's left neighbour is the hot end; past the last, the cold end's 0.
    let first = b.less(j, b.number(1.5));
    let left = b.sum(&[b.neighbour(u, -1, "u before"), b.mul(first, hot)]);
    let right = b.neighbour(u, 1, "u after");
    // Fick's flow down each difference, in and out of the piece: one part.
    let flow_in = b.named(down_gradient(&b, k, left - u, dx), IN);
    let flow_out = b.named(down_gradient(&b, k, u - right, dx), OUT);
    b.join(flow_out, flow_in);
    let kept = flow_in - flow_out;
    // The bar's slowest time, from the conductivity as set (not the flow's, taken away).
    let k_set = b.param::<WattPerMetreKelvin>(CONDUCTIVITY.index, "k set");
    b.hush(k_set);
    // τ = C/(π²·G): the bar's heat capacity ρ·c·A·L over π² its conductance k·A/L.
    let whole = b.mul(pieces, dx);
    let area = b.constant::<SquareMetre>(AREA, "A");
    b.hush(area);
    let capacity = b.mul3(rho, c, b.mul(area, whole));
    let conductance = b.mul(k_set, area) / whole;
    let pi2 = b.number(std::f64::consts::PI.powi(2));
    let tau = capacity / b.mul(pi2, conductance);
    b.feed(u, b.mul(kept / b.mul3(rho, c, dx), tau));
    b.root(u);
    b.finish()
}

/// The bar's slowest times a second of the viewer's: it settles ([`SETTLED`] of them) in about
/// eight seconds.
fn pace(_: &Run) -> f64 {
    SETTLED / 8.
}

/// Every piece's temperature (K), the held ends included, by place along the bar (cm).
fn profile(run: &Run) -> Vec<(Q<Centimetre>, Q<Kelvin>)> {
    let u = run.along(run.form.root);
    let l = run.q(L);
    let cold = Q::<Kelvin>::new(COLD);
    // The form's pieces hold how far above the cold end, in kelvin.
    std::iter::once((Q::new(0.), run.q(DT) + cold))
        .chain(u.iter().enumerate().map(|(s, u)| {
            (
                l * ((s + 1) as f64 / BAR_PIECES as f64),
                // The kernel's number, in kelvin (SI by construction).
                cold + Q::<Kelvin>::from_si(*u),
            )
        }))
        .chain(std::iter::once((l, cold)))
        .collect()
}

/// The heat into the cold end: k·A times the last piece's step down to it.
fn into_cold(run: &Run) -> Q<Watt> {
    let last = run.along(run.form.root).last().copied().unwrap_or(0.);
    let dx: Q<Metre> = (run.q(L) / BAR_PIECES as f64).to();
    // The kernel's number, in kelvin (SI by construction).
    (run.q(K) * Q::<SquareMetre>::new(AREA) * Q::<Kelvin>::from_si(last) / dx).to()
}

/// A piece of the bar's mass, kg: ρ·A·Δx.
fn piece_mass(run: &Run) -> f64 {
    DENSITY * AREA * run.q(L).to::<Metre>().value() / BAR_PIECES as f64
}

/// The heat the pieces hold above the cold end now, J (heat capacity's own law, piece by piece).
fn held_now(run: &Run) -> f64 {
    let m = piece_mass(run);
    run.along(run.form.root)
        .iter()
        .map(|u| heat_held(m, SPECIFIC, *u))
        .sum()
}

/// The same for the settled straight fall from ΔT at the hot end to 0 at the cold, apart.
fn held_settled(run: &Run) -> f64 {
    let (m, dt) = (piece_mass(run), run.q(DT).value());
    (0..MOVING)
        .map(|s| m * SPECIFIC * dt * (1. - (s + 1) as f64 / BAR_PIECES as f64))
        .sum()
}

/// The middle piece's temperature above the cold end, K.
fn middle(run: &Run) -> f64 {
    run.along(run.form.root)
        .get(BAR_PIECES / 2 - 1)
        .copied()
        .unwrap_or(0.)
}

/// The middle, kept once the bar has run a quarter of its slowest time (the form's time is
/// counted in them); the log cleared when the bar starts again.
fn after(run: &mut Run) {
    let t = run.t();
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    if run.log.is_empty() && t >= 0.25 {
        let mid = middle(run);
        run.log.push([t, mid]);
    }
}

/// The bar has settled once five of its slowest times have passed (the form's time is counted
/// in them): its laws are those of the settled straight fall.
const SETTLED: f64 = 5.;

fn rows(run: &Run) -> Vec<Observable> {
    let mid = middle(run);
    let settling = run.t() < SETTLED;
    let mut out = vec![
        Row::new("heat through the bar", into_cold(run))
            .against(conducted(run.q(K), Q::new(AREA), run.q(DT), run.q(L)))
            .row()
            .waiting_if(settling),
        // The kernel's number, in kelvin (SI by construction).
        Row::new("halfway along", Q::<Kelvin>::from_si(mid + COLD))
            .against(Q::new(COLD) + run.q(DT) / 2.)
            .row()
            .waiting_if(settling),
        // The heat the bar holds above the cold end, each piece's m·c·ΔT (heat capacity's own
        // law), against the same of the settled straight fall, worked apart.
        Row::new("heat the bar holds", Q::<Joule>::from_si(held_now(run)))
            .against(Q::<Joule>::from_si(held_settled(run)))
            .row()
            .waiting_if(settling),
    ];
    // A quarter of the slowest time in, how far the middle was below its straight fall: the heat
    // equation's own law on a bar of length 1 held at 0 at its ends, started as the fall's
    // negative, −ΔT·(1 − x), spreading at 1/π² (its time counted in τ = L²·ρ·c/(π²·k));
    // against the middle kept then.
    if let Some(&[t, kept]) = run.log.first() {
        let dt = run.q(DT).value();
        let below = cooled(
            |x| -dt * (1. - x),
            1. / std::f64::consts::PI.powi(2),
            t,
            0.5,
            5,
        );
        out.push(
            // The law's number, in kelvin (SI by construction).
            Row::new(
                "halfway, early on, by the heat equation",
                Q::<Kelvin>::from_si(below),
            )
            .against(Q::<Kelvin>::from_si(kept - dt / 2.))
            .row(),
        );
    }
    out
}

/// The bar on the stage.
const BAR: (f32, f32, f32) = (0.32, 1.28, 0.5);

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x0, x1, y) = BAR;
    algebra::places(
        run,
        &[
            DT.at([x0 - 0.12, y]),
            K.at([(x0 + x1) / 2., y - 0.08]),
            L.at([(x0 + x1) / 2., y + 0.1]),
            U.at([x0 + 0.3, y]),
            IN.at([x0 + 0.25, y - 0.05]),
            OUT.at([x0 + 0.35, y - 0.05]),
            RHO.at([x0 + 0.5, y + 0.05]),
            C.at([x0 + 0.58, y + 0.05]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A hot block at the left, a cold bath at the right, the bar between them, each piece
    // tinted as warm as the form holds it; arrows of heat along it as big as the heat into
    // the cold end.
    let (x0, x1, y) = BAR;
    let hot = run.q(DT).value();
    kit::block(stage, [0.06, y - 0.16], [x0, y + 0.16], ink::HOT, 0.7);
    kit::liquid(stage, [x1, y - 0.1], [1.52, y + 0.22], ink::COOL, 0.6);
    kit::glass(stage, [x1 - 0.005, y - 0.2], [1.53, y + 0.23]);
    let prof = profile(run);
    let n = prof.len().max(2) - 1;
    for (i, (_, k)) in prof.iter().enumerate().take(n) {
        let f = ((k.value() - COLD) / 100.).clamp(0., 1.) as f32;
        let xa = x0 + (x1 - x0) * i as f32 / n as f32;
        let xb = x0 + (x1 - x0) * (i + 1) as f32 / n as f32;
        stage.rect(
            [xa, y - 0.03],
            [xb + 0.001, y + 0.03],
            0.,
            ink::mix(ink::COOL, ink::HOT, f),
            0.9,
            0.2 * f,
        );
    }
    kit::outline(
        stage,
        [x0, y - 0.03],
        [x1, y + 0.03],
        kit::pen::HAIR,
        ink::DIM,
        0.9,
    );
    let p = into_cold(run).value();
    let most = conducted(CONDUCTIVITY.max(), Q::new(AREA), HOT.max(), LENGTH.min()).value();
    let size = (0.03 + 0.1 * (p / most).sqrt()) as f32;
    for k in 0..3 {
        let x = x0 + (x1 - x0) * (0.25 + 0.25 * k as f32);
        kit::push(stage, [x - size / 2., y - 0.08], [size, 0.], ink::GOLD);
    }
    kit::readout(
        stage,
        [0.19, y + 0.22],
        format!("+{hot} K", hot = crate::short(hot)),
        ink::HOT,
    );
    kit::readout(
        stage,
        [(x0 + x1) / 2., y - 0.15],
        format!("{p} W", p = crate::short(p)),
        ink::GOLD,
    );
    kit::note(
        stage,
        format!("a bar {} cm long", crate::short(run.q(L).value())),
    );
}

fn plot(run: &Run) -> Plot {
    let (l, hot) = (run.q(L), run.q(DT));
    Graph::<Centimetre, Kelvin>::new(
        Axis::new("along the bar", 0., l.value()),
        Axis::new("temperature", COLD - 5., COLD + 105.),
    )
    .law_named("a straight fall", |x| {
        Q::new(COLD) + hot * (1. - (x / l).to::<Pure>().value())
    })
    .measured("the bar", Trace::Dots, profile(run), ink::HOT)
    .done()
}

pub static CONDUCTION_SPEC: Spec = Spec {
    h: crate::step!(0.004),
    pace,
    after: Some(after),
    ..Spec::new(conduction_form, rows, draw, plot, places)
};

pub const CONDUCTION: crate::Lens = crate::Lens {
    scale: Some(-1),
    offer: Some(offered),
    params: CONDUCTION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Cool the bar again"),
    ..crate::phys::spine::lens_of("conduction", "5E", |_| {
        Box::new(Algebra::new(&CONDUCTION_SPEC, CONDUCTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&CONDUCTION_SPEC, CONDUCTION_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(20 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn settled_the_bar_carries_k_a_dt_over_l_and_falls_straight() {
        for v in [[200., 20., 60.], [10., 5., 100.], [400., 50., 10.]] {
            let a = run(&v, None);
            let [k, l, dt] = v;
            let want = k * AREA * dt / (l / 100.);
            let got = into_cold(&a.run).value();
            assert!((got / want - 1.).abs() < 0.01, "{v:?}: {got} {want}");
            for (x, t) in profile(&a.run) {
                let line = COLD + dt * (1. - x.value() / l);
                assert!((t.value() - line).abs() < 0.01 * dt, "{v:?}: {x:?} {t:?}");
            }
        }
    }

    #[test]
    fn without_ficks_flow_no_heat_comes_through() {
        let a = run(&[200., 20., 60.], Some(0));
        assert!(into_cold(&a.run).value().abs() < 1e-9);
    }
}
