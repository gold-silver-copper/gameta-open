//! Light falling on a black sheet, made of its formulas: at the sheet the wave's fields are
//! E = E₀ sin ωt and, in step, B = E/c (as the wave of fields has them); the energy they
//! carry onto each square metre each second is S = E·B/μ₀ (their cross product), its mean
//! the light's intensity, and the sheet that takes it in is pushed by S/c on each square metre.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::{along_axis, cross_in_plane};
use crate::math::probability::mean;
use crate::math::trigonometry::sine;
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::magnetism::light_speed_of;
use crate::phys::waves::mean_carried;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const FIELD: Slider<VoltPerMetre> =
    Slider::new(0, Range::new("light's peak field", 100., 1000., 600.));
const WAVELENGTH: Slider<Nanometre> = Slider::new(1, Range::new("wavelength", 400., 700., 550.));

pub const POYNTING_PARAMS: &[Param] = &[FIELD.param, WAVELENGTH.param];

/// The letters of the form, each with the unit it is read in.
const E0: Letter<VoltPerMetre> = Letter::new("E₀");
const LAMBDA: Letter<Nanometre> = Letter::new("λ");
const C: Letter<MetrePerSecond> = Letter::new("c");
const MU: Letter<HenryPerMetre> = Letter::new("μ_0");
const E: Letter<VoltPerMetre> = Letter::new("E");
const B: Letter<Tesla> = Letter::new("B");
const S: Letter<WattPerSquareMetre> = Letter::new("S");
const A: Letter<SquareMetre> = Letter::new("A");
const P: Letter<Watt> = Letter::new("S·A");
const U: Letter<Joule> = Letter::new("∫S·A dt");
const EPS: Letter<FaradPerMetre> = Letter::new("ε_0");
const MEAN: Letter<WattPerSquareMetre> = Letter::new("½ε₀E₀²c");

/// The sheet's area.
const SHEET_AREA: Q<SquareMetre> = Q::new(1e-4);

/// ω = 2πc/λ, E = E₀ sin ωt, B = E/c, S = E·B/μ₀, and the energy the sheet of area A takes
/// in, ∫S·A dt.
pub fn poynting_form() -> Form {
    let b = Build::<Second>::new();
    let e0 = b.slider(FIELD, E0);
    let nano = b.convert(1e-9);
    let lambda = b.scaled(b.slider(WAVELENGTH, LAMBDA), &[nano]);
    // Light's speed, the wave of fields' own 1/√(μ₀ε₀).
    let c = b.constant_as(light_speed_of(PERMEABILITY, PERMITTIVITY).value(), C);
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let w = b.mul(b.number(TAU), c / lambda);
    let e = b.named(b.mul(e0, sine(&b, b.mul(w, b.t()))), E);
    let field = b.named(e / c, B);
    // E across (y), B out of the page (z): what flows, E × B/μ₀, along the light (x), square
    // to both: the cross product in their plane (y, z).
    let e_arrow = along_axis::<_, _, 2>(&b, e, 0);
    let b_arrow = along_axis::<_, _, 2>(&b, field, 1);
    let ([ey, _], [_, bz]) = (e_arrow.xs, b_arrow.xs);
    b.join(bz, ey);
    let sx = cross_in_plane(&b, e_arrow, b_arrow);
    let s = b.named(sx / mu, S);
    // The power such a wave carries on average, ½·ε₀·E₀²·c (the wave's energy's own law).
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    b.named(mean_carried(&b, eps, e0, c), MEAN);
    let a = b.constant_as(SHEET_AREA.value(), A);
    let p = b.named(b.mul(s, a), P);
    let taken = b.integral_as(U);
    b.feed(taken, p);
    b.root(taken);
    b.finish()
}

/// The law's intensity: c·ε₀·E₀²/2.
fn law_intensity(values: &[f64]) -> Q<WattPerSquareMetre> {
    let e0 = FIELD.read(values);
    (LIGHT * PERMITTIVITY * e0 * e0 * 0.5).to()
}

/// The intensity measured: the energy taken in over the time, both read at the last whole
/// half-swing (S, as E², swings twice a period): a part swing since would leave a share of
/// about 1/(2ωt) over or under, wearing off only as 1/t. None before the first half-swing.
fn measured(run: &Run) -> Option<Q<WattPerSquareMetre>> {
    let half = (WAVELENGTH.read(&run.params).to::<Metre>() / LIGHT).value() / 2.;
    let whole = (run.t() / half).floor() * half;
    let h = run.history_of(U);
    // The energy then, between the two kept values either side of it.
    let taken = h.windows(2).find_map(|w| match w {
        [a, b] if a[0] <= whole && whole <= b[0] && b[0] > a[0] => {
            Some(a[1] + (b[1] - a[1]) * (whole - a[0]) / (b[0] - a[0]))
        }
        _ => None,
    })?;
    // The kernel's number, in joules (SI by construction).
    let t: Q<Second> = Q::from_si(whole);
    (whole > 0.).then(|| (Q::<Joule>::from_si(taken) / (SHEET_AREA * t)).to())
}

/// S's mean over the whole swings in the run's kept values (the expectation's own law).
fn mean_flow(run: &Run) -> Option<Q<WattPerSquareMetre>> {
    let h = run.history_of(S);
    let (first, last) = (h.first()?[0], h.last()?[0]);
    let period = (WAVELENGTH.read(&run.params).to::<Metre>() / LIGHT).value();
    let whole = ((last - first) / period).floor();
    // Over every kept value till a whole swing is in, then over the whole swings only.
    let from = if whole >= 1. {
        last - whole * period
    } else {
        first - 1.
    };
    let kept: Vec<f64> = h.iter().filter(|p| p[0] > from).map(|p| p[1]).collect();
    let flow = WATT_A_SQUARE_METRE * mean(&kept);
    (whole >= 1.).then_some(flow)
}

/// A watt a square metre: the unit a flow is read in.
const WATT_A_SQUARE_METRE: Q<WattPerSquareMetre> = Q::new(1.);

fn rows(run: &Run) -> Vec<Observable> {
    let i = measured(run);
    let read = i.unwrap_or(Q::new(0.));
    let mut out = vec![
        Row::new("intensity, energy over time", read)
            .against(law_intensity(&run.params))
            .row()
            .waiting_if(i.is_none()),
        Row::new("push on the sheet", (read / LIGHT).to::<Pascal>())
            .against((law_intensity(&run.params) / LIGHT).to())
            .row()
            .waiting_if(i.is_none()),
        Row::new("time", time::<Second>(run).to::<Femtosecond>()).row(),
        Row::new("what such a wave carries", run.q(MEAN))
            .against(law_intensity(&run.params))
            .row(),
    ];
    if let Some(flow) = mean_flow(run) {
        out.push(
            Row::new("intensity, S's mean", flow)
                .against(law_intensity(&run.params))
                .row(),
        );
    }
    out
}

/// The sheet's face on the stage; the light comes from the left.
const SHEET: f32 = 1.15;
const MID: f32 = 0.5;

fn draw(run: &Run, stage: &mut Stage) {
    let values = &run.params;
    let e_max = FIELD.max().value();
    let lambda = WAVELENGTH.read(values).value() as f32;
    let w = run.q(E).value() as f32;
    let t = run.t();
    let wave_w = (TAU * LIGHT.value() / WAVELENGTH.read(values).to::<Metre>().value()) as f32;
    let e0 = FIELD.read(values).value() as f32;
    // The incoming wave drawn to the sheet: its E up the page, a wavelength on the stage as
    // long as the wavelength is to 1000 nm; at the sheet, the form's E now.
    let span = 0.3 * lambda / 1000.;
    let wave: Vec<[f32; 2]> = (0..=120)
        .map(|k| {
            let x = 0.15 + (SHEET - 0.15) * k as f32 / 120.;
            let back = (SHEET - x) / span * std::f32::consts::TAU;
            let phase = wave_w * t as f32 - back;
            [x, MID - 0.25 * e0 / e_max as f32 * phase.sin()]
        })
        .collect();
    stage.path(&wave, kit::pen::LINE, ink::GOLD, 0.9, 0.3);
    stage.line(
        [0.15, MID],
        [SHEET, MID],
        kit::pen::HAIR,
        ink::MUTED,
        0.6,
        0.,
    );
    kit::block(stage, [SHEET, 0.18], [SHEET + 0.05, 0.82], ink::DIM, 0.);
    kit::ball(
        stage,
        [SHEET, MID - 0.25 * w / e_max as f32],
        0.01,
        ink::GOLD,
        0.4,
    );
    // The push on the sheet, an arrow as long as its share of the most.
    let most = law_intensity(&[e_max, 0.]).value();
    let len = 0.04 + 0.12 * (measured(run).map_or(0., |i| i.value()) / most).clamp(0., 1.) as f32;
    kit::push(stage, [SHEET + 0.06, MID], [len, 0.], ink::HOT);
    kit::readout(
        stage,
        [SHEET - 0.1, 0.12],
        format!(
            "S now {}",
            crate::phys::electricity::quantity_text(run.q(S))
        ),
        ink::HOT,
    );
    kit::note(stage, "light falling on a black sheet (right), its E drawn");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = law_intensity(&[FIELD.max().value(), 0.]).value();
    let span = (WAVELENGTH.read(&values).to::<Metre>() / LIGHT)
        .to::<Femtosecond>()
        .value()
        * 3.;
    let now = time::<Second>(run).to::<Femtosecond>().value();
    let t0 = (now - span).max(0.);
    let s = kept::<Second, WattPerSquareMetre>(run, S);
    Graph::<Femtosecond, WattPerSquareMetre>::new(
        Axis::new("time", t0, t0 + span),
        Axis::new("energy a m² a second", 0., 2. * most),
    )
    .law(move |_| law_intensity(&values))
    .measured(
        "S at the sheet",
        Trace::Line,
        s.into_iter()
            .map(|(t, v)| (t.to::<Femtosecond>(), v))
            .filter(|(t, _)| t.value() >= t0),
        ink::HOT,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            E0.at([0.3, MID - 0.2]),
            LAMBDA.at([0.5, MID + 0.15]),
            E.at([SHEET - 0.05, MID - 0.15]),
            B.at([SHEET - 0.05, MID + 0.1]),
            C.at([0.7, MID + 0.25]),
            MU.at([0.85, MID + 0.25]),
            S.at([SHEET - 0.08, MID]),
            U.at([SHEET + 0.02, MID + 0.2]),
            A.at([SHEET + 0.02, MID - 0.2]),
            P.at([SHEET + 0.02, MID + 0.05]),
        ],
    )
}

pub static POYNTING_SPEC: Spec = Spec {
    h: crate::step!(2e-17),
    // A femtosecond of the light's time a second of the viewer's.
    pace: |_| 1e-15,
    // The small step, where the sheet takes the energy in.
    spots: |_| vec![Some([SHEET + 0.02, MID + 0.2])],
    ..Spec::new(poynting_form, rows, draw, plot, places)
};

pub const POYNTING: crate::Lens = crate::Lens {
    scale: Some(-6),
    formula: Some("poynting"),
    params: POYNTING_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("poynting", "4C", |_| {
        Box::new(Algebra::new(&POYNTING_SPEC, POYNTING_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_mean_energy_flow_is_c_epsilon_e0_squared_over_two_and_pushes_by_it_over_c() {
        let mut m = Algebra::new(&POYNTING_SPEC, POYNTING_PARAMS);
        m.set(&[600., 550.]);
        for _ in 0..1200 {
            m.step(crate::dt!(1. / 60.));
        }
        // Closed form: 299 792 458 m/s × 8.854e-12 F/m × (600 V/m)²/2 = 477.8 W/m²; the
        // push 1.594e-6 Pa. Read over whole half-swings, the mean is the closed form's within
        // a thousandth (to now, a part swing would leave up to 1/(2ωt), 0.7 % at eleven
        // periods).
        let want = 299_792_458. * 8.854_187_812_8e-12 * 360_000. / 2.;
        let got = measured(&m.run).map_or(f64::NAN, |q| q.value());
        assert!((got / want - 1.).abs() < 1e-3, "{got} {want}");
        // Without the wave's swing, or without the cross product, no energy flows (the parts:
        // the sine, the arrows, the cross product, the wave's energy).
        for part in [0, 2] {
            let mut m = Algebra::new(&POYNTING_SPEC, POYNTING_PARAMS);
            m.switch(part, false);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            let got = measured(&m.run).map_or(f64::NAN, |q| q.value());
            assert!(got.abs() < 1e-12, "{part}");
        }
    }
}
