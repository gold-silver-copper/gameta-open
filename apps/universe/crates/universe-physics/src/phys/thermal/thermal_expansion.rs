//! A rod warmed, made of its formulas: its temperature climbs to the temperature set,
//! dT/dt = (T₁ − T)/τ, and as it climbs each piece of the rod grows by its own share,
//! dL/dt = α·L·dT/dt. Over a small rise the length's growth is a straight line in the rise:
//! ΔL = α·L₀·ΔT, the tangent line of the growth.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::tangent_line;
use crate::phys::letters::{L, T, TIME};
use crate::phys::thermal::toward;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const RISE: Slider<Kelvin> = Slider::new(0, Range::new("warmed by", 20., 400., 200.));
const LENGTH: Slider<Metre> = Slider::new(1, Range::new("rod's length", 0.5, 3., 1.));
const ALPHA: Slider<PerKelvin> = Slider::new(
    2,
    Range::new("expansion coefficient", 5e-6, 3e-5, 1.2e-5).log(),
);

pub const EXPANSION_PARAMS: &[Param] = &[RISE.param, LENGTH.param, ALPHA.param];

/// The temperature the rod starts at, K, and how long it takes to warm, s.
const START: f64 = 293.15;
const TAU: f64 = 2.;
const STARTS_AT: Q<Kelvin> = Q::new(START);
const WARMS_IN: Q<Second> = Q::new(TAU);

/// The letters of the form, each with the unit it is read in.
const DT: Letter<Kelvin> = Letter::new("ΔT");
const L0: Letter<Metre> = Letter::new("L₀");
const A: Letter<PerKelvin> = Letter::new("α");
const GAP: Letter<Kelvin> = Letter::new("T₁ − T");
const SHARE: Letter<Pure> = Letter::new("α·(T₁ − T)");

/// A rod of length `l0` warmed by `rise` grows by α·L₀·ΔT.
pub fn linear_expansion(alpha: Q<PerKelvin>, l0: Q<Metre>, rise: Q<Kelvin>) -> Q<Millimetre> {
    (alpha * l0 * rise).to()
}

/// T = ∫ (T₁ − T)/τ dt from the start, L = ∫ α·L·(T₁ − T)/τ dt from L₀.
pub fn expansion_form() -> Form {
    let b = Build::<Second>::new();
    let rise = b.slider(RISE, DT);
    let l0 = b.slider(LENGTH, L0);
    let alpha = b.slider(ALPHA, A);
    let start = b.constant::<Kelvin>(START, "T₀");
    b.hush(start);
    let goal = b.sum(&[start, rise]);
    let t = b.integral::<Kelvin>(Some(start));
    let t = b.named(t, T);
    let tau = b.constant_as(TAU, TIME);
    let gap = b.named(goal - t, GAP);
    let warming = toward(&b, goal, t, tau);
    b.feed(t, warming);
    let l = b.integral::<Metre>(Some(l0));
    let l = b.named(l, L);
    // Each piece of the rod grows by α times the warming it feels: dL/dt = α·L·dT/dt.
    b.named(b.mul(alpha, gap), SHARE);
    b.feed(l, b.mul3(alpha, l, warming));
    b.root(l);
    b.finish()
}

/// How much longer than at the start, measured.
fn grown(run: &Run) -> Q<Millimetre> {
    (run.q(L) - run.q(L0)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    // The growth so far against the straight line at the warming so far, ΔL = α·L₀·ΔT(t);
    // the warming against the rise set once it has had five times its warming time (within
    // e⁻⁵ of it); before, on its way, shown as it is.
    let warmed = run.q(T) - STARTS_AT;
    let mut out = vec![
        Row::new("lengthened by", grown(run))
            .against(linear_expansion(run.q(A), run.q(L0), warmed))
            .row(),
    ];
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    if t >= WARMS_IN * 5. {
        out.push(Row::new("warmed by", warmed).against(run.q(DT)).row());
    }
    // The rise left closes as e^(−t/τ) (the first-order equation's own answer, worked apart):
    // half of it after τ·ln 2.
    if let Some(half) = super::halfway(&run.history_of(GAP), 0.) {
        out.push(
            Row::new(
                "half the rise warmed after",
                // The run's time, in seconds (SI by construction).
                Q::<Second>::from_si(half),
            )
            .against(WARMS_IN * std::f64::consts::LN_2)
            .row(),
        );
    }
    // The length by its tangent line at the start, L₀ + α·L₀·(T − T₀) (the tangent line's own
    // law), against the length stepped.
    let (l0, alpha) = (run.q(L0).value(), run.q(A).value());
    let straight = tangent_line(l0, alpha * l0, START, run.q(T).value());
    out.push(
        // The law's number, in metres (SI by construction).
        Row::new("length, by the tangent line", Q::<Metre>::from_si(straight))
            .against(run.q(L))
            .row(),
    );
    out.push(Row::new("length", run.q(L)).row());
    out
}

/// The growth against the warming as the rod warms, a point a tenth of a second.
fn after(run: &mut Run) {
    let (t, warmed, grew) = (run.t(), run.q(T).value() - START, grown(run).value());
    if run.log.last().is_some_and(|p| p[0] > warmed + 1e-9) || t < 0.02 {
        run.log.clear();
    }
    if run.log.last().is_none_or(|p| warmed - p[0] >= 1.) {
        run.log.push([warmed, grew]);
    }
}

/// The rod's ends on the stage and its height; the gauge's place.
const ROD: (f32, f32, f32) = (0.12, 1.12, 0.45);

/// The rod's right end on the stage: its length drawn to the stage's metre, its growth
/// magnified so a millimetre is seen.
fn end(run: &Run) -> f32 {
    let (x0, x1, _) = ROD;
    let l0 = run.q(L0).value() as f32;
    let grew = grown(run).value() as f32;
    x0 + (x1 - x0) * (l0 / 3.).clamp(0.15, 1.) + 0.02 * grew
}

/// Each formula where it is at work: the warming at the flame, the rod's lengths along it,
/// each piece's growth at its end.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x0, _, y) = ROD;
    let e = end(run);
    algebra::places(
        run,
        &[
            DT.at([(x0 + e) / 2., y + 0.2]),
            T.at([(x0 + e) / 2. - 0.1, y + 0.12]),
            GAP.at([(x0 + e) / 2. + 0.1, y + 0.12]),
            TIME.at([(x0 + e) / 2., y + 0.27]),
            L0.at([(x0 + e) / 2., y - 0.08]),
            L.at([e - 0.05, y - 0.08]),
            A.at([x0 + 0.15, y]),
            SHARE.at([e, y]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A rod held at its left end in a wall, warmed by a flame under it, glowing as warm as
    // the form's temperature; its right end pushing a gauge whose needle turns with its
    // growth; the rod's length on a rule under it.
    let (x0, _, y) = ROD;
    let e = end(run);
    let warm = ((run.q(T).value() - START) / 400.).clamp(0., 1.) as f32;
    kit::support(stage, [x0, y - 0.08], [x0, y + 0.08], -1.);
    kit::block(
        stage,
        [x0, y - 0.025],
        [e, y + 0.025],
        ink::mix(ink::MUTED, ink::HOT, warm),
        0.6 * warm,
    );
    // The flame, as tall as the rise asked for.
    let flame = 0.04 + 0.08 * (run.q(DT).value() / 400.) as f32;
    let fx = (x0 + e) / 2.;
    for k in 0..3 {
        let dx = (k as f32 - 1.) * 0.06;
        stage.disc(
            [fx + dx, y + 0.12 + 0.06 - flame / 2.],
            flame / 2.5,
            ink::HOT,
            0.35,
            0.6,
        );
    }
    // The gauge at the rod's end: a needle turned by the growth, a turn for 10 mm.
    let gc = [e + 0.17, y];
    stage.ring(gc, 0.12, kit::pen::LINE, ink::INK, 0.8, 0.);
    stage.line(
        [e, y],
        [gc[0] - 0.12, y],
        kit::pen::LINE,
        ink::MUTED,
        0.9,
        0.,
    );
    let grew = grown(run).value();
    let turn = (grew / 10.) * std::f64::consts::TAU;
    // The gauge's angles run clockwise from straight up.
    let on = |r: f32, a: f64| kit::at_angle(gc, r, std::f64::consts::FRAC_PI_2 - a);
    stage.line(gc, on(0.1, turn), kit::pen::LINE, ink::GOLD, 1., 0.4);
    for i in 0..10 {
        let a = f64::from(i) / 10. * std::f64::consts::TAU;
        stage.line(on(0.105, a), on(0.12, a), kit::pen::HAIR, ink::INK, 0.8, 0.);
    }
    kit::readout(
        stage,
        [gc[0], gc[1] + 0.17],
        format!("{grew} mm", grew = crate::short(grew)),
        ink::GOLD,
    );
    stage.line(
        [x0, y - 0.1],
        [e, y - 0.1],
        kit::pen::HAIR,
        ink::DIM,
        1.,
        0.,
    );
    stage.tag(
        [(x0 + e) / 2., y - 0.12],
        format!("{} m", crate::short(run.q(L).value())),
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag(
        [0.06, 0.07],
        format!("{} K", crate::short(run.q(T).value())),
        ink::HOT,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let (alpha, l0) = (run.q(A), run.q(L0));
    let top = linear_expansion(ALPHA.max(), LENGTH.max(), RISE.max()).value();
    Graph::<Kelvin, Millimetre>::new(
        Axis::new("warmed by", 0., 400.),
        Axis::new("lengthened by", 0., top),
    )
    .law(|rise| linear_expansion(alpha, l0, rise))
    .measured(
        "the rod",
        Trace::Line,
        // The log holds the warming in kelvin and the growth in millimetres.
        crate::phys::kinematics::measure::logged(run),
        ink::HOT,
    )
    .done()
}

pub static EXPANSION_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(expansion_form, rows, draw, plot, places)
};

pub const EXPANSION: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("thermal-expansion"),
    params: EXPANSION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Cool it and warm again"),
    ..crate::phys::spine::lens_of("thermal-expansion", "5E", |_| {
        Box::new(Algebra::new(&EXPANSION_SPEC, EXPANSION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&EXPANSION_SPEC, EXPANSION_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(25 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn a_rod_grows_by_alpha_l_dt_and_by_the_exponential_exactly() {
        for v in [[200., 1., 1.2e-5], [400., 3., 3e-5], [20., 0.5, 5e-6]] {
            let a = run(&v, None);
            let [rise, l0, alpha] = v;
            // Exactly, dL/L = α dT: L = L₀ e^(α ΔT); the straight line α L₀ ΔT below it by
            // about α² ΔT² L₀ / 2.
            let warmed = a.run.q(T).value() - START;
            let exact = l0 * ((alpha * warmed).exp() - 1.) * 1000.;
            let got = grown(&a.run).value();
            assert!((got - exact).abs() < 1e-4 * exact, "{v:?}: {got} {exact}");
            let line = alpha * l0 * rise * 1000.;
            assert!((got / line - 1.).abs() < 0.01, "{v:?}: {got} {line}");
        }
    }

    /// Warmed by 200 K over τ = 2 s, at 4 s the rod has warmed 200 (1 − e⁻²) = 172.93 K and
    /// grown α L₀ 172.93 K = 2.075 mm (1 m, 1.2e-5 /K): it was scored against the final
    /// 2.40 mm and 200 K from the start (0 against 2.40 mm at t = 0, 13.5% off at 4 s).
    #[test]
    fn the_rod_is_scored_against_the_warming_so_far() {
        let mut a = Algebra::new(&EXPANSION_SPEC, EXPANSION_PARAMS);
        a.set(&[200., 1., 1.2e-5]);
        let row = |a: &Algebra, name: &str| a.observables().into_iter().find(|o| o.name() == name);
        a.step(crate::dt!(1. / 60.));
        assert!(
            row(&a, "lengthened by")
                .and_then(|o| o.off())
                .is_some_and(|x| x < 0.05)
        );
        assert!(row(&a, "warmed by").is_none());
        for _ in 0..239 {
            a.step(crate::dt!(1. / 60.));
        }
        let t = a.run.t();
        let warmed = 200. * (1. - (-t / 2.).exp());
        assert!(
            (t - 4.).abs() < 0.05 && (warmed - 172.93).abs() < 0.5,
            "{t} {warmed}"
        );
        let law = row(&a, "lengthened by")
            .and_then(|o| o.predicted())
            .unwrap_or(0.);
        assert!((law - 1.2e-5 * warmed * 1000.).abs() < 1e-3, "{law}");
        assert!(
            row(&a, "lengthened by")
                .and_then(|o| o.off())
                .is_some_and(|x| x < 0.01)
        );
    }

    #[test]
    fn without_the_warming_the_rod_keeps_its_length() {
        // The one part: temperature's heat flowing from the warmer (the warming misses).
        let a = run(&[200., 1., 1.2e-5], Some(0));
        assert!(grown(&a.run).value().abs() < 1e-12);
        let row = a
            .observables()
            .into_iter()
            .find(|o| o.name() == "warmed by");
        assert!(row.and_then(|r| r.off()).is_some_and(|f| f > 0.5));
    }
}
