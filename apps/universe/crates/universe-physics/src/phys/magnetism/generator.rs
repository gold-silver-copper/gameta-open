//! A coil turned steadily between two poles, made of its formulas: at θ = 2πf·t from square
//! on to the field, the flux through its N turns is Φ = N·B·A·cos θ, and as it turns the
//! changing flux drives ε = −dΦ/dt round it (Faraday), measured from the flux step by step:
//! an alternating voltage N·B·A·ω·sin ωt.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::slope_of_cos_in;
use crate::math::trigonometry::sine;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::magnetism::{drive_of, turning_of};
use crate::units::count::Turns;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The sliders, each in its unit.
const SPIN: Slider<Hertz> = Slider::new(0, Range::new("turns a second", 0.2, 2., 0.5));
const FIELD: Slider<Millitesla> = Slider::new(1, Range::new("field", 50., 500., 200.));
const TURNS: Slider<Turns> =
    Slider::new(2, Range::new("turns of the coil", 10., 200., 100.).whole());

pub const GENERATOR_PARAMS: &[Param] = &[SPIN.param, FIELD.param, TURNS.param];

/// The coil's area (10 cm by 10 cm).
const AREA: Q<SquareMetre> = Q::new(0.01);

/// The letters of the form, each with the unit it is read in.
const F: Letter<Hertz> = Letter::new("f");
const BM: Letter<Millitesla> = Letter::new("B");
const N: Letter<Turns> = Letter::new("N");
const A: Letter<SquareMetre> = Letter::new("A");
const TH: Letter<Radian> = Letter::new("θ");
const COS: Letter<Pure> = Letter::new("cos θ");
const PHI: Letter<Weber> = Letter::new("Φ");
const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");
const T: Letter<Second> = Letter::new("t");
const EMF: Letter<Volt> = Letter::new("ε");

/// θ = 2πf·t, Φ = N·B·A·cos θ.
pub fn generator_form() -> Form {
    let b = Build::<Second>::new();
    let f = b.slider(SPIN, F);
    let milli = b.convert(1e-3);
    let field = b.scaled(b.slider(FIELD, BM), &[milli]);
    let n = b.slider(TURNS, N);
    let a = b.constant_as(AREA.value(), A);
    let w = b.named(b.mul(b.number(TAU), f), OMEGA);
    let t = b.named(b.t(), T);
    b.hush(t);
    let th = b.named(b.mul(w, t), TH);
    // Its face's turn from square on: the sine a quarter turn on, cos θ.
    let cos = b.named(sine(&b, th + b.number(FRAC_PI_2)), COS);
    let flux = b.named(b.mul4(n, field, a, cos), PHI);
    // The drive as it turns, −N·B·A times the flux's slope: the cosine's slope by θ, times
    // ω, θ's own (the trig derivative's law), beside the flux it is measured from.
    let slope = slope_of_cos_in(&b, b.number(1.), th);
    b.named(-b.mul4(n, field, a, w) * slope, EMF);
    b.root(flux);
    b.finish()
}

/// The drive measured: −ΔΦ/Δt over the last step, at the step's middle.
fn measured(run: &Run) -> (Q<Second>, Q<Volt>) {
    let h = kept::<Second, Weber>(run, PHI);
    let n = h.len();
    match (n.checked_sub(2).and_then(|k| h.get(k)), h.last()) {
        (Some(&a), Some(&b)) if b.0 > a.0 => ((a.0 + b.0) / 2., drive_of(b.1 - a.1, b.0 - a.0, 1.)),
        _ => (time(run), Q::new(0.)),
    }
}

/// The drive's largest size over the last whole turn, from the cosine's slope (none before a
/// whole turn has run): its size, judged where it is never a float's zero.
fn largest_drive(run: &Run) -> Option<Q<Volt>> {
    let turn: Q<Second> = (Q::<Pure>::new(1.) / SPIN.read(&run.params)).to();
    let kept = kept::<Second, Volt>(run, EMF);
    let (first, last) = (kept.first()?.0, kept.last()?.0);
    (last - first >= turn).then(|| {
        kept.iter()
            .filter(|p| p.0 >= last - turn)
            .fold(Q::new(0.), |m, p| m.max(p.1.abs()))
    })
}

/// An ampere: the current the coil is asked to give.
const AMPERE: Q<Ampere> = Q::new(1.);

/// The law's drive at `t`: N·B·A·ω·sin ωt, from the sliders alone.
fn law_emf(values: &[f64], t: Q<Second>) -> Q<Volt> {
    let phase: Q<Radian> = (angular(SPIN.read(values)) * t).to();
    peak_of(values) * phase.sin()
}

fn peak_of(values: &[f64]) -> Q<Volt> {
    let flux = FIELD.read(values).to::<Tesla>() * AREA * TURNS.read(values).value();
    (flux * angular(SPIN.read(values))).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (mid, emf) = measured(run);
    // Draw an ampere from it and the field turns it back as a motor's coil: how hard.
    let moment: Q<AmpereSquareMetre> = (AMPERE * AREA * TURNS.read(&run.params).value()).to();
    let field = FIELD.read(&run.params).to::<Tesla>();
    let largest = largest_drive(run);
    let drive = Row::new(
        "its drive's largest this turn, from the cosine's slope",
        largest.unwrap_or(Q::new(0.)),
    )
    .against(peak_of(&run.params))
    .row();
    vec![
        Row::new("voltage out", emf)
            .against(law_emf(&run.params, mid))
            .row(),
        // Not yet a whole turn: nothing to judge.
        if largest.is_some() {
            drive
        } else {
            drive.waiting()
        },
        Row::new(
            "turned back, 1 A drawn, side on",
            turning_of(moment, field, Q::<Degree>::new(90.).to()),
        )
        .against((moment * field).to())
        .row(),
        Row::new("flux through the turns", run.q(PHI)).row(),
    ]
}

/// The axle's place, and half the coil's width drawn.
const AXLE: [f32; 2] = [0.7, 0.5];
const HALF: f32 = 0.22;

fn draw(run: &Run, stage: &mut Stage) {
    for (x, name, c) in [(0.2, "N", ink::HOT), (1.2, "S", ink::COOL)] {
        kit::block(stage, [x - 0.06, 0.22], [x + 0.06, 0.78], c, 0.);
        kit::readout(stage, [x, 0.84], name, c);
    }
    for k in 0..6 {
        let y = 0.27 + 0.09 * k as f32;
        stage.arrow([0.28, y], [1.12, y], kit::pen::HAIR, ink::VIOLET, 0.4, 0.);
    }
    // The coil seen from above its axle: a bar turned as θ (square on to the field at 0).
    let th = run.q(TH).value() as f32;
    let (s, c) = (th.sin(), th.cos());
    let ends = [
        [AXLE[0] - HALF * s, AXLE[1] - HALF * c],
        [AXLE[0] + HALF * s, AXLE[1] + HALF * c],
    ];
    let (_, emf) = measured(run);
    let most = peak_of(&[SPIN.max().value(), FIELD.max().value(), TURNS.max().value()]).value();
    let glow = (emf.value().abs() / most).clamp(0., 1.) as f32;
    stage.line(ends[0], ends[1], 0.008, kit::shade(ink::GOLD, 0.3), 1., 0.);
    kit::glow_path(stage, &ends, kit::pen::FINE, ink::GOLD, 0.15 + 0.8 * glow);
    kit::ball(stage, AXLE, 0.015, ink::WALL, 0.);
    kit::readout(
        stage,
        [AXLE[0], 0.12],
        format!("ε = {}", crate::phys::electricity::quantity_text(emf)),
        ink::GOLD,
    );
    kit::note(stage, "a coil turned between two poles, seen from above");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = peak_of(&values).value() * 1.2;
    let span = 2. / SPIN.read(&values).value();
    let t0 = (run.t() - span).max(0.);
    let (mid, emf) = measured(run);
    Graph::<Second, Volt>::new(
        Axis::new("time", t0, t0 + span),
        Axis::new("voltage out", -most, most),
    )
    .law(move |t| law_emf(&values, t))
    .measured("now", Trace::Dots, [(mid, emf)], ink::GOLD)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            F.at([AXLE[0] + 0.05, AXLE[1] + 0.05]),
            TH.at([AXLE[0] + 0.06, AXLE[1]]),
            COS.at([AXLE[0] - 0.06, AXLE[1]]),
            BM.at([0.7, 0.27]),
            N.at([AXLE[0], AXLE[1] - 0.1]),
            A.at([AXLE[0], AXLE[1] + 0.1]),
            PHI.at([AXLE[0] + 0.1, AXLE[1] - 0.1]),
        ],
    )
}

pub static GENERATOR_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(generator_form, rows, draw, plot, places)
};

pub const GENERATOR: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("generator-emf"),
    params: GENERATOR_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("generator", "4C", |_| {
        Box::new(Algebra::new(&GENERATOR_SPEC, GENERATOR_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_turning_coil_gives_n_b_a_omega_sin_omega_t() {
        let mut m = Algebra::new(&GENERATOR_SPEC, GENERATOR_PARAMS);
        m.set(&[0.5, 200., 100.]);
        // Closed form: 100 × 0.2 T × 0.01 m² × π/s = 0.628 V, times sin πt.
        let peak = 100. * 0.2 * 0.01 * std::f64::consts::PI;
        for _ in 0..240 {
            m.step(crate::dt!(1. / 60.));
            let (mid, emf) = measured(&m.run);
            let want = peak * (std::f64::consts::PI * mid.value()).sin();
            assert!(
                (emf.value() - want).abs() < 1e-3 * peak,
                "{} {want}",
                emf.value()
            );
        }
        // Over a whole turn the drive from the cosine's slope reaches N·B·A·ω.
        let largest = largest_drive(&m.run).map_or(0., |v| v.value());
        assert!((largest / peak - 1.).abs() < 1e-3, "{largest}");
        // Held square on (no turn), nothing comes out.
        for part in [0] {
            let mut m = Algebra::new(&GENERATOR_SPEC, GENERATOR_PARAMS);
            m.switch(part, false);
            for _ in 0..30 {
                m.step(crate::dt!(1. / 60.));
            }
            assert!(measured(&m.run).1.value().abs() < 1e-12, "{part}");
        }
    }
}
